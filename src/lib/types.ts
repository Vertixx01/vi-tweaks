/** Mirrors what the Rust side sends. Field names match it exactly. */
export type Origin = "measured" | "local-file" | "community" | "developer" | "derived";
export type Sourced<T> = { state: "known"; value: T; origin: Origin } | { state: "unavailable"; reason: string };

export interface Look {
  enabled: boolean;
  exposure: number;
  contrast: number;
  brightness: number;
  saturation: number;
  vibrance: number;
  gamma: number;
  highlights: number;
  shadows: number;
  temperature: number;
  tint: number;
  sharpening: number;
  hdr_custom: boolean;
  hdr_paper_white: number;
  hdr_peak: number;
  hdr_rolloff: number;
  hdr_black: number;
}
export interface Preset {
  id: string;
  name: string;
  description: string;
  built_in: boolean;
  settings: Look;
}
export interface PerfHudOptions {
  enabled: boolean;
  corner: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  fps: boolean;
  fg_fps: boolean;
  frame_time_ms: boolean;
  frames: boolean;
  low_1: boolean;
  vram: boolean;
  gpu: boolean;
  cpu: boolean;
}
export interface LaunchOptions {
  console: "series-x" | "series-s";
  skip_intro: boolean;
  stream_budget_mb: number | null;
  borderless: boolean;
  screen: { id: string; name: string } | null;
  use_hook: boolean;
  perf_overlay: "off" | "simple" | "full";
  perf_hud?: PerfHudOptions;
}
export interface BuildOverride {
  family: string | null;
  portwatch_id: string | null;
  confirmed: boolean;
}
export interface Config {
  version: number;
  game_dir: string | null;
  active_build_id: string | null;
  search_roots: string[];
  online: boolean;
  appearance: { theme: string; accent: string | null; reduce_motion: boolean; compact_sidebar: boolean };
  presets: Preset[];
  default_look: Look;
  looks: Record<string, Look>;
  launch: Record<string, LaunchOptions>;
  build_overrides: Record<string, BuildOverride>;
  saved_mods: string[];
  back_up_saves: boolean;
}

export interface Evidence { family: string; detail: string; weight: number }
export interface Component { id: string; label: string; path: string; version: string | null }
export type Confidence = "low" | "medium" | "high" | "confirmed";
export interface Build {
  id: string;
  name: string;
  family: string;
  family_name: string;
  launch: string;
  version: string | null;
  build_stamp: string | null;
  exe_path: string;
  root_dir: string;
  bin_dir: string;
  confidence: Confidence;
  evidence: Evidence[];
  alternatives: string[];
  portwatch_id: string | null;
  repo: string | null;
  vendors: string[];
  note: string | null;
  paths: {
    data: string | null;
    cache: string | null;
    logs: string | null;
    settings: string | null;
    options: string | null;
    shader_replace: string | null;
    found_by: string;
  };
  components: Component[];
  variables: string[];
}
export interface Game { game_dir: string; game_exe: string; issues: { severity: "error" | "warning"; path: string; message: string }[] }
export interface Report { games: Game[]; builds: Build[]; scanned_roots: string[]; missing_roots: string[] }

export interface Start {
  version: string;
  config: Config;
  report: Report;
  notices: string[];
  families: { id: string; name: string }[];
  neutral_look: Look;
}

export interface Gpu {
  name: string;
  vendor: string;
  dedicated_vram_mb: number;
  driver_version: string;
  supports_dx12_2: boolean;
  supports_mesh_shaders: boolean;
  supports_dxr_1_1: boolean;
}
export interface Display {
  device_name: string;
  /** Windows' lasting ID and the name on the box. Both can be empty. */
  id: string;
  name: string;
  /** How bright Windows shows ordinary white. Only meaningful with HDR on. */
  sdr_white_nits: number | null;
  width: number;
  height: number;
  refresh_hz: number;
  hdr_active: boolean;
  color_space_label: string;
  min_luminance_nits: number;
  max_luminance_nits: number;
  max_full_frame_nits: number;
  bits_per_color: number;
}
export interface Hardware {
  gpus: Gpu[];
  primary_gpu_index: number;
  displays: Display[];
  system_ram_mb: number;
  logical_cores: number;
  cpu_name: string;
  windows_version: string;
  os_build: string;
}
export interface Sensors {
  cpu_load: Sourced<number>;
  cpu_temp: Sourced<number>;
  ram_used_mb: number;
  ram_total_mb: number;
  gpu_load: Sourced<number>;
  gpu_temp: Sourced<number>;
  gpu_power_w: Sourced<number>;
  gpu_clock_mhz: Sourced<number>;
  gpu_mem_clock_mhz: Sourced<number>;
  gpu_fan: Sourced<number>;
  vram_used_mb: Sourced<number>;
  vram_total_mb: Sourced<number>;
}

