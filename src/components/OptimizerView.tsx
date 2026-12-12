import { useEffect, useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, isTauriRuntime } from "../api";
import type {
  BuildTweaksProfile,
  DetectedBuild,
  HardwareReport,
  OptimizationGoal,
  ProfileRecommendation,
} from "../types";
import { ConfirmDialog } from "./ConfirmDialog";
import { I } from "./icons";

interface OptimizerViewProps {
  hardware: HardwareReport | null;
  build: DetectedBuild | null;
  profile: BuildTweaksProfile | null;
  onChangeProfile: (next: BuildTweaksProfile) => void;
  onApplyGoal: (goal: OptimizationGoal) => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

const GOALS: { id: OptimizationGoal; label: string; desc: string }[] = [
  { id: "Performance", label: "Performance", desc: "Maximize frame rate and trim VRAM spikes on 8 GB cards" },
  { id: "Balanced", label: "Balanced", desc: "Hardware-matched sweet spot balancing sharpness and 1% lows" },
  { id: "Quality", label: "Quality", desc: "Native-leaning sampling, full textures, higher RT budget" },
  { id: "UltraQuality", label: "Ultra Quality", desc: "Native Series X assets and high hardware RT for 16 GB+ GPUs" },
];

export function OptimizerView({
  hardware,
  build,
  profile,
  onChangeProfile,
  onApplyGoal,
  onNotify,
}: OptimizerViewProps) {
  const [recs, setRecs] = useState<ProfileRecommendation[]>([]);
  const [confirmKind, setConfirmKind] = useState<"nv" | "defender" | null>(null);
  const [busy, setBusy] = useState(false);

  const gpu = hardware ? hardware.gpus[hardware.primary_gpu_index] ?? hardware.gpus[0] : null;
  const disp = hardware?.displays[0] ?? null;
  const isAmd = gpu?.vendor === "Amd";

  useEffect(() => {
    let active = true;
    async function loadExplain() {
      if (!build || !profile || !isTauriRuntime()) {
        setRecs([]);
        return;
      }
      try {
        const list = await api.explainProfile(build.id, profile);
        if (active) setRecs(list);
      } catch {
        if (active) setRecs([]);
      }
    }
    void loadExplain();
    return () => { active = false; };
  }, [build, profile]);

  async function runConfirmAction() {
    if (!build || !profile) return;
    setBusy(true);
    try {
      if (confirmKind === "nv") {
        await api.runNvProfile(build.exe_path, profile.stream_budget_mb ?? 3072);
        onNotify("Applied NVIDIA Profile Inspector driver rule.");
      } else if (confirmKind === "defender") {
        if (!build.cache_dir) {
          onNotify("Selected build has no cache directory to exclude.", true);
        } else {
          await api.runDefenderExclusion(build.cache_dir);
          onNotify(`Added Defender exclusion for ${build.cache_dir}`);
        }
      }
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(false);
      setConfirmKind(null);
    }
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Hardware Optimization Center</h1>
          <p className="pane-sub">
            GPU-architecture, VRAM tier, display resolution, and build-specific tuning with full impact rationales
          </p>
        </div>
        <div className="pane-actions">
          <div className="seg" role="group" aria-label="Optimization Goal">
            {GOALS.map((g) => (
              <button
                key={g.id}
                type="button"
                className={`seg-btn ${profile?.goal === g.id ? "is-active" : ""}`}
                disabled={!build}
                title={g.desc}
                onClick={() => onApplyGoal(g.id)}
              >
                {g.label}
              </button>
            ))}
          </div>
        </div>
      </header>

      <div className="kpi-grid">
        <div className="kpi">
          <span className="kpi-label">Detected Adapter</span>
          <span className="kpi-val">{gpu ? `${Math.round(gpu.dedicated_vram_mb / 1024)} GB` : "Preview"}</span>
          <span className="kpi-sub">{gpu ? `${gpu.name} · ${gpu.architecture_hint}` : "Launch desktop exe to probe"}</span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Capabilities</span>
          <span className="kpi-val">{gpu ? (gpu.supports_dxr_1_1 ? "DXR 1.1 Ready" : "Raster Only") : "Unknown"}</span>
          <span className="kpi-sub">
            {gpu ? `DX12.2: ${gpu.supports_dx12_2 ? "Yes" : "No"} · Mesh: ${gpu.supports_mesh_shaders ? "Yes" : "No"} · Drv ${gpu.driver_version || "--"}` : ""}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Host Display &amp; Memory</span>
          <span className="kpi-val">{disp ? `${disp.width}x${disp.height}` : "Unknown"}</span>
          <span className="kpi-sub">
            {hardware ? `${Math.round(hardware.system_ram_mb / 1024)} GB RAM · ${hardware.logical_cores} threads` : ""}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Active Tier</span>
          <span className="kpi-val">{profile ? profile.tier : "None"}</span>
          <span className="kpi-sub">{build ? `${build.name} (${build.family})` : "Select a build first"}</span>
        </div>
      </div>

      {!build || !profile ? (
        <div className="state-box">Select a build in Build Manager to edit or compute optimization profiles.</div>
      ) : (
        <>
          <div className="grid-2">
            <section className="panel">
              <div className="panel-head">
                <h2 className="panel-title">Core Rendering &amp; Memory Parameters</h2>
                <span className="badge mono">{profile.console_mode}</span>
              </div>
              <div className="setting-list">
                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Console Budget Baseline</span>
                    <span className="setting-desc">Maps runner config pool to Series S (8 GB safe) or Series X</span>
                  </div>
                  <div className="seg">
                    {(["series-s", "series-x"] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        className={`seg-btn ${profile.console_mode === m ? "is-active" : ""}`}
                        onClick={() => onChangeProfile({ ...profile, goal: "Custom", console_mode: m })}
                      >
                        {m === "series-s" ? "Series S" : "Series X"}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Render Output Resolution</span>
                    <span className="setting-desc">Overrides runner INI display target</span>
                  </div>
                  <select
                    className="select"
                    style={{ width: 170 }}
                    value={profile.resolution}
                    onChange={(e) => onChangeProfile({ ...profile, goal: "Custom", resolution: e.target.value })}
                  >
                    <option value="default">Runner Default</option>
                    <option value="1920x1080">1920 x 1080</option>
                    <option value="2560x1440">2560 x 1440</option>
                    <option value="3440x1440">3440 x 1440</option>
                    <option value="3840x2160">3840 x 2160</option>
                  </select>
                </div>

                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Frame Rate Cap</span>
                    <span className="setting-desc">Reduces GPU power spikes and thermal throttling</span>
                  </div>
                  <div className="seg">
                    {[0, 40, 60, 120].map((fps) => (
                      <button
                        key={fps}
                        type="button"
                        className={`seg-btn ${profile.frame_rate === fps ? "is-active" : ""}`}
                        onClick={() => onChangeProfile({ ...profile, goal: "Custom", frame_rate: fps })}
                      >
                        {fps === 0 ? "Off" : `${fps}`}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Texture Detail Mip Bias</span>
                    <span className="setting-desc">Drops top mip levels on tight 8 GB cards</span>
                  </div>
                  <select
                    className="select"
                    style={{ width: 170 }}
                    value={profile.texture_detail}
                    onChange={(e) => onChangeProfile({ ...profile, goal: "Custom", texture_detail: e.target.value })}
                  >
                    <option value="full">Full (Native)</option>
                    <option value="1 level down">1 Level Down</option>
                    <option value="2 levels down">2 Levels Down</option>
                  </select>
                </div>

                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Ray Tracing Mode</span>
                    <span className="setting-desc">Select software BVH fallback or hardware DXR</span>
                  </div>
                  <div className="seg">
                    {(["off", "software", "hardware"] as const).map((rt) => (
                      <button
                        key={rt}
                        type="button"
                        className={`seg-btn ${profile.ray_tracing === rt ? "is-active" : ""}`}
                        onClick={() => onChangeProfile({ ...profile, goal: "Custom", ray_tracing: rt })}
                      >
                        {rt}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-copy">
                    <span className="setting-title">Small-Card Tight Memory Policy</span>
                    <span className="setting-desc">Caps segment heap pressure to avoid PCIe shared-RAM stutter</span>
                  </div>
                  <Switch
                    checked={profile.small_card_policy}
                    aria-label="Small-Card Tight Memory Policy"
                    onCheckedChange={(checked) => onChangeProfile({ ...profile, goal: "Custom", small_card_policy: checked })}
                  />
                </div>
              </div>
            </section>

            <section className="panel">
              <div className="panel-head">
                <h2 className="panel-title">Post-FX Strippers, RDNA Guards &amp; System Hooks</h2>
                <span className="badge">{profile.inject_vi_tweaks_hook ? "Hook Enabled" : "Hook Off"}</span>
              </div>

              <div className="setting-list">
                {(
                  [
                    ["strip_motion_blur", "Strip Motion Blur"],
                    ["strip_depth_of_field", "Strip Depth of Field"],
                    ["strip_vignette", "Strip Camera Vignette"],
                    ["strip_dark_edges", "Strip Dark Edges"],
                    ["skip_intro", "Skip Intro Splash Movies"],
                    ["inject_vi_tweaks_hook", "Inject VITweaksHook.asi on Launch"],
                  ] as const
                ).map(([key, label]) => (
                  <div key={key} className="setting-row">
                    <span className="setting-title">{label}</span>
                    <Switch
                      checked={profile[key]}
                      aria-label={label}
                      onCheckedChange={(checked) => onChangeProfile({ ...profile, [key]: checked })}
                    />
                  </div>
                ))}

                <div className={`setting-row ${!isAmd ? "is-dimmed" : ""}`}>
                  <div className="setting-copy">
                    <span className="setting-title">AMD RDNA Shader Wave Guards</span>
                    <span className="setting-desc">Enables NO_LIVE_QUADS + HEAP_FIRST_LANE + compiler guard env</span>
                    {!isAmd && <span className="setting-hint">Only required when an AMD Radeon GPU is active.</span>}
                  </div>
                  <Switch
                    checked={profile.amd_no_live_quads}
                    aria-label="AMD RDNA shader guards"
                    onCheckedChange={(checked) =>
                      onChangeProfile({
                        ...profile,
                        amd_no_live_quads: checked,
                        amd_heap_first_lane: checked,
                        amd_compiler_guard: checked,
                      })
                    }
                  />
                </div>
              </div>

              <div className="btn-row">
                <button type="button" className="btn btn-sm" onClick={() => setConfirmKind("nv")}>
                  Apply NVIDIA ReBAR / Heap Rule
                </button>
                <button type="button" className="btn btn-sm" onClick={() => setConfirmKind("defender")}>
                  {I.shield({ width: 13, height: 13 })} Add Defender Cache Exclusion
                </button>
              </div>
            </section>
          </div>

          <section className="panel">
            <div className="panel-head">
              <div>
                <h2 className="panel-title">Recommendation Impact Ledger ({recs.length})</h2>
                <p className="panel-sub">Transparent breakdown of every active tweak, hardware rationale, trade-off, and build support</p>
              </div>
            </div>
            {recs.length === 0 ? (
              <div className="chart-empty">No profile recommendations available in preview mode.</div>
            ) : (
              <div className="rec-grid">
                {recs.map((r) => (
                  <article key={r.setting_key} className="rec-card">
                    <div className="rec-head">
                      <strong>{r.label}</strong>
                      <span className={`badge ${r.reversible ? "badge-ok" : "badge-warn"}`}>
                        {r.reversible ? "Reversible" : "Persistent"}
                      </span>
                    </div>
                    <div className="rec-fields">
                      <div className="rec-field"><span className="rec-label">What changes</span><span>{r.what_changes}</span></div>
                      <div className="rec-field"><span className="rec-label">Why</span><span>{r.why_changes}</span></div>
                      <div className="rec-field"><span className="rec-label">Benefit</span><span>{r.expected_benefit}</span></div>
                      <div className="rec-field"><span className="rec-label">Downside</span><span>{r.potential_downside}</span></div>
                      <div className="rec-field"><span className="rec-label">Supported builds</span><span className="mono">{r.supported_builds}</span></div>
                    </div>
                  </article>
                ))}
              </div>
            )}
          </section>
        </>
      )}

      <ConfirmDialog
        open={confirmKind !== null}
        title={confirmKind === "nv" ? "Apply NVIDIA Profile Inspector Rule?" : "Add Windows Defender Folder Exclusion?"}
        body={
          confirmKind === "nv"
            ? "Runs nvidiaProfileInspector.exe (if present in Tools/Vault) or writes driver hint for this runner executable. Reversible in NVIDIA Profile Inspector."
            : `Requests PowerShell Add-MpPreference -ExclusionPath for "${build?.cache_dir ?? ""}" to avoid AV scanning spikes during PSO cache writes.`
        }
        confirmLabel={confirmKind === "nv" ? "Apply Driver Rule" : "Add Exclusion"}
        busy={busy}
        onConfirm={() => void runConfirmAction()}
        onCancel={() => setConfirmKind(null)}
      />
    </div>
  );
}
