/**
 * Sample answers for looking at the interface in a plain browser during development.
 * Everything here is invented and named as such. Release builds do not contain this file.
 */
import type {
  Build, BuildDetail, BuildSaves, CacheView, Community, CommunityBuild, Config, Hardware, HistoryEntry, Library, Live, Look, Mod, Option, Plan, Preset,
  Recommendation, Recording, RecordingInfo, Report, SaveSet, Sensors, Start,
} from "@/lib/types";

const neutral: Look = {
  enabled: true, exposure: 0, contrast: 1, brightness: 0, saturation: 1, vibrance: 0, gamma: 1, highlights: 0, shadows: 0, temperature: 0,
  tint: 0, sharpening: 0, hdr_custom: false, hdr_paper_white: 203, hdr_peak: 1000, hdr_rolloff: 0.5, hdr_black: 0,
};
const known = (value: number) => ({ state: "known" as const, value, origin: "measured" as const });
const days = (n: number) => new Date(Date.now() - n * 86400_000).toISOString();

const build = (id: string, name: string, family: string, family_name: string, over: Partial<Build> = {}): Build => ({
  id, name, family, family_name, launch: "larp", version: "0.0.1", build_stamp: "sample", exe_path: `C:\\Sample\\${id}\\${id}.exe`, root_dir: `C:\\Sample\\${id}`,
  bin_dir: `C:\\Sample\\${id}`, confidence: "high", evidence: [{ family, detail: "Sample evidence: the program carries this project's build marker", weight: 10 }, { family: "cnf-larp", detail: "quotes it", weight: 1 }],
  alternatives: [], portwatch_id: `${id}`, repo: "sample/project", vendors: ["nvidia"], note: null,
  paths: { data: `C:\\Sample\\${id}\\data`, cache: `C:\\Sample\\${id}\\data\\cache`, logs: `C:\\Sample\\${id}\\logs`, settings: `C:\\Sample\\${id}\\data\\settings.ini`, options: null, shader_replace: null, found_by: "Found through the launcher's own settings." },
  components: [{ id: "dlss", label: "DLSS Super Resolution", path: "nvngx_dlss.dll", version: "310.0.0" }], variables: [], ...over,
});
const report: Report = {
  games: [{ game_dir: "C:\\Sample\\game", game_exe: "C:\\Sample\\game\\game_scarlett_master.exe", issues: [] }],
  builds: [
    build("sample-a", "Sample build A", "vi-tweaks-build", "vi-tweaks build"),
    build("sample-b", "Sample build B", "cnf-larp", "CNF-LARP", { confidence: "medium", version: "1.3.0" }),
    build("sample-c", "Sample build with a rather long folder name", "unknown", "Unknown build", { confidence: "low", version: null, launch: "none", portwatch_id: null, vendors: [], evidence: [], repo: null }),
  ],
  scanned_roots: ["C:\\Sample"], missing_roots: [],
};
const presets: Preset[] = [
  { id: "neutral", name: "Neutral", description: "The game's own picture.", built_in: true, settings: neutral },
  { id: "warm", name: "Warm evening", description: "Softer contrast and warmer light.", built_in: true, settings: { ...neutral, temperature: 0.25, contrast: 0.95, shadows: 0.15 } },
  { id: "mine", name: "My sample preset", description: "", built_in: false, settings: { ...neutral, vibrance: 0.3 } },
];
let config: Config = {
  version: 2, game_dir: "C:\\Sample\\game", active_build_id: "sample-a", search_roots: ["D:\\Sample builds"], online: true,
  appearance: { theme: "graphite", accent: null, reduce_motion: false, compact_sidebar: false }, presets, default_look: neutral, looks: {}, launch: {}, build_overrides: {}, saved_mods: [], back_up_saves: false,
};

