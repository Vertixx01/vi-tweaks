use crate::discovery::BuildFamily;
use crate::ipc::LiveVisualConfig;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuildOverride {
    #[serde(default)]
    pub family: Option<BuildFamily>,
    #[serde(default)]
    pub portwatch_id: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub config: LiveVisualConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub game_dir: Option<PathBuf>,
    pub game_exe: Option<PathBuf>,
    pub active_build_id: Option<String>,
    pub custom_search_roots: Vec<PathBuf>,
    pub auto_borderless_watch: bool,
    pub portwatch_sync_enabled: bool,
    pub active_preset_id: String,
    pub presets: Vec<VisualPreset>,
    pub live_visual: LiveVisualConfig,
    pub theme: String,
    /// Per-build optimizer profiles (full BuildTweaksProfile JSON), keyed by build id.
    #[serde(default)]
    pub build_profiles: BTreeMap<String, serde_json::Value>,
    /// Last visual preset chosen per build id, reapplied when the build is reselected.
    #[serde(default)]
    pub preset_by_build: BTreeMap<String, String>,
    /// Manual family / PortWatch overrides for uncertain build detections.
    #[serde(default)]
    pub build_overrides: BTreeMap<String, BuildOverride>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let presets = default_presets();
        let initial_visual = presets[0].config;
        Self {
            game_dir: None,
            game_exe: None,
            active_build_id: None,
            custom_search_roots: vec![PathBuf::from(r"C:\GTA6")],
            auto_borderless_watch: true,
            portwatch_sync_enabled: true,
            active_preset_id: presets[0].id.clone(),
            presets,
            live_visual: initial_visual,
            theme: "dark".to_string(),
            build_profiles: BTreeMap::new(),
            preset_by_build: BTreeMap::new(),
            build_overrides: BTreeMap::new(),
        }
    }
}

pub fn default_presets() -> Vec<VisualPreset> {
    vec![
        VisualPreset {
            id: "vivid-vice".to_string(),
            name: "Vivid Vice".to_string(),
            description: "Balanced vibrancy, subtle contrast lift, and crisp sharpening for daytime coastal color.".to_string(),
            config: LiveVisualConfig {
                vibrancy: 0.28,
                contrast: 1.07,
                brightness: 0.01,
                exposure_ev: 0.05,
                saturation: 1.04,
                gamma: 1.0,
                highlights: 1.02,
                shadows: 0.96,
                temperature: 0.03,
                tint: 0.0,
                sharpening: 0.35,
                hdr_vignette_strength: 0.25,
                ..Default::default()
            },
        },
        VisualPreset {
            id: "hdr-reference".to_string(),
            name: "HDR Reference (RenoDRT)".to_string(),
            description: "True-black OLED flare fix with perceptual RenoDRT highlight rolloff and clean UI brightness.".to_string(),
            config: LiveVisualConfig {
                vibrancy: 0.12,
                contrast: 1.03,
                exposure_ev: 0.0,
                sharpening: 0.2,
                hdr_enabled: 1,
                hdr_tonemap_type: 1,
                hdr_black_floor_fix: 0.08,
                hdr_vignette_strength: 0.0,
                ..Default::default()
            },
        },
        VisualPreset {
            id: "clean-cinematic".to_string(),
            name: "Clean Cinematic".to_string(),
            description: "Neutral filmic contrast with warmth and vignette trimmed for nighttime reflections.".to_string(),
            config: LiveVisualConfig {
                vibrancy: 0.08,
                contrast: 1.10,
                exposure_ev: -0.05,
                highlights: 0.95,
                shadows: 0.92,
                temperature: -0.02,
                sharpening: 0.15,
                hdr_tonemap_type: 2,
                hdr_vignette_strength: 0.4,
                ..Default::default()
            },
        },
        VisualPreset {
            id: "8gb-sharp".to_string(),
            name: "8 GB Sharp Upscale".to_string(),
            description: "Extra RCAS sharpening and vibrancy tuned to offset DLSS/FSR Performance softness on 8 GB GPUs.".to_string(),
            config: LiveVisualConfig {
                vibrancy: 0.22,
                contrast: 1.05,
                sharpening: 0.55,
                hdr_vignette_strength: 0.0,
                ..Default::default()
            },
        },
    ]
}

pub fn app_data_root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("VITweaks")
}

pub fn config_path() -> PathBuf {
    app_data_root().join("config.json")
}

pub fn load_config_from(path: &Path) -> Result<AppConfig> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed reading config {}", path.display()))?;
    let mut parsed: AppConfig = serde_json::from_str(&raw)
        .with_context(|| format!("failed parsing config {}", path.display()))?;
    if parsed.presets.is_empty() {
        parsed.presets = default_presets();
    }
    Ok(parsed)
}

pub fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed creating config dir {}", parent.display()))?;
    }
    let serialized = serde_json::to_string_pretty(cfg)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serialized)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_config_without_new_fields() {
        let legacy = r#"{"game_dir":null,"game_exe":null,"active_build_id":null,"custom_search_roots":[],"auto_borderless_watch":true,"portwatch_sync_enabled":true,"active_preset_id":"vivid-vice","presets":[],"live_visual":{"magic":1448295185,"version":1,"seq":1,"postfx_enabled":1,"borderless_requested":1,"pre_ui_hook_enabled":0,"runtime_shader_swap_enabled":1,"vibrancy":0.0,"contrast":1.0,"brightness":0.0,"exposure_ev":0.0,"saturation":1.0,"gamma":1.0,"highlights":1.0,"shadows":1.0,"temperature":0.0,"tint":0.0,"sharpening":0.15,"hdr_enabled":0,"hdr_tonemap_type":1,"hdr_peak_nits":1000.0,"hdr_paper_white_nits":203.0,"hdr_ui_nits":203.0,"hdr_shoulder_start":0.65,"hdr_white_clip":10.0,"hdr_black_floor_fix":0.0,"hdr_vignette_strength":0.0,"hdr_color_grade_strength":1.0,"overlay_visible":0,"overlay_hotkey_vk":36,"perf_hud_mode":1,"perf_hud_corner":0,"target_monitor_index":0},"theme":"dark"}"#;
        let parsed: AppConfig = serde_json::from_str(legacy).unwrap();
        assert!(parsed.build_profiles.is_empty());
        assert!(parsed.preset_by_build.is_empty());
    }
}
