//! Shaders the user writes themselves, compiled on this PC and placed in a build's `shader-replace` folder.
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use vi_core::process::quiet;
use vi_core::transaction::{sha256_file, Change, Content};
use vi_core::{app_data_root, DetectedBuild};

/// Shaders upstream retired due to known regressions (never compile or ship automatically).
const RETIRED: &[&str] = &[
    "adc5c689b0552cc2.mesh",
    "89a622617919c92a.mesh",
    "a6a6702e5c2a8ba9.mesh",
    "b7a81f5b96f4ca93.mesh",
    "64ea0f3428db6a24.pixel",
    "6539386abadf88c7.pixel",
    "43e24028d4a1faef.pixel",
    "43fc2af1f70920f1.pixel",
    "456f02b52910aabc.pixel",
    "2d0cace65bc05bb2.pixel",
    "e732a8b4bea4c0dd.vertex",
    "1d7b30217b395cd8.vertex",
    "23f70fe3863757dc.vertex",
    "25ebc92075b62822.vertex",
    "72c739b61097456d.vertex",
    "f841ad74ec6e7367.mesh",
    "5bd95fdec765c0d6.mesh",
    "6697dff15287e544.compute",
];

pub fn find_dxc() -> Option<PathBuf> {
    if let Some(env_dxc) = std::env::var_os("DXC") {
        let p = PathBuf::from(env_dxc);
        if p.is_file() {
            return Some(p);
        }
    }
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_root.is_dir() {
        let mut candidates: Vec<PathBuf> = std::fs::read_dir(kits_root)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("x64").join("dxc.exe"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        candidates.reverse();
        if let Some(newest) = candidates.into_iter().next() {
            return Some(newest);
        }
    }
    if let Ok(out) = quiet("where.exe").arg("dxc.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Validates a DXIL container against what the builds accept:
/// must start with DXBC container header and must NOT contain an embedded RTS0 root signature.
pub fn validate_dxil_container(data: &[u8]) -> Result<()> {
    if data.len() < 32 {
        bail!("DXIL container too small ({} bytes)", data.len());
    }
    if &data[0..4] != b"DXBC" {
        bail!("Invalid DXBC/DXIL container FourCC header");
    }
    let part_count = u32::from_le_bytes(data[28..32].try_into().unwrap()) as usize;
    let table_end = 32 + part_count * 4;
    if data.len() < table_end {
        bail!("Truncated DXBC part offset table");
    }
    let mut has_dxil = false;
    for i in 0..part_count {
        let off = u32::from_le_bytes(data[32 + i * 4..36 + i * 4].try_into().unwrap()) as usize;
        if off + 8 > data.len() {
            bail!("DXBC part {i} offset out of bounds");
        }
        let fourcc = &data[off..off + 4];
        if fourcc == b"RTS0" {
            bail!("Container carries an embedded [RootSignature] (RTS0), which runners refuse");
        }
        if fourcc == b"DXIL" {
            has_dxil = true;
        }
    }
    if !has_dxil {
        bail!("Container has no DXIL part");
    }
    Ok(())
}

fn profile(stage: &str) -> Option<&'static str> {
    Some(match stage {
        "pixel" => "ps_6_6",
        "compute" => "cs_6_6",
        "vertex" => "vs_6_6",
        "mesh" => "ms_6_6",
        _ => return None,
    })
}

pub fn custom_dir() -> PathBuf {
    app_data_root().join("custom_shaders")
}

pub fn bundled_cache_dir() -> PathBuf {
    app_data_root().join("cache").join("bundled-shaders")
}

/// Resolves VI Tweaks' ported HLSL replacement shader directory (`shaders/replace`).
pub fn bundled_replace_dir(resource_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(res) = resource_dir {
        candidates.push(res.join("shaders").join("replace"));
        candidates.push(res.join("_up_").join("shaders").join("replace"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("shaders").join("replace"));
            candidates.push(dir.join("resources").join("shaders").join("replace"));
        }
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("shaders").join("replace"));
    candidates.into_iter().find(|p| p.is_dir())
}

#[derive(Debug, Clone, Serialize)]
pub struct ShaderPackEntry {
    pub name: String,
    pub stage: String,
    pub source_bytes: u64,
    pub compiled_bytes: Option<u64>,
    pub has_views: bool,
    pub has_interface: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShaderPackInfo {
    pub available: bool,
    pub compiler: Option<PathBuf>,
    pub hlsl_count: usize,
    pub views_count: usize,
    pub interface_count: usize,
    pub include_count: usize,
    pub compiled_count: usize,
    pub source_bytes: u64,
    pub retired_excluded: usize,
    pub entries: Vec<ShaderPackEntry>,
}

fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn newest_include(dir: &Path) -> Option<SystemTime> {
    let mut newest = None;
    for entry in std::fs::read_dir(dir).ok().into_iter().flatten().flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("hlsli") || e.eq_ignore_ascii_case("h")) {
            newest = newest.max(modified_time(&p));
        }
    }
    newest
}

fn valid_cached_dxil(source: &Path, output: &Path, include_time: Option<SystemTime>) -> Option<u64> {
    let made = modified_time(output)?;
    let src_time = modified_time(source)?;
    if made < src_time || include_time.is_some_and(|inc| made < inc) {
        return None;
    }
    let bytes = std::fs::read(output).ok()?;
    validate_dxil_container(&bytes).ok()?;
    Some(bytes.len() as u64)
}

/// Inspects a replacement-shader pack (`shaders/replace` or `custom_shaders`) without invoking `dxc.exe`.
pub fn pack_info(from: &Path, out_dir: &Path) -> Result<ShaderPackInfo> {
    let include_time = newest_include(from);
    let mut entries_raw: Vec<PathBuf> = std::fs::read_dir(from)?.flatten().map(|e| e.path()).collect();
    entries_raw.sort();
    let include_count = entries_raw
        .iter()
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("hlsli") || e.eq_ignore_ascii_case("h")))
        .count();

    let mut entries = Vec::new();
    let mut views_set = BTreeSet::new();
    let mut iface_set = BTreeSet::new();
    let mut source_bytes = 0u64;
    let mut compiled_count = 0usize;

    for path in entries_raw {
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase) else {
            continue;
        };
        let file = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if ext == "views" {
            if let Some(stem) = file.strip_suffix(".views") {
                if !RETIRED.contains(&stem) {
                    views_set.insert(stem.to_string());
                }
            }
            continue;
        }
        if ext == "interface" {
            if let Some(stem) = file.strip_suffix(".interface") {
                if !RETIRED.contains(&stem) {
                    iface_set.insert(stem.to_string());
                }
            }
            continue;
        }
        if ext != "hlsl" {
            continue;
        }
        let parts: Vec<&str> = file.split('.').collect();
        let valid_name = parts.len() == 3 && parts[0].len() == 16 && parts[0].chars().all(|c| c.is_ascii_hexdigit()) && profile(parts[1]).is_some();
        if !valid_name {
            continue;
        }
        let name = format!("{}.{}", parts[0], parts[1]);
        if RETIRED.contains(&name.as_str()) {
            continue;
        }
        let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        source_bytes += bytes;
        let out = out_dir.join(format!("{name}.dxil"));
        let compiled_bytes = valid_cached_dxil(&path, &out, include_time);
        if compiled_bytes.is_some() {
            compiled_count += 1;
        }
        let has_views = path.with_file_name(format!("{name}.views")).is_file();
        let has_interface = path.with_file_name(format!("{name}.interface")).is_file();
        entries.push(ShaderPackEntry {
            name,
            stage: parts[1].to_string(),
            source_bytes: bytes,
            compiled_bytes,
            has_views,
            has_interface,
        });
    }

    Ok(ShaderPackInfo {
        available: true,
        compiler: find_dxc(),
        hlsl_count: entries.len(),
        views_count: views_set.len(),
        interface_count: iface_set.len(),
        include_count,
        compiled_count,
        source_bytes,
        retired_excluded: RETIRED.len(),
        entries,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct CompiledShader {
    /// `<16 hex digits>.<stage>`
    pub name: String,
    pub source: PathBuf,
    pub output: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CompileReport {
    pub compiler: Option<PathBuf>,
    pub compiled: Vec<CompiledShader>,
    pub errors: Vec<String>,
}

/// Compiles every `<hash>.<stage>.hlsl` in `from`.
pub fn compile_all(from: &Path, out_dir: &Path) -> Result<CompileReport> {
    compile_all_with_progress(from, out_dir, |_, _| {})
}

/// Compiles every active `<hash>.<stage>.hlsl` in `from` using DXC SM 6.6 (-HV 2021 -O3),
/// reusing validated `.dxil` outputs that are still newer than their source and `.hlsli` headers.
pub fn compile_all_with_progress(from: &Path, out_dir: &Path, progress: impl FnMut(u64, u64) + Send) -> Result<CompileReport> {
    compile_all_cancellable(from, out_dir, None, progress)
}

/// Same as `compile_all_with_progress`, stopping before starting new shader compilations when `cancel` is raised.
pub fn compile_all_cancellable(
    from: &Path,
    out_dir: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    mut progress: impl FnMut(u64, u64) + Send,
) -> Result<CompileReport> {
    let Some(dxc) = find_dxc() else {
        bail!("The Windows SDK shader compiler (dxc.exe) is not installed, so shaders cannot be compiled here.");
    };
    std::fs::create_dir_all(from)?;
    std::fs::create_dir_all(out_dir)?;
    let include_time = newest_include(from);
    let mut files: Vec<PathBuf> = std::fs::read_dir(from)?.flatten().map(|e| e.path()).collect();
    files.sort();

    struct Job {
        file: String,
        name: String,
        target: &'static str,
        source: PathBuf,
        output: PathBuf,
    }
    let mut report = CompileReport { compiler: Some(dxc.clone()), ..Default::default() };
    let mut jobs = Vec::new();
    for source in files.into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("hlsl"))) {
        let file = source.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let parts: Vec<&str> = file.split('.').collect();
        let named = parts.len() == 3 && parts[0].len() == 16 && parts[0].chars().all(|c| c.is_ascii_hexdigit());
        let Some(target) = parts.get(1).filter(|_| named).and_then(|s| profile(s)) else {
            report.errors.push(format!("{file}: the name must be <16 hex digits>.<pixel|compute|vertex|mesh>.hlsl"));
            continue;
        };
        let name = format!("{}.{}", parts[0], parts[1]);
        if RETIRED.contains(&name.as_str()) {
            continue;
        }
        let output = out_dir.join(format!("{name}.dxil"));
        if let Some(bytes) = valid_cached_dxil(&source, &output, include_time) {
            report.compiled.push(CompiledShader { name, source, output, bytes });
        } else {
            jobs.push(Job { file, name, target, source, output });
        }
    }

    let total = (report.compiled.len() + jobs.len()) as u64;
    let done = AtomicU64::new(report.compiled.len() as u64);
    progress(done.load(Ordering::Relaxed), total);

    if !jobs.is_empty() {
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4).min(jobs.len());
        let queue = std::sync::Mutex::new(jobs.into_iter());
        let out_compiled = std::sync::Mutex::new(Vec::new());
        let out_errors = std::sync::Mutex::new(Vec::new());
        let progress_lock = std::sync::Mutex::new(&mut progress);
        std::thread::scope(|scope| {
            let run_worker = || loop {
                if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                    break;
                }
                let job = queue.lock().unwrap_or_else(|e| e.into_inner()).next();
                let Some(job) = job else { break };
                match compile(&dxc, from, &job.source, job.target, &job.output) {
                    Ok(bytes) => out_compiled.lock().unwrap_or_else(|e| e.into_inner()).push(CompiledShader {
                        name: job.name,
                        source: job.source,
                        output: job.output,
                        bytes,
                    }),
                    Err(e) => out_errors.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{}: {e:#}", job.file)),
                }
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if let Ok(mut cb) = progress_lock.lock() {
                    cb(n, total);
                }
            };
            let handles: Vec<_> = (1..workers).map(|_| scope.spawn(run_worker)).collect();
            run_worker();
            for h in handles {
                let _ = h.join();
            }
        });
        report.compiled.extend(out_compiled.into_inner().unwrap_or_default());
        report.errors.extend(out_errors.into_inner().unwrap_or_default());
    }
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Shader compilation was cancelled.");
    }
    report.compiled.sort_by(|a, b| a.name.cmp(&b.name));
    report.errors.sort();
    Ok(report)
}

