use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use vi_core::app_data_root;

pub const PORTWATCH_COMMUNITY_URL: &str = "https://portwatch-vi.xyz/data/community.json";
pub const PORTWATCH_MODS_URL: &str = "https://portwatch-vi.xyz/data/mods.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VendorOsStat {
    pub reports: u64,
    pub fps: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModeSummary {
    pub score: Option<f64>,
    pub fps: Option<f64>,
    pub render: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortWatchBuildBaseline {
    pub id: String,
    pub name: String,
    pub repo: Option<String>,
    pub effort_id: Option<String>,
    pub status: String,
    pub site_score: Option<f64>,
    pub reports: u64,
    pub testers: u64,
    pub with_evidence: u64,
    pub avg_fps: Option<f64>,
    pub fps_range: Option<(f64, f64)>,
    pub vram_gb: Option<f64>,
    pub ram_gb: Option<f64>,
    pub render_score: Option<f64>,
    pub lighting_score: Option<f64>,
    pub lab_score: Option<f64>,
    pub lab_reached: Option<String>,
    pub lab_playable: Option<bool>,
    pub works_share: Option<f64>,
    pub crashes_per_hour: Option<f64>,
    pub memory_at_least_vram: Option<bool>,
    pub memory_at_least_ram: Option<bool>,
    pub features: BTreeMap<String, f64>,
    pub by_vendor: BTreeMap<String, VendorOsStat>,
    pub by_os: BTreeMap<String, VendorOsStat>,
    pub burst: bool,
    pub rt: Option<String>,
    pub modes: BTreeMap<String, ModeSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModWorks {
    pub build: String,
    pub name: String,
    pub yes: i64,
    pub n: i64,
    pub dev: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModRelease {
    pub tag: Option<String>,
    pub at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModGh {
    pub full_name: Option<String>,
    pub description: Option<String>,
    pub lead: Option<String>,
    pub image: Option<String>,
    pub avatar: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub pushed_at: Option<String>,
    pub created_at: Option<String>,
    pub licence: Option<String>,
    pub language: Option<String>,
    pub topics: Vec<String>,
    pub homepage: Option<String>,
    pub archived: bool,
    pub release: Option<ModRelease>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortWatchModItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub repo: Option<String>,
    pub also: Vec<String>,
    pub listed_at: Option<String>,
    pub created_at: Option<String>,
    pub likes: i64,
    pub endorse_points: i64,
    pub trending: i64,
    pub today: i64,
    pub stale: bool,
    pub works: Vec<ModWorks>,
    pub description: Option<String>,
    pub gh: Option<ModGh>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortWatchSnapshot {
    pub updated: Option<String>,
    pub fetched_at: Option<String>,
    pub from_cache: bool,
    pub note: Option<String>,
    pub reference: Option<String>,
    pub totals_testers: u64,
    pub totals_reports: u64,
    pub pick_id: Option<String>,
    pub builds: Vec<PortWatchBuildBaseline>,
    pub mods: Vec<PortWatchModItem>,
}

fn cache_dir() -> PathBuf {
    app_data_root().join("cache").join("portwatch")
}

fn f64v(v: Option<&serde_json::Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64())
}

fn parse_stats(obj: Option<&serde_json::Value>) -> BTreeMap<String, VendorOsStat> {
    let mut out = BTreeMap::new();
    if let Some(map) = obj.and_then(|v| v.as_object()) {
        for (k, v) in map {
            out.insert(
                k.clone(),
                VendorOsStat {
                    reports: v.get("reports").and_then(|x| x.as_u64()).unwrap_or(0),
                    fps: f64v(v.get("fps")),
                },
            );
        }
    }
    out
}

fn parse_modes(obj: Option<&serde_json::Value>) -> BTreeMap<String, ModeSummary> {
    let mut out = BTreeMap::new();
    if let Some(map) = obj.and_then(|v| v.as_object()) {
        for (k, v) in map {
            out.insert(
                k.clone(),
                ModeSummary {
                    score: f64v(v.get("score")),
                    fps: f64v(v.get("fps")),
                    render: f64v(v.get("render")),
                },
            );
        }
    }
    out
}

pub fn parse_portwatch(comm_raw: &str, mods_raw: &str, from_cache: bool) -> Result<PortWatchSnapshot> {
    let comm: serde_json::Value = serde_json::from_str(comm_raw.trim_start_matches('\u{feff}'))?;
    let mods_json: serde_json::Value = serde_json::from_str(mods_raw.trim_start_matches('\u{feff}'))?;

    let mut builds = Vec::new();
    if let Some(obj) = comm.get("builds").and_then(|v| v.as_object()) {
        for (id, v) in obj {
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(id).to_string();
            let repo = v.get("repo").and_then(|x| x.as_str()).map(|s| s.to_string());
            let effort_id = v.get("effortId").and_then(|x| x.as_str()).map(|s| s.to_string());
            let status = v.get("status").and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
            let gta = v.get("gta");
            let lab = v.get("lab");
            let mut features = BTreeMap::new();
            if let Some(fmap) = v.get("features").and_then(|f| f.as_object()) {
                for (k, val) in fmap {
                    if let Some(n) = val.as_f64() {
                        features.insert(k.clone(), n);
                    }
                }
            }
            let mem_at_least = v.get("memoryAtLeast");
            builds.push(PortWatchBuildBaseline {
                id: id.clone(),
                name,
                repo,
                effort_id,
                status,
                site_score: f64v(v.get("siteScore")),
                reports: v.get("reports").and_then(|x| x.as_u64()).unwrap_or(0),
                testers: v.get("testers").and_then(|x| x.as_u64()).unwrap_or(0),
                with_evidence: v.get("withEvidence").and_then(|x| x.as_u64()).unwrap_or(0),
                avg_fps: f64v(gta.and_then(|g| g.get("fps"))),
                fps_range: v.get("fpsRange").and_then(|arr| {
                    let a = arr.get(0)?.as_f64()?;
                    let b = arr.get(1)?.as_f64()?;
                    Some((a, b))
                }),
                vram_gb: f64v(gta.and_then(|g| g.get("vramGb"))),
                ram_gb: f64v(gta.and_then(|g| g.get("ramGb"))),
                render_score: f64v(gta.and_then(|g| g.get("render"))),
                lighting_score: features.get("lighting").copied(),
                lab_score: f64v(lab.and_then(|l| l.get("score"))),
                lab_reached: lab.and_then(|l| l.get("reached")).and_then(|x| x.as_str()).map(|s| s.to_string()),
                lab_playable: lab.and_then(|l| l.get("playable")).and_then(|x| x.as_bool()),
                works_share: f64v(v.get("worksShare")),
                crashes_per_hour: f64v(v.get("crashesPerHour")),
                memory_at_least_vram: mem_at_least.and_then(|m| m.get("vram")).and_then(|x| x.as_bool()),
                memory_at_least_ram: mem_at_least.and_then(|m| m.get("ram")).and_then(|x| x.as_bool()),
                features,
                by_vendor: parse_stats(v.get("byVendor")),
                by_os: parse_stats(v.get("byOs")),
                burst: v.get("burst").and_then(|x| x.as_bool()).unwrap_or(false),
                rt: v.get("rt").and_then(|x| x.as_str()).map(|s| s.to_string()),
                modes: parse_modes(v.get("modes")),
            });
        }
    }
    builds.sort_by(|a, b| {
        let sa = a.site_score.or(a.lab_score).unwrap_or(-1.0);
        let sb = b.site_score.or(b.lab_score).unwrap_or(-1.0);
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.reports.cmp(&a.reports))
    });

    let mut mods = Vec::new();
    if let Some(arr) = mods_json.get("mods").and_then(|v| v.as_array()) {
        for m in arr {
            let id = m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let name = m.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
            let category = m.get("category").and_then(|x| x.as_str()).unwrap_or("other").to_string();
            let repo = m.get("repo").and_then(|x| x.as_str()).map(|s| s.to_string());
            let gh_raw = m.get("gh");
            let gh = gh_raw.map(|g| ModGh {
                full_name: g.get("fullName").and_then(|x| x.as_str()).map(|s| s.to_string()),
                description: g.get("description").and_then(|x| x.as_str()).map(|s| s.to_string()),
                lead: g.get("lead").and_then(|x| x.as_str()).map(|s| s.to_string()),
                image: g.get("image").and_then(|x| x.as_str()).map(|s| s.to_string()),
                avatar: g.get("avatar").and_then(|x| x.as_str()).map(|s| s.to_string()),
                stars: g.get("stars").and_then(|x| x.as_i64()).unwrap_or(0),
                forks: g.get("forks").and_then(|x| x.as_i64()).unwrap_or(0),
                pushed_at: g.get("pushedAt").and_then(|x| x.as_str()).map(|s| s.to_string()),
                created_at: g.get("createdAt").and_then(|x| x.as_str()).map(|s| s.to_string()),
                licence: g.get("licence").and_then(|x| x.as_str()).map(|s| s.to_string()),
                language: g.get("language").and_then(|x| x.as_str()).map(|s| s.to_string()),
                topics: g.get("topics").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect()).unwrap_or_default(),
                homepage: g.get("homepage").and_then(|x| x.as_str()).map(|s| s.to_string()),
                archived: g.get("archived").and_then(|x| x.as_bool()).unwrap_or(false),
                release: g.get("release").and_then(|r| {
                    if r.is_null() { None } else {
                        Some(ModRelease {
                            tag: r.get("tag").and_then(|x| x.as_str()).map(|s| s.to_string()),
                            at: r.get("at").and_then(|x| x.as_str()).map(|s| s.to_string()),
                        })
                    }
                }),
            });
            let description = gh.as_ref().and_then(|g| g.description.clone());
            let works = m.get("works").and_then(|v| v.as_array()).map(|arr| {
                arr.iter().map(|w| ModWorks {
                    build: w.get("build").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    name: w.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    yes: w.get("yes").and_then(|x| x.as_i64()).unwrap_or(0),
                    n: w.get("n").and_then(|x| x.as_i64()).unwrap_or(0),
                    dev: w.get("dev").and_then(|x| x.as_bool()).unwrap_or(false),
                }).collect()
            }).unwrap_or_default();
            let also = m.get("also").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            mods.push(PortWatchModItem {
                id,
                name,
                category,
                repo,
                also,
                listed_at: m.get("listedAt").and_then(|x| x.as_str()).map(|s| s.to_string()),
                created_at: m.get("createdAt").and_then(|x| x.as_str()).map(|s| s.to_string()),
                likes: m.get("likes").and_then(|x| x.as_i64()).unwrap_or(0),
                endorse_points: m.get("endorsePoints").and_then(|x| x.as_i64()).unwrap_or(0),
                trending: m.get("trending").and_then(|x| x.as_i64()).unwrap_or(0),
                today: m.get("today").and_then(|x| x.as_i64()).unwrap_or(0),
                stale: m.get("stale").and_then(|x| x.as_bool()).unwrap_or(false),
                works,
                description,
                gh,
            });
        }
    }

    let totals = comm.get("totals");
    Ok(PortWatchSnapshot {
        updated: comm.get("updated").and_then(|x| x.as_str()).map(|s| s.to_string()),
        fetched_at: Some(chrono::Utc::now().to_rfc3339()),
        from_cache,
        note: comm.get("note").and_then(|x| x.as_str()).map(|s| s.to_string()),
        reference: comm.get("reference").and_then(|x| x.as_str()).map(|s| s.to_string()),
        totals_testers: totals.and_then(|t| t.get("testers")).and_then(|x| x.as_u64()).unwrap_or(0),
        totals_reports: totals.and_then(|t| t.get("reports")).and_then(|x| x.as_u64()).unwrap_or(0),
        pick_id: mods_json.get("pick").and_then(|p| p.get("id")).and_then(|x| x.as_str()).map(|s| s.to_string()),
        builds,
        mods,
    })
}

pub fn load_cached_portwatch() -> Option<PortWatchSnapshot> {
    let dir = cache_dir();
    let comm_raw = std::fs::read_to_string(dir.join("community.json")).ok()?;
    let mods_raw = std::fs::read_to_string(dir.join("mods.json")).ok()?;
    parse_portwatch(&comm_raw, &mods_raw, true).ok()
}

pub async fn fetch_or_load_portwatch(allow_network: bool) -> Result<PortWatchSnapshot> {
    if !allow_network {
        if let Some(cached) = load_cached_portwatch() {
            return Ok(cached);
        }
        return Ok(PortWatchSnapshot {
            updated: None,
            fetched_at: None,
            from_cache: true,
            note: None,
            reference: None,
            totals_testers: 0,
            totals_reports: 0,
            pick_id: None,
            builds: Vec::new(),
            mods: Vec::new(),
        });
    }

    let client = reqwest::Client::builder()
        .user_agent("VITweaks/0.1")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    match async {
        let c_txt = client.get(PORTWATCH_COMMUNITY_URL).send().await?.error_for_status()?.text().await?;
        let m_txt = client.get(PORTWATCH_MODS_URL).send().await?.error_for_status()?.text().await?;
        Ok::<_, anyhow::Error>((c_txt, m_txt))
    }
    .await
    {
        Ok((c_txt, m_txt)) => {
            let dir = cache_dir();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("community.json"), &c_txt);
            let _ = std::fs::write(dir.join("mods.json"), &m_txt);
            parse_portwatch(&c_txt, &m_txt, false)
        }
        Err(e) => {
            if let Some(cached) = load_cached_portwatch() {
                let mut snap = cached;
                snap.note = Some(format!(
                    "Live sync failed ({e}); showing last cached snapshot. TLS or network errors never fall back to unverified data."
                ));
                Ok(snap)
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_community_and_mods_schema() {
        let comm = r#"{"updated":"2026-12-11T13:02:36.844Z","note":"Lab reports","reference":"RTX 4070-class","totals":{"testers":4577,"reports":8318},"builds":{"vodka":{"name":"vodka","repo":"x/y","effortId":"vodka","status":"testing","siteScore":88.5,"gta":{"loads":1,"fps":31.6,"vramGb":9,"ramGb":11,"render":0.75},"lab":{"score":71.2,"reached":"playable","playable":true},"testers":10,"reports":20,"withEvidence":3,"fpsRange":[28,34],"worksShare":0.9,"crashesPerHour":0.4,"memoryAtLeast":{"vram":true,"ram":false},"features":{"lighting":0.8,"hud":0.9},"byVendor":{"NVIDIA":{"reports":15,"fps":31.0}},"byOs":{"Windows":{"reports":18,"fps":31.6}},"burst":false,"rt":"off","modes":{"off":{"score":71.2,"fps":31.6,"render":0.75}}}}}"#;
        let mods = r#"{"updated":"2026-12-11T11:53:01Z","pick":{"id":"hdr-larp"},"mods":[{"id":"hdr-larp","name":"HDR Larp","repo":"a/b","category":"graphics","also":[],"listedAt":"2026-12-01","createdAt":"2026-11-01","likes":4,"works":[{"build":"vodka","name":"vodka","yes":2,"n":2,"dev":true}],"endorsePoints":0,"gh":{"fullName":"a/b","description":"fixes hdr","lead":"lead","stars":20,"forks":1,"pushedAt":"2026-12-08T00:00:00Z","createdAt":"2026-01-01","licence":"GPL-3.0","language":"C++","topics":[],"homepage":null,"archived":false,"release":{"tag":"v1.2.1","at":"2026-12-08T21:02:52Z"}},"trending":9,"today":1,"stale":false}]}"#;
        let snap = parse_portwatch(comm, mods, false).unwrap();
        assert_eq!(snap.totals_reports, 8318);
        assert_eq!(snap.pick_id.as_deref(), Some("hdr-larp"));
        let b = &snap.builds[0];
        assert_eq!(b.avg_fps, Some(31.6));
        assert_eq!(b.lab_score, Some(71.2));
        assert_eq!(b.features.get("lighting"), Some(&0.8));
        assert_eq!(b.by_vendor["NVIDIA"].fps, Some(31.0));
        assert_eq!(b.modes["off"].score, Some(71.2));
        let m = &snap.mods[0];
        assert_eq!(m.gh.as_ref().unwrap().licence.as_deref(), Some("GPL-3.0"));
        assert!(m.works[0].dev);
        assert_eq!(m.trending, 9);
    }

    #[test]
    fn tolerates_missing_optional_fields() {
        let snap = parse_portwatch(r#"{"builds":{"x":{"name":"X"}}}"#, r#"{"mods":[]}"#, true).unwrap();
        assert_eq!(snap.builds.len(), 1);
        assert!(snap.builds[0].avg_fps.is_none());
        assert!(snap.builds[0].features.is_empty());
    }
}
