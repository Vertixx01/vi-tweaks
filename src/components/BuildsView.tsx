import { useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, pickDirectory } from "../api";
import type {
  BuildFamily,
  BuildOverride,
  BuildTweaksProfile,
  DiscoveryReport,
  DisplayInfo,
  GameWindowInfo,
  PortWatchSnapshot,
} from "../types";
import { I } from "./icons";

const FAMILIES: BuildFamily[] = [
  "Vodka",
  "LarpCity",
  "LarpAmd",
  "LarpCnf",
  "MiniXs",
  "Darner",
  "Sixmoon",
  "ScarlettPort",
  "Whiplash",
  "Mandy",
  "ReVictory",
  "Victory",
  "FoxHound",
  "Custom",
];

interface BuildsViewProps {
  discovery: DiscoveryReport | null;
  selectedGameExe: string | null;
  selectedBuildId: string | null;
  overrides: Record<string, BuildOverride>;
  profile: BuildTweaksProfile | null;
  activePids: number[];
  windows: GameWindowInfo[];
  displays: DisplayInfo[];
  autoBorderless: boolean;
  logs: string[];
  scanning: boolean;
  portwatch: PortWatchSnapshot | null;
  onSelectGameExe: (exe: string, dir: string) => void;
  onSelectBuild: (id: string) => void;
  onSetOverride: (buildId: string, family: BuildFamily | null, portwatchId: string | null, confirmed: boolean) => void;
  onRescan: (extraRoot?: string) => void;
  onLaunch: () => void;
  onStop: (pid: number) => void;
  onToggleAutoBorderless: (enabled: boolean) => void;
  onConvertWindow: (hwnd: number, borderless: boolean, monitorIndex?: number) => void;
  onRefreshWindows: () => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

export function BuildsView(p: BuildsViewProps) {
  const [targetMonIdx, setTargetMonIdx] = useState(0);
  const [expandedBuildId, setExpandedBuildId] = useState<string | null>(null);
  const [draftFamily, setDraftFamily] = useState<BuildFamily>("Custom");
  const [draftPwId, setDraftPwId] = useState<string>("");

  const builds = p.discovery?.builds ?? [];
  const games = p.discovery?.games ?? [];
  const selectedBuild = builds.find((b) => b.id === p.selectedBuildId) ?? null;

  async function addFolder(kind: "root" | "build") {
    try {
      const dir = await pickDirectory(kind === "root" ? "Select folder containing GTA6 or runners" : "Select runner build directory");
      if (!dir) return;
      if (kind === "root") {
        p.onRescan(dir);
      } else {
        await api.inspectDirectory(dir);
        p.onRescan(dir);
      }
    } catch (e) {
      p.onNotify(String(e), true);
    }
  }

  function openOverrideEditor(buildId: string) {
    const b = builds.find((x) => x.id === buildId);
    if (!b) return;
    setExpandedBuildId((prev) => (prev === buildId ? null : buildId));
    setDraftFamily(p.overrides[buildId]?.family ?? b.family);
    setDraftPwId(p.overrides[buildId]?.portwatch_id ?? b.portwatch_id ?? "");
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Build Manager &amp; Window Control</h1>
          <p className="pane-sub">
            Multi-signal build identification (executable, PE version metadata, configs, SDKs), manual confirmation, and borderless hook management
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" onClick={() => p.onRescan()} disabled={p.scanning}>
            {I.scan({ width: 14, height: 14 })} {p.scanning ? "Scanning..." : "Rescan Drives"}
          </button>
          <button type="button" className="btn btn-sm" onClick={() => void addFolder("root")}>
            Add Game / Root Folder
          </button>
          <button type="button" className="btn btn-sm" onClick={() => void addFolder("build")}>
            Add Build Folder
          </button>
          {p.activePids.length > 0 ? (
            <button type="button" className="btn btn-sm btn-danger" onClick={() => p.onStop(p.activePids[0])}>
              {I.stop({ width: 14, height: 14 })} Stop PID {p.activePids[0]}
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-sm btn-primary"
              disabled={!p.selectedBuildId || !p.selectedGameExe || !p.profile}
              onClick={p.onLaunch}
            >
              {I.play({ width: 14, height: 14 })} Launch Build
            </button>
          )}
        </div>
      </header>

      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Detected Community Runner Builds ({builds.length})</h2>
            <p className="panel-sub">Click a build to select it as active, or inspect detection signals and confirm ambiguous matches</p>
          </div>
        </div>

        {builds.length === 0 ? (
          <div className="state-box">No community runner installations found. Use Rescan Drives or Add Build Folder.</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Build &amp; Path</th>
                  <th>Family</th>
                  <th>PE / Version Metadata</th>
                  <th>Confidence &amp; Signals</th>
                  <th>SDKs</th>
                  <th>PortWatch Link</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {builds.map((b) => {
                  const selected = b.id === p.selectedBuildId;
                  const ov = p.overrides[b.id];
                  return (
                    <tr key={b.id} className={selected ? "is-selected" : ""}>
                      <td>
                        <div><strong>{b.name}</strong></div>
                        <div className="mono subtle" style={{ fontSize: 11 }}>{b.exe_path}</div>
                      </td>
                      <td>
                        <span className="badge badge-accent">{b.family}</span>
                        {ov?.confirmed && <span className="badge badge-ok" style={{ marginLeft: 4 }}>confirmed</span>}
                      </td>
                      <td className="mono" style={{ fontSize: 11.5 }}>
                        <div>{b.pe_file_version ?? b.version_tag ?? "untagged"}</div>
                        {b.pe_product_name && <div className="subtle">{b.pe_product_name}</div>}
                      </td>
                      <td>
                        <span className={`badge ${b.confidence === "high" ? "badge-ok" : b.confidence === "medium" ? "badge-warn" : "badge-danger"}`}>
                          {b.confidence}
                        </span>
                        <div className="subtle" style={{ fontSize: 11, marginTop: 3 }}>
                          {b.detection_signals.slice(0, 2).join(" · ")}
                        </div>
                      </td>
                      <td>
                        <div className="btn-row" style={{ gap: 4 }}>
                          {b.has_dlss && <span className="badge">DLSS</span>}
                          {b.has_fsr && <span className="badge">FSR</span>}
                          {b.has_xess && <span className="badge">XeSS</span>}
                          {b.has_streamline && <span className="badge">SL</span>}
                          {b.has_optiscaler && <span className="badge">Opti</span>}
                          {b.has_mfg_unlocker && <span className="badge badge-accent">MFG</span>}
                          {!b.has_dlss && !b.has_fsr && !b.has_xess && <span className="subtle">None</span>}
                        </div>
                      </td>
                      <td className="mono" style={{ fontSize: 11.5 }}>{b.portwatch_id ?? "--"}</td>
                      <td>
                        <div className="btn-row">
                          <button
                            type="button"
                            className={`btn btn-sm ${selected ? "btn-primary" : ""}`}
                            onClick={() => p.onSelectBuild(b.id)}
                          >
                            {selected ? "Active" : "Select"}
                          </button>
                          <button type="button" className="btn btn-sm" onClick={() => openOverrideEditor(b.id)}>
                            Inspect / Confirm
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}

        {expandedBuildId && (
          <div className="panel" style={{ background: "var(--bg)" }}>
            {(() => {
              const b = builds.find((x) => x.id === expandedBuildId);
              if (!b) return null;
              return (
                <>
                  <div className="panel-head">
                    <h3 className="panel-title">Identification Evidence &amp; Override: {b.name}</h3>
                    <button type="button" className="btn btn-sm" onClick={() => setExpandedBuildId(null)}>Close</button>
                  </div>
                  <div className="btn-row">
                    {b.detection_signals.map((sig, i) => (
                      <span key={i} className="badge mono">{sig}</span>
                    ))}
                  </div>
                  <div className="toolbar">
                    <label className="field" style={{ minWidth: 160 }}>
                      <span>Family Override</span>
                      <select
                        className="select"
                        value={draftFamily}
                        onChange={(e) => setDraftFamily(e.target.value as BuildFamily)}
                      >
                        {FAMILIES.map((f) => <option key={f} value={f}>{f}</option>)}
                      </select>
                    </label>
                    <label className="field" style={{ minWidth: 220, flex: "1 1 220px" }}>
                      <span>PortWatch Effort ID</span>
                      <select
                        className="select"
                        value={draftPwId}
                        onChange={(e) => setDraftPwId(e.target.value)}
                      >
                        <option value="">(Unlinked)</option>
                        {(p.portwatch?.builds ?? []).map((pw) => (
                          <option key={pw.id} value={pw.id}>{pw.name} ({pw.id})</option>
                        ))}
                      </select>
                    </label>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() => p.onSetOverride(b.id, draftFamily, draftPwId || null, true)}
                    >
                      Save &amp; Confirm Identity
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => p.onSetOverride(b.id, null, null, false)}
                    >
                      Clear Override
                    </button>
                  </div>
                </>
              );
            })()}
          </div>
        )}
      </section>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Game Content Copies &amp; Integrity ({games.length})</h2>
              <p className="panel-sub">Checks presence of Game.exe, MicrosoftGame.Config, pack archives, and TTDB data</p>
            </div>
          </div>

          {games.length === 0 ? (
            <div className="state-box">No base GTA6 Game.exe directories detected yet.</div>
          ) : (
            <div className="kv-list">
              {games.map((g) => {
                const isSel = g.game_exe === p.selectedGameExe;
                return (
                  <div key={g.game_exe} className="setting-row">
                    <div className="setting-copy">
                      <span className="setting-title mono">{g.game_exe}</span>
                      <span className="setting-desc">
                        {(g.exe_size_bytes / (1024 * 1024)).toFixed(1)} MB · {g.rpf_count} RPF archives ·{" "}
                        {g.has_microsoft_config ? "Config OK" : "Missing MicrosoftGame.Config"} ·{" "}
                        {g.issues.length === 0 ? "Integrity clean" : `${g.issues.length} notice(s)`}
                      </span>
                      {g.issues.map((iss, idx) => (
                        <span key={idx} className="setting-hint">{iss.severity}: {iss.message}</span>
                      ))}
                    </div>
                    <button
                      type="button"
                      className={`btn btn-sm ${isSel ? "btn-primary" : ""}`}
                      onClick={() => p.onSelectGameExe(g.game_exe, g.game_dir)}
                    >
                      {isSel ? "Selected" : "Use Copy"}
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Borderless Fullscreen Controller</h2>
              <p className="panel-sub">Convert windowed runner windows cleanly without OS display-mode resets</p>
            </div>
            <button type="button" className="btn btn-sm" onClick={p.onRefreshWindows}>
              {I.refresh({ width: 13, height: 13 })} Refresh Windows
            </button>
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <span className="setting-title">Auto-Borderless Window Watcher</span>
              <span className="setting-desc">Automatically strips titlebars when a game HWND opens</span>
            </div>
            <Switch
              checked={p.autoBorderless}
              aria-label="Toggle auto-borderless watcher"
              onCheckedChange={(checked) => p.onToggleAutoBorderless(checked)}
            />
          </div>

          {p.displays.length > 0 && (
            <label className="field">
              <span>Target Fullscreen Display</span>
              <select className="select" value={targetMonIdx} onChange={(e) => setTargetMonIdx(Number(e.target.value))}>
                {p.displays.map((d) => (
                  <option key={d.index} value={d.index}>
                    #{d.index + 1} {d.device_name} ({d.width}x{d.height} @ {d.refresh_hz}Hz)
                  </option>
                ))}
              </select>
            </label>
          )}

          {p.windows.length === 0 ? (
            <div className="chart-empty">No running GTA VI or runner windows currently open.</div>
          ) : (
            <div className="kv-list">
              {p.windows.map((w) => (
                <div key={w.hwnd} className="kv-row">
                  <div>
                    <div><strong>{w.title}</strong></div>
                    <div className="mono subtle" style={{ fontSize: 11 }}>
                      PID {w.pid} · {w.width}x{w.height} · {w.mode}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => p.onConvertWindow(w.hwnd, w.mode === "Bordered", targetMonIdx)}
                  >
                    {w.mode === "Bordered" ? "Convert to Borderless" : "Restore Bordered"}
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      <section className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Runner Process Output</h2>
          <span className="badge mono">{selectedBuild ? selectedBuild.family : "idle"}</span>
        </div>
        {p.logs.length === 0 ? (
          <div className="chart-empty">Stdout and stderr streams appear here when a build launches.</div>
        ) : (
          <pre className="console-log">{p.logs.join("\n")}</pre>
        )}
      </section>
    </div>
  );
}
