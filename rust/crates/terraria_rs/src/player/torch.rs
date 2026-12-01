//! ABI 34 gate I9 decision 1 (unit 35 `luck`): the torch luck and the torch god's event, native.
//!
//! Pristine Player.cs: TryRecalculatingTorchLuck 17845-17909, RelightTorches 17911-17925, TorchAttack 17927-18024,
//! UpdateTorchLuck_ConsumeCountersAndCalculate 18026-18202, EndOngoingTorchGodEvent 17832-17843.
//!
//! The logic, the counters and the record writes are native. The world tiles and the zone flags are read through getters
//! (CALLs 694-696, 697), and the tile writes, the projectile, the netcode and the item request are CALLs (698-701):
//!
//! | CALL | what | answer |
//! |------|------|--------|
//! | 694 | zone bits (`ZoneDungeon` .. `ZoneHallow`) and `WorldGen.oceanDepths(center tile)` | ints[0] bits, see [`ZONE_BIT_OCEAN`] |
//! | 695 | one row of the nearby-torch scan (`TryRecalculatingTorchLuck`): row, x0, x1 | ints[0] torch count, ints[1] bits of the torch frame groups, ints[2] dry coral, bool_value 1 when a tile is null |
//! | 696 | the TorchAttack candidate scan (201 x 201 tiles around the center, at most 400); fills the managed candidate list | int_value = its length |
//! | 697 | candidate k of the last 696 scan, if its tile is still an unlit torch | int_value = `x << 16 | y`, or -1 |
//! | 698 | the torch god's fire at (x, y): `frameX += 66`, `SendTileSquare`, the projectile | - |
//! | 699 | `RelightTorches` for one torch at (x, y) | - |
//! | 700 | `NetMessage.SendData(4, -1, -1, null, whoAmI)` | - |
//! | 701 | `Item.RequestNewItem(TorchGod, Center, 5043, 1)` | - |
//!
//! Locals: extra[1] num4, extra[2] zone bits, extra[3] candidate count, extra[4] the picked index, extra[5] the relight index,
//! extra[6] the phase to return to after a relight, extra[7] the phase to return to after the torch part (the luck chain).

use super::*;

/// Zone bit positions of CALL 694.
pub const ZONE_BIT_DUNGEON: u32 = 0;
pub const ZONE_BIT_LIHZHARD: u32 = 1;
pub const ZONE_BIT_SNOW: u32 = 2;
pub const ZONE_BIT_DESERT: u32 = 3;
pub const ZONE_BIT_JUNGLE: u32 = 4;
pub const ZONE_BIT_GLOWSHROOM: u32 = 5;
pub const ZONE_BIT_CORRUPT: u32 = 6;
pub const ZONE_BIT_CRIMSON: u32 = 7;
pub const ZONE_BIT_HALLOW: u32 = 8;
pub const ZONE_BIT_OCEAN: u32 = 9;

pub const CALL_TORCH_ZONE_READ: i32 = 694;
pub const CALL_TORCH_ROW_SCAN: i32 = 695;
pub const CALL_TORCH_ATTACK_SCAN: i32 = 696;
pub const CALL_TORCH_CANDIDATE: i32 = 697;
pub const CALL_TORCH_ATTACK_FIRE: i32 = 698;
pub const CALL_TORCH_RELIGHT: i32 = 699;
pub const CALL_TORCH_HAPPY_SEND: i32 = 700;
pub const CALL_TORCH_REQUEST_ITEM: i32 = 701;

const MAX_TORCH_ATTACKS: i32 = 200;
const TORCH_TILE: i32 = 4;
const TORCH_GOD_PROJECTILE_ITEM: i32 = 5043;

/// Phases (state.phase, 100..=399 are the torch part).
pub const P_START: u16 = 100;
pub const P_HAPPY_BRANCH: u16 = 110;
pub const P_CONSUME: u16 = 300;
pub const P_RELIGHT: u16 = 130;

/// Entry phase of the torch part for the luck chain (owner only): the chain continues at `ret` afterwards.
pub fn begin(state: &mut PlayerState, ret: u16) {
    state.extra[7] = ret as i32;
    state.phase = P_START;
}

fn finish_torch(state: &mut PlayerState) {
    state.phase = state.extra[7] as u16;
}

