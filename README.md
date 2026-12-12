# VI Tweaks

[![CI](https://github.com/Vertixx01/vi-tweaks/actions/workflows/ci.yml/badge.svg)](https://github.com/Vertixx01/vi-tweaks/actions/workflows/ci.yml)

A Windows app for tuning the GTA VI compatibility builds already on your PC: VODKA, LarpCity, larp-amd, CNF LARP, MiniXS
and Darner, plus the [vi-tweaks build](https://github.com/Vertixx01/vi-tweaks-build).

It does not contain, find, download or decrypt game files, and it is not connected to Rockstar Games, Take-Two or any
of those projects.

## What it does

- **Builds:** finds them, shows the options each one really has, starts them as Series X or S, and explains their crashes
- **Controls:** change keys by pressing them (VODKA, vi-tweaks build, LarpCity)
- **Picture and HDR:** adjust colour and HDR levels while you play (vi-tweaks build, MiniXS)
- **Optimize:** recommendations with the reason, the cost and how to go back
- **Upscaling:** DLSS, FSR, XeSS and others from their publishers, checked by hash and signature, with undo
- **Shaders:** cache sizes, backups, preloading and NVIDIA's shader memory
- **Performance:** recordings with averages and 1% lows
- **Saves and mods:** back up saves and move them between builds, switch installed mods off and on
- **Community:** compatibility reports from PortWatch

Every file change shows what will be written first, keeps the original, and can be undone from History.
[Feature status](docs/FEATURE_STATUS.md) says what has been tested and what has not.

## Going online

With going online allowed, the app contacts PortWatch for community data, GitHub once a day for newer versions, and
publishers when you ask for a download. Nothing about you or your PC is sent. Settings has a switch that turns it all off.

## Build it

You need Windows 10 or 11, [Bun](https://bun.sh), [Rust](https://rustup.rs) 1.94 or newer, and Visual Studio's C++ tools with
CMake.

```powershell
.\scripts\build.ps1
```

The program ends up in `out\VI Tweaks`. `-Clean` deletes the build cache afterwards. The [architecture](docs/ARCHITECTURE.md)
page has the commands for development and tests.

## Licence and credits

GPL-3.0-or-later, see [LICENSE](LICENSE). The option descriptions in `assets/schemas` come from VODKA, LarpCity and
CNF LARP, which use the same licence, and from Darner's help text. Several ideas, but no code, came from
[AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher).
