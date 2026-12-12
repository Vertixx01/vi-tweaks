use serde::{Deserialize, Serialize};
use std::path::Path;
use vi_core::DetectedBuild;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderLogReport {
    pub log_file: Option<String>,
    pub shaders_replaced: usize,
    pub shaders_refused: Vec<String>,
    pub compiler_crashes: Vec<String>,
    pub known_diagnostics: Vec<String>,
}

pub fn analyze_build_logs(build: &DetectedBuild) -> ShaderLogReport {
    let mut newest_log: Option<(std::time::SystemTime, std::path::PathBuf)> = None;

    if let Some(ref logs_dir) = build.logs_dir {
        if let Ok(entries) = std::fs::read_dir(logs_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("log")).unwrap_or(false) {
                    if let Ok(m) = entry.metadata() {
                        if let Ok(mod_t) = m.modified() {
                            if newest_log.as_ref().map(|(t, _)| mod_t > *t).unwrap_or(true) {
                                newest_log = Some((mod_t, p));
                            }
                        }
                    }
                }
            }
        }
    }

    let Some((_, log_path)) = newest_log else {
        return ShaderLogReport {
            log_file: None,
            shaders_replaced: 0,
            shaders_refused: Vec::new(),
            compiler_crashes: Vec::new(),
            known_diagnostics: Vec::new(),
        };
    };

    analyze_log_file(&log_path)
}

pub fn analyze_log_file(path: &Path) -> ShaderLogReport {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let mut shaders_replaced = 0usize;
    let mut shaders_refused = Vec::new();
    let mut compiler_crashes = Vec::new();
    let mut known_diagnostics = Vec::new();

    for line in content.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("shader replaced") {
            shaders_replaced += 1;
        } else if lower.contains("shader replacement refused") {
            shaders_refused.push(line.trim().to_string());
        } else if lower.contains("pipeline-compile-crash") {
            compiler_crashes.push(line.trim().to_string());
        } else if lower.contains("0x887a0005") || lower.contains("-2005270523") {
            let msg = "GPU Device Removed (0x887A0005): Apply 8GB VRAM profile, lower stream_budget to 2000-2500 MB, and run nv-profile --mb 1024/2048.".to_string();
            if !known_diagnostics.contains(&msg) {
                known_diagnostics.push(msg);
            }
        } else if lower.contains("watertarget: no host copy") {
            let msg = "WaterTarget VRAM exhaustion: Switch console preset to Series S and ensure Windows High-Performance GPU is selected.".to_string();
            if !known_diagnostics.contains(&msg) {
                known_diagnostics.push(msg);
            }
        } else if lower.contains("0xbad00001") || lower.contains("0xbad00004") {
            let msg = "NGX/Streamline initialization mismatch: Re-deploy Streamline DLLs alongside MFG-Unlocker and set FG Backend = Streamline.".to_string();
            if !known_diagnostics.contains(&msg) {
                known_diagnostics.push(msg);
            }
        }
    }

    ShaderLogReport {
        log_file: Some(path.display().to_string()),
        shaders_replaced,
        shaders_refused,
        compiler_crashes,
        known_diagnostics,
    }
}
