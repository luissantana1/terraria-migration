//! NPC AI style 6, `NPC.AI_006_Worms` (pristine NPC.cs 51568): every worm -- devourer (7..9), giant worm (10..12),
//! eater of worlds (13..15), bone serpent (39..41), wyvern (87..92), digger (95..97), seeker (98..100), leech
//! (117..119), the stardust worm (402), the solar crawltipede (412..414), the lunar wyrms' fakes (454..459),
//! dune splitter (510..512), tomb crawler (513..515), blood eel (621..623), and 375.
//!
//! Linked segments (`Main.npc[ai[0]]`, `Main.npc[ai[1]]`) are always read through services: the per-tick peer table
//! is packed before the other segments moved this tick, so it is stale exactly where a worm looks. Segment spawning,
//! the chain despawn, death and `Transform` run in the host.
//!
//! Phases:
//!   0  type 117 first tick: sound + dust (presentation 600) -> 1.
//!   1  type 454 first tick: sound (601) -> 2.
//!   2  454..459 / 621..623 alpha fade-in (bodies ask their parent's alpha, service 600 -> 3); 402 timer -> 7.
//!   3..6  the fade-in dust (602 / 603), alpha, the 621 spark (604), the netOffset shift back.
//!   7..9  402: the burst (605), SpawnStardustMark (service 611), the dash.
//!   10 expert eater / crawler vile spit (SPAWN_NPC 666).
//!   11 despawn flags (zones, service 602 via phase 40), realLife, TargetClosest, EncourageDespawn.
//!   12 segment spawning: whole chains (service 607) or one segment (service 608).
//!   14..16 link checks (service 600): death (service 609), Transform (service 610), SendData(28).
//!   17..19 the tile scan (Skyblock.lowTiles service 604 for 13..15; KillTile effect -> TILE_OP).
//!   20 player proximity, sprite direction, 414 blink, 412 dust (606).
//!   21..22 speeds (510 zones; 117 asks the Wall of Flesh's life, service 605).
//!   23..24 aim (412 repacks every peer first, service 606), then follow (25, service 601 = parent centre) or lead:
//!   26..30 head steering: dig sound (607 / legacy 15), flag6 zones, any corrupt player (603), the chain despawn
//!      (service 612), flag8, rotation, net flags, 454 frame.
//!   31..33 eater of worlds: parent alpha (600), dust (608), alpha.
//!   40 zone answer: caches the bits for the target and returns to the asking phase.
//!
//! Locals across yields: scratch[0] flags, scratch[1] zone return phase, scratch[2]/[3] zone cache (target, bits),
//! scratch_f = num46, num47, num49, num50; extra[0..5] tile loop (x, y, num39, num40, num41), extra[4] also the link
//! bits, extra[5] num63, extra[6]/[7] num66/num67 (as bits).

pub(in crate::npc) mod kit;

use self::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 6 block).
pub const P_117_INTRO: i32 = npc_family_id(6, 0); // NPCDeath13 + 20 dust 5, i1 = direction
pub const P_454_SOUND: i32 = npc_family_id(6, 1); // Item119
pub const P_454_DUST: i32 = npc_family_id(6, 2); // 2 x dust 228 (fade-in)
pub const P_621_DUST: i32 = npc_family_id(6, 3); // 2 x dust 5 (fade-in)
pub const P_621_SPARK: i32 = npc_family_id(6, 4); // 1 x dust 5
pub const P_402_BURST: i32 = npc_family_id(6, 5); // the 50-step burst (draws in C#)
pub const P_412_DUST: i32 = npc_family_id(6, 6); // the crawltipede's two fire dusts (netOffset shift in C#)
pub const P_EOW_DIG: i32 = npc_family_id(6, 7); // SoundID.EOWDiggin at (int)position
pub const P_EOW_DUST: i32 = npc_family_id(6, 8); // 2 x dust 14

// Service ids.
pub const S_LINKS: i32 = npc_family_id(6, 0); // int bits for Main.npc[i1] / Main.npc[i2]; float = npc[i2].alpha
pub const S_NPC_CENTER: i32 = npc_family_id(6, 1); // float = npc[i1].Center.X, int = bits of Center.Y
pub const S_ZONES: i32 = npc_family_id(6, 2); // int bits of Main.player[i1] zones
pub const S_ANY_CORRUPT: i32 = npc_family_id(6, 3); // bool = any active, alive player in ZoneCorrupt
pub const S_SKYBLOCK_LOW: i32 = npc_family_id(6, 4); // bool = WorldGen.Skyblock.lowTiles
pub const S_WOF: i32 = npc_family_id(6, 5); // bool = Main.wofNPCIndex >= 0, float = its life / lifeMax
pub const S_REFRESH_PEERS: i32 = npc_family_id(6, 6); // repack every peer row
pub const S_CHAIN: i32 = npc_family_id(6, 7); // spawn a whole chain of i1 segments (87/454/513/510/621/412)
pub const S_SEGMENT: i32 = npc_family_id(6, 8); // spawn one segment of type i1 into ai[0] and link it
pub const S_DIE: i32 = npc_family_id(6, 9); // i1 = 1 AddDamageToLastAttack; life = 0, HitEffect, checkDead, inactive, SendData 28
pub const S_TRANSFORM: i32 = npc_family_id(6, 10); // Transform(i1, f0, f1)
pub const S_STARDUST_MARK: i32 = npc_family_id(6, 11); // SpawnStardustMark_StardustWorm()
pub const S_DESPAWN_CHAIN: i32 = npc_family_id(6, 12); // active = false and the ai[0] chain, with SendData 23

// Zone bits (S_ZONES).
const Z_UG_DESERT: i32 = 1;
const Z_SANDSTORM: i32 = 2;
const Z_CORRUPT: i32 = 4;
const Z_CRIMSON: i32 = 8;

// S_LINKS bits: i1 (ai[0]) in the low nibble, i2 (ai[1]) in the next.
const L_IN_RANGE: i32 = 1;
const L_ACTIVE: i32 = 2;
const L_SAME_STYLE: i32 = 4;

// scratch[0] flags.
const F_COND: i32 = 1;
const F_GROUP_621: i32 = 2;
const F_FLAG2: i32 = 4;
const F_FLAG3: i32 = 8;
const F_FLAG4: i32 = 16;
const F_SKY_LOW: i32 = 32;

