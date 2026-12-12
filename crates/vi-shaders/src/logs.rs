//! Reads build logs: shader replacements, known problems, and progress of a preload.
use regex::Regex;
use serde::Serialize;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Problem {
    pub title: String,
    pub advice: String,
    pub line: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct LogReport {
    pub file: Option<PathBuf>,
    pub replaced: u32,
    pub refused: Vec<String>,
    pub problems: Vec<Problem>,
    /// Only the end of a very large log was read.
    pub partial: bool,
}

const KNOWN: &[(&[&str], &str, &str)] = &[
    (&["0x887a0005", "-2005270523"], "The graphics driver stopped responding",
     "Often the driver's shader memory or the card's own memory was full. See \"Driver shader memory\" on the Shaders page, or lower the render size or texture detail."),
    (&["0x887a0006"], "The graphics card hung", "Lower ray tracing and shadow settings, and remove any overclock while testing."),
    (&["no host copy"], "Card memory ran out", "Switch to the Series S console type, or lower texture detail."),
    (&["0xbad00001", "0xbad00004"], "DLSS or Streamline did not start",
     "The library version may not match the build. Undo recent library changes on the Upscaling page."),
    (&["pipeline-compile-crash"], "The driver crashed while compiling a shader", "Update the graphics driver. The build normally skips that shader."),
];

pub fn newest_log(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("log") || x.eq_ignore_ascii_case("txt")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

pub fn analyze(file: &Path) -> std::io::Result<LogReport> {
    const LIMIT: u64 = 32 << 20;
    let mut f = std::fs::File::open(file)?;
    let len = f.metadata()?.len();
    if len > LIMIT {
        f.seek(SeekFrom::Start(len - LIMIT))?;
    }
    let mut bytes = Vec::new();
    f.take(LIMIT).read_to_end(&mut bytes)?;
    let mut out = LogReport { file: Some(file.into()), partial: len > LIMIT, ..Default::default() };
    for line in String::from_utf8_lossy(&bytes).lines() {
        let low = line.to_ascii_lowercase();
        if low.contains("shader replacement refused") {
            if out.refused.len() < 50 {
                out.refused.push(line.trim().chars().take(300).collect());
            }
        } else if low.contains("shader replaced") {
            out.replaced += 1;
        }
        for (marks, title, advice) in KNOWN {
            if marks.iter().any(|m| low.contains(m)) {
                match out.problems.iter_mut().find(|p| p.title == *title) {
                    Some(p) => p.count += 1,
                    None => out.problems.push(Problem {
                        title: title.to_string(), advice: advice.to_string(), line: line.trim().chars().take(300).collect(), count: 1,
                    }),
                }
            }
        }
    }
    Ok(out)
}

/// One entry of a build's crash file, with what it most likely means.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Crash {
    pub unix: Option<u64>,
    pub title: String,
    pub advice: String,
    /// The build's own first line about it.
    pub line: String,
    /// What the game itself printed just before.
    pub said: Vec<String>,
    /// Threads or runs that reported the same thing at the same moment.
    pub count: u32,
}

/// (all of these words, title, advice). The first match wins, so the more certain ones come first.
const CAUSES: &[(&[&str], &str, &str)] = &[
    (&["device removed", "check the shader heap"], "The driver's shader memory was probably full",
     "The build found nothing of its own running when the card stopped, which on NVIDIA points to the shader memory. Raise it under \"Driver shader memory\" on the Shaders page."),
    (&["0x887a0006"], "The graphics card hung", "Lower ray tracing and shadow settings, and remove any overclock while testing."),
    (&["device removed"], "The graphics card stopped responding",
     "Full card memory, a full driver shader memory or an unstable overclock can all cause this. Try Series S, less texture detail, and more driver shader memory on the Shaders page."),
    (&["0x887e0003"], "DirectX's own library does not fit",
     "The D3D12Core.dll beside the build is missing or from another version. Install the DirectX library on the Upscaling page, or undo the last change to it."),
    (&["0x8007000e"], "Memory ran out", "Close other programs, let Windows manage the page file, or switch to Series S."),
    (&["0xe06d7363"], "The game gave up on an error of its own", "What it printed just before, when there is anything, is the best hint."),
    (&["0xc0000005", "larp-image"], "The game's own code crashed",
     "The game read or wrote memory that was not there. If it happens at the same spot again, load an older save and report it to the build's project with this line."),
    (&["0xc0000005"], "The build crashed", "A newer version may have fixed it. If it keeps happening, report it to the build's project with this line."),
    (&["panicked"], "The build ran into a bug of its own", "Report it to the build's project with this line."),
];

/// Newest first, at most 20. A missing file means there were no crashes.
pub fn read_crashes(file: &Path) -> std::io::Result<Vec<Crash>> {
    static STAMP: OnceLock<Regex> = OnceLock::new();
    let stamp = STAMP.get_or_init(|| Regex::new(r"^unix time (\d{9,11}), process \d+$").expect("pattern"));
    const LIMIT: u64 = 4 << 20;
    let mut f = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(LIMIT)))?;
    let mut bytes = Vec::new();
    f.take(LIMIT).read_to_end(&mut bytes)?;
    let mut out: Vec<Crash> = Vec::new();
    let mut unix = None;
    for line in String::from_utf8_lossy(&bytes).lines() {
        if let Some(c) = stamp.captures(line.trim()) {
            unix = c[1].parse().ok();
        } else if line.starts_with("unix time") {
            // Threads that crash together write over each other, and half a time is no time.
            unix = None;
        } else if let Some(said) = line.trim().strip_prefix("title said: ") {
            if let Some(c) = out.last_mut().filter(|c| c.said.len() < 6) {
                c.said.push(said.chars().take(300).collect());
            }
        } else if line.starts_with(|c: char| c.is_ascii_alphabetic()) && line.contains(": ") {
            let low = line.to_ascii_lowercase();
            let (title, advice) = CAUSES.iter().find(|(words, ..)| words.iter().all(|w| low.contains(w)))
                .map_or(("The build stopped with an error", "The build's own words are below."), |(_, t, a)| (*t, *a));
            let line: String = line.trim().chars().take(400).collect();
            match out.last_mut().filter(|c| c.line == line && c.unix == unix) {
                Some(c) => c.count += 1,
                None => out.push(Crash { unix, title: title.into(), advice: advice.into(), line, said: Vec::new(), count: 1 }),
            }
        }
    }
    out.reverse();
    out.truncate(20);
    Ok(out)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PreloadProgress {
    pub done: u64,
    pub total: u64,
}

