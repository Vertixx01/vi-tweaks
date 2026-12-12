// Clean-room ReShade 6.8+ Add-on bridge (VITweaksHDR.addon64).
// Synchronizes ReShade HDR overlay / RenoDX-compatible b13 push-constant state with VI Tweaks IPC.
#include <windows.h>
#include <cstdio>
#include <cstring>
#include "vitweaks_ipc.h"

namespace {
HANDLE g_map = nullptr;
const vitweaks::LiveVisualConfig* g_view = nullptr;
} // namespace

extern "C" {

__declspec(dllexport) const char* NAME = "VI Tweaks HDR & Color Bridge";
__declspec(dllexport) const char* DESCRIPTION =
    "Synchronizes VI Tweaks desktop HDR/color sliders with ReShade 6.8+ and b13 pre-UI shaders.";

__declspec(dllexport) bool AddonInit(HMODULE, HMODULE) {
    wchar_t name[128]{};
    swprintf_s(name, L"Local\\VITweaks_Config_%lu", GetCurrentProcessId());
    g_map = OpenFileMappingW(FILE_MAP_READ, FALSE, name);
    if (!g_map) {
        g_map = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\VITweaks_Config_Global");
    }
    if (g_map) {
        g_view = static_cast<const vitweaks::LiveVisualConfig*>(
            MapViewOfFile(g_map, FILE_MAP_READ, 0, 0, sizeof(vitweaks::LiveVisualConfig)));
    }
    return true;
}

__declspec(dllexport) void AddonUninit(HMODULE, HMODULE) {
    if (g_view) { UnmapViewOfFile(g_view); g_view = nullptr; }
    if (g_map) { CloseHandle(g_map); g_map = nullptr; }
}

__declspec(dllexport) bool VITweaks_ReadActiveConfig(vitweaks::LiveVisualConfig* outCfg) {
    if (!outCfg || !g_view) return false;
    if (g_view->magic != vitweaks::kVisualConfigMagic || g_view->version != vitweaks::kIpcVersion) {
        return false;
    }
    std::memcpy(outCfg, g_view, sizeof(vitweaks::LiveVisualConfig));
    return true;
}

} // extern "C"

BOOL APIENTRY DllMain(HMODULE hMod, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hMod);
    }
    return TRUE;
}
