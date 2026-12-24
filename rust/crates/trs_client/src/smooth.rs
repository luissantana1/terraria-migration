//! Step 11e (plan 73): smooth motion on displays above 60 Hz. Off by default: vanilla shows each tick's positions as they are.
//!
//! The picture runs one tick behind the simulation, and a frame between two ticks shows the entities between their positions of those two
//! ticks. Everything the frame reads (the camera, the layers, the mouse targets) comes from the one moved copy of the
//! snapshot, so they agree with each other. The simulation knows nothing of it.
//!
//! What still steps 60 times a second: animation frames, dust, gore, texts, and the background's own scroll.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use terraria_rs::sim::snapshot::{EntitySnap, Snapshot, SNAP_PLAYER, SNAP_PROJECTILE};

use crate::sim_clock::PERIOD;

/// Turns smooth motion on (`1`) or off (`0`), over the settings file.
pub const ENV_SMOOTH: &str = "TRS_SMOOTH";
/// Its key in `config.json` (not one of vanilla's).
pub const CONFIG_KEY: &str = "SmoothMotion";

/// Ticks come a little early or late (their work takes 2 to 12 ms). A tick is shown up to this much after it came, so the motion keeps an even pace.
const SLACK: Duration = Duration::from_millis(8);
/// The ticks kept: the frame's time lies between two of them.
const KEPT: usize = 4;
/// A move longer than this in one tick is a jump (a teleport, a respawn), not motion.
const JUMP: f32 = 200.0;
/// The same for a projectile: some move several times a tick.
const JUMP_PROJECTILE: f32 = 1000.0;
/// A longer move of an entity whose life or time left went up: another one took its slot.
const JUMP_NEW: f32 = 64.0;
/// A larger turn in one tick is a flip, not a rotation.
const TURN: f32 = 1.0;

/// Whether smooth motion is on: the environment over the settings file, else off.
pub fn from_settings(env: Option<&str>, config: bool) -> bool {
    match env.map(str::trim) {
        Some("1") => true,
        Some("0") => false,
        _ => config,
    }
}

type Key = (u8, i32, i32);

fn key(e: &EntitySnap) -> Key {
    (e.kind, e.index, e.type_)
}

/// Where an entity was at one tick.
#[derive(Clone, Copy, Debug)]
struct Pose {
    pos: [f32; 2],
    rotation: f32,
    gfx: f32,
    life: i32,
}

impl Pose {
    fn of(e: &EntitySnap) -> Self {
        Self { pos: [e.x, e.y], rotation: e.rotation, gfx: e.gfx_offset_y, life: e.life }
    }

    /// The pose at `t` (0 to 1) of the way to `b`; `b` itself after a jump.
    fn toward(&self, b: &Pose, t: f32, kind: u8) -> Pose {
        let d = [b.pos[0] - self.pos[0], b.pos[1] - self.pos[1]];
        let far = d[0].hypot(d[1]);
        let limit = if kind == SNAP_PROJECTILE { JUMP_PROJECTILE } else { JUMP };
        // NaN compares false: such a position is never blended.
        if !(far <= limit) || (b.life > self.life && far > JUMP_NEW) {
            return *b;
        }
        let turn = wrap(b.rotation - self.rotation);
        let rotation = if turn.abs() <= TURN { b.rotation - turn * (1.0 - t) } else { b.rotation };
        Pose { pos: [b.pos[0] - d[0] * (1.0 - t), b.pos[1] - d[1] * (1.0 - t)], rotation, gfx: b.gfx + (self.gfx - b.gfx) * (1.0 - t), life: b.life }
    }
}

/// A world position moved by `d`. Zero stays: vanilla's draws read it as "not set".
fn moved_by(p: [f32; 2], d: [f32; 2]) -> [f32; 2] {
    if p == [0.0; 2] { p } else { [p[0] + d[0], p[1] + d[1]] }
}

/// An angle in -PI..=PI.
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

struct Point {
    seq: u64,
    /// When the tick is on time on the screen's clock.
    at: Instant,
    poses: HashMap<Key, Pose>,
}

/// The last ticks' positions and the moved copy of the newest snapshot.
#[derive(Default)]
pub struct Smoother {
    points: VecDeque<Point>,
    shown: Snapshot,
}

impl Smoother {
    /// The snapshot to draw at `now`. `snap` is the newest tick's (number `seq`), which came at `came`.
    pub fn show(&mut self, snap: &Snapshot, seq: u64, came: Instant, now: Instant) -> &Snapshot {
        if self.points.back().is_none_or(|p| p.seq != seq) {
            self.take(snap, seq, came);
        }
        self.pose(snap, now);
        &self.shown
    }

    /// What the last [`Smoother::show`] returned.
    pub fn shown(&self) -> Option<&Snapshot> {
        (!self.points.is_empty()).then_some(&self.shown)
    }

