//! ABI 30 unit 8 `contact`: NPC-vs-player and NPC-vs-NPC contact damage. **Ported, admitted** (N30-009).
//!
//! Entries (npc/update.rs):
//! * entry 128 `Player.Update_NPCCollision()` (no NPC record; the player's state is in the args, see
//!   [`NPC_ENTRY_PLAYER_CONTACT`])
//! * entry 129 `GetHurtByOtherNPCs(bool[] acceptableNPCIDs)` (+ `BeHurtByOtherNPC`)
//!
//! Source: pristine Player.cs 31624-31741 Update_NPCCollision, 31742-31750 CanParryAgainst; NPC.cs 96608-96794
//! GetMeleeCollisionData (native, [`melee_collision_data`]), 93736-93802 GetHurtByOtherNPCs / BeHurtByOtherNPC.
//!
//! Ids: presentation and service `npc_unit_id(8, 0..=999)` = 158000..=158999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit8Contact.cs` (`PresentationUnit8` / `ServiceUnit8`).
//!
//! | id     | kind    | what |
//! |--------|---------|------|
//! | 158000 | service | refresh: back up the peer rows (and player row i1 when i1 >= 0), then repack them in place from the live game (pristine reads `Main.npc[i]` live; the per-tick tables can be a tick part old) |
//! | 158001 | service | restore the rows backed up by 158000 (other units keep the table they would have seen) |
//! | 158002 | service | `Main.npc[i1].frame.Y` (GetMeleeCollisionData types 576, 577, 668) |
//! | 158003 | service | contact gate for player i1 and NPC i2, mode i3: `npcTypeNoAggro[type]` (int_value 1 = skip); 0 = no hit (netOffset round trip), 1 = hit (adds netOffset, kept until 158005; float_value/bool_value = banner `DamageReceived` multiplier / has banner), 2 = slime 1125 (`AddBuff(48, 1800)` + round trip) |
//! | 158004 | service | player i1 `ApplyDamageToNPC(npc i2, i3, f0, i4, crit: false, i5 ? CactusThorns : PlayerThorns)` when `!npc.dontTakeDamage` |
//! | 158005 | service | hit end for player i1, NPC i2: i6 bit0 `Hurt(dodgeable: IsDamageDodgeable(), ByNPC(i2), i3, i4, cooldownCounter: i5)` (+ `StatusFromNPC` when > 0, alive and not bit1), bit2 parry (`GiveImmuneTimeForCollisionAttack`, `AddBuff(198, 300)`), then `position -= netOffset`. Answers the player's state: int_value = cooldown mask (args i7 encoding), bool_value = immune |
//! | 158006 | service | `Main.npc[i1].StrikeNPCNoInteraction(i2, f0, i3)` then `Main.npc[i1].immune[255] = i4` |
//!
//! Draws: `Main.DamageVar` is native ([`damage_var`], in pristine order); Hurt, ApplyDamageToNPC, StatusFromNPC and
//! the strikes draw in C# inside their services/commands.
//!
//! Entry 128 phases: 0 start (god mode returns) -> 1 refresh -> scan (2 frame.Y, 3 gate, 4 thorns, 5 cactus,
//! 6 hit end) -> 7 restore -> DONE. Entry 129 phases: 0 start (early returns) -> 1 refresh -> scan (2 frame.Y) ->
//! 3/4 restore (hit found / none) -> 5 self strike (STRIKE_NPC) -> 6 dryad ward strike -> 7 hurting-bees strike -> DONE.

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const S_REFRESH: i32 = npc_unit_id(NPC_UNIT_CONTACT, 0);
pub const S_RESTORE: i32 = npc_unit_id(NPC_UNIT_CONTACT, 1);
pub const S_FRAME_Y: i32 = npc_unit_id(NPC_UNIT_CONTACT, 2);
pub const S_GATE: i32 = npc_unit_id(NPC_UNIT_CONTACT, 3);
pub const S_THORNS: i32 = npc_unit_id(NPC_UNIT_CONTACT, 4);
pub const S_HIT_END: i32 = npc_unit_id(NPC_UNIT_CONTACT, 5);
pub const S_STRIKE_OTHER: i32 = npc_unit_id(NPC_UNIT_CONTACT, 6);

pub const GATE_ROUND_TRIP: i32 = 0;
pub const GATE_HIT: i32 = 1;
pub const GATE_SLIME: i32 = 2;

// Entry 128 args bits (update.rs).
const BIT_GOD: i32 = 1;
const BIT_IMMUNE: i32 = 2;
const BIT_TURTLE: i32 = 4;
const BIT_RESIST_COLD: i32 = 8;
const BIT_CACTUS: i32 = 32;

