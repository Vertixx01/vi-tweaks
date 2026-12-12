# VI Tweaks Custom Shader Packs (`<hash>.<stage>.hlsl`)

Drop clean-room HLSL replacement shaders into `%LOCALAPPDATA%\VITweaks\custom_shaders\` using the runner naming contract:

- `<16-lower-hex-hash>.<stage>.hlsl` where `<stage>` is `pixel`, `compute`, `vertex`, or `mesh` (`ps_6_6`, `cs_6_6`, `vs_6_6`, `ms_6_6`, entry `main`).
- Never include `[RootSignature(...)]` (`RTS0`): VI Tweaks validates every compiled `.dxil` with `dxc.exe` and rejects containers carrying `RTS0`.
- Optional sidecar files (`<hash>.<stage>.views` and `<hash>.<stage>.interface`) are copied into the active build's non-destructive `shader-replace\` overlay alongside compiled `.dxil` binaries.
- Naming a shader `0x<16-hex-FNV1a64>.dxil` inside `%LOCALAPPDATA%\VITweaks\shaders\runtime_swap\` also enables runtime PSO bytecode swapping inside `VITweaksHook.asi` for legacy builds that do not expose `*_SHADER_REPLACE`.
