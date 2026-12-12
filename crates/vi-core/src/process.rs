//! Which programs are running, so files in use are never changed underneath them.
use std::path::{Path, PathBuf};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

/// A command that never flashes a console window.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Opens something with the program Windows has chosen for it. Only web addresses and Windows settings pages.
pub fn open_link(target: &str) -> anyhow::Result<()> {
    let ok = (target.starts_with("https://") || target.starts_with("ms-settings:"))
        && target.len() < 2000
        && target.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`'));
    anyhow::ensure!(ok, "VI Tweaks only opens web addresses and Windows settings");
    shell_open(target)
}

fn shell_open(target: &str) -> anyhow::Result<()> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let code = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    anyhow::ensure!(code.0 as isize > 32, "Windows could not open it");
    Ok(())
}

/// Shows a folder in Explorer, or a file selected in its folder.
pub fn show_in_explorer(path: &Path) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    anyhow::ensure!(path.exists(), "{} does not exist", path.display());
    if path.is_dir() {
        return shell_open(&path.display().to_string());
    }
    // Explorer does not follow normal quoting rules, so the argument is passed as written. Paths cannot hold quotes.
    quiet("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn()?;
    Ok(())
}

fn image_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        ok.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// Process ids running exactly this executable.
pub fn pids_running(exe: &Path) -> Vec<u32> {
    let want_name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let want_path = exe.display().to_string().to_lowercase();
    let mut out = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase() == want_name {
                // A process we may not query counts as a match: assuming it is idle would be the unsafe guess.
                if image_path(entry.th32ProcessID).is_none_or(|p| p.display().to_string().to_lowercase() == want_path) {
                    out.push(entry.th32ProcessID);
                }
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_targets_open() {
        for bad in ["file:///c:/x.exe", "C:\\x.exe", "http://a.b", "https://a b", "https://a\" & calc", "javascript:1"] {
            assert!(open_link(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_this_test_process_only() {
        let me = std::env::current_exe().unwrap();
        assert!(pids_running(&me).contains(&std::process::id()));
        assert!(pids_running(Path::new(r"C:\nowhere\vodka-not-real.exe")).is_empty());
    }
}
