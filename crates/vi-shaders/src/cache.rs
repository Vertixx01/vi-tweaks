//! Shader cache sizes, backup, clearing, restoring and moving between PCs.
//!
//! Clearing renames the folders into a backup beside them. That is instant however large the cache is, needs no extra
//! space, and undoing it is another rename. Space is only freed when the user deletes the backup.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use vi_core::paths::safe_join;
use vi_core::transaction::write_atomic;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;

/// (folder, name, what happens when it is gone, may be cleared)
const PARTS: &[(&str, &str, &str, bool)] = &[
    ("shaders", "Translated shaders", "Translated again as you play, with stutter until then.", true),
    ("pipelines", "Compiled pipelines", "Compiled again by the driver, with stutter until then.", true),
    ("dstorage", "Streaming cache", "Made by the build while it streams game data. Left alone.", false),
    ("images", "Program images", "Made by the build at start. Left alone.", false),
];
const BACKUPS: &str = ".vitweaks-backups";

#[derive(Debug, Clone, Serialize)]
pub struct CachePart {
    pub id: String,
    pub name: String,
    pub if_cleared: String,
    pub clearable: bool,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheInfo {
    pub dir: PathBuf,
    pub exists: bool,
    pub parts: Vec<CachePart>,
    pub total_bytes: u64,
    pub newest_unix: Option<u64>,
}

fn measure(dir: &Path) -> (u64, u64, Option<u64>) {
    let (mut bytes, mut files, mut newest) = (0, 0, None);
    for e in WalkDir::new(dir).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        if let Ok(m) = e.metadata() {
            bytes += m.len();
            files += 1;
            let t = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs());
            newest = newest.max(t);
        }
    }
    (bytes, files, newest)
}

/// Walks the whole cache, which can take a while on a large one.
pub fn inspect(dir: &Path) -> CacheInfo {
    let mut newest_unix = None;
    let parts: Vec<CachePart> = PARTS
        .iter()
        .map(|(id, name, if_cleared, clearable)| {
            let (bytes, files, newest) = measure(&dir.join(id));
            newest_unix = newest_unix.max(newest);
            CachePart {
                id: id.to_string(), name: name.to_string(), if_cleared: if_cleared.to_string(), clearable: *clearable, bytes, files,
            }
        })
        .collect();
    CacheInfo { dir: dir.to_path_buf(), exists: dir.is_dir(), total_bytes: parts.iter().map(|p| p.bytes).sum(), parts, newest_unix }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheBackup {
    pub id: String,
    pub created_at: String,
    pub parts: Vec<String>,
    pub bytes: u64,
}

fn check_stamp(id: &str) -> Result<()> {
    if id.len() != 18 || !id.chars().all(|c| c.is_ascii_digit() || c == '-') {
        bail!("unknown backup");
    }
    Ok(())
}

pub fn backups(dir: &Path) -> Vec<CacheBackup> {
    let mut out: Vec<CacheBackup> = std::fs::read_dir(dir.join(BACKUPS))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path().join("backup.json")).ok()?).ok())
        .filter(|b: &CacheBackup| check_stamp(&b.id).is_ok())
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

/// Moves the chosen parts into a backup. Either all of them move or none do.
pub fn clear(dir: &Path, parts: &[String]) -> Result<CacheBackup> {
    let known = |id: &String| PARTS.iter().any(|(p, _, _, clearable)| p == id && *clearable);
    if parts.is_empty() || !parts.iter().all(known) {
        bail!("nothing valid was chosen to clear");
    }
    let present: Vec<String> = parts.iter().filter(|p| dir.join(p).is_dir()).cloned().collect();
    if present.is_empty() {
        bail!("there is nothing to clear");
    }
    let now = chrono::Local::now();
    let id = format!("{}-{:02}", now.format("%Y%m%d-%H%M%S"), now.timestamp_subsec_millis() % 1000 / 10);
    let folder = dir.join(BACKUPS).join(&id);
    let bytes = present.iter().map(|p| measure(&dir.join(p)).0).sum();
    let record = CacheBackup { id, created_at: chrono::Utc::now().to_rfc3339(), parts: present.clone(), bytes };
    write_atomic(&folder.join("backup.json"), &serde_json::to_vec_pretty(&record)?)?;
    let mut moved: Vec<&String> = Vec::new();
    for p in &present {
        if let Err(e) = std::fs::rename(dir.join(p), folder.join(p)) {
            for m in moved {
                let _ = std::fs::rename(folder.join(m), dir.join(m));
            }
            let _ = std::fs::remove_file(folder.join("backup.json"));
            let _ = std::fs::remove_dir(&folder);
            return Err(anyhow::Error::new(e).context(format!("could not move \"{p}\". Is something using it? Nothing was cleared")));
        }
        moved.push(p);
    }
    Ok(record)
}