// Hit flags (extra[4] and S_HIT_END i6).
const HF_HURT: i32 = 1; // pristine `flag`
const HF_NO_STATUS: i32 = 2; // `flag2`
const HF_PARRY: i32 = 4; // `flag3`
const HF_COOLDOWN_OK: i32 = 8; // `flag4`

/// Per-entry admission: both entries are done.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == NPC_ENTRY_PLAYER_CONTACT || entry == NPC_ENTRY_HURT_BY_OTHER_NPCS
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match state.args.kind as i32 {
        NPC_ENTRY_PLAYER_CONTACT => player_contact(state, host, ctx, rng),
        NPC_ENTRY_HURT_BY_OTHER_NPCS => hurt_by_others(state, host, ctx, rng),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Shared helpers.

/// XNA `Rectangle` (integer, `Intersects` strict on both axes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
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
    /// `Rectangle.Center.X` (integer halves).
    pub fn center_x(&self) -> i32 {
        self.x.wrapping_add(self.w / 2)
    }
}

/// Whether `GetMeleeCollisionData` needs `frame.Y` for this type (not in the peer row; service 158002).
fn needs_frame(npc_type: i32) -> bool {
    matches!(npc_type, 576 | 577 | 668)
}

/// `NPC.GetMeleeCollisionData` (pristine NPC.cs 96608) for the peer `p` at position (`px`, `py`) (the contact entry
/// adds netOffset first). `frame_y` must be `Some` for the types of [`needs_frame`].
#[allow(clippy::too_many_arguments)]
pub fn melee_collision_data(victim: Rect, p: &NpcPeer, px: f32, py: f32, frame_y: Option<i32>, setter: &mut i32, dm: &mut f32, npc_rect: &mut Rect) {
    let t = p.npc_type;
    let ai = p.ai;
    let (w, h, dir) = (p.width, p.height, p.direction);
    let (cx, cy) = (px + w as f32 / 2.0, py + h as f32 / 2.0);
    if ((430..=436).contains(&t) || t == 591) && ai[2] > 5.0 {
        let num = 34;
        if p.sprite_direction < 0 {
            npc_rect.x -= num;
        }
        npc_rect.w += num;
        *dm *= 1.25;
    } else if (494..=495).contains(&t) && ai[2] > 5.0 {
        let num = 18;
        if p.sprite_direction < 0 {
            npc_rect.x -= num;
        }
        npc_rect.w += num;
        *dm *= 1.25;
    } else if t == 400 {
        *npc_rect = Rect::default();
    } else if t == 460 {
        let mut r = Rect { x: cx as i32, y: 0, w: 30, h: 14 };
        if dir < 0 {
            r.x -= r.w;
        }
        r.y = (py as i32).wrapping_add(h) - 20;
        if victim.intersects(&r) {
            *npc_rect = r;
            *dm *= 1.35;
        }
    } else if t == 417 && ai[0] == 6.0 && ai[3] > 0.0 && ai[3] < 4.0 {
        let r = Rect { x: (cx - 100.0 / 2.0) as i32, y: (cy - 100.0 / 2.0) as i32, w: 100, h: 100 };
        if victim.intersects(&r) {
            *npc_rect = r;
            *dm *= 1.35;
        }
    } else if t == 466 {
        let mut r = Rect { x: cx as i32, y: 0, w: 30, h: 8 };
        if dir < 0 {
            r.x -= r.w;
        }
        r.y = (py as i32).wrapping_add(h) - 32;
        if victim.intersects(&r) {
            *npc_rect = r;
            *dm *= 1.75;
        }
    } else if t == 576 || t == 577 {
        let y = frame_y.unwrap_or(0);
        let (mut num3, mut num4) = (0i32, 0i32);
        let mut r = Rect { x: 0, y: 0, w: 30, h: 8 };
        let hit = match y {
            15 => {
                *setter = 2;
                (r.w, r.h, num4) = (120, 30, 24);
                true
            }
            16 => {
                *setter = 2;
                (r.w, r.h, num3) = (120, 60, 10);
                true
            }
            17 => {
                *setter = 2;
                (r.w, r.h, num3) = (100, 90, 50);
                true
            }
            18 => {
                *setter = 2;
                (r.w, r.h, num3, num4) = (100, 50, 90, 10);
                true
            }
            _ => false,
        };
        if hit {
            r.x = (cx as i32).wrapping_sub(num3.wrapping_mul(dir));
            if dir < 0 {
                r.x -= r.w;
            }
            r.y = (cy as i32) - r.h + num4;
            if victim.intersects(&r) {
                *npc_rect = r;
                *dm *= 1.75;
            }
        }
    } else if (t == 552 || t == 553 || t == 554) && ai[0] > 0.0 && ai[0] < 24.0 {
        let mut r = Rect { x: cx as i32, y: 0, w: 34, h: 14 };
        if dir < 0 {
            r.x -= r.w;
        }
        r.y = (py as i32).wrapping_add(h) - 20;
        if victim.intersects(&r) {
            *npc_rect = r;
            *dm *= 1.35;
        }
    } else if t == 668 {
        npc_rect.h -= 80;
        let y2 = frame_y.unwrap_or(0);
        let mut r = Rect { x: 0, y: 0, w: 30, h: 8 };
        let (mut num5, mut num6) = (0i32, 0i32);
        let mut flag2 = true;
        if y2 == 15 {
            (r.w, r.h, num6, num5) = (64, 180, 80, -42);
            if ai[0] == 4.0 {
                flag2 = false;
            }
        } else {
            flag2 = false;
        }
        if flag2 {
            r.x = (cx as i32).wrapping_sub(num5.wrapping_mul(dir));
            if dir < 0 {
                r.x -= r.w;
            }
            r.y = (cy as i32) - r.h + num6;
            if victim.intersects(&r) {
                *npc_rect = r;
            }
        }
    }
}

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67610) on the native stream: `Next(-15, 16)`, then for luck != 0 a
/// `NextFloat` and maybe a second roll.
pub fn damage_var(rng: &mut UnifiedRandom, dmg: f32, luck: f32) -> Result<i32, i32> {
    let mut num = crate::trs_damage_var_scale(dmg, rng.next_range(-15, 16).map_err(|_| NPC_ERR_RNG)?);
    if luck > 0.0 {
        if (rng.next_double() as f32) < luck {
            let num2 = crate::trs_damage_var_scale(dmg, rng.next_range(-15, 16).map_err(|_| NPC_ERR_RNG)?);
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && (rng.next_double() as f32) < 0.0 - luck {
        let num3 = crate::trs_damage_var_scale(dmg, rng.next_range(-15, 16).map_err(|_| NPC_ERR_RNG)?);
        if num3 < num {
            num = num3;
        }
    }
    Ok(crate::trs_damage_var_round(num))
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

fn peer<'a>(ctx: &NpcContext<'a>, i: i32) -> Result<&'a NpcPeer, i32> {
    ctx.npc(i).ok_or(NPC_ERR_TABLE)
}

/// The frame.Y fetched for NPC `i` (extra[6] = i + 1 marks extra[5] as valid for `i`).
fn known_frame(state: &NpcAiState, i: i32) -> Option<i32> {
    let extra = state.extra;
    (extra[6] == i + 1).then_some(extra[5])
}

fn frame_request(state: &mut NpcAiState, i: i32) -> Result<NpcCommand, i32> {
    state.scratch[0] = i;
    let mut c = service(S_FRAME_Y);
    c.ints[1] = i;
    yield_cmd(state, 2, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 128: Player.Update_NPCCollision.

fn arg(state: &NpcAiState, k: usize) -> i32 {
    let ints = state.args.ints;
    ints[k]
}

fn player_contact(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if arg(state, 1) & BIT_GOD != 0 {
                return finish(state);
            }
            let who = arg(state, 0);
            ctx.player(who).ok_or(NPC_ERR_BAD_ARGUMENT)?;
            let mut c = service(S_REFRESH);
            c.ints[1] = who;
            yield_cmd(state, 1, c)
        }
        (1, Some(_)) => {
            // `Rectangle rectangle = new Rectangle((int)position.X, (int)position.Y, width, height)`, fixed for the loop.
            let p = ctx.player(arg(state, 0)).ok_or(NPC_ERR_BAD_ARGUMENT)?;
            let (px, py, pw, ph) = (p.position_x, p.position_y, p.width, p.height);
            let mut extra = state.extra;
            extra[0] = px as i32;
            extra[1] = py as i32;
            extra[2] = pw;
            extra[3] = ph;
            extra[6] = 0;
            state.extra = extra;
            state.scratch_f[2] = px;
            state.scratch[0] = 0;
            contact_scan(state, ctx)
        }
        (2, Some(h)) => {
            let i = state.scratch[0];
            state.extra[5] = h.int_value;
            state.extra[6] = i + 1;
            contact_scan(state, ctx)
        }
        (3, Some(h)) => {
            if h.int_value != 0 || state.extra[7] != GATE_HIT {
                state.scratch[0] += 1;
                return contact_scan(state, ctx);
            }
            contact_hit_start(state, ctx, rng, h)
        }
        (4, Some(_)) => contact_cactus(state, ctx),
        (5, Some(_)) => contact_cold_and_hit(state, ctx),
        (6, Some(h)) => {
            // The player's state after the hit (Hurt and the parry change immune and hurtCooldowns).
            let mut ints = state.args.ints;
            ints[7] = h.int_value;
            ints[1] = if h.bool_value != 0 { ints[1] | BIT_IMMUNE } else { ints[1] & !BIT_IMMUNE };
            state.args.ints = ints;
            state.scratch[0] += 1;
            contact_scan(state, ctx)
        }
        (7, Some(_)) => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn player_rect(state: &NpcAiState) -> Rect {
    let e = state.extra;
    Rect { x: e[0], y: e[1], w: e[2], h: e[3] }
}

/// The geometry of one candidate: (setter, damageMultiplier, npcRect), or `None` when frame.Y is still needed.
fn contact_geometry(state: &NpcAiState, p: &NpcPeer, i: i32, setter: i32) -> Option<(i32, f32, Rect)> {
    let frame = known_frame(state, i);
    if needs_frame(p.npc_type) && frame.is_none() {
        return None;
    }
    let (px, py) = (p.position_x + p.net_offset_x, p.position_y + p.net_offset_y);
    let mut setter = setter;
    let mut dm = 1.0f32;
    let mut rect = Rect { x: px as i32, y: py as i32, w: p.width, h: p.height };
    melee_collision_data(player_rect(state), p, px, py, frame, &mut setter, &mut dm, &mut rect);
    Some((setter, dm, rect))
}

/// The pre-intersection filters; `Some(specialHitSetter)` when NPC `i` is a candidate.
fn contact_filter(state: &NpcAiState, p: &NpcPeer, i: i32) -> Option<i32> {
    if p.active == 0 || p.friendly != 0 || p.damage <= 0 {
        return None;
    }
    let mut setter = -1; // ImmunityCooldownID.General
    match p.npc_type {
        396 | 397 | 398 | 400 | 401 => setter = 1, // BossNoCheese
        636 => {
            setter = 1;
            let ai = p.ai;
            if ai[0] == 0.0 || ai[0] == 10.0 {
                return None;
            }
        }
        _ => {}
    }
    let immune = arg(state, 1) & BIT_IMMUNE != 0;
    if (setter == -1 && immune) || (arg(state, 2) == 2 && i == arg(state, 3) && arg(state, 4) > 0) {
        return None;
    }
    // npcTypeNoAggro[type] is the gate service's first check (pure, so it can wait until the NPC matters).
    Some(setter)
}

fn contact_scan(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let mut i = state.scratch[0];
    while (i as usize) < NPC_SLOTS {
        let p = peer(ctx, i)?;
        let Some(setter) = contact_filter(state, p, i) else {
            i += 1;
            continue;
        };
        let Some((_, _, rect)) = contact_geometry(state, p, i, setter) else {
            return frame_request(state, i);
        };
        let intersects = player_rect(state).intersects(&rect);
        let (ox, oy) = (p.net_offset_x, p.net_offset_y);
        if !intersects && ox == 0.0 && oy == 0.0 {
            // No hit and `position += netOffset; position -= netOffset` is a no-op: nothing for the host to do.
            i += 1;
            continue;
        }
        let ai = p.ai;
        let mode = if !intersects {
            GATE_ROUND_TRIP
        } else if p.npc_type == 1 && ai[1] == 1125.0 {
            GATE_SLIME
        } else {
            GATE_HIT
        };
        state.scratch[0] = i;
        state.extra[7] = mode;
        let mut c = service(S_GATE);
        c.ints[1] = arg(state, 0);
        c.ints[2] = i;
        c.ints[3] = mode;
        return yield_cmd(state, 3, c);
    }
    state.scratch[0] = i;
    yield_cmd(state, 7, service(S_RESTORE))
}

/// `Player.CanParryAgainst` (pristine Player.cs 31742).
fn can_parry(state: &NpcAiState, player: Rect, enemy: Rect, vx: f32, vy: f32) -> bool {
    let d = enemy.center_x().wrapping_sub(player.center_x());
    if arg(state, 5) > 0 && d.signum() == arg(state, 6) && !(vx == 0.0 && vy == 0.0) {
        return arg(state, 1) & BIT_IMMUNE == 0;
    }
    false
}

fn contact_hit_start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, gate: &NpcHostResult) -> Result<NpcCommand, i32> {
    let i = state.scratch[0];
    let p = peer(ctx, i)?;
    let setter0 = contact_filter(state, p, i).ok_or(NPC_ERR_BAD_STATE)?;
    let (setter, dm, rect) = contact_geometry(state, p, i, setter0).ok_or(NPC_ERR_BAD_STATE)?;
    let player = player_rect(state);
    let mut flag = true;
    let mut flag2 = false;
    let flag3 = can_parry(state, player, rect, p.velocity_x, p.velocity_y);
    let ints = state.args.ints;
    let floats = state.args.floats;
    let mut num = floats[0]; // thorns
    let mut knockback = 10.0f32;
    if ints[1] & BIT_TURTLE != 0 {
        num = 2.0;
    }
    if flag3 {
        num = 2.0;
        knockback = 5.0;
        flag = false;
        flag2 = true;
    }
    let npc_x = p.position_x + p.net_offset_x;
    let num2 = if npc_x + ((p.width / 2) as f32) < state.scratch_f[2] + ((player.w / 2) as f32) { 1 } else { -1 };
    let mut num3 = damage_var(rng, p.damage as f32 * dm, 0.0 - floats[1])?;
    if gate.bool_value != 0 {
        num3 = (num3 as f32 * gate.float_value) as i32;
    }
    let mut flag4 = ints[1] & BIT_IMMUNE == 0;
    if setter >= 0 {
        flag4 = setter < 32 && ints[7] & (1 << setter) != 0;
    }
    state.scratch[1] = setter;
    state.scratch[2] = num2;
    state.scratch[3] = num3;
    state.scratch_f[0] = num;
    state.scratch_f[1] = knockback;
    state.extra[4] = (flag as i32) * HF_HURT | (flag2 as i32) * HF_NO_STATUS | (flag3 as i32) * HF_PARRY | (flag4 as i32) * HF_COOLDOWN_OK;
    let who = ints[0];
    if who == ctx.input.my_player && num > 0.0 && flag4 {
        let num4 = ((num3 as f32 * num) as i32).min(1000);
        return thorns(state, 4, num4, 0);
    }
    contact_cactus(state, ctx)
}

fn thorns(state: &mut NpcAiState, phase: u16, damage: i32, source: i32) -> Result<NpcCommand, i32> {
    let mut c = service(S_THORNS);
    c.ints[1] = arg(state, 0);
    c.ints[2] = state.scratch[0];
    c.ints[3] = damage;
    c.ints[4] = -state.scratch[2];
    c.ints[5] = source;
    c.floats[0] = state.scratch_f[1];
    yield_cmd(state, phase, c)
}

fn contact_cactus(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let flag4 = state.extra[4] & HF_COOLDOWN_OK != 0;
    if arg(state, 0) == ctx.input.my_player && arg(state, 1) & BIT_CACTUS != 0 && flag4 {
        let damage = if ctx.input.master_mode != 0 {
            45
        } else if ctx.input.expert_mode != 0 {
            30
        } else {
            15
        };
        return thorns(state, 5, damage, 1);
    }
    contact_cold_and_hit(state, ctx)
}

fn contact_cold_and_hit(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let i = state.scratch[0];
    let p = peer(ctx, i)?;
    let mut num3 = state.scratch[3];
    if arg(state, 1) & BIT_RESIST_COLD != 0 && p.cold_damage != 0 {
        num3 = (num3 as f32 * 0.7) as i32;
    }
    let mut c = service(S_HIT_END);
    c.ints[1] = arg(state, 0);
    c.ints[2] = i;
    c.ints[3] = num3;
    c.ints[4] = state.scratch[2];
    c.ints[5] = state.scratch[1];
    c.ints[6] = state.extra[4] & (HF_HURT | HF_NO_STATUS | HF_PARRY);
    yield_cmd(state, 6, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 129: GetHurtByOtherNPCs / BeHurtByOtherNPC.

/// `NPCID.Sets.CritterThatCanTurnOnPlayers`.
fn critter_turns_on_players(t: i32) -> bool {
    matches!(t, 645 | 639 | 644 | 642 | 643 | 641 | 640 | 299 | 539 | 538)
}

/// `NPCID.Sets.Skeletons`.
fn skeleton(t: i32) -> bool {
    matches!(t, 77 | 449 | 450 | 451 | 452 | 481 | 201 | 202 | 203 | 21 | 324 | 110 | 323 | 293 | 291 | 322 | 292 | 197 | 167 | 44 | 635)
}

/// `NPCID.Sets.HurtingBees`.
fn hurting_bees(t: i32) -> bool {
    t == 210 || t == 211
}

fn hurt_by_others(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let r = &state.record;
            let critter = ctx.input.type_flags & NPC_TYPE_CRITTER_TURNS_ON_PLAYERS != 0;
            if r.dont_take_damage != 0 || r.dont_take_damage_from_hostiles != 0 || r.immortal != 0 || (critter && r.ai_style == 3) {
                return finish(state);
            }
            let immune = r.immune;
            if immune[255] != 0 {
                return finish(state);
            }
            let set = arg(state, 0);
            if set != 0 && set != 1 {
                return Err(NPC_ERR_BAD_ARGUMENT);
            }
            let mut c = service(S_REFRESH);
            c.ints[1] = -1;
            yield_cmd(state, 1, c)
        }
        (1, Some(_)) => {
            state.scratch[0] = 0;
            state.extra[6] = 0;
            others_scan(state, ctx)
        }
        (2, Some(h)) => {
            let i = state.scratch[0];
            state.extra[5] = h.int_value;
            state.extra[6] = i + 1;
            others_scan(state, ctx)
        }
        (3, Some(_)) => be_hurt_start(state, rng),
        (4, Some(_)) => finish(state),
        (5, Some(h)) => {
            // `int num5 = StrikeNPCNoInteraction(num2, num3, num4); immune[255] = num;`
            let num5 = h.float_value as i32;
            let num = state.extra[0];
            let mut immune = state.record.immune;
            immune[255] = num;
            state.record.immune = immune;
            if state.record.dryad_ward != 0 {
                state.scratch[3] = -state.scratch[3];
                return strike_other(state, 6, num5 / 3);
            }
            be_hurt_bees(state)
        }
        (6, Some(_)) => be_hurt_bees(state),
        (7, Some(_)) => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn others_scan(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let r = state.record;
    let hitbox = Rect { x: r.position_x as i32, y: r.position_y as i32, w: r.width, h: r.height };
    let who = r.who_am_i;
    let all = arg(state, 0) == 0;
    // specialHitSetter / damageMultiplier: pristine passes them by ref across the loop and never reads them.
    let mut setter = 1;
    let mut dm = 1.0f32;
    let mut i = state.scratch[0];
    while (i as usize) < NPC_SLOTS {
        if i == who {
            i += 1;
            continue;
        }
        let p = peer(ctx, i)?;
        let t = p.npc_type;
        if (all || hurting_bees(t)) && p.active != 0 && p.friendly == 0 && p.damage > 0 && !critter_turns_on_players(t) {
            let frame = known_frame(state, i);
            if needs_frame(t) && frame.is_none() {
                return frame_request(state, i);
            }
            let mut rect = Rect { x: p.position_x as i32, y: p.position_y as i32, w: p.width, h: p.height };
            melee_collision_data(hitbox, p, p.position_x, p.position_y, frame, &mut setter, &mut dm, &mut rect);
            if hitbox.intersects(&rect) && (r.npc_type != 453 || !skeleton(t)) && t != 624 && t != 690 {
                // BeHurtByOtherNPC(i, nPC): keep what it reads of thatNPC, then hand the peer rows back.
                state.scratch[0] = i;
                state.scratch[1] = p.damage;
                state.scratch[2] = t;
                state.scratch_f[0] = p.center().0;
                return yield_cmd(state, 3, service(S_RESTORE));
            }
        }
        i += 1;
    }
    state.scratch[0] = i;
    yield_cmd(state, 4, service(S_RESTORE))
}

fn be_hurt_start(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let r = state.record;
    let num = if r.npc_type == 548 { 20 } else { 30 };
    let mut num2 = damage_var(rng, state.scratch[1] as f32, 0.0)?;
    if r.npc_type == 695 || r.npc_type == 696 {
        num2 = 5;
    }
    let num4 = if state.scratch_f[0] > r.center().0 { -1 } else { 1 };
    state.extra[0] = num;
    state.scratch[3] = num4;
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = r.who_am_i;
    c.ints[1] = num2;
    c.ints[2] = num4;
    c.ints[3] = 1; // StrikeNPCNoInteraction
    c.floats[0] = 6.0;
    yield_cmd(state, 5, c)
}

fn strike_other(state: &mut NpcAiState, phase: u16, damage: i32) -> Result<NpcCommand, i32> {
    let mut c = service(S_STRIKE_OTHER);
    c.ints[1] = state.scratch[0];
    c.ints[2] = damage;
    c.ints[3] = state.scratch[3];
    c.ints[4] = state.extra[0];
    c.floats[0] = 6.0;
    yield_cmd(state, phase, c)
}

fn be_hurt_bees(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    if hurting_bees(state.scratch[2]) {
        state.scratch[3] = -state.scratch[3];
        let damage = state.record.damage;
        return strike_other(state, 7, damage);
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        players: Vec<NpcPlayer>,
        npcs: Vec<NpcPeer>,
    }

    impl World {
        fn new() -> Self {
            Self { players: vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], npcs: vec![NpcPeer::default(); NPC_SLOTS] }
        }
        fn start(&self, entry: i32, args: NpcCommand, record: NpcRecord, input: NpcAiInput, seed: i32) -> (i32, NpcAiState, NpcCommand) {
            let rng = NpcRng::from_rng(&UnifiedRandom::new(seed));
            let args = NpcCommand { kind: entry as u16, ..args };
            let (mut state, mut c) = (NpcAiState::default(), NpcCommand::default());
            let s = trs_npc_update_start(&args, &record, &input, &rng, self.players.as_ptr(), 255, self.npcs.as_ptr(), 200, &mut state, &mut c);
            (s, state, c)
        }
        fn resume(&self, state: &NpcAiState, host: NpcHostResult) -> (i32, NpcAiState, NpcCommand) {
            let host = NpcHostResult { rng: state.rng, ..host };
            let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
            let s = trs_npc_update_resume(state, &host, self.players.as_ptr(), 255, self.npcs.as_ptr(), 200, &mut out, &mut c);
            (s, out, c)
        }
    }

    fn contact_args(bits: i32) -> NpcCommand {
        let mut a = NpcCommand::default();
        a.ints[0] = 0;
        a.ints[1] = bits;
        a.ints[7] = 0x3f; // every hurtCooldown is 0
        a
    }

    fn hostile(x: f32, y: f32, damage: i32) -> NpcPeer {
        NpcPeer { active: 1, npc_type: 3, width: 18, height: 40, position_x: x, position_y: y, damage, direction: 1, ..NpcPeer::default() }
    }

    fn world_with_player() -> World {
        let mut w = World::new();
        w.players[0] = NpcPlayer { active: 1, position_x: 100.0, position_y: 100.0, width: 20, height: 42, tank_pet: -1, ..NpcPlayer::default() };
        w
    }

    #[test]
    fn admitted_and_god_mode_returns_at_once() {
        assert!(npc_update_admitted(NPC_ENTRY_PLAYER_CONTACT) && npc_update_admitted(NPC_ENTRY_HURT_BY_OTHER_NPCS));
        let w = world_with_player();
        let (s, _, c) = w.start(NPC_ENTRY_PLAYER_CONTACT, contact_args(BIT_GOD), NpcRecord { who_am_i: -1, ..NpcRecord::default() }, NpcAiInput::default(), 1);
        assert_eq!((s, { c.kind }), (0, NPC_CMD_DONE));
    }

    #[test]
    fn contact_hit_runs_gate_damage_var_and_hit_end() {
        let mut w = world_with_player();
        w.npcs[5] = hostile(110.0, 100.0, 20);
        w.npcs[6] = hostile(400.0, 100.0, 20); // far away: no service at all
        let input = NpcAiInput::default(); // my_player 0
        let (s, st, c) = w.start(NPC_ENTRY_PLAYER_CONTACT, contact_args(0), NpcRecord { who_am_i: -1, ..NpcRecord::default() }, input, 7);
        assert_eq!((s, { c.ints }[0], { c.ints }[1]), (0, S_REFRESH, 0));
        let (s, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!((s, { c.ints }[0], { c.ints }[2], { c.ints }[3]), (0, S_GATE, 5, GATE_HIT));
        let (s, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!((s, { c.ints }[0]), (0, S_HIT_END));
        let mut managed = UnifiedRandom::new(7);
        let k = managed.next_range(-15, 16).unwrap();
        let expected = crate::trs_damage_var_round(crate::trs_damage_var_scale(20.0, k));
        // NPC center 119 < player center 110 + 10 is false: hitDirection -1.
        assert_eq!(({ c.ints }[2], { c.ints }[3], { c.ints }[4], { c.ints }[5], { c.ints }[6]), (5, expected, -1, -1, HF_HURT));
        let (s, st, c) = w.resume(&st, NpcHostResult { int_value: 0x3f, bool_value: 1, ..NpcHostResult::default() });
        assert_eq!((s, { c.ints }[0]), (0, S_RESTORE));
        assert_eq!(st.rng, NpcRng::from_rng(&managed));
        let (s, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!((s, { c.kind }), (0, NPC_CMD_DONE));
    }

    #[test]
    fn immune_player_skips_general_npcs_and_thorns_go_first() {
        let mut w = world_with_player();
        w.npcs[2] = hostile(110.0, 100.0, 20);
        let (_, st, _) = w.start(NPC_ENTRY_PLAYER_CONTACT, contact_args(BIT_IMMUNE), NpcRecord::default(), NpcAiInput::default(), 3);
        let (_, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.ints }[0], S_RESTORE);
        // Thorns 0.5 then cactus (expert: 30), then the hit.
        let mut args = contact_args(BIT_CACTUS);
        args.floats[0] = 0.5;
        let input = NpcAiInput { expert_mode: 1, ..NpcAiInput::default() };
        let (_, st, _) = w.start(NPC_ENTRY_PLAYER_CONTACT, args, NpcRecord::default(), input, 3);
        let (_, st, _) = w.resume(&st, NpcHostResult::default());
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!(({ c.ints }[0], { c.ints }[4], { c.ints }[5], { c.floats }[0]), (S_THORNS, 1, 0, 10.0));
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!(({ c.ints }[0], { c.ints }[3], { c.ints }[5]), (S_THORNS, 30, 1));
        let (_, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.ints }[0], S_HIT_END);
    }

    #[test]
    fn frame_y_is_asked_for_the_ogre_and_net_offset_round_trips() {
        let mut w = world_with_player();
        w.npcs[1] = NpcPeer { npc_type: 576, ..hostile(1000.0, 100.0, 50) };
        w.npcs[3] = NpcPeer { net_offset_x: 0.5, ..hostile(900.0, 100.0, 50) };
        let (_, st, _) = w.start(NPC_ENTRY_PLAYER_CONTACT, contact_args(0), NpcRecord::default(), NpcAiInput::default(), 3);
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (S_FRAME_Y, 1));
        let (_, st, c) = w.resume(&st, NpcHostResult { int_value: 3, ..NpcHostResult::default() });
        assert_eq!(({ c.ints }[0], { c.ints }[2], { c.ints }[3]), (S_GATE, 3, GATE_ROUND_TRIP));
        let (_, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.ints }[0], S_RESTORE);
    }

    #[test]
    fn melee_data_widens_the_charging_goblin() {
        let p = NpcPeer { npc_type: 431, ai: [0.0, 0.0, 6.0, 0.0], sprite_direction: -1, width: 20, height: 20, ..NpcPeer::default() };
        let (mut setter, mut dm, mut rect) = (-1, 1.0, Rect { x: 0, y: 0, w: 20, h: 20 });
        melee_collision_data(Rect::default(), &p, 0.0, 0.0, None, &mut setter, &mut dm, &mut rect);
        assert_eq!((rect, dm), (Rect { x: -34, y: 0, w: 54, h: 20 }, 1.25));
    }

    #[test]
    fn hurt_by_others_strikes_self_then_dryad_ward_strikes_back() {
        let mut w = World::new();
        w.npcs[4] = hostile(105.0, 100.0, 40);
        let record = NpcRecord { active: 1, who_am_i: 9, npc_type: 22, position_x: 100.0, position_y: 100.0, width: 18, height: 40, dryad_ward: 1, ..NpcRecord::default() };
        let (s, st, c) = w.start(NPC_ENTRY_HURT_BY_OTHER_NPCS, NpcCommand::default(), record, NpcAiInput::default(), 11);
        assert_eq!((s, { c.ints }[0]), (0, S_REFRESH));
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.ints }[0], S_RESTORE);
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        let mut managed = UnifiedRandom::new(11);
        let k = managed.next_range(-15, 16).unwrap();
        let expected = crate::trs_damage_var_round(crate::trs_damage_var_scale(40.0, k));
        // thatNPC center 114 > own center 109: hitDirection -1.
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (NPC_CMD_STRIKE_NPC, 9, expected, -1, 1));
        let (_, st, c) = w.resume(&st, NpcHostResult { float_value: 30.0, ..NpcHostResult::default() });
        assert_eq!({ st.record.immune }[255], 30);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4]), (S_STRIKE_OTHER, 4, 10, 1, 30));
        let (_, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }

    #[test]
    fn hurt_by_others_early_returns_and_bee_set() {
        let mut w = World::new();
        w.npcs[4] = hostile(105.0, 100.0, 40);
        let mut record = NpcRecord { who_am_i: 9, position_x: 100.0, position_y: 100.0, width: 18, height: 40, ..NpcRecord::default() };
        let mut immune = record.immune;
        immune[255] = 3;
        record.immune = immune;
        let (_, _, c) = w.start(NPC_ENTRY_HURT_BY_OTHER_NPCS, NpcCommand::default(), record, NpcAiInput::default(), 1);
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        record.immune = [0; NPC_IMMUNE_SLOTS];
        let mut args = NpcCommand::default();
        args.ints[0] = 1; // HurtingBees: type 3 is not accepted
        let (_, st, _) = w.start(NPC_ENTRY_HURT_BY_OTHER_NPCS, args, record, NpcAiInput::default(), 1);
        let (_, st, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.ints }[0], S_RESTORE);
        let (_, _, c) = w.resume(&st, NpcHostResult::default());
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        args.ints[0] = 5;
        let (s, _, _) = w.start(NPC_ENTRY_HURT_BY_OTHER_NPCS, args, record, NpcAiInput::default(), 1);
        assert_eq!(s, NPC_ERR_BAD_ARGUMENT);
    }
}
