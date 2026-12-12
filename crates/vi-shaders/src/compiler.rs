use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use vi_core::{app_data_root, DetectedBuild};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledShaderInfo {
    pub file_name: String,
    pub hash_hex: String,
    pub stage: String,
    pub size_bytes: usize,
    pub blake3_hex: String,
    pub fnv1a64_hex: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderCompileResult {
    pub dxc_path: PathBuf,
    pub compiled: Vec<CompiledShaderInfo>,
    pub errors: Vec<String>,
    pub overlay_dir: PathBuf,
}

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
    if let Ok(out) = Command::new("where.exe").arg("dxc.exe").output() {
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

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Validates a DXIL container against larp/vodka/darner's replacement shader contract:
/// must start with DXBC container header and must NOT contain an embedded RTS0 root signature.
pub fn validate_dxil_container(data: &[u8]) -> Result<()> {
    if data.len() < 32 {
        anyhow::bail!("DXIL container too small ({} bytes)", data.len());
    }
    if &data[0..4] != b"DXBC" {
        anyhow::bail!("Invalid DXBC/DXIL container FourCC header");
    }
    let part_count = u32::from_le_bytes(data[28..32].try_into().unwrap()) as usize;
    let table_end = 32 + part_count * 4;
    if data.len() < table_end {
        anyhow::bail!("Truncated DXBC part offset table");
    }
    let mut has_dxil = false;
    for i in 0..part_count {
        let off = u32::from_le_bytes(data[32 + i * 4..36 + i * 4].try_into().unwrap()) as usize;
        if off + 8 > data.len() {
            anyhow::bail!("DXBC part {i} offset out of bounds");
        }
        let fourcc = &data[off..off + 4];
        if fourcc == b"RTS0" {
            anyhow::bail!("Container carries an embedded [RootSignature] (RTS0), which runners refuse");
        }
        if fourcc == b"DXIL" {
            has_dxil = true;
        }
    }
    if !has_dxil {
        anyhow::bail!("Container has no DXIL part");
    }
    Ok(())
}

fn stage_to_profile(stage: &str) -> Result<&'static str> {
    match stage {
        "pixel" => Ok("ps_6_6"),
        "compute" => Ok("cs_6_6"),
        "vertex" => Ok("vs_6_6"),
        "mesh" => Ok("ms_6_6"),
        other => anyhow::bail!("Unsupported shader stage '{other}'"),
    }
}

pub fn compile_hlsl_file(
    dxc: &Path,
    hlsl_path: &Path,
    stage: &str,
    out_dxil: &Path,
) -> Result<CompiledShaderInfo> {
    let profile = stage_to_profile(stage)?;
    if let Some(parent) = out_dxil.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let output = Command::new(dxc)
        .args([
            "-T",
            profile,
            "-E",
            "main",
            "-Qstrip_reflect",
            "-Qstrip_debug",
            "-Fo",
        ])
        .arg(out_dxil)
        .arg(hlsl_path)
        .output()
        .with_context(|| format!("Failed executing dxc at {}", dxc.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("dxc compilation failed for {}: {stderr}", hlsl_path.display());
    }

    let bytes = std::fs::read(out_dxil)?;
    validate_dxil_container(&bytes)?;
    let blake = blake3::hash(&bytes).to_hex().to_string();
    let fnv = format!("0x{:016X}", fnv1a64(&bytes));
    let fname = out_dxil
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let hash_hex = fname.split('.').next().unwrap_or("").to_string();

    Ok(CompiledShaderInfo {
        file_name: fname,
        hash_hex,
        stage: stage.to_string(),
        size_bytes: bytes.len(),
        blake3_hex: blake,
        fnv1a64_hex: fnv,
        path: out_dxil.to_path_buf(),
    })
}

pub fn custom_shaders_source_dir() -> PathBuf {
    app_data_root().join("custom_shaders")
}

pub fn runtime_swap_dir() -> PathBuf {
    app_data_root().join("shaders").join("runtime_swap")
}

pub fn overlay_shader_dir_for_build(build_id: &str) -> PathBuf {
    app_data_root().join("overlays").join(build_id).join("shader-replace")
}

/// Builds a non-destructive `shader-replace` overlay combining the build's native DXIL files
/// with any user-authored custom HLSL shaders compiled via `dxc.exe`, and stages runtime swap DXILs.
pub fn sync_custom_shaders_and_overlay(build: &DetectedBuild) -> Result<ShaderCompileResult> {
    let custom_dir = custom_shaders_source_dir();
    std::fs::create_dir_all(&custom_dir)?;
    let swap_dir = runtime_swap_dir();
    std::fs::create_dir_all(&swap_dir)?;

    let overlay_dir = overlay_shader_dir_for_build(&build.id);
    if overlay_dir.exists() {
        let _ = std::fs::remove_dir_all(&overlay_dir);
    }
    std::fs::create_dir_all(&overlay_dir)?;

    // Copy build's existing shader-replace contents non-destructively into overlay
    if let Some(ref src_sr) = build.shader_replace_dir {
        if src_sr.is_dir() {
            for entry in std::fs::read_dir(src_sr)?.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name() {
                        let _ = std::fs::copy(&p, overlay_dir.join(name));
                    }
                }
            }
        }
    }

    let Some(dxc) = find_dxc() else {
        return Ok(ShaderCompileResult {
            dxc_path: PathBuf::new(),
            compiled: Vec::new(),
            errors: vec!["dxc.exe not found in Windows SDK; custom HLSL compilation skipped.".into()],
            overlay_dir,
        });
    };

    let mut compiled = Vec::new();
    let mut errors = Vec::new();

    for entry in WalkDir::new(&custom_dir).max_depth(2).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path();
        let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let parts: Vec<&str> = fname.split('.').collect();
        if parts.len() == 3 && parts[2].eq_ignore_ascii_case("hlsl") {
            let hash_hex = parts[0];
            let stage = parts[1].to_ascii_lowercase();
            let valid_hash = hash_hex.len() == 16 && hash_hex.chars().all(|c| c.is_ascii_hexdigit());
            if !valid_hash {
                errors.push(format!("{fname}: expected <16-hex-hash>.<stage>.hlsl"));
                continue;
            }
            let out_name = format!("{hash_hex}.{stage}.dxil");
            let out_overlay = overlay_dir.join(&out_name);
            match compile_hlsl_file(&dxc, p, &stage, &out_overlay) {
                Ok(info) => {
                    let _ = std::fs::copy(&out_overlay, swap_dir.join(&out_name));
                    // Copy companion .views / .interface if supplied
                    for ext in ["views", "interface"] {
                        let comp = p.with_file_name(format!("{hash_hex}.{stage}.{ext}"));
                        if comp.is_file() {
                            let _ = std::fs::copy(&comp, overlay_dir.join(format!("{hash_hex}.{stage}.{ext}")));
                        }
                    }
                    compiled.push(info);
                }
                Err(e) => errors.push(e.to_string()),
            }
        }
    }

    Ok(ShaderCompileResult {
        dxc_path: dxc,
        compiled,
        errors,
        overlay_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn validates_real_dxc_compile_if_sdk_present() {
        let Some(dxc) = find_dxc() else {
            return;
        };
        let dir = tempdir().unwrap();
        let hlsl = dir.path().join("0000000000000001.pixel.hlsl");
        let dxil = dir.path().join("0000000000000001.pixel.dxil");
        std::fs::write(
            &hlsl,
            "float4 main(float4 pos : SV_Position) : SV_Target0 { return float4(1, 0.5, 0.25, 1); }",
        )
        .unwrap();

        let info = compile_hlsl_file(&dxc, &hlsl, "pixel", &dxil).expect("dxc should compile valid ps_6_6");
        assert!(info.size_bytes > 64);
        assert_eq!(info.stage, "pixel");
    }

    #[test]
    fn rejects_container_with_rts0_root_signature() {
        let Some(dxc) = find_dxc() else {
            return;
        };
        let dir = tempdir().unwrap();
        let hlsl = dir.path().join("bad.pixel.hlsl");
        let dxil = dir.path().join("bad.pixel.dxil");
        std::fs::write(
            &hlsl,
            "[RootSignature(\"RootFlags(0)\")] float4 main(float4 pos : SV_Position) : SV_Target0 { return float4(1,1,1,1); }",
        )
        .unwrap();
        let err = compile_hlsl_file(&dxc, &hlsl, "pixel", &dxil).unwrap_err();
        assert!(err.to_string().contains("RTS0"));
    }
}
