//! Reads the version resource of an executable.
use std::path::Path;

/// Product name and file version, when the file carries them.
pub fn read_pe_version_strings(exe_path: &Path) -> (Option<String>, Option<String>) {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };

    let wide: Vec<u16> = exe_path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut dummy = 0u32;
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut dummy));
        if size == 0 {
            return (None, None);
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, buf.as_mut_ptr() as *mut c_void).is_err() {
            return (None, None);
        }

        let mut trans_ptr: *mut c_void = std::ptr::null_mut();
        let mut trans_len = 0u32;
        let sub_block: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        let (lang, codepage) = if VerQueryValueW(
            buf.as_ptr() as *const c_void,
            PCWSTR(sub_block.as_ptr()),
            &mut trans_ptr,
            &mut trans_len,
        )
        .as_bool()
            && trans_len >= 4
            && !trans_ptr.is_null()
        {
            let pair = std::slice::from_raw_parts(trans_ptr as *const u16, 2);
            (pair[0], pair[1])
        } else {
            (0x0409u16, 0x04B0u16)
        };

        let query_field = |key: &str| -> Option<String> {
            let q = format!("\\StringFileInfo\\{lang:04X}{codepage:04X}\\{key}\0");
            let wq: Vec<u16> = q.encode_utf16().collect();
            let mut ptr: *mut c_void = std::ptr::null_mut();
            let mut len = 0u32;
            if VerQueryValueW(
                buf.as_ptr() as *const c_void,
                PCWSTR(wq.as_ptr()),
                &mut ptr,
                &mut len,
            )
            .as_bool()
                && !ptr.is_null()
                && len > 1
            {
                let units = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                let s = String::from_utf16_lossy(&units[..end]).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
            None
        };

        let product = query_field("ProductName").or_else(|| query_field("FileDescription"));
        let version = query_field("FileVersion").or_else(|| query_field("ProductVersion"));
        (product, version)
    }
}
