use super::app::propose_for_build;
use super::{pick_file, AppHandle};
use crate::live::{link_config, push_looks, Running};
use crate::state::{blocking, ensure_idle, AppState, JobEvent, Lock, PlanView};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tauri::{Emitter, Manager};
use vi_adapters::{
    build_launch_plan, build_preload_plan, build_settings, change_settings, heap_args, heap_command, hook_support, parse_heap_report, recommend, BuildSettings, Goal, HeapCommand, HeapEntry,
    HEAP_SIZES,
    LaunchInputs, LaunchPlan, Recommendation, SettingChange, WindowsState,
};
use vi_core::discovery::{discover_workspace, inspect_runner_exe, GAME_EXE};
use vi_core::process::quiet;
use vi_core::{app_data_root, apply_borderless, find_game_windows, request_close, restore_bordered, BuildOverride, DiscoveryReport, WindowMode};
use vi_tweaks_link::Link;

#[tauri::command]
pub async fn scan(app: AppHandle) -> Result<DiscoveryReport, String> {
    blocking(&app, |s| {
        let flag = s.cancel_flag("scan")?;
        let (roots, overrides) = {
            let c = s.config.get();
            (c.search_roots.clone(), c.build_overrides.clone())
        };
        let report = discover_workspace(&roots, &overrides);
        s.job_done("scan");
        drop(flag);
        let report = s.keep_report(report)?;
        let needs_game = s.config.get().game_dir.as_ref().is_none_or(|d| !d.join(GAME_EXE).is_file());
        let active_gone = s.config.get().active_build_id.as_ref().is_none_or(|id| !report.builds.iter().any(|b| &b.id == id));
        if needs_game || active_gone {
            s.edit_config(|c| {
                if needs_game {
                    c.game_dir = report.games.iter().find(|g| g.issues.is_empty()).map(|g| g.game_dir.clone()).or(c.game_dir.take());
                }
                if active_gone {
                    c.active_build_id = report.builds.first().map(|b| b.id.clone());
                }
            })?;
        }
        Ok(report)
    })
    .await
}

/// Adds one executable the user points at, even in a folder that is not searched.
#[tauri::command]
pub async fn add_build(app: AppHandle) -> Result<Option<DiscoveryReport>, String> {
    let Some(exe) = pick_file(&app, "Choose a build's executable", "Programs", &["exe"]).await else { return Ok(None) };
    blocking(&app, move |s| {
        let build = inspect_runner_exe(&exe, None).context("That file could not be read as a build.")?;
        let folder = exe.parent().context("bad path")?.to_path_buf();
        s.edit_config(|c| {
            if !c.search_roots.contains(&folder) {
                c.search_roots.push(folder);
            }
        })?;
        let mut report = s.report.get().clone();
        report.builds.retain(|b| b.id != build.id);
        report.builds.push(build);
        s.keep_report(report).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn correct_build(app: AppHandle, build_id: String, correction: Option<BuildOverride>) -> Result<DiscoveryReport, String> {
    blocking(&app, move |s| {
        let old = s.build(&build_id)?;
        s.edit_config(|c| {
            match &correction {
                Some(o) => c.build_overrides.insert(build_id.clone(), o.clone()),
                None => c.build_overrides.remove(&build_id),
            };
        })?;
        let mut new = inspect_runner_exe(&old.exe_path, correction.as_ref()).context("The build could not be read again.")?;
        new.id = build_id.clone();
        let mut report = s.report.get().clone();
        if let Some(b) = report.builds.iter_mut().find(|b| b.id == build_id) {
            *b = new;
        }
        s.keep_report(report)
    })
    .await
}

#[derive(Serialize)]
pub struct Capabilities {
    /// How the live look can reach this build: "native", "hook" or null.
    live_look: Option<&'static str>,
    preload: bool,
    /// The build has its own frame rate panel.
    perf_overlay: bool,
    shader_heap: bool,
    custom_shaders: bool,
    launch: bool,
}

#[derive(Serialize)]
pub struct BuildDetail {
    settings: BuildSettings,
    can: Capabilities,
    command: Option<LaunchPlan>,
}

#[tauri::command]
pub async fn build_detail(app: AppHandle, build_id: String) -> Result<BuildDetail, String> {
    let hook = hook_path(&app);
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let (options, game) = {
            let c = s.config.get();
            (c.launch_for(&build_id), c.game_dir.clone().unwrap_or_default().join(GAME_EXE))
        };
        let command = build_launch_plan(&b, &game, &options, &LaunchInputs { link: None, hook }).ok();
        Ok(BuildDetail {
            settings: build_settings(&b)?,
            can: Capabilities {
                live_look: if b.family == "vi-tweaks-build" { Some("native") } else { hook_support(&b).map(|_| "hook") },
                perf_overlay: vi_adapters::has_perf_overlay(&b),
                preload: build_preload_plan(&b, Path::new(".")).is_ok(),
                shader_heap: heap_command(&b).is_some(),
                custom_shaders: vi_shaders::replace_target_dir(&b).is_some(),
                launch: command.is_some(),
            },
            command,
        })
    })
    .await
}

#[tauri::command]
pub async fn plan_settings(app: AppHandle, build_id: String, changes: Vec<SettingChange>, label: String) -> Result<PlanView, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let change = change_settings(&b, &changes)?;
        propose_for_build(s, &b, label.chars().take(120).collect(), vec![change])
    })
    .await
}

