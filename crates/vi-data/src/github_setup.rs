//! Optional GitHub release asset inspection and commit HEAD lookup for automated build setup.
use crate::github::Release;
use crate::http::{Client, Fetched};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseDetails {
    pub release: Release,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoHead {
    pub sha: String,
    pub short_sha: String,
    pub committed_at: Option<String>,
    pub url: String,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: Option<String>,
    browser_download_url: Option<String>,
    size: Option<u64>,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: Option<String>,
    html_url: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiCommit {
    sha: Option<String>,
    html_url: Option<String>,
    commit: Option<ApiCommitInner>,
}

#[derive(Deserialize)]
struct ApiCommitInner {
    committer: Option<ApiActor>,
    author: Option<ApiActor>,
}

#[derive(Deserialize)]
struct ApiActor {
    date: Option<String>,
}

/// Checks `/releases/latest` for `repo`. Returns `Ok(None)` when no release has been published yet (HTTP 404).
pub async fn latest_release_optional(client: &Client, repo: &str) -> Result<Option<ReleaseDetails>> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let fetched = match client.get(&url, None, 256 * 1024, |_, _| {}).await {
        Ok(f) => f,
        Err(e) => {
            let msg = format!("{e:#}");
            if msg.contains("404") {
                return Ok(None);
            }
            return Err(e);
        }
    };
    let Fetched::Body { bytes, .. } = fetched else {
        return Ok(None);
    };
    let parsed: ApiRelease = serde_json::from_slice(&bytes).context("unusable GitHub release response")?;
    let Some(tag) = parsed.tag_name.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let release = Release {
        tag,
        published_at: parsed.published_at,
        url: parsed.html_url.unwrap_or_else(|| format!("https://github.com/{repo}/releases")),
    };
    let assets = parsed
        .assets
        .into_iter()
        .filter_map(|a| {
            let name = a.name?;
            let url = a.browser_download_url?;
            let sha256 = a
                .digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:").or(Some(d)))
                .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
                .map(|s| s.to_ascii_lowercase());
            Some(ReleaseAsset { name, url, size: a.size.unwrap_or(0), sha256 })
        })
        .collect();
    Ok(Some(ReleaseDetails { release, assets }))
}

/// Fetches the latest commit metadata for `repo`'s default branch (`main`).
pub async fn repo_head(client: &Client, repo: &str) -> Result<RepoHead> {
    let url = format!("https://api.github.com/repos/{repo}/commits/main");
    let bytes = client.get_bytes(&url, 256 * 1024).await?;
    let parsed: ApiCommit = serde_json::from_slice(&bytes).context("unusable GitHub commit response")?;
    let sha = parsed.sha.filter(|s| !s.is_empty()).context("missing commit sha")?;
    if !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("unexpected commit hash from GitHub");
    }
    let short_sha: String = sha.chars().take(12).collect();
    let committed_at = parsed
        .commit
        .as_ref()
        .and_then(|c| c.committer.as_ref().or(c.author.as_ref()))
        .and_then(|a| a.date.clone());
    Ok(RepoHead {
        url: parsed.html_url.unwrap_or_else(|| format!("https://github.com/{repo}")),
        short_sha,
        sha,
        committed_at,
    })
}
