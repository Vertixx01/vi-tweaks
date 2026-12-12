export type GpuVendor = "Nvidia" | "Amd" | "Intel" | "Other";
export type VramTier = "Tier8Gb" | "Tier10Gb" | "Tier12Gb" | "Tier16GbPlus";

export type NavPage =
  | "play"
  | "builds"
  | "community"
  | "mods"
  | "visuals"
  | "hdr"
  | "optimize"
  | "upscaling"
  | "shaders"
  | "performance"
  | "settings";

export interface GpuInfo {
  index: number;
  name: string;
  vendor: GpuVendor;
  vendor_id: number;
  device_id: number;
  dedicated_vram_mb: number;
  shared_system_mb: number;
  vram_tier: VramTier;
  supports_dx12_2: boolean;
  supports_mesh_shaders: boolean;
  supports_dxr_1_1: boolean;
  recommended_adapter: boolean;
  driver_version: string;
  architecture_hint: string;
}

export interface DisplayInfo {
  index: number;
  device_name: string;
  left: number;
  top: number;
  width: number;
  height: number;
  refresh_hz: number;
  hdr_active: boolean;
  scrgb_active: boolean;
  color_space_label: string;
  min_luminance_nits: number;
  max_luminance_nits: number;
  max_full_frame_nits: number;
  bits_per_color: number;
  red_primary: [number, number];
  green_primary: [number, number];
  blue_primary: [number, number];
  white_point: [number, number];
}

export interface HardwareReport {
  gpus: GpuInfo[];
  primary_gpu_index: number;
  displays: DisplayInfo[];
  system_ram_mb: number;
  available_ram_mb: number;
  commit_limit_mb: number;
  logical_cores: number;
  cpu_name: string;
  windows_version: string;
  os_build: string;
}

export type BuildFamily =
  | "Vodka"
  | "LarpCity"
  | "LarpAmd"
  | "LarpCnf"
  | "MiniXs"
  | "Darner"
  | "Sixmoon"
  | "ScarlettPort"
  | "Whiplash"
  | "Mandy"
  | "ReVictory"
  | "Victory"
  | "FoxHound"
  | "Custom";

export interface GameIntegrityIssue {
  severity: string;
  path: string;
  message: string;
}

export interface GameInstallation {
  game_dir: string;
  game_exe: string;
  exe_size_bytes: number;
  has_microsoft_config: boolean;
  has_pack_dir: boolean;
  has_ttdb_graphics: boolean;
  rpf_count: number;
  issues: GameIntegrityIssue[];
}

export interface DetectedBuild {
  id: string;
  name: string;
  family: BuildFamily;
  exe_path: string;
  root_dir: string;
  bin_dir: string;
  version_tag: string | null;
  settings_ini_path: string | null;
  options_ini_path: string | null;
  darner_settings_path: string | null;
  shader_replace_dir: string | null;
  cache_dir: string | null;
  data_dir: string | null;
  logs_dir: string | null;
  mods_dir: string | null;
  has_agility_sdk: boolean;
  has_dlss: boolean;
  has_fsr: boolean;
  has_xess: boolean;
  has_streamline: boolean;
  has_optiscaler: boolean;
  has_mfg_unlocker: boolean;
  supports_shader_replace: boolean;
  supports_native_preload: boolean;
  confidence: string;
  detection_signals: string[];
  portwatch_id: string | null;
  manual: boolean;
  pe_product_name: string | null;
  pe_file_version: string | null;
}

export interface DiscoveryReport {
  games: GameInstallation[];
  builds: DetectedBuild[];
  scanned_roots: string[];
}

export interface LiveVisualConfig {
  magic: number;
  version: number;
  seq: number;
  postfx_enabled: number;
  borderless_requested: number;
  pre_ui_hook_enabled: number;
  runtime_shader_swap_enabled: number;
  vibrancy: number;
  contrast: number;
  brightness: number;
  exposure_ev: number;
  saturation: number;
  gamma: number;
  highlights: number;
  shadows: number;
  temperature: number;
  tint: number;
  sharpening: number;
  hdr_enabled: number;
  hdr_tonemap_type: number;
  hdr_peak_nits: number;
  hdr_paper_white_nits: number;
  hdr_ui_nits: number;
  hdr_shoulder_start: number;
  hdr_white_clip: number;
  hdr_black_floor_fix: number;
  hdr_vignette_strength: number;
  hdr_color_grade_strength: number;
  overlay_visible: number;
  overlay_hotkey_vk: number;
  perf_hud_mode: number;
  perf_hud_corner: number;
  target_monitor_index: number;
}

