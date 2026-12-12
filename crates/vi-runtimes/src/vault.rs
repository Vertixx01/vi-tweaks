use crate::catalog::{runtime_catalog, RuntimeComponentId, RuntimeSpec};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use vi_adapters::SectionedIni;
use vi_core::{app_data_root, DetectedBuild};
use zip::ZipArchive;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeComponentStatus {
    pub id: RuntimeComponentId,
    pub label: String,
    pub vault_dir: PathBuf,
    pub installed_in_vault: bool,
    pub files_present: Vec<String>,
    pub missing_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeploymentManifest {
    pub deployed_files: Vec<PathBuf>,
    pub backups: Vec<(PathBuf, PathBuf)>,
}

pub fn vault_root() -> PathBuf {
    app_data_root().join("runtimes")
}

pub fn vault_dir_for(id: RuntimeComponentId) -> PathBuf {
    vault_root().join(id.folder_name())
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode_upper(hasher.finalize())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode_upper(hasher.finalize()))
}

fn verify_authenticode_signer(path: &Path, expected_cn: &str) -> Result<()> {
    if path.extension().and_then(|e| e.to_str()).map(|e| !e.eq_ignore_ascii_case("dll")).unwrap_or(true) {
        return Ok(());
    }
    let script = format!(
        "$sig = Get-AuthenticodeSignature -LiteralPath '{}'; if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch ('^CN=' + [regex]::Escape('{}') + '(,|$)')) {{ exit 2 }}",
        path.display().to_string().replace('\'', "''"),
        expected_cn.replace('\'', "''")
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .status()
        .context("failed running Authenticode verification")?;
    if !status.success() {
        anyhow::bail!(
            "Authenticode signature mismatch for {} (expected CN={expected_cn})",
            path.display()
        );
    }
    Ok(())
}

pub fn inspect_vault_status() -> Vec<RuntimeComponentStatus> {
    runtime_catalog()
        .into_iter()
        .map(|spec| {
            let dir = vault_dir_for(spec.id);
            let mut present = Vec::new();
            let mut missing = Vec::new();
            if spec.files.is_empty() {
                let opti = dir.join("OptiScaler.dll");
                let dxgi = dir.join("dxgi.dll");
                if opti.is_file() || dxgi.is_file() {
                    present.push(if opti.is_file() { "OptiScaler.dll".into() } else { "dxgi.dll".into() });
                } else {
                    missing.push("OptiScaler.dll".into());
                }
            } else {
                for f in &spec.files {
                    let p = dir.join(&f.dest_rel_path);
                    if p.is_file() {
                        present.push(f.dest_rel_path.clone());
                    } else {
                        missing.push(f.dest_rel_path.clone());
                    }
                }
            }
            RuntimeComponentStatus {
                id: spec.id,
                label: spec.label,
                vault_dir: dir,
                installed_in_vault: missing.is_empty() && !present.is_empty(),
                files_present: present,
                missing_files: missing,
            }
        })
        .collect()
}

pub async fn install_runtime_component(id: RuntimeComponentId) -> Result<RuntimeComponentStatus> {
    let spec: RuntimeSpec = runtime_catalog()
        .into_iter()
        .find(|s| s.id == id)
        .context("unknown runtime component")?;
    let target_dir = vault_dir_for(id);
    std::fs::create_dir_all(&target_dir)?;

    let client = reqwest::Client::builder()
        .user_agent("VITweaks/0.1")
        .build()?;

    let tmp_dir = tempfile::tempdir()?;

    if let Some(ref archive_url) = spec.archive_url {
        let bytes = client.get(archive_url).send().await?.error_for_status()?.bytes().await?;
        if let Some(ref expected) = spec.archive_sha256 {
            let got = sha256_bytes(&bytes);
            if !got.eq_ignore_ascii_case(expected) {
                anyhow::bail!("{} archive SHA-256 mismatch: got {got}, expected {expected}", spec.label);
            }
        }
        let cursor = std::io::Cursor::new(bytes);
        let mut zip = ZipArchive::new(cursor)?;
        for file_spec in &spec.files {
            let mut entry = zip
                .by_name(&file_spec.source_rel_path)
                .with_context(|| format!("missing '{}' inside archive", file_spec.source_rel_path))?;
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            if let Some(ref expected) = file_spec.sha256 {
                let got = sha256_bytes(&buf);
                if !got.eq_ignore_ascii_case(expected) {
                    anyhow::bail!("{} SHA-256 mismatch: got {got}, expected {expected}", file_spec.dest_rel_path);
                }
            }
            let staged = tmp_dir.path().join(&file_spec.dest_rel_path);
            if let Some(parent) = staged.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&staged, &buf)?;
            if let Some(ref signer) = spec.signer {
                verify_authenticode_signer(&staged, signer)?;
            }
            let dest = target_dir.join(&file_spec.dest_rel_path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&staged, &dest)?;
        }
    } else if let Some(ref base) = spec.base_raw_url {
        for file_spec in &spec.files {
            let url = format!("{base}/{}", file_spec.source_rel_path);
            let bytes = client.get(&url).send().await?.error_for_status()?.bytes().await?;
            if let Some(ref expected) = file_spec.sha256 {
                let got = sha256_bytes(&bytes);
                if !got.eq_ignore_ascii_case(expected) {
                    anyhow::bail!("{} SHA-256 mismatch: got {got}, expected {expected}", file_spec.dest_rel_path);
                }
            }
            let staged = tmp_dir.path().join(&file_spec.dest_rel_path);
            if let Some(parent) = staged.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&staged, &bytes)?;
            if let Some(ref signer) = spec.signer {
                verify_authenticode_signer(&staged, signer)?;
            }
            let dest = target_dir.join(&file_spec.dest_rel_path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&staged, &dest)?;
        }
    } else if let Some(ref gh_api) = spec.github_latest_api {
        let json: serde_json::Value = client.get(gh_api).send().await?.error_for_status()?.json().await?;
        let assets = json["assets"].as_array().context("missing GitHub release assets")?;
        let zip_asset = assets
            .iter()
            .find(|a| {
                a["name"]
                    .as_str()
                    .map(|n| n.to_ascii_lowercase().ends_with(".zip"))
                    .unwrap_or(false)
            })
            .context("no .zip release asset found for OptiScaler")?;
        let dl_url = zip_asset["browser_download_url"]
            .as_str()
            .context("missing browser_download_url")?;
        let expected_digest = zip_asset["digest"]
            .as_str()
            .and_then(|d| d.strip_prefix("sha256:"))
            .map(|s| s.to_string());

        let bytes = client.get(dl_url).send().await?.error_for_status()?.bytes().await?;
        if let Some(expected) = expected_digest {
            let got = sha256_bytes(&bytes);
            if !got.eq_ignore_ascii_case(&expected) {
                anyhow::bail!("OptiScaler release SHA-256 mismatch: got {got}, expected {expected}");
            }
        }

        let cursor = std::io::Cursor::new(bytes);
        let mut archive = ZipArchive::new(cursor)?;
        let canon_target = std::fs::canonicalize(&target_dir)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let Some(safe_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                anyhow::bail!("Zip-slip blocked in OptiScaler release");
            };
            let out = canon_target.join(&safe_rel);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            let mut f = std::fs::File::create(&out)?;
            f.write_all(&buf)?;
        }
    }

    inspect_vault_status()
        .into_iter()
        .find(|s| s.id == id)
        .context("status lookup failed after install")
}