fn gpu_scheduling() -> Option<bool> {
    let out = quiet("reg.exe").args(["query", r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "/v", "HwSchMode"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.split_whitespace().last().and_then(|v| v.strip_prefix("0x")).map(|v| v == "2")
}

#[tauri::command]
pub async fn recommendations(app: AppHandle, build_id: String, goal: Goal) -> Result<Vec<Recommendation>, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        Ok(recommend(&vi_adapters::optimize::Input {
            settings: &build_settings(&b)?,
            hardware: &s.hardware()?,
            launch: &s.config.get().launch_for(&build_id),
            windows: WindowsState { gpu_scheduling: gpu_scheduling() },
            shader_heap: heap_report(&b)?.and_then(|l| l.into_iter().find(|e| b.exe_path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&e.program)))),
            goal,
            build: &b,
        }))
    })
    .await
}

pub fn hook_path(app: &AppHandle) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("VITweaksHook.asi")));
    let bundled = app.path().resource_dir().ok().map(|d| d.join("VITweaksHook.asi"));
    beside.into_iter().chain(bundled).find(|p| p.is_file())
}

fn command_for(plan: &LaunchPlan) -> std::process::Command {
    let mut cmd = quiet(&plan.exe);
    cmd.current_dir(&plan.working_dir).args(&plan.args).stdin(Stdio::null());
    for (name, _) in std::env::vars_os() {
        let upper = name.to_string_lossy().to_uppercase();
        if plan.clear_prefixes.iter().any(|p| upper.starts_with(p)) {
            cmd.env_remove(&name);
        }
    }
    // Plain text, without the codes that colour a terminal.
    cmd.env("NO_COLOR", "1").envs(&plan.env);
    cmd
}

