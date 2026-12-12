use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum BuildFamily {
    Vodka,
    LarpCity,
    LarpAmd,
    LarpCnf,
    MiniXs,
    Darner,
    Sixmoon,
    ScarlettPort,
    Whiplash,
    Mandy,
    ReVictory,
    Victory,
    FoxHound,
    Custom,
}

impl BuildFamily {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Vodka => "VODKA",
            Self::LarpCity => "LarpCity",
            Self::LarpAmd => "Larp-AMD",
            Self::LarpCnf => "CNF-Larp",
            Self::MiniXs => "MiniXS",
            Self::Darner => "Darner",
            Self::Sixmoon => "Sixmoon",
            Self::ScarlettPort => "ScarlettPort",
            Self::Whiplash => "Whiplash",
            Self::Mandy => "Mandy",
            Self::ReVictory => "ReVIctory",
            Self::Victory => "VIctory",
            Self::FoxHound => "FoxHound",
            Self::Custom => "Custom Runner",
        }
    }

    pub fn portwatch_id_hint(&self) -> &'static str {
        match self {
            Self::Vodka => "vodka",
            Self::LarpCity | Self::LarpCnf => "cnf",
            Self::LarpAmd => "larp-amd",
            Self::MiniXs => "minixs",
            Self::Darner => "darner",
            Self::Sixmoon => "sixmoon",
            Self::ScarlettPort => "scarlettport",
            Self::Whiplash => "whiplash",
            Self::Mandy => "mandy",
            Self::ReVictory => "revictory",
            Self::Victory => "victory-nvidia",
            Self::FoxHound => "foxhound",
            Self::Custom => "",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameIntegrityIssue {
    pub severity: String, // "error" | "warning"
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameInstallation {
    pub game_dir: PathBuf,
    pub game_exe: PathBuf,
    pub exe_size_bytes: u64,
    pub has_microsoft_config: bool,
    pub has_pack_dir: bool,
    pub has_ttdb_graphics: bool,
    pub rpf_count: usize,
    pub issues: Vec<GameIntegrityIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedBuild {
    pub id: String,
    pub name: String,
    pub family: BuildFamily,
    pub exe_path: PathBuf,
    pub root_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub version_tag: Option<String>,
    pub settings_ini_path: Option<PathBuf>,
    pub options_ini_path: Option<PathBuf>,
    pub darner_settings_path: Option<PathBuf>,
    pub shader_replace_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub logs_dir: Option<PathBuf>,
    pub mods_dir: Option<PathBuf>,
    pub has_agility_sdk: bool,
    pub has_dlss: bool,
    pub has_fsr: bool,
    pub has_xess: bool,
    pub has_streamline: bool,
    pub has_optiscaler: bool,
    pub has_mfg_unlocker: bool,
    pub supports_shader_replace: bool,
    pub supports_native_preload: bool,
    /// "high" | "medium" | "low" — how many independent signals agreed on this identification.
    #[serde(default = "default_confidence")]
    pub confidence: String,
    /// Human-readable detection signals that fired (exe name, BUILD.txt, folders, bundled DLLs).
    #[serde(default)]
    pub detection_signals: Vec<String>,
    /// PortWatch effort id hint used to join community data (e.g. "vodka", "cnf").
    #[serde(default)]
    pub portwatch_id: Option<String>,
    /// True when matched only by user-picked folder heuristics rather than a known runner exe.
    #[serde(default)]
    pub manual: bool,
    /// ProductName / FileDescription extracted from PE version resource when present.
    #[serde(default)]
    pub pe_product_name: Option<String>,
    /// FileVersion / ProductVersion extracted from PE version resource when present.
    #[serde(default)]
    pub pe_file_version: Option<String>,
}

fn default_confidence() -> String {
    "medium".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub games: Vec<GameInstallation>,
    pub builds: Vec<DetectedBuild>,
    pub scanned_roots: Vec<PathBuf>,
}

/// Validates a directory containing `game_scarlett_master.exe` strictly read-only.
pub fn inspect_game_dir(dir: &Path) -> Option<GameInstallation> {
    let exe = dir.join("game_scarlett_master.exe");
    let meta = std::fs::metadata(&exe).ok()?;
    if !meta.is_file() {
        return None;
    }

    let mut issues = Vec::new();
    let has_microsoft_config = dir.join("MicrosoftGame.Config").is_file();
    let has_pack_dir = dir.join("pack").is_dir();
    let ttdb_path = dir.join("data").join("ttdb").join("graphics").join("ttdb_graphics.ttpf");
    let has_ttdb_graphics = ttdb_path.is_file();

    if !has_pack_dir {
        issues.push(GameIntegrityIssue {
            severity: "error".into(),
            path: dir.join("pack").display().to_string(),
            message: "Missing pack\\ folder required for title boot.".into(),
        });
    }
    if !has_ttdb_graphics {
        issues.push(GameIntegrityIssue {
            severity: "warning".into(),
            path: ttdb_path.display().to_string(),
            message: "Missing data\\ttdb\\graphics\\ttdb_graphics.ttpf (causes +0x3e42541 crash after title screen).".into(),
        });
    }

    let mut rpf_count = 0usize;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("rpf")).unwrap_or(false) {
                rpf_count += 1;
                if let Ok(m) = entry.metadata() {
                    if m.len() == 0 {
                        issues.push(GameIntegrityIssue {
                            severity: "error".into(),
                            path: p.display().to_string(),
                            message: "0-byte truncated .rpf archive detected.".into(),
                        });
                    }
                }
            }
        }
    }

    Some(GameInstallation {
        game_dir: dir.to_path_buf(),
        game_exe: exe,
        exe_size_bytes: meta.len(),
        has_microsoft_config,
        has_pack_dir,
        has_ttdb_graphics,
        rpf_count,
        issues,
    })
}

