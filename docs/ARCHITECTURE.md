# Architecture

VI Tweaks is a Tauri 2 desktop app: a React window, a Rust backend, and an optional C++ library that loads into a game
build. It tunes builds that are already on the PC. It does not find, download or decrypt game files.

## Four rules

1. **A build describes itself.** LARP-family builds write a documented `settings.ini`. `vi-adapters/schema.rs` reads the
   options, allowed values and timing from it. When a build has no such file yet, a checked-in description from
   `assets/schemas` is used, limited to option names found inside the executable. Nothing else is ever offered or sent.
2. **Every value carries its source.** `Sourced<T>` is either known, with its origin and time, or unavailable, with a
   reason. Missing is never shown as zero.
3. **Every file change is a transaction.** `vi-core/transaction.rs` writes the record, copies and checks the originals,
   writes, then checks the result. Undo works from the record, which is deleted only after a checked restore. A change
   cut short by a crash is recovered at the next start.
4. **The window never chooses what gets written.** It asks for a plan and receives a token and a preview. After the
   user confirms, it sends back only the token.

## Parts

| Part | Job |
|---|---|
| `crates/vi-core` | Build and game detection, hardware, sensors, path checks, transactions, saves, screens, config, window control |
| `crates/vi-data` | The only code that goes online. Size limits, validation, snapshots that are replaced only by good data |
| `crates/vi-adapters` | Option schemas, `settings.ini` and key file editing, launch plans, recommendations, installed mods |
| `crates/vi-shaders` | Shader caches, custom shader compiling and checking, build log reading |
| `crates/vi-runtimes` | Pinned graphics libraries, SHA-256 and Windows signature checks |
| `crates/vi-perf` | Recordings (SQLite), frame statistics, PresentMon |
| `crates/vi-tweaks-link` | Shared memory between the app and a build: look going in, frame times coming out |
| `src-tauri` | Commands (`commands/`), running builds and telemetry (`live.rs`), Snap Layouts (`snap.rs`) |
| `src` | Interface: `ui` components, `app` frame and search, `features` one file per page, `lib` state and IPC |
| `native` | `VITweaksHook.asi`, live picture controls for builds that can load a library |
| `shaders/grade.hlsli` | The picture maths |

Slow commands run off the UI thread. Long ones report progress and can be cancelled.

## One picture maths

`shaders/grade.hlsli` is the single source. The native library and the vi-tweaks build compile it, and
`src/lib/grade.ts` translates the same text to WebGL for the preview. `vi-core/grade.rs` is the reference.
`shaders/grade-cases.txt` holds 184 shared cases. Keep the file to plain expressions so the translation stays exact,
and copy it to `crates/larp-gpu/src/grade.hlsl` in the vi-tweaks build after a change.

## The link

Shared memory `Local\VITweaks.Link.<token>`, with the token passed in `VITWEAKS_LINK`. The layout is versioned and
defined in `crates/vi-tweaks-link`, mirrored in `native/include/vitweaks_link.h`. Reads are guarded against half-written
data, and a version mismatch is refused.

## Trust

- The window has a content security policy and no file, shell or network permission of its own.
- Paths from archives and from the interface pass through `paths.rs`.
- Community data is treated as text and numbers only. Links open in the browser after a check.
- Downloads are pinned to one version and SHA-256. PresentMon is fetched only when the user agrees.
- Once a day, unless going online is off, GitHub is asked for the newest release of each detected project. The answer is a
  version and a link. Nothing is downloaded from it.
- Saves are replaced as a whole set, after a backup. Mods are switched off by moving them to `mods.off`, never deleted.
- VI Tweaks runs as a normal user. Raising NVIDIA's shader heap and PresentMon may need administrator rights.

## Data

`%LOCALAPPDATA%\VITweaks` holds the config, recordings, snapshots, undo records and backups. `VITWEAKS_HOME` moves it,
which is how tests avoid real data.

## Commands

```
bun run tauri dev          run the app
bun run dev                interface only, in a browser, with sample data marked as such
bun run typecheck
bun run test               interface tests
cargo test --workspace
ctest --test-dir native/build -C Release
bun run tauri build --debug --no-bundle
.\scripts\build.ps1         finished program in out\VI Tweaks; -Zip packs it, -Clean deletes the build cache
```
