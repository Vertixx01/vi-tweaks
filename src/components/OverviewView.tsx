import type {
  AppConfig,
  BuildTweaksProfile,
  DetectedBuild,
  DiscoveryReport,
  DriverCacheEntry,
  HardwareReport,
  HardwareSensorSnapshot,
  LiveTelemetrySnapshot,
  NavPage,
  OptimizationGoal,
  PortWatchSnapshot,
} from "../types";
import { LineChart, ScoreBar } from "./charts";
import { I } from "./icons";

interface OverviewProps {
  hardware: HardwareReport | null;
  discovery: DiscoveryReport | null;
  config: AppConfig | null;
  activeBuild: DetectedBuild | null;
  profile: BuildTweaksProfile | null;
  sensors: HardwareSensorSnapshot | null;
  driverCaches: DriverCacheEntry[];
  liveSnapshots: LiveTelemetrySnapshot[];
  fpsHistory: number[];
  logs: string[];
  scanning: boolean;
  portwatch: PortWatchSnapshot | null;
  canLaunch: boolean;
  launchBlockReason: string | null;
  onNavigate: (page: NavPage) => void;
  onRescan: () => void;
  onLaunch: () => void;
  onStop: (pid: number) => void;
  onQuickGoal: (goal: OptimizationGoal) => void;
  onRunDiagnostics: () => void;
}

const GOALS: { id: OptimizationGoal; label: string }[] = [
  { id: "Performance", label: "Performance" },
  { id: "Balanced", label: "Balanced" },
  { id: "Quality", label: "Quality" },
  { id: "UltraQuality", label: "Ultra" },
];

