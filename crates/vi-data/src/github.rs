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
