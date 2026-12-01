//! ABI 35 unit 42 `onhit_contact`: `OnHit` (672), `CollideWithNPCs` (673), `ApplyDamageToNPC` in both overloads (674, 675),
//! `GiveImmuneTimeForCollisionAttack` (676) and `CanNPCBeHitByPlayerOrPlayerProjectile` (677) are **ported** (native record and
//! control flow; the managed statements as CALLs 827..839 and the entry CALLs 1000 + entry).
//!
//! Pristine: OnHit 6912-7033, CollideWithNPCs 20534-20567, ApplyDamageToNPC (6 args) 20595-20650, the 8-argument overload
//! 20590-20593 (a delegation), GiveImmuneTimeForCollisionAttack 20652-20669, CanNPCBeHitByPlayerOrPlayerProjectile 20671-20687.
//!
//! Args: OnHit ints[0] the victim handle (an Entity argument, PlayerArgs.Obj), floats[0..=1] x, y. CollideWithNPCs ints[0..=3]
//! the rectangle, floats[0] Damage, floats[1] Knockback, ints[4] NPCImmuneTime, ints[5] PlayerImmuneTime, ints[6] sourceItemId.
//! ApplyDamageToNPC (8): ints[0] npc, [1] damage, [2] direction, [3] crit, [4] identifier handle (-1 null), [5] sourceItemId,
//! [6] sourceProjectileId; floats[0] knockback. ApplyDamageToNPC (6): ints[0] npc, [1] damage, [2] direction, [3] crit,
//! [4] sourceItemId, [5] sourceProjectileId, [6] identifier handle. CanNPCBeHit: ints[0] npc, ints[1] projectile (-1 null).
//!
//! The NPC's `immune[whoAmI]` is read live (CALL 833 once per CollideWithNPCs: the loop breaks at the first hit, so the
//! snapshot is exact). OnHit's victim is a handle: CALL 827 reads its kind, index, type, Center and velocity.

use super::buffs;
use super::*;

/// Admitted: every entry of the unit.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        && matches!(
            entry,
            PLAYER_ENTRY_ON_HIT
                | PLAYER_ENTRY_COLLIDE_WITH_NPCS
                | PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC_BY_IDENTIFIER
                | PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC
                | PLAYER_ENTRY_GIVE_IMMUNE_TIME_FOR_COLLISION_ATTACK
                | PLAYER_ENTRY_CAN_NPC_BE_HIT_BY_PLAYER_OR_PROJECTILE
        )
}

/// `NPCID.Sets.CountsAsCritter` (NPCID.cs 4829).
const COUNTS_AS_CRITTER: &[i32] = &[
    46, 303, 337, 540, 443, 74, 297, 298, 442, 611, 689, 377, 446, 612, 613, 356, 444, 595, 596, 597, 598, 599, 600, 601, 604, 605,
    357, 448, 374, 484, 355, 358, 606, 359, 360, 485, 486, 487, 148, 149, 55, 230, 592, 593, 299, 538, 539, 300, 447, 361, 445,
    362, 363, 364, 365, 367, 366, 583, 584, 585, 602, 603, 607, 608, 609, 610, 616, 617, 625, 626, 627, 615, 639, 640, 641, 642,
    643, 644, 645, 646, 647, 648, 649, 650, 651, 652, 653, 654, 655, 661, 669, 671, 672, 673, 674, 675, 677, 687, 688,
];

/// `NPCID.Sets.CritterThatCanTurnOnPlayers` (NPCID.cs 4781).
const CRITTER_THAT_CAN_TURN_ON_PLAYERS: [i32; 10] = [645, 639, 644, 642, 643, 641, 640, 299, 539, 538];

/// The projectile facts of CanNPCBeHit (CALL 838).
#[derive(Clone, Copy, Default)]
struct ProjInfo {
    trap: bool,
    minion: bool,
    sentry: bool,
    shot: bool,
}

/// `Player.CanNPCBeHitByPlayerOrPlayerProjectile` (pristine 20671-20687).
fn can_npc_be_hit(r: &PlayerRecord, npc_type: i32, ai_style: i32, proj: Option<ProjInfo>) -> bool {
    let mut flag = r.dont_hurt_critters != 0 || proj.is_some_and(|p| p.minion || p.sentry || p.shot);
    if proj.is_some_and(|p| p.trap) {
        flag = false;
    }
    // IsCritterThatIsHostileToPlayers: CritterThatCanTurnOnPlayers[type] && aiStyle == 3.
    if npc_type >= 0 && CRITTER_THAT_CAN_TURN_ON_PLAYERS.contains(&npc_type) && ai_style == 3 {
        flag = false;
    }
    !(COUNTS_AS_CRITTER.contains(&npc_type) && flag)
}