/// Runs the torch phases; `Ok(Some(c))` yields, `Ok(None)` when the phase left the torch part (the caller continues).
pub fn torch_step(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Option<PlayerCommand>, i32> {
    loop {
        let ph = state.phase;
        if !(100..400).contains(&ph) {
            return Ok(None);
        }
        match ph {
            // TryRecalculatingTorchLuck (17845).
            100 => {
                if state.record.happy_fun_torch_time != 0 {
                    state.record.lucky_torch_counter = 0;
                    state.phase = P_HAPPY_BRANCH;
                } else {
                    state.phase = 101;
                }
            }
            101 => {
                if state.record.torch_god_cooldown > 0 {
                    state.record.torch_god_cooldown -= 1;
                }
                state.phase = 102;
            }
            102 => {
                let r = &state.record;
                let surface = state.input.world_surface;
                if (r.next_torch_luck_check_center_y as f64) < surface * 16.0 || r.dead != 0 {
                    state.phase = P_CONSUME;
                } else {
                    state.phase = 103;
                }
            }
            103 => {
                let r = &state.record;
                let (ny, nx) = (r.next_torch_luck_check_center_y, r.next_torch_luck_check_center_x);
                let num3 = (ny as i32) / 16 - 40;
                let value = clamp_pristine((nx as i32) / 16 - 40, 10, state.input.max_tiles_x - 10);
                let value2 = clamp_pristine((nx as i32) / 16 + 40, 10, state.input.max_tiles_x - 10);
                let num4 = num3 + state.record.lucky_torch_counter;
                state.extra[1] = num4;
                if num4 < 10 || num4 > state.input.max_tiles_y - 10 {
                    state.phase = 105;
                } else {
                    state.phase = 104;
                    return Ok(Some(OutWriter::call(CALL_TORCH_ROW_SCAN).int(num4).int(value).int(value2).build()?));
                }
            }
            104 => {
                let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                // The tiles scanned before a null tile are counted (pristine), then a null tile is `return` (no increment).
                let r = &mut state.record;
                r.nearby_torches += h.int_value;
                let mask = h.ints[1] as u32;
                for k in 0..24 {
                    if (mask >> k) & 1 != 0 {
                        torch_set(r, k as i32);
                    }
                }
                if h.ints[2] != 0 {
                    r.dry_coral_torch = 1;
                }
                if h.bool_value != 0 {
                    finish_torch(state);
                    continue;
                }
                let ny = r.next_torch_luck_check_center_y;
                if state.extra[1] >= (ny as i32) / 16 + 40 {
                    state.phase = P_CONSUME;
                } else {
                    state.phase = 105;
                }
            }
            105 => {
                state.record.lucky_torch_counter += 1;
                finish_torch(state);
            }
            // TorchAttack (17927), the owner's happy-fun branch.
            P_HAPPY_BRANCH => {
                if state.record.who_am_i != state.input.my_player {
                    finish_torch(state);
                    continue;
                }
                state.phase = 111;
            }
            111 => {
                if (state.record.position_y as f64) < state.input.world_surface * 16.0 {
                    // EndOngoingTorchGodEvent: RelightTorches, happy off, the sync for a client.
                    if state.record.happy_fun_torch_time != 0 {
                        state.extra[6] = 112;
                        state.phase = P_RELIGHT;
                        continue;
                    }
                    finish_torch(state);
                    continue;
                }
                state.phase = 113;
            }
            112 => {
                state.record.happy_fun_torch_time = 0;
                if state.input.net_mode == 1 {
                    state.phase = 119;
                    return Ok(Some(call(CALL_TORCH_HAPPY_SEND)));
                }
                finish_torch(state);
            }
            113 => {
                let input = state.input;
                state.phase = 114;
                if let Some(c) = super::buffs::add_buff(&mut state.record, &input, 80, 2, false)? {
                    return Ok(Some(c));
                }
            }
            114 => {
                state.record.torch_fun_timer += 1;
                if state.record.torch_fun_timer <= 20 {
                    finish_torch(state);
                    continue;
                }
                state.record.torch_fun_timer = 0;
                state.phase = 116;
                return Ok(Some(call(CALL_TORCH_ATTACK_SCAN)));
            }
            116 => {
                let num = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                state.extra[3] = num;
                if num == 0 || state.record.number_of_torch_attacks_made >= MAX_TORCH_ATTACKS {
                    // RelightTorches; happy off (and the sync); the item at 95 or more.
                    state.extra[6] = 117;
                    state.phase = P_RELIGHT;
                    continue;
                }
                let k = rng.next_max(num).map_err(|_| PLAYER_ERR_RNG)?;
                state.extra[4] = k;
                state.phase = 123;
                return Ok(Some(OutWriter::call(CALL_TORCH_CANDIDATE).int(k).build()?));
            }
            117 => {
                state.record.happy_fun_torch_time = 0;
                if state.input.net_mode == 1 {
                    state.phase = 118;
                    return Ok(Some(call(CALL_TORCH_HAPPY_SEND)));
                }
                state.phase = 118;
            }
            118 => {
                if state.record.number_of_torch_attacks_made >= 95 {
                    state.phase = 119;
                    return Ok(Some(call(CALL_TORCH_REQUEST_ITEM)));
                }
                finish_torch(state);
            }
            119 => finish_torch(state),
            123 => {
                let packed = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                if packed < 0 {
                    finish_torch(state);
                    continue;
                }
                let x = packed >> 16;
                let y = packed & 0xFFFF;
                let r = &mut state.record;
                let idx = r.number_of_torch_attacks_made as usize;
                r.unlit_torch_x[idx] = x;
                r.unlit_torch_y[idx] = y;
                r.number_of_torch_attacks_made += 1;
                state.phase = 124;
                return Ok(Some(OutWriter::call(CALL_TORCH_ATTACK_FIRE).int(x).int(y).build()?));
            }
            124 => {
                let num = state.extra[3];
                let r = &mut state.record;
                if (num == 1 && r.number_of_torch_attacks_made >= 95) || r.number_of_torch_attacks_made >= MAX_TORCH_ATTACKS {
                    r.torch_fun_timer = -180;
                }
                finish_torch(state);
            }
            // RelightTorches (17911): the cooldown, then each unlit torch.
            P_RELIGHT => {
                state.record.torch_god_cooldown = 3600;
                state.extra[5] = 0;
                state.phase = 131;
            }
            131 => {
                let i = state.extra[5];
                if i >= state.record.number_of_torch_attacks_made {
                    state.phase = state.extra[6] as u16;
                    continue;
                }
                let x = state.record.unlit_torch_x[i as usize];
                let y = state.record.unlit_torch_y[i as usize];
                state.phase = 132;
                return Ok(Some(OutWriter::call(CALL_TORCH_RELIGHT).int(x).int(y).build()?));
            }
            132 => {
                state.extra[5] += 1;
                state.phase = 131;
            }
            // UpdateTorchLuck_ConsumeCountersAndCalculate (18026).
            P_CONSUME => {
                let held = state.facts.selected_item;
                let (create_tile, place_style) = {
                    let v = ctx.item(held).ok_or(PLAYER_ERR_TABLE)?;
                    (v.record.create_tile, v.record.place_style)
                };
                let r = &mut state.record;
                r.lucky_torch_counter = 0;
                r.torch_luck = 0f32;
                r.next_torch_luck_check_center_x = r.position_x + r.width as f32 / 2f32;
                r.next_torch_luck_check_center_y = r.position_y + r.height as f32 / 2f32;
                if create_tile == TORCH_TILE && place_style < 24 {
                    torch_set(r, place_style);
                }
                state.phase = 301;
                return Ok(Some(call(CALL_TORCH_ZONE_READ)));
            }
            301 => {
                let bits = host.ok_or(PLAYER_ERR_BAD_STATE)?.ints[0] as u32;
                let z = |b: u32| (bits >> b) & 1 != 0;
                let torch = |r: &PlayerRecord, k: u32| (r.nearby_torch[0] >> k) & 1 != 0;
                let r = &mut state.record;
                let mut num = 0f32;
                let mut num2 = 0f32;
                if !z(ZONE_BIT_DUNGEON) && !z(ZONE_BIT_LIHZHARD) {
                    if torch(r, 9) {
                        if z(ZONE_BIT_SNOW) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 16) {
                        if z(ZONE_BIT_DESERT) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 17) {
                        if z(ZONE_BIT_OCEAN) { num2 += 1.0; } else if r.dry_coral_torch != 0 { num += 1.0; }
                    }
                    if torch(r, 21) {
                        if z(ZONE_BIT_JUNGLE) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 22) {
                        if z(ZONE_BIT_GLOWSHROOM) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 18) {
                        if z(ZONE_BIT_CORRUPT) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 8) && z(ZONE_BIT_CORRUPT) {
                        num2 += 1.0;
                    }
                    if torch(r, 19) {
                        if z(ZONE_BIT_CRIMSON) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 11) && z(ZONE_BIT_CRIMSON) {
                        num2 += 1.0;
                    }
                    if torch(r, 20) {
                        if z(ZONE_BIT_HALLOW) { num2 += 1.0; } else { num += 1.0; }
                    }
                    if torch(r, 13) && !z(ZONE_BIT_SNOW) && !z(ZONE_BIT_DESERT) && !z(ZONE_BIT_CORRUPT) && !z(ZONE_BIT_CRIMSON) && !z(ZONE_BIT_HALLOW) && !z(ZONE_BIT_JUNGLE) {
                        num2 += 0.5;
                    }
                    if torch(r, 0) {
                        if z(ZONE_BIT_SNOW) {
                            num += 2.0;
                        } else if z(ZONE_BIT_DESERT) || z(ZONE_BIT_CORRUPT) || z(ZONE_BIT_CRIMSON) || z(ZONE_BIT_HALLOW) {
                            num += 0.5;
                        }
                    }
                }
                if num2 >= 1f32 {
                    r.torch_luck += 1f32;
                } else if num2 > 0f32 {
                    r.torch_luck += 0.5f32;
                }
                if num >= 2f32 {
                    r.torch_luck += -1.5f32;
                } else if num >= 1f32 {
                    r.torch_luck += -1f32;
                } else if num > 0f32 {
                    r.torch_luck += -0.5f32;
                }
                r.dry_coral_torch = 0;
                r.nearby_torch = [0u32; 1];
                if r.torch_luck < 0f32 {
                    r.torch_luck = 0f32;
                }
                let surface = state.input.world_surface;
                let happy_ok = r.torch_god_cooldown <= 0 && r.unlocked_biome_torches == 0 && r.nearby_torches > 100 && r.happy_fun_torch_time == 0 && (r.position_y as f64) > surface * 16.0;
                let mut want_happy = false;
                if happy_ok {
                    let has_item = {
                        let mut f = false;
                        for j in 0..58 {
                            if let Some(v) = ctx.item(j) {
                                if v.record.type_ == TORCH_GOD_PROJECTILE_ITEM {
                                    f = true;
                                    break;
                                }
                            }
                        }
                        f
                    };
                    if !has_item {
                        want_happy = true;
                    }
                }
                r.nearby_torches = 0;
                if want_happy {
                    r.happy_fun_torch_time = 1;
                    r.number_of_torch_attacks_made = 0;
                    if state.input.net_mode == 1 {
                        state.phase = 302;
                        return Ok(Some(call(CALL_TORCH_HAPPY_SEND)));
                    }
                }
                finish_torch(state);
            }
            302 => finish_torch(state),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `Utils.Clamp(value, min, max)`: below min is min, above max is max (no panic when max < min).
fn clamp_pristine(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// Sets bit `k` of the packed `nearby_torch` set (a copy-modify: the record is packed).
fn torch_set(r: &mut PlayerRecord, k: i32) {
    let mut w = r.nearby_torch;
    set_bit(&mut w, k, true);
    r.nearby_torch = w;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_tile_in_the_scan_returns_to_the_chain_after_counting_the_row() {
        let mut state = PlayerState::default();
        state.extra[7] = 1;
        state.phase = 104;
        state.extra[1] = 0;
        let input = PlayerWorldInput::default();
        let empty: [std::cell::Cell<PlayerItemRow>; 0] = [];
        let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: &empty };
        let host = PlayerHostResult { int_value: 3, bool_value: 1, ints: [0, 0b101, 1, 0, 0, 0, 0, 0], ..PlayerHostResult::default() };
        let mut rng = UnifiedRandom::new(1);
        let out = torch_step(&mut state, Some(&host), &ctx, &mut rng).unwrap();
        assert!(out.is_none());
        assert_eq!({ state.phase }, 1);
        assert_eq!({ state.record.nearby_torches }, 3);
        assert_eq!({ state.record.dry_coral_torch }, 1);
        assert_eq!({ state.record.nearby_torch }[0], 0b101);
    }

    #[test]
    fn clamp_matches_utils_clamp() {
        assert_eq!((clamp_pristine(5, 10, 20), clamp_pristine(25, 10, 20), clamp_pristine(15, 10, 20), clamp_pristine(3, 10, -10)), (10, 20, 15, 10));
    }
}
