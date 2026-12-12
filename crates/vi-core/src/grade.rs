//! The picture maths in plain Rust. It is the reference that the shader (`shaders/grade.hlsli`), the preview
//! (`src/lib/grade.ts`) and the vi-tweaks build are tested against, through `shaders/grade-cases.txt`.
//! It is not used to draw anything.
use crate::visual::VisualSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Sdr,
    Hdr10,
    ScRgb,
}

type Rgb = [f64; 3];
const LUMA: Rgb = [0.2126, 0.7152, 0.0722];
const REFERENCE_WHITE: f64 = 203.0;
const PIVOT: f64 = 0.46;
const TO_709: [Rgb; 3] =
    [[1.6604910, -0.5876411, -0.0728499], [-0.1245505, 1.1328999, -0.0083494], [-0.0181508, -0.1005789, 1.1187297]];
const TO_2020: [Rgb; 3] =
    [[0.6274039, 0.3292830, 0.0433131], [0.0690973, 0.9195404, 0.0113623], [0.0163914, 0.0880133, 0.8955953]];

fn dot(a: Rgb, b: Rgb) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn mul(m: &[Rgb; 3], c: Rgb) -> Rgb {
    [dot(m[0], c), dot(m[1], c), dot(m[2], c)]
}
fn signed_pow(v: f64, e: f64) -> f64 {
    v.signum() * v.abs().powf(e)
}

