# GTA VI PC Community Ecosystem — Research

Last verified: 2026-12-11 (live fetch of `community.json` & `mods.json`, GitHub repository inspection of `4lwayz/portwatch-vi` and `skuza-oss/vodka`, and local Windows runtime/driver checks).

## 1. Platform & Legal Status

- **Official release:** GTA VI officially launched on **November 19, 2026** for PlayStation 5 and Xbox Series X|S. Rockstar Games lists no official Windows PC release.
- **Community ecosystem:** Every PC runner/port is an unofficial community recompilation or D3D12 compatibility layer targeting the leaked Xbox Series (GDK) title build (`game_scarlett_master.exe`).
- **Operational scope of VI Tweaks:** VI Tweaks never claims official Rockstar support, never bundles or redistributes proprietary game assets or binaries, never bypasses DRM or access controls, and operates strictly on local installations supplied and owned by the user.

## 2. Live Datasets (`portwatch-vi.xyz` / `4lwayz/portwatch-vi`)

Inspected live JSON responses fetched cleanly on 2026-12-11:

### `https://portwatch-vi.xyz/data/community.json`
- **Metadata:** `updated: 2026-12-11T14:52:43.1Z`, `totals: { testers: 4592, reports: 8382 }`, `reference: "an RTX 4070 / Ryzen 7 7700X-class PC at 1440p upscaled to 4K"`.
- **Schema (`77` builds keyed by effort ID):**
  - Breakdown by status: `40` `retired`, `36` `testing`, `1` `held`.
  - Per-build fields: `name`, `repo`, `effortId`, `status`, `siteScore` (nullable; newer entries rely on `lab.score`), `gta { loads, boots, menu, world, playable, render, fps, vramGb, ramGb }`, `lab { score, reached, tracks { perf, render, renderCounted, memory }, playable }`, `testers`, `reports`, `withEvidence`, `fpsRange [min, max]`, `need`, `worksShare`, `crashesPerHour`, `memoryAtLeast { vram, ram }`, `features` (11 normalized axes: `lighting`, `shadows`, `textures`, `characters`, `vegetation`, `water`, `sky`, `reflections`, `raytracing`, `vehicles`, `hud`), `byVendor { NVIDIA, AMD }`, `byOs { Windows, Linux }`, `burst`, `rt`, `modes { off, on }`.
- **Verification discipline:** Community scores aggregate unverified user reports alongside lab scoring. They must always carry explicit provenance labels and reference-rig context, never mixed with local measurements as apples-to-apples numbers.

### `https://portwatch-vi.xyz/data/mods.json`
- **Metadata:** `updated: 2026-12-11T14:07:22.29Z`, `testers: 113`, `pick.id: "menyoo-dx12"`, `history` (daily counts).
- **Schema (`77` mods across `7` dynamically observed categories):**
  - Category counts: `launchers` (23), `fun` (17), `other` (16), `multiplayer` (8), `menus` (7), `graphics` (3), `hooks` (3).
  - Per-mod fields: `id`, `name`, `repo`, `category`, `also[]`, `listedAt`, `createdAt`, `likes`, `endorsePoints`, `trending`, `today`, `stale`, `works[] { build, name, yes, n, dev }` (`dev: true` indicates author-tested compatibility), `gh { fullName, description, lead, image, avatar, stars, forks, pushedAt, createdAt, licence, language, topics, homepage, archived, release { tag, at } | null }`.
  - Key graphics/hook entries: `hdr-larp` (GPL-3.0, C++, v1.2.1), `vise` (MIT, C++, v0.4.0), `xmp` (MIT, Rust, spec), `americaslauncher` (GPL-3.0).

## 3. UI & Engineering Study: `skuza-oss/vodka` (2,704★, GPL-3.0)

