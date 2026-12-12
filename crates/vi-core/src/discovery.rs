//! Finds game folders and builds. Reads only; never starts or changes anything it finds.
use crate::config::BuildOverride;
use crate::paths::expand;
use crate::pe::read_pe_version_strings;
use crate::probe::{read_exe, ExeImage};
use crate::registry::{registry, Family, LaunchStyle};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const GAME_EXE: &str = "game_scarlett_master.exe";
/// The title id every LARP-family build files its data under.
pub const TITLE_ID: &str = "7952987A";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameIssue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameInstallation {
    pub game_dir: PathBuf,
    pub game_exe: PathBuf,
    pub issues: Vec<GameIssue>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Confidence {
    Low,
    Medium,
    High,
    /// The user told us what it is.
    Confirmed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
    pub family: String,
    pub detail: String,
    pub weight: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BuildPaths {
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub logs: Option<PathBuf>,
    pub settings: Option<PathBuf>,
    pub options: Option<PathBuf>,
    pub shader_replace: Option<PathBuf>,
    /// The key file the build's own launcher names. It may not exist yet.
    pub bindings: Option<PathBuf>,
    /// How the data folder was found.
    pub found_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Component {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedBuild {
    pub id: String,
    pub name: String,
    pub family: String,
    pub family_name: String,
    pub launch: LaunchStyle,
    pub version: Option<String>,
    /// Identifies the exact compile, when the build embeds one.
    pub build_stamp: Option<String>,
    pub exe_path: PathBuf,
    pub root_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
    /// Other families the evidence also pointed at.
    pub alternatives: Vec<String>,
    pub portwatch_id: Option<String>,
    pub repo: Option<String>,
    pub vendors: Vec<String>,
    pub note: Option<String>,
    pub paths: BuildPaths,
    pub components: Vec<Component>,
    /// Environment variables found inside the executable.
    pub variables: BTreeSet<String>,
}

impl DetectedBuild {
    pub fn reads(&self, variable: &str) -> bool {
        self.variables.contains(variable)
    }
    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }
    /// Folders and runtime libraries VI Tweaks manages for this build.
    /// Looks again when its first run or library installs add files on disk. True when something changed.
    pub fn refresh_paths(&mut self) -> bool {
        let Some(family) = registry().family(&self.family) else { return false };
        let next_paths = find_paths(family, &self.exe_path, &self.root_dir, &self.bin_dir);
        let next_components = find_components(&self.bin_dir, &self.root_dir);
        let changed = next_paths != self.paths || next_components != self.components;
        self.paths = next_paths;
        self.components = next_components;
        changed
    }

    pub fn writable_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.root_dir.clone(), self.bin_dir.clone()];
        roots.extend(self.paths.data.clone());
        roots.extend(self.paths.cache.clone());
        roots.extend(self.paths.settings.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf));
        roots
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub games: Vec<GameInstallation>,
    pub builds: Vec<DetectedBuild>,
    pub scanned_roots: Vec<PathBuf>,
    /// Folders that were asked for but could not be read.
    pub missing_roots: Vec<PathBuf>,
}

pub fn inspect_game_dir(dir: &Path) -> Option<GameInstallation> {
    let game_exe = dir.join(GAME_EXE);
    if !game_exe.is_file() {
        return None;
    }
    let mut issues = Vec::new();
    if !dir.join("pack").is_dir() {
        issues.push(GameIssue {
            severity: Severity::Error,
            path: dir.join("pack").display().to_string(),
            message: "The pack folder is missing. The game cannot start without it.".into(),
        });
    }
    let ttdb = dir.join("data").join("ttdb").join("graphics").join("ttdb_graphics.ttpf");
    if !ttdb.is_file() {
        issues.push(GameIssue {
            severity: Severity::Warning,
            path: ttdb.display().to_string(),
            message: "A graphics data file is missing. Builds are known to crash after the title screen without it.".into(),
        });
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        let is_rpf = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("rpf"));
        if is_rpf && entry.metadata().is_ok_and(|m| m.len() == 0) {
            issues.push(GameIssue {
                severity: Severity::Error,
                path: p.display().to_string(),
                message: "This archive is empty, so the copy is incomplete.".into(),
            });
        }
    }
    Some(GameInstallation { game_dir: dir.to_path_buf(), game_exe, issues })
}

