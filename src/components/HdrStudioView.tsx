import { useMemo } from "react";
import { Switch } from "@/components/ui/switch";
import { api } from "../api";
import type { DetectedBuild, DisplayInfo, LiveVisualConfig } from "../types";
import { HdrCurveChart } from "./charts";
import { I } from "./icons";
import { RangeSlider } from "./RangeSlider";

const TONEMAP_OPTIONS: { id: number; label: string; desc: string }[] = [
  { id: 0, label: "Vanilla+", desc: "Gentle shoulder compression preserving stock look" },
  { id: 1, label: "RenoDRT", desc: "Per-channel and luminance blend preventing hue shifts" },
  { id: 2, label: "ACES", desc: "Filmic contrast curve with saturated shadow rolloff" },
  { id: 3, label: "DICE", desc: "Smooth exponential shoulder above paper white" },
  { id: 4, label: "Reinhard", desc: "Extended Reinhard highlight compression to clip point" },
  { id: 5, label: "Neutwo", desc: "Smooth power norm avoiding highlight harshness" },
  { id: 6, label: "ExpRolloff", desc: "Fast asymptotic rolloff for high-APL daytime scenes" },
];

interface HdrStudioViewProps {
  visual: LiveVisualConfig;
  activeBuild: DetectedBuild | null;
  displays: DisplayInfo[];
  liveConnected: boolean;
  onUpdateVisual: (next: LiveVisualConfig) => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

export function HdrStudioView({
  visual,
  activeBuild,
  displays,
  liveConnected,
  onUpdateVisual,
  onNotify,
}: HdrStudioViewProps) {
  const targetDisplay = displays[visual.target_monitor_index] ?? displays[0] ?? null;
  const osHdrReady = Boolean(targetDisplay?.hdr_active);
  const hdrActive = visual.hdr_enabled === 1;
  const activeTonemap = TONEMAP_OPTIONS.find((t) => t.id === visual.hdr_tonemap_type) ?? TONEMAP_OPTIONS[1];

  const gamutSummary = useMemo(() => {
    if (!targetDisplay) return null;
    const fmt = (pt: [number, number]) => `(${pt[0].toFixed(3)}, ${pt[1].toFixed(3)})`;
    return {
      red: fmt(targetDisplay.red_primary),
      green: fmt(targetDisplay.green_primary),
      blue: fmt(targetDisplay.blue_primary),
      white: fmt(targetDisplay.white_point),
    };
  }, [targetDisplay]);

  function calibrateFromEdid() {
    if (!targetDisplay) {
      onNotify("No DXGI display metadata available to read luminance bounds.", true);
      return;
    }
    const peak = Math.round(Math.max(400, Math.min(4000, targetDisplay.max_luminance_nits || 1000)));
    const paper = targetDisplay.max_full_frame_nits > 150 ? Math.min(280, Math.round(targetDisplay.max_full_frame_nits * 0.45)) : 203;
    onUpdateVisual({
      ...visual,
      hdr_enabled: osHdrReady ? 1 : visual.hdr_enabled,
      hdr_peak_nits: peak,
      hdr_paper_white_nits: paper,
      hdr_ui_nits: paper,
    });
    onNotify(`Calibrated HDR bounds to ${peak} nits peak / ${paper} nits paper white from ${targetDisplay.device_name}.`);
  }

  async function handleDeployBridge() {
    if (!activeBuild) {
      onNotify("Select a local build in Build Manager before deploying the ReShade HDR bridge.", true);
      return;
    }
    try {
      const dest = await api.deployReshadeBridge(activeBuild.id);
      onNotify(`Staged VITweaksHDR.addon64 at ${dest}`);
    } catch (e) {
      onNotify(String(e), true);
    }
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">HDR Studio</h1>
          <p className="pane-sub">
            DXGI Advanced Color telemetry, scRGB / HDR10 PQ tone-curve shaping, and ReShade add-on deployment
          </p>
        </div>
        <div className="pane-actions">
          <span className={`badge ${liveConnected ? "badge-ok" : "badge-muted"}`}>
            {liveConnected ? "Live IPC active" : "Saved for next launch"}
          </span>
          <span className={`badge ${osHdrReady ? "badge-ok" : "badge-warn"}`}>
            {osHdrReady ? "Windows HDR Active" : "OS HDR Inactive (SDR Output)"}
          </span>
        </div>
      </header>

      {!osHdrReady && (
        <div className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Display HDR Status</h2>
            <span className="badge badge-warn">SDR Mode Detected</span>
          </div>
          <p className="panel-sub">
            {targetDisplay
              ? `${targetDisplay.device_name} is currently reporting ${targetDisplay.color_space_label || "SDR"}. Enable "Use HDR" in Windows Display Settings for genuine 10-bit HDR10 PQ or 16-bit scRGB output. SDR displays will not receive HDR metadata.`
              : "DXGI display enumeration is unavailable in browser preview or headless sessions."}
          </p>
        </div>
      )}

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Tone Mapping Transfer Curve</h2>
              <p className="panel-sub">{activeTonemap.label}: {activeTonemap.desc}</p>
            </div>
            <button type="button" className="btn btn-sm" onClick={calibrateFromEdid} disabled={!targetDisplay}>
              {I.sun({ width: 14, height: 14 })} Auto-Calibrate EDID
            </button>
          </div>

          <HdrCurveChart
            tonemapType={visual.hdr_tonemap_type}
            peakNits={visual.hdr_peak_nits}
            paperWhiteNits={visual.hdr_paper_white_nits}
            shoulderStart={visual.hdr_shoulder_start}
            whiteClip={visual.hdr_white_clip}
          />

          <div className="kv-list">
            <div className="kv-row">
              <span className="kv-key">Tone Mapper</span>
              <div className="seg" role="group" aria-label="HDR tone mapping operator">
                {TONEMAP_OPTIONS.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={`seg-btn ${visual.hdr_tonemap_type === t.id ? "is-active" : ""}`}
                    onClick={() => onUpdateVisual({ ...visual, hdr_tonemap_type: t.id })}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            </div>
            <div className="kv-row">
              <span className="kv-key">Target Monitor</span>
              <select
                className="select"
                style={{ width: "auto", minWidth: 200 }}
                aria-label="Target HDR monitor"
                value={visual.target_monitor_index}
                onChange={(e) => onUpdateVisual({ ...visual, target_monitor_index: Number(e.target.value) })}
              >
                {displays.length === 0 && <option value={0}>Primary Display (preview)</option>}
                {displays.map((d) => (
                  <option key={d.index} value={d.index}>
                    #{d.index + 1} {d.device_name} ({d.width}x{d.height} @ {d.refresh_hz}Hz)
                  </option>
                ))}
              </select>
            </div>
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Luminance &amp; Curve Controls</h2>
              <p className="panel-sub">Applied via VITweaksHook.asi post-swapchain pass or ReShade bridge</p>
            </div>
            <Switch
              checked={hdrActive}
              aria-label="Enable HDR processing"
              onCheckedChange={(checked) => onUpdateVisual({ ...visual, hdr_enabled: checked ? 1 : 0 })}
            />
          </div>

          <div className="setting-list">
            <div className={`setting-row ${!hdrActive ? "is-dimmed" : ""}`}>
              <div style={{ width: "100%" }}>
                {!hdrActive && <div className="setting-hint">Enable the HDR switch above to activate tone-curve overrides.</div>}
                <RangeSlider
                  id="hdr-peak-nits"
                  label="Peak Luminance"
                  value={visual.hdr_peak_nits}
                  min={250}
                  max={4000}
                  step={10}
                  unit=" nits"
                  precision={0}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_peak_nits: v })}
                />
                <RangeSlider
                  id="hdr-paper-white"
                  label="Paper White (Scene Diffuse)"
                  value={visual.hdr_paper_white_nits}
                  min={80}
                  max={500}
                  step={5}
                  unit=" nits"
                  precision={0}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_paper_white_nits: v })}
                />
                <RangeSlider
                  id="hdr-ui-nits"
                  label="HUD / UI Reference White"
                  value={visual.hdr_ui_nits}
                  min={80}
                  max={450}
                  step={5}
                  unit=" nits"
                  precision={0}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_ui_nits: v })}
                />
                <RangeSlider
                  id="hdr-shoulder"
                  label="Highlight Shoulder Start"
                  value={visual.hdr_shoulder_start}
                  min={0.2}
                  max={0.9}
                  step={0.01}
                  precision={2}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_shoulder_start: v })}
                />
                <RangeSlider
                  id="hdr-clip"
                  label="Scene White Clip (Linear Stops)"
                  value={visual.hdr_white_clip}
                  min={2}
                  max={25}
                  step={0.5}
                  precision={1}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_white_clip: v })}
                />
                <RangeSlider
                  id="hdr-black-floor"
                  label="OLED Black Floor Offset"
                  value={visual.hdr_black_floor_fix}
                  min={-0.05}
                  max={0.05}
                  step={0.002}
                  precision={3}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_black_floor_fix: v })}
                />
                <RangeSlider
                  id="hdr-vignette"
                  label="Lens Vignette Suppression"
                  value={visual.hdr_vignette_strength}
                  min={0}
                  max={1}
                  step={0.02}
                  precision={2}
                  onChange={(v) => onUpdateVisual({ ...visual, hdr_vignette_strength: v })}
                />
              </div>
            </div>
          </div>
        </section>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">DXGI Display Colorimetry</h2>
            <span className="badge mono">{targetDisplay ? targetDisplay.color_space_label : "No DXGI output"}</span>
          </div>
          {targetDisplay ? (
            <div className="kv-list">
              <div className="kv-row">
                <span className="kv-key">Color Depth &amp; Surface</span>
                <span className="kv-val mono">
                  {targetDisplay.bits_per_color}-bit · {targetDisplay.scrgb_active ? "scRGB Linear" : targetDisplay.hdr_active ? "HDR10 PQ" : "SDR Gamma 2.2"}
                </span>
              </div>
              <div className="kv-row">
                <span className="kv-key">Reported Luminance Window</span>
                <span className="kv-val mono">
                  min {targetDisplay.min_luminance_nits.toFixed(4)} / full {Math.round(targetDisplay.max_full_frame_nits)} / peak {Math.round(targetDisplay.max_luminance_nits)} nits
                </span>
              </div>
              {gamutSummary && (
                <>
                  <div className="kv-row">
                    <span className="kv-key">Red / Green Primaries (CIE xy)</span>
                    <span className="kv-val mono">R {gamutSummary.red} · G {gamutSummary.green}</span>
                  </div>
                  <div className="kv-row">
                    <span className="kv-key">Blue / White Point (CIE xy)</span>
                    <span className="kv-val mono">B {gamutSummary.blue} · W {gamutSummary.white}</span>
                  </div>
                </>
              )}
            </div>
          ) : (
            <div className="state-box">Hardware DXGI output telemetry requires launching VI Tweaks on Windows.</div>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Community HDR Add-on Bridge</h2>
            <span className="badge">{activeBuild ? activeBuild.family : "No build selected"}</span>
          </div>
          <p className="panel-sub">
            Stage VITweaksHDR.addon64 alongside ReShade 6.x in your selected build directory for in-pipeline HDR hooks, or pair with hdr-larp on compatible LarpCity/Vodka targets.
          </p>
          <div className="kv-list">
            <div className="kv-row">
              <span className="kv-key">Target Directory</span>
              <span className="kv-val mono">{activeBuild ? activeBuild.bin_dir : "Select a build first"}</span>
            </div>
            <div className="kv-row">
              <span className="kv-key">Pre-UI Inject Flag</span>
              <Switch
                checked={visual.pre_ui_hook_enabled === 1}
                aria-label="Enable Pre-UI hook"
                onCheckedChange={(checked) => onUpdateVisual({ ...visual, pre_ui_hook_enabled: checked ? 1 : 0 })}
              />
            </div>
          </div>
          <div className="btn-row">
            <button type="button" className="btn btn-primary" disabled={!activeBuild} onClick={() => void handleDeployBridge()}>
              {I.download({ width: 14, height: 14 })} Deploy ReShade HDR Bridge
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
