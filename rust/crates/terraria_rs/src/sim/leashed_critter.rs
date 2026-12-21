//! Plan 72, 10b-6 part 2: `LeashedCritter` (pristine GameContent/LeashedEntities/LeashedCritter.cs) and the Walker, Flyer and
//! Jumper movers, natively. Statement for statement; on a dedicated server (the only mode this runs in) the client branches
//! (`VisualEffects`, the dust of `Recall`, `Draw`) never run. The critter's own random stream is vanilla's `LCG32Random`; every
//! `Main.rand` draw (the spawn seed, the scale of the small classes) goes through the host in vanilla's order. The dummy NPC
//! (`CopyToDummy`, `FindFrame`, `CopyFromDummy`) is one host operation, [`super::leashed::op::FIND_FRAME`].

use super::leashed::{
    in_world, kind, move_towards, tile_to_world, to_tile, v_add, v_len, v_scale, v_sub, write_7bit, write_f32,
    write_packed, Ctx, Entity, V2,
};
use super::leashed::op;

const GRAVITY: f32 = 0.3;
const MAX_FALL_SPEED: f32 = 10.0;
const HOVER_Y_VELOCITY: f32 = 0.0001;
const BUOYANCY: f32 = 0.4;

/// `LCG32Random`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lcg32 {
    pub state: u32,
}

impl Lcg32 {
    pub fn advance(&mut self) {
        self.state = (self.state as i32).wrapping_mul(-1856014347).wrapping_add(1) as u32;
    }

    pub fn next_u(&mut self, max: u32) -> u32 {
        self.advance();
        ((self.state as u64).wrapping_mul(max as u64) >> 32) as u32
    }

    pub fn next(&mut self, max: i32) -> i32 {
        assert!(max >= 0, "maxValue must be positive.");
        self.next_u(max as u32) as i32
    }

    pub fn next_range(&mut self, min: i32, max: i32) -> i32 {
        min + self.next_u(max.wrapping_sub(min) as u32) as i32
    }
}

/// The class constants the constructors set (`strayingRange`, wait times, speeds, jump limits ...).
#[derive(Clone, Copy, Debug, Default)]
pub struct Params {
    pub anchor_style: i32,
    pub straying_x: i32,
    pub straying_y: i32,
    pub is_aquatic: bool,
    pub draw_bubble: bool,
    pub walking_pace: f32,
    pub min_wait_time: i32,
    pub max_wait_time: i32,
    pub max_fly_speed: f32,
    pub acceleration: f32,
    pub brake_duration: i32,
    pub rotation_scalar: f32,
    pub hover_amplitude: f32,
    pub hover_period: f32,
    pub has_ground_bias: bool,
    pub max_jump_width: f32,
    pub min_jump_width: f32,
    pub max_jump_height: f32,
    pub max_jump_duration: f32,
    pub jump_cooldown: i32,
    pub can_stand_on_water: bool,
}

fn walker_params() -> Params {
    Params { draw_bubble: true, walking_pace: 0.8, straying_x: 3, straying_y: 3, ..Default::default() }
}

fn flyer_params() -> Params {
    Params {
        draw_bubble: true,
        anchor_style: 4,
        straying_x: 7,
        straying_y: 7,
        min_wait_time: 60,
        max_wait_time: 300,
        max_fly_speed: 1.0,
        acceleration: 0.2,
        brake_duration: 10,
        ..Default::default()
    }
}

fn jumper_params() -> Params {
    Params {
        draw_bubble: true,
        straying_x: 12,
        straying_y: 12,
        min_wait_time: 180,
        max_wait_time: 300,
        max_jump_width: 112.0,
        min_jump_width: 48.0,
        max_jump_height: 64.0,
        max_jump_duration: 30.0,
        jump_cooldown: 60,
        can_stand_on_water: false,
        ..Default::default()
    }
}

/// The constructor chain of each class.
pub fn params_for(k: i32) -> Params {
    match k {
        kind::WALKER => walker_params(),
        kind::AQUATIC_WALKER => Params { draw_bubble: false, ..walker_params() },
        kind::CRAWLER | kind::SNAIL => Params { anchor_style: 1, walking_pace: 0.4, ..walker_params() },
        kind::TURTLE => Params { anchor_style: 1, walking_pace: 0.4, draw_bubble: false, ..walker_params() },
        kind::RUNNER => Params { anchor_style: 1, walking_pace: 1.5, ..walker_params() },
        kind::FLYER | kind::NORMAL_BUTTERFLY | kind::EMPRESS_BUTTERFLY | kind::HELL_BUTTERFLY | kind::FIREFLY | kind::SHIMMER_FLY => flyer_params(),
        kind::DRAGONFLY => Params { min_wait_time: 10, max_fly_speed: 2.5, acceleration: 0.4, brake_duration: 10, ..flyer_params() },
        kind::CRAWLING_FLY => Params { has_ground_bias: true, ..flyer_params() },
        kind::BIRD => bird_params(),
        kind::WATERFOWL => Params { has_ground_bias: true, ..bird_params() },
        kind::FISH => Params {
            anchor_style: 3,
            min_wait_time: 120,
            max_fly_speed: 0.5,
            acceleration: 0.015,
            hover_amplitude: 4.0,
            hover_period: 0.003,
            is_aquatic: true,
            ..flyer_params()
        },
        kind::FAIRY => Params {
            min_wait_time: 30,
            max_wait_time: 90,
            max_fly_speed: 1.1,
            acceleration: 0.05,
            rotation_scalar: 0.25,
            brake_duration: 30,
            ..flyer_params()
        },
        kind::JUMPER => jumper_params(),
        kind::WATER_STRIDER => Params {
            min_wait_time: 240,
            max_wait_time: 540,
            straying_x: 5,
            straying_y: 12,
            max_jump_width: 32.0,
            min_jump_width: 8.0,
            max_jump_height: 0.0,
            max_jump_duration: 7.0,
            jump_cooldown: 120,
            can_stand_on_water: true,
            draw_bubble: false,
            ..jumper_params()
        },
        _ => panic!("leashed critter class {k} is not ported"),
    }
}

