#pragma once
#include <cstdint>

namespace vitweaks {

constexpr uint32_t kVisualConfigMagic = 0x56495431u; // "VIT1"
constexpr uint32_t kTelemetryMagic    = 0x56495453u; // "VITS"
constexpr uint32_t kIpcVersion        = 1u;

#pragma pack(push, 8)
struct LiveVisualConfig {
    uint32_t magic;
    uint32_t version;
    uint64_t seq;

    uint32_t postfx_enabled;
    uint32_t borderless_requested;
    uint32_t pre_ui_hook_enabled;
    uint32_t runtime_shader_swap_enabled;

    float vibrancy;
    float contrast;
    float brightness;
    float exposure_ev;
    float saturation;
    float gamma;
    float highlights;
    float shadows;
    float temperature;
    float tint;
    float sharpening;

    uint32_t hdr_enabled;
    uint32_t hdr_tonemap_type;
    float hdr_peak_nits;
    float hdr_paper_white_nits;
    float hdr_ui_nits;
    float hdr_shoulder_start;
    float hdr_white_clip;
    float hdr_black_floor_fix;
    float hdr_vignette_strength;
    float hdr_color_grade_strength;

    uint32_t overlay_visible;
    uint32_t overlay_hotkey_vk;
    uint32_t perf_hud_mode;
    uint32_t perf_hud_corner;
    int32_t  target_monitor_index;
};

struct LiveTelemetrySnapshot {
    uint32_t magic;
    uint32_t version;
    uint64_t seq;
    uint32_t pid;
    uint32_t swapchain_width;
    uint64_t hwnd;
    uint32_t swapchain_height;
    uint32_t is_hdr10;
    uint32_t is_scrgb;
    float fps_instant;
    float fps_avg;
    float fps_1_low;
    float fps_0_1_low;
    float frametime_ms;
    float frametime_p95_ms;
    float frametime_p99_ms;
    uint64_t hitch_count;
    uint64_t total_frames;
    float vram_used_mb;
    float vram_budget_mb;
    float shared_vram_mb;
    float ram_working_set_mb;
    uint32_t pso_compiled_count;
    uint32_t pso_swapped_count;
    uint32_t pre_ui_composite_active;
    uint32_t pq_hook_active;
    uint32_t ui_hook_active;
    uint32_t borderless_active;
};
#pragma pack(pop)

static_assert(sizeof(LiveVisualConfig) == 136, "LiveVisualConfig size must match Rust layout");
static_assert(sizeof(LiveTelemetrySnapshot) == 128, "LiveTelemetrySnapshot size must match Rust layout");

inline LiveVisualConfig DefaultVisualConfig() {
    LiveVisualConfig c{};
    c.magic = kVisualConfigMagic;
    c.version = kIpcVersion;
    c.seq = 1;
    c.postfx_enabled = 1;
    c.borderless_requested = 1;
    c.pre_ui_hook_enabled = 1;
    c.runtime_shader_swap_enabled = 1;
    c.vibrancy = 0.15f;
    c.contrast = 1.0f;
    c.brightness = 0.0f;
    c.exposure_ev = 0.0f;
    c.saturation = 1.0f;
    c.gamma = 1.0f;
    c.highlights = 1.0f;
    c.shadows = 1.0f;
    c.temperature = 0.0f;
    c.tint = 0.0f;
    c.sharpening = 0.25f;
    c.hdr_enabled = 1;
    c.hdr_tonemap_type = 1;
    c.hdr_peak_nits = 1000.0f;
    c.hdr_paper_white_nits = 203.0f;
    c.hdr_ui_nits = 203.0f;
    c.hdr_shoulder_start = 0.0f;
    c.hdr_white_clip = 0.0f;
    c.hdr_black_floor_fix = 0.05f;
    c.hdr_vignette_strength = 0.35f;
    c.hdr_color_grade_strength = 1.0f;
    c.overlay_visible = 0;
    c.overlay_hotkey_vk = 0x73u; // VK_F4
    c.perf_hud_mode = 1;
    c.perf_hud_corner = 0;
    c.target_monitor_index = -1;
    return c;
}

} // namespace vitweaks