/// Output goes to a file rather than a pipe, so a build keeps running if VI Tweaks is closed.
fn output_file(build_id: &str, what: &str) -> Result<(PathBuf, std::fs::File)> {
    let dir = app_data_root().join("logs");
    std::fs::create_dir_all(&dir)?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).collect();
    old.sort();
    for p in old.iter().rev().skip(30) {
        let _ = std::fs::remove_file(p);
    }
    let path = dir.join(format!("{}-{build_id}-{what}.log", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let file = std::fs::File::create(&path)?;
    Ok((path, file))
}

#[derive(Serialize)]
pub struct Launched {
    pid: u32,
    notes: Vec<String>,
}

#[tauri::command]
pub async fn launch(app: AppHandle, build_id: String) -> Result<Launched, String> {
    let hook = hook_path(&app);
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        ensure_idle(&b.exe_path)?;
        let (options, game_dir, look) = {
            let c = s.config.get();
            (c.launch_for(&build_id), c.game_dir.clone(), c.look_for(Some(&build_id)))
        };
        let game = game_dir.context("Choose your game folder in Settings first.")?.join(GAME_EXE);
        if !game.is_file() {
            bail!("The game is not at {} any more. Choose its folder in Settings.", game.display());
        }
        let warning = super::saves::before_start(s, &b);
        let name = format!("{}-{}", std::process::id(), chrono::Utc::now().timestamp_millis());
        // Settings are in place before the build starts, so they apply from the first frame.
        let link = Link::create(&name).context("the live link could not be made")?;
        link.write_config(&link_config(&look, 0.0));
        let plan = build_launch_plan(&b, &game, &options, &LaunchInputs { link: Some(name), hook })?;
        let (log, file) = output_file(&build_id, "run")?;
        let child = command_for(&plan)
            .stdout(file.try_clone()?)
            .stderr(file)
            .spawn()
            .with_context(|| format!("{} could not be started", b.exe_path.display()))?;
        let pid = child.id();
        s.running.get().insert(pid, Running {
            build_id: b.id, build_name: b.name, since: Instant::now(), child: Some(child), link: Some(link), cursor: 0, recent: VecDeque::new(),
            log: Some(log), window: crate::live::WindowWish::of(&options),
        });
        push_looks(s);
        Ok(Launched { pid, notes: plan.notes.into_iter().chain(warning).collect() })
    })
    .await
}

/// Asks the build to close. `force` ends it at once, and only works on builds VI Tweaks started.
#[tauri::command]
pub async fn stop(app: AppHandle, pid: u32, force: bool) -> Result<(), String> {
    blocking(&app, move |s| {
        let mut running = s.running.get();
        let r = running.get_mut(&pid).context("That build is no longer running.")?;
        if force {
            let child = r.child.as_mut().context("VI Tweaks did not start this build, so it will not end it. Close it from its own window.")?;
            child.kill()?;
        } else if !request_close(pid) {
            bail!("It has no window to close yet. Use Force stop if it is stuck.");
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn toggle_borderless(app: AppHandle, pid: u32) -> Result<(), String> {
    blocking(&app, move |s| {
        anyhow::ensure!(s.running.get().contains_key(&pid), "That build is no longer running.");
        let w = find_game_windows(&[pid]).into_iter().max_by_key(|w| w.width * w.height).context("It has no window yet.")?;
        if w.mode == WindowMode::Borderless { restore_bordered(w.hwnd) } else { apply_borderless(w.hwnd, None) }
    })
    .await
}

/// The end of what a running or finished build printed.
#[tauri::command]
pub async fn build_output(app: AppHandle, build_id: String) -> Result<Option<String>, String> {
    blocking(&app, move |s| {
        let live = s.running.get().values().find(|r| r.build_id == build_id).and_then(|r| r.log.clone());
        let newest = || {
            let mut all: Vec<PathBuf> = std::fs::read_dir(app_data_root().join("logs")).ok()?.flatten().map(|e| e.path())
                .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(&build_id))).collect();
            all.sort();
            all.pop()
        };
        let Some(path) = live.or_else(newest) else { return Ok(None) };
        let bytes = std::fs::read(path)?;
        Ok(Some(String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(1 << 20)..]).into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn log_report(app: AppHandle, build_id: String) -> Result<Option<vi_shaders::LogReport>, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let Some(log) = b.paths.logs.as_deref().and_then(vi_shaders::logs::newest_log) else { return Ok(None) };
        Ok(Some(vi_shaders::analyze(&log)?))
    })
    .await
}

/// The build's keys and mouse settings. None when VI Tweaks does not know how it stores them.
#[tauri::command]
pub async fn controls(app: AppHandle, build_id: String) -> Result<Option<vi_adapters::Controls>, String> {
    blocking(&app, move |s| vi_adapters::read_controls(&s.build(&build_id)?)).await
}

#[tauri::command]
pub async fn plan_controls(app: AppHandle, build_id: String, changes: Vec<vi_adapters::ControlChange>) -> Result<PlanView, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        ensure_idle(&b.exe_path)?;
        let change = vi_adapters::change_controls(&b, &changes)?;
        // This one file only: a launcher may keep it outside the build's own folders.
        let allowed = vec![change.path.clone()];
        let label = if changes.len() == 1 { "Change a key or mouse setting".into() } else { format!("Change {} keys and mouse settings", changes.len()) };
        s.propose(crate::state::Plan { scope: b.id.clone(), label, allowed, changes: vec![change], idle: vec![b.exe_path.clone()], saves: None })
    })
    .await
}

