//! Recommendations for one build on this PC. A rule may only suggest an option the build really has and a value it
//! really accepts, and says where its reasoning comes from. No rule claims a number it did not measure.
use crate::schema::{Applies, BuildSettings, OptionState, SettingChange};
use serde::{Deserialize, Serialize};
use vi_core::{DetectedBuild, GpuVendor, HardwareReport, LaunchOptions, LaunchStyle, Origin};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Goal {
    Quality,
    Balanced,
    Smooth,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlannedChange {
    pub label: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Action {
    /// Edits to the build's settings file. Undone from the change history.
    Settings { changes: Vec<SettingChange> },
    /// VI Tweaks' own start options for this build.
    Launch { options: LaunchOptions },
    /// Something only the user should do, with a Windows settings page to open where there is one.
    Manual { open: Option<String> },
    /// The build's own command for NVIDIA's driver profile. Needs an administrator prompt.
    ShaderHeap,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recommendation {
    pub id: &'static str,
    pub title: String,
    pub why: String,
    pub benefit: String,
    pub downside: String,
    /// What the reasoning rests on.
    pub basis: String,
    pub origin: Origin,
    pub applies: Applies,
    pub undo: String,
    /// The build's authors have not confirmed the option does anything.
    pub unconfirmed: bool,
    pub planned: Vec<PlannedChange>,
    pub action: Action,
}

/// Windows settings that matter to frame generation.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct WindowsState {
    /// Hardware-accelerated GPU scheduling. None when it cannot be read.
    pub gpu_scheduling: Option<bool>,
}

pub struct Input<'a> {
    pub build: &'a DetectedBuild,
    pub settings: &'a BuildSettings,
    pub hardware: &'a HardwareReport,
    pub launch: &'a LaunchOptions,
    pub windows: WindowsState,
    /// The driver's shader memory for this build's program, where the build can tell.
    pub shader_heap: Option<crate::HeapEntry>,
    pub goal: Goal,
}

/// Least to most demanding.
const MODES: &[&str] = &["ultra performance", "performance", "balanced", "quality", "ultra quality", "native"];
const UNDO: &str = "Undo it from History, or set it back to default.";

struct Ctx<'a> {
    i: &'a Input<'a>,
    out: Vec<Recommendation>,
}

impl Ctx<'_> {
    fn option(&self, key: &str) -> Option<&OptionState> {
        self.i.settings.options.iter().find(|o| o.def.key.eq_ignore_ascii_case(key))
    }
    fn current(&self, key: &str) -> &str {
        self.option(key).map_or("", |o| o.current.as_str())
    }

    #[allow(clippy::too_many_arguments)] // one call per rule reads as a table
    /// Adds a rule that sets options. Dropped unless every option exists, accepts the value and would change.
    fn set(&mut self, id: &'static str, title: &str, wanted: &[(&str, &str)], why: &str, benefit: &str, downside: &str, basis: &str, origin: Origin) {
        let mut planned = Vec::new();
        let mut changes = Vec::new();
        let mut applies = Applies::AtOnce;
        let mut unconfirmed = false;
        for (key, to) in wanted {
            let Some(o) = self.option(key) else { return };
            if *to != "default" && !o.def.values.iter().any(|v| v == to) {
                return;
            }
            if o.current == *to {
                continue;
            }
            if o.def.applies != Applies::AtOnce {
                applies = o.def.applies;
            }
            unconfirmed |= o.def.untested && *to != "default";
            planned.push(PlannedChange { label: o.def.label.clone(), from: o.current.clone(), to: to.to_string() });
            changes.push(SettingChange { section: o.def.section.clone(), key: o.def.key.clone(), value: to.to_string() });
        }
        if changes.is_empty() {
            return;
        }
        self.out.push(Recommendation {
            id, title: title.into(), why: why.into(), benefit: benefit.into(), downside: downside.into(), basis: basis.into(), origin,
            applies, undo: UNDO.into(), unconfirmed, planned, action: Action::Settings { changes },
        });
    }
}