const opt = (group: string, label: string, values: string[], about: string, over: Partial<Option> = {}): Option => ({
  section: group.toLowerCase(), key: label.toLowerCase().replace(/\W+/g, "_"), label, about, group, values, range: null, applies: "next-start", variable: null, untested: false, no_effect: false, current: "default", ...over,
});
const onoff = ["default", "on", "off"];
const options: Option[] = [
  opt("Upscaling", "Upscaler", ["default", "dlss", "taa", "off"], "Sample text: which method builds the final picture.", { current: "dlss", applies: "at-once", variable: "LARP_SAMPLE" }),
  opt("Upscaling", "Render scale", [], "Sample text: render size as a share of the output.", { range: [33, 100], current: "67" }),
  opt("Upscaling", "Frame generation", onoff, "Sample text: adds frames between rendered ones."),
  opt("Ray tracing", "Reflections", onoff, "Sample text: traced reflections on water and cars."),
  opt("Ray tracing", "Path tracing", onoff, "Sample text: full light simulation.", { untested: true }),
  opt("Textures", "Texture pool", ["default", "2048", "4096", "8192"], "Sample text: graphics memory for textures, in MB."),
  opt("Display", "HDR output", onoff, "Sample text: use the display's HDR mode.", { applies: "at-once-with-reload" }),
  opt("Display", "Old switch", onoff, "Sample text.", { no_effect: true }),
];
const detail = (id: string): BuildDetail => {
  const b = report.builds.find((x) => x.id === id)!;
  const none = b.launch === "none";
  return {
    settings: { build_id: id, file: b.paths.settings, file_exists: true, source: none ? "none" : "own-file", options: none ? [] : options, undocumented: [], reason: none ? "VI Tweaks does not know this build, so it cannot tell which options it accepts." : null },
    can: { live_look: id === "sample-a" ? "native" : null, perf_overlay: !none, preload: !none, shader_heap: !none, custom_shaders: false, launch: !none },
    command: none ? null : { exe: b.exe_path, args: ["run", "C:\\Sample\\game\\game_scarlett_master.exe", "--execute"], env: { LARP_CONSOLE: "series-x" }, notes: [] },
  };
};

const hardware: Hardware = {
  gpus: [{ name: "Sample GPU 8 GB", vendor: "Nvidia", dedicated_vram_mb: 8192, driver_version: "000.00", supports_dx12_2: true, supports_mesh_shaders: true, supports_dxr_1_1: true }],
  primary_gpu_index: 0, system_ram_mb: 32768, logical_cores: 16, cpu_name: "Sample CPU", windows_version: "Windows 11", os_build: "26100",
  displays: [
    { device_name: "1", id: "screen-1", name: "Sample HDR screen", sdr_white_nits: 240, width: 2560, height: 1440, refresh_hz: 165, hdr_active: true, color_space_label: "HDR10", min_luminance_nits: 0.05, max_luminance_nits: 620, max_full_frame_nits: 400, bits_per_color: 10 },
    { device_name: "2", id: "screen-2", name: "", sdr_white_nits: 80, width: 1920, height: 1080, refresh_hz: 60, hdr_active: false, color_space_label: "SDR", min_luminance_nits: 0.5, max_luminance_nits: 270, max_full_frame_nits: 270, bits_per_color: 8 },
  ],
};

const cb = (id: string, name: string, score: number | null, fps: number, over: Partial<CommunityBuild> = {}): CommunityBuild => ({
  id, name, repo: "sample/project", status: "testing", score, reached: "playable", playable: true, reports: 120, testers: 90, with_evidence: 14, fps, fps_range: [fps - 2, fps + 2],
  vram_gb: 9.7, vram_is_minimum: false, ram_gb: 11, ram_is_minimum: false, render: 0.76, works_share: 0.94, crashes_per_hour: 0.2,
  features: { lighting: 0.85, shadows: 0.8, raytracing: 0.55, hud: 0.93 }, by_vendor: { NVIDIA: { reports: 110, fps } }, by_os: { Windows: { reports: 100, fps } }, rt: "off",
  modes: { on: { score: 80, fps: fps - 5, render: 0.88 }, off: { score, fps, render: 0.76 } }, burst: false, ...over,
});
const mod = (id: string, name: string, over: Partial<Mod> = {}): Mod => ({
  id, name, category: "other", description: "Invented entry for checking the layout.", author: "sample", url: "https://example.com", licence: "MIT", language: "Rust", topics: [], stars: 12, likes: 3, trending: 1,
  pushed_at: days(2), listed_at: days(20), release: "v0.1", release_at: days(5), archived: false, stale: false, gone: false, works_with: [{ build: "sample-a", name: "Sample build A", yes: 4, total: 5, said_by_developer: true }], ...over,
});
const snap = <T,>(data: T[]) => ({ data, updated_at: days(0.1), fetched_at: days(0.05), checked_at: days(0.02), skipped: 0 });
const community: Community = {
  builds: snap([
    cb("sample-a", "Sample A", 91.9, 31.3, { burst: true }), cb("sample-b", "Sample B", 84.2, 28, { rt: "on", reports: 40 }),
    cb("sample-d", "Sample D", 71.5, 22, { by_vendor: { AMD: { reports: 3, fps: 22 } }, reports: 3, vram_is_minimum: true }), cb("sample-e", "Sample retired", 60, 20, { status: "retired" }),
    cb("sample-f", "Sample without a score", null, 12, { modes: {}, rt: null }),
  ]),
  mods: snap([mod("m1", "Sample launcher", { category: "launchers", trending: 9 }), mod("m2", "Sample project that is gone", { gone: true, works_with: [] }), mod("m3", "Sample archived project", { archived: true, category: "graphics" })]),
  reference: "Sample test PC", testers: 1234, reports: 5678, pick: "sample-a", problems: [],
};