fn bird_params() -> Params {
    Params {
        anchor_style: 2,
        min_wait_time: 120,
        max_wait_time: 420,
        max_fly_speed: 1.2,
        acceleration: 0.1,
        rotation_scalar: 0.25,
        brake_duration: 10,
        hover_amplitude: 3.0,
        hover_period: 0.005,
        ..flyer_params()
    }
}

/// The groups of classes by mover (`WalkerLeashedCritter`, `FlyerLeashedCritter`, `JumperLeashedCritter` and their subclasses).
pub fn is_walker(k: i32) -> bool {
    (kind::WALKER..=kind::RUNNER).contains(&k)
}

pub fn is_flyer(k: i32) -> bool {
    (kind::FLYER..=kind::FAIRY).contains(&k)
}

pub fn is_jumper(k: i32) -> bool {
    matches!(k, kind::JUMPER | kind::WATER_STRIDER)
}

#[derive(Clone, Debug, Default)]
pub struct Critter {
    pub p: Params,
    pub npc_type: i32,
    pub sprite_direction: i32,
    pub frame: (i32, i32, i32, i32),
    pub frame_counter: f64,
    pub rand: Lcg32,
    pub wait_time: i16,
    pub state: u8,
    pub target: (i16, i16),
    pub net_offset: V2,
    pub scale: f32,
    /// `NormalButterflyLeashedCritter.variant` (the item's place style).
    pub variant: u8,
    /// `ShimmerFlyLeashedCritter.oldPositionsLength`.
    pub old_positions_len: u8,
    /// `EmpressButterflyLeashedCritter.fadeAmount` (moves only in `VisualEffects`, so stays 0 on a server).
    pub fade_amount: f32,
}

pub fn init(e: &mut Entity) {
    e.c = Critter { scale: 1.0, ..Default::default() };
    if ported(e.kind) {
        e.c.p = params_for(e.kind);
    }
}

/// Classes whose behaviour is ported in this build.
pub fn ported(k: i32) -> bool {
    (kind::WALKER..=kind::LAST).contains(&k)
}

/// `TECritterAnchor.CreateLeashedEntity`: the prototype's class, `NewInstance`, `SetDefaults(itemType)`.
pub fn create(item_type: i32, c: &mut Ctx) -> Option<Entity> {
    c.op(op::CRITTER_PROTOTYPE, item_type, 0);
    let (k, make_npc, place_style) = (c.rec.i[0], c.rec.i[1], c.rec.i[2]);
    if !ported(k) {
        panic!("leashed critter class {k} is not ported");
    }
    let mut e = Entity::new(k);
    set_defaults(&mut e, make_npc, place_style, c);
    Some(e)
}

/// `LeashedCritter.SetDefaults(Item)` and the subclass overrides that follow it.
fn set_defaults(e: &mut Entity, make_npc: i32, place_style: i32, c: &mut Ctx) {
    e.c.npc_type = make_npc;
    c.op(op::NPC_DEFAULTS, make_npc, 0);
    e.width = c.rec.i[0];
    e.height = c.rec.i[1];
    let old_pos_len = c.rec.i[2];
    // The overrides that follow the base, innermost class first (`FlyLeashedCritter`, then the class itself).
    let k = e.kind;
    if matches!(k, kind::NORMAL_BUTTERFLY | kind::EMPRESS_BUTTERFLY | kind::HELL_BUTTERFLY | kind::FIREFLY | kind::SHIMMER_FLY) {
        // `scale = (float)Main.rand.Next(75, 111) * 0.01f;`
        e.c.scale = c.rand_range(75, 111) as f32 * 0.01;
    }
    match k {
        kind::NORMAL_BUTTERFLY => e.c.variant = place_style as u8,
        kind::SHIMMER_FLY => e.c.old_positions_len = old_pos_len as u8,
        kind::CRAWLING_FLY => e.c.scale = c.rand_float() * 0.2 + 0.7,
        kind::SNAIL => {
            if e.c.npc_type == 359 {
                e.c.scale = c.rand_range(80, 111) as f32 * 0.01;
            }
        }
        _ => {}
    }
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

fn tile16(v: V2) -> (i32, i32) {
    let (x, y) = to_tile(v);
    (x as i16 as i32, y as i16 as i32)
}

fn sign_i(v: i32) -> i32 {
    v.signum()
}

/// `Math.Sign(float)`.
fn sign_f(v: f32) -> i32 {
    assert!(!v.is_nan(), "Math.Sign(NaN)");
    if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 }
}

/// `Math.Min(float, float)` (NaN wins, as in .NET).
fn net_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() { f32::NAN } else if a < b { a } else { b }
}

/// `Math.Max(float, float)`.
fn net_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() { f32::NAN } else if a > b { a } else { b }
}

/// `MathHelper.Clamp`.
fn clamp(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min { min } else { v }
}

/// `LeashedCritter.Spawn`.
pub fn spawn(e: &mut Entity, c: &mut Ctx) {
    e.set_center(e.anchor_world());
    e.c.target = e.anchor;
    e.c.rand = Lcg32 { state: c.rand_any() as u32 };
    let k = e.kind;
    if is_flyer(k) {
        if !c.solid_platform_top_frame(e.anchor.0 as i32, e.anchor.1 as i32 + 1) {
            e.velocity.1 = HOVER_Y_VELOCITY;
        }
        flyer_pick_new_target(e);
    } else if is_jumper(k) {
        jumper_pick_new_target(e, c);
        jumper_set_jump_cooldown(e);
    }
}

/// `LeashedCritter.Update`.
fn base_update(e: &mut Entity) {
    e.c.net_offset = move_towards(e.c.net_offset, (0.0, 0.0), 2.0);
}

pub fn update(e: &mut Entity, c: &mut Ctx) {
    base_update(e);
    let k = e.kind;
    if is_walker(k) {
        walker_update(e, c);
    } else if is_flyer(k) {
        flyer_update(e, c);
    } else if is_jumper(k) {
        jumper_update(e, c);
    }
    // `if (Main.netMode != 2) VisualEffects();` never runs on a dedicated server.
    dummy_find_frame(e, c);
}

