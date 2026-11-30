#pragma once

#include "CentralTaskbarGeometry.h"

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Media.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <string>
#include <vector>

// Transparent overlays occupy only the measured gap after native taskbar buttons.
// No native button, ItemsRepeater, tray column, or native margin is modified.
class CentralTaskbarSlot {
public:
    using Element = winrt::Windows::UI::Xaml::FrameworkElement;
    using Grid = winrt::Windows::UI::Xaml::Controls::Grid;
    using Canvas = winrt::Windows::UI::Xaml::Controls::Canvas;

    bool Insert(Grid const& rootContent, Element const& taskbarFrame, Element const& trayFrame,
                Element const& repeater, Element const& widget, std::int32_t preferredOffset) noexcept {
        try {
            return InsertMembers(rootContent, taskbarFrame, trayFrame, repeater,
                                 std::vector<Element>{widget}, std::vector<std::int32_t>{preferredOffset});
        } catch (...) { return false; }
    }

    bool InsertMembers(Grid const& rootContent, Element const& taskbarFrame, Element const& trayFrame,
                       Element const& repeater, std::vector<Element> const& members,
                       std::vector<std::int32_t> const& preferredOffsets) noexcept {
        using namespace winrt::Windows::UI::Xaml;
        using namespace winrt::Windows::UI::Xaml::Controls;
        using namespace winrt::Windows::UI::Xaml::Media;
        if (IsAttached() || !rootContent || !taskbarFrame || !trayFrame || !repeater || members.empty() ||
            members.size() != preferredOffsets.size() ||
            VisualTreeHelper::GetParent(taskbarFrame) != rootContent ||
            !IsDescendant(rootContent, trayFrame)) return false;
        try {
            m_root = rootContent;
            m_taskbarFrame = taskbarFrame;
            m_trayFrame = trayFrame;
            m_repeater = repeater;
            m_members = members;
            m_preferredOffsets.reserve(members.size());
            m_previewOffsets.assign(members.size(), -1);
            m_originals.reserve(members.size());

            m_host = Canvas();
            const bool battery = IsBatteryWidget(members.front());
            m_host.Name(battery ? L"BatteryHubCentralOverlay" : L"QuotaHubCentralOverlay");
            m_host.Background(nullptr);
            m_host.IsHitTestVisible(true);
            m_host.HorizontalAlignment(HorizontalAlignment::Stretch);
            m_host.VerticalAlignment(VerticalAlignment::Stretch);
            Grid::SetRow(m_host, 0);
            Grid::SetColumn(m_host, 0);
            Grid::SetRowSpan(m_host, (std::max)(1u, rootContent.RowDefinitions().Size()));
            Grid::SetColumnSpan(m_host, (std::max)(1u, rootContent.ColumnDefinitions().Size()));

            for (std::size_t i = 0; i < members.size(); ++i) {
                auto const& member = members[i];
                if (!member || (!IsBatteryWidget(member) && !IsQuotaWidget(member))) { (void)Remove(); return false; }
                for (std::size_t j = 0; j < i; ++j) if (members[j] == member) { (void)Remove(); return false; }
                m_originals.push_back({member, member.Margin(), member.HorizontalAlignment(), member.VerticalAlignment(),
                                       member.Visibility(), member.Tag(), Canvas::GetLeft(member), Canvas::GetTop(member)});
                const auto offset = NormalizeOffset(preferredOffsets[i]);
                m_preferredOffsets.push_back(offset);
                member.HorizontalAlignment(HorizontalAlignment::Left);
                member.VerticalAlignment(VerticalAlignment::Top);
                member.Margin(Thickness{});
                member.Tag(winrt::box_value<std::int32_t>(offset));
                Canvas::SetLeft(member, 0);
                Canvas::SetTop(member, 0);
                m_host.Children().Append(member);
            }
            m_root.Children().Append(m_host);

            m_rootToken = m_root.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_taskbarToken = m_taskbarFrame.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_trayToken = m_trayFrame.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            m_repeaterToken = m_repeater.LayoutUpdated([this](auto const&, auto const&) { if (!m_busy) (void)Reflow(); });
            if (Reflow()) return true;
        } catch (...) { }
        (void)Remove();
        return false;
    }

