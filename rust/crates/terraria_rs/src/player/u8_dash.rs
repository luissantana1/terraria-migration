//! ABI 32 unit 8 `dash`. **Ported and admitted.**
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_DASH_MOVEMENT (128): `DashMovement()` -- ported
//!
//! Source: pristine Player.cs DashMovement 21207-21714, SolarDashStart 21716-21720 and DoCommonDashHandle 21722-21781
//! (not hooked: ported here as helpers).
//!
//! Phases (`state.phase`):
//! * 0 start: the mount dash type, `dash = dashType`, the reset when there is no dash; then the section phases:
//! * [`P_EOC`] 100 the Shield of Cthulhu bump (`dash == 2 && eocDash > 0`), [`P_SOLAR`] 110 the solar dash hit
//!   (`dash == 3`, local player only), [`P_MOUNT`] 120 the unicorn/basilisk mount dash hit (`dash == 6`, local only).
//!   Each hit scan is one NPC loop ([`P_LOOP_NEXT`] .. [`P_LOOP_IMMUNE_DONE`]) whose mode is 2, 3 or 6; its locals are
//!   in `scratch` (mode, k, the victim rectangle, crit, direction), `extra[0..4]` (the NPC rectangle) and `scratch_f`
//!   (damage, knockback). NPCs the packed NPC table shows inactive, `dontTakeDamage` or friendly are skipped natively;
//!   every other NPC asks [`SVC_NPC_FACTS`] for its live facts (all of them pure: `immune[whoAmI]`, `noTileCollide`,
//!   `CanNPCBeHitByPlayerOrPlayerProjectile`, `CanHit`, `getRect` + `GetMeleeCollisionData` for type 668).
//! * [`P_TAIL`] 200..=205: `dashDelay > 0` countdown, or the running dash (`dashDelay < 0`: StopVanityActions CALL, the
//!   trail dust presentation, the door helper service, the speed clamp).
//! * [`P_START_DASH`] 300..=302: `dashDelay == 0`: DoCommonDashHandle (the `Settings.DashControl` service first), the
//!   start velocity, the two `WorldGen.SolidOrSlopedTile` checks on the native grid, the start burst presentation.
//!
//! Draws: `Main.rand.Next(100)` for the crit of modes 2 and 3 is native. Every dust / gore loop (with its own
//! `Main.rand` draws) is one presentation command run by the C# host, in pristine order.
//!
//! Ids: presentation and service `player_unit_id(8, 0..=999)` = 208000..=208999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit8Dash.cs` (`PresentationUnit8` / `ServiceUnit8`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == PLAYER_ENTRY_DASH_MOVEMENT
}

// Presentation ids.
/// The running dash's dust (pristine 21451-21580): i1 = dash (1, 3, 4, 5: the dust loop; 6: AddLight + the dust loop).
pub const PRES_DASH_TRAIL: i32 = player_unit_id(8, 0);
/// The dash start burst (pristine 21610-21626, 21667-21676, 21689-21701): i1 = dash (1: dust + two gores; 3, 5: dust).
pub const PRES_DASH_START: i32 = player_unit_id(8, 1);

// Service ids.
/// i1 = npc, i2..i5 = the victim rectangle. int_value bits: 1 active, 2 dontTakeDamage, 4 friendly, 8 noTileCollide,
/// 16 CanNPCBeHitByPlayerOrPlayerProjectile, 32 CanHit(npc); ints[0] = immune[whoAmI], ints[1] = aiStyle, ints[2..6] =
/// npcRect (getRect, then GetMeleeCollisionData when type == 668), ints[6] = type; floats[0] = ai[2].
pub const SVC_NPC_FACTS: i32 = player_unit_id(8, 100);
/// `Main.npc[i1].immune[whoAmI] = i2`.
pub const SVC_SET_NPC_IMMUNE: i32 = player_unit_id(8, 101);
/// `ConsumeSolarFlare()` -> bool.
pub const SVC_CONSUME_SOLAR_FLARE: i32 = player_unit_id(8, 102);
/// `ApplyDamageToNPC(Main.npc[i1], i2, f0, i3, i4 crit, null, 0, 608)` (the solar dash: a source projectile id).
pub const SVC_APPLY_DAMAGE_SOLAR: i32 = player_unit_id(8, 103);
/// `Main.projectile[i1].Kill()`.
pub const SVC_KILL_PROJECTILE: i32 = player_unit_id(8, 104);
/// `Settings.DashControl == Settings.DashPreference.AllowDoubleTap` -> bool.
pub const SVC_DASH_CONTROL: i32 = player_unit_id(8, 105);
/// `doorHelper.AllowOpeningDoorsByVelocityAloneForATime(i1)`.
pub const SVC_DOOR_VELOCITY_TIME: i32 = player_unit_id(8, 106);

