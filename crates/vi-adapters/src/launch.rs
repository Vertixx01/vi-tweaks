//! Works out how to start each build. Pure: nothing here starts a process or writes a file.
use anyhow::{bail, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vi_core::probe::read_exe;
use vi_core::{DetectedBuild, LaunchOptions, LaunchStyle};

/// Removed from the environment first, so a variable left over in a shell cannot change how a build behaves.
const CLEARED: &[&str] = &["LARP_", "DARNER_", "VICTORY_", "SIXMOON_", "SCARLETT_", "LEONIDA_", "MINIXS_", "VITWEAKS_LINK"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LaunchPlan {
    pub exe: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub clear_prefixes: Vec<String>,
    /// Things asked for that this build cannot do, in words for the user.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LaunchInputs {
    /// Name of the shared memory the app made for this run.
    pub link: Option<String>,
    pub hook: Option<PathBuf>,
}

/// The variable this build reads to load an extra DLL, when it has one.
pub fn hook_support(build: &DetectedBuild) -> Option<&'static str> {
    ["LARP_LOAD_DLLS", "DARNER_LOAD_DLLS", "VICTORY_LOAD_DLLS"].into_iter().find(|v| build.reads(v))
}

fn text(p: &Path) -> String {
    p.display().to_string()
}

/// The MFG Unlocker's file, for builds that want its path here. Other builds read the same variable as an on/off
/// switch and have a second one for the file; those look in their own `mfg` folder. It needs Streamline, and must stay
/// out when XeSS makes the extra frames.
fn mfg_unlocker(build: &DetectedBuild) -> Option<PathBuf> {
    build.component("streamline")?;
    let file = build.component("mfg")?.path.clone();
    if read_exe(&build.exe_path)?.contains("LARP_MFG_UNLOCKER_DLL") {
        return None;
    }
    let xess = crate::build_settings(build).is_ok_and(|s| s.options.iter().any(|o| o.def.key == "frame_generator" && o.current == "xess"));
    (!xess).then_some(file)
}

/// Whether the build can show its own panel of frame rates and times.
pub fn has_perf_overlay(build: &DetectedBuild) -> bool {
    matches!(build.launch, LaunchStyle::Larp | LaunchStyle::Minixs) && read_exe(&build.exe_path).is_some_and(|image| image.contains("LARP_PERF_OVERLAY"))
}

pub fn build_launch_plan(build: &DetectedBuild, game_exe: &Path, options: &LaunchOptions, inputs: &LaunchInputs) -> Result<LaunchPlan> {
    let series_s = options.console == "series-s";
    let mut args: Vec<String> = Vec::new();
    let mut env = BTreeMap::new();
    let mut notes = Vec::new();

    match build.launch {
        LaunchStyle::Larp => {
            args.extend(["run".into(), text(game_exe), "--execute".into(), "--console".into(), options.console.clone()]);
            if let Some(mb) = options.stream_budget_mb {
                args.extend(["--stream-budget".into(), mb.to_string()]);
            }
        }
        LaunchStyle::Minixs => {
            args.extend(["play".into(), text(game_exe)]);
            if series_s {
                args.push("--series-s".into());
            }
            if let Some(mb) = options.stream_budget_mb {
                args.extend(["--stream-budget".into(), mb.to_string()]);
            }
        }
        LaunchStyle::Darner => {
            args.extend(["play".into(), text(game_exe)]);
            if series_s {
                args.push("--series-s".into());
            }
            if options.stream_budget_mb.is_some() {
                notes.push("Darner has no streaming budget option, so that setting is ignored.".into());
            }
        }
        LaunchStyle::GenericRun => args.extend(["run".into(), text(game_exe), "--execute".into()]),
        LaunchStyle::GenericPlay => args.extend(["play".into(), text(game_exe)]),
        LaunchStyle::None => bail!("VI Tweaks does not know how to start this build. Confirm what it is on the Builds page first."),
    }
    if matches!(build.launch, LaunchStyle::GenericRun | LaunchStyle::GenericPlay) {
        notes.push("This build starts with its own defaults. VI Tweaks has not verified any launch options for it.".into());
    }
    if options.skip_intro {
        match build.launch {
            LaunchStyle::Larp | LaunchStyle::Minixs => args.extend(["--".into(), "-skipToIIS".into()]),
            LaunchStyle::Darner => notes.push("Darner controls the intro from its own menu (F1).".into()),
            _ => {}
        }
    }

    if matches!(build.launch, LaunchStyle::Larp | LaunchStyle::Minixs) {
        let mut set = |name: &str, value: Option<PathBuf>| {
            if let Some(v) = value.filter(|_| build.reads(name)) {
                env.insert(name.to_string(), text(&v));
            }
        };
        set("LARP_CACHE_DIR", build.paths.cache.clone());
        set("LARP_DATA_DIR", build.paths.data.clone());
        // The packages' own launch scripts name these folders, so a direct start has to as well.
        let folder = |id: &str| build.component(id).and_then(|c| c.path.parent()).map(Path::to_path_buf);
        set("LARP_DLSS_PATH", folder("dlss"));
        set("LARP_FSR_PATH", folder("fsr"));
        set("LARP_XESS_PATH", folder("xess").or_else(|| folder("xess-fg")));
        set("LARP_STREAMLINE_DIR", folder("streamline"));
        set("LARP_MFG_UNLOCKER", mfg_unlocker(build));
        if matches!(options.perf_overlay.as_str(), "simple" | "full") && has_perf_overlay(build) {
            env.insert("LARP_PERF_OVERLAY".into(), options.perf_overlay.clone());
        }
        if let Some(keys) = crate::controls::launch_file(build) {
            env.insert("LARP_MNK_BINDINGS".into(), text(&keys));
        }
    }
    if let Some(link) = &inputs.link {
        env.insert("VITWEAKS_LINK".into(), link.clone());
    }
    if options.use_hook {
        match (hook_support(build), &inputs.hook) {
            (Some(var), Some(dll)) => {
                env.insert(var.into(), text(dll));
            }
            (None, _) => notes.push("This build does not load add-on DLLs, so the VI Tweaks hook is left out.".into()),
            (_, None) => notes.push("The VI Tweaks hook is not installed, so it is left out.".into()),
        }
    }
    Ok(LaunchPlan {
        exe: build.exe_path.clone(),
        working_dir: build.root_dir.clone(),
        args,
        env,
        clear_prefixes: CLEARED.iter().map(|s| s.to_string()).collect(),
        notes,
    })
}

/// How a build can change the memory NVIDIA's driver sets aside for shaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapCommand {
    /// `nv-profile`: takes a size, and without one only reports.
    Sized { reports: bool },
    /// `nvprofile`: always writes its own fixed size.
    Fixed,
}

