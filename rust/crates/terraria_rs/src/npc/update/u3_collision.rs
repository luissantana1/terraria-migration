//! ABI 30 unit 3 `collision`: tile collision and movement (the dry path). **Ported and admitted** (N30-004).
//!
//! Entries (npc/update.rs):
//! * entry 48 `UpdateCollision()`
//!
//! Source: pristine NPC.cs 93846-93905 UpdateCollision, 93906-94130 ConveyorBeltCollision, Collision_MoveWhileDry,
//! ApplyTileCollision, Collision_MoveSlopesAndStairFall, the Snail/Normal/Sandshark/SolarSroller/StardustCell/
//! BlazingWheel movers, Collision_MoveWhileWet; 94131-94206 GetTileCollisionParameters; 94241-94375
//! Collision_DecideFallThroughPlatforms; 94666-94675 Collision_WalkDownSlopes. The water and lava checks it calls
//! (entries 64/65) belong to unit 4: CALL 10/11. Collision itself is native (`tile_collision`, `slope_collision` in
//! npc.rs; `WalkDownSlope`, `noSlopeCollision` and `AdvancedTileCollision` straight from tile_grid).
//!
//! Ids: presentation and service `npc_unit_id(3, 0..=999)` = 153000..=153999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit3Collision.cs` (`PresentationUnit3` / `ServiceUnit3`).
//!
//! | id     | kind    | what |
//! |--------|---------|------|
//! | 153000 | service | `FishTransformationDuringRain()` (managed: `Transform` + `UpdateHomeTileState`); yielded only when one of its four transforms applies |
//! | 153001 | service | `Collision.StepConveyorBelt(npc, 1f)` |
//! | 153002 | service | read the static `Collision.up` (bool_value): only for a sandshark in a remix world, where no collision runs and pristine reads the stale flag |
//!
//! Phases: 0 WalkDownSlopes, CALL 11 (lava); 1 CALL 10 (water, i1 = lava); 2 wet flags, fall-through, fish
//! (maybe SERVICE 153000); 3 tile collision (maybe SERVICE 153002); 4 move (wet/dry), snail or slopes, conveyor
//! (maybe SERVICE 153001); 5 DONE. No `Main.rand` draws. scratch[0] = fall, scratch_f[0..2] = oldDryVelocity.

use super::*;
use crate::tile_grid;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const S_FISH_TRANSFORM: i32 = npc_unit_id(NPC_UNIT_COLLISION, 0);
pub const S_CONVEYOR_BELT: i32 = npc_unit_id(NPC_UNIT_COLLISION, 1);
pub const S_COLLISION_UP: i32 = npc_unit_id(NPC_UNIT_COLLISION, 2);

const PH_LAVA: u16 = 1;
const PH_WATER: u16 = 2;
const PH_FISH: u16 = 3;
const PH_UP: u16 = 4;
const PH_CONVEYOR: u16 = 5;
const PH_DONE: u16 = 6;

/// Per-entry admission: a finished entry may be admitted before the rest of the unit.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_UPDATE_COLLISION
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        NPC_ENTRY_UPDATE_COLLISION => update_collision(state, host, ctx),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

/// A native collision error (tile_grid's positive codes) as a pump error, so the call runs managed.
fn ce<T>(r: Result<T, i32>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_TABLE)
}

