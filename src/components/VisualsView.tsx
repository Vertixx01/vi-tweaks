import { useEffect, useRef, useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, isTauriRuntime, pickFiles, saveFile } from "../api";
import type { DetectedBuild, LiveVisualConfig, NavPage, VisualPreset } from "../types";
import { I } from "./icons";
import { RangeSlider } from "./RangeSlider";

interface VisualsViewProps {
  visual: LiveVisualConfig;
  presets: VisualPreset[];
  activePresetId: string;
  activeBuild: DetectedBuild | null;
  liveConnected: boolean;
  onUpdateVisual: (next: LiveVisualConfig) => void;
  onSelectPreset: (preset: VisualPreset) => void;
  onSavePreset: (name: string, description: string) => void;
  onImportPreset: (preset: VisualPreset) => void;
  onNavigate: (page: NavPage) => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

const NEUTRAL_VALUES: Partial<LiveVisualConfig> = {
  exposure_ev: 0,
  brightness: 0,
  contrast: 1,
  saturation: 1,
  vibrancy: 0,
  gamma: 1,
  highlights: 1,
  shadows: 1,
  temperature: 0,
  tint: 0,
  sharpening: 0.15,
};

/** Generates a reproducible 16:9 multi-zone calibration plate (twilight sky, ocean glare, palm silhouettes, wet asphalt, skin patch, gray step wedge). */
function buildSourcePlate(w: number, h: number): Uint8ClampedArray {
  const buf = new Uint8ClampedArray(w * h * 4);
  const horizonY = h * 0.56;
  const sunX = w * 0.68;
  const sunY = h * 0.36;

  for (let y = 0; y < h; y++) {
    const ny = y / h;
    for (let x = 0; x < w; x++) {
      const nx = x / w;
      let r = 0;
      let g = 0;
      let b = 0;

      if (y < horizonY) {
        // Leonida dusk sky gradient + solar scatter
        const t = ny / 0.56;
        r = 34 + t * 185;
        g = 48 + t * 92;
        b = 112 + (1 - t) * 70;
        const dx = (x - sunX) / w;
        const dy = (y - sunY) / h;
        const dist = Math.sqrt(dx * dx * 1.6 + dy * dy * 2.8);
        const halo = Math.exp(-dist * 7.2);
        r += halo * 220;
        g += halo * 165;
        b += halo * 95;
      } else {
        // Reflective ocean + wet coastal highway split
        const wt = (ny - 0.56) / 0.44;
        if (nx > 0.38) {
          const wave = Math.sin(x * 0.25 + y * 0.65) * 8;
          const glint = Math.exp(-Math.pow((x - sunX) / (26 + wt * 65), 2)) * (1 - wt * 0.45);
          r = 22 + wt * 14 + glint * 215 + wave;
          g = 52 + wt * 18 + glint * 145 + wave * 0.6;
          b = 88 - wt * 22 + glint * 85;
        } else {
          // Wet asphalt & neon signage specular strips
          const lane = Math.abs(nx - 0.19) < 0.008 ? 40 : 0;
          r = 28 + wt * 16 + lane + (nx < 0.14 ? 42 : 0);
          g = 26 + wt * 12 + lane;
          b = 34 + wt * 20 + (nx > 0.26 ? 38 : 0);
        }
      }

      // Calibration overlay patches bottom-left: skin tone + primaries
      if (y >= h - 42 && y < h - 18 && x >= 16 && x < 256) {
        const idx = Math.floor((x - 16) / 40);
        const swatches: [number, number, number][] = [
          [194, 150, 130], // Light skin
          [115, 82, 68],   // Dark skin
          [214, 52, 48],   // Crimson
          [56, 174, 98],   // Foliage
          [42, 118, 224],  // Cobalt
          [242, 198, 42],  // Warm Amber
        ];
        const s = swatches[Math.min(5, Math.max(0, idx))];
        r = s[0];
        g = s[1];
        b = s[2];
      }

      // Neutral 11-step calibration wedge along the bottom right
      if (y >= h - 18 && x >= 16 && x < w - 16) {
        const step = Math.floor(((x - 16) / (w - 32)) * 11);
        const gray = Math.round((step / 10) * 255);
        r = gray;
        g = gray;
        b = gray;
      }

      const off = (y * w + x) * 4;
      buf[off] = Math.min(255, Math.max(0, r));
      buf[off + 1] = Math.min(255, Math.max(0, g));
      buf[off + 2] = Math.min(255, Math.max(0, b));
      buf[off + 3] = 255;
    }
  }
  return buf;
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

/** CPU mirror of native/shaders/vitweaks_post.hlsl grading math applied to the pixel buffer right of wipeX. */
function renderGradedCanvas(
  canvas: HTMLCanvasElement,
  source: Uint8ClampedArray,
  v: LiveVisualConfig,
  wipePct: number
) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  const out = ctx.createImageData(w, h);
  const dst = out.data;
  const splitX = Math.round((wipePct / 100) * w);
  const active = v.postfx_enabled === 1;

  const expMult = Math.pow(2, v.exposure_ev);
  const invGamma = 1 / Math.max(0.2, v.gamma);
  const temp = v.temperature * 0.18;
  const tint = v.tint * 0.14;

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      if (x < splitX || !active) {
        dst[i] = source[i];
        dst[i + 1] = source[i + 1];
        dst[i + 2] = source[i + 2];
        dst[i + 3] = 255;
        continue;
      }

      let r = (source[i] / 255) * expMult;
      let g = (source[i + 1] / 255) * expMult;
      let b = (source[i + 2] / 255) * expMult;

      // White balance temperature & tint
      r *= 1 + temp;
      b *= 1 - temp;
      g *= 1 - tint;

      // Subtle sharpening micro-contrast from horizontal neighbor difference
      if (v.sharpening > 0.01 && x > 0 && x < w - 1) {
        const li = (y * w + (x - 1)) * 4;
        const ri = (y * w + (x + 1)) * 4;
        const avgR = ((source[li] + source[ri]) * 0.5) / 255;
        const avgG = ((source[li + 1] + source[ri + 1]) * 0.5) / 255;
        const avgB = ((source[li + 2] + source[ri + 2]) * 0.5) / 255;
        const sh = v.sharpening * 0.55;
        r += (r - avgR * expMult) * sh;
        g += (g - avgG * expMult) * sh;
        b += (b - avgB * expMult) * sh;
      }

      // Shadows & Highlights recovery
      const luma0 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const shMask = Math.pow(1 - clamp01(luma0), 2);
      const hiMask = Math.pow(clamp01(luma0), 2);
      const lift = (v.shadows - 1) * 0.22 * shMask + (v.highlights - 1) * 0.22 * hiMask;
      r += lift;
      g += lift;
      b += lift;

      // Brightness + Contrast around mid-gray
      r = (r + v.brightness - 0.5) * v.contrast + 0.5;
      g = (g + v.brightness - 0.5) * v.contrast + 0.5;
      b = (b + v.brightness - 0.5) * v.contrast + 0.5;

      // Saturation + Digital Vibrancy
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const cMax = Math.max(r, g, b);
      const cMin = Math.min(r, g, b);
      const satCurr = cMax - cMin;
      const satFactor = v.saturation + v.vibrancy * (1 - clamp01(satCurr * 1.4));
      r = lum + (r - lum) * satFactor;
      g = lum + (g - lum) * satFactor;
      b = lum + (b - lum) * satFactor;

      // Gamma curve
      r = Math.pow(clamp01(r), invGamma);
      g = Math.pow(clamp01(g), invGamma);
      b = Math.pow(clamp01(b), invGamma);

      dst[i] = Math.round(r * 255);
      dst[i + 1] = Math.round(g * 255);
      dst[i + 2] = Math.round(b * 255);
      dst[i + 3] = 255;
    }
  }
  ctx.putImageData(out, 0, 0);
}