// Phases.
const P_START: u16 = 0;
pub const P_EOC: u16 = 100;
const P_EOC_AFTER: u16 = 101;
pub const P_SOLAR: u16 = 110;
pub const P_MOUNT: u16 = 120;
pub const P_LOOP_NEXT: u16 = 150;
const P_LOOP_FACTS: u16 = 151;
const P_LOOP_HIT: u16 = 152;
const P_LOOP_CRIT_DONE: u16 = 153;
const P_LOOP_DAMAGE_DONE: u16 = 154;
const P_LOOP_SPAWNED: u16 = 155;
const P_LOOP_LOCAL_DONE: u16 = 156;
const P_LOOP_IMMUNE_DONE: u16 = 157;
pub const P_TAIL: u16 = 200;
const P_TAIL_VANITY_DONE: u16 = 201;
const P_TAIL_DASH5: u16 = 202;
const P_TAIL_DASH6: u16 = 203;
const P_TAIL_DOOR: u16 = 204;
const P_TAIL_DOOR_DONE: u16 = 205;
pub const P_START_DASH: u16 = 300;
const P_START_CONTROL: u16 = 301;
const P_START_BURST_DONE: u16 = 302;

const NPC_FACT_ACTIVE: i32 = 1;
const NPC_FACT_DONT_TAKE_DAMAGE: i32 = 2;
const NPC_FACT_FRIENDLY: i32 = 4;
const NPC_FACT_NO_TILE_COLLIDE: i32 = 8;
const NPC_FACT_CAN_BE_HIT: i32 = 16;
const NPC_FACT_CAN_HIT: i32 = 32;

const MAX_NPCS: i32 = NPC_SLOTS as i32; // Main.maxNPCs

/// `MountID.Sets.CanDash` (pristine ID/MountID.cs 11): mounts 56..=65.
fn mount_can_dash(mount_type: i32) -> bool {
    (56..=65).contains(&mount_type)
}

/// XNA `Rectangle` (the parts this unit uses).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn intersects(&self, o: &Rect) -> bool {
        o.x < self.x.wrapping_add(self.w) && self.x < o.x.wrapping_add(o.w) && o.y < self.y.wrapping_add(self.h) && self.y < o.y.wrapping_add(o.h)
    }
    /// `Rectangle.Intersect(a, b)`.
    pub fn intersect(a: &Rect, b: &Rect) -> Rect {
        if !a.intersects(b) {
            return Rect::default();
        }
        let right = a.x.wrapping_add(a.w).min(b.x.wrapping_add(b.w));
        let left = a.x.max(b.x);
        let top = a.y.max(b.y);
        let bottom = a.y.wrapping_add(a.h).min(b.y.wrapping_add(b.h));
        Rect { x: left, y: top, w: right.wrapping_sub(left), h: bottom.wrapping_sub(top) }
    }
}

/// `new Rectangle((int)((double)position.X + (double)velocity.X * 0.5 - 4.0), (int)(.. Y ..), width + 8, height + 8)`.
fn dash_hitbox(r: &PlayerRecord) -> Rect {
    Rect {
        x: (r.position_x as f64 + r.velocity_x as f64 * 0.5 - 4.0) as i32,
        y: (r.position_y as f64 + r.velocity_y as f64 * 0.5 - 4.0) as i32,
        w: r.width.wrapping_add(8),
        h: r.height.wrapping_add(8),
    }
}

/// The hit loop's locals (they live across yields).
#[derive(Clone, Copy, Debug, Default)]
struct HitLoop {
    mode: i32,
    k: i32,
    victim: Rect,
    crit: bool,
    dir: i32,
    npc_rect: Rect,
    damage: f32,
    knockback: f32,
}

fn load_loop(state: &PlayerState) -> HitLoop {
    let s = state.scratch;
    let e = state.extra;
    let f = state.scratch_f;
    HitLoop {
        mode: s[0],
        k: s[1],
        victim: Rect { x: s[2], y: s[3], w: s[4], h: s[5] },
        crit: s[6] != 0,
        dir: s[7],
        npc_rect: Rect { x: e[0], y: e[1], w: e[2], h: e[3] },
        damage: f[0],
        knockback: f[1],
    }
}

fn store_loop(state: &mut PlayerState, l: &HitLoop) {
    let mut s = state.scratch;
    s[0] = l.mode;
    s[1] = l.k;
    s[2] = l.victim.x;
    s[3] = l.victim.y;
    s[4] = l.victim.w;
    s[5] = l.victim.h;
    s[6] = l.crit as i32;
    s[7] = l.dir;
    state.scratch = s;
    let mut e = state.extra;
    e[0] = l.npc_rect.x;
    e[1] = l.npc_rect.y;
    e[2] = l.npc_rect.w;
    e[3] = l.npc_rect.h;
    state.extra = e;
    let mut f = state.scratch_f;
    f[0] = l.damage;
    f[1] = l.knockback;
    state.scratch_f = f;
}

