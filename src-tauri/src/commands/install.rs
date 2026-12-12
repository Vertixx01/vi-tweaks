//! Automated GitHub download and setup for `Vertixx01/vi-tweaks-build`.
use super::{pick_folder, AppHandle};
use crate::state::{blocking, ensure_idle, words, AppState, JobEvent, Lock};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager};
use vi_core::config::save_config;
use vi_core::discovery::{discover_workspace, inspect_runner_exe};
use vi_core::paths::safe_join;
use vi_core::process::quiet;
use vi_core::transaction::{sha256_bytes, write_atomic};
use vi_core::{app_data_root, DiscoveryReport};
use vi_data::github_setup::{latest_release_optional, repo_head, ReleaseAsset};
use vi_data::http::Fetched;
use vi_runtimes::{catalog, download as download_runtime, shelf_dir};

pub const VI_TWEAKS_BUILD_REPO: &str = "Vertixx01/vi-tweaks-build";
const RUNTIME_SUBDIRS: &[&str] = &["D3D12", "dlss", "dlss-int8", "streamline", "fsr", "xess", "mfg"];

#[derive(Debug, Clone, Serialize)]
pub struct ToolCheck {
    pub id: &'static str,
    pub label: &'static str,
    pub available: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseOffer {
    pub tag: String,
    pub asset_name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub page_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeadOffer {
    pub short_sha: String,
    pub committed_at: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViTweaksBuildStatus {
    pub repo: &'static str,
    pub online: bool,
    pub mode: &'static str,
    pub release: Option<ReleaseOffer>,
    pub head: Option<HeadOffer>,
    pub lookup_error: Option<String>,
    pub install_dir: String,
    pub already_installed: bool,
    pub has_agility: bool,
    pub can_build_from_source: bool,
    pub tools: Vec<ToolCheck>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallOutcome {
    pub cancelled: bool,
    pub build_id: Option<String>,
    pub install_dir: String,
    pub log_path: Option<String>,
    pub report: DiscoveryReport,
}

fn default_install_dir() -> PathBuf {
    app_data_root().join("Builds").join("vi-tweaks-build")
}

fn current_install_dir(state: &AppState) -> PathBuf {
    state.install_dest.get().clone().unwrap_or_else(default_install_dir)
}

fn tool_in_path_or(exe: &str, fallbacks: &[PathBuf]) -> Option<PathBuf> {
    if let Ok(out) = quiet("where.exe").arg(exe).output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    fallbacks.iter().find(|p| p.is_file()).cloned()
}

fn find_git() -> Option<PathBuf> {
    tool_in_path_or(
        "git.exe",
        &[
            PathBuf::from(r"C:\Program Files\Git\cmd\git.exe"),
            PathBuf::from(r"C:\Program Files\Git\bin\git.exe"),
        ],
    )
}

fn find_cargo_and_msvc_target() -> (Option<PathBuf>, bool, String) {
    let user_cargo = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".cargo")
        .join("bin");
    let cargo = tool_in_path_or("cargo.exe", &[user_cargo.join("cargo.exe")]);
    let rustc = tool_in_path_or("rustc.exe", &[user_cargo.join("rustc.exe")]);
    let Some(cargo_path) = cargo else {
        return (None, false, "Rust / Cargo not found (install via rustup-init.exe)".into());
    };
    let Some(rustc_path) = rustc else {
        return (Some(cargo_path), false, "rustc.exe not found beside cargo".into());
    };
    let has_target = quiet(&rustc_path)
        .args(["--print", "target-libdir", "--target", "x86_64-pc-windows-msvc"])
        .output()
        .is_ok_and(|o| o.status.success() && Path::new(String::from_utf8_lossy(&o.stdout).trim()).exists());
    let detail = if has_target {
        format!("{} (x86_64-pc-windows-msvc)", cargo_path.display())
    } else {
        format!("{} found, but target x86_64-pc-windows-msvc is missing", cargo_path.display())
    };
    (Some(cargo_path), has_target, detail)
}

fn find_msvc_tools() -> ToolCheck {
    if let Some(cl) = tool_in_path_or("cl.exe", &[]) {
        return ToolCheck { id: "msvc", label: "Visual Studio C++ tools", available: true, detail: cl.display().to_string() };
    }
    let vswhere = PathBuf::from(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe");
    if vswhere.is_file() {
        if let Ok(out) = quiet(&vswhere)
            .args([
                "-latest",
                "-products",
                "*",
                "-requires",
                "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                "-property",
                "installationPath",
            ])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !text.is_empty() {
                    return ToolCheck { id: "msvc", label: "Visual Studio C++ tools", available: true, detail: text };
                }
            }
        }
    }
    ToolCheck {
        id: "msvc",
        label: "Visual Studio C++ tools",
        available: false,
        detail: "Install Visual Studio 2022 Build Tools with Desktop development with C++.".into(),
    }
}

fn check_tools() -> Vec<ToolCheck> {
    let git = find_git();
    let (cargo, msvc_target, cargo_detail) = find_cargo_and_msvc_target();
    let msvc = find_msvc_tools();
    let dxc = vi_shaders::find_dxc();
    let pwsh = tool_in_path_or("powershell.exe", &[PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")]);
    vec![
        ToolCheck {
            id: "git",
            label: "Git",
            available: git.is_some(),
            detail: git.map_or_else(|| "git.exe not found (install Git for Windows).".into(), |p| p.display().to_string()),
        },
        ToolCheck {
            id: "rust",
            label: "Rust & Cargo",
            available: cargo.is_some() && msvc_target,
            detail: cargo_detail,
        },
        msvc,
        ToolCheck {
            id: "dxc",
            label: "Windows SDK (dxc.exe)",
            available: dxc.is_some(),
            detail: dxc.map_or_else(|| "Windows 10/11 SDK not found (needed to compile replacement shaders).".into(), |p| p.display().to_string()),
        },
        ToolCheck {
            id: "powershell",
            label: "PowerShell",
            available: pwsh.is_some(),
            detail: pwsh.map_or_else(|| "powershell.exe not found.".into(), |p| p.display().to_string()),
        },
    ]
}

fn pick_release_zip(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip") && a.name.to_ascii_lowercase().contains("vi-tweaks"))
        .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".zip")))
}

#[tauri::command]
pub async fn vi_tweaks_build_status(app: AppHandle) -> Result<ViTweaksBuildStatus, String> {
    let (online, client, install_dir) = {
        let s = app.state::<AppState>();
        let online = s.config.get().online;
        let client = s.client.clone();
        let dir = current_install_dir(&s);
        (online, client, dir)
    };
    let tools = blocking(&app, |_| Ok(check_tools())).await?;
    let can_build_from_source = tools.iter().all(|t| t.available);

    let mut release = None;
    let mut head = None;
    let mut lookup_error = None;
    if online {
        match latest_release_optional(&client, VI_TWEAKS_BUILD_REPO).await {
            Ok(Some(det)) => {
                if let Some(zip) = pick_release_zip(&det.assets) {
                    release = Some(ReleaseOffer {
                        tag: det.release.tag,
                        asset_name: zip.name.clone(),
                        url: zip.url.clone(),
                        size: zip.size,
                        sha256: zip.sha256.clone(),
                        page_url: det.release.url,
                    });
                }
            }
            Ok(None) => {}
            Err(e) => lookup_error = Some(format!("{e:#}")),
        }
        if release.is_none() {
            match repo_head(&client, VI_TWEAKS_BUILD_REPO).await {
                Ok(h) => {
                    head = Some(HeadOffer { short_sha: h.short_sha, committed_at: h.committed_at, url: h.url });
                    lookup_error = None;
                }
                Err(e) if lookup_error.is_none() => lookup_error = Some(format!("{e:#}")),
                Err(_) => {}
            }
        }
    }

    Ok(ViTweaksBuildStatus {
        repo: VI_TWEAKS_BUILD_REPO,
        online,
        mode: if release.is_some() { "release" } else { "source" },
        release,
        head,
        lookup_error,
        already_installed: install_dir.join("vi-tweaks-build.exe").is_file(),
        has_agility: install_dir.join("D3D12").join("D3D12Core.dll").is_file(),
        install_dir: install_dir.display().to_string(),
        can_build_from_source,
        tools,
    })
}

#[tauri::command]
pub async fn pick_vi_tweaks_build_folder(app: AppHandle) -> Result<Option<String>, String> {
    let Some(dir) = pick_folder(&app, "Choose where to install vi-tweaks build").await else { return Ok(None) };
    blocking(&app, move |s| {
        if dir.parent().is_none() {
            bail!("Pick a folder inside a drive rather than a whole drive root.");
        }
        let target = if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vi-tweaks-build")) || dir.join("vi-tweaks-build.exe").is_file() {
            dir
        } else {
            dir.join("vi-tweaks-build")
        };
        *s.install_dest.get() = Some(target.clone());
        Ok(Some(target.display().to_string()))
    })
    .await
}

