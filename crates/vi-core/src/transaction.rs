//! Every file VI Tweaks changes goes through here.
//!
//! Order matters: the record is written before the first change, originals are copied and checked before they are
//! replaced, and the record is only deleted after every original has been put back and checked. A crash at any point
//! therefore leaves something that can be undone.
use crate::paths::ensure_within_any;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode_upper(Sha256::digest(bytes))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hex::encode_upper(hasher.finalize()));
        }
        hasher.update(&buf[..n]);
    }
}

/// Writes beside the target, flushes, then swaps it in, so a reader never sees half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("file has no parent folder")?;
    std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
    let name = path.file_name().context("file has no name")?.to_string_lossy();
    let tmp = parent.join(format!(".{name}.{}.vitmp", std::process::id()));
    let result = (|| -> Result<()> {
        let mut f = std::fs::File::create(&tmp).with_context(|| format!("cannot write in {}", parent.display()))?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path).with_context(|| format!("cannot replace {} (is it in use?)", path.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[derive(Debug, Clone)]
pub enum Content {
    Bytes(Vec<u8>),
    /// Copied from a file whose hash must match.
    File { source: PathBuf, sha256: String },
    Delete,
}

#[derive(Debug, Clone)]
pub struct Change {
    pub path: PathBuf,
    pub content: Content,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeAction {
    Create,
    Replace,
    Delete,
    Unchanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePreview {
    pub path: PathBuf,
    pub action: ChangeAction,
    pub size_before: Option<u64>,
    pub size_after: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordState {
    /// Changes were started but never finished.
    Applying,
    Applied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRecord {
    pub path: PathBuf,
    pub before_sha256: Option<String>,
    pub backup: Option<String>,
    pub after_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub label: String,
    /// What the change belongs to, usually a build id.
    pub scope: String,
    pub created_at: String,
    pub state: RecordState,
    pub files: Vec<FileRecord>,
    /// Folders this change made, outermost first. Undoing removes the ones left empty.
    #[serde(default)]
    pub made_dirs: Vec<PathBuf>,
    /// Set when the change replaced a folder as a whole, such as a set of saves.
    #[serde(default)]
    pub whole: Option<WholeFolder>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WholeFolder {
    pub path: PathBuf,
    /// Files in it that were not part of the change.
    pub others: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UndoConflict {
    pub path: PathBuf,
    pub reason: String,
    /// Undoing cannot go past this one, even when asked to overwrite.
    #[serde(default)]
    pub stops: bool,
}

pub struct Store {
    dir: PathBuf,
}

fn current_hash(path: &Path) -> Result<Option<String>> {
    if path.is_file() { sha256_file(path).map(Some) } else { Ok(None) }
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect()
}

/// Removes `dir` and its parents while they are empty, staying below `stop`.
fn remove_emptied(mut dir: &Path, stop: &Path) {
    while dir != stop && dir.starts_with(stop) && std::fs::remove_dir(dir).is_ok() {
        let Some(parent) = dir.parent() else { break };
        dir = parent;
    }
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn preview(changes: &[Change]) -> Result<Vec<ChangePreview>> {
        changes
            .iter()
            .map(|c| {
                let before_hash = current_hash(&c.path)?;
                let size_before = before_hash.as_ref().and_then(|_| std::fs::metadata(&c.path).ok()).map(|m| m.len());
                let (size_after, after_hash) = match &c.content {
                    Content::Bytes(b) => (Some(b.len() as u64), Some(sha256_bytes(b))),
                    Content::File { source, sha256 } => (Some(std::fs::metadata(source)?.len()), Some(sha256.to_uppercase())),
                    Content::Delete => (None, None),
                };
                let action = match (&before_hash, &after_hash) {
                    (a, b) if a == b => ChangeAction::Unchanged,
                    (None, _) => ChangeAction::Create,
                    (_, None) => ChangeAction::Delete,
                    _ => ChangeAction::Replace,
                };
                Ok(ChangePreview { path: c.path.clone(), action, size_before, size_after })
            })
            .collect()
    }

    /// Applies every change or none of them. `allowed` lists the only folders this may touch.
    /// Returns None when every file already has the wanted content.
    pub fn apply(&self, scope: &str, label: &str, allowed: &[PathBuf], changes: Vec<Change>) -> Result<Option<Record>> {
        self.apply_to(scope, label, allowed, changes, None)
    }

    /// Like `apply`, for changes that replace what `whole` holds. Folders emptied inside it are removed, and an undo
    /// stops when new files have appeared there since.
    pub fn apply_to(&self, scope: &str, label: &str, allowed: &[PathBuf], changes: Vec<Change>, whole: Option<&Path>) -> Result<Option<Record>> {
        // Read and check all new content before touching anything.
        let mut pending: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        for c in changes {
            ensure_within_any(allowed, &c.path)?;
            if c.path.is_dir() {
                bail!("{} is a folder, not a file", c.path.display());
            }
            if pending.iter().any(|(p, _)| p == &c.path) {
                bail!("{} is listed twice", c.path.display());
            }
            let bytes = match c.content {
                Content::Bytes(b) => Some(b),
                Content::File { source, sha256 } => {
                    let b = std::fs::read(&source).with_context(|| format!("cannot read {}", source.display()))?;
                    if !sha256_bytes(&b).eq_ignore_ascii_case(&sha256) {
                        bail!("{} does not match its expected SHA-256; nothing was changed", source.display());
                    }
                    Some(b)
                }
                Content::Delete => None,
            };
            if current_hash(&c.path)? != bytes.as_deref().map(sha256_bytes) {
                pending.push((c.path, bytes));
            }
        }
        if pending.is_empty() {
            return Ok(None);
        }

        let now = chrono::Utc::now();
        let id = format!("{}-{:09}", now.format("%Y%m%dT%H%M%S"), now.timestamp_subsec_nanos());
        let folder = self.dir.join(&id);
        std::fs::create_dir_all(&folder).with_context(|| format!("cannot create backup folder {}", folder.display()))?;

        let mut record = Record {
            id,
            label: label.to_string(),
            scope: scope.to_string(),
            created_at: now.to_rfc3339(),
            state: RecordState::Applying,
            files: Vec::new(),
            made_dirs: Vec::new(),
            whole: whole.map(|path| WholeFolder {
                path: path.to_path_buf(),
                others: files_under(path).into_iter().filter(|f| !pending.iter().any(|(p, _)| p == f)).collect(),
            }),
        };
        for (path, _) in pending.iter().filter(|(_, bytes)| bytes.is_some()) {
            let new: Vec<&Path> = path.ancestors().skip(1).take_while(|a| !a.exists()).collect();
            for dir in new.into_iter().rev() {
                if !record.made_dirs.iter().any(|d| d == dir) {
                    record.made_dirs.push(dir.to_path_buf());
                }
            }
        }
        let backed_up = (|| -> Result<()> {
            for (i, (path, bytes)) in pending.iter().enumerate() {
                let before_sha256 = current_hash(path)?;
                let backup = match &before_sha256 {
                    Some(hash) => {
                        let name = format!("{i}.bak");
                        std::fs::copy(path, folder.join(&name)).with_context(|| format!("cannot back up {}", path.display()))?;
                        if &sha256_file(&folder.join(&name))? != hash {
                            bail!("the backup of {} did not verify", path.display());
                        }
                        Some(name)
                    }
                    None => None,
                };
                let after_sha256 = bytes.as_deref().map(sha256_bytes);
                record.files.push(FileRecord { path: path.clone(), before_sha256, backup, after_sha256 });
            }
            self.save(&record)
        })();
        if let Err(e) = backed_up {
            let _ = std::fs::remove_dir_all(&folder);
            return Err(e.context("nothing was changed"));
        }

        let written = (|| -> Result<()> {
            for (path, bytes) in &pending {
                match bytes {
                    Some(b) => {
                        write_atomic(path, b)?;
                        if sha256_file(path)? != sha256_bytes(b) {
                            bail!("{} did not verify after writing", path.display());
                        }
                    }
                    None => {
                        std::fs::remove_file(path).with_context(|| format!("cannot delete {}", path.display()))?;
                        if let (Some(whole), Some(dir)) = (whole, path.parent()) {
                            remove_emptied(dir, whole);
                        }
                    }
                }
            }
            record.state = RecordState::Applied;
            self.save(&record)
        })();
        if let Err(e) = written {
            return match self.restore(&record) {
                Ok(()) => {
                    let _ = std::fs::remove_dir_all(&folder);
                    Err(e.context("the change failed and was rolled back"))
                }
                Err(r) => Err(e.context(format!(
                    "the change failed and could not be fully rolled back ({r:#}); originals are in {}",
                    folder.display()
                ))),
            };
        }
        Ok(Some(record))
    }

    fn save(&self, record: &Record) -> Result<()> {
        write_atomic(&self.dir.join(&record.id).join("record.json"), &serde_json::to_vec_pretty(record)?)
    }

    /// Newest first. Unreadable records are skipped, but their folders are left alone.
    pub fn list(&self) -> Vec<Record> {
        let mut out: Vec<Record> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| std::fs::read(e.path().join("record.json")).ok())
            .filter_map(|b| serde_json::from_slice(&b).ok())
            .collect();
        out.sort_by(|a, b| b.id.cmp(&a.id));
        out
    }

    pub fn get(&self, id: &str) -> Result<Record> {
        self.list().into_iter().find(|r| r.id == id).context("that change is no longer recorded")
    }

    /// Files that something else has changed since, which undoing would overwrite.
    pub fn conflicts(&self, record: &Record) -> Vec<UndoConflict> {
        let newer: Vec<Record> = self.list().into_iter().filter(|r| r.id > record.id).collect();
        let mut out = Vec::new();
        for f in &record.files {
            let reason = if newer.iter().any(|r| r.files.iter().any(|n| n.path == f.path)) {
                "a newer VI Tweaks change also touched this file; undo that one first"
            } else {
                match current_hash(&f.path) {
                    Ok(now) if now == f.after_sha256 || now == f.before_sha256 => continue,
                    Ok(_) => "changed since by something else",
                    Err(_) => "cannot be read right now",
                }
            };
            out.push(UndoConflict { path: f.path.clone(), reason: reason.into(), stops: false });
        }
        if let Some(w) = &record.whole {
            let known = |p: &PathBuf| w.others.contains(p) || record.files.iter().any(|f| &f.path == p);
            if let Some(path) = files_under(&w.path).into_iter().find(|p| !known(p)) {
                out.push(UndoConflict { path, reason: "new files were made here since".into(), stops: true });
            }
        }
        out
    }

    fn restore(&self, record: &Record) -> Result<()> {
        let folder = self.dir.join(&record.id);
        // Check every backup first, so a damaged one stops the undo before it starts.
        for f in &record.files {
            if let (Some(name), Some(hash)) = (&f.backup, &f.before_sha256) {
                if &sha256_file(&folder.join(name))? != hash {
                    bail!("the backup of {} is damaged; nothing was restored", f.path.display());
                }
            }
        }
        for f in &record.files {
            if let (Some(name), Some(hash)) = (&f.backup, &f.before_sha256) {
                if current_hash(&f.path)?.as_ref() == Some(hash) {
                    continue;
                }
                write_atomic(&f.path, &std::fs::read(folder.join(name))?)?;
                if &sha256_file(&f.path)? != hash {
                    bail!("{} did not verify after restoring", f.path.display());
                }
            } else if f.path.is_file() {
                std::fs::remove_file(&f.path).with_context(|| format!("cannot remove {}", f.path.display()))?;
            }
        }
        for dir in record.made_dirs.iter().rev() {
            // Only a write that was cut short leaves one of these behind.
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".vitmp")) {
                let _ = std::fs::remove_file(e.path());
            }
            let _ = std::fs::remove_dir(dir);
        }
        Ok(())
    }

    /// Puts everything back. The record is removed only once that has been verified.
    pub fn undo(&self, id: &str, overwrite_conflicts: bool) -> Result<Record> {
        let record = self.get(id)?;
        let conflicts = self.conflicts(&record);
        if let Some(c) = conflicts.iter().find(|c| c.stops) {
            bail!("not undone: {} in {}", c.reason, record.whole.as_ref().map(|w| w.path.display().to_string()).unwrap_or_default());
        }
        if !overwrite_conflicts && !conflicts.is_empty() {
            let list: Vec<String> = conflicts.iter().map(|c| format!("{} ({})", c.path.display(), c.reason)).collect();
            bail!("not undone: {}", list.join("; "));
        }
        self.restore(&record)?;
        std::fs::remove_dir_all(self.dir.join(&record.id)).context("restored, but the old record could not be removed")?;
        Ok(record)
    }

    /// Rolls back changes that a crash interrupted. Returns each one and whether it was recovered.
    pub fn recover(&self) -> Vec<(Record, Result<()>)> {
        self.list()
            .into_iter()
            .filter(|r| r.state == RecordState::Applying)
            .map(|r| {
                let result = self.restore(&r).and_then(|()| Ok(std::fs::remove_dir_all(self.dir.join(&r.id))?));
                (r, result)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn put(path: PathBuf, text: &str) -> Change {
        Change { path, content: Content::Bytes(text.as_bytes().to_vec()) }
    }

    #[test]
    fn applies_and_undoes_create_replace_and_delete() {
        let d = tempdir().unwrap();
        let root = d.path().join("build");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.ini"), "old").unwrap();
        std::fs::write(root.join("gone.txt"), "bye").unwrap();
        let store = Store::new(d.path().join("changes"));
        let changes = vec![
            put(root.join("a.ini"), "new"),
            put(root.join("sub/b.dll"), "b"),
            Change { path: root.join("gone.txt"), content: Content::Delete },
        ];
        let actions: Vec<_> = Store::preview(&changes).unwrap().iter().map(|p| p.action).collect();
        assert_eq!(actions, [ChangeAction::Replace, ChangeAction::Create, ChangeAction::Delete]);
        let rec = store.apply("b", "test", std::slice::from_ref(&root), changes).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(root.join("a.ini")).unwrap(), "new");
        assert!(!root.join("gone.txt").exists());
        store.undo(&rec.id, false).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("a.ini")).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(root.join("gone.txt")).unwrap(), "bye");
        assert!(!root.join("sub").exists(), "the folder it made is gone too");
        assert!(store.list().is_empty());
    }

    #[test]
    fn replacing_a_folder_removes_what_it_empties_and_undoes_only_while_untouched() {
        let d = tempdir().unwrap();
        let root = d.path().join("saves");
        std::fs::create_dir_all(root.join("slot/v4")).unwrap();
        std::fs::write(root.join("slot/v4/0"), "old").unwrap();
        std::fs::write(root.join("note.txt"), "keep").unwrap();
        let store = Store::new(d.path().join("changes"));
        let swap = || vec![put(root.join("slot/v1/0"), "new"), Change { path: root.join("slot/v4/0"), content: Content::Delete }];
        let rec = store.apply_to("b", "t", std::slice::from_ref(&root), swap(), Some(&root)).unwrap().unwrap();
        assert!(!root.join("slot/v4").exists(), "an empty version folder would hide the new one");
        store.undo(&rec.id, false).unwrap();
        assert!(!root.join("slot/v1").exists() && root.join("note.txt").is_file());
        assert_eq!(std::fs::read_to_string(root.join("slot/v4/0")).unwrap(), "old");

        let rec = store.apply_to("b", "t", std::slice::from_ref(&root), swap(), Some(&root)).unwrap().unwrap();
        std::fs::create_dir_all(root.join("slot/v2")).unwrap();
        std::fs::write(root.join("slot/v2/0"), "played since").unwrap();
        assert!(store.conflicts(&rec).iter().any(|c| c.stops));
        assert!(store.undo(&rec.id, true).is_err());
        assert_eq!(std::fs::read_to_string(root.join("slot/v2/0")).unwrap(), "played since");
    }

    #[test]
    fn failure_part_way_rolls_back() {
        let d = tempdir().unwrap();
        let root = d.path().join("build");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.ini"), "old").unwrap();
        std::fs::write(root.join("busy.dll"), "in use").unwrap();
        // Windows refuses to replace a file that is open without sharing, as a running game's DLL is.
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(root.join("busy.dll")).unwrap();
        let store = Store::new(d.path().join("changes"));
        let err = store.apply("b", "t", std::slice::from_ref(&root), vec![put(root.join("a.ini"), "new"), put(root.join("busy.dll"), "x")]);
        assert!(format!("{:#}", err.unwrap_err()).contains("rolled back"));
        drop(held);
        assert_eq!(std::fs::read_to_string(root.join("a.ini")).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(root.join("busy.dll")).unwrap(), "in use");
        assert!(store.list().is_empty());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2, "no temporary files left behind");
    }

    #[test]
    fn refuses_paths_outside_the_allowed_folders() {
        let d = tempdir().unwrap();
        let root = d.path().join("build");
        std::fs::create_dir_all(&root).unwrap();
        let store = Store::new(d.path().join("changes"));
        assert!(store.apply("b", "t", &[root], vec![put(d.path().join("other.txt"), "x")]).is_err());
        assert!(!d.path().join("other.txt").exists());
    }

    #[test]
    fn damaged_backup_keeps_the_record() {
        let d = tempdir().unwrap();
        let root = d.path().to_path_buf();
        std::fs::write(root.join("a"), "old").unwrap();
        let store = Store::new(d.path().join("changes"));
        let rec = store.apply("b", "t", std::slice::from_ref(&root), vec![put(root.join("a"), "new")]).unwrap().unwrap();
        std::fs::write(d.path().join("changes").join(&rec.id).join("0.bak"), "junk").unwrap();
        assert!(store.undo(&rec.id, false).is_err());
        assert_eq!(std::fs::read_to_string(root.join("a")).unwrap(), "new");
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn undo_stops_for_user_edits_and_newer_changes() {
        let d = tempdir().unwrap();
        let root = d.path().to_path_buf();
        std::fs::write(root.join("a"), "1").unwrap();
        let store = Store::new(d.path().join("changes"));
        let first = store.apply("b", "t", std::slice::from_ref(&root), vec![put(root.join("a"), "2")]).unwrap().unwrap();
        let second = store.apply("b", "t", std::slice::from_ref(&root), vec![put(root.join("a"), "3")]).unwrap().unwrap();
        assert!(store.undo(&first.id, false).is_err());
        store.undo(&second.id, false).unwrap();
        std::fs::write(root.join("a"), "mine").unwrap();
        assert!(store.undo(&first.id, false).is_err());
        store.undo(&first.id, true).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("a")).unwrap(), "1");
    }

    #[test]
    fn interrupted_change_is_recovered() {
        let d = tempdir().unwrap();
        let root = d.path().to_path_buf();
        std::fs::write(root.join("a"), "old").unwrap();
        let store = Store::new(d.path().join("changes"));
        let mut rec = store.apply("b", "t", std::slice::from_ref(&root), vec![put(root.join("a"), "new")]).unwrap().unwrap();
        rec.state = RecordState::Applying;
        store.save(&rec).unwrap();
        let out = store.recover();
        assert!(out.len() == 1 && out[0].1.is_ok());
        assert_eq!(std::fs::read_to_string(root.join("a")).unwrap(), "old");
    }

    #[test]
    fn wrong_source_hash_changes_nothing() {
        let d = tempdir().unwrap();
        std::fs::write(d.path().join("src"), "x").unwrap();
        let store = Store::new(d.path().join("changes"));
        let c = Change { path: d.path().join("out"), content: Content::File { source: d.path().join("src"), sha256: "00".into() } };
        assert!(store.apply("b", "t", &[d.path().to_path_buf()], vec![c]).is_err());
        assert!(!d.path().join("out").exists());
    }
}
