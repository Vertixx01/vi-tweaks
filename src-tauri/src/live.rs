//! Follows running builds: their frames, their state, recordings, and the live link that carries the look.
use crate::state::{AppState, Lock};
use anyhow::Result;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use vi_core::process::pids_running;
use vi_core::{apply_borderless, find_game_windows, find_screen, place_on, ScreenChoice, SensorSnapshot, SystemSensorSampler, VisualSettings, WindowMode};
use vi_perf::{Conditions, Frame, PresentMon, RecordingInfo, SensorSample, Summary};
use vi_tweaks_link::{Config, Link, Status};

pub struct Running {
    pub build_id: String,
    pub build_name: String,
    pub since: Instant,
    /// Set when VI Tweaks started it. Only then may VI Tweaks end it.
    pub child: Option<std::process::Child>,
    pub link: Option<Link>,
    pub cursor: u64,
    /// About the last two seconds.
    pub recent: VecDeque<Frame>,
    pub log: Option<PathBuf>,
    /// What to do with its window once it appears.
    pub window: Option<WindowWish>,
}

#[derive(Clone)]
pub struct WindowWish {
    pub borderless: bool,
    pub screen: Option<ScreenChoice>,
}

impl WindowWish {
    pub fn of(o: &vi_core::LaunchOptions) -> Option<Self> {
        (o.borderless || o.screen.is_some()).then(|| Self { borderless: o.borderless, screen: o.screen.clone() })
    }
}

pub struct Recorder {
    pub pid: u32,
    pub info: RecordingInfo,
    pub since: Instant,
    pub frames: Vec<Frame>,
    pub sensors: Vec<SensorSample>,
    pub presentmon: Option<PresentMon>,
}

#[derive(Serialize, Clone)]
struct StatusView {
    producer: &'static str,
    version: String,
    width: u32,
    height: u32,
    color: &'static str,
    grade_active: bool,
    /// The build has taken in the settings sent last.
    up_to_date: bool,
    error: Option<String>,
    display_peak_nits: Option<f32>,
    vram_used_mb: Option<f32>,
    vram_budget_mb: Option<f32>,
}

#[derive(Serialize, Clone)]
struct RunningView {
    pid: u32,
    build_id: String,
    build_name: String,
    ours: bool,
    uptime_s: u64,
    linked: bool,
    status: Option<StatusView>,
    fps: Option<f64>,
    rendered_fps: Option<f64>,
    /// Frame times since the last event.
    frames: Vec<f32>,
    window: Option<&'static str>,
}

#[derive(Serialize, Clone)]
struct RecorderView {
    pid: u32,
    build_id: String,
    seconds: f64,
    frames: usize,
    source: String,
    fps: Option<f64>,
}

#[derive(Serialize, Clone)]
struct Live {
    running: Vec<RunningView>,
    recording: Option<RecorderView>,
}

pub fn link_config(v: &VisualSettings, compare: f32) -> Config {
    let v = v.clamped();
    Config {
        enabled: u32::from(v.enabled),
        compare: compare.clamp(0.0, 1.0),
        exposure: v.exposure,
        contrast: v.contrast,
        brightness: v.brightness,
        saturation: v.saturation,
        vibrance: v.vibrance,
        gamma: v.gamma,
        highlights: v.highlights,
        shadows: v.shadows,
        temperature: v.temperature,
        tint: v.tint,
        sharpening: v.sharpening,
        hdr_paper_white: v.hdr_paper_white,
        hdr_peak: v.hdr_peak,
        hdr_rolloff: v.hdr_rolloff,
        hdr_black: v.hdr_black,
        hdr_override: u32::from(v.hdr_custom),
    }
}

/// Sends each running build the look that belongs to it.
pub fn push_looks(state: &AppState) {
    let compare = *state.compare.get();
    let config = state.config.get().clone();
    for r in state.running.get().values() {
        if let Some(link) = &r.link {
            link.write_config(&link_config(&config.look_for(Some(&r.build_id)), compare));
        }
    }
}

fn describe(s: &Status, sent: Option<u32>) -> StatusView {
    let known = |v: f32| (v.is_finite() && v > 0.0).then_some(v);
    let end = s.version.iter().position(|&b| b == 0).unwrap_or(s.version.len());
    StatusView {
        producer: match s.producer {
            vi_tweaks_link::PRODUCER_BUILD => "build",
            vi_tweaks_link::PRODUCER_HOOK => "hook",
            _ => "unknown",
        },
        version: String::from_utf8_lossy(&s.version[..end]).into_owned(),
        width: s.width,
        height: s.height,
        color: match s.color_space {
            vi_tweaks_link::COLOR_SDR => "sdr",
            vi_tweaks_link::COLOR_HDR10 => "hdr10",
            vi_tweaks_link::COLOR_SCRGB => "scrgb",
            _ => "unknown",
        },
        grade_active: s.grade_active == 1,
        up_to_date: sent.is_some_and(|n| n == s.applied_seq),
        error: (s.error != 0).then(|| format!("0x{:08X}", s.error)),
        display_peak_nits: known(s.display_peak_nits),
        vram_used_mb: known(s.vram_used_mb),
        vram_budget_mb: known(s.vram_budget_mb),
    }
}

