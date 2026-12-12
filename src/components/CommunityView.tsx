import { useMemo, useState } from "react";
import { openExternal } from "../api";
import type { PortWatchBuildBaseline, PortWatchSnapshot } from "../types";
import { ScoreBar } from "./charts";
import { I } from "./icons";

interface CommunityProps {
  snapshot: PortWatchSnapshot | null;
  loading: boolean;
  syncEnabled: boolean;
  onRefresh: (allowNetwork: boolean) => void;
}

type SortKey = "score" | "fps" | "reports" | "works";

export function CommunityView({ snapshot, loading, syncEnabled, onRefresh }: CommunityProps) {
  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");
  const [sortBy, setSortBy] = useState<SortKey>("score");
  const [compareIds, setCompareIds] = useState<string[]>([]);

  const builds = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = (snapshot?.builds ?? []).filter((b) => {
      if (statusFilter !== "all" && b.status.toLowerCase() !== statusFilter) return false;
      if (!q) return true;
      return b.name.toLowerCase().includes(q) || b.id.toLowerCase().includes(q) || (b.repo ?? "").toLowerCase().includes(q);
    });
    return [...list].sort((a, b) => {
      if (sortBy === "fps") return (b.avg_fps ?? -1) - (a.avg_fps ?? -1);
      if (sortBy === "reports") return b.reports - a.reports;
      if (sortBy === "works") return (b.works_share ?? -1) - (a.works_share ?? -1);
      return (b.site_score ?? -1) - (a.site_score ?? -1);
    });
  }, [snapshot, query, statusFilter, sortBy]);

  const compared = useMemo(
    () => compareIds.map((id) => (snapshot?.builds ?? []).find((b) => b.id === id)).filter((x): x is PortWatchBuildBaseline => Boolean(x)),
    [compareIds, snapshot]
  );

  function toggleCompare(id: string) {
    setCompareIds((prev) => {
      if (prev.includes(id)) return prev.filter((x) => x !== id);
      if (prev.length >= 3) return [...prev.slice(1), id];
      return [...prev, id];
    });
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Community Build Intelligence</h1>
          <p className="pane-sub">
            Aggregated community reports from PortWatch (`community.json`). Scores reflect heterogeneous user hardware, not lab-controlled parity benchmarks.
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" disabled={loading} onClick={() => onRefresh(false)}>
            Load Cached Snapshot
          </button>
          <button type="button" className="btn btn-sm btn-primary" disabled={loading || !syncEnabled} onClick={() => onRefresh(true)}>
            {I.refresh({ width: 13, height: 13 })} {loading ? "Syncing..." : "Sync Live Dataset"}
          </button>
        </div>
      </header>

      <div className="kpi-grid">
        <div className="kpi">
          <span className="kpi-label">Tracked Builds</span>
          <span className="kpi-val">{snapshot?.builds.length ?? 0}</span>
          <span className="kpi-sub">
            {snapshot ? `Source: ${snapshot.from_cache ? "Local Snapshot" : "Live Sync"}` : "No dataset loaded"}
          </span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Community Sample Size</span>
          <span className="kpi-val">{snapshot?.totals_reports ?? 0}</span>
          <span className="kpi-sub">{snapshot?.totals_testers ?? 0} unique testers reported</span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Dataset Updated</span>
          <span className="kpi-val" style={{ fontSize: 13.5 }}>{snapshot?.updated ? snapshot.updated.slice(0, 16) : "--"}</span>
          <span className="kpi-sub">{snapshot?.note ?? "Strict TLS verified"}</span>
        </div>
        <div className="kpi">
          <span className="kpi-label">Reference Lab Rig</span>
          <span className="kpi-val" style={{ fontSize: 13.5 }}>1440p -&gt; 4K</span>
          <span className="kpi-sub truncate" title={snapshot?.reference ?? ""}>
            {snapshot?.reference ?? "Community reference not reported"}
          </span>
        </div>
      </div>

      {compared.length > 0 && (
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Side-by-Side Comparison ({compared.length}/3)</h2>
              <p className="panel-sub">Community-reported measurements across selected builds</p>
            </div>
            <button type="button" className="btn btn-sm" onClick={() => setCompareIds([])}>Clear Compare</button>
          </div>
          <div className="grid-3">
            {compared.map((b) => (
              <div key={b.id} className="rec-card">
                <div className="rec-head">
                  <strong>{b.name}</strong>
                  <span className="badge badge-accent">{b.status}</span>
                </div>
                <ScoreBar label="Site Score" value={b.site_score} max={100} />
                <ScoreBar label="Works Share" value={b.works_share !== null ? b.works_share * 100 : null} max={100} />
                <ScoreBar label="Render" value={b.render_score} max={10} />
                <ScoreBar label="Lighting" value={b.lighting_score} max={10} />
                <div className="kv-list">
                  <div className="kv-row"><span className="kv-key">Avg / Range FPS</span><span className="kv-val mono">{b.avg_fps?.toFixed(1) ?? "--"} ({b.fps_range ? `${b.fps_range[0]}-${b.fps_range[1]}` : "--"})</span></div>
                  <div className="kv-row"><span className="kv-key">VRAM / RAM Med</span><span className="kv-val mono">{b.vram_gb ?? "?"} GB / {b.ram_gb ?? "?"} GB</span></div>
                  <div className="kv-row"><span className="kv-key">Crashes / Hour</span><span className="kv-val mono">{b.crashes_per_hour?.toFixed(2) ?? "--"}</span></div>
                  <div className="kv-row"><span className="kv-key">NVIDIA / AMD FPS</span><span className="kv-val mono">{b.by_vendor.nvidia?.fps?.toFixed(0) ?? "--"} / {b.by_vendor.amd?.fps?.toFixed(0) ?? "--"}</span></div>
                  <div className="kv-row"><span className="kv-key">Win / Linux FPS</span><span className="kv-val mono">{b.by_os.windows?.fps?.toFixed(0) ?? "--"} / {b.by_os.linux?.fps?.toFixed(0) ?? "--"}</span></div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="panel">
        <div className="toolbar">
          <input
            type="search"
            className="search-input"
            style={{ flex: "1 1 240px" }}
            placeholder="Search community builds, effort ID, or GitHub repo..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="seg">
            {(["all", "testing", "held", "retired"] as const).map((st) => (
              <button
                key={st}
                type="button"
                className={`seg-btn ${statusFilter === st ? "is-active" : ""}`}
                onClick={() => setStatusFilter(st)}
              >
                {st}
              </button>
            ))}
          </div>
          <select className="select" style={{ width: 165 }} value={sortBy} onChange={(e) => setSortBy(e.target.value as SortKey)}>
            <option value="score">Sort: Site Score</option>
            <option value="fps">Sort: Avg FPS</option>
            <option value="reports">Sort: Reports</option>
            <option value="works">Sort: Works Share</option>
          </select>
        </div>

        {builds.length === 0 ? (
          <div className="state-box">No community build records match your filter.</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Build</th>
                  <th>Status</th>
                  <th className="num">Score</th>
                  <th className="num">Works</th>
                  <th className="num">FPS Range</th>
                  <th className="num">VRAM / RAM</th>
                  <th className="num">Reports</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {builds.map((b) => {
                  const isCmp = compareIds.includes(b.id);
                  const safeRepo = b.repo && b.repo.startsWith("https://") ? b.repo : b.repo && !b.repo.includes("://") ? `https://github.com/${b.repo}` : null;
                  return (
                    <tr key={b.id} className={isCmp ? "is-selected" : ""}>
                      <td>
                        <div><strong>{b.name}</strong></div>
                        <div className="mono subtle" style={{ fontSize: 11 }}>{b.id}{b.rt ? ` · RT ${b.rt}` : ""}</div>
                      </td>
                      <td>
                        <span className={`badge ${b.status === "testing" ? "badge-ok" : b.status === "held" ? "badge-warn" : "badge-muted"}`}>
                          {b.status}
                        </span>
                      </td>
                      <td className="num">{b.site_score?.toFixed(1) ?? "--"}</td>
                      <td className="num">{b.works_share !== null ? `${Math.round(b.works_share * 100)}%` : "--"}</td>
                      <td className="num">{b.fps_range ? `${b.fps_range[0]}-${b.fps_range[1]}` : b.avg_fps?.toFixed(0) ?? "--"}</td>
                      <td className="num">{b.vram_gb ?? "?"} / {b.ram_gb ?? "?"} GB</td>
                      <td className="num">{b.reports}</td>
                      <td>
                        <div className="btn-row">
                          <button type="button" className={`btn btn-sm ${isCmp ? "btn-primary" : ""}`} onClick={() => toggleCompare(b.id)}>
                            {isCmp ? "Comparing" : "Compare"}
                          </button>
                          {safeRepo && (
                            <button type="button" className="btn btn-sm" onClick={() => void openExternal(safeRepo)} aria-label={`Open ${b.name} repo`}>
                              {I.external({ width: 12, height: 12 })}
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
