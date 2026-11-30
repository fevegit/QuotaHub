#pragma once

#include "CentralTaskbarGeometry.h"

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Media.h>

#include <algorithm>
#include <cmath>
#include <cstdint>

// A passive overlay in the existing gap between native app buttons and SystemTrayFrame.
// It never changes TaskListButton geometry, ItemsRepeater layout, or tray columns.
class CentralTaskbarSlot {
public:
    bool Insert(winrt::Windows::UI::Xaml::Controls::Grid const& rootContent,
                winrt::Windows::UI::Xaml::FrameworkElement const& taskbarFrame,
                winrt::Windows::UI::Xaml::FrameworkElement const& trayFrame,
                winrt::Windows::UI::Xaml::FrameworkElement const& repeater,
                winrt::Windows::UI::Xaml::FrameworkElement const& widget,
                std::int32_t preferredOffset) noexcept {
        using namespace winrt::Windows::UI::Xaml;
        using namespace winrt::Windows::UI::Xaml::Controls;
        using namespace winrt::Windows::UI::Xaml::Media;
        if (m_widget || !rootContent || !taskbarFrame || !trayFrame || !repeater || !widget ||
            VisualTreeHelper::GetParent(taskbarFrame) != rootContent ||
            VisualTreeHelper::GetParent(trayFrame) != rootContent) return false;
        try {
            m_root = rootContent;
            m_taskbarFrame = taskbarFrame;
            m_trayFrame = trayFrame;
            m_repeater = repeater;
            m_widget = widget;
            m_preferredOffset = NormalizeOffset(preferredOffset);
            m_originalMargin = widget.Margin();
            m_originalHorizontal = widget.HorizontalAlignment();
            m_originalVertical = widget.VerticalAlignment();
            m_originalVisibility = widget.Visibility();
            m_originalTag = widget.Tag();
            m_originalLeft = Canvas::GetLeft(widget);
            m_originalTop = Canvas::GetTop(widget);

            m_host = Canvas();
            m_host.Name(IsBatteryWidget(widget) ? L"BatteryHubCentralOverlay" : L"QuotaHubCentralOverlay");
            m_host.Background(nullptr);
            m_host.IsHitTestVisible(true);
            m_host.HorizontalAlignment(HorizontalAlignment::Stretch);
            m_host.VerticalAlignment(VerticalAlignment::Stretch);
            Grid::SetRow(m_host, 0);
            Grid::SetColumn(m_host, 0);
            Grid::SetRowSpan(m_host, (std::max)(1u, rootContent.RowDefinitions().Size()));
            Grid::SetColumnSpan(m_host, (std::max)(1u, rootContent.ColumnDefinitions().Size()));

            widget.HorizontalAlignment(HorizontalAlignment::Left);
            widget.VerticalAlignment(VerticalAlignment::Top);
            widget.Margin(Thickness{});
            Canvas::SetLeft(widget, 0);
            Canvas::SetTop(widget, 0);
            widget.Tag(winrt::box_value<std::int32_t>(m_preferredOffset));
            m_host.Children().Append(widget);
            rootContent.Children().Append(m_host);

            m_rootToken = m_root.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_taskbarToken = m_taskbarFrame.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_trayToken = m_trayFrame.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_repeaterToken = m_repeater.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            if (Reflow()) return true;
        } catch (...) { }
        (void)Remove();
        return false;
    }

    bool IsAttached() const noexcept { return static_cast<bool>(m_widget); }
    std::int32_t Gap() const noexcept { return m_previewOffset >= 0 ? m_previewOffset : m_preferredOffset; }

    void SetPreferredGap(std::int32_t offset) noexcept {
        m_preferredOffset = NormalizeOffset(offset);
        m_previewOffset = -1;
        try { if (m_widget) m_widget.Tag(winrt::box_value<std::int32_t>(m_preferredOffset)); } catch (...) { }
        (void)Reflow();
    }

