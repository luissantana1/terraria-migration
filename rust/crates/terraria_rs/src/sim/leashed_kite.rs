//! Plan 72, 10b-6 part 3: `LeashedKite` (pristine GameContent/LeashedEntities/LeashedKite.cs) natively.
//!
//! The wind, the trail arrays and the kite's own bookkeeping are native. The flight itself belongs to the managed projectile: a
//! dummy `Projectile` runs `KiteLogic`, `HandleMovement` and `GetCollisionParams` (and writes the kite's invisible owner,
//! `Main.player[255]`), so each of those sequences is one host operation: [`op::KITE_STEP`] for the normal tick,
//! [`op::KITE_FAST_FORWARD`] for the settle after a section wakes (`Update(fastForward: true)`) and [`op::KITE_SPAWN_PARAMS`] for
//! the collision box of `Spawn`. `CopyToDummy` and `CopyFromDummy` are the record fields of those operations. The slots, in and out:
//! `i[0]` projectile type, `i[1]` width, `i[2]` height, `i[3]` frame, `i[4]` frameCounter, `i[5]` spriteDirection, `i[6]` the
//! `timeWithoutWind == 0` flag, `i[7]` the trail length (-1 for none yet); `f[0..1]` position, `f[2..3]` velocity, `f[4]` rotation,
//! `f[5]` kiteDistance, `f[6]` localAI[0], `f[7]` localAI[1], `f[8..9]` the anchor's world position, `f[10]` windCurrent,
//! `f[11]` cloudAlpha, `f[12]` timeCounter (already advanced), `f[13]` bobOffset.

use super::leashed::{
    move_towards, v_sub, write_7bit, write_f32, write_packed, Ctx, Entity, V2,
};
use super::leashed::{kind, op};

#[derive(Clone, Debug, Default)]
pub struct Kite {
    pub proj_type: i32,
    pub frame: i32,
    pub frame_counter: i32,
    pub rotation: f32,
    pub sprite_direction: i32,
    pub kite_distance: f32,
    pub wind_target: f32,
    pub wind_current: f32,
    pub time_counter: f32,
    pub cloud_alpha: f32,
    pub time_without_wind: i32,
    pub local_ai0: f32,
    pub local_ai1: f32,
    pub has_trail: bool,
    pub old_pos: Vec<V2>,
    pub old_rot: Vec<f32>,
    pub old_sprite_direction: Vec<i32>,
    pub net_offset: V2,
    pub trail_len: i32,
}

pub fn init(e: &mut Entity) {
    e.k = Kite { sprite_direction: 1, kite_distance: 250.0, ..Default::default() };
}

pub fn ported(k: i32) -> bool {
    k == kind::KITE
}

/// `TEKiteAnchor.CreateLeashedEntity`: `NewInstance`, `SetDefaults(item.shoot)`.
pub fn create(item_type: i32, c: &mut Ctx) -> Option<Entity> {
    c.op(op::KITE_SHOOT, item_type, 0);
    let shoot = c.rec.i[0];
    let mut e = Entity::new(kind::KITE);
    // `SetDefaults(int projType)`: the dummy projectile's defaults, then `Size = _dummy.Size`.
    e.k.proj_type = shoot;
    c.op(op::KITE_DEFAULTS, shoot, 0);
    e.width = c.rec.i[0];
    e.height = c.rec.i[1];
    e.k.trail_len = c.rec.i[2];
    Some(e)
}

/// `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.GetLerpValue(from, to, t, clamped)`.
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped).
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, value, true))
}

/// `Utils.Shift(array, 1)`.
fn shift<T: Copy>(a: &mut [T]) {
    if a.len() <= 1 {
        return;
    }
    let n = a.len();
    a.copy_within(0..n - 1, 1);
}

/// The record fields `CopyToDummy` hands the host.
fn write_dummy_fields(e: &Entity, c: &mut Ctx) {
    let k = &e.k;
    let r = &mut *c.rec;
    r.i[0] = k.proj_type;
    r.i[1] = e.width;
    r.i[2] = e.height;
    r.i[3] = k.frame;
    r.i[4] = k.frame_counter;
    r.i[5] = k.sprite_direction;
    r.i[7] = if k.has_trail { k.old_pos.len() as i32 } else { -1 };
    r.f[0] = e.position.0;
    r.f[1] = e.position.1;
    r.f[2] = e.velocity.0;
    r.f[3] = e.velocity.1;
    r.f[4] = k.rotation;
    r.f[5] = k.kite_distance;
    r.f[6] = k.local_ai0;
    r.f[7] = k.local_ai1;
}

