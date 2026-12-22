//! ABI 33 unit 16 `melee`. **Ported**: every entry (admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_GET_MELEE_HITBOX` (256): `ItemCheck_GetMeleeHitbox(Item sItem, Rectangle heldItemFrame, out bool dontAttack, out Rectangle itemRectangle)`
//! * `PLAYER_ENTRY_MELEE_HIT_NPCS` (257): `ItemCheck_MeleeHitNPCs(Item sItem, Rectangle itemRectangle, int originalDamage, float knockBack)`
//! * `PLAYER_ENTRY_MELEE_HIT_PVP` (258): `ItemCheck_MeleeHitPVP(Item sItem, Rectangle itemRectangle, int damage, float knockBack)`
//! * `PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC` (259): `ProcessHitAgainstNPC(Item sItem, Rectangle itemRectangle, int originalDamage, float knockBack, int npcIndex)`
//! * `PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES` (260): `ItemCheck_EmitHammushProjectiles(int i, Item sItem, Rectangle itemRectangle, int damage)`
//! * `PLAYER_ENTRY_CATCH_CRITTERS` (261): `ItemCheck_CatchCritters(Item sItem, Rectangle itemRectangle)`
//! * `PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS` (262): `ResetMeleeHitCooldowns()`
//! * `PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS` (263): `UpdateMeleeHitCooldowns()`
//! * `PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN` (264): `ApplyAttackCooldown()`
//! * `PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT` (265): `CanHitNPCWithMeleeHit(int npcIndex) -> bool`
//! * `PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN` (266): `SetMeleeHitCooldown(int npcIndex, int timeInFrames)`
//! * `PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH` (267): `TakeDamageFromJellyfish(int npcIndex)`
//! * `PLAYER_ENTRY_HAS_NPC_BANNER_BUFF` (268): `HasNPCBannerBuff(int bannerType) -> bool`
//!
//! Source (pristine Player.cs, ~786 lines): ItemCheck_GetMeleeHitbox 45570-45661, ItemCheck_MeleeHitNPCs 44679-44691, ItemCheck_MeleeHitPVP 44506-44582, ProcessHitAgainstNPC 44701-44872, ApplyNPCOnHitEffects 44892-45007, Volcano_TrySpawningVolcano 44584-44593, TentacleSpike_TrySpiking 44595-44608, BloodButcherer_TryButchering 44610-44624, BatBat_TryLifeLeeching 44626-44633, HasNPCBannerBuff 44635-44638, ResetNPCSlotData 44640-44648, ResetMeleeHitCooldowns 44650-44656, UpdateMeleeHitCooldowns 44658-44667, CanHitNPCWithMeleeHit 44669-44672, SetMeleeHitCooldown 44674-44677, TakeDamageFromJellyfish 44693-44699, GetNanoFlaskDamageBoost 44874-44877, ApplyAttackCooldown 44879-44882, ApplyAttackCooldown 44884-44890, ItemCheck_EmitHammushProjectiles 45009-45076, ItemCheck_GetTileCutIgnoreList 45078-45087, GetTileCutIgnorance 45089-45101, ItemCheck_CutTiles 45103-45167, ItemCheck_CatchCritters 45169-45202, GetPointOnSwungItemPath 45204-45214, CanHit 42944-42951.
//!
//! Ids: presentation and service `player_unit_id(16, 0..=999)` = 216000..=216999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit16Melee.cs` (`PresentationUnit16` / `ServiceUnit16`).
//!
//! Notes:
//! * Other units' entries are CALLed: `GetAdjustedItemScale` (244), `GetWeaponCrit` (231). Own hooked entries called
//!   by own entries are CALLed too (`ProcessHitAgainstNPC` from `ItemCheck_MeleeHitNPCs`, `TakeDamageFromJellyfish`
//!   from `ProcessHitAgainstNPC`), so the managed `nPC.position += netOffset` around the call stays exact.
//! * NPC state the peer rows do not carry (immune, catchItem, value, noTileCollide, immortal, isLikeATownNPC, set
//!   bits, ...) and every NPC-side operation (strike with its kill attempt and damage source, banner, armor
//!   penetration, Key Brand, snapping stone, tags, javelins, catching) are services of this unit. The candidate scans
//!   (`active && immune[whoAmI] == 0`, the PvP filter, `active && catchItem > 0`) are one service each: the pristine
//!   loops only change state that ends them (attackCD) or the NPC/player just visited, so the snapshot is exact.
//! * `ItemCheck_CutTiles`, `ItemCheck_GetTileCutIgnoreList`, `GetTileCutIgnorance` are not entries; the callers use the
//!   item special CALL 147 (`PLAYER_CALL_CUT_TILES_FOR_ITEM`), so the WorldGen.KillTile there stays managed for now.
//! * `ResetNPCSlotData` (static, NPC side) and `ApplyAttackCooldown(int)` have no native caller here.
//! * `DebugOptions.NoDamageVar` is taken as false (as in unit 12).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(entry, PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS | PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS | PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN | PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT | PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_GET_MELEE_HITBOX => get_melee_hitbox(state, host, ctx),
        PLAYER_ENTRY_MELEE_HIT_NPCS => melee_hit_npcs(state, host, ctx),
        PLAYER_ENTRY_MELEE_HIT_PVP => melee_hit_pvp(state, host, ctx, rng),
        PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC => process_hit_against_npc(state, host, ctx, rng),
        PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES => emit_hammush_projectiles(state, host, ctx),
        PLAYER_ENTRY_CATCH_CRITTERS => catch_critters(state, host, ctx),
        PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS => melee_hit_cooldowns(state, false),
        PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS => melee_hit_cooldowns(state, true),
        PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN => {
            apply_attack_cooldown(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT => can_hit_npc_with_melee_hit(state),
        PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN => set_melee_hit_cooldown(state),
        PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH => take_damage_from_jellyfish(state, host),
        PLAYER_ENTRY_HAS_NPC_BANNER_BUFF => has_npc_banner_buff(state, host),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids (216000..=216999).

/// Presentation: `ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, <kind of item i1>, PositionInWorld =
/// Main.npc[i2].Center, whoAmI)`: i1 3258 SlapHand, 5382 WaffleIron, 3351 ClassyCane, 5129 FlyMeal (5129 also
/// `AchievementsHelper.NotifyProgressionEvent(42)` when the NPC is a `townNPC`).
pub const U16_PRESENT_PARTICLE: i32 = player_unit_id(16, 0);
/// Service: facts of `Main.npc[i1]` (see [`Npc`]): int_value = `NB_*` bits, ints = type, life, lifeMax, width, height,
/// catchItem, damage, immune[whoAmI]; floats = position, velocity, value, ai[2]. Unhandled for a bad index.
pub const U16_SVC_NPC_FACTS: i32 = player_unit_id(16, 100);
/// Service: ints[0..7] = bit set of NPCs with `active && immune[whoAmI] == 0`.
pub const U16_SVC_MELEE_CANDIDATES: i32 = player_unit_id(16, 101);
/// Service: ints[0..8] = bit set of players with `active && hostile && !immune && !dead`.
pub const U16_SVC_PVP_CANDIDATES: i32 = player_unit_id(16, 102);
/// Service: `Main.player[i1]`: floats[0..2] = velocity, floats[2..4] = Center.
pub const U16_SVC_PLAYER_MOTION: i32 = player_unit_id(16, 103);
/// Service: `Main.npc[i1].position += netOffset` (i2 = 1) or `-=` (i2 = -1).
pub const U16_SVC_NET_OFFSET: i32 = player_unit_id(16, 104);
/// Service: `GetBannerBuffEffect(Main.npc[i1], out effect)`: bool_value, float_value = `effect.DamageDealt.Sample(Main.Difficulty)`.
pub const U16_SVC_BANNER_EFFECT: i32 = player_unit_id(16, 105);
/// Service: int_value = `Main.npc[i1].KeyBrandStrike(whoAmI, i2, (f0, f1))`.
pub const U16_SVC_KEY_BRAND: i32 = player_unit_id(16, 106);
/// Service: `Projectile.TryMakingSnappingStoneStrike(GetProjectileSource_Item(item(i3)), this, whoAmI, Main.npc[i1],
/// ref dmg = i2, 1)`: int_value = dmg.
pub const U16_SVC_SNAPPING_STONE: i32 = player_unit_id(16, 107);
/// Service: `Item.RequestNewItem`: i1 = 0 `GetItemSource_Misc(LuckyCoin)` at (f2, f3), `GrabDelayForAllPlayers`; i1 = 1
/// `GetItemSource_OnHit(Main.npc[i4], LuckyCoin)` at `Main.npc[i4].Center`, `ReserveForLocalPlayer`. i2 type, i3 stack,
/// prefix 0, velocity (f0, f1).
pub const U16_SVC_REQUEST_ITEM: i32 = player_unit_id(16, 108);
/// Service: `OnHit(v.Center.X, v.Center.Y, v)`, v = `Main.npc[i2]` (i1 = 0) or `Main.player[i2]` (i1 = 1).
pub const U16_SVC_ON_HIT: i32 = player_unit_id(16, 109);
/// Service: int_value = `Main.npc[i1].checkArmorPenetration(i2, f0)`.
pub const U16_SVC_ARMOR_PENETRATION: i32 = player_unit_id(16, 110);
/// Service: `attempt = new NPCKillAttempt(npc)` (kept per pump depth), `NPCDamageTracker.SetSourceForNextHit(npc,
/// PlayerNPCHitSource.FromItem(i5))`, int_value = `npc.StrikeNPC(i2, f0, i3, i4 crit, fromNet: false, whoAmI)`; npc =
/// `Main.npc[i1]`.
pub const U16_SVC_STRIKE: i32 = player_unit_id(16, 111);
/// Service: int_value = `BannerSystem.NPCtoBanner(Main.npc[i1].BannerID())`.
pub const U16_SVC_NPC_BANNER: i32 = player_unit_id(16, 112);
/// Service: `if (attempt.DidNPCDie()) OnKillNPC(ref attempt, item(i1))` for the attempt of [`U16_SVC_STRIKE`].
pub const U16_SVC_KILL_CHECK: i32 = player_unit_id(16, 113);
/// Service: `TagEffectStack.TryApplyTagToNPC(i1, Main.npc[i2])`.
pub const U16_SVC_TAG: i32 = player_unit_id(16, 114);
/// Service: projectile `Main.projectile[i2]`: i1 = 0 `.melee = true`; i1 = 1 / 2 `.StatusNPC(i3)` and
/// `Projectile.KillOldestJavelin(i2, i4, i3, _tentacleSpikesMax5 / _bloodButchererMax5)`.
pub const U16_SVC_PROJECTILE_OP: i32 = player_unit_id(16, 115);
/// Service: bool_value = `SceneMetrics.NPCBannerBuff[i1]` (unhandled out of range: the managed body throws).
pub const U16_SVC_NPC_BANNER_BUFF: i32 = player_unit_id(16, 116);
/// Service: `Hurt(PlayerDeathReason.ByNPC(i1), i2, i3, i4 pvp, i5 quiet, i6 crit, i7 cooldownCounter)`: the double
/// in ints[0..2] (low, high bits) and float_value.
pub const U16_SVC_HURT_BY_NPC: i32 = player_unit_id(16, 117);
/// Service: `NPC.CatchNPC(i1)`.
pub const U16_SVC_CATCH_NPC: i32 = player_unit_id(16, 118);
/// Service: ints[0..7] = bit set of NPCs with `active && catchItem > 0`.
pub const U16_SVC_CRITTER_CANDIDATES: i32 = player_unit_id(16, 119);
/// Service: bool_value = `Main.dedServ`.
pub const U16_SVC_DED_SERV: i32 = player_unit_id(16, 120);
/// Service: `NetMessage.SendPlayerHurt(i1, PlayerDeathReason.ByPlayer(whoAmI), i2, i3, i4 crit, pvp: true,
/// ImmunityCooldownID.General)`.
pub const U16_SVC_SEND_PLAYER_HURT: i32 = player_unit_id(16, 121);

// `U16_SVC_NPC_FACTS` bits (all of them packed by the host; the unit reads most).
#[allow(dead_code)]
const NB_ACTIVE: i32 = 1 << 0;
const NB_DONT_TAKE_DAMAGE: i32 = 1 << 1;
const NB_FRIENDLY: i32 = 1 << 2;
#[allow(dead_code)]
const NB_TOWN_NPC: i32 = 1 << 3;
const NB_LIKE_A_TOWN_NPC: i32 = 1 << 4; // isLikeATownNPC
const NB_NO_TILE_COLLIDE: i32 = 1 << 5;
const NB_IMMORTAL: i32 = 1 << 6;
const NB_ZAPPING_JELLYFISH: i32 = 1 << 7; // NPCID.Sets.ZappingJellyfish[type]
const NB_HITTABLE_FOR_REWARDS: i32 = 1 << 8; // HittableForOnHitRewards()
const NB_CAN_BE_CHASED: i32 = 1 << 9; // CanBeChasedBy(this)
const NB_LAVA_BAIT: i32 = 1 << 10; // ItemID.Sets.IsLavaBait[catchItem]
const NB_AIM_AT_DUMMIES: i32 = 1 << 11; // DebugOptions.LetProjectilesAimAtTargetDummies

// `state.locals` slots (each entry runs in its own pump state).
const L_NPC: usize = 0; // 0..9: the NPC facts ints (see `Npc::store`)
const L_DAMAGE: usize = 9;
const L_CRIT: usize = 10;
const L_NUM3: usize = 11; // dmgRandomized (NPC) / the DamageVar result (PvP)
const L_NUM4: usize = 12; // dmgDone (NPC) / the Hurt result (PvP)
const L_FLAG: usize = 13;
const L_RET: usize = 14; // the phase the bee spawner returns to
const L_BEE_N: usize = 15;
const L_BEE_J: usize = 16;
const L_BEE_TYPE: usize = 17;
const L_BEE_DMG: usize = 18;
const L_LOOP: usize = 19;
const L_BUFF_NUM: usize = 20;
const L_BEE_BASE: usize = 21;
const L_MASK: usize = 24; // 24..32: a candidate bit set
// `state.locals_f` slots.
const LF_NPC: usize = 0; // 0..6: the NPC facts floats
const LF_ARMOR_PCT: usize = 6;
const LF_LOC1_X: usize = 7;
const LF_LOC1_Y: usize = 8;
const LF_BEE_VX: usize = 9;
const LF_BEE_VY: usize = 10;
const LF_A: usize = 11; // 11..15: a velocity and a center carried over a yield
const LF_B: usize = 12;
const LF_C: usize = 13;
const LF_D: usize = 14;

// ---------------------------------------------------------------------------------------------------------------------
// Helpers.

fn need(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

fn rng_err(_: ()) -> i32 {
    PLAYER_ERR_RNG
}

fn svc(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in ints.iter().take(7).enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().take(8).enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// SPAWN_PROJECTILE: `Projectile.NewProjectile(source, x, y, vx, vy, type, damage, kb, owner, ai0, ai1)`.
#[allow(clippy::too_many_arguments)]
fn spawn(source: i32, a: i32, b: i32, pos: (f32, f32), vel: (f32, f32), type_: i32, damage: i32, kb: f32, owner: i32, ai0: f32, ai1: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    c.floats[0] = pos.0;
    c.floats[1] = pos.1;
    c.floats[2] = vel.0;
    c.floats[3] = vel.1;
    c.floats[4] = kb;
    c.floats[5] = ai0;
    c.floats[6] = ai1;
    c.ints[0] = type_;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c.ints[3] = source;
    c.ints[4] = a;
    c.ints[5] = b;
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number)`.
fn net_send(msg: i32, number: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c
}

fn item(ctx: &PlayerContext, row: i32) -> Result<ItemRecord, i32> {
    ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)
}

/// `Rectangle.Intersects`.
fn intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0].wrapping_add(a[2]) && a[0] < b[0].wrapping_add(b[2]) && b[1] < a[1].wrapping_add(a[3]) && a[1] < b[1].wrapping_add(b[3])
}

/// `Rectangle.Intersect(a, b)`.
fn intersect(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    if !intersects(a, b) {
        return [0; 4];
    }
    let right = a[0].wrapping_add(a[2]).min(b[0].wrapping_add(b[2]));
    let left = a[0].max(b[0]);
    let top = a[1].max(b[1]);
    let bottom = a[1].wrapping_add(a[3]).min(b[1].wrapping_add(b[3]));
    [left, top, right.wrapping_sub(left), bottom.wrapping_sub(top)]
}

/// `Rectangle.Center` (ints).
fn rect_center(r: [i32; 4]) -> (i32, i32) {
    (r[0].wrapping_add(r[2] / 2), r[1].wrapping_add(r[3] / 2))
}

/// `Vector2.Normalize` (FNA: a reciprocal of the f32 square root).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

/// `Utils.SafeNormalize(v, default)`.
fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        normalize(x, y)
    }
}

/// `Vector2.Distance`.
fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Utils.ClosestPointOnLine(P, A, B)`.
fn closest_point_on_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let value = (p.0 - a.0, p.1 - a.1);
    let v = (b.0 - a.0, b.1 - a.1);
    let num = v.0 * v.0 + v.1 * v.1;
    let num2 = (value.0 * v.0 + value.1 * v.1) / num;
    if num2 < 0.0 {
        return a;
    }
    if num2 > 1.0 {
        return b;
    }
    (a.0 + v.0 * num2, a.1 + v.1 * num2)
}

/// `Utils.Between(vec, min, max)`.
fn between(v: (f32, f32), min: (f32, f32), max: (f32, f32)) -> bool {
    v.0 >= min.0 && v.0 <= max.0 && v.1 >= min.1 && v.1 <= max.1
}

/// `Utils.LineRectangleDistance(rect, lineStart, lineEnd)`.
fn line_rectangle_distance(r: [i32; 4], a: (f32, f32), b: (f32, f32)) -> f32 {
    let tl = (r[0] as f32, r[1] as f32);
    let tr = (r[0].wrapping_add(r[2]) as f32, r[1] as f32);
    let bl = (r[0] as f32, r[1].wrapping_add(r[3]) as f32);
    let br = (r[0].wrapping_add(r[2]) as f32, r[1].wrapping_add(r[3]) as f32);
    if between(a, tl, br) || between(b, tl, br) {
        return 0.0;
    }
    let d = |p: (f32, f32)| distance(p, closest_point_on_line(p, a, b));
    let (v1, v2, v3, v4) = (d(tl), d(tr), d(bl), d(br));
    cs_min_f32(v1, cs_min_f32(v2, cs_min_f32(v3, v4)))
}

/// `Utils.ClosestPointInRect(r, point)`.
fn closest_point_in_rect(r: [i32; 4], p: (f32, f32)) -> (f32, f32) {
    let mut q = p;
    let (left, right, top, bottom) = (r[0] as f32, r[0].wrapping_add(r[2]) as f32, r[1] as f32, r[1].wrapping_add(r[3]) as f32);
    if q.0 < left {
        q.0 = left;
    }
    if q.0 > right {
        q.0 = right;
    }
    if q.1 < top {
        q.1 = top;
    }
    if q.1 > bottom {
        q.1 = bottom;
    }
    q
}

fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67610; `DebugOptions.NoDamageVar` is false).
fn damage_var(dmg: f32, luck: f32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let roll = |rng: &mut UnifiedRandom| -> Result<f32, i32> { Ok(dmg * (1.0 + rng.next_range(-15, 16).map_err(rng_err)? as f32 * 0.01)) };
    let mut num = roll(rng)?;
    if luck > 0.0 {
        if next_float(rng) < luck {
            let num2 = roll(rng)?;
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && next_float(rng) < -luck {
        let num3 = roll(rng)?;
        if num3 < num {
            num = num3;
        }
    }
    Ok((num as f64).round_ties_even() as i32)
}

/// `ApplyAttackCooldown()` (pristine 44879): `Math.Max(1, (int)((double)itemAnimationMax * 0.33))`.
fn apply_attack_cooldown(r: &mut PlayerRecord) {
    r.attack_cd = std::cmp::max(1, (r.item_animation_max as f64 * 0.33) as i32);
}

/// `Player.CanHit(Entity ent)` (pristine 42944) for an entity at (x, y) of size (w, h).
fn can_hit_entity(r: &PlayerRecord, input: &PlayerWorldInput, ex: f32, ey: f32, ew: i32, eh: i32) -> Result<bool, i32> {
    let grid = |_| PLAYER_ERR_GRID;
    if crate::npc::can_hit_points(r.position_x, r.position_y, r.width, r.height, ex, ey, ew, eh).map_err(grid)? {
        return Ok(true);
    }
    let line = |a: (f32, f32), b: (f32, f32)| crate::tile_grid::projectile_can_hit_line(a.0, a.1, 0, 0, b.0, b.1, 0, 0, input.max_tiles_x, input.max_tiles_y).map_err(grid);
    let (cx, cy) = r.center();
    let ox = (r.direction.wrapping_mul(r.width) / 2) as f32;
    let start = (cx + ox, cy + r.grav_dir * (-r.height) as f32 / 3.0);
    let (ecx, ecy) = (ex + ew as f32 / 2.0, ey + eh as f32 / 2.0);
    if line(start, (ecx + 0.0, ecy + (-eh / 3) as f32))? || line(start, (ecx, ecy))? {
        return Ok(true);
    }
    line((cx + ox, cy + 0.0), (ecx + 0.0, ecy + (eh / 3) as f32))
}

/// `Player.MountedCenter`.
fn mounted_center(r: &PlayerRecord, f: &PlayerFacts) -> (f32, f32) {
    let base_height = (r.height - f.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + f.height_offset_hitbox_center())
}

/// The point `GetPointOnSwungItemPath(70f, 70f, normalized, scale, ...)` (pristine 45204) hands to
/// `RotatedRelativePoint`.
fn swung_item_path_point(r: &PlayerRecord, normalized: f32, scale: f32) -> (f32, f32) {
    let num = ((70.0f32 * 70.0f32 + 70.0f32 * 70.0f32) as f64).sqrt() as f32;
    let half_pi = std::f32::consts::PI / 2.0;
    let mut num2 = (if r.direction == 1 { 1.0f32 } else { 0.0 }) * half_pi;
    if r.grav_dir == -1.0 {
        num2 += half_pi * r.direction as f32;
    }
    let rot = r.item_rotation as f64;
    let (ox, oy) = crate::npc::rotated_by(rot.cos() as f32, rot.sin() as f32, (3.926991f32 + num2) as f64);
    (r.item_location_x + ox * num * normalized * scale, r.item_location_y + oy * num * normalized * scale)
}

fn mask_bit(state: &PlayerState, i: usize) -> bool {
    let locals = state.locals;
    locals.get(L_MASK + i / 32).is_some_and(|w| (*w as u32) & (1u32 << (i % 32)) != 0)
}

fn store_mask(state: &mut PlayerState, h: &PlayerHostResult) {
    let ints = h.ints;
    let mut locals = state.locals;
    locals[L_MASK..L_MASK + 8].copy_from_slice(&ints);
    state.locals = locals;
}

/// The NPC facts of `U16_SVC_NPC_FACTS`, kept in `locals[L_NPC..]` / `locals_f[LF_NPC..]` across yields.
#[derive(Clone, Copy, Debug, Default)]
struct Npc {
    bits: i32,
    type_: i32,
    life: i32,
    life_max: i32,
    width: i32,
    height: i32,
    catch_item: i32,
    damage: i32,
    immune: i32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    value: f32,
    ai2: f32,
}

impl Npc {
    fn from_host(h: &PlayerHostResult) -> Self {
        let (i, f) = (h.ints, h.floats);
        Self { bits: h.int_value, type_: i[0], life: i[1], life_max: i[2], width: i[3], height: i[4], catch_item: i[5], damage: i[6], immune: i[7], x: f[0], y: f[1], vx: f[2], vy: f[3], value: f[4], ai2: f[5] }
    }
    fn store(&self, state: &mut PlayerState) {
        let (mut i, mut f) = (state.locals, state.locals_f);
        i[L_NPC..L_NPC + 9].copy_from_slice(&[self.bits, self.type_, self.life, self.life_max, self.width, self.height, self.catch_item, self.damage, self.immune]);
        f[LF_NPC..LF_NPC + 6].copy_from_slice(&[self.x, self.y, self.vx, self.vy, self.value, self.ai2]);
        state.locals = i;
        state.locals_f = f;
    }
    fn load(state: &PlayerState) -> Self {
        let i = state.locals;
        let f = state.locals_f;
        Self { bits: i[0], type_: i[1], life: i[2], life_max: i[3], width: i[4], height: i[5], catch_item: i[6], damage: i[7], immune: i[8], x: f[0], y: f[1], vx: f[2], vy: f[3], value: f[4], ai2: f[5] }
    }
    fn has(&self, bit: i32) -> bool {
        self.bits & bit != 0
    }
    fn center(&self) -> (f32, f32) {
        (self.x + self.width as f32 / 2.0, self.y + self.height as f32 / 2.0)
    }
    /// `npc.Hitbox` / `new Rectangle((int)position.X, (int)position.Y, width, height)`.
    fn hitbox(&self) -> [i32; 4] {
        [self.x as i32, self.y as i32, self.width, self.height]
    }
}

fn npc_facts(npc: i32) -> PlayerCommand {
    svc(U16_SVC_NPC_FACTS, &[npc], &[])
}

fn hurt_by_npc(npc: i32, damage: i32, dir: i32, cooldown: i32) -> PlayerCommand {
    svc(U16_SVC_HURT_BY_NPC, &[npc, damage, dir, 0, 0, 0, cooldown], &[])
}

fn host_double(h: &PlayerHostResult) -> f64 {
    let i = h.ints;
    ints_to_f64(i[0], i[1])
}

// ---------------------------------------------------------------------------------------------------------------------
// Cooldowns (ported earlier).

/// `ResetMeleeHitCooldowns()` (pristine 44650, `update` false) and `UpdateMeleeHitCooldowns()` (44658, `update` true):
/// both only for the local player.
fn melee_hit_cooldowns(state: &mut PlayerState, update: bool) -> Result<PlayerCommand, i32> {
    if state.input.my_player == state.record.who_am_i {
        let mut cooldowns = state.record.melee_npc_hit_cooldown;
        for c in cooldowns.iter_mut() {
            *c = if update { c.wrapping_sub(1) } else { 0 };
        }
        state.record.melee_npc_hit_cooldown = cooldowns;
    }
    finish(state, done())
}

/// `meleeNPCHitCooldown[npcIndex]`, or the error that makes the host run the managed body (which throws the same
/// IndexOutOfRangeException pristine would).
fn cooldown_slot(npc: i32) -> Result<usize, i32> {
    usize::try_from(npc).ok().filter(|&i| i < 200).ok_or(PLAYER_ERR_BAD_ARGUMENT)
}

/// `CanHitNPCWithMeleeHit(int npcIndex)` (pristine 44669).
fn can_hit_npc_with_melee_hit(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let i = cooldown_slot(ArgReader::args(state).int()?)?;
    let ok = { state.record.melee_npc_hit_cooldown }[i] <= 0;
    let c = OutWriter::done().bool(ok).build()?;
    finish(state, c)
}

/// `SetMeleeHitCooldown(int npcIndex, int timeInFrames)` (pristine 44674).
fn set_melee_hit_cooldown(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let i = cooldown_slot(a.int()?)?;
    let frames = a.int()?;
    write_cooldown(&mut state.record, i, frames);
    finish(state, done())
}

fn write_cooldown(r: &mut PlayerRecord, i: usize, frames: i32) {
    let mut cooldowns = r.melee_npc_hit_cooldown;
    cooldowns[i] = frames;
    r.melee_npc_hit_cooldown = cooldowns;
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_GetMeleeHitbox (pristine 45570).

fn get_melee_hitbox(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let frame = a.rect()?;
    match state.phase {
        0 => {
            item(ctx, row)?;
            yield_at(state, 1, svc(U16_SVC_DED_SERV, &[], &[]))
        }
        1 => {
            state.scratch[0] = need(host)?.bool_value as i32;
            let c = OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(row).build()?;
            yield_at(state, 2, c)
        }
        2 => {
            let scale = need(host)?.float_value;
            let s = item(ctx, row)?;
            let r = &state.record;
            let (lx, ly) = (r.item_location_x as i32, r.item_location_y as i32);
            let mut rect = [lx, ly, 32, 32];
            if state.scratch[0] == 0 {
                let (mut num, mut num2) = (frame[2], frame[3]);
                let d = match s.type_ {
                    5094 | 5095 => 10,
                    5096 => 12,
                    5097 => 8,
                    _ => 0,
                };
                num -= d;
                num2 -= d;
                rect = [lx, ly, num, num2];
            }
            rect[2] = (rect[2] as f32 * scale) as i32;
            rect[3] = (rect[3] as f32 * scale) as i32;
            let dir = r.direction;
            let grav = r.grav_dir;
            if dir == -1 {
                rect[0] -= rect[2];
            }
            if grav == 1.0 {
                rect[1] -= rect[3];
            }
            let anim = r.item_animation as f64;
            let max = r.item_animation_max as f64;
            let mut dont_attack = false;
            if s.use_style == 1 {
                if anim < max * 0.333 {
                    if dir == -1 {
                        rect[0] -= (rect[2] as f64 * 1.4 - rect[2] as f64) as i32;
                    }
                    rect[2] = (rect[2] as f64 * 1.4) as i32;
                    rect[1] += (rect[3] as f64 * 0.5 * grav as f64) as i32;
                    rect[3] = (rect[3] as f64 * 1.1) as i32;
                } else if !(anim < max * 0.666) {
                    if dir == 1 {
                        rect[0] -= (rect[2] as f64 * 1.2) as i32;
                    }
                    rect[2] *= 2;
                    rect[1] -= ((rect[3] as f64 * 1.4 - rect[3] as f64) * grav as f64) as i32;
                    rect[3] = (rect[3] as f64 * 1.4) as i32;
                }
            } else if s.use_style == 3 {
                if anim > max * 0.666 {
                    dont_attack = true;
                } else {
                    if dir == -1 {
                        rect[0] -= (rect[2] as f64 * 1.4 - rect[2] as f64) as i32;
                    }
                    rect[2] = (rect[2] as f64 * 1.4) as i32;
                    rect[1] += (rect[3] as f64 * 0.6) as i32;
                    rect[3] = (rect[3] as f64 * 0.6) as i32;
                    if s.type_ == 946 || s.type_ == 4707 {
                        rect[3] += 14;
                        rect[2] -= 10;
                        if dir == -1 {
                            rect[0] += 10;
                        }
                    }
                }
            }
            let c = OutWriter::done().bool(dont_attack).rect(rect).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_MeleeHitNPCs (pristine 44679).

fn melee_hit_npcs(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let rect = a.rect()?;
    let original = a.int()?;
    let kb = a.float()?;
    let mut host = host;
    let mut fast_loc2: Option<(f32, f32)> = None; // the native RotatedRelativePoint answer of arm 13, read by arm 14
    loop {
        let h = host.take();
        match state.phase {
            0 => {
                // Every test is pure and attackCD only grows in the loop: nothing can pass while it is positive.
                if state.record.attack_cd > 0 {
                    return finish(state, done());
                }
                return yield_at(state, 1, svc(U16_SVC_MELEE_CANDIDATES, &[], &[]));
            }
            1 => {
                store_mask(state, need(h)?);
                state.locals[L_LOOP] = 0;
                state.phase = 2;
            }
            2 => {
                let mut i = state.locals[L_LOOP];
                while i < NPC_SLOTS as i32 {
                    let k = i as usize;
                    if mask_bit(state, k) && { state.record.melee_npc_hit_cooldown }[k] <= 0 && state.record.attack_cd <= 0 {
                        break;
                    }
                    i += 1;
                }
                if i >= NPC_SLOTS as i32 {
                    return finish(state, done());
                }
                state.locals[L_LOOP] = i;
                let shifted = ctx.npc(i).is_some_and(|n| n.net_offset_x != 0.0 || n.net_offset_y != 0.0);
                state.locals[L_FLAG] = shifted as i32;
                if shifted {
                    return yield_at(state, 3, svc(U16_SVC_NET_OFFSET, &[i, 1], &[]));
                }
                state.phase = 3;
            }
            3 => {
                let c = OutWriter::call_entry(PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC).item(row).rect(rect).int(original).float(kb).int(state.locals[L_LOOP]).build()?;
                return yield_at(state, 4, c);
            }
            4 => {
                need(h)?;
                if state.locals[L_FLAG] != 0 {
                    return yield_at(state, 5, svc(U16_SVC_NET_OFFSET, &[state.locals[L_LOOP], -1], &[]));
                }
                state.phase = 5;
            }
            5 => {
                state.locals[L_LOOP] += 1;
                state.phase = 2;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ProcessHitAgainstNPC (pristine 44701) and ApplyNPCOnHitEffects (44892): phases 0..=99 the hit, 100..=199 the on-hit
// effects, 200.. after them, 500.. the bee spawner (shared with the PvP hit).

const P_BEES: u16 = 500;

fn process_hit_against_npc(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let rect = a.rect()?;
    let original = a.int()?;
    let kb = a.float()?;
    let npc = a.int()?;
    let mut host = host;
    let mut fast_loc2: Option<(f32, f32)> = None; // the native RotatedRelativePoint answer of arm 13, read by arm 14
    loop {
        let h = host.take();
        let phase = state.phase;
        if phase >= P_BEES {
            if let Some(c) = bees(state, h, ctx, rng, row, rect)? {
                return Ok(c);
            }
            continue;
        }
        match phase {
            0 => {
                item(ctx, row)?;
                return yield_at(state, 1, npc_facts(npc));
            }
            1 => {
                let n = Npc::from_host(need(h)?);
                n.store(state);
                if n.has(NB_DONT_TAKE_DAMAGE) {
                    state.phase = 3;
                    continue;
                }
                return yield_at(state, 2, OutWriter::call(PLAYER_CALL_CAN_NPC_BE_HIT).int(npc).build()?);
            }
            2 => {
                state.phase = if need(h)?.bool_value != 0 { 10 } else { 3 };
            }
            3 => {
                // Not hittable: only a zapping jellyfish hurts back.
                let n = Npc::load(state);
                if n.has(NB_ZAPPING_JELLYFISH) && intersects(rect, n.hitbox()) && (n.has(NB_NO_TILE_COLLIDE) || can_hit_entity(&state.record, ctx.input, n.x, n.y, n.width, n.height)?) {
                    return yield_at(state, 4, OutWriter::call_entry(PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH).int(npc).build()?);
                }
                return finish(state, done());
            }
            4 => {
                need(h)?;
                return finish(state, done());
            }
            10 => {
                let n = Npc::load(state);
                let s = item(ctx, row)?;
                let r = &state.record;
                if n.has(NB_FRIENDLY) && (n.type_ != 22 || r.kill_guide == 0) && (n.type_ != 54 || r.kill_clothier == 0) && (!n.has(NB_LIKE_A_TOWN_NPC) || (s.type_ != 5129 && s.type_ != 3351)) {
                    return finish(state, done());
                }
                state.locals[L_FLAG] = intersects(rect, n.hitbox()) as i32;
                if s.type_ == 121 {
                    return yield_at(state, 11, OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(row).build()?);
                }
                state.phase = 15;
            }
            11 => {
                let p = swung_item_path_point(&state.record, 0.0, need(h)?.float_value);
                // Plan 72 10b-8 last stop: RotatedRelativePoint native unless sitting or sleeping (was always the CALL 519).
                if let Some(loc) = super::u63_small::rotated_relative_point(&state.record, &state.facts, p, false, true, 0) {
                    state.locals_f[LF_LOC1_X] = loc.0;
                    state.locals_f[LF_LOC1_Y] = loc.1;
                    return yield_at(state, 13, OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(row).build()?);
                }
                return yield_at(state, 12, OutWriter::call(PLAYER_CALL_ROTATED_RELATIVE_POINT).vec2(p).bool(false).bool(true).int(0).build()?);
            }
            12 => {
                let loc = ArgReader::outputs(need(h)?).vec2()?;
                state.locals_f[LF_LOC1_X] = loc.0;
                state.locals_f[LF_LOC1_Y] = loc.1;
                return yield_at(state, 13, OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(row).build()?);
            }
            13 => {
                let p = swung_item_path_point(&state.record, 0.9, need(h)?.float_value);
                if let Some(loc2) = super::u63_small::rotated_relative_point(&state.record, &state.facts, p, false, true, 0) {
                    fast_loc2 = Some(loc2);
                    state.phase = 14;
                    continue;
                }
                return yield_at(state, 14, OutWriter::call(PLAYER_CALL_ROTATED_RELATIVE_POINT).vec2(p).bool(false).bool(true).int(0).build()?);
            }
            14 => {
                let loc2 = match fast_loc2.take() {
                    Some(v) => v,
                    None => ArgReader::outputs(need(h)?).vec2()?,
                };
                let loc = (state.locals_f[LF_LOC1_X], state.locals_f[LF_LOC1_Y]);
                let n = Npc::load(state);
                let flag2 = line_rectangle_distance(n.hitbox(), loc, loc2) <= 16.0;
                let flag = state.locals[L_FLAG] != 0;
                state.locals[L_FLAG] = (if state.record.spawn_volcano_explosion == 0 { flag | flag2 } else { flag2 }) as i32;
                state.phase = 15;
            }
            15 => {
                let n = Npc::load(state);
                if state.locals[L_FLAG] == 0 || (!n.has(NB_NO_TILE_COLLIDE) && !can_hit_entity(&state.record, ctx.input, n.x, n.y, n.width, n.height)?) {
                    return finish(state, done());
                }
                let s = item(ctx, row)?;
                let c = OutWriter::call(PLAYER_CALL_APPLY_RAPID_ATTACK_BONUS).int(original).int(s.type_).bool(!n.has(NB_IMMORTAL)).build()?;
                return yield_at(state, 16, c);
            }
            16 => {
                let mut damage = need(h)?.int_value;
                let n = Npc::load(state);
                if n.has(NB_LIKE_A_TOWN_NPC) && item(ctx, row)?.type_ == 3351 {
                    damage = 1;
                }
                state.locals[L_DAMAGE] = damage;
                state.locals[L_CRIT] = 0;
                return yield_at(state, 17, OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_CRIT).item(row).build()?);
            }
            17 => {
                let weapon_crit = need(h)?.int_value;
                if rng.next_range(1, 101).map_err(rng_err)? <= weapon_crit {
                    state.locals[L_CRIT] = 1;
                }
                let n = Npc::load(state);
                let c = OutWriter::call(PLAYER_CALL_TRY_CONSUMING_TIMER_CRIT).rect(intersect(rect, n.hitbox())).bool(state.locals[L_CRIT] != 0).build()?;
                return yield_at(state, 18, c);
            }
            18 => {
                state.locals[L_CRIT] = (need(h)?.bool_value != 0) as i32;
                return yield_at(state, 19, svc(U16_SVC_BANNER_EFFECT, &[npc], &[]));
            }
            19 => {
                let hh = need(h)?;
                if hh.bool_value != 0 {
                    state.locals[L_DAMAGE] = (state.locals[L_DAMAGE] as f32 * hh.float_value) as i32;
                }
                if state.record.parry_damage_buff != 0 && item(ctx, row)?.melee != 0 {
                    state.locals[L_DAMAGE] = state.locals[L_DAMAGE].wrapping_mul(5);
                    state.record.parry_damage_buff = 0;
                    return yield_at(state, 20, OutWriter::call(PLAYER_CALL_CLEAR_BUFF).int(198).build()?);
                }
                state.phase = 20;
            }
            20 => {
                let n = Npc::load(state);
                let t = item(ctx, row)?.type_;
                if t == 426 && n.life as f32 >= n.life_max as f32 * 0.9 {
                    state.locals[L_DAMAGE] = (state.locals[L_DAMAGE] as f32 * 2.5) as i32;
                }
                if t == 5096 {
                    state.locals[L_BUFF_NUM] = 0;
                    return yield_at(state, 21, OutWriter::call(PLAYER_CALL_FIND_BUFF_INDEX).int(26).build()?);
                }
                state.phase = 24;
            }
            21 | 22 | 23 => {
                if need(h)?.int_value != -1 {
                    state.locals[L_BUFF_NUM] = (phase - 20) as i32;
                }
                if phase < 23 {
                    let buff = if phase == 21 { 206 } else { 207 };
                    return yield_at(state, phase + 1, OutWriter::call(PLAYER_CALL_FIND_BUFF_INDEX).int(buff).build()?);
                }
                let num2 = 1.0f32 + 0.05 * state.locals[L_BUFF_NUM] as f32;
                state.locals[L_DAMAGE] = (state.locals[L_DAMAGE] as f32 * num2) as i32;
                state.phase = 24;
            }
            24 => {
                if item(ctx, row)?.type_ == 671 {
                    let (cx, cy) = rect_center(rect);
                    return yield_at(state, 25, svc(U16_SVC_KEY_BRAND, &[npc, state.locals[L_DAMAGE]], &[cx as f32, cy as f32]));
                }
                state.phase = 26;
            }
            25 => {
                state.locals[L_DAMAGE] = need(h)?.int_value;
                state.phase = 26;
            }
            26 => {
                if state.record.acc_pyroclast != 0 {
                    return yield_at(state, 27, svc(U16_SVC_SNAPPING_STONE, &[npc, state.locals[L_DAMAGE], row], &[]));
                }
                state.phase = 28;
            }
            27 => {
                state.locals[L_DAMAGE] = need(h)?.int_value;
                state.phase = 28;
            }
            28 => {
                let n = Npc::load(state);
                let t = item(ctx, row)?.type_;
                let mut num3 = damage_var(state.locals[L_DAMAGE] as f32, state.record.luck, rng)?;
                let mut pct = 0.0f32;
                if t == 5129 && n.has(NB_LIKE_A_TOWN_NPC) {
                    pct = 1.0;
                    num3 = num3.wrapping_mul(2);
                    if n.type_ == 18 {
                        num3 = num3.wrapping_mul(2);
                    }
                }
                state.locals[L_NUM3] = num3;
                state.locals_f[LF_ARMOR_PCT] = pct;
                if t == 3258 {
                    return yield_at(state, 29, particle(3258, npc));
                }
                state.phase = 29;
            }
            29 => {
                if item(ctx, row)?.type_ == 5382 {
                    return yield_at(state, 30, particle(5382, npc));
                }
                state.phase = 30;
            }
            30 => {
                let n = Npc::load(state);
                if item(ctx, row)?.type_ == 3351 && n.type_ != 488 && n.life_max > 5 {
                    let dir = state.record.direction as f32;
                    let vx = (2.0f32 + next_float(rng) * 2.0) * dir;
                    let vy = -2.0f32 - next_float(rng) * 2.0;
                    let ox = rng.next_max(n.width).map_err(rng_err)?;
                    let oy = rng.next_max(n.height).map_err(rng_err)?;
                    state.locals_f[LF_A] = vx;
                    state.locals_f[LF_B] = vy;
                    state.locals_f[LF_C] = n.x + ox as f32;
                    state.locals_f[LF_D] = n.y + oy as f32;
                    return yield_at(state, 31, OutWriter::call(PLAYER_CALL_ROLL_BAD_LUCK).int(25).build()?);
                }
                state.phase = 33;
            }
            31 => {
                let stack = 1i32.wrapping_add(need(h)?.int_value);
                let f = state.locals_f;
                return yield_at(state, 32, svc(U16_SVC_REQUEST_ITEM, &[0, 71, stack, npc], &[f[LF_A], f[LF_B], f[LF_C], f[LF_D]]));
            }
            32 => {
                need(h)?;
                return yield_at(state, 33, particle(3351, npc));
            }
            33 => {
                if item(ctx, row)?.type_ == 5129 {
                    return yield_at(state, 34, particle(5129, npc));
                }
                state.phase = 34;
            }
            34 => {
                let t = item(ctx, row)?.type_;
                if t == 1166 || t == 1320 {
                    let r = &state.record;
                    let x = rect[0].wrapping_add(rng.next_max(rect[2]).map_err(rng_err)?);
                    let y = rect[1].wrapping_add(rng.next_max(rect[3] / 2).map_err(rng_err)?);
                    let dir = r.direction as f32;
                    let vx = dir * (1.0 + next_float(rng) * 5.0);
                    let vy = -1.0f32 - next_float(rng) * 3.0;
                    let damage2 = (original as f64 * 0.75) as i32;
                    return yield_at(state, 35, spawn(PROJ_SOURCE_ITEM, row, 0, (x as f32, y as f32), (vx, vy), 1111, damage2, kb, ctx.input.my_player, 0.0, 0.0));
                }
                state.phase = 35;
            }
            35 => {
                let t = item(ctx, row)?.type_;
                return yield_at(state, 36, OutWriter::call(PLAYER_CALL_STATUS_TO_NPC).int(t).int(npc).build()?);
            }
            36 => {
                need(h)?;
                // `nPC.life` is read again here: Key Brand and the snapping stone may have struck the NPC since.
                if item(ctx, row)?.type_ == 671 || state.record.acc_pyroclast != 0 {
                    return yield_at(state, 37, npc_facts(npc));
                }
                state.phase = 38;
            }
            37 => {
                Npc::from_host(need(h)?).store(state);
                state.phase = 38;
            }
            38 => {
                if Npc::load(state).life > 5 {
                    return yield_at(state, 39, svc(U16_SVC_ON_HIT, &[0, npc], &[]));
                }
                state.phase = 39;
            }
            39 => {
                if state.record.melee_enchant == 6 {
                    state.locals[L_NUM3] = (state.locals[L_NUM3] as f32 * 1.05f32) as i32;
                }
                let melee = item(ctx, row)?.melee != 0;
                return yield_at(state, 40, OutWriter::call(PLAYER_CALL_GET_ARMOR_PENETRATION).bool(melee).build()?);
            }
            40 => {
                let pen = need(h)?.int_value;
                return yield_at(state, 41, svc(U16_SVC_ARMOR_PENETRATION, &[npc, pen], &[state.locals_f[LF_ARMOR_PCT]]));
            }
            41 => {
                state.locals[L_NUM3] = state.locals[L_NUM3].wrapping_add(need(h)?.int_value);
                let t = item(ctx, row)?.type_;
                let c = svc(U16_SVC_STRIKE, &[npc, state.locals[L_NUM3], state.record.direction, state.locals[L_CRIT], t], &[kb]);
                return yield_at(state, 42, c);
            }
            42 => {
                state.locals[L_NUM4] = need(h)?.int_value;
                state.phase = 100;
            }
            // ApplyNPCOnHitEffects(sItem, itemRectangle, damage, knockBack, nPC, num3, num4).
            100 => return yield_at(state, 101, npc_facts(npc)),
            101 => {
                let n = Npc::from_host(need(h)?);
                n.store(state);
                let flag = !n.has(NB_IMMORTAL) || (n.type_ == 488 && n.has(NB_AIM_AT_DUMMIES));
                state.locals[L_FLAG] = flag as i32;
                let it = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
                if flag && it.set(PLAYER_ITEM_SET_UNIQUE_TAG_EFFECT) {
                    return yield_at(state, 102, svc(U16_SVC_TAG, &[it.record.type_, npc], &[]));
                }
                state.phase = 102;
            }
            102 => {
                if item(ctx, row)?.type_ == 3211 {
                    let n = Npc::load(state);
                    let r = &state.record;
                    let vx = r.direction.wrapping_mul(100).wrapping_add(rng.next_range(-25, 26).map_err(rng_err)?) as f32;
                    let vy = rng.next_range(-75, 76).map_err(rng_err)? as f32;
                    let (mut vx, mut vy) = normalize(vx, vy);
                    let m = rng.next_range(30, 41).map_err(rng_err)? as f32 * 0.1f32;
                    vx *= m;
                    vy *= m;
                    let px = rect[0].wrapping_add(rng.next_max(rect[2]).map_err(rng_err)?) as f32;
                    let py = rect[1].wrapping_add(rng.next_max(rect[3]).map_err(rng_err)?) as f32;
                    let (cx, cy) = n.center();
                    let pos = (vector_div(px + cx * 2.0, 3.0), vector_div(py + cy * 2.0, 3.0));
                    let damage = (state.locals[L_DAMAGE] as f64 * 0.5) as i32;
                    return yield_at(state, 103, spawn(PROJ_SOURCE_ITEM, row, 0, pos, (vx, vy), 524, damage, kb * 0.7, r.who_am_i, 0.0, 0.0));
                }
                state.phase = 103;
            }
            103 => {
                let flag = state.locals[L_FLAG] != 0;
                let r = &mut state.record;
                if r.beetle_offense != 0 && flag {
                    r.beetle_counter += state.locals[L_NUM4] as f32;
                    r.beetle_countdown = 0;
                }
                if r.melee_enchant == 7 {
                    let n = Npc::load(state);
                    return yield_at(state, 104, spawn(PROJ_SOURCE_MISC, 8, 0, n.center(), (n.vx, n.vy), 289, 0, 0.0, state.record.who_am_i, 0.0, 0.0));
                }
                state.phase = 104;
            }
            104 => {
                if item(ctx, row)?.type_ == 3106 {
                    state.record.stealth = 1.0;
                    if ctx.input.net_mode == 1 {
                        return yield_at(state, 105, net_send(84, state.record.who_am_i));
                    }
                }
                state.phase = 105;
            }
            105 => {
                // TentacleSpike_TrySpiking.
                let n = Npc::load(state);
                let r = &state.record;
                if item(ctx, row)?.type_ == 5094 && r.spawn_tentacle_spikes != 0 && ctx.input.my_player == r.who_am_i && n.has(NB_CAN_BE_CHASED) {
                    let (pos, vel) = javelin_shot(r, &state.facts, &n, None);
                    let c = spawn(PROJ_SOURCE_ITEM, row, 0, pos, vel, 971, state.locals[L_DAMAGE], kb, r.who_am_i, 1.0, npc as f32);
                    return yield_at(state, 106, c);
                }
                state.phase = 108;
            }
            106 => {
                let proj = need(h)?.int_value;
                return yield_at(state, 107, svc(U16_SVC_PROJECTILE_OP, &[1, proj, npc, 971], &[]));
            }
            107 => {
                need(h)?;
                state.record.spawn_tentacle_spikes = 0;
                state.phase = 108;
            }
            108 => {
                // BloodButcherer_TryButchering.
                let n = Npc::load(state);
                let r = &state.record;
                if item(ctx, row)?.type_ == 795 && r.spawn_blood_butcherer != 0 && ctx.input.my_player == r.who_am_i && n.has(NB_CAN_BE_CHASED) {
                    let (pos, vel) = javelin_shot(r, &state.facts, &n, Some(rng));
                    let c = spawn(PROJ_SOURCE_ITEM, row, 0, pos, vel, 975, state.locals[L_DAMAGE], kb, r.who_am_i, 1.0, npc as f32);
                    return yield_at(state, 109, c);
                }
                state.phase = 111;
            }
            109 => {
                let proj = need(h)?.int_value;
                return yield_at(state, 110, svc(U16_SVC_PROJECTILE_OP, &[2, proj, npc, 975], &[]));
            }
            110 => {
                need(h)?;
                state.record.spawn_blood_butcherer = 0;
                state.phase = 111;
            }
            111 => {
                // Volcano_TrySpawningVolcano(npc, sItem, (int)((float)damage * 0.75f), knockBack, itemRectangle).
                let n = Npc::load(state);
                let r = &state.record;
                if item(ctx, row)?.type_ == 121 && r.spawn_volcano_explosion != 0 && ctx.input.my_player == r.who_am_i && n.has(NB_HITTABLE_FOR_REWARDS) {
                    let damage = (state.locals[L_DAMAGE] as f32 * 0.75f32) as i32;
                    let c = spawn(PROJ_SOURCE_ITEM, row, 0, n.center(), (0.0, -1.0 * r.grav_dir), 978, damage, kb, r.who_am_i, 0.0, 2.0);
                    return yield_at(state, 112, c);
                }
                state.phase = 113;
            }
            112 => {
                need(h)?;
                state.record.spawn_volcano_explosion = 0;
                state.phase = 113;
            }
            113 => {
                // BatBat_TryLifeLeeching(npc).
                let n = Npc::load(state);
                let r = &mut state.record;
                if item(ctx, row)?.type_ == 5097 && r.batbat_can_heal != 0 && r.stat_life < r.stat_life_max2 && n.has(NB_HITTABLE_FOR_REWARDS) {
                    r.batbat_can_heal = 0;
                    heal_life(r, 1);
                    if ctx.input.my_player == r.who_am_i {
                        return yield_at(state, 114, super::u63_small::heal_effect(1));
                    }
                }
                state.phase = 114;
            }
            114 => {
                if item(ctx, row)?.type_ == 1123 && state.locals[L_FLAG] != 0 {
                    bee_setup(state, rng, state.locals[L_NUM3], 115)?;
                    continue;
                }
                state.phase = 115;
            }
            115 => {
                let flag = state.locals[L_FLAG] != 0;
                if item(ctx, row)?.type_ == 155 && flag && state.record.spawn_muramasa_cut != 0 {
                    state.record.spawn_muramasa_cut = 0;
                    let n = Npc::load(state);
                    let c = muramasa_cut(&state.record, &n, rng, row, state.locals[L_NUM3])?;
                    return yield_at(state, 116, c);
                }
                state.phase = 116;
            }
            116 => {
                let n = Npc::load(state);
                if n.value > 0.0 && state.record.has_lucky_coin != 0 && rng.next_max(5).map_err(rng_err)? == 0 {
                    let mut t = 71;
                    if rng.next_max(10).map_err(rng_err)? == 0 {
                        t = 72;
                    }
                    if rng.next_max(100).map_err(rng_err)? == 0 {
                        t = 73;
                    }
                    let stack = rng.next_range(1, 11).map_err(rng_err)?;
                    let dir = state.record.direction as f32;
                    let vx = rng.next_range(10, 31).map_err(rng_err)? as f32 * 0.2f32 * dir;
                    let vy = rng.next_range(-20, 1).map_err(rng_err)? as f32 * 0.2f32;
                    return yield_at(state, 117, svc(U16_SVC_REQUEST_ITEM, &[1, t, stack, npc], &[vx, vy, 0.0, 0.0]));
                }
                state.phase = 200;
            }
            117 => {
                need(h)?;
                state.phase = 200;
            }
            // Back in ProcessHitAgainstNPC.
            200 => return yield_at(state, 201, svc(U16_SVC_NPC_BANNER, &[npc], &[])),
            201 => {
                let banner = need(h)?.int_value;
                if banner >= 0 {
                    state.record.last_creature_hit = banner;
                }
                if state.record.acc_dream_catcher != 0 {
                    return yield_at(state, 202, OutWriter::call(PLAYER_CALL_ADD_DPS).int(state.locals[L_NUM4]).build()?);
                }
                state.phase = 202;
            }
            202 => {
                let slot = cooldown_slot(npc)?;
                let anim = state.record.item_animation;
                write_cooldown(&mut state.record, slot, anim);
                return yield_at(state, 203, svc(U16_SVC_KILL_CHECK, &[row], &[]));
            }
            203 => {
                need(h)?;
                apply_attack_cooldown(&mut state.record);
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

fn particle(item_type: i32, npc: i32) -> PlayerCommand {
    let mut c = presentation(U16_PRESENT_PARTICLE);
    c.ints[1] = item_type;
    c.ints[2] = npc;
    c
}

/// The javelin of `TentacleSpike_TrySpiking` (`rng` None) and `BloodButcherer_TryButchering` (its velocity turned by
/// `NextFloatDirection() * PI * 0.25`): (position, velocity).
fn javelin_shot(r: &PlayerRecord, f: &PlayerFacts, n: &Npc, rng: Option<&mut UnifiedRandom>) -> ((f32, f32), (f32, f32)) {
    let mc = mounted_center(r, f);
    let (cx, cy) = n.center();
    let v = safe_normalize(cx - mc.0, cy - mc.1, 0.0, 0.0);
    let p = closest_point_in_rect(n.hitbox(), mc);
    let pos = (p.0 + v.0, p.1 + v.1);
    let mut vel = ((cx - pos.0) * 0.8, (cy - pos.1) * 0.8);
    if let Some(rng) = rng {
        let angle = (rng.next_double() as f32 * 2.0 - 1.0) * std::f32::consts::PI * 0.25;
        vel = crate::npc::rotated_by(vel.0, vel.1, angle as f64);
    }
    (pos, vel)
}

/// The Muramasa cut of `ApplyNPCOnHitEffects` (pristine 44965): the draws and the spawn command.
fn muramasa_cut(r: &PlayerRecord, n: &Npc, rng: &mut UnifiedRandom, row: i32, dmg_randomized: i32) -> Result<PlayerCommand, i32> {
    rng.next_range(1, 4).map_err(rng_err)?; // num5 = Main.rand.Next(1, 4); num5 = 1;
    let mut hb = n.hitbox();
    hb[0] -= 30;
    hb[1] -= 16;
    hb[2] += 60;
    hb[3] += 32;
    hb[1] -= 8;
    let v3x = hb[0] as f32 + next_float(rng) * hb[2] as f32;
    let v3y = hb[1] as f32 + next_float(rng) * hb[3] as f32;
    let (c4x, c4y) = rect_center(hb);
    let v4 = (c4x as f32, c4y as f32);
    let (sx, sy) = safe_normalize(v4.0 - v3x, v4.1 - v3y, r.direction as f32, r.grav_dir);
    let mut spin = (sx * 8.0, sy * 8.0);
    next_float(rng);
    let sign = (rng.next_max(2).map_err(rng_err)? * 2 - 1) as f32;
    let pi = std::f32::consts::PI;
    let mut num6 = sign * (pi / 5.0 + pi * 4.0 / 5.0 * next_float(rng));
    num6 *= 0.5;
    spin = crate::npc::rotated_by(spin.0, spin.1, 0.7853981852531433);
    let num8 = 30;
    let num9 = 5;
    let num10 = 15;
    let mut v3 = v4;
    for _ in 0..num10 {
        v3 = (v3.0 - spin.0, v3.1 - spin.1);
        spin = crate::npc::rotated_by(spin.0, spin.1, ((0.0 - num6) / num8 as f32) as f64);
    }
    v3 = (v3.0 + n.vx * num9 as f32, v3.1 + n.vy * num9 as f32);
    Ok(spawn(PROJ_SOURCE_ITEM, row, 0, v3, spin, 977, (dmg_randomized as f32 * 0.5f32) as i32, 0.0, r.who_am_i, num6, 0.0))
}

/// The bee count draws of the Bee Keeper (`sItem.type == 1123`); the spawner runs at [`P_BEES`] and returns to `ret`.
fn bee_setup(state: &mut PlayerState, rng: &mut UnifiedRandom, base: i32, ret: u16) -> Result<(), i32> {
    let mut num = rng.next_range(1, 4).map_err(rng_err)?;
    if state.record.strong_bees != 0 && rng.next_max(3).map_err(rng_err)? == 0 {
        num += 1;
    }
    state.locals[L_BEE_N] = num;
    state.locals[L_BEE_J] = 0;
    state.locals[L_BEE_BASE] = base;
    state.locals[L_RET] = ret as i32;
    state.phase = P_BEES;
    Ok(())
}

/// One bee per round: velocity draws, `beeType()`, `beeDamage(base / 3)`, `beeKB(0f)` (reflected CALLs, in pristine's
/// argument order), the spawn at the item rectangle's center, then `.melee = true`. `None`: go on in the caller's loop.
fn bees(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom, row: i32, rect: [i32; 4]) -> Result<Option<PlayerCommand>, i32> {
    match state.phase - P_BEES {
        0 => {
            if state.locals[L_BEE_J] >= state.locals[L_BEE_N] {
                state.phase = u16::try_from(state.locals[L_RET]).map_err(|_| PLAYER_ERR_BAD_STATE)?;
                return Ok(None);
            }
            let dir2 = state.record.direction.wrapping_mul(2) as f32;
            let mut num2 = dir2 + rng.next_range(-35, 36).map_err(rng_err)? as f32 * 0.02f32;
            let mut num3 = rng.next_range(-35, 36).map_err(rng_err)? as f32 * 0.02f32;
            num2 *= 0.2;
            num3 *= 0.2;
            state.locals_f[LF_BEE_VX] = num2;
            state.locals_f[LF_BEE_VY] = num3;
            Ok(Some(yield_at(state, P_BEES + 1, OutWriter::call(PLAYER_CALL_BEE_TYPE).build()?)?))
        }
        1 => {
            state.locals[L_BEE_TYPE] = need(h)?.int_value;
            Ok(Some(yield_at(state, P_BEES + 2, OutWriter::call(PLAYER_CALL_BEE_DAMAGE).int(state.locals[L_BEE_BASE] / 3).build()?)?))
        }
        2 => {
            state.locals[L_BEE_DMG] = need(h)?.int_value;
            Ok(Some(yield_at(state, P_BEES + 3, OutWriter::call(PLAYER_CALL_BEE_KB).float(0.0).build()?)?))
        }
        3 => {
            let kb = need(h)?.float_value;
            item(ctx, row)?;
            let (cx, cy) = rect_center(rect);
            let f = state.locals_f;
            let c = spawn(PROJ_SOURCE_ITEM, row, 0, (cx as f32, cy as f32), (f[LF_BEE_VX], f[LF_BEE_VY]), state.locals[L_BEE_TYPE], state.locals[L_BEE_DMG], kb, state.record.who_am_i, 0.0, 0.0);
            Ok(Some(yield_at(state, P_BEES + 4, c)?))
        }
        4 => {
            let proj = need(h)?.int_value;
            Ok(Some(yield_at(state, P_BEES + 5, svc(U16_SVC_PROJECTILE_OP, &[0, proj], &[]))?))
        }
        5 => {
            need(h)?;
            state.locals[L_BEE_J] += 1;
            state.phase = P_BEES;
            Ok(None)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_MeleeHitPVP (pristine 44506).

fn melee_hit_pvp(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let rect = a.rect()?;
    let damage = a.int()?;
    let kb = a.float()?;
    let mut host = host;
    loop {
        let h = host.take();
        let phase = state.phase;
        if phase >= P_BEES {
            if let Some(c) = bees(state, h, ctx, rng, row, rect)? {
                return Ok(c);
            }
            continue;
        }
        match phase {
            0 => {
                if state.record.hostile == 0 {
                    return finish(state, done());
                }
                return yield_at(state, 1, svc(U16_SVC_PVP_CANDIDATES, &[], &[]));
            }
            1 => {
                store_mask(state, need(h)?);
                state.locals[L_LOOP] = 0;
                state.phase = 2;
            }
            2 => {
                let r = state.record;
                let mut i = state.locals[L_LOOP];
                let mut found = false;
                while i < PLAYER_SLOTS as i32 {
                    if i != r.who_am_i && mask_bit(state, i as usize) {
                        let p = ctx.player(i).ok_or(PLAYER_ERR_TABLE)?;
                        let team_ok = !(r.team != 0 && r.team == p.team);
                        if team_ok && intersects(rect, [p.position_x as i32, p.position_y as i32, p.width, p.height]) && can_hit_entity(&r, ctx.input, p.position_x, p.position_y, p.width, p.height)? {
                            found = true;
                            break;
                        }
                    }
                    i += 1;
                }
                if !found {
                    return finish(state, done());
                }
                state.locals[L_LOOP] = i;
                state.locals[L_CRIT] = (rng.next_range(1, 101).map_err(rng_err)? <= 10) as i32;
                state.locals[L_NUM3] = damage_var(damage as f32, r.luck, rng)?;
                let t = item(ctx, row)?.type_;
                return yield_at(state, 3, OutWriter::call(PLAYER_CALL_STATUS_TO_PLAYER_PVP).int(t).int(i).build()?);
            }
            3 => {
                need(h)?;
                return yield_at(state, 4, svc(U16_SVC_ON_HIT, &[1, state.locals[L_LOOP]], &[]));
            }
            4 => {
                need(h)?;
                let mut c = PlayerCommand::new(PLAYER_CMD_HIT_PLAYER);
                c.ints[0] = state.locals[L_LOOP];
                c.ints[1] = state.locals[L_NUM3];
                c.ints[2] = state.record.direction;
                c.ints[3] = 1;
                c.ints[4] = 0;
                c.ints[5] = state.locals[L_CRIT];
                c.ints[6] = -1;
                return yield_at(state, 5, c);
            }
            5 => {
                state.locals[L_NUM4] = need(h)?.float_value as f64 as i32;
                let held = item(ctx, held_row(state))?;
                if held.type_ == 3211 {
                    let p = ctx.player(state.locals[L_LOOP]).ok_or(PLAYER_ERR_TABLE)?;
                    let r = &state.record;
                    let vx = r.direction.wrapping_mul(100).wrapping_add(rng.next_range(-25, 26).map_err(rng_err)?) as f32;
                    let vy = rng.next_range(-75, 76).map_err(rng_err)? as f32;
                    let (mut vx, mut vy) = normalize(vx, vy);
                    let m = rng.next_range(30, 41).map_err(rng_err)? as f32 * 0.1f32;
                    vx *= m;
                    vy *= m;
                    let px = rect[0].wrapping_add(rng.next_max(rect[2]).map_err(rng_err)?) as f32;
                    let py = rect[1].wrapping_add(rng.next_max(rect[3]).map_err(rng_err)?) as f32;
                    let (cx, cy) = p.center();
                    let pos = (vector_div(px + cx * 2.0, 3.0), vector_div(py + cy * 2.0, 3.0));
                    let dmg = (damage as f64 * 0.7) as i32;
                    return yield_at(state, 6, spawn(PROJ_SOURCE_ITEM, -1, 0, pos, (vx, vy), 524, dmg, kb * 0.7, r.who_am_i, 0.0, 0.0));
                }
                state.phase = 6;
            }
            6 => {
                // BatBat_TryLifeLeeching(player): a player is no NPC.
                let r = &mut state.record;
                if item(ctx, row)?.type_ == 5097 && r.batbat_can_heal != 0 && r.stat_life < r.stat_life_max2 {
                    r.batbat_can_heal = 0;
                    heal_life(r, 1);
                    if ctx.input.my_player == r.who_am_i {
                        return yield_at(state, 7, super::u63_small::heal_effect(1));
                    }
                }
                state.phase = 7;
            }
            7 => {
                let r = &mut state.record;
                if r.beetle_offense != 0 {
                    r.beetle_counter += state.locals[L_NUM4] as f32;
                    r.beetle_countdown = 0;
                }
                if r.melee_enchant == 7 {
                    return yield_at(state, 8, svc(U16_SVC_PLAYER_MOTION, &[state.locals[L_LOOP]], &[]));
                }
                state.phase = 9;
            }
            8 => {
                let f = need(h)?.floats;
                let c = spawn(PROJ_SOURCE_MISC, 8, 0, (f[2], f[3]), (f[0], f[1]), 289, 0, 0.0, state.record.who_am_i, 0.0, 0.0);
                return yield_at(state, 9, c);
            }
            9 => {
                if item(ctx, row)?.type_ == 1123 {
                    bee_setup(state, rng, state.locals[L_NUM3], 10)?;
                    continue;
                }
                state.phase = 10;
            }
            10 => {
                if item(ctx, held_row(state))?.type_ == 3106 {
                    state.record.stealth = 1.0;
                    if ctx.input.net_mode == 1 {
                        return yield_at(state, 11, net_send(84, state.record.who_am_i));
                    }
                }
                state.phase = 11;
            }
            11 => {
                if ctx.input.net_mode != 0 {
                    let c = svc(U16_SVC_SEND_PLAYER_HURT, &[state.locals[L_LOOP], state.locals[L_NUM3], state.record.direction, state.locals[L_CRIT]], &[]);
                    return yield_at(state, 12, c);
                }
                state.phase = 12;
            }
            12 => {
                apply_attack_cooldown(&mut state.record);
                state.locals[L_LOOP] += 1;
                state.phase = 2;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_EmitHammushProjectiles (pristine 45009).

fn emit_hammush_projectiles(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.phase == 1 {
        need(host)?;
        return finish(state, done());
    }
    let mut a = ArgReader::args(state);
    let owner = a.int()?;
    let row = a.item()?;
    let rect = a.rect()?;
    let damage = a.int()?;
    if item(ctx, row)?.type_ != 787 {
        return finish(state, done());
    }
    let r = &state.record;
    let num = r.item_animation_max as f64;
    let at = |f: f64| (num * f) as i32;
    let anim = r.item_animation;
    if anim != at(0.1) && anim != at(0.3) && anim != at(0.5) && anim != at(0.7) && anim != at(0.9) {
        return finish(state, done());
    }
    let (mut num2, mut num3, mut num4, mut num5) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    if anim == at(0.9) {
        num2 = -7.0;
    }
    if anim == at(0.7) {
        num2 = -6.0;
        num3 = 2.0;
    }
    if anim == at(0.5) {
        num2 = -4.0;
        num3 = 4.0;
    }
    if anim == at(0.3) {
        num2 = -2.0;
        num3 = 6.0;
    }
    if anim == at(0.1) {
        num3 = 7.0;
    }
    if anim == at(0.7) {
        num5 = 26.0;
    }
    if anim == at(0.3) {
        num5 -= 4.0;
        num4 -= 20.0;
    }
    if anim == at(0.1) {
        num4 += 6.0;
    }
    if r.direction == -1 {
        if anim == at(0.9) {
            num5 -= 8.0;
        }
        if anim == at(0.7) {
            num5 -= 6.0;
        }
    }
    num2 *= 1.5;
    num3 *= 1.5;
    num5 *= r.direction as f32;
    num4 *= r.grav_dir;
    let (cx, cy) = rect_center(rect);
    let pos = (cx as f32 + num5, cy as f32 + num4);
    let vel = (r.direction as f32 * num3, num2 * r.grav_dir);
    let c = spawn(PROJ_SOURCE_ITEM, row, 0, pos, vel, 131, damage / 2, 0.0, owner, 0.0, 0.0);
    yield_at(state, 1, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_CatchCritters (pristine 45169).

fn catch_critters(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let rect = a.rect()?;
    let mut host = host;
    loop {
        let h = host.take();
        match state.phase {
            0 => {
                item(ctx, row)?;
                return yield_at(state, 1, svc(U16_SVC_CRITTER_CANDIDATES, &[], &[]));
            }
            1 => {
                store_mask(state, need(h)?);
                state.locals[L_LOOP] = 0;
                state.phase = 2;
            }
            2 => {
                let mut i = state.locals[L_LOOP];
                while i < NPC_SLOTS as i32 && !mask_bit(state, i as usize) {
                    i += 1;
                }
                if i >= NPC_SLOTS as i32 {
                    return finish(state, done());
                }
                state.locals[L_LOOP] = i;
                return yield_at(state, 3, npc_facts(i));
            }
            3 => {
                let n = Npc::from_host(need(h)?);
                let i = state.locals[L_LOOP];
                if intersects(rect, n.hitbox()) {
                    let t = item(ctx, row)?.type_;
                    let flag = t == 3183 || t == 4821;
                    if !flag && n.has(NB_LAVA_BAIT) {
                        let r = &state.record;
                        if ctx.input.my_player == r.who_am_i {
                            let dir = if n.center().0 < r.center().0 { 1 } else { -1 };
                            return yield_at(state, 4, hurt_by_npc(i, 1, dir, 3)); // ImmunityCooldownID.WrongBugNet
                        }
                    } else if n.type_ == 585 || n.type_ == 583 || n.type_ == 584 {
                        if n.ai2 <= 1.0 {
                            return yield_at(state, 5, svc(U16_SVC_CATCH_NPC, &[i], &[]));
                        }
                    } else {
                        return yield_at(state, 5, svc(U16_SVC_CATCH_NPC, &[i], &[]));
                    }
                }
                state.phase = 5;
            }
            4 => {
                if host_double(need(h)?) > 0.0 && state.record.dead == 0 {
                    let c = OutWriter::call(PLAYER_CALL_ADD_BUFF).int(24).int(300).int(0).build()?;
                    return yield_at(state, 5, c);
                }
                state.phase = 5;
            }
            5 => {
                state.locals[L_LOOP] += 1;
                state.phase = 2;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// TakeDamageFromJellyfish (pristine 44693) and HasNPCBannerBuff (44635).

fn take_damage_from_jellyfish(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let npc = ArgReader::args(state).int()?;
    match state.phase {
        0 => {
            cooldown_slot(npc)?;
            yield_at(state, 1, npc_facts(npc))
        }
        1 => {
            let n = Npc::from_host(need(host)?);
            let damage = (n.damage as f64 * 1.3) as i32;
            yield_at(state, 2, hurt_by_npc(npc, damage, state.record.direction.wrapping_neg(), -1))
        }
        2 => {
            need(host)?;
            let slot = cooldown_slot(npc)?;
            let anim = state.record.item_animation;
            write_cooldown(&mut state.record, slot, anim);
            apply_attack_cooldown(&mut state.record);
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn has_npc_banner_buff(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let banner = ArgReader::args(state).int()?;
            yield_at(state, 1, svc(U16_SVC_NPC_BANNER_BUFF, &[banner], &[]))
        }
        1 => {
            let c = OutWriter::done().bool(need(host)?.bool_value != 0).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Player.Heal(amount)` (pristine 35460) without its HealEffect: `statLife += amount`, capped at `statLifeMax2`. HealEffect
/// reads no life, so the caller yields CALL 526 for the local player after this (the same order as pristine).
pub(crate) fn heal_life(r: &mut PlayerRecord, amount: i32) {
    r.stat_life = r.stat_life.wrapping_add(amount);
    if r.stat_life > r.stat_life_max2 {
        r.stat_life = r.stat_life_max2;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn heal_life_adds_then_caps_like_pristine_heal() {
        // Pristine Heal(1): statLife += 1, HealEffect (no life read), then the cap at statLifeMax2.
        let mut r = PlayerRecord { stat_life: 99, stat_life_max2: 100, ..PlayerRecord::default() };
        heal_life(&mut r, 1);
        assert_eq!({ r.stat_life }, 100);
        heal_life(&mut r, 1);
        assert_eq!({ r.stat_life }, 100);
        let mut r = PlayerRecord { stat_life: 40, stat_life_max2: 100, ..PlayerRecord::default() };
        heal_life(&mut r, 1);
        assert_eq!({ r.stat_life }, 41);
    }

    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn answer(int_value: i32, float_value: f32, bool_value: u8) -> PlayerHostResult {
        PlayerHostResult { int_value, float_value, bool_value, ..PlayerHostResult::default() }
    }

    fn npc_answer(bits: i32, type_: i32, pos: (f32, f32), size: (i32, i32)) -> PlayerHostResult {
        let mut h = answer(bits, 0.0, 0);
        h.ints = [type_, 100, 100, size.0, size.1, 0, 20, 0];
        h.floats = [pos.0, pos.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        h
    }

    fn kind_and_id(c: &PlayerCommand) -> (u16, i32) {
        ({ c.kind }, { c.ints }[0])
    }

    #[test]
    fn melee_cooldowns_follow_pristine() {
        let mut items = item_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let mut record = PlayerRecord { item_animation_max: 20, ..PlayerRecord::default() };
        let mut cd = record.melee_npc_hit_cooldown;
        cd[5] = 3;
        record.melee_npc_hit_cooldown = cd;
        let facts = PlayerFacts::default();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!(({ state.record.melee_npc_hit_cooldown }[5], { state.record.melee_npc_hit_cooldown }[6]), (2, -1));
        let remote = PlayerWorldInput { my_player: 255, ..input };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, remote, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[5], 3, "a remote player keeps its cooldowns");
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[5], 0);
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ state.record.attack_cd }, 6);
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT, OutWriter::done().int(5).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 0);
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN, OutWriter::done().int(7).int(12).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[7], 12);
        let (status, _, _) = run_item_entry(PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT, OutWriter::done().int(200).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(status, PLAYER_ERR_BAD_ARGUMENT);
    }

    #[test]
    fn melee_hitbox_swings_and_stabs() {
        let mut items = item_table();
        items[0].record.use_style = 1;
        items[0].record.type_ = 4; // Iron Broadsword
        let record = PlayerRecord { item_location_x: 100.5, item_location_y: 200.0, direction: 1, grav_dir: 1.0, item_animation: 2, item_animation_max: 20, ..PlayerRecord::default() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().item(0).rect([0, 0, 40, 40]).build().unwrap();
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_GET_MELEE_HITBOX, args, record, facts, input, &mut items);
        assert_eq!((status, kind_and_id(&c)), (0, (PLAYER_CMD_SERVICE, U16_SVC_DED_SERV)));
        let (_, state, c) = resume_items(&state, answer(0, 0.0, 0), &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE));
        let (status, _, c) = resume_items(&state, answer(0, 1.0, 0), &mut items);
        // 40x40 at (100, 160); early in the swing: x 100, w 56, y 160 + 20, h 44.
        assert_eq!((status, { c.kind }, { c.ints }), (0, PLAYER_CMD_DONE, [0, 100, 180, 56, 44, 0, 0, 0]));
        // A dedicated server uses 32x32; a late stab (useStyle 3) does not attack.
        items[0].record.use_style = 3;
        let late = PlayerRecord { item_animation: 19, ..record };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_GET_MELEE_HITBOX, args, late, facts, input, &mut items);
        let (_, state, _) = resume_items(&state, answer(1, 0.0, 1), &mut items);
        let (_, _, c) = resume_items(&state, answer(0, 1.0, 0), &mut items);
        assert_eq!(&{ c.ints }[..5], &[1, 100, 168, 32, 32]);
    }

    #[test]
    fn hit_npcs_calls_process_hit_for_candidates_only() {
        let mut items = item_table();
        let record = PlayerRecord::default();
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().item(0).rect([0, 0, 10, 10]).int(12).float(4.0).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_MELEE_HIT_NPCS, args, record, facts, input, &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_SERVICE, U16_SVC_MELEE_CANDIDATES));
        let mut h = PlayerHostResult::default();
        h.ints[1] = 1 << 3; // NPC 35
        let (_, state, c) = resume_items(&state, h, &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC));
        assert_eq!((&{ c.ints }[1..8], { c.floats }[0]), (&[0, 0, 0, 10, 10, 12, 35][..], 4.0));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // While attackCD is positive no NPC can be hit: no host call at all.
        let busy = PlayerRecord { attack_cd: 3, ..record };
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_MELEE_HIT_NPCS, args, busy, facts, input, &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn process_hit_friendly_npc_and_jellyfish() {
        let mut items = item_table();
        let record = PlayerRecord { item_animation: 9, item_animation_max: 30, direction: 1, ..PlayerRecord::default() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().item(0).rect([0, 0, 40, 40]).int(12).float(4.0).int(7).build().unwrap();
        // A friendly NPC: hittable, but the hit stops there.
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC, args, record, facts, input, &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_SERVICE, U16_SVC_NPC_FACTS));
        let (_, state, c) = resume_items(&state, npc_answer(NB_ACTIVE | NB_FRIENDLY, 17, (10.0, 10.0), (18, 40)), &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_CALL, PLAYER_CALL_CAN_NPC_BE_HIT));
        let (_, _, c) = resume_items(&state, answer(1, 0.0, 1), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // A zapping jellyfish that cannot take damage hurts back (no tile collision: no grid needed).
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC, args, record, facts, input, &mut items);
        let bits = NB_ACTIVE | NB_DONT_TAKE_DAMAGE | NB_ZAPPING_JELLYFISH | NB_NO_TILE_COLLIDE;
        let (_, _, c) = resume_items(&state, npc_answer(bits, 63, (10.0, 10.0), (26, 26)), &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH));
        // TakeDamageFromJellyfish: Hurt for 1.3 x the contact damage, then the cooldowns.
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH, OutWriter::done().int(7).build().unwrap(), record, facts, input, &mut items);
        let (_, state, c) = resume_items(&state, npc_answer(bits, 63, (10.0, 10.0), (26, 26)), &mut items);
        assert_eq!((kind_and_id(&c), &{ c.ints }[1..5]), ((PLAYER_CMD_SERVICE, U16_SVC_HURT_BY_NPC), &[7, 26, -1, 0][..]));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { state.record.melee_npc_hit_cooldown }[7], { state.record.attack_cd }), (PLAYER_CMD_DONE, 9, 9));
    }

    #[test]
    fn process_hit_strikes_with_pristine_command_order() {
        let mut items = item_table();
        items[0].record.type_ = 1;
        items[0].record.melee = 1;
        let record = PlayerRecord { item_animation: 9, item_animation_max: 30, direction: 1, ..PlayerRecord::default() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().item(0).rect([0, 0, 40, 40]).int(12).float(4.0).int(7).build().unwrap();
        let slime = npc_answer(NB_ACTIVE | NB_NO_TILE_COLLIDE, 1, (10.0, 10.0), (32, 24));
        let (_, mut state, _) = run_item_entry(PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC, args, record, facts, input, &mut items);
        let steps: Vec<(PlayerHostResult, (u16, i32))> = vec![
            (slime, (PLAYER_CMD_CALL, PLAYER_CALL_CAN_NPC_BE_HIT)),
            (answer(1, 0.0, 1), (PLAYER_CMD_CALL, PLAYER_CALL_APPLY_RAPID_ATTACK_BONUS)),
            (answer(12, 0.0, 0), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_WEAPON_CRIT)),
            (answer(0, 0.0, 0), (PLAYER_CMD_CALL, PLAYER_CALL_TRY_CONSUMING_TIMER_CRIT)),
            (answer(0, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_BANNER_EFFECT)),
            (answer(0, 0.0, 0), (PLAYER_CMD_CALL, PLAYER_CALL_STATUS_TO_NPC)),
            (answer(0, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_ON_HIT)),
            (answer(0, 0.0, 0), (PLAYER_CMD_CALL, PLAYER_CALL_GET_ARMOR_PENETRATION)),
            (answer(0, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_ARMOR_PENETRATION)),
            (answer(0, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_STRIKE)),
            (answer(11, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_NPC_FACTS)),
            (slime, (PLAYER_CMD_SERVICE, U16_SVC_NPC_BANNER)),
            (answer(-1, 0.0, 0), (PLAYER_CMD_SERVICE, U16_SVC_KILL_CHECK)),
        ];
        for (k, (h, want)) in steps.into_iter().enumerate() {
            let (status, next, c) = resume_items(&state, h, &mut items);
            assert_eq!((status, kind_and_id(&c)), (0, want), "step {k}");
            if want.1 == U16_SVC_STRIKE {
                // DamageVar of 12 stays within 15%, crit 0 (GetWeaponCrit answered 0 above), knockBack 4.
                let dmg = { c.ints }[2];
                assert!((10..=14).contains(&dmg) && { c.ints }[4] == 0 && { c.floats }[0] == 4.0, "strike {dmg}");
            }
            state = next;
        }
        let (status, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }, { state.record.melee_npc_hit_cooldown }[7], { state.record.attack_cd }), (0, PLAYER_CMD_DONE, 9, 9));
    }

    #[test]
    fn hammush_spawns_on_its_frames() {
        let mut items = item_table();
        items[2].record.type_ = 787;
        let record = PlayerRecord { item_animation: 14, item_animation_max: 20, direction: 1, grav_dir: 1.0, ..PlayerRecord::default() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().int(3).item(2).rect([0, 0, 20, 20]).int(50).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES, args, record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_SPAWN_PROJECTILE, 131, 25, 3));
        assert_eq!(({ c.floats }[0], { c.floats }[1], { c.floats }[2], { c.floats }[3]), (36.0, 10.0, 3.0, -9.0));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let off = PlayerRecord { item_animation: 13, ..record };
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES, args, off, facts, input, &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn critters_are_caught_and_banner_buff_asks_the_host() {
        let mut items = item_table();
        items[0].record.type_ = 1991; // Bug Net
        let record = PlayerRecord::default();
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().item(0).rect([0, 0, 40, 40]).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CATCH_CRITTERS, args, record, facts, input, &mut items);
        assert_eq!(kind_and_id(&c), (PLAYER_CMD_SERVICE, U16_SVC_CRITTER_CANDIDATES));
        let mut h = PlayerHostResult::default();
        h.ints[0] = 1 << 4;
        let (_, state, c) = resume_items(&state, h, &mut items);
        assert_eq!((kind_and_id(&c), { c.ints }[1]), ((PLAYER_CMD_SERVICE, U16_SVC_NPC_FACTS), 4));
        let (_, state, c) = resume_items(&state, npc_answer(NB_ACTIVE, 46, (8.0, 8.0), (14, 14)), &mut items);
        assert_eq!((kind_and_id(&c), { c.ints }[1]), ((PLAYER_CMD_SERVICE, U16_SVC_CATCH_NPC), 4));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_HAS_NPC_BANNER_BUFF, OutWriter::done().int(5).build().unwrap(), record, facts, input, &mut items);
        assert_eq!((kind_and_id(&c), { c.ints }[1]), ((PLAYER_CMD_SERVICE, U16_SVC_NPC_BANNER_BUFF), 5));
        let (_, _, c) = resume_items(&state, answer(1, 0.0, 1), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
    }

    #[test]
    fn geometry_helpers_match_xna() {
        assert_eq!(intersect([0, 0, 10, 10], [5, 5, 10, 10]), [5, 5, 5, 5]);
        assert_eq!(intersect([0, 0, 10, 10], [10, 0, 10, 10]), [0; 4]);
        assert_eq!(line_rectangle_distance([0, 0, 10, 10], (20.0, 0.0), (20.0, 10.0)), 10.0);
        assert_eq!(line_rectangle_distance([0, 0, 10, 10], (5.0, 5.0), (50.0, 50.0)), 0.0);
        assert_eq!(closest_point_in_rect([0, 0, 10, 10], (-3.0, 12.0)), (0.0, 10.0));
    }
}
