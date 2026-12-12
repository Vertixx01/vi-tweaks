pub mod config;
pub mod discovery;
pub mod hardware;
pub mod ipc;
pub mod sensors;
pub mod window_manager;

pub use config::{
    AppConfig, BuildOverride, VisualPreset, app_data_root, config_path, load_config_from,
    save_config_to,
};
pub use discovery::{
    BuildFamily, DetectedBuild, DiscoveryReport, GameInstallation, GameIntegrityIssue,
    discover_workspace, inspect_game_dir,
};
pub use hardware::{
    DisplayInfo, GpuInfo, GpuVendor, HardwareReport, VramTier, probe_hardware,
};
pub use ipc::{
    IpcController, LiveTelemetrySnapshot, LiveVisualConfig, VISUAL_CONFIG_MAGIC,
    TELEMETRY_MAGIC,
};
pub use sensors::{HardwareSensorSnapshot, SystemSensorSampler};
pub use window_manager::{
    GameWindowInfo, WindowMode, apply_borderless, find_game_windows, restore_bordered,
};
