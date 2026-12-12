use crate::ini::SectionedIni;
use crate::profiles::BuildTweaksProfile;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vi_core::{BuildFamily, DetectedBuild};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IniPatch {
    pub path: PathBuf,
    pub equals_spaced: bool,
    pub updates: Vec<(Option<String>, String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub exe_path: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
    pub clear_prefixes: Vec<String>,
    pub env_vars: BTreeMap<String, String>,
    pub ini_patches: Vec<IniPatch>,
}

#[derive(Debug, Clone, Default)]
pub struct RuntimePathsOverride {
    pub shader_replace_dir: Option<PathBuf>,
    pub dlss_dir: Option<PathBuf>,
    pub fsr_dir: Option<PathBuf>,
    pub xess_dir: Option<PathBuf>,
    pub streamline_dir: Option<PathBuf>,
    pub mfg_unlocker_dll: Option<PathBuf>,
    pub hook_asi_path: Option<PathBuf>,
}

fn append_load_dll(env_vars: &mut BTreeMap<String, String>, key: &str, path: &Path) {
    let p_str = path.display().to_string();
    env_vars
        .entry(key.to_string())
        .and_modify(|existing| {
            if !existing.to_ascii_lowercase().contains(&p_str.to_ascii_lowercase()) {
                existing.push(';');
                existing.push_str(&p_str);
            }
        })
        .or_insert(p_str);
}

/// Builds a launch plan with deterministic ArgumentList, clean environment isolation,
/// and comment-preserving INI mutations tailored to each runner family.
pub fn build_launch_plan(
    build: &DetectedBuild,
    game_exe: &Path,
    profile: &BuildTweaksProfile,
    paths: &RuntimePathsOverride,
) -> LaunchPlan {
    let mut args = Vec::new();
    let mut env_vars = BTreeMap::new();
    let mut ini_patches = Vec::new();
    let mut clear_prefixes = vec![
        "LARP_".to_string(),
        "DARNER_".to_string(),
        "VICTORY_".to_string(),
    ];

    match build.family {
        BuildFamily::Vodka | BuildFamily::LarpCity | BuildFamily::LarpAmd | BuildFamily::LarpCnf => {
            args.push("run".into());
            args.push(game_exe.display().to_string());
            args.push("--execute".into());
            if profile.console_mode == "series-s" {
                args.push("--console".into());
                args.push("series-s".into());
            } else {
                args.push("--console".into());
                args.push("series-x".into());
            }
            if let Some(sb) = profile.stream_budget_mb {
                args.push("--stream-budget".into());
                args.push(sb.to_string());
            }
            if profile.skip_intro {
                args.push("--".into());
                args.push("-skipToIIS".into());
            }

            if let Some(ref cache) = build.cache_dir {
                env_vars.insert("LARP_CACHE_DIR".into(), cache.display().to_string());
            }
            if let Some(ref data) = build.data_dir {
                env_vars.insert("LARP_DATA_DIR".into(), data.display().to_string());
            }
            env_vars.insert(
                "LARP_DISPLAY_MODE".into(),
                if profile.borderless { "borderless" } else { "windowed" }.into(),
            );
            if profile.resolution != "default" {
                env_vars.insert("LARP_RESOLUTION".into(), profile.resolution.clone());
            }
            if profile.frame_rate > 0 {
                env_vars.insert("LARP_FRAME_RATE".into(), profile.frame_rate.to_string());
            }
            env_vars.insert("LARP_UPSCALER".into(), profile.upscaler.clone());
            env_vars.insert("LARP_UPSCALER_SCALE".into(), profile.upscaler_mode.clone());
            if profile.frame_generator != "off" {
                env_vars.insert("LARP_FRAME_GENERATOR".into(), profile.frame_generator.clone());
                env_vars.insert("LARP_FRAME_GENERATION".into(), format!("{}x", profile.fg_multiplier));
                env_vars.insert("LARP_FG_BACKEND".into(), profile.fg_backend.clone());
            } else {
                env_vars.insert("LARP_FRAME_GENERATION".into(), "off".into());
            }
            env_vars.insert("LARP_REFLEX".into(), profile.reflex.clone());
            env_vars.insert("LARP_HDR".into(), if profile.hdr_enabled { "1" } else { "0" }.into());
            if let Some(nits) = profile.hdr_max_nits {
                env_vars.insert("LARP_HDR_MAX_NITS".into(), nits.to_string());
            }
            env_vars.insert("LARP_HDR_PAPER_WHITE".into(), profile.hdr_paper_white.to_string());
            env_vars.insert("LARP_TEXTURE_DETAIL".into(), profile.texture_detail.clone());
            if let Some(mips) = profile.kept_mips_mb {
                env_vars.insert("LARP_KEPT_MIPS_MB".into(), mips.to_string());
            }
            env_vars.insert("LARP_MOTION_BLUR".into(), if profile.strip_motion_blur { "0" } else { "1" }.into());
            env_vars.insert("LARP_DEPTH_OF_FIELD".into(), if profile.strip_depth_of_field { "0" } else { "1" }.into());
            env_vars.insert("LARP_VIGNETTE".into(), if profile.strip_vignette { "0" } else { "1" }.into());
            env_vars.insert("LARP_AIM_VIGNETTE".into(), if profile.strip_aim_vignette { "0" } else { "1" }.into());
            env_vars.insert("LARP_DARK_EDGES".into(), if profile.strip_dark_edges { "0" } else { "1" }.into());
            env_vars.insert("LARP_HEAT_HAZE".into(), if profile.strip_heat_haze { "0" } else { "1" }.into());
            env_vars.insert("LARP_PRELOAD_THREADS".into(), profile.preload_threads.clone());
            if profile.pipeline_wait_ms > 0 {
                env_vars.insert("LARP_PIPELINE_WAIT_MS".into(), profile.pipeline_wait_ms.to_string());
            }
            if profile.amd_heap_first_lane {
                env_vars.insert("LARP_HEAP_FIRST_LANE".into(), "1".into());
            }
            if profile.amd_compiler_guard {
                env_vars.insert("LARP_COMPILER_GUARD".into(), "1".into());
            }
            if profile.amd_no_live_quads {
                env_vars.insert("LARP_NO_LIVE_QUADS".into(), "default".into());
            }
            env_vars.insert("LARP_MFG_UNLOCKER".into(), if profile.mfg_unlocker { "1" } else { "0" }.into());

            if let Some(ref p) = paths.shader_replace_dir {
                env_vars.insert("LARP_SHADER_REPLACE".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.dlss_dir {
                env_vars.insert("LARP_DLSS_PATH".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.fsr_dir {
                env_vars.insert("LARP_FSR_PATH".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.xess_dir {
                env_vars.insert("LARP_XESS_PATH".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.streamline_dir {
                env_vars.insert("LARP_STREAMLINE_DIR".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.mfg_unlocker_dll {
                env_vars.insert("LARP_MFG_UNLOCKER_DLL".into(), p.display().to_string());
            }
            if profile.inject_vi_tweaks_hook {
                if let Some(ref hook) = paths.hook_asi_path {
                    append_load_dll(&mut env_vars, "LARP_LOAD_DLLS", hook);
                }
            }

            if let Some(ref opt_path) = build.options_ini_path {
                let mut updates = Vec::new();
                if matches!(profile.frame_rate, 30 | 40 | 60) {
                    updates.push((None, "frame_rate".into(), profile.frame_rate.to_string()));
                }
                if let Some(sb) = profile.stream_budget_mb {
                    updates.push((None, "stream_budget".into(), sb.to_string()));
                } else {
                    updates.push((None, "stream_budget".into(), "default".into()));
                }
                ini_patches.push(IniPatch {
                    path: opt_path.clone(),
                    equals_spaced: true,
                    updates,
                });
            }
            if let Some(ref settings_path) = build.settings_ini_path {
                let mut updates = vec![
                    (Some("picture".into()), "upscaler".into(), profile.upscaler.clone()),
                    (Some("picture".into()), "upscaler_mode".into(), profile.upscaler_mode.clone()),
                    (Some("picture".into()), "texture_detail".into(), profile.texture_detail.clone()),
                    (Some("picture".into()), "motion_blur".into(), if profile.strip_motion_blur { "off" } else { "on" }.into()),
                ];
                if profile.tier == crate::profiles::OptimizationTier::Tier8GbBalanced
                    || profile.tier == crate::profiles::OptimizationTier::Tier8GbMaxFps
                {
                    updates.push((Some("untested".into()), "volumetrics_raymarch_resolution_unclamped".into(), "off".into()));
                    updates.push((Some("untested".into()), "water_reflection_res_x".into(), "512".into()));
                    updates.push((Some("untested".into()), "water_reflection_res_y".into(), "256".into()));
                    updates.push((Some("untested".into()), "people_texture_limit".into(), "medium".into()));
                    updates.push((Some("untested".into()), "shadow_grass_shadows".into(), "medium".into()));
                    updates.push((Some("layer".into()), "keep_graphics_pipelines".into(), "off".into()));
                }
                ini_patches.push(IniPatch {
                    path: settings_path.clone(),
                    equals_spaced: true,
                    updates,
                });
            }
        }
        BuildFamily::MiniXs => {
            args.push("play".into());
            args.push(game_exe.display().to_string());
            args.push(if profile.console_mode == "series-s" {
                "--series-s".into()
            } else {
                "--series-x".into()
            });
            if profile.upscaler == "dlss" {
                args.push("--dlss".into());
                args.push(profile.upscaler_mode.clone());
            } else if profile.upscaler == "fsr" {
                args.push("--fsr".into());
                args.push(profile.upscaler_mode.clone());
            }
            if profile.frame_rate > 0 {
                args.push("--fps".into());
                args.push(profile.frame_rate.to_string());
            }
            env_vars.insert(
                "LARP_DISPLAY_MODE".into(),
                if profile.borderless { "borderless" } else { "windowed" }.into(),
            );
            env_vars.insert("LARP_HDR".into(), if profile.hdr_enabled { "1" } else { "0" }.into());
            if let Some(mips) = profile.kept_mips_mb {
                env_vars.insert("LARP_KEPT_MIPS_MB".into(), mips.to_string());
            }
            if let Some(ref p) = paths.shader_replace_dir {
                env_vars.insert("LARP_SHADER_REPLACE".into(), p.display().to_string());
            }
            if profile.inject_vi_tweaks_hook {
                if let Some(ref hook) = paths.hook_asi_path {
                    append_load_dll(&mut env_vars, "LARP_LOAD_DLLS", hook);
                }
            }
        }
        BuildFamily::Darner => {
            // Upstream Darner CLI uses `darner.exe play <game_exe>` and reads player choices from `darner-settings.txt`.
            args.push("play".into());
            args.push(game_exe.display().to_string());
            env_vars.insert(
                "DARNER_DISPLAY_MODE".into(),
                if profile.borderless { "borderless" } else { "windowed" }.into(),
            );
            env_vars.insert("DARNER_HDR".into(), if profile.hdr_enabled { "1" } else { "0" }.into());
            if let Some(ref p) = paths.dlss_dir {
                env_vars.insert("DARNER_DLSS_PATH".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.fsr_dir {
                env_vars.insert("DARNER_FSR_PATH".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.streamline_dir {
                env_vars.insert("DARNER_STREAMLINE_DIR".into(), p.display().to_string());
            }
            if profile.inject_vi_tweaks_hook {
                if let Some(ref hook) = paths.hook_asi_path {
                    append_load_dll(&mut env_vars, "DARNER_LOAD_DLLS", hook);
                }
            }
            if let Some(ref ds_path) = build.darner_settings_path {
                // Series S crashes at 1080p boot in Darner (S_MODES in menu.rs); 720 is stock safe and 626 trims memory under tight policy.
                let s_res = if profile.small_card_policy && profile.resolution == "1920x1080" {
                    "720"
                } else if profile.small_card_policy {
                    "626"
                } else {
                    "720"
                };
                let x_res = match profile.resolution.as_str() {
                    "3840x2160" => "4k",
                    "2560x1440" | "3440x1440" => "1440",
                    _ => "1080to1440",
                };
                ini_patches.push(IniPatch {
                    path: ds_path.clone(),
                    equals_spaced: false,
                    updates: vec![
                        (None, "DARNER_MENU_CONSOLE".into(), profile.console_mode.clone()),
                        (None, "DARNER_MENU_RES".into(), x_res.into()),
                        (None, "DARNER_MENU_S_RES".into(), s_res.into()),
                        (None, "DARNER_MENU_DLSS".into(), if profile.upscaler == "dlss" { profile.upscaler_mode.clone() } else { "off".into() }),
                        (None, "DARNER_DLSS_PRESET".into(), profile.dlss_preset.clone()),
                        (None, "DARNER_MENU_RT".into(), profile.ray_tracing.clone()),
                        (None, "DARNER_MFG_UNLOCKER".into(), if profile.mfg_unlocker { "1" } else { "0" }.into()),
                        (None, "DARNER_MENU_FRAMEGEN".into(), if profile.frame_generator == "off" { "0".into() } else { profile.fg_multiplier.to_string() }),
                        (None, "DARNER_MENU_FG_TYPE".into(), profile.frame_generator.clone()),
                        (None, "DARNER_MENU_FPS".into(), if profile.frame_rate == 0 { "1000".into() } else { profile.frame_rate.to_string() }),
                        (None, "DARNER_VRAM_BUDGET_MB".into(), profile.stream_budget_mb.map(|m| m.to_string()).unwrap_or_default()),
                        (None, "DARNER_TEXTURE_QUALITY".into(), match profile.texture_detail.as_str() { "2 levels down" => "half".into(), "1 level down" => "high".into(), _ => "".into() }),
                        (None, "DARNER_FULLSCREEN".into(), if profile.borderless { "1" } else { "" }.into()),
                    ],
                });
            }
        }
        BuildFamily::Sixmoon => {
            args.push("play".into());
            args.push(game_exe.display().to_string());
            env_vars.insert("SIXMOON_MENU_CONSOLE".into(), profile.console_mode.clone());
            env_vars.insert("SIXMOON_MENU_DLSS".into(), if profile.upscaler == "dlss" { profile.upscaler_mode.clone() } else { "off".into() });
            env_vars.insert("SIXMOON_MENU_FPS".into(), if profile.frame_rate == 0 { "1000".into() } else { profile.frame_rate.to_string() });
            env_vars.insert("SIXMOON_FULLSCREEN".into(), if profile.borderless { "1" } else { "" }.into());
            if profile.small_card_policy {
                env_vars.insert("SIXMOON_LEAN".into(), "1".into());
            }
        }
        BuildFamily::ScarlettPort => {
            let series_s = profile.console_mode == "series-s";
            let res_arg = match profile.resolution.as_str() {
                "3840x2160" => "4k",
                "1920x1080" => "1080to1440",
                _ => "1440",
            };
            args.push("play".into());
            args.push(game_exe.display().to_string());
            if series_s {
                args.push("--series-s".into());
            }
            args.push("--res".into());
            args.push(res_arg.into());
            args.push("--dlss".into());
            args.push(if profile.upscaler == "dlss" { profile.upscaler_mode.clone() } else { "off".into() });
            args.push("--fps".into());
            args.push(if profile.frame_rate == 0 { "1000".into() } else { profile.frame_rate.to_string() });
            if profile.frame_generator != "off" {
                args.push("--framegen".into());
                args.push(profile.fg_multiplier.min(4).to_string());
            }
            args.push("--fg-type".into());
            args.push("auto".into());
            if profile.ray_tracing == "hardware" {
                args.push("--set".into());
                args.push("SCARLETT_BVH_BUILDER=1".into());
            }
        }
        BuildFamily::Mandy => {
            args.push("play".into());
            args.push(game_exe.display().to_string());
            env_vars.insert("LEONIDA_NO_WATCHDOG".into(), "1".into());
            if profile.console_mode == "series-s" {
                env_vars.insert("LEONIDA_CONSOLE".into(), "series-s".into());
            }
            if profile.frame_generator == "off" || profile.ray_tracing == "hardware" {
                env_vars.insert("LEONIDA_NO_FRAMEGEN".into(), "1".into());
            }
        }
        BuildFamily::Whiplash
        | BuildFamily::ReVictory
        | BuildFamily::Victory
        | BuildFamily::FoxHound
        | BuildFamily::Custom => {
            args.push("run".into());
            args.push(game_exe.display().to_string());
            args.push("--execute".into());
            if profile.console_mode == "series-s" {
                args.push("--console".into());
                args.push("series-s".into());
            }
            env_vars.insert(
                "VICTORY_HDR10".into(),
                if profile.hdr_enabled { "auto" } else { "0" }.into(),
            );
            if let Some(nits) = profile.hdr_max_nits {
                env_vars.insert("VICTORY_HDR_MAX_NITS".into(), nits.to_string());
            }
            env_vars.insert("VICTORY_HDR_PAPER_WHITE".into(), profile.hdr_paper_white.to_string());
            if profile.resolution != "default" {
                env_vars.insert("VICTORY_OUTPUT".into(), profile.resolution.clone());
            }
            if profile.frame_rate > 0 {
                let interval = format!("{:.3}", 1000.0 / (profile.frame_rate as f64));
                env_vars.insert("VICTORY_FRAME_INTERVAL_MS".into(), interval);
            } else {
                env_vars.insert("VICTORY_FRAME_INTERVAL_MS".into(), "0".into());
            }
            if profile.small_card_policy {
                env_vars.insert("VICTORY_SMALL_CARD".into(), "1".into());
                env_vars.insert("VICTORY_TILE_HEAP_MB".into(), "3977".into());
            }
            if let Some(tight) = profile.segment_tight_pct {
                env_vars.insert("VICTORY_SEGMENT_TIGHT".into(), tight.to_string());
            }
            if profile.ray_tracing == "hardware" {
                env_vars.insert("VICTORY_HW_RT".into(), "1".into());
            }
            if profile.strip_aim_vignette {
                env_vars.insert("VICTORY_AIM_VIGNETTE".into(), "0".into());
            }
            if profile.strip_dark_edges {
                env_vars.insert("VICTORY_DARK_EDGES".into(), "0".into());
            }
            if let Some(ref p) = paths.fsr_dir {
                env_vars.insert("VICTORY_FIDELITYFX_DIR".into(), p.display().to_string());
            }
            if let Some(ref p) = paths.streamline_dir {
                env_vars.insert("VICTORY_STREAMLINE_DIR".into(), p.display().to_string());
            }
            if profile.fg_multiplier > 1 {
                env_vars.insert("VICTORY_DLSS_FG_MULT".into(), profile.fg_multiplier.to_string());
            }
            if profile.inject_vi_tweaks_hook {
                env_vars.insert("VICTORY_MODS".into(), "1".into());
                if let Some(ref hook) = paths.hook_asi_path {
                    append_load_dll(&mut env_vars, "VICTORY_LOAD_DLLS", hook);
                }
            }
            clear_prefixes.retain(|p| p != "VICTORY_");
        }
    }

    for (k, v) in &profile.extra_env {
        env_vars.insert(k.clone(), v.clone());
    }

    LaunchPlan {
        exe_path: build.exe_path.clone(),
        working_dir: build.root_dir.clone(),
        args,
        clear_prefixes,
        env_vars,
        ini_patches,
    }
}

/// Builds a shader/pipeline preloading command tailored to each build family.
pub fn build_preload_plan(
    build: &DetectedBuild,
    game_dir: &Path,
    game_exe: &Path,
    threads: &str,
) -> LaunchPlan {
    let mut env_vars = BTreeMap::new();
    let mut args = Vec::new();
    let clear_prefixes = vec!["LARP_".into(), "DARNER_".into(), "VICTORY_".into()];

    match build.family {
        BuildFamily::Vodka => {
            args.push("prepare-shaders".into());
            args.push(game_dir.display().to_string());
            args.push("--pipelines".into());
            if let Some(ref cache) = build.cache_dir {
                env_vars.insert("LARP_CACHE_DIR".into(), cache.display().to_string());
            }
            env_vars.insert("LARP_PRELOAD_THREADS".into(), threads.to_string());
        }
        BuildFamily::MiniXs => {
            args.push("play".into());
            args.push(game_exe.display().to_string());
            args.push("--preload".into());
            env_vars.insert("LARP_PRELOAD".into(), "1".into());
            env_vars.insert("LARP_PRELOAD_THREADS".into(), threads.to_string());
        }
        BuildFamily::LarpCity | BuildFamily::LarpAmd | BuildFamily::LarpCnf => {
            args.push("run".into());
            args.push(game_exe.display().to_string());
            args.push("--execute".into());
            if let Some(ref cache) = build.cache_dir {
                env_vars.insert("LARP_CACHE_DIR".into(), cache.display().to_string());
            }
            if let Some(ref data) = build.data_dir {
                env_vars.insert("LARP_DATA_DIR".into(), data.display().to_string());
            }
            env_vars.insert("LARP_PRELOAD".into(), "1".into());
            env_vars.insert("LARP_PRELOAD_THREADS".into(), threads.to_string());
        }
        BuildFamily::Darner => {
            let jobs = match threads {
                "low" => "2",
                "medium" => "4",
                "high" => "8",
                "max" => "12",
                _ => "6",
            };
            args.push("preload".into());
            args.push(game_exe.display().to_string());
            args.push("--all".into());
            args.push("--jobs".into());
            args.push(jobs.into());
        }
        BuildFamily::Sixmoon | BuildFamily::ScarlettPort => {
            args.push("preload".into());
            args.push(game_exe.display().to_string());
        }
        BuildFamily::Whiplash | BuildFamily::Mandy | BuildFamily::ReVictory | BuildFamily::Victory => {
            args.push("warm".into());
            args.push("--used".into());
            env_vars.insert("VICTORY_PIPELINE_WORKERS".into(), threads.to_string());
        }
        BuildFamily::FoxHound | BuildFamily::Custom => {
            // Automated launch-and-warm fallback: starts with borderless/low-res warmup
            args.push("run".into());
            args.push(game_exe.display().to_string());
            args.push("--execute".into());
            args.push("--console".into());
            args.push("series-s".into());
            env_vars.insert("DARNER_DISPLAY_MODE".into(), "windowed".into());
            env_vars.insert("DARNER_RESOLUTION".into(), "1280x720".into());
            env_vars.insert("DARNER_PRELOAD_THREADS".into(), threads.to_string());
        }
    }

    LaunchPlan {
        exe_path: build.exe_path.clone(),
        working_dir: build.root_dir.clone(),
        args,
        clear_prefixes,
        env_vars,
        ini_patches: Vec::new(),
    }
}

pub fn apply_ini_patches(patches: &[IniPatch]) -> Result<()> {
    for patch in patches {
        let mut ini = SectionedIni::load(&patch.path, patch.equals_spaced)?;
        for (sec, k, v) in &patch.updates {
            ini.set(sec.as_deref(), k, v);
        }
        ini.save(&patch.path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{
        explain_profile, recommend_profile, recommend_profile_for_goal, OptimizationGoal,
        OptimizationTier,
    };
    use vi_core::{DisplayInfo, GpuInfo, GpuVendor, HardwareReport, VramTier};

    fn fake_hw_8gb() -> HardwareReport {
        HardwareReport {
            gpus: vec![GpuInfo {
                index: 0,
                name: "NVIDIA GeForce RTX 3070 Ti".into(),
                vendor: GpuVendor::Nvidia,
                vendor_id: 0x10DE,
                device_id: 0x2482,
                dedicated_vram_mb: 8019,
                shared_system_mb: 16384,
                vram_tier: VramTier::Tier8Gb,
                supports_dx12_2: true,
                supports_mesh_shaders: true,
                supports_dxr_1_1: true,
                recommended_adapter: true,
                driver_version: "32.0.15.0".into(),
                architecture_hint: "NVIDIA Ampere (PCI heuristic)".into(),
            }],
            primary_gpu_index: 0,
            displays: vec![DisplayInfo {
                index: 0,
                device_name: "DISPLAY1".into(),
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 239,
                hdr_active: false,
                scrgb_active: false,
                color_space_label: "SDR (BT.709 Gamma 2.2)".into(),
                min_luminance_nits: 0.05,
                max_luminance_nits: 400.0,
                max_full_frame_nits: 400.0,
                bits_per_color: 8,
                red_primary: [0.64, 0.33],
                green_primary: [0.30, 0.60],
                blue_primary: [0.15, 0.06],
                white_point: [0.3127, 0.329],
            }],
            system_ram_mb: 32768,
            available_ram_mb: 24000,
            commit_limit_mb: 48000,
            logical_cores: 16,
            cpu_name: "AMD Ryzen 7 7700X".into(),
            windows_version: "Windows 11 24H2".into(),
            os_build: "26100.1".into(),
        }
    }

    fn fake_build(family: BuildFamily) -> DetectedBuild {
        DetectedBuild {
            id: "test-1".into(),
            name: "Test".into(),
            family,
            exe_path: PathBuf::from(r"C:\GTA6\vodka-win64\vodka.exe"),
            root_dir: PathBuf::from(r"C:\GTA6\vodka-win64"),
            bin_dir: PathBuf::from(r"C:\GTA6\vodka-win64"),
            version_tag: None,
            settings_ini_path: None,
            options_ini_path: None,
            darner_settings_path: None,
            shader_replace_dir: None,
            cache_dir: Some(PathBuf::from(r"C:\GTA6\vodka-win64\cache")),
            data_dir: None,
            logs_dir: None,
            mods_dir: None,
            has_agility_sdk: true,
            has_dlss: true,
            has_fsr: true,
            has_xess: true,
            has_streamline: true,
            has_optiscaler: false,
            has_mfg_unlocker: true,
            supports_shader_replace: true,
            supports_native_preload: true,
            confidence: "high".into(),
            detection_signals: vec!["test".into()],
            portwatch_id: Some("vodka".into()),
            manual: false,
            pe_product_name: Some("VODKA".into()),
            pe_file_version: Some("0.4.0".into()),
        }
    }

    #[test]
    fn generates_goal_profiles_and_rationales() {
        let hw = fake_hw_8gb();
        let vodka = fake_build(BuildFamily::Vodka);
        let perf = recommend_profile_for_goal(&hw, &vodka, OptimizationGoal::Performance);
        let qual = recommend_profile_for_goal(&hw, &vodka, OptimizationGoal::Quality);
        assert_eq!(perf.tier, OptimizationTier::Tier8GbMaxFps);
        assert!(perf.stream_budget_mb < qual.stream_budget_mb);
        let recs = explain_profile(&hw, &vodka, &perf);
        assert!(recs.len() >= 6);
        assert!(recs.iter().all(|r| r.reversible && !r.why_changes.is_empty() && !r.supported_builds.is_empty()));
    }

    #[test]
    fn generates_8gb_3070ti_profile_and_launch_plan() {
        let hw = fake_hw_8gb();
        let vodka = fake_build(BuildFamily::Vodka);
        let profile = recommend_profile(&hw, &vodka);
        assert_eq!(profile.tier, OptimizationTier::Tier8GbBalanced);
        assert_eq!(profile.console_mode, "series-s");
        assert_eq!(profile.stream_budget_mb, Some(2200));
        assert_eq!(profile.kept_mips_mb, Some(512));

        let plan = build_launch_plan(
            &vodka,
            Path::new(r"C:\GTA6\Grand Theft Auto VI\game\game_scarlett_master.exe"),
            &profile,
            &RuntimePathsOverride {
                hook_asi_path: Some(PathBuf::from(r"C:\VITweaks\VITweaksHook.asi")),
                ..Default::default()
            },
        );
        assert_eq!(plan.env_vars.get("LARP_DISPLAY_MODE").map(String::as_str), Some("borderless"));
        assert_eq!(plan.env_vars.get("LARP_KEPT_MIPS_MB").map(String::as_str), Some("512"));
        assert!(plan.env_vars.get("LARP_LOAD_DLLS").unwrap().contains("VITweaksHook.asi"));
    }

    #[test]
    fn generates_darner_and_victory_plans() {
        let hw = fake_hw_8gb();
        let darner = fake_build(BuildFamily::Darner);
        let prof = recommend_profile(&hw, &darner);
        let d_plan = build_launch_plan(&darner, Path::new("game.exe"), &prof, &Default::default());
        assert_eq!(d_plan.args, vec!["play", "game.exe"]);
        assert_eq!(d_plan.env_vars.get("DARNER_DISPLAY_MODE").map(String::as_str), Some("borderless"));
        let d_preload = build_preload_plan(&darner, Path::new("."), Path::new("game.exe"), "auto");
        assert_eq!(d_preload.args[0], "preload");
        assert!(d_preload.args.contains(&"--all".to_string()));

        let victory = fake_build(BuildFamily::ReVictory);
        let v_plan = build_launch_plan(&victory, Path::new("game.exe"), &prof, &Default::default());
        assert_eq!(v_plan.env_vars.get("VICTORY_SMALL_CARD").map(String::as_str), Some("1"));
        assert_eq!(v_plan.env_vars.get("VICTORY_SEGMENT_TIGHT").map(String::as_str), Some("85"));
    }
}