Inspected directly from `launcher/src/` (`shell.css`, `theme.css`, `palette.ts`, `controls.ts`, `main.ts`):
- **Color architecture:** 14 semantic tokens (`--bg`, `--bg-elevated`, `--surface`, `--surface-hover`, `--border`, `--border-strong`, `--fg`, `--fg-muted`, `--fg-subtle`, `--accent`, `--accent-fg`, `--ok`, `--warn`, `--danger`) powering instant preset switching (`Ember`, `Obsidian`, `Zinc`, `Paper`, `Chalk`, `Ink`) plus a slide-over live Palette Studio drawer.
- **Visual craft & layout rules:**
  - Dark outer frame (`--frame` = titlebar, rail, actionbar) cradling an inset workspace surface (`--page`).
  - Disciplined small geometry (`--r: 8px`, `--r-in: 6px`), crisp `1px solid var(--line)` row dividers, filled borderless controls (`--raise`) with zero bloated `22px–999px` pill cards.
  - Bold italic condensed `Archivo` wordmark paired with a sharp status tag (`4px` radius), structured flat rows (label + helper text left, segmented toggle/select/slider right), inline `.mod-dot` + instant reset button on modified settings, and contextual `when` + `offHint` dimming (e.g. disabling Frame Generation sub-options cleanly when FG is off).
  - Live Hero + Live Telemetry Strip (`FPS / ms / Elapsed`) and persistent Footer Actionbar (`status indicator` left, utility + primary `Play` / `Stop` right).
  - **PC Setup** diagnostic & remediations panel (checking pagefile, HAGS, NVIDIA shader profile, dual-GPU affinity, disk/RAM, missing runtimes).
  - **Runtime vault transparency:** SHA-256 verification status pills, individual + bulk missing-runtime installs, and custom local import.

## 4. Known Build Families & Technical Differences

| Build Family | Executable(s) | Storage / INI Schema | Key Capabilities & Limitations |
|---|---|---|---|
| **VODKA** | `vodka.exe` | `settings.ini`, `LARP_*` env, `%LOCALAPPDATA%\larp` | NVIDIA RTX-only (SM 6.6 + 32-lane waves); native `prepare-shaders`, `shader-replace/`, built-in Streamline + MFG-Unlocker UX |
| **LarpCity / CNF-Larp** | `larp.exe` | `settings.ini`, `options.ini`, `%LOCALAPPDATA%\CNF-Larp*` | Base D3D12 recomp; separates Community & CNF paths; community `hdr-larp` targets LARP forks |
| **Larp-AMD** | `larp.exe` | `%LOCALAPPDATA%\CNF-Larp-AMD` | `LARP_HEAP_FIRST_LANE`, `LARP_NO_LIVE_QUADS`, `LARP_COMPILER_GUARD` workarounds for AMD RDNA shader compilers |
| **Darner** | `darner.exe` | `darner-settings.txt`, `DARNER_*` env, `%LOCALAPPDATA%\darner` | Unsectioned key/value settings, `F1` in-game overlay, native mouse/keyboard + screen-effect strips |
| **MiniXS** | `minixs.exe`, `minivi.exe` | `%LOCALAPPDATA%\MiniXS`, `LARP_*` | `play --preload` warmup path, 64-way memory watch optimizations |
| **VIctory / ReVIctory** | `victory.exe` | `victory.toml`, `%LOCALAPPDATA%\victory` / `revictory` | Forks (`xmem`, `RDNA3`, `rx580`, `HWRT`, `Bogdy`); `VICTORY_SMALL_CARD` pressure trimming |
| **FoxHound / Leila** | `foxhound.exe`, `leila.exe` | Runner-specific dirs | Managed via community launchers (`AmericasLauncher`) or standalone dirs |

## 5. Windows Graphics, Display HDR & Hardware Telemetry Opportunities

