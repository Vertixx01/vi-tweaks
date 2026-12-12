//! Everything the window can ask for. Paths never come from the window: folders and files are chosen in a Windows dialog
//! opened here, and file changes are prepared here and applied by token.
pub mod app;
pub mod builds;
pub mod cache;
pub mod community;
pub mod install;
pub mod libraries;
pub mod looks;
pub mod perf;
pub mod saves;
pub mod updates;

use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tokio::sync::oneshot;

type Files = FileDialogBuilder<tauri::Wry>;

async fn ask(app: &AppHandle, title: &str, show: impl FnOnce(Files, oneshot::Sender<Option<PathBuf>>)) -> Option<PathBuf> {
    let (send, answer) = oneshot::channel();
    show(app.dialog().file().set_title(title), send);
    answer.await.ok().flatten()
}

pub async fn pick_folder(app: &AppHandle, title: &str) -> Option<PathBuf> {
    ask(app, title, |d, send| d.pick_folder(move |p| drop(send.send(p.and_then(|p| p.into_path().ok()))))).await
}

pub async fn pick_file(app: &AppHandle, title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf> {
    ask(app, title, |d, send| {
        d.add_filter(kind, extensions).pick_file(move |p| drop(send.send(p.and_then(|p| p.into_path().ok()))))
    })
    .await
}

pub async fn pick_save(app: &AppHandle, title: &str, name: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '-' }).collect();
    let path = ask(app, title, |d, send| {
        d.set_file_name(safe).add_filter(kind, &[extension]).save_file(move |p| drop(send.send(p.and_then(|p| p.into_path().ok()))))
    })
    .await?;
    Some(if path.extension().is_some() { path } else { path.with_extension(extension) })
}