/// `LeashedCritter.Recall` on a dedicated server (no dust).
fn recall(e: &mut Entity) {
    e.set_center(v_sub(e.anchor_world(), (0.0, 16.0)));
    e.velocity = (0.0, 0.0);
}

/// `CopyToDummy` (base and the class overrides), `_dummy.FindFrame()`, `CopyFromDummy`.
fn dummy_find_frame(e: &mut Entity, c: &mut Ctx) {
    let center = e.center();
    let size = e.size();
    let pos = v_sub(v_add(center, (0.0, 8.0)), (size.0 / 2.0, size.1));
    let mut rotation = 0.0f32;
    let mut opacity: Option<f32> = None;
    let mut dummy_type = e.c.npc_type;
    let mut wet = false;
    let mut ai2: Option<f32> = None;
    let mut local_ai2: Option<f32> = None;
    let k = e.kind;
    if is_flyer(k) {
        if e.velocity.1 != 0.0 {
            rotation = e.velocity.0 * e.c.p.rotation_scalar;
        }
        match k {
            kind::NORMAL_BUTTERFLY => ai2 = Some(e.c.variant as i32 as f32),
            kind::EMPRESS_BUTTERFLY => {
                ai2 = Some(e.c.fade_amount);
                opacity = Some(get_lerp_value(60.0, 25.0, e.c.fade_amount, true));
            }
            kind::FIREFLY => local_ai2 = Some(0.0), // `lightOn` only changes in VisualEffects
            kind::FISH => wet = true,
            kind::WATERFOWL => {
                if e.velocity.1 != 0.0 {
                    dummy_type += 1;
                }
            }
            _ => {}
        }
    } else if is_walker(k) {
        if e.c.state == 4 {
            opacity = Some(e.c.wait_time as f32 / 20.0);
        }
    } else if is_jumper(k) && e.c.state == 1 {
        opacity = Some(e.c.wait_time as f32 / 20.0);
    }
    let r = &mut *c.rec;
    r.i[0] = dummy_type;
    r.i[1] = e.width;
    r.i[2] = e.height;
    r.i[3] = e.c.frame.0;
    r.i[4] = e.c.frame.1;
    r.i[5] = e.c.frame.2;
    r.i[6] = e.c.frame.3;
    r.i[7] = e.direction;
    r.i[8] = e.c.sprite_direction;
    r.i[9] = wet as i32;
    r.i[10] = ai2.is_some() as i32;
    r.i[11] = local_ai2.is_some() as i32;
    r.i[12] = opacity.is_some() as i32;
    r.f[6] = ai2.unwrap_or(0.0);
    r.f[7] = local_ai2.unwrap_or(0.0);
    r.d[0] = e.c.frame_counter;
    r.f[0] = pos.0;
    r.f[1] = pos.1;
    r.f[2] = e.velocity.0;
    r.f[3] = e.velocity.1;
    r.f[4] = e.c.scale;
    r.f[5] = rotation;
    r.f[8] = opacity.unwrap_or(0.0);
    c.op(op::FIND_FRAME, 0, 0);
    let r = &*c.rec;
    e.c.frame = (r.i[3], r.i[4], r.i[5], r.i[6]);
    e.c.frame_counter = r.d[0];
    e.c.sprite_direction = r.i[8];
}

// ---- Flyer ----

/// `FlyerLeashedCritter.PickNewTarget`.
fn flyer_pick_new_target(e: &mut Entity) {
    let p = e.c.p;
    let num = p.has_ground_bias && e.anchor.1 == e.c.target.1 && e.c.rand.next(4) != 0;
    let x = e.anchor.0 as i32 + e.c.rand.next_range(-p.straying_x, p.straying_x + 1);
    let y = e.anchor.1 as i32 + e.c.rand.next_range(-p.straying_y, 1);
    e.c.target = (x as i16, y as i16);
    if num {
        e.c.target.1 = e.anchor.1;
    }
}

fn flyer_update(e: &mut Entity, c: &mut Ctx) {
    let p = e.c.p;
    e.c.wait_time = e.c.wait_time.wrapping_sub(1);
    if e.c.wait_time <= 0 {
        e.c.wait_time = e.c.rand.next_range(p.min_wait_time, p.max_wait_time + 1) as i16;
        flyer_pick_new_target(e);
    }
    let origin = to_tile(e.center());
    let vector = tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32));
    let vector2 = v_sub(vector, e.center());
    let num = v_len(vector2);
    let mut vector3 = (vector2.0 / num, vector2.1 / num);
    if vector3.0.is_nan() || vector3.1.is_nan() {
        vector3 = (0.0, 0.0);
    }
    e.velocity = v_add(e.velocity, v_scale(vector3, p.acceleration));
    let mut num2 = v_len(e.velocity);
    let val = net_min(1.0, num / (p.brake_duration as f32 * p.max_fly_speed));
    let num3 = p.max_fly_speed * net_max(val, 0.25);
    if num2 > num3 {
        e.velocity = v_scale(e.velocity, num3 / num2);
        num2 = num3;
    }
    let _ = num2;
    let flag = num < p.max_fly_speed;
    let mut flag2 = flag;
    if !flag2 {
        let half = v_scale(e.size(), 0.5);
        let reach = (half.0 * vector3.0, half.1 * vector3.1);
        let destination = to_tile(v_add(v_add(e.center(), reach), e.velocity));
        flag2 = c.solid_platform_top_frame(destination.0, destination.1) || flyer_blocked_by_medium(e, origin, destination, c);
    }
    if flag2 {
        let mut flag3 = false;
        if flag {
            e.set_center(vector);
            flag3 = true;
        }
        e.velocity.0 = 0.0;
        e.velocity.1 = if flag3 && c.solid_platform_top_frame(origin.0, origin.1 + 1) { 0.0 } else { HOVER_Y_VELOCITY };
    } else {
        e.set_center(v_add(e.center(), e.velocity));
        if e.velocity.1 == 0.0 && !c.solid_platform_top_frame(origin.0, origin.1 + 1) {
            e.velocity.1 = HOVER_Y_VELOCITY;
        }
    }
    let num4 = sign_f(e.velocity.0);
    if num4 != 0 && num4 != e.direction {
        e.direction = num4;
        e.c.sprite_direction = -e.direction;
    }
}