const frames = (n: number, base: number, seed = 1) => {
  let s = seed;
  const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
  return Array.from({ length: n }, (_, i) => base + Math.sin(i / 90) * 2.5 + (rnd() - 0.5) * 3 + (rnd() > 0.996 ? 30 + rnd() * 25 : 0));
};
const summary = (f: number[]) => {
  const total = f.reduce((a, b) => a + b, 0);
  const sorted = [...f].sort((a, b) => a - b);
  const at = (p: number) => sorted[Math.floor((sorted.length - 1) * p)];
  const low = (share: number) => { const part = sorted.slice(-Math.max(1, Math.floor(f.length * share))); return 1000 / (part.reduce((a, b) => a + b, 0) / part.length); };
  return { frames: f.length, seconds: total / 1000, fps: (1000 * f.length) / total, rendered_fps: null, median_ms: at(0.5), p95_ms: at(0.95), p99_ms: at(0.99), low_1: low(0.01), low_01: low(0.001), hitches: f.filter((x) => x > 50).length, worst_ms: sorted.at(-1)! };
};
const rec = (id: number, name: string, base: number, driver: string): Recording => {
  const frames_ms = frames(3600, base, id);
  const s = summary(frames_ms);
  return {
    id, name, build_id: "sample-a", build_name: "Sample build A", started_at: days(id), source: "build", missed: 0, summary: s, frames_ms,
    conditions: { gpu: "Sample GPU 8 GB", driver, cpu: "Sample CPU", ram_mb: 32768, build: "Sample", build_version: "0.0.1", console: "series-x", output_size: "2560x1440", hdr: false, options: { Upscaler: "dlss" } },
    sensors: Array.from({ length: Math.floor(s.seconds) }, (_, t) => ({ t, gpu_load: 90 + Math.sin(t / 7) * 8, gpu_temp: 64 + t / 20, gpu_power: 250, vram_mb: 6800 + t * 8, cpu_load: 40 + Math.cos(t / 5) * 12, ram_mb: 18000 })),
  };
};
let recordings = [rec(1, "Sample run, default", 31, "000.00"), rec(2, "Sample run, DLSS", 24, "000.00"), rec(3, "Sample run, old driver", 35, "999.99")];
const info = ({ frames_ms: _, sensors: __, ...r }: Recording): RecordingInfo => r;