export interface VisualPreset {
  id: string;
  name: string;
  description: string;
  config: LiveVisualConfig;
}

export interface BuildOverride {
  family: BuildFamily | null;
  portwatch_id: string | null;
  confirmed: boolean;
}

export interface AppConfig {
  game_dir: string | null;
  game_exe: string | null;
  active_build_id: string | null;
  custom_search_roots: string[];
  auto_borderless_watch: boolean;
  portwatch_sync_enabled: boolean;
  active_preset_id: string;
  presets: VisualPreset[];
  live_visual: LiveVisualConfig;
  theme: string;
  build_profiles: Record<string, BuildTweaksProfile>;
  preset_by_build: Record<string, string>;
  build_overrides: Record<string, BuildOverride>;
}

export type OptimizationGoal =
  | "Performance"
  | "Balanced"
  | "Quality"
  | "UltraQuality"
  | "Custom";

export interface ProfileRecommendation {
  setting_key: string;
  label: string;
  what_changes: string;
  why_changes: string;
  expected_benefit: string;
  potential_downside: string;
  reversible: boolean;
  supported_builds: string;
}

export interface BuildTweaksProfile {
  tier: string;
  goal?: OptimizationGoal;
  console_mode: string;
  resolution: string;
  frame_rate: number;
  borderless: boolean;
  hdr_enabled: boolean;
  hdr_max_nits: number | null;
  hdr_paper_white: number;
  upscaler: string;
  upscaler_mode: string;
  dlss_preset: string;
  frame_generator: string;
  fg_multiplier: number;
  fg_backend: string;
  mfg_unlocker: boolean;
  reflex: string;
  stream_budget_mb: number | null;
  kept_mips_mb: number | null;
  texture_detail: string;
  small_card_policy: boolean;
  segment_tight_pct: number | null;
  ray_tracing: string;
  strip_motion_blur: boolean;
  strip_depth_of_field: boolean;
  strip_vignette: boolean;
  strip_aim_vignette: boolean;
  strip_dark_edges: boolean;
  strip_heat_haze: boolean;
  amd_no_live_quads: boolean;
  amd_heap_first_lane: boolean;
  amd_compiler_guard: boolean;
  preload_threads: string;
  pipeline_wait_ms: number;
  skip_intro: boolean;
  inject_vi_tweaks_hook: boolean;
  active_shader_packs: string[];
  extra_env: [string, string][];
}

