//! Fetching, checking and planning installs of the catalogued libraries. Files only reach a build through
//! `vi_core::transaction`, which backs up what it replaces.
use crate::catalog::{catalog, Library, Source};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use vi_core::pe::read_pe_version_strings;
use vi_core::probe::read_exe;
use vi_core::process::quiet;
use vi_core::transaction::{sha256_bytes, sha256_file, write_atomic, Change, Content};
use vi_core::{app_data_root, DetectedBuild};
use vi_data::http::Fetched;
use vi_data::Client;

const MB: u64 = 1024 * 1024;

/// Where one library goes in one build.
#[derive(Debug, Clone, Serialize)]
pub struct Target {
    /// Version the build has now.
    pub installed: Option<String>,
    pub up_to_date: bool,
    /// Why installing would be pointless or wrong. None means it can go ahead.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LibraryStatus {
    #[serde(flatten)]
    pub library: Library,
    /// All files are in the app's store and match their pinned hashes.
    pub downloaded: bool,
    pub bytes: u64,
    pub target: Option<Target>,
}

pub fn shelf_dir(l: &Library) -> PathBuf {
    app_data_root().join("libraries").join(format!("{}-{}", l.id, l.version))
}

fn shelf_is_good(l: &Library) -> bool {
    let dir = shelf_dir(l);
    l.files.iter().all(|f| sha256_file(&dir.join(f.name)).is_ok_and(|h| h.eq_ignore_ascii_case(f.sha256)))
}

fn find(id: &str) -> Result<Library> {
    catalog().into_iter().find(|l| l.id == id).context("unknown library")
}

/// Beside the copy the build already has, or in the standard folder.
fn destination(l: &Library, build: &DetectedBuild, name: &str) -> PathBuf {
    let existing = build.components.iter().find(|c| c.path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    existing.map(|c| c.path.clone()).unwrap_or_else(|| build.bin_dir.join(l.folder).join(name))
}

/// Variables builds use to find a library whose file name they never spell out.
fn variables(id: &str) -> &'static [&'static str] {
    match id {
        "dlss" => &["LARP_DLSS_PATH", "DARNER_DLSS_PATH"],
        "streamline" => &["LARP_STREAMLINE_DIR", "DARNER_STREAMLINE_DIR"],
        "fsr" => &["LARP_FSR_PATH", "DARNER_FIDELITYFX_DIR"],
        "xess" => &["LARP_XESS_PATH"],
        "mfg" => &["LARP_MFG_UNLOCKER", "DARNER_MFG_UNLOCKER"],
        _ => &[],
    }
}

fn target(l: &Library, build: &DetectedBuild, vendor: Option<&str>) -> Target {
    let main = l.files.iter().find(|f| f.name.ends_with(".dll")).expect("every library has a DLL").name;
    let path = destination(l, build, main);
    let installed = path.is_file().then(|| read_pe_version_strings(&path).1.unwrap_or_else(|| "unknown version".into()));
    let dlls = || l.files.iter().filter(|f| f.name.ends_with(".dll"));
    let up_to_date = dlls().all(|f| sha256_file(&destination(l, build, f.name)).is_ok_and(|h| h.eq_ignore_ascii_case(f.sha256)));
    let named = || variables(l.id).iter().any(|v| build.reads(v)) || read_exe(&build.exe_path).is_some_and(|i| dlls().any(|f| i.contains(f.name)));
    let blocked = if vendor.is_some_and(|v| !l.vendors.is_empty() && !l.vendors.contains(&v)) {
        Some(format!("{} only works on {} cards.", l.label, l.vendors.join(" or ").to_uppercase()))
    } else if installed.is_none() && !named() {
        Some(format!("{} never mentions this library, so adding it would do nothing.", build.name))
    } else {
        None
    };
    Target { installed, up_to_date, blocked }
}

