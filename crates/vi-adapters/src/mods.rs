//! The mods a build loads from its own folder. A mod is switched off by moving it to a folder beside that one,
//! which no build reads.
use crate::ini::SectionedIni;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use vi_core::paths::expand;
use vi_core::pe::read_pe_version_strings;
use vi_core::probe::read_exe;
use vi_core::transaction::{Change, Content};
use vi_core::DetectedBuild;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InstalledMod {
    /// The file name, which is also how the window names it.
    pub file: String,
    pub on: bool,
    pub bytes: u64,
    pub modified: Option<u64>,
    /// What the file says about itself. Anyone can write anything there.
    pub version: Option<String>,
    /// Set when another mod loads this one instead of the build.
    pub loaded_by: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledMods {
    pub folder: PathBuf,
    pub exists: bool,
    pub items: Vec<InstalledMod>,
    /// Something in the build that keeps every mod from loading.
    pub held_back: Option<String>,
}

/// ViceHook loads the `.asi` files beside it itself.
const HOST: &str = "vicehook.dll";

/// Where this build looks for mods. None when it has no loader, or VI Tweaks does not know its folder.
pub fn mods_folder(build: &DetectedBuild) -> Option<PathBuf> {
    let image = read_exe(&build.exe_path)?;
    let loads = image.contains("LARP_NO_MODS") || image.contains("DARNER_MODS");
    match build.family.as_str() {
        _ if !loads => None,
        "vodka" | "vi-tweaks-build" => Some(build.bin_dir.join("mods")),
        "larpcity" | "larp-amd" => Some(build.root_dir.join("mods")),
        "minixs" => expand("%LOCALAPPDATA%\\larp\\mods"),
        "darner" => expand("%LOCALAPPDATA%\\darner\\mods"),
        _ => None,
    }
}

/// The folder switched-off mods wait in. Named after the first one, so it is easy to find.
pub fn off_folder(folder: &Path) -> PathBuf {
    folder.with_file_name("mods.off")
}

fn list(dir: &Path, on: bool) -> Result<Vec<InstalledMod>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let loadable = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("asi"));
        // A link could point anywhere, so only plain files are listed.
        if !meta.is_file() || !loadable {
            continue;
        }
        out.push(InstalledMod {
            file: entry.file_name().to_string_lossy().into_owned(),
            on,
            bytes: meta.len(),
            modified: meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()),
            version: read_pe_version_strings(&path).0,
            loaded_by: None,
        });
    }
    Ok(out)
}

pub fn installed_mods(build: &DetectedBuild) -> Result<Option<InstalledMods>> {
    let Some(folder) = mods_folder(build) else { return Ok(None) };
    let mut items = list(&folder, true)?;
    items.extend(list(&off_folder(&folder), false)?);
    items.sort_by_key(|m| (m.file.to_lowercase(), !m.on));
    if let Some(host) = items.iter().find(|m| m.on && m.file.eq_ignore_ascii_case(HOST)).map(|m| m.file.clone()) {
        for m in items.iter_mut().filter(|m| m.on && m.file.to_lowercase().ends_with(".asi")) {
            m.loaded_by = Some(host.clone());
        }
    }
    let held_back = (build.family == "darner")
        .then(|| {
            let text = build.paths.settings.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            let on = SectionedIni::parse(&text).get(None, "DARNER_MODS").is_some_and(|v| v == "1");
            (!on).then(|| "Darner leaves mods alone until its settings file has the line DARNER_MODS=1.".to_string())
        })
        .flatten();
    Ok(Some(InstalledMods { exists: folder.is_dir(), folder, items, held_back }))
}

/// Moves one mod in or out of the folder the build reads. `file` must be one of the files listed.
pub fn switch_mod(build: &DetectedBuild, file: &str, on: bool) -> Result<Vec<Change>> {
    let mods = installed_mods(build)?.context("VI Tweaks does not know where this build keeps its mods.")?;
    let item = mods.items.iter().find(|m| m.file == file && m.on != on).with_context(|| format!("{file} is not there any more. Nothing was changed."))?;
    let off = off_folder(&mods.folder);
    let (from, to) = if on { (off, mods.folder) } else { (mods.folder, off) };
    let (source, path) = (from.join(&item.file), to.join(&item.file));
    if path.exists() {
        bail!("There is already a {file} in {}. Remove one of the two first.", to.display());
    }
    let bytes = std::fs::read(&source).with_context(|| format!("cannot read {}", source.display()))?;
    Ok(vec![Change { path, content: Content::Bytes(bytes) }, Change { path: source, content: Content::Delete }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use vi_core::transaction::Store;

    fn build(exe: &[u8], name: &str) -> (tempfile::TempDir, DetectedBuild) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(name), exe).unwrap();
        let b = vi_core::discovery::inspect_runner_exe(&d.path().join(name), None).unwrap();
        (d, b)
    }

    #[test]
    fn a_mod_goes_off_and_on_and_undo_puts_it_back() {
        let (d, b) = build(b"MZ VODKA-BUILD-ID: LARP_NO_MODS", "vodka.exe");
        let mods = d.path().join("mods");
        std::fs::create_dir_all(mods.join("Extra")).unwrap();
        for (f, t) in [("ViceHook.dll", "host"), ("Menu.asi", "menu"), ("notes.txt", "x")] {
            std::fs::write(mods.join(f), t).unwrap();
        }
        let seen = installed_mods(&b).unwrap().unwrap();
        assert_eq!(seen.items.iter().map(|m| (m.file.as_str(), m.on, m.loaded_by.as_deref())).collect::<Vec<_>>(), [("Menu.asi", true, Some("ViceHook.dll")), ("ViceHook.dll", true, None)]);

        let store = Store::new(d.path().join("changes"));
        let allowed = vec![mods.clone(), off_folder(&mods)];
        let record = store.apply("b", "off", &allowed, switch_mod(&b, "Menu.asi", false).unwrap()).unwrap().unwrap();
        assert!(!mods.join("Menu.asi").exists() && std::fs::read_to_string(d.path().join("mods.off/Menu.asi")).unwrap() == "menu");
        assert!(!installed_mods(&b).unwrap().unwrap().items[0].on);

        // A newer copy arrived meanwhile, so switching on would overwrite it.
        std::fs::write(mods.join("Menu.asi"), "newer").unwrap();
        assert!(switch_mod(&b, "Menu.asi", true).is_err());
        std::fs::remove_file(mods.join("Menu.asi")).unwrap();

        store.undo(&record.id, false).unwrap();
        assert!(std::fs::read_to_string(mods.join("Menu.asi")).unwrap() == "menu" && !d.path().join("mods.off/Menu.asi").exists());
    }

    #[test]
    fn only_listed_files_can_be_named() {
        let (d, b) = build(b"MZ VODKA-BUILD-ID: LARP_NO_MODS", "vodka.exe");
        std::fs::create_dir_all(d.path().join("mods")).unwrap();
        for f in ["..\\vodka.exe", "vodka.exe", "C:\\Windows\\win.ini", ""] {
            assert!(switch_mod(&b, f, false).is_err());
        }
    }

    #[test]
    fn builds_without_a_loader_have_no_folder() {
        let (_d, b) = build(b"MZ VODKA-BUILD-ID:", "vodka.exe");
        assert!(installed_mods(&b).unwrap().is_none());
    }
}
