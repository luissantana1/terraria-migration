//! The frame cap (PLATFORM_ARCHITECTURE.md §5: 60/120/144/240/none). Sleeps most of the remaining frame time and
//! spins the last stretch, because a sleep on a desktop OS can overshoot by a millisecond or more.

use std::time::{Duration, Instant};

/// Below this much remaining time the limiter spins instead of sleeping.
const SPIN: Duration = Duration::from_micros(1500);

pub struct FrameLimiter {
    period: Option<Duration>,
    next: Option<Instant>,
}

impl FrameLimiter {
    /// `fps` 0 means no cap.
    pub fn new(fps: u32) -> Self {
        Self { period: period(fps), next: None }
    }

    pub fn set_fps(&mut self, fps: u32) {
        self.period = period(fps);
        self.next = None;
    }

    pub fn period(&self) -> Option<Duration> {
        self.period
    }

    /// Waits until the next frame is due. A frame that ran late moves the schedule instead of bursting to catch up.
    pub fn wait(&mut self) {
        let Some(period) = self.period else { return };
        let now = Instant::now();
        let due = match self.next {
            Some(due) if due > now => due,
            _ => {
                self.next = Some(now + period);
                return;
            }
        };
        let rest = due - now;
        if rest > SPIN {
            std::thread::sleep(rest - SPIN);
        }
        while Instant::now() < due {
            std::hint::spin_loop();
        }
        self.next = Some(due + period);
    }
}

fn period(fps: u32) -> Option<Duration> {
    (fps > 0).then(|| Duration::from_secs_f64(1.0 / fps as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_cap_never_waits() {
        let mut l = FrameLimiter::new(0);
        let t = Instant::now();
        for _ in 0..1000 {
            l.wait();
        }
        assert!(t.elapsed() < Duration::from_millis(50));
        assert_eq!(l.period(), None);
    }

    #[test]
    fn cap_holds_the_rate() {
        let mut l = FrameLimiter::new(240);
        l.wait();
        let t = Instant::now();
        for _ in 0..24 {
            l.wait();
        }
        // 24 frames at 240 fps is 100 ms; allow scheduler slack upward only.
        let e = t.elapsed();
        assert!(e >= Duration::from_millis(95), "{e:?}");
        assert!(e < Duration::from_millis(200), "{e:?}");
    }

    #[test]
    fn a_late_frame_does_not_burst() {
        let mut l = FrameLimiter::new(100);
        l.wait();
        std::thread::sleep(Duration::from_millis(50));
        // The late frame resets the schedule: the next wait returns at once, the one after waits a full period.
        let t = Instant::now();
        l.wait();
        assert!(t.elapsed() < Duration::from_millis(3));
        let t = Instant::now();
        l.wait();
        assert!(t.elapsed() >= Duration::from_millis(9));
    }
}
