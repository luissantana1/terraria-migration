//! `TRS_GRAB_INPUT`: the frame grabs' input script (plan 72, "10a visual follow-up status", items 12-15). Entries `frame:token`, comma
//! separated; a token takes effect at that loop frame and stays until changed:
//! - `hotbar=N`        select hotbar slot N (0-9), one record (the hotbar key's own up-frame record)
//! - `use=1` / `use=0` hold or release the use-item bit (mouse left, past the interface gate)
//! - `left=1/0`, `right=1/0`, `jump=1/0`  the movement bits
//! - `aim=dx;dy`       the pointer at this offset (world pixels) from the local player's centre
//! The script only feeds the same words and pointer the keyboard and mouse would; the host applies them as any input. Off without the env.
use terraria_rs::sim::input::{IN_JUMP, IN_LEFT, IN_RIGHT, IN_USE_ITEM};

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Hotbar(i32),
    Bit(u32, bool),
    Aim([f32; 2]),
}

/// The parsed script and its running state.
#[derive(Clone, Debug, Default)]
pub struct GrabScript {
    steps: Vec<(u64, Step)>,
    next: usize,
    pub controls: u32,
    pub aim: Option<[f32; 2]>,
}

impl GrabScript {
    pub fn parse(spec: &str) -> Self {
        let mut steps = Vec::new();
        for entry in spec.split(',') {
            let Some((f, tok)) = entry.trim().split_once(':') else { continue };
            let Ok(frame) = f.trim().parse::<u64>() else { continue };
            let Some((k, v)) = tok.trim().split_once('=') else { continue };
            let on = v.trim() == "1";
            let step = match k.trim() {
                "hotbar" => v.trim().parse().ok().map(Step::Hotbar),
                "use" => Some(Step::Bit(IN_USE_ITEM, on)),
                "left" => Some(Step::Bit(IN_LEFT, on)),
                "right" => Some(Step::Bit(IN_RIGHT, on)),
                "jump" => Some(Step::Bit(IN_JUMP, on)),
                "aim" => v.split_once(';').and_then(|(x, y)| Some(Step::Aim([x.trim().parse().ok()?, y.trim().parse().ok()?]))),
                _ => None,
            };
            if let Some(s) = step {
                steps.push((frame, s));
            }
        }
        steps.sort_by_key(|s| s.0);
        GrabScript { steps, ..Default::default() }
    }

    pub fn from_env() -> Option<Self> {
        let s = std::env::var("TRS_GRAB_INPUT").ok().filter(|s| !s.is_empty())?;
        Some(Self::parse(&s))
    }

    /// Runs the steps due at `frame`; returns the hotbar slot selected at this frame, if any.
    pub fn step(&mut self, frame: u64) -> Option<i32> {
        let mut hotbar = None;
        while self.next < self.steps.len() && self.steps[self.next].0 <= frame {
            match &self.steps[self.next].1 {
                Step::Hotbar(n) => hotbar = Some(*n),
                Step::Bit(bit, on) => {
                    if *on {
                        self.controls |= bit;
                    } else {
                        self.controls &= !bit;
                    }
                }
                Step::Aim(d) => self.aim = Some(*d),
            }
            self.next += 1;
        }
        hotbar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_apply_at_their_frame_and_stay() {
        let mut s = GrabScript::parse("10:hotbar=1,20:use=1,20:aim=30;-5,40:use=0");
        assert_eq!(s.step(9), None);
        assert_eq!(s.step(10), Some(1));
        assert_eq!(s.controls, 0);
        s.step(25);
        assert_eq!(s.controls, IN_USE_ITEM);
        assert_eq!(s.aim, Some([30.0, -5.0]));
        s.step(40);
        assert_eq!(s.controls, 0);
    }

    #[test]
    fn bad_entries_are_skipped() {
        let s = GrabScript::parse("x:use=1,5:bogus=1,7:aim=1,9:left=1");
        assert_eq!(s.steps.len(), 1);
    }
}
