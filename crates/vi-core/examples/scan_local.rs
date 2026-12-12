use vi_core::{discover_workspace, probe_hardware};

fn main() -> anyhow::Result<()> {
    let hw = probe_hardware()?;
    println!("=== HARDWARE ===");
    println!("RAM: {} MB (Commit Limit: {} MB), Cores: {}", hw.system_ram_mb, hw.commit_limit_mb, hw.logical_cores);
    for g in &hw.gpus {
        println!(
            "GPU[{}] {} | Vendor={:?} | VRAM={} MB ({:?}) | DX12.2={} Mesh={} DXR1.1={} Rec={}",
            g.index, g.name, g.vendor, g.dedicated_vram_mb, g.vram_tier,
            g.supports_dx12_2, g.supports_mesh_shaders, g.supports_dxr_1_1, g.recommended_adapter
        );
    }
    for d in &hw.displays {
        println!(
            "Display[{}] {} {}x{} @ {}Hz | HDR={} (Min={} Max={} nits)",
            d.index, d.device_name, d.width, d.height, d.refresh_hz, d.hdr_active, d.min_luminance_nits, d.max_luminance_nits
        );
    }

    let rep = discover_workspace(&[]);
    println!("\n=== DISCOVERED GAMES ({}) ===", rep.games.len());
    for g in &rep.games {
        println!(
            "Game: {} | Exe={} ({} bytes) | Config={} Pack={} TTDB={} RPF={} Issues={}",
            g.game_dir.display(), g.game_exe.display(), g.exe_size_bytes,
            g.has_microsoft_config, g.has_pack_dir, g.has_ttdb_graphics, g.rpf_count, g.issues.len()
        );
    }
    println!("\n=== DISCOVERED RUNNERS ({}) ===", rep.builds.len());
    for b in &rep.builds {
        println!(
            "[{}] {} ({:?}) | Exe={} | ShaderReplace={} Preload={} | DLSS={} FSR={} XeSS={} Opti={} MFG={}",
            b.id, b.name, b.family, b.exe_path.display(),
            b.supports_shader_replace, b.supports_native_preload,
            b.has_dlss, b.has_fsr, b.has_xess, b.has_optiscaler, b.has_mfg_unlocker
        );
    }
    Ok(())
}