pub fn status(build: Option<&DetectedBuild>, vendor: Option<&str>) -> Vec<LibraryStatus> {
    catalog()
        .into_iter()
        .map(|library| {
            let dir = shelf_dir(&library);
            LibraryStatus {
                downloaded: shelf_is_good(&library),
                bytes: library.files.iter().filter_map(|f| std::fs::metadata(dir.join(f.name)).ok()).map(|m| m.len()).sum(),
                target: build.map(|b| target(&library, b, vendor)),
                library,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Signature {
    pub valid: bool,
    pub signer: Option<String>,
}

/// Asks Windows who signed a file. The path travels in an environment variable, so its text is never run as a script.
pub fn signature(path: &Path) -> Result<Signature> {
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:VITWEAKS_CHECK; $s.Status.ToString(); \
                  if ($s.SignerCertificate) { $s.SignerCertificate.GetNameInfo('SimpleName', $false) }";
    let out = quiet("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("VITWEAKS_CHECK", path)
        // Started under PowerShell 7, this would inherit its module folders, and Windows PowerShell cannot load those.
        .env_remove("PSModulePath")
        .output()
        .context("could not ask Windows to check the signature")?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines().map(str::trim);
    let state = lines.next().unwrap_or_default();
    if state.is_empty() {
        bail!("Windows could not check the signature of {}", path.display());
    }
    Ok(Signature { valid: state == "Valid", signer: lines.next().filter(|s| !s.is_empty()).map(str::to_string) })
}

fn check_bytes(name: &str, bytes: &[u8], sha256: &str) -> Result<()> {
    if !sha256_bytes(bytes).eq_ignore_ascii_case(sha256) {
        bail!("{name} does not match its expected SHA-256, so it was thrown away");
    }
    Ok(())
}

/// Downloads one library into the app's own store. Nothing is installed into a build here.
pub async fn download(client: &Client, id: &str, mut progress: impl FnMut(u64, Option<u64>)) -> Result<()> {
    let l = find(id)?;
    let mut files: Vec<(&'static str, Vec<u8>)> = Vec::new();
    match &l.source {
        Source::Zip { url, sha256 } => {
            let Fetched::Body { bytes, .. } = client.get(url, None, 900 * MB, &mut progress).await? else {
                bail!("the server sent nothing")
            };
            check_bytes("The archive", &bytes, sha256)?;
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("the archive could not be read")?;
            for f in &l.files {
                // Only the files named in the catalog are read, by exact name; nothing else is unpacked.
                let mut out = Vec::new();
                let entry = zip.by_name(f.source).with_context(|| format!("{} is missing from the archive", f.name))?;
                entry.take(300 * MB).read_to_end(&mut out)?;
                files.push((f.name, out));
            }
        }
        Source::Files { base } => {
            let mut before = 0;
            for f in &l.files {
                let got = client.get(&format!("{base}/{}", f.source), None, 300 * MB, |n, _| progress(before + n, None)).await?;
                let Fetched::Body { bytes, .. } = got else { bail!("the server sent nothing") };
                before += bytes.len() as u64;
                files.push((f.name, bytes));
            }
        }
    }
    for (f, (name, bytes)) in l.files.iter().zip(&files) {
        check_bytes(name, bytes, f.sha256)?;
    }
    // Check signatures in a staging folder, so a bad file never sits where it could be installed from.
    let dir = shelf_dir(&l);
    let staging = dir.with_extension("checking");
    let result = (|| -> Result<()> {
        for (name, bytes) in &files {
            write_atomic(&staging.join(name), bytes)?;
            if let (Some(want), true) = (l.signer, name.ends_with(".dll")) {
                let s = signature(&staging.join(name))?;
                if !s.valid || !s.signer.as_deref().is_some_and(|n| n.starts_with(want)) {
                    bail!("{name} is not signed by {want}, so it was thrown away");
                }
            }
        }
        for (name, bytes) in &files {
            write_atomic(&dir.join(name), bytes)?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// The exact file changes an install would make.
pub fn plan_install(id: &str, build: &DetectedBuild, vendor: Option<&str>) -> Result<(Library, Vec<Change>)> {
    let l = find(id)?;
    if let Some(why) = target(&l, build, vendor).blocked {
        bail!(why);
    }
    if !shelf_is_good(&l) {
        bail!("{} has not been downloaded yet, or its files were changed since. Download it again.", l.label);
    }
    let dir = shelf_dir(&l);
    let changes = l
        .files
        .iter()
        .map(|f| Change {
            path: destination(&l, build, f.name),
            content: Content::File { source: dir.join(f.name), sha256: f.sha256.into() },
        })
        .collect();
    Ok((l, changes))
}

/// A DLL the user picked themselves.
#[derive(Debug, Clone, Serialize)]
pub struct OwnFile {
    pub path: PathBuf,
    pub name: String,
    pub version: Option<String>,
    pub signature: Signature,
    pub sha256: String,
    pub destination: PathBuf,
}

/// Accepts only names the catalog knows, so nothing arbitrary can be dropped beside a build.
pub fn inspect_own_file(path: &Path, build: &DetectedBuild) -> Result<OwnFile> {
    let name = path.file_name().context("not a file")?.to_string_lossy().to_string();
    let libraries = catalog();
    let (l, f) = libraries
        .iter()
        .flat_map(|l| l.files.iter().map(move |f| (l, f)))
        .find(|(_, f)| f.name.eq_ignore_ascii_case(&name) && f.name.ends_with(".dll"))
        .with_context(|| format!("{name} is not an upscaling or frame generation library VI Tweaks knows"))?;
    let mut head = [0u8; 2];
    std::fs::File::open(path)?.read_exact(&mut head).context("the file is empty")?;
    if &head != b"MZ" {
        bail!("{name} is not a Windows library");
    }
    Ok(OwnFile {
        path: path.to_path_buf(),
        version: read_pe_version_strings(path).1,
        signature: signature(path)?,
        sha256: sha256_file(path)?,
        destination: destination(l, build, f.name),
        name: f.name.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use vi_core::transaction::Store;

    fn build(dir: &Path, exe: &[u8]) -> DetectedBuild {
        std::fs::write(dir.join("vodka.exe"), exe).unwrap();
        vi_core::discovery::inspect_runner_exe(&dir.join("vodka.exe"), None).unwrap()
    }

    #[test]
    fn refuses_libraries_the_build_never_mentions() {
        let d = tempdir().unwrap();
        let b = build(d.path(), b"MZ nvngx_dlss.dll");
        let l = find("dlss").unwrap();
        assert!(target(&l, &b, Some("nvidia")).blocked.is_none());
        assert!(target(&l, &b, Some("amd")).blocked.unwrap().contains("NVIDIA"));
        let x = target(&find("xess").unwrap(), &b, Some("nvidia"));
        assert!(x.blocked.unwrap().contains("never mentions"));
    }

    #[test]
    fn libraries_found_through_a_variable_can_be_installed() {
        let d = tempdir().unwrap();
        let b = build(d.path(), b"MZ LARP_DLSS_PATH nvngx_dlssd.dll LARP_MFG_UNLOCKER ");
        for (id, open) in [("dlss", true), ("dlss-rr", true), ("mfg", true), ("streamline", false), ("fsr", false)] {
            assert_eq!(target(&find(id).unwrap(), &b, Some("nvidia")).blocked.is_none(), open, "{id}");
        }
    }

    #[test]
    fn own_files_must_be_known_windows_libraries() {
        let d = tempdir().unwrap();
        let b = build(d.path(), b"MZ");
        std::fs::write(d.path().join("evil.dll"), b"MZ").unwrap();
        assert!(inspect_own_file(&d.path().join("evil.dll"), &b).is_err());
        std::fs::write(d.path().join("libxess.dll"), b"#!").unwrap();
        assert!(inspect_own_file(&d.path().join("libxess.dll"), &b).is_err());
        std::fs::write(d.path().join("libxess.dll"), b"MZ not really").unwrap();
        let own = inspect_own_file(&d.path().join("libxess.dll"), &b).unwrap();
        assert!(!own.signature.valid);
        assert!(own.destination.ends_with("xess/libxess.dll"));
    }

    #[test]
    fn windows_signatures_are_read() {
        let s = signature(Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")).unwrap();
        assert!(s.valid && s.signer.unwrap().contains("Microsoft"));
    }

    /// Needs the internet: `cargo test -p vi-runtimes -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn real_download_installs_and_undoes() {
        let d = tempdir().unwrap();
        std::env::set_var("VITWEAKS_HOME", d.path().join("home"));
        let root = d.path().join("build");
        std::fs::create_dir_all(root.join("xess")).unwrap();
        std::fs::write(root.join("xess/libxess.dll"), b"OLD").unwrap();
        let b = build(&root, b"MZ");
        assert!(plan_install("xess", &b, None).is_err(), "not downloaded yet");
        download(&Client::new().unwrap(), "xess", |_, _| {}).await.unwrap();
        let (l, changes) = plan_install("xess", &b, None).unwrap();
        let store = Store::new(d.path().join("changes"));
        let r = store.apply(&b.id, l.label, &b.writable_roots(), changes).unwrap().unwrap();
        assert!(target(&l, &b, None).up_to_date);
        store.undo(&r.id, false).unwrap();
        assert_eq!(std::fs::read(root.join("xess/libxess.dll")).unwrap(), b"OLD");
        assert!(!root.join("xess/libxell.dll").exists());
    }
}