#[derive(Serialize)]
pub struct ModsView {
    #[serde(flatten)]
    mods: vi_adapters::InstalledMods,
    /// Other builds here that read the same folder.
    shared_with: Vec<String>,
}

fn same_mods(s: &AppState, b: &vi_core::DetectedBuild) -> Vec<vi_core::DetectedBuild> {
    let folder = vi_adapters::mods_folder(b);
    s.report.get().builds.iter().filter(|x| x.id != b.id && folder.is_some() && vi_adapters::mods_folder(x) == folder).cloned().collect()
}

/// The mods in the folder this build loads from. None when it has no loader VI Tweaks knows.
#[tauri::command]
pub async fn installed_mods(app: AppHandle, build_id: String) -> Result<Option<ModsView>, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let Some(mods) = vi_adapters::installed_mods(&b)? else { return Ok(None) };
        Ok(Some(ModsView { mods, shared_with: same_mods(s, &b).into_iter().map(|b| b.name).collect() }))
    })
    .await
}

#[tauri::command]
pub async fn plan_mod(app: AppHandle, build_id: String, file: String, on: bool) -> Result<PlanView, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let idle: Vec<_> = std::iter::once(b.exe_path.clone()).chain(same_mods(s, &b).into_iter().map(|b| b.exe_path)).collect();
        idle.iter().try_for_each(|exe| ensure_idle(exe))?;
        let changes = vi_adapters::switch_mod(&b, &file, on)?;
        let folder = vi_adapters::mods_folder(&b).context("This build has no mods folder.")?;
        let allowed = vec![vi_adapters::off_folder(&folder), folder];
        s.propose(crate::state::Plan { scope: b.id.clone(), label: format!("Turn {file} {}", if on { "on" } else { "off" }), allowed, changes, idle, saves: None })
    })
    .await
}

/// The build's own crash reports, newest first.
#[tauri::command]
pub async fn crashes(app: AppHandle, build_id: String) -> Result<Vec<vi_shaders::Crash>, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let Some(data) = &b.paths.data else { return Ok(Vec::new()) };
        Ok(vi_shaders::read_crashes(&data.join(vi_core::discovery::TITLE_ID).join("crashes.log"))?)
    })
    .await
}

#[derive(Serialize)]
pub struct PreloadResult {
    cancelled: bool,
    code: Option<i32>,
    last: String,
}

#[tauri::command]
pub async fn preload(app: AppHandle, build_id: String) -> Result<PreloadResult, String> {
    let events = app.clone();
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        ensure_idle(&b.exe_path)?;
        let game = s.config.get().game_dir.clone().context("Choose your game folder in Settings first.")?;
        let plan = build_preload_plan(&b, &game)?;
        let cancel = s.cancel_flag("preload")?;
        let result = (|| -> Result<PreloadResult> {
            let (log, file) = output_file(&build_id, "preload")?;
            let mut child = command_for(&plan).stdout(file.try_clone()?).stderr(file).spawn()?;
            let mut last = String::new();
            loop {
                let ended = child.try_wait()?;
                // Progress lines are often redrawn with a carriage return, so split on both.
                let bytes = std::fs::read(&log).unwrap_or_default();
                let tail = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(4096)..]).into_owned();
                if let Some(line) = tail.split(['\r', '\n']).map(str::trim).rfind(|l| !l.is_empty()) {
                    last = line.chars().take(200).collect();
                }
                let p = tail.split(['\r', '\n']).rev().find_map(vi_shaders::parse_preload_line);
                let _ = events.emit("job", JobEvent { job: "preload", done: p.as_ref().map_or(0, |p| p.done), total: p.map(|p| p.total), detail: Some(last.clone()) });
                if let Some(status) = ended {
                    return Ok(PreloadResult { cancelled: false, code: status.code(), last });
                }
                if cancel.load(Ordering::Relaxed) {
                    child.kill()?;
                    let _ = child.wait();
                    return Ok(PreloadResult { cancelled: true, code: None, last });
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
        })();
        s.job_done("preload");
        result
    })
    .await
}

