#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <limits>
#include <vector>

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

struct PlacementInput {
    int owner = 0; // BatteryHub sorts before QuotaHub when desired anchors are equal.
    std::uint64_t key = 0;
    double width = 0;
    int offset = kDefaultOffset;
};

struct PlacementOutput {
    std::uint64_t key = 0;
    double left = 0;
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

inline bool ResolvePlacements(Lane lane, std::vector<PlacementInput> const& input,
                              std::vector<PlacementOutput>& output) {
    output.clear();
    if (!std::isfinite(lane.left) || !std::isfinite(lane.right) || lane.right <= lane.left || input.empty())
        return false;
    struct Candidate { PlacementInput request; double desired; };
    std::vector<Candidate> candidates;
    candidates.reserve(input.size());
    double totalWidth = 0;
    for (auto const& request : input) {
        if (!std::isfinite(request.width) || request.width <= 0) return false;
        totalWidth += request.width;
        if (!std::isfinite(totalWidth)) return false;
        candidates.push_back({request, DesiredLeft(lane, request.width, request.offset)});
    }
    if (totalWidth > lane.right - lane.left + 0.01) return false;
    std::sort(candidates.begin(), candidates.end(), [](Candidate const& a, Candidate const& b) {
        if (a.desired != b.desired) return a.desired < b.desired;
        if (a.request.owner != b.request.owner) return a.request.owner < b.request.owner;
        return a.request.key < b.request.key;
    });

    // Project requested positions onto the non-overlapping order while minimizing
    // total movement. Subtracting cumulative widths turns the constraint into
    // monotone positions; PAVA centers tied requests instead of pushing every
    // collision in the same direction.
    struct Block { std::size_t first, last; double sum; std::size_t count; };
    std::vector<Block> blocks;
    blocks.reserve(candidates.size());
    double precedingWidth = 0;
    for (std::size_t i = 0; i < candidates.size(); ++i) {
        blocks.push_back({i, i, candidates[i].desired - precedingWidth, 1});
        precedingWidth += candidates[i].request.width;
        while (blocks.size() > 1) {
            auto& previous = blocks[blocks.size() - 2];
            auto& current = blocks.back();
            if (previous.sum / previous.count <= current.sum / current.count) break;
            previous.last = current.last;
            previous.sum += current.sum;
            previous.count += current.count;
            blocks.pop_back();
        }
    }
    const double minStart = lane.left;
    const double maxStart = lane.right - totalWidth;
    if (maxStart < minStart - 0.01) return false;
    std::vector<double> positions(candidates.size());
    precedingWidth = 0;
    std::size_t blockIndex = 0;
    for (std::size_t i = 0; i < candidates.size(); ++i) {
        while (blockIndex + 1 < blocks.size() && i > blocks[blockIndex].last) ++blockIndex;
        const auto& block = blocks[blockIndex];
        const double start = (std::clamp)(block.sum / block.count, minStart, maxStart);
        positions[i] = start + precedingWidth;
        precedingWidth += candidates[i].request.width;
    }

    output.reserve(candidates.size());
    for (std::size_t i = 0; i < candidates.size(); ++i) {
        if (positions[i] < lane.left - 0.01 || positions[i] + candidates[i].request.width > lane.right + 0.01)
            return false;
        const auto key = (static_cast<std::uint64_t>(candidates[i].request.owner) << 63) |
            (candidates[i].request.key & 0x7fffffffffffffffULL);
        output.push_back({key, positions[i]});
    }
    return true;
}

inline bool ResolvePair(Lane lane, double batteryWidth, int batteryOffset,
                        double quotaWidth, int quotaOffset,
                        PairPlacement& result) {
    std::vector<PlacementInput> input{{0, 0, batteryWidth, batteryOffset}, {1, 1, quotaWidth, quotaOffset}};
    std::vector<PlacementOutput> output;
    if (!ResolvePlacements(lane, input, output)) return false;
    for (auto const& item : output) {
        if ((item.key >> 63) == 0) result.batteryLeft = item.left;
        else result.quotaLeft = item.left;
    }
    return true;
}

} // namespace central_taskbar_geometry
