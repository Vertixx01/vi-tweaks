import { useEffect, useState } from "react";
import { api, isTauriRuntime, saveFile } from "../api";
import type {
  BuildSummaryRow,
  HardwareSensorSnapshot,
  LiveTelemetrySnapshot,
  PerfSessionRecord,
} from "../types";
import { LineChart } from "./charts";
import { I } from "./icons";

interface PerformanceViewProps {
  sensors: HardwareSensorSnapshot | null;
  cpuHistory: number[];
  gpuTempHistory: number[];
  liveSnapshots: LiveTelemetrySnapshot[];
  fpsHistory: number[];
  frametimeHistory: number[];
  vramHistory: number[];
  onNotify: (msg: string, isErr?: boolean) => void;
}

export function PerformanceView(p: PerformanceViewProps) {
  const [summaries, setSummaries] = useState<BuildSummaryRow[]>([]);
  const [sessions, setSessions] = useState<PerfSessionRecord[]>([]);
  const [filterBuildId, setFilterBuildId] = useState<string>("");

  async function refreshHistory() {
    if (!isTauriRuntime()) return;
    try {
      const [sum, sess] = await Promise.all([
        api.summarizePerfByBuild(),
        api.listPerfSessions(filterBuildId || undefined),
      ]);
      setSummaries(sum);
      setSessions(sess);
    } catch (e) {
      p.onNotify(String(e), true);
    }
  }

  useEffect(() => {
    void refreshHistory();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filterBuildId]);

  async function handleExportCsv(sessionId: number) {
    try {
      const dest = await saveFile("Export FrameView CSV", `vitweaks-session-${sessionId}.csv`, [{ name: "CSV", extensions: ["csv"] }]);
      if (!dest) return;
      await api.exportPerfCsv(sessionId, dest);
      p.onNotify(`Exported session #${sessionId} telemetry to ${dest}.`);
    } catch (e) {
      p.onNotify(String(e), true);
    }
  }

  const live = p.liveSnapshots[0] ?? null;
  const s = p.sensors;

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Performance Monitor &amp; Benchmarks</h1>
          <p className="pane-sub">
            Live OS + NVML GPU sensor probes paired with DX12 SwapChain frame cadence and SQLite session history
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" onClick={() => void refreshHistory()}>
            {I.refresh({ width: 13, height: 13 })} Refresh Records
          </button>
        </div>
      </header>

      <div className="kpi-grid">
        <div className="kpi">
          <span className="kpi-label">Live Game FPS / 1% Low</span>
          <span className="kpi-val">{live ? `${live.fps_avg.toFixed(1)} FPS` : "Unavailable"}</span>
          <span className="kpi-sub">
            {live ? `1% ${live.fps_1_low.toFixed(1)} · 0.1% ${live.fps_0_1_low.toFixed(1)} · ${live.frametime_ms.toFixed(1)} ms` : "Launch game with hook enabled"}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">GPU Temp &amp; Utilization</span>
          <span className="kpi-val">
            {s?.gpu_temp_c !== null && s?.gpu_temp_c !== undefined ? `${s.gpu_temp_c} C` : "Unavailable"}
          </span>
          <span className="kpi-sub">
            {s?.gpu_provider
              ? `Load ${s.gpu_util_pct ?? "--"}% · Power ${s.gpu_power_w !== null ? `${s.gpu_power_w.toFixed(0)}W` : "--"} · Clock ${s.gpu_clock_mhz ?? "--"} MHz`
              : "NVML sensor provider unavailable"}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">GPU VRAM &amp; Clocks</span>
          <span className="kpi-val">
            {s?.gpu_vram_used_mb !== null && s?.gpu_vram_used_mb !== undefined && s.gpu_vram_total_mb
              ? `${s.gpu_vram_used_mb} / ${s.gpu_vram_total_mb} MB`
              : live ? `${live.vram_used_mb} / ${live.vram_budget_mb} MB` : "Unavailable"}
          </span>
          <span className="kpi-sub">
            {s?.gpu_mem_clock_mhz !== null && s?.gpu_mem_clock_mhz !== undefined
              ? `Mem ${s.gpu_mem_clock_mhz} MHz · Fan ${s.gpu_fan_pct !== null ? `${s.gpu_fan_pct}%` : "auto"}`
              : "Memory clock unavailable"}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">CPU Load &amp; System RAM</span>
          <span className="kpi-val">
            {s?.cpu_usage_pct !== null && s?.cpu_usage_pct !== undefined ? `${s.cpu_usage_pct.toFixed(1)}%` : "Unavailable"}
          </span>
          <span className="kpi-sub">
            {s ? `RAM ${s.ram_used_mb} / ${s.ram_total_mb} MB (${s.ram_used_pct.toFixed(0)}%)` : "Host memory probe inactive"}
          </span>
        </div>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head"><h2 className="panel-title">In-Game FPS (SwapChain Present)</h2></div>
          <LineChart data={p.fpsHistory} label="FPS" unit=" FPS" emptyText="Unavailable until game renders frames via VITweaksHook.asi." />
        </section>
        <section className="panel">
          <div className="panel-head"><h2 className="panel-title">Frame Time (ms) &amp; Hitches</h2></div>
          <LineChart data={p.frametimeHistory} label="Frame Time" unit=" ms" emptyText="Unavailable until game renders frames via VITweaksHook.asi." />
        </section>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head"><h2 className="panel-title">Host CPU Utilization (%)</h2></div>
          <LineChart data={p.cpuHistory} label="CPU %" unit="%" emptyText="Host CPU history populates live in desktop mode." />
        </section>
        <section className="panel">
          <div className="panel-head"><h2 className="panel-title">GPU Temperature (C)</h2></div>
          <LineChart data={p.gpuTempHistory} label="GPU Temp" unit=" C" emptyText="NVML thermal telemetry unavailable on this adapter/session." />
        </section>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Per-Build Local Summary ({summaries.length})</h2>
            <span className="badge badge-ok">Locally measured</span>
          </div>
          {summaries.length === 0 ? (
            <div className="chart-empty">No completed game telemetry sessions logged to SQLite yet.</div>
          ) : (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Build</th>
                    <th className="num">Runs</th>
                    <th className="num">Best Avg</th>
                    <th className="num">Avg 1% Low</th>
                    <th className="num">Peak VRAM</th>
                  </tr>
                </thead>
                <tbody>
                  {summaries.map((r) => (
                    <tr key={r.build_id}>
                      <td><strong>{r.build_name}</strong> <span className="badge">{r.build_family}</span></td>
                      <td className="num">{r.run_count}</td>
                      <td className="num">{r.best_avg_fps.toFixed(1)}</td>
                      <td className="num">{r.avg_1_low_fps.toFixed(1)}</td>
                      <td className="num">{r.avg_peak_vram_mb.toFixed(0)} MB</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Recorded Sessions ({sessions.length})</h2>
            <input
              type="text"
              className="input"
              style={{ width: 170 }}
              placeholder="Filter build id..."
              value={filterBuildId}
              onChange={(e) => setFilterBuildId(e.target.value)}
            />
          </div>
          {sessions.length === 0 ? (
            <div className="chart-empty">Sessions record automatically when a monitored build exits cleanly.</div>
          ) : (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Build &amp; Config</th>
                    <th className="num">Avg FPS</th>
                    <th className="num">1% Low</th>
                    <th className="num">Duration</th>
                    <th>Export</th>
                  </tr>
                </thead>
                <tbody>
                  {sessions.slice(0, 12).map((rec) => (
                    <tr key={rec.id}>
                      <td>
                        <div><strong>{rec.build_name}</strong></div>
                        <div className="mono subtle" style={{ fontSize: 11 }}>{rec.resolution} · {rec.upscaler} · {rec.frame_gen}</div>
                      </td>
                      <td className="num">{rec.avg_fps.toFixed(1)}</td>
                      <td className="num">{rec.fps_1_low.toFixed(1)}</td>
                      <td className="num">{rec.duration_s}s</td>
                      <td>
                        <button type="button" className="btn btn-sm" onClick={() => void handleExportCsv(rec.id)}>
                          {I.download({ width: 12, height: 12 })} CSV
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
