//! Reads what a build says about its own options.
//!
//! LARP-family builds write a `settings.ini` in which every key carries a title, a description, its allowed values,
//! when it takes effect and which variable overrides it. VI Tweaks offers exactly those options and nothing else.
//! A build whose file has no such comments is matched against documented files shipped with VI Tweaks, keeping only
//! the options whose names really occur in that build's executable.
use crate::ini::SectionedIni;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use vi_core::discovery::TITLE_ID;
use vi_core::probe::read_exe;
use vi_core::transaction::{Change, Content};
use vi_core::{registry, DetectedBuild, LaunchStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Applies {
    /// While the game runs.
    AtOnce,
    /// While the game runs, with a pause as it rebuilds its resources.
    AtOnceWithReload,
    NextStart,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionDef {
    pub section: Option<String>,
    pub key: String,
    pub label: String,
    pub about: String,
    /// Group used for layout: upscaling, frames, display, effects, lighting, world, textures, system.
    pub group: String,
    /// Allowed values, "default" first. Empty when the build takes free text.
    pub values: Vec<String>,
    /// Allowed whole-number range, besides "default".
    pub range: Option<(i64, i64)>,
    pub applies: Applies,
    /// Variable that overrides the file.
    pub variable: Option<String>,
    /// The build's authors say they do not know whether this does anything.
    pub untested: bool,
    /// The build's authors looked and found nothing that reads this.
    pub no_effect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionState {
    #[serde(flatten)]
    pub def: OptionDef,
    pub current: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SchemaSource {
    /// The build documented these itself.
    OwnFile,
    /// Documented by a related build, and the names were found in this build's executable.
    MatchedByName,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildSettings {
    pub build_id: String,
    pub file: Option<PathBuf>,
    pub file_exists: bool,
    pub source: SchemaSource,
    pub options: Vec<OptionState>,
    /// Entries in the file that nothing documents. Shown, never edited.
    pub undocumented: Vec<(Option<String>, String, String)>,
    /// Why there are no options, when there are none.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingChange {
    pub section: Option<String>,
    pub key: String,
    pub value: String,
}

fn group_of(key: &str) -> &'static str {
    let k = key.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| k.contains(w));
    if has(&["frame_gen", "framegen", "fg_", "reflex", "antilag", "frame_rate", "desired_fps", "menu_fps", "sync_interval", "pacing"]) {
        "frames"
    } else if has(&["upscal", "reconstruction", "dlss", "fsr", "xess", "taa", "scaling_mode", "sharpen", "dittosr"]) {
        "upscaling"
    } else if has(&["hdr", "display_mode", "resolution", "gamma", "exposure", "language", "hud", "ultrawide", "brightness"]) && !has(&["_res_", "reflection", "volumetric", "shadow"]) {
        "display"
    } else if has(&["texture", "mip", "anisotrop", "streaming"]) {
        "textures"
    } else if has(&["vignette", "blur", "depth_of_field", "dark_edges", "heat_haze", "dof", "bloom", "flare", "grain", "chromatic", "first_person"]) {
        "effects"
    } else if has(&["shadow", "light", "global_illum", "reflect", "mirror", "ray", "bvh", "rt_", "volumetric", "scatter", "transmission", "ambient", "ssao", "ssr"]) {
        "lighting"
    } else if has(&["density", "draw_scale", "crowd", "traffic", "grass", "water", "particle", "tessell", "lod", "distance", "damage", "people", "vehicle", "tree", "cloth", "rain", "cloud"]) {
        "world"
    } else {
        "system"
    }
}

fn parse_values(list: &str) -> (Vec<String>, Option<(i64, i64)>) {
    let mut values = Vec::new();
    let mut range = None;
    for raw in list.split(", ") {
        let v = raw.trim();
        if v.starts_with("default") {
            values.push("default".to_string());
        } else if v.starts_with("a ") {
            return (Vec::new(), None);
        } else if let Some((lo, hi)) = v.split_once(" to ") {
            range = lo.parse().ok().zip(hi.parse().ok());
        } else if !v.is_empty() {
            values.push(v.to_string());
        }
    }
    (values, range)
}

/// Turns a documented file into option definitions. Anything it cannot read in full is left out.
pub fn parse_documented(text: &str) -> Vec<OptionDef> {
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    let mut comment: Vec<String> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let t = line.trim();
        if t.is_empty() {
            comment.clear();
        } else if let Some(c) = t.strip_prefix(';') {
            comment.push(c.trim().to_string());
        } else if t.starts_with('[') && t.ends_with(']') {
            section = Some(t[1..t.len() - 1].trim().to_string());
            comment.clear();
        } else if let Some((key, _)) = t.split_once('=') {
            let doc = comment.join(" ");
            comment.clear();
            let Some((about, facts)) = doc.split_once("Values: ") else { continue };
            let (list, rest) = facts.split_once(". Takes effect").unwrap_or((facts.trim_end_matches('.'), ""));
            let (label, about) = about.trim().split_once(". ").unwrap_or((about.trim().trim_end_matches('.'), ""));
            let (values, range) = parse_values(list);
            let applies = if rest.starts_with(" at once:") {
                Applies::AtOnceWithReload
            } else if rest.starts_with(" at once") {
                Applies::AtOnce
            } else if rest.starts_with(" at the next start") {
                Applies::NextStart
            } else {
                Applies::Unknown
            };
            let variable = rest
                .split(" wins")
                .next()
                .filter(|_| rest.contains(" wins"))
                .and_then(|s| s.split_whitespace().last())
                .filter(|v| v.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
                .map(str::to_string);
            let key = key.trim().to_string();
            out.push(OptionDef {
                group: group_of(&key).into(),
                untested: section.as_deref() == Some("untested"),
                no_effect: about.contains("no reader of it was found"),
                section: section.clone(),
                label: label.to_string(),
                about: about.trim().to_string(),
                key,
                values,
                range,
                applies,
                variable,
            });
        }
    }
    out
}

fn bundled(name: &str) -> &'static str {
    match name {
        "vi-tweaks-build" => include_str!("../../../assets/schemas/vi-tweaks-build.ini"),
        "vodka" => include_str!("../../../assets/schemas/vodka.ini"),
        "cnf-larp" => include_str!("../../../assets/schemas/cnf-larp.ini"),
        "larpcity" => include_str!("../../../assets/schemas/larpcity.ini"),
        "darner" => include_str!("../../../assets/schemas/darner.ini"),
        _ => "",
    }
}

/// Where the settings file is, or where the build will look for one.
fn settings_path(build: &DetectedBuild) -> Option<PathBuf> {
    build.paths.settings.clone().or_else(|| match build.launch {
        LaunchStyle::Larp | LaunchStyle::Minixs => build.paths.data.as_ref().map(|d| d.join(TITLE_ID).join("settings.ini")),
        _ => None,
    })
}

pub fn build_settings(build: &DetectedBuild) -> Result<BuildSettings> {
    let file = settings_path(build);
    let file_exists = file.as_ref().is_some_and(|f| f.is_file());
    let text = match &file {
        Some(f) if file_exists => {
            let bytes = std::fs::read(f).with_context(|| format!("cannot read {}", f.display()))?;
            String::from_utf8(bytes).with_context(|| format!("{} is not a text file", f.display()))?
        }
        _ => String::new(),
    };
    let ini = SectionedIni::parse(&text);
    let own = parse_documented(&text);
    let (source, defs) = if own.len() >= 5 {
        (SchemaSource::OwnFile, own)
    } else {
        let names: Vec<&str> = if build.launch == LaunchStyle::Darner {
            vec!["darner"]
        } else {
            registry().family(&build.family).map(|f| f.schemas.iter().map(String::as_str).collect()).unwrap_or_default()
        };
        let image = read_exe(&build.exe_path);
        let mut seen = HashSet::new();
        let defs: Vec<OptionDef> = names
            .iter()
            .flat_map(|n| parse_documented(bundled(n)))
            .filter(|d| image.as_ref().is_some_and(|i| i.contains(&d.key)))
            .filter(|d| seen.insert(d.key.clone()))
            .collect();
        (if defs.is_empty() { SchemaSource::None } else { SchemaSource::MatchedByName }, defs)
    };
    let options: Vec<OptionState> = defs
        .into_iter()
        .map(|def| OptionState {
            current: ini.get(def.section.as_deref(), &def.key).filter(|v| !v.is_empty()).unwrap_or_else(|| "default".into()),
            def,
        })
        .collect();
    let undocumented = ini
        .entries()
        .into_iter()
        .filter(|(_, k, _)| !options.iter().any(|o| o.def.key.eq_ignore_ascii_case(k)))
        .collect();
    let reason = if !options.is_empty() {
        None
    } else if build.launch == LaunchStyle::None {
        Some("VI Tweaks does not know this build, so it will not change its settings.".into())
    } else {
        Some("This build does not describe its options in a way VI Tweaks can check.".into())
    };
    Ok(BuildSettings { build_id: build.id.clone(), file, file_exists, source, options, undocumented, reason })
}

fn check_value(def: &OptionDef, value: &str) -> Result<()> {
    if value == "default" || def.values.iter().any(|v| v == value) {
        return Ok(());
    }
    if let (Some((lo, hi)), Ok(n)) = (def.range, value.parse::<i64>()) {
        if (lo..=hi).contains(&n) {
            return Ok(());
        }
    }
    if def.values.is_empty() && def.range.is_none() && !value.contains([';', '#', '\r', '\n']) {
        return Ok(());
    }
    bail!("\"{value}\" is not a value {} accepts", def.label)
}

/// Prepares an edit of the build's settings file. Unknown keys and values are refused.
pub fn change_settings(build: &DetectedBuild, wanted: &[SettingChange]) -> Result<Change> {
    let state = build_settings(build)?;
    let path = state.file.context("this build has no settings file yet; start it once first")?;
    let text = if state.file_exists { std::fs::read_to_string(&path)? } else { String::new() };
    let mut ini = SectionedIni::parse(&text);
    for w in wanted {
        let option = state
            .options
            .iter()
            .find(|o| o.def.key == w.key && o.def.section == w.section)
            .with_context(|| format!("{} is not an option of this build", w.key))?;
        check_value(&option.def, &w.value)?;
        let section = option.def.section.as_deref();
        let in_file = ini.get(section, &w.key);
        // Leaving a key out already means "default", so do not add one just to say so.
        if in_file.as_deref() != Some(w.value.as_str()) && !(in_file.is_none() && w.value == "default") {
            // Darner spells "default" as an empty value.
            let value = if build.launch == LaunchStyle::Darner && w.value == "default" { "" } else { &w.value };
            ini.set(section, &w.key, value);
        }
    }
    Ok(Change { path, content: Content::Bytes(ini.to_text().into_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tempfile::tempdir;

    fn fixture(dir: &Path, exe: &[u8], settings: Option<&str>) -> DetectedBuild {
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/larp.exe"), exe).unwrap();
        std::fs::write(dir.join("BUILD.txt"), "iceboerg00/larp-amd, tag amd-4.6.1").unwrap();
        std::fs::create_dir_all(dir.join("data").join(TITLE_ID)).unwrap();
        if let Some(s) = settings {
            std::fs::write(dir.join("data").join(TITLE_ID).join("settings.ini"), s).unwrap();
        }
        vi_core::discovery::inspect_runner_exe(&dir.join("bin/larp.exe"), None).unwrap()
    }

    #[test]
    fn bundled_files_parse_completely() {
        for (name, keys) in [("vodka", 109), ("cnf-larp", 96), ("larpcity", 105), ("darner", 3)] {
            let defs = parse_documented(bundled(name));
            let entries = SectionedIni::parse(bundled(name)).entries().len();
            assert_eq!(defs.len(), entries, "{name}: every key should be documented");
            assert!(defs.len() >= keys, "{name} has {}", defs.len());
            assert!(defs.iter().all(|d| !d.label.is_empty() && d.applies != Applies::Unknown), "{name}");
        }
        let v = parse_documented(bundled("vodka"));
        let get = |k: &str| v.iter().find(|d| d.key == k).unwrap();
        assert_eq!(get("hdr").applies, Applies::NextStart);
        assert_eq!(get("hdr").variable.as_deref(), Some("LARP_HDR"));
        assert_eq!(get("upscaler").applies, Applies::AtOnceWithReload);
        assert_eq!(get("upscaler").values, ["default", "off", "dlss", "fsr", "xess"]);
        assert!(get("desired_fps").no_effect && get("desired_fps").untested);
        assert!(v.iter().any(|d| d.range.is_some()));
    }

    #[test]
    fn bare_file_only_offers_options_the_executable_knows() {
        let d = tempdir().unwrap();
        let b = fixture(d.path(), b"MZ upscaler_mode motion_blur", Some("[picture]\nupscaler_mode = quality\nmystery = 4\n"));
        let s = build_settings(&b).unwrap();
        assert_eq!(s.source, SchemaSource::MatchedByName);
        assert!(s.options.iter().any(|o| o.def.key == "upscaler_mode" && o.current == "quality"));
        assert!(!s.options.iter().any(|o| o.def.key == "hdr"));
        assert_eq!(s.undocumented, [(Some("picture".into()), "mystery".into(), "4".into())]);
    }

    #[test]
    fn refuses_unknown_options_and_values() {
        let d = tempdir().unwrap();
        let b = fixture(d.path(), b"MZ upscaler_mode", Some("[picture]\nupscaler_mode = quality\n"));
        let change = |key: &str, value: &str| {
            change_settings(&b, &[SettingChange { section: Some("picture".into()), key: key.into(), value: value.into() }])
        };
        assert!(change("upscaler_mode", "warp speed").is_err());
        assert!(change("hdr", "on").is_err());
        let Content::Bytes(bytes) = change("upscaler_mode", "balanced").unwrap().content else { panic!() };
        assert_eq!(String::from_utf8(bytes).unwrap(), "[picture]\nupscaler_mode = balanced\n");
    }

    #[test]
    fn missing_settings_file_is_created_with_only_the_change() {
        let d = tempdir().unwrap();
        let b = fixture(d.path(), b"MZ upscaler_mode", None);
        let c = change_settings(&b, &[SettingChange { section: Some("picture".into()), key: "upscaler_mode".into(), value: "quality".into() }]).unwrap();
        let Content::Bytes(bytes) = c.content else { panic!() };
        assert_eq!(String::from_utf8(bytes).unwrap(), "[picture]\nupscaler_mode = quality\n");
    }
}
