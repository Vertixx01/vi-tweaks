# VI Tweaks

**[Download](https://github.com/Vertixx01/vi-tweaks/releases/latest)** · **[User guide](docs/GUIDE.md)** · **[Report a problem](https://github.com/Vertixx01/vi-tweaks/issues)**

[![CI](https://github.com/Vertixx01/vi-tweaks/actions/workflows/ci.yml/badge.svg)](https://github.com/Vertixx01/vi-tweaks/actions/workflows/ci.yml)

VI Tweaks is a Windows app for setting up and tuning GTA VI compatibility builds: VODKA, LarpCity, larp-amd, CNF LARP,
MiniXS, Darner and the [vi-tweaks build](https://github.com/Vertixx01/vi-tweaks-build). It finds the ones on your PC and
puts their options, graphics libraries, shader caches, saves and recordings in one window.

**It does not include, find, download or decrypt the game.** You need your own copy that you are allowed to use. The
project is not connected to Rockstar Games, Take-Two or the builds listed above.

![Overview page](docs/screenshots/overview.png)

## Requirements

- Windows 10 or 11, x64, with Microsoft Edge WebView2 (part of Windows 11).
- At least one supported build and the game folder it runs.
- The graphics card and processor that build asks for. VI Tweaks itself adds no requirement of its own.

## Quick start

1. Download `VI-Tweaks-<version>-win64.zip` and its `.sha256` file from
   [Releases](https://github.com/Vertixx01/vi-tweaks/releases/latest).
2. Compare the hash:

   ```powershell
   Get-FileHash -Algorithm SHA256 .\VI-Tweaks-0.1.1-win64.zip
   ```

3. Extract it to a folder you can write to, outside your game folder.
4. Run `vi-tweaks.exe`. The program is not code signed, so Windows may ask before it runs.
5. Open **Settings**, choose your game folder, add the folders your builds are in and press **Scan now**.
6. Pick a build on **Builds**, then press **Start**.

## What it does

| Page | What you can do |
|---|---|
| Builds | See every build found, change the options each one really has, change keys, start it as Series X or S, read its output and crashes |
| Community | Compare builds using test results collected by PortWatch |
| Picture, HDR | Adjust colour and HDR levels (vi-tweaks build and MiniXS) |
| Optimize | Get changes suited to your card, each with its reason, cost and way back |
| Upscaling | Add DLSS, FSR, XeSS and other libraries from their publishers, checked before install |
| Shaders | See cache sizes, back up and restore, preload, and install the bundled replacement shaders |
| Performance | Record every frame, see averages and 1% lows, compare two recordings |
| Saves | Back up saved games, restore them, move them between builds or in and out of zips |
| Mods | Browse community projects, and switch installed mods off and on |
| History | Undo any file VI Tweaks changed |

The [user guide](docs/GUIDE.md) goes through each page. [Feature status](docs/FEATURE_STATUS.md) says what has been
tested and what has not.

## Screenshots

| | |
|---|---|
| ![Builds](docs/screenshots/builds.png) | ![Upscaling](docs/screenshots/upscaling.png) |
| ![Performance](docs/screenshots/performance.png) | ![Saves](docs/screenshots/saves.png) |
| ![Picture](docs/screenshots/picture.png) | ![Community](docs/screenshots/community.png) |

## Your files are safe to change

- You see what will be written before it is written.
- The original is kept, and **History** can undo the change.
- Downloads are pinned to one version and checked by SHA-256, and by signature where the publisher signs.
- It runs as a normal user. Only raising NVIDIA's shader memory and some recordings ask for administrator rights.

## Going online

With going online allowed, VI Tweaks contacts PortWatch for community data, GitHub once a day for newer versions, and
GitHub, NVIDIA, AMD or Intel when you ask for a download. Nothing about you or your PC is sent. **Settings** has a switch
that turns it all off.

## Build from source

You need [Bun](https://bun.sh), [Rust](https://rustup.rs) 1.94 or newer and Visual Studio's C++ tools with CMake.

```powershell
.\scripts\build.ps1
```

The program ends up in `out\VI Tweaks`. `-Zip` also packs it, and `-Clean` deletes the build cache afterwards. The
[architecture](docs/ARCHITECTURE.md) page explains the parts and lists the development and test commands.

## Licence and credits

GPL-3.0-or-later, see [LICENSE](LICENSE).

- **[VODKA](https://github.com/skuza-oss/vodka)** by skuza and contributors: the replacement shaders in
  [`shaders/replace`](shaders/replace/README.md), the base of the vi-tweaks build, and option descriptions.
- **[LarpCity](https://github.com/larpcity/larp)**, **CNF LARP** and **Darner**: option descriptions in `assets/schemas`.
- **[AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher)**: several ideas, no code.
- **PortWatch**: community test results and project listings.
