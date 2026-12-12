//! The app's own settings file.
use crate::transaction::write_atomic;
use crate::visual::{built_in_presets, VisualPreset, VisualSettings};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 2;

/// The user's correction when detection got a build wrong.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildOverride {
    #[serde(default)]
    pub family: Option<String>,
    /// PortWatch entry to compare against. An empty string means none.
    #[serde(default)]
    pub portwatch_id: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
}

/// Which metrics appear in VI Tweaks' customizable in-game performance HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerfHudOptions {
    pub enabled: bool,
    /// "top-left", "top-right", "bottom-left", or "bottom-right".
    pub corner: String,
    pub fps: bool,
    pub fg_fps: bool,
    pub frame_time_ms: bool,
    pub frames: bool,
    pub low_1: bool,
    pub vram: bool,
    pub gpu: bool,
    pub cpu: bool,
}

impl Default for PerfHudOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            corner: "top-left".into(),
            fps: true,
            fg_fps: true,
            frame_time_ms: true,
            frames: true,
            low_1: false,
            vram: false,
            gpu: false,
            cpu: false,
        }
    }
}

/// How a build is started. Graphics options live in the build's own settings file, not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchOptions {
    /// "series-x" or "series-s".
    pub console: String,
    pub skip_intro: bool,
    /// MB. None leaves it to the game.
    pub stream_budget_mb: Option<u32>,
    /// Make the window borderless and fill the screen once it appears.
    pub borderless: bool,
    /// The screen to move the window to once it appears. None leaves it where the build puts it.
    pub screen: Option<crate::ScreenChoice>,
    /// Load the VI Tweaks hook, on builds that accept one.
    pub use_hook: bool,
    /// The build's own panel of frame rates and times: "off", "simple" or "full".
    pub perf_overlay: String,
    /// Customizable VI Tweaks performance HUD metrics (FPS, FG FPS, ms, frames, etc.).
    pub perf_hud: PerfHudOptions,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            console: "series-x".into(),
            skip_intro: true,
            stream_budget_mb: None,
            borderless: false,
            screen: None,
            use_hook: false,
            perf_overlay: "off".into(),
            perf_hud: PerfHudOptions::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    /// Replaces the theme's accent, as `#rrggbb`.
    pub accent: Option<String>,
    pub reduce_motion: bool,
    pub compact_sidebar: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { theme: "graphite".into(), accent: None, reduce_motion: false, compact_sidebar: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub game_dir: Option<PathBuf>,
    pub active_build_id: Option<String>,
    pub search_roots: Vec<PathBuf>,
    /// Allow VI Tweaks to contact PortWatch and GitHub.
    pub online: bool,
    pub appearance: Appearance,
    pub presets: Vec<VisualPreset>,
    /// Used when a build has no look of its own.
    pub default_look: VisualSettings,
    pub looks: BTreeMap<String, VisualSettings>,
    pub launch: BTreeMap<String, LaunchOptions>,
    pub build_overrides: BTreeMap<String, BuildOverride>,
    pub saved_mods: Vec<String>,
    /// Back up a build's saves each time it is started from here.
    pub back_up_saves: bool,
    /// Launch settings from version 1 that no longer have a direct equivalent. Kept so nothing is lost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy_profiles: Option<serde_json::Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            game_dir: None,
            active_build_id: None,
            search_roots: Vec::new(),
            online: true,
            appearance: Appearance::default(),
            presets: built_in_presets(),
            default_look: VisualSettings::default(),
            looks: BTreeMap::new(),
            launch: BTreeMap::new(),
            build_overrides: BTreeMap::new(),
            saved_mods: Vec::new(),
            back_up_saves: false,
            legacy_profiles: None,
        }
    }
}

impl AppConfig {
    pub fn look_for(&self, build_id: Option<&str>) -> VisualSettings {
        build_id.and_then(|id| self.looks.get(id)).copied().unwrap_or(self.default_look)
    }
    pub fn launch_for(&self, build_id: &str) -> LaunchOptions {
        self.launch.get(build_id).cloned().unwrap_or_default()
    }

