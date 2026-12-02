//! NPC AI style 1, `NPC.AI_001_Slimes` (pristine NPC.cs ~61035), as a phase machine over the shared pump (npc.rs).
//!
//! Native: the whole simulation (item-slime stat changes and sizes, the type 1 colour blend, the shooters' aim, the
//! hop/jump state machine, water, TargetClosest, collision probes) and every `Main.rand` draw that is not inside a
//! host call. Host: dust, light, gore, particles and names (presentation ids 100..=115), and the services 100..=111
//! for world facts the inputs do not carry (the one-time item roll, tile paint, buff immunities, slime rain, gravity,
//! the hive bee spawn, tile placement, difficulty-scaled projectile damage). Ids are the style 1 block of npc.rs; the
//! C# handlers are in csharp/common/PortDiag/NpcStyle1.cs.
//!
//! Locals that survive a yield:
//!   extra[0] paint flag (`flag`), extra[1] `flag2` (ore slime above the player), extra[2] `flag3` (aggressive),
//!   extra[3] shooter loop counter, extra[5] slime rain value, extra[6] slime rain 0 unknown / 1 known / 2 asked,
//!   scratch[0] projectile damage, scratch[1] CountNPCS(658),
//!   scratch_f[0..2] shooter origin, scratch_f[2] shooter distance.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 1 block, npc.rs).
pub const P_GOLDEN: i32 = npc_family_id(1, 0); // ai[1] == 75 on type 1: AddLight, i1 = 1 also the dust (draws in C#)
pub const P_NAME: i32 = npc_family_id(1, 1); // _givenName = SpecialNPCName for item id i1
pub const P_ORE: i32 = npc_family_id(1, 2); // ore slime: AddLight(position, color / 500) + name for item i1
pub const P_HERB: i32 = npc_family_id(1, 3); // herb slime: i1 = 1 dust 41, then AddLight
pub const P_CONFETTI_DUST: i32 = npc_family_id(1, 4); // confetti slime dust (draws in C#)
pub const P_CONFETTI_GORE: i32 = npc_family_id(1, 5); // confetti slime gore (draws in C#)
pub const P_ICE_DUST: i32 = npc_family_id(1, 6); // slush / snow slime dust 135 (draws in C#)
pub const P_HELL_DUST: i32 = npc_family_id(1, 7); // hell slime dusts 6 and 31 (draws in C#)
pub const P_POO: i32 = npc_family_id(1, 8); // poo slime fly particle (draws in C#)
pub const P_LAVA: i32 = npc_family_id(1, 9); // type 59 AddLight + dust 6
pub const P_DUST81: i32 = npc_family_id(1, 10); // type 81 dust 14
pub const P_DUST147: i32 = npc_family_id(1, 11); // type 147 dust 76
pub const P_GOLD667: i32 = npc_family_id(1, 12); // type 667 AddLight, i1 = 1 also dust 246
pub const P_SHIMMER676: i32 = npc_family_id(1, 13); // type 676 AddLight(Center, 23), i1 = 1 also dust 306 (draws in C#)
pub const P_DUST184: i32 = npc_family_id(1, 14); // type 184 dust 76
pub const P_RAINBOW: i32 = npc_family_id(1, 15); // type 244 AddLight(Disco) + AI_001_SetRainbowSlimeColor

// Service ids.
pub const S_ITEM_ROLL: i32 = npc_family_id(1, 0); // the SlimeCanContainItems ai[1] == 0 block (all draws in C#)
pub const S_PAINT: i32 = npc_family_id(1, 1); // type 1 paint tint loop; int bit0 = flag, bit1 = Main.slimeRain
pub const S_ORE: i32 = npc_family_id(1, 2); // ore slime buffImmune writes; bool = above-player check, float = gravity
pub const S_WEB: i32 = npc_family_id(1, 3); // web slime: PlaceTile(i1, i2, 51) when empty (+ SendTileSquare)
pub const S_HIVE: i32 = npc_family_id(1, 4); // hive slime: spawn a bee (draws in C#)
pub const S_HERB_PLANT: i32 = npc_family_id(1, 5); // herb slime: PlaceSuitableHerbHere at (i1, i2 + 1), localAI[3]++
pub const S_TORCH: i32 = npc_family_id(1, 6); // torch slime: AddBuff(24, 216000) + buffImmune
pub const S_DAMAGE_MULTILERP: i32 = npc_family_id(1, 8); // int = GetAttackDamage_ForProjectiles_MultiLerp(f0, f1, f2)
pub const S_SLIME_RAIN: i32 = npc_family_id(1, 9); // bool = Main.slimeRain
pub const S_GRAVITY: i32 = npc_family_id(1, 10); // float = NPC.gravity
pub const S_CAN_HIT_PLAYER: i32 = npc_family_id(1, 11); // bool = Collision.CanHit(this, Main.player[i1])
pub const S_DART_ODDS: i32 = npc_family_id(1, 12); // int = 300, -120 for noTrapsWorld, -120 for getGoodWorld

// Phases.
const PH_START: u16 = 0;
const PH_ITEM_ROLL: u16 = 1;
const PH_PAINT: u16 = 2;
const PH_PAINT_DONE: u16 = 3;
const PH_ITEMS: u16 = 4;
const PH_ORE_DONE: u16 = 5;
const PH_BRANCH: u16 = 6;
const PH_STONE_GRAVITY: u16 = 7;
const PH_CLOUD_GRAVITY: u16 = 8;
const PH_HIVE_CAN_HIT: u16 = 9;
const PH_HERB_PLANT: u16 = 10;
const PH_CONFETTI_GORE: u16 = 11;
const PH_DART_ODDS: u16 = 12;
const PH_AFTER_ITEMS: u16 = 30;
const PH_FLAG3: u16 = 31;
const PH_FLAG3_RAIN: u16 = 32;
const PH_TYPES_A: u16 = 33;
const PH_667: u16 = 34;
const PH_676: u16 = 35;
const PH_184_DUST: u16 = 36;
const PH_184: u16 = 37;
const PH_535: u16 = 38;
const PH_658: u16 = 39;
const PH_SPREAD_LOOP: u16 = 40;
const PH_SPREAD_SHOT: u16 = 41;
const PH_658_DAMAGE: u16 = 42;
const PH_658_LOOP: u16 = 43;
const PH_658_SHOT: u16 = 44;
const PH_658_SINGLE_DAMAGE: u16 = 45;
const PH_659: u16 = 46;
const PH_659_DAMAGE: u16 = 47;
const PH_204: u16 = 48;
const PH_204_LOOP: u16 = 49;
const PH_204_SHOT: u16 = 50;
const PH_204_SECOND: u16 = 51;
const PH_TAIL: u16 = 60;
const PH_MOVE: u16 = 61;
const PH_DONE: u16 = 99;

const VOICE_CHANGE_ITEMS: [i32; 15] = [5507, 5502, 5485, 5484, 5506, 5503, 5534, 5499, 5500, 5505, 5501, 5504, 5508, 5509, 215];

