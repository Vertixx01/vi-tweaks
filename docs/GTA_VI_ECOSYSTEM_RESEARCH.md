# GTA VI PC compatibility ecosystem

Checked 2026-12-12. Each claim is marked with where it came from: **[checked]** means we queried the source
ourselves, **[community]** means PortWatch reports, **[developer]** means a project's own README.

## Overview

These projects are compatibility layers that run the leaked Xbox Series build of the game
(`game_scarlett_master.exe`) on Windows or Linux. They translate console shaders to DXIL, replace console system
calls, and drive Direct3D 12. None of them is an official PC port.

VI Tweaks is a tuning tool for installs the user already has. It does not find, link to, download or decrypt game
files, and does not bypass any protection.

## Data sources

| Source | State on 2026-12-12 [checked] |
|---|---|
| `portwatch-vi.xyz/data/community.json` | HTTP 200, 81 builds, updated 02:52 UTC |
| `portwatch-vi.xyz/data/mods.json` | HTTP 200, 92 mods, updated 02:24 UTC |
| `github.com/4lwayz/portwatch-vi` | Archived, no licence. Its data copies are older than the site, so the site is the source of truth |

Schema facts that matter:

- `siteScore` is empty for 79 of 81 builds. Only two retired builds (VIctory-NVIDIA, DexNom) still have one, from an
  older scale. `lab.score` (77 of 81) is the current ranking value.
- `features.*`, `gta.render` and `lab.tracks.*` run from 0 to 1, not 0 to 10.
- `modes.on` / `modes.off` split results by ray tracing. They are different workloads and must not be ranked together.
- FPS exists for only 19 builds. `withEvidence` is far smaller than `reports` (VODKA: 17 of 152).
- The reference rig is "an RTX 4070 / Ryzen 7 7700X-class PC at 1440p upscaled to 4K".

## Build families

Top builds by lab score **[community]**:

| Build | Repository | Lab | FPS | VRAM | Reports | RT |
|---|---|---|---|---|---|---|
| VODKA | skuza-oss/vodka | 91.9 | 31.3 | 9.7 GB | 152 | off |
| LarpCity | larpcity/larp | 90.3 | 28.9 | 10 GB | 700 | off |
| MiniXS | Androtim/MiniXS | 90.3 | 23.9 | 10.4 GB | 58 | off |
| larp-amd | iceboerg00/larp-amd | 88.3 | 27.4 | 11 GB | 307 | off |
| larp-xmem | DekompileDisDih/larp-xmem | 87.0 | 27.0 | 13.1 GB | 27 | on |
| kestrel-next | niansi12580/kestrel-next | 85.7 | 23.1 | 13 GB | 17 | on |
| Gimmzy | not listed | 85.4 | 23.1 | 12.5 GB | 57 | on |
| victory-bogdy | ByBogdy/victory-bogdy | 84.7 | 23.3 | 13 GB | 44 | on |
| ReVictory-RDNA3 | VGLALALA/ReVictory-RDNA3 | 83.0 | 19.9 | 13.2 GB | 40 | on |
| VIctory-xmem | lobomfz/VIctory-xmem | 80.8 | 22.2 | 12.5 GB | 121 | off |
| Darner (retired) | not listed | 75.6 | 20.1 | 12.7 GB | 682 | off |

Lineage **[developer]**: VIctory is the common ancestor. LARP began as a modified VIctory. VODKA is forked from
CNF-LARP and is NVIDIA only. LarpCity is separate from CNF-LARP, although PortWatch's id for it is `cnf`.
MiniXS is also a VIctory descendant. Darner is a separate line whose features were ported into several others.

## How builds are configured

This is the most useful finding for VI Tweaks. LARP-family builds write
`<data>\7952987A\settings.ini`, which documents itself: every key has a title, a description, its allowed values,
when it takes effect, and the environment variable that overrides it. VI Tweaks reads that file rather than
assuming options.

Checked against the executables installed on the development PC, looking for each variable VI Tweaks used to send:

| Build | Variables present | Variables missing |
|---|---|---|
| VODKA 0.6.0 | 28 of 36 | 8 |
| LARP AMD (CNF) | 27 of 36 | 9 |
| LARP Community (CNF) | 25 of 36 | 11 |
| CNF-LARP | 14 of 36 | 22 |
| Darner | 19 of 21 | 2 |
| MiniXS 2.1.1 | 4 of 17 | 13 |

A missing string is strong evidence, not proof, because a program can assemble a name at run time.

Data folders differ as well. VODKA's launcher uses `%APPDATA%\app.skuza.vodka`, while `vodka.exe` on its own uses
`%LOCALAPPDATA%\larp`.

## Graphics integrations

| Integration | Notes |
|---|---|
| DLSS / Ray Reconstruction / Streamline | NVIDIA. Supported by VODKA, the LARP family and MiniXS |
| FSR 3.1 / 4 | AMD FidelityFX. Frame generation is 2x |
| XeSS FG | 2x on NVIDIA/AMD, up to 4x on Intel Arc **[developer]** |
| MFG Unlocker | Third party. Bundled by VODKA |
| OptiScaler | GPL-3.0, v0.9.5. Ships as `.7z`, with a published SHA-256 **[checked]** |
| Native HDR10 | VODKA, LARP AMD, LARP Community and Darner contain HDR options. CNF-LARP and MiniXS do not |
| `sov87/hdr-larp` | GPL-3.0 ReShade add-on, v1.3.0. Tone-maps before the UI. Needs ReShade 6.8+ with add-on support |

## Mods

92 listed **[checked]**: 25 launchers, 24 fun, 20 other, 9 multiplayer, 7 menus, 4 hooks, 3 graphics.
One (`vicemods6-app`) is marked gone. One (`worldsmith-trainer-vi`) is on GitLab, not GitHub. Several have no licence,
which means they cannot be redistributed.

Where builds load mods from, as seen in their source or logs **[checked]**:

| Build | Folder |
|---|---|
| VODKA, vi-tweaks build | `mods` beside the program |
| LarpCity | `mods` in the install folder |
| MiniXS | `%LOCALAPPDATA%\larp\mods` |
| Darner | `%LOCALAPPDATA%\darner\mods`, only with `DARNER_MODS=1` |

ViceHook loads the `.asi` files beside it itself.

## Keys

| Build | File |
|---|---|
| VODKA, vi-tweaks build | `bindings.ini`. VODKA's launcher uses the one in the game folder unless told otherwise; `vodka.exe` on its own uses the one beside it. `LARP_MNK_BINDINGS` names it |
| LarpCity | `controls.ini`. Its keys count only with `profile = custom` |

## Limitations

- Results vary with driver, VRAM, resolution and ray tracing. Community averages are not benchmarks.
- 8 GB cards are tight for most builds.
- Projects change daily. Anything here can be out of date within days.

## Security concerns

- Listings point at executables from strangers. VI Tweaks never downloads or runs them because a listing mentions them.
- DLL proxies (`dxgi.dll`, `winmm.dll`) load into the game process. Only verified files are deployed, with backups.
- One build folder ships a "Defender exclusion" script. VI Tweaks does not offer this.
- VODKA's source includes replacement shaders whose comments say they were decompiled from the game. Republishing
  them would republish game-derived code, so our fork stays local.

## Opportunities

1. One tool that reads what each build really supports instead of guessing.
2. Honest community comparison: same ray-tracing mode, sample size shown, dataset age shown.
3. Safe install and rollback for upscalers.
4. Native colour, HDR and frame timing in our own build, with no injection.