pub fn pq_to_nits(e: f64) -> f64 {
    let p = e.clamp(0.0, 1.0).powf(1.0 / 78.84375);
    10000.0 * ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125)
}
pub fn nits_to_pq(n: f64) -> f64 {
    let y = (n / 10000.0).clamp(0.0, 1.0).powf(0.1593017578125);
    ((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
}

fn decode(c: Rgb, space: Space) -> Rgb {
    match space {
        Space::Sdr => c.map(|v| v.clamp(0.0, 1.0).powf(2.2)),
        Space::Hdr10 => mul(&TO_709, c.map(pq_to_nits)).map(|v| v / REFERENCE_WHITE),
        Space::ScRgb => c.map(|v| v * 80.0 / REFERENCE_WHITE),
    }
}

fn look(c: Rgb, s: &VisualSettings) -> Rgb {
    let (temperature, tint) = (f64::from(s.temperature), f64::from(s.tint));
    let balance = [1.0 + 0.18 * temperature, 1.0 - 0.10 * tint, 1.0 - 0.18 * temperature];
    let gain = f64::from(s.exposure).exp2() / dot(balance, LUMA);
    let mut c: Rgb = std::array::from_fn(|i| c[i] * balance[i] * gain);

    let q = dot(c, LUMA).max(0.0).powf(1.0 / 2.2).min(1.0);
    let lift = 1.0 + f64::from(s.shadows) * (1.0 - q).powi(2) + 0.6 * f64::from(s.highlights) * q * (1.0 - q);
    c = c.map(|v| v * lift.powf(2.2));

    let e = c.map(|v| {
        let v = signed_pow(v, 1.0 / 2.2);
        let v = v.signum() * PIVOT * (v.abs() / PIVOT).powf(f64::from(s.contrast));
        signed_pow(v, 1.0 / f64::from(s.gamma)) + f64::from(s.brightness)
    });
    let grey = dot(e, LUMA);
    let top = e[0].max(e[1]).max(e[2]);
    let bottom = e[0].min(e[1]).min(e[2]);
    let colourful = ((top - bottom) / top.max(1e-4)).clamp(0.0, 1.0);
    let amount = f64::from(s.saturation) * (1.0 + f64::from(s.vibrance) * (1.0 - colourful));
    e.map(|v| signed_pow(grey + (v - grey) * amount, 2.2))
}

fn encode(c: Rgb, space: Space, s: &VisualSettings) -> Rgb {
    if space == Space::Sdr {
        return c.map(|v| v.clamp(0.0, 1.0).powf(1.0 / 2.2));
    }
    // Without HDR values of the user's own, white stays where it was and the top is left alone.
    let [white, peak, rolloff, black] = if s.hdr_custom {
        [s.hdr_paper_white, s.hdr_peak, s.hdr_rolloff, s.hdr_black].map(f64::from)
    } else {
        [REFERENCE_WHITE, 0.0, 0.5, 0.0]
    };
    let mut nits = c.map(|v| v * white);
    let top = nits[0].max(nits[1]).max(nits[2]);
    if top > 0.0 {
        let to = tone(top, peak, rolloff, black);
        nits = nits.map(|v| v * to / top);
    }
    match space {
        Space::Hdr10 => mul(&TO_2020, nits).map(|v| nits_to_pq(v.max(0.0))),
        _ => nits.map(|v| v / 80.0),
    }
}

/// Brightness in, brightness out, both in nits. This is the curve the HDR page draws.
pub fn tone(nits: f64, peak: f64, rolloff: f64, black: f64) -> f64 {
    let mut to = nits;
    if black > 0.0 {
        let lift = 0.5 * black;
        to = (to - lift * (-to / (4.0 * lift)).exp()).max(0.0);
    }
    let knee = peak * rolloff.min(0.98);
    if peak > 0.0 && to > knee {
        to = knee + (peak - knee) * (1.0 - (-(to - knee) / (peak - knee)).exp());
    }
    to
}

/// One encoded colour through the whole look, without sharpening.
pub fn grade(c: Rgb, space: Space, settings: &VisualSettings) -> Rgb {
    encode(look(decode(c, space), settings), space, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    const CASES: &str = include_str!("../../../shaders/grade-cases.txt");

    fn looks() -> Vec<VisualSettings> {
        let d = VisualSettings::default();
        let mut all = vec![d];
        for v in [-1.0f32, 1.0] {
            all.extend([
                VisualSettings { exposure: v, ..d },
                VisualSettings { contrast: 1.0 + 0.4 * v, ..d },
                VisualSettings { brightness: 0.1 * v, ..d },
                VisualSettings { saturation: 1.0 + 0.7 * v, ..d },
                VisualSettings { vibrance: 0.8 * v, ..d },
                VisualSettings { gamma: 1.0 + 0.3 * v, ..d },
                VisualSettings { highlights: v, ..d },
                VisualSettings { shadows: v, ..d },
                VisualSettings { temperature: v, ..d },
                VisualSettings { tint: v, ..d },
            ]);
        }
        all.push(VisualSettings { exposure: 0.3, contrast: 1.12, saturation: 1.1, vibrance: 0.3, shadows: 0.25, highlights: -0.4, temperature: 0.2, ..d });
        all.push(VisualSettings { hdr_custom: true, hdr_paper_white: 250.0, hdr_peak: 800.0, hdr_rolloff: 0.6, hdr_black: 0.5, ..d });
        all
    }

    fn cases() -> String {
        let mut out = String::from(
            "# Expected results of shaders/grade.hlsli, made by crates/vi-core/src/grade.rs.\n\
             # space (0 SDR, 1 HDR10); exposure contrast brightness saturation vibrance gamma highlights shadows temperature\n\
             # tint sharpening dither white peak rolloff black; colour in; colour out\n",
        );
        // Levels an 8-bit and a 10-bit picture can hold exactly.
        for (space, top, colours) in [
            (Space::Sdr, 255.0, [[128, 128, 128], [200, 120, 60], [20, 40, 90], [250, 245, 235]]),
            (Space::Hdr10, 1023.0, [[400, 400, 400], [594, 500, 420], [200, 260, 330], [800, 780, 760]]),
        ] {
            for s in looks() {
                let hdr = if s.hdr_custom { [s.hdr_paper_white, s.hdr_peak, s.hdr_rolloff, s.hdr_black] } else { [203.0, 0.0, 0.5, 0.0] };
                for c in colours {
                    let c = c.map(|v| f64::from(v) / top);
                    let r = grade(c, space, &s);
                    let params = [
                        s.exposure, s.contrast, s.brightness, s.saturation, s.vibrance, s.gamma, s.highlights, s.shadows,
                        s.temperature, s.tint, 0.0, 0.0, hdr[0], hdr[1], hdr[2], hdr[3],
                    ];
                    write!(out, "{}", u8::from(space == Space::Hdr10)).unwrap();
                    params.iter().for_each(|v| write!(out, " {v}").unwrap());
                    c.iter().chain(&r).for_each(|v| write!(out, " {v:.6}").unwrap());
                    out.push('\n');
                }
            }
        }
        out
    }

    /// Run with `VITWEAKS_WRITE_CASES=1` after changing the maths, then update every port.
    #[test]
    fn the_shared_cases_are_current() {
        let now = cases();
        if std::env::var_os("VITWEAKS_WRITE_CASES").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shaders/grade-cases.txt"), now).unwrap();
            return;
        }
        assert_eq!(CASES.replace("\r\n", "\n"), now);
    }

    #[test]
    fn neutral_changes_nothing() {
        let d = VisualSettings::default();
        for space in [Space::Sdr, Space::Hdr10, Space::ScRgb] {
            for c in [[0.0; 3], [0.5; 3], [0.2, 0.5, 0.45], [0.7, 0.66, 0.6]] {
                for (a, b) in c.iter().zip(grade(c, space, &d)) {
                    assert!((a - b).abs() < 2e-3, "{space:?} {c:?} {b}");
                }
            }
        }
    }

    #[test]
    fn brighter_in_is_never_darker_out() {
        for s in looks() {
            for space in [Space::Sdr, Space::Hdr10] {
                let mut last = 0.0;
                for i in 0..=1000 {
                    let g = grade([f64::from(i) / 1000.0; 3], space, &s)[1];
                    assert!(g.is_finite() && g >= last - 1e-9, "{space:?} {s:?} at {i}");
                    last = g;
                }
            }
        }
    }

    #[test]
    fn the_peak_is_kept() {
        for nits in [0.0, 100.0, 500.0, 1000.0, 10_000.0] {
            assert!(tone(nits, 800.0, 0.5, 0.0) <= 800.0);
        }
        assert_eq!(tone(300.0, 800.0, 0.5, 0.0), 300.0, "below the knee nothing moves");
        assert!((pq_to_nits(nits_to_pq(203.0)) - 203.0).abs() < 1e-6);
    }
}
