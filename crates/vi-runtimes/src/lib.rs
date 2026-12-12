pub mod catalog;
pub mod vault;

pub use catalog::{RuntimeComponentId, RuntimeFileSpec, RuntimeSpec, runtime_catalog};
pub use vault::{
    DeploymentManifest, RuntimeComponentStatus, deploy_component_to_build,
    import_custom_runtime_files, install_runtime_component, inspect_vault_status,
    restore_build_backups, run_elevated_defender_exclusion, run_elevated_nv_profile,
    vault_dir_for, vault_root, write_optiscaler_ini, write_reshade_ini,
};
