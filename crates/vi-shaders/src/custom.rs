//! Shaders the user writes themselves, compiled on this PC and placed in a build's `shader-replace` folder.
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use vi_core::process::quiet;
use vi_core::transaction::{sha256_file, Change, Content};
use vi_core::{app_data_root, DetectedBuild};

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
    let Some(dxc) = find_dxc() else {
        bail!("The Windows SDK shader compiler (dxc.exe) is not installed, so shaders cannot be compiled here.");
    };
    std::fs::create_dir_all(from)?;
    std::fs::create_dir_all(out_dir)?;
    let mut report = CompileReport { compiler: Some(dxc.clone()), ..Default::default() };
    let mut files: Vec<PathBuf> = std::fs::read_dir(from)?.flatten().map(|e| e.path()).collect();
    files.sort();
    for source in files.into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("hlsl"))) {
        let file = source.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let parts: Vec<&str> = file.split('.').collect();
        let named = parts.len() == 3 && parts[0].len() == 16 && parts[0].chars().all(|c| c.is_ascii_hexdigit());
        let Some(target) = parts.get(1).filter(|_| named).and_then(|s| profile(s)) else {
            report.errors.push(format!("{file}: the name must be <16 hex digits>.<pixel|compute|vertex|mesh>.hlsl"));
            continue;
        };
        let name = format!("{}.{}", parts[0], parts[1]);
        let output = out_dir.join(format!("{name}.dxil"));
        match compile(&dxc, &source, target, &output) {
            Ok(bytes) => report.compiled.push(CompiledShader { name, source, output, bytes }),
            Err(e) => report.errors.push(format!("{file}: {e:#}")),
        }
    }
    Ok(report)
}

fn compile(dxc: &Path, source: &Path, target: &str, output: &Path) -> Result<u64> {
    let _ = std::fs::remove_file(output);
    let run = quiet(dxc)
        .args(["-T", target, "-E", "main", "-Qstrip_reflect", "-Qstrip_debug", "-Fo"])
        .arg(output)
        .arg(source)
        .output()
        .context("the compiler could not be started")?;
    if !run.status.success() {
        bail!("{}", String::from_utf8_lossy(&run.stderr).trim());
    }
    let bytes = std::fs::read(output)?;
    if let Err(e) = validate_dxil_container(&bytes) {
        let _ = std::fs::remove_file(output);
        return Err(e);
    }
    Ok(bytes.len() as u64)
}

/// The file changes that would put compiled shaders into a build.
pub fn plan_deploy(build: &DetectedBuild, compiled: &[CompiledShader]) -> Result<Vec<Change>> {
    let folder = build
        .paths
        .shader_replace
        .as_ref()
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
}