    fn repaired(mut self) -> Self {
        self.version = CONFIG_VERSION;
        self.default_look = self.default_look.clamped();
        self.looks.values_mut().for_each(|l| *l = l.clamped());
        let mut presets = built_in_presets();
        presets.extend(self.presets.into_iter().filter(|p| !p.built_in).map(|mut p| {
            p.settings = p.settings.clamped();
            p
        }));
        self.presets = presets;
        for opts in self.launch.values_mut() {
            if !matches!(opts.perf_hud.corner.as_str(), "top-left" | "top-right" | "bottom-left" | "bottom-right") {
                opts.perf_hud.corner = "top-left".into();
            }
        }
        self
    }
}

fn family_from_v1(name: &str) -> Option<String> {
    let id = match name {
        "Vodka" => "vodka",
        "LarpCity" => "larpcity",
        "LarpAmd" => "larp-amd",
        "LarpCnf" => "cnf-larp",
        "MiniXs" => "minixs",
        "Darner" => "darner",
        "Sixmoon" => "sixmoon",
        "ScarlettPort" => "scarlettport",
        "Whiplash" => "whiplash",
        "Mandy" => "mandy",
        "ReVictory" => "revictory",
        "Victory" => "victory",
        "FoxHound" => "foxhound",
        _ => return None,
    };
    Some(id.into())
}

/// Version 1 shipped these presets itself; anything else was made by the user.
const V1_BUILT_IN: &[&str] = &["vivid-vice", "hdr-reference", "clean-cinematic", "8gb-sharp"];

fn migrate_v1(v: &serde_json::Value) -> AppConfig {
    let text = |key: &str| v.get(key).and_then(|x| x.as_str()).map(str::to_string);
    let mut cfg = AppConfig {
        game_dir: text("game_dir").map(PathBuf::from),
        active_build_id: text("active_build_id"),
        online: v.get("portwatch_sync_enabled").and_then(|x| x.as_bool()).unwrap_or(true),
        ..Default::default()
    };
    if let Some(roots) = v.get("custom_search_roots").and_then(|x| x.as_array()) {
        cfg.search_roots = roots.iter().filter_map(|r| r.as_str()).map(PathBuf::from).collect();
    }
    if let Some(live) = v.get("live_visual") {
        cfg.default_look = VisualSettings::from_v1(live);
    }
    for p in v.get("presets").and_then(|x| x.as_array()).into_iter().flatten() {
        let id = p.get("id").and_then(|x| x.as_str()).unwrap_or_default();
        let Some(settings) = p.get("config") else { continue };
        if !id.is_empty() && !V1_BUILT_IN.contains(&id) {
            cfg.presets.push(VisualPreset {
                id: id.into(),
                name: p.get("name").and_then(|x| x.as_str()).unwrap_or(id).into(),
                description: p.get("description").and_then(|x| x.as_str()).unwrap_or_default().into(),
                built_in: false,
                settings: VisualSettings::from_v1(settings),
            });
        }
    }
    for (id, profile) in v.get("build_profiles").and_then(|x| x.as_object()).into_iter().flatten() {
        let d = LaunchOptions::default();
        cfg.launch.insert(id.clone(), LaunchOptions {
            console: profile.get("console_mode").and_then(|x| x.as_str()).filter(|c| *c == "series-s").unwrap_or("series-x").into(),
            skip_intro: profile.get("skip_intro").and_then(|x| x.as_bool()).unwrap_or(d.skip_intro),
            stream_budget_mb: profile.get("stream_budget_mb").and_then(|x| x.as_u64()).map(|x| x as u32),
            borderless: profile.get("borderless").and_then(|x| x.as_bool()).unwrap_or(d.borderless),
            screen: None,
            perf_overlay: "off".into(),
            perf_hud: PerfHudOptions::default(),
            use_hook: false,
        });
        cfg.legacy_profiles = v.get("build_profiles").cloned();
    }
    for (id, o) in v.get("build_overrides").and_then(|x| x.as_object()).into_iter().flatten() {
        cfg.build_overrides.insert(id.clone(), BuildOverride {
            family: o.get("family").and_then(|x| x.as_str()).and_then(family_from_v1),
            portwatch_id: o.get("portwatch_id").and_then(|x| x.as_str()).map(str::to_string),
            confirmed: o.get("confirmed").and_then(|x| x.as_bool()).unwrap_or(false),
        });
    }
    cfg
}

pub fn app_data_root() -> PathBuf {
    std::env::var_os("VITWEAKS_HOME").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("VITweaks")
    })
}

pub fn config_path() -> PathBuf {
    app_data_root().join("config.json")
}

