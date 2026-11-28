//! ABI 30 unit 4 `water`: water, lava, honey and shimmer contact, drowning. **Ported** (N30-005); every entry is
//! admitted.
//!
//! Entries (npc/update.rs):
//! * entry 64 `Collision_WaterCollision(bool lava)` -> bool
//! * entry 65 `Collision_LavaCollision()` -> bool
//! * entry 66 `CheckDrowning()`
//! * entry 67 `TryRemovingWaterPerishableEffects(bool isInLava)`
//!
//! Source: pristine NPC.cs 94376-94600 Collision_WaterCollision, 94601-94638 TryRemovingWaterPerishableEffects +
//! TryAddingRepeatedBuff, 94639-94665 Collision_LavaCollision, 96553-96599 CheckDrowning. The liquid checks
//! (`Collision.WetCollision` / `LavaCollision` / `DrownCollision`) run on the native tile grid; with no grid the entry
//! fails and runs managed. 94207-94240 FishTransformationDuringRain is called from UpdateCollision (unit 3) and has no
//! entry or CALL id, so it is not ported here.
//!
//! Ids: presentation and service `npc_unit_id(4, 0..=999)` = 154000..=154999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit4Water.cs` (`PresentationUnit4` / `ServiceUnit4`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 154000 | presentation | water splash: i1 = kind (0 shimmer, 1 honey, 2 water, 3 lava) dust loop (the shimmer colour draws happen in C#), then `SoundEngine.PlaySound(19, x, y, i2)` unless i2 = -1 |
//! | 154001 | presentation | drowning bubble: `Dust.NewDust(new Vector2(f0, f1), i1, 8, 34, 0, 0, 0, default, 1.2f)` |
//! | 154100 | service      | `npc.AddBuff(i1, i2)` |
//! | 154101 | service      | `npc.DelBuff(i1)` (compacts the buff arrays; the host repacks the record) |
//!
//! Plus `NPC_CMD_STRIKE_NPC` (no interaction) for the lava burn (50) and the drowning hit (2).
//!
//! Phases. Entry 64: 0 start (WetCollision, shimmer buff -> 1), 1 after AddBuff(353), 2 a DelBuff of the perishable
//! loop, 3 after the splash, 9 done. Entry 65: 0 start, 1 after AddBuff(24, 180), 2 after AddBuff(24, 420) -> strike,
//! 3 after the strike, 9 done. Entry 66: 0 start, 1 after the strike, 2 after the bubble, 9 done. Entry 67: 0 start,
//! 2 a DelBuff, 9 done. Locals: scratch[0] = flag, scratch[1] = lava, scratch[2] / scratch[3] = perishable loop
//! stage / next buff index, extra[0] = isInLava.

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const P_SPLASH: i32 = npc_unit_id(NPC_UNIT_WATER, 0);
pub const P_DROWN_BUBBLE: i32 = npc_unit_id(NPC_UNIT_WATER, 1);
pub const S_ADD_BUFF: i32 = npc_unit_id(NPC_UNIT_WATER, 100);
pub const S_DEL_BUFF: i32 = npc_unit_id(NPC_UNIT_WATER, 101);

const SPLASH_SHIMMER: i32 = 0;
const SPLASH_HONEY: i32 = 1;
const SPLASH_WATER: i32 = 2;
const SPLASH_LAVA: i32 = 3;

