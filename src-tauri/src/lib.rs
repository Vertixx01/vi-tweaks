mod commands;
mod hud;
mod live;
mod snap;
mod state;
mod window;

use commands::{app, builds, cache, community, install, libraries, looks, perf, saves, updates};
use state::AppState;
use tauri::Manager;

pub fn run() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::from_default_env()).init();
    let state = match AppState::start() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("VI Tweaks could not start: {e:#}");
            std::process::exit(1);
        }
    };
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                window::restore(&w);
                snap::attach(&w);
            }
            live::spawn(app.handle().clone());
            Ok(())
        })
        // Shown once there is something to see, so it never flashes white.
        .on_page_load(|view, page| {
            if page.event() == tauri::webview::PageLoadEvent::Finished {
                let _ = view.window().show();
            }
        })
        .on_window_event(|w, event| match event {
            tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } => {
                if let Ok(h) = w.hwnd() {
                    snap::place(windows::Win32::Foundation::HWND(h.0));
                }
            }
            tauri::WindowEvent::CloseRequested { .. } => window::save(w),
            // Keep a recording that was still going when the window closed.
            tauri::WindowEvent::Destroyed => drop(live::finish_recording(&w.state::<AppState>())),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            app::start, app::save_config, app::choose_game_folder, app::add_search_folder, app::remove_search_folder, app::hardware,
            app::open_url, app::reveal, app::apply_plan, app::drop_plan, app::history, app::undo_change, app::diagnostics,
            builds::scan, builds::add_build, builds::correct_build, builds::build_detail, builds::plan_settings, builds::recommendations,
            builds::launch, builds::stop, builds::toggle_borderless, builds::build_output, builds::log_report, builds::preload,
            builds::cancel_job, builds::shader_heap, builds::raise_shader_heap, builds::crashes, builds::controls, builds::plan_controls, builds::installed_mods, builds::plan_mod, builds::plan_cleanup, builds::compile_shaders, builds::plan_shaders, builds::bundled_shaders_info, builds::compile_bundled_shaders, builds::plan_bundled_shaders,
            install::vi_tweaks_build_status, install::pick_vi_tweaks_build_folder, install::install_vi_tweaks_build,
            cache::cache_info, cache::cache_clear, cache::cache_restore, cache::cache_delete_backup, cache::cache_export,
            cache::cache_import_pick, cache::cache_import, cache::driver_caches,
            community::community, updates::updates,
            libraries::libraries, libraries::download_library, libraries::plan_library, libraries::plan_own_library,
            looks::try_look, looks::save_look, looks::export_preset, looks::import_preset, looks::pick_image,
            perf::record_start, perf::record_stop, perf::install_presentmon, perf::recordings, perf::recording, perf::rename_recording,
            perf::delete_recording, perf::export_recording, perf::compare_recordings,
            saves::saves, saves::back_up_saves, saves::delete_save_backup, saves::pick_saves, saves::plan_saves, saves::export_saves,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("VI Tweaks stopped: {e}");
        std::process::exit(1);
    }
}
