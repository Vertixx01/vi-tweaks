//! Native Windows transparent click-through performance HUD rendered via GDI+ UpdateLayeredWindow.
use std::sync::{Mutex, OnceLock};
use vi_core::PerfHudOptions;

#[derive(Debug, Clone)]
pub struct HudPayload {
    pub target_hwnd: isize,
    pub rect: (i32, i32, i32, i32),
    pub options: PerfHudOptions,
    pub fps: Option<f64>,
    pub fg_fps: Option<f64>,
    pub ms: Option<f64>,
    pub frames: Option<u64>,
    pub low_1: Option<f64>,
    pub vram_used_mb: Option<f32>,
    pub vram_budget_mb: Option<f32>,
    pub gpu_load: Option<f32>,
    pub cpu_load: Option<f32>,
}

fn comma_u64(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Formats enabled telemetry metrics honestly (no fabricated numbers when a metric is unavailable or FG is off).
pub fn format_rows(p: &HudPayload) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let o = &p.options;
    if o.fps {
        rows.push(("FPS".into(), p.fps.map_or_else(|| "–".into(), |v| format!("{v:.1}"))));
    }
    if o.fg_fps {
        let text = match p.fg_fps {
            Some(v) => format!("{v:.1}"),
            None => {
                if p.fps.is_some() { "off".into() } else { "–".into() }
            }
        };
        rows.push(("FG FPS".into(), text));
    }
    if o.frame_time_ms {
        rows.push(("MS".into(), p.ms.map_or_else(|| "–".into(), |v| format!("{v:.1} ms"))));
    }
    if o.frames {
        rows.push(("FRAMES".into(), p.frames.map_or_else(|| "–".into(), comma_u64)));
    }
    if o.low_1 {
        rows.push(("1% LOW".into(), p.low_1.map_or_else(|| "–".into(), |v| format!("{v:.1}"))));
    }
    if o.vram {
        let text = match (p.vram_used_mb, p.vram_budget_mb) {
            (Some(u), Some(b)) if b > 0.0 => format!("{:.1} / {:.1} GB", u / 1024.0, b / 1024.0),
            (Some(u), _) => format!("{:.1} GB", u / 1024.0),
            _ => "–".into(),
        };
        rows.push(("VRAM".into(), text));
    }
    if o.gpu {
        rows.push(("GPU".into(), p.gpu_load.map_or_else(|| "–".into(), |v| format!("{v:.0}%"))));
    }
    if o.cpu {
        rows.push(("CPU".into(), p.cpu_load.map_or_else(|| "–".into(), |v| format!("{v:.0}%"))));
    }
    rows
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use std::ffi::c_void;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, POINT, SIZE};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
        AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, INFINITE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GetForegroundWindow, IsIconic, IsWindow, MsgWaitForMultipleObjects,
        PeekMessageW, RegisterClassW, SetWindowPos, ShowWindow, UpdateLayeredWindow, HWND_TOPMOST,
        PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    #[repr(C)]
    struct GdiplusStartupInput {
        version: u32,
        debug_cb: usize,
        suppress_bg: i32,
        suppress_ext: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RectF {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    }

    #[link(name = "gdiplus")]
    unsafe extern "system" {
        fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
        fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32;
        fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
        fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetTextRenderingHint(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipGraphicsClear(graphics: *mut c_void, color: u32) -> i32;
        fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
        fn GdipDeleteBrush(brush: *mut c_void) -> i32;
        fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
        fn GdipDeletePen(pen: *mut c_void) -> i32;
        fn GdipCreatePath(fill_mode: i32, path: *mut *mut c_void) -> i32;
        fn GdipDeletePath(path: *mut c_void) -> i32;
        fn GdipAddPathArc(path: *mut c_void, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
        fn GdipClosePathFigure(path: *mut c_void) -> i32;
        fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
        fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
        fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut c_void, family: *mut *mut c_void) -> i32;
        fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
        fn GdipCreateFont(family: *const c_void, em_size: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32;
        fn GdipDeleteFont(font: *mut c_void) -> i32;
        fn GdipCreateStringFormat(attrs: i32, lang: u16, fmt: *mut *mut c_void) -> i32;
        fn GdipSetStringFormatAlign(fmt: *mut c_void, align: i32) -> i32;
        fn GdipDeleteStringFormat(fmt: *mut c_void) -> i32;
        fn GdipDrawString(
            graphics: *mut c_void,
            text: *const u16,
            len: i32,
            font: *const c_void,
            layout: *const RectF,
            fmt: *const c_void,
            brush: *const c_void,
        ) -> i32;
    }

    struct Hub {
        payload: Mutex<Option<HudPayload>>,
        wake: isize,
    }

    static HUB: OnceLock<Hub> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn hub() -> &'static Hub {
        HUB.get_or_init(|| {
            let wake = unsafe { CreateEventW(None, false, false, None).map(|h| h.0 as isize).unwrap_or(0) };
            std::thread::spawn(move || run_loop(wake));
            Hub { payload: Mutex::new(None), wake }
        })
    }

    pub fn push(p: Option<HudPayload>) {
        if p.is_none() && HUB.get().is_none() {
            return;
        }
        let h = hub();
        *h.payload.lock().unwrap_or_else(|e| e.into_inner()) = p;
        if h.wake != 0 {
            unsafe {
                let _ = SetEvent(HANDLE(h.wake as *mut c_void));
            }
        }
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    }

    fn run_loop(wake: isize) {
        unsafe {
            let mut token = 0usize;
            let input = GdiplusStartupInput { version: 1, debug_cb: 0, suppress_bg: 0, suppress_ext: 0 };
            if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != 0 {
                return;
            }
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class_name = w!("VITweaksPerfHudClass");
            let wc = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinst.into(), lpszClassName: class_name, ..Default::default() };
            RegisterClassW(&wc);
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let Ok(hwnd) = CreateWindowExW(ex, class_name, w!("VI Tweaks Performance HUD"), WS_POPUP, 0, 0, 10, 10, None, None, hinst, None) else {
                return;
            };
            let handles = [HANDLE(wake as *mut c_void)];
            let mut msg = std::mem::zeroed();
            loop {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                        return;
                    }
                }
                let latest = HUB.get().and_then(|h| h.payload.lock().unwrap_or_else(|e| e.into_inner()).clone());
                draw_hud(hwnd, latest.as_ref());
                MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT);
            }
        }
    }

    unsafe fn draw_hud(hwnd: HWND, payload: Option<&HudPayload>) {
        let Some(p) = payload.filter(|p| p.options.enabled && p.target_hwnd != 0) else {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            return;
        };
        let target = HWND(p.target_hwnd as *mut c_void);
        let valid_fg = unsafe {
            IsWindow(target).as_bool()
                && !IsIconic(target).as_bool()
                && GetForegroundWindow() == target
        };
        if !valid_fg {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            return;
        }
        let rows = format_rows(p);
        if rows.is_empty() {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            return;
        }

        let row_h = 20i32;
        let pad_x = 12i32;
        let pad_y = 9i32;
        let width = 206i32;
        let height = pad_y * 2 + rows.len() as i32 * row_h;

        let (rl, rt, rr, rb) = p.rect;
        let margin = 14i32;
        let (x, y) = match p.options.corner.as_str() {
            "top-right" => ((rr - width - margin).max(rl), rt + margin),
            "bottom-left" => (rl + margin, (rb - height - margin).max(rt)),
            "bottom-right" => ((rr - width - margin).max(rl), (rb - height - margin).max(rt)),
            _ => (rl + margin, rt + margin),
        };

        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = width;
            bi.bmiHeader.biHeight = -height;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(mem_dc);
                ReleaseDC(None, screen_dc);
                return;
            };
            let old = SelectObject(mem_dc, HGDIOBJ(dib.0));

            let mut g: *mut c_void = std::ptr::null_mut();
            if GdipCreateFromHDC(mem_dc, &mut g) == 0 {
                GdipSetSmoothingMode(g, 4); // AntiAlias
                GdipSetTextRenderingHint(g, 4); // AntiAliasGridFit
                GdipGraphicsClear(g, 0x00000000);

                // Rounded dark backdrop (#E6101216) + crisp border (#38FFFFFF)
                let mut path = std::ptr::null_mut();
                if GdipCreatePath(0, &mut path) == 0 {
                    let r = 8.0f32;
                    let d = r * 2.0;
                    let fw = width as f32 - 1.0;
                    let fh = height as f32 - 1.0;
                    GdipAddPathArc(path, 0.5, 0.5, d, d, 180.0, 90.0);
                    GdipAddPathArc(path, fw - d, 0.5, d, d, 270.0, 90.0);
                    GdipAddPathArc(path, fw - d, fh - d, d, d, 0.0, 90.0);
                    GdipAddPathArc(path, 0.5, fh - d, d, d, 90.0, 90.0);
                    GdipClosePathFigure(path);

                    let mut bg_brush = std::ptr::null_mut();
                    if GdipCreateSolidFill(0xE0101216, &mut bg_brush) == 0 {
                        GdipFillPath(g, bg_brush, path);
                        GdipDeleteBrush(bg_brush);
                    }
                    let mut border_pen = std::ptr::null_mut();
                    if GdipCreatePen1(0x30FFFFFF, 1.0, 2, &mut border_pen) == 0 {
                        GdipDrawPath(g, border_pen, path);
                        GdipDeletePen(border_pen);
                    }
                    GdipDeletePath(path);
                }

                let mut fam = std::ptr::null_mut();
                let consolas = wide("Consolas");
                let segoe = wide("Segoe UI");
                if GdipCreateFontFamilyFromName(consolas.as_ptr(), std::ptr::null_mut(), &mut fam) != 0 {
                    let _ = GdipCreateFontFamilyFromName(segoe.as_ptr(), std::ptr::null_mut(), &mut fam);
                }
                if !fam.is_null() {
                    let mut font = std::ptr::null_mut();
                    let mut bold = std::ptr::null_mut();
                    let _ = GdipCreateFont(fam, 11.5, 0, 2, &mut font);
                    let _ = GdipCreateFont(fam, 12.0, 1, 2, &mut bold);

                    let mut fmt_left = std::ptr::null_mut();
                    let mut fmt_right = std::ptr::null_mut();
                    let _ = GdipCreateStringFormat(0, 0, &mut fmt_left);
                    let _ = GdipCreateStringFormat(0, 0, &mut fmt_right);
                    if !fmt_right.is_null() {
                        GdipSetStringFormatAlign(fmt_right, 2); // Far/right aligned
                    }

                    let mut dim_brush = std::ptr::null_mut();
                    let mut val_brush = std::ptr::null_mut();
                    let mut accent_brush = std::ptr::null_mut();
                    let _ = GdipCreateSolidFill(0xFF9CA3AF, &mut dim_brush);
                    let _ = GdipCreateSolidFill(0xFFF3F4F6, &mut val_brush);
                    let _ = GdipCreateSolidFill(0xFF38BDF8, &mut accent_brush);

                    for (i, (label, val)) in rows.iter().enumerate() {
                        let ry = (pad_y + i as i32 * row_h) as f32;
                        let box_rect = RectF {
                            x: pad_x as f32,
                            y: ry,
                            w: (width - pad_x * 2) as f32,
                            h: row_h as f32,
                        };
                        let wlabel = wide(label);
                        let wval = wide(val);
                        if !font.is_null() && !dim_brush.is_null() {
                            GdipDrawString(g, wlabel.as_ptr(), label.encode_utf16().count() as i32, font, &box_rect, fmt_left, dim_brush);
                        }
                        let brush = if label == "FPS" || label == "FG FPS" { accent_brush } else { val_brush };
                        let use_font = if !bold.is_null() { bold } else { font };
                        if !use_font.is_null() && !brush.is_null() {
                            GdipDrawString(g, wval.as_ptr(), val.encode_utf16().count() as i32, use_font, &box_rect, fmt_right, brush);
                        }
                    }

                    if !dim_brush.is_null() { GdipDeleteBrush(dim_brush); }
                    if !val_brush.is_null() { GdipDeleteBrush(val_brush); }
                    if !accent_brush.is_null() { GdipDeleteBrush(accent_brush); }
                    if !fmt_left.is_null() { GdipDeleteStringFormat(fmt_left); }
                    if !fmt_right.is_null() { GdipDeleteStringFormat(fmt_right); }
                    if !font.is_null() { GdipDeleteFont(font); }
                    if !bold.is_null() { GdipDeleteFont(bold); }
                    GdipDeleteFontFamily(fam);
                }
                GdipDeleteGraphics(g);
            }

            let dst_pt = POINT { x, y };
            let src_pt = POINT { x: 0, y: 0 };
            let size = SIZE { cx: width, cy: height };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(hwnd, screen_dc, Some(&dst_pt), Some(&size), mem_dc, Some(&src_pt), COLORREF(0), Some(&blend), ULW_ALPHA);
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            SelectObject(mem_dc, old);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
        }
    }
}

