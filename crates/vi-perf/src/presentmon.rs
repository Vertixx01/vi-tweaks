//! Frame times from Intel's PresentMon, for builds that do not report their own. Nothing is loaded into the game.
use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{channel, Receiver};
use vi_core::app_data_root;
use vi_core::process::quiet;
use vi_core::transaction::{sha256_bytes, sha256_file, write_atomic};
use vi_tweaks_link::Frame;

pub const VERSION: &str = "2.6.1";
pub const URL: &str = "https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe";
pub const SHA256: &str = "809C339627136CB618B1C702A330045614D90BED42A9A4C74F0D817D8142845A";

/// An elevated capture runs at most this long.
const ELEVATED_SECONDS: u32 = 1800;

pub fn exe_path() -> PathBuf {
    app_data_root().join("tools").join(format!("PresentMon-{VERSION}-x64.exe"))
}

/// Checked every time, so a swapped file is never run.
pub fn installed() -> bool {
    sha256_file(&exe_path()).is_ok_and(|h| h == SHA256)
}

pub async fn download(client: &vi_data::Client) -> Result<()> {
    let bytes = client.get_bytes(URL, 8 << 20).await?;
    if sha256_bytes(&bytes) != SHA256 {
        bail!("PresentMon does not match its expected SHA-256, so it was thrown away");
    }
    write_atomic(&exe_path(), &bytes)
}

/// Reads PresentMon's CSV by column name, so a reordered or extended table still works.
#[derive(Default)]
pub struct Parser {
    columns: Option<HashMap<String, usize>>,
}

impl Parser {
    pub fn line(&mut self, line: &str) -> Option<Frame> {
        let cells: Vec<&str> = line.trim().split(',').collect();
        let Some(columns) = &self.columns else {
            if cells.iter().any(|c| c.eq_ignore_ascii_case("MsBetweenPresents")) {
                self.columns = Some(cells.iter().enumerate().map(|(i, c)| (c.to_ascii_lowercase(), i)).collect());
            }
            return None;
        };
        let cell = |name: &str| columns.get(name).and_then(|&i| cells.get(i)).copied();
        let ms: f32 = cell("msbetweenpresents")?.parse().ok()?;
        let kind = cell("frametype").unwrap_or("Application").to_ascii_lowercase();
        let generated = !matches!(kind.as_str(), "" | "na" | "application" | "notset" | "unspecified" | "unknown" | "repeated");
        (ms.is_finite() && ms > 0.0).then_some(Frame { ms, generated })
    }
}

enum Output {
    Pipe { child: Child, lines: Receiver<String> },
    /// An elevated PresentMon cannot hand us a pipe, so it writes a file that we follow.
    File { path: PathBuf, at: u64, rest: String },
}

pub struct PresentMon {
    out: Output,
    parser: Parser,
}

fn session_args(pid: u32) -> Vec<String> {
    ["--process_id", &pid.to_string(), "--no_console_stats", "--track_frame_type", "--no_track_input", "--terminate_on_proc_exit",
     "--stop_existing_session", "--session_name", "VITweaks"].iter().map(|s| s.to_string()).collect()
}

impl PresentMon {
    /// `elevated` shows Windows' administrator prompt. Without it, Windows only allows this for members of the
    /// "Performance Log Users" group.
    pub fn start(pid: u32, elevated: bool) -> Result<Self> {
        if !installed() {
            bail!("PresentMon is not installed");
        }
        let out = if elevated { Self::start_elevated(pid)? } else { Self::start_piped(pid)? };
        Ok(Self { out, parser: Parser::default() })
    }