fn file_name_lower(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn gather_evidence(exe: &Path, root: &Path, image: Option<&ExeImage>, build_txt: &str, product: Option<&str>) -> Vec<Evidence> {
    let exe_name = file_name_lower(exe);
    let folder = file_name_lower(root);
    let reg = registry();
    let sharers = reg.families.iter().filter(|f| f.exes.contains(&exe_name)).count();
    let mut out = Vec::new();
    for f in &reg.families {
        let mut add = |weight, detail: String| out.push(Evidence { family: f.id.clone(), detail, weight });
        if f.exes.contains(&exe_name) {
            if sharers == 1 {
                add(2, format!("Executable is named {exe_name}"));
            } else {
                add(1, format!("Executable is named {exe_name}, which {sharers} builds share"));
            }
        }
        if let Some(m) = image.and_then(|i| f.markers.iter().find(|m| i.contains(m))) {
            // Forks quote each other in comments and messages, so this only proves much when the name fits too.
            let fits = f.exes.contains(&exe_name);
            add(if fits { 5 } else { 1 }, format!("Executable contains \"{m}\""));
        }
        if let Some(t) = f.build_txt.iter().find(|t| build_txt.contains(*t)) {
            add(4, format!("BUILD.txt mentions \"{t}\""));
        }
        let name = f.name.to_ascii_lowercase();
        if product.is_some_and(|p| p.to_ascii_lowercase().contains(&name)) {
            add(3, format!("File details name it \"{}\"", product.unwrap_or_default()));
        }
        if folder.contains(&f.id) || folder.contains(&name) {
            add(1, format!("Folder is named {folder} (a hint only)"));
        }
    }
    out
}

/// Picks the family with the most evidence. Returns the runners-up too, since several forks share names.
fn decide(evidence: &[Evidence]) -> (&'static Family, Confidence, Vec<String>) {
    let mut totals: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for e in evidence {
        let t = totals.entry(&e.family).or_default();
        t.0 += e.weight;
        t.1 = t.1.max(e.weight);
    }
    let mut ranked: Vec<_> = totals.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    let Some((best, (score, strongest))) = ranked.first().copied() else {
        return (registry().unknown(), Confidence::Low, Vec::new());
    };
    let second = ranked.get(1).map(|r| r.1 .0).unwrap_or(0);
    let margin = score - second;
    let confidence = if strongest >= 4 && margin >= 3 {
        Confidence::High
    } else if strongest >= 3 && margin >= 1 {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    let others = ranked.iter().skip(1).filter(|r| score - r.1 .0 < 3).map(|r| r.0.to_string()).collect();
    let family = if score < 2 && margin == 0 { registry().unknown() } else { registry().family(best).unwrap_or(registry().unknown()) };
    (family, confidence, others)
}

fn version_token(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';'))
        .map(|t| t.trim_matches('.'))
        .find(|t| {
            let digits = t.trim_start_matches("amd-").trim_start_matches('v');
            digits.len() >= 3
                && digits.starts_with(|c: char| c.is_ascii_digit())
                && digits.contains('.')
                && digits.split('.').all(|p| p.starts_with(|c: char| c.is_ascii_digit()) && p.len() < 4)
        })
        .map(str::to_string)
}

/// `VODKA-BUILD-ID:8c65543e1b02-20261211050223;` gives `8c65543e1b02`.
fn read_stamp(image: Option<&ExeImage>) -> Option<String> {
    let text = image?.text_after("-BUILD-ID:", 64)?;
    let id = text.split([';', '-']).next()?;
    (id.len() >= 7 && id.chars().all(|c| c.is_ascii_hexdigit())).then(|| id.to_string())
}

