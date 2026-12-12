use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderPackInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub target_vram: String,
    pub description: String,
    pub mechanisms: Vec<String>,
}

pub fn available_shader_packs() -> Vec<ShaderPackInfo> {
    vec![
        ShaderPackInfo {
            id: "vram-8gb-strip".into(),
            name: "8 GB VRAM & PostFX Optimizer".into(),
            category: "VRAM & FPS".into(),
            target_vram: "8 GB (e.g. RTX 3070 Ti)".into(),
            description: "Trims heavy screen-space post passes (heat haze, DoF, motion blur, aim vignette), caps mip residency to 512 MiB, and lowers volumetric/water reflection targets to prevent PCIe spillover.".into(),
            mechanisms: vec![
                "Shader Strip: LARP_HEAT_HAZE=0, LARP_DEPTH_OF_FIELD=0, LARP_MOTION_BLUR=0".into(),
                "VRAM Residency: LARP_KEPT_MIPS_MB=512, VICTORY_SMALL_CARD=1, stream_budget=2200".into(),
                "Title Settings: volumetrics_raymarch_resolution_unclamped=off, water_reflection=512x256".into(),
            ],
        },
        ShaderPackInfo {
            id: "lighting-hdr-composite".into(),
            name: "Pre-UI Linear HDR10 & Lighting Calibration".into(),
            category: "Lighting & HDR".into(),
            target_vram: "All GPUs".into(),
            description: "Hooks PS_Composite* (7c649c422f6208e4), PQ output (6c948c6e56430fb7), and HDR UI (886e627be0526323) via VITweaksHook.asi b13 constant buffer for true-black OLED shadows, RenoDRT/ACES highlight rolloff, and OKLab color vibrancy before UI compositing.".into(),
            mechanisms: vec![
                "ISG1/OSG1 + FNV1a64 PSO matcher across all 12 PS_Composite* variants".into(),
                "Swapchain HDR10/scRGB post-process fallback when pre-UI shader hashes differ".into(),
                "Preserves HUD/minimap luminance via independent Paper White / UI Nit scaling".into(),
            ],
        },
        ShaderPackInfo {
            id: "amd-rdna-stability".into(),
            name: "AMD RDNA 2/3/4 Shader Stability Pack".into(),
            category: "Stability".into(),
            target_vram: "AMD Radeon".into(),
            description: "Enables WaveReadLaneFirst heap scalarization, early discard live-quad elimination, and MSVC SEH compiler guard to prevent amdxc64.dll crashes and 0x887A0006 device hangs.".into(),
            mechanisms: vec![
                "LARP_HEAP_FIRST_LANE=1 (pixel shader descriptor heap scalarization)".into(),
                "LARP_NO_LIVE_QUADS=default + LARP_COMPILER_GUARD=1".into(),
            ],
        },
    ]
}