fn flyer_blocked_by_medium(e: &Entity, origin: (i32, i32), destination: (i32, i32), c: &mut Ctx) -> bool {
    if origin == destination {
        return false;
    }
    let num = if e.c.p.is_aquatic { 255 } else { 0 };
    let (flag, liquid_amount, liquid_type) = flyer_liquid_boundary(origin, c);
    let flag2 = liquid_type > 0;
    let flag3 = liquid_amount == num;
    if !(((!flag) && (!flag2)) & flag3) {
        return false;
    }
    let (flag4, liquid_amount2, liquid_type2) = flyer_liquid_boundary(destination, c);
    let flag5 = liquid_type2 > 0;
    let flag6 = liquid_amount2 == num;
    !(((!flag4) && (!flag5)) & flag6)
}

struct TileProbe {
    liquid: i32,
    liquid_type: i32,
    nactive: bool,
    solid: bool,
    solid_top: bool,
}

/// `Framing.GetTileSafely(x, y)` through the host.
fn probe(c: &mut Ctx, x: i32, y: i32) -> TileProbe {
    c.op(op::TILE_LIQUID, x, y);
    let r = &*c.rec;
    TileProbe { liquid: r.i[0], liquid_type: r.i[1], nactive: r.i[2] != 0, solid: r.i[3] != 0, solid_top: r.i[4] != 0 }
}

/// `IsLiquidBoundary`: (the result, `liquidAmount`, `liquidType`).
fn flyer_liquid_boundary(coordinates: (i32, i32), c: &mut Ctx) -> (bool, i32, i32) {
    let t = probe(c, coordinates.0, coordinates.1);
    let liquid_amount = t.liquid;
    let liquid_type = if t.liquid > 0 { t.liquid_type } else { -1 };
    if t.nactive && t.solid && !t.solid_top {
        return (false, liquid_amount, liquid_type);
    }
    if liquid_amount > 0 && liquid_amount < 255 {
        return (true, liquid_amount, liquid_type);
    }
    if liquid_amount == 0 {
        let t2 = probe(c, coordinates.0, coordinates.1 + 1);
        if t2.liquid == 255 {
            let r = if t2.nactive && t2.solid { t2.solid_top } else { true };
            return (r, liquid_amount, liquid_type);
        }
        return (false, liquid_amount, liquid_type);
    }
    let t3 = probe(c, coordinates.0, coordinates.1 - 1);
    if t3.liquid == 0 {
        let r = if t3.nactive && t3.solid { t3.solid_top } else { true };
        return (r, liquid_amount, liquid_type);
    }
    (false, liquid_amount, liquid_type)
}

// ---- Walker ----

fn walker_advance_target_position(e: &mut Entity, c: &mut Ctx) -> bool {
    let p = e.c.p;
    let t = (e.c.target.0 as i32, e.c.target.1 as i32);
    let a = (e.anchor.0 as i32, e.anchor.1 as i32);
    if (t.0 - a.0).abs() >= p.straying_x {
        e.direction = sign_i(a.0 - t.0);
    }
    if !in_world(t.0 + e.direction, t.1, c.rec) {
        e.direction *= -1;
    }
    e.c.sprite_direction = e.direction;
    let num = e.c.target.0 as i32 + e.direction;
    let y = e.c.target.1 as i32;
    let flag = !c.solid_top_slope(num, y - 1);
    let flag2 = !c.solid_no_platforms(num, y);
    let flag3 = !c.solid_bottom_slope(num, y + 1);
    let flag4 = c.any_liquid(num, y + 1, -1);
    let flag5 = !c.solid_bottom_slope(num, y + 2);
    let flag6 = flag && !flag2;
    let flag7 = (flag2 & flag3) && !flag4 && !flag5;
    let flag8 = flag2 && !flag3;
    if flag6 {
        e.c.target = (num as i16, (y - 1) as i16);
    } else if flag7 {
        e.c.target = (num as i16, (y + 1) as i16);
    } else {
        if !flag8 {
            return false;
        }
        e.c.target = (num as i16, y as i16);
    }
    true
}

fn walker_update(e: &mut Entity, c: &mut Ctx) {
    let tile_position = tile16(e.center());
    walker_handle_falling(e, tile_position, c);
    e.c.wait_time = e.c.wait_time.wrapping_sub(1);
    if e.c.wait_time <= 0 {
        if e.c.state == 4 {
            recall(e);
        }
        e.c.wait_time = e.c.rand.next_range(60, 61) as i16;
        e.c.state = e.c.rand.next(2) as u8;
    }
    walker_handle_walking(e, c);
    let value = e.c.target.0 as i32 - tile_position.0;
    let num = e.c.target.1 as i32 - tile_position.1;
    if value.abs() == 1 && num.abs() == 1 {
        e.velocity.1 = (num * 2) as f32;
    }
    let max_move = v_len(e.velocity);
    let vector = tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32));
    let moved = move_towards(e.center(), vector, max_move);
    e.set_center(moved);
    if e.center() == vector && e.c.state == 0 {
        e.velocity = (0.0, 0.0);
    }
}

fn walker_handle_falling(e: &mut Entity, tile_position: (i32, i32), c: &mut Ctx) {
    if c.solid_platform_top_frame(tile_position.0, tile_position.1 + 1) {
        e.velocity.1 = 0.0;
        if e.c.state == 3 || e.c.state == 4 {
            e.set_center(tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32)));
        }
        if e.c.state == 3 {
            e.c.state = 0;
            e.c.wait_time = 0;
        }
        return;
    }
    e.velocity.1 += GRAVITY;
    if e.velocity.1 > MAX_FALL_SPEED {
        e.velocity.1 = MAX_FALL_SPEED;
    }
    e.c.target.0 = tile_position.0 as i16;
    e.c.target.1 = (tile_position.1 + 1).min(c.rec.max_tiles_y - 1) as i16;
    if e.c.state != 4 {
        if e.c.target.1 as i32 - e.anchor.1 as i32 > e.c.p.straying_y {
            e.c.state = 4;
            e.c.wait_time = 20;
        } else {
            e.c.state = 3;
        }
    }
}