#[tauri::command]
pub fn cancel_job(state: tauri::State<'_, AppState>, job: String) {
    state.cancel(&job);
}

/// Asks the build what the driver sets aside for shaders. None when it has no such report.
fn heap_report(b: &vi_core::DetectedBuild) -> Result<Option<Vec<HeapEntry>>> {
    if heap_command(b) != Some(HeapCommand::Sized { reports: true }) {
        return Ok(None);
    }
    let out = quiet(&b.exe_path).arg("nv-profile").current_dir(&b.root_dir).stdin(Stdio::null()).output()?;
    Ok(Some(parse_heap_report(&String::from_utf8_lossy(&out.stdout))).filter(|l| !l.is_empty()))
}

#[derive(Serialize)]
pub struct HeapView {
    /// Sizes to choose from. Empty when the build decides.
    sizes: Vec<u32>,
    /// None when the build cannot say.
    now: Option<Vec<HeapEntry>>,
}

/// What the driver sets aside for shaders now, from the build's own report.
#[tauri::command]
pub async fn shader_heap(app: AppHandle, build_id: String) -> Result<Option<HeapView>, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        Ok(match heap_command(&b) {
            None => None,
            Some(HeapCommand::Fixed) => Some(HeapView { sizes: Vec::new(), now: None }),
            Some(HeapCommand::Sized { .. }) => Some(HeapView { sizes: HEAP_SIZES.to_vec(), now: heap_report(&b)? }),
        })
    })
    .await
}

/// Runs the build's own driver-profile command behind Windows' administrator prompt.
#[tauri::command]
pub async fn raise_shader_heap(app: AppHandle, build_id: String, mb: u32) -> Result<(), String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let args = heap_args(heap_command(&b).context("This build has no command for it.")?, mb)?;
        // Values travel in the environment, so none of their text is run as a script.
        let status = quiet("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$p = Start-Process -FilePath $env:VITWEAKS_EXE -ArgumentList $env:VITWEAKS_ARGS -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode"])
            .env("VITWEAKS_EXE", &b.exe_path)
            .env_remove("PSModulePath")
            .env("VITWEAKS_ARGS", args.join(" "))
            .stderr(Stdio::null())
            .status()?;
        match status.code() {
            Some(0) => Ok(()),
            Some(3) => bail!("The build says there is nothing to do here."),
            _ => bail!("The setting was not changed. The administrator prompt may have been declined."),
        }
    })
    .await
}

