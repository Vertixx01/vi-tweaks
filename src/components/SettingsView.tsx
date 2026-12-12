import { useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, isTauriRuntime, pickDirectory } from "../api";
import { THEME_PRESETS } from "../theme";
import type { AppConfig, DiagnosticsReport } from "../types";
import { I } from "./icons";

interface SettingsViewProps {
  config: AppConfig;
  themePreset: string;
  onThemePreset: (id: string) => void;
  onOpenPaletteStudio: () => void;
  onSaveConfig: (next: AppConfig) => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

export function SettingsView({
  config,
  themePreset,
  onThemePreset,
  onOpenPaletteStudio,
  onSaveConfig,
  onNotify,
}: SettingsViewProps) {
  const [diag, setDiag] = useState<DiagnosticsReport | null>(null);
  const [busyDiag, setBusyDiag] = useState(false);

  async function addSearchRoot() {
    try {
      const dir = await pickDirectory("Select GTA VI search root folder");
      if (!dir) return;
      if (config.custom_search_roots.includes(dir)) return;
      onSaveConfig({ ...config, custom_search_roots: [...config.custom_search_roots, dir] });
    } catch (e) {
      onNotify(String(e), true);
    }
  }

  function removeSearchRoot(dir: string) {
    onSaveConfig({
      ...config,
      custom_search_roots: config.custom_search_roots.filter((x) => x !== dir),
    });
  }

  async function runDiagnostics() {
    if (!isTauriRuntime()) {
      onNotify("System diagnostics require the desktop runtime.", true);
      return;
    }
    setBusyDiag(true);
    try {
      const rep = await api.runDiagnostics();
      setDiag(rep);
      onNotify(`Completed ${rep.checks.length} read-only system checks.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusyDiag(false);
    }
  }

  async function copyDiagnostics() {
    if (!diag) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(diag, null, 2));
      onNotify("Copied diagnostics report JSON to clipboard.");
    } catch {
      onNotify("Clipboard write unavailable.", true);
    }
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Settings &amp; Diagnostics</h1>
          <p className="pane-sub">
            Theme tokens, discovery root folders, network sync policy, and non-destructive system diagnostics
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" onClick={onOpenPaletteStudio}>
            {I.palette({ width: 14, height: 14 })} Palette Studio
          </button>
          <button type="button" className="btn btn-sm btn-primary" disabled={busyDiag} onClick={() => void runDiagnostics()}>
            {I.shield({ width: 14, height: 14 })} {busyDiag ? "Checking..." : "Run System Diagnostics"}
          </button>
        </div>
      </header>

      <div className="grid-2">
        <section className="panel">
          <div className="panel-head">
            <h2 className="panel-title">Appearance &amp; Behavior</h2>
            <span className="badge">{themePreset}</span>
          </div>
          <div className="setting-list">
            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Color Theme Preset</span>
                <span className="setting-desc">Instant 14-token skinning across dark and light workspaces</span>
              </div>
              <div className="seg">
                {THEME_PRESETS.map((pr) => (
                  <button
                    key={pr.id}
                    type="button"
                    className={`seg-btn ${themePreset === pr.id ? "is-active" : ""}`}
                    onClick={() => onThemePreset(pr.id)}
                  >
                    {pr.name}
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Auto-Borderless Watcher</span>
                <span className="setting-desc">Monitors matching windows cleanly on timer loop</span>
              </div>
              <Switch
                checked={config.auto_borderless_watch}
                aria-label="Toggle auto-borderless watcher"
                onCheckedChange={(checked) => onSaveConfig({ ...config, auto_borderless_watch: checked })}
              />
            </div>

            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Allow PortWatch Network Sync</span>
                <span className="setting-desc">Disable for strict offline local-only operation</span>
              </div>
              <Switch
                checked={config.portwatch_sync_enabled}
                aria-label="Toggle PortWatch network sync"
                onCheckedChange={(checked) => onSaveConfig({ ...config, portwatch_sync_enabled: checked })}
              />
            </div>
          </div>
        </section>

        <section className="panel">
          <div className="panel-head">
            <div>
              <h2 className="panel-title">Custom Discovery Folders ({config.custom_search_roots.length})</h2>
              <p className="panel-sub">Additional folders scanned during workspace discovery</p>
            </div>
            <button type="button" className="btn btn-sm" onClick={() => void addSearchRoot()}>
              Add Folder...
            </button>
          </div>

          {config.custom_search_roots.length === 0 ? (
            <div className="chart-empty">No extra custom folders added. Standard C:\GTA6 / D:\GTA6 paths remain active.</div>
          ) : (
            <div className="kv-list">
              {config.custom_search_roots.map((root) => (
                <div key={root} className="kv-row">
                  <span className="mono">{root}</span>
                  <button type="button" className="btn btn-sm" onClick={() => removeSearchRoot(root)}>
                    Remove
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">System &amp; Readiness Diagnostics</h2>
            <p className="panel-sub">
              {diag ? `Last run: ${diag.generated_at}` : "Verifies DXGI adapters, HDR capabilities, NVML sensors, hook staging, DXC compiler, SQLite, and caches"}
            </p>
          </div>
          {diag && (
            <button type="button" className="btn btn-sm" onClick={() => void copyDiagnostics()}>
              {I.copy({ width: 13, height: 13 })} Copy JSON
            </button>
          )}
        </div>

        {!diag ? (
          <div className="chart-empty">Click Run System Diagnostics to execute all read-only environment checks.</div>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Check</th>
                  <th>Status</th>
                  <th>Detail</th>
                </tr>
              </thead>
              <tbody>
                {diag.checks.map((c, idx) => (
                  <tr key={idx}>
                    <td><strong>{c.label}</strong></td>
                    <td>
                      <span className={`badge ${c.status === "ok" ? "badge-ok" : c.status === "warn" ? "badge-warn" : c.status === "fail" ? "badge-danger" : ""}`}>
                        {c.status}
                      </span>
                    </td>
                    <td className="mono" style={{ fontSize: 12 }}>{c.detail}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