fn slime_can_contain_items(t: i32) -> bool {
    matches!(t, 1 | 59 | 147 | 184 | 537)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Branch {
    Dart539,
    Ore,
    Dirt,
    Wood,
    Stone,
    Cloud,
    Web,
    Granite,
    Marble,
    Spike,
    Torch,
    Poo,
    Hive,
    Honey,
    Herb,
    Balloon,
    Confetti,
    Slush,
    Snow,
    Fossil,
    Heart,
    Conveyor,
    Hell,
    Voice,
}

/// The `else if` chain of the item block (only reached with SlimeCanContainItems and ai[1] > 0).
fn item_branch(r: &NpcRecord, input: &NpcAiInput) -> Result<Option<Branch>, i32> {
    let a = r.ai[1];
    let vy = r.velocity_y;
    Ok(Some(if a == 539.0 && input.net_mode != 1 {
        Branch::Dart539
    } else if a == 364.0 || a == 1104.0 || a == 365.0 || a == 1105.0 || a == 366.0 || a == 1106.0 {
        Branch::Ore
    } else if a == 2.0 {
        Branch::Dirt
    } else if a == 9.0 {
        Branch::Wood
    } else if a == 3.0 && vy != 0.0 {
        Branch::Stone
    } else if a == 751.0 && vy != 0.0 {
        Branch::Cloud
    } else if a == 150.0 {
        Branch::Web
    } else if a == 3086.0 {
        Branch::Granite
    } else if a == 3081.0 {
        Branch::Marble
    } else if a == 147.0 {
        Branch::Spike
    } else if a == 8.0 && input.get_good_world != 0 {
        Branch::Torch
    } else if a == 5395.0 {
        Branch::Poo
    } else if a == 1124.0 {
        Branch::Hive
    } else if a == 1125.0 {
        Branch::Honey
    } else if a == 314.0 {
        Branch::Herb
    } else if a == 3736.0 || a == 3737.0 || a == 3738.0 {
        Branch::Balloon
    } else if a == 1345.0 {
        Branch::Confetti
    } else if a == 1103.0 {
        Branch::Slush
    } else if a == 593.0 {
        Branch::Snow
    } else if a == 3347.0 {
        Branch::Fossil
    } else if a == 29.0 {
        Branch::Heart
    } else if a == 3609.0 {
        Branch::Conveyor
    } else if a == 174.0 {
        Branch::Hell
    } else if a > 0.0 && a < crate::item::registry::item_count().map_err(|_| NPC_ERR_BAD_STATE)? as f32 && VOICE_CHANGE_ITEMS.contains(&(a as i32)) && r.life_max == r.def_life_max {
        Branch::Voice
    } else {
        return Ok(None);
    }))
}

fn draw_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn presentation(id: i32, i1: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c.ints[1] = i1;
    c
}

fn service(id: i32, i1: i32, i2: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.ints[2] = i2;
    c
}

fn projectile(state: &NpcAiState, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = knock_back;
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = state.input.my_player;
    c
}

/// `new Color((c.R * 19 + r) / 20, ...)` on the packed colour (R in the low byte).
fn blend(color: u32, r: i32, g: i32, b: i32, a: i32) -> u32 {
    let ch = |shift: u32, add: i32| -> u32 { ((((color >> shift) & 0xff) as i32 * 19 + add) / 20).clamp(0, 255) as u32 };
    ch(0, r) | ch(8, g) << 8 | ch(16, b) << 16 | ch(24, a) << 24
}

fn type1_tint(r: &mut NpcRecord, input: &NpcAiInput) {
    let c = r.color;
    let a = r.ai[1];
    let t = |r_: i32, g: i32, b: i32, al: i32| Some((r_, g, b, al));
    let target = if a == 751.0 {
        t(185, 235, 255, 100)
    } else if a == 2.0 {
        t(169, 125, 93, 150)
    } else if a == 3.0 {
        t(128, 128, 128, 150)
    } else if a == 9.0 {
        t(229, 149, 93, 150)
    } else if a == 150.0 {
        t(193, 202, 203, 100)
    } else if a == 3086.0 {
        t(59, 28, 136, 150)
    } else if a == 3081.0 {
        t(138, 145, 170, 150)
    } else if a == 147.0 {
        t(189, 159, 139, 150)
    } else if a == 29.0 {
        t(220, 36, 117, 125)
    } else if a == 3609.0 {
        t(232, 172, 162, 150)
    } else if a == 3736.0 {
        t(255, 66, 152, 125)
    } else if a == 3737.0 {
        t(179, 132, 255, 125)
    } else if a == 3738.0 {
        t(0, 206, 180, 125)
    } else if a == 1345.0 {
        t(200, 200, 200, 50)
    } else if a == 5395.0 {
        t(198, 72, 12, 150)
    } else if a == 1124.0 {
        t(255, 158, 49, 150)
    } else if a == 1125.0 {
        t(255, 156, 12, 150)
    } else if a == 314.0 {
        t(79, 163, 241, 75)
    } else if a == 364.0 {
        t(37, 118, 172, 100)
    } else if a == 1104.0 {
        t(227, 52, 14, 100)
    } else if a == 365.0 {
        t(22, 119, 125, 100)
    } else if a == 1105.0 {
        t(205, 30, 199, 100)
    } else if a == 366.0 {
        t(173, 15, 13, 100)
    } else if a == 1106.0 {
        t(91, 90, 119, 100)
    } else if a == 8.0 && input.get_good_world != 0 {
        t(253, 62, 3, 100)
    } else {
        None
    };
    if let Some((cr, cg, cb, ca)) = target {
        r.color = blend(c, cr, cg, cb, ca);
    }
}

/// `NPC.CountNPCS(type)` over the context table.
fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

/// `(float)Math.Sqrt(x * x + y * y)` with the float sum.
fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// The target player when it is active, alive and aggressive (`!wet` checked by the caller).
fn hostile_target<'a>(r: &NpcRecord, ctx: &NpcContext<'a>) -> Option<&'a NpcPlayer> {
    let t = r.target;
    let p = ctx.player(t)?;
    if p.active != 0 && p.dead == 0 && !ctx.input.no_aggro(t as usize) {
        Some(p)
    } else {
        None
    }
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    // On a resume the host answer belongs to the phase the yield named; phases that need its values take it once.
    let mut host = host.copied();
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
}