const PHASE_DONE: u16 = 9;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(entry, NPC_ENTRY_WATER_COLLISION | NPC_ENTRY_LAVA_COLLISION | NPC_ENTRY_CHECK_DROWNING | NPC_ENTRY_REMOVE_WATER_PERISHABLE)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match state.args.kind as i32 {
        NPC_ENTRY_WATER_COLLISION => water_collision(state, host, ctx),
        NPC_ENTRY_LAVA_COLLISION => lava_collision(state, host),
        NPC_ENTRY_CHECK_DROWNING => check_drowning(state, host, rng),
        NPC_ENTRY_REMOVE_WATER_PERISHABLE => remove_perishable(state, host),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Helpers.

fn finish(state: &mut NpcAiState, value: i32) -> Result<NpcCommand, i32> {
    state.phase = PHASE_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(value, 0.0))
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn service(id: i32, a: i32, b: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = a;
    c.ints[2] = b;
    c
}

/// `StrikeNPCNoInteraction(damage, 0f, 0)` on this NPC.
fn strike_no_interaction(r: &NpcRecord, damage: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = r.who_am_i;
    c.ints[1] = damage;
    c.ints[2] = 0;
    c.ints[3] = 1;
    c.floats[0] = 0.0;
    c
}

/// `NPC.FindBuffIndex(type)`.
fn find_buff_index(r: &NpcRecord, buff: i32) -> i32 {
    if r.buff_immune(buff) {
        return -1;
    }
    let (types, times) = (r.buff_type, r.buff_time);
    for i in 0..NPC_BUFF_SLOTS {
        if times[i] >= 1 && types[i] == buff {
            return i as i32;
        }
    }
    -1
}

fn grid_err(_: i32) -> i32 {
    NPC_ERR_TABLE
}

/// `GetTargetData().Center.Y` (ignorePlayerTankPets = true; the default target is at the origin).
fn target_center_y(r: &NpcRecord, ctx: &NpcContext) -> Result<f32, i32> {
    if !has_valid_target(r, ctx) {
        return Ok(0.0);
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index()).ok_or(NPC_ERR_TABLE)?;
        return Ok(n.center().1);
    }
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    Ok(p.center().1)
}

/// The long splash-sound condition (shimmer and water): `(type != 376 && type != 579 && aiStyle != 1 && type != 1 &&
/// type != 16 [&& type != 147] && type != 59 && type != 300 && aiStyle != 39 && aiStyle != 68 && type != 362 &&
/// type != 364 && type != 361 && type != 445 && !noGravity) || type == 615`.
fn long_sound(r: &NpcRecord, with_147: bool) -> bool {
    let t = r.npc_type;
    let s = r.ai_style;
    (t != 376
        && t != 579
        && s != 1
        && t != 1
        && t != 16
        && (!with_147 || t != 147)
        && t != 59
        && t != 300
        && s != 39
        && s != 68
        && t != 362
        && t != 364
        && t != 361
        && t != 445
        && r.no_gravity == 0)
        || t == 615
}

/// The short splash-sound condition (honey and lava): `aiStyle != 1 && type != 1 && type != 16 [&& type != 147] &&
/// type != 59 && type != 300 && aiStyle != 39 && !noGravity`.
fn short_sound(r: &NpcRecord, with_147: bool) -> bool {
    let t = r.npc_type;
    let s = r.ai_style;
    s != 1 && t != 1 && t != 16 && (!with_147 || t != 147) && t != 59 && t != 300 && s != 39 && r.no_gravity == 0
}

fn splash(kind: i32, sound_style: Option<i32>) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = P_SPLASH;
    c.ints[1] = kind;
    c.ints[2] = sound_style.unwrap_or(-1);
    c
}

