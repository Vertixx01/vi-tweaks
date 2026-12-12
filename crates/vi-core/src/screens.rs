//! The connected screens, with the name and ID Windows gives each one and where it sits on the desktop.
use crate::hardware::utf16_to_string;
use serde::{Deserialize, Serialize};
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DISPLAYCONFIG_ROTATION_ROTATE270, DISPLAYCONFIG_ROTATION_ROTATE90, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};

/// A screen the user picked. The ID stays the same when screens are unplugged and plugged back in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenChoice {
    pub id: String,
    /// Kept so a screen that is not connected can still be named.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// The name older Windows functions use, such as `\\.\DISPLAY1`.
    pub gdi: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    /// How bright Windows shows ordinary white, in nits. Only meaningful while HDR is on.
    pub sdr_white_nits: Option<f32>,
}

fn header<T>(kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: kind, size: std::mem::size_of::<T>() as u32, adapterId: adapter, id }
}

/// Empty when Windows does not answer, for example in a remote session.
pub fn screens() -> Vec<Screen> {
    let (mut n_paths, mut n_modes) = (0, 0);
    // SAFETY: the buffers are as long as Windows said, and each request says how large its own structure is.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, &mut n_modes) != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut paths = vec![Default::default(); n_paths as usize];
        let mut modes = vec![Default::default(); n_modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, paths.as_mut_ptr(), &mut n_modes, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return Vec::new();
        }
        paths.truncate(n_paths as usize);
        modes.truncate(n_modes as usize);
        let mut out = Vec::new();
        for p in &paths {
            let Some(mode) = modes.get(p.sourceInfo.Anonymous.modeInfoIdx as usize) else { continue };
            let at = mode.Anonymous.sourceMode;
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, p.sourceInfo.adapterId, p.sourceInfo.id),
                ..Default::default()
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, p.targetInfo.adapterId, p.targetInfo.id),
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 || DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
                header: header::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, p.targetInfo.adapterId, p.targetInfo.id),
                ..Default::default()
            };
            // Windows counts this in thousandths of 80 nits.
            let sdr_white_nits = (DisplayConfigGetDeviceInfo(&mut white.header) == 0 && white.SDRWhiteLevel > 0).then(|| white.SDRWhiteLevel as f32 / 1000.0 * 80.0);
            // The size is given as if the screen were not turned.
            let turned = matches!(p.targetInfo.rotation, DISPLAYCONFIG_ROTATION_ROTATE90 | DISPLAYCONFIG_ROTATION_ROTATE270);
            let (width, height) = if turned { (at.height, at.width) } else { (at.width, at.height) };
            out.push(Screen {
                id: utf16_to_string(&target.monitorDevicePath),
                name: utf16_to_string(&target.monitorFriendlyDeviceName),
                gdi: utf16_to_string(&source.viewGdiDeviceName),
                left: at.position.x,
                top: at.position.y,
                width: width as i32,
                height: height as i32,
                sdr_white_nits,
            });
        }
        out
    }
}

/// Where a window of this size goes on a screen: all of it, or centred and no larger than the screen.
pub fn fit(s: &Screen, window: (i32, i32), fill: bool) -> (i32, i32, i32, i32) {
    if fill {
        return (s.left, s.top, s.width, s.height);
    }
    let (w, h) = (window.0.min(s.width), window.1.min(s.height));
    (s.left + (s.width - w) / 2, s.top + (s.height - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_land_inside_the_screen() {
        let s = Screen { id: "x".into(), name: String::new(), gdi: String::new(), left: -1920, top: 100, width: 1920, height: 1080, sdr_white_nits: None };
        assert_eq!(fit(&s, (1280, 720), false), (-1600, 280, 1280, 720));
        assert_eq!(fit(&s, (2560, 1440), false), (-1920, 100, 1920, 1080));
        assert_eq!(fit(&s, (1280, 720), true), (-1920, 100, 1920, 1080));
    }

    #[test]
    fn real_screens_are_complete_when_there_are_any() {
        for s in screens() {
            assert!(!s.id.is_empty() && s.gdi.starts_with(r"\\.\") && s.width > 0 && s.height > 0, "{s:?}");
        }
    }
}