fn read_version(root: &Path, build_txt: &str, file_version: Option<&str>) -> Option<String> {
    let first = build_txt.lines().next().unwrap_or_default();
    if let Some(v) = version_token(first) {
        return Some(v);
    }
    if let Some(commit) = first.split("commit ").nth(1).and_then(|r| r.split_whitespace().next()) {
        return Some(format!("commit {commit}"));
    }
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap_or_default();
    changelog
        .lines()
        .take(40)
        .filter(|l| l.starts_with("## "))
        .find_map(|l| version_token(&l.replace(['[', ']', '#'], " ")))
        .or_else(|| file_version.map(str::to_string))
        .or_else(|| root.file_name().and_then(|n| version_token(&n.to_string_lossy())).filter(|v| v.starts_with('v')))
}

/// Stable across rescans and corrections: depends only on the executable's name and location.
fn make_build_id(exe: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in exe.display().to_string().to_ascii_lowercase().bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    let stem: String = file_name_lower(exe)
        .trim_end_matches(".exe")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    format!("{stem}-{:08x}", hash as u32)
}

fn existing(p: PathBuf) -> Option<PathBuf> {
    p.exists().then_some(p)
}

fn find_paths(family: &Family, exe: &Path, root: &Path, bin: &Path) -> BuildPaths {
    let shader_replace = existing(bin.join("shader-replace")).or_else(|| existing(root.join("shader-replace")));
    let options = existing(root.join("options.ini"));
    let mut out = BuildPaths { shader_replace, options, ..Default::default() };

    // A launcher's own configuration is the best source, provided it is about this very executable.
    if let Some(cfg) = family.launcher_config.as_deref().and_then(expand) {
        let json: Option<serde_json::Value> = std::fs::read(&cfg).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let get = |key: &str| {
            let v = json.as_ref()?.get("paths")?.get(key)?.as_str()?;
            (!v.is_empty()).then(|| PathBuf::from(v))
        };
        let same = get("larpExe").is_some_and(|p| p.display().to_string().eq_ignore_ascii_case(&exe.display().to_string()));
        if same {
            out.data = get("dataDir").and_then(existing);
            out.cache = get("cacheDir").and_then(existing);
            out.bindings = get("bindings").or_else(|| get("gameDir").map(|g| g.join("bindings.ini")));
            out.logs = cfg.parent().and_then(|p| existing(p.join("logs")));
            out.found_by = "the build's launcher".into();
        }
    }
    if out.data.is_none() && root.join("data").is_dir() && family.launch != LaunchStyle::Darner {
        out.data = Some(root.join("data"));
        out.cache = existing(root.join("cache"));
        out.found_by = "beside the build".into();
    }
    if out.data.is_none() {
        let homes: Vec<PathBuf> = family.home.iter().filter_map(|h| expand(h)).filter(|h| h.is_dir()).collect();
        let home = homes
            .iter()
            .find(|h| h.join("data").join(TITLE_ID).join("settings.ini").is_file() || h.join("darner-settings.txt").is_file())
            .or(homes.first());
        if let Some(home) = home {
            out.data = existing(home.join("data"));
            out.cache = existing(home.join("cache"));
            out.logs = existing(home.join("logs"));
            out.settings = existing(home.join("darner-settings.txt"));
            out.found_by = "the build's default folder".into();
        }
    }
    if out.logs.is_none() {
        out.logs = existing(root.join("logs"));
    }
    if out.settings.is_none() {
        out.settings = out.data.as_ref().and_then(|d| existing(d.join(TITLE_ID).join("settings.ini")));
    }
    if out.data.is_none() && out.settings.is_none() {
        out.found_by = "not found yet; it appears after the first run".into();
    }
    out
}

const COMPONENTS: &[(&str, &str, &[&str])] = &[
    ("agility", "Direct3D 12 Agility runtime", &["D3D12/D3D12Core.dll"]),
    ("dlss", "DLSS Super Resolution", &["dlss/nvngx_dlss.dll", "nvngx_dlss.dll"]),
    ("dlss-rr", "DLSS Ray Reconstruction", &["dlss/nvngx_dlssd.dll", "nvngx_dlssd.dll"]),
    ("dlss-fg", "DLSS Frame Generation", &["streamline/nvngx_dlssg.dll", "dlss/nvngx_dlssg.dll"]),
    ("streamline", "NVIDIA Streamline", &["streamline/sl.interposer.dll", "sl.interposer.dll"]),
    ("fsr", "FSR upscaler", &["fsr/amd_fidelityfx_upscaler_dx12.dll"]),
    ("fsr-fg", "FSR frame generation", &["fsr/amd_fidelityfx_framegeneration_dx12.dll"]),
    ("xess", "XeSS upscaler", &["xess/libxess.dll"]),
    ("xess-fg", "XeSS frame generation", &["xess/libxess_fg.dll"]),
    ("mfg", "MFG Unlocker", &["mfg/MFGUnlocker.dll"]),
    ("optiscaler", "OptiScaler", &["OptiScaler.dll"]),
];