// The running dash's values (num13..num17) live in scratch_f[2..6] / extra[8].
fn store_tail(state: &mut PlayerState, num13: f32, num14: f32, num15: f32, num16: f32, num17: i32) {
    let mut f = state.scratch_f;
    f[2] = num13;
    f[3] = num14;
    f[4] = num15;
    f[5] = num16;
    state.scratch_f = f;
    let mut e = state.extra;
    e[8] = num17;
    state.extra = e;
}

fn load_tail(state: &PlayerState) -> (f32, f32, f32, f32, i32) {
    let f = state.scratch_f;
    (f[2], f[3], f[4], f[5], { state.extra }[8])
}

/// `GiveImmuneTimeForCollisionAttack(time)` (pristine 20652).
pub fn give_immune_time_for_collision_attack(r: &mut PlayerRecord, time: i32) {
    if r.time_since_last_immune_get <= 20 {
        r.immune_strikes += 1;
    } else {
        r.immune_strikes = 1;
    }
    r.time_since_last_immune_get = 0;
    if r.immune_strikes < 3 && (r.immune == 0 || r.immune_time <= time) {
        r.immune = 1;
        r.immune_no_blink = 1;
        r.immune_time = time;
    }
}

/// `DoCommonDashHandle(out dir, out dashing, dashStartAction)` (pristine 21722); `solar_start` is
/// `SolarDashStart` (pristine 21716) as the start action. `allow_double_tap` is
/// `Settings.DashControl == AllowDoubleTap`.
pub fn do_common_dash_handle(r: &mut PlayerRecord, allow_double_tap: bool, solar_start: bool) -> (i32, bool) {
    let mut dir = 0;
    let mut dashing = false;
    if r.dash_time > 0 {
        r.dash_time -= 1;
    }
    if r.dash_time < 0 {
        r.dash_time += 1;
    }
    let mut num = 0;
    let cced = r.frozen != 0 || r.webbed != 0 || r.stoned != 0;
    if r.control_dash != 0 && !cced && r.release_dash != 0 {
        let num2 = r.direction;
        let num3 = (r.control_right != 0) as i32 - (r.control_left != 0) as i32;
        let mut num4 = num2;
        if num3 == num2.wrapping_neg() {
            num4 = num3;
        }
        num = num4;
    }
    if (r.control_right != 0 && r.release_right != 0 && allow_double_tap) || num == 1 {
        if r.dash_time > 0 || num == 1 {
            dir = 1;
            dashing = true;
            r.dash_time = 0;
            r.time_since_last_dash_started = 0;
            if solar_start {
                solar_dash_start(r);
            }
        } else {
            r.dash_time = 15;
        }
    } else if (r.control_left != 0 && r.release_left != 0 && allow_double_tap) || num == -1 {
        if r.dash_time < 0 || num == -1 {
            dir = -1;
            dashing = true;
            r.dash_time = 0;
            r.time_since_last_dash_started = 0;
            if solar_start {
                solar_dash_start(r);
            }
        } else {
            r.dash_time = -15;
        }
    }
    if dashing && r.control_dash != 0 {
        r.release_dash = 0;
    }
    (dir, dashing)
}

/// `SolarDashStart(dashDirection)` (pristine 21716).
fn solar_dash_start(r: &mut PlayerRecord) {
    r.solar_dashing = 1;
    r.solar_dash_consumed_flare = 0;
}

/// `WorldGen.SolidOrSlopedTile(x, y)` (pristine WorldGen.cs 70760, includePlatforms = false) on the native grid:
/// active, solid, not solid-top, not inactive. A null tile is false.
fn solid_or_sloped_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_tile_solid_block(x, y, true, u16::MAX).map_err(|_| PLAYER_ERR_GRID)
}

/// The two start checks: `(Center + new Vector2(dir * width / 2 + 2, gravDir * (float)(-height) / 2f + gravDir * 2f))`
/// and `(Center + new Vector2(dir * width / 2 + 2, 0f))`, `.ToTileCoordinates()`, either solid or sloped.
fn start_blocked(r: &PlayerRecord, dir: i32) -> Result<bool, i32> {
    let (cx, cy) = r.center();
    let gd = r.grav_dir;
    let ox = (dir.wrapping_mul(r.width) / 2).wrapping_add(2) as f32;
    let oy = gd * (r.height.wrapping_neg() as f32) / 2.0 + gd * 2.0;
    let (x1, y1) = (((cx + ox) as i32) >> 4, ((cy + oy) as i32) >> 4);
    if solid_or_sloped_tile(x1, y1)? {
        return Ok(true);
    }
    let (x2, y2) = (((cx + ox) as i32) >> 4, ((cy + 0.0) as i32) >> 4);
    solid_or_sloped_tile(x2, y2)
}

/// `Math.Sign(float)`; NaN throws in C# (the entry fails and runs managed).
fn cs_sign(v: f32) -> Result<i32, i32> {
    if v.is_nan() {
        Err(PLAYER_ERR_BAD_STATE)
    } else if v > 0.0 {
        Ok(1)
    } else if v < 0.0 {
        Ok(-1)
    } else {
        Ok(0)
    }
}

