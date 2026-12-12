//! Picture settings the user edits. Neutral values mean "leave the game's picture alone".
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualSettings {
    /// Master switch. Off leaves the picture untouched without losing the values.
    pub enabled: bool,
    pub exposure: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub gamma: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub temperature: f32,
    pub tint: f32,
    pub sharpening: f32,
    /// Use the HDR values below instead of the build's own.
    pub hdr_custom: bool,
    /// HDR output only. Brightness of ordinary white, in nits.
    pub hdr_paper_white: f32,
    /// HDR output only. Brightest level to reach, in nits.
    pub hdr_peak: f32,
    /// HDR output only. Where highlights start to roll off, as a share of the peak.
    pub hdr_rolloff: f32,
    /// HDR output only. Pulls raised blacks down to zero.
    pub hdr_black: f32,
}

impl Default for VisualSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            exposure: 0.0,
            contrast: 1.0,
            brightness: 0.0,
            saturation: 1.0,
            vibrance: 0.0,
            gamma: 1.0,
            highlights: 0.0,
            shadows: 0.0,
            temperature: 0.0,
            tint: 0.0,
            sharpening: 0.0,
            hdr_custom: false,
            hdr_paper_white: 203.0,
            hdr_peak: 1000.0,
            hdr_rolloff: 0.5,
            hdr_black: 0.0,
        }
    }
}

impl VisualSettings {
    /// Forces every value into its supported range, so a damaged config cannot blow out the picture.
    pub fn clamped(mut self) -> Self {
        let d = Self::default();
        let fix = |v: &mut f32, lo: f32, hi: f32, or: f32| *v = if v.is_finite() { v.clamp(lo, hi) } else { or };
        fix(&mut self.exposure, -2.0, 2.0, d.exposure);
        fix(&mut self.contrast, 0.5, 1.5, d.contrast);
        fix(&mut self.brightness, -0.2, 0.2, d.brightness);
        fix(&mut self.saturation, 0.0, 2.0, d.saturation);
        fix(&mut self.vibrance, -1.0, 1.0, d.vibrance);
        fix(&mut self.gamma, 0.5, 2.0, d.gamma);
        fix(&mut self.highlights, -1.0, 1.0, d.highlights);
        fix(&mut self.shadows, -1.0, 1.0, d.shadows);
        fix(&mut self.temperature, -1.0, 1.0, d.temperature);
        fix(&mut self.tint, -1.0, 1.0, d.tint);
        fix(&mut self.sharpening, 0.0, 1.0, d.sharpening);
        fix(&mut self.hdr_paper_white, 80.0, 500.0, d.hdr_paper_white);
        fix(&mut self.hdr_peak, 400.0, 4000.0, d.hdr_peak);
        fix(&mut self.hdr_rolloff, 0.0, 1.0, d.hdr_rolloff);
        fix(&mut self.hdr_black, 0.0, 1.0, d.hdr_black);
        self
    }

    /// Converts a version 1 `live_visual` object. Its highlights and shadows were multipliers around 1.
    pub fn from_v1(v: &serde_json::Value) -> Self {
        let d = Self::default();
        let get = |key: &str, or: f32| v.get(key).and_then(|x| x.as_f64()).map_or(or, |x| x as f32);
        Self {
            enabled: v.get("postfx_enabled").and_then(|x| x.as_u64()) != Some(0),
            exposure: get("exposure_ev", d.exposure),
            contrast: get("contrast", d.contrast),
            brightness: get("brightness", d.brightness),
            saturation: get("saturation", d.saturation),
            vibrance: get("vibrancy", d.vibrance),
            gamma: get("gamma", d.gamma),
            highlights: (get("highlights", 1.0) - 1.0) * 2.0,
            shadows: (get("shadows", 1.0) - 1.0) * 2.0,
            temperature: get("temperature", d.temperature),
            tint: get("tint", d.tint),
            sharpening: get("sharpening", d.sharpening),
            hdr_custom: false,
            hdr_paper_white: get("hdr_paper_white_nits", d.hdr_paper_white),
            hdr_peak: get("hdr_peak_nits", d.hdr_peak),
            hdr_rolloff: d.hdr_rolloff,
            hdr_black: get("hdr_black_floor_fix", d.hdr_black),
        }
        .clamped()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub built_in: bool,
    pub settings: VisualSettings,
}

pub fn built_in_presets() -> Vec<VisualPreset> {
    let d = VisualSettings::default();
    let make = |id: &str, name: &str, description: &str, settings| VisualPreset {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        built_in: true,
        settings,
    };
    vec![
        make("neutral", "Neutral", "The game's own picture, unchanged.", d),
        make("coastal", "Coastal", "Richer muted colours and a little more contrast for daytime.",
            VisualSettings { vibrance: 0.28, contrast: 1.06, saturation: 1.03, temperature: 0.03, ..d }),
        make("night", "Night drive", "Deeper shadows and cooler light, with highlights held back.",
            VisualSettings { contrast: 1.1, highlights: -0.15, shadows: -0.12, temperature: -0.05, vibrance: 0.1, ..d }),
        make("clear", "Clear", "Extra sharpness to offset softness from upscaling.",
            VisualSettings { sharpening: 0.5, contrast: 1.03, vibrance: 0.08, ..d }),
        make("film", "Soft film", "Lifted shadows, gentle colour and lower contrast.",
            VisualSettings { contrast: 0.95, shadows: 0.15, highlights: -0.2, saturation: 0.92, temperature: 0.06, ..d }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_values_convert_and_bad_numbers_are_repaired() {
        let v = serde_json::json!({"postfx_enabled":1,"vibrancy":0.28,"contrast":9.0,"highlights":1.1,"shadows":0.9,"hdr_peak_nits":1200.0});
        let s = VisualSettings::from_v1(&v);
        assert!((s.vibrance - 0.28).abs() < 1e-5 && (s.highlights - 0.2).abs() < 1e-5 && (s.shadows + 0.2).abs() < 1e-5);
        assert_eq!(s.contrast, 1.5);
        assert_eq!(VisualSettings { gamma: f32::NAN, ..s }.clamped().gamma, 1.0);
    }
}
