import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  BuildFamily,
  BuildSummaryRow,
  BuildTweaksProfile,
  CacheStats,
  DiagnosticsReport,
  DiscoveryReport,
  DriverCacheEntry,
  GameWindowInfo,
  HardwareReport,
  HardwareSensorSnapshot,
  LiveVisualConfig,
  OptimizationGoal,
  PerfSessionRecord,
  PortWatchSnapshot,
  ProfileRecommendation,
  RuntimeComponentId,
  RuntimeComponentStatus,
  ShaderCompileResult,
  ShaderLogReport,
  ShaderPackInfo,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const TAURI_PREVIEW_ERR =
  "Desktop runtime not attached in browser preview. Launch vi-tweaks.exe for live backend operations.";

async function callTauri<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(TAURI_PREVIEW_ERR);
  }
  return invoke<T>(cmd, args);
}

export async function pickDirectory(title: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    throw new Error(TAURI_PREVIEW_ERR);
  }
  const chosen = await open({ directory: true, multiple: false, title });
  return typeof chosen === "string" && chosen.length > 0 ? chosen : null;
}

export async function pickFiles(
  title: string,
  filters: { name: string; extensions: string[] }[],
  multiple = false
): Promise<string[]> {
  if (!isTauriRuntime()) {
    throw new Error(TAURI_PREVIEW_ERR);
  }
  const chosen = await open({ multiple, title, filters });
  if (!chosen) return [];
  return (Array.isArray(chosen) ? chosen : [chosen]).filter((p) => p.length > 0);
}

export async function saveFile(
  title: string,
  defaultPath: string,
  filters: { name: string; extensions: string[] }[]
): Promise<string | null> {
  if (!isTauriRuntime()) {
    throw new Error(TAURI_PREVIEW_ERR);
  }
  const dest = await save({ title, defaultPath, filters });
  return typeof dest === "string" && dest.length > 0 ? dest : null;
}

export const api = {
  probeHardware: () => callTauri<HardwareReport>("cmd_probe_hardware"),
  discoverWorkspace: (extraRoots?: string[]) =>
    callTauri<DiscoveryReport>("cmd_discover_workspace", { extraRoots }),
  loadConfig: () => callTauri<AppConfig>("cmd_load_config"),
  saveConfig: (cfg: AppConfig) => callTauri<void>("cmd_save_config", { cfg }),
  applyLiveVisual: (visual: LiveVisualConfig) =>
    callTauri<void>("cmd_apply_live_visual", { visual }),
  recommendProfile: (buildId: string) =>
    callTauri<BuildTweaksProfile>("cmd_recommend_profile", { buildId }),
  launchBuild: (buildId: string, gameExe: string, profile: BuildTweaksProfile) =>
    callTauri<{ pid: number; command_line: string; hook_injected: boolean; shader_overlay_dir: string | null }>(
      "cmd_launch_build",
      { buildId, gameExe, profile }
    ),
  stopBuild: (pid: number) => callTauri<void>("cmd_stop_build", { pid }),
  preloadShaders: (buildId: string, gameDir: string, gameExe: string, threads: string) =>
    callTauri<number>("cmd_preload_shaders", { buildId, gameDir, gameExe, threads }),
  findWindows: () => callTauri<GameWindowInfo[]>("cmd_find_windows"),
  toggleBorderless: (hwnd: number, borderless: boolean, monitorIndex?: number) =>
    callTauri<void>("cmd_toggle_borderless", { hwnd, borderless, monitorIndex }),
  inspectRuntimes: () => callTauri<RuntimeComponentStatus[]>("cmd_inspect_runtimes"),
  installRuntime: (id: RuntimeComponentId) =>
    callTauri<RuntimeComponentStatus>("cmd_install_runtime", { id }),
  deployRuntime: (id: RuntimeComponentId, buildId: string, asProxyDxgi: boolean, asProxyWinmm: boolean) =>
    callTauri<void>("cmd_deploy_runtime", { id, buildId, asProxyDxgi, asProxyWinmm }),
  deployReshadeBridge: (buildId: string) =>
    callTauri<string>("cmd_deploy_reshade_bridge", { buildId }),
  restoreBuild: (buildId: string) => callTauri<void>("cmd_restore_build", { buildId }),
  importCustomRuntime: (id: RuntimeComponentId, files: string[]) =>
    callTauri<string[]>("cmd_import_custom_runtime", { id, files }),
  runNvProfile: (exePath: string, heapMb: number) =>
    callTauri<void>("cmd_run_nv_profile", { exePath, heapMb }),
  runDefenderExclusion: (cacheDir: string) =>
    callTauri<void>("cmd_run_defender_exclusion", { cacheDir }),
  listShaderPacks: () => callTauri<ShaderPackInfo[]>("cmd_list_shader_packs"),
  syncShaders: (buildId: string) =>
    callTauri<ShaderCompileResult>("cmd_sync_shaders", { buildId }),
  inspectCache: (cacheDir: string) =>
    callTauri<CacheStats>("cmd_inspect_cache", { cacheDir }),
  exportCache: (cacheDir: string, archivePath: string) =>
    callTauri<number>("cmd_export_cache", { cacheDir, archivePath }),
  importCache: (archivePath: string, targetCacheDir: string) =>
    callTauri<number>("cmd_import_cache", { archivePath, targetCacheDir }),
  analyzeLogs: (buildId: string) =>
    callTauri<ShaderLogReport>("cmd_analyze_logs", { buildId }),
  listPerfSessions: (buildId?: string) =>
    callTauri<PerfSessionRecord[]>("cmd_list_perf_sessions", { buildId: buildId ?? null }),
  summarizePerfByBuild: () => callTauri<BuildSummaryRow[]>("cmd_summarize_perf_by_build"),
  exportPerfCsv: (sessionId: number, outPath: string) =>
    callTauri<void>("cmd_export_perf_csv", { sessionId, outPath }),
  fetchPortwatch: (allowNetwork: boolean) =>
    callTauri<PortWatchSnapshot>("cmd_fetch_portwatch", { allowNetwork }),
  runDiagnostics: () => callTauri<DiagnosticsReport>("cmd_run_diagnostics"),
  inspectDirectory: (path: string) =>
    callTauri<DiscoveryReport>("cmd_inspect_directory", { path }),
  clearCache: (cacheDir: string) =>
    callTauri<[number, string]>("cmd_clear_cache", { cacheDir }),
  pollSensors: () => callTauri<HardwareSensorSnapshot>("cmd_poll_sensors"),
  inspectDriverCaches: () => callTauri<DriverCacheEntry[]>("cmd_inspect_driver_caches"),
  recommendProfileWithGoal: (buildId: string, goal: OptimizationGoal) =>
    callTauri<BuildTweaksProfile>("cmd_recommend_profile_with_goal", { buildId, goal }),
  explainProfile: (buildId: string, profile: BuildTweaksProfile) =>
    callTauri<ProfileRecommendation[]>("cmd_explain_profile", { buildId, profile }),
  setBuildOverride: (
    buildId: string,
    family: BuildFamily | null,
    portwatchId: string | null,
    confirmed: boolean
  ) =>
    callTauri<DiscoveryReport>("cmd_set_build_override", {
      buildId,
      family,
      portwatchId,
      confirmed,
    }),
  writeTextFile: (path: string, contents: string) =>
    callTauri<void>("cmd_write_text_file", { path, contents }),
  readTextFile: (path: string) => callTauri<string>("cmd_read_text_file", { path }),
};

export async function openExternal(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  const { open } = await import("@tauri-apps/plugin-shell");
  await open(url);
}