const PH_START: u16 = 0;
const PH_454_SOUND: u16 = 1;
const PH_ALPHA: u16 = 2;
const PH_ALPHA_ANS: u16 = 3;
const PH_ALPHA_BODY: u16 = 4;
const PH_ALPHA_DEC: u16 = 5;
const PH_621_BACK: u16 = 6;
const PH_402_MARK: u16 = 7;
const PH_402_VEL: u16 = 8;
const PH_402_TAIL: u16 = 9;
const PH_EXPERT: u16 = 10;
const PH_FLAGS: u16 = 11;
const PH_SPAWN: u16 = 12;
const PH_LINKS: u16 = 14;
const PH_LINKS_ANS: u16 = 15;
const PH_LINKS_T2: u16 = 16;
const PH_LINKS_END: u16 = 13;
const PH_TILES: u16 = 17;
const PH_TILES_SKY: u16 = 18;
const PH_TILE_LOOP: u16 = 19;
const PH_AFTER_TILES: u16 = 20;
const PH_SPEED: u16 = 21;
const PH_SPEED_WOF: u16 = 22;
const PH_AIM: u16 = 23;
const PH_AIM2: u16 = 24;
const PH_FOLLOW: u16 = 25;
const PH_HEAD: u16 = 26;
const PH_HEAD_STEER: u16 = 27;
const PH_HEAD_CORRUPT: u16 = 28;
const PH_HEAD_DESPAWNED: u16 = 29;
const PH_HEAD_FLAG8: u16 = 30;
const PH_EOW_TAIL: u16 = 31;
const PH_EOW_DUST: u16 = 32;
const PH_EOW_DEC: u16 = 33;
const PH_EOW_TAIL_ANS: u16 = 34;
const PH_ZONE_ANS: u16 = 40;
const PH_DIE: u16 = 41;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn is_tail_checked(t: i32) -> bool {
    matches!(t, 8 | 9 | 11 | 12 | 40 | 41 | 88..=92 | 96 | 97 | 99 | 100 | 118 | 119 | 413 | 414 | 455..=459 | 511 | 512 | 514 | 515 | 622 | 623)
}
fn is_head_checked(t: i32) -> bool {
    matches!(t, 7 | 8 | 10 | 11 | 39 | 40 | 87..=91 | 95 | 96 | 98 | 99 | 117 | 118 | 412 | 413 | 454..=458 | 510 | 511 | 513 | 514 | 621 | 622)
}
fn is_lead_type(t: i32) -> bool {
    matches!(t, 7 | 10 | 13 | 39 | 95 | 98 | 117 | 510 | 513 | 621)
}

fn flag(state: &NpcAiState, f: i32) -> bool {
    state.scratch[0] & f != 0
}
fn set_flag(state: &mut NpcAiState, f: i32, on: bool) {
    if on {
        state.scratch[0] |= f;
    } else {
        state.scratch[0] &= !f;
    }
}

/// The cached zone bits of the current target, if known.
fn zones(state: &NpcAiState) -> Option<i32> {
    (state.scratch[2] == state.record.target).then_some(state.scratch[3])
}
fn ask_zones(state: &mut NpcAiState, here: u16) -> Result<Option<NpcCommand>, i32> {
    state.scratch[1] = here as i32;
    let t = state.record.target;
    yield_cmd(state, PH_ZONE_ANS, service(S_ZONES, &[t], &[]))
}

/// One link from the S_LINKS bits: (active, same aiStyle); an index pristine would throw on is an error.
fn link(bits: i32, second: bool) -> Result<(bool, bool), i32> {
    let b = if second { bits >> 4 } else { bits };
    if b & L_IN_RANGE == 0 {
        return Err(NPC_ERR_TABLE);
    }
    Ok((b & L_ACTIVE != 0, b & L_SAME_STYLE != 0))
}

