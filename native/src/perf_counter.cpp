#include "vitweaks_hooks.h"
#include <psapi.h>
#include <algorithm>
#include <array>
#include <vector>

namespace vitweaks {

namespace {
constexpr size_t kRingCapacity = 1024;
std::array<float, kRingCapacity> g_frametimes{};
size_t g_ringHead = 0;
size_t g_ringCount = 0;
uint64_t g_totalFrames = 0;
uint64_t g_hitchCount = 0;
LARGE_INTEGER g_qpcFreq{};
LARGE_INTEGER g_lastQpc{};
bool g_perfInited = false;
} // namespace

void PerfOnPresent(IDXGISwapChain* swapChain, HWND hwnd, uint32_t width, uint32_t height,
                   bool isHdr10, bool isScRgb, LiveTelemetrySnapshot& outSnap) {
    if (!g_perfInited) {
        QueryPerformanceFrequency(&g_qpcFreq);
        QueryPerformanceCounter(&g_lastQpc);
        g_perfInited = true;
    }

    LARGE_INTEGER now{};
    QueryPerformanceCounter(&now);
    double dtMs = static_cast<double>(now.QuadPart - g_lastQpc.QuadPart) * 1000.0 /
                  static_cast<double>(g_qpcFreq.QuadPart);
    g_lastQpc = now;

    float ftMs = static_cast<float>(std::clamp(dtMs, 0.05, 2000.0));

    // Rolling avg for hitch detection (> 2.0x rolling average)
    double sumRecent = 0.0;
    size_t recentN = (std::min)(g_ringCount, static_cast<size_t>(120));
    for (size_t i = 0; i < recentN; ++i) {
        size_t idx = (g_ringHead + kRingCapacity - 1 - i) % kRingCapacity;
        sumRecent += g_frametimes[idx];
    }
    if (recentN >= 30) {
        double avgRecent = sumRecent / static_cast<double>(recentN);
        if (ftMs > avgRecent * 2.0 && ftMs > 20.0f) {
            ++g_hitchCount;
        }
    }

    g_frametimes[g_ringHead] = ftMs;
    g_ringHead = (g_ringHead + 1) % kRingCapacity;
    if (g_ringCount < kRingCapacity) ++g_ringCount;
    ++g_totalFrames;

    std::vector<float> sorted;
    sorted.reserve(g_ringCount);
    double totalSum = 0.0;
    for (size_t i = 0; i < g_ringCount; ++i) {
        float v = g_frametimes[i];
        sorted.push_back(v);
        totalSum += v;
    }
    std::sort(sorted.begin(), sorted.end());

    auto pct = [&](double p) -> float {
        if (sorted.empty()) return 0.0f;
        size_t idx = static_cast<size_t>((sorted.size() - 1) * p);
        return sorted[idx];
    };

    float avgFt = sorted.empty() ? 0.0f : static_cast<float>(totalSum / sorted.size());
    float p95 = pct(0.95);
    float p99 = pct(0.99);
    float p999 = pct(0.999);

    float vramUsedMb = 0.0f;
    float vramBudgetMb = 0.0f;
    float sharedVramMb = 0.0f;
    if (swapChain) {
        ID3D12Device* dev = nullptr;
        if (SUCCEEDED(swapChain->GetDevice(IID_PPV_ARGS(&dev))) && dev) {
            LUID luid = dev->GetAdapterLuid();
            IDXGIFactory4* fac = nullptr;
            if (SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&fac))) && fac) {
                IDXGIAdapter3* adapter3 = nullptr;
                if (SUCCEEDED(fac->EnumAdapterByLuid(luid, IID_PPV_ARGS(&adapter3))) && adapter3) {
                    DXGI_QUERY_VIDEO_MEMORY_INFO localInfo{};
                    if (SUCCEEDED(adapter3->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &localInfo))) {
                        vramUsedMb = static_cast<float>(localInfo.CurrentUsage / (1024.0 * 1024.0));
                        vramBudgetMb = static_cast<float>(localInfo.Budget / (1024.0 * 1024.0));
                    }
                    DXGI_QUERY_VIDEO_MEMORY_INFO nonLocalInfo{};
                    if (SUCCEEDED(adapter3->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &nonLocalInfo))) {
                        sharedVramMb = static_cast<float>(nonLocalInfo.CurrentUsage / (1024.0 * 1024.0));
                    }
                    adapter3->Release();
                }
                fac->Release();
            }
            dev->Release();
        }
    }

    float ramMb = 0.0f;
    PROCESS_MEMORY_COUNTERS pmc{};
    if (GetProcessMemoryInfo(GetCurrentProcess(), &pmc, sizeof(pmc))) {
        ramMb = static_cast<float>(pmc.WorkingSetSize / (1024.0 * 1024.0));
    }

    outSnap.magic = kTelemetryMagic;
    outSnap.version = kIpcVersion;
    outSnap.seq = g_totalFrames;
    outSnap.pid = GetCurrentProcessId();
    outSnap.hwnd = reinterpret_cast<uint64_t>(hwnd);
    outSnap.swapchain_width = width;
    outSnap.swapchain_height = height;
    outSnap.is_hdr10 = isHdr10 ? 1u : 0u;
    outSnap.is_scrgb = isScRgb ? 1u : 0u;
    outSnap.fps_instant = ftMs > 0.001f ? (1000.0f / ftMs) : 0.0f;
    outSnap.fps_avg = avgFt > 0.001f ? (1000.0f / avgFt) : 0.0f;
    outSnap.fps_1_low = p99 > 0.001f ? (1000.0f / p99) : 0.0f;
    outSnap.fps_0_1_low = p999 > 0.001f ? (1000.0f / p999) : 0.0f;
    outSnap.frametime_ms = ftMs;
    outSnap.frametime_p95_ms = p95;
    outSnap.frametime_p99_ms = p99;
    outSnap.hitch_count = g_hitchCount;
    outSnap.total_frames = g_totalFrames;
    outSnap.vram_used_mb = vramUsedMb;
    outSnap.vram_budget_mb = vramBudgetMb;
    outSnap.shared_vram_mb = sharedVramMb;
    outSnap.ram_working_set_mb = ramMb;
}

} // namespace vitweaks
