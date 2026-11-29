#pragma once
#include <array>
#include <cstddef>
#include <cstdint>

// Taskbar-thread-only diagnostic sampling. Never use this to gate validation,
// rendering, IPC, or the safety heartbeat. Unhealthy states bypass sampling.
namespace quotahub::diagnostics {
template<std::size_t N> class StableDiagnosticGate {
public:
    using Key = std::array<std::uint64_t, N>;
    bool ShouldLog(const Key& key, std::uint64_t nowMs, bool stableSuccess) noexcept {
        if (!stableSuccess) { Reset(); return true; }
        if (!valid_ || key != key_ || nowMs < lastMs_ || nowMs - lastMs_ >= 60000) {
            key_ = key; lastMs_ = nowMs; valid_ = true; return true;
        }
        return false;
    }
    void Reset() noexcept { valid_ = false; }
private:
    Key key_{};
    std::uint64_t lastMs_ = 0;
    bool valid_ = false;
};
}
