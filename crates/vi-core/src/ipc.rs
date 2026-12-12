use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU64, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, MEMORY_MAPPED_VIEW_ADDRESS,
    OpenFileMappingW, PAGE_READWRITE, UnmapViewOfFile,
};

pub const VISUAL_CONFIG_MAGIC: u32 = 0x5649_5431; // "VIT1"
pub const TELEMETRY_MAGIC: u32 = 0x5649_5453; // "VITS"
pub const IPC_VERSION: u32 = 1;

pub const GLOBAL_CONFIG_MAPPING: &str = "Local\\VITweaks_Config_Global";

#[inline]
pub fn pid_config_mapping_name(pid: u32) -> String {
    format!("Local\\VITweaks_Config_{pid}")
}

#[inline]
pub fn pid_telemetry_mapping_name(pid: u32) -> String {
    format!("Local\\VITweaks_Telemetry_{pid}")
}

/// Shared POD configuration structure mirrored in `native/include/vitweaks_ipc.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct LiveVisualConfig {
    pub magic: u32,
    pub version: u32,
    pub seq: u64,

    // Master switches
    pub postfx_enabled: u32,
    pub borderless_requested: u32,
    pub pre_ui_hook_enabled: u32,
    pub runtime_shader_swap_enabled: u32,

    // NVIDIA-Overlay-style Color & Tone adjustments
    pub vibrancy: f32,          // -1.0 .. +2.0 (0.0 = neutral)
    pub contrast: f32,          // 0.5 .. 2.0 (1.0 = neutral)
    pub brightness: f32,        // -0.5 .. +0.5 (0.0 = neutral)
    pub exposure_ev: f32,       // -2.0 .. +2.0 (0.0 = neutral)
    pub saturation: f32,        // 0.0 .. 2.0 (1.0 = neutral)
    pub gamma: f32,             // 0.5 .. 2.2 (1.0 = neutral multiplier)
    pub highlights: f32,        // 0.5 .. 1.5 (1.0 = neutral)
    pub shadows: f32,           // 0.5 .. 1.5 (1.0 = neutral)
    pub temperature: f32,       // -1.0 .. +1.0 (0.0 = neutral)
    pub tint: f32,              // -1.0 .. +1.0 (0.0 = neutral)
    pub sharpening: f32,        // 0.0 .. 1.5 (0.0 = off)

    // HDR10 / scRGB / RenoDX-style pre-UI & swapchain effects
    pub hdr_enabled: u32,       // 0 = passthrough/SDR, 1 = HDR effect pass active
    pub hdr_tonemap_type: u32,  // 0=Vanilla+, 1=RenoDRT, 2=ACES, 3=DICE, 4=Reinhard, 5=Neutwo, 6=ExpRolloff
    pub hdr_peak_nits: f32,     // 200 .. 10000
    pub hdr_paper_white_nits: f32, // 80 .. 500
    pub hdr_ui_nits: f32,       // 50 .. 500
    pub hdr_shoulder_start: f32,// 0.0 .. 1.0 (<= 0 auto)
    pub hdr_white_clip: f32,    // 0.0 .. 100.0 (<= 0 auto)
    pub hdr_black_floor_fix: f32, // 0.0 .. 1.0
    pub hdr_vignette_strength: f32, // 0.0 .. 1.5
    pub hdr_color_grade_strength: f32, // 0.0 .. 1.5

    // In-game overlay & telemetry HUD
    pub overlay_visible: u32,
    pub overlay_hotkey_vk: u32, // e.g. 0x73 (F4)
    pub perf_hud_mode: u32,     // 0=Hidden, 1=Minimal Pill, 2=Full
    pub perf_hud_corner: u32,   // 0=TL, 1=TR, 2=BL, 3=BR
    pub target_monitor_index: i32, // -1 = active/primary
}

impl Default for LiveVisualConfig {
    fn default() -> Self {
        Self {
            magic: VISUAL_CONFIG_MAGIC,
            version: IPC_VERSION,
            seq: 1,
            postfx_enabled: 1,
            borderless_requested: 1,
            pre_ui_hook_enabled: 1,
            runtime_shader_swap_enabled: 1,
            vibrancy: 0.15,
            contrast: 1.0,
            brightness: 0.0,
            exposure_ev: 0.0,
            saturation: 1.0,
            gamma: 1.0,
            highlights: 1.0,
            shadows: 1.0,
            temperature: 0.0,
            tint: 0.0,
            sharpening: 0.25,
            hdr_enabled: 1,
            hdr_tonemap_type: 1,
            hdr_peak_nits: 1000.0,
            hdr_paper_white_nits: 203.0,
            hdr_ui_nits: 203.0,
            hdr_shoulder_start: 0.0,
            hdr_white_clip: 0.0,
            hdr_black_floor_fix: 0.05,
            hdr_vignette_strength: 0.35,
            hdr_color_grade_strength: 1.0,
            overlay_visible: 0,
            overlay_hotkey_vk: 0x73, // VK_F4
            perf_hud_mode: 1,
            perf_hud_corner: 0,
            target_monitor_index: -1,
        }
    }
}