export function VisualsView(p: VisualsViewProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const sourceRef = useRef<Uint8ClampedArray | null>(null);
  const [wipePct, setWipePct] = useState(48);
  const [dragging, setDragging] = useState(false);
  const [savingName, setSavingName] = useState("");
  const [savingDesc, setSavingDesc] = useState("");
  const [showSaveForm, setShowSaveForm] = useState(false);

  const v = p.visual;

  useEffect(() => {
    if (!sourceRef.current) {
      sourceRef.current = buildSourcePlate(480, 270);
    }
    if (canvasRef.current && sourceRef.current) {
      renderGradedCanvas(canvasRef.current, sourceRef.current, v, wipePct);
    }
  }, [v, wipePct]);

  function updateWipeFromPointer(clientX: number, el: HTMLDivElement) {
    const rect = el.getBoundingClientRect();
    const pct = Math.max(0, Math.min(100, ((clientX - rect.left) / Math.max(1, rect.width)) * 100));
    setWipePct(Math.round(pct));
  }

  async function handleExportPreset() {
    const preset: VisualPreset = {
      id: p.activePresetId || "exported",
      name: savingName.trim() || "VI Tweaks Preset",
      description: savingDesc.trim() || "Exported from Visual Studio",
      config: v,
    };
    const json = JSON.stringify(preset, null, 2);
    if (isTauriRuntime()) {
      try {
        const dest = await saveFile("Export Visual Preset", "vi-tweaks-preset.json", [{ name: "JSON", extensions: ["json"] }]);
        if (!dest) return;
        await api.writeTextFile(dest, json);
        p.onNotify(`Exported preset to ${dest}`);
      } catch (e) {
        p.onNotify(String(e), true);
      }
    } else {
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "vi-tweaks-preset.json";
      a.click();
      URL.revokeObjectURL(url);
      p.onNotify("Downloaded preset JSON.");
    }
  }

  async function handleImportPresetFile() {
    if (!isTauriRuntime()) {
      p.onNotify("File dialog import requires the desktop app.", true);
      return;
    }
    try {
      const files = await pickFiles("Import Visual Preset", [{ name: "JSON", extensions: ["json"] }], false);
      if (files.length === 0) return;
      const raw = await api.readTextFile(files[0]);
      const parsed = JSON.parse(raw) as VisualPreset;
      if (!parsed || !parsed.config || typeof parsed.config.contrast !== "number") {
        p.onNotify("Selected JSON is not a valid VisualPreset.", true);
        return;
      }
      p.onImportPreset({ ...parsed, id: parsed.id || `imp-${Date.now().toString(36)}` });
      p.onNotify(`Imported preset "${parsed.name}".`);
    } catch (e) {
      p.onNotify(String(e), true);
    }
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Visual Enhancement Studio</h1>
          <p className="pane-sub">
            Real-time shared-memory post-processing controls mirrored onto a calibrated pixel preview canvas
          </p>
        </div>
        <div className="pane-actions">
          <span className={`badge ${p.liveConnected ? "badge-ok" : "badge-muted"}`}>
            {p.liveConnected ? "Live IPC connected" : "Saved for next launch"}
          </span>
          <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("hdr")}>
            {I.sun({ width: 14, height: 14 })} Open HDR Studio
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => p.onUpdateVisual({ ...v, ...NEUTRAL_VALUES })}
          >
            Reset Color
          </button>
        </div>
      </header>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Calibrated Shader Wipe Preview</h2>
              <p className="panel-sub">
                CPU mirror of vitweaks_post.hlsl ({p.activeBuild ? `${p.activeBuild.name} profile` : "global buffer"})
              </p>
            </div>
            <Switch
              checked={v.postfx_enabled === 1}
              aria-label="Enable post-processing shader"
              onCheckedChange={(checked) => p.onUpdateVisual({ ...v, postfx_enabled: checked ? 1 : 0 })}
            />
          </div>

          <div className="preview-stage">
            <div
              className="preview-canvas-wrap"
              onPointerDown={(e) => {
                setDragging(true);
                e.currentTarget.setPointerCapture(e.pointerId);
                updateWipeFromPointer(e.clientX, e.currentTarget);
              }}
              onPointerMove={(e) => {
                if (dragging) updateWipeFromPointer(e.clientX, e.currentTarget);
              }}
              onPointerUp={() => setDragging(false)}
            >
              <canvas ref={canvasRef} width={480} height={270} className="preview-canvas" />
              <div className="preview-wipe-line" style={{ left: `${wipePct}%` }}>
                <span className="preview-wipe-handle">{wipePct}%</span>
              </div>
            </div>

            <div className="preview-badge-pair">
              <span className="badge">Left: Original Linear Plate</span>
              <span className="badge badge-accent">
                Right: {v.postfx_enabled === 1 ? "VITweaks Grading Active" : "Bypassed"}
              </span>
            </div>

            <RangeSlider
              id="visual-wipe-slider"
              label="Before / After Split Wipe"
              value={wipePct}
              min={0}
              max={100}
              step={1}
              unit="%"
              precision={0}
              onChange={(val) => setWipePct(val)}
            />
          </div>

          <div className="panel-head">
            <h3 className="panel-title">Presets &amp; Persistence</h3>
            <div className="btn-row">
              <button type="button" className="btn btn-sm" onClick={() => setShowSaveForm((s) => !s)}>
                Save Preset
              </button>
              <button type="button" className="btn btn-sm" onClick={() => void handleImportPresetFile()}>
                {I.upload({ width: 13, height: 13 })} Import
              </button>
              <button type="button" className="btn btn-sm" onClick={() => void handleExportPreset()}>
                {I.download({ width: 13, height: 13 })} Export
              </button>
            </div>
          </div>

          {showSaveForm && (
            <div className="toolbar">
              <input
                type="text"
                className="input"
                style={{ flex: "1 1 140px" }}
                placeholder="Preset name (e.g. Leonida Dusk)"
                value={savingName}
                onChange={(e) => setSavingName(e.target.value)}
              />
              <input
                type="text"
                className="input"
                style={{ flex: "1 1 180px" }}
                placeholder="Short note"
                value={savingDesc}
                onChange={(e) => setSavingDesc(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm btn-primary"
                onClick={() => {
                  if (!savingName.trim()) {
                    p.onNotify("Enter a preset name first.", true);
                    return;
                  }
                  p.onSavePreset(savingName.trim(), savingDesc.trim() || "Custom user preset");
                  setSavingName("");
                  setSavingDesc("");
                  setShowSaveForm(false);
                }}
              >
                Save
              </button>
            </div>
          )}

          <div className="preset-grid">
            {p.presets.map((pr) => (
              <button
                key={pr.id}
                type="button"
                className={`preset-card ${pr.id === p.activePresetId ? "is-active" : ""}`}
                onClick={() => p.onSelectPreset(pr)}
              >
                <span className="preset-name">{pr.name}</span>
                <span className="preset-tag">{pr.description}</span>
              </button>
            ))}
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Color Grading &amp; Sharpening</h2>
              <p className="panel-sub">Written immediately to LiveVisualConfig shared memory (seq #{v.seq})</p>
            </div>
          </div>

          <div className={`setting-list ${v.postfx_enabled === 0 ? "is-dimmed" : ""}`}>
            <RangeSlider id="v-exp" label="Exposure (EV)" value={v.exposure_ev} min={-2} max={2} step={0.05} unit=" EV" onChange={(n) => p.onUpdateVisual({ ...v, exposure_ev: n })} />
            <RangeSlider id="v-vib" label="Digital Vibrancy" value={v.vibrancy} min={-1} max={1} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, vibrancy: n })} />
            <RangeSlider id="v-sat" label="Saturation" value={v.saturation} min={0} max={2} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, saturation: n })} />
            <RangeSlider id="v-con" label="Contrast" value={v.contrast} min={0.5} max={1.8} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, contrast: n })} />
            <RangeSlider id="v-bri" label="Brightness Offset" value={v.brightness} min={-0.3} max={0.3} step={0.01} onChange={(n) => p.onUpdateVisual({ ...v, brightness: n })} />
            <RangeSlider id="v-gam" label="Gamma" value={v.gamma} min={0.6} max={1.6} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, gamma: n })} />
            <RangeSlider id="v-hi" label="Highlights Compression" value={v.highlights} min={0.4} max={1.6} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, highlights: n })} />
            <RangeSlider id="v-sh" label="Shadows Lift" value={v.shadows} min={0.4} max={1.6} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, shadows: n })} />
            <RangeSlider id="v-tmp" label="Color Temperature" value={v.temperature} min={-1} max={1} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, temperature: n })} />
            <RangeSlider id="v-tnt" label="Green / Magenta Tint" value={v.tint} min={-1} max={1} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, tint: n })} />
            <RangeSlider id="v-rcas" label="RCAS Edge Sharpening" value={v.sharpening} min={0} max={1} step={0.02} onChange={(n) => p.onUpdateVisual({ ...v, sharpening: n })} />
          </div>

          <div className="setting-list">
            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Force Borderless Window</span>
                <span className="setting-desc">Signals hook and watcher to strip titlebar frame</span>
              </div>
              <Switch
                checked={v.borderless_requested === 1}
                aria-label="Force borderless window"
                onCheckedChange={(checked) => p.onUpdateVisual({ ...v, borderless_requested: checked ? 1 : 0 })}
              />
            </div>
            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Runtime Shader Replacement Hook</span>
                <span className="setting-desc">Routes compiled .cso packs before pipeline creation</span>
              </div>
              <Switch
                checked={v.runtime_shader_swap_enabled === 1}
                aria-label="Runtime shader replacement"
                onCheckedChange={(checked) => p.onUpdateVisual({ ...v, runtime_shader_swap_enabled: checked ? 1 : 0 })}
              />
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