/// The splash of one branch of Collision_WaterCollision. `in_lava` is `lava` entering, `lavaWet` leaving; `entering`
/// picks the sound style (shimmer 4 / 5) and the conditions that differ between the branches (pristine drops
/// `type != 147` in the leaving water and lava conditions).
fn splash_for(r: &NpcRecord, in_lava: bool, entering: bool) -> Option<NpcCommand> {
    let t = r.npc_type;
    let excluded = t == 617 || t == 616 || t == 625;
    if !in_lava {
        if r.shimmer_wet != 0 {
            if excluded {
                return None;
            }
            let style = if entering { 4 } else { 5 };
            Some(splash(SPLASH_SHIMMER, long_sound(r, true).then_some(style)))
        } else if r.honey_wet != 0 {
            Some(splash(SPLASH_HONEY, short_sound(r, true).then_some(1)))
        } else {
            if excluded {
                return None;
            }
            Some(splash(SPLASH_WATER, long_sound(r, entering).then_some(0)))
        }
    } else {
        Some(splash(SPLASH_LAVA, short_sound(r, entering).then_some(1)))
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// TryRemovingWaterPerishableEffects (pristine 94601), shared by entries 64 and 67. A DelBuff compacts the arrays on
// the host; the loop index goes on from i + 1 over the repacked record, as pristine's loop does.

const PERISH_FIRE: i32 = 0;
const PERISH_STINKY_CHECK: i32 = 1;
const PERISH_STINKY: i32 = 2;
const PERISH_DONE: i32 = 3;

fn perishable_begin(state: &mut NpcAiState, is_in_lava: bool) {
    let r = &state.record;
    let fire = (r.on_fire != 0 || r.on_fire3 != 0) && !is_in_lava && state.input.net_mode != 1;
    state.scratch[2] = if fire { PERISH_FIRE } else { PERISH_STINKY_CHECK };
    state.scratch[3] = 0;
}

/// The next buff index to delete, or `None` when the effect removal is over.
fn perishable_next(state: &mut NpcAiState) -> Result<Option<i32>, i32> {
    loop {
        let start = state.scratch[3];
        if !(0..=NPC_BUFF_SLOTS as i32).contains(&start) {
            return Err(NPC_ERR_BAD_STATE);
        }
        let types = state.record.buff_type;
        match state.scratch[2] {
            PERISH_FIRE => {
                for i in start as usize..NPC_BUFF_SLOTS {
                    if types[i] == 24 || types[i] == 323 {
                        state.scratch[3] = i as i32 + 1;
                        return Ok(Some(i as i32));
                    }
                }
                state.scratch[2] = PERISH_STINKY_CHECK;
                state.scratch[3] = 0;
            }
            PERISH_STINKY_CHECK => {
                if state.record.stinky == 0 || state.input.net_mode == 1 {
                    state.scratch[2] = PERISH_DONE;
                    return Ok(None);
                }
                state.scratch[2] = PERISH_STINKY;
                state.scratch[3] = 0;
            }
            PERISH_STINKY => {
                for i in start as usize..NPC_BUFF_SLOTS {
                    if types[i] == 120 {
                        state.scratch[3] = i as i32 + 1;
                        return Ok(Some(i as i32));
                    }
                }
                state.scratch[2] = PERISH_DONE;
                return Ok(None);
            }
            _ => return Ok(None),
        }
    }
}

/// Entry 67.
fn remove_perishable(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => perishable_begin(state, state.args.ints[0] != 0),
        (2, Some(_)) => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    match perishable_next(state)? {
        Some(i) => yield_cmd(state, 2, service(S_DEL_BUFF, i, 0)),
        None => finish(state, 0),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 64: Collision_WaterCollision (pristine 94376).

fn water_collision(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut lava = state.args.ints[0] != 0;
            let mut flag = false;
            let r = &mut state.record;
            let (t, s, ai0) = (r.npc_type, r.ai_style, { r.ai }[0]);
            let mut add_shimmer_buff = false;
            if (t == 690 && ai0 == 0.0) || t == 72 || s == 21 || s == 67 || t == 376 || t == 579 || t == 541 || (s == 7 && ai0 == 25.0) {
                r.wet_count = 0;
                lava = false;
            } else {
                let (wet, honey, shimmer) = wet_collision(r, &state.input).map_err(grid_err)?;
                flag = wet;
                if honey {
                    r.honey_wet = 1;
                }
                if shimmer {
                    r.shimmer_wet = 1;
                    if state.input.net_mode != 1 {
                        // TryAddingRepeatedBuff(353, 100) (lowThresholdUndeathToAllowBuff = 10).
                        if !r.buff_immune(353) {
                            let k = find_buff_index(r, 353);
                            if k == -1 || { r.buff_time }[k as usize] <= 10 {
                                add_shimmer_buff = true;
                            }
                        }
                    }
                }
            }
            state.scratch[0] = flag as i32;
            state.scratch[1] = lava as i32;
            if add_shimmer_buff {
                return yield_cmd(state, 1, service(S_ADD_BUFF, 353, 100));
            }
            water_after_buff(state, ctx)
        }
        (1, Some(_)) => water_after_buff(state, ctx),
        (2, Some(_)) => match perishable_next(state)? {
            Some(i) => yield_cmd(state, 2, service(S_DEL_BUFF, i, 0)),
            None => water_splash(state, ctx),
        },
        (3, Some(_)) => {
            let lava = state.scratch[1];
            finish(state, lava)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn water_after_buff(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if state.record.ai_style == 116 {
        state.record.wet_count = 10;
    }
    if state.scratch[0] != 0 {
        let in_lava = state.record.lava_wet != 0;
        state.extra[0] = in_lava as i32;
        perishable_begin(state, in_lava);
        if let Some(i) = perishable_next(state)? {
            return yield_cmd(state, 2, service(S_DEL_BUFF, i, 0));
        }
    }
    water_splash(state, ctx)
}

fn water_splash(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let flag = state.scratch[0] != 0;
    let lava = state.scratch[1] != 0;
    let mut effect = None;
    if flag {
        let r = &mut state.record;
        if r.wet == 0 && r.wet_count == 0 {
            r.wet_count = 10;
            effect = splash_for(r, lava, true);
        }
        r.wet = 1;
    } else if state.record.wet != 0 {
        let target_y = if state.record.npc_type == 620 { Some(target_center_y(&state.record, ctx)?) } else { None };
        let r = &mut state.record;
        r.velocity_x *= 0.5;
        r.wet = 0;
        if let Some(ty) = target_y {
            if ty < r.center().1 {
                r.velocity_y -= 8.0;
            }
        }
        if r.wet_count == 0 {
            r.wet_count = 10;
            effect = splash_for(r, r.lava_wet != 0, false);
        }
    }
    match effect {
        Some(c) => yield_cmd(state, 3, c),
        None => finish(state, lava as i32),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 65: Collision_LavaCollision (pristine 94639).

fn lava_collision(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(_)) | (3, Some(_)) => {
            let flag = state.scratch[0];
            return finish(state, flag);
        }
        (2, Some(_)) => {
            let c = strike_no_interaction(&state.record, 50);
            return yield_cmd(state, 3, c);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = state.input;
    let r = &mut state.record;
    let mut flag = crate::tile_grid::projectile_lava_collision(r.position_x, r.position_y, r.width, r.height, input.max_tiles_x, input.max_tiles_y)
        .map_err(grid_err)?;
    if r.npc_type == 441 {
        flag = false;
    }
    state.scratch[0] = flag as i32;
    if flag {
        r.lava_wet = 1;
        let mut immune = r.immune;
        if r.lava_immune == 0 && r.dont_take_damage == 0 && input.net_mode != 1 && immune[255] == 0 {
            immune[255] = 30;
            r.immune = immune;
            if input.remix_world != 0 && r.friendly == 0 {
                return yield_cmd(state, 1, service(S_ADD_BUFF, 24, 180));
            }
            return yield_cmd(state, 2, service(S_ADD_BUFF, 24, 420));
        }
    }
    finish(state, flag as i32)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 66: CheckDrowning (pristine 96553).

fn check_drowning(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(_)) => return drowning_bubble(state, rng),
        (2, Some(_)) => return finish(state, 0),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = state.input;
    let r = &mut state.record;
    let mut out = 0i32;
    let status = crate::tile_grid::trs_drown_collision(r.position_x, r.position_y, r.width, r.height, 1.0, 0, input.max_tiles_x, input.max_tiles_y, &mut out);
    if status != crate::tile_grid::OK {
        return Err(NPC_ERR_TABLE);
    }
    let flag = out != 0;
    state.scratch[0] = flag as i32;
    if input.net_mode != 1 {
        if flag {
            r.breath_counter += 1;
            if r.breath_counter >= 7 {
                r.breath_counter = 0;
                r.breath -= 1;
                if r.breath <= 0 {
                    r.friendly_regen = 0;
                    r.breath = 0;
                    r.life -= 2;
                    // NetUpdateLowPriority()
                    r.net_update_pending_full_spam_cooldown = 1;
                    if r.life <= 0 {
                        r.life = 1;
                        let c = strike_no_interaction(r, 2);
                        return yield_cmd(state, 1, c);
                    }
                }
            }
        } else {
            r.breath += 3;
            if r.breath > 200 {
                r.breath = 200;
            }
            r.breath_counter = 0;
        }
    }
    drowning_bubble(state, rng)
}

fn drowning_bubble(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let flag = state.scratch[0] != 0;
    if !flag || rng.next_max(20).map_err(|_| NPC_ERR_RNG)? != 0 {
        return finish(state, 0);
    }
    let r = &state.record;
    if r.lava_wet != 0 || r.honey_wet != 0 || r.shimmer_wet != 0 {
        return finish(state, 0);
    }
    let num = 0;
    let num2 = if r.npc_type == 369 || r.npc_type == 663 { 8 } else { 0 };
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = P_DROWN_BUBBLE;
    c.ints[1] = r.width - 8;
    c.floats[0] = r.position_x + ((10 + num) * r.direction) as f32;
    c.floats[1] = r.position_y + num2 as f32 + 4.0;
    yield_cmd(state, 2, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile_grid::TileRecord;

    /// A 64x64 native tile grid, every cell present; `liquid(x, y)` gives (amount, kind) per cell (kind 0 water,
    /// 1 lava, 2 honey, 3 shimmer). Tests share the global grid, hence the lock.
    fn with_grid<T>(liquid: impl Fn(usize, usize) -> (u8, u8), f: impl FnOnce() -> T) -> T {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64, 64, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        for x in 0..64usize {
            for y in 0..64usize {
                let (amount, kind) = liquid(x, y);
                let t = unsafe { &mut *tiles.add(x * 64 + y) };
                t.present = 1;
                t.liquid = amount;
                t.b_header = (kind & 3) << 5;
            }
        }
        let solid = [0u8; 512];
        let top = [0u8; 512];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), top.as_ptr(), 512), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(top.as_ptr(), 512, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(top.as_ptr(), 512), 0);
        f()
    }

    fn pool(kind: u8) -> impl Fn(usize, usize) -> (u8, u8) {
        move |x, y| if (1..12).contains(&x) && (1..12).contains(&y) { (255, kind) } else { (0, 0) }
    }

    fn input() -> NpcAiInput {
        NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() }
    }

    fn npc() -> NpcRecord {
        NpcRecord { active: 1, who_am_i: 3, npc_type: 2, ai_style: 2, position_x: 64.0, position_y: 64.0, width: 16, height: 16, life: 10, life_max: 10, breath: 200, ..NpcRecord::default() }
    }

    /// Run an entry to DONE, answering services like the host would (AddBuff / DelBuff on the record).
    fn drive(entry: i32, arg: i32, record: NpcRecord, input: NpcAiInput) -> (i32, NpcRecord, Vec<NpcCommand>) {
        let mut args = NpcCommand::default();
        args.ints[0] = arg;
        let (status, mut state, mut c) = super::super::tests::run_entry(entry, args, record, input);
        assert_eq!(status, 0, "start of entry {entry}");
        let (ps, ns) = (vec![NpcPlayer::default(); PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let mut seen = Vec::new();
        while { c.kind } != NPC_CMD_DONE {
            seen.push(c);
            assert!(seen.len() < 100);
            let mut r = state.record;
            if { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == S_DEL_BUFF {
                let (mut types, mut times) = (r.buff_type, r.buff_time);
                let k = { c.ints }[1] as usize;
                types[k] = 0;
                times[k] = 0;
                for i in 0..NPC_BUFF_SLOTS - 1 {
                    if times[i] == 0 || types[i] == 0 {
                        for j in i + 1..NPC_BUFF_SLOTS {
                            types[j - 1] = types[j];
                            times[j - 1] = times[j];
                            types[j] = 0;
                            times[j] = 0;
                        }
                    }
                }
                r.buff_type = types;
                r.buff_time = times;
            }
            if { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == S_ADD_BUFF {
                let (mut types, mut times) = (r.buff_type, r.buff_time);
                if let Some(k) = (0..NPC_BUFF_SLOTS).find(|&k| types[k] == 0) {
                    types[k] = { c.ints }[1];
                    times[k] = { c.ints }[2];
                }
                r.buff_type = types;
                r.buff_time = times;
            }
            let host = NpcHostResult { rng: state.rng, record: r, record_changed: 1, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            let status = trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut c);
            assert_eq!(status, 0, "resume of entry {entry}");
            state = next;
        }
        (({ c.ints })[0], state.record, seen)
    }

    fn kinds(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, { c.ints }[0])).collect()
    }

    #[test]
    fn all_entries_are_admitted() {
        for e in [NPC_ENTRY_WATER_COLLISION, NPC_ENTRY_LAVA_COLLISION, NPC_ENTRY_CHECK_DROWNING, NPC_ENTRY_REMOVE_WATER_PERISHABLE] {
            assert!(npc_update_admitted(e));
        }
    }

    #[test]
    fn perishable_removes_fire_then_stink_over_the_compacted_arrays() {
        let mut r = npc();
        r.on_fire = 1;
        r.stinky = 1;
        let (mut types, mut times) = (r.buff_type, r.buff_time);
        types[..5].copy_from_slice(&[24, 24, 5, 323, 120]);
        times[..5].copy_from_slice(&[60; 5]);
        r.buff_type = types;
        r.buff_time = times;
        let (_, out, seen) = drive(NPC_ENTRY_REMOVE_WATER_PERISHABLE, 0, r, input());
        // Pristine's loop skips the slot shifted into i after a DelBuff(i): the second 24 survives.
        assert_eq!(seen.iter().map(|c| { c.ints }[1]).collect::<Vec<_>>(), vec![0, 2, 2]);
        assert_eq!(&{ out.buff_type }[..3], &[24, 5, 0]);
        // In lava, fire stays.
        let mut r = npc();
        r.on_fire = 1;
        r.buff_type = { let mut t = r.buff_type; t[0] = 24; t };
        r.buff_time = { let mut t = r.buff_time; t[0] = 60; t };
        let (_, out, seen) = drive(NPC_ENTRY_REMOVE_WATER_PERISHABLE, 1, r, input());
        assert!(seen.is_empty());
        assert_eq!({ out.buff_type }[0], 24);
    }

    #[test]
    fn skipped_types_leave_water_without_the_grid() {
        let mut r = npc();
        r.npc_type = 72;
        r.wet = 1;
        r.velocity_x = 4.0;
        let (ret, out, seen) = drive(NPC_ENTRY_WATER_COLLISION, 1, r, input());
        assert_eq!(ret, 0, "lava is forced false");
        assert_eq!((out.wet, out.wet_count, out.velocity_x), (0, 10, 2.0));
        assert_eq!(kinds(&seen), vec![(NPC_CMD_PRESENTATION, P_SPLASH)]);
        assert_eq!(({ seen[0].ints }[1], { seen[0].ints }[2]), (SPLASH_WATER, 0));
    }

    #[test]
    fn entering_water_splashes_and_puts_fire_out() {
        with_grid(pool(0), || {
            let mut r = npc();
            r.on_fire = 1;
            r.buff_type = { let mut t = r.buff_type; t[0] = 24; t };
            r.buff_time = { let mut t = r.buff_time; t[0] = 60; t };
            let (ret, out, seen) = drive(NPC_ENTRY_WATER_COLLISION, 0, r, input());
            assert_eq!(ret, 0);
            assert_eq!((out.wet, out.wet_count), (1, 10));
            assert_eq!({ out.buff_type }[0], 0);
            assert_eq!(kinds(&seen), vec![(NPC_CMD_SERVICE, S_DEL_BUFF), (NPC_CMD_PRESENTATION, P_SPLASH)]);
            // Already wet: no splash.
            let (ret, _, seen) = drive(NPC_ENTRY_WATER_COLLISION, 1, out, input());
            assert_eq!(ret, 1);
            assert!(seen.is_empty());
        });
    }

    #[test]
    fn shimmer_adds_the_shimmer_buff_once() {
        with_grid(pool(3), || {
            let (_, out, seen) = drive(NPC_ENTRY_WATER_COLLISION, 0, npc(), input());
            assert_eq!(out.shimmer_wet, 1);
            assert_eq!(kinds(&seen), vec![(NPC_CMD_SERVICE, S_ADD_BUFF), (NPC_CMD_PRESENTATION, P_SPLASH)]);
            assert_eq!({ seen[1].ints }[1], SPLASH_SHIMMER);
            let mut again = out;
            again.buff_time = { let mut t = again.buff_time; t[0] = 50; t };
            let (_, _, seen) = drive(NPC_ENTRY_WATER_COLLISION, 0, again, input());
            assert!(seen.is_empty(), "buff time above 10: no re-add, and already wet");
        });
    }

    #[test]
    fn lava_burns_and_strikes() {
        with_grid(pool(1), || {
            let (ret, out, seen) = drive(NPC_ENTRY_LAVA_COLLISION, 0, npc(), input());
            assert_eq!(ret, 1);
            assert_eq!((out.lava_wet, { out.immune }[255]), (1, 30));
            assert_eq!(kinds(&seen), vec![(NPC_CMD_SERVICE, S_ADD_BUFF), (NPC_CMD_STRIKE_NPC, 3)]);
            assert_eq!(({ seen[1].ints }[1], { seen[1].ints }[3]), (50, 1));
            // Immune counter running: no damage.
            let (ret, _, seen) = drive(NPC_ENTRY_LAVA_COLLISION, 0, out, input());
            assert_eq!(ret, 1);
            assert!(seen.is_empty());
            // Type 441 never touches lava.
            let mut r = npc();
            r.npc_type = 441;
            let (ret, out, _) = drive(NPC_ENTRY_LAVA_COLLISION, 0, r, input());
            assert_eq!((ret, out.lava_wet), (0, 0));
        });
    }

    #[test]
    fn drowning_counts_breath_down_and_dry_air_refills() {
        with_grid(pool(0), || {
            let mut r = npc();
            r.breath = 1;
            r.breath_counter = 6;
            r.life = 2;
            let (_, out, seen) = drive(NPC_ENTRY_CHECK_DROWNING, 0, r, input());
            assert_eq!((out.breath, out.breath_counter, out.life, out.net_update_pending_full_spam_cooldown), (0, 0, 1, 1));
            assert_eq!(kinds(&seen)[0], (NPC_CMD_STRIKE_NPC, 3));
        });
        with_grid(|_, _| (0, 0), || {
            let mut r = npc();
            r.breath = 199;
            r.breath_counter = 4;
            let (_, out, seen) = drive(NPC_ENTRY_CHECK_DROWNING, 0, r, input());
            assert_eq!((out.breath, out.breath_counter), (200, 0));
            assert!(seen.is_empty());
        });
    }
}
