# Feature status

Updated 2026-12-12. "Tested" means it was run and the result checked. Nothing here was tested inside the running game.

## Working

| Feature | How it was tested |
|---|---|
| Build detection | Nine installs on the development PC identified in the real app |
| Build options, save and undo | Changed and undone through the real window on a throwaway copy; restored byte for byte |
| Community rankings and comparison | Live PortWatch data; validation, offline and damaged-data cases in tests |
| Mod browsing | Live data, 92 projects. Links out only |
| Picture preview | 92 SDR cases compared with the reference, worst difference 0.56 of one 8-bit step |
| Recommendations | Tests check that each one can really be applied to that build |
| Shader cache sizes, backup, clear, restore | Tests with temporary caches, including one in use and hostile archives |
| Custom shader compiling | Tests with good, bad and truncated shaders |
| Frame statistics | Known frame sets |
| PresentMon capture | Downloaded and run through the app on a test window that logs its own frames. 6,543 frames: average, median, 99% and longest all matched the window's log |
| Library downloads | DLSS, Streamline, FSR, XeSS, Direct3D 12 and MFG Unlocker fetched from their publishers and checked |
| Library install and undo | DLSS, through the real window on a throwaway copy |
| Live readings | NVIDIA card in the development PC |
| Window: Snap Layouts button area, maximise, resize, size memory, shutdown | Real app at 100% scaling |
| Layout | 1000x640, 1340x860, 2560x1440 |

## Working, with limits

| Feature | Limit |
|---|---|
| Live picture controls | vi-tweaks build and MiniXS only. The drawing is tested in a D3D12 test window, not in the game |
| HDR levels | Same builds. HDR10 output is pixel-tested, but not seen on an HDR display |
| Shader preload | Only builds with their own preload command. Not run against the real game |
| Starting a build, recording frames | Built and covered by tests with stand-ins. Not run with the real game |
| PresentMon with administrator rights | Needed only for accounts outside Performance Log Users. Not tested |
| DLSS Ray Reconstruction library | In the list, not downloaded yet |
| AMD and Intel cards | Memory and load come from Windows. Not tested on that hardware |
| Scaling above 100% | Handled in code, not tested on a scaled display |

## Not supported

| Feature | Reason |
|---|---|
| Live picture controls in other builds | They give no safe way to load a library |
| Turning SDR into HDR | The app cannot recover brightness the build never sent. It does not claim to |
| CPU temperature | Windows has no reliable source without a kernel driver |
| Installing mods | No safe recipe exists for any listed project. VI Tweaks never runs downloaded programs |
| Installing OptiScaler | Needs setup per game and works by posing as a system library |
| Expected gains in numbers | Nothing was measured on the user's PC. Recordings can be compared instead |
| Moving shader caches between PCs or builds | They depend on the exact card, driver and build |

## vi-tweaks build

A local fork of VODKA 0.6.1 in `../vi-tweaks-build`. Adds picture controls, HDR levels and the app link, with its own
name and data folder. Its test suite passes apart from one test that also fails in unmodified VODKA
(`rectangle_geometry_declares_four_vertices_and_validates`). It has not been started with the game. Its libraries are
not part of the repository. `scripts/get-runtimes.ps1` in the output folder fetches them, and on the development PC they are
in place. VI Tweaks passes their location on at start, including the MFG Unlocker when Streamline is there and XeSS is
not making the extra frames. Do not publish it: some VODKA shaders are derived from the game.
