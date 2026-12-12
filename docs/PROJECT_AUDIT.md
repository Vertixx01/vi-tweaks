# Project Audit — VI Tweaks (Pre-Transformation State on Disk)

Audited on: 2026-12-11 by inspecting every crate (`vi-core`, `vi-adapters`, `vi-shaders`, `vi-runtimes`, `vi-perf`), `src-tauri`, `native/`, and all frontend files (`src/App.tsx`, `src/styles/app.css`, `src/components/*.tsx`), and running `cargo test --workspace` (`18` tests passing across crates).

## Stack Evaluated

- **Desktop Shell:** Tauri v2 (`src-tauri/src/lib.rs`, 34 commands registered), React 19 + TypeScript + Vite (`src/`), custom frameless window (`decorations: false`).
- **Rust Backend:** `vi-core` (DXGI/D3D12 probe, discovery, config, shared-memory IPC, Win32 borderless manager), `vi-adapters` (INI preservation, launch plans, single-mode hardware profiles), `vi-shaders` (`dxc.exe` SM 6.6 overlay compiler, cache zip backup/clear, log inspector), `vi-runtimes` (SHA-256 + Authenticode runtime vault), `vi-perf` (SQLite benchmark DB, percentile tracker, PortWatch client).
- **Native D3D12 Hook:** `VITweaksHook.asi` + `VITweaksHDR.addon64` (`native/` C++20, MinHook + ImGui + DXIL shaders).

## Functionality Matrix (Current Implementation Before Transformation)

| Feature | UI | Backend | Functional | Required Work |
|---|---|---|---|---|
| Game detection | Build Manager + Overview select | `discovery.rs` walk + integrity check | Partial | Surface on revamped Overview; read PE version markers; parse `runners.json` cleanly |
| Build detection | Build Manager table | Folder/exe/file marker heuristics | Partial | Add PE metadata inspection, dynamic registry join, manual family/PortWatch confirmation UI |
| Borderless fullscreen | Builds Manager cards + toggle | `window_manager.rs` Win32 style strip + watch | Yes | Preserve engine; surface quick toggle cleanly on Overview & Build Manager |
| Color processing | Visual Studio + sliders | Shared-mem IPC to `VITweaksHook.asi` | Partial | Replace gradient div toy with pixel-accurate `<canvas>` LUT/grading + interactive split wipe |
| HDR | Sub-tab inside Visual Studio | IPC tonemap + DXGI G2084 check | Partial | Elevate to dedicated **HDR Studio** section; add scRGB/primaries probe + SVG tone-curve plot |
| Shader management | Shaders & Cache view | `dxc.exe` overlay, preload, backup+clear zip | Partial | Add GPU driver cache inspector (`NVIDIA DXCache`, `D3DSCache`, `AMD DxCache`) & diagnostics |
| DLSS integration | Sub-tab inside Optimize | SHA-256 + Authenticode vault + deploy | Yes (hidden) | Elevate **Upscaling & FG** to top-level nav; show live installed/missing stack summary |
| FSR integration | Sub-tab inside Optimize | Vault deploy + env/INI | Yes (hidden) | Same + Vodka-style contextual dimming (`when` + `offHint`) |
| Frame generation | Selects + switches | MFG-Unlocker + Streamline/OptiScaler deploy | Partial | Contextual incompatibility hints (FSR=2x, XeSS Intel-only >2x) & build validation |
| Performance monitoring | Charts + SQLite history | Hook shared-mem -> SQLite + CSV export | Partial | Add live **system & NVML GPU sensors** (CPU%, RAM used/total, GPU%, Temp°C, Power W, Clocks) |
| Mod management | Sub-tab inside Community | Full `mods.json` parser (`PortWatchModItem`) | Partial | Elevate **Mod Hub** to dedicated top-level section; improve cards, filtering & safety audit |
| Community database | Rankings + <=3 compare | Full `community.json` schema parser | Yes | Polish provenance banners, vendor/OS/RT comparisons, chart bars, and build-matching |
| Optimization center | Profile controls + prose | `recommend_profile` (`profiles.rs`) | Partial | Add **Performance / Balanced / Quality / Ultra Quality / Custom** modes + GPU arch/res logic + structured 6-field rationale per recommendation |
| Diagnostics & UX Shell | Settings sub-panel + Chrome | `cmd_run_diagnostics` | Flawed | Replace bubbly `22px`/`999px` panels + fake browser window buttons with Vodka-inspired crisp `--r: 8px` flat-hairline desktop UI & real 11-section IA |

## Concrete Defects & Architectural Problems Identified

1. **Incoherent Chrome & Half-Finished Vodka Redesign (`src/App.tsx`, `src/styles/app.css`)**:
   - Panels use `border-radius: 22px`, main pane `26px`, pills `999px`, and `border: 1px solid transparent` — soft/bloated website aesthetic instead of Vodka's crisp `--r: 8px` edge geometry and `1px solid var(--line)` structural dividers.
   - Browser preview renders nonfunctional minimize/maximize/close window controls (`windowAction` returns early outside Tauri) while `.titlebar` lacks left brand anchor (`VI Tweaks` is hidden inside sidebar).
2. **Buried Top-Level Capabilities**:
   - `Mod Hub`, `HDR Studio`, and `Upscaling & Frame Generation` are buried inside nested sub-tabs despite being headline pillars (`PART 4` sections `01–10`).
3. **Missing Live Hardware Sensors (`crates/vi-core`, `PerformanceView.tsx`, `OverviewView.tsx`)**:
   - `PerformanceView` displays raw text apologizing that CPU/GPU temp & power are missing; `OverviewView` displays total RAM instead of used/total MB + live CPU % + GPU sensors even though Win32 APIs and `nvml.dll` (`NVIDIA Management Library 621.47`) are present on the system.
4. **Placeholder Toy Visual Preview (`VisualsView.tsx` lines 186–191)**:
   - Uses two colored `div` rectangles + CSS sun circle with only `saturate/contrast/brightness` filters, failing to preview EV exposure, vibrancy, highlights/shadows, temperature, tint, gamma, or HDR tone curves.
5. **Single-Mode Optimizer Without True Multi-Factor Logic (`profiles.rs`)**:
   - `recommend_profile` cannot switch between `Performance`, `Balanced`, `Quality`, `Ultra Quality`, `Custom`; does not factor target resolution (`1080p` vs `1440p` vs `4K`) cleanly; UI shows static generic text blocks instead of per-setting structured 6-point cards.
6. **Incomplete DXGI HDR & Driver Cache Visibility (`hardware.rs`, `preloader.rs`)**:
   - Missing `DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709` (scRGB), panel chromaticity primaries (`DXGI_OUTPUT_DESC1`), and GPU driver shader cache directory inspection (`DXCache` / `D3DSCache`).
7. **Build Detection Lacks Manual Override (`discovery.rs`, `config.rs`)**:
   - Low-confidence detections or renamed executables cannot be manually confirmed/reclassified by the user cleanly, and `runners.json` isn't cross-referenced.