/// One phase. `Ok(None)` continues with the next phase; `Ok(Some)` yields.
fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &state.record;
            if r.npc_type == 1 && r.ai[1] == 75.0 {
                let dust = draw_max(rng, 12)? == 0;
                return yield_cmd(state, PH_ITEM_ROLL, presentation(P_GOLDEN, dust as i32));
            }
            state.phase = PH_ITEM_ROLL;
        }
        PH_ITEM_ROLL => {
            let r = &state.record;
            if slime_can_contain_items(r.npc_type) && r.ai[1] == 0.0 && input.net_mode != 1 && r.value > 0.0 {
                return yield_cmd(state, PH_PAINT, service(S_ITEM_ROLL, 0, 0));
            }
            state.phase = PH_PAINT;
        }
        PH_PAINT => {
            if state.record.npc_type == 1 {
                return yield_cmd(state, PH_PAINT_DONE, service(S_PAINT, 0, 0));
            }
            state.extra[0] = 0;
            state.extra[6] = 0;
            state.phase = PH_ITEMS;
        }
        PH_PAINT_DONE => {
            let h = answer(host)?;
            state.extra[0] = h.int_value & 1;
            state.extra[5] = (h.int_value >> 1) & 1;
            state.extra[6] = 1;
            state.phase = PH_ITEMS;
        }
        PH_ITEMS => {
            let flag = state.extra[0] != 0;
            state.extra[1] = 0;
            {
                let r = &mut state.record;
                if r.npc_type == 1 && r.ai[1] > 0.0 && !flag {
                    type1_tint(r, &input);
                }
            }
            let r = &state.record;
            if !(slime_can_contain_items(r.npc_type) && r.ai[1] > 0.0) {
                state.phase = PH_AFTER_ITEMS;
                return Ok(None);
            }
            match item_branch(r, &input)? {
                None => state.phase = PH_AFTER_ITEMS,
                Some(Branch::Dart539) => {
                    // Main.noTrapsWorld is not an input: the host answers the odds (300 - 120 per world flag).
                    return yield_cmd(state, PH_DART_ODDS, service(S_DART_ODDS, 0, 0));
                }
                Some(Branch::Ore) => {
                    let r = &mut state.record;
                    r.lava_immune = 1;
                    r.defense = r.def_defense + 30;
                    r.damage = r.def_damage * 3;
                    r.knock_back_resist = 0.0;
                    if r.life_max == r.def_life_max {
                        r.position_x += (r.width / 2) as f32;
                        r.position_y += r.height as f32;
                        r.scale *= 1.2;
                        r.width = (r.width as f32 * r.scale) as i32;
                        r.height = (r.height as f32 * r.scale) as i32;
                        r.position_x -= (r.width / 2) as f32;
                        r.position_y -= r.height as f32;
                        if r.life == r.life_max {
                            r.life = r.def_life_max * 3;
                        }
                        r.life_max = r.def_life_max * 3;
                    }
                    return yield_cmd(state, PH_ORE_DONE, service(S_ORE, 0, 0));
                }
                Some(Branch::Voice) => {
                    let r = &mut state.record;
                    if r.life == r.life_max {
                        r.life = r.def_life_max * 3;
                    }
                    r.life_max = r.def_life_max * 3;
                    state.phase = PH_AFTER_ITEMS;
                }
                Some(_) => {
                    let key = r.ai[1] as i32;
                    return yield_cmd(state, PH_BRANCH, presentation(P_NAME, key));
                }
            }
        }
        PH_ORE_DONE => {
            let h = answer(host)?;
            let gravity = h.float_value;
            let r = &mut state.record;
            if h.bool_value != 0 {
                state.extra[1] = 1;
                r.direction = 0;
                r.velocity_x *= 0.5;
                if r.velocity_y < 0.0 {
                    r.velocity_y = 0.0;
                }
                r.velocity_y += gravity;
            } else {
                if r.velocity_y > 0.0 {
                    r.velocity_y += gravity;
                }
                if r.velocity_y < 0.0 {
                    r.velocity_y -= gravity * 0.75;
                }
            }
            r.extra_value = 0;
            let key = r.ai[1] as i32;
            return yield_cmd(state, PH_AFTER_ITEMS, presentation(P_ORE, key));
        }
        PH_BRANCH => {
            answer(host)?;
            return branch_body(state, ctx, rng);
        }
        PH_STONE_GRAVITY => {
            let g = answer(host)?.float_value;
            state.record.velocity_y += g * 2.0;
            state.phase = PH_AFTER_ITEMS;
        }
        PH_CLOUD_GRAVITY => {
            let g = answer(host)?.float_value;
            state.record.velocity_y -= g * 0.6;
            state.phase = PH_AFTER_ITEMS;
        }
        PH_HIVE_CAN_HIT => {
            let ok = answer(host)?.bool_value != 0;
            if ok {
                return yield_cmd(state, PH_AFTER_ITEMS, service(S_HIVE, 0, 0));
            }
            state.phase = PH_AFTER_ITEMS;
        }
        PH_DART_ODDS => {
            let odds = answer(host)?.int_value;
            return dart_539_draw(state, ctx, rng, odds);
        }
        PH_HERB_PLANT => {
            answer(host)?;
            let r = &state.record;
            if input.net_mode != 1 && r.velocity_y == 0.0 && r.local_ai[3] < 5.0 && draw_max(rng, 180)? == 0 {
                let (cx, _) = r.center();
                let x = (cx / 16.0) as i32;
                let y = ((r.position_y + r.height as f32 - 8.0) / 16.0) as i32;
                return yield_cmd(state, PH_AFTER_ITEMS, service(S_HERB_PLANT, x, y));
            }
            state.phase = PH_AFTER_ITEMS;
        }
        PH_CONFETTI_GORE => {
            state.waiting = NPC_CMD_DONE;
            if draw_max(rng, 60)? == 0 {
                return yield_cmd(state, PH_AFTER_ITEMS, presentation(P_CONFETTI_GORE, 0));
            }
            state.phase = PH_AFTER_ITEMS;
        }
        PH_AFTER_ITEMS => {
            let flag2 = state.extra[1] != 0;
            let r = &mut state.record;
            if r.npc_type == 1 && r.direction == 0 && !flag2 {
                r.direction = 1;
                r.net_update = 1;
            }
            if r.ai[0] == -999.0 {
                r.frame_y = 0;
                r.frame_counter = 0.0;
                r.rotation = 0.0;
                return finish(state);
            }
            if r.npc_type == 244 {
                return yield_cmd(state, PH_FLAG3, presentation(P_RAINBOW, 0));
            }
            state.phase = PH_FLAG3;
        }
        PH_FLAG3 => {
            let r = &state.record;
            let quick = input.day_time == 0 || r.life != r.life_max || r.position_y as f64 > input.world_surface * 16.0;
            if !quick && state.extra[6] == 0 {
                state.extra[6] = 2; // pending: PH_FLAG3_RAIN takes the answer
                return yield_cmd(state, PH_FLAG3_RAIN, service(S_SLIME_RAIN, 0, 0));
            }
            state.extra[2] = (quick || state.extra[5] != 0) as i32;
            state.phase = PH_FLAG3_RAIN;
        }
        PH_FLAG3_RAIN => {
            if state.extra[6] == 2 {
                let rain = answer(host)?.bool_value != 0;
                state.extra[5] = rain as i32;
                state.extra[6] = 1;
                state.extra[2] = rain as i32;
            }
            let r = &state.record;
            if input.remix_world != 0 && r.npc_type == 59 && r.life == r.life_max {
                state.extra[2] = 0;
            }
            if r.npc_type == 81 {
                state.extra[2] = 1;
                if draw_max(rng, 30)? == 0 {
                    return yield_cmd(state, PH_TYPES_A, presentation(P_DUST81, 0));
                }
            }
            state.phase = PH_TYPES_A;
        }
        PH_TYPES_A => {
            let r = &mut state.record;
            let ty = r.npc_type;
            if (ty == 377 || ty == 446) && r.target != 255 {
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                if p.dead == 0 {
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    if len(cx - px, cy - py) <= 200.0 && r.wet == 0 {
                        state.extra[2] = 1;
                    }
                }
            }
            if ty == 183 || ty == 304 || ty == 667 {
                state.extra[2] = 1;
            }
            if ty == 244 {
                state.extra[2] = 1;
                r.ai[0] += 2.0;
            }
            if ty == 147 && draw_max(rng, 10)? == 0 {
                return yield_cmd(state, PH_667, presentation(P_DUST147, 0));
            }
            state.phase = PH_667;
        }
        PH_667 => {
            let r = &state.record;
            if r.npc_type == 667 {
                let dust = len(r.velocity_x, r.velocity_y) > 1.0 || draw_max(rng, 4)? != 0;
                return yield_cmd(state, PH_676, presentation(P_GOLD667, dust as i32));
            }
            state.phase = PH_676;
        }
        PH_676 => {
            let r = &state.record;
            if r.npc_type == 676 {
                let dust = (len(r.velocity_x, r.velocity_y) > 1.0 && draw_max(rng, 3)? == 0) || draw_max(rng, 5)? == 0;
                return yield_cmd(state, PH_184_DUST, presentation(P_SHIMMER676, dust as i32));
            }
            state.phase = PH_184_DUST;
        }
        PH_184_DUST => {
            if state.record.npc_type == 184 && draw_max(rng, 8)? == 0 {
                return yield_cmd(state, PH_184, presentation(P_DUST184, 0));
            }
            state.phase = PH_184;
        }
        PH_184 => {
            if state.record.npc_type == 184 {
                return spread_shooter(state, ctx, rng, 174, PH_535);
            }
            state.phase = PH_535;
        }
        PH_535 => {
            if state.record.npc_type == 535 {
                return spread_shooter(state, ctx, rng, 605, PH_658);
            }
            state.phase = PH_658;
        }
        PH_SPREAD_LOOP => {
            // extra[4] = projectile type, extra[7] = continuation phase; scratch_f[0..2] = origin.
            if state.extra[3] >= 5 {
                state.phase = state.extra[7] as u16;
                return Ok(None);
            }
            let k = state.extra[3];
            let mut vx = (k - 2) as f32;
            let mut vy = -4.0f32;
            vx *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.005;
            vy *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.005;
            let (nx, ny) = xna_normalize(vx, vy);
            let m = 4.0 + draw_range(rng, -50, 51)? as f32 * 0.01;
            let c = projectile(state, state.scratch_f[0], state.scratch_f[1], nx * m, ny * m, state.extra[4], 9, 0.0);
            return yield_cmd(state, PH_SPREAD_SHOT, c);
        }
        PH_SPREAD_SHOT => {
            answer(host)?;
            state.waiting = NPC_CMD_DONE;
            state.record.local_ai[0] = 30.0;
            state.extra[3] += 1;
            state.phase = PH_SPREAD_LOOP;
        }
        PH_658 => {
            if state.record.npc_type == 658 {
                return shooter_658(state, ctx, rng);
            }
            state.phase = PH_659;
        }
        PH_658_DAMAGE => {
            state.scratch[0] = answer(host)?.int_value;
            state.waiting = NPC_CMD_DONE;
            state.extra[3] = 0;
            state.phase = PH_658_LOOP;
        }
        PH_658_LOOP => {
            if state.extra[3] >= 3 {
                state.phase = PH_659;
                return Ok(None);
            }
            let m = state.extra[3];
            let mut vx = (m - 1) as f32;
            let mut vy = -4.0f32;
            vx *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.005;
            vy *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.005;
            let (nx, ny) = xna_normalize(vx, vy);
            let s = 6.0 + draw_range(rng, -50, 51)? as f32 * 0.01;
            let (mut vx, mut vy) = (nx * s, ny * s);
            let num42 = state.scratch_f[2];
            if num42 > 350.0 {
                vx *= 2.0;
                vy *= 2.0;
            } else if num42 > 250.0 {
                vx *= 1.5;
                vy *= 1.5;
            }
            let c = projectile(state, state.scratch_f[0], state.scratch_f[1], vx, vy, 920, state.scratch[0], 0.0);
            return yield_cmd(state, PH_658_SHOT, c);
        }
        PH_658_SHOT => {
            answer(host)?;
            state.waiting = NPC_CMD_DONE;
            state.record.local_ai[0] = 25.0;
            if state.scratch[1] > 4 {
                state.phase = PH_659;
                return Ok(None);
            }
            state.extra[3] += 1;
            state.phase = PH_658_LOOP;
        }
        PH_658_SINGLE_DAMAGE => {
            let damage = answer(host)?.int_value;
            state.waiting = NPC_CMD_DONE;
            let c = projectile(state, state.scratch_f[0], state.scratch_f[1], state.scratch_f[2], state.scratch_f[3], 920, damage, 0.0);
            return yield_cmd(state, PH_659, c);
        }
        PH_659 => {
            if state.record.npc_type == 659 {
                return shooter_659(state, ctx, rng);
            }
            state.phase = PH_204;
        }
        PH_659_DAMAGE => {
            let damage = answer(host)?.int_value;
            state.waiting = NPC_CMD_DONE;
            let c = projectile(state, state.scratch_f[0], state.scratch_f[1], state.scratch_f[2], state.scratch_f[3], 921, damage, 0.0);
            return yield_cmd(state, PH_204, c);
        }
        PH_204 => {
            if state.record.npc_type == 204 {
                return shooter_204(state, ctx, rng);
            }
            state.phase = PH_TAIL;
        }
        PH_204_LOOP => {
            if state.extra[3] >= 5 {
                state.phase = PH_204_SECOND;
                return Ok(None);
            }
            let n = state.extra[3];
            let mut vx = (n - 2) as f32;
            let mut vy = -2.0f32;
            vx *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.02;
            vy *= 1.0 + draw_range(rng, -50, 51)? as f32 * 0.02;
            let (nx, ny) = xna_normalize(vx, vy);
            let s = 3.0 + draw_range(rng, -50, 51)? as f32 * 0.01;
            let c = projectile(state, state.scratch_f[0], state.scratch_f[1], nx * s, ny * s, 176, 13, 0.0);
            return yield_cmd(state, PH_204_SHOT, c);
        }
        PH_204_SHOT => {
            answer(host)?;
            state.waiting = NPC_CMD_DONE;
            state.record.local_ai[0] = 80.0;
            state.extra[3] += 1;
            state.phase = PH_204_LOOP;
        }
        PH_204_SECOND => {
            return shooter_204_second(state, ctx, rng);
        }
        PH_TAIL => {
            let r = &mut state.record;
            if r.npc_type == 377 || r.npc_type == 446 {
                if r.local_ai[2] < 90.0 {
                    r.local_ai[2] += 1.0;
                } else {
                    r.friendly = 0;
                }
            }
            if r.npc_type == 59 {
                return yield_cmd(state, PH_MOVE, presentation(P_LAVA, 0));
            }
            state.phase = PH_MOVE;
        }
        PH_MOVE => {
            movement(state, ctx, rng)?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}