/// `GiveImmuneTimeForCollisionAttack(time)` (pristine 20652).
fn give_immune_time(r: &mut PlayerRecord, time: i32) {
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

/// `NPC.checkArmorPenetration(armorPenetration, 0f)` (NPC.cs 82137) with the NPC's flags (1 ichor, 2 brokenArmor, 4
/// betsysCurse) and defense.
fn check_armor_penetration(ap: i32, defense: i32, flags: i32) -> i32 {
    let mut ap = ap;
    if flags & 1 != 0 {
        ap += 15;
    }
    if flags & 2 != 0 {
        ap += 20;
    }
    if flags & 4 != 0 {
        ap += 40;
    }
    ap += (defense as f32 * 0f32) as i32;
    if ap <= 0 || defense <= 0 {
        return 0;
    }
    if ap > defense {
        return defense / 2;
    }
    ap / 2
}

/// `Vector2.Length` (FNA: the float square sum, double square root, cast to float).
fn vlen(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.Normalize` (FNA: multiply by 1 / length).
fn vnorm(x: f32, y: f32) -> (f32, f32) {
    let inv = 1.0f32 / vlen(x, y);
    (x * inv, y * inv)
}

/// `Utils.SolveQuadratic` (Utils.cs 721): the two roots, or None when there is no real root.
fn solve_quadratic(a: f32, b: f32, c: f32) -> Option<(f32, f32)> {
    let num = b * b - 4f32 * a * c;
    if num > 0f32 {
        let r1 = (0f32 - b + (num as f64).sqrt() as f32) / (2f32 * a);
        let r2 = (0f32 - b - (num as f64).sqrt() as f32) / (2f32 * a);
        return Some((r1, r2));
    }
    if num < 0f32 {
        return None;
    }
    let r = (0f32 - b + (num as f64).sqrt() as f32) / (2f32 * a);
    Some((r, r))
}

/// `Utils.ChaseResults`: interception time, position, the chaser's velocity, and whether it happens.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Chase {
    pub happens: bool,
    pub time: f32,
    pub position: (f32, f32),
    pub chaser_velocity: (f32, f32),
}

/// `Utils.GetChaseResults` (Utils.cs 651-702).
pub fn get_chase_results(chaser: (f32, f32), chaser_speed: f32, runner: (f32, f32), runner_vel: (f32, f32)) -> Chase {
    if chaser == runner {
        return Chase { happens: true, time: 0f32, position: chaser, chaser_velocity: (0f32, 0f32) };
    }
    if chaser_speed <= 0f32 {
        return Chase::default();
    }
    let value = (chaser.0 - runner.0, chaser.1 - runner.1);
    let num = vlen(value.0, value.1);
    let num2 = vlen(runner_vel.0, runner_vel.1);
    let (time, position);
    if num2 == 0f32 {
        time = num / chaser_speed;
        position = runner;
    } else {
        let a = chaser_speed * chaser_speed - num2 * num2;
        let dot = value.0 * runner_vel.0 + value.1 * runner_vel.1;
        let b = 2f32 * dot;
        let c = (0f32 - num) * num;
        let Some((r1, r2)) = solve_quadratic(a, b, c) else { return Chase::default() };
        if r1 < 0f32 && r2 < 0f32 {
            return Chase::default();
        }
        time = if r1 > 0f32 && r2 > 0f32 { crate::player::cs_min_f32(r1, r2) } else { r1.max(r2) };
        position = (runner.0 + runner_vel.0 * time, runner.1 + runner_vel.1 * time);
    }
    Chase {
        happens: true,
        time,
        position,
        chaser_velocity: ((position.0 - chaser.0) / time, (position.1 - chaser.1) / time),
    }
}

// ---- helpers ---------------------------------------------------------------------------------------------------------

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

fn rng_err(_: ()) -> i32 {
    PLAYER_ERR_RNG
}

fn ri(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(rng_err)
}

fn rr(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(rng_err)
}

/// A CALL with ints from ints[1] and floats from floats[0].
fn call_with(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// The entry CALL of another entry of this player (1000 + entry).
fn entry_call(entry: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    call_with(PLAYER_CALL_ENTRY_BASE + entry, ints, floats)
}

/// `Projectile.NewProjectile(source, x, y, vx, vy, type, damage, kb, owner, ai0, ai1)` through PLAYER_CALL_ONHIT_SPAWN.
/// `kind` 0: `GetProjectileSource_OnHit(victim handle a2, id a3)`; 1: `GetProjectileSource_SetBonus(a3)`; 2:
/// `Projectile.InheritSource(projectile a2)`.
fn spawn_call(kind: i32, a2: i32, a3: i32, ty: i32, damage: i32, owner: i32, f: [f32; 7]) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_ONHIT_SPAWN);
    c.ints[1] = kind;
    c.ints[2] = a2;
    c.ints[3] = a3;
    c.ints[4] = ty;
    c.ints[5] = damage;
    c.ints[6] = owner;
    for (k, v) in f.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// Reads the NPC contact facts of row `i` (None past the table).
fn npc_row<'a>(ctx: &PlayerContext<'a>, i: i32) -> Option<&'a NpcPeer> {
    ctx.npc(i)
}

// ---- dispatch ----------------------------------------------------------------------------------------------------------

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_ON_HIT => on_hit(state, host, ctx, rng),
        PLAYER_ENTRY_COLLIDE_WITH_NPCS => collide_with_npcs(state, host, ctx),
        PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC_BY_IDENTIFIER => apply_by_identifier(state, host),
        PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC => apply_damage(state, host, ctx),
        PLAYER_ENTRY_GIVE_IMMUNE_TIME_FOR_COLLISION_ATTACK => {
            give_immune_time(&mut state.record, state.args.ints[0]);
            finish(state, done())
        }
        PLAYER_ENTRY_CAN_NPC_BE_HIT_BY_PLAYER_OR_PROJECTILE => can_be_hit(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---- CanNPCBeHitByPlayerOrPlayerProjectile (677) -----------------------------------------------------------------------

fn can_be_hit(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            if state.args.ints[1] < 0 {
                return finish_bool(state, ctx, None);
            }
            state.phase = 1;
            let c = call_with(PLAYER_CALL_ONHIT_PROJECTILE_INFO, &[state.args.ints[1]], &[]);
            yield_at(state, 1, c)
        }
        1 => {
            let h = ans(host)?;
            let info = ProjInfo { trap: h.ints[0] != 0, minion: h.ints[1] != 0, sentry: h.ints[2] != 0, shot: h.ints[3] != 0 };
            finish_bool(state, ctx, Some(info))
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn finish_bool(state: &mut PlayerState, ctx: &PlayerContext, proj: Option<ProjInfo>) -> Result<PlayerCommand, i32> {
    let npc = npc_row(ctx, state.args.ints[0]).ok_or(PLAYER_ERR_BAD_ARGUMENT)?;
    let v = can_npc_be_hit(&state.record, npc.npc_type, npc.ai_style, proj);
    let c = OutWriter::done().bool(v).build()?;
    finish(state, c)
}

// ---- ApplyDamageToNPC (674: the identifier overload) and (675) ----------------------------------------------------------

/// The 8-argument overload: `ApplyDamageToNPC(npc, damage, kb, dir, crit, new PlayerNPCHitSource(item, proj, identifier))`.
fn apply_by_identifier(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let a = state.args.ints;
            let kb = state.args.floats[0];
            state.phase = 1;
            // The 6-argument overload's ints: npc, damage, direction, crit, itemId, projId, identifier.
            let c = entry_call(PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC, &[a[0], a[1], a[2], a[3], a[5], a[6], a[4]], &[kb]);
            yield_at(state, 1, c)
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ApplyDamageToNPC(npc, damage, knockback, direction, crit, hitSource)` (pristine 20595-20650).
///
/// Locals: locals[0] damage, locals[1] the StrikeNPC result, locals_f[0] knockback, locals_f[1..=2] the NPC's Center,
/// locals_f[3] the banner damage sample.
fn apply_damage(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    let a = state.args.ints;
    let npc = a[0];
    let (item, proj, handle) = (a[4], a[5], a[6]);
    let dir = a[2];
    let crit = a[3] != 0;
    match state.phase {
        0 => {
            state.locals[0] = a[1];
            state.locals_f[0] = state.args.floats[0];
            state.phase = 1;
            yield_at(state, 1, call_with(PLAYER_CALL_ONHIT_NPC_INFO, &[npc], &[]))
        }
        1 => {
            // GetBannerBuffEffect(npc): HasNPCBannerBuff(banner) (native entry 268) when the banner is not 0.
            let h = ans(host)?;
            let banner = h.ints[2];
            state.locals_f[1] = h.floats[1];
            state.locals_f[2] = h.floats[2];
            state.locals_f[3] = h.floats[0];
            if banner > 0 {
                state.phase = 2;
                return yield_at(state, 2, entry_call(PLAYER_ENTRY_HAS_NPC_BANNER_BUFF, &[banner], &[]));
            }
            state.phase = 3;
            apply_damage(state, host, ctx)
        }
        2 => {
            let has = ans(host)?.int_value != 0;
            if has {
                state.locals[0] = ((state.locals[0] as f32) * state.locals_f[3]) as i32;
            }
            state.phase = 3;
            apply_damage(state, host, ctx)
        }
        3 => {
            // OnHit(npc.Center.X, npc.Center.Y, npc): the NPC's handle, then the entry.
            state.phase = 4;
            yield_at(state, 4, call_with(PLAYER_CALL_ONHIT_PUSH_HANDLE, &[0, npc], &[]))
        }
        4 => {
            let h = ans(host)?.int_value;
            let (cx, cy) = (state.locals_f[1], state.locals_f[2]);
            state.phase = 5;
            yield_at(state, 5, entry_call(PLAYER_ENTRY_ON_HIT, &[h], &[cx, cy]))
        }
        5 => {
            state.phase = 6;
            yield_at(state, 6, call_with(PLAYER_CALL_ONHIT_NPC_INFO, &[npc], &[]))
        }
        6 => {
            // damage += npc.checkArmorPenetration(GetArmorPenetration(melee: false), 0f)
            let h = ans(host)?;
            let (defense, flags) = (h.ints[0], h.ints[1]);
            let ap = state.record.armor_penetration;
            state.locals[0] += check_armor_penetration(ap, defense, flags);
            state.phase = 7;
            yield_at(state, 7, call_with(PLAYER_CALL_ONHIT_HIT_SOURCE, &[npc, item, proj, handle], &[]))
        }
        7 => {
            // npc.StrikeNPC(damage, knockback, direction, crit, fromNet: false, whoAmI)
            state.phase = 8;
            let owner_index = state.record.who_am_i;
            let c = call_with(PLAYER_CALL_ONHIT_STRIKE, &[npc, state.locals[0], dir, crit as i32, owner_index], &[state.locals_f[0]]);
            yield_at(state, 8, c)
        }
        8 => {
            let dmg = ans(host)?.int_value;
            state.locals[1] = dmg;
            state.phase = 9;
            if state.record.acc_dream_catcher != 0 {
                return yield_at(state, 9, call_with(PLAYER_CALL_ONHIT_ADD_DPS, &[dmg], &[]));
            }
            apply_damage(state, host, ctx)
        }
        9 => {
            // BannerSystem.NPCtoBanner(npc.BannerID()) after the strike (OnKillNPC with a null source has no effect).
            state.phase = 10;
            yield_at(state, 10, call_with(PLAYER_CALL_ONHIT_NPC_INFO, &[npc], &[]))
        }
        10 => {
            let banner = ans(host)?.ints[2];
            if banner >= 0 {
                state.record.last_creature_hit = banner;
            }
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- CollideWithNPCs (673) --------------------------------------------------------------------------------------------

/// `CollideWithNPCs(myRect, Damage, Knockback, NPCImmuneTime, PlayerImmuneTime, sourceItemId)` (pristine 20534-20567).
///
/// Phase map: 0 the immune mask (CALL 833, locals[0..=6]); 1 the answer; 2 the scan (extra[0] = NPC index, extra[1] = hits);
/// 3 the noTileCollide answer (CALL 832) and the CanHit test; 4 ApplyDamageToNPC (entry 674, owner only); 5 the NPC's immune
/// write (CALL 839); 6 GiveImmuneTimeForCollisionAttack and DONE.
fn collide_with_npcs(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let a = state.args.ints;
    let rect = (a[0], a[1], a[2], a[3]);
    match state.phase {
        0 => {
            state.extra[0] = 0;
            state.extra[1] = 0;
            state.phase = 1;
            yield_at(state, 1, call(PLAYER_CALL_ONHIT_IMMUNE_MASK))
        }
        1 => {
            let h = ans(host)?;
            for k in 0..7 {
                state.locals[k] = h.ints[k];
            }
            state.phase = 2;
            collide_scan(state, ctx, rect)
        }
        2 => collide_scan(state, ctx, rect),
        3 => {
            let i = state.extra[0];
            let npc = npc_row(ctx, i).ok_or(PLAYER_ERR_BAD_STATE)?;
            let no_tile = ans(host)?.int_value != 0;
            let can_hit = no_tile || {
                let r = &state.record;
                let hit = crate::npc::can_hit_points(r.position_x, r.position_y, r.width, r.height, npc.position_x, npc.position_y, npc.width, npc.height)?;
                hit
            };
            if !can_hit {
                state.extra[0] += 1;
                state.phase = 2;
                return collide_scan(state, ctx, rect);
            }
            let vx = state.record.velocity_x;
            let mut dir = state.record.direction;
            if vx < 0f32 {
                dir = -1;
            }
            if vx > 0f32 {
                dir = 1;
            }
            state.phase = 4;
            if owner(state) {
                let damage = state.args.floats[0] as i32;
                let c = entry_call(PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC_BY_IDENTIFIER, &[i, damage, dir, 0, -1, a[6], 0], &[state.args.floats[1]]);
                return yield_at(state, 4, c);
            }
            collide_after_damage(state, ctx)
        }
        4 => collide_after_damage(state, ctx),
        5 => {
            // GiveImmuneTimeForCollisionAttack(PlayerImmuneTime) and the hit count.
            give_immune_time(&mut state.record, a[5]);
            state.extra[1] += 1;
            let c = OutWriter::done().int(state.extra[1]).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// After ApplyDamageToNPC (or without it): the NPC's immune write.
fn collide_after_damage(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    let i = state.extra[0];
    state.phase = 5;
    let c = call_with(PLAYER_CALL_ONHIT_SET_NPC_IMMUNE, &[i, state.args.ints[4]], &[]);
    yield_at(state, 5, c)
}

/// The scan of CollideWithNPCs from NPC `extra[0]`: the first NPC that passes the checks decides the hit.
fn collide_scan(state: &mut PlayerState, ctx: &PlayerContext, rect: (i32, i32, i32, i32)) -> Result<PlayerCommand, i32> {
    let n = ctx.npcs.len() as i32;
    while state.extra[0] < n {
        let i = state.extra[0];
        let Some(npc) = npc_row(ctx, i) else {
            state.extra[0] += 1;
            continue;
        };
        let word = state.locals[(i as usize) >> 5] as u32;
        let immune = (word >> (i & 31)) & 1 != 0;
        if npc.active == 0 || npc.dont_take_damage != 0 || npc.friendly != 0 || immune {
            state.extra[0] += 1;
            continue;
        }
        if !can_npc_be_hit(&state.record, npc.npc_type, npc.ai_style, None) {
            state.extra[0] += 1;
            continue;
        }
        // myRect.Intersects(nPC.getRect()) with getRect = ((int)position, width, height).
        let (nx, ny, nw, nh) = (npc.position_x as i32, npc.position_y as i32, npc.width, npc.height);
        let (rx, ry, rw, rh) = rect;
        let intersects = nx < rx + rw && rx < nx + nw && ny < ry + rh && ry < ny + nh;
        if !intersects {
            state.extra[0] += 1;
            continue;
        }
        state.phase = 3;
        return yield_at(state, 3, call_with(PLAYER_CALL_ONHIT_NO_TILE_COLLIDE, &[i], &[]));
    }
    let c = OutWriter::done().int(state.extra[1]).build()?;
    finish(state, c)
}

// ---- OnHit (672) ----------------------------------------------------------------------------------------------------------

// Locals: locals[0] the victim handle, locals[1] its kind (0 NPC, 1 Player), locals[2] its whoAmI, locals[3] its NPC type,
// locals[4] flags (bit0 SpawnedFromStatue, bit1 CanBeChasedBy(this)), locals[5] the titanium-storm `flag`, locals[6] the
// projectile of the stardust loop; locals_f[0..=1] the victim's Center, locals_f[2..=3] its velocity. extra[0] the loop index.
//
// Phase map: 0 owner and the victim (CALL 827); 1 the boss bar (828, NPC victims); 3 titanium storm; 4 AddBuff 306; 5 the
// storm projectile (908); 6 dodge buff (59); 7 regen buff (58); 8 stardust entry; 9 stardust loop; 10 the localAI[1] draw and
// write; 12 petal; 13 after the petal spawn; 14 crystal leaf entry; 15 crystal loop; 16 after the crystal spawn; 17 DONE.
fn on_hit(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                // if (Main.myPlayer != whoAmI) return;
                if !owner(state) {
                    return finish(state, done());
                }
                let handle = state.args.ints[0];
                state.locals[0] = handle;
                state.phase = 1;
                return yield_at(state, 1, call_with(PLAYER_CALL_ONHIT_VICTIM, &[handle], &[]));
            }
            1 => {
                let h = ans(host)?;
                let (kind, who, ty, flags) = (h.ints[0], h.ints[1], h.ints[2], h.ints[3]);
                state.locals[1] = kind;
                state.locals[2] = who;
                state.locals[3] = ty;
                state.locals[4] = flags;
                state.locals_f[0] = h.floats[0];
                state.locals_f[1] = h.floats[1];
                state.locals_f[2] = h.floats[2];
                state.locals_f[3] = h.floats[3];
                let statue = kind == 0 && flags & 1 != 0;
                let mut flag = kind == 0 && (ty == 488 || statue);
                if state.record.titanium_storm_cooldown > 0 {
                    flag = true;
                }
                state.locals[5] = flag as i32;
                state.phase = 2;
                if kind == 0 {
                    return yield_at(state, 2, call_with(PLAYER_CALL_ONHIT_BOSS_TRACK, &[who], &[]));
                }
            }
            2 => state.phase = 3,
            3 => {
                // if (onHitTitaniumStorm && !flag) { titaniumStormCooldown = 10; AddBuff(306, 600); ... }
                state.phase = 6;
                if state.record.on_hit_titanium_storm != 0 && state.locals[5] == 0 {
                    state.record.titanium_storm_cooldown = 10;
                    state.phase = 4;
                }
            }
            4 => {
                state.phase = 5;
                if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, 306, 600, false)? {
                    return yield_at(state, 5, c);
                }
            }
            5 => {
                state.phase = 6;
                if state.record.owned_projectile_counts[908] < 7 {
                    state.record.owned_projectile_counts[908] += 1;
                    let (cx, cy) = center_of_record(&state.record);
                    let who = state.record.who_am_i;
                    let handle = state.locals[0];
                    return yield_at(state, 6, spawn_call(0, handle, 4, 908, 50, who, [cx, cy, 0f32, 0f32, 15f32, 0f32, 0f32]));
                }
            }
            6 => {
                // if (onHitDodge && shadowDodgeTimer == 0) AddBuff(59, 1800)
                state.phase = 7;
                if state.record.on_hit_dodge != 0 && state.record.shadow_dodge_timer == 0 {
                    if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, 59, 1800, false)? {
                        return yield_at(state, 7, c);
                    }
                }
            }
            7 => {
                // if (onHitRegen) AddBuff(58, 300)
                state.phase = 8;
                if state.record.on_hit_regen != 0 {
                    if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, 58, 300, false)? {
                        return yield_at(state, 8, c);
                    }
                }
            }
            8 => {
                // if (stardustMinion && victim is NPC): the loop over the projectiles.
                if state.record.stardust_minion != 0 && state.locals[1] == 0 {
                    state.extra[0] = 0;
                    state.phase = 9;
                } else {
                    state.phase = 12;
                }
            }
            9 => {
                while state.extra[0] < 1000 {
                    let i = state.extra[0];
                    state.extra[0] += 1;
                    let Some(p) = ctx.projectile(i) else { continue };
                    let (px, py, pw, ph) = (p.position_x, p.position_y, p.width, p.height);
                    let who = state.record.who_am_i;
                    let (pcx, pcy) = (px + pw as f32 / 2f32, py + ph as f32 / 2f32);
                    if p.active == 0 || p.owner != who || p.projectile_type != 613 || p.local_ai[1] > 0f32 {
                        continue;
                    }
                    if ri(rng, 2)? != 0 {
                        continue;
                    }
                    // vector = (x, y) - projectile.Center; normalized when its length is positive; * 20.
                    let (vx0, vy0) = (state.args.floats[0] - pcx, state.args.floats[1] - pcy);
                    let (mut vx, mut vy) = (vx0, vy0);
                    if vlen(vx0, vy0) > 0f32 {
                        (vx, vy) = vnorm(vx0, vy0);
                    }
                    vx *= 20f32;
                    vy *= 20f32;
                    let damage = p.damage / 3;
                    let owner_index = p.owner;
                    let victim_index = state.locals[2] as f32;
                    state.locals[6] = i as i32;
                    state.phase = 10;
                    return yield_at(
                        state,
                        10,
                        spawn_call(2, i as i32, 614, 614, damage, owner_index, [pcx, pcy, vx, vy, 0f32, 0f32, victim_index]),
                    );
                }
                state.phase = 12;
            }
            10 => {
                // projectile.localAI[1] = 30 + Main.rand.Next(4) * 10 (after the spawn), then the next projectile.
                let v = 30 + ri(rng, 4)? * 10;
                let i = state.locals[6];
                state.phase = 9;
                return yield_at(state, 9, call_with(PLAYER_CALL_ONHIT_SET_LOCAL_AI1, &[i], &[v as f32]));
            }
            12 => {
                // if (onHitPetal && petalTimer == 0): the petal projectile at the screen edge.
                state.phase = 14;
                if state.record.on_hit_petal != 0 && state.record.petal_timer == 0 {
                    state.record.petal_timer = 20;
                    let num = state.record.direction;
                    let x = state.args.floats[0];
                    let y = state.args.floats[1];
                    let mut num2 = state.input.screen_position_x;
                    if num < 0 {
                        num2 += state.input.screen_width as f32;
                    }
                    let mut y2 = state.input.screen_position_y;
                    y2 += ri(rng, state.input.screen_height)? as f32;
                    let mut num3 = x - num2;
                    let mut num4 = y - y2;
                    num3 += rr(rng, -50, 51)? as f32 * 0.1f32;
                    num4 += rr(rng, -50, 51)? as f32 * 0.1f32;
                    let mut num5 = ((num3 * num3 + num4 * num4) as f64).sqrt() as f32;
                    num5 = 24f32 / num5;
                    num3 *= num5;
                    num4 *= num5;
                    let who = state.record.who_am_i;
                    let handle = state.locals[0];
                    state.phase = 13;
                    return yield_at(state, 13, spawn_call(0, handle, 5, 221, 36, who, [num2, y2, num3, num4, 0f32, 0f32, 0f32]));
                }
            }
            13 => state.phase = 14,
            14 => {
                // if (!crystalLeaf || petalTimer != 0) return; flag2: victim is NPC && !CanBeChasedBy(this) cancels.
                let chaseable = state.locals[1] != 0 || state.locals[4] & 2 != 0;
                if state.record.crystal_leaf == 0 || state.record.petal_timer != 0 || !chaseable {
                    return finish(state, done());
                }
                state.extra[0] = 0;
                state.phase = 15;
            }
            15 => {
                // The loop over the crystal leaf projectiles (type 226): the first one within 1200 that intercepts.
                while state.extra[0] < 1000 {
                    let j = state.extra[0];
                    state.extra[0] += 1;
                    let Some(p) = ctx.projectile(j) else { continue };
                    let who = state.record.who_am_i;
                    if p.active == 0 || p.owner != who || p.projectile_type != 226 {
                        continue;
                    }
                    let center = (p.position_x + p.width as f32 / 2f32, p.position_y + p.height as f32 / 2f32);
                    let victim = (state.locals_f[0], state.locals_f[1]);
                    if vlen(victim.0 - center.0, victim.1 - center.1) > 1200f32 {
                        break;
                    }
                    state.record.petal_timer = 50;
                    let num6 = 12f32;
                    let v3 = (p.position_x + p.width as f32 * 0.5f32, p.position_y + p.height as f32 * 0.5f32);
                    let x = state.args.floats[0];
                    let y = state.args.floats[1];
                    let mut num7 = x - v3.0;
                    let mut num8 = y - v3.1;
                    let mut num9 = ((num7 * num7 + num8 * num8) as f64).sqrt() as f32;
                    let num11 = num6 * 180f32;
                    if num9 >= num11 {
                        continue;
                    }
                    num9 = num6 / num9;
                    num7 *= num9;
                    num8 *= num9;
                    let chase = get_chase_results(center, num6 * 180f32, victim, (state.locals_f[2], state.locals_f[3]));
                    if chase.happens && chase.time <= 180f32 {
                        num7 = chase.chaser_velocity.0 / 180f32;
                        num8 = chase.chaser_velocity.1 / 180f32;
                    }
                    // CrystalLeaf: GetProjectileSource_SetBonus(6), type 227, crystalLeafDamage 100, crystalLeafKB 10.
                    state.phase = 16;
                    return yield_at(
                        state,
                        16,
                        spawn_call(1, 0, 6, 227, 100, who, [center.0 - 4f32, center.1, num7, num8, 10f32, 0f32, 0f32]),
                    );
                }
                return finish(state, done());
            }
            16 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `Entity.Center` of this player's record (`position + (width / 2f, height / 2f)`).
fn center_of_record(r: &PlayerRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2f32, r.position_y + r.height as f32 / 2f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_42_admits_its_six_entries() {
        for entry in [
            PLAYER_ENTRY_ON_HIT,
            PLAYER_ENTRY_COLLIDE_WITH_NPCS,
            PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC_BY_IDENTIFIER,
            PLAYER_ENTRY_APPLY_DAMAGE_TO_NPC,
            PLAYER_ENTRY_GIVE_IMMUNE_TIME_FOR_COLLISION_ATTACK,
            PLAYER_ENTRY_CAN_NPC_BE_HIT_BY_PLAYER_OR_PROJECTILE,
        ] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_STATUS_FROM_NPC), "unit 41 is not this unit");
    }

    #[test]
    fn critters_are_not_hit_unless_the_player_is_hostile_to_them() {
        let mut r = PlayerRecord::default();
        assert!(can_npc_be_hit(&r, 46, 0, None), "a critter is hit unless dontHurtCritters is set");
        assert!(can_npc_be_hit(&r, 1, 0, None), "a plain NPC is hit");
        r.dont_hurt_critters = 1;
        assert!(!can_npc_be_hit(&r, 46, 0, None), "dontHurtCritters spares a counted critter");
        assert!(can_npc_be_hit(&r, 1, 0, None), "a plain NPC is still hit");
        // A critter that turns on players (645): hostile with aiStyle 3 clears the flag, so it is hit.
        assert!(can_npc_be_hit(&r, 645, 3, None));
        assert!(!can_npc_be_hit(&r, 645, 0, None), "not hostile: dontHurtCritters keeps it safe");
    }

    #[test]
    fn armor_penetration_halves_and_caps() {
        assert_eq!(check_armor_penetration(0, 10, 0), 0);
        assert_eq!(check_armor_penetration(30, 10, 0), 5, "above defense: defense / 2");
        assert_eq!(check_armor_penetration(6, 10, 0), 3, "below defense: ap / 2");
        assert_eq!(check_armor_penetration(0, 10, 1), 5, "ichor adds 15, above defense: defense / 2");
    }

    #[test]
    fn immune_time_strikes_are_counted_within_twenty_ticks() {
        let mut r = PlayerRecord::default();
        give_immune_time(&mut r, 8);
        let (imm, t, st) = (r.immune, r.immune_time, r.immune_strikes);
        assert_eq!((imm, t, st), (1, 8, 1));
        r.time_since_last_immune_get = 5;
        give_immune_time(&mut r, 3);
        let strikes = r.immune_strikes;
        assert_eq!(strikes, 2);
        let time = r.immune_time;
        assert_eq!(time, 8, "a second strike does not raise the time while immune");
    }

    #[test]
    fn chase_to_a_still_runner_is_the_straight_line_time() {
        let c = get_chase_results((0.0, 0.0), 10.0, (10.0, 0.0), (0.0, 0.0));
        assert!(c.happens);
        assert_eq!(c.time, 1.0);
        assert_eq!(c.position, (10.0, 0.0));
        assert_eq!(c.chaser_velocity, (10.0, 0.0));
    }

    #[test]
    fn the_call_ids_are_the_block_827_to_839() {
        assert_eq!(PLAYER_CALL_ONHIT_VICTIM, 827);
        assert_eq!(PLAYER_CALL_ONHIT_SET_NPC_IMMUNE, 839);
    }
}