fn find_components(bin: &Path, root: &Path) -> Vec<Component> {
    let mut out = Vec::new();
    for (id, label, rels) in COMPONENTS {
        let hit = rels.iter().flat_map(|r| [bin.join(r), root.join(r)]).find(|p| p.is_file());
        if let Some(path) = hit {
            let version = read_pe_version_strings(&path).1.map(|v| v.replace(',', ".").replace(' ', ""));
            out.push(Component { id: (*id).into(), label: (*label).into(), path, version });
        }
    }
    out
}

pub fn inspect_runner_exe(exe: &Path, correction: Option<&BuildOverride>) -> Option<DetectedBuild> {
    if !exe.is_file() {
        return None;
    }
    let bin_dir = exe.parent()?.to_path_buf();
    let root_dir = if file_name_lower(&bin_dir) == "bin" { bin_dir.parent()?.to_path_buf() } else { bin_dir.clone() };
    let build_txt = std::fs::read_to_string(root_dir.join("BUILD.txt")).unwrap_or_default();
    let image = read_exe(exe);
    let (product, file_version) = read_pe_version_strings(exe);
    let mut evidence = gather_evidence(exe, &root_dir, image.as_deref(), &build_txt.to_lowercase(), product.as_deref());
    evidence.sort_by(|a, b| b.weight.cmp(&a.weight));
    let (mut family, mut confidence, alternatives) = decide(&evidence);
    if let Some(chosen) = correction.filter(|c| c.confirmed).and_then(|c| c.family.as_deref()).and_then(|f| registry().family(f)) {
        family = chosen;
        confidence = Confidence::Confirmed;
    }
    let portwatch_id = match correction.and_then(|c| c.portwatch_id.clone()) {
        Some(id) if id.is_empty() => None,
        Some(id) => Some(id),
        None => family.portwatch.clone(),
    };
    let variables = image
        .as_deref()
        .map(|i| i.variables(registry().probe_variables.iter().map(String::as_str)))
        .unwrap_or_default();
    let folder = root_dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = if family.id == "unknown" { format!("{} ({folder})", file_name_lower(exe)) } else { family.name.clone() };
    Some(DetectedBuild {
        id: make_build_id(exe),
        name,
        family: family.id.clone(),
        family_name: family.name.clone(),
        launch: family.launch,
        build_stamp: read_stamp(image.as_deref()),
        version: read_version(&root_dir, &build_txt, file_version.as_deref()),
        paths: find_paths(family, exe, &root_dir, &bin_dir),
        components: find_components(&bin_dir, &root_dir),
        exe_path: exe.to_path_buf(),
        root_dir,
        bin_dir,
        confidence,
        evidence,
        alternatives,
        portwatch_id,
        repo: family.repo.clone(),
        vendors: family.vendors.clone(),
        note: family.note.clone(),
        variables,
    })
}

/// Folders that hold thousands of files and never a build.
const SKIP: &[&str] = &["node_modules", ".git", "target", "pack", "cache", "shaders", "pipelines", "webview", "saves", "appdata"];

