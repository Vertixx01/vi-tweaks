import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { api, isTauriRuntime } from "./api";
import { BuildsView } from "./components/BuildsView";
import { CommunityView } from "./components/CommunityView";
import { HdrStudioView } from "./components/HdrStudioView";
import { I } from "./components/icons";
import { ModHubView } from "./components/ModHubView";
import { OptimizerView } from "./components/OptimizerView";
import { OverviewView } from "./components/OverviewView";
import { PaletteStudio } from "./components/PaletteStudio";
import { PerformanceView } from "./components/PerformanceView";
import { RuntimesView } from "./components/RuntimesView";
import { SettingsView } from "./components/SettingsView";
import { ShadersView } from "./components/ShadersView";
import { VisualsView } from "./components/VisualsView";
import {
  applyTheme, loadStoredTheme, saveStoredTheme,
  type TokenKey, type TokenMap,
} from "./theme";
import type {
  AppConfig,
  BuildFamily,
  BuildTweaksProfile,
  DiscoveryReport,
  DriverCacheEntry,
  GameWindowInfo,
  HardwareReport,
  HardwareSensorSnapshot,
  LiveTelemetrySnapshot,
  LiveVisualConfig,
  NavPage,
  OptimizationGoal,
  PortWatchSnapshot,
  PreloadProgress,
  RuntimeComponentStatus,
  TelemetryEventPayload,
  VisualPreset,
} from "./types";

const DEFAULT_VISUAL_CONFIG: LiveVisualConfig = {
  magic: 0x56495457,
  version: 1,
  seq: 1,
  postfx_enabled: 1,
  borderless_requested: 1,
  pre_ui_hook_enabled: 0,
  runtime_shader_swap_enabled: 1,
  vibrancy: 0,
  contrast: 1,
  brightness: 0,
  exposure_ev: 0,
  saturation: 1,
  gamma: 1,
  highlights: 1,
  shadows: 1,
  temperature: 0,
  tint: 0,
  sharpening: 0.15,
  hdr_enabled: 0,
  hdr_tonemap_type: 1,
  hdr_peak_nits: 1000,
  hdr_paper_white_nits: 203,
  hdr_ui_nits: 203,
  hdr_shoulder_start: 0.65,
  hdr_white_clip: 10,
  hdr_black_floor_fix: 0,
  hdr_vignette_strength: 0,
  hdr_color_grade_strength: 1,
  overlay_visible: 0,
  overlay_hotkey_vk: 0x24,
  perf_hud_mode: 1,
  perf_hud_corner: 0,
  target_monitor_index: 0,
};

const DEFAULT_PREVIEW_CONFIG: AppConfig = {
  game_dir: null,
  game_exe: null,
  active_build_id: null,
  custom_search_roots: [],
  auto_borderless_watch: true,
  portwatch_sync_enabled: true,
  active_preset_id: "neutral",
  presets: [{ id: "neutral", name: "Neutral Reference", description: "Clean baseline with subtle RCAS sharpening.", config: DEFAULT_VISUAL_CONFIG }],
  live_visual: DEFAULT_VISUAL_CONFIG,
  theme: "system",
  build_profiles: {},
  preset_by_build: {},
  build_overrides: {},
};

interface Toast { id: number; msg: string; err: boolean }

const NAV_GROUPS: {
  group: string;
  items: { id: NavPage; num: string; label: string; icon: keyof typeof I; keywords: string }[];
}[] = [
  {
    group: "Core",
    items: [
      { id: "play", num: "01", label: "Overview", icon: "play", keywords: "overview home dashboard launch play" },
      { id: "builds", num: "02", label: "Build Manager", icon: "layers", keywords: "builds runners vodka darner larp victory borderless window" },
      { id: "community", num: "03", label: "Community Intel", icon: "globe", keywords: "community portwatch scores benchmarks compatibility" },
      { id: "mods", num: "04", label: "Mod Hub", icon: "puzzle", keywords: "mods modhub addons plugins reshade" },
    ],
  },
  {
    group: "Graphics & Tuning",
    items: [
      { id: "visuals", num: "05", label: "Visual Studio", icon: "droplet", keywords: "visuals color grading vibrancy sharpening canvas preset" },
      { id: "hdr", num: "06", label: "HDR Studio", icon: "sun", keywords: "hdr tonemap nits scrgb pq renodrt aces reshade" },
      { id: "optimize", num: "07", label: "Optimization", icon: "gauge", keywords: "optimize optimizer vram profile hardware recommendations" },
      { id: "upscaling", num: "08", label: "Upscaling & FG", icon: "spark", keywords: "upscaling dlss fsr xess streamline optiscaler mfg framegen" },
      { id: "shaders", num: "09", label: "Shaders & Cache", icon: "cpu", keywords: "shaders cache preload pso dxc cache cleanup" },
    ],
  },
  {
    group: "System",
    items: [
      { id: "performance", num: "10", label: "Performance", icon: "activity", keywords: "performance fps frametime nvml telemetry csv benchmark" },
      { id: "settings", num: "11", label: "Settings", icon: "gear", keywords: "settings diagnostics theme palette offline folders" },
    ],
  },
];