/// Imports user-supplied custom upscaler/FG DLLs directly into a vault slot.
pub fn import_custom_runtime_files(id: RuntimeComponentId, files: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let dir = vault_dir_for(id);
    std::fs::create_dir_all(&dir)?;
    let mut copied = Vec::new();
    for src in files {
        if !src.is_file() {
            anyhow::bail!("File not found: {}", src.display());
        }
        let name = src.file_name().context("invalid filename")?;
        let dest = dir.join(name);
        std::fs::copy(src, &dest)?;
        copied.push(dest);
    }
    Ok(copied)
}

fn manifest_path_for(build: &DetectedBuild) -> PathBuf {
    app_data_root().join("manifests").join(format!("{}.json", build.id))
}

fn load_manifest(path: &Path) -> DeploymentManifest {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_manifest(path: &Path, m: &DeploymentManifest) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(m)?)?;
    Ok(())
}

fn copy_with_backup(src: &Path, dest: &Path, manifest: &mut DeploymentManifest) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dest.is_file() {
        let bak = dest.with_extension(format!(
            "{}.vitweaks-bak",
            dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
        ));
        if !bak.exists() {
            std::fs::copy(dest, &bak)?;
            manifest.backups.push((dest.to_path_buf(), bak));
        }
    }
    std::fs::copy(src, dest)?;
    if !manifest.deployed_files.contains(&dest.to_path_buf()) {
        manifest.deployed_files.push(dest.to_path_buf());
    }
    Ok(())
}

