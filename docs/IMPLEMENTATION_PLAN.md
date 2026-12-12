# Implementation Plan — VI Tweaks Transformation

Executed in structured stages per specification (`PART 10`), keeping `cargo test`, `cargo clippy`, `bun run typecheck`, `bun run build`, and live browser inspection passing after each stage.

## Stage 1 — Research & Project Audit (Complete)
- Investigated live `portwatch-vi.xyz/data/community.json` & `mods.json`, `4lwayz/portwatch-vi`, and `skuza-oss/vodka` launcher source (`launcher/src/shell.css`, `theme.css`, `palette.ts`, `main.ts`, `controls.ts`).
- Audited every crate, C++ hook source, and TSX component on disk; verified local `C:\GTA6` layouts and host `nvml.dll`.
- Authored [GTA_VI_ECOSYSTEM_RESEARCH.md](file:///c:/Users/Vertixx/Desktop/coding/latest-projects/vi-tweaks/docs/GTA_VI_ECOSYSTEM_RESEARCH.md) and [PROJECT_AUDIT.md](file:///c:/Users/Vertixx/Desktop/coding/latest-projects/vi-tweaks/docs/PROJECT_AUDIT.md).

## Stage 2 — Architecture & Plan (Complete)
- Defined cohesive 11-section IA + clean Rust-backend-to-UI separation in [ARCHITECTURE.md](file:///c:/Users/Vertixx/Desktop/coding/latest-projects/vi-tweaks/docs/ARCHITECTURE.md) and [FEATURE_STATUS.md](file:///c:/Users/Vertixx/Desktop/coding/latest-projects/vi-tweaks/docs/FEATURE_STATUS.md).

## Stage 3 — Backend Engineering Upgrades (Rust `vi-core`, `vi-adapters`, `vi-shaders`, `src-tauri`)
1. `crates/vi-core/src/sensors.rs`: Real-time Windows CPU% (`GetSystemTimes`), RAM used/total (`GlobalMemoryStatusEx`), and dynamic `nvml.dll` GPU telemetry (`utilization %`, `temp °C`, `power W`, `core/mem clocks MHz`, `fan %`, `VRAM`). Returns `None` cleanly when unavailable (`Unavailable`, never `0`).
2. `crates/vi-core/src/hardware.rs`: Add DXGI color-space naming (SDR/HDR10 PQ/scRGB), panel chromaticity primaries (`Red/Green/Blue/WhitePoint`), and PCI architecture identification (`Ada`/`Ampere`/`Turing`/`Blackwell`/`RDNA`).
3. `crates/vi-core/src/discovery.rs` & `config.rs`: PE version-resource reading (`GetFileVersionInfoW`), `runners.json` awareness, and persisted manual build-family + PortWatch ID confirmation overrides (`build_overrides`).
4. `crates/vi-adapters/src/profiles.rs`: Add `OptimizationGoal` (`Performance`, `Balanced`, `Quality`, `UltraQuality`, `Custom`), multi-factor profile engine (VRAM + architecture + display resolution + community baseline), and per-setting 6-field `OptimizationRecommendation` output.
5. `crates/vi-shaders/src/preloader.rs`: Add read-only GPU driver shader cache inspector (`NVIDIA\DXCache`, `NVIDIA\GLCache`, `D3DSCache`, `AMD\DxCache`).
6. `src-tauri/src/lib.rs`: Expose commands `cmd_poll_sensors`, `cmd_inspect_driver_caches`, `cmd_recommend_profile_with_goal`, `cmd_set_build_override`, and stream `"vi://sensors"` alongside `"vi://telemetry"`.

## Stage 4 & 5 — Design System Overhaul + Navigation & Shell (`src/styles/app.css`, `src/theme.ts`, `src/App.tsx`)
- Adopt Vodka's disciplined precision craft: `--r: 8px`, `--r-in: 6px`, hairline `1px solid var(--border)` rows/cards, Ember/Obsidian/Zinc/Paper/Chalk 14-token presets, bundled `Archivo` display & UI font with tabular mono numbers.
- Grouped 11-section left rail (`01 Overview`..`11 Settings & Diagnostics`), titlebar with VI Tweaks brand + `Ctrl+K` palette + hardware pill + conditional Tauri-only native window buttons (no dead chrome in browser), and crisp Vodka-style bottom `Actionbar` (`Prepare Shaders`, `Play/Stop`, readiness status).

## Stage 6–9 — Core Sections & Feature Depth
- **01 Overview**: Status hero, live hardware sensors + FPS/VRAM charts, active config & cache summary, quick actions (`Scan`, `Recommend`, `Launch`, `Diagnostics`, `Visuals`, `Shaders`), recent activity log, community top builds.
- **02 Build Manager**: Dynamic PortWatch-linked build list, confidence + signal trace, manual confirmation/override selector, game integrity verifier, borderless window manager, live stdout console.
- **03 Community Intelligence**: Full PortWatch rankings, filters, provenance labels, reference rig context, and <=3 build side-by-side comparison.
- **04 Mod Hub**: Top-level browsable `mods.json` catalog with category pills, build filters, GitHub stats, dev-tested tags, and pre-install safety checklist.
- **05 Visual Studio**: Interactive HTML5 `<canvas>` pixel processor matching `vitweaks_post.hlsl` math + interactive split-wipe `Before/After` bar, per-build presets, JSON import/export, ReShade bridge deploy.
- **06 HDR Studio**: Standalone HDR workspace with DXGI output capabilities + chromaticity primaries, interactive SVG HDR tone-mapping curve plot (`RenoDRT`, `ACES`, `DICE`, `Reinhard`, `Neutwo`, `ExpRolloff`), display nits auto-fill, OLED black floor calibration, and build HDR compatibility notes.
- **07 Optimization Center**: Hardware overview, selectable optimization goal (`Performance`..`Custom`), multi-factor profile knobs, and structured 6-field recommendation ledger (`What / Why / Benefit / Downside / Reversible / Builds`).
- **08 Upscaling & Frame Gen**: Vodka-style contextual dimming (`when` + `offHint`), verified SHA-256 + Authenticode runtime vault, custom DLL import, backup-first deploy, and one-click rollback.
- **09 Shaders & Cache**: Build cache + GPU driver shader cache inspector, health grading, preload runner control, `dxc.exe` SM 6.6 compiler, log diagnostics, backup-first zip cache clean.
- **10 Performance Monitor**: Live FPS, frametime, VRAM charts + live CPU/RAM/NVML GPU sensor telemetry (`Unavailable` when absent), SQLite session leaderboard & history, FrameView CSV export.
- **11 Settings & Diagnostics**: Theme presets + Palette Studio drawer, PortWatch sync, auto-borderless toggle, scan directories, and one-click system diagnostics.

## Stage 10 — End-to-End Verification & Report
- Run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `ctest --test-dir native/build -C Release`, `bun run typecheck && bun run build`, and `bun run tauri build`.
- Inspect all 11 views, themes (Ember/Paper), `< 840px` responsive layout, zero console errors, keyboard focus, and real user interactions in live Chromium.