export interface LinkStatus {
  producer: "build" | "hook" | "unknown";
  version: string;
  width: number;
  height: number;
  color: "sdr" | "hdr10" | "scrgb" | "unknown";
  grade_active: boolean;
  up_to_date: boolean;
  error: string | null;
  display_peak_nits: number | null;
  vram_used_mb: number | null;
  vram_budget_mb: number | null;
}
export interface RunningBuild {
  pid: number;
  build_id: string;
  build_name: string;
  ours: boolean;
  uptime_s: number;
  linked: boolean;
  status: LinkStatus | null;
  fps: number | null;
  rendered_fps: number | null;
  frame_time_ms?: number | null;
  total_frames?: number | null;
  low_1?: number | null;
  frames: number[];
  window: "borderless" | "bordered" | null;
}
export interface Live {
  running: RunningBuild[];
  recording: { pid: number; build_id: string; seconds: number; frames: number; source: string; fps: number | null } | null;
}

export type Applies = "at-once" | "at-once-with-reload" | "next-start" | "unknown";
export interface Option {
  section: string | null;
  key: string;
  label: string;
  about: string;
  group: string;
  values: string[];
  range: [number, number] | null;
  applies: Applies;
  variable: string | null;
  untested: boolean;
  no_effect: boolean;
  current: string;
}
export interface BuildSettings {
  build_id: string;
  file: string | null;
  file_exists: boolean;
  source: "own-file" | "matched-by-name" | "none";
  options: Option[];
  undocumented: [string | null, string, string][];
  reason: string | null;
}
export interface BuildDetail {
  settings: BuildSettings;
  can: { live_look: "native" | "hook" | null; perf_overlay: boolean; preload: boolean; shader_heap: boolean; custom_shaders: boolean; launch: boolean };
  command: { exe: string; args: string[]; env: Record<string, string>; notes: string[] } | null;
}
export interface HeapView { sizes: number[]; now: { program: string; profile: string | null; mb: number | null }[] | null }
export interface Crash { unix: number | null; title: string; advice: string; line: string; said: string[]; count: number }
export interface ControlAction { id: string; label: string; group: string; about: string; default: string | null; single: boolean; keys: string[] | null }
export interface ControlOption { id: string; label: string; about: string; values: [string, string][]; range: [number, number] | null; default: string | null; value: string | null }
export interface Controls { file: string; exists: boolean; actions: ControlAction[]; options: ControlOption[]; accepted: string[]; has_sets: boolean; blocked: string | null }
export interface Update { build_id: string; project: string; based_on: boolean; tag: string; published_at: string | null; url: string; newer: boolean | null }
export interface Updates { checked_at: number | null; builds: Update[]; problem: string | null }
export interface InstalledMod { file: string; on: boolean; bytes: number; modified: number | null; version: string | null; loaded_by: string | null }
export interface InstalledMods { folder: string; exists: boolean; items: InstalledMod[]; held_back: string | null; shared_with: string[] }
export interface SettingChange { section: string | null; key: string; value: string }

export interface PlanFile {
  path: string;
  action: "create" | "replace" | "delete" | "unchanged";
  size_before: number | null;
  size_after: number | null;
}
export interface Plan { token: string; label: string; files: PlanFile[] }
export interface HistoryEntry {
  id: string;
  label: string;
  scope: string;
  created_at: string;
  state: "applying" | "applied";
  files: { path: string; before_sha256: string | null; after_sha256: string | null }[];
  conflicts: { path: string; reason: string; stops: boolean }[];
}

export interface Recommendation {
  id: string;
  title: string;
  why: string;
  benefit: string;
  downside: string;
  basis: string;
  origin: Origin;
  applies: Applies;
  undo: string;
  unconfirmed: boolean;
  planned: { label: string; from: string; to: string }[];
  action:
    | { kind: "settings"; changes: SettingChange[] }
    | { kind: "launch"; options: LaunchOptions }
    | { kind: "manual"; open: string | null }
    | { kind: "shader-heap" };
}

export interface CommunityBuild {
  id: string;
  name: string;
  repo: string | null;
  status: string;
  score: number | null;
  reached: string | null;
  playable: boolean | null;
  reports: number;
  testers: number;
  with_evidence: number;
  fps: number | null;
  fps_range: [number, number] | null;
  vram_gb: number | null;
  vram_is_minimum: boolean;
  ram_gb: number | null;
  ram_is_minimum: boolean;
  render: number | null;
  works_share: number | null;
  crashes_per_hour: number | null;
  features: Record<string, number>;
  by_vendor: Record<string, { reports: number; fps: number | null }>;
  by_os: Record<string, { reports: number; fps: number | null }>;
  rt: string | null;
  modes: Record<string, { score: number | null; fps: number | null; render: number | null }>;
  burst: boolean;
}
export interface Mod {
  id: string;
  name: string;
  category: string;
  description: string | null;
  author: string | null;
  url: string | null;
  licence: string | null;
  language: string | null;
  topics: string[];
  stars: number | null;
  likes: number;
  trending: number;
  pushed_at: string | null;
  listed_at: string | null;
  release: string | null;
  release_at: string | null;
  archived: boolean;
  stale: boolean;
  gone: boolean;
  works_with: { build: string; name: string; yes: number; total: number; said_by_developer: boolean }[];
}
export interface Snapshot<T> { data: T[]; updated_at: string | null; fetched_at: string; checked_at: string; skipped: number }
export interface Community {
  builds: Snapshot<CommunityBuild> | null;
  mods: Snapshot<Mod> | null;
  reference: string | null;
  testers: number;
  reports: number;
  pick: string | null;
  problems: string[];
}

