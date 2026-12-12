import { useState } from "react";
import { Switch } from "@/components/ui/switch";
import { api, pickFiles } from "../api";
import type {
  BuildTweaksProfile,
  DetectedBuild,
  RuntimeComponentId,
  RuntimeComponentStatus,
} from "../types";
import { ConfirmDialog } from "./ConfirmDialog";
import { I } from "./icons";

interface RuntimesViewProps {
  runtimes: RuntimeComponentStatus[];
  build: DetectedBuild | null;
  profile: BuildTweaksProfile | null;
  onChangeProfile: (next: BuildTweaksProfile) => void;
  onRefreshRuntimes: () => void;
  onNotify: (msg: string, isErr?: boolean) => void;
}

export function RuntimesView({
  runtimes,
  build,
  profile,
  onChangeProfile,
  onRefreshRuntimes,
  onNotify,
}: RuntimesViewProps) {
  const [proxyMode, setProxyMode] = useState<"none" | "dxgi" | "winmm">("none");
  const [confirmDeploy, setConfirmDeploy] = useState<RuntimeComponentStatus | null>(null);
  const [confirmRestore, setConfirmRestore] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);

  const upscalerOff = !profile || profile.upscaler === "off";
  const notDlss = !profile || profile.upscaler !== "dlss";
  const fgOff = !profile || profile.frame_generator === "off";
  const fgLimitedTo2x = profile?.frame_generator === "fsr" || profile?.frame_generator === "xess";

  async function handleInstallToVault(id: RuntimeComponentId) {
    setBusyId(id);
    try {
      await api.installRuntime(id);
      onRefreshRuntimes();
      onNotify(`Verified and staged ${id} in local runtime vault.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusyId(null);
    }
  }

  async function handleImportCustom(id: RuntimeComponentId) {
    try {
      const files = await pickFiles(`Select custom DLL(s) for ${id}`, [{ name: "Dynamic Libraries", extensions: ["dll"] }], true);
      if (files.length === 0) return;
      const imported = await api.importCustomRuntime(id, files);
      onRefreshRuntimes();
      onNotify(`Imported ${imported.length} verified DLL(s) into ${id} vault slot.`);
    } catch (e) {
      onNotify(String(e), true);
    }
  }

  async function executeDeploy() {
    if (!build || !confirmDeploy) return;
    setBusyId(confirmDeploy.id);
    try {
      await api.deployRuntime(
        confirmDeploy.id,
        build.id,
        proxyMode === "dxgi",
        proxyMode === "winmm"
      );
      onNotify(`Deployed ${confirmDeploy.label} to ${build.name} with .vitweaks.bak rollback preservation.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusyId(null);
      setConfirmDeploy(null);
    }
  }

  async function executeRestore() {
    if (!build) return;
    setBusyId("restore");
    try {
      await api.restoreBuild(build.id);
      onNotify(`Restored original runtime DLLs for ${build.name}.`);
    } catch (e) {
      onNotify(String(e), true);
    } finally {
      setBusyId(null);
      setConfirmRestore(false);
    }
  }

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Upscaling &amp; Frame Generation</h1>
          <p className="pane-sub">
            DLSS, FSR, XeSS, Streamline, OptiScaler, and MFG Unlocker with SHA-256 vault verification and backup-first rollback
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" onClick={onRefreshRuntimes}>
            {I.refresh({ width: 13, height: 13 })} Refresh Vault
          </button>
          <button
            type="button"
            className="btn btn-sm btn-danger"
            disabled={!build}
            onClick={() => setConfirmRestore(true)}
          >
            Rollback Build DLLs
          </button>
        </div>
      </header>

      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Active Build Scaling &amp; Generation Policy</h2>
            <p className="panel-sub">
              {build
                ? `Detected in ${build.name}: ${[build.has_dlss && "DLSS", build.has_fsr && "FSR", build.has_xess && "XeSS", build.has_streamline && "Streamline", build.has_optiscaler && "OptiScaler", build.has_mfg_unlocker && "MFG Unlocker"].filter(Boolean).join(", ") || "No bundled upscaler DLLs detected"}`
                : "Select a build in Build Manager to configure per-build scaling"}
            </p>
          </div>
        </div>

        {!profile ? (
          <div className="state-box">Select a build first to edit upscaler and frame-generation settings.</div>
        ) : (
          <div className="setting-list">
            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Primary Upscaler Backend</span>
                <span className="setting-desc">Routes INI/environment flags matching runner SDK support</span>
              </div>
              <div className="seg">
                {(["off", "dlss", "fsr", "dittosr"] as const).map((u) => (
                  <button
                    key={u}
                    type="button"
                    className={`seg-btn ${profile.upscaler === u ? "is-active" : ""}`}
                    onClick={() => onChangeProfile({ ...profile, upscaler: u })}
                  >
                    {u.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>

            <div className={`setting-row ${upscalerOff ? "is-dimmed" : ""}`}>
              <div className="setting-copy">
                <span className="setting-title">Upscaling Quality Tier</span>
                <span className="setting-desc">Controls internal render-scale divisor</span>
                {upscalerOff && <span className="setting-hint">Select DLSS, FSR, or DittoSR above to enable quality scaling.</span>}
              </div>
              <select
                className="select"
                style={{ width: 190 }}
                value={profile.upscaler_mode}
                onChange={(e) => onChangeProfile({ ...profile, upscaler_mode: e.target.value })}
              >
                <option value="native">Native AA</option>
                <option value="ultra quality">Ultra Quality</option>
                <option value="quality">Quality</option>
                <option value="balanced">Balanced</option>
                <option value="performance">Performance</option>
                <option value="ultra performance">Ultra Performance</option>
              </select>
            </div>

            <div className={`setting-row ${notDlss ? "is-dimmed" : ""}`}>
              <div className="setting-copy">
                <span className="setting-title">DLSS Model Preset Override</span>
                <span className="setting-desc">Passes Streamline/NGX transformer preset hint (J/K/L/M)</span>
                {notDlss && <span className="setting-hint">Only applies when NVIDIA DLSS is selected.</span>}
              </div>
              <div className="seg">
                {(["auto", "J", "K", "L", "M"] as const).map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    className={`seg-btn ${profile.dlss_preset === preset ? "is-active" : ""}`}
                    onClick={() => onChangeProfile({ ...profile, dlss_preset: preset })}
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-copy">
                <span className="setting-title">Frame Generator</span>
                <span className="setting-desc">Requires Streamline / MFG Unlocker or OptiScaler FSR/XeSS hooks in build dir</span>
              </div>
              <div className="seg">
                {(["off", "dlss", "fsr", "xess", "mvfg"] as const).map((fg) => (
                  <button
                    key={fg}
                    type="button"
                    className={`seg-btn ${profile.frame_generator === fg ? "is-active" : ""}`}
                    onClick={() =>
                      onChangeProfile({
                        ...profile,
                        frame_generator: fg,
                        fg_multiplier: (fg === "fsr" || fg === "xess") && profile.fg_multiplier > 2 ? 2 : profile.fg_multiplier,
                      })
                    }
                  >
                    {fg.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>

            <div className={`setting-row ${fgOff ? "is-dimmed" : ""}`}>
              <div className="setting-copy">
                <span className="setting-title">Generated Frame Multiplier</span>
                <span className="setting-desc">
                  {fgLimitedTo2x
                    ? "FSR / XeSS Frame Generation is capped at 2x"
                    : "Multi-Frame Gen 3x-6x requires RTX 50 Blackwell or MFG Unlocker"}
                </span>
                {fgOff && <span className="setting-hint">Select a frame generator backend above first.</span>}
              </div>
              <div className="seg">
                {[2, 3, 4, 6].map((mult) => (
                  <button
                    key={mult}
                    type="button"
                    disabled={fgLimitedTo2x && mult > 2}
                    className={`seg-btn ${profile.fg_multiplier === mult ? "is-active" : ""}`}
                    onClick={() => onChangeProfile({ ...profile, fg_multiplier: mult })}
                  >
                    {mult}x
                  </button>
                ))}
              </div>
            </div>

            <div className={`setting-row ${fgOff ? "is-dimmed" : ""}`}>
              <div className="setting-copy">
                <span className="setting-title">MFG Unlocker Bridge Flag</span>
                <span className="setting-desc">Forces Multi-Frame Gen capability disclosure on compatible builds</span>
              </div>
              <Switch
                checked={profile.mfg_unlocker}
                aria-label="Enable MFG Unlocker flag"
                onCheckedChange={(checked) => onChangeProfile({ ...profile, mfg_unlocker: checked })}
              />
            </div>
          </div>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <div>
            <h2 className="panel-title">Runtime DLL Vault &amp; Build Deployment</h2>
            <p className="panel-sub">Install official redistributables or import user-supplied DLLs cleanly without blindly overwriting originals</p>
          </div>
          <label className="field" style={{ minWidth: 210 }}>
            <span>Proxy Name for OptiScaler / Bridge</span>
            <select
              className="select"
              value={proxyMode}
              onChange={(e) => setProxyMode(e.target.value as "none" | "dxgi" | "winmm")}
            >
              <option value="none">Native filename</option>
              <option value="dxgi">Rename proxy to dxgi.dll</option>
              <option value="winmm">Rename proxy to winmm.dll</option>
            </select>
          </label>
        </div>

        <div className="table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>Component</th>
                <th>Vault Status</th>
                <th>Files Present / Missing</th>
                <th>Actions</th>
              </tr>
            </thead>
            <tbody>
              {runtimes.map((rt) => (
                <tr key={rt.id}>
                  <td>
                    <div><strong>{rt.label}</strong></div>
                    <div className="mono subtle" style={{ fontSize: 11 }}>{rt.vault_dir}</div>
                  </td>
                  <td>
                    <span className={`badge ${rt.installed_in_vault ? "badge-ok" : "badge-warn"}`}>
                      {rt.installed_in_vault ? "Staged in Vault" : "Not Staged"}
                    </span>
                  </td>
                  <td className="mono" style={{ fontSize: 11 }}>
                    {rt.files_present.length > 0 && <div>Present: {rt.files_present.join(", ")}</div>}
                    {rt.missing_files.length > 0 && <div className="subtle">Missing: {rt.missing_files.join(", ")}</div>}
                  </td>
                  <td>
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn btn-sm"
                        disabled={busyId === rt.id}
                        onClick={() => void handleInstallToVault(rt.id)}
                      >
                        {busyId === rt.id ? "Working..." : "Fetch / Stage"}
                      </button>
                      <button type="button" className="btn btn-sm" onClick={() => void handleImportCustom(rt.id)}>
                        Import DLL
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        disabled={!rt.installed_in_vault || !build || busyId === rt.id}
                        onClick={() => setConfirmDeploy(rt)}
                      >
                        Deploy to Build
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <ConfirmDialog
        open={confirmDeploy !== null}
        title={`Deploy ${confirmDeploy?.label ?? ""} to ${build?.name ?? "build"}?`}
        body={`Files will be copied into ${build?.bin_dir ?? ""}. Existing files with matching names are backed up as *.vitweaks.bak before replacement.`}
        confirmLabel="Deploy with Backup"
        busy={busyId !== null}
        onConfirm={() => void executeDeploy()}
        onCancel={() => setConfirmDeploy(null)}
      />

      <ConfirmDialog
        open={confirmRestore}
        title={`Restore original runtime DLLs for ${build?.name ?? ""}?`}
        body="Removes deployed overrides and restores all .vitweaks.bak originals in this build folder."
        confirmLabel="Restore Backups"
        danger
        busy={busyId !== null}
        onConfirm={() => void executeRestore()}
        onCancel={() => setConfirmRestore(false)}
      />
    </div>
  );
}