enum Step {
    /// The command was yielded (`yield_at` set the phase).
    Yield(PlayerCommand),
    /// Continue at once at this phase, no host answer.
    Goto(u16),
    /// The entry is finished.
    Done,
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_DASH_MOVEMENT => dash_movement(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn dash_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut host = host;
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    // An NPC loop walks at most 200 NPCs inline; every other section a handful of steps.
    for _ in 0..1024 {
        let phase = state.phase;
        match step(state, phase, host.take(), ctx, rng)? {
            Step::Yield(c) => return Ok(c),
            Step::Goto(p) => state.phase = p,
            Step::Done => {
                state.phase = u16::MAX;
                return finish(state, done());
            }
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

fn want(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

fn yielded(state: &mut PlayerState, phase: u16, c: PlayerCommand) -> Result<Step, i32> {
    yield_at(state, phase, c).map(Step::Yield)
}

fn step(state: &mut PlayerState, phase: u16, h: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let local = state.record.who_am_i == ctx.input.my_player;
    match phase {
        P_START => {
            if h.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let f = state.facts;
            let r = &mut state.record;
            if f.mount_active() && matches!(f.mount_type, 62 | 63 | 64 | 65) {
                r.dash_type = 6;
            }
            if r.dash_delay == 0 {
                r.dash = r.dash_type;
            }
            if r.dash == 0 {
                r.dash_time = 0;
                r.dash_delay = 0;
            }
            Ok(Step::Goto(P_EOC))
        }
        P_EOC => {
            let r = &mut state.record;
            if r.dash == 2 && r.eoc_dash > 0 {
                if r.eoc_hit < 0 {
                    let l = HitLoop { mode: 2, k: 0, victim: dash_hitbox(r), ..HitLoop::default() };
                    store_loop(state, &l);
                    return Ok(Step::Goto(P_LOOP_NEXT));
                } else if (r.control_left == 0 || !(r.velocity_x < 0.0)) && (r.control_right == 0 || !(r.velocity_x > 0.0)) {
                    r.velocity_x *= 0.95;
                }
            }
            Ok(Step::Goto(P_SOLAR))
        }
        P_EOC_AFTER => {
            let r = &mut state.record;
            if r.eoc_hit >= 0 && r.old_style_parkour == 0 {
                let num4 = if r.velocity_x != 0.0 { cs_sign(r.velocity_x)? } else { r.direction };
                r.velocity_x = (num4.wrapping_neg().wrapping_mul(9)) as f32;
                r.velocity_y = -4.0;
            }
            Ok(Step::Goto(P_SOLAR))
        }
        P_SOLAR => {
            let r = &state.record;
            if r.dash == 3 && r.dash_delay < 0 && local {
                let l = HitLoop { mode: 3, k: 0, victim: dash_hitbox(r), ..HitLoop::default() };
                store_loop(state, &l);
                return Ok(Step::Goto(P_LOOP_NEXT));
            }
            Ok(Step::Goto(P_MOUNT))
        }
        P_MOUNT => {
            let r = &state.record;
            if r.dash == 6 && r.dash_delay < 0 && local {
                let mut victim = dash_hitbox(r);
                let num9 = 60;
                victim.w = victim.w.wrapping_add(num9);
                if r.direction == -1 {
                    victim.x = victim.x.wrapping_sub(num9);
                }
                let l = HitLoop { mode: 6, k: 0, victim, ..HitLoop::default() };
                store_loop(state, &l);
                return Ok(Step::Goto(P_LOOP_NEXT));
            }
            Ok(Step::Goto(P_TAIL))
        }
        P_LOOP_NEXT => {
            if h.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let mut l = load_loop(state);
            // NPCs the packed table shows inactive, dontTakeDamage or friendly fail the pure filter; skip them without a
            // host round trip.
            while l.k < MAX_NPCS {
                let row = ctx.npc(l.k).ok_or(PLAYER_ERR_TABLE)?;
                if row.active != 0 && row.dont_take_damage == 0 && row.friendly == 0 {
                    break;
                }
                l.k += 1;
            }
            store_loop(state, &l);
            if l.k >= MAX_NPCS {
                return Ok(Step::Goto(match l.mode {
                    2 => P_EOC_AFTER,
                    3 => P_MOUNT,
                    6 => P_TAIL,
                    _ => return Err(PLAYER_ERR_BAD_STATE),
                }));
            }
            let mut c = service(SVC_NPC_FACTS);
            c.ints[1] = l.k;
            c.ints[2] = l.victim.x;
            c.ints[3] = l.victim.y;
            c.ints[4] = l.victim.w;
            c.ints[5] = l.victim.h;
            yielded(state, P_LOOP_FACTS, c)
        }
        P_LOOP_FACTS => {
            let h = want(h)?;
            let mut l = load_loop(state);
            let bits = h.int_value;
            let ints = h.ints;
            let ai2 = { h.floats }[0];
            let has = |b: i32| bits & b != 0;
            let immune = ints[0];
            let ai_style = ints[1];
            let skip = !has(NPC_FACT_ACTIVE)
                || has(NPC_FACT_DONT_TAKE_DAMAGE)
                || has(NPC_FACT_FRIENDLY)
                || (l.mode != 2 && immune > 0)
                || (ai_style == 112 && !(ai2 <= 1.0))
                || !has(NPC_FACT_CAN_BE_HIT);
            if skip {
                l.k += 1;
                store_loop(state, &l);
                return Ok(Step::Goto(P_LOOP_NEXT));
            }
            l.npc_rect = Rect { x: ints[2], y: ints[3], w: ints[4], h: ints[5] };
            if !(l.victim.intersects(&l.npc_rect) && (has(NPC_FACT_NO_TILE_COLLIDE) || has(NPC_FACT_CAN_HIT))) {
                l.k += 1;
                store_loop(state, &l);
                return Ok(Step::Goto(P_LOOP_NEXT));
            }
            store_loop(state, &l);
            if l.mode == 3 && state.record.solar_dash_consumed_flare == 0 {
                state.record.solar_dash_consumed_flare = 1;
                return yielded(state, P_LOOP_HIT, service(SVC_CONSUME_SOLAR_FLARE));
            }
            Ok(Step::Goto(P_LOOP_HIT))
        }
        P_LOOP_HIT => {
            // Entered at once or after ConsumeSolarFlare (its bool is unused).
            let mut l = load_loop(state);
            let r = &state.record;
            let (base, kb) = match l.mode {
                2 => (30.0 * r.melee_damage, 9.0f32),
                3 => (150.0 * r.melee_damage, 9.0f32),
                6 => {
                    let flag = state.facts.mount_active() && matches!(state.facts.mount_type, 64 | 65);
                    ((if flag { 150 } else { 32 }) as f32 * r.minion_damage, 6.0f32)
                }
                _ => return Err(PLAYER_ERR_BAD_STATE),
            };
            let mut kb = kb;
            if r.kb_glove != 0 {
                kb *= 2.0;
            }
            if r.kb_buff != 0 {
                kb *= 1.5;
            }
            l.damage = base;
            l.knockback = kb;
            l.crit = false;
            if l.mode == 6 {
                store_loop(state, &l);
                return Ok(Step::Goto(P_LOOP_CRIT_DONE));
            }
            if rng.next_max(100).map_err(|_| PLAYER_ERR_RNG)? < r.melee_crit {
                l.crit = true;
            }
            store_loop(state, &l);
            let hit = Rect::intersect(&l.victim, &l.npc_rect);
            let mut c = call(PLAYER_CALL_TRY_CONSUMING_TIMER_CRIT);
            c.ints[1] = hit.x;
            c.ints[2] = hit.y;
            c.ints[3] = hit.w;
            c.ints[4] = hit.h;
            c.ints[5] = l.crit as i32;
            yielded(state, P_LOOP_CRIT_DONE, c)
        }
        P_LOOP_CRIT_DONE => {
            let mut l = load_loop(state);
            if l.mode != 6 {
                l.crit = want(h)?.bool_value != 0;
            }
            let r = &state.record;
            l.dir = if l.mode == 2 {
                if r.velocity_x != 0.0 { cs_sign(r.velocity_x)? } else { r.direction }
            } else {
                let mut d = r.direction;
                if r.velocity_x < 0.0 {
                    d = -1;
                }
                if r.velocity_x > 0.0 {
                    d = 1;
                }
                d
            };
            store_loop(state, &l);
            if !local {
                return Ok(Step::Goto(P_LOOP_LOCAL_DONE));
            }
            let mut c = if l.mode == 3 {
                service(SVC_APPLY_DAMAGE_SOLAR)
            } else {
                let mut c = call(PLAYER_CALL_APPLY_DAMAGE_TO_NPC);
                c.ints[5] = if l.mode == 2 { 3097 } else { 5665 };
                c
            };
            c.ints[1] = l.k;
            c.ints[2] = l.damage as i32;
            c.ints[3] = l.dir;
            c.ints[4] = l.crit as i32;
            c.floats[0] = l.knockback;
            yielded(state, P_LOOP_DAMAGE_DONE, c)
        }
        P_LOOP_DAMAGE_DONE => {
            want(h)?;
            let l = load_loop(state);
            if l.mode != 3 {
                return Ok(Step::Goto(P_LOOP_LOCAL_DONE));
            }
            // Projectile.NewProjectile(GetProjectileSource_OnHit(nPC2, 2), Center.X, Center.Y, 0f, 0f, 608, (int)num5, 15f,
            // Main.myPlayer).
            let (cx, cy) = state.record.center();
            let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
            c.floats[0] = cx;
            c.floats[1] = cy;
            c.floats[4] = 15.0;
            c.ints[0] = 608;
            c.ints[1] = l.damage as i32;
            c.ints[2] = ctx.input.my_player;
            c.ints[3] = PROJ_SOURCE_ON_HIT_NPC;
            c.ints[4] = l.k;
            c.ints[5] = 2;
            yielded(state, P_LOOP_SPAWNED, c)
        }
        P_LOOP_SPAWNED => {
            let index = want(h)?.int_value;
            let mut c = service(SVC_KILL_PROJECTILE);
            c.ints[1] = index;
            yielded(state, P_LOOP_LOCAL_DONE, c)
        }
        P_LOOP_LOCAL_DONE => {
            let mut l = load_loop(state);
            match l.mode {
                2 => {
                    let r = &mut state.record;
                    r.eoc_dash = 10;
                    r.dash_delay = 30;
                    if r.old_style_parkour != 0 {
                        r.velocity_x = (l.dir.wrapping_neg().wrapping_mul(9)) as f32;
                        r.velocity_y = -4.0;
                    }
                    give_immune_time_for_collision_attack(r, 4);
                    r.eoc_hit = l.k;
                    l.k += 1;
                    store_loop(state, &l);
                    Ok(Step::Goto(P_LOOP_NEXT))
                }
                3 | 6 => {
                    let mut c = service(SVC_SET_NPC_IMMUNE);
                    c.ints[1] = l.k;
                    c.ints[2] = if l.mode == 3 { 6 } else { 20 };
                    yielded(state, P_LOOP_IMMUNE_DONE, c)
                }
                _ => Err(PLAYER_ERR_BAD_STATE),
            }
        }
        P_LOOP_IMMUNE_DONE => {
            want(h)?;
            let mut l = load_loop(state);
            give_immune_time_for_collision_attack(&mut state.record, if l.mode == 3 { 4 } else { 10 });
            l.k += 1;
            store_loop(state, &l);
            Ok(Step::Goto(P_LOOP_NEXT))
        }
        P_TAIL => {
            let f = state.facts;
            let r = &mut state.record;
            if f.mount_active() && !mount_can_dash(f.mount_type) && r.eoc_dash > 0 {
                r.eoc_dash = 0;
            }
            if r.dash_delay > 0 {
                if r.eoc_dash > 0 {
                    r.eoc_dash -= 1;
                }
                if r.eoc_dash == 0 {
                    r.eoc_hit = -1;
                }
                r.dash_delay -= 1;
                Ok(Step::Done)
            } else if r.dash_delay < 0 {
                let mut c = call(PLAYER_CALL_STOP_VANITY_ACTIONS);
                c.ints[1] = 1;
                yielded(state, P_TAIL_VANITY_DONE, c)
            } else {
                Ok(Step::Goto(P_START_DASH))
            }
        }
        P_TAIL_VANITY_DONE => {
            want(h)?;
            let r = &state.record;
            let mut num13 = 12.0f32;
            let mut num14 = 0.992f32;
            let num15 = cs_max_f32(r.acc_run_speed, r.max_run_speed);
            let mut num16 = 0.96f32;
            let mut num17 = 20;
            let dash = r.dash;
            let mut trail = false;
            match dash {
                1 => trail = true,
                2 => {
                    // The dust loop runs 0 times (no draws).
                    num14 = 0.985;
                    num16 = 0.94;
                    num17 = 30;
                }
                3 => {
                    trail = true;
                    num13 = 14.0;
                    num14 = 0.985;
                    num16 = 0.94;
                    num17 = 20;
                }
                4 => {
                    trail = true;
                    num14 = 0.985;
                    num16 = 0.94;
                    num17 = 20;
                }
                _ => {}
            }
            store_tail(state, num13, num14, num15, num16, num17);
            if trail {
                let mut c = presentation(PRES_DASH_TRAIL);
                c.ints[1] = dash;
                return yielded(state, P_TAIL_DASH5, c);
            }
            Ok(Step::Goto(P_TAIL_DASH5))
        }
        P_TAIL_DASH5 => {
            if state.record.dash == 5 {
                let mut c = presentation(PRES_DASH_TRAIL);
                c.ints[1] = 5;
                return yielded(state, P_TAIL_DASH6, c);
            }
            Ok(Step::Goto(P_TAIL_DASH6))
        }
        P_TAIL_DASH6 => {
            let r = &mut state.record;
            if r.dash == 6 {
                if cs_sign(r.velocity_x)? != r.direction || r.dash_type != 6 {
                    r.dash_delay = 30;
                    let (n13, n14, n15, n16, _) = load_tail(state);
                    store_tail(state, n13, n14, n15, n16, 30);
                    let r = &mut state.record;
                    r.velocity_x *= 0.3;
                    r.dash_time = 0;
                } else {
                    let mut c = presentation(PRES_DASH_TRAIL);
                    c.ints[1] = 6;
                    return yielded(state, P_TAIL_DOOR, c);
                }
            }
            Ok(Step::Goto(P_TAIL_DOOR))
        }
        P_TAIL_DOOR => {
            if state.record.dash <= 0 {
                return Ok(Step::Done);
            }
            let (_, _, _, _, num17) = load_tail(state);
            let mut c = service(SVC_DOOR_VELOCITY_TIME);
            c.ints[1] = num17.wrapping_mul(3);
            yielded(state, P_TAIL_DOOR_DONE, c)
        }
        P_TAIL_DOOR_DONE => {
            want(h)?;
            let (num13, num14, num15, num16, num17) = load_tail(state);
            let r = &mut state.record;
            r.vortex_stealth_active = 0;
            if r.velocity_x > num13 || r.velocity_x < -num13 {
                r.velocity_x *= num14;
                return Ok(Step::Done);
            }
            if r.velocity_x > num15 || r.velocity_x < -num15 {
                r.velocity_x *= num16;
                return Ok(Step::Done);
            }
            r.dash_delay = num17;
            if r.velocity_x < 0.0 || (r.velocity_x == 0.0 && r.control_left != 0) {
                r.velocity_x = -num15;
            } else if r.velocity_x > 0.0 || (r.velocity_x == 0.0 && r.control_right != 0) {
                r.velocity_x = num15;
            }
            Ok(Step::Done)
        }
        P_START_DASH => {
            let f = state.facts;
            let r = &state.record;
            if r.dash <= 0 || (f.mount_active() && !mount_can_dash(f.mount_type)) {
                return Ok(Step::Done);
            }
            if !matches!(r.dash, 1 | 2 | 3 | 5 | 6) {
                return Ok(Step::Done);
            }
            yielded(state, P_START_CONTROL, service(SVC_DASH_CONTROL))
        }
        P_START_CONTROL => {
            let allow_double_tap = want(h)?.bool_value != 0;
            let dash = state.record.dash;
            let (dir, dashing) = do_common_dash_handle(&mut state.record, allow_double_tap, dash == 3);
            if !dashing {
                return Ok(Step::Done);
            }
            let r = &mut state.record;
            match dash {
                1 | 5 => r.velocity_x = 16.9 * dir as f32,
                2 => r.velocity_x = 14.5 * dir as f32,
                3 => r.velocity_x = 21.9 * dir as f32,
                6 => {
                    if r.velocity_y == 0.0 {
                        r.velocity_y = -4.0;
                    }
                    r.velocity_x = 16.0 * dir as f32;
                    if r.velocity_y > 0.0 {
                        r.velocity_y /= 2.0;
                    }
                }
                _ => return Err(PLAYER_ERR_BAD_STATE),
            }
            if start_blocked(r, dir)? {
                r.velocity_x /= 2.0;
            }
            r.dash_delay = -1;
            if dash == 2 {
                r.eoc_dash = 15; // its dust loop runs 0 times
            }
            if matches!(dash, 1 | 3 | 5) {
                let mut c = presentation(PRES_DASH_START);
                c.ints[1] = dash;
                return yielded(state, P_START_BURST_DONE, c);
            }
            Ok(Step::Done)
        }
        P_START_BURST_DONE => Ok(Step::Done),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};

    fn host_bool(b: bool) -> PlayerHostResult {
        PlayerHostResult { bool_value: b as u8, int_value: b as i32, ..PlayerHostResult::default() }
    }

    fn run(record: PlayerRecord, facts: PlayerFacts) -> (i32, Box<PlayerState>, PlayerCommand) {
        run_entry(PLAYER_ENTRY_DASH_MOVEMENT, PlayerCommand::default(), record, facts, PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() })
    }

    #[test]
    fn no_dash_resets_and_finishes() {
        let r = PlayerRecord { dash_type: 0, dash_delay: 0, dash_time: 7, ..PlayerRecord::default() };
        let (status, s, c) = run(r, PlayerFacts::default());
        assert_eq!((status, { c.kind }, { s.record.dash }, { s.record.dash_time }), (0, PLAYER_CMD_DONE, 0, 0));
        assert!(admits(PLAYER_ENTRY_DASH_MOVEMENT) && player_admitted(PLAYER_ENTRY_DASH_MOVEMENT));
    }

    #[test]
    fn cooldown_counts_down_and_clears_eoc_hit() {
        let r = PlayerRecord { dash_type: 2, dash: 2, dash_delay: 5, eoc_dash: 1, eoc_hit: 3, velocity_x: 4.0, ..PlayerRecord::default() };
        let (status, s, c) = run(r, PlayerFacts::default());
        // eocDash > 0 and eocHit >= 0: damping, then the countdown.
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ s.record.dash_delay }, { s.record.eoc_dash }, { s.record.eoc_hit }, { s.record.velocity_x }), (4, 0, -1, 4.0 * 0.95));
    }

    #[test]
    fn eoc_scan_over_an_empty_table_yields_nothing() {
        let r = PlayerRecord { dash_type: 2, dash: 2, dash_delay: 5, eoc_dash: 3, eoc_hit: -1, ..PlayerRecord::default() };
        let (status, s, c) = run(r, PlayerFacts::default());
        assert_eq!((status, { c.kind }, { s.record.eoc_dash }, { s.record.dash_delay }), (0, PLAYER_CMD_DONE, 2, 4));
    }

    #[test]
    fn running_dash_clamps_after_vanity_trail_and_door() {
        let r = PlayerRecord { dash_type: 1, dash: 1, dash_delay: -1, velocity_x: 8.0, acc_run_speed: 6.0, max_run_speed: 3.0, height: 42, width: 20, ..PlayerRecord::default() };
        let (status, s, c) = run(r, PlayerFacts::default());
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_STOP_VANITY_ACTIONS, 1));
        let (status, s, c) = resume(&s, PlayerHostResult::default());
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_PRESENTATION, PRES_DASH_TRAIL, 1));
        let (status, s, c) = resume(&s, PlayerHostResult::default());
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, SVC_DOOR_VELOCITY_TIME, 60));
        let (status, s, c) = resume(&s, PlayerHostResult::default());
        // 8 > max(6, 3): slowed by 0.96.
        assert_eq!((status, { c.kind }, { s.record.velocity_x }, { s.record.dash_delay }), (0, PLAYER_CMD_DONE, 8.0 * 0.96, -1));
        // Below the run speed: the dash ends (dashDelay = 20) at the run speed.
        let (_, s, _) = run(PlayerRecord { velocity_x: -2.0, ..r }, PlayerFacts::default());
        let (_, s, _) = resume(&s, PlayerHostResult::default());
        let (_, s, _) = resume(&s, PlayerHostResult::default());
        let (_, s, c) = resume(&s, PlayerHostResult::default());
        assert_eq!(({ c.kind }, { s.record.velocity_x }, { s.record.dash_delay }), (PLAYER_CMD_DONE, -6.0, 20));
    }

    #[test]
    fn double_tap_starts_a_tabi_dash() {
        let _grid = crate::player::tests_grid::grid_tiles(40, 40, |_, y| crate::player::tests_grid::solid_below(y, 30));
        let r = PlayerRecord {
            dash_type: 1,
            dash_time: 5,
            control_right: 1,
            release_right: 1,
            direction: 1,
            grav_dir: 1.0,
            position_x: 160.0,
            position_y: 160.0,
            width: 20,
            height: 42,
            ..PlayerRecord::default()
        };
        let (status, s, c) = run(r, PlayerFacts::default());
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, SVC_DASH_CONTROL));
        let (status, s, c) = resume(&s, host_bool(true));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_PRESENTATION, PRES_DASH_START, 1));
        assert_eq!(({ s.record.velocity_x }, { s.record.dash_delay }, { s.record.dash_time }), (16.9, -1, 0));
        let (status, _, c) = resume(&s, PlayerHostResult::default());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Hotkeys only: the double tap only arms dashTime.
        let (_, s, _) = run(PlayerRecord { dash_time: 0, ..r }, PlayerFacts::default());
        let (_, s, c) = resume(&s, host_bool(true));
        assert_eq!(({ c.kind }, { s.record.dash_time }, { s.record.velocity_x }), (PLAYER_CMD_DONE, 15, 0.0));
        let (_, s, _) = run(r, PlayerFacts::default());
        let (_, s, c) = resume(&s, host_bool(false));
        assert_eq!(({ c.kind }, { s.record.dash_time }, { s.record.velocity_x }), (PLAYER_CMD_DONE, 4, 0.0));
    }

    #[test]
    fn helpers() {
        let a = Rect { x: 0, y: 0, w: 10, h: 10 };
        let b = Rect { x: 5, y: -2, w: 10, h: 4 };
        assert!(a.intersects(&b));
        assert_eq!(Rect::intersect(&a, &b), Rect { x: 5, y: 0, w: 5, h: 2 });
        assert_eq!(Rect::intersect(&a, &Rect { x: 10, y: 0, w: 1, h: 1 }), Rect::default());
        let mut r = PlayerRecord { time_since_last_immune_get: 30, immune_strikes: 5, ..PlayerRecord::default() };
        give_immune_time_for_collision_attack(&mut r, 4);
        assert_eq!(({ r.immune_strikes }, { r.immune }, { r.immune_time }, { r.time_since_last_immune_get }), (1, 1, 4, 0));
        give_immune_time_for_collision_attack(&mut r, 4);
        give_immune_time_for_collision_attack(&mut r, 9);
        assert_eq!(({ r.immune_strikes }, { r.immune_time }), (3, 4));
        // The dash hotkey: facing right, holding left -> dash left.
        let mut r = PlayerRecord { control_dash: 1, release_dash: 1, direction: 1, control_left: 1, ..PlayerRecord::default() };
        assert_eq!(do_common_dash_handle(&mut r, false, true), (-1, true));
        assert_eq!(({ r.release_dash }, { r.solar_dashing }), (0, 1));
    }
}