/// `CopyFromDummy`.
fn read_dummy_fields(e: &mut Entity, c: &Ctx) {
    let r = &*c.rec;
    e.k.frame = r.i[3];
    e.k.frame_counter = r.i[4];
    e.position = (r.f[0], r.f[1]);
    e.velocity = (r.f[2], r.f[3]);
    e.k.rotation = r.f[4];
    e.k.sprite_direction = r.i[5];
    e.k.local_ai0 = r.f[6];
    e.k.local_ai1 = r.f[7];
}

/// `LeashedKite.Spawn`.
pub fn spawn(e: &mut Entity, newly_added: bool, c: &mut Ctx) {
    write_dummy_fields(e, c);
    c.op(op::KITE_SPAWN_PARAMS, 0, 0);
    let (col_w, col_h) = (c.rec.i[0] as f32, c.rec.i[1] as f32);
    let resize_anchor = (c.rec.f[0], c.rec.f[1]);
    let off = ((0.5 - resize_anchor.0), (1.0 - resize_anchor.1));
    let center = v_sub(e.anchor_world(), (col_w * off.0, col_h * off.1));
    e.set_center(center);
    e.velocity = if newly_added { (0.0, -5.0) } else { (0.0, 0.0) };
    e.k.rotation = 0.0;
    e.k.wind_target = c.rec.wind_for_visuals;
    e.k.wind_current = e.k.wind_target;
    e.k.cloud_alpha = c.rec.cloud_alpha;
    update(e, !newly_added, c);
}

/// `LeashedKite.Update(fastForward)` (`Update()` is `Update(false)`).
pub fn update(e: &mut Entity, fast_forward: bool, c: &mut Ctx) {
    if !e.k.has_trail {
        let n = e.k.trail_len.max(0) as usize;
        e.k.old_pos = vec![(0.0, 0.0); n];
        e.k.old_rot = vec![0.0; n];
        e.k.old_sprite_direction = vec![0; n];
        e.k.has_trail = true;
    }
    // `NearbySectionsMissing()` is false outside a client.
    let d = v_sub(e.position, e.k.old_pos[0]);
    if fast_forward || d.0 * d.0 + d.1 * d.1 > 256.0 {
        for i in 0..e.k.old_pos.len() {
            e.k.old_pos[i] = e.position;
            e.k.old_rot[i] = e.k.rotation;
            e.k.old_sprite_direction[i] = e.k.sprite_direction;
        }
    }
    if c.rec.net_mode != 1 {
        e.k.wind_target = c.rec.wind_for_visuals;
        e.k.cloud_alpha = c.rec.cloud_alpha;
    }
    c.rec.f[0] = e.position.0;
    c.rec.f[1] = e.position.1;
    c.rec.i[0] = e.width;
    c.rec.i[1] = e.height;
    if c.op(op::IN_PLACE_WITH_WIND, 0, 0) != 0 {
        e.k.wind_current = if fast_forward { e.k.wind_target } else { lerp(e.k.wind_current, e.k.wind_target, 0.05) };
    } else {
        e.k.wind_target = 0.0;
    }
    let flag = e.k.wind_current.abs() >= 0.2;
    e.k.time_without_wind = if !flag { if fast_forward { 3600 } else { e.k.time_without_wind + 1 } } else { 0 };
    e.k.kite_distance = remap(e.k.time_without_wind as f32, 120.0, 420.0, 250.0, 48.0);
    move_kite(e, fast_forward, c);
    e.k.net_offset = move_towards(e.k.net_offset, (0.0, 0.0), 2.0);
}

