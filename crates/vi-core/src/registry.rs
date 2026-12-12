//! What VI Tweaks knows about each build family, from `assets/registry/builds.json`.
//! Adding a family means adding an entry there; nothing here is specific to one build.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaunchStyle {
    /// `run <game> --execute`, documented `settings.ini`, `LARP_*` variables.
    Larp,
    /// `play <game>` with MiniXS flags.
    Minixs,
    /// `play <game>`, options in `darner-settings.txt`.
    Darner,
    /// `run <game> --execute`, no tuning.
    GenericRun,
    /// `play <game>`, no tuning.
    GenericPlay,
    /// Cannot be started from VI Tweaks.
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub name: String,
    /// PortWatch entry this family is reported under, when there is one.
    pub portwatch: Option<String>,
    pub repo: Option<String>,
    /// The family this one was forked from, when newer releases are to be looked for there.
    #[serde(default)]
    pub based_on: Option<String>,
    pub exes: Vec<String>,
    /// Text found only inside this family's executable.
    pub markers: Vec<String>,
    /// Text found in its `BUILD.txt`, in lower case.
    pub build_txt: Vec<String>,
    pub launch: LaunchStyle,
    /// Documented settings files shipped with VI Tweaks, used when a build's own file has no documentation.
    pub schemas: Vec<String>,
    pub home: Vec<String>,
    pub launcher_config: Option<String>,
    /// GPU makers the project says it supports. Empty when unknown.
    pub vendors: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Registry {
    pub families: Vec<Family>,
    /// Environment variables worth looking for in an executable.
    pub probe_variables: Vec<String>,
}

pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/registry/builds.json")).expect("bundled build registry is valid")
    })
}

impl Registry {
    pub fn family(&self, id: &str) -> Option<&Family> {
        self.families.iter().find(|f| f.id == id)
    }
    pub fn unknown(&self) -> &Family {
        self.family("unknown").expect("registry has an 'unknown' family")
    }
    pub fn knows_exe(&self, file_name: &str) -> bool {
        self.families.iter().any(|f| f.exes.iter().any(|e| e.eq_ignore_ascii_case(file_name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_registry_is_consistent() {
        let r = registry();
        let mut ids: Vec<_> = r.families.iter().map(|f| &f.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), r.families.len());
        assert_eq!(r.unknown().launch, LaunchStyle::None);
        assert!(r.knows_exe("VODKA.EXE") && !r.knows_exe("notepad.exe"));
        assert!(r.families.iter().flat_map(|f| &f.build_txt).all(|t| *t == t.to_lowercase()));
    }
}
