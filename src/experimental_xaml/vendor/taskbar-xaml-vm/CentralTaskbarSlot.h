#pragma once

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Media.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

// Reserves the widget's exact width in the live ItemsRepeater layout by extending one generated
// task button's trailing margin. The widget occupies that margin; native app items keep their source.
class CentralTaskbarSlot {
public:
    bool Insert(winrt::Windows::UI::Xaml::Controls::Grid const& rootGrid,
                winrt::Windows::UI::Xaml::FrameworkElement const& repeater,
                winrt::Windows::UI::Xaml::FrameworkElement const& widget,
                std::int32_t preferredGap) noexcept {
        using namespace winrt::Windows::UI::Xaml;
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (m_widget || !rootGrid || rootGrid.Name() != L"RootGrid" || !repeater ||
            repeater.Name() != L"TaskbarFrameRepeater" || !widget) return false;
        try {
            m_rootGrid = rootGrid;
            m_repeater = repeater;
            m_widget = widget;
            m_preferredGap = preferredGap;
            Grid::SetRow(m_widget, Grid::GetRow(m_repeater));
            Grid::SetColumn(m_widget, Grid::GetColumn(m_repeater));
            Grid::SetRowSpan(m_widget, Grid::GetRowSpan(m_repeater));
            Grid::SetColumnSpan(m_widget, Grid::GetColumnSpan(m_repeater));
            m_widget.HorizontalAlignment(HorizontalAlignment::Left);
            m_widget.VerticalAlignment(VerticalAlignment::Center);
            rootGrid.Children().Append(m_widget);
            m_layoutToken = m_repeater.LayoutUpdated([this](auto const&, auto const&) {
                if (!m_busy) (void)Reflow();
            });
            return Reflow();
        } catch (...) {
            Remove();
            return false;
        }
    }

    bool IsAttached() const noexcept { return static_cast<bool>(m_widget); }
    std::int32_t Gap() const noexcept { return m_previewGap >= 0 ? m_previewGap : m_gap; }
    void SetPreferredGap(std::int32_t gap) noexcept {
        if (m_preferredGap == gap) return;
        m_preferredGap = gap;
        m_previewGap = -1;
        (void)Reflow();
    }