fn host_ok(host: &NpcHostResult) -> Result<(), i32> {
    if host.status != 0 {
        return Err(NPC_ERR_BAD_HOST);
    }
    Ok(())
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

/// `UpdateCollision` (pristine NPC.cs 93846) as a phase machine.
fn update_collision(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            walk_down_slopes(&mut state.record, ctx.input)?;
            yield_cmd(state, PH_LAVA, call(NPC_CALL_LAVA_COLLISION))
        }
        (PH_LAVA, Some(h)) => {
            host_ok(h)?;
            let lava = h.bool_value != 0;
            let mut c = call(NPC_CALL_WATER_COLLISION);
            c.ints[1] = lava as i32;
            yield_cmd(state, PH_WATER, c)
        }
        (PH_WATER, Some(h)) => {
            host_ok(h)?;
            after_water(state, ctx)
        }
        (PH_FISH, Some(h)) => {
            host_ok(h)?;
            tile_phase(state, ctx)
        }
        (PH_UP, Some(h)) => {
            host_ok(h)?;
            move_phase(state, ctx, h.bool_value != 0)
        }
        (PH_CONVEYOR, Some(h)) => {
            host_ok(h)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// From `if (!wet)` up to `FishTransformationDuringRain()`.
fn after_water(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let r = &mut state.record;
    if r.wet == 0 {
        r.lava_wet = 0;
        r.honey_wet = 0;
        r.shimmer_wet = 0;
    }
    if r.wet_count > 0 {
        r.wet_count -= 1;
    }
    let fall = decide_fall_through_platforms(r, ctx)?;
    r.old_velocity_x = r.velocity_x;
    r.old_velocity_y = r.velocity_y;
    r.collide_x = 0;
    r.collide_y = 0;
    state.scratch[0] = fall as i32;
    if fish_transform_applies(&state.record, ctx.input) {
        return yield_cmd(state, PH_FISH, service(S_FISH_TRANSFORM));
    }
    tile_phase(state, ctx)
}

/// `GetTileCollisionParameters`, `oldDryVelocity`, `ApplyTileCollision`.
fn tile_phase(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let fall = state.scratch[0] != 0;
    let (cx, cy, cw, ch) = get_tile_collision_parameters(&state.record, ctx);
    state.scratch_f[0] = state.record.velocity_x;
    state.scratch_f[1] = state.record.velocity_y;
    match apply_tile_collision(&mut state.record, ctx.input, fall, cx, cy, cw, ch)? {
        Some(up) => move_phase(state, ctx, up),
        // A sandshark in a remix world runs no collision; pristine then reads the stale static `Collision.up`.
        None => yield_cmd(state, PH_UP, service(S_COLLISION_UP)),
    }
}

/// Wet or dry movement, snail or slopes, conveyor belts.
fn move_phase(state: &mut NpcAiState, ctx: &NpcContext, up: bool) -> Result<NpcCommand, i32> {
    let fall = state.scratch[0] != 0;
    let (odx, ody) = (state.scratch_f[0], state.scratch_f[1]);
    let r = &mut state.record;
    if r.wet != 0 {
        let slowdown = if r.shimmer_wet != 0 {
            r.shimmer_movement_speed
        } else if r.honey_wet != 0 {
            r.honey_movement_speed
        } else if r.lava_wet != 0 {
            r.lava_movement_speed
        } else {
            r.water_movement_speed
        };
        move_while_wet(r, up, odx, ody, slowdown);
    } else {
        move_while_dry(r, up);
    }
    let ty = r.npc_type;
    if r.ai_style == 67 {
        move_snail_on_slopes(r, ctx.input)?;
    } else if ty != 72 && ty != 247 && ty != 248 && !(542..=545).contains(&ty) && (!belongs_to_old_ones_army(ty) || r.no_gravity == 0) {
        move_slopes_and_stair_fall(r, ctx, fall)?;
        if conveyor_belt_collision(r) {
            return yield_cmd(state, PH_CONVEYOR, service(S_CONVEYOR_BELT));
        }
    }
    finish(state)
}

/// `Collision_WalkDownSlopes`.
fn walk_down_slopes(r: &mut NpcRecord, input: &NpcAiInput) -> Result<(), i32> {
    let (px, py, vx, vy) = ce(tile_grid::projectile_walk_down_slope(r.position_x, r.position_y, r.velocity_x, r.velocity_y, r.width, r.height, input.gravity, input.max_tiles_x, input.max_tiles_y))?;
    r.position_x = px;
    r.position_y = py;
    r.velocity_x = vx;
    r.velocity_y = vy;
    Ok(())
}

/// The conditions of `FishTransformationDuringRain` (the transform itself is SERVICE 153000).
fn fish_transform_applies(r: &NpcRecord, input: &NpcAiInput) -> bool {
    if input.net_mode == 1 {
        return false;
    }
    let raining = input.world_flags & NPC_WORLD_RAINING != 0;
    let wet = r.wet != 0;
    match r.npc_type {
        230 | 593 => wet,
        55 | 592 => !wet && raining,
        _ => false,
    }
}

/// `Main.player[target]` as (position.Y, height) for the fall-through checks. Index 255 is the server's dummy player
/// (not in the table): a default `Player` at (0, 0), 42 high. Past 255 C# throws: an error, so the call runs managed.
fn target_player(ctx: &NpcContext, target: i32) -> Result<(f32, i32), i32> {
    if target == 255 {
        return Ok((0.0, 42));
    }
    let p = ctx.player(target).ok_or(NPC_ERR_TABLE)?;
    Ok((p.position_y, p.height))
}

/// `Collision_DecideFallThroughPlatforms` (pristine NPC.cs 94241).
fn decide_fall_through_platforms(r: &NpcRecord, ctx: &NpcContext) -> Result<bool, i32> {
    let ty = r.npc_type;
    let style = r.ai_style;
    let target = r.target;
    let bottom = r.position_y + r.height as f32;
    let mut result = false;
    if matches!(ty, 2 | -43 | 190 | 191 | 192 | 193 | 194 | 317 | 318 | 133) {
        result = true;
    }
    if matches!(style, 10 | 5 | 40 | 44) {
        result = true;
    }
    if ty == 467 || ty == 477 {
        result = true;
    }
    if matches!(style, 22 | 49 | 14) {
        result = true;
    }
    if ty == 173 {
        result = true;
    }
    if ty == 469 && { r.ai }[2] == 1.0 {
        result = true;
    }
    if style == 3 && r.direction_y == 1 {
        result = true;
    }
    if ty == 210 || ty == 211 {
        result = true;
    }
    if ty == 50 && target >= 0 && target_player(ctx, target)?.0 > r.position_y + r.height as f32 {
        result = true;
    }
    if ty == 657 && target >= 0 && target_player(ctx, target)?.0 > bottom {
        result = true;
    }
    if style == 26 && target >= 0 {
        let (py, ph) = target_player(ctx, target)?;
        if py + ph as f32 - r.velocity_y > bottom {
            result = true;
        }
    }
    if ty == 247 || ty == 248 {
        result = true;
    }
    if ty == 245 && target >= 0 && target_player(ctx, target)?.0 > r.position_y + r.height as f32 {
        result = true;
    }
    if (542..=545).contains(&ty) {
        result = true;
    }
    if style == 107 && r.direction_y == 1 {
        result = true;
    }
    if ty == 418 {
        result = true;
    }
    if style == 87 {
        if target < 0 {
            return Err(NPC_ERR_TABLE);
        }
        if target_player(ctx, target)?.0 > r.position_y + r.height as f32 {
            result = true;
        }
    }
    if matches!(ty, 405 | 406 | 490 | 301) {
        result = true;
    }
    if style == 7 {
        let num = 16;
        let mut flag = false;
        if r.town_npc != 0 && (ctx.input.day_time == 0 || ctx.input.invasion_type > 0 || ctx.input.eclipse != 0) {
            flag = true;
        } else {
            let num2 = (r.position_y + r.height as f32) as i32 / 16;
            if r.home_tile_y - num2 > num {
                result = true;
            }
        }
        if flag && (r.position_y + r.height as f32 - 8.0) / 16.0 < (r.home_tile_y - 1) as f32 {
            result = true;
        }
    }
    if ty == 620 {
        result = target >= 0 && target_player(ctx, target)?.0 > bottom;
    }
    Ok(result)
}

/// `GetTileCollisionParameters` (pristine NPC.cs 94131): (cPosition.X, cPosition.Y, cWidth, cHeight).
fn get_tile_collision_parameters(r: &NpcRecord, ctx: &NpcContext) -> (f32, f32, i32, i32) {
    let (mut cx, mut cy) = (r.position_x, r.position_y);
    let (mut cw, mut ch) = (r.width, r.height);
    let ty = r.npc_type;
    let ai1 = { r.ai }[1];
    if ty == 594 {
        let num = (44.0f32 + 20.0f32 * ai1) as i32;
        cy += num as f32;
        ch += num;
        cx += (cw / 2) as f32;
        cw = (6.0f32 + 26.0f32 * ai1) as i32;
        cx -= (cw / 2) as f32;
    }
    if ty == 686 {
        let num2 = 64;
        cy += num2 as f32;
        ch += num2;
        cx += (cw / 2) as f32;
        cw = 32;
        cx -= (cw / 2) as f32;
    }
    if ty == 243 {
        ch = 90;
    }
    if ty == 290 || ty == 351 || ty == 482 {
        ch = 40;
    }
    if ty == 351 || ty == 343 || ty == 348 || ty == 349 {
        ch = 40;
    }
    let rider = |mount: i32| {
        ctx.npcs.iter().take(NPC_SLOTS).any(|n| n.active != 0 && n.npc_type == mount && { n.ai }[0] == r.who_am_i as f32)
    };
    if ty == 391 && rider(390) {
        ch = 62;
    }
    if ty == 415 && rider(416) {
        ch = 62;
    }
    if ty == 576 || ty == 577 {
        cx += 32.0;
        cw -= 64;
    }
    if ch != r.height {
        cy += (r.height - ch) as f32;
    }
    (cx, cy, cw, ch)
}

/// The record as a collision box at cPosition / cWidth / cHeight, for the npc.rs wrappers that read the record.
fn boxed(r: &NpcRecord, cx: f32, cy: f32, cw: i32, ch: i32) -> NpcRecord {
    let mut b = *r;
    b.position_x = cx;
    b.position_y = cy;
    b.width = cw;
    b.height = ch;
    b
}

/// `ApplyTileCollision`: sets the velocity, returns the static `Collision.up` the mover left (None when no collision
/// ran: a sandshark in a remix world).
fn apply_tile_collision(r: &mut NpcRecord, input: &NpcAiInput, fall: bool, cx: f32, cy: f32, cw: i32, ch: i32) -> Result<Option<bool>, i32> {
    let ty = r.npc_type;
    if ty == 72 {
        return move_blazing_wheel(r, input).map(Some);
    }
    if (542..=545).contains(&ty) {
        if input.remix_world != 0 {
            return Ok(None);
        }
        return move_sandshark(r, input, fall, cx, cy, cw, ch).map(Some);
    }
    let (vx, vy, up, _) = ce(tile_collision(&boxed(r, cx, cy, cw, ch), input, fall, fall, 1))?;
    r.velocity_x = vx;
    r.velocity_y = vy;
    let (ovx, ovy) = (r.old_velocity_x, r.old_velocity_y);
    if ty == 405 || ty == 406 {
        // Collision_MoveStardustCell
        if vx != ovx || vy != ovy {
            if r.velocity_x != 0.0 && r.velocity_x != ovx {
                r.velocity_x = (0.0 - ovx) * 0.8;
            }
            if r.velocity_y != 0.0 && r.velocity_y != ovy {
                r.velocity_y = (0.0 - ovy) * 0.8;
            }
        }
    } else if ty == 417 {
        // Collision_MoveSolarSroller
        let mut ai = r.ai;
        if ai[0] == 6.0 && (vx != ovx || vy != ovy) {
            ai[2] -= 1.0;
            ai[3] = 1.0;
            if ai[2] > 0.0 {
                if r.velocity_x != 0.0 && r.velocity_x != ovx {
                    r.velocity_x = (0.0 - ovx) * 0.9;
                    r.direction *= -1;
                }
                if r.velocity_y != 0.0 && r.velocity_y != ovy {
                    r.velocity_y = (0.0 - ovy) * 0.9;
                }
            }
            r.ai = ai;
        }
    }
    Ok(Some(up))
}

/// `Collision_MoveBlazingWheel`: `noSlopeCollision` on a 12x12 box at the center.
fn move_blazing_wheel(r: &mut NpcRecord, input: &NpcAiInput) -> Result<bool, i32> {
    let mut x = r.position_x + (r.width / 2) as f32;
    let mut y = r.position_y + (r.height / 2) as f32;
    let (num, num2) = (12, 12);
    x -= (num / 2) as f32;
    y -= (num2 / 2) as f32;
    let (mut ox, mut oy, mut up, mut down) = (0.0f32, 0.0f32, 0i32, 0i32);
    let status = tile_grid::trs_tile_collision(1, x, y, r.velocity_x, r.velocity_y, num, num2, 1, 1, 1, 0, 0, 0, input.max_tiles_x, input.max_tiles_y, &mut ox, &mut oy, &mut up, &mut down);
    if status != tile_grid::OK {
        return Err(NPC_ERR_TABLE);
    }
    r.velocity_x = ox;
    r.velocity_y = oy;
    Ok(up != 0)
}

/// `TileID.Sets.ForAdvancedCollision.ForSandshark` as the byte table the collision helper indexes by tile type: built
/// once from the content set (platform step 0b) over every `ushort` tile type, so no tile count sizes it.
fn sandshark_ignored() -> &'static [u8] {
    static TABLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let set = &crate::content_sets::tile::FOR_ADVANCED_COLLISION_FOR_SANDSHARK;
        (0..=u16::MAX as i32).map(|t| set.get(t) as u8).collect()
    })
}