fn die(state: &mut NpcAiState, tracker: bool) -> Result<Option<NpcCommand>, i32> {
    yield_cmd(state, PH_DIE, service(S_DIE, &[tracker as i32], &[]))
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            state.scratch = [0, 0, -1, 0];
            let r = &mut state.record;
            if r.npc_type == 117 && r.local_ai[1] == 0.0 {
                r.local_ai[1] = 1.0;
                let dir = if r.velocity_x < 0.0 { -1 } else { 1 };
                return yield_cmd(state, PH_454_SOUND, presentation(P_117_INTRO, &[dir], &[]));
            }
            goto(state, PH_454_SOUND)
        }
        PH_454_SOUND => {
            let r = &mut state.record;
            if r.npc_type == 454 && r.local_ai[3] == 0.0 {
                r.local_ai[3] = 1.0;
                return yield_cmd(state, PH_ALPHA, presentation(P_454_SOUND, &[], &[]));
            }
            goto(state, PH_ALPHA)
        }
        PH_ALPHA => {
            let r = &mut state.record;
            let t = r.npc_type;
            if (454..=459).contains(&t) || (621..=623).contains(&t) {
                let g621 = t >= 621;
                set_flag(state, F_GROUP_621, g621);
                let r = &mut state.record;
                if g621 {
                    r.position_x += r.net_offset_x;
                    r.position_y += r.net_offset_y;
                }
                r.dont_take_damage = (r.alpha > 0) as u8;
                if t == 454 || t == 621 {
                    set_flag(state, F_COND, true);
                    return goto(state, PH_ALPHA_BODY);
                }
                let a1 = r.ai[1] as i32;
                return yield_cmd(state, PH_ALPHA_ANS, service(S_LINKS, &[-1, a1], &[]));
            }
            if t == 402 {
                r.ai[2] += 1.0;
                let num4 = 600.0f32 - 30.0;
                if len(r.velocity_x, r.velocity_y) >= 1.0 && r.ai[2] <= num4 {
                    let m = remap(r.ai[2], num4 * 0.5, num4, 1.0, 0.5);
                    r.velocity_x *= m;
                    r.velocity_y *= m;
                }
                if r.ai[2] == num4 {
                    return yield_cmd(state, PH_402_MARK, presentation(P_402_BURST, &[], &[]));
                }
                return goto(state, PH_402_TAIL);
            }
            goto(state, PH_EXPERT)
        }
        PH_ALPHA_ANS => {
            let h = answer(host)?;
            if h.int_value & (L_IN_RANGE << 4) == 0 {
                return Err(NPC_ERR_TABLE);
            }
            set_flag(state, F_COND, h.float_value < 85.0);
            goto(state, PH_ALPHA_BODY)
        }
        PH_ALPHA_BODY => {
            if flag(state, F_COND) && state.record.dont_take_damage != 0 {
                let id = if flag(state, F_GROUP_621) { P_621_DUST } else { P_454_DUST };
                return yield_cmd(state, PH_ALPHA_DEC, presentation(id, &[], &[]));
            }
            goto(state, PH_ALPHA_DEC)
        }
        PH_ALPHA_DEC => {
            if flag(state, F_COND) {
                let r = &mut state.record;
                r.alpha -= 42;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
            }
            if !flag(state, F_GROUP_621) {
                return goto(state, PH_EXPERT);
            }
            if state.record.alpha == 0 && draw_max(rng, 5)? == 0 {
                return yield_cmd(state, PH_621_BACK, presentation(P_621_SPARK, &[], &[]));
            }
            goto(state, PH_621_BACK)
        }
        PH_621_BACK => {
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            goto(state, PH_EXPERT)
        }
        PH_402_MARK => {
            if input.net_mode != 1 {
                return yield_cmd(state, PH_402_VEL, service(S_STARDUST_MARK, &[], &[]));
            }
            goto(state, PH_402_TAIL)
        }
        PH_402_VEL => {
            let r = &mut state.record;
            let (x, y) = safe_normalize(r.velocity_x, r.velocity_y, (0.0, 0.0));
            r.velocity_x = x * 6.0;
            r.velocity_y = y * 6.0;
            r.net_update = 1;
            goto(state, PH_402_TAIL)
        }
        PH_402_TAIL => {
            let r = &mut state.record;
            if r.ai[2] >= 600.0 && input.net_mode != 1 {
                r.ai[2] = 0.0;
                r.net_update = 1;
            }
            goto(state, PH_EXPERT)
        }
        PH_EXPERT => {
            if input.net_mode != 1 && input.expert_mode != 0 {
                let t = state.record.npc_type;
                let r = &state.record;
                let mut roll = None;
                if t == 14 && ((((r.position_y / 16.0) as f64) < input.world_surface) || input.get_good_world != 0) {
                    let (cx, cy) = r.center();
                    let (x, y) = ((cx / 16.0) as i32, (cy / 16.0) as i32);
                    if in_world(&input, x, y, 0) && crate::tile_grid::projectile_tile_presence_wall(x, y)?.1 == 0 {
                        let mut n = 900;
                        if input.get_good_world != 0 {
                            n /= 2;
                        }
                        roll = Some(n);
                    }
                } else if t == 13 {
                    roll = Some(90 + ((r.life as f32 / r.life_max as f32) * 60.0 * 5.0) as i32);
                }
                if let Some(n) = roll {
                    if draw_max(rng, n)? == 0 {
                        target_closest(&mut state.record, ctx, true)?;
                        let r = &state.record;
                        let p = target_player(r, ctx)?;
                        let (cx, cy) = r.center();
                        let (pcx, pcy) = p.center();
                        if can_hit_line(cx, cy, 1, 1, pcx, pcy, 1, 1, &input)? {
                            let x = (r.position_x + (r.width / 2) as f32 + r.velocity_x) as i32;
                            let y = (r.position_y + (r.height / 2) as f32 + r.velocity_y) as i32;
                            return yield_cmd(state, PH_FLAGS, spawn_npc(x, y, 666, 0, [0.0, 1.0, 0.0, 0.0], 255));
                        }
                    }
                }
            }
            goto(state, PH_FLAGS)
        }
        PH_FLAGS => {
            let t = state.record.npc_type;
            let mut fl = false;
            let mut num11 = 0.2f32;
            match t {
                513 => {
                    let Some(z) = zones(state) else { return ask_zones(state, PH_FLAGS) };
                    fl = z & Z_UG_DESERT == 0;
                    num11 = 0.1;
                }
                10 | 39 | 95 | 117 | 510 => fl = true,
                _ => {}
            }
            let r = &mut state.record;
            if (13..=15).contains(&t) {
                r.real_life = -1;
            } else if r.ai[3] > 0.0 {
                r.real_life = r.ai[3] as i32;
            }
            let ws16 = input.world_surface * 16.0;
            let tg = r.target;
            let retarget = tg < 0 || tg == 255 || {
                let p = target_player(r, ctx)?;
                p.dead != 0 || (fl && (p.position_y as f64) < ws16)
            };
            if retarget {
                target_closest(r, ctx, true)?;
            }
            let p = target_player(r, ctx)?;
            if p.dead != 0 || (fl && (p.position_y as f64) < ws16) {
                encourage_despawn(r, 300);
                if fl {
                    r.velocity_y += num11;
                }
            }
            if t == 621 && input.day_time != 0 {
                encourage_despawn(r, 60);
                r.velocity_y += 1.0;
            }
            if input.net_mode != 1 {
                goto(state, PH_SPAWN)
            } else {
                goto(state, PH_TILES)
            }
        }
        PH_SPAWN => {
            let r = &mut state.record;
            let t = r.npc_type;
            if r.ai[0] == 0.0 && matches!(t, 87 | 454 | 513 | 510 | 621 | 412) {
                r.ai[3] = r.who_am_i as f32;
                r.real_life = r.who_am_i;
                let count = match t {
                    87 => 14,
                    454 => 30,
                    513 => draw_range(rng, 6, 10)?,
                    510 => draw_range(rng, 12, 21)?,
                    621 => 16,
                    _ => 30,
                };
                return yield_cmd(state, PH_LINKS, service(S_CHAIN, &[count], &[]));
            }
            let worm = matches!(t, 7 | 8 | 10 | 11 | 13 | 14 | 39 | 40 | 95 | 96 | 98 | 99 | 117 | 118);
            if worm && r.ai[0] == 0.0 {
                let new_type;
                if matches!(t, 7 | 10 | 13 | 39 | 95 | 98 | 117) {
                    if !(13..=15).contains(&t) {
                        r.ai[3] = r.who_am_i as f32;
                        r.real_life = r.who_am_i;
                    }
                    r.ai[2] = draw_range(rng, 8, 13)? as f32;
                    if t == 10 {
                        r.ai[2] = draw_range(rng, 4, 7)? as f32;
                    }
                    if t == 13 {
                        r.ai[2] = if input.expert_mode != 0 { 70.0 } else { 65.0 };
                    }
                    if t == 39 {
                        r.ai[2] = draw_range(rng, 14, 23)? as f32;
                        if input.get_good_world != 0 {
                            r.ai[2] += 3.0;
                            if input.remix_world != 0 {
                                r.ai[2] += 4.0;
                            }
                        }
                    }
                    if t == 95 {
                        r.ai[2] = draw_range(rng, 6, 12)? as f32;
                    }
                    if t == 98 {
                        r.ai[2] = draw_range(rng, 20, 26)? as f32;
                    }
                    if t == 117 {
                        r.ai[2] = draw_range(rng, 3, 6)? as f32;
                    }
                    if t == 7 && input.remix_world != 0 {
                        r.ai[2] *= 2.0;
                    }
                    new_type = t + 1;
                } else if matches!(t, 8 | 11 | 14 | 40 | 96 | 99 | 118) && r.ai[2] > 0.0 {
                    new_type = t;
                } else {
                    new_type = t + 1;
                }
                return yield_cmd(state, PH_LINKS, service(S_SEGMENT, &[new_type], &[]));
            }
            goto(state, PH_LINKS)
        }
        PH_LINKS => {
            let r = &state.record;
            let t = r.npc_type;
            if is_tail_checked(t) || is_head_checked(t) || (13..=15).contains(&t) {
                let (a0, a1) = (r.ai[0] as i32, r.ai[1] as i32);
                return yield_cmd(state, PH_LINKS_ANS, service(S_LINKS, &[a0, a1], &[]));
            }
            goto(state, PH_LINKS_END)
        }
        PH_LINKS_ANS => {
            let bits = answer(host)?.int_value;
            state.extra[4] = bits;
            let t = state.record.npc_type;
            if is_tail_checked(t) {
                let (a, s) = link(bits, true)?;
                if !a || !s {
                    return die(state, false);
                }
            }
            if is_head_checked(t) {
                let (a, s) = link(bits, false)?;
                if !a || !s {
                    return die(state, false);
                }
            }
            if (13..=15).contains(&t) {
                if !link(bits, true)?.0 && !link(bits, false)?.0 {
                    return die(state, true);
                }
                if t == 13 && !link(bits, false)?.0 {
                    return die(state, true);
                }
                if t == 15 && !link(bits, true)?.0 {
                    return die(state, true);
                }
                if t == 14 {
                    let (a, s) = link(bits, true)?;
                    if !a || !s {
                        let ai0 = state.record.ai[0];
                        return yield_cmd(state, PH_LINKS_T2, service(S_TRANSFORM, &[13], &[ai0, 0.0]));
                    }
                }
                return goto(state, PH_LINKS_T2);
            }
            goto(state, PH_LINKS_END)
        }
        PH_LINKS_T2 => {
            if state.record.npc_type == 14 {
                let (a, s) = link(state.extra[4], false)?;
                if !a || !s {
                    let ai1 = state.record.ai[1];
                    return yield_cmd(state, PH_LINKS_END, service(S_TRANSFORM, &[15], &[0.0, ai1]));
                }
            }
            goto(state, PH_LINKS_END)
        }
        PH_LINKS_END => {
            let r = &state.record;
            if r.active == 0 && input.net_mode == 2 {
                let w = r.who_am_i;
                return yield_cmd(state, PH_TILES, net_send(28, w, -1.0));
            }
            goto(state, PH_TILES)
        }
        PH_DIE => finish(state),
        PH_TILES => {
            let t = state.record.npc_type;
            if (13..=15).contains(&t) {
                return yield_cmd(state, PH_TILES_SKY, service(S_SKYBLOCK_LOW, &[], &[]));
            }
            set_flag(state, F_SKY_LOW, false);
            tiles_init(state);
            goto(state, PH_TILE_LOOP)
        }
        PH_TILES_SKY => {
            let low = answer(host)?.bool_value != 0;
            set_flag(state, F_SKY_LOW, low);
            tiles_init(state);
            goto(state, PH_TILE_LOOP)
        }
        PH_TILE_LOOP => tile_loop(state, rng),
        PH_AFTER_TILES => after_tiles(state, ctx),
        PH_SPEED => speed(state, ctx),
        PH_SPEED_WOF => {
            let h = answer(host)?;
            if h.bool_value != 0 {
                let num48 = h.float_value;
                let (mut n46, mut n47) = (state.scratch_f[0], state.scratch_f[1]);
                if num48 < 0.5 {
                    n46 += 1.0;
                    n47 += 0.1;
                }
                if num48 < 0.25 {
                    n46 += 1.0;
                    n47 += 0.1;
                }
                if num48 < 0.1 {
                    n46 += 2.0;
                    n47 += 0.1;
                }
                state.scratch_f[0] = n46;
                state.scratch_f[1] = n47;
            }
            goto(state, PH_AIM)
        }
        PH_AIM => {
            if state.record.npc_type == 412 {
                return yield_cmd(state, PH_AIM2, service(S_REFRESH_PEERS, &[], &[]));
            }
            goto(state, PH_AIM2)
        }
        PH_AIM2 => aim(state, ctx),
        PH_FOLLOW => {
            let h = answer(host)?;
            follow(state, h.float_value, bits_f(h.int_value));
            goto(state, PH_EOW_TAIL)
        }
        PH_HEAD => head(state, ctx),
        PH_HEAD_STEER => head_steer(state, ctx),
        PH_HEAD_CORRUPT => {
            let any = answer(host)?.bool_value != 0;
            if !any {
                let r = &state.record;
                if input.net_mode != 1 && ((r.position_y / 16.0) as f64) > (input.rock_layer + input.max_tiles_y as f64) / 2.0 {
                    return yield_cmd(state, PH_HEAD_DESPAWNED, service(S_DESPAWN_CHAIN, &[], &[]));
                }
                state.scratch_f[2] = 0.0;
                state.scratch_f[3] = state.scratch_f[0];
            }
            goto(state, PH_HEAD_FLAG8)
        }
        PH_HEAD_DESPAWNED => {
            state.scratch_f[2] = 0.0;
            state.scratch_f[3] = state.scratch_f[0];
            goto(state, PH_HEAD_FLAG8)
        }
        PH_HEAD_FLAG8 => {
            head_flag8(state, ctx)?;
            head_tail(state, ctx);
            goto(state, PH_EOW_TAIL)
        }
        PH_EOW_TAIL => {
            let r = &state.record;
            let t = r.npc_type;
            if !(13..=15).contains(&t) {
                return finish(state);
            }
            if t == 13 {
                return goto(state, PH_EOW_DUST);
            }
            let a1 = r.ai[1] as i32;
            yield_cmd(state, PH_EOW_TAIL_ANS, service(S_LINKS, &[-1, a1], &[]))
        }
        PH_EOW_TAIL_ANS => {
            let h = answer(host)?;
            if h.int_value & (L_IN_RANGE << 4) == 0 {
                return Err(NPC_ERR_TABLE);
            }
            if h.float_value >= 85.0 {
                return finish(state);
            }
            goto(state, PH_EOW_DUST)
        }
        PH_EOW_DUST => {
            let r = &state.record;
            if r.alpha > 0 && r.life > 0 {
                return yield_cmd(state, PH_EOW_DEC, presentation(P_EOW_DUST, &[], &[]));
            }
            goto(state, PH_EOW_DEC)
        }
        PH_EOW_DEC => {
            let r = &mut state.record;
            if len(r.position_x - r.old_position_x, r.position_y - r.old_position_y) > 2.0 {
                r.alpha -= 42;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
            }
            finish(state)
        }
        PH_ZONE_ANS => {
            let h = answer(host)?;
            state.scratch[2] = state.record.target;
            state.scratch[3] = h.int_value;
            let back = u16::try_from(state.scratch[1]).map_err(|_| NPC_ERR_BAD_STATE)?;
            goto(state, back)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The tile box, flag2/flag3 and the loop start.
fn tiles_init(state: &mut NpcAiState) {
    let input = state.input;
    let r = &state.record;
    let t = r.npc_type;
    let num38 = ((r.position_x / 16.0) as i32 - 1).max(0);
    let num39 = (((r.position_x + r.width as f32) / 16.0) as i32 + 2).min(input.max_tiles_x);
    let num40 = ((r.position_y / 16.0) as i32 - 1).max(0);
    let num41 = (((r.position_y + r.height as f32) / 16.0) as i32 + 2).min(input.max_tiles_y);
    let mut flag2 = false;
    let mut flag3 = (87..=92).contains(&t) || (454..=459).contains(&t) || (621..=623).contains(&t) || (412..=414).contains(&t) || t == 402;
    if (13..=15).contains(&t) && flag(state, F_SKY_LOW) {
        flag2 = true;
        flag3 = true;
    }
    set_flag(state, F_FLAG2, flag2);
    set_flag(state, F_FLAG3, flag3);
    set_flag(state, F_FLAG4, false);
    if !flag3 | flag2 {
        state.extra[0] = num38;
        state.extra[1] = num40;
    } else {
        state.extra[0] = num39; // no scan
        state.extra[1] = num40;
    }
    state.extra[2] = num39;
    state.extra[3] = num40;
    state.extra[4] = num41;
}

/// The tile scan; resumable after a KillTile effect.
fn tile_loop(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let (num39, num40, num41) = (state.extra[2], state.extra[3], state.extra[4]);
    let (mut x, mut y) = (state.extra[0], state.extra[1]);
    while x < num39 {
        while y < num41 {
            let (tx, ty) = (x, y);
            y += 1;
            let Some(c) = tile(tx, ty)? else { continue };
            if (!c.nactive || (!c.solid && (!c.solid_top || c.frame_y != 0))) && c.liquid <= 64 {
                continue;
            }
            let (vx, vy) = ((tx * 16) as f32, (ty * 16) as f32);
            let r = &state.record;
            if r.position_x + r.width as f32 > vx && r.position_x < vx + 16.0 && r.position_y + r.height as f32 > vy && r.position_y < vy + 16.0 {
                set_flag(state, F_FLAG4, true);
                set_flag(state, F_FLAG3, true);
                if draw_max(rng, 100)? == 0 && state.record.npc_type != 117 && c.nactive && c.solid {
                    state.extra[0] = x;
                    state.extra[1] = y;
                    let mut cmd = NpcCommand::new(NPC_CMD_TILE_OP);
                    for (i, v) in [0, tx, ty, 1, 1, 0].iter().enumerate() {
                        cmd.ints[i] = *v;
                    }
                    return yield_cmd(state, PH_TILE_LOOP, cmd);
                }
            }
        }
        x += 1;
        y = num40;
    }
    state.extra[0] = x;
    state.extra[1] = y;
    goto(state, PH_AFTER_TILES)
}

fn after_tiles(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let t = state.record.npc_type;
    if !flag(state, F_FLAG3) && matches!(t, 7 | 10 | 13 | 39 | 95 | 98 | 117 | 375 | 454 | 510 | 513 | 621) {
        let r = &state.record;
        let (rx, ry, rw, rh) = (r.position_x as i32, r.position_y as i32, r.width, r.height);
        let num44 = 1000;
        let mut flag5 = true;
        for p in ctx.players.iter().take(255) {
            if p.active != 0 {
                let (px, py, pw, ph) = (p.position_x as i32 - num44, p.position_y as i32 - num44, num44 * 2, num44 * 2);
                if px < rx + rw && rx < px + pw && py < ry + rh && ry < py + ph {
                    flag5 = false;
                    break;
                }
            }
        }
        if flag5 {
            set_flag(state, F_FLAG3, true);
        }
    }
    let r = &mut state.record;
    if (87..=92).contains(&t) || (454..=459).contains(&t) || (621..=623).contains(&t) {
        if r.velocity_x < 0.0 {
            r.sprite_direction = 1;
        } else if r.velocity_x > 0.0 {
            r.sprite_direction = -1;
        }
    }
    if t == 414 {
        if r.just_hit != 0 {
            r.local_ai[3] = 3.0;
        }
        if r.local_ai[2] > 0.0 {
            r.local_ai[2] -= 16.0;
            if r.local_ai[2] == 0.0 {
                r.local_ai[2] = -128.0;
            }
        } else if r.local_ai[2] < 0.0 {
            r.local_ai[2] += 16.0;
        } else if r.local_ai[3] > 0.0 {
            r.local_ai[2] = 128.0;
            r.local_ai[3] -= 1.0;
        }
    }
    if t == 412 {
        return yield_cmd(state, PH_SPEED, presentation(P_412_DUST, &[], &[]));
    }
    goto(state, PH_SPEED)
}

fn speed(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let t = state.record.npc_type;
    let mut n46 = 8.0f32;
    let mut n47 = 0.07f32;
    match t {
        95 => (n46, n47) = (5.5, 0.045),
        10 => (n46, n47) = (6.0, 0.05),
        513 => (n46, n47) = (7.0, 0.1),
        7 => (n46, n47) = (9.0, 0.1),
        13 => {
            (n46, n47) = (10.0, 0.07);
            if input.expert_mode != 0 {
                (n46, n47) = (12.0, 0.15);
            }
            if input.get_good_world != 0 {
                n46 += 4.0;
                n47 += 0.05;
            }
        }
        510 => {
            let dead = target_player(&state.record, ctx)?.dead != 0;
            let storm = if dead {
                false
            } else {
                let Some(z) = zones(state) else { return ask_zones(state, PH_SPEED) };
                z & Z_SANDSTORM != 0
            };
            (n46, n47) = if storm { (16.0, 0.35) } else { (10.0, 0.25) };
        }
        87 => (n46, n47) = (11.0, 0.25),
        621 => (n46, n47) = (15.0, 0.45),
        375 => (n46, n47) = (6.0, 0.15),
        454 => (n46, n47) = (20.0, 0.55),
        402 => (n46, n47) = (9.0, 0.3),
        39 => {
            (n46, n47) = (9.0, 0.1);
            if input.get_good_world != 0 {
                (n46, n47) = (10.0, 0.12);
            }
        }
        _ => {}
    }
    state.scratch_f[0] = n46;
    state.scratch_f[1] = n47;
    if t == 117 {
        return yield_cmd(state, PH_SPEED_WOF, service(S_WOF, &[], &[]));
    }
    goto(state, PH_AIM)
}

fn aim(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let r = &state.record;
    let t = r.npc_type;
    let p = target_player(r, ctx)?;
    let (mut cx, mut cy) = r.center();
    let (pcx, pcy) = p.center();
    let (mut num49, mut num50) = (pcx, pcy);
    if t == 412 {
        let (mut n46, mut n47) = (10.0f32, 0.3f32);
        let mut num51 = -1;
        let num52 = (pcx / 16.0) as i32;
        let num53 = (pcy / 16.0) as i32;
        'outer: for x in num52 - 2..=num52 + 2 {
            for y in num53..=num53 + 15 {
                if solid_tile2(x, y)? {
                    num51 = y;
                    break;
                }
            }
            if num51 > 0 {
                break 'outer;
            }
        }
        if num51 > 0 {
            num51 *= 16;
            let num56 = num51 - 800;
            if p.position_y > num56 as f32 {
                num50 = num56 as f32;
                if (cx - pcx).abs() < 500.0 {
                    num49 = if r.velocity_x > 0.0 { pcx + 600.0 } else { pcx - 600.0 };
                }
            }
        } else {
            n46 = 14.0;
            n47 = 0.5;
        }
        let num57 = n46 * 1.3;
        let num58 = n46 * 0.7;
        let r = &mut state.record;
        let num59 = len(r.velocity_x, r.velocity_y);
        if num59 > 0.0 {
            if num59 > num57 {
                let (x, y) = normalize(r.velocity_x, r.velocity_y);
                r.velocity_x = x * num57;
                r.velocity_y = y * num57;
            } else if num59 < num58 {
                let (x, y) = normalize(r.velocity_x, r.velocity_y);
                r.velocity_x = x * num58;
                r.velocity_y = y * num58;
            }
        }
        let (num60, num61) = if num51 > 0 { (400.0f32, 1000.0f32) } else { (60.0, 200.0) };
        let (ocx, ocy) = r.center();
        let who = r.who_am_i;
        for n in ctx.npcs.iter() {
            if n.active != 0 && n.npc_type == t && n.index != who {
                let (nx, ny) = n.center();
                let (vx, vy) = (nx - ocx, ny - ocy);
                if len(vx, vy) < num60 {
                    let (vx, vy) = normalize(vx, vy);
                    num49 -= vx * num61;
                    num50 -= vy * num61;
                }
            }
        }
        state.scratch_f[0] = n46;
        state.scratch_f[1] = n47;
    }
    num49 = ((num49 / 16.0) as i32 * 16) as f32;
    num50 = ((num50 / 16.0) as i32 * 16) as f32;
    cx = ((cx / 16.0) as i32 * 16) as f32;
    cy = ((cy / 16.0) as i32 * 16) as f32;
    num49 -= cx;
    num50 -= cy;
    if t == 375 {
        num49 *= -1.0;
        num50 *= -1.0;
    }
    let num63 = len(num49, num50);
    state.scratch_f[2] = num49;
    state.scratch_f[3] = num50;
    state.extra[5] = f_bits(num63);
    let a1 = state.record.ai[1];
    if a1 > 0.0 && a1 < (NPC_SLOTS + 1) as f32 {
        return yield_cmd(state, PH_FOLLOW, service(S_NPC_CENTER, &[a1 as i32], &[]));
    }
    goto(state, PH_HEAD)
}

