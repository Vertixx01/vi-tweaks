use super::{pick_folder, AppHandle};
use crate::state::{blocking, changes, ensure_idle, words, AppState, Lock, PlanView};
use anyhow::{bail, Context};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;
use vi_core::process::{open_link, show_in_explorer};
use vi_core::registry::registry;
use vi_core::saves::{Reason, Saves};
use vi_core::transaction::{Record, UndoConflict};
use vi_core::{app_data_root, probe_hardware, AppConfig, DiscoveryReport, HardwareReport, VisualSettings};

#[derive(Serialize)]
pub struct FamilyChoice {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
pub struct Start {
    version: &'static str,
    config: AppConfig,
    report: DiscoveryReport,
    notices: Vec<String>,
    families: Vec<FamilyChoice>,
    neutral_look: VisualSettings,
}

#[tauri::command]
pub fn start(state: State<'_, AppState>) -> Start {
    Start {
        version: env!("CARGO_PKG_VERSION"),
        config: state.config.get().clone(),
        report: state.report.get().clone(),
        notices: std::mem::take(&mut *state.notices.get()),
        families: registry().families.iter().map(|f| FamilyChoice { id: &f.id, name: &f.name }).collect(),
        neutral_look: VisualSettings::default(),
    }
}

/// Saves settings from the window. Folders are kept as they are here: those only change through a folder dialog.
#[tauri::command]
pub async fn save_config(app: AppHandle, config: AppConfig) -> Result<AppConfig, String> {
    blocking(&app, move |s| {
        s.edit_config(|c| {
            let mut next = config;
            next.version = c.version;
            next.search_roots = c.search_roots.clone();
            next.game_dir = c.game_dir.clone();
            next.legacy_profiles = c.legacy_profiles.clone();
            next.presets.retain(|p| !p.name.trim().is_empty());
            *c = next;
        })
    })
    .await
}

#[tauri::command]
pub async fn choose_game_folder(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let Some(dir) = pick_folder(&app, "Choose the folder that holds game_scarlett_master.exe").await else { return Ok(None) };
    blocking(&app, move |s| {
        let found = vi_core::inspect_game_dir(&dir).or_else(|| vi_core::inspect_game_dir(&dir.join("game")));
        let game = found.context("That folder does not hold the game. Pick the one with game_scarlett_master.exe in it.")?;
        s.edit_config(|c| c.game_dir = Some(game.game_dir)).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn add_search_folder(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let Some(dir) = pick_folder(&app, "Choose a folder to search for builds").await else { return Ok(None) };
    blocking(&app, move |s| {
        if dir.parent().is_none() {
            bail!("Pick a folder rather than a whole drive, or scanning would take very long.");
        }
        s.edit_config(|c| {
            if !c.search_roots.contains(&dir) {
                c.search_roots.push(dir);
            }
        })
        .map(Some)
    })
    .await
}

#[tauri::command]
pub async fn remove_search_folder(app: AppHandle, index: usize) -> Result<AppConfig, String> {
    blocking(&app, move |s| {
        s.edit_config(|c| {
            if index < c.search_roots.len() {
                c.search_roots.remove(index);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn hardware(app: AppHandle, refresh: bool) -> Result<HardwareReport, String> {
    blocking(&app, move |s| {
        if refresh {
            *s.hardware.get() = Some(probe_hardware()?);
        }
        s.hardware()
    })
    .await
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    open_link(&url).map_err(words)
}

/// Shows one of a fixed set of places in Explorer.
#[tauri::command]
pub async fn reveal(app: AppHandle, place: String, build_id: Option<String>) -> Result<(), String> {
    let res_dir = {
        use tauri::Manager;
        app.path().resource_dir().ok()
    };
    blocking(&app, move |s| {
        let build = build_id.map(|id| s.build(&id)).transpose()?;
        let of = |f: fn(&vi_core::DetectedBuild) -> Option<PathBuf>| build.as_ref().and_then(f);
        let path = match place.as_str() {
            "app-data" => Some(app_data_root()),
            "custom-shaders" => {
                std::fs::create_dir_all(vi_shaders::custom_dir())?;
                Some(vi_shaders::custom_dir())
            }
            "bundled-shaders" => vi_shaders::bundled_replace_dir(res_dir.as_deref()),
            "game" => s.config.get().game_dir.clone(),
            "build" => of(|b| Some(b.exe_path.clone())),
            "settings" => of(|b| b.paths.settings.clone()),
            "data" => of(|b| b.paths.data.clone()),
            "saves" => of(|b| super::saves::folder(b).ok().filter(|f| f.is_dir())),
            "crashes" => of(|b| Some(b.paths.data.as_ref()?.join(vi_core::discovery::TITLE_ID).join("crashes.log")).filter(|f| f.is_file())),
            "mods" => of(|b| vi_adapters::mods_folder(b).filter(|f| f.is_dir())),
            "cache" => of(|b| b.paths.cache.clone()),
            "logs" => of(|b| b.paths.logs.clone()),
            "shader-replace" => of(|b| b.paths.shader_replace.clone()),
            _ => None,
        };
        show_in_explorer(&path.context("That folder does not exist for this build.")?)
    })
    .await
}

#[tauri::command]
pub async fn apply_plan(app: AppHandle, token: String) -> Result<Option<Record>, String> {
    blocking(&app, move |s| {
        let plan = s.take_plan(&token)?;
        plan.idle.iter().try_for_each(|exe| ensure_idle(exe))?;
        let whole = plan.saves.as_ref().map(|r| r.dir.as_path());
        if let Some(r) = &plan.saves {
            let now = Saves::read(&r.dir)?;
            if now.set.digest != r.digest {
                bail!("The saves changed while you were looking at them. Nothing was replaced; try again.");
            }
            super::saves::backups(&r.build_id).add(&now, &r.build_name, Reason::BeforeReplace).context("The current saves could not be backed up, so nothing was replaced")?;
        }
        let record = changes().apply_to(&plan.scope, &plan.label, &plan.allowed, plan.changes, whole)?;
        let _ = s.build(&plan.scope);
        Ok(record)
    })
    .await
}

#[tauri::command]
pub fn drop_plan(state: State<'_, AppState>, token: String) {
    let _ = state.take_plan(&token);
}

#[derive(Serialize)]
pub struct HistoryEntry {
    #[serde(flatten)]
    record: Record,
    conflicts: Vec<UndoConflict>,
}

#[tauri::command]
pub async fn history(app: AppHandle) -> Result<Vec<HistoryEntry>, String> {
    blocking(&app, |_| {
        let store = changes();
        Ok(store.list().into_iter().take(200).map(|record| HistoryEntry { conflicts: store.conflicts(&record), record }).collect())
    })
    .await
}

#[tauri::command]
pub async fn undo_change(app: AppHandle, id: String, overwrite: bool) -> Result<Record, String> {
    blocking(&app, move |s| {
        let record = changes().get(&id)?;
        if let Ok(build) = s.build(&record.scope) {
            super::saves::sharing(s, &build).iter().try_for_each(|b| ensure_idle(&b.exe_path))?;
        }
        let record = changes().undo(&id, overwrite)?;
        let _ = s.build(&record.scope);
        Ok(record)
    })
    .await
}

#[derive(Serialize)]
pub struct Check {
    name: String,
    /// "ok", "attention", "problem" or "info"
    state: &'static str,
    detail: String,
}

#[tauri::command]
pub async fn diagnostics(app: AppHandle) -> Result<Vec<Check>, String> {
    let hook = super::builds::hook_path(&app);
    blocking(&app, move |s| {
        let mut out = Vec::new();
        let mut add = |name: &str, state: &'static str, detail: String| out.push(Check { name: name.into(), state, detail });
        match probe_hardware() {
            Ok(h) => {
                match h.gpus.get(h.primary_gpu_index) {
                    Some(g) => add("Graphics card", if g.supports_dx12_2 { "ok" } else { "attention" },
                        format!("{}, driver {}, {} GB{}", g.name, g.driver_version, g.dedicated_vram_mb.div_ceil(1024),
                            if g.supports_dx12_2 { "" } else { ". No DirectX 12 Ultimate, which these builds expect" })),
                    None => add("Graphics card", "problem", "None found.".into()),
                }
                let d: Vec<String> = h.displays.iter().map(|d| format!("{}x{} {} Hz{}", d.width, d.height, d.refresh_hz, if d.hdr_active { " HDR" } else { "" })).collect();
                add("Displays", if d.is_empty() { "problem" } else { "ok" }, if d.is_empty() { "None found.".into() } else { d.join(", ") });
            }
            Err(e) => add("Hardware", "problem", format!("{e:#}")),
        }
        let probe = app_data_root().join(".write-test");
        match vi_core::transaction::write_atomic(&probe, b"ok").and_then(|()| Ok(std::fs::remove_file(&probe)?)) {
            Ok(()) => add("App folder", "ok", app_data_root().display().to_string()),
            Err(e) => add("App folder", "problem", format!("Cannot be written to: {e:#}")),
        }
        match s.db(|db| db.list()) {
            Ok(l) => add("Saved recordings", "ok", format!("{} stored", l.len())),
            Err(e) => add("Saved recordings", "problem", format!("{e:#}")),
        }
        match s.config.get().game_dir.as_deref() {
            Some(d) => match vi_core::inspect_game_dir(d) {
                Some(g) if g.issues.is_empty() => add("Game folder", "ok", d.display().to_string()),
                Some(g) => add("Game folder", "attention", g.issues.iter().map(|i| i.message.clone()).collect::<Vec<_>>().join(" ")),
                None => add("Game folder", "problem", format!("{} no longer holds the game.", d.display())),
            },
            None => add("Game folder", "attention", "Not chosen yet.".into()),
        }
        add("Builds", if s.report.get().builds.is_empty() { "attention" } else { "ok" }, format!("{} found", s.report.get().builds.len()));
        match hook {
            Some(p) => add("VI Tweaks hook", "ok", p.display().to_string()),
            None => add("VI Tweaks hook", "info", "Not beside the app. Builds that accept it will start without it.".into()),
        }
        match vi_shaders::find_dxc() {
            Some(p) => add("Shader compiler", "ok", p.display().to_string()),
            None => add("Shader compiler", "info", "Windows SDK not installed. Only needed for writing your own shaders.".into()),
        }
        add("PresentMon", "info", if vi_perf::presentmon::installed() { "Installed and verified.".into() } else { "Not installed. Offered on the Performance page when it is needed.".to_string() });
        let open = changes().list().into_iter().filter(|r| r.state == vi_core::transaction::RecordState::Applying).count();
        if open > 0 {
            add("Interrupted changes", "problem", format!("{open} could not be rolled back. The originals are in {}", app_data_root().join("changes").display()));
        }
        Ok(out)
    })
    .await
}

pub fn propose_for_build(s: &AppState, b: &vi_core::DetectedBuild, label: String, changes: Vec<vi_core::transaction::Change>) -> anyhow::Result<PlanView> {
    ensure_idle(&b.exe_path)?;
    s.propose(crate::state::Plan { scope: b.id.clone(), label, allowed: b.writable_roots(), changes, idle: vec![b.exe_path.clone()], saves: None })
}
