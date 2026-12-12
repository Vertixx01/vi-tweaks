//! Keeps the last good copy of each data set, with when it was fetched. A bad download never replaces it.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use vi_core::transaction::{sha256_bytes, write_atomic};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub fetched_at: String,
    /// Last time the server confirmed this copy is still current.
    pub checked_at: String,
    pub etag: Option<String>,
    pub sha256: String,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
    fn body(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }
    fn meta(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.meta.json"))
    }

    /// Returns None when there is no copy, or when what is on disk is not what was saved.
    pub fn load(&self, name: &str) -> Option<(Vec<u8>, Meta)> {
        let bytes = std::fs::read(self.body(name)).ok()?;
        match read_meta(&self.meta(name)) {
            Some(meta) => (sha256_bytes(&bytes) == meta.sha256).then_some((bytes, meta)),
            // A copy from version 1 has no details; its file time is the best evidence of its age.
            None => {
                let when = std::fs::metadata(self.body(name)).ok()?.modified().ok()?;
                let when = chrono::DateTime::<chrono::Utc>::from(when).to_rfc3339();
                Some((bytes.clone(), Meta { fetched_at: when.clone(), checked_at: when, etag: None, sha256: sha256_bytes(&bytes) }))
            }
        }
    }

    pub fn save(&self, name: &str, bytes: &[u8], etag: Option<String>) -> Result<Meta> {
        let now = chrono::Utc::now().to_rfc3339();
        let meta = Meta { fetched_at: now.clone(), checked_at: now, etag, sha256: sha256_bytes(bytes) };
        if let Ok(old) = std::fs::read(self.body(name)) {
            let _ = write_atomic(&self.dir.join(format!("{name}.previous.json")), &old);
        }
        write_atomic(&self.body(name), bytes)?;
        write_atomic(&self.meta(name), &serde_json::to_vec_pretty(&meta)?)?;
        Ok(meta)
    }

    pub fn confirm(&self, name: &str, mut meta: Meta) -> Result<Meta> {
        meta.checked_at = chrono::Utc::now().to_rfc3339();
        write_atomic(&self.meta(name), &serde_json::to_vec_pretty(&meta)?)?;
        Ok(meta)
    }
}

fn read_meta(path: &Path) -> Option<Meta> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
