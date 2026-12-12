//! The only part of VI Tweaks that talks to the internet. Everything it fetches is untrusted: it is size-limited,
//! checked, and only then allowed to replace the last good copy.
pub mod github;
pub mod github_setup;
pub mod http;
pub mod portwatch;
pub mod store;

pub use http::Client;
pub use portwatch::{Community, CommunityBuild, CommunityMod, Snapshot};
