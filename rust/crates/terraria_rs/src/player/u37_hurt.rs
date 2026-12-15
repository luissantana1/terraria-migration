//! ABI 35 unit 37 `hurt`: `Hurt` (entry 592), `KillMe` (593), `KillMeForGood` (594) and `KillMe_DustExplosion` (595).
//!
//! Brief: plans/player-abi35-brief.md; entries: player.rs "ABI 35" table. Pristine: Hurt 38556-38953, KillMeForGood 39175-39191,
//! KillMe 39193-39348, KillMe_DustExplosion 39416-39446.
//!
//! Each statement is native (record reads and writes, the draws with the same `Main.rand` order) or a CALL: a managed statement
//! (or a statement group: a dust loop, a projectile spawn, a file delete) run by `csharp/common/PortDiag/PlayerHurtCalls.cs` on
//! the real Player. The CALL ids are 720..=768 (player.rs; 721, 727, 741 and 756 are retired). Managed Player methods the bodies call (StopVanityActions,
//! PlayHurtSound, DropItems, ...) are CALLs of side effects, as in earlier units; a method of this unit (KillMe_DustExplosion,
//! KillMe) is a CALL to its entry (1000 + entry), so it runs native when admitted.
//!
//! Args (Hurt): ints[0] reason handle (`PlayerDeathReason`, see PlayerBridge.ArgObjectAt), [1] Damage, [2] hitDirection,
//! [3] bits (bit0 pvp, bit1 quiet, bit2 Crit, bit3 dodgeable: the packed bools), [4] cooldownCounter. Result: DONE ints[0..=1]
//! (the double, low then high). KillMe: ints[0] reason, [1..=2] dmg (double), [3] hitDirection, [4] pvp.
//!
//! Locals (Hurt): locals[0] num, locals[1..=2] num2 (double, low/high), locals[3] sets bits (0 ImmuneTimerOnly, 1 Counter,
//! 2 TeamDamageShare, 3 Retaliate), locals[4] flag, locals[5] flag2, locals[6] paladin damage, locals[7] paladin index,
//! locals[8] num10, locals[9] num24 is not stored (computed where used); locals_f[0] num8 (paladin distance).

use super::super::player::PLAYER_CALL_ENTRY_BASE;
use super::buffs;
use super::equip::draw;
use crate::trs_calc_damage_players_take;
use crate::calc_damage_players_take_in_pvp;
use super::*;
use crate::item::inventory::{get_item, GetItemSettings, LogTarget};
use crate::item::world_native::{PickupEffect, PickupRecorder};
use super::u14_gate::item_rec;
use crate::item::world_native::NativeDefaults;
use crate::chest_store::{bank_len, bank_row, BANK_VOID};
use crate::item_record::ItemRecord;

/// Admitted: every entry of the unit is ported (Hurt, KillMe, KillMeForGood, KillMe_DustExplosion).
pub const ADMITTED: bool = true;

/// Per-entry admission: every entry of the unit.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_HURT | PLAYER_ENTRY_KILL_ME | PLAYER_ENTRY_KILL_ME_FOR_GOOD | PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_HURT => hurt(state, host, ctx, rng),
        PLAYER_ENTRY_KILL_ME => kill_me(state, host, ctx, rng),
        PLAYER_ENTRY_KILL_ME_FOR_GOOD => kill_me_for_good(state, host),
        PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION => kill_me_dust_explosion(state, host),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---- helpers ----------------------------------------------------------------------------------------------------

const BIT_PVP: i32 = 1;
const BIT_QUIET: i32 = 2;
const BIT_CRIT: i32 = 4;
const BIT_DODGEABLE: i32 = 8;
const SET_IMMUNE_ONLY_LIMITS: i32 = 1 << 0;
const SET_COUNTER: i32 = 1 << 1;
const SET_TEAM_SHARE: i32 = 1 << 2;
const SET_RETALIATE: i32 = 1 << 3;

/// `ImmunityCooldownID.General`.
const GENERAL: i32 = -1;

/// Phases of Hurt that resume after an answer (the host's answer is read in the resume arm).
fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn f64_local(state: &PlayerState, i: usize) -> f64 {
    ints_to_f64(state.locals[i], state.locals[i + 1])
}

fn set_f64_local(state: &mut PlayerState, i: usize, v: f64) {
    let (lo, hi) = f64_to_ints(v);
    state.locals[i] = lo;
    state.locals[i + 1] = hi;
}

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

/// `ImmunityCooldownID` index check: the cooldown is General (-1) or one of the six counters.
fn cooldown_valid(cd: i32) -> bool {
    (GENERAL..=5).contains(&cd)
}

/// `ImmunityCooldownID.Sets` for a cooldown (pristine ID/ImmunityCooldownID.cs): bit 0 ImmuneTimerOnlyLimitsEffects (PaladinsShield),
/// 1 Counter (General, BossNoCheese), 2 TeamDamageShare (General, BossNoCheese), 3 Retaliate (General, BossNoCheese, PaladinsShield).
/// None when the cooldown is not General or one of the six counters (the pristine index throws).
pub fn immunity_sets(cd: i32) -> Option<i32> {
    match cd {
        GENERAL | 1 => Some(SET_COUNTER | SET_TEAM_SHARE | SET_RETALIATE),
        5 => Some(SET_IMMUNE_ONLY_LIMITS | SET_RETALIATE),
        0 | 2 | 3 | 4 => Some(0),
        _ => None,
    }
}

/// `Main.CalculateDamagePlayersTake(damage, statDefense)` difficulty: 2 master, 1 expert, else 0 (the world input flags).
fn take_difficulty(input: &PlayerWorldInput) -> i32 {
    if input.has(PLAYER_WORLD_MASTER) {
        2
    } else if input.has(PLAYER_WORLD_EXPERT) {
        1
    } else {
        0
    }
}

/// A CALL with the given id and arguments from ints[1..].
fn call_with(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in args.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    c
}

/// Yield a CALL and resume at `phase`.
fn call_at(state: &mut PlayerState, phase: u16, id: i32, args: &[i32]) -> Result<PlayerCommand, i32> {
    yield_at(state, phase, call_with(id, args))
}

/// `DONE` with the double `v` in ints[0..=1] (the wrapper reads an `OutD`).
fn done_double(v: f64) -> PlayerCommand {
    let mut c = done();
    let (lo, hi) = f64_to_ints(v);
    c.ints[0] = lo;
    c.ints[1] = hi;
    c
}

/// `SetImmuneTimeForAllTypes(time)` (pristine 38372): the immune flag and time, and every hurt cooldown (native; ABI 35 phase D).
pub(crate) fn set_immune_time_for_all_types(r: &mut PlayerRecord, time: i32) {
    r.immune = 1;
    r.immune_time = time;
    let mut cooldowns = r.hurt_cooldowns;
    for c in cooldowns.iter_mut() {
        *c = time;
    }
    r.hurt_cooldowns = cooldowns;
}

/// `Player.ConsumeSolarFlare()` (pristine 57557), native: the shield count, the solar buffs (DelBuff), the owner's AddBuff of the
/// next shield (the owner never forwards a buff, so the add returns no net message), the counter. Returns the result.
pub(crate) fn consume_solar_flare(r: &mut PlayerRecord, input: &PlayerWorldInput) -> Result<bool, i32> {
    if r.set_solar == 0 || r.solar_shields <= 0 {
        return Ok(false);
    }
    r.solar_shields -= 1;
    for i in 0..PLAYER_BUFF_SLOTS as i32 {
        if (170..=172).contains(&r.buff_type_at(i)) {
            buffs::del_buff(r, i)?;
        }
    }
    if r.solar_shields > 0 && r.who_am_i == input.my_player {
        if buffs::add_buff(r, input, 170 + r.solar_shields - 1, 5, false)?.is_some() {
            return Err(PLAYER_ERR_BAD_STATE);
        }
    }
    r.solar_counter = 0;
    Ok(true)
}

/// `AddBuff(type, time)` (fromNetPvP false): yields the NET_SEND when it forwards, else continues; `resume` is the phase after.
fn add_buff_at(state: &mut PlayerState, ctx: &PlayerContext, t: i32, time: i32, resume: u16) -> Result<Option<PlayerCommand>, i32> {
    match buffs::add_buff(&mut state.record, ctx.input, t, time, false)? {
        Some(c) => Ok(Some(yield_at(state, resume, c)?)),
        None => Ok(None),
    }
}

// ---- Hurt (entry 592) -------------------------------------------------------------------------------------------

