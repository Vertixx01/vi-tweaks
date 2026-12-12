use super::AppHandle;
use crate::state::{blocking, words, AppState, Lock};
use tauri::{Manager, State};
use vi_core::app_data_root;
use vi_data::github::{latest_release, Release};
use vi_data::portwatch::PortWatch;
use vi_data::store::Store;
use vi_data::Community;

fn portwatch(client: vi_data::Client) -> PortWatch {
    PortWatch::new(client, Store::new(app_data_root().join("cache").join("portwatch")))
}

/// Saved data straight away, or fresh data when `refresh` is set and the user allows going online.
#[tauri::command]
pub async fn community(app: AppHandle, refresh: bool) -> Result<Community, String> {
    let (online, client) = {
        let s = app.state::<AppState>();
        let online = s.config.get().online;
        (online, s.client.clone())
    };
    if refresh && online {
        return Ok(portwatch(client).refresh().await);
    }
    blocking(&app, move |_| {
        let mut c = portwatch(client).cached();
        if refresh {
            c.problems.push("Going online is turned off in Settings, so this is the saved copy.".into());
        }
        Ok(c)
    })
    .await
}

#[tauri::command]
pub async fn latest(state: State<'_, AppState>, repo: String) -> Result<Release, String> {
    if !state.config.get().online {
        return Err("Going online is turned off in Settings.".into());
    }
    latest_release(&state.client.clone(), &repo).await.map_err(words)
}
