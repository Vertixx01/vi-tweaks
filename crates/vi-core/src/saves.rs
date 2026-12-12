//! Reads, backs up and replaces a build's saved games.
//!
//! A build keeps them under `saves\<player>\<service>\<container>~<hash>\v<N>\`. Each container is one save slot or one
//! of the files that belong with the slots. The highest complete version is the one the game loads, so replacing a set
//! also has to remove the versions it had before.
use crate::paths::safe_join;
use crate::transaction::{sha256_bytes, Change, Content};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

const MAX_BYTES: u64 = 512 << 20;
const MAX_FILES: usize = 20_000;
const LABEL: &str = "vitweaks-saves.json";
/// Automatic backups kept per build.
const KEEP_AUTOMATIC: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveSlot {
    /// The game's own name for it, such as SARC0001.
    pub id: String,
    /// The mission name stored in the save. None when it cannot be read.
    pub name: Option<String>,
    pub autosave: bool,
    pub saved_unix: Option<u64>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SaveSet {
    /// Newest first.
    pub slots: Vec<SaveSlot>,
    pub bytes: u64,
    pub newest_unix: Option<u64>,
    /// The player folders it belongs to.
    pub players: Vec<String>,
    /// Containers without one complete version.
    pub damaged: Vec<String>,
    pub digest: String,
}

/// A set of saves held in memory, so nothing can change it between looking and using it.
#[derive(Debug, Clone, Default)]
pub struct Saves {
    pub set: SaveSet,
    files: BTreeMap<String, Vec<u8>>,
}

/// Splits `player/service/container/vN/file`. None for anything that is not part of a save.
fn parts(rel: &str) -> Option<(&str, u64, &str)> {
    let mut at = rel.rsplitn(3, '/');
    let (file, version, container) = (at.next()?, at.next()?, at.next()?);
    let digits = |s: &str| !s.is_empty() && s.len() < 12 && s.bytes().all(|b| b.is_ascii_digit());
    let number = version.strip_prefix('v').filter(|n| digits(n) && !n.starts_with('0'))?.parse().ok()?;
    let folders: Vec<&str> = container.split('/').collect();
    let good = folders.len() == 3 && folders[2].contains('~') && !folders[2].ends_with(".gone") && (file == "manifest" || digits(file));
    good.then_some((container, number, file))
}

fn names(manifest: &[u8]) -> Option<Vec<String>> {
    let (mut out, mut rest) = (Vec::new(), manifest);
    while !rest.is_empty() {
        let (len, tail) = rest.split_first_chunk::<4>()?;
        let len = u32::from_le_bytes(*len) as usize;
        out.push(String::from_utf8(tail.get(..len)?.to_vec()).ok()?);
        rest = &tail[len..];
    }
    (out.len() >= 2).then_some(out)
}

/// The save time and title from a "Save Game Header" blob.
fn header(blob: &[u8]) -> Option<(u64, String)> {
    let time = u64::from(u32::from_le_bytes(blob.get(16..20)?.try_into().ok()?));
    let text: Vec<u16> = blob.get(36..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let text = String::from_utf16(&text).ok()?;
    // Anything outside the game's lifetime means the layout is not the one this was written for.
    let plausible = (1_735_000_000..4_000_000_000).contains(&time) && !text.trim().is_empty() && text.chars().all(|c| !c.is_control());
    plausible.then_some((time, text))
}

impl Saves {
    /// Keeps the newest complete version of each container and drops the rest.
    fn new(files: BTreeMap<String, Vec<u8>>) -> Self {
        let mut containers: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
        for (container, version, _) in files.keys().filter_map(|k| parts(k)) {
            containers.entry(container).or_default().insert(version);
        }
        let mut set = SaveSet::default();
        let mut keep = BTreeSet::new();
        for (container, versions) in &containers {
            let folder = container.rsplit('/').next().unwrap_or_default();
            let complete = versions.iter().rev().find_map(|v| {
                let of = |file: &str| format!("{container}/v{v}/{file}");
                let names = names(files.get(&of("manifest"))?)?;
                let blobs: Vec<String> = (0..names.len() - 2).map(|i| of(&i.to_string())).collect();
                blobs.iter().all(|b| files.contains_key(b)).then_some((names, blobs, of("manifest")))
            });
            let Some((names, blobs, manifest)) = complete else {
                set.damaged.push(folder.split('~').next().unwrap_or(folder).to_string());
                continue;
            };
            let size: u64 = blobs.iter().map(|b| files[b].len() as u64).sum();
            set.bytes += size;
            let id = names[0].clone();
            if id.starts_with("SARC") {
                let head = names[2..].iter().position(|n| n == "Save Game Header").and_then(|i| header(&files[&blobs[i]]));
                let (saved_unix, title) = head.map_or((None, None), |(t, n)| (Some(t), Some(n)));
                let plain = title.as_deref().and_then(|t| t.strip_prefix("(Autosave) ")).map(str::to_string);
                set.newest_unix = set.newest_unix.max(saved_unix);
                set.slots.push(SaveSlot { id, autosave: plain.is_some(), name: plain.or(title), saved_unix, bytes: size });
            }
            set.players.push(container.split('/').take(2).collect::<Vec<_>>().join("/"));
            keep.extend(blobs);
            keep.insert(manifest);
        }
        set.players.sort();
        set.players.dedup();
        set.slots.sort_by(|a, b| b.saved_unix.cmp(&a.saved_unix).then_with(|| a.id.cmp(&b.id)));
        let files: BTreeMap<_, _> = files.into_iter().filter(|(k, _)| keep.contains(k)).collect();
        let listing: String = files.iter().map(|(k, v)| format!("{k} {}\n", sha256_bytes(v))).collect();
        set.digest = sha256_bytes(listing.as_bytes());
        Self { set, files }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Reads a saves folder. A missing folder is an empty set.
    pub fn read(dir: &Path) -> Result<Self> {
        let (mut files, mut total) = (BTreeMap::new(), 0);
        for rel in listed(dir) {
            let bytes = std::fs::read(dir.join(&rel)).with_context(|| format!("cannot read {}", dir.join(&rel).display()))?;
            total += bytes.len() as u64;
            if total > MAX_BYTES || files.len() >= MAX_FILES {
                bail!("{} holds far more than a set of saves should", dir.display());
            }
            files.insert(rel, bytes);
        }
        Ok(Self::new(files))
    }

    /// Reads a zip with a top `saves` folder. Nothing is unpacked to disk.
    pub fn open(archive: &Path) -> Result<Self> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).context("not a readable zip file")?;
        if zip.len() > MAX_FILES {
            bail!("the archive holds too many files");
        }
        let (mut files, mut left) = (BTreeMap::new(), MAX_BYTES);
        for i in 0..zip.len() {
            let entry = zip.by_index(i)?;
            let name = entry.name().replace('\\', "/");
            if entry.is_dir() || name == LABEL {
                continue;
            }
            let rel = name.strip_prefix("saves/").filter(|r| parts(r).is_some() && safe_join(Path::new("x"), r).is_ok());
            let Some(rel) = rel.filter(|_| !entry.is_symlink()) else {
                bail!("the archive holds something that is not a save ({name}); nothing was used");
            };
            let rel = rel.to_string();
            let mut bytes = Vec::new();
            entry.take(left + 1).read_to_end(&mut bytes)?;
            left = left.checked_sub(bytes.len() as u64).context("the archive is too large")?;
            if files.keys().any(|k: &String| k.eq_ignore_ascii_case(&rel)) {
                bail!("the archive lists {rel} twice");
            }
            files.insert(rel, bytes);
        }
        let saves = Self::new(files);
        if saves.is_empty() {
            bail!("the archive holds no complete saves");
        }
        Ok(saves)
    }

    /// What has to change for `dir` to hold exactly this set. Files that are not saves are left alone.
    pub fn changes(&self, dir: &Path) -> Result<Vec<Change>> {
        if self.is_empty() {
            bail!("there are no saves to copy");
        }
        let mut out = Vec::new();
        for (rel, bytes) in &self.files {
            out.push(Change { path: safe_join(dir, rel)?, content: Content::Bytes(bytes.clone()) });
        }
        for rel in listed(dir).into_iter().filter(|r| !self.files.keys().any(|k| k.eq_ignore_ascii_case(r))) {
            out.push(Change { path: safe_join(dir, &rel)?, content: Content::Delete });
        }
        Ok(out)
    }

    fn pack(&self, to: &Path, label: &BackupLabel) -> Result<()> {
        let tmp = to.with_extension("partial");
        let result = (|| -> Result<()> {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp).with_context(|| format!("cannot write {}", tmp.display()))?);
            let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file(LABEL, opts)?;
            zip.write_all(&serde_json::to_vec_pretty(label)?)?;
            for (rel, bytes) in &self.files {
                zip.start_file(format!("saves/{rel}"), opts)?;
                zip.write_all(bytes)?;
            }
            zip.finish()?.sync_all()?;
            if Self::open(&tmp)?.set.digest != self.set.digest {
                bail!("the copy did not verify");
            }
            std::fs::rename(&tmp, to)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }
}

/// Files under `dir` that are part of a save, as `a/b/c/vN/file`.
fn listed(dir: &Path) -> Vec<String> {
    walkdir::WalkDir::new(dir)
        .follow_links(false)
        .max_depth(5)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| Some(e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/")))
        .filter(|rel| parts(rel).is_some())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    Asked,
    BeforeReplace,
    BeforeStart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupLabel {
    pub build_name: String,
    pub created_at: String,
    pub reason: Reason,
    pub set: SaveSet,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveBackup {
    pub id: String,
    #[serde(flatten)]
    pub label: BackupLabel,
}

/// Backups of one build's saves, kept as zips in VI Tweaks' own folder.
pub struct Backups {
    dir: PathBuf,
}

impl Backups {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        let ok = !id.is_empty() && id.len() < 40 && id.bytes().all(|b| b.is_ascii_digit() || b == b'-');
        let path = self.dir.join(format!("{id}.zip"));
        if !ok || !path.is_file() {
            bail!("that backup is gone");
        }
        Ok(path)
    }

    /// Newest first.
    pub fn list(&self) -> Vec<SaveBackup> {
        let read = |path: PathBuf| -> Option<SaveBackup> {
            let id = path.file_stem()?.to_string_lossy().into_owned();
            self.file(&id).ok()?;
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).ok()?).ok()?;
            let mut text = Vec::new();
            zip.by_name(LABEL).ok()?.take(1 << 20).read_to_end(&mut text).ok()?;
            Some(SaveBackup { id, label: serde_json::from_slice(&text).ok()? })
        };
        let mut out: Vec<SaveBackup> = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|e| read(e.path())).collect();
        out.sort_by(|a, b| b.id.cmp(&a.id));
        out
    }

    pub fn open(&self, id: &str) -> Result<Saves> {
        Saves::open(&self.file(id)?)
    }

    /// Keeps a copy. Returns None when the newest backup already holds exactly this.
    pub fn add(&self, saves: &Saves, build_name: &str, reason: Reason) -> Result<Option<SaveBackup>> {
        if saves.is_empty() || (reason != Reason::Asked && self.list().first().is_some_and(|b| b.label.set.digest == saves.set.digest)) {
            return Ok(None);
        }
        std::fs::create_dir_all(&self.dir)?;
        let now = chrono::Utc::now();
        let id = format!("{}-{:09}", now.format("%Y%m%d-%H%M%S"), now.timestamp_subsec_nanos());
        let label = BackupLabel { build_name: build_name.into(), created_at: now.to_rfc3339(), reason, set: saves.set.clone() };
        saves.pack(&self.dir.join(format!("{id}.zip")), &label)?;
        for old in self.list().into_iter().filter(|b| b.label.reason == Reason::BeforeStart).skip(KEEP_AUTOMATIC) {
            let _ = self.remove(&old.id);
        }
        Ok(Some(SaveBackup { id, label }))
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        std::fs::remove_file(self.file(id)?).context("the backup could not be deleted")
    }
}