export interface GameWindowInfo {
  hwnd: number;
  pid: number;
  title: string;
  mode: "Bordered" | "Borderless";
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface LiveTelemetrySnapshot {
  pid: number;
  swapchain_width: number;
  swapchain_height: number;
  is_hdr10: number;
  is_scrgb: number;
  fps_instant: number;
  fps_avg: number;
  fps_1_low: number;
  fps_0_1_low: number;
  frametime_ms: number;
  frametime_p95_ms: number;
  frametime_p99_ms: number;
  hitch_count: number;
  total_frames: number;
  vram_used_mb: number;
  vram_budget_mb: number;
  shared_vram_mb: number;
  ram_working_set_mb: number;
  pso_compiled_count: number;
  pso_swapped_count: number;
  pre_ui_composite_active: number;
  pq_hook_active: number;
  ui_hook_active: number;
  borderless_active: number;
}

export interface TelemetryEventPayload {
  active_pids: number[];
  snapshots: LiveTelemetrySnapshot[];
  windows: GameWindowInfo[];
}

export type RuntimeComponentId =
  | "D3d12Agility"
  | "Dlss"
  | "DlssRr"
  | "Streamline"
  | "MfgUnlocker"
  | "Fsr"
  | "XeSs"
  | "OptiScaler";

export interface RuntimeComponentStatus {
  id: RuntimeComponentId;
  label: string;
  vault_dir: string;
  installed_in_vault: boolean;
  files_present: string[];
  missing_files: string[];
}

export interface ShaderPackInfo {
  id: string;
  name: string;
  category: string;
  target_vram: string;
  description: string;
  mechanisms: string[];
}

export interface ShaderCompileResult {
  dxc_path: string;
  compiled: {
    file_name: string;
    hash_hex: string;
    stage: string;
    size_bytes: number;
    blake3_hex: string;
    fnv1a64_hex: string;
  }[];
  errors: string[];
  overlay_dir: string;
}

export interface CacheStats {
  cache_dir: string;
  exists: boolean;
  total_bytes: number;
  shaders_bytes: number;
  pipelines_bytes: number;
  dstorage_bytes: number;
  pipeline_blob_files: number;
  translated_shader_files: number;
}

export interface ShaderLogReport {
  log_file: string | null;
  shaders_replaced: number;
  shaders_refused: string[];
  compiler_crashes: string[];
  known_diagnostics: string[];
}

export interface PreloadProgress {
  completed: number;
  total: number;
  percent: number;
  phase: string;
  last_line: string;
}

export interface PerfSessionRecord {
  id: number;
  build_id: string;
  build_name: string;
  build_family: string;
  build_version: string;
  gpu_name: string;
  console_mode: string;
  resolution: string;
  upscaler: string;
  frame_gen: string;
  preset_name: string;
  started_at: string;
  duration_s: number;
  avg_fps: number;
  median_fps: number;
  fps_1_low: number;
  fps_0_1_low: number;
  avg_frametime_ms: number;
  hitch_count: number;
  peak_vram_mb: number;
  shared_spill_mb: number;
}

export interface BuildSummaryRow {
  build_id: string;
  build_name: string;
  build_family: string;
  run_count: number;
  best_avg_fps: number;
  avg_1_low_fps: number;
  avg_peak_vram_mb: number;
  last_run_at: string;
}

export interface VendorOsStat {
  reports: number;
  fps: number | null;
}

export interface ModeSummary {
  score: number | null;
  fps: number | null;
  render: number | null;
}

export interface PortWatchBuildBaseline {
  id: string;
  name: string;
  repo: string | null;
  effort_id: string | null;
  status: string;
  site_score: number | null;
  reports: number;
  testers: number;
  with_evidence: number;
  avg_fps: number | null;
  fps_range: [number, number] | null;
  vram_gb: number | null;
  ram_gb: number | null;
  render_score: number | null;
  lighting_score: number | null;
  lab_score: number | null;
  lab_reached: string | null;
  lab_playable: boolean | null;
  works_share: number | null;
  crashes_per_hour: number | null;
  memory_at_least_vram: boolean | null;
  memory_at_least_ram: boolean | null;
  features: Record<string, number>;
  by_vendor: Record<string, VendorOsStat>;
  by_os: Record<string, VendorOsStat>;
  burst: boolean;
  rt: string | null;
  modes: Record<string, ModeSummary>;
}

export interface ModWorks {
  build: string;
  name: string;
  yes: number;
  n: number;
  dev: boolean;
}

export interface ModRelease {
  tag: string | null;
  at: string | null;
}

export interface ModGh {
  full_name: string | null;
  description: string | null;
  lead: string | null;
  image: string | null;
  avatar: string | null;
  stars: number;
  forks: number;
  pushed_at: string | null;
  created_at: string | null;
  licence: string | null;
  language: string | null;
  topics: string[];
  homepage: string | null;
  archived: boolean;
  release: ModRelease | null;
}

export interface PortWatchModItem {
  id: string;
  name: string;
  category: string;
  repo: string | null;
  also: string[];
  listed_at: string | null;
  created_at: string | null;
  likes: number;
  endorse_points: number;
  trending: number;
  today: number;
  stale: boolean;
  works: ModWorks[];
  description: string | null;
  gh: ModGh | null;
}

export interface PortWatchSnapshot {
  updated: string | null;
  fetched_at: string | null;
  from_cache: boolean;
  note: string | null;
  reference: string | null;
  totals_testers: number;
  totals_reports: number;
  pick_id: string | null;
  builds: PortWatchBuildBaseline[];
  mods: PortWatchModItem[];
}

export interface DiagnosticCheck {
  label: string;
  status: string;
  detail: string;
}

export interface DiagnosticsReport {
  generated_at: string;
  checks: DiagnosticCheck[];
}

export interface HardwareSensorSnapshot {
  cpu_usage_pct: number | null;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_used_pct: number;
  gpu_provider: string | null;
  gpu_util_pct: number | null;
  gpu_temp_c: number | null;
  gpu_power_w: number | null;
  gpu_clock_mhz: number | null;
  gpu_mem_clock_mhz: number | null;
  gpu_fan_pct: number | null;
  gpu_vram_used_mb: number | null;
  gpu_vram_total_mb: number | null;
}

export interface DriverCacheEntry {
  id: string;
  label: string;
  path: string;
  exists: boolean;
  total_bytes: number;
  file_count: number;
}