/// Ends a recording and saves it. Returns None when it was too short to mean anything.
pub fn finish_recording(state: &AppState) -> Result<Option<i64>> {
    let Some(mut r) = state.recorder.get().take() else { return Ok(None) };
    if let Some(p) = &mut r.presentmon {
        p.poll(&mut r.frames);
    }
    state.db(|db| db.insert(r.info, &r.frames, &r.sensors))
}

fn sample(t: f32, s: &SensorSnapshot) -> SensorSample {
    SensorSample {
        t,
        gpu_load: s.gpu_load.value().copied(),
        gpu_temp: s.gpu_temp.value().copied(),
        gpu_power: s.gpu_power_w.value().copied(),
        vram_mb: s.vram_used_mb.value().copied(),
        cpu_load: s.cpu_load.value().copied(),
        ram_mb: Some(s.ram_used_mb),
    }
}

/// Finds builds started outside VI Tweaks and drops ones that ended.
fn track_processes(app: &AppHandle, state: &AppState) {
    let builds = state.report.get().builds.clone();
    let mut changed = false;
    let mut alive: BTreeMap<u32, &vi_core::DetectedBuild> = BTreeMap::new();
    for b in &builds {
        for pid in pids_running(&b.exe_path) {
            alive.insert(pid, b);
        }
    }
    let ended: Vec<u32> = {
        let mut running = state.running.get();
        let ended: Vec<u32> = running
            .iter_mut()
            .filter_map(|(pid, r)| {
                let gone = match &mut r.child {
                    Some(c) => !matches!(c.try_wait(), Ok(None)),
                    None => !alive.contains_key(pid),
                };
                gone.then_some(*pid)
            })
            .collect();
        for pid in &ended {
            if let Some(mut r) = running.remove(pid) {
                changed = true;
                // A first run makes the build's data folder and options file.
                let _ = state.build(&r.build_id);
                let code = r.child.as_mut().and_then(|c| c.try_wait().ok().flatten()).and_then(|s| s.code());
                let _ = app.emit("build-ended", serde_json::json!({
                    "build_id": r.build_id, "build_name": r.build_name, "code": code, "seconds": r.since.elapsed().as_secs(), "ours": r.child.is_some()
                }));
            }
        }
        for (pid, b) in alive {
            running.entry(pid).or_insert_with(|| {
                changed = true;
                Running {
                    build_id: b.id.clone(), build_name: b.name.clone(), since: Instant::now(), child: None, link: None, cursor: 0,
                    recent: VecDeque::new(), log: None, window: None,
                }
            });
        }
        ended
    };
    if state.recorder.get().as_ref().is_some_and(|r| ended.contains(&r.pid)) {
        let saved = finish_recording(state);
        let _ = app.emit("recording-saved", serde_json::json!({ "id": saved.as_ref().ok().copied().flatten(), "error": saved.as_ref().err().map(|e| format!("{e:#}")) }));
    }
    if changed {
        push_looks(state);
    }
}

fn fps_of(recent: &VecDeque<Frame>) -> (Option<f64>, Option<f64>) {
    let frames: Vec<Frame> = recent.iter().copied().collect();
    match vi_perf::summarize(&frames) {
        Some(Summary { fps, rendered_fps, frames, .. }) if frames >= 5 => (Some(fps), rendered_fps),
        _ => (None, None),
    }
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sampler = SystemSensorSampler::new();
        let mut tick = 0u64;
        loop {
            let began = Instant::now();
            let state = app.state::<AppState>();
            // One bad reading must not end live data for the rest of the session.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(&app, &state, &mut sampler, tick)));
            tick += 1;
            std::thread::sleep(Duration::from_millis(500).saturating_sub(began.elapsed()));
        }
    });
}

