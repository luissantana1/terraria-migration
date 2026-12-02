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
use crate::item::inventory::{get_item, GetItemSettings};
use super::u14_gate::item_rec;
use crate::item::world_native::NativeDefaults;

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
                state.phase = 41;
                return call_at(state, 41, PLAYER_CALL_HURT_DISMOUNT_CHECK, &[reason]);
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
                state.phase = 12;
                return call_at(state, 12, PLAYER_CALL_KILL_ME_DROP_ITEMS, &[(state.record.difficulty == 0 || state.record.difficulty == 3) as i32]);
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
                // `if (!inventory[58].IsAir) inventory[58] = GetItem(inventory[58], ReturnItemFromSlot)` (native; the
                // managed CALL 761 runs it when the native defaults fault), then the owner's `Main.mouseItem = inventory[58]`.
                match inventory_58_native(ctx)? {
                    Some(changes) => {
                        for (r, rec) in changes {
                            set_item(state, ctx, r, rec)?;
                        }
                        if owner(state) {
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
fn inventory_58_native(ctx: &PlayerContext) -> Result<Option<Vec<(i32, ItemRecord)>>, i32> {
    let mut before = Vec::with_capacity(PLAYER_INVENTORY_SLOTS as usize);
    for row in 0..PLAYER_INVENTORY_SLOTS {
        before.push(item_rec(ctx, row)?);
    }
    if before[58].type_ == 0 {
        return Ok(Some(Vec::new()));
    }
    let mut inventory = before.clone();
    let fault = std::cell::Cell::new(0);
    let mut env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    let mut bank: Vec<ItemRecord> = Vec::new();
    let left = match get_item(&mut env, &mut inventory, &mut bank, before[58], GetItemSettings::RETURN_ITEM_FROM_SLOT) {
        Ok(left) => left,
        Err(_) => return Ok(None),
    };
    inventory[58] = left;
    // A pickup places through the presentation side effects (sound, logger, pickup notice): any of them faults, and the
    // step falls back to the managed CALL 761. So the native path is the empty mouse slot and the no-room case.
    if fault.get() != 0 {
        return Ok(None);
    }
    Ok(Some((0..PLAYER_INVENTORY_SLOTS).filter(|&i| inventory[i as usize] != before[i as usize]).map(|i| (i, inventory[i as usize])).collect()))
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
        // Room: the copper coins in the mouse slot would take a pickup sound and a logger entry (presentation): the native
        // step declines and the managed CALL 761 runs.
        let mut rows = item_table();
        rows[58].record.type_ = 71;
        rows[58].record.stack = 5;
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        assert_eq!(inventory_58_native(&ctx(cells, &input)).unwrap(), None);
        // Full: 58 inventory slots of the same non-stacking item and the mouse slot the same: nothing moves.
        let mut rows = item_table();
        for row in rows.iter_mut().take(59) {
            row.record.type_ = 1;
            row.record.stack = 1;
        }
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        assert_eq!(inventory_58_native(&ctx(cells, &input)).unwrap(), Some(Vec::new()));
        // Air: nothing to do.
        let mut rows = item_table();
        let cells = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
        assert_eq!(inventory_58_native(&ctx(cells, &input)).unwrap(), Some(Vec::new()));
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