const library = (id: string, label: string, over: Partial<Library> = {}): Library => ({
  id, label, version: "1.2.3", publisher: "Sample publisher", signer: "Sample Corporation", about: "Invented entry for checking the layout.", caution: null, vendors: ["nvidia"], files: [{ name: `${id}.dll` }], downloaded: false, bytes: 0, target: { installed: "1.0.0", up_to_date: false, blocked: null }, ...over,
});
const recommendation = (id: string, title: string, over: Partial<Recommendation> = {}): Recommendation => ({
  id, title, why: "Sample reason based on this PC.", benefit: "Sample benefit.", downside: "Sample downside.", basis: "Sample basis.", origin: "developer", applies: "next-start", undo: "Undo it from History.", unconfirmed: false,
  planned: [{ label: "Texture pool", from: "default", to: "2048" }], action: { kind: "settings", changes: [{ section: "textures", key: "texture_pool", value: "2048" }] }, ...over,
});
const cache: CacheView = {
  info: {
    dir: "C:\\Sample\\data\\cache", exists: true, total_bytes: 3.4e9, newest_unix: Date.now() / 1000 - 8000,
    parts: [
      { id: "pipelines", name: "Compiled pipelines", if_cleared: "Built again as you play, with stutter at first.", clearable: true, bytes: 2.1e9, files: 18213 },
      { id: "shaders", name: "Translated shaders", if_cleared: "Translated again on the next start.", clearable: true, bytes: 1.2e9, files: 9120 },
      { id: "images", name: "Images", if_cleared: "", clearable: false, bytes: 1e8, files: 40 },
    ],
  },
  backups: [{ id: "b1", created_at: days(3), parts: ["pipelines"], bytes: 1.9e9 }], shared_with: [],
};
const history: HistoryEntry[] = [
  { id: "h1", label: "Upscaler: dlss", scope: "sample-a", created_at: days(0.2), state: "applied", files: [{ path: "C:\\Sample\\sample-a\\data\\settings.ini", before_sha256: "a", after_sha256: "b" }], conflicts: [] },
  { id: "h2", label: "Install Sample library 1.2.3", scope: "sample-a", created_at: days(4), state: "applied", files: [{ path: "C:\\Sample\\a.dll", before_sha256: null, after_sha256: "b" }, { path: "C:\\Sample\\b.dll", before_sha256: null, after_sha256: "b" }], conflicts: [{ path: "C:\\Sample\\a.dll", reason: "changed since", stops: false }] },
];
const saveSet = (digest: string, ...names: string[]): SaveSet => ({
  slots: names.map((n, i) => ({ id: `SARC00${String(i).padStart(2, "0")}`, name: n || null, autosave: i === 1, saved_unix: Date.now() / 1000 - 4000 - i * 90_000, bytes: 350_000 + i * 12_000 })),
  bytes: names.length * 350_000, newest_unix: names.length ? Date.now() / 1000 - 4000 : null, players: ["0/0"], damaged: [], digest,
});
const saves: BuildSaves[] = [
  { build_id: "sample-a", set: saveSet("a", "Sample mission", "Sample mission two", ""), problem: null, shared_with: [], aside: saveSet("old", "Older sample"), backups: [{ id: "1", build_name: "Sample build A", created_at: days(2), reason: "asked", set: saveSet("b1", "Sample mission two") }] },
  { build_id: "sample-b", set: saveSet("b", "Sample from B"), problem: null, shared_with: [], aside: null, backups: [] },
  { build_id: "sample-c", set: null, problem: "No data folder was found for this build. Start it once first.", shared_with: [], aside: null, backups: [] },
];
const plan = (label: string): Plan => ({ token: "sample", label, files: [{ path: "C:\\Sample\\sample-a\\data\\settings.ini", action: "replace", size_before: 14200, size_after: 14210 }] });

const handlers = new Map<string, (p: unknown) => void>();
export function listen(event: string, handle: (p: unknown) => void) {
  handlers.set(event, handle);
  return () => void handlers.delete(event);
}
let running: { pid: number; since: number; id: string } | null = null;
let recording: number | null = null;
let tick = 0;
setInterval(() => {
  tick++;
  const s: Sensors = {
    cpu_load: known(38 + Math.sin(tick / 5) * 10), cpu_temp: { state: "unavailable", reason: "Windows has no dependable way to read this without a driver." }, ram_used_mb: 18200, ram_total_mb: 32768,
    gpu_load: known(running ? 94 : 12), gpu_temp: known(running ? 71 : 44), gpu_power_w: known(running ? 268 : 31), gpu_clock_mhz: known(1890), gpu_mem_clock_mhz: known(9500), gpu_fan: known(52), vram_used_mb: known(running ? 7100 : 1400), vram_total_mb: known(8192),
  };
  if (tick % 2) handlers.get("sensors")?.(s);
  const f = running ? frames(16, 31, tick + 1) : [];
  const live: Live = {
    running: running ? [{
      pid: running.pid, build_id: running.id, build_name: report.builds.find((b) => b.id === running!.id)!.name, ours: true, uptime_s: (Date.now() - running.since) / 1000, linked: true, fps: 31.8, rendered_fps: null, frame_time_ms: 31.4, total_frames: tick * 16, low_1: 27.9, frames: f, window: "borderless",
      status: { producer: "build", version: "sample", width: 2560, height: 1440, color: "sdr", grade_active: true, up_to_date: true, error: null, display_peak_nits: 620, vram_used_mb: 7100, vram_budget_mb: 7600 },
    }] : [],
    recording: recording && running ? { pid: running.pid, build_id: running.id, seconds: (Date.now() - recording) / 1000, frames: tick * 16, source: "build", fps: 31.8 } : null,
  };
  handlers.get("live")?.(live);
}, 500);

