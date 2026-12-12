//! Tells the user when a build has a newer release. It only reads the version and links to the page: nothing is downloaded.
use super::AppHandle;
use crate::state::{blocking, AppState, Lock};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::Manager;
use vi_core::app_data_root;
use vi_core::registry::registry;
use vi_data::github::{newer, Release};
use vi_data::github_setup::latest_release_optional;

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    /// Unix seconds of the last time every project was asked.
    checked_at: i64,
    releases: BTreeMap<String, Release>,
}

#[derive(Serialize)]
pub struct Update {
    build_id: String,
    project: String,
    /// The build was made from this project rather than being a release of it.
    based_on: bool,
    tag: String,
    published_at: Option<String>,
    url: String,
    /// None when the two versions cannot be compared.
    newer: Option<bool>,
}

#[derive(Serialize)]
pub struct Updates {
    checked_at: Option<i64>,
    builds: Vec<Update>,
    problem: Option<String>,
}

const DAY: i64 = 24 * 3600;

/// What was found last, or a fresh look when `refresh` is set or the last one is a day old. Goes online only when the user allows it.
#[tauri::command]
pub async fn updates(app: AppHandle, refresh: bool) -> Result<Updates, String> {
    let file = app_data_root().join("cache").join("releases.json");
    let mut saved: Saved = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let (online, client) = {
        let s = app.state::<AppState>();
        let online = s.config.get().online;
        (online, s.client.clone())
    };
    let builds = blocking(&app, |s| Ok(s.report.get().builds.clone())).await?;
    // (build, project to ask, repo, is_based_on, fallback_project, fallback_repo)
    let wanted: Vec<_> = builds
        .iter()
        .filter_map(|b| {
            let family = registry().family(&b.family)?;
            let based_on = family.based_on.as_deref().and_then(|id| registry().family(id));
            if let Some(repo) = &family.repo {
                Some((
                    b,
                    family.name.clone(),
                    repo.clone(),
                    false,
                    based_on.map(|f| f.name.clone()),
                    based_on.and_then(|f| f.repo.clone()),
                ))
            } else {
                let upstream = based_on?;
                Some((b, upstream.name.clone(), upstream.repo.clone()?, true, None, None))
            }
        })
        .collect();
    let now = chrono::Utc::now().timestamp();
    let mut problem = None;
    if !online {
        problem = refresh.then(|| "Going online is turned off in Settings.".to_string());
    } else if refresh || now - saved.checked_at >= DAY {
        let mut repos: std::collections::BTreeSet<&String> = wanted.iter().map(|w| &w.2).collect();
        for w in &wanted {
            if let Some(fb) = &w.5 {
                repos.insert(fb);
            }
        }
        let mut failed = Vec::new();
        for repo in repos {
            match latest_release_optional(&client, repo).await {
                Ok(Some(details)) => drop(saved.releases.insert(repo.clone(), details.release)),
                Ok(None) => drop(saved.releases.remove(repo)),
                Err(e) => failed.push(format!("{repo}: {e:#}")),
            }
        }
        if !failed.is_empty() {
            problem = Some(format!("Some projects could not be checked. {}", failed.join(". ")));
        }
        // Asked, even when some did not answer, so a project without releases is not asked again at every start.
        saved.checked_at = now;
        if let (Some(dir), Ok(bytes)) = (file.parent(), serde_json::to_vec(&saved)) {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(&file, bytes);
        }
    }
    Ok(Updates {
        checked_at: (saved.checked_at > 0).then_some(saved.checked_at),
        builds: wanted
            .iter()
            .filter_map(|(b, project, repo, is_based_on, fb_project, fb_repo)| {
                let (r, resolved_project, resolved_based_on) = if let Some(r) = saved.releases.get(repo) {
                    (r, project.clone(), *is_based_on)
                } else if let (Some(fp), Some(fr)) = (fb_project, fb_repo) {
                    (saved.releases.get(fr)?, fp.clone(), true)
                } else {
                    return None;
                };
                Some(Update {
                    build_id: b.id.clone(),
                    project: resolved_project,
                    based_on: resolved_based_on,
                    newer: b.version.as_deref().and_then(|mine| newer(&r.tag, mine)),
                    tag: r.tag.clone(),
                    published_at: r.published_at.clone(),
                    url: r.url.clone(),
                })
            })
            .collect(),
        problem,
    })
}
