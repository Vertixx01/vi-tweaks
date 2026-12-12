use super::{pick_file, pick_save, AppHandle};
use crate::state::{blocking, ensure_idle, AppState, Lock, Plan, PlanView, ReplaceSaves};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use vi_core::discovery::TITLE_ID;
use vi_core::saves::{self, Backups, Reason, SaveBackup, SaveSet, Saves};
use vi_core::{app_data_root, DetectedBuild};

pub fn folder(b: &DetectedBuild) -> Result<PathBuf> {
    let data = b.paths.data.as_ref().context("No data folder was found for this build. Start it once first.")?;
    Ok(data.join(TITLE_ID).join("saves"))
}

pub fn backups(build_id: &str) -> Backups {
    Backups::new(app_data_root().join("saves").join(build_id))
}

/// Every known build that keeps its saves in the same place.
pub fn sharing(s: &AppState, b: &DetectedBuild) -> Vec<DetectedBuild> {
    let data = b.paths.data.as_ref();
    s.report.get().builds.iter().filter(|x| x.id == b.id || (data.is_some() && x.paths.data.as_ref() == data)).cloned().collect()
}

#[derive(Serialize)]
pub struct BuildSaves {
    build_id: String,
    set: Option<SaveSet>,
    /// Why there is no set to show.
    problem: Option<String>,
    shared_with: Vec<String>,
    /// Saves a launcher set aside when it put others in their place.
    aside: Option<SaveSet>,
    backups: Vec<SaveBackup>,
}

#[tauri::command]
pub async fn saves(app: AppHandle) -> Result<Vec<BuildSaves>, String> {
    blocking(&app, |s| {
        let builds = s.report.get().builds.clone();
        Ok(builds
            .iter()
            .map(|b| {
                let read = folder(b).and_then(|f| Saves::read(&f));
                let aside = folder(b).ok().and_then(|f| Saves::read(&f.with_extension("old")).ok()).filter(|a| !a.is_empty());
                let (set, problem) = match read {
                    Ok(r) => (Some(r.set), None),
                    Err(e) => (None, Some(format!("{e:#}"))),
                };
                BuildSaves {
                    build_id: b.id.clone(),
                    set,
                    problem,
                    shared_with: sharing(s, b).into_iter().filter(|x| x.id != b.id).map(|x| x.name).collect(),
                    aside: aside.map(|a| a.set),
                    backups: backups(&b.id).list(),
                }
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn back_up_saves(app: AppHandle, build_id: String) -> Result<(), String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let now = Saves::read(&folder(&b)?)?;
        backups(&b.id).add(&now, &b.name, Reason::Asked)?.context("This build has no saves yet.")?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn delete_save_backup(app: AppHandle, build_id: String, backup: String) -> Result<(), String> {
    blocking(&app, move |s| backups(&s.build(&build_id)?.id).remove(&backup)).await
}

static PICKED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[derive(Serialize)]
pub struct PickedSaves {
    name: String,
    set: SaveSet,
}

/// Picks a zip of saves and says what is in it. Nothing is written.
#[tauri::command]
pub async fn pick_saves(app: AppHandle) -> Result<Option<PickedSaves>, String> {
    let Some(from) = pick_file(&app, "Choose a zip of saves", "Zip file", &["zip"]).await else { return Ok(None) };
    blocking(&app, move |_| {
        let set = Saves::open(&from)?.set;
        let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        *PICKED.get() = Some(from);
        Ok(Some(PickedSaves { name, set }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum From {
    Build { id: String },
    Aside { id: String },
    Backup { id: String, backup: String },
    Picked,
}

fn load(s: &AppState, from: &From) -> Result<(Saves, String)> {
    Ok(match from {
        From::Build { id } => {
            let b = s.build(id)?;
            sharing(s, &b).iter().try_for_each(|x| ensure_idle(&x.exe_path))?;
            (Saves::read(&folder(&b)?)?, format!("from {}", b.name))
        }
        From::Aside { id } => {
            let b = s.build(id)?;
            (Saves::read(&folder(&b)?.with_extension("old"))?, format!("set aside in {}", b.name))
        }
        From::Backup { id, backup } => (backups(&s.build(id)?.id).open(backup)?, "from a backup".into()),
        From::Picked => {
            let file = PICKED.get().clone().context("Choose the file again.")?;
            (Saves::open(&file)?, format!("from {}", file.file_name().unwrap_or_default().to_string_lossy()))
        }
    })
}

#[derive(Serialize)]
pub struct SavesPlan {
    plan: PlanView,
    warnings: Vec<String>,
}

/// Prepares putting a set of saves into a build in place of what it has.
#[tauri::command]
pub async fn plan_saves(app: AppHandle, build_id: String, from: From) -> Result<SavesPlan, String> {
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let dir = folder(&b)?;
        let sharing = sharing(s, &b);
        if let From::Build { id } = &from {
            if sharing.iter().any(|x| &x.id == id) {
                bail!("Both builds already use the same saves.");
            }
        }
        sharing.iter().try_for_each(|x| ensure_idle(&x.exe_path))?;
        let (source, what) = load(s, &from)?;
        let now = Saves::read(&dir)?;
        let mut warnings = Vec::new();
        if !now.is_empty() && now.set.players != source.set.players {
            warnings.push("These saves belong to a different player folder than the ones this build uses, so the game may not show them.".into());
        }
        if !source.set.damaged.is_empty() {
            warnings.push(format!("{} could not be read in full and is left out.", source.set.damaged.join(", ")));
        }
        let plan = s.propose(Plan {
            scope: b.id.clone(),
            label: format!("Use the saves {what}"),
            allowed: vec![dir.clone()],
            changes: source.changes(&dir)?,
            idle: sharing.iter().map(|x| x.exe_path.clone()).collect(),
            saves: Some(ReplaceSaves { dir, digest: now.set.digest, build_id: b.id, build_name: b.name }),
        })?;
        Ok(SavesPlan { plan, warnings })
    })
    .await
}

/// Writes a build's saves, or one of its backups, to a zip.
#[tauri::command]
pub async fn export_saves(app: AppHandle, build_id: String, backup: Option<String>) -> Result<bool, String> {
    let Some(to) = pick_save(&app, "Save a copy of these saves", "saves.zip", "Zip file", "zip").await else { return Ok(false) };
    blocking(&app, move |s| {
        let b = s.build(&build_id)?;
        let set = match &backup {
            Some(id) => backups(&b.id).open(id)?,
            None => Saves::read(&folder(&b)?)?,
        };
        saves::export(&set, &b.name, &to).map(|()| true)
    })
    .await
}

/// Run before a start when the user asked for it. A failure is told, but does not stop the start.
pub fn before_start(s: &AppState, b: &DetectedBuild) -> Option<String> {
    if !s.config.get().back_up_saves {
        return None;
    }
    let dir = folder(b).ok()?;
    let kept = Saves::read(&dir).and_then(|now| backups(&b.id).add(&now, &b.name, Reason::BeforeStart));
    kept.err().map(|e| format!("Your saves were not backed up: {e:#}"))
}