/// Follow the parent segment (centre from the host).
fn follow(state: &mut NpcAiState, parent_x: f32, parent_y: f32) {
    let input = state.input;
    let r = &mut state.record;
    let t = r.npc_type;
    let (cx, cy) = r.center();
    let mut num49 = parent_x - cx;
    let mut num50 = parent_y - cy;
    r.rotation = atan2(num50, num49) + 1.57;
    let mut num63 = len(num49, num50);
    let mut num64 = r.width as f32;
    if (87..=92).contains(&t) {
        num64 = 42.0;
    }
    if (454..=459).contains(&t) {
        num64 = 36.0;
    }
    if (513..=515).contains(&t) {
        num64 -= 6.0;
    }
    if (412..=414).contains(&t) {
        num64 += 6.0;
    }
    if (621..=623).contains(&t) {
        num64 = 24.0;
    }
    if input.get_good_world != 0 && (13..=15).contains(&t) {
        num64 = 62.0;
    }
    num63 = (num63 - num64) / num63;
    num49 *= num63;
    num50 *= num63;
    r.velocity_x = 0.0;
    r.velocity_y = 0.0;
    r.position_x += num49;
    r.position_y += num50;
    if (87..=92).contains(&t) || (454..=459).contains(&t) || (621..=623).contains(&t) {
        if num49 < 0.0 {
            r.sprite_direction = 1;
        } else if num49 > 0.0 {
            r.sprite_direction = -1;
        }
    }
}

