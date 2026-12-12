use super::{pick_file, pick_save, AppHandle};
use crate::state::{blocking, ensure_idle, job_progress, AppState, Lock};
use anyhow::{Context, Result};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use vi_core::DetectedBuild;
use vi_shaders::{CacheBackup, CacheInfo, DriverCache, Provenance};

fn cache_of(s: &AppState, id: &str) -> Result<(DetectedBuild, PathBuf)> {
    let b = s.build(id)?;
    let dir = b.paths.cache.clone().context("No shader cache was found for this build. Start it once first.")?;
    Ok((b, dir))
}

/// Every known build sharing this cache has to be closed, not just the selected one.
fn all_idle(s: &AppState, dir: &PathBuf) -> Result<()> {
    let users: Vec<_> = s.report.get().builds.iter().filter(|b| b.paths.cache.as_ref() == Some(dir)).map(|b| b.exe_path.clone()).collect();
    users.iter().try_for_each(|e| ensure_idle(e))
}

#[derive(Serialize)]
pub struct CacheView {
    info: CacheInfo,
    backups: Vec<CacheBackup>,
    shared_with: Vec<String>,
}

#[tauri::command]
pub async fn cache_info(app: AppHandle, build_id: String) -> Result<CacheView, String> {
    blocking(&app, move |s| {
        let (b, dir) = cache_of(s, &build_id)?;
        let shared_with = s.report.get().builds.iter().filter(|x| x.id != b.id && x.paths.cache.as_ref() == Some(&dir)).map(|x| x.name.clone()).collect();
        Ok(CacheView { info: vi_shaders::inspect(&dir), backups: vi_shaders::backups(&dir), shared_with })
    })
    .await
}

#[tauri::command]
pub async fn cache_clear(app: AppHandle, build_id: String, parts: Vec<String>) -> Result<CacheBackup, String> {
    blocking(&app, move |s| {
        let (_, dir) = cache_of(s, &build_id)?;
        all_idle(s, &dir)?;
        vi_shaders::clear(&dir, &parts)
    })
    .await
}

#[tauri::command]
pub async fn cache_restore(app: AppHandle, build_id: String, backup: String) -> Result<(), String> {
    blocking(&app, move |s| {
        let (_, dir) = cache_of(s, &build_id)?;
        all_idle(s, &dir)?;
        vi_shaders::restore(&dir, &backup)
    })
    .await
}

#[tauri::command]
pub async fn cache_delete_backup(app: AppHandle, build_id: String, backup: String) -> Result<(), String> {
    blocking(&app, move |s| vi_shaders::delete_backup(&cache_of(s, &build_id)?.1, &backup)).await
}

fn provenance(s: &AppState, b: &DetectedBuild) -> Result<Provenance> {
    let h = s.hardware()?;
    let g = h.gpus.get(h.primary_gpu_index).context("No graphics card was found.")?;
    Ok(Provenance {
        build_family: b.family.clone(),
        build_version: b.build_stamp.clone().or_else(|| b.version.clone()),
        gpu: g.name.clone(),
        driver: g.driver_version.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[tauri::command]
pub async fn cache_export(app: AppHandle, build_id: String) -> Result<bool, String> {
    let Some(to) = pick_save(&app, "Save the shader cache", "shader-cache.zip", "Zip file", "zip").await else { return Ok(false) };
    let mut progress = job_progress(&app, "cache".into());
    blocking(&app, move |s| {
        let (b, dir) = cache_of(s, &build_id)?;
        all_idle(s, &dir)?;
        let label = provenance(s, &b)?;
        let flag = s.cancel_flag("cache")?;
        let r = vi_shaders::export(&dir, &to, &label, |n| {
            progress(n, None);
            !flag.load(Ordering::Relaxed)
        });
        s.job_done("cache");
        r.map(|_| true)
    })
    .await
}

#[derive(Serialize)]
pub struct ImportOffer {
    label: Provenance,
    /// Reasons this cache may be useless here.
    warnings: Vec<String>,
}

/// Picks an exported cache and says whether it suits this PC. Nothing is unpacked yet.
#[tauri::command]
pub async fn cache_import_pick(app: AppHandle, build_id: String) -> Result<Option<ImportOffer>, String> {
    let Some(from) = pick_file(&app, "Choose a saved shader cache", "Zip file", &["zip"]).await else { return Ok(None) };
    blocking(&app, move |s| {
        let (b, _) = cache_of(s, &build_id)?;
        let label = vi_shaders::peek(&from)?;
        let here = provenance(s, &b)?;
        let mut warnings = Vec::new();
        let mut check = |what: &str, a: &str, b: &str, effect: &str| {
            if a != b {
                warnings.push(format!("Made {what} {a}, and you have {b}. {effect}"));
            }
        };
        check("with", &label.build_family, &here.build_family, "The build will most likely ignore it.");
        check("on", &label.gpu, &here.gpu, "Compiled pipelines will not work; translated shaders may.");
        check("with driver", &label.driver, &here.driver, "Compiled pipelines will most likely be rebuilt.");
        *PICKED.get() = Some(from);
        Ok(Some(ImportOffer { label, warnings }))
    })
    .await
}
static PICKED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[tauri::command]
pub async fn cache_import(app: AppHandle, build_id: String) -> Result<u64, String> {
    let mut progress = job_progress(&app, "cache".into());
    blocking(&app, move |s| {
        let from = PICKED.get().take().context("Choose the file again.")?;
        let (_, dir) = cache_of(s, &build_id)?;
        all_idle(s, &dir)?;
        let flag = s.cancel_flag("cache")?;
        let r = vi_shaders::import(&dir, &from, |n| {
            progress(n, None);
            !flag.load(Ordering::Relaxed)
        });
        s.job_done("cache");
        r
    })
    .await
}

#[tauri::command]
pub async fn driver_caches(app: AppHandle) -> Result<Vec<DriverCache>, String> {
    blocking(&app, |_| Ok(vi_shaders::driver_caches())).await
}
