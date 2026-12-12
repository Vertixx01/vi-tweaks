# User guide

VI Tweaks tunes game builds. It does not include the game. The screenshots show version 0.1.1 on a PC with an RTX 3070 Ti.

- [First start](#first-start)
- [Overview](#overview) · [Builds](#builds) · [Community](#community)
- [Picture](#picture) · [HDR](#hdr)
- [Optimize](#optimize) · [Upscaling](#upscaling) · [Shaders](#shaders) · [Performance](#performance)
- [Saves](#saves) · [Mods](#mods) · [History](#history) · [Settings](#settings)
- [When something is wrong](#when-something-is-wrong)

## First start

1. Open **Settings** and choose the game folder.
2. Under **Also search for builds in**, add the folders that hold your builds.
3. Press **Scan now**.
4. Choose a build on **Builds**, or in the list at the top left. Every page works on that build.

Press **Scan** again after adding or replacing a build.

## Overview

Whether the chosen build is ready, your latest recordings and changes, and live readings from the card and processor.
**Start** at the bottom right runs the build; the arrow beside it picks Series X or S.

![Overview](screenshots/overview.png)

## Builds

The list shows each build found and says when a newer version is out. Its tabs:

- **Options:** only the options that build has. Change them, press **Save** and review the change.
- **Controls:** press a key to assign it (VODKA, vi-tweaks build and LarpCity).
- **Starting:** console type, intro, screen and performance display.
- **Identity:** what the build is and why VI Tweaks thinks so.
- **Output:** the build's log in readable rows, and crash reports explained.

The vi-tweaks build also has a performance display: the build's own panel (**F9** in game), or an overlay over the game
window with the counters you tick. **Get vi-tweaks build** fetches that build from its GitHub repository into
`%LOCALAPPDATA%\VITweaks\Builds`.

![Builds](screenshots/builds.png)

## Community

Scores, frame rates and memory use that PortWatch collected from other players. They show what others saw on their PCs,
not what you will get. Tick two or more builds to compare them.

![Community](screenshots/community.png)

## Picture

Colour and light adjustments with a preview on a test scene or your own screenshot. Changes save as you make them and are
used when the game starts. Works with the vi-tweaks build and MiniXS.

![Picture](screenshots/picture.png)

## HDR

Shows what Windows reports for each display and what the build sends. Turn HDR on in Windows first. **Use my levels**
replaces the build's own white, peak, roll-off and black levels.

![HDR](screenshots/hdr.png)

## Optimize

Choose **Best picture**, **Balanced** or **Smoothest**. Each suggestion says why, what you gain, what it costs and how to
go back. No frame-rate gain is promised; record before and after to see it.

![Optimize](screenshots/optimize.png)

## Upscaling

Upscaling draws fewer pixels and rebuilds the rest. Frame generation adds frames between real ones, which looks smoother
but adds input delay.

- The right side shows what your card supports and which libraries sit beside the build.
- Libraries come from their publishers, are checked, and can be undone from **History**.
- **Use your own DLL** installs a file you already have.
- NVIDIA supports DLSS Frame Generation on RTX 40 and newer. The MFG Unlocker is an unofficial third-party tool for older
  cards; if the game becomes unstable, turn frame generation off.

![Upscaling](screenshots/upscaling.png)

## Shaders

- **Cache in use:** size of each part and what happens if you clear it. Clearing makes a backup first.
- **Preload:** prepares shaders before you play, on builds that have a command for it.
- **Keep a copy:** saves the cache to a file. Compiled pipelines only work with the same card and driver.
- **Driver shader memory:** raises NVIDIA's limit, which can prevent the `0x887A0005` crash.
- **VI Tweaks shader pack:** replacement shaders ported from VODKA, to compile and install into the build.

![Shaders](screenshots/shaders.png)

## Performance

Press **Record** while the game runs. You get the average, 1% and 0.1% lows, the longest frames and graphs of time per
frame, load and memory. **Compare two** shows what a change did. With frame generation on, the figures can include
generated frames, so compare recordings made with the same setting.

![Performance](screenshots/performance.png)

## Saves

Each build keeps its own saves; the page says when two share a folder.

- **Back up now** keeps a copy, **Save as a zip** exports one, **Use a zip** imports one.
- **Use saves from another build** copies the whole set, after backing up the current one.
- Close the game first.

![Saves](screenshots/saves.png)

## Mods

**Community** lists projects known to PortWatch and opens their pages. VI Tweaks never downloads or runs them, and a
listing is not a safety check. **On this PC** switches installed mods off and on without deleting them.

![Mods](screenshots/mods.png)

## History

Every file VI Tweaks changed, newest first, with **Undo**. **Changed since** means something else wrote to the file
afterwards, so check before undoing.

![History](screenshots/history.png)

## Settings

Folders, theme and accent colour, reduced movement, and whether VI Tweaks may go online.

![Settings](screenshots/settings.png)

## When something is wrong

| Problem | What to do |
|---|---|
| A build is missing | Add its folder in **Settings** and press **Scan now**, or use **Add a build** |
| Installed DLSS or FSR is not used | Update to 0.1.1 or newer, press **Scan**, then start the game again |
| Low frame rate | On **Upscaling**, check that an upscaler is on and its library is listed. Then try **Balanced** on **Optimize** |
| Crash with `0x887A0005` | **Shaders**, raise the driver shader memory |
| The game stops at start | **Builds** → **Output** shows the log and explains a crash report if there is one |
| A change made things worse | Undo it on **History** |

VI Tweaks keeps its data in `%LOCALAPPDATA%\VITweaks`; the run logs are in its `logs` folder. Logs contain your Windows
user name in file paths, so read one before sharing it.
