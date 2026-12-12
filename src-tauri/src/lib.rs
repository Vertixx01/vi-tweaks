use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use vi_adapters::{
    apply_ini_patches, build_launch_plan, build_preload_plan, explain_profile, recommend_profile,
    recommend_profile_for_goal, adapter::RuntimePathsOverride, BuildTweaksProfile, OptimizationGoal,
    ProfileRecommendation,
};
use vi_core::{
    apply_borderless, config_path, discover_workspace, find_game_windows, load_config_from,
    probe_hardware, restore_bordered, save_config_to, AppConfig, BuildFamily, BuildOverride,
    DetectedBuild, DiscoveryReport, GameWindowInfo, HardwareReport, HardwareSensorSnapshot,
    IpcController, LiveTelemetrySnapshot, LiveVisualConfig, SystemSensorSampler, WindowMode,
};
use vi_perf::{
    fetch_or_load_portwatch, load_cached_portwatch, BuildSummaryRow, LivePerfTracker,
    PerfDatabase, PerfSamplePoint, PerfSessionRecord, PortWatchSnapshot,
};
use vi_runtimes::{
    deploy_component_to_build, import_custom_runtime_files, inspect_vault_status,
    install_runtime_component, restore_build_backups, run_elevated_defender_exclusion,
    run_elevated_nv_profile, vault_dir_for, write_reshade_ini, RuntimeComponentId,
    RuntimeComponentStatus,
};
use vi_shaders::{
    analyze_build_logs, available_shader_packs, backup_and_clear_cache, export_cache_snapshot,
    find_dxc, import_cache_snapshot, inspect_cache_stats, inspect_driver_shader_caches,
    parse_preload_line, sync_custom_shaders_and_overlay, CacheStats, DriverCacheEntry,
    ShaderCompileResult, ShaderLogReport, ShaderPackInfo,
};