/// The lead segment: free fall when out of the ground, or the dig sound and steering.
fn head(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let (n46, n47) = (state.scratch_f[0], state.scratch_f[1]);
    let num49 = state.scratch_f[2];
    if !flag(state, F_FLAG3) {
        let r = &mut state.record;
        target_closest(r, ctx, true)?;
        if r.npc_type == 39 && r.velocity_y < 0.0 {
            r.velocity_y += 0.08;
        } else {
            r.velocity_y += 0.11;
        }
        if r.velocity_y > n46 {
            r.velocity_y = n46;
        }
        if ((r.velocity_x.abs() + r.velocity_y.abs()) as f64) < n46 as f64 * 0.4 {
            if r.velocity_x < 0.0 {
                r.velocity_x -= n47 * 1.1;
            } else {
                r.velocity_x += n47 * 1.1;
            }
        } else if r.velocity_y == n46 {
            if r.velocity_x < num49 {
                r.velocity_x += n47;
            } else if r.velocity_x > num49 {
                r.velocity_x -= n47;
            }
        } else if r.velocity_y > 4.0 {
            if r.velocity_x < 0.0 {
                r.velocity_x += n47 * 0.9;
            } else {
                r.velocity_x -= n47 * 0.9;
            }
        }
        head_tail(state, ctx);
        return goto(state, PH_EOW_TAIL);
    }
    let r = &mut state.record;
    let t = r.npc_type;
    if t != 621 && t != 87 && t != 117 && t != 454 && t != 412 && r.sound_delay == 0 && (!(13..=15).contains(&t) || !flag(state, F_SKY_LOW) || flag(state, F_FLAG4)) {
        let r = &mut state.record;
        let mut num65 = bits_f(state.extra[5]) / 40.0;
        if num65 < 10.0 {
            num65 = 10.0;
        }
        if num65 > 20.0 {
            num65 = 20.0;
        }
        r.sound_delay = num65 as i32;
        let (x, y) = (r.position_x as i32, r.position_y as i32);
        let c = if (13..=15).contains(&t) { presentation(P_EOW_DIG, &[x, y], &[]) } else { legacy_sound(15, x, y, 1) };
        return yield_cmd(state, PH_HEAD_STEER, c);
    }
    goto(state, PH_HEAD_STEER)
}