fn compile(dxc: &Path, include_dir: &Path, source: &Path, target: &str, output: &Path) -> Result<u64> {
    let part = output.with_extension("dxil.part");
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_file(output);
    let run = quiet(dxc)
        .args(["-nologo", "-T", target, "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect", "-Qstrip_debug", "-I"])
        .arg(include_dir)
        .arg("-Fo")
        .arg(&part)
        .arg(source)
        .output()
        .context("the compiler could not be started")?;
    if !run.status.success() {
        let _ = std::fs::remove_file(&part);
        bail!("{}", String::from_utf8_lossy(&run.stderr).trim());
    }
    let bytes = std::fs::read(&part)?;
    if let Err(e) = validate_dxil_container(&bytes) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, output)?;
    Ok(bytes.len() as u64)
}

/// The target `shader-replace` directory for a build, creating/resolving into `bin_dir`
/// when the build explicitly reads `LARP_SHADER_REPLACE` even if the folder does not yet exist.
pub fn replace_target_dir(build: &DetectedBuild) -> Option<PathBuf> {
    build.paths.shader_replace.clone().or_else(|| {
        build
            .reads("LARP_SHADER_REPLACE")
            .then(|| build.bin_dir.join("shader-replace"))
    })
}

/// The file changes that would put compiled shaders into a build.
pub fn plan_deploy(build: &DetectedBuild, compiled: &[CompiledShader]) -> Result<Vec<Change>> {
    let folder = replace_target_dir(build)
        .with_context(|| format!("{} has no shader-replace folder, so it does not load replacement shaders.", build.name))?;
    let mut changes = Vec::new();
    for c in compiled {
        changes.push(Change {
            path: folder.join(format!("{}.dxil", c.name)),
            content: Content::File { sha256: sha256_file(&c.output)?, source: c.output.clone() },
        });
        for extra in ["views", "interface"] {
            let side = c.source.with_file_name(format!("{}.{extra}", c.name));
            if side.is_file() {
                changes.push(Change {
                    path: folder.join(format!("{}.{extra}", c.name)),
                    content: Content::File { sha256: sha256_file(&side)?, source: side },
                });
            }
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn compiles_good_shaders_and_explains_bad_ones() {
        if find_dxc().is_none() {
            eprintln!("skipped: no dxc.exe on this PC");
            return;
        }
        let d = tempdir().unwrap();
        let body = "float4 main(float4 p : SV_Position) : SV_Target0 { return float4(1, 0.5, 0.25, 1); }";
        let put = |n: &str, t: &str| std::fs::write(d.path().join(n), t).unwrap();
        put("0000000000000001.pixel.hlsl", body);
        put("0000000000000002.pixel.hlsl", &format!("[RootSignature(\"RootFlags(0)\")] {body}"));
        put("0000000000000003.pixel.hlsl", "not a shader");
        put("wrong-name.hlsl", body);
        let r = compile_all(d.path(), &d.path().join("out")).unwrap();
        assert_eq!(r.compiled.len(), 1);
        assert_eq!(r.errors.len(), 3, "{:?}", r.errors);
        assert!(!d.path().join("out/0000000000000002.pixel.dxil").exists());

        std::fs::write(d.path().join("vodka.exe"), b"MZ").unwrap();
        let b = vi_core::discovery::inspect_runner_exe(&d.path().join("vodka.exe"), None).unwrap();
        assert!(plan_deploy(&b, &r.compiled).is_err(), "no shader-replace folder");
        std::fs::create_dir(d.path().join("shader-replace")).unwrap();
        let b = vi_core::discovery::inspect_runner_exe(&d.path().join("vodka.exe"), None).unwrap();
        assert_eq!(plan_deploy(&b, &r.compiled).unwrap().len(), 1);
    }

    #[test]
    fn truncated_containers_are_refused() {
        for bad in [&b""[..], b"DXBC", &[0u8; 40], b"DXBC____________________________\xff\xff\xff\xff"] {
            assert!(validate_dxil_container(bad).is_err());
        }
    }

    #[test]
    fn bundled_replace_pack_is_complete_and_clean() {
        let dir = bundled_replace_dir(None).expect("shaders/replace exists in workspace");
        let out = tempdir().unwrap();
        let info = pack_info(&dir, out.path()).unwrap();
        assert!(info.available);
        assert_eq!(info.hlsl_count, 94);
        assert_eq!(info.views_count, 64);
        assert_eq!(info.interface_count, 5);
        assert_eq!(info.include_count, 6);
        assert!(info.entries.iter().all(|e| !RETIRED.contains(&e.name.as_str())));
    }

    #[test]
    fn compiles_shaders_with_local_includes() {
        if find_dxc().is_none() {
            eprintln!("skipped: no dxc.exe on this PC");
            return;
        }
        let d = tempdir().unwrap();
        std::fs::write(d.path().join("inc.hlsli"), "float3 tint() { return float3(0.25, 0.5, 1.0); }\n").unwrap();
        std::fs::write(
            d.path().join("0000000000000009.pixel.hlsl"),
            "#include \"inc.hlsli\"\nfloat4 main(float4 p : SV_Position) : SV_Target0 { return float4(tint(), 1); }\n",
        )
        .unwrap();
        let out = d.path().join("out");
        let r = compile_all(d.path(), &out).unwrap();
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert_eq!(r.compiled.len(), 1);
        // Second call reuses the valid cached DXIL cleanly.
        let r2 = compile_all(d.path(), &out).unwrap();
        assert_eq!(r2.compiled.len(), 1);
    }
}
