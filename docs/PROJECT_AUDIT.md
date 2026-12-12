# Project audit

This describes the project **before** the rebuild. For today's state see `FEATURE_STATUS.md`.

Audited 2026-12-12 at commit `b95a376` by reading the code and checking it against installed builds. This replaces an
earlier audit that marked nearly everything as implemented.

Baseline: all Rust tests and the type check passed. That proved little: the native tests used `assert`, which Release
builds compile out, and no test covered the failures below.

## Functionality matrix

| Feature | UI | Backend | Functional | Required work |
|---|---|---|---|---|
| Game detection | Yes | Yes | Yes | Keep. Run off the UI thread |
| Build detection | Yes | Partial | Partly | Weigh evidence; folder names decided LARP variants; `%APPDATA%` never searched |
| Borderless | Yes | Yes | Yes | With no build running it listed every window on the desktop |
| Colour controls | Yes | Hook | Partly | Settings lost at launch until changed again; unsafe GPU memory reuse |
| HDR | Yes | Partial | Mostly not | ReShade bridge draws nothing; 10-bit SDR treated as HDR; three sliders unconnected |
| Shader management | Yes | Partial | Mostly not | App writes names the hook never loads; "packs" are only descriptions |
| Cache management | Yes | Yes | Partly | Clear ignored failures and reported success; no running check |
| DLSS / FSR | Yes | Yes | Partly | Verified install worked; rollback could lose files |
| OptiScaler | Yes | Yes | No | Looked for `.zip`; upstream ships `.7z` |
| Frame generation | Yes | Partial | Varies | Several variables do not exist in the target builds |
| Performance | Yes | Partial | Partly | 1% lows calculated from two samples a second |
| Mods | Yes | Data only | Yes, browsing | No detail view, no install |
| Community data | Yes | Yes | No | Ranked by a field that is now empty; bars scaled 0-10 for 0-1 data |
| Optimisation | Yes | Yes | Partly | Unsupported percentages in explanations |

## Defects

**Data**
- A bad download overwrote the last good copy before it was parsed.
- Cached data was stamped with the current time.
- Session start time was recorded at exit; driver version was the fixed text "Windows DXGI".

**Security**
- The UI could ask the backend to read or write any file, and to run any program as administrator.
- No content security policy.
- A button added Windows Defender exclusions.
- Imported DLLs were described as "verified" but never checked.
- A release without a published hash installed unverified.

**Rollback**
- Restore deleted deployed files first, ignored every error, then deleted its own record.
- `OptiScaler.ini`, `ReShade.ini` and the ReShade bridge were never recorded.
- Settings files were edited at launch with no backup.

**Responsiveness**
- Scanning, hashing, zipping and hardware checks ran on the UI thread.
- Startup crashed if the database or shared memory could not be opened.

**Native hook**
- Command memory was reset with no fence, so the GPU could still be using it.
- A new graphics factory was created and 1,024 samples were sorted on every frame.
- Claims of rendering "before the UI" had no code behind them.

**Duplicated or misleading UI**
- Launch appeared in three places and diagnostics in two.
- Tone mappers were offered by name (RenoDRT, DICE, ACES) but were four generic curves.
- "Lens vignette suppression" added vignette.

**Design**
- The stylesheet was modelled on the VODKA launcher.
- Every page used the same badge, panel and table arrangement, with internal names in the copy.