/// Files earlier versions of VI Tweaks left in a build folder that did nothing.
#[tauri::command]
pub async fn plan_cleanup(app: AppHandle, build_id: String) -> Result<Option<PlanView>, String> {
    use vi_core::transaction::{Change, Content};
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let mut changes = Vec::new();
        let addon = b.bin_dir.join("VITweaksHDR.addon64");
        if addon.is_file() {
            changes.push(Change { path: addon, content: Content::Delete });
        }
        // ReShade.ini is only removed when it is exactly what VI Tweaks wrote, so a real ReShade setup is safe.
        let ini = b.bin_dir.join("ReShade.ini");
        let ours = std::fs::read_to_string(&ini).is_ok_and(|t| {
            t.lines().filter(|l| l.contains('=')).count() == 4 && t.contains("generic_depth@ReShade,effect_runtime_sync@ReShade") && t.contains("HdrOverlayBrightness=203.000000")
        });
        if ours && !b.bin_dir.join("dxgi.dll").is_file() {
            changes.push(Change { path: ini, content: Content::Delete });
        }
        if changes.is_empty() {
            return Ok(None);
        }
        propose_for_build(s, &b, "Remove leftovers from an older VI Tweaks".into(), changes).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn compile_shaders(app: AppHandle) -> Result<vi_shaders::CompileReport, String> {
    blocking(&app, |_| vi_shaders::compile_all(&vi_shaders::custom_dir(), &app_data_root().join("cache").join("compiled-shaders"))).await
}

#[tauri::command]
pub async fn plan_shaders(app: AppHandle, build_id: String) -> Result<PlanView, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let report = vi_shaders::compile_all(&vi_shaders::custom_dir(), &app_data_root().join("cache").join("compiled-shaders"))?;
        anyhow::ensure!(!report.compiled.is_empty(), "There are no shaders that compile yet.");
        let n = report.compiled.len();
        propose_for_build(s, &b, format!("Add {n} of your shaders"), vi_shaders::plan_deploy(&b, &report.compiled)?)
    })
    .await
}

#[tauri::command]
pub async fn bundled_shaders_info(app: AppHandle) -> Result<vi_shaders::ShaderPackInfo, String> {
    use tauri::Manager;
    let res = app.path().resource_dir().ok();
    blocking(&app, move |_| {
        let Some(dir) = vi_shaders::bundled_replace_dir(res.as_deref()) else {
            return Ok(vi_shaders::ShaderPackInfo {
                available: false,
                compiler: vi_shaders::find_dxc(),
                hlsl_count: 0,
                views_count: 0,
                interface_count: 0,
                include_count: 0,
                compiled_count: 0,
                source_bytes: 0,
                retired_excluded: 0,
                entries: Vec::new(),
            });
        };
        vi_shaders::pack_info(&dir, &vi_shaders::bundled_cache_dir())
    })
    .await
}

#[tauri::command]
pub async fn compile_bundled_shaders(app: AppHandle) -> Result<vi_shaders::CompileReport, String> {
    use tauri::Manager;
    let res = app.path().resource_dir().ok();
    let events = app.clone();
    blocking(&app, move |s| {
        let dir = vi_shaders::bundled_replace_dir(res.as_deref())
            .context("VI Tweaks replacement shaders folder was not found beside the app.")?;
        let cancel = s.cancel_flag("shaders")?;
        let res_compile = vi_shaders::compile_all_cancellable(&dir, &vi_shaders::bundled_cache_dir(), Some(cancel.as_ref()), |done, total| {
            let _ = events.emit("job", JobEvent { job: "shaders", done, total: Some(total), detail: Some(format!("Compiling {done} of {total} HLSL shaders")) });
        });
        s.job_done("shaders");
        res_compile
    })
    .await
}

#[tauri::command]
pub async fn plan_bundled_shaders(app: AppHandle, build_id: String) -> Result<PlanView, String> {
    use tauri::Manager;
    let res = app.path().resource_dir().ok();
    let events = app.clone();
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let dir = vi_shaders::bundled_replace_dir(res.as_deref())
            .context("VI Tweaks replacement shaders folder was not found beside the app.")?;
        let cancel = s.cancel_flag("shaders")?;
        let report = vi_shaders::compile_all_cancellable(&dir, &vi_shaders::bundled_cache_dir(), Some(cancel.as_ref()), |done, total| {
            let _ = events.emit("job", JobEvent { job: "shaders", done, total: Some(total), detail: Some(format!("Compiling {done} of {total} HLSL shaders")) });
        });
        s.job_done("shaders");
        let report = report?;
        anyhow::ensure!(!report.compiled.is_empty(), "No bundled shaders compiled.");
        let n = report.compiled.len();
        propose_for_build(s, &b, format!("Install {n} VI Tweaks replacement shaders"), vi_shaders::plan_deploy(&b, &report.compiled)?)
    })
    .await
}

