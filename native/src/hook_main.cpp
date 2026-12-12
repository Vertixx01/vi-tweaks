#include "vitweaks_hooks.h"
#include <atomic>
#include <cstdio>
#include <cstring>
#include <mutex>

namespace vitweaks {

namespace {
HANDLE g_cfgMap = nullptr;
LiveVisualConfig* g_cfgView = nullptr;
HANDLE g_telMap = nullptr;
LiveTelemetrySnapshot* g_telView = nullptr;
std::mutex g_ipcMutex;
std::atomic_bool g_started{false};
} // namespace

void IpcInit() {
    std::lock_guard lock(g_ipcMutex);
    DWORD pid = GetCurrentProcessId();
    wchar_t cfgName[128]{};
    swprintf_s(cfgName, L"Local\\VITweaks_Config_%lu", pid);
    g_cfgMap = CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0,
                                  sizeof(LiveVisualConfig), cfgName);
    if (g_cfgMap) {
        g_cfgView = static_cast<LiveVisualConfig*>(
            MapViewOfFile(g_cfgMap, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(LiveVisualConfig)));
        if (g_cfgView && g_cfgView->magic != kVisualConfigMagic) {
            *g_cfgView = DefaultVisualConfig();
        }
    }

    wchar_t telName[128]{};
    swprintf_s(telName, L"Local\\VITweaks_Telemetry_%lu", pid);
    g_telMap = CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0,
                                  sizeof(LiveTelemetrySnapshot), telName);
    if (g_telMap) {
        g_telView = static_cast<LiveTelemetrySnapshot*>(
            MapViewOfFile(g_telMap, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(LiveTelemetrySnapshot)));
    }
}

void IpcShutdown() {
    std::lock_guard lock(g_ipcMutex);
    if (g_cfgView) { UnmapViewOfFile(g_cfgView); g_cfgView = nullptr; }
    if (g_cfgMap) { CloseHandle(g_cfgMap); g_cfgMap = nullptr; }
    if (g_telView) { UnmapViewOfFile(g_telView); g_telView = nullptr; }
    if (g_telMap) { CloseHandle(g_telMap); g_telMap = nullptr; }
}

void IpcReadConfig(LiveVisualConfig& outCfg) {
    if (g_cfgView && g_cfgView->magic == kVisualConfigMagic && g_cfgView->version == kIpcVersion) {
        std::memcpy(&outCfg, g_cfgView, sizeof(LiveVisualConfig));
        return;
    }
    HANDLE globalH = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\VITweaks_Config_Global");
    if (globalH) {
        auto* view = static_cast<const LiveVisualConfig*>(
            MapViewOfFile(globalH, FILE_MAP_READ, 0, 0, sizeof(LiveVisualConfig)));
        if (view && view->magic == kVisualConfigMagic && view->version == kIpcVersion) {
            std::memcpy(&outCfg, view, sizeof(LiveVisualConfig));
        }
        if (view) UnmapViewOfFile(view);
        CloseHandle(globalH);
    }
}

void IpcWriteConfigOverride(const LiveVisualConfig& cfg) {
    if (g_cfgView) {
        std::memcpy(g_cfgView, &cfg, sizeof(LiveVisualConfig));
    }
}

void IpcPublishTelemetry(const LiveTelemetrySnapshot& snap) {
    if (g_telView) {
        std::memcpy(g_telView, &snap, sizeof(LiveTelemetrySnapshot));
    }
}

static DWORD WINAPI HookInitThread(LPVOID) {
    // Wait briefly so DXGI / runner initialization completes before D3D12 vtable capture
    Sleep(500);
    IpcInit();
    Dx12HooksInstall();
    return 0;
}

static void StartOnce() {
    if (!g_started.exchange(true)) {
        HANDLE h = CreateThread(nullptr, 0, HookInitThread, nullptr, 0, nullptr);
        if (h) CloseHandle(h);
    }
}

} // namespace vitweaks

extern "C" {

__declspec(dllexport) void InitializeASI() {
    vitweaks::StartOnce();
}

__declspec(dllexport) void victory_on_title_mapped(const void*) {
    vitweaks::StartOnce();
}

} // extern "C"

BOOL APIENTRY DllMain(HMODULE hModule, DWORD ulReason, LPVOID) {
    if (ulReason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hModule);
        vitweaks::StartOnce();
    } else if (ulReason == DLL_PROCESS_DETACH) {
        vitweaks::Dx12HooksUninstall();
        vitweaks::IpcShutdown();
    }
    return TRUE;
}
