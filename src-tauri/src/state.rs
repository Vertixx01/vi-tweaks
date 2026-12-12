//! What the app knows while it runs. Commands reach it through `blocking`, which keeps slow work off the window's thread.
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};
use vi_core::config::{config_path, load_config, save_config};
use vi_core::process::pids_running;
use vi_core::transaction::{write_atomic, Change, ChangePreview, Store};
use vi_core::{app_data_root, probe_hardware, AppConfig, DetectedBuild, DiscoveryReport, HardwareReport};
use vi_perf::Database;

use crate::live::{Recorder, Running};

/// Locks that survive a panic elsewhere, so one failure cannot freeze every later command.
pub trait Lock<T> {
    fn get(&self) -> MutexGuard<'_, T>;
}
impl<T> Lock<T> for Mutex<T> {
    fn get(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// File changes waiting for the user to say yes. The window only ever holds the token, never the paths.
pub struct Plan {
    pub scope: String,
    pub label: String,
    pub allowed: Vec<PathBuf>,
    pub changes: Vec<Change>,
    /// Must not be running when the change is made.
    pub idle: Vec<PathBuf>,
    pub saves: Option<ReplaceSaves>,
}

/// A change that replaces a build's saves. They are backed up first, and must still be the ones the user saw.
pub struct ReplaceSaves {
    pub dir: PathBuf,
    pub digest: String,
    pub build_id: String,
    pub build_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanView {
    pub token: String,
    pub label: String,
    pub files: Vec<ChangePreview>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    /// Something the user should know about how the app started.
    pub notices: Mutex<Vec<String>>,
    pub report: Mutex<DiscoveryReport>,
    pub hardware: Mutex<Option<HardwareReport>>,
    plans: Mutex<HashMap<String, Plan>>,
    next_token: AtomicU64,
    pub running: Mutex<BTreeMap<u32, Running>>,
    pub recorder: Mutex<Option<Recorder>>,
    db: Mutex<Option<Database>>,
    pub client: vi_data::Client,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Left share of the picture shown without the look, while the user compares.
    pub compare: Mutex<f32>,
    /// Server-side install folder picked by the user for automated build setup.
    pub install_dest: Mutex<Option<PathBuf>>,
}

impl AppState {
    pub fn start() -> Result<Self> {
        let loaded = load_config(&config_path());
        let mut notices: Vec<String> = loaded.notice.into_iter().collect();
        for (record, result) in changes().recover() {
            notices.push(match result {
                Ok(()) => format!("\"{}\" was interrupted last time and has been rolled back.", record.label),
                Err(e) => format!("\"{}\" was interrupted last time and could not be rolled back: {e:#}", record.label),
            });
        }
        let db = match Database::open(&app_data_root().join("vi_tweaks.db")) {
            Ok(db) => Some(db),
            Err(e) => {
                notices.push(format!("Saved recordings cannot be opened, so new ones will not be kept: {e:#}"));
                None
            }
        };
        let report = std::fs::read(report_path())
            .ok()
            .and_then(|b| serde_json::from_slice::<DiscoveryReport>(&b).ok())
            .map(|mut r| {
                r.builds.retain(|b| b.exe_path.is_file());
                for b in &mut r.builds {
                    b.refresh_paths();
                }
                r.games.retain(|g| g.game_exe.is_file());
                r
            })
            .unwrap_or_default();
        Ok(Self {
            config: Mutex::new(loaded.config),
            notices: Mutex::new(notices),
            report: Mutex::new(report),
            hardware: Mutex::new(None),
            plans: Mutex::new(HashMap::new()),
            next_token: AtomicU64::new(1),
            running: Mutex::new(BTreeMap::new()),
            recorder: Mutex::new(None),
            db: Mutex::new(db),
            client: vi_data::Client::new()?,
            cancels: Mutex::new(HashMap::new()),
            compare: Mutex::new(0.0),
            install_dest: Mutex::new(None),
        })
    }

    pub fn build(&self, id: &str) -> Result<DetectedBuild> {
        let (build, changed) = {
            let mut report = self.report.get();
            let b = report.builds.iter_mut().find(|b| b.id == id).context("That build is no longer in the list. Scan again.")?;
            let changed = b.refresh_paths();
            (b.clone(), changed)
        };
        if changed {
            let report = self.report.get().clone();
            self.keep_report(report)?;
        }
        Ok(build)
    }

    pub fn hardware(&self) -> Result<HardwareReport> {
        if let Some(h) = self.hardware.get().clone() {
            return Ok(h);
        }
        let h = probe_hardware()?;
        *self.hardware.get() = Some(h.clone());
        Ok(h)
    }

    pub fn vendor(&self) -> Option<&'static str> {
        let h = self.hardware().ok()?;
        use vi_core::GpuVendor::*;
        match h.gpus.get(h.primary_gpu_index)?.vendor {
            Nvidia => Some("nvidia"),
            Amd => Some("amd"),
            Intel => Some("intel"),
            _ => None,
        }
    }

    /// Changes the settings and saves them. Nothing changes in memory when saving fails.
    pub fn edit_config(&self, edit: impl FnOnce(&mut AppConfig)) -> Result<AppConfig> {
        let mut guard = self.config.get();
        let mut next = guard.clone();
        edit(&mut next);
        save_config(&config_path(), &next).context("Your settings could not be saved")?;
        *guard = next.clone();
        Ok(next)
    }

    pub fn keep_report(&self, report: DiscoveryReport) -> Result<DiscoveryReport> {
        write_atomic(&report_path(), &serde_json::to_vec(&report)?)?;
        *self.report.get() = report.clone();
        Ok(report)
    }

    pub fn propose(&self, plan: Plan) -> Result<PlanView> {
        let files = Store::preview(&plan.changes)?;
        let token = self.next_token.fetch_add(1, Ordering::Relaxed).to_string();
        let view = PlanView { token: token.clone(), label: plan.label.clone(), files };
        let mut plans = self.plans.get();
        if plans.len() > 20 {
            plans.clear();
        }
        plans.insert(token, plan);
        Ok(view)
    }

    pub fn take_plan(&self, token: &str) -> Result<Plan> {
        self.plans.get().remove(token).context("That change is no longer waiting. Prepare it again.")
    }

    pub fn db<T>(&self, f: impl FnOnce(&Database) -> Result<T>) -> Result<T> {
        f(self.db.get().as_ref().context("Saved recordings cannot be opened. See Settings, Diagnostics.")?)
    }

    /// A flag the user can raise to stop a long job.
    pub fn cancel_flag(&self, job: &str) -> Result<Arc<AtomicBool>> {
        let mut all = self.cancels.get();
        if all.contains_key(job) {
            bail!("That is already running.");
        }
        let flag = Arc::new(AtomicBool::new(false));
        all.insert(job.into(), flag.clone());
        Ok(flag)
    }
    pub fn cancel(&self, job: &str) {
        if let Some(f) = self.cancels.get().get(job) {
            f.store(true, Ordering::Relaxed);
        }
    }
    pub fn job_done(&self, job: &str) {
        self.cancels.get().remove(job);
    }
}

fn report_path() -> PathBuf {
    app_data_root().join("cache").join("discovery.json")
}

pub fn changes() -> Store {
    Store::new(app_data_root().join("changes"))
}

pub fn ensure_idle(exe: &Path) -> Result<()> {
    if !pids_running(exe).is_empty() {
        bail!("{} is running. Close it first.", exe.file_name().unwrap_or_default().to_string_lossy());
    }
    Ok(())
}

/// Runs slow work on another thread and turns any error into words for the window.
pub async fn blocking<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&AppState) -> Result<T> + Send + 'static) -> Result<T, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|_| "Something went wrong inside VI Tweaks. Try again.".to_string())?
        .map_err(words)
}

pub fn words(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

#[derive(Clone, Serialize)]
pub struct JobEvent<'a> {
    pub job: &'a str,
    pub done: u64,
    pub total: Option<u64>,
    pub detail: Option<String>,
}

/// Tells the window how far a long job is, at most about 15 times a second.
pub fn job_progress(app: &AppHandle, job: String) -> impl FnMut(u64, Option<u64>) {
    let app = app.clone();
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    move |done, total| {
        if last.elapsed().as_millis() >= 66 || Some(done) == total {
            last = std::time::Instant::now();
            let _ = app.emit("job", JobEvent { job: &job, done, total, detail: None });
        }
    }
}