fn move_kite(e: &mut Entity, fast_forward: bool, c: &mut Ctx) {
    let vector = e.anchor_world();
    e.k.time_counter += 1.0 / 60.0;
    let bob_offset = (vector.0 + vector.1 * 0.92) * 0.0025;
    if fast_forward {
        write_dummy_fields(e, c);
        write_world_fields(e, c, vector, bob_offset);
        c.op(op::KITE_FAST_FORWARD, 0, 0);
        read_dummy_fields(e, c);
        // `for (num4 = oldPos.Length - 1; num4 >= 0; num4--)`: every trail entry takes the dummy's final state.
        for i in (0..e.k.old_pos.len()).rev() {
            e.k.old_pos[i] = e.position;
            e.k.old_rot[i] = e.k.rotation;
            e.k.old_sprite_direction[i] = e.k.sprite_direction;
        }
    } else {
        shift(&mut e.k.old_pos);
        shift(&mut e.k.old_rot);
        shift(&mut e.k.old_sprite_direction);
        // `oldPos[0] = position` etc. (the dummy copy was taken before; the arrays are not read by the flight).
        let (pos, rot, dir) = (e.position, e.k.rotation, e.k.sprite_direction);
        write_dummy_fields(e, c);
        write_world_fields(e, c, vector, bob_offset);
        e.k.old_pos[0] = pos;
        e.k.old_rot[0] = rot;
        e.k.old_sprite_direction[0] = dir;
        c.op(op::KITE_STEP, 0, 0);
        read_dummy_fields(e, c);
    }
}

/// The wind and anchor fields of `KiteFlyingInfo` and the `timeWithoutWind == 0` flag.
fn write_world_fields(e: &Entity, c: &mut Ctx, anchor: V2, bob_offset: f32) {
    let r = &mut *c.rec;
    r.i[6] = (e.k.time_without_wind == 0) as i32;
    r.f[8] = anchor.0;
    r.f[9] = anchor.1;
    r.f[10] = e.k.wind_current;
    r.f[11] = e.k.cloud_alpha;
    r.f[12] = e.k.time_counter;
    r.f[13] = bob_offset;
}

/// `LeashedKite.NetSend`.
pub fn net_send(e: &Entity, full: bool, out: &mut Vec<u8>) {
    if full {
        write_7bit(out, e.k.proj_type);
    }
    write_f32(out, e.position.0);
    write_f32(out, e.position.1);
    write_packed(out, e.velocity);
    // `(byte)((double)(rotation * 256f) / (Math.PI * 2.0))`: truncation, then the low byte (the host's unchecked conversion).
    let v = (e.k.rotation * 256.0) as f64 / (std::f64::consts::PI * 2.0);
    out.push((v as i64) as u8);
    write_f32(out, e.k.wind_target);
    write_f32(out, e.k.cloud_alpha);
    write_f32(out, e.k.time_counter);
}


#[cfg(test)]
mod tests {
    use super::super::leashed::{LeashedHost, LeashedRecord};
    use super::*;

    struct Fake {
        log: Vec<i32>,
        in_wind: bool,
        step_velocity: V2,
    }

    impl LeashedHost for Fake {
        fn op(&mut self, o: i32, _a: i32, _b: i32, r: &mut LeashedRecord) -> i32 {
            self.log.push(o);
            match o {
                op::KITE_SHOOT => {
                    r.i[0] = 771;
                    0
                }
                op::KITE_DEFAULTS => {
                    r.i[0] = 32;
                    r.i[1] = 48;
                    r.i[2] = 8;
                    0
                }
                op::KITE_SPAWN_PARAMS => {
                    r.i[0] = 32;
                    r.i[1] = 34;
                    r.f[0] = 0.75;
                    r.f[1] = 0.75;
                    0
                }
                op::IN_PLACE_WITH_WIND => self.in_wind as i32,
                op::KITE_STEP | op::KITE_FAST_FORWARD => {
                    r.f[2] = self.step_velocity.0;
                    r.f[3] = self.step_velocity.1;
                    r.f[0] += self.step_velocity.0;
                    r.f[1] += self.step_velocity.1;
                    0
                }
                _ => 0,
            }
        }
    }

    fn rec() -> LeashedRecord {
        LeashedRecord { net_mode: 2, max_tiles_x: 4200, max_tiles_y: 1200, wind_for_visuals: 0.4, cloud_alpha: 0.1, ..Default::default() }
    }

    fn kite_at(anchor: (i16, i16)) -> Entity {
        let mut e = Entity::new(kind::KITE);
        e.anchor = anchor;
        e.width = 32;
        e.height = 48;
        e.k.proj_type = 771;
        e.k.trail_len = 8;
        e
    }

    #[test]
    fn creating_a_kite_asks_the_item_then_the_dummy_projectile() {
        let mut h = Fake { log: vec![], in_wind: true, step_velocity: (0.0, 0.0) };
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let e = create(4001, &mut c).unwrap();
        assert_eq!((e.kind, e.k.proj_type, e.width, e.height, e.k.trail_len), (kind::KITE, 771, 32, 48, 8));
        assert_eq!(h.log, vec![op::KITE_SHOOT, op::KITE_DEFAULTS]);
        assert_eq!((e.k.sprite_direction, e.k.kite_distance), (1, 250.0));
    }

