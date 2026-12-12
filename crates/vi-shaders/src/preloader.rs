use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreloadProgress {
    pub completed: u32,
    pub total: u32,
    pub percent: f32,
    pub phase: String,
    pub last_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub cache_dir: PathBuf,
    pub exists: bool,
    pub total_bytes: u64,
    pub shaders_bytes: u64,
    pub pipelines_bytes: u64,
    pub dstorage_bytes: u64,
    pub pipeline_blob_files: usize,
    pub translated_shader_files: usize,
}

fn dir_size_and_count(dir: &Path) -> (u64, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 0usize;
    for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            count += 1;
            if let Ok(m) = entry.metadata() {
                bytes += m.len();
            }
        }
    }
    (bytes, count)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverCacheEntry {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub exists: bool,
    pub total_bytes: u64,
    pub file_count: usize,
}

/// Inspects host GPU driver shader cache locations strictly read-only.
pub fn inspect_driver_shader_caches() -> Vec<DriverCacheEntry> {
    let local_app = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let local_low = local_app
        .parent()
        .map(|p| p.join("LocalLow"))
        .unwrap_or_else(|| local_app.clone());
    let specs = [
        ("nv-dxcache", "NVIDIA DXCache (DirectX 12)", local_app.join("NVIDIA").join("DXCache")),
        ("nv-glcache", "NVIDIA GLCache", local_app.join("NVIDIA").join("GLCache")),
        ("nv-corp", "NVIDIA NV_Cache", local_app.join("NVIDIA Corporation").join("NV_Cache")),
        ("nv-low-dxcache", "NVIDIA PerDriverVersion DXCache", local_low.join("NVIDIA").join("PerDriverVersion").join("DXCache")),
        ("ms-d3dscache", "Windows D3DSCache", local_app.join("D3DSCache")),
        ("amd-dxcache", "AMD Radeon DxCache", local_app.join("AMD").join("DxCache")),
        ("amd-dxccache", "AMD Radeon DxcCache", local_app.join("AMD").join("DxcCache")),
        ("amd-vkcache", "AMD Radeon VkCache", local_app.join("AMD").join("VkCache")),
        ("intel-cache", "Intel ShaderCache", local_app.join("Intel").join("ShaderCache")),
    ];
    specs
        .into_iter()
        .map(|(id, label, path)| {
            let exists = path.is_dir();
            let (total_bytes, file_count) = if exists { dir_size_and_count(&path) } else { (0, 0) };
            DriverCacheEntry {
                id: id.to_string(),
                label: label.to_string(),
                path,
                exists,
                total_bytes,
                file_count,
            }
        })
        .collect()
}

pub fn inspect_cache_stats(cache_dir: &Path) -> CacheStats {
    let exists = cache_dir.is_dir();
    let (shaders_bytes, translated_shader_files) = dir_size_and_count(&cache_dir.join("shaders"));
    let (pipelines_bytes, pipeline_blob_files) = dir_size_and_count(&cache_dir.join("pipelines"));
    let (dstorage_bytes, _) = dir_size_and_count(&cache_dir.join("dstorage"));
    let (total_bytes, _) = dir_size_and_count(cache_dir);

    CacheStats {
        cache_dir: cache_dir.to_path_buf(),
        exists,
        total_bytes,
        shaders_bytes,
        pipelines_bytes,
        dstorage_bytes,
        pipeline_blob_files,
        translated_shader_files,
    }
}

/// Parses stdout/log lines from VODKA, LarpCity, MiniXS, Darner, or ReVIctory preload runs.
pub fn parse_preload_line(line: &str) -> Option<PreloadProgress> {
    let re_frac = Regex::new(r"(\d+)\s*/\s*(\d+)").ok()?;
    let lower = line.to_ascii_lowercase();
    if lower.contains("pipeline") || lower.contains("shader") || lower.contains("warm") || lower.contains("compil") {
        if let Some(cap) = re_frac.captures(line) {
            let done: u32 = cap[1].parse().ok()?;
            let total: u32 = cap[2].parse().ok()?;
            if total > 0 && done <= total {
                let phase = if lower.contains("translat") {
                    "Translating Shaders"
                } else {
                    "Compiling Pipelines"
                };
                return Some(PreloadProgress {
                    completed: done,
                    total,
                    percent: (done as f32 / total as f32) * 100.0,
                    phase: phase.into(),
                    last_line: line.trim().to_string(),
                });
            }
        }
    }
    None
}

