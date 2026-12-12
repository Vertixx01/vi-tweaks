use serde::{Deserialize, Serialize};
use vi_core::LiveTelemetrySnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PercentileSummary {
    pub avg_fps: f32,
    pub median_fps: f32,
    pub fps_1_low: f32,
    pub fps_0_1_low: f32,
    pub avg_frametime_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
}

pub fn compute_percentiles(frametimes_ms: &[f32]) -> PercentileSummary {
    if frametimes_ms.is_empty() {
        return PercentileSummary {
            avg_fps: 0.0,
            median_fps: 0.0,
            fps_1_low: 0.0,
            fps_0_1_low: 0.0,
            avg_frametime_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
        };
    }
    let mut sorted = frametimes_ms.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let sum: f64 = sorted.iter().map(|&v| v as f64).sum();
    let avg_ft = (sum / n as f64) as f32;
    let avg_fps = if avg_ft > 0.001 { 1000.0 / avg_ft } else { 0.0 };

    let pct = |p: f64| -> f32 {
        let idx = ((n as f64 - 1.0) * p).round().clamp(0.0, (n - 1) as f64) as usize;
        sorted[idx]
    };

    let median_ft = pct(0.50);
    let p95 = pct(0.95);
    let p99 = pct(0.99);
    let p999 = pct(0.999);

    PercentileSummary {
        avg_fps,
        median_fps: if median_ft > 0.001 { 1000.0 / median_ft } else { 0.0 },
        fps_1_low: if p99 > 0.001 { 1000.0 / p99 } else { 0.0 },
        fps_0_1_low: if p999 > 0.001 { 1000.0 / p999 } else { 0.0 },
        avg_frametime_ms: avg_ft,
        p95_ms: p95,
        p99_ms: p99,
    }
}

/// Aggregates real-time snapshots from `VITweaksHook.asi` shared memory for a running build.
#[derive(Debug, Default)]
pub struct LivePerfTracker {
    pub pid: u32,
    pub build_id: String,
    pub build_name: String,
    pub build_family: String,
    pub build_version: String,
    pub gpu_name: String,
    pub driver_version: String,
    pub console_mode: String,
    pub resolution: String,
    pub upscaler: String,
    pub frame_gen: String,
    pub preset_name: String,
    pub shader_packs: String,
    pub samples_frametime_ms: Vec<f32>,
    pub peak_vram_mb: f32,
    pub peak_ram_mb: f32,
    pub peak_shared_spill_mb: f32,
    pub hitch_count: u64,
    pub last_snapshot: Option<LiveTelemetrySnapshot>,
    pub started_at_epoch_s: i64,
}

impl LivePerfTracker {
    pub fn push_snapshot(&mut self, snap: LiveTelemetrySnapshot) {
        if snap.frametime_ms > 0.05 && snap.frametime_ms < 2000.0 {
            self.samples_frametime_ms.push(snap.frametime_ms);
        }
        self.peak_vram_mb = self.peak_vram_mb.max(snap.vram_used_mb);
        self.peak_ram_mb = self.peak_ram_mb.max(snap.ram_working_set_mb);
        self.peak_shared_spill_mb = self.peak_shared_spill_mb.max(snap.shared_vram_mb);
        self.hitch_count = self.hitch_count.max(snap.hitch_count);
        self.last_snapshot = Some(snap);
    }

    pub fn current_summary(&self) -> PercentileSummary {
        compute_percentiles(&self.samples_frametime_ms)
    }
}