fn step(app: &AppHandle, state: &AppState, sampler: &mut SystemSensorSampler, tick: u64) {
    if tick.is_multiple_of(4) {
        track_processes(app, state);
    }
    let seen = app.get_webview_window("main").is_some_and(|w| !w.is_minimized().unwrap_or(false));
    let recording = state.recorder.get().is_some();

    if tick.is_multiple_of(2) && (seen || recording) {
        let hardware = state.hardware().ok();
        let snapshot = sampler.poll(hardware.as_ref().and_then(|h| h.gpus.get(h.primary_gpu_index)));
        if let Some(r) = state.recorder.get().as_mut() {
            let t = r.since.elapsed().as_secs_f32();
            r.sensors.push(sample(t, &snapshot));
        }
        if seen {
            let _ = app.emit("sensors", &snapshot);
        }
    }

    let config = state.config.get().clone();
    let compare = *state.compare.get();
    let mut views = Vec::new();
    for (pid, r) in state.running.get().iter_mut() {
        if r.link.is_none() {
            // A build started elsewhere makes its own link, named after its process.
            if let Ok(link) = Link::open(&pid.to_string()) {
                link.write_config(&link_config(&config.look_for(Some(&r.build_id)), compare));
                r.cursor = link.frame_count();
                r.link = Some(link);
            }
        }
        let mut fresh = Vec::new();
        let mut missed = 0;
        if let Some(link) = &r.link {
            missed = link.drain_frames(&mut r.cursor, &mut fresh);
        }
        let windows = find_game_windows(&[*pid]);
        if let (Some(wish), Some(w)) = (r.window.clone(), windows.iter().max_by_key(|w| w.width * w.height).filter(|w| w.width > 200)) {
            let screen = wish.screen.as_ref().and_then(|s| find_screen(&s.id));
            let done = match &screen {
                _ if wish.borderless && w.mode == WindowMode::Bordered => apply_borderless(w.hwnd, screen.as_ref()),
                Some(s) => place_on(w, s),
                None => Ok(()),
            };
            if done.is_ok() {
                r.window = None;
                if let (None, Some(missing)) = (&screen, &wish.screen) {
                    let name = if missing.name.is_empty() { "The screen you chose" } else { &missing.name };
                    let _ = app.emit("notice", serde_json::json!({ "title": format!("{name} is not connected"), "body": format!("{} stays on the screen it opened on.", r.build_name) }));
                }
            }
        }
        if let Some(rec) = state.recorder.get().as_mut().filter(|x| x.pid == *pid) {
            match &mut rec.presentmon {
                Some(p) => {
                    let before = rec.frames.len();
                    p.poll(&mut rec.frames);
                    if fresh.is_empty() {
                        fresh = rec.frames[before..].to_vec();
                    }
                }
                None => {
                    rec.frames.extend(&fresh);
                    rec.info.missed += missed;
                }
            }
        }
        r.recent.extend(&fresh);
        let mut span: f32 = r.recent.iter().map(|f| f.ms).sum();
        while span > 2000.0 {
            span -= r.recent.pop_front().map_or(span, |f| f.ms);
        }
        if fresh.is_empty() && tick.is_multiple_of(8) {
            r.recent.clear();
        }
        let (fps, rendered_fps) = fps_of(&r.recent);
        let sent = r.link.as_ref().and_then(|l| l.read_config()).map(|(_, n)| n);
        views.push(RunningView {
            pid: *pid,
            build_id: r.build_id.clone(),
            build_name: r.build_name.clone(),
            ours: r.child.is_some(),
            uptime_s: r.since.elapsed().as_secs(),
            linked: r.link.is_some(),
            status: r.link.as_ref().and_then(|l| l.read_status()).filter(|s| s.producer != 0).map(|s| describe(&s, sent)),
            fps,
            rendered_fps,
            frames: fresh.iter().map(|f| f.ms).collect(),
            window: windows.iter().max_by_key(|w| w.width * w.height).map(|w| if w.mode == WindowMode::Borderless { "borderless" } else { "bordered" }),
        });
    }
    if seen {
        let recording = state.recorder.get().as_ref().map(|r| RecorderView {
            pid: r.pid,
            build_id: r.info.build_id.clone(),
            seconds: r.since.elapsed().as_secs_f64(),
            frames: r.frames.len(),
            source: r.info.source.clone(),
            fps: vi_perf::summarize(&r.frames[r.frames.len().saturating_sub(200)..]).map(|s| s.fps),
        });
        let _ = app.emit("live", Live { running: views, recording });
    }
}

/// The facts that decide whether two recordings can be compared.
pub fn conditions(state: &AppState, build: &vi_core::DetectedBuild, status: Option<Status>) -> Conditions {
    let hw = state.hardware().ok();
    let gpu = hw.as_ref().and_then(|h| h.gpus.get(h.primary_gpu_index));
    let options = vi_adapters::build_settings(build)
        .map(|s| s.options.into_iter().filter(|o| o.current != "default").map(|o| (o.def.label, o.current)).collect())
        .unwrap_or_default();
    Conditions {
        gpu: gpu.map(|g| g.name.clone()).unwrap_or_default(),
        driver: gpu.map(|g| g.driver_version.clone()).unwrap_or_default(),
        cpu: hw.as_ref().map(|h| h.cpu_name.clone()).unwrap_or_default(),
        ram_mb: hw.as_ref().map_or(0, |h| h.system_ram_mb),
        build: build.family_name.clone(),
        build_version: build.build_stamp.clone().or_else(|| build.version.clone()),
        console: Some(state.config.get().launch_for(&build.id).console),
        output_size: status.filter(|s| s.width > 0).map(|s| format!("{}x{}", s.width, s.height)),
        hdr: status.filter(|s| s.color_space != 0).map(|s| s.color_space != vi_tweaks_link::COLOR_SDR),
        options,
    }
}
