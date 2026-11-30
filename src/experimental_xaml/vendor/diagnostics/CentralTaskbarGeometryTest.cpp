#include "../taskbar-xaml-vm/CentralTaskbarGeometry.h"

#include <cmath>
#include <cstdio>

#define CHECK(condition) do { \
    if (!(condition)) { std::fprintf(stderr, "FAIL line %d: %s\n", __LINE__, #condition); return __LINE__; } \
} while (false)

using namespace central_taskbar_geometry;

int main() {
    PairPlacement p{};
    Lane lane{};
    CHECK(CorridorBetween({0.0, 539.0}, {1553.0, 1920.0}, 1920.0, lane));
    CHECK(lane.left == 539.0 && lane.right == 1553.0);
    CHECK(CorridorBetween({0.0, 1000.0}, {1553.0, 1920.0}, 1920.0, lane));
    CHECK(lane.left == 1000.0 && lane.right == 1553.0);
    CHECK(CorridorBetween({1553.0, 1920.0}, {0.0, 539.0}, 1920.0, lane));
    CHECK(lane.left == 539.0 && lane.right == 1553.0);
    CHECK(!CorridorBetween({0.0, 1000.0}, {999.0, 1920.0}, 1920.0, lane));
    lane = {500.0, 1500.0};

    CHECK(ResolvePair(lane, 120.0, 2048, 120.0, 2048, p));
    CHECK(p.batteryLeft < p.quotaLeft);
    CHECK(std::abs((p.batteryLeft + 120.0) - p.quotaLeft) < 0.01);

    CHECK(ResolvePair(lane, 120.0, 1024, 120.0, 3072, p));
    CHECK(std::abs(p.batteryLeft - DesiredLeft(lane, 120.0, 1024)) < 0.01);
    CHECK(std::abs(p.quotaLeft - DesiredLeft(lane, 120.0, 3072)) < 0.01);

    CHECK(ResolvePair(lane, 120.0, 3072, 120.0, 1024, p));
    CHECK(p.quotaLeft < p.batteryLeft);
    CHECK(p.quotaLeft + 120.0 <= p.batteryLeft + 0.01);

    CHECK(!ResolvePair({500.0, 700.0}, 120.0, 2048, 120.0, 2048, p));
    CHECK(ResolvePair(lane, 120.0, 0, 120.0, kOffsetMax, p));
    CHECK(p.batteryLeft == 500.0 && p.quotaLeft == 1380.0);
    CHECK(ResolvePair({1000.0, 1300.0}, 120.0, 2048, 120.0, 2048, p));
    CHECK(std::abs(p.batteryLeft - 1030.0) < 0.1 && std::abs(p.quotaLeft - 1150.0) < 0.1);
    CHECK(!ResolvePair({1000.0, 1239.0}, 120.0, 2048, 120.0, 2048, p));
    CHECK(DesiredLeft({539.0, 1553.0}, 120.0, 1024) <
           DesiredLeft({1000.0, 1553.0}, 120.0, 1024));

    std::vector<PlacementInput> modules{{0, 11, 80.0, 2048}, {0, 12, 80.0, 2048},
                                        {1, 21, 80.0, 2048}, {1, 22, 80.0, 2048}};
    std::vector<PlacementOutput> output;
    CHECK(ResolvePlacements({500.0, 1000.0}, modules, output));
    CHECK(output.size() == 4);
    CHECK(std::abs(output[0].left - 590.0) < 0.1 &&
          std::abs(output[3].left + 80.0 - 910.0) < 0.1);
    for (std::size_t i = 1; i < output.size(); ++i)
        CHECK(output[i - 1].left + 80.0 <= output[i].left + 0.01);
    CHECK(output[0].key == 11 && output[1].key == 12);
    CHECK(output[2].key == (0x8000000000000000ULL | 21) &&
          output[3].key == (0x8000000000000000ULL | 22));
    modules[0].offset = 0;
    modules[1].offset = 4095;
    modules[2].offset = 1024;
    modules[3].offset = 3072;
    CHECK(ResolvePlacements({500.0, 1000.0}, modules, output));
    CHECK(output.size() == 4);
    for (std::size_t i = 1; i < output.size(); ++i)
        CHECK(output[i - 1].left + 80.0 <= output[i].left + 0.01);
    CHECK(!ResolvePlacements({500.0, 799.0}, modules, output));
    return 0;
}
