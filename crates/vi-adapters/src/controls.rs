//! Keys and mouse settings. Builds keep them in one of two files: `bindings.ini` (VODKA and our own build) or
//! `controls.ini` (LarpCity). Which actions, key names and settings each accepts is listed in `controls.json`.
use crate::ini::SectionedIni;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;
use vi_core::discovery::TITLE_ID;
use vi_core::probe::read_exe;
use vi_core::transaction::{Change, Content};
use vi_core::DetectedBuild;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ActionDef {
    pub id: String,
    pub label: String,
    pub group: String,
    pub about: String,
    /// What the build uses when the file is silent. None where that differs between versions.
    pub default: Option<String>,
    /// Takes one key only; a second one would make the build reject the file.
    #[serde(default)]
    pub single: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OptionDef {
    pub id: String,
    pub label: String,
    pub about: String,
    #[serde(default)]
    pub values: Vec<(String, String)>,
    pub range: Option<(f64, f64)>,
    pub default: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Format {
    file: String,
    actions: Vec<ActionDef>,
    options: Vec<OptionDef>,
    keys: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Formats {
    bindings: Format,
    controls: Format,
}

fn formats() -> &'static Formats {
    static ALL: OnceLock<Formats> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../../assets/schemas/controls.json")).expect("bundled file"))
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionState {
    #[serde(flatten)]
    pub def: ActionDef,
    /// None: the build decides, and VI Tweaks cannot tell what.
    pub keys: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ControlOption {
    #[serde(flatten)]
    pub def: OptionDef,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Controls {
    pub file: PathBuf,
    pub exists: bool,
    pub actions: Vec<ActionState>,
    pub options: Vec<ControlOption>,
    /// Key names the build understands.
    pub accepted: Vec<String>,
    /// Keys only count while the build's "my own" set is chosen.
    pub has_sets: bool,
    /// Why keys cannot be changed yet.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ControlChange {
    pub id: String,
    /// Keys split by commas, "none", or a setting's value.
    pub value: String,
}

const SETS: &str = "profile";

fn locate(build: &DetectedBuild) -> Option<(&'static Format, PathBuf)> {
    let image = read_exe(&build.exe_path)?;
    let first = |mut places: Vec<PathBuf>| {
        let at = places.iter().position(|p| p.is_file()).unwrap_or(0);
        places.swap_remove(at)
    };
    if image.contains("LARP_MNK_BINDINGS") && image.contains("SwitchShoulder") {
        let file = match &build.paths.bindings {
            Some(p) => p.clone(),
            None => {
                let mut places = vec![build.bin_dir.join("bindings.ini")];
                places.extend(vi_core::paths::expand("%LOCALAPPDATA%\\vi-tweaks-build\\bindings.ini").filter(|_| build.family == "vi-tweaks-build"));
                first(places)
            }
        };
        Some((&formats().bindings, file))
    } else if build.family == "larpcity" && image.contains("right_stick_mouse") {
        let mut places = vec![build.root_dir.join("controls.ini"), build.bin_dir.join("controls.ini")];
        places.extend(build.paths.data.as_ref().map(|d| d.join(TITLE_ID).join("controls.ini")));
        Some((&formats().controls, first(places)))
    } else {
        None
    }
}

/// The build's key file, to name it when starting a build that would otherwise look elsewhere.
pub(crate) fn launch_file(build: &DetectedBuild) -> Option<PathBuf> {
    let (format, file) = locate(build)?;
    (format.file == "bindings.ini" && file.is_file()).then_some(file)
}

fn is_none(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "" | "none" | "unbound" | "off")
}

fn split_keys(value: &str) -> Vec<String> {
    value.split(',').map(str::trim).filter(|k| !is_none(k)).map(str::to_string).collect()
}

/// None when VI Tweaks does not know how this build stores its keys.
pub fn read_controls(build: &DetectedBuild) -> Result<Option<Controls>> {
    let Some((format, file)) = locate(build) else { return Ok(None) };
    let exists = file.is_file();
    let text = if exists { std::fs::read_to_string(&file).with_context(|| format!("cannot read {}", file.display()))? } else { String::new() };
    let ini = SectionedIni::parse(&text);
    let find = |id: &str| ini.entries().into_iter().find(|(_, k, _)| k.eq_ignore_ascii_case(id)).map(|(_, _, v)| v);
    let has_sets = format.options.iter().any(|o| o.id == SETS);
    let actions: Vec<ActionState> = format
        .actions
        .iter()
        .map(|def| {
            // A file that leaves out an ordinary button leaves it without keys; single-key actions fall back instead.
            let silent = || match &def.default {
                Some(_) if exists && !def.single && def.id != "Focus" => Some(Vec::new()),
                d => d.as_deref().map(split_keys),
            };
            ActionState { def: def.clone(), keys: find(&def.id).map(|v| split_keys(&v)).or_else(silent) }
        })
        .collect();
    // Writing one key of a set the file does not list would leave the others to chance.
    let seeded = !has_sets || actions.iter().any(|a| a.keys.is_some()) || build.root_dir.join("controls.example.ini").is_file();
    Ok(Some(Controls {
        options: format.options.iter().map(|def| ControlOption { def: def.clone(), value: find(&def.id).filter(|v| !v.is_empty()).or_else(|| def.default.clone()) }).collect(),
        accepted: format.keys.clone(),
        blocked: (!seeded).then(|| "Open Controls in the build's own menu (F10) once, so it writes its keys down.".to_string()),
        file, exists, actions, has_sets,
    }))
}

pub fn change_controls(build: &DetectedBuild, wanted: &[ControlChange]) -> Result<Change> {
    let state = read_controls(build)?.context("VI Tweaks does not know how this build stores its keys.")?;
    let (format, _) = locate(build).context("VI Tweaks does not know how this build stores its keys.")?;
    let text = if state.exists { std::fs::read_to_string(&state.file)? } else { String::new() };
    let mut ini = SectionedIni::parse(&text);
    if !state.exists {
        // Everything is written down, because a silent file means "no key" to the build.
        for a in state.actions.iter().filter(|a| a.def.default.is_some()) {
            ini.set(None, &a.def.id, a.def.default.as_deref().unwrap_or_default());
        }
        for o in &state.options {
            if let Some(v) = &o.def.default {
                ini.set(None, &o.def.id, v);
            }
        }
    }
    let keys_changed = wanted.iter().any(|w| format.actions.iter().any(|a| a.id == w.id));
    if state.has_sets && keys_changed {
        if let Some(why) = &state.blocked {
            bail!("{why}");
        }
        // Fill in keys the file leaves out from the build's own example, then choose "my own".
        let example = std::fs::read_to_string(build.root_dir.join("controls.example.ini")).map(|t| SectionedIni::parse(&t)).ok();
        for a in state.actions.iter().filter(|a| a.keys.is_none()) {
            if let Some(v) = example.as_ref().and_then(|e| e.get(None, &a.def.id)) {
                ini.set(None, &a.def.id, &v);
            }
        }
    }
    for w in wanted {
        if let Some(o) = format.options.iter().find(|o| o.id == w.id) {
            let number = o.range.is_some_and(|(a, b)| w.value.parse::<f64>().is_ok_and(|v| v >= a && v <= b));
            if !number && !o.values.iter().any(|(v, _)| v == &w.value) {
                bail!("{} cannot be \"{}\".", o.label, w.value);
            }
            ini.set(None, &o.id, &w.value);
            continue;
        }
        let action = format.actions.iter().find(|a| a.id == w.id).with_context(|| format!("{} is not an action of this build", w.id))?;
        let mut keys: Vec<String> = Vec::new();
        for k in split_keys(&w.value) {
            // A key already in the file stays as the build wrote it, even if it is not in the list here.
            let had = || state.actions.iter().find(|a| a.def.id == action.id).and_then(|a| a.keys.as_ref()?.iter().find(|x| x.eq_ignore_ascii_case(&k)).cloned());
            let name = format.keys.iter().find(|n| n.eq_ignore_ascii_case(&k)).cloned().or_else(had).with_context(|| format!("The build has no key named {k}."))?;
            if !keys.contains(&name) {
                keys.push(name);
            }
        }
        if action.single && keys.len() > 1 {
            bail!("{} takes one key only.", action.label);
        }
        ini.set(None, &action.id, if keys.is_empty() { "none".into() } else { keys.join(", ") }.as_str());
    }
    if state.has_sets && keys_changed {
        ini.set(None, SETS, "custom");
    }
    Ok(Change { path: state.file, content: Content::Bytes(ini.to_text().into_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{tempdir, TempDir};

    fn build(name: &str, exe: &[u8], files: &[(&str, &str)]) -> (TempDir, DetectedBuild) {
        let d = tempdir().unwrap();
        std::fs::write(d.path().join(name), exe).unwrap();
        for (f, text) in files {
            std::fs::write(d.path().join(f), text).unwrap();
        }
        let b = vi_core::discovery::inspect_runner_exe(&d.path().join(name), None).unwrap();
        (d, b)
    }
    const VODKA: &[u8] = b"MZ VODKA-BUILD-ID: LARP_MNK_BINDINGS SwitchShoulder";
    const CITY: &[u8] = b"MZ right_stick_mouse";
    fn change(id: &str, value: &str) -> ControlChange {
        ControlChange { id: id.into(), value: value.into() }
    }
    fn text(b: &DetectedBuild, wanted: &[ControlChange]) -> Result<String> {
        let Content::Bytes(b) = change_controls(b, wanted)?.content else { panic!() };
        Ok(String::from_utf8(b).unwrap())
    }
    fn keys(b: &DetectedBuild, id: &str) -> Option<Vec<String>> {
        read_controls(b).unwrap().unwrap().actions.into_iter().find(|a| a.def.id == id).unwrap().keys
    }

    #[test]
    fn only_the_chosen_line_changes_in_bindings() {
        let file = "# mine\r\nSensitivity = 0.2\r\nMoveUp = W # forward\r\nSomethingNew = 5\r\nRB = Q, Mouse5\r\n";
        let (_d, b) = build("vodka.exe", VODKA, &[("bindings.ini", file)]);
        assert_eq!(text(&b, &[change("RB", "q, wheelup")]).unwrap(), file.replace("Q, Mouse5", "Q, WheelUp"));
        assert_eq!(text(&b, &[change("RB", "")]).unwrap(), file.replace("Q, Mouse5", "none"));
        assert_eq!(keys(&b, "MoveUp").unwrap(), ["W"]);
        assert!(keys(&b, "Y").unwrap().is_empty(), "left out means no key");
        assert_eq!(keys(&b, "Dive").unwrap(), ["Ctrl"], "single keys fall back");
    }

    #[test]
    fn what_the_build_would_reject_is_refused() {
        let (_d, b) = build("vodka.exe", VODKA, &[("bindings.ini", "MoveUp = W\n")]);
        for (id, v) in [("MoveUp", "Banana"), ("Dive", "Ctrl, C"), ("Sensitivity", "0"), ("Sensitivity", "fast"), ("Prompts", "sega"), ("Nope", "W")] {
            assert!(text(&b, &[change(id, v)]).is_err(), "{id} = {v}");
        }
    }

    #[test]
    fn a_new_bindings_file_lists_every_key() {
        let (_d, b) = build("vodka.exe", VODKA, &[]);
        let t = text(&b, &[change("Y", "G")]).unwrap();
        assert!(t.contains("Y = G") && t.contains("MoveUp = W") && t.contains("LookRight = L") && t.contains("Sensitivity = 0.135"));
    }

    #[test]
    fn larpcity_switches_to_your_own_set_and_keeps_the_rest() {
        let bt = ("BUILD.txt", "LarpCity v1.3.0");
        let (_d, b) = build("larp.exe", CITY, &[bt, ("controls.ini", "# x\nmove_up = W\ncover = Q, MOUSE3\nprofile = classic\n")]);
        assert_eq!(text(&b, &[change("cover", "Mouse4")]).unwrap(), "# x\nmove_up = W\ncover = MOUSE4\nprofile = custom\n");
        assert_eq!(text(&b, &[change("sensitivity", "0.8")]).unwrap(), "# x\nmove_up = W\ncover = Q, MOUSE3\nprofile = classic\nsensitivity = 0.8\n");
        assert_eq!(keys(&b, "flight_gear"), None);

        let (_d, b) = build("larp.exe", CITY, &[bt, ("controls.ini", "enabled = 0\n")]);
        assert!(read_controls(&b).unwrap().unwrap().blocked.is_some() && text(&b, &[change("cover", "Q")]).is_err());
        let (_d, b) = build("larp.exe", CITY, &[bt, ("controls.ini", "enabled = 0\n"), ("controls.example.ini", "; about\nmove_up = W\ncover = Q\n; flight_gear = G\n")]);
        let t = text(&b, &[change("cover", "E")]).unwrap();
        assert!(t.contains("move_up = W") && t.contains("cover = E") && t.contains("profile = custom") && !t.contains("flight_gear"));
    }

    #[test]
    fn other_builds_are_left_alone() {
        let (_d, b) = build("minixs.exe", b"MZ MiniXS-Launcher controls.ini", &[]);
        assert!(read_controls(&b).unwrap().is_none());
    }
}
