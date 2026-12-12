import { useEffect, useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, isTauriRuntime, pickFiles, saveFile } from "../api";
import type {
  BuildTweaksProfile,
  CacheStats,
  DetectedBuild,
  DriverCacheEntry,
  PreloadProgress,
  ShaderCompileResult,
  ShaderLogReport,
  ShaderPackInfo,
} from "../types";
import { ConfirmDialog } from "./ConfirmDialog";
import { I } from "./icons";

interface ShadersViewProps {
  build: DetectedBuild | null;
  gameDir: string | null;
  gameExe: string | null;
  profile: BuildTweaksProfile | null;
  driverCaches: DriverCacheEntry[];
  preloadProgress: PreloadProgress | null;
  onRefreshDriverCaches: () => void;
  onChangeProfile: (next: BuildTweaksProfile) => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

function fmtMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function ShadersView({
  build,
  gameDir,
  gameExe,
  profile,
  driverCaches,
  preloadProgress,
  onRefreshDriverCaches,
  onChangeProfile,
  onNotify,
}: ShadersViewProps) {
  const [cacheStats, setCacheStats] = useState<CacheStats | null>(null);
  const [packs, setPacks] = useState<ShaderPackInfo[]>([]);
  const [compileRes, setCompileRes] = useState<ShaderCompileResult | null>(null);
  const [logReport, setLogReport] = useState<ShaderLogReport | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    async function loadData() {
      if (!isTauriRuntime()) return;
      try {
        const list = await api.listShaderPacks();
        if (active) setPacks(list);
      } catch { /* ignore */ }
      if (build?.cache_dir) {
        try {
          const st = await api.inspectCache(build.cache_dir);
          if (active) setCacheStats(st);
        } catch {
          if (active) setCacheStats(null);
        }
      } else if (active) {
        setCacheStats(null);
      }
      if (build) {
        try {
          const lr = await api.analyzeLogs(build.id);
          if (active) setLogReport(lr);
        } catch {
          if (active) setLogReport(null);
        }
      } else if (active) {
        setLogReport(null);
      }
    }
    void loadData();
    return () => { active = false; };
  }, [build]);

  async function refreshCache() {
    if (!build?.cache_dir) return;
    try {
      setCacheStats(await api.inspectCache(build.cache_dir));
    } catch (e) {
      onNotify(String(e), true);
    }
  }

  async function handleExportCache() {
    if (!build?.cache_dir) return;
    try {
      const dest = await saveFile("Backup Build Shader Cache", `${build.family}-cache-backup.zip`, [{ name: "Zip Archive", extensions: ["zip"] }]);
      if (!dest) return;
      setBusy("export");
      const files = await api.exportCache(build.cache_dir, dest);
      onNotify(`Archived ${files} cache files to ${dest}.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(null);
    }
  }

  async function handleImportCache() {
    if (!build?.cache_dir) return;
    try {
      const picks = await pickFiles("Select Shader Cache Backup Archive", [{ name: "Zip Archive", extensions: ["zip"] }], false);
      if (picks.length === 0) return;
      setBusy("import");
      const count = await api.importCache(picks[0], build.cache_dir);
      await refreshCache();
      onNotify(`Restored ${count} cache files into ${build.cache_dir}.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(null);
    }
  }

  async function handleClearConfirmed() {
    if (!build?.cache_dir) return;
    setBusy("clear");
    try {
      const [removed, backupZip] = await api.clearCache(build.cache_dir);
      await refreshCache();
      onNotify(`Cleared ${removed} cache files after backing up to ${backupZip}.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(null);
      setConfirmClear(false);
    }
  }

  async function handlePreload() {
    if (!build || !gameDir || !gameExe) {
      onNotify("Select both a local build and a base Game.exe before running shader preload.", true);
      return;
    }
    setBusy("preload");
    try {
      const code = await api.preloadShaders(build.id, gameDir, gameExe, profile?.preload_threads ?? "auto");
      await refreshCache();
      onNotify(`Shader preload exited with code ${code}.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(null);
    }
  }

  async function handleCompileOverlay() {
    if (!build) return;
    setBusy("compile");
    try {
      const res = await api.syncShaders(build.id);
      setCompileRes(res);
      onNotify(`Compiled ${res.compiled.length} SM 6.6 shader(s) (${res.errors.length} error(s)).`, res.errors.length > 0);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusy(null);
    }
  }

  async function handleAnalyzeLogs() {
    if (!build) return;
    try {
      const rep = await api.analyzeLogs(build.id);
      setLogReport(rep);
      onNotify(`Parsed build shader logs (${rep.shaders_replaced} replaced).`);
    } catch (e) {
      onNotify(String(e), true);
    }
  }

  function togglePack(id: string) {
    if (!profile) return;
    const exists = profile.active_shader_packs.includes(id);
    const next = exists
      ? profile.active_shader_packs.filter((x) => x !== id)
      : [...profile.active_shader_packs, id];
    onChangeProfile({ ...profile, active_shader_packs: next });
  }

  const preloadSupported = Boolean(build?.supports_native_preload && gameDir && gameExe);

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Shaders &amp; Cache Manager</h1>
          <p className="pane-sub">
            Build PSO/translated shader cache health, safe zip backup/restore, DXC SM 6.6 packs, and host GPU driver shader caches
          </p>
        </div>
        <div className="pane-actions">
          <button
            type="button"
            className="btn btn-sm btn-primary"
            disabled={!preloadSupported || busy !== null}
            title={
              !build
                ? "Select a build first"
                : !build.supports_native_preload
                  ? `${build.family} does not expose a standalone native preload flag`
                  : !gameDir || !gameExe
                    ? "Select a base GTA VI Game.exe first"
                    : "Run native shader warmup pass"
            }
            onClick={() => void handlePreload()}
          >
            {I.cpu({ width: 14, height: 14 })} {busy === "preload" ? "Preloading..." : "Run Native Preload"}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={!build || busy !== null}
            onClick={() => void handleCompileOverlay()}
          >
            Compile SM 6.6 Packs
          </button>
        </div>
      </header>

      {preloadProgress && preloadProgress.total > 0 && (
        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Preload Progress: {preloadProgress.phase}</h2>
            <span className="badge mono">{preloadProgress.completed} / {preloadProgress.total} ({preloadProgress.percent.toFixed(0)}%)</span>
          </div>
          <div className="score-track">
            <span className="score-fill" style={{ width: `${Math.min(100, preloadProgress.percent)}%` }} />
          </div>
          <div className="mono subtle" style={{ fontSize: 11.5 }}>{preloadProgress.last_line}</div>
        </section>
      )}

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Build Shader &amp; Pipeline Cache</h2>
              <p className="panel-sub">{build?.cache_dir ?? "No build cache directory reported"}</p>
            </div>
            <span className={`badge ${cacheStats?.exists && cacheStats.total_bytes > 0 ? "badge-ok" : "badge-warn"}`}>
              {!cacheStats ? "No cache dir" : cacheStats.exists && cacheStats.total_bytes > 0 ? "Populated" : "Empty / Cold"}
            </span>
          </div>

          {cacheStats ? (
            <div className="kv-list">
              <div className="kv-row"><span className="kv-key">Total Cache Footprint</span><span className="kv-val mono">{fmtMb(cacheStats.total_bytes)}</span></div>
              <div className="kv-row"><span className="kv-key">Translated Shaders</span><span className="kv-val mono">{fmtMb(cacheStats.shaders_bytes)} ({cacheStats.translated_shader_files} files)</span></div>
              <div className="kv-row"><span className="kv-key">Pipeline State Objects (PSOs)</span><span className="kv-val mono">{fmtMb(cacheStats.pipelines_bytes)} ({cacheStats.pipeline_blob_files} blobs)</span></div>
              <div className="kv-row"><span className="kv-key">DirectStorage Assets</span><span className="kv-val mono">{fmtMb(cacheStats.dstorage_bytes)}</span></div>
            </div>
          ) : (
            <div className="chart-empty">Select a detected build with a cache path to inspect local cache files.</div>
          )}

          <div className="btn-row">
            <button type="button" className="btn btn-sm" disabled={!build?.cache_dir || busy !== null} onClick={() => void handleExportCache()}>
              {I.download({ width: 13, height: 13 })} Backup Zip
            </button>
            <button type="button" className="btn btn-sm" disabled={!build?.cache_dir || busy !== null} onClick={() => void handleImportCache()}>
              {I.upload({ width: 13, height: 13 })} Restore Zip
            </button>
            <button type="button" className="btn btn-sm btn-danger" disabled={!build?.cache_dir || busy !== null} onClick={() => setConfirmClear(true)}>
              Backup &amp; Clear Cache
            </button>
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Host GPU Driver Shader Caches</h2>
              <p className="panel-sub">Read-only inspection of system driver shader stores under LocalAppData</p>
            </div>
            <button type="button" className="btn btn-sm" onClick={onRefreshDriverCaches}>
              {I.refresh({ width: 13, height: 13 })} Refresh
            </button>
          </div>

          {driverCaches.length === 0 ? (
            <div className="chart-empty">Driver cache inspection requires launching the desktop application.</div>
          ) : (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Cache Store</th>
                    <th>Status</th>
                    <th className="num">Files</th>
                    <th className="num">Size</th>
                  </tr>
                </thead>
                <tbody>
                  {driverCaches.map((d) => (
                    <tr key={d.id}>
                      <td>
                        <div><strong>{d.label}</strong></div>
                        <div className="mono subtle" style={{ fontSize: 10.5 }}>{d.path}</div>
                      </td>
                      <td>
                        <span className={`badge ${d.exists ? "badge-ok" : "badge-muted"}`}>
                          {d.exists ? "Present" : "Absent"}
                        </span>
                      </td>
                      <td className="num">{d.file_count}</td>
                      <td className="num">{d.exists ? fmtMb(d.total_bytes) : "--"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">HLSL Shader Optimization Packs ({packs.length})</h2>
              <p className="panel-sub">Select built-in packs to compile with Windows dxc.exe for your active build</p>
            </div>
          </div>

          {packs.length === 0 ? (
            <div className="chart-empty">No shader packs loaded (desktop backend required).</div>
          ) : (
            <div className="setting-list">
              {packs.map((pk) => {
                const active = Boolean(profile?.active_shader_packs.includes(pk.id));
                return (
                  <div key={pk.id} className="setting-row">
                    <div className="setting-copy">
                      <span className="setting-title">
                        {pk.name} <span className="badge" style={{ marginLeft: 6 }}>{pk.target_vram}</span>
                      </span>
                      <span className="setting-desc">{pk.description}</span>
                    </div>
                    <Switch
                      checked={active}
                      aria-label={`Toggle ${pk.name}`}
                      disabled={!profile}
                      onCheckedChange={() => togglePack(pk.id)}
                    />
                  </div>
                );
              })}
            </div>
          )}

          {compileRes && (
            <div className="kv-list">
              <div className="kv-row"><span className="kv-key">Compiler</span><span className="kv-val mono">{compileRes.dxc_path}</span></div>
              <div className="kv-row"><span className="kv-key">Output Dir</span><span className="kv-val mono">{compileRes.overlay_dir}</span></div>
              {compileRes.compiled.map((c) => (
                <div key={c.file_name} className="kv-row">
                  <span className="kv-key mono">{c.file_name} ({c.stage})</span>
                  <span className="kv-val mono">{c.size_bytes} B · {c.fnv1a64_hex}</span>
                </div>
              ))}
              {compileRes.errors.map((err, i) => (
                <div key={i} className="setting-hint mono">{err}</div>
              ))}
            </div>
          )}
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Runner Shader Diagnostics &amp; Logs</h2>
              <p className="panel-sub">{logReport?.log_file ?? "Inspects refused shaders and DXBC/DXIL compiler errors"}</p>
            </div>
            <button type="button" className="btn btn-sm" disabled={!build} onClick={() => void handleAnalyzeLogs()}>
              Analyze Logs
            </button>
          </div>
          {logReport ? (
            <div className="kv-list">
              <div className="kv-row"><span className="kv-key">Shaders Replaced</span><span className="kv-val mono">{logReport.shaders_replaced}</span></div>
              <div className="kv-row"><span className="kv-key">Refused Hashes</span><span className="kv-val mono">{logReport.shaders_refused.length}</span></div>
              <div className="kv-row"><span className="kv-key">Compiler Crashes</span><span className="kv-val mono">{logReport.compiler_crashes.length}</span></div>
              {logReport.known_diagnostics.length > 0 && (
                <pre className="console-log">{logReport.known_diagnostics.join("\n")}</pre>
              )}
            </div>
          ) : (
            <div className="chart-empty">Run Analyze Logs after launching a build to inspect shader translation diagnostics.</div>
          )}
        </section>
      </div>

      <ConfirmDialog
        open={confirmClear}
        title="Backup and Clear Build Shader Cache?"
        body={`VI Tweaks will first compress "${build?.cache_dir ?? ""}" into a timestamped backup zip archive in the parent folder, then remove cached blobs so the next run rebuilds cleanly.`}
        confirmLabel="Backup & Clear"
        danger
        busy={busy === "clear"}
        onConfirm={() => void handleClearConfirmed()}
        onCancel={() => setConfirmClear(false)}
      />
    </div>
  );
}