    std::int32_t PreviewAt(double xInWidget) noexcept {
        if (!m_widget || !m_repeater) return -1;
        try {
            const auto x = m_widget.TransformToVisual(m_rootGrid).TransformPoint(
                {static_cast<float>(xInWidget), 0.0f}).X;
            return PreviewAtRootX(x);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRepeaterX(double x) noexcept {
        if (!m_repeater) return -1;
        try {
            const auto buttons = Buttons();
            if (buttons.empty()) return -1;
            const auto point = m_repeater.TransformToVisual(m_rootGrid).TransformPoint({static_cast<float>(x), 0.0f});
            return PreviewAtRootX(point.X);
        } catch (...) { return -1; }
    }

    std::int32_t PreviewAtRootX(double x) noexcept {
        if (!m_repeater || !m_rootGrid) return -1;
        try {
            const auto buttons = Buttons();
            if (buttons.empty()) return -1;
            const bool rtl = m_repeater.FlowDirection() == winrt::Windows::UI::Xaml::FlowDirection::RightToLeft;
            std::int32_t gap = 0;
            for (auto const& button : buttons) {
                const auto p = button.TransformToVisual(m_rootGrid).TransformPoint({0, 0});
                const double center = p.X + button.ActualWidth() / 2.0;
                if (rtl ? x > center : x < center) break;
                ++gap;
            }
            m_previewGap = gap;
            (void)Reflow();
            return gap;
        } catch (...) { return -1; }
    }

    std::int32_t CommitPreview() noexcept {
        if (m_previewGap >= 0) m_preferredGap = m_previewGap;
        m_previewGap = -1;
        (void)Reflow();
        return m_gap;
    }

    void CancelPreview() noexcept {
        m_previewGap = -1;
        (void)Reflow();
    }

    bool Reflow() noexcept {
        using namespace winrt::Windows::UI::Xaml;
        using namespace winrt::Windows::UI::Xaml::Controls;
        if (m_busy || !m_rootGrid || !m_repeater || !m_widget) return false;
        m_busy = true;
        bool ok = false;
        try {
            const auto buttons = Buttons();
            const double width = m_widget.ActualWidth() > 0 ? m_widget.ActualWidth() : m_widget.Width();
            if (!std::isfinite(width) || width <= 0 || m_rootGrid.ActualWidth() <= 0) {
                RestoreReservation();
                m_widget.Visibility(Visibility::Collapsed);
            } else if (m_previewGap < 0 && m_preferredGap < 0) {
                const auto peer = PeerWidget();
                const double peerWidth = peer ? (peer.ActualWidth() > 0 ? peer.ActualWidth() : peer.Width()) : 0.0;
                const bool paired = peer && std::isfinite(peerWidth) && peerWidth > 0;
                const bool selfBattery = IsBatteryWidget(m_widget);
                const double groupWidth = width + (paired ? peerWidth : 0.0);
                const double groupLeft = (m_rootGrid.ActualWidth() - groupWidth) / 2.0;
                const double left = paired && !selfBattery ? groupLeft + peerWidth : groupLeft;
                const double reservationWidth = paired && selfBattery ? groupWidth : width;
                if (left < 0 || left + width > m_rootGrid.ActualWidth()) {
                    RestoreReservation();
                    m_widget.Visibility(Visibility::Collapsed);
                } else {
                    m_widget.Visibility(Visibility::Visible);
                    const bool rtl = m_repeater.FlowDirection() == FlowDirection::RightToLeft;
                    if (paired && !selfBattery) {
                        // BatteryHub owns the one shared task-button reservation. QuotaHub
                        // still positions its own surface from measured peer geometry.
                        RestoreReservation();
                    } else if (!rtl && !buttons.empty()) {
                        std::int32_t gap = static_cast<std::int32_t>(buttons.size());
                        double displacedFrom = 0;
                        const auto reservedIndex = std::find(buttons.begin(), buttons.end(), m_reservedButton);
                        for (std::size_t i = 0; i < buttons.size(); ++i) {
                            auto const& button = buttons[i];
                            const double x = button.TransformToVisual(m_rootGrid).TransformPoint({0, 0}).X;
                            const bool afterReservation = m_reservedButton && m_reservedGap >= 0 &&
                                reservedIndex != buttons.end() && (m_reservedGap == 0
                                    ? static_cast<std::size_t>(reservedIndex - buttons.begin()) <= i
                                    : static_cast<std::size_t>(reservedIndex - buttons.begin()) < i);
                            const double naturalX = x - (afterReservation ? m_reservationAdded : 0);
                            if (naturalX + button.ActualWidth() > left) {
                                gap = static_cast<std::int32_t>(i);
                                displacedFrom = naturalX;
                                break;
                            }
                        }
                        if (gap < static_cast<std::int32_t>(buttons.size())) {
                            auto anchor = buttons[gap == 0 ? 0 : gap - 1];
                            const double added = groupLeft + reservationWidth - displacedFrom;
                            if (added > 0 && (m_reservedButton != anchor || m_reservedGap != gap ||
                                std::abs(m_reservationAdded - added) > 0.25 || !ReservationMatches(anchor))) {
                                if (m_reservedButton != anchor || m_reservedGap != gap) RestoreReservation();
                                if (!m_reservedButton) {
                                    m_reservedButton = anchor;
                                    m_originalMargin = anchor.Margin();
                                    m_reservedGap = gap;
                                } else if (!ReservationMatches(anchor)) {
                                    // Rebase after the peer relinquishes its previous single-widget
                                    // reservation during a live join/leave transition.
                                    m_originalMargin = anchor.Margin();
                                }
                                auto margin = m_originalMargin;
                                if (gap == 0) margin.Left += added;
                                else margin.Right += added;
                                anchor.Margin(margin);
                                m_reservedWidth = width;
                                m_reservationAdded = added;
                            }
                            m_gap = gap;
                        } else {
                            RestoreReservation();
                            m_gap = static_cast<std::int32_t>(buttons.size());
                        }
                    } else {
                        RestoreReservation();
                        m_gap = buttons.empty() ? 0 : static_cast<std::int32_t>(buttons.size() / 2);
                    }
                    const auto current = m_widget.Margin();
                    if (std::abs(current.Left - left) > 0.25 || current.Top != 0 || current.Right != 0 || current.Bottom != 0)
                        m_widget.Margin(Thickness{left, 0, 0, 0});
                    ok = true;
                }
            } else if (buttons.empty() || m_repeater.ActualWidth() <= 0) {
                RestoreReservation();
                m_widget.Visibility(Visibility::Collapsed);
            } else {
                m_widget.Visibility(Visibility::Visible);
                const auto requested = m_previewGap >= 0 ? m_previewGap : m_preferredGap;
                const auto gap = requested < 0
                    ? static_cast<std::int32_t>(buttons.size() / 2)
                    : (std::min)(requested, static_cast<std::int32_t>(buttons.size()));
                auto anchor = buttons[gap == 0 ? 0 : gap - 1];
                const bool rtl = m_repeater.FlowDirection() == FlowDirection::RightToLeft;

                if (m_reservedButton != anchor || m_reservedGap != gap || std::abs(m_reservedWidth - width) > 0.01) {
                    RestoreReservation();
                    m_reservedButton = anchor;
                    m_reservedGap = gap;
                    m_originalMargin = anchor.Margin();
                    m_reservedWidth = width;
                    auto margin = m_originalMargin;
                    if (gap == 0) {
                        if (rtl) margin.Right += width;
                        else margin.Left += width;
                    } else {
                        if (rtl) margin.Left += width;
                        else margin.Right += width;
                    }
                    anchor.Margin(margin);
                }

                const auto p = anchor.TransformToVisual(m_rootGrid).TransformPoint({0, 0});
                const auto taskPoint = anchor.TransformToVisual(m_repeater).TransformPoint({0, 0});
                const double left = gap == 0
                    ? (rtl ? p.X + anchor.ActualWidth() + m_originalMargin.Right : p.X - m_originalMargin.Left - width)
                    : (rtl ? p.X - m_originalMargin.Left - width : p.X + anchor.ActualWidth() + m_originalMargin.Right);
                const double taskLeft = gap == 0
                    ? (rtl ? taskPoint.X + anchor.ActualWidth() + m_originalMargin.Right : taskPoint.X - m_originalMargin.Left - width)
                    : (rtl ? taskPoint.X - m_originalMargin.Left - width : taskPoint.X + anchor.ActualWidth() + m_originalMargin.Right);
                if (left < 0 || taskLeft < 0 || taskLeft + width > m_repeater.ActualWidth() + 1.0) {
                    RestoreReservation();
                    m_widget.Visibility(Visibility::Collapsed);
                } else {
                    m_gap = gap;
                    const auto current = m_widget.Margin();
                    if (std::abs(current.Left - left) > 0.25 || current.Top != 0 || current.Right != 0 || current.Bottom != 0)
                        m_widget.Margin(Thickness{left, 0, 0, 0});
                    ok = true;
                }
            }
        } catch (...) {
            RestoreReservation();
            try { m_widget.Visibility(Visibility::Collapsed); } catch (...) { }
        }
        m_busy = false;
        return ok;
    }

    bool Remove() noexcept {
        if (!m_widget) return true;
        bool ok = true;
        try {
            using namespace winrt::Windows::UI::Xaml::Media;
            if (m_repeater && m_layoutToken.value) m_repeater.LayoutUpdated(m_layoutToken);
            m_layoutToken = {};
            RestoreReservation();
            auto parent = VisualTreeHelper::GetParent(m_widget);
            if (auto grid = parent.try_as<winrt::Windows::UI::Xaml::Controls::Grid>()) {
                std::uint32_t index = 0;
                if (grid.Children().IndexOf(m_widget, index)) grid.Children().RemoveAt(index);
            } else if (auto stack = parent.try_as<winrt::Windows::UI::Xaml::Controls::StackPanel>()) {
                std::uint32_t index = 0;
                if (stack.Children().IndexOf(m_widget, index)) stack.Children().RemoveAt(index);
            }
        } catch (...) { ok = false; }
        m_widget = nullptr;
        m_repeater = nullptr;
        m_rootGrid = nullptr;
        m_gap = -1;
        m_previewGap = -1;
        return ok;
    }

private:
    static bool IsBatteryWidget(winrt::Windows::UI::Xaml::FrameworkElement const& element) noexcept {
        try {
            const auto name = element.Name();
            return name == L"BatteryHubTaskbarPrototype" || name == L"BatteryHubCentralIndividual";
        } catch (...) { return false; }
    }
    static bool IsQuotaWidget(winrt::Windows::UI::Xaml::FrameworkElement const& element) noexcept {
        try {
            const auto name = element.Name();
            return name == L"QuotaHubTaskbarPrototype" || name == L"QuotaHubCentralIndividual";
        } catch (...) { return false; }
    }
    winrt::Windows::UI::Xaml::FrameworkElement PeerWidget() const noexcept {
        using namespace winrt::Windows::UI::Xaml;
        FrameworkElement peer{ nullptr };
        try {
            if (!m_rootGrid) return peer;
            const bool selfBattery = IsBatteryWidget(m_widget);
            for (auto const& child : m_rootGrid.Children()) {
                auto element = child.try_as<FrameworkElement>();
                if (!element || element == m_widget || element.Visibility() != Visibility::Visible) continue;
                if ((selfBattery && IsQuotaWidget(element)) || (!selfBattery && IsBatteryWidget(element))) {
                    peer = element;
                    break;
                }
            }
        } catch (...) { return nullptr; }
        return peer;
    }
    bool ReservationMatches(winrt::Windows::UI::Xaml::FrameworkElement const& anchor) const noexcept {
        if (!m_reservedButton || m_reservedButton != anchor) return false;
        try {
            const auto actual = anchor.Margin();
            const auto expectedLeft = m_originalMargin.Left + (m_reservedGap == 0 ? m_reservationAdded : 0.0);
            const auto expectedRight = m_originalMargin.Right + (m_reservedGap == 0 ? 0.0 : m_reservationAdded);
            return std::abs(actual.Left - expectedLeft) <= 0.25 && std::abs(actual.Right - expectedRight) <= 0.25;
        } catch (...) { return false; }
    }
    std::vector<winrt::Windows::UI::Xaml::FrameworkElement> Buttons() const {
        using namespace winrt::Windows::UI::Xaml::Media;
        std::vector<winrt::Windows::UI::Xaml::FrameworkElement> result;
        if (!m_repeater) return result;
        const auto count = VisualTreeHelper::GetChildrenCount(m_repeater);
        result.reserve(count);
        for (std::uint32_t i = 0; i < count; ++i) {
            auto child = VisualTreeHelper::GetChild(m_repeater, i);
            auto element = child.try_as<winrt::Windows::UI::Xaml::FrameworkElement>();
            if (element && winrt::get_class_name(child) == L"Taskbar.TaskListButton") result.push_back(element);
        }
        std::sort(result.begin(), result.end(), [this](auto const& a, auto const& b) {
            try {
                const auto ax = a.TransformToVisual(m_repeater).TransformPoint({0, 0}).X;
                const auto bx = b.TransformToVisual(m_repeater).TransformPoint({0, 0}).X;
                return m_repeater.FlowDirection() == winrt::Windows::UI::Xaml::FlowDirection::RightToLeft ? ax > bx : ax < bx;
            } catch (...) { return false; }
        });
        return result;
    }

    void RestoreReservation() noexcept {
        if (!m_reservedButton) return;
        try { m_reservedButton.Margin(m_originalMargin); } catch (...) { }
        m_reservedButton = nullptr;
        m_reservedWidth = 0;
        m_reservedGap = -1;
        m_reservationAdded = 0;
    }

    winrt::Windows::UI::Xaml::Controls::Grid m_rootGrid{nullptr};
    winrt::Windows::UI::Xaml::FrameworkElement m_repeater{nullptr};
    winrt::Windows::UI::Xaml::FrameworkElement m_widget{nullptr};
    winrt::Windows::UI::Xaml::FrameworkElement m_reservedButton{nullptr};
    winrt::Windows::UI::Xaml::Thickness m_originalMargin{};
    winrt::event_token m_layoutToken{};
    std::int32_t m_preferredGap = -1, m_gap = -1, m_previewGap = -1;
    std::int32_t m_reservedGap = -1;
    double m_reservedWidth = 0;
    double m_reservationAdded = 0;
    bool m_busy = false;
};