- **HDR & Display Diagnostics:** `IDXGIOutput6::GetDesc1()` exposes `ColorSpace` (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020` HDR10 PQ, `G10_NONE_P709` scRGB, `G22_NONE_P709` SDR), `BitsPerColor`, `MinLuminance`, `MaxLuminance`, `MaxFullFrameLuminance`, plus chromaticity primaries (`RedPrimary`, `GreenPrimary`, `BluePrimary`, `WhitePoint`). Windows Advanced Color cannot be assumed active; builds without native HDR require `VITweaksHook.asi` swapchain/pre-UI post-FX, `VITweaksHDR.addon64` ReShade bridge, or `hdr-larp`.
- **Driver Shader Caches:** In addition to each build's `cache\` (`shaders\`, `pipelines\`, `dstorage\`), Windows GPU drivers maintain `%LOCALAPPDATA%\NVIDIA\DXCache`, `%LOCALAPPDATA%\NVIDIA\GLCache`, `%LOCALAPPDATA%\D3DSCache`, and `%LOCALAPPDATA%\AMD\DxCache`. Inspecting them read-only aids troubleshooting without unsafe cross-build cache copying.
- **Hardware Sensor Telemetry:** `nvml.dll` (`NVIDIA Management Library`, verified present on host Windows system at version `8.17.16.2147`) provides real-time GPU utilization %, temperature (°C), power draw (W), core/mem clocks, fan %, and VRAM metrics; Win32 `GetSystemTimes` + `GlobalMemoryStatusEx` provide CPU load % and live RAM used/total MB. Where NVML is absent, metrics remain `null` (`Unavailable`, never `0`).

## 6. Security & Reliability Constraints

- External `community.json` / `mods.json` metadata is untrusted data (upstream repositories may be retired, archived, or missing releases). Never auto-download or execute third-party mod executables; verify metadata, license, archive flag, and release info cleanly.
- Observed TLS state on `2026-12-11`: Python OpenSSL & strict `rustls-tls` verify host certificate expiry against `2026-12-11`; expired/invalid certs must **fail closed** to cached snapshots with transparent user reporting (never bypass TLS verification).
- All DLL runtime deployments come strictly from pinned catalog URLs verified by SHA-256 + Windows Authenticode (`WinVerifyTrust`), backing up any overwritten build file to `*.vitweaks-bak` with one-click rollback manifests.

## Additional Community Build Findings (`RParagon/Launcher-do-rafa`, inspected 2026-12-11)
- **Darner (`darner.exe`)**:
  - Uses `darner.exe play <game_scarlett_master.exe>` for runtime launch and `darner.exe preload <game_exe> --all --jobs <N>` for non-interactive shader warmup (`preload_ui.rs`).
  - Clears `DARNER_*` environment variables on `play` except `DARNER_HOME`, log, GPU, and mouse keys (`KEPT` in `play.rs`); persistent player options live in `%DARNER_HOME%\darner-settings.txt` (`%LOCALAPPDATA%\darner` or `%LOCALAPPDATA%\darner-ldr`).
  - Series S preset uses `DARNER_MENU_S_RES` (`720`, `626`, `540`, `360`); `1080` in Series S boots causes early startup crashes (`S_MODES` in `menu.rs`).
- **Sixmoon (`sixmoon.exe`)**: Stores settings (`sixmoon-settings.txt`), saves, and caches in `%LOCALAPPDATA%\sixmoon`; exposes DLSS presets `J/K/L/M`, `SIXMOON_MENU_FRAMEGEN` (`2..7`), `SIXMOON_MFG_UNLOCKER`, and low-RAM `SIXMOON_LEAN`.
- **ScarlettPort (`scarlettport/runtime/ScarlettPort-Runtime.exe`)**: CLI `play <game> [--series-s] --res ... --dlss ... --fps ... [--framegen ...] --fg-type auto`, native `preload`, data in `%LOCALAPPDATA%\scarlett`.
- **MiniXS (`MiniXS.exe`)**: Upgraded v2 branch uses `%LOCALAPPDATA%\victory-minivi\cache-minixs` and CLI `--series-s` / `--dlss` / `--fsr` / `--fps`.
- **Mandy / Leonida Continued (`leonida.exe`)**: Stores runtime data under `%LOCALAPPDATA%\Leonida\d3d12` (`cache-2`), logs under `%LOCALAPPDATA%\Leonida\logs`, and requires `LEONIDA_NO_WATCHDOG=1` during slow first-time shader compiles.
- **Whiplash (`whiplash.exe` / `whiplash-runtime.json`)**: Supports isolated v2 metadata validation and NVIDIA/AMD variants.
- **Frame Generation Safety Rule (`FrameGenCard.cs`)**: Hardware DLSS Frame Generation applies strictly on RTX 40 (2x) and RTX 50 (3x+); RTX 20/30 or non-RTX adapters silently fall back to native FPS unless switched to FSR 3 (2x max) or unlocked via `MFGUnlocker`.
- **Host GPU Driver Caches (`SystemCaches.cs`)**: Real Windows driver cache stores span `%LOCALAPPDATA%\NVIDIA\{DXCache,GLCache}`, `%LOCALAPPDATA%\NVIDIA Corporation\NV_Cache`, `%LOCALAPPDATA%Low\NVIDIA\PerDriverVersion\DXCache`, `%LOCALAPPDATA%\D3DSCache`, `%LOCALAPPDATA%\AMD\{DxCache,DxcCache,VkCache}`, and `%LOCALAPPDATA%\Intel\ShaderCache`.