/// Deploys a runtime component from the local vault into a detected build safely with backups.
pub fn deploy_component_to_build(
    id: RuntimeComponentId,
    build: &DetectedBuild,
    as_proxy_dxgi: bool,
    as_proxy_winmm: bool,
) -> Result<DeploymentManifest> {
    let vault = vault_dir_for(id);
    if !vault.is_dir() {
        anyhow::bail!("Runtime {:?} is not yet installed in vault {}", id, vault.display());
    }
    let mpath = manifest_path_for(build);
    let mut manifest = load_manifest(&mpath);

    match id {
        RuntimeComponentId::OptiScaler => {
            let src_dll = if vault.join("OptiScaler.dll").is_file() {
                vault.join("OptiScaler.dll")
            } else {
                vault.join("dxgi.dll")
            };
            let target_name = if as_proxy_dxgi { "dxgi.dll" } else { "OptiScaler.dll" };
            copy_with_backup(&src_dll, &build.bin_dir.join(target_name), &mut manifest)?;
            write_optiscaler_ini(&build.bin_dir.join("OptiScaler.ini"), 1)?;
        }
        RuntimeComponentId::MfgUnlocker => {
            let src_dll = vault.join("MFGUnlocker.dll");
            let dest = if as_proxy_winmm {
                build.bin_dir.join("winmm.dll")
            } else {
                build.bin_dir.join("mfg").join("MFGUnlocker.dll")
            };
            copy_with_backup(&src_dll, &dest, &mut manifest)?;
        }
        _ => {
            let dest_sub = build.bin_dir.join(id.folder_name());
            for entry in std::fs::read_dir(&vault)?.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name() {
                        copy_with_backup(&p, &dest_sub.join(name), &mut manifest)?;
                    }
                }
            }
        }
    }

    save_manifest(&mpath, &manifest)?;
    Ok(manifest)
}

/// Restores backed-up original DLLs and removes files deployed by VI Tweaks.
pub fn restore_build_backups(build: &DetectedBuild) -> Result<()> {
    let mpath = manifest_path_for(build);
    let manifest = load_manifest(&mpath);
    for deployed in &manifest.deployed_files {
        if deployed.is_file() {
            let _ = std::fs::remove_file(deployed);
        }
    }
    for (orig, bak) in &manifest.backups {
        if bak.is_file() {
            let _ = std::fs::rename(bak, orig);
        }
    }
    if mpath.is_file() {
        let _ = std::fs::remove_file(&mpath);
    }
    Ok(())
}

/// Writes safe OptiScaler settings tailored for RTX 20/30 DLSS -> XeFG + MFG-Unlocker.
pub fn write_optiscaler_ini(path: &Path, interpolation_count: u8) -> Result<()> {
    let mut ini = SectionedIni::load(path, true)?;
    ini.set(Some("Upscalers"), "Dx12Upscaler", "dlss");
    ini.set(Some("FrameGen"), "Enabled", "true");
    ini.set(Some("FrameGen"), "FGInput", "dlssg");
    ini.set(Some("FrameGen"), "FGOutput", "xefg");
    ini.set(Some("XeFG"), "InterpolationCount", &interpolation_count.clamp(1, 5).to_string());
    ini.set(Some("DLSS"), "RenderPresetOverride", "auto");
    ini.save(path)?;
    Ok(())
}

/// Configures ReShade.ini for HDR10 overlay brightness and disables per-draw depth tracking stutter.
pub fn write_reshade_ini(path: &Path, addon_dir: &Path) -> Result<()> {
    let mut ini = SectionedIni::load(path, false)?;
    ini.set(Some("ADDON"), "AddonPath", &addon_dir.display().to_string());
    ini.set(
        Some("ADDON"),
        "DisabledAddons",
        "generic_depth@ReShade,effect_runtime_sync@ReShade",
    );
    ini.set(Some("STYLE"), "HdrOverlayBrightness", "203.000000");
    ini.set(Some("STYLE"), "HdrOverlayOverwriteColorSpaceTo", "0");
    ini.save(path)?;
    Ok(())
}