fn first_existing_dir(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_dir()).cloned()
}

fn first_existing_file(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

fn detect_build_family(exe_path: &Path, root_dir: &Path) -> BuildFamily {
    let fname = exe_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let root_lower = root_dir.display().to_string().to_ascii_lowercase();

    match fname.as_str() {
        "vodka.exe" => BuildFamily::Vodka,
        "darner.exe" => BuildFamily::Darner,
        "minixs.exe" | "minivi.exe" => BuildFamily::MiniXs,
        "foxhound.exe" => BuildFamily::FoxHound,
        "sixmoon.exe" => BuildFamily::Sixmoon,
        "scarlettport-runtime.exe" => BuildFamily::ScarlettPort,
        "whiplash.exe" => BuildFamily::Whiplash,
        "leonida.exe" => BuildFamily::Mandy,
        "larp.exe" => {
            let build_txt = std::fs::read_to_string(root_dir.join("BUILD.txt"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if root_lower.contains("amd") || build_txt.contains("larp-amd") {
                BuildFamily::LarpAmd
            } else if build_txt.contains("larpcity") || root_lower.contains("community") {
                BuildFamily::LarpCity
            } else {
                BuildFamily::LarpCnf
            }
        }
        "victory.exe" => {
            if root_dir.join("whiplash-runtime.json").is_file() || root_lower.contains("whiplash") {
                BuildFamily::Whiplash
            } else if root_lower.contains("revictory") || root_dir.join("victory.toml").is_file() {
                BuildFamily::ReVictory
            } else {
                BuildFamily::Victory
            }
        }
        _ => BuildFamily::Custom,
    }
}

fn read_pe_version_strings(exe_path: &Path) -> (Option<String>, Option<String>) {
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

fn read_version_tag(root_dir: &Path, family: BuildFamily) -> Option<String> {
    let build_txt = root_dir.join("BUILD.txt");
    if let Ok(content) = std::fs::read_to_string(&build_txt) {
        if let Some(first) = content.lines().next() {
            let t = first.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    let changelog = root_dir.join("CHANGELOG.md");
    if family == BuildFamily::Vodka {
        if let Ok(content) = std::fs::read_to_string(&changelog) {
            for line in content.lines().take(20) {
                if line.starts_with("## ") {
                    return Some(line.trim_start_matches('#').trim().to_string());
                }
            }
        }
    }
    None
}

fn make_build_id(family: BuildFamily, exe_path: &Path) -> String {
    let norm = exe_path.display().to_string().to_ascii_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in norm.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    format!("{}-{:08x}", family.portwatch_id_hint(), (hash & 0xffff_ffff) as u32)
}

pub fn inspect_runner_exe(exe_path: &Path) -> Option<DetectedBuild> {
    if !exe_path.is_file() {
        return None;
    }
    let bin_dir = exe_path.parent()?.to_path_buf();
    let root_dir = if bin_dir
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("bin"))
        .unwrap_or(false)
    {
        bin_dir.parent().unwrap_or(&bin_dir).to_path_buf()
    } else {
        bin_dir.clone()
    };

    let family = detect_build_family(exe_path, &root_dir);
    let local_app = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    let appdata_sub = match family {
        BuildFamily::Darner => first_existing_dir(&[local_app.join("darner-ldr"), local_app.join("darner")])
            .unwrap_or_else(|| local_app.join("darner")),
        BuildFamily::MiniXs => first_existing_dir(&[local_app.join("victory-minivi"), local_app.join("MiniXS")])
            .unwrap_or_else(|| local_app.join("victory-minivi")),
        BuildFamily::Sixmoon => local_app.join("sixmoon"),
        BuildFamily::ScarlettPort => local_app.join("scarlett"),
        BuildFamily::Mandy => local_app.join("Leonida").join("d3d12"),
        BuildFamily::ReVictory => local_app.join("revictory"),
        BuildFamily::Victory => local_app.join("victory"),
        _ => local_app.join("larp"),
    };

    let settings_ini_path = first_existing_file(&[
        root_dir.join("settings.ini"),
        bin_dir.join("settings.ini"),
        root_dir.join("data").join("7952987A").join("settings.ini"),
        appdata_sub.join("data").join("7952987A").join("settings.ini"),
        appdata_sub.join("sixmoon-settings.txt"),
        appdata_sub.join("overlay.txt"),
    ]);

    let options_ini_path = first_existing_file(&[
        root_dir.join("options.ini"),
        bin_dir.join("options.ini"),
    ]);

    let darner_settings_path = if family == BuildFamily::Darner {
        first_existing_file(&[
            appdata_sub.join("darner-settings.txt"),
            local_app.join("darner").join("darner-settings.txt"),
            local_app.join("darner-ldr").join("darner-settings.txt"),
            root_dir.join("darner-settings.txt"),
        ])
    } else {
        None
    };

    let shader_replace_dir = first_existing_dir(&[
        bin_dir.join("shader-replace"),
        root_dir.join("shader-replace"),
    ]);

    let cache_dir = first_existing_dir(&[
        root_dir.join("cache"),
        appdata_sub.join("cache-minixs"),
        appdata_sub.join("cache-2"),
        appdata_sub.join("cache"),
        appdata_sub.join("cache-next"),
    ]);

    let data_dir = first_existing_dir(&[
        root_dir.join("data"),
        appdata_sub.join("data"),
    ]);

    let logs_dir = first_existing_dir(&[
        root_dir.join("logs"),
        bin_dir.join("logs"),
        appdata_sub.join("logs"),
    ]);

    let mods_dir = first_existing_dir(&[
        root_dir.join("mods"),
        bin_dir.join("mods"),
        appdata_sub.join("mods"),
    ]);

    let has_agility_sdk = bin_dir.join("D3D12").join("D3D12Core.dll").is_file()
        || root_dir.join("D3D12").join("D3D12Core.dll").is_file();
    let has_dlss = bin_dir.join("dlss").join("nvngx_dlss.dll").is_file()
        || root_dir.join("dlss").join("nvngx_dlss.dll").is_file()
        || appdata_sub.join("nvidia-sdk").join("Streamline").is_dir();
    let has_fsr = bin_dir.join("fsr").join("amd_fidelityfx_upscaler_dx12.dll").is_file()
        || root_dir.join("fsr").join("amd_fidelityfx_upscaler_dx12.dll").is_file()
        || appdata_sub.join("amd-fidelityfx").join("amd_fidelityfx_upscaler_dx12.dll").is_file();
    let has_xess = bin_dir.join("xess").join("libxess_fg.dll").is_file()
        || root_dir.join("xess").join("libxess_fg.dll").is_file();
    let has_streamline = bin_dir.join("streamline").join("sl.interposer.dll").is_file()
        || root_dir.join("streamline").join("sl.interposer.dll").is_file()
        || appdata_sub.join("nvidia-sdk").join("Streamline").join("bin").join("x64").join("sl.interposer.dll").is_file();
    let has_optiscaler = bin_dir.join("OptiScaler.ini").is_file()
        || root_dir.join("OptiScaler.ini").is_file()
        || bin_dir.join("OptiScaler.dll").is_file();
    let has_mfg_unlocker = bin_dir.join("mfg").join("MFGUnlocker.dll").is_file()
        || root_dir.join("mfg").join("MFGUnlocker.dll").is_file()
        || bin_dir.join("winmm.dll").is_file()
        || appdata_sub.join("mfg-unlocker").is_dir();

    let supports_shader_replace = matches!(
        family,
        BuildFamily::Vodka | BuildFamily::LarpCity | BuildFamily::LarpAmd | BuildFamily::LarpCnf | BuildFamily::MiniXs | BuildFamily::Darner | BuildFamily::Sixmoon
    );
    let supports_native_preload = matches!(
        family,
        BuildFamily::Vodka | BuildFamily::LarpCity | BuildFamily::LarpAmd | BuildFamily::MiniXs | BuildFamily::Darner | BuildFamily::Sixmoon | BuildFamily::ScarlettPort | BuildFamily::ReVictory | BuildFamily::Victory
    );

    let folder_hint = root_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Runner");
    let is_americas = exe_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("AmericasLauncher.exe"))
        .unwrap_or(false);
    let display = if is_americas {
        "Americas Launcher".to_string()
    } else if folder_hint.eq_ignore_ascii_case("game") {
        family.display_name().to_string()
    } else {
        format!("{} ({})", family.display_name(), folder_hint)
    };

    let (pe_product_name, pe_file_version) = read_pe_version_strings(exe_path);

    // Multi-signal identification: never folder name alone.
    let mut signals: Vec<String> = Vec::new();
    if let Some(fname) = exe_path.file_name().and_then(|s| s.to_str()) {
        signals.push(format!("runner executable: {fname}"));
    }
    if let Some(ref prod) = pe_product_name {
        signals.push(format!("PE metadata: {prod}"));
    }
    if let Some(ref ver) = pe_file_version {
        signals.push(format!("PE version: {ver}"));
    }
    if root_dir.join("BUILD.txt").is_file() {
        signals.push("BUILD.txt version marker".to_string());
    }
    if root_dir.join("victory.toml").is_file() {
        signals.push("victory.toml marker".to_string());
    }
    if settings_ini_path.is_some() {
        signals.push("settings.ini present".to_string());
    }
    if shader_replace_dir.is_some() {
        signals.push("shader-replace folder".to_string());
    }
    if cache_dir.is_some() {
        signals.push("cache folder".to_string());
    }
    let mut dll_hits = 0usize;
    for found in [has_agility_sdk, has_dlss, has_fsr, has_xess, has_streamline, has_optiscaler, has_mfg_unlocker] {
        if found {
            dll_hits += 1;
        }
    }
    if dll_hits > 0 {
        signals.push(format!("{dll_hits} bundled graphics component(s) detected"));
    }
    if is_americas {
        signals.push("launcher app: manages Darner/FoxHound/ReVIctory/CNF runners itself".to_string());
    }
    let confidence = if signals.len() >= 3 {
        "high".to_string()
    } else if signals.len() >= 2 {
        "medium".to_string()
    } else {
        "low".to_string()
    };
    let portwatch_hint = family.portwatch_id_hint();
    let portwatch_id = if portwatch_hint.is_empty() { None } else { Some(portwatch_hint.to_string()) };

    Some(DetectedBuild {
        id: make_build_id(family, exe_path),
        name: display,
        family,
        exe_path: exe_path.to_path_buf(),
        root_dir: root_dir.clone(),
        bin_dir,
        version_tag: read_version_tag(&root_dir, family).or_else(|| pe_file_version.clone()),
        settings_ini_path,
        options_ini_path,
        darner_settings_path,
        shader_replace_dir,
        cache_dir,
        data_dir,
        logs_dir,
        mods_dir,
        has_agility_sdk,
        has_dlss,
        has_fsr,
        has_xess,
        has_streamline,
        has_optiscaler,
        has_mfg_unlocker,
        supports_shader_replace,
        supports_native_preload,
        confidence,
        detection_signals: signals,
        portwatch_id,
        manual: false,
        pe_product_name,
        pe_file_version,
    })
}

const KNOWN_RUNNER_EXES: &[&str] = &[
    "vodka.exe",
    "larp.exe",
    "darner.exe",
    "victory.exe",
    "minixs.exe",
    "minivi.exe",
    "foxhound.exe",
    "sixmoon.exe",
    "scarlettport-runtime.exe",
    "whiplash.exe",
    "leonida.exe",
    "leila.exe",
    "americaslauncher.exe",
];

/// Scans only the supplied root directories without touching host system directories.
pub fn discover_in_roots(roots: &[PathBuf]) -> DiscoveryReport {
    let mut seen_games = HashSet::new();
    let mut seen_exes = HashSet::new();
    let mut games = Vec::new();
    let mut builds = Vec::new();

    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for entry in WalkDir::new(root)
            .max_depth(4)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = fname.to_ascii_lowercase();
            if lower == "game_scarlett_master.exe" {
                if let Some(parent) = path.parent() {
                    let norm = parent.display().to_string().to_ascii_lowercase();
                    if seen_games.insert(norm) {
                        if let Some(game) = inspect_game_dir(parent) {
                            games.push(game);
                        }
                    }
                }
            } else if KNOWN_RUNNER_EXES.contains(&lower.as_str()) {
                let norm = path.display().to_string().to_ascii_lowercase();
                if seen_exes.insert(norm) {
                    if let Some(build) = inspect_runner_exe(path) {
                        builds.push(build);
                    }
                }
            }
        }
    }

    DiscoveryReport {
        games,
        builds,
        scanned_roots: roots.to_vec(),
    }
}

/// Scans standard locations and user-provided search roots to locate GTA 6 dumps & runners.
pub fn discover_workspace(extra_roots: &[PathBuf]) -> DiscoveryReport {
    let mut roots = Vec::new();
    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let user_profile = std::env::var_os("USERPROFILE").map(PathBuf::from);

    for p in extra_roots {
        if p.is_dir() && !roots.contains(p) {
            roots.push(p.clone());
        }
    }
    for default_root in [
        PathBuf::from(r"C:\GTA6"),
        PathBuf::from(r"C:\Games"),
        PathBuf::from(r"D:\Games"),
        PathBuf::from(r"D:\GTA6"),
    ] {
        if default_root.is_dir() && !roots.contains(&default_root) {
            roots.push(default_root);
        }
    }
    if let Some(ref up) = user_profile {
        for sub in ["Desktop", "Downloads"] {
            let candidate = up.join(sub);
            if candidate.is_dir() && !roots.contains(&candidate) {
                roots.push(candidate);
            }
        }
    }
    if let Some(ref la) = local_app {
        for sub in [
            "CNF-Larp",
            "CNF-Larp-Community",
            "CNF-Larp-AMD",
            "larp",
            "darner",
            "darner-ldr",
            "victory",
            "victory-minivi",
            "sixmoon",
            "scarlett",
            "Leonida",
            "revictory",
            "MiniXS",
            "VIctoryBogdy",
            "AmericasLauncher",
            "americas-launcher",
            "Leila",
        ] {
            let candidate = la.join(sub);
            if candidate.is_dir() && !roots.contains(&candidate) {
                roots.push(candidate);
            }
        }
    }

    discover_in_roots(&roots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn discovers_mock_game_and_runners() {
        let dir = tempdir().unwrap();
        let game = dir.path().join("game");
        std::fs::create_dir_all(game.join("pack")).unwrap();
        std::fs::create_dir_all(game.join("data/ttdb/graphics")).unwrap();
        std::fs::write(game.join("game_scarlett_master.exe"), b"MZ").unwrap();
        std::fs::write(game.join("data/ttdb/graphics/ttdb_graphics.ttpf"), b"123").unwrap();
        std::fs::write(game.join("darner.exe"), b"MZ").unwrap();

        let vodka = dir.path().join("vodka-win64");
        std::fs::create_dir_all(vodka.join("shader-replace")).unwrap();
        std::fs::create_dir_all(vodka.join("mfg")).unwrap();
        std::fs::write(vodka.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(vodka.join("mfg/MFGUnlocker.dll"), b"MZ").unwrap();

        let sixmoon = dir.path().join("sixmoon");
        std::fs::create_dir_all(&sixmoon).unwrap();
        std::fs::write(sixmoon.join("sixmoon.exe"), b"MZ").unwrap();

        let scarlett = dir.path().join("scarlettport/runtime");
        std::fs::create_dir_all(&scarlett).unwrap();
        std::fs::write(scarlett.join("ScarlettPort-Runtime.exe"), b"MZ").unwrap();

        let report = discover_in_roots(&[dir.path().to_path_buf()]);
        assert_eq!(report.games.len(), 1);
        assert!(report.games[0].issues.is_empty());
        assert_eq!(report.builds.len(), 4);
        assert!(report.builds.iter().any(|b| b.family == BuildFamily::Vodka && b.has_mfg_unlocker));
        assert!(report.builds.iter().any(|b| b.family == BuildFamily::Darner && b.supports_native_preload));
        assert!(report.builds.iter().any(|b| b.family == BuildFamily::Sixmoon && b.supports_native_preload));
        assert!(report.builds.iter().any(|b| b.family == BuildFamily::ScarlettPort));
    }
}
