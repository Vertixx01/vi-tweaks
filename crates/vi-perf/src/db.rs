use anyhow::Result;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use vi_core::app_data_root;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfSessionRecord {
    pub id: i64,
    pub build_id: String,
    pub build_name: String,
    pub build_family: String,
    pub build_version: String,
    pub gpu_name: String,
    pub driver_version: String,
    pub console_mode: String,
    pub resolution: String,
    pub upscaler: String,
    pub frame_gen: String,
    pub preset_name: String,
    pub shader_packs: String,
    pub started_at: String,
    pub duration_s: f64,
    pub avg_fps: f64,
    pub median_fps: f64,
    pub fps_1_low: f64,
    pub fps_0_1_low: f64,
    pub avg_frametime_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub hitch_count: i64,
    pub peak_vram_mb: f64,
    pub peak_ram_mb: f64,
    pub shared_spill_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfSamplePoint {
    pub t_sec: f64,
    pub fps: f64,
    pub frametime_ms: f64,
    pub vram_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildSummaryRow {
    pub build_id: String,
    pub build_name: String,
    pub build_family: String,
    pub run_count: i64,
    pub best_avg_fps: f64,
    pub avg_1_low_fps: f64,
    pub avg_peak_vram_mb: f64,
    pub last_run_at: String,
}

pub struct PerfDatabase {
    conn: Connection,
}

impl PerfDatabase {
    pub fn default_path() -> PathBuf {
        app_data_root().join("vi_tweaks.db")
    }

    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS perf_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                build_id TEXT NOT NULL,
                build_name TEXT NOT NULL,
                build_family TEXT NOT NULL,
                build_version TEXT NOT NULL,
                gpu_name TEXT NOT NULL,
                driver_version TEXT NOT NULL,
                console_mode TEXT NOT NULL,
                resolution TEXT NOT NULL,
                upscaler TEXT NOT NULL,
                frame_gen TEXT NOT NULL,
                preset_name TEXT NOT NULL,
                shader_packs TEXT NOT NULL,
                started_at TEXT NOT NULL,
                duration_s REAL NOT NULL,
                avg_fps REAL NOT NULL,
                median_fps REAL NOT NULL,
                fps_1_low REAL NOT NULL,
                fps_0_1_low REAL NOT NULL,
                avg_frametime_ms REAL NOT NULL,
                p95_ms REAL NOT NULL,
                p99_ms REAL NOT NULL,
                hitch_count INTEGER NOT NULL,
                peak_vram_mb REAL NOT NULL,
                peak_ram_mb REAL NOT NULL,
                shared_spill_mb REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS perf_samples (
                session_id INTEGER NOT NULL,
                t_sec REAL NOT NULL,
                fps REAL NOT NULL,
                frametime_ms REAL NOT NULL,
                vram_mb REAL NOT NULL,
                FOREIGN KEY(session_id) REFERENCES perf_sessions(id) ON DELETE CASCADE
            );",
        )?;
        Ok(Self { conn })
    }

    pub fn insert_session(&self, rec: &PerfSessionRecord, samples: &[PerfSamplePoint]) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO perf_sessions (
                build_id, build_name, build_family, build_version, gpu_name, driver_version,
                console_mode, resolution, upscaler, frame_gen, preset_name, shader_packs,
                started_at, duration_s, avg_fps, median_fps, fps_1_low, fps_0_1_low,
                avg_frametime_ms, p95_ms, p99_ms, hitch_count, peak_vram_mb, peak_ram_mb,
                shared_spill_mb
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25
            )",
            params![
                rec.build_id,
                rec.build_name,
                rec.build_family,
                rec.build_version,
                rec.gpu_name,
                rec.driver_version,
                rec.console_mode,
                rec.resolution,
                rec.upscaler,
                rec.frame_gen,
                rec.preset_name,
                rec.shader_packs,
                rec.started_at,
                rec.duration_s,
                rec.avg_fps,
                rec.median_fps,
                rec.fps_1_low,
                rec.fps_0_1_low,
                rec.avg_frametime_ms,
                rec.p95_ms,
                rec.p99_ms,
                rec.hitch_count,
                rec.peak_vram_mb,
                rec.peak_ram_mb,
                rec.shared_spill_mb,
            ],
        )?;
        let session_id = self.conn.last_insert_rowid();
        let mut stmt = self.conn.prepare(
            "INSERT INTO perf_samples (session_id, t_sec, fps, frametime_ms, vram_mb) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for s in samples {
            stmt.execute(params![session_id, s.t_sec, s.fps, s.frametime_ms, s.vram_mb])?;
        }
        Ok(session_id)
    }

    pub fn list_sessions(&self, build_id: Option<&str>, limit: usize) -> Result<Vec<PerfSessionRecord>> {
        let mut rows = Vec::new();
        let sql = if build_id.is_some() {
            "SELECT id, build_id, build_name, build_family, build_version, gpu_name, driver_version,
                    console_mode, resolution, upscaler, frame_gen, preset_name, shader_packs,
                    started_at, duration_s, avg_fps, median_fps, fps_1_low, fps_0_1_low,
                    avg_frametime_ms, p95_ms, p99_ms, hitch_count, peak_vram_mb, peak_ram_mb,
                    shared_spill_mb
             FROM perf_sessions WHERE build_id = ?1 ORDER BY id DESC LIMIT ?2"
        } else {
            "SELECT id, build_id, build_name, build_family, build_version, gpu_name, driver_version,
                    console_mode, resolution, upscaler, frame_gen, preset_name, shader_packs,
                    started_at, duration_s, avg_fps, median_fps, fps_1_low, fps_0_1_low,
                    avg_frametime_ms, p95_ms, p99_ms, hitch_count, peak_vram_mb, peak_ram_mb,
                    shared_spill_mb
             FROM perf_sessions ORDER BY id DESC LIMIT ?1"
        };

        let mut stmt = self.conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PerfSessionRecord> {
            Ok(PerfSessionRecord {
                id: r.get(0)?,
                build_id: r.get(1)?,
                build_name: r.get(2)?,
                build_family: r.get(3)?,
                build_version: r.get(4)?,
                gpu_name: r.get(5)?,
                driver_version: r.get(6)?,
                console_mode: r.get(7)?,
                resolution: r.get(8)?,
                upscaler: r.get(9)?,
                frame_gen: r.get(10)?,
                preset_name: r.get(11)?,
                shader_packs: r.get(12)?,
                started_at: r.get(13)?,
                duration_s: r.get(14)?,
                avg_fps: r.get(15)?,
                median_fps: r.get(16)?,
                fps_1_low: r.get(17)?,
                fps_0_1_low: r.get(18)?,
                avg_frametime_ms: r.get(19)?,
                p95_ms: r.get(20)?,
                p99_ms: r.get(21)?,
                hitch_count: r.get(22)?,
                peak_vram_mb: r.get(23)?,
                peak_ram_mb: r.get(24)?,
                shared_spill_mb: r.get(25)?,
            })
        };

        if let Some(bid) = build_id {
            let iter = stmt.query_map(params![bid, limit as i64], mapper)?;
            for item in iter {
                rows.push(item?);
            }
        } else {
            let iter = stmt.query_map(params![limit as i64], mapper)?;
            for item in iter {
                rows.push(item?);
            }
        }
        Ok(rows)
    }

    pub fn summarize_by_build(&self) -> Result<Vec<BuildSummaryRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT build_id, build_name, build_family, COUNT(*), MAX(avg_fps), AVG(fps_1_low), AVG(peak_vram_mb), MAX(started_at)
             FROM perf_sessions
             GROUP BY build_id
             ORDER BY MAX(avg_fps) DESC",
        )?;
        let iter = stmt.query_map([], |r| {
            Ok(BuildSummaryRow {
                build_id: r.get(0)?,
                build_name: r.get(1)?,
                build_family: r.get(2)?,
                run_count: r.get(3)?,
                best_avg_fps: r.get(4)?,
                avg_1_low_fps: r.get(5)?,
                avg_peak_vram_mb: r.get(6)?,
                last_run_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn export_session_csv(&self, session_id: i64, out_path: &Path) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT t_sec, fps, frametime_ms, vram_mb FROM perf_samples WHERE session_id = ?1 ORDER BY t_sec ASC",
        )?;
        let mut lines = vec!["TimeInSeconds,FPS,MsBetweenPresents,DedicatedVRAMUsedMB".to_string()];
        let iter = stmt.query_map(params![session_id], |r| {
            let t: f64 = r.get(0)?;
            let fps: f64 = r.get(1)?;
            let ft: f64 = r.get(2)?;
            let vram: f64 = r.get(3)?;
            Ok(format!("{t:.3},{fps:.2},{ft:.3},{vram:.1}"))
        })?;
        for row in iter {
            lines.push(row?);
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, lines.join("\r\n"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn records_queries_and_exports_sessions() {
        let dir = tempdir().unwrap();
        let db = PerfDatabase::open(&dir.path().join("perf.db")).unwrap();
        let rec = PerfSessionRecord {
            id: 0,
            build_id: "vodka-123".into(),
            build_name: "VODKA".into(),
            build_family: "Vodka".into(),
            build_version: "v0.4.0".into(),
            gpu_name: "NVIDIA GeForce RTX 3070 Ti".into(),
            driver_version: "621.47".into(),
            console_mode: "series-s".into(),
            resolution: "1920x1080".into(),
            upscaler: "dlss:quality".into(),
            frame_gen: "dlss:2x".into(),
            preset_name: "8 GB Balanced".into(),
            shader_packs: "vram-8gb-strip,lighting-hdr-composite".into(),
            started_at: "2026-12-11T18:30:00Z".into(),
            duration_s: 60.0,
            avg_fps: 46.2,
            median_fps: 47.0,
            fps_1_low: 35.8,
            fps_0_1_low: 29.1,
            avg_frametime_ms: 21.6,
            p95_ms: 26.4,
            p99_ms: 27.9,
            hitch_count: 2,
            peak_vram_mb: 6120.0,
            peak_ram_mb: 11200.0,
            shared_spill_mb: 0.0,
        };
        let sid = db
            .insert_session(
                &rec,
                &[PerfSamplePoint {
                    t_sec: 1.0,
                    fps: 46.2,
                    frametime_ms: 21.6,
                    vram_mb: 6120.0,
                }],
            )
            .unwrap();
        assert!(sid > 0);
        let list = db.list_sessions(Some("vodka-123"), 10).unwrap();
        assert_eq!(list.len(), 1);
        assert!((list[0].avg_fps - 46.2).abs() < 1e-3);

        let csv_path = dir.path().join("export.csv");
        db.export_session_csv(sid, &csv_path).unwrap();
        let csv = std::fs::read_to_string(csv_path).unwrap();
        assert!(csv.contains("TimeInSeconds,FPS,MsBetweenPresents,DedicatedVRAMUsedMB"));
        assert!(csv.contains("46.20"));
    }
}
