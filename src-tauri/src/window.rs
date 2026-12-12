//! Remembers where the window was.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow, Window};
use vi_core::app_data_root;
use vi_core::transaction::write_atomic;

#[derive(Serialize, Deserialize)]
struct Place {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

fn file() -> PathBuf {
    app_data_root().join("window.json")
}

pub fn save(w: &Window) {
    let maximized = w.is_maximized().unwrap_or(false);
    let old = read();
    let place = match (w.outer_position(), w.inner_size()) {
        // While maximised, keep the last normal size so un-maximising goes back to it.
        _ if maximized => old.map(|p| Place { maximized: true, ..p }),
        (Ok(p), Ok(s)) if !w.is_minimized().unwrap_or(false) => Some(Place { x: p.x, y: p.y, width: s.width, height: s.height, maximized }),
        _ => None,
    };
    if let Some(bytes) = place.and_then(|p| serde_json::to_vec(&p).ok()) {
        let _ = write_atomic(&file(), &bytes);
    }
}

fn read() -> Option<Place> {
    serde_json::from_slice(&std::fs::read(file()).ok()?).ok()
}

pub fn restore(w: &WebviewWindow) {
    let Some(p) = read() else { return };
    // Only go back to a place that is still on a connected display.
    let visible = w.available_monitors().unwrap_or_default().iter().any(|m| {
        let (at, size) = (m.position(), m.size());
        p.x + p.width as i32 > at.x + 100 && p.x < at.x + size.width as i32 - 100 && p.y >= at.y - 10 && p.y < at.y + size.height as i32 - 60
    });
    if visible && p.width >= 600 && p.height >= 400 {
        let _ = w.set_size(PhysicalSize::new(p.width, p.height));
        let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
    }
    if p.maximized {
        let _ = w.maximize();
    }
}