fn emit_job(app: &AppHandle, done: u64, total: Option<u64>, detail: impl Into<String>) {
    let _ = app.emit("job", JobEvent { job: "install-build", done, total, detail: Some(detail.into()) });
}

fn copy_dir_preserving_runtimes(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in walkdir::WalkDir::new(from).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        let rel = entry.path().strip_prefix(from)?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let target = to.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        if RUNTIME_SUBDIRS.iter().any(|r| r.eq_ignore_ascii_case(&first)) && target.is_file() {
            continue;
        }
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::copy(entry.path(), &target).with_context(|| format!("could not copy {}", rel.display()))?;
    }
    Ok(())
}

fn run_logged_command(
    app: &AppHandle,
    cancel: &std::sync::atomic::AtomicBool,
    mut cmd: std::process::Command,
    log: &mut std::fs::File,
    phase: &str,
) -> Result<bool> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = cmd.spawn().with_context(|| format!("could not start {phase}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let pump = |pipe: Option<Box<dyn Read + Send>>, sender: std::sync::mpsc::Sender<String>| {
        std::thread::spawn(move || {
            let Some(pipe) = pipe else { return };
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        })
    };
    let t1 = pump(stdout.map(|p| Box::new(p) as Box<dyn Read + Send>), tx.clone());
    let t2 = pump(stderr.map(|p| Box::new(p) as Box<dyn Read + Send>), tx);

    loop {
        while let Ok(line) = rx.try_recv() {
            let _ = writeln!(log, "{line}");
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                emit_job(app, 0, None, trimmed.chars().take(120).collect::<String>());
            }
        }
        if cancel.load(Ordering::Relaxed) {
            let pid = child.id().to_string();
            let _ = quiet("taskkill").args(["/T", "/F", "/PID", &pid]).output();
            let _ = child.wait();
            let _ = t1.join();
            let _ = t2.join();
            return Ok(true);
        }
        if let Some(status) = child.try_wait()? {
            while let Ok(line) = rx.try_recv() {
                let _ = writeln!(log, "{line}");
            }
            let _ = t1.join();
            let _ = t2.join();
            if !status.success() {
                bail!("{phase} failed (exit code {})", status.code().unwrap_or(-1));
            }
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn build_env_path(extra: &[PathBuf]) -> std::ffi::OsString {
    let mut parts: Vec<PathBuf> = extra.iter().filter(|p| p.is_dir()).cloned().collect();
    if let Some(cur) = std::env::var_os("PATH") {
        parts.extend(std::env::split_paths(&cur));
    }
    std::env::join_paths(parts).unwrap_or_default()
}

fn find_extracted_root(dir: &Path) -> Option<PathBuf> {
    if dir.join("vi-tweaks-build.exe").is_file() {
        return Some(dir.to_path_buf());
    }
    for entry in walkdir::WalkDir::new(dir).max_depth(3).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case("vi-tweaks-build.exe") {
            return entry.path().parent().map(Path::to_path_buf);
        }
    }
    None
}

async fn install_agility_runtime(app: &AppHandle, client: &vi_data::Client, dest: &Path) -> Result<()> {
    let d3d12_dir = dest.join("D3D12");
    if d3d12_dir.join("D3D12Core.dll").is_file() {
        return Ok(());
    }
    emit_job(app, 0, None, "Downloading Microsoft Direct3D 12 Agility SDK 1.620.2");
    download_runtime(client, "agility", |done, total| {
        emit_job(app, done, total, "Downloading Microsoft Direct3D 12 Agility SDK");
    })
    .await?;
    let lib = catalog().into_iter().find(|l| l.id == "agility").context("agility runtime missing from catalog")?;
    let from = shelf_dir(&lib);
    std::fs::create_dir_all(&d3d12_dir)?;
    for f in lib.files {
        std::fs::copy(from.join(f.name), d3d12_dir.join(f.name)).with_context(|| format!("could not install {}", f.name))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn install_vi_tweaks_build(app: AppHandle, fast: bool, install_agility: bool) -> Result<InstallOutcome, String> {
    let result = install_inner(&app, fast, install_agility).await;
    app.state::<AppState>().job_done("install-build");
    result.map_err(words)
}

async fn install_inner(app: &AppHandle, fast: bool, install_agility: bool) -> Result<InstallOutcome> {
    let state = app.state::<AppState>();
    let online = state.config.get().online;
    anyhow::ensure!(online, "Going online is turned off in Settings.");
    let client = state.client.clone();
    let dest = current_install_dir(&state);
    let cancel = state.cancel_flag("install-build")?;

    let existing_exe = dest.join("vi-tweaks-build.exe");
    if existing_exe.is_file() {
        ensure_idle(&existing_exe)?;
    }

    let log_path = app_data_root().join("logs").join("vi-tweaks-build-setup.log");
    if let Some(p) = log_path.parent() {
        std::fs::create_dir_all(p)?;
    }

    emit_job(app, 0, None, "Checking Vertixx01/vi-tweaks-build on GitHub");
    let release_zip = match latest_release_optional(&client, VI_TWEAKS_BUILD_REPO).await? {
        Some(det) => pick_release_zip(&det.assets).cloned().map(|a| (det.release.tag, a)),
        None => None,
    };

    if let Some((tag, asset)) = release_zip {
        emit_job(app, 0, Some(asset.size), format!("Downloading vi-tweaks build {tag} ({})", asset.name));
        let fetched = client
            .get(&asset.url, None, 1024 * 1024 * 1024, |done, total| {
                emit_job(app, done, total.or((asset.size > 0).then_some(asset.size)), format!("Downloading {}", asset.name));
            })
            .await?;
        let Fetched::Body { bytes, .. } = fetched else { bail!("GitHub returned no archive bytes") };
        if cancel.load(Ordering::Relaxed) {
            return Ok(InstallOutcome {
                cancelled: true,
                build_id: None,
                install_dir: dest.display().to_string(),
                log_path: Some(log_path.display().to_string()),
                report: state.report.get().clone(),
            });
        }
        if let Some(expected) = &asset.sha256 {
            anyhow::ensure!(sha256_bytes(&bytes).eq_ignore_ascii_case(expected), "Downloaded archive failed its GitHub SHA-256 check.");
        }
        emit_job(app, 0, None, "Extracting vi-tweaks build archive");
        let dest_clone = dest.clone();
        tauri::async_runtime::spawn_blocking(move || -> Result<()> {
            let staging = dest_clone.with_extension("unpacking");
            let _ = std::fs::remove_dir_all(&staging);
            std::fs::create_dir_all(&staging)?;
            let unpack_res = (|| -> Result<()> {
                let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("downloaded zip could not be opened")?;
                for i in 0..zip.len() {
                    let mut entry = zip.by_index(i)?;
                    let rel = entry.name().to_string();
                    if entry.is_dir() {
                        continue;
                    }
                    let out = safe_join(&staging, &rel)?;
                    if let Some(parent) = out.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut buf = Vec::new();
                    entry.by_ref().take(512 * 1024 * 1024).read_to_end(&mut buf)?;
                    write_atomic(&out, &buf)?;
                }
                let root = find_extracted_root(&staging).context("vi-tweaks-build.exe was not found inside the release archive")?;
                copy_dir_preserving_runtimes(&root, &dest_clone)?;
                Ok(())
            })();
            let _ = std::fs::remove_dir_all(&staging);
            unpack_res
        })
        .await??;
    } else {
        let tools = check_tools();
        let missing: Vec<&str> = tools.iter().filter(|t| !t.available).map(|t| t.label).collect();
        anyhow::ensure!(
            missing.is_empty(),
            "Vertixx01/vi-tweaks-build has no binary release asset yet, so VI Tweaks builds it from GitHub source. Missing tools: {}.",
            missing.join(", ")
        );

        let app_clone = app.clone();
        let cancel_clone = cancel.clone();
        let dest_clone = dest.clone();
        let log_clone = log_path.clone();
        let cancelled = tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
            let git = find_git().context("git.exe not found")?;
            let (cargo, _, _) = find_cargo_and_msvc_target();
            let cargo_dir = cargo.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
            let dxc_dir = vi_shaders::find_dxc().and_then(|p| p.parent().map(Path::to_path_buf));
            let mut extra_paths = vec![];
            if let Some(g) = git.parent() { extra_paths.push(g.to_path_buf()); }
            if let Some(c) = cargo_dir { extra_paths.push(c); }
            if let Some(d) = dxc_dir { extra_paths.push(d); }
            let path_env = build_env_path(&extra_paths);

            let workspace = app_data_root().join("workspace").join("vi-tweaks-build");
            std::fs::create_dir_all(workspace.parent().unwrap())?;
            let mut log = std::fs::File::create(&log_clone)?;
            let _ = writeln!(log, "=== VI Tweaks Automated Setup for {VI_TWEAKS_BUILD_REPO} ===");

            if !workspace.join(".git").is_dir() {
                if workspace.exists() {
                    let _ = std::fs::remove_dir_all(&workspace);
                }
                emit_job(&app_clone, 0, None, "Cloning Vertixx01/vi-tweaks-build from GitHub");
                let mut cmd = quiet(&git);
                cmd.args(["clone", "--progress", "https://github.com/Vertixx01/vi-tweaks-build.git"]).arg(&workspace);
                if run_logged_command(&app_clone, &cancel_clone, cmd, &mut log, "git clone vi-tweaks-build")? {
                    return Ok(true);
                }
            } else {
                emit_job(&app_clone, 0, None, "Updating local vi-tweaks-build repository");
                let mut fetch = quiet(&git);
                fetch.arg("-C").arg(&workspace).args(["fetch", "origin", "main"]);
                if run_logged_command(&app_clone, &cancel_clone, fetch, &mut log, "git fetch vi-tweaks-build")? {
                    return Ok(true);
                }
                let mut reset = quiet(&git);
                reset.arg("-C").arg(&workspace).args(["reset", "--hard", "origin/main"]);
                if run_logged_command(&app_clone, &cancel_clone, reset, &mut log, "git reset vi-tweaks-build")? {
                    return Ok(true);
                }
            }

            // `build.ps1` clones and patches VODKA `v0.6.1` into a clean `src/` directory, so remove any prior `src/`.
            let vodka_src = workspace.join("src");
            if vodka_src.exists() {
                emit_job(&app_clone, 0, None, "Cleaning previous source staging directory");
                let _ = quiet(&git).arg("-C").arg(&vodka_src).args(["am", "--abort"]).status();
                std::fs::remove_dir_all(&vodka_src).with_context(|| format!("could not clean previous staging folder {}", vodka_src.display()))?;
            }

            let build_script = workspace.join("build.ps1");
            anyhow::ensure!(build_script.is_file(), "build.ps1 is missing from {}", workspace.display());
            emit_job(&app_clone, 0, None, "Building vi-tweaks-build and HLSL shaders (this takes a few minutes)");
            let mut ps = quiet("powershell.exe");
            ps.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(&build_script)
                .env("PATH", path_env)
                .env_remove("PSModulePath")
                .current_dir(&workspace);
            if fast {
                ps.arg("-Fast");
            }
            if run_logged_command(&app_clone, &cancel_clone, ps, &mut log, "vi-tweaks-build build.ps1")? {
                return Ok(true);
            }

            let dist = vodka_src.join("dist").join("vi-tweaks-build");
            anyhow::ensure!(
                dist.join("vi-tweaks-build.exe").is_file(),
                "Build finished, but vi-tweaks-build.exe was not found in {}. Check {}",
                dist.display(),
                log_clone.display()
            );
            emit_job(&app_clone, 0, None, "Installing built files");
            copy_dir_preserving_runtimes(&dist, &dest_clone)?;
            Ok(false)
        })
        .await??;

        if cancelled {
            return Ok(InstallOutcome {
                cancelled: true,
                build_id: None,
                install_dir: dest.display().to_string(),
                log_path: Some(log_path.display().to_string()),
                report: state.report.get().clone(),
            });
        }
    }

    if install_agility && !dest.join("D3D12").join("D3D12Core.dll").is_file() {
        install_agility_runtime(app, &client, &dest).await?;
    }

    emit_job(app, 0, None, "Registering vi-tweaks build in VI Tweaks");
    let exe_path = dest.join("vi-tweaks-build.exe");
    let dest_for_scan = dest.clone();
    let (report, build_id) = blocking(app, move |s| {
        let mut cfg = s.edit_config(|c| {
            let under_default = dest_for_scan.starts_with(app_data_root().join("Builds"));
            if !under_default && !c.search_roots.iter().any(|r| r.display().to_string().eq_ignore_ascii_case(&dest_for_scan.display().to_string())) {
                c.search_roots.push(dest_for_scan.clone());
            }
        })?;
        let mut report = discover_workspace(&cfg.search_roots, &cfg.build_overrides);
        let picked = report
            .builds
            .iter()
            .find(|b| b.exe_path.display().to_string().eq_ignore_ascii_case(&exe_path.display().to_string()))
            .map(|b| b.id.clone())
            .or_else(|| {
                let extra = inspect_runner_exe(&exe_path, None)?;
                let id = extra.id.clone();
                report.builds.push(extra);
                Some(id)
            });
        if let Some(id) = &picked {
            cfg.active_build_id = Some(id.clone());
            let _ = save_config(&vi_core::config::config_path(), &cfg);
            *s.config.get() = cfg;
        }
        let report = s.keep_report(report)?;
        Ok((report, picked))
    })
    .await
    .map_err(anyhow::Error::msg)?;

    Ok(InstallOutcome {
        cancelled: false,
        build_id,
        install_dir: dest.display().to_string(),
        log_path: Some(log_path.display().to_string()),
        report,
    })
}
