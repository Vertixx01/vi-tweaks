#include "vitweaks_hooks.h"
#include <cassert>
#include <cstdio>
#include <cstring>
#include <vector>

namespace vitweaks {
// Stubs needed when compiling native_tests standalone
void IpcReadConfig(LiveVisualConfig& outCfg) { outCfg = DefaultVisualConfig(); }
} // namespace vitweaks

int main() {
    using namespace vitweaks;

    // 1. Validate IPC POD layout sizes match Rust
    static_assert(sizeof(LiveVisualConfig) == 136);
    static_assert(sizeof(LiveTelemetrySnapshot) == 128);
    auto cfg = DefaultVisualConfig();
    assert(cfg.magic == kVisualConfigMagic);
    assert(cfg.hdr_paper_white_nits == 203.0f);

    // 2. Validate FNV1a64 + DXBC chunk parser on synthetic DXBC container
    std::vector<uint8_t> fakeDxbc(128, 0);
    std::memcpy(fakeDxbc.data(), "DXBC", 4);
    uint32_t partCount = 1;
    std::memcpy(fakeDxbc.data() + 28, &partCount, 4);
    uint32_t partOff = 36;
    std::memcpy(fakeDxbc.data() + 32, &partOff, 4);
    std::memcpy(fakeDxbc.data() + 36, "ISG1", 4);
    uint32_t chunkSize = 16;
    std::memcpy(fakeDxbc.data() + 40, &chunkSize, 4);
    std::memcpy(fakeDxbc.data() + 44, "SV_Position01234", 16);

    uint64_t isg1 = 0, osg1 = 0;
    assert(CheckDxbcChunkHashes(fakeDxbc.data(), fakeDxbc.size(), isg1, osg1));
    assert(isg1 != 0);
    assert(osg1 == 0);

    // 3. Validate PerfOnPresent metrics without a swapchain
    LiveTelemetrySnapshot snap{};
    PerfOnPresent(nullptr, nullptr, 1920, 1080, false, false, snap);
    Sleep(16);
    PerfOnPresent(nullptr, nullptr, 1920, 1080, true, false, snap);
    assert(snap.magic == kTelemetryMagic);
    assert(snap.total_frames == 2);
    assert(snap.is_hdr10 == 1);
    assert(snap.frametime_ms >= 5.0f);
    assert(snap.ram_working_set_mb > 0.0f);

    std::printf("vitweaks_native_tests PASSED\n");
    return 0;
}