/// ai[1] == 539 (netMode != 1): `Main.rand.Next(num11) == 0` and a visible, aggressive target fire projectile 1073.
fn dart_539_draw(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, odds: i32) -> Result<Option<NpcCommand>, i32> {
    let r = &state.record;
    let mut fire = draw_max(rng, odds)? == 0 && r.target >= 0;
    if fire {
        fire = match ctx.player(r.target) {
            Some(p) => p.active != 0 && p.dead == 0 && !ctx.input.no_aggro(r.target as usize) && can_hit_player(r, p)?,
            None => false,
        };
    }
    if fire {
        let (cx, cy) = r.center();
        let c = projectile(state, (cx as i32) as f32, cy, (r.direction * 12) as f32, 0.0, 1073, 20, 2.0);
        return yield_cmd(state, PH_AFTER_ITEMS, c);
    }
    state.phase = PH_AFTER_ITEMS;
    Ok(None)
}

/// The named item branches after their name presentation.
fn branch_body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.waiting = NPC_CMD_DONE;
    state.phase = PH_AFTER_ITEMS;
    let branch = item_branch(&state.record, &input)?.ok_or(NPC_ERR_BAD_STATE)?;
    let r = &mut state.record;
    match branch {
        Branch::Dirt => {
            if r.velocity_y == 0.0 {
                r.ai[0] += 9.0;
            }
        }
        Branch::Wood => r.defense = r.def_defense + 16,
        Branch::Stone => {
            if r.velocity_y > 0.0 {
                return yield_cmd(state, PH_STONE_GRAVITY, service(S_GRAVITY, 0, 0));
            }
        }
        Branch::Cloud => return yield_cmd(state, PH_CLOUD_GRAVITY, service(S_GRAVITY, 0, 0)),
        Branch::Web => {
            if input.net_mode != 1 && draw_max(rng, 120)? == 0 {
                let left = r.position_x;
                let right = r.position_x + r.width as f32;
                let top = r.position_y;
                let bottom = r.position_y + r.height as f32;
                let x = draw_range(rng, (left / 16.0) as i32, (right / 16.0) as i32 + 1)?;
                let y = draw_range(rng, (top / 16.0) as i32, (bottom / 16.0) as i32 + 1)?;
                return yield_cmd(state, PH_AFTER_ITEMS, service(S_WEB, x, y));
            }
        }
        Branch::Granite | Branch::Marble => {
            r.defense = r.def_defense + 16;
            r.knock_back_resist = 0.0;
        }
        Branch::Spike => r.damage = r.def_damage * 2,
        Branch::Torch => return yield_cmd(state, PH_AFTER_ITEMS, service(S_TORCH, 0, 0)),
        Branch::Poo => {
            if draw_max(rng, 30)? == 0 {
                return yield_cmd(state, PH_AFTER_ITEMS, presentation(P_POO, 0));
            }
        }
        Branch::Hive => {
            if input.net_mode != 1 && draw_max(rng, 60)? == 7 && r.target >= 0 {
                match ctx.player(r.target) {
                    Some(p) => {
                        if can_hit_player(r, p)? {
                            return yield_cmd(state, PH_AFTER_ITEMS, service(S_HIVE, 0, 0));
                        }
                    }
                    None => {
                        let t = r.target;
                        return yield_cmd(state, PH_HIVE_CAN_HIT, service(S_CAN_HIT_PLAYER, t, 0));
                    }
                }
            }
        }
        Branch::Honey => {}
        Branch::Herb => {
            let dust = draw_max(rng, 60)? == 0;
            return yield_cmd(state, PH_HERB_PLANT, presentation(P_HERB, dust as i32));
        }
        Branch::Balloon => {
            if r.collide_y != 0 && r.old_velocity_y > 4.0 {
                r.velocity_y = -r.old_velocity_y * 0.7;
            }
        }
        Branch::Confetti => {
            if draw_max(rng, 30)? == 0 {
                return yield_cmd(state, PH_CONFETTI_GORE, presentation(P_CONFETTI_DUST, 0));
            }
            state.phase = PH_CONFETTI_GORE;
        }
        Branch::Slush | Branch::Snow => {
            if draw_max(rng, 3)? == 0 {
                return yield_cmd(state, PH_AFTER_ITEMS, presentation(P_ICE_DUST, 0));
            }
        }
        Branch::Fossil => {
            r.alpha = 125;
            r.ai[0] += 1.0;
            r.damage = r.def_damage + 10;
        }
        Branch::Heart => {
            r.defense = r.def_defense + 4;
            if r.life_max == r.def_life_max {
                if r.life == r.life_max {
                    r.life = r.def_life_max * 2;
                }
                r.life_max = r.def_life_max * 2;
            }
        }
        Branch::Conveyor => {
            r.defense = r.def_defense + 8;
            r.damage = r.def_damage + 6;
        }
        Branch::Hell => {
            r.defense = r.def_defense + 14;
            r.damage = r.def_damage + 20;
            if r.life_max == r.def_life_max {
                r.knock_back_resist /= 3.0;
                r.life *= 2;
                r.life_max *= 2;
                let num22 = 1.2f32;
                r.scale *= num22;
                r.position_x += (r.width / 2) as f32;
                r.position_y += r.height as f32;
                r.width = (r.width as f32 * num22) as i32;
                r.height = (r.height as f32 * num22) as i32;
                r.position_x -= (r.width / 2) as f32;
                r.position_y -= r.height as f32;
            }
            return yield_cmd(state, PH_AFTER_ITEMS, presentation(P_HELL_DUST, 0));
        }
        Branch::Dart539 | Branch::Ore | Branch::Voice => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// Types 184 (spiked ice slime) and 535 (spiked jungle slime... the shimmer-less variant): the shared aim block.
fn spread_shooter(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, proj: i32, cont: u16) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.extra[2] = 1;
    state.phase = cont;
    let r = &mut state.record;
    if r.local_ai[0] > 0.0 {
        r.local_ai[0] -= 1.0;
    }
    if r.wet != 0 {
        return Ok(None);
    }
    let Some(p) = hostile_target(r, ctx) else { return Ok(None) };
    let vx3 = r.position_x + r.width as f32 * 0.5;
    let vy3 = r.position_y + r.height as f32 * 0.5;
    let mut num34 = p.position_x + p.width as f32 * 0.5 - vx3;
    let mut num35 = p.position_y - vy3;
    let mut num36 = len(num34, num35);
    if input.expert_mode != 0 && num36 < 120.0 && can_hit_player(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            state.scratch_f[0] = vx3;
            state.scratch_f[1] = vy3;
            state.extra[3] = 0;
            state.extra[4] = proj;
            state.extra[7] = cont as i32;
            state.phase = PH_SPREAD_LOOP;
        }
        return Ok(None);
    }
    if num36 < 200.0 && can_hit_player(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            num35 = p.position_y - vy3 - draw_range(rng, 0, 200)? as f32;
            num36 = len(num34, num35);
            num36 = 4.5 / num36;
            num34 *= num36;
            num35 *= num36;
            r.local_ai[0] = 50.0;
            let c = projectile(state, vx3, vy3, num34, num35, proj, 9, 0.0);
            return yield_cmd(state, cont, c);
        }
    }
    Ok(None)
}

