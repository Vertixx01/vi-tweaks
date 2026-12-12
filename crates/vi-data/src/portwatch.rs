//! Community data from PortWatch.
use crate::http::{Client, Fetched};
use crate::store::{Meta, Store};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const BUILDS_URL: &str = "https://portwatch-vi.xyz/data/community.json";
const MODS_URL: &str = "https://portwatch-vi.xyz/data/mods.json";
const LIMIT: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub reports: u64,
    pub fps: Option<f64>,
}

/// Results with ray tracing on or off. They are different workloads, so they are never mixed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RtMode {
    pub score: Option<f64>,
    pub fps: Option<f64>,
    pub render: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunityBuild {
    pub id: String,
    pub name: String,
    pub repo: Option<String>,
    /// testing, retired, held
    pub status: String,
    /// Lab score out of 100: the figure PortWatch ranks by.
    pub score: Option<f64>,
    pub reached: Option<String>,
    pub playable: Option<bool>,
    pub reports: u64,
    pub testers: u64,
    pub with_evidence: u64,
    pub fps: Option<f64>,
    pub fps_range: Option<(f64, f64)>,
    pub vram_gb: Option<f64>,
    /// The figure is a minimum: the tester's card was full.
    pub vram_is_minimum: bool,
    pub ram_gb: Option<f64>,
    pub ram_is_minimum: bool,
    /// Shares from 0 to 1.
    pub render: Option<f64>,
    pub works_share: Option<f64>,
    pub crashes_per_hour: Option<f64>,
    pub features: BTreeMap<String, f64>,
    pub by_vendor: BTreeMap<String, Split>,
    pub by_os: BTreeMap<String, Split>,
    pub rt: Option<String>,
    pub modes: BTreeMap<String, RtMode>,
    /// Many reports arrived at once, so treat the numbers with care.
    pub burst: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorksWith {
    pub build: String,
    pub name: String,
    pub yes: i64,
    pub total: i64,
    pub said_by_developer: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunityMod {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub author: Option<String>,
    /// Only http(s) links survive validation.
    pub url: Option<String>,
    pub licence: Option<String>,
    pub language: Option<String>,
    pub topics: Vec<String>,
    pub stars: Option<i64>,
    pub likes: i64,
    pub trending: i64,
    pub pushed_at: Option<String>,
    pub listed_at: Option<String>,
    pub release: Option<String>,
    pub release_at: Option<String>,
    pub archived: bool,
    pub stale: bool,
    /// The source has been taken down or hidden.
    pub gone: bool,
    pub works_with: Vec<WorksWith>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot<T> {
    pub data: Vec<T>,
    /// When PortWatch last changed the data.
    pub updated_at: Option<String>,
    pub fetched_at: String,
    pub checked_at: String,
    /// Entries that had to be left out because they were malformed.
    pub skipped: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Community {
    pub builds: Option<Snapshot<CommunityBuild>>,
    pub mods: Option<Snapshot<CommunityMod>>,
    /// PortWatch's own description of its test PC.
    pub reference: Option<String>,
    pub testers: u64,
    pub reports: u64,
    pub pick: Option<String>,
    /// What went wrong on the last refresh. Data from before is still shown.
    pub problems: Vec<String>,
}

fn num(v: Option<&Value>) -> Option<f64> {
    v?.as_f64().filter(|n| n.is_finite())
}
fn positive(v: Option<&Value>) -> Option<f64> {
    num(v).filter(|n| *n > 0.0)
}
fn share(v: Option<&Value>) -> Option<f64> {
    num(v).filter(|n| (0.0..=1.0).contains(n))
}
fn count(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}
/// Text meant for display: control characters and direction overrides removed, length limited.
fn text(v: Option<&Value>) -> Option<String> {
    let clean: String = v?
        .as_str()?
        .chars()
        .filter(|c| !c.is_control() && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c))
        .take(600)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_string())
}
fn repo_name(v: Option<&Value>) -> Option<String> {
    let s = text(v)?;
    let ok = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    let (owner, name) = s.split_once('/')?;
    (ok(owner) && ok(name)).then(|| s.clone())
}

fn splits(v: Option<&Value>) -> BTreeMap<String, Split> {
    let map = v.and_then(Value::as_object);
    map.into_iter().flatten().map(|(k, v)| (k.clone(), Split { reports: count(v, "reports"), fps: positive(v.get("fps")) })).collect()
}

fn parse_build(id: &str, v: &Value) -> Option<CommunityBuild> {
    let v = v.as_object().map(|_| v)?;
    let gta = v.get("gta");
    let lab = v.get("lab");
    let inside = |o: Option<&Value>, k: &str| o.and_then(|x| x.get(k)).cloned();
    let at_least = |k: &str| v.get("memoryAtLeast").and_then(|m| m.get(k)).and_then(Value::as_bool).unwrap_or(false);
    let range = v.get("fpsRange").and_then(|r| Some((r.get(0)?.as_f64()?, r.get(1)?.as_f64()?)));
    Some(CommunityBuild {
        id: id.to_string(),
        name: text(v.get("name")).unwrap_or_else(|| id.to_string()),
        repo: repo_name(v.get("repo")),
        status: text(v.get("status")).unwrap_or_else(|| "unknown".into()),
        score: num(inside(lab, "score").as_ref()).filter(|s| (0.0..=100.0).contains(s)),
        reached: text(inside(lab, "reached").as_ref()),
        playable: inside(lab, "playable").and_then(|p| p.as_bool()),
        reports: count(v, "reports"),
        testers: count(v, "testers"),
        with_evidence: count(v, "withEvidence"),
        fps: positive(inside(gta, "fps").as_ref()),
        fps_range: range.filter(|(a, b)| *a > 0.0 && b >= a),
        vram_gb: positive(inside(gta, "vramGb").as_ref()),
        vram_is_minimum: at_least("vram"),
        ram_gb: positive(inside(gta, "ramGb").as_ref()),
        ram_is_minimum: at_least("ram"),
        render: share(inside(gta, "render").as_ref()),
        works_share: share(v.get("worksShare")),
        crashes_per_hour: num(v.get("crashesPerHour")).filter(|n| *n >= 0.0),
        features: v
            .get("features")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(k, x)| Some((k.clone(), share(Some(x))?)))
            .collect(),
        by_vendor: splits(v.get("byVendor")),
        by_os: splits(v.get("byOs")),
        rt: text(v.get("rt")),
        modes: v
            .get("modes")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(k, m)| (k.clone(), RtMode { score: num(m.get("score")), fps: positive(m.get("fps")), render: share(m.get("render")) }))
            .collect(),
        burst: v.get("burst").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn parse_mod(v: &Value) -> Option<CommunityMod> {
    let id = text(v.get("id"))?;
    let gh = v.get("gh").filter(|g| g.is_object());
    let g = |k: &str| gh.and_then(|x| x.get(k));
    let repo = text(v.get("repo"));
    let url = repo.as_deref().and_then(|r| {
        if r.starts_with("https://") || r.starts_with("http://") {
            Some(r.to_string())
        } else {
            repo_name(v.get("repo")).map(|r| format!("https://github.com/{r}"))
        }
    });
    let works = v.get("works").and_then(Value::as_array);
    Some(CommunityMod {
        name: text(v.get("name")).unwrap_or_else(|| id.clone()),
        category: text(v.get("category")).unwrap_or_else(|| "other".into()),
        description: text(g("description")).or_else(|| text(g("lead"))).or_else(|| text(v.get("description"))),
        author: url.as_deref().and_then(|u| u.split("://").nth(1)?.split('/').nth(1).map(str::to_string)),
        url,
        licence: text(g("licence")).filter(|l| l != "NOASSERTION"),
        language: text(g("language")),
        topics: g("topics").and_then(Value::as_array).into_iter().flatten().filter_map(|t| text(Some(t))).take(12).collect(),
        stars: g("stars").and_then(Value::as_i64),
        likes: v.get("likes").and_then(Value::as_i64).unwrap_or(0),
        trending: v.get("trending").and_then(Value::as_i64).unwrap_or(0),
        pushed_at: text(g("pushedAt")),
        listed_at: text(v.get("listedAt")),
        release: g("release").and_then(|r| text(r.get("tag"))),
        release_at: g("release").and_then(|r| text(r.get("at"))),
        archived: g("archived").and_then(Value::as_bool).unwrap_or(false),
        stale: v.get("stale").and_then(Value::as_bool).unwrap_or(false),
        gone: v.get("hidden").and_then(Value::as_str) == Some("gone"),
        works_with: works
            .into_iter()
            .flatten()
            .filter_map(|w| {
                Some(WorksWith {
                    build: text(w.get("build"))?,
                    name: text(w.get("name")).unwrap_or_default(),
                    yes: w.get("yes").and_then(Value::as_i64).unwrap_or(0),
                    total: w.get("n").and_then(Value::as_i64).unwrap_or(0),
                    said_by_developer: w.get("dev").and_then(Value::as_bool).unwrap_or(false),
                })
            })
            .collect(),
        id,
    })
}

fn json(bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).context("the data is not valid JSON")
}

struct Builds {
    list: Vec<CommunityBuild>,
    skipped: usize,
    root: Value,
}

fn parse_builds(bytes: &[u8]) -> Result<Builds> {
    let root = json(bytes)?;
    let map = root.get("builds").and_then(Value::as_object).context("the build list is missing")?;
    let mut list: Vec<_> = map.iter().filter_map(|(id, v)| parse_build(id, v)).collect();
    if list.is_empty() {
        bail!("the build list is empty");
    }
    let skipped = map.len() - list.len();
    // Highest score first; builds without one go last rather than counting as zero.
    list.sort_by(|a, b| {
        b.score.unwrap_or(-1.0).total_cmp(&a.score.unwrap_or(-1.0)).then(b.reports.cmp(&a.reports)).then(a.id.cmp(&b.id))
    });
    Ok(Builds { list, skipped, root })
}

fn parse_mods(bytes: &[u8]) -> Result<(Vec<CommunityMod>, usize, Value)> {
    let root = json(bytes)?;
    let all = root.get("mods").and_then(Value::as_array).context("the mod list is missing")?;
    let list: Vec<_> = all.iter().filter_map(parse_mod).collect();
    if list.is_empty() {
        bail!("the mod list is empty");
    }
    Ok((list.clone(), all.len() - list.len(), root))
}

pub struct PortWatch {
    client: Client,
    store: Store,
    builds_url: String,
    mods_url: String,
}

impl PortWatch {
    pub fn new(client: Client, store: Store) -> Self {
        Self { client, store, builds_url: BUILDS_URL.into(), mods_url: MODS_URL.into() }
    }

    #[doc(hidden)]
    pub fn at(client: Client, store: Store, base: &str) -> Self {
        Self { client, store, builds_url: format!("{base}/community.json"), mods_url: format!("{base}/mods.json") }
    }

    /// The last good copy, without touching the network.
    pub fn cached(&self) -> Community {
        let mut out = Community::default();
        if let Some((bytes, meta)) = self.store.load("community") {
            match parse_builds(&bytes) {
                Ok(b) => fill_builds(&mut out, b, &meta),
                Err(e) => out.problems.push(format!("Saved build data could not be read: {e:#}")),
            }
        }
        if let Some((bytes, meta)) = self.store.load("mods") {
            match parse_mods(&bytes) {
                Ok(m) => fill_mods(&mut out, m, &meta),
                Err(e) => out.problems.push(format!("Saved mod data could not be read: {e:#}")),
            }
        }
        out
    }

    /// Fetches both lists. Each is handled on its own, so one failing does not cost the other.
    pub async fn refresh(&self) -> Community {
        let mut out = self.cached();
        let (b, m) = tokio::join!(
            self.update("community", &self.builds_url, |b| parse_builds(b).map(drop)),
            self.update("mods", &self.mods_url, |b| parse_mods(b).map(drop)),
        );
        let fresh = self.cached();
        out = Community { problems: out.problems, ..fresh };
        for (what, result) in [("Build data", b), ("Mod data", m)] {
            if let Err(e) = result {
                out.problems.push(format!("{what} was not refreshed: {e:#}."));
            }
        }
        out
    }

    async fn update(&self, name: &str, url: &str, check: impl Fn(&[u8]) -> Result<()>) -> Result<()> {
        let have = self.store.load(name).filter(|(b, _)| check(b).is_ok());
        let etag = have.as_ref().and_then(|(_, m)| m.etag.clone());
        match self.client.get(url, etag.as_deref(), LIMIT, |_, _| {}).await? {
            Fetched::NotModified => {
                let (_, meta) = have.context("the server sent nothing")?;
                self.store.confirm(name, meta)?;
            }
            Fetched::Body { bytes, etag } => {
                check(&bytes)?;
                self.store.save(name, &bytes, etag)?;
            }
        }
        Ok(())
    }
}

fn fill_builds(out: &mut Community, b: Builds, meta: &Meta) {
    let totals = b.root.get("totals").cloned().unwrap_or_default();
    out.reference = text(b.root.get("reference"));
    out.testers = count(&totals, "testers");
    out.reports = count(&totals, "reports");
    out.builds = Some(Snapshot {
        data: b.list,
        updated_at: text(b.root.get("updated")),
        fetched_at: meta.fetched_at.clone(),
        checked_at: meta.checked_at.clone(),
        skipped: b.skipped,
    });
}

fn fill_mods(out: &mut Community, (data, skipped, root): (Vec<CommunityMod>, usize, Value), meta: &Meta) {
    out.pick = root.get("pick").and_then(|p| text(p.get("id")));
    out.mods = Some(Snapshot {
        data,
        updated_at: text(root.get("updated")),
        fetched_at: meta.fetched_at.clone(),
        checked_at: meta.checked_at.clone(),
        skipped,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};
    use tempfile::tempdir;

    const BUILDS: &str = r#"{"updated":"2026-12-12T02:52:00Z","totals":{"testers":4,"reports":9},"reference":"RTX 4070",
        "builds":{"old":{"name":"Old","status":"retired","siteScore":99,"lab":{"score":61}},
                  "top":{"name":"Top\u202e","repo":"a/b","status":"testing","lab":{"score":91.9,"playable":true},"gta":{"fps":31.3,"vramGb":9.7,"render":0.8},
                         "features":{"lighting":0.5,"bad":7},"memoryAtLeast":{"vram":true},"reports":5,"modes":{"off":{"score":91,"fps":31}}},
                  "bare":{"name":"Bare","gta":{"fps":0}},"junk":5}}"#;
    const MODS: &str = r#"{"updated":"x","pick":{"id":"m"},"mods":[{"id":"m","repo":"a/b","gh":{"description":"d","stars":3}},
        {"id":"lab","repo":"https://gitlab.com/x/y"},{"id":"bad","repo":"javascript:alert(1)"},{"name":"no id"}]}"#;

    /// Serves canned answers, one connection at a time.
    fn server(answers: Arc<Mutex<BTreeMap<String, (u16, String)>>>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut line = String::new();
                let mut r = BufReader::new(s.try_clone().unwrap());
                r.read_line(&mut line).unwrap();
                let path = line.split(' ').nth(1).unwrap_or("").to_string();
                let mut tag = false;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) < 3 {
                        break;
                    }
                    tag |= h.to_lowercase().starts_with("if-none-match");
                }
                let (code, body) = answers.lock().unwrap().get(&path).cloned().unwrap_or((404, String::new()));
                let (code, body) = if tag && code == 200 { (304, String::new()) } else { (code, body) };
                let _ = write!(s, "HTTP/1.1 {code} X\r\nETag: \"1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        base
    }

    #[test]
    fn ranks_by_lab_score_and_drops_nonsense() {
        let b = parse_builds(BUILDS.as_bytes()).unwrap();
        assert_eq!(b.list.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["top", "old", "bare"]);
        assert_eq!(b.skipped, 1);
        let top = &b.list[0];
        assert_eq!(top.name, "Top");
        assert!(top.vram_is_minimum && !top.features.contains_key("bad"));
        assert_eq!(b.list[2].fps, None, "zero means not reported");
        assert_eq!(b.list[2].score, None);
    }

    #[test]
    fn mod_links_are_checked() {
        let (mods, skipped, _) = parse_mods(MODS.as_bytes()).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(mods[0].url.as_deref(), Some("https://github.com/a/b"));
        assert_eq!(mods[1].url.as_deref(), Some("https://gitlab.com/x/y"));
        assert_eq!(mods[2].url, None);
    }

    #[tokio::test]
    async fn bad_downloads_never_replace_good_data() {
        let d = tempdir().unwrap();
        let answers = Arc::new(Mutex::new(BTreeMap::from([
            ("/community.json".to_string(), (200, BUILDS.to_string())),
            ("/mods.json".to_string(), (200, MODS.to_string())),
        ])));
        let base = server(answers.clone());
        let make = |dir: &std::path::Path| PortWatch::at(Client::for_tests(), Store::new(dir), &base);
        let pw = make(d.path());
        assert!(pw.cached().builds.is_none());
        let first = pw.refresh().await;
        assert!(first.problems.is_empty(), "{:?}", first.problems);
        let fetched = first.builds.as_ref().unwrap().fetched_at.clone();

        // Same content again: the fetch time stays, the check time moves.
        let again = pw.refresh().await.builds.unwrap();
        assert_eq!(again.fetched_at, fetched);
        assert!(again.checked_at > fetched);

        // Malformed, empty and failing answers, with the other list unharmed.
        std::fs::remove_file(d.path().join("community.meta.json")).unwrap();
        for bad in [(200, "{ not json".to_string()), (200, r#"{"builds":{}}"#.into()), (500, String::new())] {
            answers.lock().unwrap().insert("/community.json".into(), bad);
            let r = pw.refresh().await;
            assert_eq!(r.problems.len(), 1, "{:?}", r.problems);
            assert_eq!(r.builds.unwrap().data.len(), 3);
            assert!(r.mods.is_some());
        }
    }

    #[tokio::test]
    async fn offline_with_nothing_saved_says_so() {
        let d = tempdir().unwrap();
        let pw = PortWatch::at(Client::for_tests(), Store::new(d.path()), "http://127.0.0.1:1");
        let r = pw.refresh().await;
        assert!(r.builds.is_none() && r.problems.len() == 2);
        assert!(r.problems[0].contains("could not connect"), "{:?}", r.problems);
    }
}