pub struct RunningProcess {
    pub profile_name: String,
    pub tracker: LivePerfTracker,
    pub samples: Vec<PerfSamplePoint>,
    pub started_instant: std::time::Instant,
    pub child: Option<tokio::process::Child>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub ipc: IpcController,
    pub discovery_cache: Mutex<Option<DiscoveryReport>>,
    pub running: Arc<Mutex<HashMap<u32, RunningProcess>>>,
    pub perf_db: Mutex<PerfDatabase>,
    pub sensors: Arc<Mutex<SystemSensorSampler>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryEventPayload {
    pub active_pids: Vec<u32>,
    pub snapshots: Vec<LiveTelemetrySnapshot>,
    pub windows: Vec<GameWindowInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLineEvent {
    pub build_id: String,
    pub pid: u32,
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchResult {
    pub pid: u32,
    pub command_line: String,
    pub hook_injected: bool,
    pub shader_overlay_dir: Option<PathBuf>,
}

fn find_hook_asi(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("VITweaksHook.asi"));
            candidates.push(dir.join("resources").join("VITweaksHook.asi"));
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("VITweaksHook.asi"));
    }
    // Development workspace path
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(ws_root) = manifest_dir.parent() {
        candidates.push(ws_root.join("native").join("build").join("Release").join("VITweaksHook.asi"));
        candidates.push(ws_root.join("native").join("build").join("Debug").join("VITweaksHook.asi"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn find_reshade_addon(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("VITweaksHDR.addon64"));
            candidates.push(dir.join("resources").join("VITweaksHDR.addon64"));
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("VITweaksHDR.addon64"));
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(ws_root) = manifest_dir.parent() {
        candidates.push(ws_root.join("native").join("build").join("Release").join("VITweaksHDR.addon64"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn lookup_build(state: &AppState, build_id: &str) -> Result<DetectedBuild, String> {
    let guard = state.discovery_cache.lock().map_err(|e| e.to_string())?;
    if let Some(ref rep) = *guard {
        if let Some(b) = rep.builds.iter().find(|b| b.id == build_id) {
            return Ok(b.clone());
        }
    }
    Err(format!("Build '{build_id}' not found; run workspace scan first."))
}

#[tauri::command]
fn cmd_probe_hardware() -> Result<HardwareReport, String> {
    probe_hardware().map_err(|e| e.to_string())
}

fn apply_overrides_to_report(rep: &mut DiscoveryReport, cfg: &AppConfig) {
    for b in &mut rep.builds {
        if let Some(ov) = cfg.build_overrides.get(&b.id) {
            if let Some(fam) = ov.family {
                b.family = fam;
                b.supports_shader_replace = matches!(
                    fam,
                    BuildFamily::Vodka
                        | BuildFamily::LarpCity
                        | BuildFamily::LarpAmd
                        | BuildFamily::LarpCnf
                        | BuildFamily::MiniXs
                        | BuildFamily::Darner
                );
                b.supports_native_preload = matches!(
                    fam,
                    BuildFamily::Vodka
                        | BuildFamily::LarpCity
                        | BuildFamily::LarpAmd
                        | BuildFamily::MiniXs
                        | BuildFamily::ReVictory
                        | BuildFamily::Victory
                );
            }
            if let Some(ref pw) = ov.portwatch_id {
                b.portwatch_id = (!pw.is_empty()).then(|| pw.clone());
            }
            if ov.confirmed {
                b.confidence = "high".to_string();
                b.manual = true;
                if !b.detection_signals.iter().any(|s| s.starts_with("manual confirmation")) {
                    b.detection_signals.push("manual confirmation by user".to_string());
                }
            }
        }
    }
}

#[tauri::command]
fn cmd_discover_workspace(state: State<'_, AppState>, extra_roots: Option<Vec<PathBuf>>) -> Result<DiscoveryReport, String> {
    let mut roots = {
        let cfg = state.config.lock().map_err(|e| e.to_string())?;
        cfg.custom_search_roots.clone()
    };
    if let Some(extra) = extra_roots {
        for r in extra {
            if !roots.contains(&r) {
                roots.push(r);
            }
        }
    }
    let mut rep = discover_workspace(&roots);
    {
        let mut cfg = state.config.lock().map_err(|e| e.to_string())?;
        apply_overrides_to_report(&mut rep, &cfg);
        if cfg.game_dir.is_none() {
            if let Some(g) = rep.games.first() {
                cfg.game_dir = Some(g.game_dir.clone());
                cfg.game_exe = Some(g.game_exe.clone());
            }
        }
        if cfg.active_build_id.is_none() {
            if let Some(b) = rep.builds.first() {
                cfg.active_build_id = Some(b.id.clone());
            }
        }
        let _ = save_config_to(&config_path(), &cfg);
    }
    *state.discovery_cache.lock().map_err(|e| e.to_string())? = Some(rep.clone());
    Ok(rep)
}

#[tauri::command]
fn cmd_load_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let cfg = state.config.lock().map_err(|e| e.to_string())?;
    Ok(cfg.clone())
}

#[tauri::command]
fn cmd_save_config(state: State<'_, AppState>, cfg: AppConfig) -> Result<(), String> {
    save_config_to(&config_path(), &cfg).map_err(|e| e.to_string())?;
    let pids: Vec<u32> = state
        .running
        .lock()
        .map_err(|e| e.to_string())?
        .keys()
        .copied()
        .collect();
    state
        .ipc
        .publish_config(&cfg.live_visual, &pids)
        .map_err(|e| e.to_string())?;
    *state.config.lock().map_err(|e| e.to_string())? = cfg;
    Ok(())
}

#[tauri::command]
fn cmd_apply_live_visual(state: State<'_, AppState>, visual: LiveVisualConfig) -> Result<(), String> {
    let pids: Vec<u32> = state
        .running
        .lock()
        .map_err(|e| e.to_string())?
        .keys()
        .copied()
        .collect();
    state
        .ipc
        .publish_config(&visual, &pids)
        .map_err(|e| e.to_string())?;
    let mut cfg = state.config.lock().map_err(|e| e.to_string())?;
    cfg.live_visual = visual;
    save_config_to(&config_path(), &cfg).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn cmd_recommend_profile(state: State<'_, AppState>, build_id: String) -> Result<BuildTweaksProfile, String> {
    let hw = probe_hardware().map_err(|e| e.to_string())?;
    let build = lookup_build(&state, &build_id)?;
    Ok(recommend_profile(&hw, &build))
}

#[tauri::command]
fn cmd_recommend_profile_with_goal(
    state: State<'_, AppState>,
    build_id: String,
    goal: OptimizationGoal,
) -> Result<BuildTweaksProfile, String> {
    let hw = probe_hardware().map_err(|e| e.to_string())?;
    let build = lookup_build(&state, &build_id)?;
    Ok(recommend_profile_for_goal(&hw, &build, goal))
}

#[tauri::command]
fn cmd_explain_profile(
    state: State<'_, AppState>,
    build_id: String,
    profile: BuildTweaksProfile,
) -> Result<Vec<ProfileRecommendation>, String> {
    let hw = probe_hardware().map_err(|e| e.to_string())?;
    let build = lookup_build(&state, &build_id)?;
    Ok(explain_profile(&hw, &build, &profile))
}

#[tauri::command]
fn cmd_poll_sensors(state: State<'_, AppState>) -> Result<HardwareSensorSnapshot, String> {
    let mut sampler = state.sensors.lock().map_err(|e| e.to_string())?;
    Ok(sampler.poll())
}

#[tauri::command]
fn cmd_inspect_driver_caches() -> Vec<DriverCacheEntry> {
    inspect_driver_shader_caches()
}

#[tauri::command]
fn cmd_set_build_override(
    state: State<'_, AppState>,
    build_id: String,
    family: Option<BuildFamily>,
    portwatch_id: Option<String>,
    confirmed: bool,
) -> Result<DiscoveryReport, String> {
    let cfg_snap = {
        let mut cfg = state.config.lock().map_err(|e| e.to_string())?;
        cfg.build_overrides.insert(
            build_id,
            BuildOverride {
                family,
                portwatch_id,
                confirmed,
            },
        );
        save_config_to(&config_path(), &cfg).map_err(|e| e.to_string())?;
        cfg.clone()
    };
    let mut guard = state.discovery_cache.lock().map_err(|e| e.to_string())?;
    let rep = guard
        .as_mut()
        .ok_or("No discovery cache present; scan workspace first.")?;
    apply_overrides_to_report(rep, &cfg_snap);
    Ok(rep.clone())
}

#[tauri::command]
async fn cmd_launch_build(
    app: AppHandle,
    state: State<'_, AppState>,
    build_id: String,
    game_exe: PathBuf,
    profile: BuildTweaksProfile,
) -> Result<LaunchResult, String> {
    let build = lookup_build(&state, &build_id)?;
    let hw = probe_hardware().map_err(|e| e.to_string())?;

    let mut shader_overlay_dir = None;
    if build.supports_shader_replace {
        if let Ok(res) = sync_custom_shaders_and_overlay(&build) {
            shader_overlay_dir = Some(res.overlay_dir);
        }
    }

    let hook_asi_path = if profile.inject_vi_tweaks_hook {
        find_hook_asi(&app)
    } else {
        None
    };

    let vault_dlss = vault_dir_for(RuntimeComponentId::Dlss);
    let vault_fsr = vault_dir_for(RuntimeComponentId::Fsr);
    let vault_xess = vault_dir_for(RuntimeComponentId::XeSs);
    let vault_sl = vault_dir_for(RuntimeComponentId::Streamline);
    let vault_mfg = vault_dir_for(RuntimeComponentId::MfgUnlocker).join("MFGUnlocker.dll");

    let paths = RuntimePathsOverride {
        shader_replace_dir: shader_overlay_dir.clone(),
        dlss_dir: (!build.has_dlss && vault_dlss.is_dir()).then_some(vault_dlss),
        fsr_dir: (!build.has_fsr && vault_fsr.is_dir()).then_some(vault_fsr),
        xess_dir: (!build.has_xess && vault_xess.is_dir()).then_some(vault_xess),
        streamline_dir: (!build.has_streamline && vault_sl.is_dir()).then_some(vault_sl),
        mfg_unlocker_dll: (!build.has_mfg_unlocker && vault_mfg.is_file()).then_some(vault_mfg),
        hook_asi_path: hook_asi_path.clone(),
    };

    let plan = build_launch_plan(&build, &game_exe, &profile, &paths);
    apply_ini_patches(&plan.ini_patches).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&plan.exe_path);
    cmd.current_dir(&plan.working_dir)
        .args(&plan.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (k, _) in std::env::vars() {
        if plan.clear_prefixes.iter().any(|p| k.starts_with(p)) {
            cmd.env_remove(&k);
        }
    }
    for (k, v) in &plan.env_vars {
        cmd.env(k, v);
    }

    let command_line = format!("{} {}", plan.exe_path.display(), plan.args.join(" "));
    let mut child = cmd.spawn().map_err(|e| format!("Failed starting {}: {e}", plan.exe_path.display()))?;
    let pid = child.id().ok_or("Child process exited immediately")?;

    // Publish live visual configuration to the new PID
    {
        let cfg = state.config.lock().map_err(|e| e.to_string())?;
        let _ = state.ipc.publish_config(&cfg.live_visual, &[pid]);
    }

    if let Some(stdout) = child.stdout.take() {
        let app_c = app.clone();
        let bid = build.id.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = app_c.emit("vi://build-log", LogLineEvent {
                    build_id: bid.clone(),
                    pid,
                    stream: "stdout".into(),
                    line,
                });
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_c = app.clone();
        let bid = build.id.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = app_c.emit("vi://build-log", LogLineEvent {
                    build_id: bid.clone(),
                    pid,
                    stream: "stderr".into(),
                    line,
                });
            }
        });
    }

    let gpu_name = hw
        .gpus
        .get(hw.primary_gpu_index)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| "Unknown GPU".into());

    let tracker = LivePerfTracker {
        pid,
        build_id: build.id.clone(),
        build_name: build.name.clone(),
        build_family: build.family.display_name().to_string(),
        build_version: build.version_tag.clone().unwrap_or_else(|| "local".into()),
        gpu_name,
        driver_version: "Windows DXGI".into(),
        console_mode: profile.console_mode.clone(),
        resolution: profile.resolution.clone(),
        upscaler: format!("{}:{}", profile.upscaler, profile.upscaler_mode),
        frame_gen: format!("{}:{}x", profile.frame_generator, profile.fg_multiplier),
        preset_name: format!("{:?}", profile.tier),
        shader_packs: profile.active_shader_packs.join(","),
        started_at_epoch_s: Utc::now().timestamp(),
        ..Default::default()
    };

    state.running.lock().map_err(|e| e.to_string())?.insert(
        pid,
        RunningProcess {
            profile_name: format!("{:?}", profile.tier),
            tracker,
            samples: Vec::new(),
            started_instant: std::time::Instant::now(),
            child: Some(child),
        },
    );

    Ok(LaunchResult {
        pid,
        command_line,
        hook_injected: hook_asi_path.is_some(),
        shader_overlay_dir,
    })
}

#[tauri::command]
async fn cmd_stop_build(state: State<'_, AppState>, pid: u32) -> Result<(), String> {
    let mut child_opt = {
        let mut guard = state.running.lock().map_err(|e| e.to_string())?;
        guard.get_mut(&pid).and_then(|r| r.child.take())
    };
    if let Some(ref mut child) = child_opt {
        child.kill().await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn cmd_preload_shaders(
    app: AppHandle,
    state: State<'_, AppState>,
    build_id: String,
    game_dir: PathBuf,
    game_exe: PathBuf,
    threads: String,
) -> Result<i32, String> {
    let build = lookup_build(&state, &build_id)?;
    let plan = build_preload_plan(&build, &game_dir, &game_exe, &threads);
    let mut cmd = Command::new(&plan.exe_path);
    cmd.current_dir(&plan.working_dir)
        .args(&plan.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, _) in std::env::vars() {
        if plan.clear_prefixes.iter().any(|p| k.starts_with(p)) {
            cmd.env_remove(&k);
        }
    }
    for (k, v) in &plan.env_vars {
        cmd.env(k, v);
    }

    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let pid = child.id().unwrap_or(0);
    if let Some(stdout) = child.stdout.take() {
        let app_c = app.clone();
        let bid = build.id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(prog) = parse_preload_line(&line) {
                    let _ = app_c.emit("vi://preload-progress", prog);
                }
                let _ = app_c.emit("vi://build-log", LogLineEvent {
                    build_id: bid.clone(),
                    pid,
                    stream: "preload".into(),
                    line,
                });
            }
        });
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    Ok(status.code().unwrap_or(-1))
}

#[tauri::command]
fn cmd_find_windows(state: State<'_, AppState>) -> Result<Vec<GameWindowInfo>, String> {
    let pids: Vec<u32> = state
        .running
        .lock()
        .map_err(|e| e.to_string())?
        .keys()
        .copied()
        .collect();
    Ok(find_game_windows(&pids))
}

#[tauri::command]
fn cmd_toggle_borderless(hwnd: isize, borderless: bool, monitor_index: Option<usize>) -> Result<(), String> {
    if borderless {
        let hw = probe_hardware().map_err(|e| e.to_string())?;
        let disp = monitor_index.and_then(|i| hw.displays.get(i)).or_else(|| hw.displays.first());
        apply_borderless(hwnd, disp).map_err(|e| e.to_string())
    } else {
        restore_bordered(hwnd).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn cmd_inspect_runtimes() -> Vec<RuntimeComponentStatus> {
    inspect_vault_status()
}

#[tauri::command]
async fn cmd_install_runtime(id: RuntimeComponentId) -> Result<RuntimeComponentStatus, String> {
    install_runtime_component(id).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_deploy_runtime(
    state: State<'_, AppState>,
    id: RuntimeComponentId,
    build_id: String,
    as_proxy_dxgi: bool,
    as_proxy_winmm: bool,
) -> Result<(), String> {
    let build = lookup_build(&state, &build_id)?;
    deploy_component_to_build(id, &build, as_proxy_dxgi, as_proxy_winmm)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_deploy_reshade_bridge(app: AppHandle, state: State<'_, AppState>, build_id: String) -> Result<PathBuf, String> {
    let build = lookup_build(&state, &build_id)?;
    let addon = find_reshade_addon(&app).ok_or("VITweaksHDR.addon64 not built yet")?;
    let dest = build.bin_dir.join("VITweaksHDR.addon64");
    std::fs::copy(&addon, &dest).map_err(|e| e.to_string())?;
    write_reshade_ini(&build.bin_dir.join("ReShade.ini"), &build.bin_dir).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[tauri::command]
fn cmd_restore_build(state: State<'_, AppState>, build_id: String) -> Result<(), String> {
    let build = lookup_build(&state, &build_id)?;
    restore_build_backups(&build).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_import_custom_runtime(id: RuntimeComponentId, files: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    import_custom_runtime_files(id, &files).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_run_nv_profile(exe_path: PathBuf, heap_mb: u32) -> Result<(), String> {
    run_elevated_nv_profile(&exe_path, heap_mb).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_run_defender_exclusion(cache_dir: PathBuf) -> Result<(), String> {
    run_elevated_defender_exclusion(&cache_dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_list_shader_packs() -> Vec<ShaderPackInfo> {
    available_shader_packs()
}

#[tauri::command]
fn cmd_sync_shaders(state: State<'_, AppState>, build_id: String) -> Result<ShaderCompileResult, String> {
    let build = lookup_build(&state, &build_id)?;
    sync_custom_shaders_and_overlay(&build).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_inspect_cache(cache_dir: PathBuf) -> CacheStats {
    inspect_cache_stats(&cache_dir)
}

#[tauri::command]
fn cmd_export_cache(cache_dir: PathBuf, archive_path: PathBuf) -> Result<u64, String> {
    export_cache_snapshot(&cache_dir, &archive_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_import_cache(archive_path: PathBuf, target_cache_dir: PathBuf) -> Result<u64, String> {
    import_cache_snapshot(&archive_path, &target_cache_dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_analyze_logs(state: State<'_, AppState>, build_id: String) -> Result<ShaderLogReport, String> {
    let build = lookup_build(&state, &build_id)?;
    Ok(analyze_build_logs(&build))
}

#[tauri::command]
fn cmd_list_perf_sessions(state: State<'_, AppState>, build_id: Option<String>) -> Result<Vec<PerfSessionRecord>, String> {
    let db = state.perf_db.lock().map_err(|e| e.to_string())?;
    db.list_sessions(build_id.as_deref(), 50).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_summarize_perf_by_build(state: State<'_, AppState>) -> Result<Vec<BuildSummaryRow>, String> {
    let db = state.perf_db.lock().map_err(|e| e.to_string())?;
    db.summarize_by_build().map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_export_perf_csv(state: State<'_, AppState>, session_id: i64, out_path: PathBuf) -> Result<(), String> {
    let db = state.perf_db.lock().map_err(|e| e.to_string())?;
    db.export_session_csv(session_id, &out_path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_fetch_portwatch(allow_network: bool) -> Result<PortWatchSnapshot, String> {
    fetch_or_load_portwatch(allow_network).await.map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticCheck {
    pub label: String,
    /// "pass" | "warn" | "fail" | "info"
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsReport {
    pub generated_at: String,
    pub checks: Vec<DiagnosticCheck>,
}

#[tauri::command]
fn cmd_run_diagnostics(app: AppHandle, state: State<'_, AppState>) -> Result<DiagnosticsReport, String> {
    let mut checks: Vec<DiagnosticCheck> = Vec::new();
    let mut push = |label: &str, status: &str, detail: String| {
        checks.push(DiagnosticCheck {
            label: label.to_string(),
            status: status.to_string(),
            detail,
        });
    };

    match probe_hardware() {
        Ok(hw) => {
            let gpu = hw.gpus.get(hw.primary_gpu_index);
            match gpu {
                Some(g) => push(
                    "Primary GPU (DXGI)",
                    if g.supports_dx12_2 { "pass" } else { "warn" },
                    format!(
                        "{} | {} MB VRAM | DX12.2: {} | Mesh: {} | DXR1.1: {} | Driver: {}",
                        g.name,
                        g.dedicated_vram_mb,
                        g.supports_dx12_2,
                        g.supports_mesh_shaders,
                        g.supports_dxr_1_1,
                        if g.driver_version.is_empty() { "unknown".to_string() } else { g.driver_version.clone() }
                    ),
                ),
                None => push("Primary GPU (DXGI)", "fail", "No DXGI adapters enumerated.".into()),
            }
            let hdr = hw.displays.iter().any(|d| d.hdr_active);
            push(
                "Displays",
                if hw.displays.is_empty() { "fail" } else { "pass" },
                format!(
                    "{} attached | HDR active: {} | CPU: {} | {} ({})",
                    hw.displays.len(),
                    hdr,
                    if hw.cpu_name.is_empty() { "unknown".to_string() } else { hw.cpu_name.clone() },
                    hw.windows_version,
                    hw.os_build
                ),
            );
            if !hdr {
                push("HDR output", "info", "No display currently in HDR mode. Enable Windows Advanced Color to use HDR tone mapping.".into());
            }
        }
        Err(e) => push("Hardware probe", "fail", e.to_string()),
    }

    match find_dxc() {
        Some(p) => push("dxc.exe (Windows SDK)", "pass", p.display().to_string()),
        None => push("dxc.exe (Windows SDK)", "warn", "Not found; custom HLSL compilation will be skipped until the SDK is installed.".into()),
    }

    match find_hook_asi(&app) {
        Some(p) => push("VITweaksHook.asi", "pass", p.display().to_string()),
        None => push("VITweaksHook.asi", "warn", "Hook not staged next to the app; color/HDR/telemetry need it. Rebuild native or place it beside vi-tweaks.exe.".into()),
    }
    match find_reshade_addon(&app) {
        Some(p) => push("VITweaksHDR ReShade addon", "pass", p.display().to_string()),
        None => push("VITweaksHDR ReShade addon", "info", "Not built; ReShade HDR bridge deploy will report this clearly.".into()),
    }

    let vault = inspect_vault_status();
    let ready = vault.iter().filter(|v| v.installed_in_vault).count();
    push(
        "Runtime vault",
        if ready == 0 { "info" } else { "pass" },
        format!("{ready}/{} verified components present in {}", vault.len(), vault_root_display()),
    );

    match load_cached_portwatch() {
        Some(snap) => push(
            "PortWatch dataset cache",
            "pass",
            format!(
                "{} builds, {} mods, dataset updated {} ({})",
                snap.builds.len(),
                snap.mods.len(),
                snap.updated.clone().unwrap_or_else(|| "unknown".into()),
                if snap.from_cache { "cached snapshot" } else { "live" }
            ),
        ),
        None => push("PortWatch dataset cache", "warn", "No cached snapshot yet. Enable sync in Settings, then refresh Community Intelligence.".into()),
    }

    {
        let cfg_path = config_path();
        push(
            "Config file",
            if cfg_path.is_file() { "pass" } else { "info" },
            cfg_path.display().to_string(),
        );
    }

    {
        let guard = state.discovery_cache.lock().map_err(|e| e.to_string())?;
        match &*guard {
            Some(rep) => {
                let issues: usize = rep.games.iter().map(|g| g.issues.len()).sum();
                push(
                    "Discovery",
                    if issues > 0 { "warn" } else { "pass" },
                    format!("{} game(s), {} build(s), {issues} integrity issue(s)", rep.games.len(), rep.builds.len()),
                );
            }
            None => push("Discovery", "info", "No scan run yet this session. Run a scan from Overview or Build Manager.".into()),
        }
    }

    {
        let db = state.perf_db.lock().map_err(|e| e.to_string())?;
        let summaries = db.summarize_by_build().unwrap_or_default();
        let runs: i64 = summaries.iter().map(|s| s.run_count).sum();
        push(
            "Performance database",
            if runs > 0 { "pass" } else { "info" },
            format!("{runs} recorded session(s) across {} build(s) in {}", summaries.len(), PerfDatabase::default_path().display()),
        );
    }

    let sensor_tick_snap = if let Ok(mut sampler) = state.sensors.lock() {
        Some(sampler.poll())
    } else {
        None
    };
    if let Some(ss) = sensor_tick_snap {
        push(
            "Hardware sensors",
            if ss.gpu_provider.is_some() { "pass" } else { "info" },
            format!(
                "RAM {} / {} MB ({:.0}%) | CPU: {} | GPU telemetry: {} ({})",
                ss.ram_used_mb,
                ss.ram_total_mb,
                ss.ram_used_pct,
                ss.cpu_usage_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "initializing".into()),
                ss.gpu_provider.as_deref().unwrap_or("Unavailable"),
                ss.gpu_temp_c.map(|t| format!("{t:.0} C")).unwrap_or_else(|| "no sensor".into())
            ),
        );
    }

    let drv_caches = inspect_driver_shader_caches();
    let existing_caches: Vec<String> = drv_caches
        .iter()
        .filter(|c| c.exists)
        .map(|c| format!("{} ({:.1} MB)", c.label, c.total_bytes as f64 / (1024.0 * 1024.0)))
        .collect();
    push(
        "GPU driver shader caches",
        if existing_caches.is_empty() { "info" } else { "pass" },
        if existing_caches.is_empty() {
            "No driver shader caches detected under %LOCALAPPDATA% yet.".into()
        } else {
            existing_caches.join(" · ")
        },
    );

    Ok(DiagnosticsReport {
        generated_at: Utc::now().to_rfc3339(),
        checks,
    })
}

fn vault_root_display() -> String {
    vi_runtimes::vault_root().display().to_string()
}

#[tauri::command]
fn cmd_inspect_directory(path: PathBuf) -> Result<DiscoveryReport, String> {
    if !path.is_dir() {
        return Err(format!("Not a directory: {}", path.display()));
    }
    Ok(vi_core::discovery::discover_in_roots(&[path]))
}

#[tauri::command]
fn cmd_clear_cache(cache_dir: PathBuf) -> Result<(u64, PathBuf), String> {
    backup_and_clear_cache(&cache_dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_write_text_file(path: PathBuf, contents: String) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, contents).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_read_text_file(path: PathBuf) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err("File is larger than 2 MiB; refusing to load it as text.".into());
    }
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

fn spawn_telemetry_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(500));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);
            let state = app.state::<AppState>();
            if tick_count.is_multiple_of(2) {
                if let Ok(mut sampler) = state.sensors.lock() {
                    let s = sampler.poll();
                    let _ = app.emit("vi://sensors", s);
                }
            }
            let auto_borderless = state
                .config
                .lock()
                .map(|c| c.auto_borderless_watch)
                .unwrap_or(false);
            let target_mon = state
                .config
                .lock()
                .map(|c| c.live_visual.target_monitor_index)
                .unwrap_or(-1);

            let mut snapshots = Vec::new();
            let mut finished_records: Vec<(PerfSessionRecord, Vec<PerfSamplePoint>)> = Vec::new();
            let mut active_pids = Vec::new();

            if let Ok(mut guard) = state.running.lock() {
                let pids: Vec<u32> = guard.keys().copied().collect();
                for pid in pids {
                    let mut exited = false;
                    if let Some(proc) = guard.get_mut(&pid) {
                        if let Some(ref mut child) = proc.child {
                            if let Ok(Some(_status)) = child.try_wait() {
                                exited = true;
                            }
                        }
                        if let Some(snap) = IpcController::read_telemetry(pid) {
                            proc.tracker.push_snapshot(snap);
                            proc.samples.push(PerfSamplePoint {
                                t_sec: proc.started_instant.elapsed().as_secs_f64(),
                                fps: snap.fps_instant as f64,
                                frametime_ms: snap.frametime_ms as f64,
                                vram_mb: snap.vram_used_mb as f64,
                            });
                            snapshots.push(snap);
                        }
                        if exited {
                            let summary = proc.tracker.current_summary();
                            let dur = proc.started_instant.elapsed().as_secs_f64();
                            if !proc.tracker.samples_frametime_ms.is_empty() && dur >= 2.0 {
                                let rec = PerfSessionRecord {
                                    id: 0,
                                    build_id: proc.tracker.build_id.clone(),
                                    build_name: proc.tracker.build_name.clone(),
                                    build_family: proc.tracker.build_family.clone(),
                                    build_version: proc.tracker.build_version.clone(),
                                    gpu_name: proc.tracker.gpu_name.clone(),
                                    driver_version: proc.tracker.driver_version.clone(),
                                    console_mode: proc.tracker.console_mode.clone(),
                                    resolution: proc.tracker.resolution.clone(),
                                    upscaler: proc.tracker.upscaler.clone(),
                                    frame_gen: proc.tracker.frame_gen.clone(),
                                    preset_name: proc.profile_name.clone(),
                                    shader_packs: proc.tracker.shader_packs.clone(),
                                    started_at: Utc::now().to_rfc3339(),
                                    duration_s: dur,
                                    avg_fps: summary.avg_fps as f64,
                                    median_fps: summary.median_fps as f64,
                                    fps_1_low: summary.fps_1_low as f64,
                                    fps_0_1_low: summary.fps_0_1_low as f64,
                                    avg_frametime_ms: summary.avg_frametime_ms as f64,
                                    p95_ms: summary.p95_ms as f64,
                                    p99_ms: summary.p99_ms as f64,
                                    hitch_count: proc.tracker.hitch_count as i64,
                                    peak_vram_mb: proc.tracker.peak_vram_mb as f64,
                                    peak_ram_mb: proc.tracker.peak_ram_mb as f64,
                                    shared_spill_mb: proc.tracker.peak_shared_spill_mb as f64,
                                };
                                finished_records.push((rec, std::mem::take(&mut proc.samples)));
                            }
                        } else {
                            active_pids.push(pid);
                        }
                    }
                    if exited {
                        guard.remove(&pid);
                    }
                }
            }

            if !finished_records.is_empty() {
                if let Ok(db) = state.perf_db.lock() {
                    for (rec, samples) in finished_records {
                        let _ = db.insert_session(&rec, &samples);
                    }
                }
            }

            let windows = if active_pids.is_empty() {
                Vec::new()
            } else {
                let wins = find_game_windows(&active_pids);
                if auto_borderless {
                    let hw_opt = probe_hardware().ok();
                    let disp = hw_opt.as_ref().and_then(|hw| {
                        if target_mon >= 0 {
                            hw.displays.get(target_mon as usize)
                        } else {
                            hw.displays.first()
                        }
                    });
                    for w in &wins {
                        if w.mode == WindowMode::Bordered {
                            let _ = apply_borderless(w.hwnd, disp);
                        }
                    }
                }
                wins
            };

            let _ = app.emit(
                "vi://telemetry",
                TelemetryEventPayload {
                    active_pids,
                    snapshots,
                    windows,
                },
            );
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cfg = load_config_from(&config_path()).unwrap_or_default();
    let ipc = IpcController::new().expect("failed initializing Windows shared-memory IPC");
    let _ = ipc.publish_config(&cfg.live_visual, &[]);
    let perf_db = PerfDatabase::open(&PerfDatabase::default_path())
        .expect("failed opening VI Tweaks SQLite database");

    let state = AppState {
        config: Mutex::new(cfg),
        ipc,
        discovery_cache: Mutex::new(None),
        running: Arc::new(Mutex::new(HashMap::new())),
        perf_db: Mutex::new(perf_db),
        sensors: Arc::new(Mutex::new(SystemSensorSampler::new())),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .manage(state)
        .setup(|app| {
            spawn_telemetry_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd_probe_hardware,
            cmd_discover_workspace,
            cmd_load_config,
            cmd_save_config,
            cmd_apply_live_visual,
            cmd_recommend_profile,
            cmd_recommend_profile_with_goal,
            cmd_explain_profile,
            cmd_poll_sensors,
            cmd_inspect_driver_caches,
            cmd_set_build_override,
            cmd_launch_build,
            cmd_stop_build,
            cmd_preload_shaders,
            cmd_find_windows,
            cmd_toggle_borderless,
            cmd_inspect_runtimes,
            cmd_install_runtime,
            cmd_deploy_runtime,
            cmd_deploy_reshade_bridge,
            cmd_restore_build,
            cmd_import_custom_runtime,
            cmd_run_nv_profile,
            cmd_run_defender_exclusion,
            cmd_list_shader_packs,
            cmd_sync_shaders,
            cmd_inspect_cache,
            cmd_export_cache,
            cmd_import_cache,
            cmd_analyze_logs,
            cmd_list_perf_sessions,
            cmd_summarize_perf_by_build,
            cmd_export_perf_csv,
            cmd_fetch_portwatch,
            cmd_run_diagnostics,
            cmd_inspect_directory,
            cmd_clear_cache,
            cmd_write_text_file,
            cmd_read_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error running VI Tweaks");
}
