#include "vitweaks_hooks.h"
#include <MinHook.h>
#include <atomic>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <unordered_map>
#include <vector>

namespace vitweaks {

uint64_t ComputeFnv1a64(const void* data, size_t len) {
    const auto* bytes = static_cast<const uint8_t*>(data);
    uint64_t h = 0xCBF29CE484222325ULL;
    for (size_t i = 0; i < len; ++i) {
        h ^= bytes[i];
        h *= 0x100000001B3ULL;
    }
    return h;
}

bool CheckDxbcChunkHashes(const void* bytecode, size_t len, uint64_t& outIsg1, uint64_t& outOsg1) {
    outIsg1 = 0;
    outOsg1 = 0;
    if (!bytecode || len < 32) return false;
    const auto* b = static_cast<const uint8_t*>(bytecode);
    if (std::memcmp(b, "DXBC", 4) != 0) return false;

    uint32_t partCount = 0;
    std::memcpy(&partCount, b + 28, sizeof(uint32_t));
    if (32ull + static_cast<uint64_t>(partCount) * 4ull > len) return false;

    for (uint32_t i = 0; i < partCount; ++i) {
        uint32_t off = 0;
        std::memcpy(&off, b + 32 + i * 4, sizeof(uint32_t));
        if (static_cast<uint64_t>(off) + 8ull > len) continue;
        uint32_t chunkSize = 0;
        std::memcpy(&chunkSize, b + off + 4, sizeof(uint32_t));
        if (static_cast<uint64_t>(off) + 8ull + chunkSize > len) continue;

        if (std::memcmp(b + off, "ISG1", 4) == 0) {
            outIsg1 = ComputeFnv1a64(b + off + 8, chunkSize);
        } else if (std::memcmp(b + off, "OSG1", 4) == 0) {
            outOsg1 = ComputeFnv1a64(b + off + 8, chunkSize);
        }
    }
    return (outIsg1 != 0 || outOsg1 != 0);
}

namespace {
// Known signature chunk hashes for larp/darner/vodka PS_Composite*, PQ, and HDR UI shaders
constexpr uint64_t kCompIsg1Hash    = 0x4D236D99DDA01890ULL;
constexpr uint64_t kCompDxcIsg1Hash = 0x78CC02FE2276B079ULL;
constexpr uint64_t kPqIsg1Hash      = 0x1C448B4AD7EDC44BULL;
constexpr uint64_t kPqDxcIsg1Hash   = 0x98EE15B3E36C9872ULL;
constexpr uint64_t kUiIsg1Hash      = 0x1DC6ABE1909A90B1ULL;

using FnCreateGraphicsPso = HRESULT(STDMETHODCALLTYPE*)(
    ID3D12Device*, const D3D12_GRAPHICS_PIPELINE_STATE_DESC*, REFIID, void**);
using FnCreateComputePso = HRESULT(STDMETHODCALLTYPE*)(
    ID3D12Device*, const D3D12_COMPUTE_PIPELINE_STATE_DESC*, REFIID, void**);

FnCreateGraphicsPso g_origCreateGraphicsPso = nullptr;
FnCreateComputePso  g_origCreateComputePso  = nullptr;

std::atomic<uint32_t> g_psoCompiledCount{0};
std::atomic<uint32_t> g_psoSwappedCount{0};
std::atomic<bool> g_preUiActive{false};
std::atomic<bool> g_pqActive{false};
std::atomic<bool> g_uiActive{false};
std::atomic<bool> g_psoInstalled{false};

std::mutex g_swapMutex;
std::unordered_map<uint64_t, std::vector<uint8_t>> g_runtimeSwaps;

void LoadRuntimeSwapShaders() {
    wchar_t* localApp = nullptr;
    size_t len = 0;
    if (_wdupenv_s(&localApp, &len, L"LOCALAPPDATA") != 0 || !localApp) return;
    std::filesystem::path swapDir = std::filesystem::path(localApp) / L"VITweaks" / L"shaders" / L"runtime_swap";
    free(localApp);

    std::error_code ec;
    if (!std::filesystem::exists(swapDir, ec)) return;

    std::lock_guard lock(g_swapMutex);
    g_runtimeSwaps.clear();
    for (const auto& entry : std::filesystem::directory_iterator(swapDir, ec)) {
        if (!entry.is_regular_file(ec)) continue;
        if (entry.path().extension() != L".dxil") continue;

        // Optional filename prefix matching FNV1a64 hash (`0x<hex>.dxil` or `<16hex>.stage.dxil`)
        auto stem = entry.path().filename().string();
        std::ifstream f(entry.path(), std::ios::binary | std::ios::ate);
        if (!f) continue;
        auto sz = f.tellg();
        if (sz <= 32 || sz > 8 * 1024 * 1024) continue;
        f.seekg(0);
        std::vector<uint8_t> data(static_cast<size_t>(sz));
        f.read(reinterpret_cast<char*>(data.data()), sz);

        if (stem.size() >= 18 && stem[0] == '0' && (stem[1] == 'x' || stem[1] == 'X')) {
            try {
                uint64_t targetHash = std::stoull(stem.substr(2, 16), nullptr, 16);
                g_runtimeSwaps[targetHash] = std::move(data);
            } catch (...) {}
        }
    }
}

void InspectShaderBytecode(const D3D12_SHADER_BYTECODE& bc, D3D12_SHADER_BYTECODE& outOverride,
                           bool allowSwap, bool& swappedOut) {
    outOverride = bc;
    swappedOut = false;
    if (!bc.pShaderBytecode || bc.BytecodeLength < 32) return;

    uint64_t fnv = ComputeFnv1a64(bc.pShaderBytecode, bc.BytecodeLength);
    uint64_t isg1 = 0, osg1 = 0;
    if (CheckDxbcChunkHashes(bc.pShaderBytecode, bc.BytecodeLength, isg1, osg1)) {
        if (isg1 == kCompIsg1Hash || isg1 == kCompDxcIsg1Hash) {
            g_preUiActive.store(true, std::memory_order_relaxed);
        } else if (isg1 == kPqIsg1Hash || isg1 == kPqDxcIsg1Hash) {
            g_pqActive.store(true, std::memory_order_relaxed);
        } else if (isg1 == kUiIsg1Hash) {
            g_uiActive.store(true, std::memory_order_relaxed);
        }
    }

    if (allowSwap) {
        std::lock_guard lock(g_swapMutex);
        auto it = g_runtimeSwaps.find(fnv);
        if (it != g_runtimeSwaps.end() && !it->second.empty()) {
            outOverride.pShaderBytecode = it->second.data();
            outOverride.BytecodeLength = it->second.size();
            swappedOut = true;
        }
    }
}

HRESULT STDMETHODCALLTYPE HookedCreateGraphicsPso(
    ID3D12Device* self, const D3D12_GRAPHICS_PIPELINE_STATE_DESC* pDesc,
    REFIID riid, void** ppPipelineState) {
    g_psoCompiledCount.fetch_add(1, std::memory_order_relaxed);
    if (!pDesc) return g_origCreateGraphicsPso(self, pDesc, riid, ppPipelineState);

    LiveVisualConfig cfg{};
    IpcReadConfig(cfg);
    bool allowSwap = (cfg.runtime_shader_swap_enabled != 0);

    D3D12_GRAPHICS_PIPELINE_STATE_DESC modified = *pDesc;
    bool swappedAny = false;
    bool s1 = false, s2 = false;
    InspectShaderBytecode(pDesc->PS, modified.PS, allowSwap, s1);
    InspectShaderBytecode(pDesc->VS, modified.VS, allowSwap, s2);
    swappedAny = s1 || s2;

    if (swappedAny) {
        HRESULT hr = g_origCreateGraphicsPso(self, &modified, riid, ppPipelineState);
        if (SUCCEEDED(hr)) {
            g_psoSwappedCount.fetch_add(1, std::memory_order_relaxed);
            return hr;
        }
    }
    return g_origCreateGraphicsPso(self, pDesc, riid, ppPipelineState);
}

HRESULT STDMETHODCALLTYPE HookedCreateComputePso(
    ID3D12Device* self, const D3D12_COMPUTE_PIPELINE_STATE_DESC* pDesc,
    REFIID riid, void** ppPipelineState) {
    g_psoCompiledCount.fetch_add(1, std::memory_order_relaxed);
    if (!pDesc) return g_origCreateComputePso(self, pDesc, riid, ppPipelineState);

    LiveVisualConfig cfg{};
    IpcReadConfig(cfg);
    bool allowSwap = (cfg.runtime_shader_swap_enabled != 0);

    D3D12_COMPUTE_PIPELINE_STATE_DESC modified = *pDesc;
    bool swapped = false;
    InspectShaderBytecode(pDesc->CS, modified.CS, allowSwap, swapped);

    if (swapped) {
        HRESULT hr = g_origCreateComputePso(self, &modified, riid, ppPipelineState);
        if (SUCCEEDED(hr)) {
            g_psoSwappedCount.fetch_add(1, std::memory_order_relaxed);
            return hr;
        }
    }
    return g_origCreateComputePso(self, pDesc, riid, ppPipelineState);
}
} // namespace

void PsoHooksInstall(ID3D12Device* device) {
    if (!device || g_psoInstalled.exchange(true)) return;
    LoadRuntimeSwapShaders();

    void** vtable = *reinterpret_cast<void***>(device);
    // ID3D12Device::CreateGraphicsPipelineState is vtable index 10; CreateComputePipelineState is 11
    if (MH_CreateHook(vtable[10], reinterpret_cast<void*>(&HookedCreateGraphicsPso),
                      reinterpret_cast<void**>(&g_origCreateGraphicsPso)) == MH_OK) {
        MH_EnableHook(vtable[10]);
    }
    if (MH_CreateHook(vtable[11], reinterpret_cast<void*>(&HookedCreateComputePso),
                      reinterpret_cast<void**>(&g_origCreateComputePso)) == MH_OK) {
        MH_EnableHook(vtable[11]);
    }
}

void PsoHooksUninstall() {
    g_psoInstalled.store(false);
}

void PsoHooksGetStats(uint32_t& compiledCount, uint32_t& swappedCount,
                      bool& preUiActive, bool& pqActive, bool& uiActive) {
    compiledCount = g_psoCompiledCount.load(std::memory_order_relaxed);
    swappedCount = g_psoSwappedCount.load(std::memory_order_relaxed);
    preUiActive = g_preUiActive.load(std::memory_order_relaxed);
    pqActive = g_pqActive.load(std::memory_order_relaxed);
    uiActive = g_uiActive.load(std::memory_order_relaxed);
}

} // namespace vitweaks
