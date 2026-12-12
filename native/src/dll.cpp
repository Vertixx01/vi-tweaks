// The library a build loads. It starts by itself; the exports are the names the builds that support this look for.
#include "hooks.h"
#include <windows.h>

static DWORD WINAPI Start(void*) {
    vt::InstallHooks();
    return 0;
}

static void StartOnce() {
    static LONG started = 0;
    if (InterlockedExchange(&started, 1) == 0)
        if (HANDLE h = CreateThread(nullptr, 0, Start, nullptr, 0, nullptr)) CloseHandle(h);
}

extern "C" __declspec(dllexport) void InitializeASI() { StartOnce(); }
extern "C" __declspec(dllexport) void victory_on_title_mapped(const void*) { StartOnce(); }

BOOL APIENTRY DllMain(HMODULE module, DWORD reason, void* ending) {
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(module);
        // Unloading while the hooks are in place would crash the game, so the library stays.
        HMODULE self;
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, reinterpret_cast<LPCWSTR>(&StartOnce), &self);
        StartOnce();
    }
    (void)ending;
    return TRUE;
}
