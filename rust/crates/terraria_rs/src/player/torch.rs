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

/// ABI 34 gate I9 decision 2 (unit 26 `TorchGodsFlavor`, pristine 40589): the tile probe (CALL 702: x, y, type, style; int_value = 0 when
/// the tile is not a matching biome torch, else its frame group + 1) and the spawn of the torch god's projectile (CALL 703).
pub const CALL_FLAVOR_PROBE: i32 = 702;
pub const CALL_FLAVOR_SPAWN: i32 = 703;
/// The flavor sub-machine's phases (2000..=2006); it returns to `extra[9]` (the buffs segment's phase).
pub const P_FLAVOR: u16 = 2000;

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
    let outer = host;
    // Plan 72 10b-8 part 4: a scan the native tile grid answers is a synthetic answer for the phase that follows it.
    let mut synth: Option<PlayerHostResult> = None;
    loop {
        let host = if synth.is_some() { synth.as_ref() } else { outer };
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
                    if let Some((count, mask, dry, null)) = grid_row_scan(num4, value, value2) {
                        let mut h = PlayerHostResult::default();
                        h.int_value = count;
                        h.ints[1] = mask as i32;
                        h.ints[2] = dry;
                        h.bool_value = null as u8;
                        synth = Some(h);
                        continue;
                    }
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
                if let Some(count) = grid_attack_scan(&state.record, &state.input, None) {
                    let mut h = PlayerHostResult::default();
                    h.int_value = count;
                    synth = Some(h);
                    continue;
                }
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
                // The scan is repeated for the k-th candidate (the tiles do not change between the two steps).
                let mut picked = None;
                if grid_attack_scan(&state.record, &state.input, Some((k, &mut picked))).is_some() {
                    let mut h = PlayerHostResult::default();
                    h.int_value = match picked {
                        Some((x, y)) => (x << 16) | y,
                        None => -1,
                    };
                    synth = Some(h);
                    continue;
                }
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
                if grid_torch_needs_relight(x, y) == Some(false) {
                    continue;
                }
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

/// `TorchGodsFlavor()` (pristine 40589), native except the tile probe and the projectile spawn (CALLs 702, 703). Phases:
/// 2000 the owner and the 1-in-10 draw; 2001 the existing flavor projectile check (peer rows); 2002 `BiomeTorchPlaceStyle`
/// (nested entry 338); 2003 the scan box; 2004 one random tile (two draws), in world; 2005 the probe's answer; 2006 the spawn.
/// Locals: extra[1] j, extra[2] style, extra[3..=6] the box (min x, max x, min y, max y), extra[7]/[8] the tile, extra[10] type,
/// scratch_f[0..=3] the two velocity vectors. Returns to `extra[9]`.
pub fn flavor_step(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Option<PlayerCommand>, i32> {
    loop {
        let ph = state.phase;
        match ph {
            2000 => {
                if state.record.who_am_i != state.input.my_player || rng.next_max(10).map_err(|_| PLAYER_ERR_RNG)? != 0 {
                    state.phase = state.extra[9] as u16;
                    return Ok(None);
                }
                state.phase = 2001;
            }
            2001 => {
                let who = state.record.who_am_i;
                crate::player::fresh(crate::player::LAZY_ENTITIES);
                let exists = ctx.projectiles.iter().take(1000).any(|p| p.active != 0 && p.projectile_type == 1084 && p.owner == who);
                if exists {
                    state.phase = state.extra[9] as u16;
                    return Ok(None);
                }
                state.phase = 2002;
            }
            2002 => {
                state.phase = 2003;
                return Ok(Some(OutWriter::call_entry(PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE).int(4).int(0).bool(true).build()?));
            }
            2003 => {
                let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.extra[10] = h.ints[0];
                state.extra[2] = h.ints[1];
                // Center, the screen box (NPC.sWidth 1920, sHeight 1200) in tiles.
                let (cx, cy) = state.record.center();
                let half_w = (1920 / 2) as f32;
                let half_h = (1200 / 2) as f32;
                state.extra[3] = ((cx - half_w) as i32) / 16;
                state.extra[4] = ((cx + half_w) as i32) / 16;
                state.extra[5] = ((cy - half_h) as i32) / 16;
                state.extra[6] = ((cy + half_h) as i32) / 16;
                state.extra[1] = 0;
                state.phase = 2004;
            }
            2004 => {
                if state.extra[1] >= 1000 {
                    state.phase = state.extra[9] as u16;
                    return Ok(None);
                }
                state.extra[1] += 1;
                let x = rng.next_range(state.extra[3], state.extra[4] + 1).map_err(|_| PLAYER_ERR_RNG)?;
                let y = rng.next_range(state.extra[5], state.extra[6] + 1).map_err(|_| PLAYER_ERR_RNG)?;
                let max_x = state.input.max_tiles_x;
                let max_y = state.input.max_tiles_y;
                if !(x >= 0 && y >= 0 && x < max_x && y < max_y) {
                    continue;
                }
                state.extra[7] = x;
                state.extra[8] = y;
                state.phase = 2005;
                return Ok(Some(OutWriter::call(CALL_FLAVOR_PROBE).int(x).int(y).int(state.extra[10]).int(state.extra[2]).build()?));
            }
            2005 => {
                let answer = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                if answer == 0 {
                    state.phase = 2004;
                    continue;
                }
                let (x, y) = (state.extra[7], state.extra[8]);
                // Vector2 vector = new Vector2(num4 - Center.X / 16f, num5 - Center.Y / 16f); normalized * 1500.
                let (cx, cy) = state.record.center();
                let v = (x as f32 - cx / 16f32, y as f32 - cy / 16f32);
                let (nx, ny) = normalize(v.0, v.1);
                let v = (nx * 1500f32, ny * 1500f32);
                // vector2 = Center - vector; X and Y each get Main.rand.Next(400, 401) (two draws, always 400).
                let mut v2 = (cx - v.0, cy - v.1);
                v2.0 += rng.next_range(400, 401).map_err(|_| PLAYER_ERR_RNG)? as f32;
                v2.1 += rng.next_range(400, 401).map_err(|_| PLAYER_ERR_RNG)? as f32;
                // vector3 = (num4 * 16 + 8 - vector2.X, num5 * 16 + 8 - vector2.Y), normalized * 16.
                let v3 = normalize((x * 16 + 8) as f32 - v2.0, (y * 16 + 8) as f32 - v2.1);
                let v3 = (v3.0 * 16f32, v3.1 * 16f32);
                state.scratch_f[0] = v2.0;
                state.scratch_f[1] = v2.1;
                state.scratch_f[2] = v3.0;
                state.scratch_f[3] = v3.1;
                state.phase = 2006;
                let c = OutWriter::call(CALL_FLAVOR_SPAWN)
                    .int(state.extra[2])
                    .int(x)
                    .int(y)
                    .float(v2.0)
                    .float(v2.1)
                    .float(v3.0)
                    .float(v3.1)
                    .build()?;
                return Ok(Some(c));
            }
            2006 => {
                state.phase = state.extra[9] as u16;
                return Ok(None);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `Vector2.Normalize` (FNA: the reciprocal of the length).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)

}

#[cfg(test)]
mod flavor_tests {
    use super::*;

    #[test]
    fn the_flavor_of_a_player_that_is_not_mine_returns_at_once() {
        let mut state = PlayerState::default();
        state.phase = P_FLAVOR;
        state.extra[9] = 1133;
        state.record.who_am_i = 1;
        state.input.my_player = 0;
        let input = PlayerWorldInput::default();
        let empty: [std::cell::Cell<PlayerItemRow>; 0] = [];
        let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: &empty };
        let mut rng = UnifiedRandom::new(1);
        assert!(flavor_step(&mut state, None, &ctx, &mut rng).unwrap().is_none());
        assert_eq!({ state.phase }, 1133);
    }

    #[test]
    fn normalize_has_unit_length() {
        let (x, y) = normalize(3.0, 4.0);
        assert!((x - 0.6).abs() < 1e-6 && (y - 0.8).abs() < 1e-6);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Plan 72 10b-8 part 4: the tile scans of CALLs 695-697 and the test of 699 on the native tile grid (`tile_grid::grid()`, as
// `minecart.rs` and `u11_liquid.rs` read it). `None` when the grid is off: the CALLs stay the fallback.

/// `Tile.active()` of a record (`active` and not `inActive`).
fn grid_active(t: &crate::tile_grid::TileRecord) -> bool {
    t.s_header & 0x60 == 0x20
}

/// CALL 695 on the grid (pristine 17874-17893): `(torch count, torch frame mask, dry coral, hit a null tile)` for row `y`, columns
/// `x0..=x1`; a null tile stops the row (the count before it stays).
pub fn grid_row_scan(y: i32, x0: i32, x1: i32) -> Option<(i32, u32, i32, bool)> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let grid = lock.as_ref()?;
    let (mut count, mut mask, mut dry) = (0, 0u32, 0);
    for j in x0..=x1 {
        if j < 0 || y < 0 || j as usize >= grid.width || y as usize >= grid.height {
            return Some((count, mask, dry, true));
        }
        let t = grid.records[j as usize * grid.height + y as usize];
        if t.present == 0 {
            return Some((count, mask, dry, true));
        }
        if !grid_active(&t) || t.tile_type != 4 || t.frame_x < 0 || t.frame_y < 0 {
            continue;
        }
        if t.frame_x < 66 {
            count += 1;
        }
        let num5 = t.frame_y as i32 / 22;
        if num5 < 24 {
            mask |= 1 << num5;
            if num5 == 17 && (t.liquid == 0 || (t.b_header >> 5) & 3 != 0) {
                dry = 1;
            }
        }
    }
    Some((count, mask, dry, false))
}

/// CALLs 696 and 697 on the grid (pristine 17937-17968): the unlit torches (`frameX < 66`) in the 201 x 201 box around the
/// player's centre, clamped to 10 tiles from the border, at most 400, scanned column by column. Returns their count; with
/// `pick = Some((k, out))` also the k-th one.
pub fn grid_attack_scan(r: &PlayerRecord, input: &PlayerWorldInput, mut pick: Option<(i32, &mut Option<(i32, i32)>)>) -> Option<i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let grid = lock.as_ref()?;
    let cx = ((r.position_x + r.width as f32 / 2.0) as i32) / 16;
    let cy = ((r.position_y + r.height as f32 / 2.0) as i32) / 16;
    let (lo, max_x, max_y) = (10, input.max_tiles_x - 10, input.max_tiles_y - 10);
    let (x0, x1) = (clamp_pristine(cx - 100, lo, max_x), clamp_pristine(cx + 100, lo, max_x));
    let (y0, y1) = (clamp_pristine(cy - 100, lo, max_y), clamp_pristine(cy + 100, lo, max_y));
    let mut num = 0;
    'scan: for i in x0..=x1 {
        for j in y0..=y1 {
            if i < 0 || j < 0 || i as usize >= grid.width || j as usize >= grid.height {
                continue;
            }
            let t = grid.records[i as usize * grid.height + j as usize];
            if t.present != 0 && grid_active(&t) && t.tile_type == 4 && t.frame_x < 66 {
                if let Some((k, out)) = pick.as_mut() {
                    if *k == num {
                        **out = Some((i, j));
                    }
                }
                num += 1;
                if num >= 400 {
                    break 'scan;
                }
            }
        }
    }
    Some(num)
}

/// CALL 699's condition (pristine 17915-17921): the tile at `(x, y)` is an active torch with `frameX >= 66`.
pub fn grid_torch_needs_relight(x: i32, y: i32) -> Option<bool> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let grid = lock.as_ref()?;
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Some(false);
    }
    let t = grid.records[x as usize * grid.height + y as usize];
    Some(t.present != 0 && grid_active(&t) && crate::content_sets::tile::TORCHES.get(t.tile_type as i32) != 0 && t.frame_x >= 66)
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    use crate::tile_grid::TileRecord;

    fn install(w: i32, h: i32, f: impl Fn(usize, usize) -> TileRecord) -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        for x in 0..w as usize {
            for y in 0..h as usize {
                unsafe { *tiles.add(x * h as usize + y) = f(x, y) }
            }
        }
        guard
    }

    fn torch(frame_x: i16, frame_y: i16) -> TileRecord {
        TileRecord { present: 1, s_header: 0x20, tile_type: 4, frame_x, frame_y, ..Default::default() }
    }

    #[test]
    fn the_row_scan_counts_lit_torches_and_stops_at_a_null_tile() {
        let _g = install(40, 40, |x, y| match (x, y) {
            (5, 7) => torch(0, 22 * 3),
            (6, 7) => torch(66, 22 * 5),
            (8, 7) => TileRecord::default(),
            (9, 7) => torch(0, 0),
            _ => TileRecord { present: 1, ..Default::default() },
        });
        // Row 7: an unlit-frame torch (frameX 0) is counted, a frameX 66 one is in the mask only; the null tile at x = 8 stops the row.
        assert_eq!(grid_row_scan(7, 4, 10), Some((1, (1 << 3) | (1 << 5), 0, true)));
        assert_eq!(grid_row_scan(7, 4, 7), Some((1, (1 << 3) | (1 << 5), 0, false)));
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    #[test]
    fn the_attack_scan_lists_unlit_torches_in_column_order_and_relight_reads_the_frame() {
        let _g = install(60, 60, |x, y| match (x, y) {
            (20, 30) => torch(0, 0),
            (20, 12) => torch(0, 22),
            (25, 11) => torch(66, 0),
            _ => TileRecord { present: 1, ..Default::default() },
        });
        let r = PlayerRecord { position_x: 20.0 * 16.0, position_y: 20.0 * 16.0, width: 20, height: 42, ..PlayerRecord::default() };
        let input = PlayerWorldInput { max_tiles_x: 60, max_tiles_y: 60, ..Default::default() };
        assert_eq!(grid_attack_scan(&r, &input, None), Some(2));
        let mut picked = None;
        grid_attack_scan(&r, &input, Some((1, &mut picked)));
        assert_eq!(picked, Some((20, 30)));
        assert_eq!(grid_torch_needs_relight(25, 11), Some(true));
        assert_eq!(grid_torch_needs_relight(20, 30), Some(false));
        assert_eq!(grid_torch_needs_relight(-1, 0), Some(false));
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