fn head_steer(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &state.record;
    let t = r.npc_type;
    let p = target_player(r, ctx)?;
    let dead = p.dead != 0;
    let surface = (p.position_y as f64) < input.world_surface * 16.0;
    let need = (matches!(t, 7 | 13) && !dead) || (matches!(t, 513 | 510) && surface);
    let z = if need {
        match zones(state) {
            Some(z) => z,
            None => return ask_zones(state, PH_HEAD_STEER),
        }
    } else {
        0
    };
    let n46 = state.scratch_f[0];
    let (mut num49, mut num50) = (state.scratch_f[2], state.scratch_f[3]);
    let num63 = len(num49, num50);
    let num66 = num49.abs();
    let num67 = num50.abs();
    let num68 = n46 / num63;
    num49 *= num68;
    num50 *= num68;
    state.scratch_f[2] = num49;
    state.scratch_f[3] = num50;
    state.extra[5] = f_bits(num63);
    state.extra[6] = f_bits(num66);
    state.extra[7] = f_bits(num67);
    let mut flag6 = false;
    if matches!(t, 7 | 13) && ((z & Z_CORRUPT == 0 && z & Z_CRIMSON == 0) || dead) {
        flag6 = true;
    }
    let desert_out = surface && z & Z_SANDSTORM == 0 && z & Z_UG_DESERT == 0;
    if (t == 513 && desert_out) || dead {
        flag6 = true;
    }
    if (t == 510 && desert_out) || dead {
        flag6 = true;
    }
    if flag6 {
        return yield_cmd(state, PH_HEAD_CORRUPT, service(S_ANY_CORRUPT, &[], &[]));
    }
    goto(state, PH_HEAD_FLAG8)
}