fn walker_handle_walking(e: &mut Entity, c: &mut Ctx) {
    if e.c.state == 3 || e.c.state == 4 {
        return;
    }
    e.velocity.0 = e.c.p.walking_pace * e.direction as f32;
    let dist = v_len(v_sub(e.center(), tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32))));
    if e.c.state != 0 && !(dist >= 1.0) {
        if e.c.state == 1 {
            e.direction = e.c.rand.next(2) * 2 - 1;
            e.c.state = 2;
        }
        if !walker_advance_target_position(e, c) {
            e.c.wait_time = 30;
            e.c.state = 0;
        }
    }
}

// ---- Jumper ----

fn jumper_set_jump_cooldown(e: &mut Entity) {
    let p = e.c.p;
    e.c.wait_time = e.c.rand.next_range(p.min_wait_time, p.max_wait_time + 1) as i16;
}

fn jumper_update(e: &mut Entity, c: &mut Ctx) {
    e.c.wait_time = e.c.wait_time.wrapping_sub(1);
    if e.c.wait_time <= 0 {
        match e.c.state {
            0 => {
                if !jumper_try_start_jump(e) {
                    jumper_pick_new_target(e, c);
                    jumper_set_jump_cooldown(e);
                }
            }
            1 => {
                recall(e);
                jumper_pick_new_target(e, c);
                jumper_set_jump_cooldown(e);
                e.c.state = 0;
            }
            _ => {}
        }
    }
    let hit_something = jumper_move(e, c);
    if hit_something && e.c.state != 1 {
        jumper_pick_new_target(e, c);
        jumper_set_jump_cooldown(e);
    }
    let target_world = tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32));
    if v_len(v_sub(target_world, e.center())) < 8.0 && jumper_can_stand_on_tile(e, (e.c.target.0 as i32, e.c.target.1 as i32), c) {
        e.set_center(target_world);
        e.velocity = (0.0, 0.0);
        jumper_pick_new_target(e, c);
        jumper_set_jump_cooldown(e);
    }
    e.c.sprite_direction = e.direction;
}

fn jumper_try_start_jump(e: &mut Entity) -> bool {
    let p = e.c.p;
    let vector = v_sub(tile_to_world((e.c.target.0 as i32, e.c.target.1 as i32)), e.center());
    if vector.1 * -1.0 > p.max_jump_height {
        return false;
    }
    let num = net_min(vector.0.abs(), p.max_jump_width);
    if num <= p.min_jump_width {
        return false;
    }
    let num2 = num / p.max_jump_width;
    let num3 = p.max_jump_duration * num2;
    let num4 = vector.1 * num2 / num3 - 0.5 * GRAVITY * num3;
    if !(num4 < GRAVITY * -1.0) {
        return false;
    }
    e.direction = sign_f(vector.0);
    e.velocity.0 = num / num3 * e.direction as f32;
    e.velocity.1 = num4;
    e.c.wait_time = ((num3 + p.jump_cooldown as f32) as i32) as i16;
    true
}

/// `Move(out hitSomething)`.
fn jumper_move(e: &mut Entity, c: &mut Ctx) -> bool {
    let p = e.c.p;
    let point = to_tile(e.center());
    let num = sign_i(e.velocity.0 as i32);
    if num != 0 {
        e.direction = num;
    }
    let num2 = sign_i(e.velocity.1 as i32);
    let size = e.size();
    let vector = ((num as f32 * size.0) * 0.5, (num2 as f32 * size.1) * 0.5);
    let vec = v_add(v_add(e.center(), vector), e.velocity);
    let point2 = to_tile(vec);
    if c.any_liquid(point.0, point.1, 0) {
        e.velocity.1 -= BUOYANCY;
        if e.c.state != 1 {
            e.c.wait_time = p.min_wait_time as i16;
        }
    }
    if !c.solid_platform_top_frame(point2.0, point2.1) {
        jumper_move_no_obstruction(e, point, vec.1, c);
        return false;
    }
    let mut flag = false;
    if num2 != 0 {
        flag = c.solid_platform_top_frame(point.0, point.1 + num2);
    }
    let mut flag2 = false;
    if num != 0 {
        flag2 = c.solid_no_platforms(point.0 + num, point.1);
    }
    if flag {
        e.velocity.1 = 0.0;
    }
    if flag2 {
        e.velocity.0 = 0.0;
    }
    if !flag && !flag2 {
        e.velocity = (0.0, 0.0);
    }
    true
}

fn jumper_move_no_obstruction(e: &mut Entity, current_tile: (i32, i32), next_y: f32, c: &mut Ctx) {
    if e.velocity.1 >= 0.0 && next_y % 16.0 >= 8.0 {
        let tile = (current_tile.0, current_tile.1 + 1);
        if jumper_can_stand_on_tile(e, tile, c) {
            e.set_center(tile_to_world(current_tile));
            // `currentTile.ToWorldCoordinates()` is the Point overload: p * 16 + 8, the same value.
            e.velocity = (0.0, 0.0);
            return;
        }
    }
    e.set_center(v_add(e.center(), e.velocity));
    e.velocity.1 = clamp(e.velocity.1 + GRAVITY, -MAX_FALL_SPEED, MAX_FALL_SPEED);
    if e.c.state != 1 && (current_tile.1 - e.anchor.1 as i32).abs() > e.c.p.straying_y {
        e.c.state = 1;
        e.c.wait_time = 20;
    }
}