const FLAT_NAV = NAV_GROUPS.flatMap((g) => g.items);

export function App() {
  const [page, setPage] = useState<NavPage>("play");
  const [hardware, setHardware] = useState<HardwareReport | null>(null);
  const [discovery, setDiscovery] = useState<DiscoveryReport | null>(null);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [profile, setProfile] = useState<BuildTweaksProfile | null>(null);
  const [runtimes, setRuntimes] = useState<RuntimeComponentStatus[]>([]);
  const [driverCaches, setDriverCaches] = useState<DriverCacheEntry[]>([]);
  const [sensors, setSensors] = useState<HardwareSensorSnapshot | null>(null);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [gpuTempHistory, setGpuTempHistory] = useState<number[]>([]);
  const [activePids, setActivePids] = useState<number[]>([]);
  const [snapshots, setSnapshots] = useState<LiveTelemetrySnapshot[]>([]);
  const [windows, setWindows] = useState<GameWindowInfo[]>([]);
  const [logs, setLogs] = useState<string[]>([]);
  const [preloadProgress, setPreloadProgress] = useState<PreloadProgress | null>(null);
  const [scanning, setScanning] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [portwatch, setPortwatch] = useState<PortWatchSnapshot | null>(null);
  const [pwLoading, setPwLoading] = useState(false);
  const [fpsHistory, setFpsHistory] = useState<number[]>([]);
  const [frametimeHistory, setFrametimeHistory] = useState<number[]>([]);
  const [vramHistory, setVramHistory] = useState<number[]>([]);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState("");
  const [saveState, setSaveState] = useState<string>("");
  const [studioOpen, setStudioOpen] = useState(false);
  const [themePreset, setThemePreset] = useState<string>(() => loadStoredTheme().presetId);
  const [themeOverrides, setThemeOverrides] = useState<Partial<TokenMap>>(() => loadStoredTheme().overrides);
  const toastId = useRef(0);

  function notify(msg: string, isErr = false) {
    const id = ++toastId.current;
    setToasts((prev) => [...prev.slice(-3), { id, msg, err: isErr }]);
    window.setTimeout(() => setToasts((prev) => prev.filter((t) => t.id !== id)), 6500);
  }

  useEffect(() => {
    applyTheme(themePreset, themeOverrides);
    saveStoredTheme({ presetId: themePreset, overrides: themeOverrides });
  }, [themePreset, themeOverrides]);

  function handleThemePreset(id: string) {
    setThemePreset(id);
    setThemeOverrides({});
  }

  function handleTokenOverride(key: TokenKey, hex: string) {
    setThemeOverrides((prev) => ({ ...prev, [key]: hex }));
  }

  async function resolveProfileForBuild(cfg: AppConfig, buildId: string): Promise<BuildTweaksProfile> {
    const saved = cfg.build_profiles?.[buildId] as BuildTweaksProfile | undefined;
    if (saved && typeof saved === "object" && saved.tier) return saved;
    return api.recommendProfile(buildId);
  }

  async function initAll() {
    if (!isTauriRuntime()) {
      setConfig(DEFAULT_PREVIEW_CONFIG);
      setDiscovery({ games: [], builds: [], scanned_roots: [] });
      return;
    }
    setScanning(true);
    try {
      const [hw, cfg, rep, rts, drvCaches, initSensor] = await Promise.all([
        api.probeHardware(),
        api.loadConfig(),
        api.discoverWorkspace(),
        api.inspectRuntimes(),
        api.inspectDriverCaches().catch(() => [] as DriverCacheEntry[]),
        api.pollSensors().catch(() => null),
      ]);
      const merged: AppConfig = {
        ...DEFAULT_PREVIEW_CONFIG,
        ...cfg,
        build_profiles: cfg.build_profiles ?? {},
        preset_by_build: cfg.preset_by_build ?? {},
        build_overrides: cfg.build_overrides ?? {},
      };
      setHardware(hw);
      setConfig(merged);
      setDiscovery(rep);
      setRuntimes(rts);
      setDriverCaches(drvCaches);
      if (initSensor) setSensors(initSensor);
      const activeId = merged.active_build_id ?? rep.builds[0]?.id;
      if (activeId) setProfile(await resolveProfileForBuild(merged, activeId));
      setPwLoading(true);
      try {
        setPortwatch(await api.fetchPortwatch(false));
      } catch {
        /* cache miss on first launch; Community Intel prompts sync */
      } finally {
        setPwLoading(false);
      }
    } catch (e) {
      notify(String(e), true);
    } finally {
      setScanning(false);
    }
  }

  useEffect(() => {
    void initAll();
    if (!isTauriRuntime()) return;
    const unlistenTel = listen<TelemetryEventPayload>("vi://telemetry", (ev) => {
      setActivePids(ev.payload.active_pids);
      setSnapshots(ev.payload.snapshots);
      setWindows(ev.payload.windows);
      const s = ev.payload.snapshots[0];
      if (s) {
        setFpsHistory((prev) => [...prev.slice(-239), s.fps_instant]);
        setFrametimeHistory((prev) => [...prev.slice(-239), s.frametime_ms]);
        setVramHistory((prev) => [...prev.slice(-239), s.vram_used_mb]);
      }
    });
    const unlistenSensors = listen<HardwareSensorSnapshot>("vi://sensors", (ev) => {
      const snap = ev.payload;
      setSensors(snap);
      if (snap.cpu_usage_pct !== null && Number.isFinite(snap.cpu_usage_pct)) {
        setCpuHistory((prev) => [...prev.slice(-119), snap.cpu_usage_pct as number]);
      }
      if (snap.gpu_temp_c !== null && Number.isFinite(snap.gpu_temp_c)) {
        setGpuTempHistory((prev) => [...prev.slice(-119), snap.gpu_temp_c as number]);
      }
    });
    const unlistenLog = listen<{ line: string }>("vi://build-log", (ev) => {
      setLogs((prev) => [...prev.slice(-200), ev.payload.line]);
    });
    const unlistenPre = listen<PreloadProgress>("vi://preload-progress", (ev) => {
      setPreloadProgress(ev.payload);
    });
    return () => {
      void unlistenTel.then((f) => f());
      void unlistenSensors.then((f) => f());
      void unlistenLog.then((f) => f());
      void unlistenPre.then((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
        setPaletteQuery("");
      }
      if (e.key === "Escape") {
        setPaletteOpen(false);
        setStudioOpen(false);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  async function persistConfig(next: AppConfig) {
    setConfig(next);
    if (isTauriRuntime()) {
      setSaveState("Saving...");
      try {
        await api.saveConfig(next);
        const now = new Date();
        setSaveState(`Saved ${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`);
      } catch (e) {
        setSaveState("Save failed");
        notify(String(e), true);
      }
    }
  }

  async function handleRescan(extraRoot?: string) {
    setScanning(true);
    try {
      const rep = await api.discoverWorkspace(extraRoot ? [extraRoot] : undefined);
      setDiscovery(rep);
      const updatedCfg = await api.loadConfig();
      const merged: AppConfig = {
        ...DEFAULT_PREVIEW_CONFIG,
        ...updatedCfg,
        build_profiles: updatedCfg.build_profiles ?? {},
        preset_by_build: updatedCfg.preset_by_build ?? {},
        build_overrides: updatedCfg.build_overrides ?? {},
      };
      setConfig(merged);
      const activeId = merged.active_build_id ?? rep.builds[0]?.id;
      if (activeId) setProfile(await resolveProfileForBuild(merged, activeId));
      notify(`Scan complete: ${rep.games.length} game copy(s), ${rep.builds.length} runner build(s).`);
    } catch (e) {
      notify(String(e), true);
    } finally {
      setScanning(false);
    }
  }

  async function handleSelectBuild(buildId: string) {
    if (!config) return;
    let next: AppConfig = { ...config, active_build_id: buildId };
    const rememberedPresetId = config.preset_by_build?.[buildId];
    if (rememberedPresetId) {
      const preset = config.presets.find((x) => x.id === rememberedPresetId);
      if (preset) next = { ...next, active_preset_id: preset.id, live_visual: preset.config };
    }
    setConfig(next);
    if (isTauriRuntime()) await api.saveConfig(next);
    setProfile(await resolveProfileForBuild(next, buildId));
  }

  async function handleSetBuildOverride(
    buildId: string,
    family: BuildFamily | null,
    portwatchId: string | null,
    confirmed: boolean
  ) {
    try {
      const rep = await api.setBuildOverride(buildId, family, portwatchId, confirmed);
      setDiscovery(rep);
      const cfg = await api.loadConfig();
      setConfig({ ...DEFAULT_PREVIEW_CONFIG, ...cfg });
      notify(`Saved identification override for build.`);
    } catch (e) {
      notify(String(e), true);
    }
  }

  async function handleChangeProfile(nextProfile: BuildTweaksProfile) {
    setProfile(nextProfile);
    if (!config?.active_build_id) return;
    const next: AppConfig = {
      ...config,
      build_profiles: { ...(config.build_profiles ?? {}), [config.active_build_id]: nextProfile },
    };
    setConfig(next);
    if (isTauriRuntime()) {
      try { await api.saveConfig(next); } catch { /* surfaced on explicit save */ }
    }
  }

  async function handleRecommendGoal(buildId: string, goal: OptimizationGoal) {
    try {
      const rec = await api.recommendProfileWithGoal(buildId, goal);
      await handleChangeProfile(rec);
      notify(`Generated ${goal} optimization profile (${rec.tier}).`);
    } catch (e) {
      notify(String(e), true);
    }
  }

  async function handleSelectGame(gameExe: string, gameDir: string) {
    if (!config) return;
    await persistConfig({ ...config, game_exe: gameExe, game_dir: gameDir });
  }

  async function handleLaunch() {
    if (!config?.active_build_id || !config.game_exe || !profile) return;
    setLogs([]);
    try {
      const res = await api.launchBuild(config.active_build_id, config.game_exe, profile);
      notify(`Launched PID ${res.pid}${res.hook_injected ? " with VITweaksHook.asi" : " (hook .asi not staged; color/HDR/telemetry inactive)"}.`);
    } catch (e) {
      notify(String(e), true);
    }
  }

  async function handleStop(pid: number) {
    try {
      await api.stopBuild(pid);
      notify(`Stopped process PID ${pid}.`);
    } catch (e) {
      notify(String(e), true);
    }
  }

  async function handleUpdateVisual(nextVisual: LiveVisualConfig) {
    if (!config) return;
    const nextCfg = { ...config, live_visual: nextVisual };
    setConfig(nextCfg);
    if (!isTauriRuntime()) return;
    try {
      await api.applyLiveVisual(nextVisual);
    } catch (e) {
      notify(String(e), true);
    }
  }

  async function handleSelectPreset(preset: VisualPreset) {
    if (!config) return;
    const nextCfg: AppConfig = {
      ...config,
      active_preset_id: preset.id,
      live_visual: preset.config,
      preset_by_build: config.active_build_id
        ? { ...(config.preset_by_build ?? {}), [config.active_build_id]: preset.id }
        : config.preset_by_build ?? {},
    };
    setConfig(nextCfg);
    if (isTauriRuntime()) await api.saveConfig(nextCfg);
    if (isTauriRuntime()) {
      try { await api.applyLiveVisual(preset.config); } catch { /* stored for launch */ }
    }
    notify(`Applied preset "${preset.name}".`);
  }

  async function handleSavePreset(name: string, description: string) {
    if (!config) return;
    const id = `custom-${Date.now().toString(36)}`;
    const preset: VisualPreset = { id, name, description, config: config.live_visual };
    const nextCfg: AppConfig = {
      ...config,
      presets: [...config.presets, preset],
      active_preset_id: id,
      preset_by_build: config.active_build_id
        ? { ...(config.preset_by_build ?? {}), [config.active_build_id]: id }
        : config.preset_by_build ?? {},
    };
    await persistConfig(nextCfg);
    notify(`Saved preset "${name}".`);
  }

  async function handleImportPreset(preset: VisualPreset) {
    if (!config) return;
    const exists = config.presets.some((x) => x.id === preset.id);
    const presets = exists ? config.presets.map((x) => (x.id === preset.id ? preset : x)) : [...config.presets, preset];
    await persistConfig({ ...config, presets, active_preset_id: preset.id, live_visual: preset.config });
  }

  async function handleRefreshPortwatch(allowNetwork: boolean) {
    setPwLoading(true);
    try {
      const snap = await api.fetchPortwatch(allowNetwork);
      setPortwatch(snap);
      notify(
        snap.note?.includes("Live sync failed")
          ? snap.note
          : `PortWatch snapshot: ${snap.builds.length} builds, ${snap.mods.length} mods (${snap.from_cache ? "cached" : "live"}).`,
        snap.note?.includes("Live sync failed") ?? false
      );
    } catch (e) {
      notify(String(e), true);
    } finally {
      setPwLoading(false);
    }
  }

  async function handleRunDiagnostics() {
    if (!isTauriRuntime()) {
      notify("Diagnostics require the desktop executable.", true);
      return;
    }
    try {
      const report = await api.runDiagnostics();
      const fails = report.checks.filter((c) => c.status === "fail").length;
      const warns = report.checks.filter((c) => c.status === "warn").length;
      notify(`Diagnostics complete: ${report.checks.length} checks, ${fails} failure(s), ${warns} warning(s).`, fails > 0);
      setPage("settings");
    } catch (e) {
      notify(String(e), true);
    }
  }

  const activeBuild = discovery?.builds.find((b) => b.id === config?.active_build_id) ?? null;
  const primaryGpu = hardware?.gpus[hardware.primary_gpu_index];
  const liveFps = snapshots[0]?.fps_avg;

  const paletteResults = useMemo(() => {
    const q = paletteQuery.trim().toLowerCase();
    const results: { label: string; hint: string; action: () => void }[] = [];
    for (const n of FLAT_NAV) {
      if (!q || n.label.toLowerCase().includes(q) || n.num.includes(q) || n.keywords.includes(q)) {
        results.push({ label: `${n.num} ${n.label}`, hint: "Section", action: () => setPage(n.id) });
      }
    }
    if (q) {
      for (const b of discovery?.builds ?? []) {
        if (b.name.toLowerCase().includes(q) || b.family.toLowerCase().includes(q)) {
          results.push({
            label: b.name,
            hint: `Local build · ${b.family}`,
            action: () => { void handleSelectBuild(b.id); setPage("builds"); },
          });
        }
      }
      for (const b of portwatch?.builds ?? []) {
        if (b.name.toLowerCase().includes(q)) {
          results.push({ label: b.name, hint: `PortWatch · ${b.status}`, action: () => setPage("community") });
        }
      }
      for (const m of portwatch?.mods ?? []) {
        if (m.name.toLowerCase().includes(q)) {
          results.push({ label: m.name, hint: `Mod · ${m.category}`, action: () => setPage("mods") });
        }
      }
    }
    return results.slice(0, 14);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paletteQuery, discovery, portwatch]);

  function windowAction(kind: "min" | "max" | "close") {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    if (kind === "min") void win.minimize();
    if (kind === "max") void win.toggleMaximize();
    if (kind === "close") void win.close();
  }

  const desktopRuntime = isTauriRuntime();

  return (
    <div className="app-shell">
      <header className="titlebar" data-tauri-drag-region>
        <div className="titlebar-left" data-tauri-drag-region>
          <span className="title-pill" title={activeBuild?.root_dir ?? "No build selected"}>
            {activeBuild ? `${activeBuild.name} · ${activeBuild.family}` : "No build selected"}
          </span>
        </div>

        <button
          type="button"
          className="cmd-trigger"
          onClick={() => { setPaletteOpen(true); setPaletteQuery(""); }}
          aria-label="Search sections, builds, and mods (Control K)"
        >
          <span className="cmd-trigger-left">
            {I.search({ width: 13, height: 13 })}
            <span>Search pages, builds, mods...</span>
          </span>
          <span className="kbd">Ctrl+K</span>
        </button>

        <div className="titlebar-right">
          {(primaryGpu || sensors) && (
            <span className="sensor-pill">
              {primaryGpu ? primaryGpu.name.replace("NVIDIA GeForce ", "").replace("AMD Radeon ", "") : "GPU"}
              {sensors?.gpu_temp_c !== null && sensors?.gpu_temp_c !== undefined ? ` · ${sensors.gpu_temp_c}C` : ""}
              {sensors?.cpu_usage_pct !== null && sensors?.cpu_usage_pct !== undefined ? ` · CPU ${sensors.cpu_usage_pct.toFixed(0)}%` : ""}
            </span>
          )}
          {liveFps !== undefined && liveFps > 0 && (
            <span className="badge badge-ok mono">{liveFps.toFixed(1)} FPS</span>
          )}
          <button
            type="button"
            className="icon-btn"
            onClick={() => setStudioOpen(true)}
            title="Open Palette Studio"
            aria-label="Open Palette Studio"
          >
            {I.palette({ width: 15, height: 15 })}
          </button>
          {desktopRuntime ? (
            <div className="window-controls">
              <button type="button" className="win-btn" onClick={() => windowAction("min")} aria-label="Minimize">{I.minus({ width: 14, height: 14 })}</button>
              <button type="button" className="win-btn" onClick={() => windowAction("max")} aria-label="Maximize or restore">{I.max({ width: 12, height: 12 })}</button>
              <button type="button" className="win-btn win-close" onClick={() => windowAction("close")} aria-label="Close">{I.x({ width: 14, height: 14 })}</button>
            </div>
          ) : (
            <span className="preview-badge">Browser Preview</span>
          )}
        </div>
      </header>

      <div className="workspace">
        <aside className="side-rail">
          <div>
            <div className="wordmark" data-tauri-drag-region>
              <span className="wordmark-name">VI Tweaks</span>
              <span className="wordmark-by">GTA VI Studio</span>
            </div>
            <div className="rail-groups">
              {NAV_GROUPS.map((grp) => (
                <div key={grp.group} className="nav-group">
                  <div className="nav-group-label">{grp.group}</div>
                  <nav className="nav-list" aria-label={grp.group}>
                    {grp.items.map((item) => {
                      const Icon = I[item.icon];
                      return (
                        <button
                          key={item.id}
                          type="button"
                          className={`nav-item ${page === item.id ? "is-active" : ""}`}
                          aria-current={page === item.id ? "page" : undefined}
                          onClick={() => setPage(item.id)}
                        >
                          <span className="nav-num">{item.num}</span>
                          <Icon width={15} height={15} />
                          <span className="nav-label">{item.label}</span>
                        </button>
                      );
                    })}
                  </nav>
                </div>
              ))}
            </div>
          </div>

          <div className="rail-footer">
            <div className="rail-card">
              <div className="rail-status">
                <span className={`dot ${desktopRuntime ? "dot-ok" : "dot-warn"}`} />
                <span className="truncate">
                  {desktopRuntime
                    ? hardware ? `${Math.round(hardware.system_ram_mb / 1024)} GB RAM · ${hardware.logical_cores}T` : "Probing rig..."
                    : "Standalone UI Preview"}
                </span>
              </div>
              <div className="rail-update-row">
                <span className="rail-update-ver mono">v0.1.0</span>
                <button
                  type="button"
                  className="btn btn-sm rail-update-btn"
                  disabled={pwLoading || !(config?.portwatch_sync_enabled ?? true)}
                  title={config?.portwatch_sync_enabled === false ? "Enable PortWatch sync in Settings first" : "Check PortWatch & dataset updates"}
                  onClick={() => void handleRefreshPortwatch(true)}
                >
                  {I.refresh({ width: 12, height: 12 })} {pwLoading ? "Checking..." : "Check Updates"}
                </button>
              </div>
            </div>
          </div>
        </aside>

        <main className="main-pane">
          <div className="pane-scroll">
            {page === "play" && (
              <OverviewView
                hardware={hardware}
                discovery={discovery}
                config={config}
                activeBuild={activeBuild}
                profile={profile}
                sensors={sensors}
                driverCaches={driverCaches}
                liveSnapshots={snapshots}
                fpsHistory={fpsHistory}
                logs={logs}
                scanning={scanning}
                portwatch={portwatch}
                onNavigate={setPage}
                onRescan={() => void handleRescan()}
                onLaunch={() => void handleLaunch()}
                onStop={(pid) => void handleStop(pid)}
                onQuickGoal={(goal) => activeBuild && void handleRecommendGoal(activeBuild.id, goal)}
                canLaunch={Boolean(config?.active_build_id && config?.game_exe && profile)}
                launchBlockReason={
                  !config?.active_build_id
                    ? "Select a build in Build Manager"
                    : !config?.game_exe
                      ? "Select a game copy in Build Manager"
                      : !profile
                        ? "Profile still loading..."
                        : null
                }
                onRunDiagnostics={() => void handleRunDiagnostics()}
              />
            )}

            {page === "builds" && (
              <BuildsView
                discovery={discovery}
                selectedGameExe={config?.game_exe ?? null}
                selectedBuildId={config?.active_build_id ?? null}
                overrides={config?.build_overrides ?? {}}
                profile={profile}
                activePids={activePids}
                windows={windows}
                displays={hardware?.displays ?? []}
                autoBorderless={config?.auto_borderless_watch ?? true}
                logs={logs}
                scanning={scanning}
                portwatch={portwatch}
                onSelectGameExe={(exe, dir) => void handleSelectGame(exe, dir)}
                onSelectBuild={(id) => void handleSelectBuild(id)}
                onSetOverride={(id, family, pwId, confirmed) => void handleSetBuildOverride(id, family, pwId, confirmed)}
                onRescan={(root) => void handleRescan(root)}
                onLaunch={() => void handleLaunch()}
                onStop={(pid) => void handleStop(pid)}
                onToggleAutoBorderless={async (enabled) => {
                  if (!config) return;
                  await persistConfig({ ...config, auto_borderless_watch: enabled });
                }}
                onConvertWindow={async (hwnd, borderless, monIdx) => {
                  try {
                    await api.toggleBorderless(hwnd, borderless, monIdx);
                    setWindows(await api.findWindows());
                  } catch (e) { notify(String(e), true); }
                }}
                onRefreshWindows={async () => {
                  try { setWindows(await api.findWindows()); } catch (e) { notify(String(e), true); }
                }}
                onNotify={notify}
              />
            )}

            {page === "community" && (
              <CommunityView
                snapshot={portwatch}
                loading={pwLoading}
                syncEnabled={config?.portwatch_sync_enabled ?? true}
                onRefresh={(allow) => void handleRefreshPortwatch(allow)}
              />
            )}

            {page === "mods" && (
              <ModHubView
                snapshot={portwatch}
                loading={pwLoading}
                syncEnabled={config?.portwatch_sync_enabled ?? true}
                onRefresh={(allow) => void handleRefreshPortwatch(allow)}
              />
            )}

            {page === "visuals" && (config ? (
              <VisualsView
                visual={config.live_visual}
                presets={config.presets}
                activePresetId={config.active_preset_id}
                activeBuild={activeBuild}
                liveConnected={activePids.length > 0}
                onUpdateVisual={(next) => void handleUpdateVisual(next)}
                onSelectPreset={(preset) => void handleSelectPreset(preset)}
                onSavePreset={(name, description) => void handleSavePreset(name, description)}
                onImportPreset={(preset) => void handleImportPreset(preset)}
                onNavigate={setPage}
                onNotify={notify}
              />
            ) : <div className="state-box">Loading visual configuration...</div>)}

            {page === "hdr" && (config ? (
              <HdrStudioView
                visual={config.live_visual}
                activeBuild={activeBuild}
                displays={hardware?.displays ?? []}
                liveConnected={activePids.length > 0}
                onUpdateVisual={(next) => void handleUpdateVisual(next)}
                onNotify={notify}
              />
            ) : <div className="state-box">Loading HDR Studio...</div>)}

            {page === "optimize" && (
              <OptimizerView
                hardware={hardware}
                build={activeBuild}
                profile={profile}
                onChangeProfile={(next) => void handleChangeProfile(next)}
                onApplyGoal={(goal) => activeBuild && void handleRecommendGoal(activeBuild.id, goal)}
                onNotify={notify}
              />
            )}

            {page === "upscaling" && (
              <RuntimesView
                runtimes={runtimes}
                build={activeBuild}
                profile={profile}
                onChangeProfile={(next) => void handleChangeProfile(next)}
                onRefreshRuntimes={async () => {
                  try { setRuntimes(await api.inspectRuntimes()); } catch (e) { notify(String(e), true); }
                }}
                onNotify={notify}
              />
            )}

            {page === "shaders" && (
              <ShadersView
                build={activeBuild}
                gameDir={config?.game_dir ?? null}
                gameExe={config?.game_exe ?? null}
                profile={profile}
                driverCaches={driverCaches}
                preloadProgress={preloadProgress}
                onRefreshDriverCaches={async () => {
                  try { setDriverCaches(await api.inspectDriverCaches()); } catch (e) { notify(String(e), true); }
                }}
                onChangeProfile={(next) => void handleChangeProfile(next)}
                onNotify={notify}
              />
            )}

            {page === "performance" && (
              <PerformanceView
                sensors={sensors}
                cpuHistory={cpuHistory}
                gpuTempHistory={gpuTempHistory}
                liveSnapshots={snapshots}
                fpsHistory={fpsHistory}
                frametimeHistory={frametimeHistory}
                vramHistory={vramHistory}
                onNotify={notify}
              />
            )}

            {page === "settings" && (config ? (
              <SettingsView
                config={config}
                themePreset={themePreset}
                onThemePreset={handleThemePreset}
                onOpenPaletteStudio={() => setStudioOpen(true)}
                onSaveConfig={(next) => void persistConfig(next)}
                onNotify={notify}
              />
            ) : <div className="state-box">Loading settings...</div>)}
          </div>

          <footer className="action-footer">
            <div className="action-footer-meta">
              <span className={`dot ${snapshots[0] ? "dot-ok" : scanning ? "dot-warn" : ""}`} aria-hidden="true" />
              <span>
                {snapshots[0]
                  ? `${activeBuild?.name ?? "Build"} running · PID ${snapshots[0].pid} · ${snapshots[0].fps_avg.toFixed(1)} FPS`
                  : scanning
                    ? "Scanning local installations..."
                    : activeBuild
                      ? `${activeBuild.name} ready${config?.game_exe ? "" : " (select game EXE)"}`
                      : "No build selected"}
              </span>
              {saveState && <span className="save-badge" role="status">{saveState}</span>}
            </div>

            <div className="action-footer-btns">
              <Button type="button" variant="ghost" onClick={() => setPage("shaders")}>
                {I.cpu({ width: 15, height: 15 })} Prepare Shaders
              </Button>
              {snapshots[0] ? (
                <Button type="button" variant="destructive" className="btn-launch" onClick={() => void handleStop(snapshots[0].pid)}>
                  {I.stop({ width: 15, height: 15 })} Stop
                </Button>
              ) : (
                <Button
                  type="button"
                  variant="default"
                  className="btn-launch"
                  disabled={!(config?.active_build_id && config?.game_exe && profile)}
                  onClick={() => void handleLaunch()}
                >
                  {I.play({ width: 15, height: 15 })} Play
                </Button>
              )}
            </div>
          </footer>
        </main>
      </div>

      <PaletteStudio
        open={studioOpen}
        presetId={themePreset}
        overrides={themeOverrides}
        onPreset={handleThemePreset}
        onOverride={handleTokenOverride}
        onResetOverrides={() => setThemeOverrides({})}
        onClose={() => setStudioOpen(false)}
        onNotify={notify}
      />

      <div className="toast-stack" aria-live="polite">
        {toasts.map((t) => (
          <div key={t.id} className={`toast ${t.err ? "toast-err" : "toast-ok"}`} role={t.err ? "alert" : "status"}>
            <span>{t.msg}</span>
            <button type="button" aria-label="Dismiss notification" onClick={() => setToasts((prev) => prev.filter((x) => x.id !== t.id))}>
              {I.x({ width: 13, height: 13 })}
            </button>
          </div>
        ))}
      </div>

      <Dialog open={paletteOpen} onOpenChange={setPaletteOpen}>
        <DialogContent
          showCloseButton={false}
          className="palette max-w-[560px] gap-0 border-0 bg-page p-0 overflow-hidden shadow-2xl"
        >
          <DialogTitle className="sr-only">Command Palette</DialogTitle>
          <div className="palette-input-row">
            {I.search({ width: 16, height: 16 })}
            <input
              autoFocus
              type="text"
              value={paletteQuery}
              onChange={(e) => setPaletteQuery(e.target.value)}
              placeholder="Jump to section (01-11), local build, PortWatch build, or mod..."
              aria-label="Search query"
              onKeyDown={(e) => {
                if (e.key === "Enter" && paletteResults[0]) {
                  paletteResults[0].action();
                  setPaletteOpen(false);
                }
              }}
            />
            <kbd>Esc</kbd>
          </div>
          <div className="palette-results">
            {paletteResults.length === 0 && <div className="state-box">No matches found.</div>}
            {paletteResults.map((r, i) => (
              <button
                key={`${r.label}-${i}`}
                type="button"
                className="palette-item"
                onClick={() => { r.action(); setPaletteOpen(false); }}
              >
                <span>{r.label}</span>
                <span className="palette-hint mono">{r.hint}</span>
              </button>
            ))}
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