pub fn update(payload: Option<HudPayload>) {
    #[cfg(target_os = "windows")]
    win::push(payload);
    #[cfg(not(target_os = "windows"))]
    let _ = payload;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_expected_hud_metrics_without_faking_fg() {
        let mut p = HudPayload {
            target_hwnd: 1,
            rect: (0, 0, 1920, 1080),
            options: PerfHudOptions { enabled: true, ..Default::default() },
            fps: Some(61.4),
            fg_fps: None,
            ms: Some(16.3),
            frames: Some(12345),
            low_1: None,
            vram_used_mb: None,
            vram_budget_mb: None,
            gpu_load: None,
            cpu_load: None,
        };
        let rows = format_rows(&p);
        assert_eq!(rows, vec![
            ("FPS".into(), "61.4".into()),
            ("FG FPS".into(), "off".into()),
            ("MS".into(), "16.3 ms".into()),
            ("FRAMES".into(), "12,345".into()),
        ]);

        p.fg_fps = Some(122.8);
        p.options.vram = true;
        p.vram_used_mb = Some(6144.0);
        p.vram_budget_mb = Some(8192.0);
        let rows2 = format_rows(&p);
        assert!(rows2.contains(&("FG FPS".into(), "122.8".into())));
        assert!(rows2.contains(&("VRAM".into(), "6.0 / 8.0 GB".into())));
    }
}
