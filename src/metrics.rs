//! Long-term recorder: folds the dish's 1 Hz history samples into one point
//! per minute, keeps 7 days in memory and appends each point to a JSONL file
//! so the long-range charts survive restarts. The dish itself only keeps
//! the last 15 minutes.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::dish::DishHistory;

const KEEP_S: i64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize, Clone)]
pub struct MinutePoint {
    /// Unix seconds at the start of the minute.
    pub t: i64,
    /// Mean / max PoP latency over samples with a reply; `None` if none.
    pub lat: Option<f32>,
    pub lat_max: Option<f32>,
    pub drop: f32,
    pub dl: f32,
    pub ul: f32,
    pub dl_max: f32,
    pub ul_max: f32,
    pub pw: Option<f32>,
    /// Samples folded into this point (≤ 60).
    pub n: u32,
}

#[derive(Default)]
struct Acc {
    minute: i64,
    n: u32,
    lat_sum: f64,
    lat_n: u32,
    lat_max: f32,
    drop_sum: f64,
    dl_sum: f64,
    ul_sum: f64,
    dl_max: f32,
    ul_max: f32,
    pw_sum: f64,
    pw_n: u32,
}

impl Acc {
    fn point(&self) -> MinutePoint {
        let n = f64::from(self.n);
        MinutePoint {
            t: self.minute,
            lat: (self.lat_n > 0).then(|| (self.lat_sum / f64::from(self.lat_n)) as f32),
            lat_max: (self.lat_n > 0).then_some(self.lat_max),
            drop: (self.drop_sum / n) as f32,
            dl: (self.dl_sum / n) as f32,
            ul: (self.ul_sum / n) as f32,
            dl_max: self.dl_max,
            ul_max: self.ul_max,
            pw: (self.pw_n > 0).then(|| (self.pw_sum / f64::from(self.pw_n)) as f32),
            n: self.n,
        }
    }
}

pub struct MetricsStore {
    path: PathBuf,
    points: VecDeque<MinutePoint>,
    acc: Option<Acc>,
    /// Sequence number of the last history sample folded in.
    last_seq: Option<u64>,
}

impl MetricsStore {
    pub fn load(path: PathBuf, now_s: i64) -> Self {
        let mut points = VecDeque::new();
        let mut total = 0usize;
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                total += 1;
                match serde_json::from_str::<MinutePoint>(line) {
                    Ok(p) if p.t >= now_s - KEEP_S => points.push_back(p),
                    Ok(_) => {}
                    Err(e) => warn!("skipping bad line in {}: {e}", path.display()),
                }
            }
        }
        let store = Self { path, points, acc: None, last_seq: None };
        if store.points.len() != total {
            store.rewrite();
        }
        store
    }

    fn rewrite(&self) {
        let mut out = String::new();
        for p in &self.points {
            out.push_str(&serde_json::to_string(p).expect("serializable"));
            out.push('\n');
        }
        if let Err(e) = fs::write(&self.path, out) {
            warn!("cannot write {}: {e}", self.path.display());
        }
    }

    fn append(&self, p: &MinutePoint) {
        let line = serde_json::to_string(p).expect("serializable") + "\n";
        let res = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(line.as_bytes()));
        if let Err(e) = res {
            warn!("cannot append to {}: {e}", self.path.display());
        }
    }

    fn flush(&mut self) {
        let Some(acc) = self.acc.take() else { return };
        let p = acc.point();
        self.append(&p);
        while self.points.front().is_some_and(|f| f.t < p.t - KEEP_S) {
            self.points.pop_front();
        }
        self.points.push_back(p);
    }

    /// Folds in the history samples not seen yet. `now_s` is when the
    /// history was fetched; the newest sample is taken as that second.
    pub fn ingest(&mut self, h: &DishHistory, now_s: i64) {
        let len = h.drop_rate.len() as u64;
        if len == 0 {
            return;
        }
        let first_seq = h.current - len;
        let newest = h.current - 1;
        let start = match self.last_seq {
            // A smaller counter means the dish rebooted.
            Some(last) if last < newest && last + 1 >= first_seq => last + 1,
            Some(last) if last == newest => return,
            _ => first_seq,
        };
        let last_saved = self.points.back().map_or(i64::MIN, |p| p.t);
        for seq in start..=newest {
            let i = (seq - first_seq) as usize;
            let t = now_s - (newest - seq) as i64;
            let minute = t - t.rem_euclid(60);
            if minute <= last_saved {
                continue;
            }
            if self.acc.as_ref().is_some_and(|a| minute > a.minute) {
                self.flush();
            }
            let acc = self.acc.get_or_insert_with(|| Acc { minute, ..Acc::default() });
            acc.n += 1;
            if let Some(l) = h.latency_ms[i] {
                acc.lat_sum += f64::from(l);
                acc.lat_n += 1;
                acc.lat_max = acc.lat_max.max(l);
            }
            acc.drop_sum += f64::from(h.drop_rate[i]);
            acc.dl_sum += f64::from(h.downlink_bps[i]);
            acc.ul_sum += f64::from(h.uplink_bps[i]);
            acc.dl_max = acc.dl_max.max(h.downlink_bps[i]);
            acc.ul_max = acc.ul_max.max(h.uplink_bps[i]);
            if let Some(&pw) = h.power_w.get(i) {
                acc.pw_sum += f64::from(pw);
                acc.pw_n += 1;
            }
        }
        self.last_seq = Some(newest);
    }

    pub fn since(&self, since_s: i64) -> Vec<MinutePoint> {
        let start = self.points.partition_point(|p| p.t < since_s);
        self.points.range(start..).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(current: u64, n: usize) -> DishHistory {
        DishHistory {
            current,
            fetched_ms: 0,
            latency_ms: vec![Some(20.0); n],
            drop_rate: vec![0.0; n],
            downlink_bps: vec![1e6; n],
            uplink_bps: vec![1e5; n],
            power_w: Vec::new(),
            events: Vec::new(),
            log_start_ms: 0,
        }
    }

    #[test]
    fn overlapping_polls_and_reboots_count_each_sample_once() {
        let path = std::env::temp_dir().join(format!("starboard-metrics-{}.jsonl", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut m = MetricsStore::load(path.clone(), 0);
        let t0 = 60 * 16_667; // a minute boundary
        // Each poll returns the last 30 samples; consecutive polls overlap.
        m.ingest(&history(30, 30), t0 + 29);
        m.ingest(&history(40, 30), t0 + 39);
        m.ingest(&history(70, 30), t0 + 69);
        let points = m.since(0);
        assert_eq!(points.len(), 1);
        assert_eq!((points[0].t, points[0].n), (t0, 60));
        // The dish rebooted: its sample counter starts over.
        m.ingest(&history(5, 5), t0 + 200);
        let points = m.since(0);
        assert_eq!(points.len(), 2);
        assert_eq!((points[1].t, points[1].n), (t0 + 60, 10));
        // A restart reloads the file and keeps both points.
        assert_eq!(MetricsStore::load(path.clone(), t0).since(0).len(), 2);
        fs::remove_file(&path).ok();
    }
}
