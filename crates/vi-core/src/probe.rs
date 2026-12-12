//! Looks inside an executable, without running it, for text that shows what it is and which options it reads.
use memchr::memmem;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// Larger files are not runners, and reading them would stall a scan.
const MAX_EXE_BYTES: u64 = 256 * 1024 * 1024;

pub struct ExeImage {
    bytes: Vec<u8>,
}

impl ExeImage {
    pub fn contains(&self, text: &str) -> bool {
        memmem::find(&self.bytes, text.as_bytes()).is_some()
    }

    /// Printable text straight after the first `marker`.
    pub fn text_after(&self, marker: &str, max: usize) -> Option<String> {
        let at = memmem::find(&self.bytes, marker.as_bytes())? + marker.len();
        let text = self.bytes[at..].iter().take(max).take_while(|b| (32..127).contains(*b));
        Some(text.map(|&b| b as char).collect())
    }

    /// True when `name` appears as a whole name. Rust packs strings together with no separator, so the text after a
    /// match can be anything, but `LARP_HDR` inside `LARP_HDR_MAX_NITS` must not count.
    pub fn has_variable(&self, name: &str) -> bool {
        memmem::find_iter(&self.bytes, name.as_bytes())
            .any(|at| self.bytes.get(at + name.len()) != Some(&b'_'))
    }

    pub fn variables<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
        names.into_iter().filter(|n| self.has_variable(n)).map(str::to_string).collect()
    }
}

type Key = (PathBuf, u64, SystemTime);

/// Reads an executable once and keeps the last few, so a rescan does not read hundreds of megabytes again.
pub fn read_exe(path: &Path) -> Option<Arc<ExeImage>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<ExeImage>>>> = OnceLock::new();
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_EXE_BYTES {
        return None;
    }
    let key = (path.to_path_buf(), meta.len(), meta.modified().ok()?);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().ok()?.get(&key) {
        return Some(hit.clone());
    }
    let image = Arc::new(ExeImage { bytes: std::fs::read(path).ok()? });
    let mut map = cache.lock().ok()?;
    if map.len() >= 8 {
        map.clear();
    }
    map.insert(key, image.clone());
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_whole_names_in_packed_strings() {
        let image = ExeImage { bytes: b"..LARP_HDR_MAX_NITSLARP_RESOLUTIONdefault.".to_vec() };
        assert!(!image.has_variable("LARP_HDR"));
        assert!(image.has_variable("LARP_HDR_MAX_NITS"));
        assert!(image.has_variable("LARP_RESOLUTION"));
    }
}
