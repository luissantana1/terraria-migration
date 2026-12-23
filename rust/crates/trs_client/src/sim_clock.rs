//! Step 11b (plan 73): the sim thread's 60 Hz clock, and the input kept until a tick takes it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use terraria_rs::player::{PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_COMMAND_SLOTS};
use terraria_rs::sim::input::{REQ_HOTBAR_LOCK_TOGGLE, REQ_LOADOUT_1, REQ_LOADOUT_2, REQ_LOADOUT_3, REQ_NEXT_LOADOUT, REQ_PREVIOUS_LOADOUT, REQ_QUICK_BUFF};

use crate::host_link::Aim;

/// One tick: vanilla's 60 per second.
pub const PERIOD: Duration = Duration::from_nanos(16_666_667);
/// The most ticks run back to back to catch up; the ticks beyond it are dropped and counted (the game slows down instead).
pub const MAX_CATCH_UP: u32 = 8;
/// A frame that waits for a tick gets it at most this long before its time.
const SLACK: Duration = Duration::from_millis(8);
/// Frames in a row that each got exactly one tick, without being held back, before the clock follows the display.
const LOCK_FRAMES: u32 = 60;
/// How far the clock moves per frame while it follows the display: 0.6% of the rate, so displays from about 59.7 to 60.3 Hz.
const NUDGE: f64 = 0.000_1;
/// Where the clock aims the frame's arrival while it follows: this long before the tick's time.
const LEAD: f64 = 0.002;

/// When the next tick runs. Every method takes the time, so the tests need no sleeping.
///
/// A clock of its own beats against a display of nearly the same rate (59.94 Hz): ticks and frames slide past each other and now and
/// then a frame shows no tick or two. So a waiting frame can pull its tick forward ([`SLACK`]) without changing the average rate, and once frames
/// and ticks run one to one the clock follows the display ([`NUDGE`]).
#[derive(Debug)]
pub struct TickClock {
    due: Instant,
    streak: u32,
    pub dropped: u64,
}

impl TickClock {
    pub fn new(now: Instant) -> Self {
        Self { due: now, streak: 0, dropped: 0 }
    }

    /// When the next tick may run; `waiting`: a frame waits for it.
    pub fn next(&self, waiting: bool) -> Instant {
        if waiting { self.due - SLACK } else { self.due }
    }

    /// A tick starts now.
    pub fn begin(&mut self, now: Instant) {
        let behind = (now.saturating_duration_since(self.due).as_nanos() / PERIOD.as_nanos()) as u32;
        let drop = (behind + 1).saturating_sub(MAX_CATCH_UP);
        self.dropped += u64::from(drop);
        self.due += PERIOD * (1 + drop);
    }

    /// A frame came at `at`, with `new` ticks run that it has not seen (0: it waits for the next one).
    pub fn frame(&mut self, at: Instant, new: u64) {
        let waiting = new == 0;
        // The time of the tick this frame shows: the next one, or the one that already ran.
        let tick = if waiting { self.due } else { self.due - PERIOD };
        let held = waiting && at + SLACK < self.due;
        if new > 1 || held {
            self.streak = 0;
            return;
        }
        self.streak += 1;
        if self.streak > LOCK_FRAMES {
            let late = if at >= tick { (at - tick).as_secs_f64() } else { -(tick - at).as_secs_f64() };
            let move_by = (late + LEAD).clamp(-NUDGE, NUDGE);
            let d = Duration::from_secs_f64(move_by.abs());
            self.due = if move_by >= 0.0 { self.due + d } else { self.due - d };
        }
    }
}

/// The request bits that ask for one action; the others are readings, true for as long as they are sent.
const ONE_SHOT: u32 = REQ_QUICK_BUFF | REQ_LOADOUT_1 | REQ_LOADOUT_2 | REQ_LOADOUT_3 | REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT | REQ_HOTBAR_LOCK_TOGGLE;

