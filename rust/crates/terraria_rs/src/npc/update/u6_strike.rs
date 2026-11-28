//! ABI 30 unit 6 `strike`: StrikeNPC and checkDead. **Ported** (N30-007); both entries admitted.
//!
//! Entries (npc/update.rs):
//! * entry 96 `StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner)` -> int
//! * entry 97 `checkDead()`
//!
//! Source: pristine NPC.cs 82228-82567 StrikeNPC_Inner (the outer `StrikeNPC` keeps the netcode and pending-damage
//! bookkeeping managed), 82137-82162 checkArmorPenetration (not called by either entry), 82602-82656 LadyBugLuck /
//! NPCLuck, 78995-79232 checkDead, 79233-79260 DropTombstoneTownNPC (service), 79378-79395 DropEoWLoot, 78987-78994
//! PrepareForDeathAnimation. CombatText, HitEffect (CALL 28, 8,449 lines of dust/gore) and the hit/death sounds stay
//! managed presentation; NPCLoot is CALL 29 (drop database).
//!
//! Ids: presentation and service `npc_unit_id(6, 0..=999)` = 156000..=156999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit6Strike.cs` (`PresentationUnit6` / `ServiceUnit6`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 156000 | presentation | strike CombatText: i1 = damage, i2 = crit, i3 = fromNet (color from `friendly`) |
//! | 156001 | presentation | `Gore.NewGore(position, velocity, 517)` (type 346 at half life) |
//! | 156002 | presentation | hit sound: i1 = `(int)ai[1]` for type 1 (critter-in-a-bottle sounds) else -1 (`HitSound`), i2 = rare chicken |
//! | 156003 | presentation | Skeletron's red-hat taunt (`SkeletronText.Taunt1` chat broadcast) |
//! | 156004 | presentation | death sound (`DeathSound`, NPCDeath6 for a shimmered type 229) |
//! | 156100 | service      | `LocalPlayerInteraction()`, then `PlayerInteraction(owner)` in single player (i1 = owner) |
//! | 156101 | service      | types 438/379: `Main.npc[i1].localAI[0] = 1` when it is 0 |
//! | 156102 | service      | town NPC partner `Main.npc[i1]` (draws `Next(300)`), i2 = hitDirection |
//! | 156103 | service      | damage bookkeeping: `NPCDamageTracker.AddDamage` (i3), `AddStrikeDamage`, and for `realLife >= 0` the life of `Main.npc[realLife]` (i1 = owner, i2 = damage) |
//! | 156104 | service      | types 113/114 dying: `HitEffect(i1, i2)` on every active 113/114 |
//! | 156105 | service      | `Main.npc[i1].checkDead()` (realLife) |
//! | 156106 | service      | `SetStrikePhaseChange(this)` (multiplayer client only) |
//! | 156107 | service      | `LadyBugKilled(f0/f1, gold = i1)` |
//! | 156108 | service      | `MoonLord_SpawnTrueEyeOfCthulhu()` |
//! | 156109 | service      | `StingerExplosion()` |
//! | 156110 | service      | getGoodWorld Skeletron: three hand spawns (tile search, draws in C#) |
//! | 156111 | service      | `NPC.noSpawnCycle = true` (private static) |
//! | 156112 | service      | town NPC death: NPCLuck, death text, DropTombstoneTownNPC, broadcast |
//! | 156113 | service      | clothier: `!AnyNPCs(35)` and a `killClothier` player -> `SpawnSkeletron` |
//! | 156114 | service      | `WorldGen.prioritizedTownNPCType = 0` when it is this type |
//! | 156115 | service      | DropEoWLoot: bool = no other active 13/14/15 |
//! | 156116 | service      | type 134 loot: `position` = the closest destroyer segment's (to `Main.player[target].Center`) |
//! | 156117 | service      | `DD2Event.CheckProgress`, frost/pumpkin moon progress, invasion progress |
//!
//! Strike phases: 0 damage + CombatText, 1 interaction, 2 justHit / 438-379, 3 town partner, 4 town / AI-style
//! reactions / gore, 5 bookkeeping, 6 life + knockback + HitEffect, 7 hit sound, 8 checkDead, 9 done.
//! checkDead phases: 0 gates and phase-change bosses, 1 taunt, 2 ladybug, 3 death-animation bosses (30/31 Moon Lord),
//! 4 stinger, 5/6 getGoodWorld EoW spawn, 7 hands, 8 noSpawnCycle, 9 town death, 10 clothier, 11 prioritized, 12 death
//! sound, 13-16 loot, 17 inactive + getGoodWorld projectile, 18 progress, 99 done.

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const P_COMBAT_TEXT: i32 = npc_unit_id(NPC_UNIT_STRIKE, 0);
pub const P_GORE_346: i32 = npc_unit_id(NPC_UNIT_STRIKE, 1);
pub const P_HIT_SOUND: i32 = npc_unit_id(NPC_UNIT_STRIKE, 2);
pub const P_SKELETRON_TAUNT: i32 = npc_unit_id(NPC_UNIT_STRIKE, 3);
pub const P_DEATH_SOUND: i32 = npc_unit_id(NPC_UNIT_STRIKE, 4);
pub const S_INTERACTION: i32 = npc_unit_id(NPC_UNIT_STRIKE, 100);
pub const S_WAKE_LOCAL_AI0: i32 = npc_unit_id(NPC_UNIT_STRIKE, 101);
pub const S_TOWN_PARTNER: i32 = npc_unit_id(NPC_UNIT_STRIKE, 102);
pub const S_DAMAGE: i32 = npc_unit_id(NPC_UNIT_STRIKE, 103);
pub const S_HIT_EFFECT_ALL_WOF: i32 = npc_unit_id(NPC_UNIT_STRIKE, 104);
pub const S_CHECK_DEAD_OTHER: i32 = npc_unit_id(NPC_UNIT_STRIKE, 105);
pub const S_STRIKE_PHASE_CHANGE: i32 = npc_unit_id(NPC_UNIT_STRIKE, 106);
pub const S_LADYBUG_KILLED: i32 = npc_unit_id(NPC_UNIT_STRIKE, 107);
pub const S_MOONLORD_TRUE_EYE: i32 = npc_unit_id(NPC_UNIT_STRIKE, 108);
pub const S_STINGER_EXPLOSION: i32 = npc_unit_id(NPC_UNIT_STRIKE, 109);
pub const S_GOODWORLD_HANDS: i32 = npc_unit_id(NPC_UNIT_STRIKE, 110);
pub const S_NO_SPAWN_CYCLE: i32 = npc_unit_id(NPC_UNIT_STRIKE, 111);
pub const S_TOWN_DEATH: i32 = npc_unit_id(NPC_UNIT_STRIKE, 112);
pub const S_CLOTHIER: i32 = npc_unit_id(NPC_UNIT_STRIKE, 113);
pub const S_PRIORITIZED_RESET: i32 = npc_unit_id(NPC_UNIT_STRIKE, 114);
pub const S_EOW_LAST_SEGMENT: i32 = npc_unit_id(NPC_UNIT_STRIKE, 115);
pub const S_DESTROYER_LOOT_POSITION: i32 = npc_unit_id(NPC_UNIT_STRIKE, 116);
pub const S_DEATH_PROGRESS: i32 = npc_unit_id(NPC_UNIT_STRIKE, 117);