/// `JumperLeashedCritter.PickNewTarget`.
fn jumper_pick_new_target(e: &mut Entity, c: &mut Ctx) {
    let p = e.c.p;
    let num = (p.max_jump_width / 16.0) as i32;
    let num2 = (p.min_jump_width / 16.0) as i32;
    let t = e.c.target.0 as i32;
    let ax = e.anchor.0 as i32;
    let num3 = t - (ax - p.straying_x);
    let num4 = ax + p.straying_x - t;
    let flag = num3 >= num2;
    let flag2 = num4 >= num2;
    if flag || flag2 {
        let num5 = if !(flag & flag2) { if !flag { 1 } else { -1 } } else { e.c.rand.next(2) * 2 - 1 };
        let num6 = if num5 < 1 { num3 } else { num4 };
        let num7 = e.c.rand.next_range(1, num6 / num + 1);
        let mut num8 = num6 % num;
        if num8 < num2 {
            num8 = 0;
        }
        let start_x = t + (num7 * num + num8) * num5;
        if let Some(tile) = jumper_reachable_tile(e, start_x, c) {
            e.c.target = (tile.0 as i16, tile.1 as i16);
        }
    }
}

fn jumper_reachable_tile(e: &Entity, start_x: i32, c: &mut Ctx) -> Option<(i32, i32)> {
    let p = e.c.p;
    let ax = e.anchor.0 as i32;
    let ay = e.anchor.1 as i32;
    let num = sign_i(ax - start_x);
    if num == 0 {
        return None;
    }
    let num2 = (ay.min((e.center().1 / 16.0) as i32)) as i16 as i32;
    let mut i = start_x;
    while i != ax {
        let mut tile = (i as i16 as i32, num2);
        if c.solid_platform_top_frame(tile.0, tile.1) || c.any_liquid(tile.0, tile.1, 0) {
            let num3 = p.max_jump_height / 16.0;
            let mut j = 0;
            while (j as f32) < num3 {
                tile.1 = (tile.1 - 1) as i16 as i32;
                if !c.solid_platform_top_frame(tile.0, tile.1) && !c.any_liquid(tile.0, tile.1, 0) {
                    return Some(tile);
                }
                j += 1;
            }
            i += num;
            continue;
        }
        let num4 = ay + p.straying_y;
        tile.1 = (num2 + 1) as i16 as i32;
        while tile.1 < num4 {
            if jumper_can_stand_on_tile(e, tile, c) {
                tile.1 = (tile.1 - 1) as i16 as i32;
                return Some(tile);
            }
            tile.1 = (tile.1 + 1) as i16 as i32;
        }
        i += num;
    }
    None
}

fn jumper_can_stand_on_tile(e: &Entity, tile: (i32, i32), c: &mut Ctx) -> bool {
    if c.solid_platform_top_frame(tile.0, tile.1) {
        return true;
    }
    if e.c.p.can_stand_on_water && c.any_liquid(tile.0, tile.1, 0) {
        return !c.any_liquid(tile.0, tile.1 - 1, 0);
    }
    false
}

// ---- The net module ----

/// `LeashedCritter.NetSend` (and the small classes' additions).
pub fn net_send(e: &Entity, full: bool, out: &mut Vec<u8>) {
    if full {
        write_7bit(out, e.c.npc_type);
        write_f32(out, e.width as f32);
        write_f32(out, e.height as f32);
    }
    write_packed(out, v_sub(e.position, e.anchor_world()));
    out.push((e.direction > 0) as u8);
    out.extend_from_slice(&e.c.rand.state.to_le_bytes());
    out.extend_from_slice(&e.c.wait_time.to_le_bytes());
    out.push(e.c.state);
    out.push((e.c.target.0 as i32 - e.anchor.0 as i32) as i8 as u8);
    out.push((e.c.target.1 as i32 - e.anchor.1 as i32) as i8 as u8);
    match e.kind {
        kind::NORMAL_BUTTERFLY if full => out.push(e.c.variant),
        kind::SHIMMER_FLY if full => out.push(e.c.old_positions_len),
        _ => {}
    }
}


#[cfg(test)]
mod tests {
    use super::super::leashed::{LeashedHost, LeashedRecord};
    use super::*;

    /// A fake host: a floor at row `floor` (solid from there down), scripted `Main.rand`, every op logged.
    struct Fake {
        floor: i32,
        rands: Vec<i32>,
        log: Vec<(i32, i32, i32)>,
        proto: (i32, i32, i32),
        size: (i32, i32),
    }

    impl Fake {
        fn new(floor: i32) -> Self {
            Fake { floor, rands: vec![], log: vec![], proto: (kind::WALKER, 46, 0), size: (14, 12) }
        }
    }

    impl LeashedHost for Fake {
        fn op(&mut self, o: i32, a: i32, b: i32, r: &mut LeashedRecord) -> i32 {
            self.log.push((o, a, b));
            match o {
                op::RAND_ANY | op::RAND_NEXT | op::RAND_RANGE => if self.rands.is_empty() { 0 } else { self.rands.remove(0) },
                op::CRITTER_PROTOTYPE => {
                    r.i[0] = self.proto.0;
                    r.i[1] = self.proto.1;
                    r.i[2] = self.proto.2;
                    0
                }
                op::NPC_DEFAULTS => {
                    r.i[0] = self.size.0;
                    r.i[1] = self.size.1;
                    r.i[2] = 10;
                    0
                }
                op::RAND_FLOAT => {
                    r.f[0] = 0.5;
                    0
                }
                op::SOLID_PLATFORM_TOP_FRAME | op::SOLID_NO_PLATFORMS | op::SOLID_TOP_SLOPE | op::SOLID_BOTTOM_SLOPE => (b >= self.floor) as i32,
                op::ANY_LIQUID => 0,
                _ => 0,
            }
        }
    }

    fn rec() -> LeashedRecord {
        LeashedRecord { net_mode: 2, max_tiles_x: 4200, max_tiles_y: 1200, ..Default::default() }
    }

    fn make(k: i32, anchor: (i16, i16)) -> Entity {
        let mut e = Entity::new(k);
        e.anchor = anchor;
        e.width = 14;
        e.height = 12;
        e
    }