/// Swaps a backup back in. What the cache holds now becomes a backup of its own.
pub fn restore(dir: &Path, id: &str) -> Result<()> {
    check_stamp(id)?;
    let backup = backups(dir).into_iter().find(|b| b.id == id).context("that backup is gone")?;
    let folder = dir.join(BACKUPS).join(id);
    let in_the_way: Vec<String> = backup.parts.iter().filter(|p| dir.join(p).is_dir()).cloned().collect();
    if !in_the_way.is_empty() {
        clear(dir, &in_the_way).context("the cache made since then could not be set aside")?;
    }
    for p in &backup.parts {
        let from = safe_join(&folder, p)?;
        if from.is_dir() {
            std::fs::rename(&from, safe_join(dir, p)?).with_context(|| format!("could not put \"{p}\" back"))?;
        }
    }
    let _ = std::fs::remove_file(folder.join("backup.json"));
    let _ = std::fs::remove_dir(folder);
    Ok(())
}

pub fn delete_backup(dir: &Path, id: &str) -> Result<()> {
    check_stamp(id)?;
    let folder = dir.join(BACKUPS).join(id);
    if !folder.join("backup.json").is_file() {
        bail!("that backup is gone");
    }
    std::fs::remove_dir_all(&folder).with_context(|| format!("could not delete {}", folder.display()))
}

/// What a cache was made with. Pipelines only work on the same card and driver, shaders on the same build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub build_family: String,
    pub build_version: Option<String>,
    pub gpu: String,
    pub driver: String,
    pub created_at: String,
}

const LABEL: &str = "vitweaks-cache.json";

/// Writes `shaders` and `pipelines` to one zip. `progress` gets bytes done and may return false to cancel.
pub fn export(dir: &Path, to: &Path, label: &Provenance, mut progress: impl FnMut(u64) -> bool) -> Result<u64> {
    let tmp = to.with_extension("partial");
    let result = (|| -> Result<u64> {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?));
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
        zip.start_file(LABEL, opts)?;
        zip.write_all(&serde_json::to_vec_pretty(label)?)?;
        let mut done = 0;
        for part in ["shaders", "pipelines"] {
            for e in WalkDir::new(dir.join(part)).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()) {
                let rel = e.path().strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
                zip.start_file(rel, opts)?;
                done += std::io::copy(&mut std::fs::File::open(e.path())?, &mut zip)?;
                if !progress(done) {
                    bail!("cancelled");
                }
            }
        }
        if done == 0 {
            bail!("the cache is empty");
        }
        zip.finish()?.flush()?;
        Ok(done)
    })();
    if result.is_ok() {
        std::fs::rename(&tmp, to)?;
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Reads the label of an exported cache without unpacking it.
pub fn peek(archive: &Path) -> Result<Provenance> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).context("not a readable zip file")?;
    let entry = zip.by_name(LABEL).context("this zip was not made by VI Tweaks")?;
    let mut text = Vec::new();
    entry.take(64 * 1024).read_to_end(&mut text)?;
    serde_json::from_slice(&text).context("the cache label is damaged")
}

const MAX_TOTAL: u64 = 60 << 30;
const MAX_FILES: usize = 2_000_000;