/// Scans only the given folders, six levels deep, without following links.
pub fn discover_in_roots(roots: &[PathBuf], corrections: &BTreeMap<String, BuildOverride>) -> DiscoveryReport {
    let mut report = DiscoveryReport::default();
    let mut seen = HashSet::new();
    for root in roots {
        if !root.is_dir() {
            report.missing_roots.push(root.clone());
            continue;
        }
        report.scanned_roots.push(root.clone());
        for entry in WalkDir::new(root)
            .max_depth(6)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_type().is_dir() || !SKIP.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()))
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let name = file_name_lower(path);
            let is_game = name == GAME_EXE;
            if !is_game && !registry().knows_exe(&name) {
                continue;
            }
            if !seen.insert(path.display().to_string().to_lowercase()) {
                continue;
            }
            if is_game {
                report.games.extend(path.parent().and_then(inspect_game_dir));
            } else {
                report.builds.extend(inspect_runner_exe(path, corrections.get(&make_build_id(path))));
            }
        }
    }
    report.builds.sort_by(|a, b| b.confidence.cmp(&a.confidence).then_with(|| a.name.cmp(&b.name)).then_with(|| a.id.cmp(&b.id)));
    report.games.sort_by_key(|g| g.issues.len());
    // Tell same-named builds apart by folder, or by full path when even the folder matches.
    for label in [|b: &DetectedBuild| b.root_dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), |b: &DetectedBuild| b.root_dir.display().to_string()] {
        let names: Vec<String> = report.builds.iter().map(|b| b.name.clone()).collect();
        for b in &mut report.builds {
            if names.iter().filter(|n| **n == b.name).count() > 1 {
                b.name = format!("{} ({})", b.name.split(" (").next().unwrap_or_default(), label(b));
            }
        }
    }
    report
}

/// Well-known folders on this PC, plus the user's own.
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = ["C:\\GTA6", "D:\\GTA6", "C:\\Games", "D:\\Games"].iter().map(PathBuf::from).collect();
    for t in ["%USERPROFILE%\\Desktop", "%USERPROFILE%\\Downloads", "%LOCALAPPDATA%\\minivi-launcher\\builds", "%LOCALAPPDATA%\\AmericasLauncher", "%LOCALAPPDATA%\\vi-tweaks-build"] {
        roots.extend(expand(t));
    }
    let managed_builds = crate::app_data_root().join("Builds");
    if !roots.contains(&managed_builds) {
        roots.push(managed_builds);
    }
    // Packaged builds usually sit directly in LocalAppData under their own name.
    if let Some(local) = expand("%LOCALAPPDATA%") {
        for entry in std::fs::read_dir(local).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let known = ["larp", "victory", "darner", "vodka", "minixs", "minivi", "sixmoon", "scarlett", "leonida", "kestrel"];
            if entry.path().is_dir() && known.iter().any(|k| name.contains(k)) && !roots.contains(&entry.path()) {
                roots.push(entry.path());
            }
        }
    }
    roots.retain(|r| r.is_dir());
    roots
}