fn shooter_658(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.extra[2] = 1;
    state.phase = PH_659;
    let r = &mut state.record;
    if r.local_ai[0] > 0.0 {
        r.local_ai[0] -= 1.0;
    }
    if r.wet != 0 {
        return Ok(None);
    }
    let Some(p) = hostile_target(r, ctx) else { return Ok(None) };
    let (cx, cy) = r.center();
    let (pcx, pcy) = p.center();
    let mut num40 = pcx - cx;
    let mut num41 = pcy - cy;
    let mut num42 = len(num40, num41);
    let num43 = count_npcs(ctx, 658);
    if input.expert_mode != 0 && num43 < 5 && num40.abs() < 500.0 && num41.abs() < 550.0 && can_hit_player(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            state.scratch_f[0] = cx;
            state.scratch_f[1] = cy;
            state.scratch_f[2] = num42;
            state.scratch[1] = num43;
            return yield_cmd(state, PH_658_DAMAGE, damage_multilerp());
        }
        return Ok(None);
    }
    if num40.abs() < 500.0 && num41.abs() < 550.0 && can_hit_player(r, p)? && r.velocity_y == 0.0 {
        let num44 = num42;
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            num41 = p.position_y - cy - draw_range(rng, 0, 200)? as f32;
            num42 = len(num40, num41);
            num42 = 4.5 / num42;
            num42 *= 2.0;
            if num44 > 350.0 {
                num42 *= 2.0;
            } else if num44 > 250.0 {
                num42 *= 1.5;
            }
            num40 *= num42;
            num41 *= num42;
            r.local_ai[0] = 50.0;
            state.scratch_f = [cx, cy, num40, num41];
            return yield_cmd(state, PH_658_SINGLE_DAMAGE, damage_multilerp());
        }
    }
    Ok(None)
}

