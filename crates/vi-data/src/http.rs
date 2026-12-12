use anyhow::{bail, Context, Result};
use std::time::Duration;

/// Hosts VI Tweaks may contact, and why.
const HOSTS: &[&str] = &[
    "portwatch-vi.xyz",               // community data
    "api.github.com",                 // release details
    "github.com",                     // pinned downloads
    "raw.githubusercontent.com",      // redirect target for pinned files
    "objects.githubusercontent.com",  // redirect target for release files
    "release-assets.githubusercontent.com",
    "media.githubusercontent.com",    // redirect target for large files
    "api.nuget.org",                  // Direct3D runtime
];

pub enum Fetched {
    Body { bytes: Vec<u8>, etag: Option<String> },
    NotModified,
}

#[derive(Clone)]
pub struct Client {
    inner: reqwest::Client,
    /// Tests point this at a local server.
    any_host: bool,
}

fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|h| HOSTS.contains(&h))
}

impl Client {
    pub fn new() -> Result<Self> {
        Self::build(false)
    }

    #[doc(hidden)]
    pub fn for_tests() -> Self {
        Self::build(true).expect("client")
    }

    fn build(any_host: bool) -> Result<Self> {
        let policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > 5 {
                attempt.error("too many redirects")
            } else if any_host || allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("redirected to a host VI Tweaks does not use")
            }
        });
        let inner = reqwest::Client::builder()
            .user_agent("VITweaks/1")
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(20))
            .redirect(policy)
            .build()?;
        Ok(Self { inner, any_host })
    }

    /// Downloads at most `limit` bytes. `progress` is told how much has arrived and the total, when known.
    pub async fn get(&self, url: &str, etag: Option<&str>, limit: u64, mut progress: impl FnMut(u64, Option<u64>)) -> Result<Fetched> {
        let parsed = reqwest::Url::parse(url).context("bad address")?;
        if !self.any_host && !allowed(&parsed) {
            bail!("VI Tweaks does not contact {}", parsed.host_str().unwrap_or("that address"));
        }
        let mut req = self.inner.get(parsed);
        if let Some(tag) = etag {
            req = req.header("If-None-Match", tag);
        }
        let mut res = req.send().await.map_err(plain)?;
        if res.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(Fetched::NotModified);
        }
        if !res.status().is_success() {
            bail!("the server answered {}", res.status());
        }
        let total = res.content_length();
        if total.is_some_and(|t| t > limit) {
            bail!("the file is larger than expected");
        }
        let etag = res.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string);
        let mut bytes = Vec::with_capacity(total.unwrap_or(0) as usize);
        while let Some(chunk) = res.chunk().await.map_err(plain)? {
            if bytes.len() as u64 + chunk.len() as u64 > limit {
                bail!("the file is larger than expected");
            }
            bytes.extend_from_slice(&chunk);
            progress(bytes.len() as u64, total);
        }
        Ok(Fetched::Body { bytes, etag })
    }

    pub async fn get_bytes(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        match self.get(url, None, limit, |_, _| {}).await? {
            Fetched::Body { bytes, .. } => Ok(bytes),
            Fetched::NotModified => bail!("the server sent nothing"),
        }
    }
}

/// Turns a network error into something a person can act on.
fn plain(e: reqwest::Error) -> anyhow::Error {
    if e.is_timeout() {
        anyhow::anyhow!("the server took too long to answer")
    } else if e.is_connect() {
        anyhow::anyhow!("could not connect; check your internet connection")
    } else {
        anyhow::anyhow!("the download failed ({})", e.without_url())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_hosts_that_are_not_on_the_list() {
        let c = Client::new().unwrap();
        for url in ["https://example.com/a", "http://github.com/a", "file:///c:/x"] {
            assert!(c.get_bytes(url, 10).await.is_err(), "{url}");
        }
    }
}