    #[test]
    fn the_lcg_is_vanillas() {
        let mut r = Lcg32 { state: 1 };
        r.advance();
        assert_eq!(r.state, (1i64 * -1856014347 + 1) as i32 as u32);
        let mut r = Lcg32 { state: 0xFFFF_FFFF };
        let v = r.next(10);
        assert!((0..10).contains(&v));
        let mut r = Lcg32 { state: 7 };
        let mut s = r;
        s.advance();
        assert_eq!(r.next_range(5, 5), 5, "an empty range still advances the state");
        assert_eq!(r.state, s.state);
    }

    #[test]
    fn creating_a_critter_asks_the_prototype_then_the_dummy_npc() {
        let mut h = Fake::new(100);
        h.proto = (kind::FLYER, 74, 0);
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let e = create(1234, &mut c).unwrap();
        assert_eq!((e.kind, e.c.npc_type, e.width, e.height), (kind::FLYER, 74, 14, 12));
        assert_eq!(h.log, vec![(op::CRITTER_PROTOTYPE, 1234, 0), (op::NPC_DEFAULTS, 74, 0)]);
    }

    #[test]
    fn spawn_draws_the_seed_before_asking_about_the_floor() {
        let mut h = Fake::new(100);
        h.rands = vec![12345];
        let mut r = rec();
        let mut e = make(kind::FLYER, (50, 99));
        {
            let mut c = Ctx { host: &mut h, rec: &mut r };
            spawn(&mut e, &mut c);
        }
        assert_eq!(h.log[0].0, op::RAND_ANY);
        assert_eq!(h.log[1], (op::SOLID_PLATFORM_TOP_FRAME, 50, 100));
        // The seed advanced three times by PickNewTarget (no ground bias: two draws), so the state moved off the seed.
        assert_ne!(e.c.rand.state, 12345);
        assert_eq!(e.velocity.1, 0.0, "a floor under the anchor: no hover");
        // Center on the anchor tile's middle.
        assert_eq!(e.center(), (50.0 * 16.0 + 8.0, 99.0 * 16.0 + 8.0));
    }

    #[test]
    fn a_flyer_update_picks_a_target_on_its_first_tick_and_moves_toward_it() {
        let mut h = Fake::new(1000);
        h.rands = vec![999];
        let mut r = rec();
        let mut e = make(kind::FLYER, (50, 99));
        {
            let mut c = Ctx { host: &mut h, rec: &mut r };
            spawn(&mut e, &mut c);
            // WaitTime 0 -> -1 <= 0: a new wait time and a new target are drawn from the critter's own stream (no host draw).
            update(&mut e, &mut c);
        }
        assert_eq!(h.log.iter().filter(|x| x.0 == op::RAND_ANY).count(), 1, "only the spawn seed uses Main.rand");
        assert!(e.c.wait_time >= 60 && e.c.wait_time <= 300);
        assert_eq!(h.log.last().unwrap().0, op::FIND_FRAME, "the dummy NPC's FindFrame closes the update");
        assert!(e.velocity.0.abs() <= 1.0 + 1e-6 && e.velocity.1.abs() <= 1.0 + 1e-6);
    }

    #[test]
    fn a_walker_without_ground_falls_then_stands_and_lands() {
        let mut h = Fake::new(103);
        h.rands = vec![5];
        let mut r = rec();
        let mut e = make(kind::WALKER, (50, 100));
        {
            let mut c = Ctx { host: &mut h, rec: &mut r };
            spawn(&mut e, &mut c);
            e.c.wait_time = 100; // a fresh critter would redraw its state on the first tick (WaitTime 0)
            update(&mut e, &mut c);
        }
        // Center y = 100 * 16 + 8 = 1608, tile row 100; the floor starts at row 103: the tile below (101) is empty: falling.
        assert_eq!(e.c.state, 3);
        assert!((e.velocity.1 - 0.3).abs() < 1e-6);
        assert_eq!(e.c.target, (50, 101));
        let mut c = Ctx { host: &mut h, rec: &mut r };
        for _ in 0..40 {
            update(&mut e, &mut c);
        }
        assert_ne!(e.c.state, 3, "the walker landed and went on");
        assert!(e.center().1 <= 103.0 * 16.0);
    }

    #[test]
    fn a_walker_that_falls_past_its_range_is_recalled_to_the_anchor() {
        let mut h = Fake::new(10_000);
        let mut r = rec();
        let mut e = make(kind::WALKER, (50, 100));
        let mut c = Ctx { host: &mut h, rec: &mut r };
        spawn(&mut e, &mut c);
        let mut recalled = false;
        for _ in 0..400 {
            update(&mut e, &mut c);
            if e.center() == (50.0 * 16.0 + 8.0, 100.0 * 16.0 + 8.0 - 16.0) {
                recalled = true;
                break;
            }
        }
        assert!(recalled, "state 4 ran out and Recall put it above the anchor");
    }

    #[test]
    fn a_jumper_jumps_toward_a_far_target_and_cools_down() {
        let mut h = Fake::new(101);
        let mut r = rec();
        let mut e = make(kind::JUMPER, (50, 100));
        let mut c = Ctx { host: &mut h, rec: &mut r };
        spawn(&mut e, &mut c);
        e.c.target = (58, 100);
        e.c.wait_time = 1;
        e.c.rand = Lcg32 { state: 3 };
        update(&mut e, &mut c);
        assert_eq!(e.direction, 1);
        assert!(e.velocity.0 > 0.0 && e.velocity.1 < 0.0, "launched up and to the right");
        assert!(e.c.wait_time > 60, "the jump duration plus the cooldown");
        assert_eq!(e.c.sprite_direction, 1);
    }