/// `Collision_MoveSandshark` outside a remix world: `AdvancedTileCollision(ForSandshark, ..)`.
fn move_sandshark(r: &mut NpcRecord, input: &NpcAiInput, fall: bool, cx: f32, cy: f32, cw: i32, ch: i32) -> Result<bool, i32> {
    let (mut ox, mut oy, mut up, mut down) = (0.0f32, 0.0f32, 0i32, 0i32);
    let status = tile_grid::trs_advanced_tile_collision(
        sandshark_ignored().as_ptr(),
        sandshark_ignored().len() as i32,
        cx,
        cy,
        r.velocity_x,
        r.velocity_y,
        cw,
        ch,
        fall as i32,
        fall as i32,
        1,
        input.max_tiles_x,
        input.max_tiles_y,
        &mut ox,
        &mut oy,
        &mut up,
        &mut down,
    );
    if status != tile_grid::OK {
        return Err(NPC_ERR_TABLE);
    }
    r.velocity_x = ox;
    r.velocity_y = oy;
    Ok(up != 0)
}

/// `Collision_MoveWhileDry`.
fn move_while_dry(r: &mut NpcRecord, up: bool) {
    if up {
        r.velocity_y = 0.01;
    }
    if r.old_velocity_x != r.velocity_x {
        r.collide_x = 1;
    }
    if r.old_velocity_y != r.velocity_y {
        r.collide_y = 1;
    }
    r.old_position_x = r.position_x;
    r.old_position_y = r.position_y;
    r.old_direction = r.direction;
    r.position_x += r.velocity_x;
    r.position_y += r.velocity_y;
}