    fn take(&mut self, snap: &Snapshot, seq: u64, came: Instant) {
        // One period after the last tick; `came` bounds it, so a stall or a slow game is followed at once.
        let at = match self.points.back() {
            Some(p) if seq > p.seq => (p.at + PERIOD * (seq - p.seq).min(60) as u32).clamp(came, came + SLACK),
            _ => {
                self.points.clear();
                came
            }
        };
        if self.points.len() == KEPT {
            self.points.pop_front();
        }
        let mut poses: HashMap<Key, Pose> = snap.entities.iter().map(|e| (key(e), Pose::of(e))).collect();
        // A player's `gfxOffY` is in the player table.
        for p in &snap.players {
            if let Some(pose) = poses.get_mut(&(SNAP_PLAYER, p.index as i32, 0)) {
                pose.gfx = p.gfx_off_y;
            }
        }
        self.points.push_back(Point { seq, at, poses });
        self.shown.clone_from(snap);
    }

    /// Moves the copy's entities to where they are at `now`, one tick behind.
    fn pose(&mut self, snap: &Snapshot, now: Instant) {
        // The two ticks around the time shown, and how far it is between them. Compared as `now` against a tick's time plus a period.
        let due = |p: &Point| p.at + PERIOD;
        let after = self.points.iter().position(|p| due(p) > now);
        let (a, b, t) = match after {
            None => (self.points.len() - 1, self.points.len() - 1, 1.0),
            Some(0) => (0, 0, 1.0),
            Some(i) => {
                let (from, to) = (due(&self.points[i - 1]), due(&self.points[i]));
                (i - 1, i, (now - from).as_secs_f32() / (to - from).as_secs_f32())
            }
        };
        let (a, b) = (&self.points[a].poses, &self.points[b].poses);
        // How far each entity is drawn from its newest position: what belongs to it moves along.
        let mut moved: HashMap<(u8, i32), ([f32; 2], f32)> = HashMap::new();
        for (raw, out) in snap.entities.iter().zip(&mut self.shown.entities) {
            let k = key(raw);
            // Not there yet at that tick: it is drawn where it appeared.
            let Some(to) = b.get(&k) else { continue };
            let p = a.get(&k).map_or(*to, |from| from.toward(to, t, raw.kind));
            let d = [p.pos[0] - raw.x, p.pos[1] - raw.y];
            (out.x, out.y) = (p.pos[0], p.pos[1]);
            (out.prev_x, out.prev_y) = (raw.prev_x + d[0], raw.prev_y + d[1]);
            out.rotation = p.rotation;
            if raw.kind != SNAP_PLAYER {
                out.gfx_offset_y = p.gfx;
            }
            moved.insert((raw.kind, raw.index), (d, p.gfx));
        }
        for (raw, out) in snap.players.iter().zip(&mut self.shown.players) {
            let Some(&(d, gfx)) = moved.get(&(SNAP_PLAYER, raw.index as i32)) else { continue };
            let add = |p: [f32; 2]| moved_by(p, d);
            out.gfx_off_y = gfx;
            out.mounted_center = add(raw.mounted_center);
            out.arm_position = add(raw.arm_position);
            out.position = add(raw.position);
            out.center = add(raw.center);
            out.item_location = add(raw.item_location);
            out.adv_shadow_pos = { raw.adv_shadow_pos }.map(add);
        }
        let mut first = 0;
        for row in &snap.trail_rows {
            let end = (first + row.len.max(0) as usize).min(snap.trail_points.len());
            if let Some(&(d, _)) = moved.get(&(row.kind, row.index)) {
                for (out, raw) in self.shown.trail_points[first..end].iter_mut().zip(&snap.trail_points[first..end]) {
                    [out.x, out.y] = moved_by([raw.x, raw.y], d);
                }
            }
            first = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{PlayerSnap, TrailPoint, TrailRow, SNAP_NPC};

    const NPC: u8 = SNAP_NPC;

    fn at(kind: u8, x: f32) -> Snapshot {
        let e = EntitySnap { kind, index: 3, type_: if kind == SNAP_PLAYER { 0 } else { 5 }, x, y: 50.0, life: 10, ..EntitySnap::default() };
        Snapshot { entities: vec![e], ..Snapshot::default() }
    }

    fn ms(n: f64) -> Duration {
        Duration::from_secs_f64(n / 1000.0)
    }

    /// Feeds ticks 1 and 2 one period apart and returns the smoother, the second snapshot and its time.
    fn two(a: Snapshot, b: Snapshot) -> (Smoother, Snapshot, Instant) {
        let t = Instant::now();
        let mut s = Smoother::default();
        s.show(&a, 1, t, t);
        s.show(&b, 2, t + PERIOD, t + PERIOD);
        (s, b, t + PERIOD)
    }

    #[test]
    fn it_is_off_unless_asked_for() {
        assert!(!from_settings(None, false));
        assert!(from_settings(None, true));
        assert!(from_settings(Some("1"), false));
        assert!(!from_settings(Some("0"), true));
    }

    #[test]
    fn a_frame_between_two_ticks_shows_the_positions_between_them() {
        let (mut s, b, t) = two(at(NPC, 100.0), at(NPC, 106.0));
        let mut x = |d: Duration| s.show(&b, 2, t, t + d).entities[0].x;
        assert!((x(Duration::ZERO) - 100.0).abs() < 0.01);
        assert!((x(PERIOD / 2) - 103.0).abs() < 0.01);
        assert!((x(PERIOD) - 106.0).abs() < 0.01);
        assert_eq!(x(PERIOD * 5), 106.0, "no new tick: it stays, it does not run ahead");
    }

    #[test]
    fn uneven_ticks_still_move_evenly() {
        // Ticks come up to 6 ms late, frames every 7 ms, 6 px a tick: 2.52 px a frame.
        let t = Instant::now();
        let came = |n: u64| t + PERIOD * n as u32 + ms([0.0, 6.0, 1.0, 5.0, 3.0][n as usize % 5]);
        let mut s = Smoother::default();
        let mut last: Option<f32> = None;
        for f in 0..200u32 {
            let now = t + ms(7.0) * f;
            let Some(n) = (0..100).rev().find(|n| came(*n) <= now) else { continue };
            let x = s.show(&at(NPC, 6.0 * n as f32), n + 1, came(n), now).entities[0].x;
            if let Some(l) = last.filter(|_| f > 20) {
                assert!((x - l - 2.52_f32).abs() < 0.05, "frame {f}: {l} to {x}");
            }
            last = Some(x);
        }
    }

    #[test]
    fn a_jump_is_not_drawn_as_motion() {
        let (mut s, b, t) = two(at(NPC, 100.0), at(NPC, 900.0));
        assert_eq!({ s.show(&b, 2, t, t + PERIOD / 2).entities[0].x }, 900.0);
        // The same slot and type with more life: another NPC.
        let mut new = at(NPC, 190.0);
        new.entities[0].life = 20;
        let (mut s, b, t) = two(at(NPC, 100.0), new);
        assert_eq!({ s.show(&b, 2, t, t + PERIOD / 2).entities[0].x }, 190.0);
    }

    #[test]
    fn a_new_entity_is_drawn_where_it_appeared() {
        let (mut s, b, t) = two(Snapshot::default(), at(SNAP_PROJECTILE, 40.0));
        assert_eq!({ s.show(&b, 2, t, t + PERIOD / 2).entities[0].x }, 40.0);
    }

    #[test]
    fn a_rotation_takes_the_short_way_and_a_flip_is_not_a_rotation() {
        let turn = |a: f32, b: f32| {
            let (mut p, mut q) = (at(NPC, 0.0), at(NPC, 0.0));
            (p.entities[0].rotation, q.entities[0].rotation) = (a, b);
            let (mut s, q, t) = two(p, q);
            s.show(&q, 2, t, t + PERIOD / 2).entities[0].rotation
        };
        assert!((turn(0.2, 0.4) - 0.3).abs() < 1e-3);
        assert!((wrap(turn(3.1, -3.1)).abs() - std::f32::consts::PI).abs() < 1e-3);
        assert_eq!(turn(0.0, 3.0), 3.0);
    }

    #[test]
    fn what_belongs_to_a_player_moves_along_and_unset_positions_stay_unset() {
        let make = |x: f32, gfx: f32| {
            let mut s = at(SNAP_PLAYER, x);
            let mut p = PlayerSnap { index: 3, position: [x, 50.0], center: [x + 10.0, 71.0], gfx_off_y: gfx, ..PlayerSnap::default() };
            p.adv_shadow_pos[0] = [x, 50.0];
            s.players = vec![p];
            s.trail_rows = vec![TrailRow { kind: SNAP_PLAYER, index: 3, type_: 0, len: 2 }];
            s.trail_points = vec![TrailPoint { x, y: 50.0, ..TrailPoint::default() }, TrailPoint::default()];
            s
        };
        let (mut s, b, t) = two(make(100.0, 0.0), make(108.0, 16.0));
        let out = s.show(&b, 2, t, t + PERIOD / 2);
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let p = &out.players[0];
        assert!(near(p.position[0], 104.0) && near(p.center[0], 114.0) && near(p.adv_shadow_pos[0][0], 104.0) && near(p.gfx_off_y, 8.0));
        assert_eq!((p.adv_shadow_pos[1], p.item_location), ([0.0; 2], [0.0; 2]));
        assert!(near(out.trail_points[0].x, 104.0));
        assert_eq!((out.trail_points[1].x, out.trail_points[1].y), (0.0, 0.0));
    }
}
