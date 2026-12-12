#include "vitweaks_hooks.h"
#include <dwmapi.h>
#include <vector>

namespace vitweaks {

namespace {
constexpr LONG_PTR kChromeStyleMask =
    WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
constexpr LONG_PTR kChromeExMask =
    WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE;

HWND g_trackedHwnd = nullptr;
LONG_PTR g_savedStyle = 0;
LONG_PTR g_savedExStyle = 0;
WINDOWPLACEMENT g_savedPlacement{sizeof(WINDOWPLACEMENT)};
bool g_hasSaved = false;
bool g_currentlyBorderless = false;

struct MonitorQuery {
    int32_t targetIdx;
    int32_t currentIdx;
    RECT rect;
    bool found;
};

BOOL CALLBACK EnumMonProc(HMONITOR, HDC, LPRECT lprcMonitor, LPARAM lparam) {
    auto* q = reinterpret_cast<MonitorQuery*>(lparam);
    if (q->currentIdx == q->targetIdx) {
        q->rect = *lprcMonitor;
        q->found = true;
        return FALSE;
    }
    ++q->currentIdx;
    return TRUE;
}

RECT GetTargetMonitorRect(HWND hwnd, int32_t targetIdx) {
    if (targetIdx >= 0) {
        MonitorQuery q{targetIdx, 0, {}, false};
        EnumDisplayMonitors(nullptr, nullptr, EnumMonProc, reinterpret_cast<LPARAM>(&q));
        if (q.found) return q.rect;
    }
    HMONITOR hMon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{sizeof(MONITORINFO)};
    if (GetMonitorInfoW(hMon, &mi)) {
        return mi.rcMonitor;
    }
    return RECT{0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)};
}
} // namespace

bool BorderlessIsActive(HWND hwnd) {
    if (!hwnd || !IsWindow(hwnd)) return false;
    LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    return (style & kChromeStyleMask) == 0;
}

bool BorderlessEnsure(HWND hwnd, bool wantBorderless, int32_t targetMonitorIdx) {
    if (!hwnd || !IsWindow(hwnd)) return false;
    bool isBorderlessNow = BorderlessIsActive(hwnd);

    if (wantBorderless && !isBorderlessNow) {
        if (!g_hasSaved || g_trackedHwnd != hwnd) {
            g_trackedHwnd = hwnd;
            g_savedStyle = GetWindowLongPtrW(hwnd, GWL_STYLE);
            g_savedExStyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            g_savedPlacement.length = sizeof(WINDOWPLACEMENT);
            GetWindowPlacement(hwnd, &g_savedPlacement);
            g_hasSaved = true;
        }
        LONG_PTR newStyle = (g_savedStyle & ~kChromeStyleMask) | WS_POPUP;
        LONG_PTR newEx = (g_savedExStyle & ~kChromeExMask);
        SetWindowLongPtrW(hwnd, GWL_STYLE, newStyle);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, newEx);

        DWM_WINDOW_CORNER_PREFERENCE corner = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));

        RECT r = GetTargetMonitorRect(hwnd, targetMonitorIdx);
        SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top,
                     SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW | SWP_NOACTIVATE);
        g_currentlyBorderless = true;
        return true;
    }

    if (!wantBorderless && isBorderlessNow && g_hasSaved && g_trackedHwnd == hwnd) {
        SetWindowLongPtrW(hwnd, GWL_STYLE, g_savedStyle);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, g_savedExStyle);
        DWM_WINDOW_CORNER_PREFERENCE corner = DWMWCP_DEFAULT;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
        SetWindowPlacement(hwnd, &g_savedPlacement);
        SetWindowPos(hwnd, nullptr, 0, 0, 0, 0,
                     SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER);
        g_currentlyBorderless = false;
        return false;
    }

    g_currentlyBorderless = isBorderlessNow;
    return isBorderlessNow;
}

} // namespace vitweaks