    std::int32_t PreviewAt(double xInWidget) noexcept {
        if (!m_widget || !m_root) return -1;
        try {
            const auto origin = m_widget.TransformToVisual(m_root).TransformPoint({0, 0});
            return PreviewAtRootX(origin.X + xInWidget);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRepeaterX(double x) noexcept {
        if (!m_repeater || !m_root) return -1;
        try {
            const auto point = m_repeater.TransformToVisual(m_root).TransformPoint({static_cast<float>(x), 0});
            return PreviewAtRootX(point.X);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRootX(double pointerX) noexcept {
        if (!m_widget || !std::isfinite(pointerX)) return -1;
        central_taskbar_geometry::Lane lane{};
        double width = 0;
        if (!ReadLane(lane) || !WidgetSize(width, nullptr) || lane.right - lane.left < width) return -1;
        const double travel = lane.right - lane.left - width;
        const double left = (std::clamp)(pointerX - width / 2.0, lane.left, lane.left + travel);
        m_previewOffset = travel <= 0.01 ? central_taskbar_geometry::kDefaultOffset :
            static_cast<std::int32_t>(std::lround((left - lane.left) * central_taskbar_geometry::kOffsetMax / travel));
        m_previewOffset = NormalizeOffset(m_previewOffset);
        try { m_widget.Tag(winrt::box_value<std::int32_t>(m_previewOffset)); } catch (...) { }
        (void)Reflow();
        return m_previewOffset;
    }

    std::int32_t CommitPreview() noexcept {
        if (m_previewOffset >= 0) m_preferredOffset = m_previewOffset;
        m_previewOffset = -1;
        try { if (m_widget) m_widget.Tag(winrt::box_value<std::int32_t>(m_preferredOffset)); } catch (...) { }
        (void)Reflow();
        return m_preferredOffset;
    }

    void CancelPreview() noexcept {
        m_previewOffset = -1;
        try { if (m_widget) m_widget.Tag(winrt::box_value<std::int32_t>(m_preferredOffset)); } catch (...) { }
        (void)Reflow();
    }

    bool Reflow() noexcept {
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (m_busy || !m_widget || !m_host || !m_root) return false;
        m_busy = true;
        bool ok = false;
        try {
            central_taskbar_geometry::Lane lane{};
            double width = 0, height = 0;
            if (ReadLane(lane) && WidgetSize(width, &height) && lane.right - lane.left >= width) {
                double left = 0;
                if (ResolvePosition(lane, width, left)) {
                    const double top = (std::max)(0.0, (m_root.ActualHeight() - height) / 2.0);
                    if (std::abs(Canvas::GetLeft(m_widget) - left) > 0.25) Canvas::SetLeft(m_widget, left);
                    if (std::abs(Canvas::GetTop(m_widget) - top) > 0.25) Canvas::SetTop(m_widget, top);
                    m_widget.Visibility(winrt::Windows::UI::Xaml::Visibility::Visible);
                    ok = true;
                }
            }
            if (!ok) m_widget.Visibility(winrt::Windows::UI::Xaml::Visibility::Collapsed);
        } catch (...) {
            try { m_widget.Visibility(winrt::Windows::UI::Xaml::Visibility::Collapsed); } catch (...) { }
        }
        m_busy = false;
        return ok;
    }

    bool Remove() noexcept {
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (!m_widget && !m_host) return true;
        bool ok = true;
        try {
            if (m_root && m_rootToken.value) m_root.LayoutUpdated(m_rootToken);
            if (m_taskbarFrame && m_taskbarToken.value) m_taskbarFrame.LayoutUpdated(m_taskbarToken);
            if (m_trayFrame && m_trayToken.value) m_trayFrame.LayoutUpdated(m_trayToken);
            if (m_repeater && m_repeaterToken.value) m_repeater.LayoutUpdated(m_repeaterToken);
            m_rootToken = {}; m_taskbarToken = {}; m_trayToken = {}; m_repeaterToken = {};
            if (m_host && m_widget) {
                std::uint32_t index = 0;
                if (m_host.Children().IndexOf(m_widget, index)) m_host.Children().RemoveAt(index);
            }
            if (m_root && m_host) {
                std::uint32_t index = 0;
                if (m_root.Children().IndexOf(m_host, index)) m_root.Children().RemoveAt(index);
            }
            if (m_widget) {
                m_widget.Margin(m_originalMargin);
                m_widget.HorizontalAlignment(m_originalHorizontal);
                m_widget.VerticalAlignment(m_originalVertical);
                Canvas::SetLeft(m_widget, m_originalLeft);
                Canvas::SetTop(m_widget, m_originalTop);
                m_widget.Visibility(m_originalVisibility);
                m_widget.Tag(m_originalTag);
            }
        } catch (...) { ok = false; }
        m_widget = nullptr; m_host = nullptr; m_root = nullptr;
        m_taskbarFrame = nullptr; m_trayFrame = nullptr; m_repeater = nullptr;
        m_previewOffset = -1;
        return ok;
    }

private:
    using Element = winrt::Windows::UI::Xaml::FrameworkElement;

    static std::int32_t NormalizeOffset(std::int32_t offset) noexcept {
        if (offset < 0) return central_taskbar_geometry::kDefaultOffset;
        return (std::clamp)(offset, central_taskbar_geometry::kOffsetMin, central_taskbar_geometry::kOffsetMax);
    }

    bool ReadLane(central_taskbar_geometry::Lane& lane) const noexcept {
        using namespace winrt::Windows::UI::Xaml::Media;
        if (!m_root || !m_taskbarFrame || !m_trayFrame || !m_repeater ||
            m_root.ActualWidth() <= 0 || m_trayFrame.ActualWidth() <= 0) return false;
        try {
            const auto tray = m_trayFrame.TransformToVisual(m_root).TransformPoint({0, 0});
            const central_taskbar_geometry::Bounds trayBounds{tray.X, tray.X + m_trayFrame.ActualWidth()};
            double appLeft = (std::numeric_limits<double>::max)();
            double appRight = (std::numeric_limits<double>::lowest)();
            const auto childCount = VisualTreeHelper::GetChildrenCount(m_repeater);
            for (std::uint32_t i = 0; i < childCount; ++i) {
                const auto child = VisualTreeHelper::GetChild(m_repeater, i);
                const auto type = winrt::get_class_name(child);
                if (type != L"Taskbar.TaskListButton" && type != L"Taskbar.LaunchListButton") continue;
                auto element = child.try_as<Element>();
                if (!element || element.Visibility() != winrt::Windows::UI::Xaml::Visibility::Visible ||
                    element.ActualWidth() <= 0 || element.ActualHeight() <= 0) continue;
                const auto point = element.TransformToVisual(m_root).TransformPoint({0, 0});
                appLeft = (std::min)(appLeft, static_cast<double>(point.X));
                appRight = (std::max)(appRight, static_cast<double>(point.X) + element.ActualWidth());
            }
            if (appRight <= appLeft) {
                const auto repeater = m_repeater.TransformToVisual(m_root).TransformPoint({0, 0});
                if (m_repeater.ActualWidth() <= 0) return false;
                appLeft = repeater.X;
                appRight = appLeft + m_repeater.ActualWidth();
            }
            const central_taskbar_geometry::Bounds appBounds{appLeft, appRight};
            return central_taskbar_geometry::CorridorBetween(appBounds, trayBounds, m_root.ActualWidth(), lane);
        } catch (...) { return false; }
    }

    bool WidgetSize(double& width, double* height) const noexcept {
        if (!m_widget) return false;
        try {
            width = m_widget.ActualWidth() > 0 ? m_widget.ActualWidth() : m_widget.Width();
            if (height) *height = m_widget.ActualHeight() > 0 ? m_widget.ActualHeight() : m_widget.Height();
            return std::isfinite(width) && width > 0 && (!height || (std::isfinite(*height) && *height > 0));
        } catch (...) { return false; }
    }

    static bool IsBatteryWidget(Element const& element) noexcept {
        try { const auto n = element.Name(); return n == L"BatteryHubTaskbarPrototype" || n == L"BatteryHubCentralIndividual"; }
        catch (...) { return false; }
    }
    static bool IsQuotaWidget(Element const& element) noexcept {
        try { const auto n = element.Name(); return n == L"QuotaHubTaskbarPrototype" || n == L"QuotaHubCentralIndividual"; }
        catch (...) { return false; }
    }
    static std::int32_t ElementOffset(Element const& element) noexcept {
        try { if (element.Tag()) return NormalizeOffset(winrt::unbox_value<std::int32_t>(element.Tag())); }
        catch (...) { }
        return central_taskbar_geometry::kDefaultOffset;
    }
    Element FindPeer() const noexcept {
        if (!m_root || !m_widget) return nullptr;
        try {
            const bool selfBattery = IsBatteryWidget(m_widget);
            for (auto const& child : m_root.Children()) {
                auto host = child.try_as<winrt::Windows::UI::Xaml::Controls::Canvas>();
                if (!host || host == m_host) continue;
                for (auto const& candidate : host.Children()) {
                    auto element = candidate.try_as<Element>();
                    if (!element || element.Visibility() != winrt::Windows::UI::Xaml::Visibility::Visible) continue;
                    if ((selfBattery && IsQuotaWidget(element)) || (!selfBattery && IsBatteryWidget(element))) return element;
                }
            }
        } catch (...) { }
        return nullptr;
    }
    static double ElementWidth(Element const& element) noexcept {
        try {
            const double width = element.ActualWidth() > 0 ? element.ActualWidth() : element.Width();
            return std::isfinite(width) && width > 0 ? width : 0;
        } catch (...) { return 0; }
    }

    bool ResolvePosition(central_taskbar_geometry::Lane lane, double width, double& left) const noexcept {
        const int ownOffset = m_previewOffset >= 0 ? m_previewOffset : m_preferredOffset;
        auto peer = FindPeer();
        if (!peer) {
            left = central_taskbar_geometry::DesiredLeft(lane, width, ownOffset);
            return left >= lane.left && left + width <= lane.right + 0.01;
        }
        const double peerWidth = ElementWidth(peer);
        if (peerWidth <= 0) return false;
        central_taskbar_geometry::PairPlacement pair{};
        const int peerOffset = ElementOffset(peer);
        const bool ok = central_taskbar_geometry::ResolvePair(
            lane, IsBatteryWidget(m_widget) ? width : peerWidth,
            IsBatteryWidget(m_widget) ? ownOffset : peerOffset,
            IsQuotaWidget(m_widget) ? width : peerWidth,
            IsQuotaWidget(m_widget) ? ownOffset : peerOffset, pair);
        if (!ok) return false;
        left = IsBatteryWidget(m_widget) ? pair.batteryLeft : pair.quotaLeft;
        return true;
    }

    winrt::Windows::UI::Xaml::Controls::Grid m_root{nullptr};
    winrt::Windows::UI::Xaml::Controls::Canvas m_host{nullptr};
    Element m_taskbarFrame{nullptr}, m_trayFrame{nullptr}, m_repeater{nullptr}, m_widget{nullptr};
    winrt::event_token m_rootToken{}, m_taskbarToken{}, m_trayToken{}, m_repeaterToken{};
    winrt::Windows::UI::Xaml::Thickness m_originalMargin{};
    winrt::Windows::UI::Xaml::HorizontalAlignment m_originalHorizontal{};
    winrt::Windows::UI::Xaml::VerticalAlignment m_originalVertical{};
    winrt::Windows::UI::Xaml::Visibility m_originalVisibility{winrt::Windows::UI::Xaml::Visibility::Visible};
    winrt::Windows::Foundation::IInspectable m_originalTag{nullptr};
    double m_originalLeft = 0, m_originalTop = 0;
    std::int32_t m_preferredOffset = central_taskbar_geometry::kDefaultOffset;
    std::int32_t m_previewOffset = -1;
    bool m_busy = false;
};
