use super::{pick_file, pick_save, AppHandle};
use crate::live::{link_config, push_looks};
use crate::state::{blocking, words, AppState, Lock};
use anyhow::{bail, Context};
use serde::{Deserialize, Serialize};
use tauri::State;
use vi_core::transaction::write_atomic;
use vi_core::{AppConfig, VisualPreset, VisualSettings};

/// Sends a look to the running build without saving it, so dragging a slider is instant.
#[tauri::command]
pub fn try_look(state: State<'_, AppState>, build_id: Option<String>, look: VisualSettings, compare: f32) {
    *state.compare.get() = compare;
    for r in state.running.get().values().filter(|r| build_id.as_ref().is_none_or(|id| &r.build_id == id)) {
        if let Some(link) = &r.link {
            link.write_config(&link_config(&look, compare));
        }
    }
}

/// Saves a look for one build, or the default one. Passing no look removes a build's own.
#[tauri::command]
pub async fn save_look(app: AppHandle, build_id: Option<String>, look: Option<VisualSettings>) -> Result<AppConfig, String> {
    blocking(&app, move |s| {
        let config = s.edit_config(|c| match (build_id, look) {
            (Some(id), Some(l)) => drop(c.looks.insert(id, l.clamped())),
            (Some(id), None) => drop(c.looks.remove(&id)),
            (None, l) => c.default_look = l.unwrap_or_default().clamped(),
        })?;
        push_looks(s);
        Ok(config)
    })
    .await
}

#[derive(Serialize, Deserialize)]
struct PresetFile {
    kind: String,
    version: u32,
    name: String,
    description: String,
    settings: VisualSettings,
}

#[tauri::command]
pub async fn export_preset(app: AppHandle, preset: VisualPreset) -> Result<bool, String> {
    let Some(to) = pick_save(&app, "Save this preset", &format!("{}.json", preset.name), "Preset", "json").await else { return Ok(false) };
    let file = PresetFile { kind: "vi-tweaks-look".into(), version: 1, name: preset.name, description: preset.description, settings: preset.settings.clamped() };
    blocking(&app, move |_| write_atomic(&to, &serde_json::to_vec_pretty(&file)?).map(|()| true)).await
}

#[tauri::command]
pub async fn import_preset(app: AppHandle) -> Result<Option<AppConfig>, String> {
    let Some(from) = pick_file(&app, "Choose a preset", "Preset", &["json"]).await else { return Ok(None) };
    blocking(&app, move |s| {
        if std::fs::metadata(&from)?.len() > 64 * 1024 {
            bail!("That file is too large to be a preset.");
        }
        let p: PresetFile = serde_json::from_slice(&std::fs::read(&from)?).context("That file is not a VI Tweaks preset.")?;
        if p.kind != "vi-tweaks-look" || p.name.trim().is_empty() {
            bail!("That file is not a VI Tweaks preset.");
        }
        s.edit_config(|c| {
            c.presets.push(VisualPreset {
                id: format!("import-{}", chrono::Utc::now().timestamp_millis()),
                name: p.name.trim().chars().take(60).collect(),
                description: p.description.chars().take(300).collect(),
                built_in: false,
                settings: p.settings.clamped(),
            })
        })
        .map(Some)
    })
    .await
}

/// A picture of the user's own to preview a look on. It stays on this PC.
#[tauri::command]
pub async fn pick_image(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let Some(from) = pick_file(&app, "Choose a screenshot", "Pictures", &["png", "jpg", "jpeg", "webp", "bmp"]).await else {
        return Ok(tauri::ipc::Response::new(Vec::new()));
    };
    let read = || -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(std::fs::metadata(&from)?.len() <= 60 << 20, "That picture is larger than 60 MB.");
        Ok(std::fs::read(&from)?)
    };
    read().map(tauri::ipc::Response::new).map_err(words)
}