const esc = "\x1b";
const printed = (s: number, level: string, target: string, text: string) => `${esc}[2m2026-12-12T05:11:${String(s % 60).padStart(2, "0")}.100000Z${esc}[0m ${esc}[32m ${level}${esc}[0m ${esc}[2m${target}${esc}[0m${esc}[2m:${esc}[0m ${text}`;
const sampleOutput = [
  "console        Sample console", "settings       C:\\Sample\\settings.ini: every option at default",
  printed(1, "INFO", "sample::store", `sample store: new ${esc}[3mdir${esc}[0m=C:\\Sample\\cache files=12`),
  ...Array.from({ length: 12 }, (_, i) => printed(2 + i * 4, "INFO", "sample::host", `${(29 + (i % 3) / 2).toFixed(1)} fps, 33.${i} ms/frame`)),
  printed(51, "WARN", "sample::host", "hitch: sample frame took long dt_ms=81.0 present_ms=0.4"),
].join("\n");

const answers: Record<string, (a: any) => unknown> = {
  start: (): Start => ({ version: "sample", config, report, notices: [], families: [...new Map(report.builds.map((b) => [b.family, { id: b.family, name: b.family_name }])).values()], neutral_look: neutral }),
  save_config: (a) => (config = a.config), hardware: () => hardware, scan: () => report, build_detail: (a) => detail(a.buildId), community: () => community, history: () => history,
  plan_settings: (a) => plan(a.label), plan_cleanup: () => null, apply_plan: () => ({}), undo_change: () => ({}), correct_build: () => report,
  crashes: (a) => (a.buildId === "sample-a" ? [{ unix: Date.now() / 1000 - 9000, title: "Sample crash", advice: "Sample advice about driver shader memory.", line: "sample: what the build wrote", said: ["sample words"], count: 1 }, { unix: null, title: "Older sample crash", advice: "Sample advice.", line: "sample: older", said: [], count: 2 }] : []),
  shader_heap: () => ({ sizes: [1024, 2048], now: [{ program: "sample.exe", profile: "sample", mb: 1024 }] }), raise_shader_heap: () => null,
  controls: (a) => (a.buildId !== "sample-a" ? null : {
    file: "C:\\Sample\\bindings.ini", exists: true, has_sets: false, blocked: null, accepted: ["W", "Q", "E", "Esc", "Mouse1", "Mouse4", "WheelUp", "0xBA"],
    actions: [
      { id: "MoveUp", label: "Sample forward", group: "Sample group", about: "Sample text.", default: "W", single: false, keys: ["W"] },
      { id: "Dive", label: "Sample dive", group: "Sample group", about: "", default: "Q", single: true, keys: ["Q"] },
    ],
    options: [{ id: "Sensitivity", label: "Sample speed", about: "", values: [], range: [0.005, 5], default: "0.1", value: "0.1" }, { id: "InvertY", label: "Sample invert", about: "", values: [["1", "On"], ["0", "Off"]], range: null, default: "0", value: "0" }],
  }), plan_controls: () => plan("Sample keys"),
  updates: () => ({ checked_at: 1, problem: null, builds: [{ build_id: "sample-a", project: "Sample project", based_on: true, tag: "v9.9.9", published_at: days(1), url: "https://example.com", newer: true }, { build_id: "sample-b", project: "Sample B", based_on: false, tag: "v0.0.1", published_at: null, url: "https://example.com", newer: false }] }),
  installed_mods: (a) => (a.buildId !== "sample-a" ? null : { folder: "C:\\Sample\\mods", exists: true, held_back: null, shared_with: ["Sample build B"], items: [{ file: "SampleHost.dll", on: true, bytes: 904704, modified: 1, version: "0.0.1", loaded_by: null }, { file: "SampleMenu.asi", on: false, bytes: 1e6, modified: null, version: null, loaded_by: null }] }),
  plan_mod: () => plan("Sample mod"),
  saves: () => saves, plan_saves: () => ({ plan: plan("Use sample saves"), warnings: ["Sample warning."] }), pick_saves: () => null, export_saves: () => true, back_up_saves: () => null, delete_save_backup: () => null,
  launch: (a) => { running = { pid: 4242, since: Date.now(), id: a.buildId }; return { pid: 4242, notes: [] }; }, stop: () => { running = null; recording = null; },
  build_output: () => sampleOutput, log_report: () => ({ file: "sample.log", replaced: 0, refused: [], problems: [{ title: "Sample problem", advice: "Sample advice.", line: "sample log line", count: 3 }], partial: false }),
  diagnostics: () => [{ name: "Graphics card", state: "ok", detail: "Sample GPU" }, { name: "Shader compiler", state: "info", detail: "Sample: not installed" }, { name: "Game folder", state: "attention", detail: "Sample: something to look at" }],
  recommendations: () => [recommendation("a", "Give textures less memory"), recommendation("b", "Turn on GPU scheduling", { action: { kind: "manual", open: "ms-settings:display-advancedgraphics" }, planned: [], unconfirmed: true }), recommendation("c", "Raise the driver's shader limit", { action: { kind: "shader-heap" }, planned: [] })],
  libraries: () => [library("dlss", "DLSS Super Resolution"), library("fsr", "FSR", { downloaded: true, bytes: 2e7, vendors: [] }), library("xess", "XeSS", { target: { installed: null, up_to_date: false, blocked: "Sample: this build never loads it." } }), library("mfg", "Frame generation", { signer: null, caution: "Sample caution text.", target: { installed: "1.2.3", up_to_date: true, blocked: null } })],
  plan_library: () => plan("Install sample library"), plan_own_library: () => null, cache_info: () => cache, driver_caches: () => [{ name: "NVIDIA DirectX cache", path: "C:\\Sample", bytes: 1.1e9 }], compile_shaders: () => ({ compiler: null, compiled: [], errors: [] }),
  bundled_shaders_info: () => ({
    available: true,
    compiler: null,
    hlsl_count: 94,
    views_count: 64,
    interface_count: 5,
    include_count: 6,
    compiled_count: 0,
    source_bytes: 45_000_000,
    retired_excluded: 18,
    entries: [
      { name: "002e93a6cc2aa355.compute", stage: "compute", source_bytes: 266441, compiled_bytes: null, has_views: true, has_interface: true },
      { name: "02737aba304c298a.compute", stage: "compute", source_bytes: 21397, compiled_bytes: null, has_views: true, has_interface: false },
    ],
  }),
  compile_bundled_shaders: () => ({ compiler: null, compiled: [], errors: [] }),
  plan_bundled_shaders: () => plan("Install 94 VI Tweaks replacement shaders"),
  vi_tweaks_build_status: () => ({
    repo: "Vertixx01/vi-tweaks-build",
    online: true,
    mode: "source",
    release: null,
    head: { short_sha: "5167247", committed_at: days(1), url: "https://github.com/Vertixx01/vi-tweaks-build" },
    lookup_error: null,
    install_dir: "C:\\Sample\\Builds\\vi-tweaks-build",
    already_installed: false,
    has_agility: false,
    can_build_from_source: true,
    tools: [
      { id: "git", label: "Git", available: true, detail: "C:\\Program Files\\Git\\cmd\\git.exe" },
      { id: "rust", label: "Rust & Cargo", available: true, detail: "cargo.exe (x86_64-pc-windows-msvc)" },
      { id: "msvc", label: "Visual Studio C++ tools", available: true, detail: "VS 2022 Build Tools" },
      { id: "dxc", label: "Windows SDK (dxc.exe)", available: true, detail: "dxc.exe" },
      { id: "powershell", label: "PowerShell", available: true, detail: "powershell.exe" },
    ],
  }),
  pick_vi_tweaks_build_folder: () => "C:\\Sample\\GTA6\\vi-tweaks-build",
  install_vi_tweaks_build: () => ({ cancelled: false, build_id: "sample-a", install_dir: "C:\\Sample\\Builds\\vi-tweaks-build", log_path: null, report }),
  recordings: () => recordings.map(info), recording: (a) => recordings.find((r) => r.id === a.id), delete_recording: (a) => { recordings = recordings.filter((r) => r.id !== a.id); },
  rename_recording: (a) => { recordings = recordings.map((r) => (r.id === a.id ? { ...r, name: a.name } : r)); },
  compare_recordings: (a) => (a.a === 3 || a.b === 3 ? [{ what: "Driver", a: "000.00", b: "999.99" }] : []), record_start: () => { recording = Date.now(); return { needs: null }; }, record_stop: () => { recording = null; return 1; },
  save_look: (a) => (config = a.buildId && a.look ? { ...config, looks: { ...config.looks, [a.buildId]: a.look } } : a.look ? { ...config, default_look: a.look } : config), try_look: () => null,
  choose_game_folder: () => null, add_search_folder: () => null, remove_search_folder: () => config, add_build: () => null, pick_image: () => new ArrayBuffer(0),
};

export async function answer(command: string, args: Record<string, unknown>): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 60));
  if (!(command in answers)) return undefined;
  const result = answers[command](args);
  return result === undefined ? null : structuredClone(result);
}