fn head_flag8(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let (n46, n47) = (state.scratch_f[0], state.scratch_f[1]);
    let (num49, num50) = (state.scratch_f[2], state.scratch_f[3]);
    let num63 = bits_f(state.extra[5]);
    let (num66, num67) = (bits_f(state.extra[6]), bits_f(state.extra[7]));
    let r = &mut state.record;
    let t = r.npc_type;
    let p = target_player(r, ctx)?;
    let (_, pcy) = p.center();
    let dead = p.dead != 0;
    let mut flag8 = false;
    let opposed = |r: &NpcRecord| (r.velocity_x > 0.0 && num49 < 0.0) || (r.velocity_x < 0.0 && num49 > 0.0) || (r.velocity_y > 0.0 && num50 < 0.0) || (r.velocity_y < 0.0 && num50 > 0.0);
    let climb = |r: &mut NpcRecord| {
        if r.velocity_x.abs() < n46 / 2.0 {
            if r.velocity_x == 0.0 {
                r.velocity_x -= r.direction as f32;
            }
            r.velocity_x *= 1.1;
        } else if r.velocity_y > -n46 {
            r.velocity_y -= n47;
        }
    };
    if t == 87 {
        if opposed(&*r) && r.velocity_x.abs() + r.velocity_y.abs() > n47 / 2.0 && num63 < 300.0 {
            flag8 = true;
            if r.velocity_x.abs() + r.velocity_y.abs() < n46 {
                r.velocity_x *= 1.1;
                r.velocity_y *= 1.1;
            }
        }
        if r.center().1 > pcy || ((pcy / 16.0) as f64) > input.world_surface || dead {
            flag8 = true;
            climb(&mut *r);
        }
    }
    if t == 454 || t == 621 {
        let num72 = if t == 621 { 120.0 } else { 300.0 };
        if opposed(&*r) && r.velocity_x.abs() + r.velocity_y.abs() > n47 / 2.0 && num63 < num72 {
            flag8 = true;
            if r.velocity_x.abs() + r.velocity_y.abs() < n46 {
                r.velocity_x *= 1.1;
                r.velocity_y *= 1.1;
            }
        }
        if r.position_y > p.position_y || dead {
            flag8 = true;
            climb(&mut *r);
        }
    }
    if !flag8 {
        if (r.velocity_x > 0.0 && num49 > 0.0) || (r.velocity_x < 0.0 && num49 < 0.0) || (r.velocity_y > 0.0 && num50 > 0.0) || (r.velocity_y < 0.0 && num50 < 0.0) {
            if r.velocity_x < num49 {
                r.velocity_x += n47;
            } else if r.velocity_x > num49 {
                r.velocity_x -= n47;
            }
            if r.velocity_y < num50 {
                r.velocity_y += n47;
            } else if r.velocity_y > num50 {
                r.velocity_y -= n47;
            }
            if num50.abs() < n46 * 0.2 && ((r.velocity_x > 0.0 && num49 < 0.0) || (r.velocity_x < 0.0 && num49 > 0.0)) {
                if r.velocity_y > 0.0 {
                    r.velocity_y += n47 * 2.0;
                } else {
                    r.velocity_y -= n47 * 2.0;
                }
            }
            if num49.abs() < n46 * 0.2 && ((r.velocity_y > 0.0 && num50 < 0.0) || (r.velocity_y < 0.0 && num50 > 0.0)) {
                if r.velocity_x > 0.0 {
                    r.velocity_x += n47 * 2.0;
                } else {
                    r.velocity_x -= n47 * 2.0;
                }
            }
        } else if num66 > num67 {
            if r.velocity_x < num49 {
                r.velocity_x += n47 * 1.1;
            } else if r.velocity_x > num49 {
                r.velocity_x -= n47 * 1.1;
            }
            if r.velocity_x.abs() + r.velocity_y.abs() < n46 * 0.5 {
                if r.velocity_y > 0.0 {
                    r.velocity_y += n47;
                } else {
                    r.velocity_y -= n47;
                }
            }
        } else {
            if r.velocity_y < num50 {
                r.velocity_y += n47 * 1.1;
            } else if r.velocity_y > num50 {
                r.velocity_y -= n47 * 1.1;
            }
            if r.velocity_x.abs() + r.velocity_y.abs() < n46 * 0.5 {
                if r.velocity_x > 0.0 {
                    r.velocity_x += n47;
                } else {
                    r.velocity_x -= n47;
                }
            }
        }
    }
    Ok(())
}

