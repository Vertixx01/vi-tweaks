use std::path::PathBuf;

fn main() {
    stage_native_artifacts();
    tauri_build::build();
}

/// Copies compiled native hook artifacts (`VITweaksHook.asi`, `VITweaksHDR.addon64`)
/// next to the compiled `vi-tweaks.exe` when present in `../native/build/`.
fn stage_native_artifacts() {
    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => return,
    };
    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => return,
    };

    // OUT_DIR is `<target>/<profile>/build/<pkg-hash>/out`; walk up 3 levels to `<target>/<profile>`.
    let Some(profile_dir) = out_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
    else {
        return;
    };

    let Some(ws_root) = manifest_dir.parent() else {
        return;
    };

    let search_dirs = [
        ws_root.join("native").join("build").join("Release"),
        ws_root.join("native").join("build").join("Debug"),
    ];

    for name in ["VITweaksHook.asi", "VITweaksHDR.addon64"] {
        for dir in &search_dirs {
            let src = dir.join(name);
            println!("cargo:rerun-if-changed={}", src.display());
            if src.is_file() {
                let dst = profile_dir.join(name);
                if let Err(err) = std::fs::copy(&src, &dst) {
                    println!(
                        "cargo:warning=Failed to stage {} to {}: {}",
                        src.display(),
                        dst.display(),
                        err
                    );
                }
                break;
            }
        }
    }
}