/// Picks "420 / 1200" or "420 of 1200" out of a line about shaders or pipelines.
pub fn parse_preload_line(line: &str) -> Option<PreloadProgress> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let low = line.to_ascii_lowercase();
    if !["pipeline", "shader", "warm", "compil", "translat", "preload"].iter().any(|w| low.contains(w)) {
        return None;
    }
    let re = RE.get_or_init(|| Regex::new(r"(\d[\d,]*)\s*(?:/|of)\s*(\d[\d,]*)").expect("pattern"));
    let c = re.captures(&low)?;
    let n = |i: usize| c[i].replace(',', "").parse::<u64>().ok();
    let (done, total) = (n(1)?, n(2)?);
    (total > 0 && done <= total).then_some(PreloadProgress { done, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_problems_once_each() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.log");
        std::fs::write(&f, b"shader replaced a\nshader replacement refused: b\ndevice lost 0x887A0005\nagain 0x887a0005 \xff\n").unwrap();
        let r = analyze(&newest_log(d.path()).unwrap()).unwrap();
        assert_eq!((r.replaced, r.refused.len(), r.problems.len(), r.problems[0].count), (1, 1, 1, 2));
        assert!(analyze(&d.path().join("missing.log")).is_err());
    }

    #[test]
    fn crash_entries_are_explained_and_garbled_times_dropped() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("crashes.log");
        assert!(read_crashes(&f).unwrap().is_empty());
        std::fs::write(&f, "unix time 1796904078, process 1\r\nlarp: host GPU failure: device removed outside (on NVIDIA check the shader heap: x.exe nv-profile)\r\n\r\n\
            unix time unix time 1796806348, process 2, process 3\n\nlarp: unhandled exception 0xc0000005 at larp-image-b9.dll+0x53\n  rax 0x1 rbx: 2\n  #0  a.dll\nlarp: unhandled exception 0xc0000005 at larp-image-b9.dll+0x53\n\n\
            unix time 1796963953, process 4\nlarp: unhandled exception 0xe06d7363 at K.dll+0xc (C++ .J = 0x887e0003 thrown)\n  title said: D3D12 XDXR Error:\n").unwrap();
        let c = read_crashes(&f).unwrap();
        assert_eq!(c.len(), 3);
        assert!(c[0].title.contains("DirectX") && c[0].unix == Some(1796963953) && c[0].said == ["D3D12 XDXR Error:"]);
        assert!(c[1].title.contains("game's own code") && c[1].unix.is_none() && c[1].count == 2);
        assert!(c[2].title.contains("shader memory"));
    }

    #[test]
    fn progress_lines() {
        assert_eq!(parse_preload_line("Compiling pipelines: 1,420 / 2,200"), Some(PreloadProgress { done: 1420, total: 2200 }));
        assert_eq!(parse_preload_line("shaders 5 of 4"), None);
        assert_eq!(parse_preload_line("fps 30/60"), None);
    }
}