/// Exports `shaders\` and `pipelines\` caches into a portable zip snapshot.
pub fn export_cache_snapshot(cache_dir: &Path, archive_path: &Path) -> Result<u64> {
    if !cache_dir.is_dir() {
        anyhow::bail!("Cache directory does not exist: {}", cache_dir.display());
    }
    if let Some(parent) = archive_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(archive_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut written = 0u64;

    for sub in ["shaders", "pipelines"] {
        let sub_dir = cache_dir.join(sub);
        if !sub_dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&sub_dir).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            let rel = p.strip_prefix(cache_dir)?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            zip.start_file(rel_str, opts)?;
            let mut f = std::fs::File::open(p)?;
            std::io::copy(&mut f, &mut zip)?;
            written += 1;
        }
    }
    zip.finish()?;
    Ok(written)
}

/// Restores a portable cache snapshot with strict zip-slip path containment checks.
pub fn import_cache_snapshot(archive_path: &Path, target_cache_dir: &Path) -> Result<u64> {
    std::fs::create_dir_all(target_cache_dir)?;
    let canon_root = std::fs::canonicalize(target_cache_dir)?;
    let f = std::fs::File::open(archive_path)
        .with_context(|| format!("failed opening snapshot {}", archive_path.display()))?;
    let mut archive = ZipArchive::new(f)?;
    let mut restored = 0u64;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(safe_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            anyhow::bail!("Unsafe archive entry path detected (zip-slip blocked)");
        };
        let out_path = canon_root.join(&safe_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        let mut out = std::fs::File::create(&out_path)?;
        out.write_all(&buf)?;
        restored += 1;
    }
    Ok(restored)
}

/// Backs the shaders/pipelines caches up to a timestamped zip in app-data `backups/`,
/// then clears those two subdirectories. Refuses to touch anything outside them.
pub fn backup_and_clear_cache(cache_dir: &Path) -> Result<(u64, PathBuf)> {
    use vi_core::app_data_root;
    if !cache_dir.is_dir() {
        anyhow::bail!("Cache directory does not exist: {}", cache_dir.display());
    }
    let backups = app_data_root().join("backups");
    std::fs::create_dir_all(&backups)?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let backup_path = backups.join(format!("cache-backup-{stamp}.zip"));
    let files = export_cache_snapshot(cache_dir, &backup_path)?;

    let canon = std::fs::canonicalize(cache_dir)?;
    let mut removed = 0u64;
    for sub in ["shaders", "pipelines"] {
        let dir = canon.join(sub);
        if dir.is_dir() {
            for entry in WalkDir::new(&dir).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    removed += 1;
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    let _ = files;
    Ok((removed, backup_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_preload_fraction() {
        let p = parse_preload_line("Compiling pipelines: 420 / 1200").unwrap();
        assert_eq!(p.completed, 420);
        assert_eq!(p.total, 1200);
        assert!((p.percent - 35.0).abs() < 0.1);
    }

    #[test]
    fn snapshot_export_and_import_roundtrip() {
        let dir = tempdir().unwrap();
        let src_cache = dir.path().join("cache_src");
        std::fs::create_dir_all(src_cache.join("shaders")).unwrap();
        std::fs::create_dir_all(src_cache.join("pipelines")).unwrap();
        std::fs::write(src_cache.join("shaders/test.bin"), b"dxil-data").unwrap();
        std::fs::write(src_cache.join("pipelines/drawn-pipelines.txt"), b"abc\n").unwrap();

        let zip_path = dir.path().join("snap.zip");
        let count = export_cache_snapshot(&src_cache, &zip_path).unwrap();
        assert_eq!(count, 2);

        let dst_cache = dir.path().join("cache_dst");
        let restored = import_cache_snapshot(&zip_path, &dst_cache).unwrap();
        assert_eq!(restored, 2);
        assert_eq!(std::fs::read(dst_cache.join("shaders/test.bin")).unwrap(), b"dxil-data");
    }
}
