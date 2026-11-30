#pragma once

#include <algorithm>
#include <cmath>

namespace central_taskbar_geometry {

constexpr int kOffsetMin = 0;
constexpr int kOffsetMax = 4095;
constexpr int kDefaultOffset = 2048;

struct Lane {
    double left = 0;
    double right = 0;
};

struct Bounds {
    double left = 0;
    double right = 0;
};

struct PairPlacement {
    double batteryLeft = 0;
    double quotaLeft = 0;
};

inline bool CorridorBetween(Bounds first, Bounds second, double rootWidth, Lane& lane) noexcept {
    if (!std::isfinite(first.left) || !std::isfinite(first.right) ||
        !std::isfinite(second.left) || !std::isfinite(second.right) ||
        !std::isfinite(rootWidth) || first.right <= first.left || second.right <= second.left || rootWidth <= 0)
        return false;
    if (first.right <= second.left) lane = { first.right, second.left };
    else if (second.right <= first.left) lane = { second.right, first.left };
    else return false;
    lane.left = (std::clamp)(lane.left, 0.0, rootWidth);
    lane.right = (std::clamp)(lane.right, 0.0, rootWidth);
    return lane.right > lane.left;
}

inline double ClampOffset(int value) noexcept {
    if (value < 0) value = kDefaultOffset;
    return static_cast<double>((std::clamp)(value, kOffsetMin, kOffsetMax)) / kOffsetMax;
}

inline double DesiredLeft(Lane lane, double width, int offset) noexcept {
    const double travel = lane.right - lane.left - width;
    return travel < 0 ? lane.left : lane.left + travel * ClampOffset(offset);
}

inline bool ResolvePair(Lane lane, double batteryWidth, int batteryOffset,
                        double quotaWidth, int quotaOffset,
                        PairPlacement& result) noexcept {
    if (!std::isfinite(lane.left) || !std::isfinite(lane.right) ||
        !std::isfinite(batteryWidth) || !std::isfinite(quotaWidth) ||
        batteryWidth <= 0 || quotaWidth <= 0 || lane.right <= lane.left ||
        lane.right - lane.left + 0.01 < batteryWidth + quotaWidth) return false;

    const double batteryMax = lane.right - batteryWidth;
    const double quotaMax = lane.right - quotaWidth;
    const double desiredBattery = (std::clamp)(DesiredLeft(lane, batteryWidth, batteryOffset), lane.left, batteryMax);
    const double desiredQuota = (std::clamp)(DesiredLeft(lane, quotaWidth, quotaOffset), lane.left, quotaMax);
    const bool batteryFirst = desiredBattery < desiredQuota ||
        (std::abs(desiredBattery - desiredQuota) <= 0.01);

    if (batteryFirst) {
        if (desiredBattery + batteryWidth <= desiredQuota + 0.01) {
            result = { desiredBattery, desiredQuota };
            return true;
        }
        const double maxFirst = lane.right - batteryWidth - quotaWidth;
        const double first = (std::clamp)(
            (desiredBattery + desiredQuota - batteryWidth) / 2.0, lane.left, maxFirst);
        result = { first, first + batteryWidth };
        return true;
    }

    if (desiredQuota + quotaWidth <= desiredBattery + 0.01) {
        result = { desiredBattery, desiredQuota };
        return true;
    }
    const double maxFirst = lane.right - quotaWidth - batteryWidth;
    const double first = (std::clamp)(
        (desiredQuota + desiredBattery - quotaWidth) / 2.0, lane.left, maxFirst);
    result = { first + quotaWidth, first };
    return true;
}

} // namespace central_taskbar_geometry
