//! Puts the native hook beside the app when it has been built.
use std::path::{Path, PathBuf};

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let hook = root.join("native/build/Release/VITweaksHook.asi");
    println!("cargo:rerun-if-changed={}", hook.display());
    // OUT_DIR is <target>/<profile>/build/<name>/out.
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    if let (true, Some(dir)) = (hook.is_file(), out.ancestors().nth(3).map(Path::to_path_buf)) {
        if let Err(e) = std::fs::copy(&hook, dir.join("VITweaksHook.asi")) {
            println!("cargo:warning=the hook was not copied beside the app: {e}");
        }
    }
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("the app's resources could not be built");
}