/// `Collision_MoveWhileWet(oldDryVelocity, Slowdown)`.
fn move_while_wet(r: &mut NpcRecord, up: bool, odx: f32, ody: f32, slowdown: f32) {
    if up {
        r.velocity_y = 0.01;
    }
    let mut vx = r.velocity_x * slowdown;
    let mut vy = r.velocity_y * slowdown;
    if r.velocity_x != odx {
        vx = r.velocity_x;
        r.collide_x = 1;
    }
    if r.velocity_y != ody {
        vy = r.velocity_y;
        r.collide_y = 1;
    }
    r.old_position_x = r.position_x;
    r.old_position_y = r.position_y;
    r.old_direction = r.direction;
    r.position_x += vx;
    r.position_y += vy;
}

/// `NPCID.Sets.BelongsToInvasionOldOnesArmy` (pristine NPCID.cs 4773).
fn belongs_to_old_ones_army(ty: i32) -> bool {
    crate::content_sets::npc::BELONGS_TO_INVASION_OLD_ONES_ARMY.get(ty) != 0
}

/// `ConveyorBeltCollision()`: townNPC, a critter (lifeMax 5, no damage) or `NPCID.Sets.ConveyorBeltCollision`
/// (pristine NPCID.cs 4793).
fn conveyor_belt_collision(r: &NpcRecord) -> bool {
    if r.town_npc != 0 || (r.life_max == 5 && r.damage == 0) {
        return true;
    }
    matches!(
        r.npc_type,
        624 | 85 | 629 | 195 | 1 | 147 | 184 | 537 | 204 | 16 | 59 | 71 | 535 | 225 | 676 | 303 | 335 | 336 | 333 | 334 | 667 | 141 | 81 | 121 | 183 | 138 | 244 | 304 | 105 | 123
            | 685 | 686 | 687 | 106 | 354 | 376 | 579 | 589 | 37 | 695 | 696
    )
}

