# Feature Status — VI Tweaks

Updated: 2026-12-11. Grounded strictly in verified code, compiled binaries, and browser/test verification.

| Feature | Current State | Implementation Details & Scope |
|---|---|---|
| Ecosystem Research & Audit | Implemented | Grounded in live `community.json`, `mods.json`, `4lwayz/portwatch-vi`, `skuza-oss/vodka`, `isaac-btw/AmericasLauncher`, and `RParagon/Launcher-do-rafa`. |
| Design System & 11-Section Desktop Shell | Implemented | `skuza-oss/vodka`-modeled layout (`--frame`, `--page`, `--raise`, `--well`, `--line`, `--r: 8px`) unified with Tailwind CSS v4 + `@theme inline` + `shadcn/ui` Radix primitives (`Switch`, `Slider`, `Dialog`, `AlertDialog`, `Button`), italic condensed rail wordmark, `v0.1.0 Check Updates` rail card, `Ctrl+K` Command Palette, Tauri-only window controls, and `Ember`/`Obsidian`/`Zinc`/`Ink`/`Paper`/`Chalk` presets + Palette Studio. |
| Live OS & NVIDIA NVML Hardware Sensors | Implemented (NVIDIA NVML + OS; AMD/Intel GPU metrics partial) | Win32 `GetSystemTimes` + `GlobalMemoryStatusEx` + dynamic `nvml.dll` (`gpu_util_pct`, `gpu_temp_c`, `gpu_power_w`, clocks, fan, VRAM); reports `None` ("Unavailable") when NVML absent rather than zero. |
| Multi-Signal Build Detection + Registry Override | Implemented | Supports VODKA, LarpCity, Larp-AMD, CNF-Larp, MiniXS, Darner (`darner`/`darner-ldr`), Sixmoon, ScarlettPort, Whiplash, Mandy, ReVIctory, VIctory, FoxHound, Custom; PE `GetFileVersionInfoW` strings, configs, SDKs, `build_overrides` manual family/PortWatch linking. |
| Overview Dashboard (`01`) | Implemented | Active build hero, launch readiness, live OS/NVML sensor KPI strip, live FPS chart, quick goal apply, VRAM/RAM PortWatch fit comparison, runner logs, top PortWatch builds. |
| Build Manager & Borderless Window Control (`02`) | Implemented | Multi-signal table, expandable detection evidence + manual confirmation editor, game integrity check (`pack\`, `ttdb_graphics.ttpf`, 0-byte `.rpf`), Win32 borderless fullscreen toggle & auto-watch, runner stdout/stderr console. |
| Community Intelligence (`03`) | Implemented | `community.json` dashboard with status/sort/search filters, up to 3-build comparison, vendor/OS splits, rig provenance labels, and strict TLS fail-closed cache fallback. |
| Mod Hub (`04`) | Implemented | Dedicated section for `mods.json`; dynamic category tabs, build compatibility filters, stale/archived badges, stars/likes/release info, safe external source inspection links (no blind execution). |
| Visual Enhancement Studio (`05`) | Implemented | HTML5 `<canvas>` pixel-shader mirror of `native/shaders/vitweaks_post.hlsl` + draggable/keyboard `Before/After` wipe split, 11 grading/sharpening sliders, per-build presets, JSON import/export, shared-memory IPC (`LiveVisualConfig`). Note: live in-game application requires `VITweaksHook.asi` loaded in-game. |
| HDR Studio (`06`) | Implemented (requires Windows HDR + hook/ReShade bridge) | DXGI `IDXGIOutput6` color space (`HDR10 PQ` / `scRGB` / `SDR`) & CIE xy primaries inspection, interactive SVG transfer plot across 7 tone mappers (`Vanilla+`, `RenoDRT`, `ACES`, `DICE`, `Reinhard`, `Neutwo`, `ExpRolloff`), EDID auto-calibration, OLED black floor offset, ReShade `VITweaksHDR.addon64` bridge deploy. |
| Optimization Center (`07`) | Implemented | Multi-goal selector (`Performance`, `Balanced`, `Quality`, `UltraQuality`, `Custom`), RTX-series FG capability check (`FrameGenCard`), 6-field `ProfileRecommendation` ledger (`What`/`Why`/`Benefit`/`Downside`/`Reversible`/`Supported builds`), RDNA wave guards, confirmed NV Profile & Defender exclusion actions. |
| Upscaling & Frame Generation (`08`) | Implemented | Contextual `.is-dimmed` + `offHint` UX, SDK compatibility flags, SHA-256 + Authenticode runtime vault, custom DLL import, `.vitweaks.bak` backup-first deployment, one-click rollback. |
| Shader & Cache Manager (`09`) | Implemented (native preload build-dependent) | Build cache stats, host GPU driver caches (`NVIDIA DXCache`/`GLCache`/`NV_Cache`/`PerDriverVersion`, `D3DSCache`, `AMD DxCache`/`DxcCache`/`VkCache`, `Intel ShaderCache`), native preload (`darner preload --all --jobs`, `prepare-shaders`, `warm --used`), `dxc.exe` SM 6.6 pack compiler, zip backup/restore/clear, log analyzer. |
| Performance Monitor (`10`) | Implemented (in-game FPS requires hook) | Live CPU/RAM/NVML sensor telemetry + FPS/Frametime/VRAM charts, SQLite per-build leaderboard & session history, FrameView CSV export. |
| System Diagnostics & Theme Studio (`11`) | Implemented | Read-only system diagnostics report + JSON copy, custom search roots, offline PortWatch sync toggle, 6 Vodka presets + 14-token live Palette Studio drawer + CSS export. |

## Deliberately Unsupported / Scoped Out
- **Automated execution of arbitrary community mod binaries:** Mod Hub exposes verified metadata and manual repository links only.
- **System-wide Windows LUT / forced OS HDR switching:** Grading and tone curves stay scoped cleanly to the active game process/addon pipeline.
- **Cross-build or cross-GPU PSO blob copying:** Cache snapshots export/restore strictly per-build; shader warmup runs each runner's own preload command.
- **TLS certificate validation bypass:** Network sync fails closed on certificate verification errors and preserves the last valid cached snapshot cleanly.