pub fn recommend(i: &Input) -> Vec<Recommendation> {
    let mut c = Ctx { i, out: Vec::new() };
    let Some(gpu) = i.hardware.gpus.get(i.hardware.primary_gpu_index) else { return c.out };
    let vram_gb = (gpu.dedicated_vram_mb as f64 / 1024.0).round() as u64;
    let nvidia = gpu.vendor == GpuVendor::Nvidia;
    let rtx = nvidia && gpu.name.contains("RTX");
    let rtx_fg = ["RTX 40", "RTX 50"].iter().any(|s| gpu.name.contains(s));
    let display = i.hardware.displays.first();
    let output_h = c
        .option("resolution")
        .and_then(|o| o.current.split_once('x')?.1.parse::<i32>().ok())
        .or(display.map(|d| d.height))
        .unwrap_or(1080);

    // Upscaler
    let best = if rtx { "dlss" } else { "fsr" };
    let upscaler = c.current("upscaler").to_string();
    if matches!(upscaler.as_str(), "default" | "off") || (upscaler == "dlss" && !rtx) {
        let mut cost = "Uses a little more card memory.".to_string();
        if i.build.component(best).is_none() {
            cost += &format!(" It also needs the {} library, which was not found beside this build. The Upscaling page can add it.", best.to_uppercase());
        }
        c.set("upscaler", if rtx { "Use DLSS upscaling" } else { "Use FSR upscaling" }, &[("upscaler", best)],
            if upscaler == "dlss" { "DLSS needs a GeForce RTX card, which this PC does not have." }
            else { "The game's own upscaler is simpler than what your card supports." },
            "A steadier, cleaner picture at the same render size.", &cost,
            "The build's description of this option, and your card.", Origin::Developer);
    }

    // Render size
    let mut want: usize = match i.goal { Goal::Quality => 3, Goal::Balanced => 2, Goal::Smooth => 1 };
    if output_h >= 2160 && vram_gb <= 12 || output_h >= 1440 && vram_gb <= 8 {
        want -= 1;
    }
    let now = MODES.iter().position(|m| *m == c.current("upscaler_mode"));
    let enough = match (i.goal, now) {
        (Goal::Smooth, Some(n)) => n <= want,
        (Goal::Quality, Some(n)) => n >= want && vram_gb > 8 || n == want,
        (_, n) => n == Some(want),
    };
    if !enough {
        c.set("render-size", &format!("Set the render size to {}", MODES[want]), &[("upscaler_mode", MODES[want])],
            &format!("For a {} GB card at {output_h}p, this is a sensible starting point for the goal you picked.", vram_gb),
            if now.is_none_or(|n| n > want) { "Fewer pixels to draw, so more frames and less memory used." } else { "A sharper picture with more detail." },
            if now.is_none_or(|n| n > want) { "A softer picture, most visible on fine detail in motion." } else { "Lower frame rate and more memory used." },
            "A rule of thumb from your card's memory and output size. Record before and after to see what it does for you.", Origin::Derived);
    }

    // Card memory
    if vram_gb <= 8 && i.goal != Goal::Quality && matches!(c.current("texture_detail"), "default" | "full") {
        let level = if vram_gb <= 6 { "2 levels down" } else { "1 level down" };
        c.set("texture-detail", "Lower texture detail one step for your card's memory", &[("texture_detail", level)],
            &format!("Your card has {vram_gb} GB. When it fills up, textures spill into slower system memory and the game stutters."),
            "Each level takes about three quarters off the memory the nearest textures use.", "Close-up surfaces look softer.",
            "The build's own figure for this option.", Origin::Developer);
    }
    if vram_gb <= 8 && i.launch.console != "series-s" && matches!(i.build.launch, LaunchStyle::Larp | LaunchStyle::Minixs | LaunchStyle::Darner) && i.goal == Goal::Smooth {
        let options = LaunchOptions { console: "series-s".into(), ..i.launch.clone() };
        c.out.push(Recommendation {
            id: "series-s", title: "Start as Series S".into(),
            why: format!("The Series S version of the game is made for a console with less memory, which suits a {vram_gb} GB card."),
            benefit: "Lower memory use and a lighter picture to draw.".into(),
            downside: "Lower internal resolution, simpler effects, and some ray tracing options go away.".into(),
            basis: "The build's start options.".into(), origin: Origin::Developer, applies: Applies::NextStart,
            undo: "Switch back to Series X in the start options.".into(), unconfirmed: false,
            planned: vec![PlannedChange { label: "Console type".into(), from: "series-x".into(), to: "series-s".into() }],
            action: Action::Launch { options },
        });
    }

    // Frame generation
    let fg = c.current("frame_generation").to_string();
    let fg_on = !matches!(fg.as_str(), "" | "off" | "default");
    let unlocker = i.build.component("mfg").is_some();
    if fg_on && c.current("frame_generator") == "dlss" && !rtx_fg && !unlocker {
        c.set("fg-fsr", "Use FSR for frame generation", &[("frame_generator", "fsr")],
            "NVIDIA only supports DLSS Frame Generation on RTX 40 cards and newer.", "Frame generation that your card supports.",
            "FSR makes one extra frame at most.", "NVIDIA's requirements and the build's description.", Origin::Developer);
    }
    if i.goal == Goal::Smooth && !fg_on && c.current("upscaler") != "off" {
        let maker = if rtx_fg { "dlss" } else { "fsr" };
        c.set("fg-on", "Turn on frame generation", &[("frame_generation", "2x"), ("frame_generator", maker)],
            "Your goal is smoothness, and this shows an extra generated frame between real ones.", "Motion looks smoother.",
            "Adds input delay and can smear around fast movement. It feels poor when the real frame rate is below about 40.",
            "How frame generation works, and what your card supports.", Origin::Derived);
    }
    if nvidia && fg_on && matches!(c.current("reflex"), "off" | "default") {
        c.set("reflex", "Turn on NVIDIA Reflex", &[("reflex", "on")], "Frame generation adds input delay. Reflex takes some of it back.",
            "Controls respond sooner.", "Can cost a little frame rate.", "The build's description of this option.", Origin::Developer);
    }
    if rtx_fg && fg_on && c.current("frame_generator") == "dlss" && i.windows.gpu_scheduling == Some(false) {
        c.out.push(Recommendation {
            id: "gpu-scheduling", title: "Turn on hardware-accelerated GPU scheduling in Windows".into(),
            why: "DLSS Frame Generation does not run without it, and it is off on this PC.".into(),
            benefit: "Lets DLSS Frame Generation work.".into(), downside: "Needs a restart.".into(),
            basis: "NVIDIA's requirements, and your Windows settings.".into(), origin: Origin::Measured, applies: Applies::NextStart,
            undo: "Turn it off on the same Windows page.".into(), unconfirmed: false, planned: Vec::new(),
            action: Action::Manual { open: Some("ms-settings:display-advancedgraphics".into()) },
        });
    }

    // Frame cap above what the display can show
    if let (Some(d), Ok(cap)) = (display, c.current("frame_rate").parse::<u32>()) {
        if d.refresh_hz >= 30 && cap > d.refresh_hz && !fg_on {
            let to = ["60", "40", "30"].into_iter().find(|v| v.parse::<u32>().is_ok_and(|v| v <= d.refresh_hz)).unwrap_or("30");
            c.set("cap", "Lower the frame-rate cap to your display's refresh rate", &[("frame_rate", to)],
                &format!("Your display shows {} frames a second, so frames above that are never seen.", d.refresh_hz),
                "Less heat and steadier frame times.", "None you would see.", "Your display's refresh rate.", Origin::Measured);
        }
    }

    // Shader heap
    let has_profile = crate::launch::heap_command(i.build).is_some();
    let raised = i.shader_heap.as_ref().is_some_and(|h| h.mb.is_some_and(|mb| mb >= 1024));
    if nvidia && has_profile && !raised {
        c.out.push(Recommendation {
            id: "shader-heap", title: "Raise NVIDIA's shader heap for this build".into(),
            why: "When the driver's 512 MB shader heap fills up, the game can stop with a \"device lost\" error (0x887A0005).".into(),
            benefit: "Prevents that crash. It does not change the frame rate.".into(),
            downside: "Reserves more card memory for shaders. Needs an administrator prompt.".into(),
            basis: match &i.shader_heap {
                Some(_) => "The build reports that the driver uses its own 512 MB now.",
                None => "The build's own help text. This build cannot say whether it is already set.",
            }.into(),
            origin: if i.shader_heap.is_some() { Origin::Measured } else { Origin::Developer },
            applies: Applies::NextStart,
            undo: "Remove the profile with the build's own command, or in NVIDIA Control Panel.".into(), unconfirmed: false,
            planned: Vec::new(), action: Action::ShaderHeap,
        });
    }

    // Options that do nothing
    let idle: Vec<(String, String)> = i.settings.options.iter().filter(|o| o.def.no_effect && o.current != "default")
        .map(|o| (o.def.key.clone(), "default".to_string())).collect();
    if !idle.is_empty() {
        let refs: Vec<(&str, &str)> = idle.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        c.set("idle", "Reset options that do nothing", &refs, "The build's authors looked and found nothing in the game that reads these.",
            "A shorter list of real changes, so results are easier to compare.", "None.", "The build's own notes on these options.", Origin::Developer);
    }

    // Memory
    if i.hardware.system_ram_mb < 15_500 {
        c.out.push(Recommendation {
            id: "ram", title: "Free up system memory before playing".into(),
            why: format!("This PC has {} GB of memory, and these builds use a lot of it alongside the game.", i.hardware.system_ram_mb.div_ceil(1024)),
            benefit: "Fewer long stutters caused by Windows swapping to disk.".into(), downside: "You have to close other programs yourself.".into(),
            basis: "Your installed memory.".into(), origin: Origin::Measured, applies: Applies::AtOnce, undo: "Nothing to undo.".into(),
            unconfirmed: false, planned: Vec::new(), action: Action::Manual { open: None },
        });
    }
    c.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{build_settings, change_settings};
    use vi_core::{DisplayInfo, GpuInfo};

    fn hardware(name: &str, vendor: GpuVendor, vram_gb: u64, height: i32) -> HardwareReport {
        let gpu: GpuInfo = serde_json::from_value(serde_json::json!({
            "index": 0, "name": name, "vendor": vendor, "vendor_id": 0, "device_id": 0, "luid": "", "dedicated_vram_mb": vram_gb * 1024,
            "shared_system_mb": 0, "supports_dx12_2": true, "supports_mesh_shaders": true, "supports_dxr_1_1": true,
            "recommended_adapter": true, "driver_version": "1", "architecture_hint": ""
        })).unwrap();
        let display: DisplayInfo = serde_json::from_value(serde_json::json!({
            "index": 0, "device_name": "d", "left": 0, "top": 0, "width": height * 16 / 9, "height": height, "refresh_hz": 144, "hdr_active": false,
            "scrgb_active": false, "color_space_label": "", "min_luminance_nits": 0.0, "max_luminance_nits": 0.0, "max_full_frame_nits": 0.0,
            "bits_per_color": 8, "red_primary": [0.0,0.0], "green_primary": [0.0,0.0], "blue_primary": [0.0,0.0], "white_point": [0.0,0.0]
        })).unwrap();
        serde_json::from_value(serde_json::json!({
            "gpus": [gpu], "primary_gpu_index": 0, "displays": [display], "system_ram_mb": 32768, "available_ram_mb": 1, "commit_limit_mb": 1,
            "logical_cores": 8, "cpu_name": "c", "windows_version": "w", "os_build": "b"
        })).unwrap()
    }

    fn run(hw: &HardwareReport, settings: &str, goal: Goal, exe: &[u8]) -> (tempfile::TempDir, DetectedBuild, Vec<Recommendation>) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("vodka.exe"), exe).unwrap();
        let s = d.path().join("data").join(vi_core::discovery::TITLE_ID);
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("settings.ini"), settings).unwrap();
        let build = vi_core::discovery::inspect_runner_exe(&d.path().join("vodka.exe"), None).unwrap();
        let settings = build_settings(&build).unwrap();
        let r = recommend(&Input { build: &build, settings: &settings, hardware: hw, launch: &LaunchOptions::default(), windows: WindowsState { gpu_scheduling: Some(false) }, shader_heap: None, goal });
        (d, build, r)
    }
    const EXE: &[u8] = b"MZ VODKA-BUILD-ID: upscaler upscaler_mode texture_detail frame_generation frame_generator reflex desired_fps frame_rate";

    #[test]
    fn every_recommendation_can_really_be_applied() {
        for (name, vendor, gb) in [("NVIDIA GeForce RTX 3070 Ti", GpuVendor::Nvidia, 8), ("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, 24),
            ("AMD Radeon RX 7800 XT", GpuVendor::Amd, 16), ("Intel Arc A750", GpuVendor::Intel, 8)] {
            for goal in [Goal::Quality, Goal::Balanced, Goal::Smooth] {
                for height in [1080, 1440, 2160] {
                    let (_d, build, recs) = run(&hardware(name, vendor, gb, height), "[picture]\nupscaler = off\n[untested]\ndesired_fps = 60\n", goal, EXE);
                    assert!(!recs.is_empty());
                    for r in recs {
                        assert!(!r.why.is_empty() && !r.downside.is_empty() && !r.basis.is_empty());
                        if let Action::Settings { changes } = &r.action {
                            change_settings(&build, changes).unwrap_or_else(|e| panic!("{} {goal:?}: {e}", r.id));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn dlss_is_never_suggested_without_an_rtx_card() {
        let (_d, _b, recs) = run(&hardware("AMD Radeon RX 7800 XT", GpuVendor::Amd, 16, 1440), "[picture]\nupscaler = dlss\n", Goal::Smooth, EXE);
        assert!(recs.iter().flat_map(|r| &r.planned).all(|p| p.to != "dlss"));
        assert!(recs.iter().any(|r| r.id == "upscaler"));
    }

    #[test]
    fn options_the_build_lacks_are_not_suggested() {
        let (_d, _b, recs) = run(&hardware("NVIDIA GeForce RTX 3070 Ti", GpuVendor::Nvidia, 8, 1440), "", Goal::Smooth, b"MZ VODKA-BUILD-ID: nothing");
        assert!(recs.iter().all(|r| !matches!(r.action, Action::Settings { .. })), "{recs:?}");
    }

    #[test]
    fn applied_advice_goes_away() {
        let hw = hardware("NVIDIA GeForce RTX 3070 Ti", GpuVendor::Nvidia, 8, 1080);
        let (_d, _b, recs) = run(&hw, "[picture]\nupscaler = dlss\nupscaler_mode = balanced\ntexture_detail = 1 level down\n", Goal::Balanced, EXE);
        assert!(recs.is_empty(), "{:?}", recs.iter().map(|r| r.id).collect::<Vec<_>>());
    }
}
