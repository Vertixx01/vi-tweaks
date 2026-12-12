//! Path checks. Nothing from outside (archives, manifests, the interface) becomes a path without going through here.
use anyhow::{bail, Context, Result};
use std::path::{Component, Path, PathBuf};

const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];

fn component_is_safe(part: &str) -> bool {
    if part.is_empty() || part.ends_with('.') || part.ends_with(' ') {
        return false;
    }
    if part.chars().any(|c| matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) < 32) {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").to_ascii_lowercase();
    let numbered = stem.len() == 4
        && (stem.starts_with("com") || stem.starts_with("lpt"))
        && stem.as_bytes()[3].is_ascii_digit();
    !RESERVED.contains(&stem.as_str()) && !numbered
}

/// Joins an untrusted relative path to `root`. Refuses absolute paths, `..`, alternate data streams and device names.
pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    let normal = relative.replace('\\', "/");
    if normal.is_empty() || normal.starts_with('/') {
        bail!("unsafe path: {relative:?}");
    }
    let mut out = root.to_path_buf();
    for part in normal.split('/') {
        if part == "." {
            continue;
        }
        if part == ".." || !component_is_safe(part) {
            bail!("unsafe path: {relative:?}");
        }
        out.push(part);
    }
    Ok(out)
}

/// Resolves as much of `path` as exists, so a link or junction cannot hide where a new file would land.
pub fn resolve(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        bail!("path must be absolute and free of '..': {}", path.display());
    }
    let mut existing = path;
    let mut rest = Vec::new();
    while !existing.exists() {
        rest.push(existing.file_name().context("path has no existing parent")?.to_owned());
        existing = existing.parent().context("path has no existing parent")?;
    }
    let mut out = std::fs::canonicalize(existing)
        .with_context(|| format!("cannot resolve {}", existing.display()))?;
    for part in rest.iter().rev() {
        out.push(part);
    }
    Ok(out)
}

/// True when `path` is inside `root` once links are followed. Windows paths compare without case.
pub fn is_within(root: &Path, path: &Path) -> bool {
    let (Ok(root), Ok(path)) = (resolve(root), resolve(path)) else {
        return false;
    };
    let lower = |p: &Path| -> Vec<String> {
        p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
    };
    lower(&path).starts_with(&lower(&root))
}

pub fn ensure_within_any(roots: &[PathBuf], path: &Path) -> Result<()> {
    if roots.iter().any(|r| is_within(r, path)) {
        return Ok(());
    }
    bail!("{} is outside the folders VI Tweaks is allowed to change", path.display())
}

/// Expands `%NAME%` from the environment. Returns None when a variable is missing.
pub fn expand(template: &str) -> Option<PathBuf> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        out.push_str(&std::env::var(&after[..end]).ok()?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(PathBuf::from(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_escapes_and_special_names() {
        let root = Path::new(r"C:\root");
        for bad in ["../x", "a/../../x", r"..\x", "/x", r"\\server\x", "C:/x", "a:stream", "nul", "dir/COM1.txt", "a.", ""] {
            assert!(safe_join(root, bad).is_err(), "{bad} should be refused");
        }
        assert_eq!(safe_join(root, "bin/x64/a.dll").unwrap(), PathBuf::from(r"C:\root\bin\x64\a.dll"));
    }

    #[test]
    fn within_checks_do_not_match_name_prefixes() {
        let dir = tempdir().unwrap();
        let a = dir.path().join("build");
        let b = dir.path().join("build-other");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        assert!(is_within(&a, &a.join("new/file.txt")));
        assert!(!is_within(&a, &b.join("file.txt")));
        assert!(!is_within(&a, &a.join("../build-other/file.txt")));
    }
}
