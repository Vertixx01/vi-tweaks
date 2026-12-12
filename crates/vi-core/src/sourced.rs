//! A value that always knows where it came from. Missing data carries a reason instead of turning into zero.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Read or measured on this PC.
    Measured,
    /// Read from a file on this PC.
    LocalFile,
    /// Reported by PortWatch users.
    Community,
    /// Stated by the project's own files or documentation.
    Developer,
    /// Worked out by VI Tweaks from other values.
    Derived,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Sourced<T> {
    Known { value: T, origin: Origin },
    Unavailable { reason: String },
}

impl<T> Sourced<T> {
    pub fn known(value: T, origin: Origin) -> Self {
        Self::Known { value, origin }
    }
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable { reason: reason.into() }
    }
    pub fn from_option(value: Option<T>, origin: Origin, reason: &str) -> Self {
        match value {
            Some(value) => Self::Known { value, origin },
            None => Self::unavailable(reason),
        }
    }
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Known { value, .. } => Some(value),
            Self::Unavailable { .. } => None,
        }
    }
}
