//! `TRS_STAGES=1`: how long each part of a frame takes on the main thread (plan 77). Printed when the client ends.

use std::time::Instant;

#[derive(Default)]
pub struct Stages {
    on: bool,
    last: Option<Instant>,
    /// In the order they first came: name, the sum of this frame, every frame's sum, in ms.
    parts: Vec<(&'static str, f64, Vec<f64>)>,
    world: bool,
    frames: u32,
    /// Up to which sprite of this frame each part goes, for the graphics card's clock.
    pub marks: Vec<(usize, &'static str)>,
    /// Of each part: how many sprites, and how many times the window they cover; and the largest pictures in it.
    covers: std::collections::BTreeMap<&'static str, (f64, f64, u32, std::collections::HashMap<String, f64>)>,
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
        self.marks.clear();
    }
    /// The sprites up to here are this part of the frame.
    pub fn drawn(&mut self, what: &'static str, sprites: usize) {
        if self.on {
            self.marks.push((sprites, what));
        }
    }
    /// How much of the window each part covers, once every 30 frames.
    pub fn covers(&mut self, sprites: &[trs_render::Sprite], view: (f32, f32)) {
        self.frames += 1;
        if !self.on || self.frames % 30 != 0 {
            return;
        }
        let mut from = 0;
        for (to, what) in &self.marks {
            let c = self.covers.entry(what).or_default();
            c.2 += 1;
            for s in &sprites[from..(*to).max(from)] {
                let [x, y, w, h] = s.dst;
                let seen = |at: f32, size: f32, most: f32| ((at + size.abs()).min(most) - at.max(0.0)).max(0.0);
                let part = if s.rot == 0.0 { seen(x, w, view.0) * seen(y, h, view.1) } else { (w * h).abs() } as f64 / (view.0 * view.1) as f64;
                c.0 += 1.0;
                c.1 += part;
                if part > 0.02 {
                    *c.3.entry(format!("{:?} {}x{} pass {:?}", s.texture, w as i32, h as i32, s.shader)).or_default() += part;
                }
            }
            from = (*to).max(from);
        }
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
        for (what, (n, area, frames, large)) in &self.covers {
            let f = *frames as f64;
            let mut l: Vec<_> = large.iter().collect();
            l.sort_by(|a, b| b.1.total_cmp(a.1));
            println!("[COVER] {what:24} {:7.0} sprites, {:6.2} times the window; {}", n / f, area / f, l.iter().take(6).map(|(k, v)| format!("{k}: {:.2}", *v / f)).collect::<Vec<_>>().join(", "));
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