/// Runs `<runner.exe> nv-profile --mb <1024|2048>` with explicit UAC elevation prompt.
pub fn run_elevated_nv_profile(runner_exe: &Path, heap_mb: u32) -> Result<()> {
    let ps = format!(
        "Start-Process -FilePath '{}' -ArgumentList 'nv-profile','--mb','{}' -Verb RunAs -Wait",
        runner_exe.display().to_string().replace('\'', "''"),
        heap_mb
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ps])
        .status()?;
    if !status.success() {
        anyhow::bail!("UAC-elevated nv-profile exited with code {:?}", status.code());
    }
    Ok(())
}

/// Adds a Windows Defender folder exclusion for a shader/pipeline cache directory via UAC prompt.
pub fn run_elevated_defender_exclusion(cache_dir: &Path) -> Result<()> {
    let escaped = cache_dir.display().to_string().replace('\'', "''");
    let inner = format!("Add-MpPreference -ExclusionPath '{escaped}'");
    let ps = format!(
        "Start-Process powershell.exe -ArgumentList '-NoProfile','-Command',\"{}\" -Verb RunAs -Wait",
        inner.replace('"', "`\"")
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ps])
        .status()?;
    if !status.success() {
        anyhow::bail!("UAC-elevated Defender exclusion failed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use vi_core::BuildFamily;

    #[test]
    fn writes_safe_optiscaler_and_reshade_configs() {
        let dir = tempdir().unwrap();
        let opti = dir.path().join("OptiScaler.ini");
        write_optiscaler_ini(&opti, 2).unwrap();
        let loaded = SectionedIni::load(&opti, true).unwrap();
        assert_eq!(loaded.get(Some("FrameGen"), "FGOutput").as_deref(), Some("xefg"));
        assert_eq!(loaded.get(Some("DLSS"), "RenderPresetOverride").as_deref(), Some("auto"));

        let rs = dir.path().join("ReShade.ini");
        write_reshade_ini(&rs, dir.path()).unwrap();
        let rs_loaded = SectionedIni::load(&rs, false).unwrap();
        assert_eq!(
            rs_loaded.get(Some("STYLE"), "HdrOverlayBrightness").as_deref(),
            Some("203.000000")
        );
    }

    #[test]
    fn deploys_and_restores_backups_cleanly() {
        let dir = tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let existing_dxgi = bin.join("dxgi.dll");
        std::fs::write(&existing_dxgi, b"ORIGINAL_DXGI").unwrap();

        let fake_build = DetectedBuild {
            id: "test-restore".into(),
            name: "Test".into(),
            family: BuildFamily::Vodka,
            exe_path: bin.join("vodka.exe"),
            root_dir: dir.path().to_path_buf(),
            bin_dir: bin.clone(),
            version_tag: None,
            settings_ini_path: None,
            options_ini_path: None,
            darner_settings_path: None,
            shader_replace_dir: None,
            cache_dir: None,
            data_dir: None,
            logs_dir: None,
            mods_dir: None,
            has_agility_sdk: false,
            has_dlss: false,
            has_fsr: false,
            has_xess: false,
            has_streamline: false,
            has_optiscaler: false,
            has_mfg_unlocker: false,
            supports_shader_replace: true,
            supports_native_preload: true,
            confidence: "high".into(),
            detection_signals: vec!["test".into()],
            portwatch_id: Some("vodka".into()),
            manual: false,
            pe_product_name: None,
            pe_file_version: None,
        };

        let mut manifest = DeploymentManifest::default();
        let new_src = dir.path().join("new.dll");
        std::fs::write(&new_src, b"NEW_OPTISCALER").unwrap();
        copy_with_backup(&new_src, &existing_dxgi, &mut manifest).unwrap();
        assert_eq!(std::fs::read(&existing_dxgi).unwrap(), b"NEW_OPTISCALER");
        let bak_path = &manifest.backups[0].1;
        assert_eq!(std::fs::read(bak_path).unwrap(), b"ORIGINAL_DXGI");

        let mpath = manifest_path_for(&fake_build);
        save_manifest(&mpath, &manifest).unwrap();
        restore_build_backups(&fake_build).unwrap();
        assert_eq!(std::fs::read(&existing_dxgi).unwrap(), b"ORIGINAL_DXGI");
    }
}