/// The input between frames and ticks, whose numbers no longer match. A tick without a new frame repeats what is held, as
/// vanilla's catch-up updates read the same keys again. Several frames before one tick add up: a press stays until a tick has it.
#[derive(Default)]
pub struct InputLatch {
    /// What the next tick gets.
    next: PlayerLocalInput,
    next_aim: Option<Aim>,
    /// The newest frame's, for the ticks after that.
    held: PlayerLocalInput,
    held_aim: Option<Aim>,
    /// The controls the last tick got.
    taken: u32,
    /// `next` holds something new: its pointer and readings stay, so that a click on a window is not taken for one in the world
    /// because the pointer moved on before the tick.
    latched: bool,
    commands: VecDeque<PlayerLocalCommand>,
}

impl InputLatch {
    pub fn push(&mut self, mut input: PlayerLocalInput, aim: Option<Aim>) {
        let commands = { input.commands };
        let n = usize::from(input.command_count).min(PLAYER_LOCAL_COMMAND_SLOTS);
        self.commands.extend(&commands[..n]);
        input.command_count = 0;
        input.commands = Default::default();
        let once = input.requests & ONE_SHOT;
        if self.latched {
            self.next.controls |= input.controls;
            self.next.requests |= once;
        } else {
            self.latched = input.controls & !self.taken != 0 || once != 0 || n > 0;
            self.next = input;
            self.next_aim = aim;
        }
        input.requests &= !ONE_SHOT;
        self.held = input;
        self.held_aim = aim;
    }