/// The sizes `nv-profile` accepts, in MB.
pub const HEAP_SIZES: [u32; 2] = [1024, 2048];

pub fn heap_command(build: &DetectedBuild) -> Option<HeapCommand> {
    let image = read_exe(&build.exe_path)?;
    if build.launch == LaunchStyle::None {
        None
    } else if image.contains("nv-profile") {
        // Asked without a size only where the program holds the words of that report, since another build might write.
        Some(HeapCommand::Sized { reports: image.contains("in no profile, shader heap") })
    } else {
        image.contains("nvprofile").then_some(HeapCommand::Fixed)
    }
}

pub fn heap_args(command: HeapCommand, mb: u32) -> Result<Vec<String>> {
    match command {
        HeapCommand::Fixed => Ok(vec!["nvprofile".into()]),
        HeapCommand::Sized { .. } if HEAP_SIZES.contains(&mb) => Ok(vec!["nv-profile".into(), "--mb".into(), mb.to_string()]),
        HeapCommand::Sized { .. } => bail!("{mb} MB is not a size the build accepts."),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HeapEntry {
    /// The program name the driver goes by. Every program with this name shares the setting.
    pub program: String,
    pub profile: Option<String>,
    /// None is the driver's own size.
    pub mb: Option<u32>,
}

/// Reads lines such as `larp.exe: profile "larp", shader heap 1024 MiB (0x40000000)`.
pub fn parse_heap_report(text: &str) -> Vec<HeapEntry> {
    text.lines()
        .filter_map(|line| {
            let (program, rest) = line.trim().split_once(": ")?;
            let (place, value) = rest.split_once(", shader heap ")?;
            let profile = match place {
                "in no profile" => None,
                p => Some(p.strip_prefix("profile \"")?.strip_suffix('"')?.to_string()),
            };
            let mb = if value.starts_with("not set") { None } else { Some(value.split_once(" MiB")?.0.parse().ok()?) };
            Some(HeapEntry { program: program.to_string(), profile, mb })
        })
        .collect()
}

/// Builds shaders ahead of time with the build's own command. Only offered where that command exists.
pub fn build_preload_plan(build: &DetectedBuild, game_dir: &Path) -> Result<LaunchPlan> {
    let has = |word: &str| read_exe(&build.exe_path).is_some_and(|i| i.contains(word));
    let args: Vec<String> = match build.launch {
        LaunchStyle::Larp if has("prepare-shaders") => vec!["prepare-shaders".into(), "--pipelines".into(), text(game_dir)],
        LaunchStyle::Minixs => vec!["preload".into(), text(game_dir)],
        LaunchStyle::Darner => vec!["preload".into(), text(game_dir)],
        _ => bail!("{} has no command for preparing shaders ahead of time.", build.family_name),
    };
    let mut env = BTreeMap::new();
    if let Some(cache) = build.paths.cache.as_ref().filter(|_| build.reads("LARP_CACHE_DIR")) {
        env.insert("LARP_CACHE_DIR".into(), text(cache));
    }
    Ok(LaunchPlan {
        exe: build.exe_path.clone(),
        working_dir: build.root_dir.clone(),
        args,
        env,
        clear_prefixes: CLEARED.iter().map(|s| s.to_string()).collect(),
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{tempdir, TempDir};

    fn build(name: &str, exe: &[u8], build_txt: &str) -> (TempDir, DetectedBuild) {
        let d = tempdir().unwrap();
        std::fs::write(d.path().join(name), exe).unwrap();
        std::fs::write(d.path().join("BUILD.txt"), build_txt).unwrap();
        std::fs::create_dir_all(d.path().join("data")).unwrap();
        std::fs::create_dir_all(d.path().join("cache")).unwrap();
        let b = vi_core::discovery::inspect_runner_exe(&d.path().join(name), None).unwrap();
        (d, b)
    }

    #[test]
    fn larp_build_gets_only_variables_it_reads() {
        let (d, b) = build("larp.exe", b"MZ LARP_CACHE_DIR.", "LarpCity v1.3.0");
        let o = LaunchOptions { console: "series-s".into(), stream_budget_mb: Some(2200), use_hook: true, ..Default::default() };
        let inputs = LaunchInputs { link: Some("t".into()), hook: Some("C:\\h.asi".into()) };
        let p = build_launch_plan(&b, Path::new("C:\\g\\game.exe"), &o, &inputs).unwrap();
        assert_eq!(p.args, ["run", "C:\\g\\game.exe", "--execute", "--console", "series-s", "--stream-budget", "2200", "--", "-skipToIIS"]);
        assert_eq!(p.env.keys().collect::<Vec<_>>(), ["LARP_CACHE_DIR", "VITWEAKS_LINK"]);
        assert_eq!(p.env["LARP_CACHE_DIR"], d.path().join("cache").display().to_string());
        assert!(p.notes[0].contains("does not load add-on DLLs"));
    }

    #[test]
    fn the_frame_rate_panel_is_asked_for_only_where_it_exists() {
        let env = |exe: &[u8], overlay: &str| {
            let (d, b) = build("larp.exe", exe, "LarpCity v1.3.0");
            let o = LaunchOptions { perf_overlay: overlay.into(), ..LaunchOptions::default() };
            build_launch_plan(&b, &d.path().join("game.exe"), &o, &LaunchInputs::default()).unwrap().env
        };
        assert_eq!(env(b"MZ LARP_PERF_OVERLAY ", "full")["LARP_PERF_OVERLAY"], "full");
        for (exe, overlay) in [(&b"MZ LARP_PERF_OVERLAY "[..], "off"), (b"MZ LARP_PERF_OVERLAY ", "nonsense"), (b"MZ ", "full")] {
            assert!(!env(exe, overlay).contains_key("LARP_PERF_OVERLAY"));
        }
    }

    #[test]
    fn libraries_beside_the_build_are_passed_on() {
        let start = |exe: &[u8], settings: &str| {
            let (d, _) = build("vodka.exe", exe, "");
            for f in ["streamline/sl.interposer.dll", "mfg/MFGUnlocker.dll", "xess/libxess.dll"] {
                let p = d.path().join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, b"MZ").unwrap();
            }
            std::fs::create_dir_all(d.path().join("data/7952987A")).unwrap();
            std::fs::write(d.path().join("data/7952987A/settings.ini"), settings).unwrap();
            let b = vi_core::discovery::inspect_runner_exe(&d.path().join("vodka.exe"), None).unwrap();
            build_launch_plan(&b, Path::new("g.exe"), &Default::default(), &Default::default()).unwrap().env
        };
        let names = "MZ VODKA-BUILD-ID: frame_generator LARP_STREAMLINE_DIR LARP_XESS_PATH LARP_MFG_UNLOCKER ";
        let env = start(names.as_bytes(), "");
        assert!(env["LARP_STREAMLINE_DIR"].ends_with("streamline") && env["LARP_XESS_PATH"].ends_with("xess"));
        assert!(env["LARP_MFG_UNLOCKER"].ends_with("MFGUnlocker.dll"));
        let switch = format!("{names}LARP_MFG_UNLOCKER_DLL ");
        assert!(!start(switch.as_bytes(), "").contains_key("LARP_MFG_UNLOCKER"), "here the variable is a switch");
        let env = start(names.as_bytes(), "[picture]\r\nframe_generator = xess\r\n");
        assert!(!env.contains_key("LARP_MFG_UNLOCKER"), "XeSS makes the frames");
    }

    #[test]
    fn libraries_installed_after_discovery_are_passed_after_refresh() {
        let (d, mut b) = build(
            "vi-tweaks-build.exe",
            b"MZ VI-TWEAKS-BUILD-ID:1234567; LARP_DLSS_PATH LARP_STREAMLINE_DIR LARP_MFG_UNLOCKER ",
            "",
        );
        let before = build_launch_plan(&b, Path::new("g.exe"), &Default::default(), &Default::default()).unwrap().env;
        assert!(!before.contains_key("LARP_DLSS_PATH"));
        assert!(!before.contains_key("LARP_MFG_UNLOCKER"));

        for f in ["dlss/nvngx_dlss.dll", "streamline/sl.interposer.dll", "mfg/MFGUnlocker.dll"] {
            let p = d.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"MZ").unwrap();
        }
        assert!(b.refresh_paths());
        let after = build_launch_plan(&b, Path::new("g.exe"), &Default::default(), &Default::default()).unwrap().env;
        assert!(after["LARP_DLSS_PATH"].ends_with("dlss"));
        assert!(after["LARP_STREAMLINE_DIR"].ends_with("streamline"));
        assert!(after["LARP_MFG_UNLOCKER"].ends_with("MFGUnlocker.dll"));
    }

    #[test]
    fn hook_is_passed_where_it_can_load() {
        let (_d, b) = build("minixs.exe", b"MZ MiniXS-Launcher LARP_LOAD_DLLS.", "");
        let o = LaunchOptions { use_hook: true, ..Default::default() };
        let p = build_launch_plan(&b, Path::new("g.exe"), &o, &LaunchInputs { link: None, hook: Some("h.asi".into()) }).unwrap();
        assert_eq!(p.env["LARP_LOAD_DLLS"], "h.asi");
        assert!(p.notes.is_empty());
    }

    #[test]
    fn shader_heap_is_only_asked_for_where_the_build_reports_it() {
        let of = |exe: &[u8]| heap_command(&build("larp.exe", exe, "LarpCity v1.0.0").1);
        assert_eq!(of(b"MZ nv-profile : in no profile, shader heap "), Some(HeapCommand::Sized { reports: true }));
        assert_eq!(of(b"MZ nv-profile"), Some(HeapCommand::Sized { reports: false }));
        assert_eq!(of(b"MZ nvprofile"), Some(HeapCommand::Fixed));
        assert_eq!(of(b"MZ"), None);
        assert!(heap_args(HeapCommand::Sized { reports: true }, 4096).is_err());
        let text = "larp.exe: profile \"larp\", shader heap 1024 MiB (0x40000000)\r\nMiniVI.exe: in no profile, shader heap not set (the driver's 512 MiB)\r\nsomething else: entirely\n";
        let entry = |p: &str, profile: Option<&str>, mb| HeapEntry { program: p.into(), profile: profile.map(Into::into), mb };
        assert_eq!(parse_heap_report(text), [entry("larp.exe", Some("larp"), Some(1024)), entry("MiniVI.exe", None, None)]);
    }

    #[test]
    fn unknown_build_cannot_be_started() {
        let (_d, b) = build("larp.exe", b"MZ", "");
        assert!(build_launch_plan(&b, Path::new("g.exe"), &Default::default(), &Default::default()).is_err());
        assert!(build_preload_plan(&b, Path::new("g")).is_err());
    }

    #[test]
    fn preload_is_only_offered_where_the_command_exists() {
        let (_d, with) = build("vodka.exe", b"MZ VODKA-BUILD-ID: prepare-shaders", "");
        assert_eq!(build_preload_plan(&with, Path::new("C:\\g")).unwrap().args[0], "prepare-shaders");
        let (_d, without) = build("larp.exe", b"MZ", "LarpCity v1.0.0");
        assert!(build_preload_plan(&without, Path::new("C:\\g")).is_err());
    }
}
