pub mod config;
pub mod discovery;
pub mod grade;
pub mod hardware;
pub mod paths;
mod pdh;
pub mod pe;
pub mod probe;
pub mod process;
pub mod registry;
pub mod saves;
pub mod sensors;
pub mod sourced;
pub mod transaction;
pub mod visual;
pub mod window_manager;

pub use config::{
    app_data_root, config_path, load_config, save_config, AppConfig, Appearance, BuildOverride, LaunchOptions,
};
pub use discovery::{
    discover_in_roots, discover_workspace, inspect_game_dir, Component, Confidence, DetectedBuild, DiscoveryReport,
    GameInstallation,
};
pub use hardware::{probe_hardware, DisplayInfo, GpuInfo, GpuVendor, HardwareReport};
pub use registry::{registry, Family, LaunchStyle};
pub use sensors::{SensorSnapshot, SystemSensorSampler};
pub use sourced::{Origin, Sourced};
pub use visual::{VisualPreset, VisualSettings};
pub use window_manager::{apply_borderless, find_game_windows, request_close, restore_bordered, GameWindowInfo, WindowMode};
