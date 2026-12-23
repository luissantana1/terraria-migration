//! Plan 72, round 9 (choppy movement): who paces the linked client's ticks.
//! Since step 11b play runs on the sim thread's clock (`sim_clock.rs`); this serves the lock-step runs with vsync (`TRS_TICK_CLOCK=0`).
//!
//! One host tick per presented frame. With vsync on a 60 Hz display the vsync alone is the pacer: a software limiter at the same 60 Hz
//! beats against the display's clock (the measured frame time swung 11-23 ms, 25% of frames within 1 ms of the period; without the
//! limiter 90% were within 16-17 ms), so the ticks reach the screen at uneven intervals. A faster display (120 Hz and up) needs the
//! limiter, or the game would run too fast. The probe measures the present interval of the first world frames and decides.

/// What the probe decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// The present interval is about 60 Hz or slower: vsync paces, no software limiter.
    Vsync,
    /// The display is faster than 60 Hz (the present interval is short): the 60 Hz software limiter paces.
    Limiter,
}

/// Frames skipped at the start (the first world frames upload textures and run long), and frames measured.
pub const SKIP: usize = 60;
pub const SAMPLES: usize = 120;

#[derive(Debug, Default)]
pub struct PaceProbe {
    seen: usize,
    dts: Vec<f64>,
    decided: Option<Pace>,
}

impl PaceProbe {
    /// Feeds the milliseconds since the previous world frame; returns the decision once, on the frame it is made.
    pub fn push(&mut self, dt_ms: f64) -> Option<Pace> {
        if self.decided.is_some() {
            return None;
        }
        self.seen += 1;
        if self.seen <= SKIP {
            return None;
        }
        self.dts.push(dt_ms);
        if self.dts.len() < SAMPLES {
            return None;
        }
        let mut s = self.dts.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = s[s.len() / 2];
        // 60 Hz is 16.67 ms; 15 ms separates it from 75 Hz (13.3 ms) and above, and from a slow frame loop (no judgement from that).
        let pace = if median >= 15.0 { Pace::Vsync } else { Pace::Limiter };
        self.decided = Some(pace);
        Some(pace)
    }

    pub fn decided(&self) -> Option<Pace> {
        self.decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(dt: f64) -> Option<Pace> {
        let mut p = PaceProbe::default();
        let mut out = None;
        for i in 0..(SKIP + SAMPLES + 10) {
            let d = if i < SKIP { 300.0 } else { dt };
            if let Some(x) = p.push(d) {
                assert!(out.is_none(), "decided once");
                out = Some(x);
            }
        }
        out
    }

    #[test]
    fn a_60_hz_display_is_paced_by_vsync() {
        assert_eq!(run(16.67), Some(Pace::Vsync));
        assert_eq!(run(16.4), Some(Pace::Vsync));
    }

    #[test]
    fn faster_displays_get_the_limiter() {
        assert_eq!(run(13.3), Some(Pace::Limiter));
        assert_eq!(run(8.33), Some(Pace::Limiter));
        assert_eq!(run(6.9), Some(Pace::Limiter));
    }

    #[test]
    fn the_startup_frames_do_not_count() {
        let mut p = PaceProbe::default();
        for _ in 0..SKIP {
            assert_eq!(p.push(1.0), None);
        }
        assert_eq!(p.decided(), None);
    }
}