/// Shared telemetry emitted by `VITweaksHook.asi` back to the desktop app.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct LiveTelemetrySnapshot {
    pub magic: u32,
    pub version: u32,
    pub seq: u64,
    pub pid: u32,
    pub swapchain_width: u32,
    pub hwnd: u64,
    pub swapchain_height: u32,
    pub is_hdr10: u32,
    pub is_scrgb: u32,
    pub fps_instant: f32,
    pub fps_avg: f32,
    pub fps_1_low: f32,
    pub fps_0_1_low: f32,
    pub frametime_ms: f32,
    pub frametime_p95_ms: f32,
    pub frametime_p99_ms: f32,
    pub hitch_count: u64,
    pub total_frames: u64,
    pub vram_used_mb: f32,
    pub vram_budget_mb: f32,
    pub shared_vram_mb: f32,
    pub ram_working_set_mb: f32,
    pub pso_compiled_count: u32,
    pub pso_swapped_count: u32,
    pub pre_ui_composite_active: u32,
    pub pq_hook_active: u32,
    pub ui_hook_active: u32,
    pub borderless_active: u32,
}

struct SharedMemWriter {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    size: usize,
}

unsafe impl Send for SharedMemWriter {}
unsafe impl Sync for SharedMemWriter {}

impl SharedMemWriter {
    fn open_or_create(name: &str, size: usize) -> Result<Self> {
        let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
        unsafe {
            let handle = CreateFileMappingW(
                HANDLE::default(),
                None,
                PAGE_READWRITE,
                0,
                size as u32,
                PCWSTR(wide.as_ptr()),
            )
            .with_context(|| format!("CreateFileMappingW({name})"))?;
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                anyhow::bail!("MapViewOfFile failed for {name}");
            }
            Ok(Self { handle, view, size })
        }
    }

    fn write_pod<T: Copy>(&self, data: &T) {
        debug_assert!(std::mem::size_of::<T>() <= self.size);
        unsafe {
            std::ptr::copy_nonoverlapping(
                data as *const T as *const u8,
                self.view.Value as *mut u8,
                std::mem::size_of::<T>(),
            );
        }
    }
}

impl Drop for SharedMemWriter {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
                self.view.Value = null_mut();
            }
            if !self.handle.is_invalid() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

pub struct IpcController {
    global_cfg: SharedMemWriter,
    seq: AtomicU64,
}

impl IpcController {
    pub fn new() -> Result<Self> {
        let writer = SharedMemWriter::open_or_create(
            GLOBAL_CONFIG_MAPPING,
            std::mem::size_of::<LiveVisualConfig>(),
        )?;
        Ok(Self {
            global_cfg: writer,
            seq: AtomicU64::new(1),
        })
    }

    /// Publishes visual config to both the global shared mapping and any target PID mapping.
    pub fn publish_config(&self, cfg: &LiveVisualConfig, target_pids: &[u32]) -> Result<()> {
        let mut stamped = *cfg;
        stamped.magic = VISUAL_CONFIG_MAGIC;
        stamped.version = IPC_VERSION;
        stamped.seq = self.seq.fetch_add(1, Ordering::SeqCst);

        self.global_cfg.write_pod(&stamped);
        for &pid in target_pids {
            if let Ok(writer) = SharedMemWriter::open_or_create(
                &pid_config_mapping_name(pid),
                std::mem::size_of::<LiveVisualConfig>(),
            ) {
                writer.write_pod(&stamped);
            }
        }
        Ok(())
    }

    /// Reads the latest telemetry snapshot published by an attached `VITweaksHook.asi`.
    pub fn read_telemetry(pid: u32) -> Option<LiveTelemetrySnapshot> {
        let name = pid_telemetry_mapping_name(pid);
        let wide: Vec<u16> = OsStr::new(&name).encode_wide().chain(Some(0)).collect();
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, PCWSTR(wide.as_ptr())).ok()?;
            let view = MapViewOfFile(
                handle,
                FILE_MAP_ALL_ACCESS,
                0,
                0,
                std::mem::size_of::<LiveTelemetrySnapshot>(),
            );
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                return None;
            }
            let snap = std::ptr::read_volatile(view.Value as *const LiveTelemetrySnapshot);
            let _ = UnmapViewOfFile(view);
            let _ = CloseHandle(handle);
            if snap.magic == TELEMETRY_MAGIC && snap.version == IPC_VERSION {
                Some(snap)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_struct_sizes_and_roundtrip() {
        assert_eq!(std::mem::size_of::<LiveVisualConfig>(), 136);
        assert_eq!(std::mem::size_of::<LiveTelemetrySnapshot>(), 128);

        let ctrl = IpcController::new().expect("create global IPC mapping");
        let cfg = LiveVisualConfig {
            vibrancy: 0.42,
            hdr_peak_nits: 1200.0,
            ..Default::default()
        };
        ctrl.publish_config(&cfg, &[]).expect("publish config");

        let wide: Vec<u16> = OsStr::new(GLOBAL_CONFIG_MAPPING)
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let h = OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, PCWSTR(wide.as_ptr()))
                .expect("open global mapping");
            let v = MapViewOfFile(
                h,
                FILE_MAP_ALL_ACCESS,
                0,
                0,
                std::mem::size_of::<LiveVisualConfig>(),
            );
            let read_back = *(v.Value as *const LiveVisualConfig);
            let _ = UnmapViewOfFile(v);
            let _ = CloseHandle(h);
            assert_eq!(read_back.magic, VISUAL_CONFIG_MAGIC);
            assert!((read_back.vibrancy - 0.42).abs() < 1e-6);
            assert!((read_back.hdr_peak_nits - 1200.0).abs() < 1e-6);
        }
    }
}