const PHASE_DONE: u16 = 99;

/// Per-entry admission: both entries are ported.
pub fn admits(entry: i32) -> bool {
    ADMITTED && (entry == NPC_ENTRY_STRIKE || entry == NPC_ENTRY_CHECK_DEAD)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (p, Some(h)) if p > 0 && h.status == 0 => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    match state.args.kind as i32 {
        NPC_ENTRY_STRIKE => strike(state, host, ctx, rng),
        NPC_ENTRY_CHECK_DEAD => check_dead(state, host),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Helpers.

fn yield_to(state: &mut NpcAiState, next: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = next;
    state.waiting = c.kind;
    Ok(c)
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn presentation(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c
}

fn ai(r: &NpcRecord, k: usize) -> f32 {
    let a = r.ai;
    a[k]
}
fn set_ai(r: &mut NpcRecord, k: usize, v: f32) {
    let mut a = r.ai;
    a[k] = v;
    r.ai = a;
}
fn local_ai(r: &NpcRecord, k: usize) -> f32 {
    let a = r.local_ai;
    a[k]
}
fn set_local_ai(r: &mut NpcRecord, k: usize, v: f32) {
    let mut a = r.local_ai;
    a[k] = v;
    r.local_ai = a;
}

/// `NPC.RedHatSkeletronAdjustmentsEnabled()`.
fn red_hat_skeletron(r: &NpcRecord) -> bool {
    let t = r.npc_type;
    if (t != 35 || ai(r, 3) != 1.0) && (t != 36 || local_ai(r, 3) != 1.0) && (t != 32 || local_ai(r, 3) != 1.0) {
        if t == 33 {
            return ai(r, 3) == 1.0;
        }
        return false;
    }
    true
}

/// `PrepareForDeathAnimation()` without its `SetStrikePhaseChange(this)` tail (service 156106, yielded by the caller
/// on a multiplayer client, the only mode where it does anything).
fn prepare_for_death_animation(r: &mut NpcRecord) {
    r.life = r.life_max;
    r.dont_take_damage = 1;
    r.net_update = 1;
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 96: StrikeNPC_Inner (pristine NPC.cs 82228). scratch[0] = damage dealt (num), scratch[1] = flag (instant kill
// from the server).

fn strike(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = host;
    let args = state.args;
    let (damage_in, hit_direction, crit, from_net, owner) = (args.ints[0], args.ints[1], args.ints[2] != 0, args.ints[3] != 0, args.ints[4]);
    let knock_back = args.floats[0];
    let input = ctx.input;
    let net_mode = input.net_mode;
    loop {
        match state.phase {
            0 => {
                let r = &mut state.record;
                let flag = damage_in >= 9999 && owner == 255;
                state.scratch[1] = flag as i32;
                // NetUpdateLowPriority()
                r.net_update_pending_full_spam_cooldown = 1;
                let take = crate::trs_calc_damage_npcs_take(damage_in, r.defense);
                let mut num = f64::max(1.0, take * (if crit { 2.0 } else { 1.0 })) as i32;
                if red_hat_skeletron(r) {
                    num = i32::max(1, (num as f32 * 0.7f32) as i32);
                }
                if r.taken_damage_multiplier > 1.0 {
                    num = (num as f32 * r.taken_damage_multiplier) as i32;
                }
                num = i32::max(1, num);
                state.scratch[0] = num;
                if !flag && r.life_max > 1 {
                    let mut c = presentation(P_COMBAT_TEXT);
                    c.ints[1] = num;
                    c.ints[2] = crit as i32;
                    c.ints[3] = from_net as i32;
                    return yield_to(state, 1, c);
                }
                state.phase = 1;
            }
            1 => {
                // LocalPlayerInteraction(), then PlayerInteraction(owner) in single player: both walk other NPCs.
                if owner == input.my_player {
                    let mut c = service(S_INTERACTION);
                    c.ints[1] = owner;
                    return yield_to(state, 2, c);
                }
                state.phase = 2;
            }
            2 => {
                let r = &mut state.record;
                r.just_hit = 1;
                let t = r.npc_type;
                if (t == 438 || t == 379) && net_mode != 1 {
                    let num2 = (0.0f32 - ai(r, 3) - 1.0f32) as i32;
                    if num2 > -1 {
                        let mut c = service(S_WAKE_LOCAL_AI0);
                        c.ints[1] = num2;
                        return yield_to(state, 3, c);
                    }
                }
                state.phase = 3;
            }
            3 => {
                let r = &state.record;
                if r.town_npc != 0 && r.ai_style == 7 {
                    let a0 = ai(r, 0);
                    if a0 == 3.0 || a0 == 4.0 || a0 == 16.0 || a0 == 17.0 {
                        let mut c = service(S_TOWN_PARTNER);
                        c.ints[1] = ai(r, 2) as i32;
                        c.ints[2] = hit_direction;
                        return yield_to(state, 4, c);
                    }
                }
                state.phase = 4;
            }
            4 => {
                let r = &mut state.record;
                if r.town_npc != 0 {
                    set_ai(r, 0, 1.0);
                    let draw = rng.next_max(300).map_err(|_| NPC_ERR_RNG)?;
                    set_ai(r, 1, (300 + draw) as f32);
                    set_ai(r, 2, 0.0);
                    set_local_ai(r, 3, 0.0);
                    r.direction = hit_direction;
                    r.net_update = 1;
                }
                if net_mode != 1 && r.ai_style == 87 && ai(r, 0) == 0.0 {
                    set_ai(r, 0, 1.0);
                    set_ai(r, 1, 0.0);
                    r.net_update = 1;
                }
                if r.ai_style == 8 {
                    if net_mode != 1 {
                        let t = r.npc_type;
                        if t == 172 {
                            set_ai(r, 0, 450.0);
                        } else if t == 283 || t == 284 {
                            if rng.next_max(2).map_err(|_| NPC_ERR_RNG)? == 0 {
                                set_ai(r, 0, 390.0);
                                r.net_update = 1;
                            }
                        } else if t == 533 {
                            if rng.next_max(3).map_err(|_| NPC_ERR_RNG)? != 0 {
                                set_ai(r, 0, 181.0);
                                r.net_update = 1;
                            }
                        } else {
                            set_ai(r, 0, 400.0);
                        }
                        target_closest(r, ctx, true)?;
                    }
                    if r.npc_type == 693 {
                        set_local_ai(r, 1, local_ai(r, 0) + 250.0);
                        set_local_ai(r, 2, 10.0);
                    }
                }
                if r.ai_style == 97 && net_mode != 1 {
                    set_local_ai(r, 1, 1.0);
                    target_closest(r, ctx, true)?;
                }
                let num = state.scratch[0];
                let (life, life_max) = (r.life, r.life_max);
                if r.npc_type == 346
                    && life as f64 >= life_max as f64 * 0.5
                    && ((life.wrapping_sub(num)) as f64) < life_max as f64 * 0.5
                {
                    return yield_to(state, 5, presentation(P_GORE_346));
                }
                state.phase = 5;
            }
            5 => {
                let r = &mut state.record;
                match r.npc_type {
                    184 | 535 => set_local_ai(r, 0, 60.0),
                    185 => set_local_ai(r, 0, 1.0),
                    _ => {}
                }
                if r.immortal == 0 {
                    let mut c = service(S_DAMAGE);
                    c.ints[1] = owner;
                    c.ints[2] = state.scratch[0];
                    c.ints[3] = (net_mode != 1 && state.scratch[1] == 0) as i32;
                    return yield_to(state, 6, c);
                }
                state.phase = 6;
            }
            6 => {
                let num = state.scratch[0];
                let r = &mut state.record;
                // The service did the tracker and AddStrikeDamage (and, for realLife >= 0, the shared life).
                if r.immortal == 0 && r.real_life < 0 {
                    r.life = r.life.wrapping_sub(num);
                }
                if let Some((vx, vy)) = crate::npc_knockback_core(
                    r.velocity_x,
                    r.velocity_y,
                    knock_back,
                    r.knock_back_resist,
                    crit,
                    num,
                    r.life_max,
                    input.expert_mode != 0,
                    r.no_gravity != 0,
                    r.on_fire2 != 0,
                    hit_direction,
                    r.npc_type,
                ) {
                    r.velocity_x = vx;
                    r.velocity_y = vy;
                }
                if (r.npc_type == 113 || r.npc_type == 114) && r.life <= 0 {
                    let mut c = service(S_HIT_EFFECT_ALL_WOF);
                    c.ints[1] = hit_direction;
                    c.ints[2] = num;
                    return yield_to(state, 7, c);
                }
                let mut c = call(NPC_CALL_HIT_EFFECT);
                c.ints[1] = hit_direction;
                let (lo, hi) = f64_to_ints(num as f64);
                c.ints[2] = lo;
                c.ints[3] = hi;
                return yield_to(state, 7, c);
            }
            7 => {
                let r = &state.record;
                let mut c = presentation(P_HIT_SOUND);
                c.ints[1] = -1;
                if r.npc_type == 1 {
                    let sel = ai(r, 1) as i32;
                    c.ints[1] = sel;
                    if sel == 5485 {
                        c.ints[2] = (rng.next_max(5).map_err(|_| NPC_ERR_RNG)? == 0) as i32;
                    }
                }
                return yield_to(state, 8, c);
            }
            8 => {
                let real_life = state.record.real_life;
                if real_life >= 0 {
                    let mut c = service(S_CHECK_DEAD_OTHER);
                    c.ints[1] = real_life;
                    return yield_to(state, 9, c);
                }
                return yield_to(state, 9, call(NPC_CALL_CHECK_DEAD));
            }
            9 => {
                state.phase = 10;
                state.waiting = NPC_CMD_DONE;
                return Ok(done_with(state.scratch[0], 0.0));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 97: checkDead (pristine NPC.cs 78995). scratch_f[0..2] = the saved position around the destroyer's loot.

fn check_dead(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    let input = state.input;
    let net_mode = input.net_mode;
    let good_world = input.get_good_world != 0;
    loop {
        match state.phase {
            0 => {
                let r = &mut state.record;
                if r.active == 0 || (r.real_life >= 0 && r.real_life != r.who_am_i) || r.life > 0 {
                    state.phase = PHASE_DONE;
                    continue;
                }
                if r.npc_type == 371 {
                    set_ai(r, 0, 1.0);
                    set_ai(r, 1, 4.0);
                    prepare_for_death_animation(r);
                    if net_mode == 1 {
                        return yield_to(state, 1, service(S_STRIKE_PHASE_CHANGE));
                    }
                }
                state.phase = 1;
            }
            1 => {
                let r = &state.record;
                if r.npc_type == 35 && ai(r, 3) == 1.0 {
                    return yield_to(state, 2, presentation(P_SKELETRON_TAUNT));
                }
                state.phase = 2;
            }
            2 => {
                let r = &state.record;
                if r.npc_type == 604 || r.npc_type == 605 {
                    let (cx, cy) = r.center();
                    let mut c = service(S_LADYBUG_KILLED);
                    c.floats[0] = cx;
                    c.floats[1] = cy;
                    c.ints[1] = (r.npc_type == 605) as i32;
                    return yield_to(state, 3, c);
                }
                state.phase = 3;
            }
            3 => {
                let r = &mut state.record;
                let t = r.npc_type;
                if t == 397 || t == 396 {
                    if ai(r, 0) != -2.0 {
                        set_ai(r, 0, -2.0);
                        set_ai(r, if t != 396 { 1 } else { 2 }, 0.0);
                        prepare_for_death_animation(r);
                        if net_mode == 1 {
                            return yield_to(state, 30, service(S_STRIKE_PHASE_CHANGE));
                        }
                        state.phase = 30;
                        continue;
                    }
                    state.phase = PHASE_DONE;
                    continue;
                }
                if t == 398 && ai(r, 0) != 2.0 {
                    set_ai(r, 0, 2.0);
                    prepare_for_death_animation(r);
                    if net_mode == 1 {
                        return yield_to(state, PHASE_DONE, service(S_STRIKE_PHASE_CHANGE));
                    }
                    state.phase = PHASE_DONE;
                    continue;
                }
                if (t == 517 || t == 422 || t == 507 || t == 493) && ai(r, 2) != 1.0 {
                    set_ai(r, 2, 1.0);
                    set_ai(r, 1, 0.0);
                    prepare_for_death_animation(r);
                    if net_mode == 1 {
                        return yield_to(state, PHASE_DONE, service(S_STRIKE_PHASE_CHANGE));
                    }
                    state.phase = PHASE_DONE;
                    continue;
                }
                if t == 548 && ai(r, 1) != 1.0 {
                    set_ai(r, 1, 1.0);
                    set_ai(r, 0, 0.0);
                    r.life = r.life_max;
                    r.dont_take_damage_from_hostiles = 1;
                    r.net_update = 1;
                    state.phase = PHASE_DONE;
                    continue;
                }
                state.phase = 4;
            }
            30 => {
                if net_mode != 1 {
                    return yield_to(state, PHASE_DONE, service(S_MOONLORD_TRUE_EYE));
                }
                state.phase = PHASE_DONE;
            }
            4 => {
                let t = state.record.npc_type;
                if net_mode != 1 && good_world && (t == 42 || t == 176 || (231..=235).contains(&t)) {
                    return yield_to(state, 5, service(S_STINGER_EXPLOSION));
                }
                state.phase = 5;
            }
            5 => {
                let r = &state.record;
                if net_mode != 1 && good_world && r.npc_type == 13 {
                    let (cx, _) = r.center();
                    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
                    c.ints[0] = cx as i32;
                    c.ints[1] = (r.position_y + r.height as f32) as i32;
                    c.ints[2] = -12;
                    c.ints[3] = 0;
                    c.ints[4] = 255;
                    c.ints[5] = 0;
                    return yield_to(state, 6, c);
                }
                state.phase = 7;
            }
            6 => {
                let num = host.map(|h| h.int_value).ok_or(NPC_ERR_BAD_HOST)?;
                if net_mode == 2 && num < NPC_SLOTS as i32 {
                    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
                    c.ints[0] = 23;
                    c.ints[1] = -1;
                    c.ints[2] = -1;
                    c.ints[3] = num;
                    return yield_to(state, 7, c);
                }
                state.phase = 7;
            }
            7 => {
                if net_mode != 1 && good_world && state.record.npc_type == 36 {
                    return yield_to(state, 8, service(S_GOODWORLD_HANDS));
                }
                state.phase = 8;
            }
            8 => {
                return yield_to(state, 9, service(S_NO_SPAWN_CYCLE));
            }
            9 => {
                let r = &state.record;
                if r.town_npc != 0 && r.npc_type != 37 && r.npc_type != 453 {
                    return yield_to(state, 10, service(S_TOWN_DEATH));
                }
                state.phase = 10;
            }
            10 => {
                // !Main.IsItDay() is remixWorld || !dayTime; AnyNPCs(35) and killClothier are the host's.
                let night = input.remix_world != 0 || input.day_time == 0;
                if net_mode != 1 && night && state.record.npc_type == 54 {
                    return yield_to(state, 11, service(S_CLOTHIER));
                }
                state.phase = 11;
            }
            11 => {
                let r = &state.record;
                if r.town_npc != 0 && net_mode != 1 && r.homeless != 0 {
                    return yield_to(state, 12, service(S_PRIORITIZED_RESET));
                }
                state.phase = 12;
            }
            12 => {
                return yield_to(state, 13, presentation(P_DEATH_SOUND));
            }
            13 => {
                let t = state.record.npc_type;
                if t == 13 || t == 14 || t == 15 {
                    return yield_to(state, 14, service(S_EOW_LAST_SEGMENT));
                }
                if t == 134 {
                    state.scratch_f[0] = state.record.position_x;
                    state.scratch_f[1] = state.record.position_y;
                    return yield_to(state, 15, service(S_DESTROYER_LOOT_POSITION));
                }
                return yield_to(state, 17, call(NPC_CALL_NPC_LOOT));
            }
            14 => {
                let last = host.map(|h| h.bool_value != 0).ok_or(NPC_ERR_BAD_HOST)?;
                if last {
                    state.record.boss = 1;
                }
                return yield_to(state, 17, call(NPC_CALL_NPC_LOOT));
            }
            15 => {
                return yield_to(state, 16, call(NPC_CALL_NPC_LOOT));
            }
            16 => {
                state.record.position_x = state.scratch_f[0];
                state.record.position_y = state.scratch_f[1];
                state.phase = 17;
            }
            17 => {
                let r = &mut state.record;
                r.active = 0;
                if good_world && net_mode != 1 && r.npc_type == 631 {
                    let (cx, cy) = r.center();
                    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
                    c.floats[0] = cx;
                    c.floats[1] = cy;
                    c.floats[4] = 10.0;
                    c.ints[0] = 99;
                    c.ints[1] = 70;
                    c.ints[2] = input.my_player;
                    c.ints[3] = 0;
                    return yield_to(state, 18, c);
                }
                state.phase = 18;
            }
            18 => {
                return yield_to(state, PHASE_DONE, service(S_DEATH_PROGRESS));
            }
            PHASE_DONE => {
                state.phase = PHASE_DONE + 1;
                state.waiting = NPC_CMD_DONE;
                return Ok(done_with(0, 0.0));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resume(state: &NpcAiState, host: NpcHostResult) -> (i32, NpcAiState, NpcCommand) {
        let (ps, ns) = (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let host = NpcHostResult { rng: state.rng, ..host };
        let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
        let status = trs_npc_update_resume(state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut c);
        (status, out, c)
    }

    /// Drive an entry to DONE, answering every command with `answer` (record unchanged). Returns the DONE command,
    /// the final state and the command trail.
    fn drive(entry: i32, args: NpcCommand, record: NpcRecord, input: NpcAiInput, answer: NpcHostResult) -> (NpcCommand, NpcAiState, Vec<NpcCommand>) {
        let (status, mut state, mut command) = super::super::tests::run_entry(entry, args, record, input);
        assert_eq!(status, 0);
        let mut trail = Vec::new();
        for _ in 0..64 {
            if { command.kind } == NPC_CMD_DONE {
                return (command, state, trail);
            }
            trail.push(command);
            let (status, next, c) = resume(&state, answer);
            assert_eq!(status, 0, "trail {:?}", trail.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect::<Vec<_>>());
            state = next;
            command = c;
        }
        panic!("no DONE");
    }

    fn strike_args(damage: i32, kb: f32, dir: i32, crit: bool, owner: i32) -> NpcCommand {
        let mut a = NpcCommand::default();
        a.ints = [damage, dir, crit as i32, 0, owner, 0, 0, 0];
        a.floats[0] = kb;
        a
    }

    fn slime() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 2, real_life: -1, life: 50, life_max: 50, defense: 4, knock_back_resist: 1.0, who_am_i: 3, ..NpcRecord::default() }
    }

    #[test]
    fn admits_both_entries() {
        assert!(admits(NPC_ENTRY_STRIKE) && admits(NPC_ENTRY_CHECK_DEAD));
        assert!(!admits(NPC_ENTRY_STRIKE + 2));
    }

    #[test]
    fn strike_deals_damage_knocks_back_and_returns_it() {
        let input = NpcAiInput { my_player: 0, ..NpcAiInput::default() };
        let (done, state, trail) = drive(NPC_ENTRY_STRIKE, strike_args(20, 5.0, 1, false, 7), slime(), input, NpcHostResult::default());
        // 20 - 4 * 0.5 = 18
        assert_eq!({ done.ints }[0], 18);
        assert_eq!({ state.record.life }, 32);
        assert_eq!(state.record.just_hit, 1);
        assert_eq!(state.record.net_update_pending_full_spam_cooldown, 1);
        // num8 = 180 > 50: velocity.X += 5 twice capped at 5; Y = -3.75
        assert_eq!(({ state.record.velocity_x }, { state.record.velocity_y }), (5.0, -3.75));
        let kinds: Vec<(u16, i32)> = trail.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect();
        assert_eq!(
            kinds,
            vec![
                (NPC_CMD_PRESENTATION, P_COMBAT_TEXT),
                (NPC_CMD_SERVICE, S_DAMAGE),
                (NPC_CMD_CALL, NPC_CALL_HIT_EFFECT),
                (NPC_CMD_PRESENTATION, P_HIT_SOUND),
                (NPC_CMD_CALL, NPC_CALL_CHECK_DEAD),
            ]
        );
    }

    #[test]
    fn strike_crit_redhat_and_immortal() {
        let mut r = slime();
        r.npc_type = 35;
        r.ai = [0.0, 0.0, 0.0, 1.0];
        r.immortal = 1;
        let (done, state, _) = drive(NPC_ENTRY_STRIKE, strike_args(20, 0.0, -1, true, 7), r, NpcAiInput::default(), NpcHostResult::default());
        // 18 * 2 = 36, * 0.7 = 25
        assert_eq!({ done.ints }[0], 25);
        assert_eq!({ state.record.life }, 50, "immortal");
    }

    #[test]
    fn strike_town_npc_draws_and_reacts() {
        let mut r = slime();
        r.town_npc = 1;
        r.ai_style = 7;
        let (_, state, _) = drive(NPC_ENTRY_STRIKE, strike_args(10, 0.0, -1, false, 7), r, NpcAiInput::default(), NpcHostResult::default());
        let mut managed = NpcRng::default().to_rng().unwrap();
        let draw = managed.next_max(300).unwrap();
        assert_eq!({ state.record.ai }, [1.0, (300 + draw) as f32, 0.0, 0.0]);
        assert_eq!({ state.record.direction }, -1);
    }

    #[test]
    fn check_dead_alive_is_a_no_op_and_dead_loots() {
        let (done, state, trail) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), slime(), NpcAiInput::default(), NpcHostResult::default());
        assert_eq!({ done.kind }, NPC_CMD_DONE);
        assert!(trail.is_empty());
        assert_eq!(state.record.active, 1);
        let mut r = slime();
        r.life = 0;
        let (_, state, trail) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), r, NpcAiInput::default(), NpcHostResult::default());
        assert_eq!(state.record.active, 0);
        let kinds: Vec<(u16, i32)> = trail.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect();
        assert_eq!(
            kinds,
            vec![
                (NPC_CMD_SERVICE, S_NO_SPAWN_CYCLE),
                (NPC_CMD_PRESENTATION, P_DEATH_SOUND),
                (NPC_CMD_CALL, NPC_CALL_NPC_LOOT),
                (NPC_CMD_SERVICE, S_DEATH_PROGRESS),
            ]
        );
    }

    #[test]
    fn check_dead_death_animation_bosses_stop_early() {
        let mut r = slime();
        r.npc_type = 398;
        r.life = -5;
        r.life_max = 1000;
        let (_, state, trail) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), r, NpcAiInput::default(), NpcHostResult::default());
        assert!(trail.is_empty());
        assert_eq!(({ state.record.life }, state.record.dont_take_damage, { state.record.ai }[0], state.record.active), (1000, 1, 2.0, 1));
        let mut r = slime();
        r.npc_type = 396;
        r.life = 0;
        let (_, state, trail) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), r, NpcAiInput::default(), NpcHostResult::default());
        assert_eq!(trail.len(), 1);
        assert_eq!({ trail[0].ints }[0], S_MOONLORD_TRUE_EYE);
        assert_eq!({ state.record.ai }[0], -2.0);
    }

    #[test]
    fn check_dead_eow_and_destroyer_paths() {
        let mut r = slime();
        r.npc_type = 13;
        r.life = 0;
        let answer = NpcHostResult { bool_value: 1, ..NpcHostResult::default() };
        let (_, state, _) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), r, NpcAiInput::default(), answer);
        assert_eq!(state.record.boss, 1);
        let mut r = slime();
        r.npc_type = 134;
        r.life = 0;
        r.position_x = 64.0;
        let (_, state, trail) = drive(NPC_ENTRY_CHECK_DEAD, NpcCommand::default(), r, NpcAiInput::default(), NpcHostResult::default());
        assert!(trail.iter().any(|c| { c.ints }[0] == S_DESTROYER_LOOT_POSITION));
        assert_eq!({ state.record.position_x }, 64.0);
    }
}
