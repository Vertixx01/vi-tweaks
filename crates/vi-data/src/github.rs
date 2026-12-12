//! Release details from GitHub, used to tell the user what is current. Nothing here downloads a release.
use crate::http::Client;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub published_at: Option<String>,
    pub url: String,
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    let start = version.find(|c: char| c.is_ascii_digit())?;
    let end = version[start..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(version.len(), |n| start + n);
    let parts: Vec<u64> = version[start..end].trim_end_matches('.').split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    (parts.len() >= 2).then_some(parts)
}

/// Whether `theirs` is a later version than `mine`. None unless both carry a number such as 1.2.
pub fn newer(theirs: &str, mine: &str) -> Option<bool> {
    let (mut a, mut b) = (numbers(theirs)?, numbers(mine)?);
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    Some(a > b)
}

pub async fn latest_release(client: &Client, repo: &str) -> Result<Release> {
    let ok = repo.split('/').count() == 2 && repo.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.')) && !repo.contains("..");
    anyhow::ensure!(ok, "not a GitHub repository name");
    let bytes = client.get_bytes(&format!("https://api.github.com/repos/{repo}/releases/latest"), 1 << 20).await?;
    let v: Value = serde_json::from_slice(&bytes)?;
    let tag = v.get("tag_name").and_then(Value::as_str).context("no release found")?.to_string();
    Ok(Release {
        url: format!("https://github.com/{repo}/releases/latest"),
        published_at: v.get("published_at").and_then(Value::as_str).map(str::to_string),
        tag,
    })
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(newer("v0.6.1", "0.5.5"), Some(true));
        assert_eq!(newer("v1.10", "1.9.4"), Some(true));
        assert_eq!(newer("v1.3.0", "v1.3"), Some(false));
        assert_eq!(newer("amd-4.6.1", "amd-4.6.2"), Some(false));
        assert_eq!(newer("nightly", "0.5.5"), None);
        assert_eq!(newer("v1.0", "commit 67a25de"), None);
    }
}