fn damage_multilerp() -> NpcCommand {
    let mut c = service(S_DAMAGE_MULTILERP, 0, 0);
    c.floats[0] = 15.0;
    c.floats[1] = 17.0;
    c.floats[2] = 20.0;
    c
}

fn shooter_659(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.extra[2] = 1;
    state.phase = PH_204;
    let r = &mut state.record;
    if r.local_ai[0] > 0.0 {
        r.local_ai[0] -= 1.0;
    }
    if r.wet != 0 {
        return Ok(None);
    }
    let Some(p) = hostile_target(r, ctx) else { return Ok(None) };
    let (cx, cy) = r.center();
    let (pcx, pcy) = p.center();
    let mut num45 = pcx - cx;
    let mut num46 = pcy - cy;
    let mut num47 = len(num45, num46);
    let num48 = num47;
    if num45.abs() < 500.0 && num46.abs() < 550.0 && can_hit_player(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            num46 = p.position_y - cy - draw_range(rng, 0, 200)? as f32;
            num47 = len(num45, num46);
            num47 = 4.5 / num47;
            num47 *= 2.0;
            if num48 > 350.0 {
                num47 *= 1.75;
            } else if num48 > 250.0 {
                num47 *= 1.25;
            }
            num45 *= num47;
            num46 *= num47;
            r.local_ai[0] = 40.0;
            if input.expert_mode != 0 {
                r.local_ai[0] = 30.0;
            }
            state.scratch_f = [cx, cy, num45, num46];
            return yield_cmd(state, PH_659_DAMAGE, damage_multilerp());
        }
    }
    Ok(None)
}

/// `Collision.CanHit(new Vector2(position.X, position.Y - 20f), width, height + 20, player...)`.
fn can_hit_204(r: &NpcRecord, p: &NpcPlayer) -> Result<bool, i32> {
    can_hit_points(r.position_x, r.position_y - 20.0, r.width, r.height + 20, p.position_x, p.position_y, p.width, p.height)
}

fn shooter_204(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.extra[2] = 1;
    state.phase = PH_TAIL;
    let r = &mut state.record;
    if r.local_ai[0] > 0.0 {
        r.local_ai[0] -= 1.0;
    }
    if r.wet != 0 {
        return Ok(None);
    }
    let Some(p) = hostile_target(r, ctx) else { return Ok(None) };
    let vx8 = r.position_x + r.width as f32 * 0.5;
    let vy8 = r.position_y + r.height as f32 * 0.5;
    let num49 = p.position_x + p.width as f32 * 0.5 - vx8;
    let num50 = p.position_y - vy8;
    let num51 = len(num49, num50);
    state.scratch_f[0] = vx8;
    state.scratch_f[1] = vy8;
    state.scratch_f[2] = num51;
    state.phase = PH_204_SECOND;
    if input.expert_mode != 0 && num51 < 200.0 && can_hit_204(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -40.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            state.extra[3] = 0;
            state.phase = PH_204_LOOP;
        }
    }
    let _ = rng;
    Ok(None)
}

fn shooter_204_second(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    state.phase = PH_TAIL;
    state.waiting = NPC_CMD_DONE;
    let r = &mut state.record;
    // The player was hostile when the block started; the projectile spawns in between do not change players.
    let Some(p) = hostile_target(r, ctx) else { return Ok(None) };
    let (vx8, vy8, num51) = (state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]);
    if num51 < 400.0 && can_hit_204(r, p)? && r.velocity_y == 0.0 {
        r.ai[0] = -80.0;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
        }
        if input.net_mode != 1 && r.local_ai[0] == 0.0 {
            let mut num50 = p.position_y - vy8 - draw_range(rng, -30, 20)? as f32;
            num50 -= num51 * 0.05;
            let mut num49 = p.position_x - vx8 - draw_range(rng, -20, 20)? as f32;
            let mut d = len(num49, num50);
            d = 7.0 / d;
            num49 *= d;
            num50 *= d;
            r.local_ai[0] = 65.0;
            let c = projectile(state, vx8, vy8, num49, num50, 176, 13, 0.0);
            return yield_cmd(state, PH_TAIL, c);
        }
    }
    Ok(None)
}

