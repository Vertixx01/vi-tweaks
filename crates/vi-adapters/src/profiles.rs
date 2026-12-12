use serde::{Deserialize, Serialize};
use vi_core::{BuildFamily, DetectedBuild, GpuVendor, HardwareReport, VramTier};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum OptimizationTier {
    Tier8GbBalanced,
    Tier8GbMaxFps,
    Tier10GbBalanced,
    Tier12GbQuality,
    Tier16GbUltra,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum OptimizationGoal {
    Performance,
    #[default]
    Balanced,
    Quality,
    UltraQuality,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRecommendation {
    pub setting_key: String,
    pub label: String,
    pub what_changes: String,
    pub why_changes: String,
    pub expected_benefit: String,
    pub potential_downside: String,
    pub reversible: bool,
    pub supported_builds: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildTweaksProfile {
    pub tier: OptimizationTier,
    #[serde(default)]
    pub goal: OptimizationGoal,
    pub console_mode: String,          // "series-s" | "series-x"
    pub resolution: String,            // "default" | "1920x1080" | "2560x1440" | "3840x2160" | ...
    pub frame_rate: u32,               // 0 = uncapped, 30, 40, 60, 120
    pub borderless: bool,
    pub hdr_enabled: bool,
    pub hdr_max_nits: Option<u32>,
    pub hdr_paper_white: u32,
    pub upscaler: String,              // "off" | "dlss" | "fsr" | "dittosr"
    pub upscaler_mode: String,         // "native" | "ultra quality" | "quality" | "balanced" | "performance" | "ultra performance"
    pub dlss_preset: String,           // "auto" | "J" | "K" | "L" | "M"
    pub frame_generator: String,       // "off" | "dlss" | "fsr" | "xess" | "mvfg"
    pub fg_multiplier: u8,             // 2..=6
    pub fg_backend: String,            // "ngx" | "streamline"
    pub mfg_unlocker: bool,
    pub reflex: String,                // "off" | "on" | "boost"
    pub stream_budget_mb: Option<u32>,
    pub kept_mips_mb: Option<u32>,
    pub texture_detail: String,        // "full" | "1 level down" | "2 levels down"
    pub small_card_policy: bool,
    pub segment_tight_pct: Option<u8>,
    pub ray_tracing: String,           // "off" | "software" | "hardware"
    pub strip_motion_blur: bool,
    pub strip_depth_of_field: bool,
    pub strip_vignette: bool,
    pub strip_aim_vignette: bool,
    pub strip_dark_edges: bool,
    pub strip_heat_haze: bool,
    pub amd_no_live_quads: bool,
    pub amd_heap_first_lane: bool,
    pub amd_compiler_guard: bool,
    pub preload_threads: String,       // "auto" | "low" | "medium" | "high" | "max"
    pub pipeline_wait_ms: u32,
    pub skip_intro: bool,
    pub inject_vi_tweaks_hook: bool,
    pub active_shader_packs: Vec<String>,
    pub extra_env: Vec<(String, String)>,
}

fn detect_rtx_series(gpu_name: &str) -> u32 {
    let lower = gpu_name.to_ascii_lowercase();
    if let Some(pos) = lower.find("rtx") {
        let digits: String = lower[pos + 3..]
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.len() >= 2 {
            return digits[..2].parse::<u32>().unwrap_or(0);
        }
    }
    0
}

/// Computes an optimal starting profile from detected GPU vendor, VRAM tier, display resolution, and goal.
pub fn recommend_profile_for_goal(
    hw: &HardwareReport,
    build: &DetectedBuild,
    goal: OptimizationGoal,
) -> BuildTweaksProfile {
    let gpu = hw.gpus.get(hw.primary_gpu_index);
    let vendor = gpu.map(|g| g.vendor).unwrap_or(GpuVendor::Nvidia);
    let rtx_gen = gpu.map(|g| detect_rtx_series(&g.name)).unwrap_or(0);
    let vram_tier = gpu.map(|g| g.vram_tier).unwrap_or(VramTier::Tier8Gb);
    let supports_dxr = gpu.map(|g| g.supports_dxr_1_1).unwrap_or(false);
    let disp = hw.displays.first();
    let native_w = disp.map(|d| d.width).unwrap_or(1920);
    let hdr_ready = hw.displays.iter().any(|d| d.hdr_active);
    let peak_nits = hw
        .displays
        .iter()
        .find(|d| d.hdr_active)
        .map(|d| d.max_luminance_nits.round().clamp(200.0, 10000.0) as u32);

    let upscaler = match vendor {
        GpuVendor::Nvidia => "dlss".to_string(),
        _ => "fsr".to_string(),
    };

    // Match FrameGenCard hardware capability check: RTX 40 supports native DLSS FG 2x, RTX 50 supports 3x+,
    // while RTX 20/30 require either FSR 3 FG or explicit MFG Unlocker.
    let (fg_gen, fg_mult, fg_backend, mfg) = match vendor {
        GpuVendor::Nvidia if rtx_gen >= 50 && build.has_streamline => (
            "dlss".to_string(),
            if goal == OptimizationGoal::Performance { 4u8 } else { 3u8 },
            "streamline".to_string(),
            false,
        ),
        GpuVendor::Nvidia if rtx_gen >= 40 && build.has_streamline => (
            "dlss".to_string(),
            2u8,
            "streamline".to_string(),
            false,
        ),
        GpuVendor::Nvidia if build.has_optiscaler && build.has_mfg_unlocker => (
            "dlss".to_string(),
            2u8,
            "streamline".to_string(),
            true,
        ),
        GpuVendor::Nvidia if build.has_mfg_unlocker && build.has_streamline => (
            "dlss".to_string(),
            2u8,
            "streamline".to_string(),
            true,
        ),
        GpuVendor::Nvidia if build.has_fsr => ("fsr".to_string(), 2u8, "ngx".to_string(), false),
        _ if build.has_fsr => ("fsr".to_string(), 2u8, "ngx".to_string(), false),
        _ => ("off".to_string(), 2u8, "ngx".to_string(), false),
    };

    let mut active_packs = vec!["lighting-hdr-composite".to_string()];
    if vendor == GpuVendor::Amd {
        active_packs.push("amd-rdna-stability".to_string());
    }

    let base_res_1080 = "1920x1080".to_string();
    let base_res_1440 = if native_w >= 2560 { "2560x1440" } else { "1920x1080" }.to_string();
    let base_res_4k = if native_w >= 3840 {
        "3840x2160"
    } else if native_w >= 2560 {
        "2560x1440"
    } else {
        "1920x1080"
    }
    .to_string();

    let (
        tier,
        console_mode,
        resolution,
        upscaler_mode,
        stream_budget_mb,
        kept_mips_mb,
        texture_detail,
        small_card_policy,
        segment_tight_pct,
        ray_tracing,
        strip_heavy_post,
    ) = match (vram_tier, goal) {
        (VramTier::Tier8Gb, OptimizationGoal::Performance) => {
            active_packs.push("vram-8gb-strip".to_string());
            (
                OptimizationTier::Tier8GbMaxFps,
                "series-s",
                base_res_1080,
                if native_w >= 2560 { "performance" } else { "balanced" },
                Some(2048),
                Some(512),
                "1 level down",
                true,
                Some(85),
                "off",
                true,
            )
        }
        (VramTier::Tier8Gb, OptimizationGoal::Balanced | OptimizationGoal::Custom) => {
            active_packs.push("vram-8gb-strip".to_string());
            (
                OptimizationTier::Tier8GbBalanced,
                "series-s",
                base_res_1080,
                "quality",
                Some(2200),
                Some(512),
                "1 level down",
                true,
                Some(85),
                "off",
                true,
            )
        }
        (VramTier::Tier8Gb, OptimizationGoal::Quality) => {
            active_packs.push("vram-8gb-strip".to_string());
            (
                OptimizationTier::Tier8GbBalanced,
                "series-s",
                base_res_1440,
                "quality",
                Some(2400),
                Some(640),
                "1 level down",
                true,
                Some(88),
                "off",
                false,
            )
        }
        (VramTier::Tier8Gb, OptimizationGoal::UltraQuality) => (
            OptimizationTier::Tier8GbBalanced,
            "series-x",
            base_res_1440,
            "quality",
            Some(2560),
            Some(768),
            "full",
            true,
            Some(90),
            "off",
            false,
        ),
        (VramTier::Tier10Gb, OptimizationGoal::Performance) => (
            OptimizationTier::Tier10GbBalanced,
            "series-s",
            base_res_1440,
            "balanced",
            Some(3072),
            Some(640),
            "full",
            false,
            None,
            "off",
            true,
        ),
        (VramTier::Tier10Gb, OptimizationGoal::Balanced | OptimizationGoal::Custom) => (
            OptimizationTier::Tier10GbBalanced,
            "series-x",
            base_res_1440,
            "quality",
            Some(3400),
            Some(768),
            "full",
            false,
            None,
            "off",
            false,
        ),
        (VramTier::Tier10Gb, OptimizationGoal::Quality) => (
            OptimizationTier::Tier10GbBalanced,
            "series-x",
            base_res_1440,
            "ultra quality",
            Some(3800),
            Some(896),
            "full",
            false,
            None,
            "off",
            false,
        ),
        (VramTier::Tier10Gb, OptimizationGoal::UltraQuality) => (
            OptimizationTier::Tier12GbQuality,
            "series-x",
            base_res_4k,
            "quality",
            Some(4096),
            Some(1024),
            "full",
            false,
            None,
            if supports_dxr { "software" } else { "off" },
            false,
        ),
        (VramTier::Tier12Gb, OptimizationGoal::Performance) => (
            OptimizationTier::Tier12GbQuality,
            "series-s",
            base_res_1440,
            "balanced",
            Some(3800),
            Some(768),
            "full",
            false,
            None,
            "off",
            true,
        ),
        (VramTier::Tier12Gb, OptimizationGoal::Balanced | OptimizationGoal::Custom) => (
            OptimizationTier::Tier12GbQuality,
            "series-x",
            base_res_1440,
            "quality",
            Some(4600),
            Some(1024),
            "full",
            false,
            None,
            "off",
            false,
        ),
        (VramTier::Tier12Gb, OptimizationGoal::Quality) => (
            OptimizationTier::Tier12GbQuality,
            "series-x",
            base_res_4k,
            "quality",
            Some(4800),
            Some(1024),
            "full",
            false,
            None,
            if supports_dxr { "hardware" } else { "off" },
            false,
        ),
        (VramTier::Tier12Gb, OptimizationGoal::UltraQuality) => (
            OptimizationTier::Tier16GbUltra,
            "series-x",
            base_res_4k,
            "ultra quality",
            Some(5200),
            Some(1280),
            "full",
            false,
            None,
            if supports_dxr { "hardware" } else { "off" },
            false,
        ),
        (VramTier::Tier16GbPlus, OptimizationGoal::Performance) => (
            OptimizationTier::Tier16GbUltra,
            "series-x",
            base_res_1440,
            "quality",
            Some(4800),
            Some(1024),
            "full",
            false,
            None,
            "off",
            true,
        ),
        (VramTier::Tier16GbPlus, OptimizationGoal::Balanced | OptimizationGoal::Custom) => (
            OptimizationTier::Tier16GbUltra,
            "series-x",
            base_res_4k,
            "quality",
            None,
            None,
            "full",
            false,
            None,
            if supports_dxr { "hardware" } else { "off" },
            false,
        ),
        (VramTier::Tier16GbPlus, OptimizationGoal::Quality) => (
            OptimizationTier::Tier16GbUltra,
            "series-x",
            base_res_4k,
            "ultra quality",
            None,
            None,
            "full",
            false,
            None,
            if supports_dxr { "hardware" } else { "off" },
            false,
        ),
        (VramTier::Tier16GbPlus, OptimizationGoal::UltraQuality) => (
            OptimizationTier::Tier16GbUltra,
            "series-x",
            base_res_4k,
            "native",
            None,
            None,
            "full",
            false,
            None,
            if supports_dxr { "hardware" } else { "off" },
            false,
        ),
    };

    BuildTweaksProfile {
        tier,
        goal,
        console_mode: console_mode.to_string(),
        resolution,
        frame_rate: if goal == OptimizationGoal::Performance { 0 } else { 60 },
        borderless: true,
        hdr_enabled: hdr_ready,
        hdr_max_nits: peak_nits,
        hdr_paper_white: 203,
        upscaler,
        upscaler_mode: upscaler_mode.to_string(),
        dlss_preset: if goal == OptimizationGoal::UltraQuality || vram_tier == VramTier::Tier16GbPlus {
            "M".to_string()
        } else {
            "K".to_string()
        },
        frame_generator: fg_gen,
        fg_multiplier: fg_mult,
        fg_backend,
        mfg_unlocker: mfg,
        reflex: if vendor == GpuVendor::Nvidia {
            if goal == OptimizationGoal::Performance { "boost" } else { "on" }.to_string()
        } else {
            "off".to_string()
        },
        stream_budget_mb,
        kept_mips_mb,
        texture_detail: texture_detail.to_string(),
        small_card_policy,
        segment_tight_pct,
        ray_tracing: ray_tracing.to_string(),
        strip_motion_blur: true,
        strip_depth_of_field: strip_heavy_post,
        strip_vignette: false,
        strip_aim_vignette: strip_heavy_post,
        strip_dark_edges: false,
        strip_heat_haze: strip_heavy_post,
        amd_no_live_quads: vendor == GpuVendor::Amd,
        amd_heap_first_lane: vendor == GpuVendor::Amd,
        amd_compiler_guard: vendor == GpuVendor::Amd,
        preload_threads: if vram_tier == VramTier::Tier16GbPlus { "max" } else { "high" }.to_string(),
        pipeline_wait_ms: if vram_tier == VramTier::Tier16GbPlus { 4 } else { 8 },
        skip_intro: true,
        inject_vi_tweaks_hook: true,
        active_shader_packs: active_packs,
        extra_env: Vec::new(),
    }
}

pub fn recommend_profile(hw: &HardwareReport, build: &DetectedBuild) -> BuildTweaksProfile {
    recommend_profile_for_goal(hw, build, OptimizationGoal::Balanced)
}

/// Produces explicit 6-field engineering rationales explaining every key choice in `profile`.
pub fn explain_profile(
    hw: &HardwareReport,
    build: &DetectedBuild,
    profile: &BuildTweaksProfile,
) -> Vec<ProfileRecommendation> {
    let gpu = hw.gpus.get(hw.primary_gpu_index);
    let gpu_name = gpu.map(|g| g.name.as_str()).unwrap_or("Primary GPU");
    let vram_mb = gpu.map(|g| g.dedicated_vram_mb).unwrap_or(8192);
    let family_note = match build.family {
        BuildFamily::Vodka | BuildFamily::LarpCity | BuildFamily::LarpAmd | BuildFamily::LarpCnf => {
            "VODKA / LARP / Larp-AMD (CLI + LARP_* env + settings.ini)"
        }
        BuildFamily::Darner => "Darner (darner-settings.txt + DARNER_* env)",
        BuildFamily::MiniXs => "MiniXS (LARP_* env + settings.ini)",
        BuildFamily::ReVictory | BuildFamily::Victory => "VIctory / ReVIctory (VICTORY_* env + settings.ini)",
        _ => "Runner-specific adapter keys where implemented",
    };

    let mut out = vec![
        ProfileRecommendation {
            setting_key: "console_mode".into(),
            label: "Console Target".into(),
            what_changes: format!("Sets runtime console preset to {}", profile.console_mode),
            why_changes: format!(
                "{gpu_name} reports {vram_mb} MB dedicated VRAM; Series S uses smaller base render buffers and lower asset residency than Series X."
            ),
            expected_benefit: if profile.console_mode == "series-s" {
                "Keeps peak VRAM within ~5.8-7.5 GB and prevents shared-RAM paging stutters on 8 GB GPUs."
            } else {
                "Enables full Series X draw distance, density, and higher internal render limits."
            }
            .into(),
            potential_downside: if profile.console_mode == "series-s" {
                "Modest reduction in far shadow/foliage LOD and Native/DLAA availability."
            } else {
                "Higher VRAM footprint (9-13+ GB on community builds); can thrash on 8 GB cards."
            }
            .into(),
            reversible: true,
            supported_builds: family_note.into(),
        },
        ProfileRecommendation {
            setting_key: "upscaler".into(),
            label: "Upscaling & Quality Preset".into(),
            what_changes: format!("{} ({}, preset {}) at {}", profile.upscaler.to_uppercase(), profile.upscaler_mode, profile.dlss_preset, profile.resolution),
            why_changes: "Reduces internal shader pixel workload while preserving edge clarity on transformer/spatial upscalers.".into(),
            expected_benefit: "Significant GPU frametime reduction (20-45% faster rasterization) vs native rendering.".into(),
            potential_downside: if profile.upscaler_mode == "performance" {
                "Noticeable softness or shimmering on thin fences/hair at 1080p."
            } else {
                "Minor ghosting possible on fast particle trails compared to native MSAA/DLAA."
            }
            .into(),
            reversible: true,
            supported_builds: "VODKA, LarpCity, Larp-AMD, MiniXS, VIctory forks (when runtime DLLs exist in build or vault)".into(),
        },
        ProfileRecommendation {
            setting_key: "stream_budget".into(),
            label: "Streaming Budget & Texture Residency".into(),
            what_changes: format!(
                "Stream budget {} | Kept mips {} | Textures '{}' | Small-card policy: {}",
                profile.stream_budget_mb.map(|v| format!("{v} MB")).unwrap_or_else(|| "default".into()),
                profile.kept_mips_mb.map(|v| format!("{v} MB")).unwrap_or_else(|| "default".into()),
                profile.texture_detail,
                if profile.small_card_policy { "ON" } else { "OFF" }
            ),
            why_changes: format!(
                "Matches asset residency caps to {vram_mb} MB physical VRAM so Windows WDDM does not evict hot render targets to system RAM."
            ),
            expected_benefit: "Cuts 0.1% low frame spikes during fast city driving and cutscene transitions.".into(),
            potential_downside: if profile.texture_detail == "full" {
                "Higher risk of shared-memory spill if ray tracing or 4K outputs are enabled simultaneously."
            } else {
                "Close-range surface textures drop 1+ mip level and may appear slightly softer."
            }
            .into(),
            reversible: true,
            supported_builds: "VODKA, LARP forks, VIctory forks (VICTORY_SMALL_CARD / LARP_KEPT_MIPS_MB)".into(),
        },
        ProfileRecommendation {
            setting_key: "frame_generator".into(),
            label: "Frame Generation & Low Latency".into(),
            what_changes: format!(
                "FG {} {}x via {} | MFG-Unlocker: {} | Reflex: {}",
                profile.frame_generator, profile.fg_multiplier, profile.fg_backend,
                if profile.mfg_unlocker { "enabled" } else { "off" }, profile.reflex
            ),
            why_changes: "Selects the verified frame-pacing backend installed for this runner/GPU without enabling unsupported multipliers.".into(),
            expected_benefit: "Smoother perceived motion on 120-240 Hz monitors while keeping input lag bounded via Reflex.".into(),
            potential_downside: "Requires baseline ~40+ real FPS; can show HUD/UI warping on unsupported multipliers or missing Streamline DLLs.".into(),
            reversible: true,
            supported_builds: "VODKA, LarpCity, Darner/ReVIctory (requires Streamline/FSR/XeSS DLLs in build folder)".into(),
        },
        ProfileRecommendation {
            setting_key: "ray_tracing".into(),
            label: "Ray Tracing Tier".into(),
            what_changes: format!("Ray tracing set to {}", profile.ray_tracing),
            why_changes: "RT BVH acceleration structures and ray-tracing denoiser buffers allocate substantial VRAM and DXR compute cycles.".into(),
            expected_benefit: if profile.ray_tracing == "off" {
                "Saves ~1.5-2.5 GB VRAM and avoids DXR shader stall hitches."
            } else {
                "Enables accurate reflections and RT global illumination on DXR 1.1 hardware."
            }
            .into(),
            potential_downside: if profile.ray_tracing == "off" {
                "Relies on screen-space reflections/cubemaps instead of ray-traced lighting."
            } else {
                "Heavy GPU cost (+4-9 ms/frame) and major VRAM pressure."
            }
            .into(),
            reversible: true,
            supported_builds: "VODKA, LarpCity, VIctory-HWRT forks (ignored on builds without DXR support)".into(),
        },
        ProfileRecommendation {
            setting_key: "postfx_strips".into(),
            label: "Screen-Space Post-Process Strips".into(),
            what_changes: {
                let active: Vec<&str> = [
                    profile.strip_motion_blur.then_some("Motion Blur"),
                    profile.strip_depth_of_field.then_some("DoF"),
                    profile.strip_heat_haze.then_some("Heat Haze"),
                    profile.strip_aim_vignette.then_some("Aim Vignette"),
                    profile.strip_vignette.then_some("Corner Vignette"),
                ].into_iter().flatten().collect();
                if active.is_empty() { "All stock post-processing enabled".into() } else { format!("Strips: {}", active.join(", ")) }
            },
            why_changes: "Replaces heavy full-screen composite/compute effects with the runner's clean fast-skip branches where supported.".into(),
            expected_benefit: "Clearer motion visibility and measurable 1-3 ms GPU composite pass savings.".into(),
            potential_downside: "Changes original stylized camera blur/shimmer artistically; first toggle triggers minor shader re-translation.".into(),
            reversible: true,
            supported_builds: "VODKA, Darner, LarpCity Community (requires build support for LARP_*/DARNER_* toggles)".into(),
        },
    ];

    if gpu.map(|g| g.vendor == GpuVendor::Amd).unwrap_or(false) {
        out.push(ProfileRecommendation {
            setting_key: "amd_rdna".into(),
            label: "AMD RDNA Compiler Guards".into(),
            what_changes: format!(
                "HeapFirstLane={}, NoLiveQuads={}, CompilerGuard={}",
                profile.amd_heap_first_lane, profile.amd_no_live_quads, profile.amd_compiler_guard
            ),
            why_changes: "AMD RDNA shader drivers hit wave/descriptor traps on untranslated Xbox 32-lane shaders unless lane guards are active.".into(),
            expected_benefit: "Prevents startup compiler crashes and wave-size mismatches on AMD Radeon cards.".into(),
            potential_downside: "Small translation overhead during shader warmup; unnecessary on NVIDIA GPUs.".into(),
            reversible: true,
            supported_builds: "Larp-AMD, ReVIctory-RDNA3, VODKA fallback envs".into(),
        });
    }

    out
}