    #[test]
    fn a_new_kite_spawns_above_its_anchor_launched_upward_then_updates_once() {
        let mut h = Fake { log: vec![], in_wind: true, step_velocity: (0.5, -0.25) };
        let mut r = rec();
        let mut e = kite_at((100, 50));
        {
            let mut c = Ctx { host: &mut h, rec: &mut r };
            spawn(&mut e, true, &mut c);
        }
        assert_eq!(h.log[0], op::KITE_SPAWN_PARAMS);
        assert_eq!(*h.log.last().unwrap(), op::KITE_STEP);
        // The wind 0.4 is in a windy place: current = target = 0.4 (a lerp of equal values), so the timer stays at 0.
        assert_eq!(e.k.time_without_wind, 0);
        assert_eq!(e.k.kite_distance, 250.0);
        assert_eq!(e.velocity, (0.5, -0.25), "the dummy's velocity came back");
        assert!((e.k.time_counter - 1.0 / 60.0).abs() < 1e-9);
        // Anchor (1608, 808); the box hangs from its bottom: centre = anchor - (32 * (0.5 - 0.75), 34 * (1 - 0.75)) = (1616, 799.5);
        // position = centre - (16, 24) = (1600, 775.5), then the dummy's step adds its velocity (0.5, -0.25).
        assert!((e.position.0 - 1600.5).abs() < 1e-3);
        assert!((e.position.1 - 775.25).abs() < 1e-3);
    }

    #[test]
    fn a_woken_kite_fast_forwards_in_one_host_operation() {
        let mut h = Fake { log: vec![], in_wind: false, step_velocity: (1.0, 0.0) };
        let mut r = rec();
        // A calm world (wind 0.1 is below the 0.2 threshold); vanilla keeps `windCurrent` from the spawn when the place has no
        // wind, so a strong wind outside a windy place keeps the timer at 0.
        r.wind_for_visuals = 0.1;
        let mut e = kite_at((100, 50));
        let mut c = Ctx { host: &mut h, rec: &mut r };
        spawn(&mut e, false, &mut c);
        assert_eq!(h.log.iter().filter(|&&o| o == op::KITE_FAST_FORWARD).count(), 1);
        assert_eq!(h.log.iter().filter(|&&o| o == op::KITE_STEP).count(), 0);
        assert_eq!(e.k.time_without_wind, 3600, "no wind here: the fast-forward timer is full");
        assert_eq!(e.k.kite_distance, 48.0);
        assert_eq!(e.k.wind_target, 0.0);
        assert!(e.k.old_pos.iter().all(|&p| p == e.position), "the whole trail takes the settled position");
    }

    #[test]
    fn the_trail_shifts_one_slot_each_tick() {
        let mut a = [1, 2, 3, 4];
        shift(&mut a);
        assert_eq!(a, [1, 1, 2, 3]);
        let mut one = [9];
        shift(&mut one);
        assert_eq!(one, [9]);
    }

    #[test]
    fn the_remap_runs_from_250_to_48_between_120_and_420_ticks_without_wind() {
        assert_eq!(remap(0.0, 120.0, 420.0, 250.0, 48.0), 250.0);
        assert_eq!(remap(420.0, 120.0, 420.0, 250.0, 48.0), 48.0);
        assert!((remap(270.0, 120.0, 420.0, 250.0, 48.0) - 149.0).abs() < 1e-4);
    }

    #[test]
    fn the_kite_net_payload_has_vanillas_layout() {
        let mut e = kite_at((10, 10));
        e.position = (100.0, 200.0);
        e.velocity = (1.0, -2.0);
        e.k.rotation = std::f32::consts::PI;
        e.k.wind_target = 0.5;
        let mut full = Vec::new();
        net_send(&e, true, &mut full);
        // 7-bit type (771 = 2 bytes), position (8), packed velocity (4), rotation byte, three floats (12).
        assert_eq!(full.len(), 2 + 8 + 4 + 1 + 12);
        assert_eq!(&full[..2], &[0x83, 0x06]);
        assert_eq!(full[14], 128, "pi radians is half a turn");
        let mut part = Vec::new();
        net_send(&e, false, &mut part);
        assert_eq!(part.len(), full.len() - 2);
    }
}