/// From `if (ai[2] > 1f)` to the end: water, the hop state machine and the air control. No host calls.
fn movement(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<(), i32> {
    let input = state.input;
    let flag3 = state.extra[2] != 0;
    let r = &mut state.record;
    let ty = r.npc_type;
    let remix = input.remix_world != 0;
    if r.ai[2] > 1.0 {
        r.ai[2] -= 1.0;
    }
    if r.wet != 0 {
        if r.collide_y != 0 {
            r.velocity_y = -2.0;
        }
        if r.velocity_y < 0.0 && r.ai[3] == r.position_x {
            r.direction *= -1;
            r.ai[2] = 200.0;
        }
        if r.velocity_y > 0.0 {
            r.ai[3] = r.position_x;
        }
        if ty == 59 && !remix {
            if r.velocity_y > 2.0 {
                r.velocity_y *= 0.9;
            } else if r.direction_y < 0 {
                r.velocity_y -= 0.8;
            }
            r.velocity_y -= 0.5;
            if r.velocity_y < -10.0 {
                r.velocity_y = -10.0;
            }
        } else {
            if r.velocity_y > 2.0 {
                r.velocity_y *= 0.9;
            }
            r.velocity_y -= 0.5;
            if r.velocity_y < -4.0 {
                r.velocity_y = -4.0;
            }
        }
        if (r.ai[2] == 1.0) & flag3 {
            target_closest(r, ctx, true)?;
        }
    }
    r.ai_action = 0;
    if r.ai[2] == 0.0 {
        r.ai[0] = -100.0;
        r.ai[2] = 1.0;
        target_closest(r, ctx, true)?;
    }
    if r.velocity_y == 0.0 {
        if r.collide_y != 0 && r.old_velocity_y != 0.0 && solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.position_x -= r.velocity_x + r.direction as f32;
        }
        if r.ai[3] == r.position_x {
            r.direction *= -1;
            r.ai[2] = 200.0;
        }
        r.ai[3] = 0.0;
        if r.ai[1] == 3609.0 {
            if r.direction < 0 {
                r.velocity_x -= 0.1;
            } else {
                r.velocity_x += 0.1;
            }
            r.velocity_x = r.velocity_x.clamp(-2.5, 2.5);
        } else {
            r.velocity_x *= 0.8;
            if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                r.velocity_x = 0.0;
            }
        }
        if flag3 {
            r.ai[0] += 1.0;
        }
        r.ai[0] += 1.0;
        if ty == 59 && !remix {
            r.ai[0] += 2.0;
        }
        if ty == 71 {
            r.ai[0] += 3.0;
        }
        if ty == 667 {
            r.ai[0] += 3.0;
        }
        if ty == 138 {
            r.ai[0] += 2.0;
        }
        if ty == 183 {
            r.ai[0] += 1.0;
        }
        if ty == 658 {
            r.ai[0] += 5.0;
        }
        if ty == 659 {
            r.ai[0] += 3.0;
        }
        if ty == 304 {
            if r.life_max == 0 {
                return Err(NPC_ERR_BAD_STATE);
            }
            let num53 = ((1 - r.life / r.life_max) * 10) as f32;
            r.ai[0] += num53;
        }
        if ty == 377 || ty == 446 {
            r.ai[0] += 3.0;
        }
        if ty == 81 {
            if r.scale >= 0.0 {
                r.ai[0] += 4.0;
            } else {
                r.ai[0] += 1.0;
            }
        }
        let mut num54 = -1000.0f32;
        if ty == 659 {
            num54 = -500.0;
        }
        if ty == 667 {
            num54 = -400.0;
        }
        let mut num55 = 0;
        if r.ai[0] >= 0.0 {
            num55 = 1;
        }
        if r.ai[0] >= num54 && r.ai[0] <= num54 * 0.5 {
            num55 = 2;
        }
        if r.ai[0] >= num54 * 2.0 && r.ai[0] <= num54 * 1.5 {
            num55 = 3;
        }
        if num55 > 0 {
            r.net_update = 1;
            if flag3 && r.ai[2] == 1.0 {
                target_closest(r, ctx, true)?;
            }
            if num55 == 3 {
                r.velocity_y = -8.0;
                if ty == 59 && !remix {
                    r.velocity_y -= 2.0;
                }
                r.velocity_x += (3 * r.direction) as f32;
                if ty == 59 && !remix {
                    r.velocity_x += 0.5 * r.direction as f32;
                }
                r.ai[0] = -200.0;
                r.ai[3] = r.position_x;
            } else {
                r.velocity_y = -6.0;
                r.velocity_x += (2 * r.direction) as f32;
                if ty == 59 && !remix {
                    r.velocity_x += (2 * r.direction) as f32;
                }
                r.ai[0] = -120.0;
                if num55 == 1 {
                    r.ai[0] += num54;
                } else {
                    r.ai[0] += num54 * 2.0;
                }
            }
            if ty == 659 {
                r.velocity_y *= 1.6;
                r.velocity_x *= 1.2;
            }
            if ty == 685 {
                r.velocity_y *= 0.5;
                r.velocity_x *= 0.2;
                if draw_max(rng, 2)? == 0 {
                    r.direction *= -1;
                }
            }
            if ty == 141 {
                r.velocity_y *= 1.3;
                r.velocity_x *= 1.2;
            }
            if ty == 377 || ty == 446 {
                r.velocity_y *= 0.9;
                r.velocity_x *= 0.6;
                if flag3 {
                    r.direction = -r.direction;
                    r.velocity_x *= -1.0;
                }
                let (cx, cy) = r.center();
                let i2 = (cx / 16.0) as i32;
                let j2 = (cy / 16.0) as i32 - 1;
                if crate::tile_grid::projectile_worldgen_solid_tile(i2, j2)? && -r.velocity_y + r.height as f32 > 16.0 {
                    r.velocity_y = -(16 - r.height) as f32;
                }
            }
        } else if r.ai[0] >= -30.0 {
            r.ai_action = 1;
        }
    } else if r.target < 255 && ((r.direction == 1 && r.velocity_x < 3.0) || (r.direction == -1 && r.velocity_x > -3.0)) {
        if r.collide_x != 0 && r.velocity_x.abs() == 0.2 {
            r.position_x -= 1.4 * r.direction as f32;
        }
        if r.collide_y != 0 && r.old_velocity_y != 0.0 && solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.position_x -= r.velocity_x + r.direction as f32;
        }
        if (r.direction == -1 && (r.velocity_x as f64) < 0.01) || (r.direction == 1 && (r.velocity_x as f64) > -0.01) {
            r.velocity_x += 0.2 * r.direction as f32;
        } else {
            r.velocity_x *= 0.93;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 4000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn slime(ty: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            ai_style: 1,
            position_x: 1000.0,
            position_y: 1000.0,
            width: 24,
            height: 18,
            direction: 1,
            target: 255,
            old_target: 255,
            life: 14,
            life_max: 14,
            def_life_max: 14,
            def_damage: 7,
            def_defense: 2,
            scale: 1.0,
            color: 0x6400ff00,
            ..NpcRecord::default()
        }
    }

    /// Run one AI call; `host` answers every command (it may edit the record, as the C# command loop's repack does).
    fn run(record: NpcRecord, input: NpcAiInput, seed: i32, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult) -> (NpcRecord, Vec<NpcCommand>) {
        let (ps, ns) = tables();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 1, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 64, "runaway pump");
            let h = host(&c, &mut state.record);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }

    #[test]
    fn green_slime_first_tick_targets_and_counts() {
        let input = NpcAiInput { day_time: 0, world_surface: 300.0, ..NpcAiInput::default() };
        let (r, cs) = run(slime(1), input, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PAINT)]);
        // ai[2] == 0: ai[0] = -100, target the only player; on the ground with flag3 (night) ai[0] gains 2.
        assert_eq!({ r.ai }[0], -98.0);
        assert_eq!({ r.ai }[2], 1.0);
        assert_eq!({ r.target }, 0);
        assert_eq!({ r.direction }, 1);
    }

    #[test]
    fn green_slime_hops_when_the_timer_crosses_zero() {
        let mut s = slime(1);
        s.ai = [-1.0, 0.0, 1.0, 0.0];
        s.target = 0;
        s.velocity_x = 0.05;
        let input = NpcAiInput { day_time: 1, world_surface: 300.0, ..NpcAiInput::default() };
        // Day, full life, on the surface: only slime rain makes it aggressive, and the paint service answers it (bit 1).
        let (r, cs) = run(s, input, 2, |c, _| NpcHostResult { int_value: if c.ints[0] == S_PAINT { 2 } else { 0 }, ..NpcHostResult::default() });
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PAINT)]);
        assert_eq!({ r.velocity_y }, -6.0);
        assert_eq!({ r.velocity_x }, 2.0, "0.05 * 0.8 rounds to 0, then + 2 * direction");
        assert_eq!({ r.ai }[0], -1120.0);
        assert_eq!({ r.net_update }, 1);
    }

    #[test]
    fn surface_day_slime_asks_for_slime_rain_and_stays_calm() {
        let mut s = slime(16); // a non-type-1 slime (no paint service)
        s.ai = [-500.0, 0.0, 1.0, 0.0];
        s.target = 0;
        let input = NpcAiInput { day_time: 1, world_surface: 300.0, ..NpcAiInput::default() };
        let (r, cs) = run(s, input, 3, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_SLIME_RAIN)]);
        assert_eq!({ r.ai }[0], -499.0, "calm: one count per grounded tick");
    }

    #[test]
    fn item_roll_then_named_branch_effects() {
        let mut s = slime(1);
        s.value = 25.0;
        s.ai[2] = 1.0;
        s.target = 0;
        let input = NpcAiInput { world_surface: 300.0, ..NpcAiInput::default() };
        // The host rolls a heart (29): the branch doubles life and names the slime.
        let (r, cs) = run(s, input, 4, |c, rec| {
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_ITEM_ROLL {
                rec.ai[1] = 29.0;
                rec.net_update = 1;
            }
            NpcHostResult::default()
        });
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_ITEM_ROLL), (NPC_CMD_SERVICE, S_PAINT), (NPC_CMD_PRESENTATION, P_NAME)]);
        assert_eq!({ cs[2].ints }[1], 29);
        assert_eq!(({ r.life }, { r.life_max }, { r.defense }), (28, 28, 6));
        assert_ne!({ r.color }, 0x6400ff00, "the heart tint blends the colour");
    }

    #[test]
    fn ore_and_hell_slimes_grow_once() {
        for (item, svc) in [(364.0f32, Some(S_ORE)), (174.0, None)] {
            let mut s = slime(1);
            s.ai = [-500.0, item, 1.0, 0.0];
            s.target = 0;
            let input = NpcAiInput { hard_mode: 1, world_surface: 300.0, ..NpcAiInput::default() };
            let (r, cs) = run(s, input, 5, |_, _| NpcHostResult { float_value: 0.3, ..NpcHostResult::default() });
            if let Some(id) = svc {
                assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, id)));
                assert_eq!({ r.life_max }, 42);
                assert_eq!({ r.lava_immune }, 1);
            } else {
                assert!(ids(&cs).contains(&(NPC_CMD_PRESENTATION, P_HELL_DUST)));
                assert_eq!({ r.life_max }, 28);
            }
            assert!({ r.width } > 24 && { r.height } > 18);
            assert_eq!({ r.position_y } + { r.height } as f32, 1018.0, "grows around the bottom");
        }
    }

    #[test]
    fn spiked_slime_spread_loop_spawns_five_and_resumes() {
        let (ps, ns) = tables();
        let input = NpcAiInput { expert_mode: 1, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(6);
        let mut s = slime(184);
        s.ai = [-500.0, 0.0, 1.0, 0.0];
        s.target = 0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 1, input, record: s, ..NpcAiState::default() };
        state.phase = PH_SPREAD_LOOP;
        state.waiting = NPC_CMD_PRESENTATION;
        state.extra[2] = 1;
        state.extra[4] = 174;
        state.extra[7] = PH_535 as i32;
        state.scratch_f = [1012.0, 1009.0, 0.0, 0.0];
        let h = NpcHostResult::default();
        let mut shots = 0;
        let mut c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        while c.kind == NPC_CMD_SPAWN_PROJECTILE {
            shots += 1;
            assert_eq!({ c.ints }[0], 174);
            assert_eq!({ c.ints }[1], 9);
            let (vx, vy) = (c.floats[2], c.floats[3]);
            assert!(vy < 0.0 && (len(vx, vy) - 4.0).abs() < 0.6, "aimed up at about 4: {vx} {vy}");
            c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        }
        assert_eq!(shots, 5);
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.local_ai }[0], 30.0);
    }

    #[test]
    fn far_shooters_and_rainbow_and_lava_yield_their_presentations() {
        for (ty, expect) in [(244, P_RAINBOW), (59, P_LAVA)] {
            let mut s = slime(ty);
            s.ai = [-500.0, 0.0, 1.0, 0.0];
            s.target = 0;
            let input = NpcAiInput { world_surface: 300.0, ..NpcAiInput::default() };
            let (r, cs) = run(s, input, 7, ok);
            assert!(ids(&cs).contains(&(NPC_CMD_PRESENTATION, expect)), "{ty}: {:?}", ids(&cs));
            assert!({ r.ai }[0] > -500.0);
        }
        // Spiked jungle slime with the player 3000 px away: no CanHit probe, no shot, only the timer.
        let mut s = slime(204);
        s.ai = [-500.0, 0.0, 1.0, 0.0];
        s.target = 0;
        s.local_ai[0] = 3.0;
        let (r, cs) = run(s, NpcAiInput { world_surface: 300.0, ..NpcAiInput::default() }, 8, ok);
        assert!(cs.is_empty());
        assert_eq!({ r.local_ai }[0], 2.0);
    }

    #[test]
    fn balloon_and_frozen_ballooned_slime() {
        let mut s = slime(1);
        s.ai = [-999.0, 3736.0, 1.0, 0.0];
        s.collide_y = 1;
        s.old_velocity_y = 6.0;
        s.frame_y = 40;
        s.rotation = 1.0;
        let (r, cs) = run(s, NpcAiInput::default(), 9, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PAINT), (NPC_CMD_PRESENTATION, P_NAME)]);
        assert!(({ r.velocity_y } + 4.2).abs() < 1e-5);
        assert_eq!(({ r.frame_y }, { r.rotation }), (0, 0.0), "ai[0] == -999 freezes the slime");
    }

    #[test]
    fn bad_resume_is_refused() {
        let (ps, ns) = tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 1, input, record: slime(1), ..NpcAiState::default() };
        assert_eq!(advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
        state.phase = 77;
        assert_eq!(advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
        state.phase = PH_PAINT_DONE;
        assert_eq!(advance(&mut state, Some(&NpcHostResult { status: 1, ..NpcHostResult::default() }), &ctx, &mut rng), Err(NPC_ERR_BAD_HOST));
    }
}