/// `Collision_MoveSlopesAndStairFall(fall)` (pristine NPC.cs 93963).
fn move_slopes_and_stair_fall(r: &mut NpcRecord, ctx: &NpcContext, fall: bool) -> Result<(), i32> {
    let input = ctx.input;
    if fall {
        r.stair_fall = 1;
    }
    if r.ai_style == 7 {
        let num = (r.position_x + r.width as f32 / 2.0) as i32 / 16;
        let num2 = r.position_y as i32 / 16;
        if num >= 0 && num < input.max_tiles_x && num2 >= 0 && num2 < input.max_tiles_y {
            let num3 = 16;
            let mut flag = false;
            if let Some(cell) = ce(tile_grid::projectile_golf_cell(num, num2))? {
                if cell.active && cell.solid {
                    flag = true;
                }
            }
            if r.town_npc == 0 {
                flag = false;
            }
            if input.day_time == 0 || input.eclipse != 0 {
                flag = true;
            } else {
                let num4 = (r.position_y + r.height as f32) as i32 / 16;
                if r.home_tile_y - num4 > num3 {
                    flag = true;
                }
            }
            if flag {
                r.stair_fall = ((r.position_y + r.height as f32 - 8.0) / 16.0 < r.home_tile_y as f32) as u8;
            }
        }
    }
    let (cx, cy, cw, ch) = get_tile_collision_parameters(r, ctx);
    let (dx, dy) = (r.position_x - cx, r.position_y - cy);
    let (v, stair, stair_fall, _, _, _) = ce(slope_collision(&boxed(r, cx, cy, cw, ch), input, input.gravity, r.stair_fall != 0))?;
    if stair_fall {
        r.stair_fall = 1;
    } else if !fall {
        r.stair_fall = 0;
    }
    if stair && (v[1] - r.position_y).abs() > 8.0 {
        r.gfx_off_y -= v[1] - r.position_y;
        r.step_speed = 2.0;
    }
    r.position_x = v[0];
    r.position_y = v[1];
    r.velocity_x = v[2];
    r.velocity_y = v[3];
    r.position_x += dx;
    r.position_y += dy;
    Ok(())
}

