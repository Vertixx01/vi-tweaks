use super::{pick_save, AppHandle};
use crate::live::{conditions, finish_recording, Recorder};
use crate::state::{blocking, words, AppState, Lock};
use anyhow::{bail, Context};
use serde::Serialize;
use std::time::Instant;
use tauri::Manager;
use vi_perf::{presentmon, Difference, PresentMon, Recording, RecordingInfo};

#[derive(Serialize)]
pub struct RecordStart {
    /// Set when the recording could not start because something is needed first: "presentmon" or "admin".
    needs: Option<&'static str>,
}

/// Uses the build's own frame times when it reports them, otherwise PresentMon.
#[tauri::command]
pub async fn record_start(app: AppHandle, pid: u32, as_admin: bool) -> Result<RecordStart, String> {
    // Starting takes a moment. Two at once would end each other's capture.
    static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    blocking(&app, move |s| {
        let _one = STARTING.get();
        if s.recorder.get().is_some() {
            bail!("A recording is already running.");
        }
        let (build_id, status, has_frames) = {
            let running = s.running.get();
            let r = running.get(&pid).context("That build is no longer running.")?;
            let status = r.link.as_ref().and_then(|l| l.read_status());
            (r.build_id.clone(), status, r.link.as_ref().is_some_and(|l| l.frame_count() > 0))
        };
        let build = s.build(&build_id)?;
        let (source, pm) = if has_frames {
            let hook = status.is_some_and(|x| x.producer == vi_tweaks_link::PRODUCER_HOOK);
            (if hook { "hook" } else { "build" }, None)
        } else if !presentmon::installed() {
            return Ok(RecordStart { needs: Some("presentmon") });
        } else {
            match PresentMon::start(pid, as_admin) {
                Ok(p) => ("presentmon", Some(p)),
                Err(e) if e.to_string() == "needs-admin" => return Ok(RecordStart { needs: Some("admin") }),
                Err(e) => return Err(e),
            }
        };
        let now = chrono::Local::now();
        let info = RecordingInfo {
            id: 0,
            name: format!("{} {}", build.family_name, now.format("%d %b %H:%M")),
            build_id,
            build_name: build.name.clone(),
            started_at: now.to_rfc3339(),
            source: source.into(),
            conditions: conditions(s, &build, status),
            summary: Default::default(),
            missed: 0,
        };
        *s.recorder.get() = Some(Recorder { pid, info, since: Instant::now(), frames: Vec::new(), sensors: Vec::new(), presentmon: pm });
        Ok(RecordStart { needs: None })
    })
    .await
}

#[tauri::command]
pub async fn record_stop(app: AppHandle) -> Result<Option<i64>, String> {
    blocking(&app, finish_recording).await
}

#[tauri::command]
pub async fn install_presentmon(app: AppHandle) -> Result<(), String> {
    let client = {
        let s = app.state::<AppState>();
        if !s.config.get().online {
            return Err("Going online is turned off in Settings.".into());
        }
        s.client.clone()
    };
    presentmon::download(&client).await.map_err(words)
}

#[tauri::command]
pub async fn recordings(app: AppHandle) -> Result<Vec<RecordingInfo>, String> {
    blocking(&app, |s| s.db(|db| db.list())).await
}

#[tauri::command]
pub async fn recording(app: AppHandle, id: i64) -> Result<Recording, String> {
    blocking(&app, move |s| s.db(|db| db.get(id))).await
}

#[tauri::command]
pub async fn rename_recording(app: AppHandle, id: i64, name: String) -> Result<(), String> {
    blocking(&app, move |s| s.db(|db| db.rename(id, &name))).await
}

#[tauri::command]
pub async fn delete_recording(app: AppHandle, id: i64) -> Result<(), String> {
    blocking(&app, move |s| s.db(|db| db.delete(id))).await
}

#[tauri::command]
pub async fn export_recording(app: AppHandle, id: i64, name: String) -> Result<bool, String> {
    let Some(to) = pick_save(&app, "Save frame times", &format!("{name}.csv"), "CSV file", "csv").await else { return Ok(false) };
    blocking(&app, move |s| s.db(|db| db.export_csv(id, &to)).map(|()| true)).await
}

#[tauri::command]
pub async fn compare_recordings(app: AppHandle, a: i64, b: i64) -> Result<Vec<Difference>, String> {
    blocking(&app, move |s| {
        s.db(|db| {
            let all = db.list()?;
            let find = |id| all.iter().find(|r| r.id == id).context("that recording no longer exists");
            Ok(find(a)?.conditions.differences(&find(b)?.conditions))
        })
    })
    .await
}
