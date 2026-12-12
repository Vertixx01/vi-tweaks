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
     "Often a full shader heap or full card memory. Raise the NVIDIA shader heap on the Shaders page, or lower the render size or texture detail."),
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
    fn progress_lines() {
        assert_eq!(parse_preload_line("Compiling pipelines: 1,420 / 2,200"), Some(PreloadProgress { done: 1420, total: 2200 }));
        assert_eq!(parse_preload_line("shaders 5 of 4"), None);
        assert_eq!(parse_preload_line("fps 30/60"), None);
    }
}
