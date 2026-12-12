# Architecture — VI Tweaks

```
┌─────────────────────────────────────────────────────────────────────────┐
│ Frontend: React 19 + TypeScript + Vite (src/)                           │
│  App.tsx          Shell chrome, Ctrl+K palette, toasts, live sensors    │
│  11 Views         Overview · Builds · Community · ModHub · VisualStudio │
│                   HdrStudio · Optimizer · Upscaling · Shaders · Perf    │
│                   Settings                                              │
│  theme.ts         14-token system + live CSS override studio            │
│  api.ts           Single typed IPC gateway (guards browser preview)     │
└──────────────────────────────────┬──────────────────────────────────────┘
                                   │ Tauri v2 IPC + Events (vi://*)
┌──────────────────────────────────▼──────────────────────────────────────┐
│ Tauri Core Host (src-tauri/src/lib.rs)                                  │
│  Async telemetry (500ms) + hardware sensor poll (1s) + child supervision │
├──────────────┬──────────────┬──────────────┬──────────────┬─────────────┤
│ vi-core      │ vi-adapters  │ vi-shaders   │ vi-runtimes  │ vi-perf     │
│ - hardware   │ - profiles   │ - dxc SM6.6  │ - catalog    │ - portwatch │
│ - sensors    │   + 6-field  │ - overlay    │ - sha256 +   │   strict TLS│
│   (NVML+OS)  │   rationales │ - driver/    │   Authenti-  │   + cache   │
│ - discovery  │ - INI patch  │   build cache│   code vault │ - SQLite DB │
│ - borderless │ - launch plan│ - zip backup │ - rollback   │ - percentiles│
│ - shm IPC    │              │   & clean    │              │ - FrameView │
└──────┬───────┴──────────────┴──────────────┴──────────────┴─────────────┘
       │ Windows Named Shared Memory (136 B cfg / 128 B telemetry)
┌──────▼──────────────────────────────────────────────────────────────────┐
│ Native Injection Layer (C++20, native/)                                 │
│  VITweaksHook.asi      DX12 Present/PSO hook, ImGui HUD, QPC + DXGI mem │
│  VITweaksHDR.addon64   Optional ReShade 6.8+ HDR calibration bridge     │
└─────────────────────────────────────────────────────────────────────────┘
```

## Key Architectural Invariants

1. **No Fake Metrics:** Hardware sensors (`sensors.rs`), DXGI HDR outputs (`hardware.rs`), hook telemetry (`perf_counter.cpp`), and PortWatch baselines (`portwatch.rs`) strictly distinguish `null`/`Unavailable` from `0`. Browser preview never fabricates FPS or GPU telemetry.
2. **Strict Network & File Security:**
   - Remote JSON comes exclusively through `vi_perf::portwatch` with strict TLS verification and untrusted-input parsing (optional fields everywhere, zero remote script execution).
   - Third-party Mod Hub links open externally with a pre-install audit checklist (`license`, `archived`, `release`, compatibility).
   - Runtime SDK installs check SHA-256 digests + WinVerifyTrust signatures and create `*.vitweaks-bak` manifests before modifying any target build folder.
   - Cache clearing always writes a timestamped ZIP backup to `%LOCALAPPDATA%\VITweaks\backups\` before deleting `shaders/` or `pipelines/`.
3. **Single IPC Boundary:** All frontend views communicate with Rust strictly through `src/api.ts`; no raw `fetch` or duplicated Tauri invocations exist inside view components.
