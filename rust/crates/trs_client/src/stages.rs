//! `TRS_STAGES=1`: how long each part of a frame takes on the main thread (plan 77). Printed when the client ends.

use std::time::Instant;

#[derive(Default)]
pub struct Stages {
    on: bool,
    last: Option<Instant>,
    /// In the order they first came: name, the sum of this frame, every frame's sum, in ms.
    parts: Vec<(&'static str, f64, Vec<f64>)>,
    world: bool,
}

impl Stages {
    pub fn from_env() -> Stages {
        Stages { on: std::env::var("TRS_STAGES").is_ok_and(|v| v == "1"), ..Default::default() }
    }
    /// A new frame. Only frames that drew the world count.
    pub fn frame(&mut self) {
        if !self.on {
            return;
        }
        self.lap("rest of the loop");
        for (_, now, all) in &mut self.parts {
            if self.world {
                all.push(*now);
            }
            *now = 0.0;
        }
        self.world = false;
    }
    pub fn world(&mut self) {
        self.world = true;
    }
    /// What ran since the last call was this.
    pub fn lap(&mut self, what: &'static str) {
        if !self.on {
            return;
        }
        let now = Instant::now();
        let ms = self.last.map_or(0.0, |l| (now - l).as_secs_f64() * 1e3);
        self.last = Some(now);
        match self.parts.iter_mut().find(|p| p.0 == what) {
            Some(p) => p.1 += ms,
            None => self.parts.push((what, ms, vec![])),
        }
    }
    pub fn report(&self) {
        for (what, _, all) in &self.parts {
            line(what, all);
        }
    }
}

/// One line of the report. The first frames load textures and are left out.
pub fn line(what: &str, all: &[f64]) {
    let mut v = all.get(all.len().min(120)..).unwrap_or(&[]).to_vec();
    if v.is_empty() {
        return;
    }
    v.sort_by(f64::total_cmp);
    println!("[STAGE] {what:24} mean {:6.3} p50 {:6.3} p99 {:6.3} max {:7.3} ms over {} frames", v.iter().sum::<f64>() / v.len() as f64, v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1], v.len());
}
