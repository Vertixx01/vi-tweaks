# VI Tweaks — UI Design Direction

**Design Read**: Reading this as a precision desktop GPU, shader, and compatibility-build engineering bench for PC enthusiasts, in a Precision Engineering Slate visual language, dial **ENERGY 2 / RHYTHM 2 / MOTION 1**.

## Three Dials
- **ENERGY 2 (Balanced)**: Confident, immediate hardware status bar and direct action controls without marketing theater or decorative glows.
- **RHYTHM 2 (Consistent with purposeful breaks)**: Workspace views adapt to the job of each screen—builds list vs split color/HDR studio vs multi-build FPS comparison table—rather than identical card grids.
- **MOTION 1 (Functional feedback only)**: Subtle hover/focus borders and immediate tab/slider response (`prefers-reduced-motion` respected).

## Palette (Neutral Base + 1 Accent)
- **System-aware Light & Dark** via `color-scheme: light dark` and `light-dark(...)` (`System`, `Light`, `Dark` selector in Settings):
  - **Core Neutral Base**: `#111317` (dark canvas) / `#F6F7F9` (light canvas)
  - **Elevated Surface**: `#181B21` (dark panel) / `#FFFFFF` (light panel)
  - **Border / Hairline**: `#262B35` (dark) / `#DDE1E8` (light)
  - **Single Deliberate Accent (Warm Amber)**: `#F59E0B` (dark) / `#B45309` (light, >= 4.5:1 text contrast on white, dark text `#111317` on `#F59E0B` buttons)
  - **Functional Semantics Only**: Green (`#16A34A` / `#22C55E`) strictly for verified SHA-256 / passing integrity / active hook states; Red (`#DC2626` / `#EF4444`) strictly for real errors or missing files.

## Typography
- **UI Sans**: `"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif` — native Windows desktop legibility that respects OS text scaling.
- **Technical Monospace**: `"Cascadia Mono", Consolas, monospace` — strictly scoped to FPS numbers, shader hashes, VRAM MB readouts, and runner stdout logs (`font-variant-numeric: tabular-nums`).

## Icon & Identity Motif
- **Placeholder App Icon**: Geometric `VI` monogram (`src-tauri/icons/icon.ico`) marked as placeholder until replaced with final brand artwork (R-23).
- **Identity Motif**: Calibrated amber hairline marker on the active navigation item and native range slider fill tracks.
- **No Slop Guarantees**: Zero em dashes (`—`) in UI copy, zero decorative status dots, zero Lucide clone icon dumps, zero fabricated telemetry numbers (`R-17`, `R-38`).