/// `Collision_MoveSnailOnSlopes` (pristine NPC.cs 94030).
fn move_snail_on_slopes(r: &mut NpcRecord, input: &NpcAiInput) -> Result<(), i32> {
    let (v, ..) = ce(slope_collision(r, input, input.gravity, false))?;
    if r.position_x != v[0] || r.position_y != v[1] {
        let mut ai = r.ai;
        if ai[2] == 0.0
            && r.velocity_y > 0.0
            && ((r.direction < 0 && r.rotation == 1.57 && r.sprite_direction == 1) || (r.direction > 0 && r.rotation == 4.71 && r.sprite_direction == -1))
        {
            r.direction *= -r.direction;
        }
        ai[2] = 2.0;
        r.ai = ai;
        r.direction_y = 1;
        r.rotation = 0.0;
    }
    r.position_x = v[0];
    r.position_y = v[1];
    r.velocity_x = v[2];
    r.velocity_y = v[3];
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS])
    }

    /// Resume a hand-built state at `phase` with a host answer.
    fn resume_at(phase: u16, record: NpcRecord, input: NpcAiInput, ps: &[NpcPlayer], ns: &[NpcPeer], bool_value: u8) -> (i32, NpcAiState, NpcCommand) {
        let state = NpcAiState {
            version: NPC_UPDATE_STATE_VERSION,
            phase,
            waiting: NPC_CMD_CALL,
            rng: NpcRng::default(),
            input,
            record,
            args: NpcCommand { kind: NPC_ENTRY_UPDATE_COLLISION as u16, ..NpcCommand::default() },
            ..NpcAiState::default()
        };
        let host = NpcHostResult { bool_value, int_value: bool_value as i32, rng: state.rng, record_changed: 1, record, ..NpcHostResult::default() };
        let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
        let status = trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut c);
        (status, out, c)
    }

    #[test]
    fn admitted_and_other_entries_refused() {
        assert!(admits(NPC_ENTRY_UPDATE_COLLISION));
        assert!(!admits(NPC_ENTRY_UPDATE_COLLISION + 1));
    }

    #[test]
    fn start_asks_lava_then_water_with_the_lava_answer() {
        // Without a native grid WalkDownSlope fails cleanly (managed fallback); with one, the first command is CALL 11.
        let r = NpcRecord { active: 1, width: 18, height: 40, position_x: 800.0, position_y: 800.0, ..NpcRecord::default() };
        let input = NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, gravity: 0.3, ..NpcAiInput::default() };
        let (status, _, c) = super::super::tests::run_entry(NPC_ENTRY_UPDATE_COLLISION, NpcCommand::default(), r, input);
        if status == 0 {
            assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_CALL, NPC_CALL_LAVA_COLLISION));
        } else {
            assert_eq!(status, NPC_ERR_TABLE);
        }
        let (ps, ns) = tables();
        let (status, state, c) = resume_at(PH_LAVA, r, input, &ps, &ns, 1);
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (NPC_CMD_CALL, NPC_CALL_WATER_COLLISION, 1));
        assert_eq!({ state.phase }, PH_WATER);
    }

    #[test]
    fn water_answer_clears_flags_and_asks_for_the_fish_transform() {
        let (ps, ns) = tables();
        let r = NpcRecord { active: 1, npc_type: 55, wet: 0, lava_wet: 1, wet_count: 3, velocity_x: 1.5, collide_x: 1, ..NpcRecord::default() };
        let input = NpcAiInput { world_flags: NPC_WORLD_RAINING, max_tiles_x: 200, max_tiles_y: 200, ..NpcAiInput::default() };
        let (status, state, c) = resume_at(PH_WATER, r, input, &ps, &ns, 0);
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_FISH_TRANSFORM));
        let rec = state.record;
        assert_eq!((rec.lava_wet, rec.wet_count, rec.collide_x, rec.old_velocity_x), (0, 2, 0, 1.5));
        // Not raining on a client: no transform (the next step needs the native grid).
        let input = NpcAiInput { net_mode: 1, ..input };
        assert!(!fish_transform_applies(&r, &input));
    }

    #[test]
    fn decide_fall_through_follows_the_type_and_style_rules() {
        let (mut ps, ns) = tables();
        ps[3].position_y = 500.0;
        ps[3].height = 42;
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let r = NpcRecord { npc_type: 1, ai_style: 1, ..NpcRecord::default() };
        assert!(!decide_fall_through_platforms(&r, &ctx).unwrap());
        let r = NpcRecord { npc_type: 2, ..NpcRecord::default() };
        assert!(decide_fall_through_platforms(&r, &ctx).unwrap());
        let r = NpcRecord { ai_style: 3, direction_y: 1, ..NpcRecord::default() };
        assert!(decide_fall_through_platforms(&r, &ctx).unwrap());
        let r = NpcRecord { npc_type: 620, target: 3, position_y: 100.0, height: 20, ..NpcRecord::default() };
        assert!(decide_fall_through_platforms(&r, &ctx).unwrap());
        let r = NpcRecord { npc_type: 620, target: 255, position_y: 100.0, height: 20, ..NpcRecord::default() };
        assert!(!decide_fall_through_platforms(&r, &ctx).unwrap());
        let r = NpcRecord { ai_style: 87, target: 300, ..NpcRecord::default() };
        assert_eq!(decide_fall_through_platforms(&r, &ctx), Err(NPC_ERR_TABLE));
        // Town NPC at night above its home: falls through.
        let r = NpcRecord { ai_style: 7, town_npc: 1, position_y: 160.0, height: 40, home_tile_y: 20, ..NpcRecord::default() };
        assert!(decide_fall_through_platforms(&r, &ctx).unwrap());
    }

    #[test]
    fn collision_parameters_and_movers() {
        let (ps, mut ns) = tables();
        ns[7] = NpcPeer { active: 1, npc_type: 390, ai: [4.0, 0.0, 0.0, 0.0], ..NpcPeer::default() };
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let r = NpcRecord { npc_type: 391, who_am_i: 4, position_x: 10.0, position_y: 20.0, width: 20, height: 30, ..NpcRecord::default() };
        assert_eq!(get_tile_collision_parameters(&r, &ctx), (10.0, -12.0, 20, 62));
        let r = NpcRecord { npc_type: 576, position_x: 100.0, position_y: 0.0, width: 100, height: 40, ..NpcRecord::default() };
        assert_eq!(get_tile_collision_parameters(&r, &ctx), (132.0, 0.0, 36, 40));

        let mut r = NpcRecord { position_x: 10.0, velocity_x: 2.0, velocity_y: 1.0, old_velocity_x: 3.0, old_velocity_y: 1.0, direction: -1, ..NpcRecord::default() };
        move_while_dry(&mut r, true);
        assert_eq!((r.position_x, r.velocity_y, r.collide_x, r.collide_y, r.old_position_x, r.old_direction), (12.0, 0.01, 1, 1, 10.0, -1));
        let mut r = NpcRecord { velocity_x: 2.0, velocity_y: 4.0, ..NpcRecord::default() };
        move_while_wet(&mut r, false, 2.0, 1.0, 0.5);
        assert_eq!((r.position_x, r.position_y, r.collide_x, r.collide_y), (1.0, 4.0, 0, 1));
        assert!(conveyor_belt_collision(&NpcRecord { life_max: 5, ..NpcRecord::default() }));
        assert!(belongs_to_old_ones_army(552) && !belongs_to_old_ones_army(550) && !belongs_to_old_ones_army(579));
    }
}