/// Unpacks into a staging folder, checks everything, then swaps it in. The current cache becomes a backup.
pub fn import(dir: &Path, archive: &Path, mut progress: impl FnMut(u64) -> bool) -> Result<u64> {
    peek(archive)?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(archive)?))?;
    if zip.len() > MAX_FILES {
        bail!("the archive holds too many files");
    }
    std::fs::create_dir_all(dir)?;
    let staging = dir.join(BACKUPS).join("importing");
    let _ = std::fs::remove_dir_all(&staging);
    let result = (|| -> Result<u64> {
        let mut done = 0u64;
        for i in 0..zip.len() {
            let entry = zip.by_index(i)?;
            if entry.is_dir() || entry.name() == LABEL {
                continue;
            }
            let name = entry.name().to_string();
            if entry.is_symlink() || !(name.starts_with("shaders/") || name.starts_with("pipelines/")) {
                bail!("the archive holds something that is not cache data ({name}); nothing was imported");
            }
            let out = safe_join(&staging, &name)?;
            std::fs::create_dir_all(out.parent().context("bad path")?)?;
            // Trust the bytes that arrive, not the size the archive claims.
            let copied = std::io::copy(&mut entry.take(MAX_TOTAL - done + 1), &mut std::fs::File::create(&out)?)?;
            done += copied;
            if done > MAX_TOTAL {
                bail!("the archive is too large");
            }
            if !progress(done) {
                bail!("cancelled");
            }
        }
        let parts: Vec<&str> = ["shaders", "pipelines"].into_iter().filter(|p| staging.join(p).is_dir()).collect();
        if parts.is_empty() {
            bail!("the archive holds no cache data");
        }
        let in_the_way: Vec<String> = parts.iter().filter(|p| dir.join(p).is_dir()).map(|p| p.to_string()).collect();
        if !in_the_way.is_empty() {
            clear(dir, &in_the_way)?;
        }
        for p in parts {
            std::fs::rename(staging.join(p), dir.join(p))?;
        }
        Ok(done)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// The graphics driver's own cache. Shown only; Windows Disk Cleanup or the driver's tool can clear it.
#[derive(Debug, Clone, Serialize)]
pub struct DriverCache {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

pub fn driver_caches() -> Vec<DriverCache> {
    [
        ("NVIDIA DirectX cache", "%LOCALAPPDATA%\\NVIDIA\\DXCache"),
        ("NVIDIA DirectX cache (per driver)", "%USERPROFILE%\\AppData\\LocalLow\\NVIDIA\\PerDriverVersion\\DXCache"),
        ("AMD DirectX cache", "%LOCALAPPDATA%\\AMD\\DxCache"),
        ("AMD DirectX compiler cache", "%LOCALAPPDATA%\\AMD\\DxcCache"),
        ("Intel shader cache", "%LOCALAPPDATA%\\Intel\\ShaderCache"),
        ("Windows DirectX cache", "%LOCALAPPDATA%\\D3DSCache"),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some((name, vi_core::paths::expand(path)?)))
    .filter(|(_, p)| p.is_dir())
    .map(|(name, path)| DriverCache { name: name.into(), bytes: measure(&path).0, path })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{tempdir, TempDir};

    fn cache() -> TempDir {
        let d = tempdir().unwrap();
        for (p, t) in [("shaders/00/a.bin", "shader"), ("pipelines/blobs/b", "pipe"), ("dstorage/data.bin", "keep")] {
            let p = d.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        }
        d
    }
    fn label() -> Provenance {
        Provenance { build_family: "vodka".into(), build_version: None, gpu: "g".into(), driver: "1".into(), created_at: "now".into() }
    }

    #[test]
    fn clear_and_restore_round_trip() {
        let d = cache();
        assert_eq!(inspect(d.path()).total_bytes, 14);
        let b = clear(d.path(), &["shaders".into(), "pipelines".into()]).unwrap();
        assert_eq!(b.bytes, 10);
        assert!(!d.path().join("shaders").exists() && d.path().join("dstorage/data.bin").exists());
        assert_eq!(backups(d.path()).len(), 1);
        // New cache data made since must survive the restore as a backup.
        std::fs::create_dir_all(d.path().join("shaders")).unwrap();
        std::fs::write(d.path().join("shaders/new"), "n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
        restore(d.path(), &b.id).unwrap();
        assert_eq!(std::fs::read_to_string(d.path().join("shaders/00/a.bin")).unwrap(), "shader");
        let left = backups(d.path());
        assert_eq!(left.len(), 1);
        delete_backup(d.path(), &left[0].id).unwrap();
        assert!(backups(d.path()).is_empty());
    }

    #[test]
    fn refuses_parts_and_backups_it_does_not_own() {
        let d = cache();
        for bad in ["dstorage", "..", "", "C:\\"] {
            assert!(clear(d.path(), &[bad.into()]).is_err(), "{bad}");
        }
        assert!(delete_backup(d.path(), "..\\..\\shaders").is_err());
    }

    #[test]
    fn a_cache_in_use_is_left_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = cache();
        // Held open without sharing, as a running build would.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.path().join("pipelines/blobs/b")).unwrap();
        assert!(clear(d.path(), &["shaders".into(), "pipelines".into()]).is_err());
        assert!(d.path().join("shaders/00/a.bin").exists() && d.path().join("pipelines/blobs").exists());
        assert!(backups(d.path()).is_empty());
        drop(held);
    }

    #[test]
    fn export_then_import() {
        let (d, other) = (cache(), cache());
        let zip = d.path().join("out.zip");
        assert_eq!(export(d.path(), &zip, &label(), |_| true).unwrap(), 10);
        assert_eq!(peek(&zip).unwrap(), label());
        std::fs::write(other.path().join("shaders/00/a.bin"), "theirs").unwrap();
        import(other.path(), &zip, |_| true).unwrap();
        assert_eq!(std::fs::read_to_string(other.path().join("shaders/00/a.bin")).unwrap(), "shader");
        assert_eq!(backups(other.path()).len(), 1, "what was there is kept");
        assert!(export(d.path(), &d.path().join("c.zip"), &label(), |_| false).is_err());
        assert!(!d.path().join("c.zip").exists() && !d.path().join("c.partial").exists());
    }

    #[test]
    fn hostile_archives_change_nothing() {
        for name in ["../evil.dll", "shaders/../../evil.dll", "evil.dll", "shaders/a:b"] {
            let d = cache();
            let zip_path = d.path().join("bad.zip");
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            z.start_file(LABEL, SimpleFileOptions::default()).unwrap();
            z.write_all(&serde_json::to_vec(&label()).unwrap()).unwrap();
            z.start_file(name, SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
            assert!(import(d.path(), &zip_path, |_| true).is_err(), "{name}");
            assert_eq!(inspect(d.path()).total_bytes, 14);
            assert!(backups(d.path()).is_empty());
        }
    }
}