    /// The input of a tick. The commands beyond the tick's slots wait for the next one, in order.
    pub fn take(&mut self) -> (PlayerLocalInput, Option<Aim>) {
        let mut out = std::mem::replace(&mut self.next, self.held);
        let aim = std::mem::replace(&mut self.next_aim, self.held_aim);
        let n = self.commands.len().min(PLAYER_LOCAL_COMMAND_SLOTS);
        let mut slots = [PlayerLocalCommand::default(); PLAYER_LOCAL_COMMAND_SLOTS];
        for (slot, c) in slots.iter_mut().zip(self.commands.drain(..n)) {
            *slot = c;
        }
        out.commands = slots;
        out.command_count = n as u8;
        self.taken = out.controls;
        self.latched = false;
        (out, aim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::input::{IN_LEFT, IN_USE_ITEM, REQ_MOUSE_INTERFACE};

    /// Runs frames `interval` apart for `secs` against the clock (ticks and frames take no time). Returns the ticks each frame saw and the clock.
    fn run(interval: f64, secs: f64) -> (Vec<u32>, TickClock) {
        let t0 = Instant::now();
        let mut c = TickClock::new(t0);
        let (mut seen, mut t) = (Vec::new(), t0);
        let end = t0 + Duration::from_secs_f64(secs);
        while t < end {
            // The ticks that ran on their own before the frame.
            let mut n = 0;
            while c.next(false) <= t {
                let at = c.next(false);
                c.begin(at);
                n += 1;
            }
            c.frame(t, u64::from(n));
            let mut shown = t;
            if n == 0 {
                shown = c.next(true).max(t);
                c.begin(shown);
                n = 1;
            }
            seen.push(n);
            // The present: the next multiple of the display's interval after the frame is ready.
            let k = ((shown - t0).as_secs_f64() / interval + 1e-6).floor() + 1.0;
            t = t0 + Duration::from_secs_f64(k * interval);
        }
        (seen, c)
    }

    #[test]
    fn a_display_near_60_hz_gets_one_tick_per_frame() {
        for hz in [59.8, 59.94, 60.0, 60.2] {
            let (seen, c) = run(1.0 / hz, 60.0);
            let odd = seen.iter().skip(300).filter(|n| **n != 1).count();
            assert_eq!(odd, 0, "{hz} Hz");
            assert_eq!(c.dropped, 0);
        }
    }

    /// Frames that come up to 1.5 ms early or late still settle to one tick each.
    #[test]
    fn jitter_does_not_break_the_lock() {
        let t0 = Instant::now();
        let mut c = TickClock::new(t0);
        let mut odd = 0;
        for k in 1..3600u32 {
            let jitter = f64::from(k.wrapping_mul(2_654_435_761) >> 16) / 65536.0 * 0.003;
            let t = t0 + Duration::from_secs_f64(f64::from(k) / 59.94 + jitter);
            let mut n = 0;
            while c.next(false) <= t {
                c.begin(c.next(false));
                n += 1;
            }
            c.frame(t, n);
            if n == 0 {
                c.begin(c.next(true).max(t));
            }
            odd += u32::from(k > 300 && n > 1);
        }
        assert_eq!(odd, 0);
    }

    #[test]
    fn other_displays_keep_60_ticks_a_second() {
        for hz in [24.0, 30.0, 50.0, 75.0, 120.0, 144.0, 240.0] {
            let (seen, c) = run(1.0 / hz, 30.0);
            let rate = f64::from(seen.iter().sum::<u32>()) / 30.0;
            assert!((rate - 60.0).abs() < 0.3, "{hz} Hz: {rate} ticks a second");
            assert_eq!(c.dropped, 0);
        }
    }

    #[test]
    fn a_long_stall_runs_eight_ticks_and_drops_the_rest() {
        let t0 = Instant::now();
        let mut c = TickClock::new(t0);
        // 20 ticks are due at once (0 to 19).
        let now = t0 + PERIOD * 19;
        let mut n = 0;
        while c.next(false) <= now {
            c.begin(now);
            n += 1;
        }
        assert_eq!((n, c.dropped), (8, 12));
        assert_eq!(c.next(false), t0 + PERIOD * 20);
    }

    #[test]
    fn a_hundred_ms_frame_loses_nothing() {
        let (seen, c) = run(0.1, 10.0);
        assert!(seen.iter().skip(1).all(|n| (5..=7).contains(n)));
        assert_eq!(c.dropped, 0);
    }

    fn input(controls: u32, requests: u32) -> PlayerLocalInput {
        PlayerLocalInput { controls, requests, ..Default::default() }
    }

    fn words(l: &mut InputLatch) -> (u32, u32) {
        let (i, _) = l.take();
        (i.controls, i.requests)
    }

    #[test]
    fn a_click_between_two_ticks_is_kept_with_its_pointer_and_readings() {
        let mut l = InputLatch::default();
        let at = |x| Some(Aim { mouse: [x, 0], world: [0.0; 2] });
        l.push(input(IN_LEFT, 0), at(1));
        l.take();
        l.push(input(IN_LEFT, 0), at(2));
        l.push(input(IN_LEFT | IN_USE_ITEM, REQ_MOUSE_INTERFACE), at(3));
        l.push(input(IN_LEFT, 0), at(4));
        let (i, aim) = l.take();
        assert_eq!(({ i.controls }, { i.requests }), (IN_LEFT | IN_USE_ITEM, REQ_MOUSE_INTERFACE));
        assert_eq!(aim, at(3));
        // The click is over; the held key and the newest pointer go on.
        let (i, aim) = l.take();
        assert_eq!(({ i.controls }, { i.requests }), (IN_LEFT, 0));
        assert_eq!(aim, at(4));
    }

    #[test]
    fn a_catch_up_tick_repeats_held_keys_but_no_action() {
        let mut l = InputLatch::default();
        l.push(input(IN_LEFT, REQ_QUICK_BUFF | REQ_MOUSE_INTERFACE), None);
        assert_eq!(words(&mut l), (IN_LEFT, REQ_QUICK_BUFF | REQ_MOUSE_INTERFACE));
        assert_eq!(words(&mut l), (IN_LEFT, REQ_MOUSE_INTERFACE));
        l.push(input(0, 0), None);
        assert_eq!(words(&mut l), (0, 0));
    }

    #[test]
    fn commands_go_out_once_in_order_four_a_tick() {
        let mut l = InputLatch::default();
        for f in 0..2u16 {
            let mut i = PlayerLocalInput { command_count: 3, ..Default::default() };
            let mut c = [PlayerLocalCommand::default(); PLAYER_LOCAL_COMMAND_SLOTS];
            for (k, c) in c.iter_mut().enumerate() {
                c.kind = f * 3 + k as u16 + 1;
            }
            i.commands = c;
            l.push(i, None);
        }
        let kinds = |i: PlayerLocalInput| { i.commands }[..usize::from(i.command_count)].iter().map(|c| c.kind).collect::<Vec<_>>();
        assert_eq!(kinds(l.take().0), [1, 2, 3, 4]);
        assert_eq!(kinds(l.take().0), [5, 6]);
        assert!(kinds(l.take().0).is_empty());
    }
}