export interface Library {
  id: string;
  label: string;
  version: string;
  publisher: string;
  signer: string | null;
  about: string;
  caution: string | null;
  vendors: string[];
  files: { name: string }[];
  downloaded: boolean;
  bytes: number;
  target: { installed: string | null; up_to_date: boolean; blocked: string | null } | null;
}
export interface OwnLibrary {
  file: { name: string; version: string | null; signature: { valid: boolean; signer: string | null }; sha256: string; destination: string };
  plan: Plan;
}

export interface SaveSet {
  slots: { id: string; name: string | null; autosave: boolean; saved_unix: number | null; bytes: number }[];
  bytes: number;
  newest_unix: number | null;
  players: string[];
  damaged: string[];
  digest: string;
}
export interface BuildSaves {
  build_id: string;
  set: SaveSet | null;
  problem: string | null;
  shared_with: string[];
  aside: SaveSet | null;
  backups: { id: string; build_name: string; created_at: string; reason: "asked" | "before-replace" | "before-start"; set: SaveSet }[];
}

export interface CacheView {
  info: {
    dir: string;
    exists: boolean;
    parts: { id: string; name: string; if_cleared: string; clearable: boolean; bytes: number; files: number }[];
    total_bytes: number;
    newest_unix: number | null;
  };
  backups: { id: string; created_at: string; parts: string[]; bytes: number }[];
  shared_with: string[];
}
export interface LogReport {
  file: string | null;
  replaced: number;
  refused: string[];
  problems: { title: string; advice: string; line: string; count: number }[];
  partial: boolean;
}
export interface CompileReport { compiler: string | null; compiled: { name: string; bytes: number }[]; errors: string[] }
export interface ShaderPackEntry {
  name: string;
  stage: string;
  source_bytes: number;
  compiled_bytes: number | null;
  has_views: boolean;
  has_interface: boolean;
}
export interface ShaderPackInfo {
  available: boolean;
  compiler: string | null;
  hlsl_count: number;
  views_count: number;
  interface_count: number;
  include_count: number;
  compiled_count: number;
  source_bytes: number;
  retired_excluded: number;
  entries: ShaderPackEntry[];
}

export interface ToolCheck { id: string; label: string; available: boolean; detail: string }
export interface ReleaseOffer { tag: string; asset_name: string; url: string; size: number; sha256: string | null; page_url: string }
export interface HeadOffer { short_sha: string; committed_at: string | null; url: string }
export interface ViTweaksBuildStatus {
  repo: string;
  online: boolean;
  mode: "release" | "source";
  release: ReleaseOffer | null;
  head: HeadOffer | null;
  lookup_error: string | null;
  install_dir: string;
  already_installed: boolean;
  has_agility: boolean;
  can_build_from_source: boolean;
  tools: ToolCheck[];
}
export interface InstallOutcome {
  cancelled: boolean;
  build_id: string | null;
  install_dir: string;
  log_path: string | null;
  report: Report;
}

export interface Summary {
  frames: number;
  seconds: number;
  fps: number;
  rendered_fps: number | null;
  median_ms: number;
  p95_ms: number;
  p99_ms: number;
  low_1: number | null;
  low_01: number | null;
  hitches: number;
  worst_ms: number;
}
export interface RecordingInfo {
  id: number;
  name: string;
  build_id: string;
  build_name: string;
  started_at: string;
  source: "build" | "hook" | "presentmon";
  conditions: {
    gpu: string;
    driver: string;
    cpu: string;
    ram_mb: number;
    build: string;
    build_version: string | null;
    console: string | null;
    output_size: string | null;
    hdr: boolean | null;
    options: Record<string, string>;
  };
  summary: Summary;
  missed: number;
}
export interface SensorSample {
  t: number;
  gpu_load: number | null;
  gpu_temp: number | null;
  gpu_power: number | null;
  vram_mb: number | null;
  cpu_load: number | null;
  ram_mb: number | null;
}
export interface Recording extends RecordingInfo { frames_ms: number[]; sensors: SensorSample[] }
export interface Check { name: string; state: "ok" | "attention" | "problem" | "info"; detail: string }
export interface JobEvent { job: string; done: number; total: number | null; detail: string | null }