    fn start_piped(pid: u32) -> Result<Output> {
        let mut child = quiet(exe_path())
            .args(session_args(pid))
            .arg("--output_stdout")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("PresentMon could not be started")?;
        std::thread::sleep(std::time::Duration::from_millis(700));
        if child.try_wait()?.is_some() {
            let mut why = String::new();
            let _ = child.stderr.take().map(|mut e| e.read_to_string(&mut why));
            let low = why.to_lowercase();
            if low.contains("access") || low.contains("privilege") || low.contains("administrat") {
                bail!("needs-admin");
            }
            bail!("PresentMon stopped: {}", why.trim());
        }
        let stdout = child.stdout.take().context("no output")?;
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Output::Pipe { child, lines })
    }

    fn start_elevated(pid: u32) -> Result<Output> {
        let dir = app_data_root().join("tools");
        // An earlier one may still be writing, so each run gets its own file. Files nobody holds open are cleared here.
        for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if old.file_name().to_string_lossy().starts_with("frames-") {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = dir.join(format!("frames-{pid}-{now}.csv"));
        let mut args = session_args(pid);
        // Without administrator rights we cannot end it ourselves, so it has to end on its own.
        args.extend(["--timed".into(), ELEVATED_SECONDS.to_string(), "--terminate_after_timed".into()]);
        args.extend(["--output_file".into(), format!("\"{}\"", path.display())]);
        // Values travel in the environment so none of their text is run as a script.
        let status = quiet("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "Start-Process -FilePath $env:VITWEAKS_EXE -ArgumentList $env:VITWEAKS_ARGS -Verb RunAs -WindowStyle Hidden"])
            .env("VITWEAKS_EXE", exe_path())
            .env_remove("PSModulePath")
            .env("VITWEAKS_ARGS", args.join(" "))
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            bail!("the administrator prompt was declined");
        }
        Ok(Output::File { path, at: 0, rest: String::new() })
    }

    /// Adds frames that arrived since the last call. Returns false once PresentMon has ended.
    pub fn poll(&mut self, out: &mut Vec<Frame>) -> bool {
        match &mut self.out {
            Output::Pipe { child, lines } => {
                out.extend(lines.try_iter().filter_map(|l| self.parser.line(&l)));
                !matches!(child.try_wait(), Ok(Some(_)))
            }
            Output::File { path, at, rest } => {
                if let Ok(text) = read_from(path, at) {
                    rest.push_str(&text);
                    while let Some(end) = rest.find('\n') {
                        let line: String = rest.drain(..=end).collect();
                        out.extend(self.parser.line(&line));
                    }
                }
                true
            }
        }
    }
}

fn read_from(path: &Path, at: &mut u64) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(*at))?;
    let mut bytes = Vec::new();
    f.take(8 << 20).read_to_end(&mut bytes)?;
    *at += bytes.len() as u64;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl Drop for PresentMon {
    fn drop(&mut self) {
        if let Output::Pipe { child, .. } = &mut self.out {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_columns_by_name_and_skips_rubbish() {
        let mut p = Parser::default();
        assert_eq!(p.line("warning: something"), None);
        assert_eq!(p.line("Application,ProcessID,FrameType,MsCPUBusy,MsBetweenPresents"), None);
        assert_eq!(p.line("vodka.exe,12,Application,3.1,16.67"), Some(Frame { ms: 16.67, generated: false }));
        assert_eq!(p.line("vodka.exe,12,Intel XeFG,NA,8.3"), Some(Frame { ms: 8.3, generated: true }));
        for bad in ["vodka.exe,12,Application,3.1,NA", "vodka.exe,12", "", "a,b,c,d,-4"] {
            assert_eq!(p.line(bad), None, "{bad}");
        }
    }

    #[test]
    fn follows_a_growing_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x.csv");
        std::fs::write(&f, "MsBetweenPresents\n10.0\n11").unwrap();
        let mut pm = PresentMon { out: Output::File { path: f.clone(), at: 0, rest: String::new() }, parser: Parser::default() };
        let mut out = Vec::new();
        pm.poll(&mut out);
        assert_eq!(out.len(), 1, "the unfinished line waits");
        std::fs::write(&f, "MsBetweenPresents\n10.0\n11.5\n").unwrap();
        pm.poll(&mut out);
        assert_eq!(out[1].ms, 11.5);
    }
}
