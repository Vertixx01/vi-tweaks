use super::app::propose_for_build;
use super::{pick_file, AppHandle};
use crate::state::{blocking, job_progress, words, AppState, Lock, PlanView};
use serde::Serialize;
use tauri::Manager;
use vi_core::transaction::{Change, Content};
use vi_runtimes::{inspect_own_file, plan_install, LibraryStatus, OwnFile};

#[tauri::command]
pub async fn libraries(app: AppHandle, build_id: Option<String>) -> Result<Vec<LibraryStatus>, String> {
    blocking(&app, move |s| {
        let b = build_id.map(|id| s.build(&id)).transpose()?;
        Ok(vi_runtimes::status(b.as_ref(), s.vendor()))
    })
    .await
}

#[tauri::command]
pub async fn download_library(app: AppHandle, id: String) -> Result<(), String> {
    let client = {
        let s = app.state::<AppState>();
        if !s.config.get().online {
            return Err("Going online is turned off in Settings.".into());
        }
        s.client.clone()
    };
    let job = format!("library-{id}");
    app.state::<AppState>().cancel_flag(&job).map_err(words)?;
    let result = vi_runtimes::download(&client, &id, job_progress(&app, job.clone())).await.map_err(words);
    app.state::<AppState>().job_done(&job);
    result
}

#[tauri::command]
pub async fn plan_library(app: AppHandle, id: String, build_id: String) -> Result<PlanView, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let (l, changes) = plan_install(&id, &b, s.vendor())?;
        propose_for_build(s, &b, format!("Install {} {}", l.label, l.version), changes)
    })
    .await
}

#[derive(Serialize)]
pub struct OwnLibrary {
    file: OwnFile,
    plan: PlanView,
}

#[tauri::command]
pub async fn plan_own_library(app: AppHandle, build_id: String) -> Result<Option<OwnLibrary>, String> {
    let Some(path) = pick_file(&app, "Choose an upscaling or frame generation DLL", "Libraries", &["dll"]).await else { return Ok(None) };
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let file = inspect_own_file(&path, &b)?;
        let change = Change { path: file.destination.clone(), content: Content::File { source: path, sha256: file.sha256.clone() } };
        let plan = propose_for_build(s, &b, format!("Use your own {}", file.name), vec![change])?;
        Ok(Some(OwnLibrary { file, plan }))
    })
    .await
}
