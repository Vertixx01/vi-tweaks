# Implementation plan

## Principles

1. **The build describes itself.** Controls come from the build's own documented settings. Unknown options are never sent.
2. **Every value carries its source.** Missing data says why it is missing. It is never shown as zero.
3. **Every file change is a transaction.** Plan, confirm, back up, write, verify, record. Undo until verified.

## Stages

| # | Stage | Done when |
|---|---|---|
| 0 | Baseline commit, data backup | Known starting point |
| 1 | Documentation matches reality | This set of documents |
| 2 | Foundation: transactions, path checks, data layer, async commands, CSP | Tests cover failure and rollback |
| 3 | Design system and shell | Every page reachable by keyboard at 1024x680 |
| 4 | Builds and Community | Installed builds on this PC identified correctly |
| 5 | vi-tweaks build, forked from VODKA, local only | Builds, upstream tests still pass, colour works |
| 6 | Native hook, Visual and HDR Studios | Pixel tests pass without the game |
| 7 | Optimisation, Shaders and Cache | No claim without evidence |
| 8 | Upscaling and Mod Hub | Install and rollback tested |
| 9 | Performance | Percentiles correct on known data |
| 10 | Overview, Settings, polish, full test pass | Final report |

All stages are built. What is left is testing that needs the game or other hardware:

- Start the vi-tweaks build and check its picture controls in the game
- See HDR levels on an HDR display
- Try AMD and Intel cards, and displays above 100% scaling
- Run a PresentMon capture and one library install from start to finish

`FEATURE_STATUS.md` records what is finished. A feature counts as done only after it has been run, not when it compiles.

## The vi-tweaks build

A separate local repository beside this one. Forked from VODKA v0.6.1 under GPL-3.0-or-later. It must not be published
as it stands, because some upstream shaders are derived from the game. It keeps its own data folder and never writes to
VODKA's saves.