pub fn discover_workspace(extra: &[PathBuf], corrections: &BTreeMap<String, BuildOverride>) -> DiscoveryReport {
    let mut roots: Vec<PathBuf> = Vec::new();
    for r in extra.iter().cloned().chain(default_roots()) {
        if !roots.iter().any(|x| x.display().to_string().eq_ignore_ascii_case(&r.display().to_string())) {
            roots.push(r);
        }
    }
    discover_in_roots(&roots, corrections)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write(p: PathBuf, bytes: &[u8]) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    #[test]
    fn contents_beat_a_misleading_folder_name() {
        let d = tempdir().unwrap();
        let root = d.path().join("larp-amd");
        write(root.join("bin/larp.exe"), b"MZ..LarpCity (github.com/larpcity/larp): larp build ..LARP_HDRon");
        write(root.join("BUILD.txt"), b"LarpCity v1.3.0 - Windows NVIDIA\n");
        let r = discover_in_roots(&[d.path().to_path_buf()], &Default::default());
        let b = &r.builds[0];
        assert_eq!(b.family, "larpcity");
        assert_eq!(b.confidence, Confidence::High);
        assert_eq!(b.version.as_deref(), Some("v1.3.0"));
        assert!(b.reads("LARP_HDR") && !b.reads("LARP_HDR_MAX_NITS"));
        assert_eq!(b.root_dir, root);
    }

    #[test]
    fn shared_name_without_proof_stays_low() {
        let d = tempdir().unwrap();
        write(d.path().join("thing/larp.exe"), b"MZ");
        write(d.path().join("other/victory.exe"), b"MZ");
        let r = discover_in_roots(&[d.path().to_path_buf()], &Default::default());
        assert_eq!(r.builds.len(), 2);
        assert!(r.builds.iter().all(|b| b.confidence == Confidence::Low));
        assert!(r.builds.iter().all(|b| b.family == "unknown" && b.launch == LaunchStyle::None));
    }

    #[test]
    fn user_correction_wins_and_keeps_the_id() {
        let d = tempdir().unwrap();
        let exe = d.path().join("thing/larp.exe");
        write(exe.clone(), b"MZ");
        let before = inspect_runner_exe(&exe, None).unwrap();
        let fix = BuildOverride { family: Some("cnf-larp".into()), portwatch_id: None, confirmed: true };
        let after = inspect_runner_exe(&exe, Some(&fix)).unwrap();
        assert_eq!(after.id, before.id);
        assert_eq!((after.family.as_str(), after.confidence), ("cnf-larp", Confidence::Confirmed));
    }

    #[test]
    fn files_made_by_the_first_run_are_noticed() {
        let d = tempdir().unwrap();
        let exe = d.path().join("larp.exe");
        std::fs::write(&exe, "MZ").unwrap();
        let mut b = inspect_runner_exe(&exe, None).unwrap();
        b.paths = BuildPaths::default();
        std::fs::create_dir_all(d.path().join("data").join(TITLE_ID)).unwrap();
        std::fs::write(d.path().join("data").join(TITLE_ID).join("settings.ini"), "").unwrap();
        assert!(b.refresh_paths());
        assert!(b.paths.settings.is_some() && !b.refresh_paths());
    }

    #[test]
    fn components_installed_later_are_noticed() {
        let d = tempdir().unwrap();
        let exe = d.path().join("vi-tweaks-build.exe");
        std::fs::write(&exe, b"MZ VI-TWEAKS-BUILD-ID:abc123;").unwrap();
        let mut b = inspect_runner_exe(&exe, None).unwrap();
        assert!(b.components.is_empty());

        for rel in [
            "dlss/nvngx_dlss.dll",
            "streamline/sl.interposer.dll",
            "mfg/MFGUnlocker.dll",
            "fsr/amd_fidelityfx_upscaler_dx12.dll",
        ] {
            write(d.path().join(rel), b"MZ");
        }
        assert!(b.refresh_paths());
        assert!(b.component("dlss").is_some());
        assert!(b.component("streamline").is_some());
        assert!(b.component("mfg").is_some());
        assert!(b.component("fsr").is_some());
        assert!(!b.refresh_paths());

        std::fs::remove_file(d.path().join("mfg/MFGUnlocker.dll")).unwrap();
        assert!(b.refresh_paths());
        assert!(b.component("mfg").is_none());
    }

    #[test]
    fn data_beside_the_build_is_found() {
        let d = tempdir().unwrap();
        write(d.path().join("b/bin/larp.exe"), b"MZ");
        write(d.path().join("b/BUILD.txt"), b"larp.exe built 2026; checkout at commit 67a25de with 0 files");
        write(d.path().join("b/data/7952987A/settings.ini"), b"[picture]\n");
        let r = discover_in_roots(&[d.path().to_path_buf()], &Default::default());
        let b = &r.builds[0];
        assert_eq!(b.family, "cnf-larp");
        assert_eq!(b.version.as_deref(), Some("commit 67a25de"));
        assert!(b.paths.settings.as_ref().unwrap().ends_with("b/data/7952987A/settings.ini"));
    }

    #[test]
    fn damaged_game_folder_reports_issues() {
        let d = tempdir().unwrap();
        write(d.path().join("game").join(GAME_EXE), b"MZ");
        write(d.path().join("game/x.rpf"), b"");
        let r = discover_in_roots(&[d.path().to_path_buf(), d.path().join("nope")], &Default::default());
        assert_eq!(r.games.len(), 1);
        assert_eq!(r.games[0].issues.len(), 3);
        assert_eq!(r.missing_roots.len(), 1);
    }

    #[test]
    fn version_tokens() {
        assert_eq!(version_token("tag amd-4.6.1, commit").as_deref(), Some("amd-4.6.1"));
        assert_eq!(version_token("larp.exe built 2026-12-05 18:12:45"), None);
        assert_eq!(version_token("0.6.0 - 2026-12-11").as_deref(), Some("0.6.0"));
    }
}