// Phase map (state.phase): 0 entry; 1 shimmer dodge answer; 2 creative god mode; 3 SetOrRequestSpectating; 4 set bits; 5 flags;
// 7..=12 the dodges (8 returns DONE 0); 16..=18 panic, squire, damage; 19 Notify and football; 20 football; 21 special
// projectiles; 22 invisibility; 23 magic cuffs; 24 endurance; 25 solar flare answer; 26 solar burst; 27 beetle; 28 beetle buff
// resume; 29 paladin search; 30 paladin answer; 31 paladin hit; 32 paladin particle; 36 net; 37 num2 floor; 38 combat text;
// 39 life and tracker; 40 cooldowns; 41 dismount; 42 retaliate; 43 vanity; 44 knockback; 45 sound; 46 blink; 47 life; 48 dust;
// 49 KillMe; 50 after KillMe; 52 pvp take; 53 pvp answer; 54 DONE; 6 throw (valid cooldown failed).

fn hurt(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let a = state.args.ints;
    let (reason, damage, hit_dir, bits, cd) = (a[0], a[1], a[2], a[3], a[4]);
    let pvp = bits & BIT_PVP != 0;
    let quiet = bits & BIT_QUIET != 0;
    let crit = bits & BIT_CRIT != 0;
    let dodgeable = bits & BIT_DODGEABLE != 0;
    loop {
        match state.phase {
            0 => {
                if state.record.shimmering != 0 {
                    return call_at(state, 1, PLAYER_CALL_HURT_ALLOW_SHIMMER_DODGE, &[reason, cd, dodgeable as i32]);
                }
                state.phase = 2;
            }
            1 => {
                if ans(host)?.int_value != 0 {
                    return finish(state, done_double(0.0));
                }
                state.phase = 2;
            }
            2 => {
                if state.record.creative_god_mode != 0 {
                    return finish(state, done_double(0.0));
                }
                state.phase = 3;
            }
            3 => return call_at(state, 4, PLAYER_CALL_SET_OR_REQUEST_SPECTATING, &[-1]),
            4 => {
                let Some(sets) = immunity_sets(cd) else {
                    return call_at(state, 6, PLAYER_CALL_THROW_PRISTINE, &[]);
                };
                let flag = if cd == GENERAL { state.record.immune == 0 } else { state.record.hurt_cooldowns[cd as usize] <= 0 };
                let flag2 = state.record.who_am_i != state.input.my_player && !pvp;
                state.locals[3] = sets;
                state.locals[4] = flag as i32;
                state.locals[5] = flag2 as i32;
                if !flag && sets & SET_IMMUNE_ONLY_LIMITS == 0 && !flag2 {
                    return finish(state, done_double(0.0));
                }
                state.phase = 7;
            }
            6 => return Err(PLAYER_ERR_BAD_STATE),
            7 => {
                // if ((whoAmI == Main.myPlayer) & dodgeable) { mystic sash, black belt, brain of confusion, shadow dodge }
                if !(owner(state) && dodgeable) {
                    state.phase = 16;
                    continue;
                }
                state.phase = 9;
                if state.record.mystic_sash_dodge != 0 && draw(rng, 10)? == 0 {
                    // DoMysticSashDodge: SetImmuneTimeForAllTypes is native; CALL 722 runs the dust and gore only.
                    let t = if state.record.long_invince != 0 { 120 } else { 80 };
                    set_immune_time_for_all_types(&mut state.record, t);
                    return call_at(state, 8, PLAYER_CALL_HURT_MYSTIC_SASH_DODGE, &[]);
                }
            }
            8 => return finish(state, done_double(0.0)),
            9 => {
                state.phase = 10;
                if state.record.black_belt != 0 && draw(rng, 10)? == 0 {
                    return call_at(state, 8, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_NINJA_DODGE, &[]);
                }
            }
            10 => return call_at(state, 11, PLAYER_CALL_HURT_BRAIN_HELD, &[]),
            11 => {
                state.phase = 12;
                if ans(host)?.int_value != 0 && draw(rng, 6)? == 0 && buffs::find_buff_index(&state.record, 321)? == -1 {
                    return call_at(state, 8, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_BRAIN_OF_CONFUSION_DODGE, &[]);
                }
            }
            12 => {
                state.phase = 16;
                if state.record.shadow_dodge != 0 {
                    return call_at(state, 8, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SHADOW_DODGE, &[]);
                }
            }
            16 => {
                // if (whoAmI == Main.myPlayer && panic) AddBuff(63, 480);
                state.phase = 17;
                if owner(state) && state.record.panic != 0 {
                    if let Some(c) = add_buff_at(state, ctx, 63, 480, 17)? {
                        return Ok(c);
                    }
                }
            }
            17 => {
                // if (whoAmI == Main.myPlayer && setSquireT2) AddBuff(205, 300);
                state.phase = 18;
                if owner(state) && state.record.set_squire_t2 != 0 {
                    if let Some(c) = add_buff_at(state, ctx, 205, 300, 18)? {
                        return Ok(c);
                    }
                }
            }
            18 => {
                // stealth = 1f; int num = Damage; num2 = Main.CalculateDamagePlayersTake(num, statDefense);
                state.record.stealth = 1f32;
                state.locals[0] = damage;
                let take = trs_calc_damage_players_take(damage, state.record.stat_defense, take_difficulty(ctx.input));
                set_f64_local(state, 1, take);
                state.phase = 19;
            }
            19 => {
                if crit {
                    state.locals[0] = state.locals[0].wrapping_mul(2);
                }
                state.phase = 21;
                if owner(state) {
                    return call_at(state, 20, PLAYER_CALL_HURT_NOTIFY_DAMAGE, &[]);
                }
            }
            20 => {
                state.phase = 21;
                if state.record.has_football != 0 && owner(state) {
                    return call_at(state, 21, PLAYER_CALL_HURT_FOOTBALL, &[hit_dir]);
                }
            }
            21 => return call_at(state, 22, PLAYER_CALL_HURT_SPECIAL_PROJECTILES, &[]),
            22 => {
                if state.record.invis != 0 {
                    for k in 0..PLAYER_BUFF_SLOTS {
                        if state.record.buff_type[k] == 10 {
                            buffs::del_buff(&mut state.record, k as i32)?;
                        }
                    }
                }
                state.phase = 23;
            }
            23 => {
                // if (magicCuffs) { num4 = (int)((float)num * 1f); statMana += num4; cap; if (myPlayer) ManaEffect(num4) }
                state.phase = 24;
                if state.record.magic_cuffs != 0 {
                    let num4 = ((state.locals[0] as f32) * 1f32) as i32;
                    state.record.stat_mana = state.record.stat_mana.wrapping_add(num4);
                    if state.record.stat_mana > state.record.stat_mana_max2 {
                        state.record.stat_mana = state.record.stat_mana_max2;
                    }
                    if owner(state) {
                        return call_at(state, 24, PLAYER_CALL_MANA_EFFECT, &[num4]);
                    }
                }
            }
            24 => {
                // num2 = (int)((double)(1f - endurance) * num2);
                let num2 = (((1f32 - state.record.endurance) as f64) * f64_local(state, 1)) as i32 as f64;
                set_f64_local(state, 1, num2);
                state.phase = 25;
                // ConsumeSolarFlare (native) runs only when the counter is set (pristine: the `&&` short-circuits).
                state.locals[12] = 0;
                if state.locals[3] & SET_COUNTER != 0 {
                    let input = state.input;
                    state.locals[12] = consume_solar_flare(&mut state.record, &input)? as i32;
                }
            }
            25 => {
                // if (Counter[cd] && ConsumeSolarFlare()) { num2 = (int)((double)(1f - 0.2f) * num2); if (owner) burst }
                state.phase = 27;
                if state.locals[12] != 0 {
                    let num2 = (((1f32 - 0.2f32) as f64) * f64_local(state, 1)) as i32 as f64;
                    set_f64_local(state, 1, num2);
                    if owner(state) {
                        return call_at(state, 26, PLAYER_CALL_HURT_SOLAR_BURST, &[reason]);
                    }
                }
            }
            26 => state.phase = 27,
            27 => {
                // if (beetleDefense && beetleOrbs > 0) { num7 = 0.15f * beetleOrbs; num2 = (int)((double)(1f - num7) * num2);
                //   beetleOrbs--; DelBuff of 95..=97; if (beetleOrbs > 0) AddBuff(95 + beetleOrbs - 1, 5); beetleCounter = 0f; }
                state.phase = 29;
                if state.record.beetle_defense != 0 && state.record.beetle_orbs > 0 {
                    let num7 = 0.15f32 * (state.record.beetle_orbs as f32);
                    let num2 = (((1f32 - num7) as f64) * f64_local(state, 1)) as i32 as f64;
                    set_f64_local(state, 1, num2);
                    state.record.beetle_orbs -= 1;
                    for l in 0..PLAYER_BUFF_SLOTS {
                        let t = state.record.buff_type[l];
                        if (95..=97).contains(&t) {
                            buffs::del_buff(&mut state.record, l as i32)?;
                        }
                    }
                    if state.record.beetle_orbs > 0 {
                        let t = 95 + state.record.beetle_orbs - 1;
                        if let Some(c) = add_buff_at(state, ctx, t, 5, 28)? {
                            return Ok(c);
                        }
                    }
                    state.record.beetle_counter = 0f32;
                }
            }
            28 => {
                state.record.beetle_counter = 0f32;
                state.phase = 29;
            }
            29 => {
                // if (defendedByPaladin && TeamDamageShare[cd] && num2 >= 4.0 && Damage < 9999) { search }
                let num2 = f64_local(state, 1);
                state.phase = 36;
                if state.record.defended_by_paladin != 0 && state.locals[3] & SET_TEAM_SHARE != 0 && num2 >= 4.0 && damage < 9999 {
                    return call_at(state, 30, PLAYER_CALL_HURT_PALADIN_SEARCH, &[]);
                }
            }
            30 => {
                // The search answer: ints[0] nearest player (-1 none), ints[1] local hit flag, floats[0] distance (num8).
                let h = ans(host)?;
                let (idx, local_hit, num8) = (h.int_value, h.ints[1] != 0, h.floats[0]);
                state.locals_f[0] = num8;
                state.locals[7] = idx;
                let num2 = f64_local(state, 1);
                state.locals[6] = (num2 * 0.25) as i32;
                state.phase = 36;
                if idx >= 0 {
                    set_f64_local(state, 1, ((num2 * 0.75) as i32) as f64);
                    if local_hit {
                        return call_at(state, 31, PLAYER_CALL_HURT_PALADIN_LOCAL_HIT, &[state.locals[6]]);
                    }
                    return call_at(state, 32, PLAYER_CALL_HURT_PALADIN_PARTICLE, &[idx]);
                }
            }
            31 => return call_at(state, 32, PLAYER_CALL_HURT_PALADIN_PARTICLE, &[state.locals[7]]),
            32 => state.phase = 36,
            36 => {
                // if (Main.netMode == 1 && whoAmI == Main.myPlayer && !quiet) { the netcode block }
                state.phase = 37;
                if owner(state) && !quiet {
                    return call_at(state, 37, PLAYER_CALL_HURT_NET_BLOCK, &[reason, damage, hit_dir, crit as i32, pvp as i32, cd]);
                }
            }
            37 => {
                // if (num2 < 1.0) num2 = 1.0; CombatText.NewText(..., (int)num2, crit)
                let mut num2 = f64_local(state, 1);
                if num2 < 1.0 {
                    num2 = 1.0;
                    set_f64_local(state, 1, num2);
                }
                state.phase = 38;
                return call_at(state, 38, PLAYER_CALL_HURT_COMBAT_TEXT, &[num2 as i32, crit as i32]);
            }
            38 => {
                // statLife -= (int)num2; DamageTracker.AddDamage(damageSource, (int)num2)
                let n = f64_local(state, 1) as i32;
                state.record.stat_life = state.record.stat_life.wrapping_sub(n);
                state.phase = 39;
                return call_at(state, 39, PLAYER_CALL_HURT_DAMAGE_TRACKER, &[reason, n]);
            }
            39 => {
                // int num10 = pvp ? 8 : num2 != 1.0 ? (longInvince ? 80 : 40) : (longInvince ? 40 : 20);
                let num2 = f64_local(state, 1);
                let long = state.record.long_invince != 0;
                let num10 = if pvp {
                    8
                } else if num2 != 1.0 {
                    if long { 80 } else { 40 }
                } else if long {
                    40
                } else {
                    20
                };
                state.locals[8] = num10;
                if cd == GENERAL {
                    state.record.immune = 1;
                    state.record.immune_time = num10;
                } else {
                    let idx = cd as usize;
                    if state.record.hurt_cooldowns[idx] == 0 || state.locals[5] != 0 {
                        state.record.hurt_cooldowns[idx] = num10;
                    }
                }
                state.record.life_regen_time = 0f32;
                // ABI 42 unit 48 (was CALL 736): the source projectile of the reason is the host's (op 42); the decision and
                // the TryDismount (CALL 160, native entry 882 through its wrapper) are native.
                let mut c = call(PLAYER_CALL_MOUNT_FX);
                c.ints[1] = MOUNT_FX_REASON_SOURCE_PROJECTILE;
                c.ints[2] = reason;
                return yield_at(state, 140, c);
            }
            140 => {
                // if (sourceProjectileType.HasValue && ProjectileID.Sets.DismountsPlayersOnHit[type] && mount.Active)
                let t = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                state.phase = 41;
                if crate::content_sets::projectile::DISMOUNTS_PLAYERS_ON_HIT.get(t) != 0 && state.statics.mount.is_active() {
                    return yield_at(state, 41, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                }
            }
            41 => {
                // if ((whoAmI == Main.myPlayer && Retaliate[cd]) & flag) { brain of confusion, star cloak, honeycomb }
                state.phase = 42;
                if owner(state) && state.locals[3] & SET_RETALIATE != 0 && state.locals[4] != 0 {
                    return call_at(state, 42, PLAYER_CALL_HURT_RETALIATE, &[state.locals[1], state.locals[2]]);
                }
            }
            42 => return call_at(state, 43, PLAYER_CALL_HURT_STOP_VANITY, &[]),
            43 => {
                // if (!noKnockback && hitDirection != 0 && (!mount.Active || !mount.Cart)) { velocity, fallStart }
                state.phase = 44;
                let mount_active = state.facts.mount_flags & PLAYER_MOUNT_ACTIVE != 0;
                let mount_cart = state.facts.mount_flags & PLAYER_MOUNT_CART != 0;
                if state.record.no_knockback == 0 && hit_dir != 0 && (!mount_active || !mount_cart) {
                    state.record.velocity_x = 4.5f32 * (hit_dir as f32);
                    state.record.velocity_y = -3.5f32;
                    state.record.fall_start = (state.record.position_y / 16f32) as i32;
                }
            }
            44 => return call_at(state, 45, PLAYER_CALL_HURT_PLAY_SOUND, &[]),
            45 => return call_at(state, 46, PLAYER_CALL_HURT_BLINK, &[]),
            46 => {
                // if (statLife > 0) { dust } else { statLife = 0; if (myPlayer) KillMe(...) }
                state.phase = 47;
                if state.record.stat_life > 0 {
                    let num2 = f64_local(state, 1);
                    let num24 = num2 / (state.record.stat_life_max2 as f64) * 100.0;
                    let (lo, hi) = f64_to_ints(num24);
                    return call_at(state, 47, PLAYER_CALL_HURT_HIT_DUST, &[lo, hi, hit_dir]);
                }
                state.record.stat_life = 0;
                state.phase = 48;
                if owner(state) {
                    let (lo, hi) = f64_to_ints(f64_local(state, 1));
                    return call_at(state, 48, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_KILL_ME, &[reason, lo, hi, hit_dir, pvp as i32]);
                }
            }
            47 => state.phase = 50,
            48 => state.phase = 50,
            50 => {
                // if (pvp) num2 = Main.CalculateDamagePlayersTakeInPVP(num, statDefense);
                if pvp {
                    let take = calc_damage_players_take_in_pvp(state.locals[0], state.record.stat_defense);
                    set_f64_local(state, 1, take);
                }
                state.phase = 54;
            }
            54 => {
                let num2 = f64_local(state, 1);
                return finish(state, done_double(num2));
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- KillMe_DustExplosion (entry 595) -----------------------------------------------------------------------------

/// `KillMe_DustExplosion(damageSource, hitDirection)` (pristine 39416-39446): the 100-dust loop is one CALL (dust statements).
fn kill_me_dust_explosion(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let _ = host;
    let hit_dir = state.args.ints[1];
    match state.phase {
        0 => call_at(state, 1, PLAYER_CALL_KILL_DUST_EXPLOSION, &[hit_dir]),
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- KillMeForGood (entry 594) ------------------------------------------------------------------------------------

/// `KillMeForGood()` (pristine 39175-39191): the character's files are deleted unless it is server side; both statements are
/// CALLs (the file system and PlayerFileData are not in the record).
fn kill_me_for_good(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => call_at(state, 1, PLAYER_CALL_KILL_ME_FOR_GOOD_CHECK, &[]),
        1 => {
            if ans(host)?.int_value != 0 {
                return call_at(state, 2, PLAYER_CALL_KILL_ME_FOR_GOOD_DELETE, &[]);
            }
            finish(state, done())
        }
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- KillMe (entry 593) -------------------------------------------------------------------------------------------

// Phase map: 0 entry; 1 collect minions; 2 StopVanityActions; 3 pvp and trap achievement; 4 Deadman's achievement; 5 notify;
// 6 gravestone; 7 counters and death position; 8 show last death and the coins; 9 the coins answer; 10 torch god; 11 map;
// 12 drop items; 13 hardcore; 14 death sound; 15 tenth anniversary; 16 velocities; 17 stoned positions; 18 dust explosion;
// 19 mount dismount; 20 dead and spectating; 21 respawn timer; 22 respawn answer and immune alpha; 23 death text; 24 net death;
// 25 pvp coins; 26 inventory 58; 27 tombstone; 28 save toon; 29 practice; 30 DONE.
// Locals: locals[10] coinsOwned low, [11] high.

fn kill_me(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let a = state.args.ints;
    let (reason, dmg_lo, dmg_hi, hit_dir, pvp) = (a[0], a[1], a[2], a[3], a[4] != 0);
    let dmg = ints_to_f64(dmg_lo, dmg_hi);
    let (dmg_lo_word, dmg_hi_word) = (dmg_lo, dmg_hi);
    loop {
        // The torch part (phases 100..400: the torch god's end, RelightTorches) runs in the torch machine; it returns to
        // extra[7] when it leaves its range.
        let ph = state.phase;
        if (100..400).contains(&ph) {
            match super::torch::torch_step(state, host, ctx, rng)? {
                Some(c) => return Ok(c),
                None => continue,
            }
        }
        if (DROP_TRASH..DROP_TRASH + 100).contains(&ph) {
            match drop_step(state, ctx, rng)? {
                Some(c) => return Ok(c),
                None => continue,
            }
        }
        match state.phase {
            0 => {
                if state.record.creative_god_mode != 0 || state.record.dead != 0 {
                    return finish(state, done());
                }
                state.phase = 2;
                if owner(state) {
                    return call_at(state, 1, PLAYER_CALL_KILL_ME_COLLECT_MINIONS, &[]);
                }
            }
            1 => state.phase = 2,
            2 => return call_at(state, 3, PLAYER_CALL_HURT_STOP_VANITY, &[]),
            3 => {
                if pvp {
                    state.record.pvp_death = 1;
                }
                return call_at(state, 4, PLAYER_CALL_KILL_ME_TRAP_ACHIEVEMENT, &[]);
            }
            4 => return call_at(state, 5, PLAYER_CALL_KILL_ME_DEADMANS_ACHIEVEMENT, &[]),
            5 => return call_at(state, 6, PLAYER_CALL_KILL_ME_NOTIFY_DEATH, &[]),
            6 => return call_at(state, 7, PLAYER_CALL_KILL_ME_GRAVESTONE, &[reason]),
            7 => {
                if state.record.pvp_death != 0 {
                    state.record.number_of_deaths_pvp = state.record.number_of_deaths_pvp.wrapping_add(1);
                } else {
                    state.record.number_of_deaths_pve = state.record.number_of_deaths_pve.wrapping_add(1);
                }
                return call_at(state, 8, PLAYER_CALL_KILL_ME_DEATH_POSITION, &[]);
            }
            8 => {
                state.record.show_last_death = 1;
                // `coinsOwned = Utils.CoinsCount(inventory)` (native over rows 0..=58, pristine 39210); the owner's lostCoins
                // write is an ordered side effect (CALL 849, pristine 39215-39219 and 39240-39246 for the owner only).
                let coins = coins_owned(ctx)? as u64;
                let (lo, hi) = (coins as u32 as i32, (coins >> 32) as u32 as i32);
                state.locals[10] = lo;
                state.locals[11] = hi;
                if owner(state) {
                    return call_at(state, 9, PLAYER_CALL_KILL_ME_SET_LOST_COINS, &[lo, hi]);
                }
                state.phase = 9;
            }
            9 => {
                // EndOngoingTorchGodEvent (owner; pristine 17832, native): `if (happyFunTorchTime) { RelightTorches(); happy off;
                // SendData(4) for a client }`. The torch machine runs phase P_RELIGHT and returns through its 112 arm (the same
                // arm the torch luck uses), to extra[7] = 10.
                state.phase = 10;
                if owner(state) && state.record.happy_fun_torch_time != 0 {
                    state.extra[6] = 112;
                    state.extra[7] = 10;
                    state.phase = super::torch::P_RELIGHT;
                }
            }
            10 => return call_at(state, 11, PLAYER_CALL_KILL_ME_MAP_FULLSCREEN, &[]),
            11 => {
                // DropItems(gemsOnly = difficulty 0 or 3) (pristine 39249): the drop machine (phases 400..=499) returns to 12.
                state.extra[11] = 12;
                state.phase = DROP_TRASH;
            }
            12 => {
                // HardcoreDeathPenalty (owner, difficulty 2; native): Main.surviveHardcoreDeath is the one world read.
                state.phase = 90;
                if owner(state) && state.record.difficulty == 2 {
                    return call_at(state, 90, PLAYER_CALL_SURVIVE_HARDCORE, &[]);
                }
                state.phase = 13;
            }
            90 => {
                let survive = ans(host)?.int_value != 0;
                state.phase = 13;
                if survive {
                    let life = (state.record.stat_life_max - 60).max(0);
                    state.record.stat_life_max = life;
                    if life > 0 {
                        return call_at(state, 13, PLAYER_CALL_HARDCORE_NOTIFY, &[]);
                    }
                }
                // KillMeForGood() (entry 594, native).
                return call_at(state, 13, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_KILL_ME_FOR_GOOD, &[]);
            }
            13 => return call_at(state, 14, PLAYER_CALL_KILL_ME_DEATH_SOUND, &[]),
            14 => return call_at(state, 15, PLAYER_CALL_KILL_ME_TENTH_ANNIVERSARY, &[]),
            15 => {
                // headVelocity.Y, bodyVelocity.Y, legVelocity.Y: Next(-40, -10) * 0.1f; then X: Next(-20, 21) * 0.1f + 2 * hitDirection.
                let y = |rng: &mut UnifiedRandom| rng.next_range(-40, -10).map_err(|_| PLAYER_ERR_RNG).map(|v| v as f32 * 0.1f32);
                let r = &mut state.record;
                r.head_velocity_y = y(rng)?;
                r.body_velocity_y = y(rng)?;
                r.leg_velocity_y = y(rng)?;
                let x = |rng: &mut UnifiedRandom| rng.next_range(-20, 21).map_err(|_| PLAYER_ERR_RNG).map(|v| v as f32 * 0.1f32);
                let push = 2 * hit_dir;
                r.head_velocity_x = x(rng)? + push as f32;
                r.body_velocity_x = x(rng)? + push as f32;
                r.leg_velocity_x = x(rng)? + push as f32;
                state.phase = 16;
            }
            16 => {
                // if (stoned) head, body and leg positions are zero.
                if state.record.stoned != 0 {
                    let r = &mut state.record;
                    r.head_position_x = 0f32;
                    r.head_position_y = 0f32;
                    r.body_position_x = 0f32;
                    r.body_position_y = 0f32;
                    r.leg_position_x = 0f32;
                    r.leg_position_y = 0f32;
                }
                state.phase = 18;
            }
            18 => return call_at(state, 19, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION, &[reason, hit_dir]),
            19 => return call_at(state, 20, PLAYER_CALL_MOUNT_DISMOUNT, &[0]),
            20 => {
                state.record.dead = 1;
                return call_at(state, 21, PLAYER_CALL_SET_OR_REQUEST_SPECTATING, &[-1]);
            }
            21 => {
                // The boss and other-player scans are read by one CALL (the world and the NPC and player tables, not in the
                // context); only when the GetRespawnTime branch reads them (netMode != 0 and not pvp).
                if respawn_scan_needed(ctx.input, pvp) {
                    return call_at(state, 22, PLAYER_CALL_KILL_ME_RESPAWN_SCAN, &[]);
                }
                state.phase = 22;
            }
            22 => {
                // respawnTimer = GetRespawnTime(pvp); immuneAlpha = 0; (ChildSafety below)
                let (boss, other) = if respawn_scan_needed(ctx.input, pvp) {
                    let h = ans(host)?;
                    (h.ints[0] != 0, h.ints[1] != 0)
                } else {
                    (false, false)
                };
                state.record.respawn_timer = get_respawn_time(ctx.input, pvp, boss, other);
                state.record.immune_alpha = 0;
                state.phase = 23;
                return call_at(state, 23, PLAYER_CALL_KILL_ME_CHILD_SAFETY, &[]);
            }
            23 => {
                if ans(host)?.int_value == 0 {
                    state.record.immune_alpha = 255;
                }
                state.record.palladium_regen = 0;
                state.record.ice_barrier = 0;
                state.record.crystal_leaf = 0;
                return call_at(state, 24, PLAYER_CALL_KILL_ME_DEATH_TEXT, &[reason]);
            }
            24 => return call_at(state, 25, PLAYER_CALL_KILL_ME_NET_DEATH, &[pvp as i32, dmg_lo_word, dmg_hi_word, hit_dir, reason]),
            25 => {
                state.phase = 26;
                if state.record.difficulty == 0 || state.record.difficulty == 3 {
                    return call_at(state, 26, PLAYER_CALL_KILL_ME_PVP_COINS, &[pvp as i32]);
                }
            }
            26 => {
                // `if (!inventory[58].IsAir) inventory[58] = GetItem(inventory[58], ReturnItemFromSlot)` (native, ABI 39 part 4:
                // the pickup's side effects are ordered CALLs 856..860, then the rows are written), then the owner's
                // `Main.mouseItem = inventory[58]`. The effects are recomputed on each resume (the rows they read do not change).
                let mine = owner(state);
                match inventory_58_native(ctx, mine, state.record.who_am_i)? {
                    Some((changes, effects)) => {
                        let n = state.extra[12] as usize;
                        if let Some(&e) = effects.get(n) {
                            state.extra[12] = (n + 1) as i32;
                            return pickup_effect_call(state, ctx, 26, e);
                        }
                        for (r, rec) in changes {
                            set_item(state, ctx, r, rec)?;
                        }
                        state.extra[12] = 0;
                        if mine {
                            return call_at(state, 27, PLAYER_CALL_KILL_ME_MOUSE_ITEM, &[]);
                        }
                        state.phase = 27;
                    }
                    None => return call_at(state, 27, PLAYER_CALL_KILL_ME_INVENTORY_58, &[]),
                }
            }
            27 => return call_at(state, 28, PLAYER_CALL_KILL_ME_TOMBSTONE, &[state.locals[10], state.locals[11], hit_dir]),
            28 => return call_at(state, 29, PLAYER_CALL_KILL_ME_SAVE_TOON, &[]),
            29 => return call_at(state, 30, PLAYER_CALL_KILL_ME_PRACTICE, &[reason]),
            30 => {
                let _ = dmg;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- DropItems as a phase machine (ABI 39 part 4, CALL 752 retired) -----------------------------------------------------

/// The drop machine's phases (400..=499) and its locals: extra[8] the section (0 inventory, 1 armor, 2 dyes, 3 misc
/// equips, 4 misc dyes), extra[9] the index in it (the loadouts' index in section 5), extra[10] the row of the spawn in
/// flight, extra[11] the phase to return to, extra[13] the stack in flight.
const DROP_TRASH: u16 = 400;
const DROP_ITEM: u16 = 401;
const DROP_AFTER_SPAWN: u16 = 402;
const DROP_LOADOUT: u16 = 403;
const DROP_REWARDS: u16 = 404;
const DROP_REWARDS_MANAGED: u16 = 405;
const DROP_REWARDS_DONE: u16 = 406;
const DROP_SECTION_LOADOUTS: i32 = 5;
const DROP_SECTION_REWARDS: i32 = 6;
const DROP_SECTION_ROW: [i32; 5] = [0, PLAYER_ITEM_ROW_ARMOR, PLAYER_ITEM_ROW_DYE, PLAYER_ITEM_ROW_MISC_EQUIP, PLAYER_ITEM_ROW_MISC_DYE];
const DROP_SECTION_LEN: [i32; 5] = [59, PLAYER_ARMOR_SLOTS, PLAYER_DYE_SLOTS, PLAYER_MISC_SLOTS, PLAYER_MISC_SLOTS];
const DROP_LOADOUTS: i32 = 3;

fn is_drop_gem(t: i32) -> bool {
    (1522..=1527).contains(&t) || t == 3643
}

fn is_drop_reward(t: i32) -> bool {
    t == 3506 || t == 3507 || t == 3509
}

/// `Item.TurnToAir()` of one row, native (the defaults of id 0 on the row's copy). Some(c) yields the managed fallback
/// (CALL 855) with the resume phase `resume`; None is done natively.
fn drop_turn_row(state: &mut PlayerState, ctx: &PlayerContext, row: i32, mut rec: ItemRecord, resume: u16) -> Result<Option<PlayerCommand>, i32> {
    if rec.type_ == 0 && rec.stack == 0 {
        return Ok(None);
    }
    let fault = std::cell::Cell::new(0);
    let mut env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    if crate::item::defaults::apply_defaults(&mut rec, 0, &mut env).is_ok() && fault.get() == 0 {
        set_item(state, ctx, row, rec)?;
        return Ok(None);
    }
    yield_at(state, resume, call_with(PLAYER_CALL_DROP_TURN_ROW_TO_AIR, &[row])).map(Some)
}

/// After a stack has been dropped (`theItem.stack -= stack`): the slot becomes air at 0 or less, otherwise it is written.
fn drop_finish_slot(state: &mut PlayerState, ctx: &PlayerContext, row: i32, mut rec: ItemRecord, resume: u16) -> Result<Option<PlayerCommand>, i32> {
    if rec.stack <= 0 {
        return drop_turn_row(state, ctx, row, rec, resume);
    }
    set_item(state, ctx, row, rec)?;
    Ok(None)
}

/// `Player.DropItems(gemsOnly)` (pristine 55090-55147) in pristine order. The native part is the slot logic and the
/// velocities (`Main.rand`); each `Item.NewItem` is CALL 852 with its velocity, the loadouts are CALL 853 (one per loadout,
/// their own draws and spawns inside), the reward resets are native (CALL 854 when a lookup has no native copy). The rng
/// is the native stream: the host repacks `Main.rand` after every CALL, so the draws stay in pristine order.
/// Returns None when the machine is done (its phase is then `extra[11]`).
fn drop_step(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Option<PlayerCommand>, i32> {
    let gems = matches!(state.record.difficulty, 0 | 3);
    loop {
        match state.phase {
            DROP_TRASH => {
                // trashItem.TurnToAir() (managed object), then the sections.
                state.extra[8] = 0;
                state.extra[9] = 0;
                return yield_at(state, DROP_ITEM, call_with(PLAYER_CALL_DROP_TRASH_TURN_TO_AIR, &[])).map(Some);
            }
            DROP_ITEM => {
                let s = state.extra[8];
                let k = state.extra[9];
                if gems && s >= 1 {
                    // gemsOnly returns after the inventory.
                    state.phase = state.extra[11] as u16;
                    return Ok(None);
                }
                if s == DROP_SECTION_LOADOUTS {
                    state.extra[9] = 0;
                    state.phase = DROP_LOADOUT;
                    continue;
                }
                if s == DROP_SECTION_REWARDS {
                    state.phase = DROP_REWARDS;
                    continue;
                }
                if k >= DROP_SECTION_LEN[s as usize] {
                    state.extra[8] = s + 1;
                    state.extra[9] = 0;
                    continue;
                }
                let row = DROP_SECTION_ROW[s as usize] + k;
                let rec = item_rec(ctx, row)?;
                state.extra[9] = k + 1;
                if s == 0 && gems && !is_drop_gem(rec.type_) {
                    state.extra[9] = k + 1;
                    continue;
                }
                if s == 0 && !gems && is_drop_reward(rec.type_) {
                    // inventory[i].TurnToAir() for the three reward items (they are set again at the end).
                    if let Some(c) = drop_turn_row(state, ctx, row, rec, DROP_ITEM)? {
                        return Ok(Some(c));
                    }
                    continue;
                }
                // TryDroppingSingleItem(source, theItem): stack = theItem.stack.
                let stack = rec.stack;
                if stack > 0 && ctx.input.net_mode != 1 {
                    // (float)Main.rand.Next(-20, 21) * 0.2f, then the y velocity: Next(-20, 1) * 0.2f.
                    let vx = rng.next_range(-20, 21).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.2f32;
                    let vy = rng.next_range(-20, 1).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.2f32;
                    state.extra[10] = row;
                    state.extra[13] = stack;
                    let mut c = call_with(
                        PLAYER_CALL_DROP_SPAWN_ITEM,
                        &[
                            state.record.position_x as i32,
                            state.record.position_y as i32,
                            state.record.width,
                            state.record.height,
                            rec.type_,
                            stack,
                            rec.prefix as i32,
                        ],
                    );
                    c.floats[0] = vx;
                    c.floats[1] = vy;
                    return yield_at(state, DROP_AFTER_SPAWN, c).map(Some);
                }
                let mut rec = rec;
                rec.stack -= stack;
                if let Some(c) = drop_finish_slot(state, ctx, row, rec, DROP_ITEM)? {
                    return Ok(Some(c));
                }
            }
            DROP_AFTER_SPAWN => {
                let row = state.extra[10];
                let mut rec = item_rec(ctx, row)?;
                rec.stack -= state.extra[13];
                state.phase = DROP_ITEM;
                if let Some(c) = drop_finish_slot(state, ctx, row, rec, DROP_ITEM)? {
                    return Ok(Some(c));
                }
            }
            DROP_LOADOUT => {
                let i = state.extra[9];
                if i >= DROP_LOADOUTS {
                    state.extra[8] = DROP_SECTION_REWARDS;
                    state.phase = DROP_REWARDS;
                    continue;
                }
                state.extra[9] = i + 1;
                return yield_at(state, DROP_LOADOUT, call_with(PLAYER_CALL_DROP_LOADOUT, &[i])).map(Some);
            }
            DROP_REWARDS => {
                // inventory[0].SetDefaults(3507); Prefix(-1); inventory[1] 3509; inventory[2] 3506. Native on copies; the rng
                // is drawn on a trial copy, so a fallback (CALL 854, all three) starts from the same stream.
                let fault = std::cell::Cell::new(0);
                let mut env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
                let mut trial = rng.clone();
                let mut out = Vec::with_capacity(3);
                let mut ok = true;
                for (slot, t) in [(0i32, 3507), (1, 3509), (2, 3506)] {
                    let mut rec = item_rec(ctx, slot)?;
                    if crate::item::defaults::apply_defaults(&mut rec, t, &mut env).is_err() || crate::item::player_items::prefix_random(&mut rec, &mut trial).is_err() {
                        ok = false;
                        break;
                    }
                    out.push((slot, rec));
                }
                if !ok || fault.get() != 0 {
                    state.phase = DROP_REWARDS_MANAGED;
                    continue;
                }
                *rng = trial;
                for (slot, rec) in out {
                    set_item(state, ctx, slot, rec)?;
                }
                state.phase = DROP_REWARDS_DONE;
            }
            DROP_REWARDS_MANAGED => return yield_at(state, DROP_REWARDS_DONE, call_with(PLAYER_CALL_DROP_REWARD_ITEMS, &[])).map(Some),
            DROP_REWARDS_DONE => {
                state.phase = state.extra[11] as u16;
                return Ok(None);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// One recorded pickup effect as its ordered CALL (resumes at `phase`). A popup or a notify takes its item from loose row 59.
fn pickup_effect_call(state: &mut PlayerState, ctx: &PlayerContext, phase: u16, e: PickupEffect) -> Result<PlayerCommand, i32> {
    match e {
        PickupEffect::Sound(id) => call_at(state, phase, PLAYER_CALL_PICKUP_SOUND, &[id]),
        PickupEffect::Log { target, slot, context, count } => {
            call_at(state, phase, PLAYER_CALL_PICKUP_LOG, &[(target == LogTarget::Void) as i32, slot as i32, context, count])
        }
        PickupEffect::Popup { item, count, long_text, void } => {
            set_item(state, ctx, PICKUP_LOOSE_ROW, item)?;
            call_at(state, phase, PLAYER_CALL_PICKUP_POPUP, &[count, long_text as i32, void as i32])
        }
        PickupEffect::Notify { item, count } => {
            set_item(state, ctx, PICKUP_LOOSE_ROW, item)?;
            call_at(state, phase, PLAYER_CALL_PICKUP_NOTIFY, &[count.is_some() as i32, count.unwrap_or(0)])
        }
        PickupEffect::LucyAxe => call_at(state, phase, PLAYER_CALL_PICKUP_LUCY_AXE, &[]),
    }
}

/// The loose item row of the running entry (rows 59 and 60 are its loose `Item` arguments).
const PICKUP_LOOSE_ROW: i32 = 59;

/// `Utils.CoinsCount(inventory)` over rows 0..=58 (pristine 55090): the coin items 71..74 at 1, 100, 10000 and 1000000.
fn coins_owned(ctx: &PlayerContext) -> Result<i64, i32> {
    let mut sum: i64 = 0;
    for row in 0..PLAYER_INVENTORY_SLOTS {
        let r = item_rec(ctx, row)?;
        sum += match r.type_ {
            71 => r.stack as i64,
            72 => r.stack as i64 * 100,
            73 => r.stack as i64 * 10000,
            74 => r.stack as i64 * 1000000,
            _ => 0,
        };
    }
    Ok(sum)
}

/// `inventory[58] = GetItem(inventory[58], ReturnItemFromSlot)` on a copy of rows 0..=58 (the void vault is not reachable
/// with ReturnItemFromSlot). Returns the rows to write, or `None` when a defaults or presentation lookup had no native copy.
fn inventory_58_native(ctx: &PlayerContext, my_player: bool, slot: i32) -> Result<Option<(Vec<(i32, ItemRecord)>, Vec<PickupEffect>)>, i32> {
    let mut before = Vec::with_capacity(PLAYER_INVENTORY_SLOTS as usize);
    for row in 0..PLAYER_INVENTORY_SLOTS {
        before.push(item_rec(ctx, row)?);
    }
    if before[58].type_ == 0 {
        return Ok(Some((Vec::new(), Vec::new())));
    }
    let mut inventory = before.clone();
    let fault = std::cell::Cell::new(0);
    // useVoidBag() (pristine 23354): a stack of type 4131 among rows 0..=57.
    let use_void_bag = before[..58].iter().any(|r| r.stack > 0 && r.type_ == 4131);
    let effects = std::cell::RefCell::new(Vec::new());
    let mut env = NativeDefaults::recording(ctx.input.has(PLAYER_WORLD_REMIX), &fault, PickupRecorder { log: &effects, my_player, use_void_bag, void_vault: None });
    // Plan 70 8d2e part B: the void vault is the player's bank4 rows from the native store (read; an empty entry when the
    // player has none). A lookup that would write the vault declines to the managed path, so no write is lost.
    let mut bank = bank4_rows(slot);
    let bank_before = bank.clone();
    let left = match get_item(&mut env, &mut inventory, &mut bank, before[58], GetItemSettings::RETURN_ITEM_FROM_SLOT) {
        Ok(left) => left,
        Err(_) => return Ok(None),
    };
    inventory[58] = left;
    // Only a lookup with no native copy (the defaults, the void vault) declines to the managed CALL 761.
    if fault.get() != 0 || bank != bank_before {
        return Ok(None);
    }
    let changes = (0..PLAYER_INVENTORY_SLOTS).filter(|&i| inventory[i as usize] != before[i as usize]).map(|i| (i, inventory[i as usize])).collect();
    Ok(Some((changes, effects.into_inner())))
}

/// The void vault's rows of player `slot` as the native store holds them (absent rows as `new Item()`).
fn bank4_rows(slot: i32) -> Vec<ItemRecord> {
    (0..bank_len(slot, BANK_VOID) as i32)
        .map(|i| match bank_row(slot, BANK_VOID, i) {
            Some((rec, present)) if present != 0 => rec,
            _ => ItemRecord::new_item(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immune_time_for_all_types_sets_the_flag_time_and_every_cooldown() {
        let mut r = PlayerRecord::default();
        set_immune_time_for_all_types(&mut r, 80);
        assert_eq!(r.immune, 1);
        let t = r.immune_time;
        assert_eq!(t, 80);
        let cd = r.hurt_cooldowns;
        assert!(cd.iter().all(|&c| c == 80));
    }

    #[test]
    fn solar_flare_without_shields_is_not_consumed() {
        let mut r = PlayerRecord::default();
        let input = PlayerWorldInput::default();
        assert_eq!(consume_solar_flare(&mut r, &input), Ok(false));
        r.set_solar = 1;
        r.solar_shields = 0;
        assert_eq!(consume_solar_flare(&mut r, &input), Ok(false));
    }

    #[test]
    fn unit_37_admits_its_four_entries_only() {
        for entry in [PLAYER_ENTRY_HURT, PLAYER_ENTRY_KILL_ME, PLAYER_ENTRY_KILL_ME_FOR_GOOD, PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_TELEPORT), "unit 40 is not ported");
    }

    #[test]
    fn call_ids_are_the_block_720_to_767() {
        assert_eq!(PLAYER_CALL_HURT_ALLOW_SHIMMER_DODGE, 720);
        assert_eq!(PLAYER_CALL_HURT_STOP_VANITY, 742);
        assert_eq!(PLAYER_CALL_KILL_ME_COLLECT_MINIONS, 743);
        assert_eq!(PLAYER_CALL_KILL_DUST_EXPLOSION, 767);
    }

    #[test]
    fn a_double_result_round_trips_through_the_done_ints() {
        let c = done_double(-12.5);
        assert_eq!(ints_to_f64(c.ints[0], c.ints[1]), -12.5);
    }

    #[test]
    fn immunity_sets_match_the_pristine_id_file() {
        // ImmunityCooldownID.Sets: bit 0 ImmuneTimerOnly (5), 1 Counter (-1, 1), 2 TeamDamageShare (-1, 1), 3 Retaliate (-1, 1, 5).
        assert_eq!(immunity_sets(GENERAL), Some(14));
        assert_eq!(immunity_sets(1), Some(14));
        assert_eq!(immunity_sets(5), Some(9));
        assert_eq!(immunity_sets(0), Some(0));
        assert_eq!(immunity_sets(6), None);
    }

    #[test]
    fn respawn_time_is_600_with_a_boss_600_more_and_expert_scaling() {
        let mut input = PlayerWorldInput::default();
        assert_eq!(get_respawn_time(&input, false, false, false), 600);
        input.net_mode = 2;
        assert_eq!(get_respawn_time(&input, false, true, false), 1200);
        assert_eq!(get_respawn_time(&input, true, true, false), 600, "a pvp death ignores the boss");
        input.world_flags = PLAYER_WORLD_EXPERT;
        assert_eq!(get_respawn_time(&input, false, false, false), 900);
    }

    #[test]
    fn pvp_damage_takes_half_the_defense_and_floors_at_one() {
        assert_eq!(calc_damage_players_take_in_pvp(12, 4), 10.0);
        assert_eq!(calc_damage_players_take_in_pvp(3, 20), 1.0);
    }

    #[test]
    fn kill_me_for_good_is_an_exception_to_the_census() {
        // Documented in plans/player-abi35-brief.md: it deletes the character's save file, so no census phase reaches it.
        assert!(admits(PLAYER_ENTRY_KILL_ME_FOR_GOOD));
    }

    #[test]
    fn cooldowns_are_general_or_one_of_six() {
        assert!(cooldown_valid(GENERAL) && cooldown_valid(5));
        assert!(!cooldown_valid(-2) && !cooldown_valid(6));
    }
}

/// `GetRespawnTime(pvp)` (pristine 39448-39481): the boss hinders the respawn only off pvp in a network game; `boss` is
/// AnyBossHindersRespawnTime, `other` the active other player the getter-world branch doubles for.
pub fn get_respawn_time(input: &PlayerWorldInput, pvp: bool, boss: bool, other: bool) -> i32 {
    let mut num: i32 = 600;
    let mut flag = false;
    if input.net_mode != 0 && !pvp {
        flag = boss;
    }
    if flag {
        num += 600;
    }
    if input.has(PLAYER_WORLD_EXPERT) {
        num = ((num as f64) * 1.5) as i32;
    }
    if flag && input.has(PLAYER_WORLD_GET_GOOD) && input.net_mode != 0 && other {
        num *= 2;
    }
    num
}

/// Whether `GetRespawnTime` reads the scans (the branch that needs `netMode != 0` and not pvp).
pub fn respawn_scan_needed(input: &PlayerWorldInput, pvp: bool) -> bool {
    input.net_mode != 0 && !pvp
}

#[cfg(test)]
mod item_tests {
    use super::*;
    use crate::player::tests::item_table;

    fn ctx<'a>(cells: &'a [std::cell::Cell<PlayerItemRow>], input: &'a PlayerWorldInput) -> PlayerContext<'a> {
        PlayerContext { input, players: &[], npcs: &[], projectiles: &[], items: cells }
    }

    #[test]
    fn coins_owned_counts_the_coin_items_of_rows_0_to_58_only() {
        let mut rows = item_table();
        rows[0].record.type_ = 71;
        rows[0].record.stack = 12; // copper
        rows[5].record.type_ = 72;
        rows[5].record.stack = 3; // silver
        rows[58].record.type_ = 74;
        rows[58].record.stack = 2; // platinum in the mouse slot (inventory[58] is part of CoinsCount)
        rows[9].record.type_ = 3507; // not a coin
        rows[9].record.stack = 1;
        rows[70].record.type_ = 73; // an armor-table row: not part of CoinsCount
        rows[70].record.stack = 9;
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        let input = PlayerWorldInput::default();
        assert_eq!(coins_owned(&ctx(cells, &input)), Ok(12 + 300 + 2_000_000));
        let empty = item_table();
        let mut empty = empty;
        let cells = std::cell::Cell::from_mut(&mut empty[..]).as_slice_of_cells();
        assert_eq!(coins_owned(&ctx(cells, &input)), Ok(0));
    }

    #[test]
    fn inventory_58_with_room_moves_into_the_inventory_and_a_full_one_keeps_it() {
        crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT).unwrap();
        let input = PlayerWorldInput::default();
        // Room: the copper coins in the mouse slot take a pickup sound and a logger entry; they are ordered CALLs (ABI 39 part 4),
        // so the native step runs them (no managed CALL 761).
        let mut rows = item_table();
        rows[58].record.type_ = 71;
        rows[58].record.stack = 5;
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        let (_, effects) = inventory_58_native(&ctx(cells, &input), false, 0).unwrap().expect("native");
        assert_eq!(effects.first(), Some(&PickupEffect::Sound(38)), "a coin plays sound 38");
        // Full: 58 inventory slots of the same non-stacking item and the mouse slot the same: nothing moves.
        let mut rows = item_table();
        for row in rows.iter_mut().take(59) {
            row.record.type_ = 1;
            row.record.stack = 1;
        }
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        assert_eq!(inventory_58_native(&ctx(cells, &input), false, 0).unwrap(), Some((Vec::new(), Vec::new())));
        // Air: nothing to do.
        let mut rows = item_table();
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        assert_eq!(inventory_58_native(&ctx(cells, &input), false, 0).unwrap(), Some((Vec::new(), Vec::new())));
    }

    #[test]
    fn kill_me_packs_the_item_table_and_the_other_hurt_entries_do_not_change() {
        use crate::player::{player_item_rows, PLAYER_ITEM_ROWS, PLAYER_ENTRY_HURT, PLAYER_ENTRY_KILL_ME, PLAYER_ENTRY_KILL_ME_FOR_GOOD, PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION};
        for entry in [PLAYER_ENTRY_HURT, PLAYER_ENTRY_KILL_ME, PLAYER_ENTRY_KILL_ME_FOR_GOOD, PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION] {
            assert_eq!(player_item_rows(entry), PLAYER_ITEM_ROWS, "entry {entry} packs the item table");
        }
        assert_eq!(player_item_rows(PLAYER_ENTRY_KILL_ME_DUST_EXPLOSION + 1), 0, "the entry after the unit keeps no rows");
    }
}

#[cfg(test)]
mod drop_tests {
    use super::*;
    use std::cell::Cell;

    fn row(t: i32, stack: i32, prefix: u8) -> PlayerItemRow {
        let mut rec = ItemRecord::new_item();
        rec.type_ = t;
        rec.stack = stack;
        rec.prefix = prefix;
        PlayerItemRow { record: rec, present: 1, ..PlayerItemRow::default() }
    }

    fn table(rows: &[(i32, PlayerItemRow)]) -> Vec<Cell<PlayerItemRow>> {
        let mut v: Vec<PlayerItemRow> = (0..PLAYER_ITEM_ROWS as i32).map(|_| row(0, 0, 0)).collect();
        for (r, x) in rows {
            v[*r as usize] = *x;
        }
        v.into_iter().map(Cell::new).collect()
    }

    /// Drives the machine as the host does: each yielded CALL is answered with nothing changed (the managed side is not run).
    fn drive(state: &mut PlayerState, cells: &[Cell<PlayerItemRow>], rng: &mut UnifiedRandom) -> Vec<PlayerCommand> {
        let input = PlayerWorldInput::default();
        let mut calls = Vec::new();
        for _ in 0..1000 {
            let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: cells };
            match drop_step(state, &ctx, rng).unwrap() {
                Some(c) => calls.push(c),
                None => return calls,
            }
        }
        panic!("the drop machine does not finish");
    }

    fn start(difficulty: u8) -> PlayerState {
        let mut state = PlayerState::default();
        state.record.difficulty = difficulty;
        state.record.position_x = 100.5;
        state.record.position_y = 200.0;
        state.record.width = 20;
        state.record.height = 42;
        state.phase = DROP_TRASH;
        state.extra[11] = 12;
        state
    }

    #[test]
    fn drop_items_spawns_each_stack_in_pristine_order_with_its_velocity() {
        let cells = table(&[
            (0, row(3507, 1, 0)),
            (1, row(3509, 1, 0)),
            (2, row(3506, 1, 0)),
            (3, row(71, 5, 0)),
            (4, row(2, 0, 0)),
            (20, row(4, 1, 3)),
            (61, row(10, 1, 0)),
            (81, row(11, 1, 0)),
            (91, row(12, 1, 0)),
            (96, row(13, 1, 0)),
        ]);
        let mut state = start(1);
        let mut rng = UnifiedRandom::new(7);
        let calls = drive(&mut state, &cells, &mut rng);
        let ids: Vec<i32> = calls.iter().map(|c| c.ints[0]).collect();
        assert_eq!(&ids[..1], &[PLAYER_CALL_DROP_TRASH_TURN_TO_AIR]);
        let spawns: Vec<&PlayerCommand> = calls.iter().filter(|c| c.ints[0] == PLAYER_CALL_DROP_SPAWN_ITEM).collect();
        let want = [(71, 5, 0), (4, 1, 3), (10, 1, 0), (11, 1, 0), (12, 1, 0), (13, 1, 0)];
        assert_eq!(spawns.len(), want.len());
        // Reference stream: the same draws, two per spawn, in the same order.
        let mut reference = UnifiedRandom::new(7);
        for (c, (t, stack, prefix)) in spawns.iter().zip(want) {
            assert_eq!(&({ c.ints })[1..8], &[100, 200, 20, 42, t, stack, prefix]);
            let vx = reference.next_range(-20, 21).unwrap() as f32 * 0.2f32;
            let vy = reference.next_range(-20, 1).unwrap() as f32 * 0.2f32;
            assert_eq!((c.floats[0], c.floats[1]), (vx, vy), "velocity of spawn type {t}");
        }
        // The loadouts hook runs once per loadout, after the misc dyes and before the reward resets.
        let loadouts: Vec<i32> = calls.iter().filter(|c| c.ints[0] == PLAYER_CALL_DROP_LOADOUT).map(|c| c.ints[1]).collect();
        assert_eq!(loadouts, vec![0, 1, 2]);
        let last_spawn = calls.iter().rposition(|c| c.ints[0] == PLAYER_CALL_DROP_SPAWN_ITEM).unwrap();
        let first_loadout = calls.iter().position(|c| c.ints[0] == PLAYER_CALL_DROP_LOADOUT).unwrap();
        assert!(last_spawn < first_loadout);
        // Final rows: the dropped slots are air, the three reward slots hold their items again.
        let rows: Vec<ItemRecord> = cells.iter().map(|c| c.get().record).collect();
        assert_eq!(({ rows[0].type_ }, { rows[1].type_ }, { rows[2].type_ }), (3507, 3509, 3506));
        assert_eq!({ rows[3].stack }, 0);
        assert_eq!({ rows[3].type_ }, 0);
        assert_eq!(({ rows[20].type_ }, { rows[20].stack }), (0, 0));
        assert_eq!(({ rows[61].type_ }, { rows[91].type_ }, { rows[96].type_ }), (0, 0, 0));
        assert_eq!({ state.phase }, 12, "the machine returns to KillMe phase 12");
    }

    #[test]
    fn gems_only_drops_the_gems_and_stops_after_the_inventory() {
        let cells = table(&[(0, row(3507, 1, 0)), (10, row(1522, 2, 0)), (11, row(1, 1, 0)), (61, row(10, 1, 0))]);
        let mut state = start(0);
        let mut rng = UnifiedRandom::new(3);
        let calls = drive(&mut state, &cells, &mut rng);
        let ids: Vec<i32> = calls.iter().map(|c| c.ints[0]).collect();
        assert_eq!(ids, vec![PLAYER_CALL_DROP_TRASH_TURN_TO_AIR, PLAYER_CALL_DROP_SPAWN_ITEM]);
        assert_eq!(&({ calls[1].ints })[1..8], &[100, 200, 20, 42, 1522, 2, 0]);
        let rows: Vec<ItemRecord> = cells.iter().map(|c| c.get().record).collect();
        assert_eq!(({ rows[10].type_ }, { rows[10].stack }), (0, 0));
        assert_eq!(({ rows[11].type_ }, { rows[11].stack }), (1, 1), "a non-gem stays");
        assert_eq!({ rows[0].type_ }, 3507, "the reward slots are not touched in gemsOnly");
        assert_eq!(({ rows[61].type_ }, { rows[61].stack }), (10, 1), "no armor pass in gemsOnly");
        assert_eq!({ state.phase }, 12);
    }

    #[test]
    fn a_net_mode_1_client_spawns_nothing() {
        let cells = table(&[(3, row(71, 5, 0))]);
        let mut state = start(1);
        let input = PlayerWorldInput { net_mode: 1, ..PlayerWorldInput::default() };
        let mut rng = UnifiedRandom::new(9);
        let mut calls = Vec::new();
        loop {
            let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: &cells };
            match drop_step(&mut state, &ctx, &mut rng).unwrap() {
                Some(c) => calls.push(c.ints[0]),
                None => break,
            }
        }
        assert!(!calls.contains(&PLAYER_CALL_DROP_SPAWN_ITEM));
        assert_eq!({ cells[3].get().record.stack }, 0);
    }

    #[test]
    fn the_drop_call_ids_are_the_block_851_to_855() {
        assert_eq!(
            [PLAYER_CALL_DROP_TRASH_TURN_TO_AIR, PLAYER_CALL_DROP_SPAWN_ITEM, PLAYER_CALL_DROP_LOADOUT, PLAYER_CALL_DROP_REWARD_ITEMS, PLAYER_CALL_DROP_TURN_ROW_TO_AIR],
            [851, 852, 853, 854, 855]
        );
    }
}

#[cfg(test)]
mod pickup_tests {
    use super::*;
    use std::cell::Cell;

    fn cells(rows: &[(i32, ItemRecord)]) -> Vec<Cell<PlayerItemRow>> {
        let mut v: Vec<PlayerItemRow> = (0..PLAYER_ITEM_ROWS as i32).map(|_| PlayerItemRow { present: 1, ..PlayerItemRow::default() }).collect();
        for (r, rec) in rows {
            v[*r as usize].record = *rec;
        }
        v.into_iter().map(Cell::new).collect()
    }

    #[test]
    fn a_pickup_into_an_empty_inventory_yields_its_sound_log_and_notify_in_order() {
        let mut mouse = ItemRecord::new_item();
        mouse.type_ = 5;
        mouse.stack = 3;
        let cs = cells(&[(58, mouse)]);
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: &cs };
        let (changes, effects) = inventory_58_native(&ctx, true, 0).unwrap().expect("the pickup is native");
        let kinds: Vec<&str> = effects
            .iter()
            .map(|e| match e {
                PickupEffect::Sound(_) => "sound",
                PickupEffect::Log { .. } => "log",
                PickupEffect::Popup { .. } => "popup",
                PickupEffect::Notify { .. } => "notify",
                PickupEffect::LucyAxe => "lucy",
            })
            .collect();
        // ReturnItemFromSlot shows no popup for this pickup: PlaySound, GetItemLogger.Add, then AchievementsHelper.NotifyItemPickup.
        assert_eq!(kinds, vec!["sound", "log", "notify"], "the native GetItem order");
        assert!(matches!(effects[0], PickupEffect::Sound(7)));
        assert!(matches!(effects[1], PickupEffect::Log { target: LogTarget::Inventory, count: 3, .. }));
        // The placement is written (the same rows as the managed pickup): the stack is in a slot and the mouse slot is empty.
        assert!(changes.iter().any(|(_, r)| r.type_ == 5 && r.stack == 3));
        assert!(changes.iter().any(|(i, r)| *i == 58 && r.type_ == 0));
    }

    #[test]
    fn a_mouse_slot_that_is_air_is_native_with_no_effects() {
        let cs = cells(&[]);
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: &cs };
        let (changes, effects) = inventory_58_native(&ctx, false, 0).unwrap().expect("native");
        assert!(changes.is_empty() && effects.is_empty());
    }
}