/// Writes a set to a zip the user chose.
pub fn export(saves: &Saves, build_name: &str, to: &Path) -> Result<()> {
    if saves.is_empty() {
        bail!("there are no saves to export");
    }
    let label = BackupLabel { build_name: build_name.into(), created_at: chrono::Utc::now().to_rfc3339(), reason: Reason::Asked, set: saves.set.clone() };
    saves.pack(to, &label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transaction::Store;
    use tempfile::tempdir;

    const PLAYER: &str = "0009000000000001/service";

    fn manifest(names: &[&str]) -> Vec<u8> {
        names.iter().flat_map(|s| [(s.len() as u32).to_le_bytes().to_vec(), s.as_bytes().to_vec()].concat()).collect()
    }
    fn head(time: u32, title: &str) -> Vec<u8> {
        let mut b = vec![0u8; 296];
        b[16..20].copy_from_slice(&time.to_le_bytes());
        for (i, c) in title.encode_utf16().enumerate() {
            b[36 + i * 2..38 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        b
    }
    fn slot(root: &Path, id: &str, version: u32, time: u32, title: &str) {
        let dir = root.join(PLAYER).join(format!("{id}~abc/v{version}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("manifest"), manifest(&[id, id, "Save Game Data", "Save Game Header"])).unwrap();
        std::fs::write(dir.join("0"), format!("{id} {title} {version}")).unwrap();
        std::fs::write(dir.join("1"), head(time, title)).unwrap();
    }
    fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
        walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.path() != root).map(|e| {
            let body = if e.file_type().is_file() { std::fs::read(e.path()).unwrap() } else { b"folder".to_vec() };
            (e.path().strip_prefix(root).unwrap().to_string_lossy().into_owned(), body)
        }).collect()
    }

    #[test]
    fn reads_names_times_and_the_newest_complete_version() {
        let d = tempdir().unwrap();
        slot(d.path(), "SARC0001", 3, 1_796_000_000, "Coffee Break");
        slot(d.path(), "SARC0015", 8, 1_796_000_500, "(Autosave) Pipework");
        slot(d.path(), "Player", 2, 1_796_000_400, "Player");
        // A newer version that was cut short must not win.
        slot(d.path(), "SARC0001", 4, 1_796_999_999, "Torn");
        std::fs::remove_file(d.path().join(PLAYER).join("SARC0001~abc/v4/1")).unwrap();
        // A header in another layout keeps its slot but gives up its name.
        slot(d.path(), "SARC0002", 1, 5, "Nonsense");
        let broken = d.path().join(PLAYER).join("SARC0003~abc/v1");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("manifest"), [9, 9, 9, 9, 9]).unwrap();

        let s = Saves::read(d.path()).unwrap().set;
        let shown: Vec<_> = s.slots.iter().map(|s| (s.id.as_str(), s.name.as_deref(), s.autosave)).collect();
        assert_eq!(shown, [("SARC0015", Some("Pipework"), true), ("SARC0001", Some("Coffee Break"), false), ("SARC0002", None, false)]);
        assert_eq!(s.newest_unix, Some(1_796_000_500));
        assert_eq!(s.damaged, ["SARC0003"]);
        assert!(Saves::read(&d.path().join("missing")).unwrap().is_empty());
    }

    #[test]
    fn replacing_and_undoing_restores_every_byte() {
        let d = tempdir().unwrap();
        let (from, to) = (d.path().join("from"), d.path().join("to"));
        slot(&from, "SARC0001", 1, 1_796_000_000, "New");
        slot(&from, "Player", 2, 1_796_000_000, "Player");
        slot(&to, "SARC0001", 40, 1_795_000_000, "Old");
        slot(&to, "SARC0009", 2, 1_795_000_000, "Only here");
        std::fs::write(to.join("notes.txt"), "mine").unwrap();
        let before = tree(&to);

        let source = Saves::read(&from).unwrap();
        let store = Store::new(d.path().join("changes"));
        let rec = store.apply_to("b", "copy", std::slice::from_ref(&to), source.changes(&to).unwrap(), Some(&to)).unwrap().unwrap();
        assert_eq!(Saves::read(&to).unwrap().set.digest, source.set.digest);
        assert!(!to.join(PLAYER).join("SARC0001~abc/v40").exists() && !to.join(PLAYER).join("SARC0009~abc").exists());
        assert!(to.join("notes.txt").is_file());
        store.undo(&rec.id, false).unwrap();
        assert_eq!(tree(&to), before);
    }

    #[test]
    fn backups_round_trip_and_only_automatic_ones_are_thinned_out() {
        let d = tempdir().unwrap();
        let saves = d.path().join("saves");
        let backups = Backups::new(d.path().join("backups"));
        assert!(backups.add(&Saves::default(), "B", Reason::Asked).unwrap().is_none());
        slot(&saves, "SARC0001", 1, 1_796_000_000, "First");
        let first = backups.add(&Saves::read(&saves).unwrap(), "B", Reason::Asked).unwrap().unwrap();
        assert!(backups.add(&Saves::read(&saves).unwrap(), "B", Reason::BeforeStart).unwrap().is_none(), "nothing changed");
        for i in 0..KEEP_AUTOMATIC as u32 + 3 {
            slot(&saves, "SARC0002", i + 1, 1_796_000_100 + i, "Later");
            backups.add(&Saves::read(&saves).unwrap(), "B", Reason::BeforeStart).unwrap().unwrap();
        }
        let list = backups.list();
        assert_eq!(list.len(), KEEP_AUTOMATIC + 1);
        assert_eq!(list.last().unwrap().id, first.id);
        assert_eq!(backups.open(&first.id).unwrap().set.slots[0].name.as_deref(), Some("First"));
        backups.remove(&first.id).unwrap();
        assert!(backups.open(&first.id).is_err() && backups.open("../x").is_err());
    }

    #[test]
    fn zips_without_our_label_work_and_hostile_ones_do_not() {
        let d = tempdir().unwrap();
        let make = |name: &str, entries: &[(String, Vec<u8>)]| {
            let path = d.path().join(name);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (n, b) in entries {
                z.start_file(n.as_str(), SimpleFileOptions::default()).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
            path
        };
        let good = |base: &str| vec![
            (format!("{base}/SARC0001~abc/v1/manifest"), manifest(&["SARC0001", "x", "Save Game Data"])),
            (format!("{base}/SARC0001~abc/v1/0"), b"data".to_vec()),
        ];
        assert_eq!(Saves::open(&make("ok.zip", &good(&format!("saves/{PLAYER}")))).unwrap().set.slots.len(), 1);
        for (i, bad) in ["saves/../../evil.exe", "saves/a/b/c~d/v1/run.exe", "other/a/b/c~d/v1/0", "saves/../a/c~d/v1/0", "saves/C:/b/c~d/v1/0"].iter().enumerate() {
            let mut entries = good(&format!("saves/{PLAYER}"));
            entries.push((bad.to_string(), b"x".to_vec()));
            assert!(Saves::open(&make(&format!("{i}.zip"), &entries)).is_err(), "{bad}");
        }
        assert!(Saves::open(&make("empty.zip", &[])).is_err());
        std::fs::write(d.path().join("not.zip"), "hello").unwrap();
        assert!(Saves::open(&d.path().join("not.zip")).is_err());
    }
}