    bool IsAttached() const noexcept { return m_host && !m_members.empty(); }
    std::int32_t Gap() const noexcept { return m_previewOffsets.empty() || m_previewOffsets[0] < 0
        ? (m_preferredOffsets.empty() ? -1 : m_preferredOffsets[0]) : m_previewOffsets[0]; }

    void SetPreferredGap(std::int32_t offset) noexcept {
        if (m_preferredOffsets.empty()) return;
        m_preferredOffsets[0] = NormalizeOffset(offset);
        m_previewOffsets[0] = -1;
        try { m_members[0].Tag(winrt::box_value<std::int32_t>(m_preferredOffsets[0])); } catch (...) { }
        (void)Reflow();
    }

    std::int32_t PreviewAt(double xInWidget) noexcept { return PreviewAtMember(0, xInWidget); }

    std::int32_t PreviewAtMember(std::size_t member, double xInMember) noexcept {
        if (member >= m_members.size() || !m_root) return -1;
        try {
            const auto origin = m_members[member].TransformToVisual(m_root).TransformPoint({0, 0});
            return PreviewAtRootX(member, origin.X + xInMember);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRepeaterX(double x) noexcept { return PreviewAtRepeaterX(0, x); }

    std::int32_t PreviewAtRepeaterX(std::size_t member, double x) noexcept {
        if (member >= m_members.size() || !m_repeater || !m_root) return -1;
        try {
            const auto point = m_repeater.TransformToVisual(m_root).TransformPoint({static_cast<float>(x), 0});
            return PreviewAtRootX(member, point.X);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRootX(std::size_t member, double pointerX) noexcept {
        if (member >= m_members.size() || !std::isfinite(pointerX)) return -1;
        central_taskbar_geometry::Lane lane{};
        double width = 0;
        if (!ReadLane(lane) || !ElementSize(m_members[member], width, nullptr) || lane.right - lane.left < width) return -1;
        const double travel = lane.right - lane.left - width;
        const double left = (std::clamp)(pointerX - width / 2.0, lane.left, lane.left + travel);
        m_previewOffsets[member] = travel <= 0.01 ? central_taskbar_geometry::kDefaultOffset :
            static_cast<std::int32_t>(std::lround((left - lane.left) * central_taskbar_geometry::kOffsetMax / travel));
        m_previewOffsets[member] = NormalizeOffset(m_previewOffsets[member]);
        try { m_members[member].Tag(winrt::box_value<std::int32_t>(m_previewOffsets[member])); } catch (...) { }
        (void)Reflow();
        return m_previewOffsets[member];
    }

    std::int32_t CommitPreview() noexcept { return CommitPreview(0); }
    std::int32_t CommitPreview(std::size_t member) noexcept {
        if (member >= m_members.size()) return -1;
        if (m_previewOffsets[member] >= 0) m_preferredOffsets[member] = m_previewOffsets[member];
        m_previewOffsets[member] = -1;
        try { m_members[member].Tag(winrt::box_value<std::int32_t>(m_preferredOffsets[member])); } catch (...) { }
        (void)Reflow();
        return m_preferredOffsets[member];
    }

    void CancelPreview() noexcept { CancelPreview(0); }
    void CancelPreview(std::size_t member) noexcept {
        if (member >= m_members.size()) return;
        m_previewOffsets[member] = -1;
        try { m_members[member].Tag(winrt::box_value<std::int32_t>(m_preferredOffsets[member])); } catch (...) { }
        (void)Reflow();
    }

    bool Reflow() noexcept {
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (m_busy || !IsAttached() || !m_root) return false;
        m_busy = true;
        bool ok = false;
        try {
            central_taskbar_geometry::Lane lane{};
            std::vector<ActiveMember> active;
            std::vector<central_taskbar_geometry::PlacementInput> requests;
            std::vector<central_taskbar_geometry::PlacementOutput> placements;
            if (ReadLane(lane) && CollectActiveMembers(active, requests) &&
                central_taskbar_geometry::ResolvePlacements(lane, requests, placements)) {
                const double topFor = (std::max)(0.0, m_root.ActualHeight());
                for (auto const& item : active) {
                    const auto placement = std::find_if(placements.begin(), placements.end(),
                        [&item](auto const& p) { return p.key == item.placementKey; });
                    if (placement == placements.end()) continue;
                    if (item.own) {
                        const double top = (std::max)(0.0, (topFor - item.height) / 2.0);
                        if (std::abs(Canvas::GetLeft(item.element) - placement->left) > 0.25)
                            Canvas::SetLeft(item.element, placement->left);
                        if (std::abs(Canvas::GetTop(item.element) - top) > 0.25) Canvas::SetTop(item.element, top);
                        item.element.Visibility(winrt::Windows::UI::Xaml::Visibility::Visible);
                    }
                }
                ok = true;
            }
            if (!ok) for (auto const& member : m_members)
                member.Visibility(winrt::Windows::UI::Xaml::Visibility::Collapsed);
        } catch (...) {
            for (auto const& member : m_members) try { member.Visibility(winrt::Windows::UI::Xaml::Visibility::Collapsed); } catch (...) { }
        }
        m_busy = false;
        return ok;
    }

    bool Remove() noexcept {
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (!m_host && m_members.empty()) return true;
        bool ok = true;
        try {
            if (m_root && m_rootToken.value) m_root.LayoutUpdated(m_rootToken);
            if (m_taskbarFrame && m_taskbarToken.value) m_taskbarFrame.LayoutUpdated(m_taskbarToken);
            if (m_trayFrame && m_trayToken.value) m_trayFrame.LayoutUpdated(m_trayToken);
            if (m_repeater && m_repeaterToken.value) m_repeater.LayoutUpdated(m_repeaterToken);
            m_rootToken = {}; m_taskbarToken = {}; m_trayToken = {}; m_repeaterToken = {};
            for (auto const& original : m_originals) {
                std::uint32_t index = 0;
                if (m_host.Children().IndexOf(original.element, index)) m_host.Children().RemoveAt(index);
            }
            if (m_root && m_host) {
                std::uint32_t index = 0;
                if (m_root.Children().IndexOf(m_host, index)) m_root.Children().RemoveAt(index);
            }
            for (auto const& original : m_originals) {
                original.element.Margin(original.margin);
                original.element.HorizontalAlignment(original.horizontal);
                original.element.VerticalAlignment(original.vertical);
                original.element.Visibility(original.visibility);
                original.element.Tag(original.tag);
                Canvas::SetLeft(original.element, original.left);
                Canvas::SetTop(original.element, original.top);
            }
        } catch (...) { ok = false; }
        m_members.clear(); m_originals.clear(); m_preferredOffsets.clear(); m_previewOffsets.clear();
        m_host = nullptr; m_root = nullptr; m_taskbarFrame = nullptr; m_trayFrame = nullptr; m_repeater = nullptr;
        return ok;
    }

private:
    static bool IsDescendant(Element const& root, Element const& candidate) noexcept {
        using namespace winrt::Windows::UI::Xaml::Media;
        if (!root || !candidate) return false;
        try {
            winrt::Windows::UI::Xaml::DependencyObject current = candidate;
            for (unsigned int depth = 0; depth < 64 && current; ++depth) {
                if (current == root) return true;
                current = VisualTreeHelper::GetParent(current);
            }
        } catch (...) { }
        return false;
    }

    struct Original {
        Element element{nullptr};
        winrt::Windows::UI::Xaml::Thickness margin{};
        winrt::Windows::UI::Xaml::HorizontalAlignment horizontal{};
        winrt::Windows::UI::Xaml::VerticalAlignment vertical{};
        winrt::Windows::UI::Xaml::Visibility visibility{winrt::Windows::UI::Xaml::Visibility::Visible};
        winrt::Windows::Foundation::IInspectable tag{nullptr};
        double left = 0, top = 0;
    };
    struct ActiveMember {
        Element element{nullptr};
        std::uint64_t placementKey = 0;
        double width = 0, height = 0;
        bool own = false;
    };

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

    static bool ElementSize(Element const& element, double& width, double* height) noexcept {
        if (!element) return false;
        try {
            width = element.ActualWidth() > 0 ? element.ActualWidth() : element.Width();
            if (height) *height = element.ActualHeight() > 0 ? element.ActualHeight() : element.Height();
            return std::isfinite(width) && width > 0 && (!height || (std::isfinite(*height) && *height > 0));
        } catch (...) { return false; }
    }

    static std::wstring Name(Element const& element) noexcept {
        try { return std::wstring(element.Name().c_str()); } catch (...) { return {}; }
    }
    static bool IsBatteryWidget(Element const& element) noexcept {
        const auto name = Name(element);
        return name == L"BatteryHubTaskbarPrototype" || name.rfind(L"BatteryHubModule_", 0) == 0;
    }
    static bool IsQuotaWidget(Element const& element) noexcept {
        const auto name = Name(element);
        return name == L"QuotaHubTaskbarPrototype" || name.rfind(L"QuotaHubModule_", 0) == 0;
    }
    static int Owner(Element const& element) noexcept { return IsBatteryWidget(element) ? 0 : 1; }
    static std::uint64_t MemberKey(Element const& element) noexcept {
        const auto name = Name(element);
        const auto prefix = IsBatteryWidget(element) ? std::wstring(L"BatteryHubModule_") : std::wstring(L"QuotaHubModule_");
        if (name.rfind(prefix, 0) != 0) return 0;
        try { return std::stoull(name.substr(prefix.size()), nullptr, 16); } catch (...) { return 0; }
    }
    static std::int32_t ElementOffset(Element const& element) noexcept {
        try { if (element.Tag()) return NormalizeOffset(winrt::unbox_value<std::int32_t>(element.Tag())); }
        catch (...) { }
        return central_taskbar_geometry::kDefaultOffset;
    }
    static std::uint64_t PlacementKey(Element const& element) noexcept {
        return (static_cast<std::uint64_t>(Owner(element)) << 63) | (MemberKey(element) & 0x7fffffffffffffffULL);
    }

    bool CollectActiveMembers(std::vector<ActiveMember>& active,
                              std::vector<central_taskbar_geometry::PlacementInput>& requests) const {
        using namespace winrt::Windows::UI::Xaml::Media;
        if (!m_root || !m_host) return false;
        for (auto const& child : m_root.Children()) {
            auto host = child.try_as<Canvas>();
            if (!host) continue;
            const bool ownHost = host == m_host;
            for (auto const& raw : host.Children()) {
                auto element = raw.try_as<Element>();
                if (!element || (!IsBatteryWidget(element) && !IsQuotaWidget(element))) continue;
                if (!ownHost && element.Visibility() != winrt::Windows::UI::Xaml::Visibility::Visible) continue;
                double width = 0, height = 0;
                if (!ElementSize(element, width, &height)) return false;
                const auto key = PlacementKey(element);
                auto offset = ElementOffset(element);
                if (ownHost) {
                    const auto own = std::find(m_members.begin(), m_members.end(), element);
                    if (own == m_members.end()) continue;
                    const auto index = static_cast<std::size_t>(own - m_members.begin());
                    if (m_previewOffsets[index] >= 0) offset = m_previewOffsets[index];
                }
                active.push_back({element, key, width, height, ownHost});
                requests.push_back({Owner(element), MemberKey(element), width, offset});
            }
        }
        return !active.empty() && active.size() == requests.size();
    }

    winrt::Windows::UI::Xaml::Controls::Grid m_root{nullptr};
    Canvas m_host{nullptr};
    Element m_taskbarFrame{nullptr}, m_trayFrame{nullptr}, m_repeater{nullptr};
    std::vector<Element> m_members;
    std::vector<Original> m_originals;
    std::vector<std::int32_t> m_preferredOffsets, m_previewOffsets;
    winrt::event_token m_rootToken{}, m_taskbarToken{}, m_trayToken{}, m_repeaterToken{};
    bool m_busy = false;
};
