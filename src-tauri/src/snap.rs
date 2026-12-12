//! Windows 11 offers its Snap Layouts only over a real maximise button, and ours is drawn by the page. An invisible
//! child window lies over it and tells Windows that this spot is the maximise button.
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sizes in the page's own units. They match `.window-buttons` and `.titlebar` in styles.css.
const BUTTON: i32 = 46;
const BAR: i32 = 40;
/// Left free at the top so the window can still be resized there.
const EDGE: i32 = 5;

static APP: OnceLock<AppHandle> = OnceLock::new();
static COVER: AtomicIsize = AtomicIsize::new(0);
static OVER: AtomicBool = AtomicBool::new(false);
static DOWN: AtomicBool = AtomicBool::new(false);

fn hover(on: bool) {
    if OVER.swap(on, Relaxed) != on {
        if let Some(app) = APP.get() {
            let _ = app.emit("maximise-hover", on);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
        WM_NCMOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            hover(true);
        }
        WM_NCMOUSELEAVE => {
            DOWN.store(false, Relaxed);
            hover(false);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            DOWN.store(true, Relaxed);
            return LRESULT(0);
        }
        WM_NCLBUTTONUP => {
            if DOWN.swap(false, Relaxed) {
                if let Ok(parent) = GetParent(h) {
                    let command = if IsZoomed(parent).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                    let _ = PostMessageW(parent, WM_SYSCOMMAND, WPARAM(command as usize), LPARAM(0));
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

/// Puts the cover over the maximise button. Call again whenever the window's size or scale changes.
pub fn place(parent: HWND) {
    let cover = HWND(COVER.load(Relaxed) as *mut _);
    if cover.is_invalid() {
        return;
    }
    // SAFETY: plain window calls on handles this process owns.
    unsafe {
        let mut r = RECT::default();
        if GetClientRect(parent, &mut r).is_err() {
            return;
        }
        let scaled = |n: i32| n * GetDpiForWindow(parent).max(96) as i32 / 96;
        let top = if IsZoomed(parent).as_bool() { 0 } else { scaled(EDGE) };
        let _ = SetWindowPos(cover, HWND_TOP, r.right - scaled(BUTTON * 2), top, scaled(BUTTON), scaled(BAR) - top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub fn attach(w: &WebviewWindow) {
    let Ok(parent) = w.hwnd() else { return };
    let parent = HWND(parent.0);
    let _ = APP.set(w.app_handle().clone());
    // SAFETY: the class and window live as long as the process, and the parent is our own window on this thread.
    let cover = unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: w!("VITweaksMaximise"), ..Default::default() };
        RegisterClassW(&class);
        let made = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, class.lpszClassName, w!(""), WS_CHILD, 0, 0, 0, 0, parent, None, module, None);
        let h = match made {
            Ok(h) => h,
            Err(e) => return tracing::warn!("Snap Layouts are not available: {e}"),
        };
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        h
    };
    COVER.store(cover.0 as isize, Relaxed);
    place(parent);
}