export function OverviewView(p: OverviewProps) {
  const gpu = p.hardware ? p.hardware.gpus[p.hardware.primary_gpu_index] ?? p.hardware.gpus[0] : null;
  const live = p.liveSnapshots[0] ?? null;
  const s = p.sensors;

  const matchedCommunity = p.activeBuild?.portwatch_id
    ? p.portwatch?.builds.find((b) => b.id === p.activeBuild?.portwatch_id) ?? null
    : null;

  const totalDriverBytes = p.driverCaches.filter((c) => c.exists).reduce((sum, c) => sum + c.total_bytes, 0);
  const totalDriverMb = (totalDriverBytes / (1024 * 1024)).toFixed(1);
  const vramGb = gpu ? gpu.dedicated_vram_mb / 1024 : null;
  const ramGb = p.hardware ? p.hardware.system_ram_mb / 1024 : null;

  return (
    <div className="pane-inner">
      <section className="hero">
        <div className="hero-top">
          <div>
            <h1 className="hero-title">
              {p.activeBuild ? p.activeBuild.name : "No GTA VI Build Selected"}
            </h1>
            <p className="hero-meta">
              {p.activeBuild
                ? `${p.activeBuild.family} · ${p.activeBuild.pe_file_version ?? p.activeBuild.version_tag ?? "untagged"} · ${p.config?.game_exe ?? "No game executable bound"}`
                : "Scan local drives in Build Manager to detect unofficial GTA VI runners and game copies."}
            </p>
          </div>
          <div className="hero-actions">
            {p.activeBuild && (
              <span className={`badge ${p.activeBuild.confidence === "high" ? "badge-ok" : "badge-warn"}`}>
                {p.activeBuild.confidence} detection
              </span>
            )}
            {matchedCommunity && (
              <span className="badge badge-accent" title="Community-reported status from PortWatch">
                PortWatch: {matchedCommunity.status}
              </span>
            )}
            <button type="button" className="btn btn-sm" onClick={p.onRescan} disabled={p.scanning}>
              {I.scan({ width: 14, height: 14 })} {p.scanning ? "Scanning..." : "Scan"}
            </button>
            <button type="button" className="btn btn-sm" onClick={p.onRunDiagnostics}>
              {I.shield({ width: 14, height: 14 })} Diagnostics
            </button>
            {live ? (
              <button type="button" className="btn btn-sm btn-danger" onClick={() => p.onStop(live.pid)}>
                {I.stop({ width: 14, height: 14 })} Stop PID {live.pid}
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-sm btn-primary"
                disabled={!p.canLaunch}
                title={p.launchBlockReason ?? "Launch active build"}
                onClick={p.onLaunch}
              >
                {I.play({ width: 14, height: 14 })} Play
              </button>
            )}
          </div>
        </div>

        {p.launchBlockReason && !live && (
          <div className="setting-hint">{p.launchBlockReason}</div>
        )}
      </section>

      <div className="kpi-grid">
        <div className="kpi">
          <span className="kpi-label">GPU &amp; Thermal</span>
          <span className="kpi-val">
            {s?.gpu_temp_c !== null && s?.gpu_temp_c !== undefined
              ? `${s.gpu_temp_c} C · ${s.gpu_util_pct ?? "--"}%`
              : gpu ? `${Math.round(gpu.dedicated_vram_mb / 1024)} GB VRAM` : "Unavailable"}
          </span>
          <span className="kpi-sub">
            {gpu
              ? `${gpu.name}${gpu.architecture_hint ? ` · ${gpu.architecture_hint}` : ""}`
              : "Desktop probe required"}
          </span>
        </div>

        <div className="kpi">
          <span className="kpi-label">CPU &amp; System RAM</span>
          <span className="kpi-val">
            {s?.cpu_usage_pct !== null && s?.cpu_usage_pct !== undefined
              ? `${s.cpu_usage_pct.toFixed(0)}% CPU`
              : p.hardware ? `${p.hardware.logical_cores} Threads` : "Unavailable"}
          </span>
          <span className="kpi-sub">
            {s
              ? `RAM ${(s.ram_used_mb / 1024).toFixed(1)} / ${(s.ram_total_mb / 1024).toFixed(1)} GB (${s.ram_used_pct.toFixed(0)}%)`
              : p.hardware ? `${Math.round(p.hardware.system_ram_mb / 1024)} GB System RAM` : "Memory unavailable"}
          </span>
        </div>

        <div className="kpi">
          <span className="kpi-label">In-Game Frame Telemetry</span>
          <span className="kpi-val">
            {live ? `${live.fps_avg.toFixed(1)} FPS` : "Game Idle"}
          </span>
          <span className="kpi-sub">
            {live
              ? `1% low ${live.fps_1_low.toFixed(1)} · ${live.frametime_ms.toFixed(1)} ms · VRAM ${live.vram_used_mb} MB`
              : "Starts streaming when game launches with VITweaksHook"}
          </span>
        </div>

        <div className="kpi">
          <span className="kpi-label">Driver &amp; Build Caches</span>
          <span className="kpi-val">
            {p.driverCaches.length > 0 ? `${totalDriverMb} MB` : "Not Scanned"}
          </span>
          <span className="kpi-sub">
            {p.activeBuild?.cache_dir
              ? `Driver caches (${p.driverCaches.filter((c) => c.exists).length}) + build cache`
              : "Select a build to inspect local PSO cache"}
          </span>
        </div>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Live FPS &amp; Quick Profile</h2>
              <p className="panel-sub">Switch hardware target goal or inspect real-time frame cadence</p>
            </div>
            <div className="seg" role="group" aria-label="Quick optimization goal">
              {GOALS.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  className={`seg-btn ${p.profile?.goal === g.id ? "is-active" : ""}`}
                  disabled={!p.activeBuild}
                  onClick={() => p.onQuickGoal(g.id)}
                >
                  {g.label}
                </button>
              ))}
            </div>
          </div>

          <LineChart
            data={p.fpsHistory}
            label="Instantaneous FPS"
            unit=" FPS"
            height={130}
            emptyText="Live FPS graph activates automatically once the game initializes DX12 SwapChain."
          />

          {p.profile && (
            <div className="kv-list">
              <div className="kv-row">
                <span className="kv-key">Upscaling &amp; Frame Gen</span>
                <span className="kv-val mono">
                  {p.profile.upscaler.toUpperCase()} ({p.profile.upscaler_mode}) · FG {p.profile.frame_generator.toUpperCase()} {p.profile.frame_generator !== "off" ? `${p.profile.fg_multiplier}x` : ""}
                </span>
              </div>
              <div className="kv-row">
                <span className="kv-key">Resolution &amp; Window</span>
                <span className="kv-val mono">
                  {p.profile.resolution} · {p.profile.borderless ? "Borderless" : "Windowed"} · Cap {p.profile.frame_rate === 0 ? "Uncapped" : `${p.profile.frame_rate} FPS`}
                </span>
              </div>
            </div>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Compatibility Fit &amp; Quick Actions</h2>
              <p className="panel-sub">
                {matchedCommunity
                  ? `Joined against community-reported baseline "${matchedCommunity.name}"`
                  : "Local discovery counts & hardware fit"}
              </p>
            </div>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("community")}>
              Community Intel
            </button>
          </div>

          {matchedCommunity ? (
            <div className="kv-list">
              <div className="kv-row">
                <span className="kv-key">VRAM vs Community Median</span>
                <span className={`kv-val badge ${vramGb && matchedCommunity.vram_gb && vramGb < matchedCommunity.vram_gb ? "badge-warn" : "badge-ok"}`}>
                  {vramGb ? `${vramGb.toFixed(1)} GB local` : "GPU unknown"} vs {matchedCommunity.vram_gb ?? "?"} GB reported
                </span>
              </div>
              <div className="kv-row">
                <span className="kv-key">RAM vs Community Median</span>
                <span className={`kv-val badge ${ramGb && matchedCommunity.ram_gb && ramGb < matchedCommunity.ram_gb ? "badge-warn" : "badge-ok"}`}>
                  {ramGb ? `${ramGb.toFixed(0)} GB local` : "RAM unknown"} vs {matchedCommunity.ram_gb ?? "?"} GB reported
                </span>
              </div>
              <ScoreBar label="Site Score" value={matchedCommunity.site_score} max={100} />
              <ScoreBar label="Works Share" value={matchedCommunity.works_share !== null ? matchedCommunity.works_share * 100 : null} max={100} />
            </div>
          ) : (
            <div className="kv-list">
              <div className="kv-row">
                <span className="kv-key">Detected Game Copies</span>
                <span className="kv-val mono">{p.discovery?.games.length ?? 0}</span>
              </div>
              <div className="kv-row">
                <span className="kv-key">Detected Runner Builds</span>
                <span className="kv-val mono">{p.discovery?.builds.length ?? 0}</span>
              </div>
              <div className="kv-row">
                <span className="kv-key">PortWatch Community Dataset</span>
                <span className="kv-val mono">
                  {p.portwatch ? `${p.portwatch.builds.length} builds · ${p.portwatch.mods.length} mods` : "Not synced yet"}
                </span>
              </div>
            </div>
          )}

          <div className="btn-row">
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("builds")}>Build Manager</button>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("visuals")}>Visual Studio</button>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("hdr")}>HDR Studio</button>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("shaders")}>Shader Cache</button>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("upscaling")}>Upscaling &amp; FG</button>
            <button type="button" className="btn btn-sm" onClick={() => p.onNavigate("mods")}>Mod Hub</button>
          </div>
        </section>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Recent Runner Activity</h2>
            <span className="badge mono">{p.logs.length} lines</span>
          </div>
          {p.logs.length === 0 ? (
            <div className="chart-empty">No runner output recorded in this session yet.</div>
          ) : (
            <pre className="console-log">{p.logs.slice(-14).join("\n")}</pre>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Top Community Reported Builds</h2>
            <span className="badge">Community-reported (PortWatch)</span>
          </div>
          {p.portwatch && p.portwatch.builds.length > 0 ? (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Build</th>
                    <th>Status</th>
                    <th className="num">Score</th>
                    <th className="num">Avg FPS</th>
                    <th className="num">Reports</th>
                  </tr>
                </thead>
                <tbody>
                  {p.portwatch.builds.slice(0, 5).map((b) => (
                    <tr key={b.id}>
                      <td>{b.name}</td>
                      <td><span className="badge">{b.status}</span></td>
                      <td className="num">{b.site_score !== null ? b.site_score.toFixed(1) : "--"}</td>
                      <td className="num">{b.avg_fps !== null ? `${b.avg_fps.toFixed(0)}` : "--"}</td>
                      <td className="num">{b.reports}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <div className="chart-empty">Sync PortWatch datasets on the left rail or Community Intel page.</div>
          )}
        </section>
      </div>
    </div>
  );
}