pub struct Loaded {
    pub config: AppConfig,
    /// Something the user should be told, such as a damaged file that was set aside.
    pub notice: Option<String>,
}

/// Never fails: a damaged file is kept beside the new one and defaults are used.
pub fn load_config(path: &Path) -> Loaded {
    let Ok(raw) = std::fs::read(path) else {
        return Loaded { config: AppConfig::default(), notice: None };
    };
    let parsed = serde_json::from_slice::<serde_json::Value>(&raw).map_err(anyhow::Error::from).and_then(|v| {
        let version = v.get("version").and_then(|x| x.as_u64()).unwrap_or(1);
        if version == 1 {
            std::fs::write(path.with_extension("v1.json"), &raw).context("cannot keep a copy of the old settings")?;
            Ok((migrate_v1(&v), true))
        } else {
            Ok((serde_json::from_value::<AppConfig>(v)?, false))
        }
    });
    match parsed {
        Ok((cfg, migrated)) => Loaded {
            config: cfg.repaired(),
            notice: migrated.then(|| "Your settings were moved to the new format. The old file was kept.".into()),
        },
        Err(e) => {
            let aside = path.with_extension(format!("damaged-{}.json", chrono::Utc::now().format("%Y%m%d%H%M%S")));
            let kept = std::fs::copy(path, &aside).is_ok();
            let where_ = if kept { format!(" It was kept as {}.", aside.display()) } else { String::new() };
            Loaded { config: AppConfig::default(), notice: Some(format!("Your settings file could not be read ({e}), so defaults are in use.{where_}")) }
        }
    }
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(cfg)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn version_1_settings_are_carried_over() {
        let d = tempdir().unwrap();
        let p = d.path().join("config.json");
        let v1 = r#"{"game_dir":"C:\\G\\game","game_exe":null,"active_build_id":"vodka-993a26e3","custom_search_roots":["C:\\GTA6"],
            "portwatch_sync_enabled":false,"live_visual":{"postfx_enabled":1,"vibrancy":0.28,"contrast":1.07},
            "presets":[{"id":"vivid-vice","name":"x","description":"","config":{}},{"id":"mine","name":"Mine","description":"d","config":{"vibrancy":0.5}}],
            "build_profiles":{"vodka-993a26e3":{"console_mode":"series-s","skip_intro":true,"stream_budget_mb":2200,"borderless":true,"upscaler":"dlss"}},
            "build_overrides":{"a":{"family":"LarpCnf","confirmed":true}}}"#;
        std::fs::write(&p, v1).unwrap();
        let l = load_config(&p);
        assert!(l.notice.is_some());
        let c = l.config;
        assert_eq!(c.active_build_id.as_deref(), Some("vodka-993a26e3"));
        assert!(!c.online);
        assert!((c.default_look.vibrance - 0.28).abs() < 1e-5);
        let custom: Vec<_> = c.presets.iter().filter(|p| !p.built_in).map(|p| p.id.as_str()).collect();
        assert_eq!(custom, ["mine"]);
        assert_eq!(c.launch["vodka-993a26e3"].console, "series-s");
        assert_eq!(c.launch["vodka-993a26e3"].stream_budget_mb, Some(2200));
        assert_eq!(c.build_overrides["a"].family.as_deref(), Some("cnf-larp"));
        assert!(c.legacy_profiles.is_some());
        assert!(d.path().join("config.v1.json").is_file());
        save_config(&p, &c).unwrap();
        let again = load_config(&p);
        assert!(again.notice.is_none());
        assert_eq!(again.config, c);
    }

    #[test]
    fn damaged_settings_are_kept_and_defaults_used() {
        let d = tempdir().unwrap();
        let p = d.path().join("config.json");
        std::fs::write(&p, "{ not json").unwrap();
        let l = load_config(&p);
        assert_eq!(l.config, AppConfig::default());
        assert!(l.notice.unwrap().contains("could not be read"));
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let c: AppConfig = serde_json::from_str(r#"{"version":2}"#).unwrap();
        assert_eq!(c, AppConfig::default());
        let l: LaunchOptions = serde_json::from_str("{}").unwrap();
        assert!(!l.perf_hud.enabled && l.perf_hud.fps && l.perf_hud.fg_fps && l.perf_hud.frame_time_ms && l.perf_hud.frames);
    }
}
