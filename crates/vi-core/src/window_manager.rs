use crate::screens::{fit, screens, Screen};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos,
    GWL_EXSTYLE, GWL_STYLE, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    SWP_SHOWWINDOW, WINDOWPLACEMENT, WS_CAPTION, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
    WS_EX_STATICEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WindowMode {
    Bordered,
    Borderless,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameWindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub mode: WindowMode,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy)]
struct SavedWindowState {
    style: isize,
    ex_style: isize,
    placement: WINDOWPLACEMENT,
}

static SAVED_STATES: OnceLock<Mutex<HashMap<isize, SavedWindowState>>> = OnceLock::new();

fn saved_states() -> &'static Mutex<HashMap<isize, SavedWindowState>> {
    SAVED_STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

const CHROME_STYLE_MASK: isize = (WS_CAPTION.0
    | WS_THICKFRAME.0
    | WS_MINIMIZEBOX.0
    | WS_MAXIMIZEBOX.0
    | WS_SYSMENU.0) as isize;
const CHROME_EXSTYLE_MASK: isize =
    (WS_EX_DLGMODALFRAME.0 | WS_EX_CLIENTEDGE.0 | WS_EX_STATICEDGE.0) as isize;

/// Finds visible top-level windows belonging to any of the supplied process IDs.
pub fn find_game_windows(pids: &[u32]) -> Vec<GameWindowInfo> {
    struct SearchCtx<'a> {
        pids: &'a [u32],
        found: Vec<GameWindowInfo>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut SearchCtx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !ctx.pids.contains(&pid) {
            return BOOL(1);
        }

        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);

        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return BOOL(1);
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width < 320 || height < 240 {
            return BOOL(1);
        }

        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let mode = if (style & CHROME_STYLE_MASK) != 0 {
            WindowMode::Bordered
        } else {
            WindowMode::Borderless
        };

        ctx.found.push(GameWindowInfo {
            hwnd: hwnd.0 as isize,
            pid,
            title,
            mode,
            left: rect.left,
            top: rect.top,
            width,
            height,
        });
        BOOL(1)
    }

    if pids.is_empty() {
        return Vec::new();
    }
    let mut ctx = SearchCtx {
        pids,
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

/// Converts a bordered window (with X, minimize, maximize, titlebar) into true borderless fullscreen.
/// Fills the screen asked for, or else the one the window is mostly on.
pub fn apply_borderless(hwnd_raw: isize, screen: Option<&Screen>) -> Result<()> {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let _ = GetWindowPlacement(hwnd, &mut placement);

        if let Ok(mut map) = saved_states().lock() {
            map.entry(hwnd_raw).or_insert(SavedWindowState {
                style,
                ex_style,
                placement,
            });
        }

        let new_style = (style & !CHROME_STYLE_MASK) | (WS_POPUP.0 as isize);
        let new_ex = ex_style & !CHROME_EXSTYLE_MASK;
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

        let corner = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );

        let (x, y, w, h) = if let Some(s) = screen {
            fit(s, (0, 0), true)
        } else {
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let mut r = RECT::default();
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
                r = info.rcMonitor;
            } else {
                let _ = GetWindowRect(hwnd, &mut r);
            }
            (r.left, r.top, r.right - r.left, r.bottom - r.top)
        };

        SetWindowPos(
            hwnd,
            HWND_TOP,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

/// Moves a window to a screen. One that already has no border fills it; one with a border is centred.
pub fn place_on(w: &GameWindowInfo, s: &Screen) -> Result<()> {
    let (x, y, width, height) = fit(s, (w.width, w.height), w.mode == WindowMode::Borderless);
    // SAFETY: Windows checks the handle itself and reports one that is gone.
    unsafe { SetWindowPos(HWND(w.hwnd as *mut _), HWND_TOP, x, y, width, height, SWP_NOOWNERZORDER | SWP_NOACTIVATE)? };
    Ok(())
}

/// The connected screen with this ID.
pub fn find_screen(id: &str) -> Option<Screen> {
    screens().into_iter().find(|s| s.id == id)
}

/// Restores a previously converted window back to its original bordered style & position.
pub fn restore_bordered(hwnd_raw: isize) -> Result<()> {
    let state = saved_states()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&hwnd_raw));
    let Some(saved) = state else {
        anyhow::bail!("no saved bordered state for HWND {hwnd_raw}");
    };
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, saved.style);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, saved.ex_style);
        let corner = DWMWCP_DEFAULT;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );
        let _ = SetWindowPlacement(hwnd, &saved.placement);
        SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOOWNERZORDER
                | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
        )?;
    }
    Ok(())
}

/// Asks a program to close, as its X button would. Returns false when it has no window to ask.
pub fn request_close(pid: u32) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let windows = find_game_windows(&[pid]);
    windows.iter().filter(|w| unsafe { PostMessageW(HWND(w.hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }).count() > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run by hand with `VITWEAKS_TEST_PID` set to a program with an ordinary window.
    #[test]
    #[ignore = "needs a window to move"]
    fn a_real_window_moves_fills_and_comes_back() {
        let pid: u32 = std::env::var("VITWEAKS_TEST_PID").unwrap().parse().unwrap();
        // As the app itself runs. Without this Windows hands out scaled sizes that do not match the screens.
        unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).unwrap() };
        let find = || find_game_windows(&[pid]).pop().unwrap();
        let all = screens();
        let start = find();
        for s in &all {
            place_on(&find(), s).unwrap();
            let w = find();
            assert!(w.left >= s.left && w.top >= s.top && w.left + w.width <= s.left + s.width, "{w:?} on {s:?}");
            apply_borderless(w.hwnd, Some(s)).unwrap();
            let w = find();
            assert_eq!((w.left, w.top, w.width, w.height), (s.left, s.top, s.width, s.height));
            restore_bordered(w.hwnd).unwrap();
        }
        apply_borderless(start.hwnd, None).unwrap();
        let w = find();
        assert!(all.iter().any(|s| (w.left, w.top, w.width, w.height) == (s.left, s.top, s.width, s.height)), "{w:?} on {all:?}");
        println!("{} screens: {all:?}", all.len());
    }

    #[test]
    fn no_processes_means_no_windows() {
        assert!(find_game_windows(&[]).is_empty());
    }
}
