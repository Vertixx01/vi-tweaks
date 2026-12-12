//! Saved recordings. Results from version 1 were based on one sample every half second, so they are left in their old
//! table and not shown.
use crate::stats::{summarize, Summary};
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use vi_core::transaction::write_atomic;
use vi_tweaks_link::Frame;

/// Everything that has to match before two recordings can be compared fairly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    pub gpu: String,
    pub driver: String,
    pub cpu: String,
    pub ram_mb: u64,
    pub build: String,
    pub build_version: Option<String>,
    pub console: Option<String>,
    pub output_size: Option<String>,
    pub hdr: Option<bool>,
    /// The build's own settings that differ from their defaults.
    pub options: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    pub what: String,
    pub a: String,
    pub b: String,
}

impl Conditions {
    /// What differs, in words. An empty list means a like-for-like comparison.
    pub fn differences(&self, other: &Self) -> Vec<Difference> {
        let mut out = Vec::new();
        let mut check = |what: &str, a: String, b: String| {
            if a != b {
                out.push(Difference { what: what.into(), a, b });
            }
        };
        let opt = |v: &Option<String>| v.clone().unwrap_or_else(|| "not known".into());
        let hdr = |v: Option<bool>| match v { Some(true) => "on", Some(false) => "off", None => "not known" }.to_string();
        check("Build", self.build.clone(), other.build.clone());
        check("Build version", opt(&self.build_version), opt(&other.build_version));
        check("Graphics card", self.gpu.clone(), other.gpu.clone());
        check("Driver", self.driver.clone(), other.driver.clone());
        check("Processor", self.cpu.clone(), other.cpu.clone());
        check("Memory", format!("{} GB", self.ram_mb.div_ceil(1024)), format!("{} GB", other.ram_mb.div_ceil(1024)));
        check("Console type", opt(&self.console), opt(&other.console));
        check("Output size", opt(&self.output_size), opt(&other.output_size));
        check("HDR", hdr(self.hdr), hdr(other.hdr));
        let keys: std::collections::BTreeSet<_> = self.options.keys().chain(other.options.keys()).collect();
        for k in keys {
            let v = |c: &Self| c.options.get(k).cloned().unwrap_or_else(|| "default".into());
            check(k, v(self), v(other));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SensorSample {
    pub t: f32,
    pub gpu_load: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub gpu_power: Option<f32>,
    pub vram_mb: Option<u64>,
    pub cpu_load: Option<f32>,
    pub ram_mb: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingInfo {
    pub id: i64,
    pub name: String,
    pub build_id: String,
    pub build_name: String,
    /// When recording began.
    pub started_at: String,
    /// Where frame times came from: "build", "hook" or "presentmon".
    pub source: String,
    pub conditions: Conditions,
    pub summary: Summary,
    /// Frames lost because the app could not keep up. Above zero, treat the lows with care.
    pub missed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recording {
    #[serde(flatten)]
    pub info: RecordingInfo,
    pub frames_ms: Vec<f32>,
    pub sensors: Vec<SensorSample>,
}

pub struct Database {
    conn: Connection,
}

/// Frames are stored as 32-bit floats, with the sign marking generated ones.
fn pack(frames: &[Frame]) -> Vec<u8> {
    frames.iter().flat_map(|f| (if f.generated { -f.ms } else { f.ms }).to_le_bytes()).collect()
}
fn unpack(bytes: &[u8]) -> Vec<Frame> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .map(|v| Frame { ms: v.abs(), generated: v < 0.0 })
        .collect()
}

const COLUMNS: &str = "id, name, build_id, build_name, started_at, source, conditions, summary, missed";

fn info(r: &rusqlite::Row) -> rusqlite::Result<RecordingInfo> {
    let json = |i: usize| r.get::<_, String>(i);
    Ok(RecordingInfo {
        id: r.get(0)?,
        name: r.get(1)?,
        build_id: r.get(2)?,
        build_name: r.get(3)?,
        started_at: r.get(4)?,
        source: r.get(5)?,
        conditions: serde_json::from_str(&json(6)?).unwrap_or_default(),
        summary: serde_json::from_str(&json(7)?).unwrap_or_default(),
        missed: r.get::<_, i64>(8)? as u64,
    })
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS recordings (
                id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, build_id TEXT NOT NULL, build_name TEXT NOT NULL,
                started_at TEXT NOT NULL, source TEXT NOT NULL, conditions TEXT NOT NULL, summary TEXT NOT NULL,
                missed INTEGER NOT NULL, frames BLOB NOT NULL, sensors TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Saves a recording. Returns None when there were too few frames to mean anything.
    pub fn insert(&self, mut rec: RecordingInfo, frames: &[Frame], sensors: &[SensorSample]) -> Result<Option<i64>> {
        let frames: Vec<Frame> = frames.iter().copied().filter(crate::stats::valid).collect();
        let Some(summary) = summarize(&frames).filter(|s| s.seconds >= 5.0) else { return Ok(None) };
        rec.summary = summary;
        self.conn.execute(
            "INSERT INTO recordings (name, build_id, build_name, started_at, source, conditions, summary, missed, frames, sensors)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![rec.name, rec.build_id, rec.build_name, rec.started_at, rec.source, serde_json::to_string(&rec.conditions)?,
                serde_json::to_string(&rec.summary)?, rec.missed as i64, pack(&frames), serde_json::to_string(sensors)?],
        )?;
        Ok(Some(self.conn.last_insert_rowid()))
    }

    pub fn list(&self) -> Result<Vec<RecordingInfo>> {
        let mut q = self.conn.prepare(&format!("SELECT {COLUMNS} FROM recordings ORDER BY id DESC LIMIT 500"))?;
        let rows = q.query_map([], info)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn frames(&self, id: i64) -> Result<(RecordingInfo, Vec<Frame>, Vec<SensorSample>)> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS}, frames, sensors FROM recordings WHERE id = ?1"), [id], |r| {
                let sensors: String = r.get(10)?;
                Ok((info(r)?, unpack(&r.get::<_, Vec<u8>>(9)?), serde_json::from_str(&sensors).unwrap_or_default()))
            })
            .optional()?
            .context("that recording no longer exists")
    }

    pub fn get(&self, id: i64) -> Result<Recording> {
        let (info, frames, sensors) = self.frames(id)?;
        Ok(Recording { info, frames_ms: frames.iter().map(|f| f.ms).collect(), sensors })
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<()> {
        let name: String = name.trim().chars().take(80).collect();
        anyhow::ensure!(!name.is_empty(), "a recording needs a name");
        anyhow::ensure!(self.conn.execute("UPDATE recordings SET name = ?2 WHERE id = ?1", params![id, name])? == 1, "that recording no longer exists");
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        anyhow::ensure!(self.conn.execute("DELETE FROM recordings WHERE id = ?1", [id])? == 1, "that recording no longer exists");
        Ok(())
    }

    pub fn export_csv(&self, id: i64, to: &Path) -> Result<()> {
        let (_, frames, _) = self.frames(id)?;
        let mut text = String::from("Frame,TimeInSeconds,MsBetweenPresents,Generated\r\n");
        let mut t = 0.0f64;
        for (i, f) in frames.iter().enumerate() {
            t += f64::from(f.ms) / 1000.0;
            text.push_str(&format!("{},{t:.6},{:.4},{}\r\n", i + 1, f.ms, u8::from(f.generated)));
        }
        write_atomic(to, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec() -> RecordingInfo {
        RecordingInfo {
            id: 0, name: "Run".into(), build_id: "b".into(), build_name: "B".into(), started_at: "2026-12-12T00:00:00Z".into(),
            source: "build".into(), conditions: Conditions { gpu: "RTX".into(), ..Default::default() }, summary: Summary::default(), missed: 0,
        }
    }

    #[test]
    fn saves_reads_exports_and_deletes() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("p.db");
        let frames: Vec<Frame> = (0..1000).map(|i| Frame { ms: 10.0, generated: i % 2 == 1 }).collect();
        let id = {
            let db = Database::open(&path).unwrap();
            assert_eq!(db.insert(rec(), &frames[..20], &[]).unwrap(), None, "too short to mean anything");
            db.insert(rec(), &frames, &[SensorSample { t: 1.0, gpu_temp: Some(60.0), ..Default::default() }]).unwrap().unwrap()
        };
        let db = Database::open(&path).unwrap();
        assert_eq!(db.list().unwrap().len(), 1);
        let r = db.get(id).unwrap();
        assert_eq!((r.frames_ms.len(), r.sensors.len()), (1000, 1));
        assert!((r.info.summary.rendered_fps.unwrap() - 50.0).abs() < 1e-6);
        db.rename(id, " Night drive ").unwrap();
        assert_eq!(db.get(id).unwrap().info.name, "Night drive");
        assert!(db.rename(id, "  ").is_err());
        let csv = d.path().join("o.csv");
        db.export_csv(id, &csv).unwrap();
        let text = std::fs::read_to_string(csv).unwrap();
        assert_eq!(text.lines().count(), 1001);
        assert!(text.contains("2,0.020000,10.0000,1"));
        db.delete(id).unwrap();
        assert!(db.get(id).is_err() && db.delete(id).is_err());
    }

    #[test]
    fn differences_are_spelled_out() {
        let a = Conditions { gpu: "A".into(), options: BTreeMap::from([("Upscaler".into(), "dlss".into())]), ..Default::default() };
        assert!(a.differences(&a).is_empty());
        let b = Conditions { gpu: "B".into(), ..Default::default() };
        let d = a.differences(&b);
        assert_eq!(d.iter().map(|x| x.what.as_str()).collect::<Vec<_>>(), ["Graphics card", "Upscaler"]);
        assert_eq!(d[1].b, "default");
    }
}
