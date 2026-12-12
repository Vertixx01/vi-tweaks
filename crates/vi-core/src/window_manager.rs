use crate::hardware::DisplayInfo;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
};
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
pub fn apply_borderless(hwnd_raw: isize, target_display: Option<&DisplayInfo>) -> Result<()> {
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

        let (x, y, w, h) = if let Some(d) = target_display {
            (d.left, d.top, d.width, d.height)
        } else {
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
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

    #[test]
    fn no_processes_means_no_windows() {
        assert!(find_game_windows(&[]).is_empty());
    }
}
