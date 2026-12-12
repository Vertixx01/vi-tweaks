# VI Tweaks Replacement Shaders (HLSL)

Clean-build HLSL replacement shaders ported from [skuza-oss/vodka](https://github.com/skuza-oss/vodka) under **GPL-3.0-or-later** for use with **VI Tweaks** and `vi-tweaks-build` (and compatible LARP-family DX12 builds supporting `shader-replace\` / `LARP_SHADER_REPLACE`).

## Contents

This directory includes **94 active `.hlsl` programs**, **6 `.hlsli` shared headers**, **64 `.views` RT structure declarations**, and **5 `.interface` non-translated layout definitions**:

- `<16-lower-hex-hash>.<stage>.hlsl` — Shader model 6.6 (`compute` -> `cs_6_6`, `pixel` -> `ps_6_6`, `vertex` -> `vs_6_6`, `mesh` -> `ms_6_6`), entry point `main`.
- `<16-lower-hex-hash>.<stage>.views` — Structure views and position buffers read via ray queries (`t248`..`t251`, `u248`..`u254`).
- `<16-lower-hex-hash>.<stage>.interface` — Root signature / sampler sidecars for programs that bypass translation.
- `*.hlsli` — Shared HLSL helpers (`ped_mesh_common.hlsli`, `prop_foliage_gbuffer.hlsli`, `tiled_light_rect.hlsli`, `trace_shadow_rays.hlsli`, `view_heap_layout.hlsli`, `volumetric_froxel_march.hlsli`).

## Compilation Contract

`vi-shaders` compiles each `.hlsl` with `dxc.exe`:

```text
-nologo -T <stage_6_6> -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug -I <dir> -Fo <hash>.<stage>.dxil <hash>.<stage>.hlsl
```

Every output container is verified to carry `DXBC` + `DXIL` parts and **must not** contain an embedded `[RootSignature]` (`RTS0`), which DX12 runners refuse. Companion `.views` and `.interface` files are deployed alongside each compiled `.dxil` into the target build's `shader-replace\` folder via transactional backup/rollback.

## Excluded Upstream Retired / Disabled Shaders

The 18 retired shaders upstream removed due to known visual regressions (Issue #16 foliage vertex explosions, Issues #31/#63/#80/#109/#123 graphics-stage `USER_ZERO` regressions, and Issues #663/#675 nightclub volumetric blocks) are intentionally excluded so they are never compiled or deployed automatically:

- `adc5c689b0552cc2.mesh`, `89a622617919c92a.mesh`, `a6a6702e5c2a8ba9.mesh`, `b7a81f5b96f4ca93.mesh`
- `64ea0f3428db6a24.pixel`, `6539386abadf88c7.pixel`, `43e24028d4a1faef.pixel`, `43fc2af1f70920f1.pixel`, `456f02b52910aabc.pixel`, `2d0cace65bc05bb2.pixel`
- `e732a8b4bea4c0dd.vertex`, `1d7b30217b395cd8.vertex`, `23f70fe3863757dc.vertex`, `25ebc92075b62822.vertex`, `72c739b61097456d.vertex`
- `f841ad74ec6e7367.mesh`, `5bd95fdec765c0d6.mesh`
- `6697dff15287e544.compute`