    #[test]
    fn a_critter_net_payload_has_vanillas_layout() {
        let mut e = make(kind::WALKER, (50, 100));
        e.c.npc_type = 46;
        e.direction = 1;
        e.c.state = 2;
        e.c.wait_time = 40;
        e.c.target = (52, 99);
        e.c.rand = Lcg32 { state: 0x0102_0304 };
        e.position = e.anchor_world();
        let mut full = Vec::new();
        net_send(&e, true, &mut full);
        // 7-bit npc type (1 byte), size (8), packed position (4), direction (1), rand (4), wait (2), state (1), two offsets (2).
        assert_eq!(full.len(), 1 + 8 + 4 + 1 + 4 + 2 + 1 + 2);
        assert_eq!(full[0], 46);
        let mut part = Vec::new();
        net_send(&e, false, &mut part);
        assert_eq!(part.len(), full.len() - 9);
        assert_eq!(&part[0..4], &[0, 0, 0, 0], "position equals the anchor: a zero packed vector");
        assert_eq!(part[4], 1);
        assert_eq!(&part[5..9], &0x0102_0304u32.to_le_bytes());
        assert_eq!(&part[9..11], &40i16.to_le_bytes());
        assert_eq!(part[11], 2);
        assert_eq!((part[12], part[13]), (2, 255));
    }

    fn created(proto: (i32, i32, i32), rands: Vec<i32>) -> (Entity, Vec<(i32, i32, i32)>) {
        let mut h = Fake::new(100);
        h.proto = proto;
        h.rands = rands;
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let e = create(1, &mut c).unwrap();
        (e, h.log)
    }

    #[test]
    fn the_fly_classes_draw_their_scale_after_the_dummy_npc() {
        let (e, log) = created((kind::NORMAL_BUTTERFLY, 356, 3), vec![100]);
        assert_eq!(log, vec![(op::CRITTER_PROTOTYPE, 1, 0), (op::NPC_DEFAULTS, 356, 0), (op::RAND_RANGE, 75, 111)]);
        assert!((e.c.scale - 1.0).abs() < 1e-6);
        assert_eq!(e.c.variant, 3);
        let (e, log) = created((kind::CRAWLING_FLY, 604, 0), vec![]);
        assert_eq!(log.last().unwrap().0, op::RAND_FLOAT);
        assert!((e.c.scale - 0.8).abs() < 1e-6);
        let (e, log) = created((kind::SNAIL, 359, 0), vec![90]);
        assert_eq!(log.last().unwrap(), &(op::RAND_RANGE, 80, 111));
        assert!((e.c.scale - 0.9).abs() < 1e-6);
        let (_, log) = created((kind::SNAIL, 360, 0), vec![]);
        assert_eq!(log.len(), 2, "only npc 359 draws a scale");
        let (e, _) = created((kind::SHIMMER_FLY, 677, 0), vec![80]);
        assert_eq!(e.c.old_positions_len, 10);
    }

    #[test]
    fn every_class_has_its_constructor_values() {
        for k in kind::WALKER..=kind::LAST {
            assert!(ported(k));
            let _ = params_for(k);
        }
        assert!(params_for(kind::FISH).is_aquatic);
        assert_eq!(params_for(kind::FISH).anchor_style, 3);
        assert!(params_for(kind::WATERFOWL).has_ground_bias);
        assert_eq!(params_for(kind::WATERFOWL).max_fly_speed, 1.2);
        assert_eq!(params_for(kind::RUNNER).walking_pace, 1.5);
        assert_eq!(params_for(kind::TURTLE).walking_pace, 0.4);
        assert!(!params_for(kind::TURTLE).draw_bubble);
        assert!(params_for(kind::WATER_STRIDER).can_stand_on_water);
        assert_eq!(params_for(kind::WATER_STRIDER).straying_x, 5);
        assert_eq!(params_for(kind::WATER_STRIDER).max_jump_height, 0.0);
        assert_eq!(params_for(kind::FAIRY).brake_duration, 30);
        assert_eq!(params_for(kind::DRAGONFLY).min_wait_time, 10);
        assert_eq!(params_for(kind::DRAGONFLY).max_wait_time, 300);
    }

    #[test]
    fn the_variant_and_shimmer_length_ride_on_the_full_sync_only() {
        let mut e = make(kind::NORMAL_BUTTERFLY, (5, 5));
        e.c.variant = 7;
        let (mut full, mut part) = (Vec::new(), Vec::new());
        net_send(&e, true, &mut full);
        net_send(&e, false, &mut part);
        assert_eq!(*full.last().unwrap(), 7);
        assert_eq!(part.len(), 14, "partial: packed 4, bool 1, rand 4, wait 2, state 1, offsets 2");
        let mut s = make(kind::SHIMMER_FLY, (5, 5));
        s.c.old_positions_len = 10;
        let mut full = Vec::new();
        net_send(&s, true, &mut full);
        assert_eq!(*full.last().unwrap(), 10);
    }

    #[test]
    fn a_waterfowl_in_the_air_asks_the_dummy_for_the_next_npc_type() {
        let mut h = Fake::new(1000);
        let mut r = rec();
        let mut e = make(kind::WATERFOWL, (50, 99));
        e.c.p = params_for(kind::WATERFOWL);
        e.c.npc_type = 362;
        e.velocity = (0.0, 0.5);
        let mut c = Ctx { host: &mut h, rec: &mut r };
        dummy_find_frame(&mut e, &mut c);
        // The fake leaves the record as the entity wrote it: the type sent to FindFrame was 363.
        assert_eq!(c.rec.i[0], 363);
        e.velocity = (0.0, 0.0);
        dummy_find_frame(&mut e, &mut c);
        assert_eq!(c.rec.i[0], 362);
    }

    #[test]
    fn the_empress_butterfly_is_opaque_on_a_server_and_the_fish_is_wet() {
        let mut h = Fake::new(1000);
        let mut r = rec();
        let mut e = make(kind::EMPRESS_BUTTERFLY, (50, 99));
        e.c.p = params_for(kind::EMPRESS_BUTTERFLY);
        let mut c = Ctx { host: &mut h, rec: &mut r };
        dummy_find_frame(&mut e, &mut c);
        assert_eq!((c.rec.i[10], c.rec.i[12]), (1, 1));
        assert_eq!(c.rec.f[8], 1.0, "GetLerpValue(60, 25, 0) clamps to 1");
        let mut f = make(kind::FISH, (50, 99));
        f.c.p = params_for(kind::FISH);
        dummy_find_frame(&mut f, &mut c);
        assert_eq!(c.rec.i[9], 1);
    }
}
