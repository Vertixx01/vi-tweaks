//! Frame statistics. Everything here comes from individual frame times, never from averaged samples.
use serde::{Deserialize, Serialize};
use vi_tweaks_link::Frame;

/// Fewer frames than this and the low figures are mostly luck, so they are left out.
pub const MIN_FOR_1_LOW: usize = 500;
pub const MIN_FOR_01_LOW: usize = 5000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub frames: usize,
    pub seconds: f64,
    /// Pictures shown a second, including generated ones.
    pub fps: f64,
    /// Pictures the game itself drew a second. None when nothing was generated.
    pub rendered_fps: Option<f64>,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    /// 99 of 100 frames were at least this fast.
    pub low_1: Option<f64>,
    /// 999 of 1000 frames were at least this fast.
    pub low_01: Option<f64>,
    /// Frames that took over 3 times the median and over 33 ms.
    pub hitches: usize,
    pub worst_ms: f64,
}

/// Nearest rank: the smallest value that at least `p` of all frames do not exceed.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

pub fn valid(f: &Frame) -> bool {
    f.ms.is_finite() && f.ms > 0.0 && f.ms < 10_000.0
}

pub fn summarize(frames: &[Frame]) -> Option<Summary> {
    let mut ms: Vec<f64> = frames.iter().filter(|f| valid(f)).map(|f| f64::from(f.ms)).collect();
    if ms.is_empty() {
        return None;
    }
    ms.sort_by(f64::total_cmp);
    let total: f64 = ms.iter().sum();
    let generated = frames.iter().filter(|f| valid(f) && f.generated).count();
    let median = percentile(&ms, 0.5);
    Some(Summary {
        frames: ms.len(),
        seconds: total / 1000.0,
        fps: ms.len() as f64 * 1000.0 / total,
        rendered_fps: (generated > 0).then(|| (ms.len() - generated) as f64 * 1000.0 / total),
        median_ms: median,
        p95_ms: percentile(&ms, 0.95),
        p99_ms: percentile(&ms, 0.99),
        low_1: (ms.len() >= MIN_FOR_1_LOW).then(|| 1000.0 / percentile(&ms, 0.99)),
        low_01: (ms.len() >= MIN_FOR_01_LOW).then(|| 1000.0 / percentile(&ms, 0.999)),
        hitches: ms.iter().filter(|m| **m > 33.0 && **m > median * 3.0).count(),
        worst_ms: ms[ms.len() - 1],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(ms: f32) -> Frame {
        Frame { ms, generated: false }
    }

    #[test]
    fn known_frame_set() {
        // 980 frames at 10 ms, 20 at 100 ms: 11.8 s in total.
        let mut v = vec![f(10.0); 980];
        v.extend(vec![f(100.0); 20]);
        let s = summarize(&v).unwrap();
        assert!((s.fps - 1000.0 / 11.8).abs() < 1e-6, "time-weighted, not an average of rates");
        assert_eq!(s.median_ms, 10.0);
        assert_eq!(s.p95_ms, 10.0);
        assert_eq!(s.low_1, Some(10.0));
        assert_eq!(s.low_01, None, "1000 frames cannot support a 0.1% figure");
        assert_eq!((s.hitches, s.worst_ms), (20, 100.0));
    }

    #[test]
    fn generated_frames_do_not_count_as_rendered() {
        let v: Vec<Frame> = (0..1000).map(|i| Frame { ms: 10.0, generated: i % 2 == 1 }).collect();
        let s = summarize(&v).unwrap();
        assert!((s.fps - 100.0).abs() < 1e-9 && (s.rendered_fps.unwrap() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn nothing_usable_gives_nothing() {
        assert_eq!(summarize(&[]), None);
        assert_eq!(summarize(&[f(f32::NAN), f(0.0), f(-1.0)]), None);
        assert_eq!(summarize(&[f(16.0); 10]).unwrap().low_1, None);
    }
}