/// Rotation, the lead types' net flags and the 454 mouth frame (the end of the lead branch).
fn head_tail(state: &mut NpcAiState, ctx: &NpcContext) {
    let flag3 = flag(state, F_FLAG3);
    let r = &mut state.record;
    let t = r.npc_type;
    r.rotation = atan2(r.velocity_y, r.velocity_x) + PI / 2.0;
    if is_lead_type(t) {
        let want = if flag3 { 1.0 } else { 0.0 };
        if r.local_ai[0] != want {
            r.net_update = 1;
        }
        r.local_ai[0] = want;
        let (vx, vy, ox, oy) = (r.velocity_x, r.velocity_y, r.old_velocity_x, r.old_velocity_y);
        if ((vx > 0.0 && ox < 0.0) || (vx < 0.0 && ox > 0.0) || (vy > 0.0 && oy < 0.0) || (vy < 0.0 && oy > 0.0)) && r.just_hit == 0 {
            r.net_update = 1;
        }
    }
    if t == 454 {
        let Some(p) = ctx.player(r.target) else { return };
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let num73 = len(pcx - cx, pcy - cy);
        let mut num74 = 0;
        let (nx, ny) = normalize(pcx - cx, pcy - cy);
        let vr = atan2(r.velocity_y, r.velocity_x);
        if angle_towards(atan2(ny, nx), vr, PI / 2.0) == vr && num73 < 350.0 {
            num74 = 4;
        }
        let n = num74 as f64;
        if n > r.frame_counter {
            r.frame_counter += 1.0;
        }
        if n < r.frame_counter {
            r.frame_counter -= 1.0;
        }
        if r.frame_counter < 0.0 {
            r.frame_counter = 0.0;
        }
        if r.frame_counter > 4.0 {
            r.frame_counter = 4.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::kit::test_support::*;
    use super::*;

    fn worm(ty: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            ai_style: 6,
            who_am_i: 5,
            position_x: 3000.0,
            position_y: 1000.0,
            width: 22,
            height: 22,
            direction: 1,
            target: 0,
            old_target: 0,
            life: 100,
            life_max: 100,
            time_left: 750,
            scale: 1.0,
            ..NpcRecord::default()
        }
    }

    fn input() -> NpcAiInput {
        NpcAiInput { net_mode: 0, max_tiles_x: 0, max_tiles_y: 0, world_surface: 300.0, rock_layer: 400.0, ..NpcAiInput::default() }
    }

    /// The host: links answered as alive and same-style; segment spawns write ai[0].
    fn host(c: &NpcCommand, r: &mut NpcRecord) -> NpcHostResult {
        let mut h = NpcHostResult::default();
        if c.kind == NPC_CMD_SERVICE {
            match c.ints[0] {
                S_LINKS => {
                    let one = |i: i32| if (0..=200).contains(&i) { L_IN_RANGE | L_ACTIVE | L_SAME_STYLE } else { 0 };
                    h.int_value = one(c.ints[1]) | one(c.ints[2]) << 4;
                }
                S_SEGMENT | S_CHAIN => r.ai[0] = 9.0,
                S_NPC_CENTER => {
                    h.float_value = 3100.0;
                    h.int_value = f_bits(1000.0);
                }
                _ => {}
            }
        }
        h
    }

    #[test]
    fn devourer_head_spawns_its_body_then_falls_without_tiles() {
        let (ps, ns) = test_tables();
        // No tile grid in unit tests: the tile scan box is empty because max_tiles is 0.
        let (r, cs) = run(6, worm(7), input(), &ps, &ns, 7, host).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_SEGMENT), (NPC_CMD_SERVICE, S_LINKS)]);
        assert!((8.0..13.0).contains(&{ r.ai }[2]), "segment count drawn");
        assert_eq!({ r.ai }[3], 5.0);
        assert_eq!({ r.real_life }, 5);
        // Out of the ground and within 1000 px of the player: flag3 stays off, so it falls (TargetClosest + gravity).
        assert!({ r.rotation }.is_finite());
    }

    #[test]
    fn body_follows_its_parent_from_the_host_centre() {
        let (ps, ns) = test_tables();
        let mut w = worm(8);
        w.ai = [9.0, 4.0, 3.0, 4.0];
        let (r, cs) = run(6, w, input(), &ps, &ns, 3, host).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_LINKS), (NPC_CMD_SERVICE, S_NPC_CENTER)]);
        assert_eq!({ r.velocity_x }, 0.0);
        // Parent centre (3100, 1000), own centre (3011, 1011): moved to `width` (22) px from it.
        let (cx, cy) = r.center();
        let d = len(3100.0 - cx, 1000.0 - cy);
        assert!((d - 22.0).abs() < 0.01, "distance {d}");
        assert_eq!({ r.real_life }, 4);
    }

    #[test]
    fn dead_parent_kills_the_segment() {
        let (ps, ns) = test_tables();
        let mut w = worm(9);
        w.ai = [0.0, 4.0, 0.0, 4.0];
        let dead = |c: &NpcCommand, _: &mut NpcRecord| {
            let mut h = NpcHostResult::default();
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_LINKS {
                h.int_value = (L_IN_RANGE | L_ACTIVE) | (L_IN_RANGE << 4);
            }
            h
        };
        let (_, cs) = run(6, w, input(), &ps, &ns, 3, dead).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_LINKS), (NPC_CMD_SERVICE, S_DIE)]);
    }

    #[test]
    fn eater_of_worlds_middle_transforms_and_wyvern_spawns_a_chain() {
        let (ps, ns) = test_tables();
        let mut w = worm(14);
        w.ai = [10.0, 4.0, 0.0, 0.0];
        let orphan = |c: &NpcCommand, r: &mut NpcRecord| {
            let mut h = NpcHostResult::default();
            if c.kind == NPC_CMD_SERVICE {
                match c.ints[0] {
                    S_LINKS => h.int_value = (L_IN_RANGE | L_ACTIVE | L_SAME_STYLE) | (L_IN_RANGE << 4),
                    S_TRANSFORM => r.npc_type = c.ints[1],
                    S_SKYBLOCK_LOW => h.bool_value = 0,
                    _ => {}
                }
            }
            h
        };
        let (r, cs) = run(6, w, input(), &ps, &ns, 3, orphan).unwrap();
        assert_eq!(&ids(&cs)[..3], &[(NPC_CMD_SERVICE, S_LINKS), (NPC_CMD_SERVICE, S_TRANSFORM), (NPC_CMD_SERVICE, S_SKYBLOCK_LOW)]);
        assert_eq!({ r.npc_type }, 13);
        assert_eq!({ r.real_life }, -1);

        let (r, cs) = run(6, worm(87), input(), &ps, &ns, 3, host).unwrap();
        assert_eq!({ cs[0].ints }[0], S_CHAIN);
        assert_eq!({ cs[0].ints }[1], 14);
        assert_eq!({ r.ai }[3], 5.0);
    }

    #[test]
    fn zones_are_asked_once_per_target_and_bad_resume_is_refused() {
        let (ps, ns) = test_tables();
        let mut w = worm(513);
        w.ai = [9.0, 0.0, 0.0, 5.0];
        let (_, cs) = run(6, w, input(), &ps, &ns, 3, host).unwrap();
        assert_eq!(cs.iter().filter(|c| c.ints[0] == S_ZONES && c.kind == NPC_CMD_SERVICE).count(), 1);
        let ctx = NpcContext { input: &w_input(), players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut s = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 6, phase: PH_FOLLOW, ..NpcAiState::default() };
        assert_eq!(advance(&mut s, None, &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
    }

    fn w_input() -> NpcAiInput {
        input()
    }
}
