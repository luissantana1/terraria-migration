//! ABI 35 unit 40 `teleport`: `Teleport` (640), `Shellphone_Spawn` (642), `MagicConch` (641), `DemonConch` (643) and
//! `TeleportationPotion` (644) are **ported** (native record and control flow; the search utilities of teleport_search.rs; the
//! managed statements as CALLs 819..=826). The world flags of the search come from the getter CALL 826.
//!
//! Pristine: Teleport 37772-37854 (try/catch: an exception in a CALL is a native failure, and the managed body runs with its
//! own catch), Shellphone_Spawn 56955-56972.
//!
//! Args (Teleport): floats[0..=1] newPos, ints[0] Style, ints[1] extraInfo. Args (Shellphone): none.
//! Locals (Teleport): locals[0] extraInfo2, locals_f[0] num, locals_f[1..=2] the old position (vector).

use super::u39_spawn::{force_clear_begin, force_clear_drive, FORCE_CLEAR_FIRST};
use super::u12_tiles::in_world;
use super::*;

/// Admitted: Teleport and Shellphone_Spawn. The conch and potion entries are not ported (see the module comment).
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_TELEPORT | PLAYER_ENTRY_SHELLPHONE_SPAWN | PLAYER_ENTRY_MAGIC_CONCH | PLAYER_ENTRY_DEMON_CONCH | PLAYER_ENTRY_TELEPORTATION_POTION)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_TELEPORT => teleport(state, host, ctx),
        PLAYER_ENTRY_SHELLPHONE_SPAWN => shellphone_spawn(state, host, ctx),
        PLAYER_ENTRY_MAGIC_CONCH => conch_entry(state, host, ctx, rng, ConchKind::Magic),
        PLAYER_ENTRY_DEMON_CONCH => conch_entry(state, host, ctx, rng, ConchKind::Demon),
        PLAYER_ENTRY_TELEPORTATION_POTION => conch_entry(state, host, ctx, rng, ConchKind::Potion),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

/// A CALL with ints from ints[1..] and floats from floats[0..].
fn call_with(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// The entry CALL of another entry of this player (1000 + entry), with its arguments.
fn entry_call(entry: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    call_with(PLAYER_CALL_ENTRY_BASE + entry, ints, floats)
}

/// `Player.DoUnbreakableWallScan(force: false)` (pristine 28848), native: the cooldown and last position are record fields, the
/// scan is `teleport_search::inside_unbreakable_walls` over the held grid. `flags` is the teleport world flags (CALL 826: bit 2
/// is Main.dualDungeonsSeed). Returns true when the owner's broadcast (CALL 848) is due: the state changed on a server.
pub(crate) fn unbreakable_wall_scan(r: &mut PlayerRecord, input: &PlayerWorldInput, flags: i32) -> Result<bool, i32> {
    let dual = flags & 4 != 0;
    if !dual || input.net_mode == 1 {
        return Ok(false);
    }
    let (cx, cy) = (r.position_x + r.width as f32 / 2f32, r.position_y + r.height as f32 / 2f32);
    let dist = vlen_tp(cx - r.unbreakable_wall_scan_last_position_x, cy - r.unbreakable_wall_scan_last_position_y);
    // `force || --_unbreakableWallScanCooldown <= 0 || !(distance < 256)`: the decrement runs (force is false).
    r.unbreakable_wall_scan_cooldown -= 1;
    let due = r.unbreakable_wall_scan_cooldown <= 0 || !(dist < 256f32);
    if !due {
        return Ok(false);
    }
    let flag = r.inside_unbreakable_walls != 0;
    let (tx, ty) = ((cx / 16f32) as i32, (cy / 16f32) as i32);
    let inside = with_grid(|g| teleport_search::inside_unbreakable_walls(g, input, tx, ty))?;
    r.inside_unbreakable_walls = inside as u8;
    r.unbreakable_wall_scan_cooldown = 20;
    r.unbreakable_wall_scan_last_position_x = cx;
    r.unbreakable_wall_scan_last_position_y = cy;
    Ok(inside != flag && input.net_mode == 2)
}

/// `Vector2.Length` of (dx, dy) (FNA arithmetic, as `vlen` in u42).
fn vlen_tp(dx: f32, dy: f32) -> f32 {
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

// ---- Teleport (640) -----------------------------------------------------------------------------------------------

// Phase map: 0 the funkytown cooldown (CALL 819); 1 the immunity timer and RemoveAllGrapplingHooks (CALL 530, style != 10);
// 2 StopVanityActions (CALL 742); 3 the shimmer clear (ClearBuff 353 through entry 450); 4 the effect at the entry (CALL 820);
// 5 PressurePlate (CALL 821); 6 position = newPos, SetOrRequestSpectating(-1) (CALL 567); 7 DoUnbreakableWallScan (CALL 790);
// 8 the sounds (CALL 822, style 8); 9 fallStart; 10 the camera and the map (CALL 823, owner); 11 the portal (style 4);
// 12 PressurePlate (CALL 821); 13 the shadows (CALL 796); 14 the exit effect (CALL 824); 15 DONE.
fn teleport(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx);
    let style = state.args.ints[0];
    let extra_info = state.args.ints[1];
    let new_pos = (state.args.floats[0], state.args.floats[1]);
    loop {
        match state.phase {
            0 => {
                state.phase = 1;
                return yield_at(state, 1, call_with(PLAYER_CALL_TP_FUNKY, &[], &[]));
            }
            1 => {
                state.record.environment_buff_immunity_timer = 4;
                state.phase = 2;
                if style != 10 {
                    return yield_at(state, 2, call_with(PLAYER_CALL_REMOVE_ALL_GRAPPLING_HOOKS, &[], &[]));
                }
            }
            2 => {
                state.phase = 3;
                return yield_at(state, 3, call(PLAYER_CALL_HURT_STOP_VANITY));
            }
            3 => {
                let r = &mut state.record;
                if r.shimmering != 0 || r.shimmer_wet != 0 {
                    r.shimmering = 0;
                    r.shimmer_wet = 0;
                    r.wet = 0;
                    state.phase = 4;
                    return yield_at(state, 4, entry_call(PLAYER_ENTRY_CLEAR_BUFF, &[353], &[]));
                }
                state.phase = 4;
            }
            4 => {
                // int extraInfo2 = 0; style 4: the last portal colour; style 9: the pylon style, and it is extraInfo2.
                let mut extra2 = 0;
                if style == 4 {
                    extra2 = state.record.last_portal_color_index;
                }
                if style == 9 {
                    state.record.last_teleport_pylon_style_used = extra_info;
                    extra2 = extra_info;
                }
                state.locals[0] = extra2;
                let r = &state.record;
                let num = (1f32 - r.teleport_time * 0.99f32).clamp(0.01f32, 1f32);
                state.locals_f[0] = num;
                state.locals_f[1] = r.position_x;
                state.locals_f[2] = r.position_y;
                state.phase = 5;
                return yield_at(state, 5, call_with(PLAYER_CALL_TP_EFFECT_ENTRY, &[style, extra2], &[num, new_pos.0, new_pos.1]));
            }
            5 => {
                state.phase = 6;
                return yield_at(state, 6, call_with(PLAYER_CALL_TP_PRESSURE, &[], &[]));
            }
            6 => {
                // position = newPos; netOffset = 0; SetOrRequestSpectating(-1)
                let r = &mut state.record;
                r.position_x = new_pos.0;
                r.position_y = new_pos.1;
                r.net_offset_x = 0f32;
                r.net_offset_y = 0f32;
                state.phase = 7;
                return yield_at(state, 7, call_with(PLAYER_CALL_SET_OR_REQUEST_SPECTATING, &[-1], &[]));
            }
            7 => {
                // DoUnbreakableWallScan() (native): the world flags (getter 826) first.
                state.phase = 70;
                return yield_at(state, 70, call_with(PLAYER_CALL_TELE_WORLD_FLAGS, &[], &[]));
            }
            70 => {
                let flags = ans(host)?.int_value;
                let input = state.input;
                state.phase = 8;
                if unbreakable_wall_scan(&mut state.record, &input, flags)? {
                    return yield_at(state, 8, call(PLAYER_CALL_UNBREAKABLE_BROADCAST));
                }
            }
            8 => {
                state.phase = 9;
                if style == 8 {
                    let (vx, vy) = (state.locals_f[1], state.locals_f[2]);
                    return yield_at(state, 9, call_with(PLAYER_CALL_TP_SOUNDS, &[], &[vx, vy, new_pos.0, new_pos.1]));
                }
            }
            9 => {
                state.record.fall_start = (state.record.position_y / 16f32) as i32;
                state.phase = 10;
            }
            10 => {
                // if (owner) { delay; StartCameraTransitionForPlayerTeleport(vector, 0.1f, delay); UpdateBiomesIfMovedEnoughForBlackFade(
                // vector); if (num > 0.1 || style != 0) {...} } (the camera is CALL 823; the biome fade and the map part are phases 16..20)
                if owner(state) {
                    let delay = if style == 1 { 10 } else { 0 };
                    let (vx, vy) = (state.locals_f[1], state.locals_f[2]);
                    state.phase = 16;
                    return yield_at(state, 16, call_with(PLAYER_CALL_TP_CAMERA, &[delay, style], &[vx, vy]));
                }
                state.phase = 11;
            }
            16 => {
                // Main.BlackFadeDist (getter 845): the distance from the old position (vector) to the position.
                state.phase = 17;
                return yield_at(state, 17, call(PLAYER_CALL_TP_BLACK_FADE_DIST));
            }
            17 => {
                // UpdateBiomesIfMovedEnoughForBlackFade(vector): Vector2.Distance(oldPos, position) > BlackFadeDist.
                let fade = ans(host)?.floats[0];
                let (ox, oy) = (state.locals_f[1], state.locals_f[2]);
                let (dx, dy) = (ox - state.record.position_x, oy - state.record.position_y);
                state.phase = 20;
                if vlen_tp(dx, dy) > fade {
                    state.phase = 18;
                    return yield_at(state, 18, call(PLAYER_CALL_TP_SCENE_METRICS));
                }
            }
            18 => {
                // UpdateBiomes() (entry 570, native) after UpdateSceneMetrics.
                state.phase = 19;
                return yield_at(state, 19, call_with(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_UPDATE_BIOMES, &[], &[]));
            }
            19 => state.phase = 20,
            20 => {
                // if (num > 0.1 || style != 0) { mapTime >= 5; maxQ; renderNow } (owner).
                state.phase = 11;
                if state.locals_f[0] > 0.1f32 || style != 0 {
                    return yield_at(state, 11, call(PLAYER_CALL_TP_MAP_MAXQ));
                }
            }
            11 => {
                state.phase = 12;
                if style == 4 {
                    let r = &mut state.record;
                    r.last_portal_color_index = extra_info;
                    state.locals[0] = extra_info;
                    r.portal_physics_flag = 1;
                    r.gravity = 0f32;
                }
            }
            12 => {
                state.phase = 13;
                return yield_at(state, 13, call_with(PLAYER_CALL_TP_PRESSURE, &[], &[]));
            }
            13 => {
                // ResetAdvancedShadows() (native); CALL 796 is the UpdateSocialShadow x3 that follows it.
                state.record.available_advanced_shadows_count = 0;
                state.phase = 14;
                return yield_at(state, 14, call_with(PLAYER_CALL_SPAWN_SHADOWS, &[], &[]));
            }
            14 => {
                // oldPosition = position + BlehOldPositionFixer; TeleportEffect(Exit, vector)
                let r = &mut state.record;
                r.old_position_x = r.position_x;
                r.old_position_y = r.position_y - 1f32;
                state.phase = 15;
                let (vx, vy, num) = (state.locals_f[1], state.locals_f[2], state.locals_f[0]);
                return yield_at(state, 15, call_with(PLAYER_CALL_TP_EFFECT_EXIT, &[style, state.locals[0]], &[num, vx, vy]));
            }
            15 => {
                state.record.teleport_time = 1f32;
                state.record.teleport_style = style;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- Shellphone_Spawn (642) ----------------------------------------------------------------------------------------

// Phase map: 0 the world spawn tile (CALL 792, the same resolution as Spawn_SetPositionAtWorldSpawn); 1 the force clear when the
// spawn is not valid (phases 60..=63), then Teleport (entry 640, style 11); 2 the velocity and the net message (CALL 825, netMode 2);
// 3 DONE.
fn shellphone_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_with(PLAYER_CALL_SPAWN_WORLD_TILE, &[], &[]))
        }
        1 => {
            let h = ans(host)?;
            let (fx, fy, flag, valid) = (h.ints[0], h.ints[1], h.ints[2] != 0, h.ints[3] != 0);
            if flag && !valid {
                force_clear_begin(state, fx, fy, 2);
                if let Some(c) = force_clear_drive(state, ctx.input)? {
                    return Ok(c);
                }
            }
            shellphone_teleport(state, fx, fy)
        }
        2 => shellphone_teleport_after(state, ctx),
        3 => finish(state, done()),
        FORCE_CLEAR_FIRST..=63 => match force_clear_drive(state, ctx.input)? {
            Some(c) => Ok(c),
            None => shellphone_teleport_from_state(state),
        },
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `new Point(floorX, floorY).ToWorldCoordinates(8f, 0f) - new Vector2(width / 2, height)`, then Teleport(newPos, 11).
fn shellphone_teleport(state: &mut PlayerState, floor_x: i32, floor_y: i32) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let x = (floor_x as f32) * 16f32 + 8f32 - ((r.width / 2) as f32);
    let y = (floor_y as f32) * 16f32 - (r.height as f32);
    state.locals_f[0] = x;
    state.locals_f[1] = y;
    state.phase = 2;
    yield_at(state, 2, entry_call(PLAYER_ENTRY_TELEPORT, &[11, 0], &[x, y]))
}

/// The Teleport answer's resume: `velocity = 0` and the net message (Shellphone_Spawn phase 2).
fn shellphone_teleport_after(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    state.record.velocity_x = 0f32;
    state.record.velocity_y = 0f32;
    state.phase = 3;
    if ctx.input.net_mode == 2 {
        let (x, y) = (state.locals_f[0], state.locals_f[1]);
        return yield_at(state, 3, call_with(PLAYER_CALL_TELEPORT_NET, &[11, 0], &[x, y]));
    }
    finish(state, done())
}

/// After the force clear: the teleport to the floor that was resolved (the floor is in the locals).
fn shellphone_teleport_from_state(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (fx, fy) = (state.locals[12], state.locals[13]);
    shellphone_teleport(state, fx, fy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_40_admits_its_five_entries() {
        for entry in [PLAYER_ENTRY_TELEPORT, PLAYER_ENTRY_SHELLPHONE_SPAWN, PLAYER_ENTRY_MAGIC_CONCH, PLAYER_ENTRY_DEMON_CONCH, PLAYER_ENTRY_TELEPORTATION_POTION] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_STATUS_FROM_NPC), "unit 41 is not this unit");
    }

    #[test]
    fn call_ids_are_the_block_819_to_825() {
        assert_eq!(PLAYER_CALL_TP_FUNKY, 819);
        assert_eq!(PLAYER_CALL_TELEPORT_NET, 825);
    }
}

// ---- MagicConch (641), DemonConch (643), TeleportationPotion (644) ----------------------------------------------------

/// Which item: the magic conch (style 5), the demon conch (style 7) and the teleportation potion (style 2).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConchKind {
    Magic,
    Demon,
    Potion,
}

impl ConchKind {
    fn style(self) -> i32 {
        match self {
            ConchKind::Magic => 5,
            ConchKind::Demon => 7,
            ConchKind::Potion => 2,
        }
    }
}

/// `Main.tile` access for the search: the grid lock held for the call.
fn with_grid<R>(f: impl FnOnce(&crate::tile_grid::Grid) -> Result<R, i32>) -> Result<R, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    f(g)
}

fn conch_player(r: &PlayerRecord) -> teleport_search::ConchPlayer {
    teleport_search::ConchPlayer {
        width: r.width,
        height: r.height,
        vel_x: r.velocity_x,
        vel_y: r.velocity_y,
        grav_dir: r.grav_dir,
        fire_walk: r.fire_walk != 0,
    }
}

/// The spot settings of the demon conch and the potion (their `RandomTeleportationAttemptSettings`).
fn spot_settings(r: &PlayerRecord, input: &PlayerWorldInput, kind: ConchKind) -> teleport_search::SpotSettings {
    let base = teleport_search::SpotSettings {
        size_w: r.width,
        size_h: r.height,
        vel_x: r.velocity_x,
        vel_y: r.velocity_y,
        grav: r.grav_dir,
        attempts: 1000,
        max_fall: 100,
        ..Default::default()
    };
    let _ = input;
    match kind {
        ConchKind::Demon => teleport_search::SpotSettings {
            avoid_walls: true,
            avoid_lava: true,
            avoid_any_liquid: true,
            avoid_hurt_tiles: true,
            most_solid_floor: true,
            allow_solid_top_floor: true,
            ..base
        },
        _ => teleport_search::SpotSettings { avoid_lava: true, avoid_hurt_tiles: true, ..base },
    }
}

/// The phase map (the three conch-like entries): 0 CALL 826 (world flags); 1 the search(es) and the Teleport entry (640, style
/// 5, 7 or 2); 2 velocity and the netcode (CALL 825 when netMode 2); 3 DONE. Locals: locals[0] found (1/0), locals_f[0..=1] the
/// teleport target (the landing spot or the current position).
fn conch_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom, kind: ConchKind) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call(PLAYER_CALL_TELE_WORLD_FLAGS))
        }
        1 => {
            let flags = teleport_search::WorldFlags::from_bits(ans(host)?.ints[0]);
            let input = ctx.input;
            let r = state.record.clone();
            let (found, tx, ty) = with_grid(|g| match kind {
                ConchKind::Magic => magic_conch_search(g, input, flags, &r),
                ConchKind::Demon => demon_conch_search(g, input, flags, rng, &r),
                ConchKind::Potion => potion_search(g, input, flags, rng, &r),
            })?;
            state.locals[0] = found as i32;
            if found {
                state.locals_f[0] = tx;
                state.locals_f[1] = ty;
            } else {
                // Teleport(position, style): the current position is the target.
                state.locals_f[0] = state.record.position_x;
                state.locals_f[1] = state.record.position_y;
            }
            state.phase = 2;
            let mut c = entry_call(PLAYER_ENTRY_TELEPORT, &[kind.style(), 0], &[state.locals_f[0], state.locals_f[1]]);
            c.ints[2] = 0;
            yield_at(state, 2, c)
        }
        2 => {
            let found = state.locals[0] != 0;
            // Found: velocity = 0 for every kind. Not found: the magic and demon conches set (0, 0.001), the potion 0.
            let (vx, vy) = if !found && kind != ConchKind::Potion { (0f32, 0.001f32) } else { (0f32, 0f32) };
            state.record.velocity_x = vx;
            state.record.velocity_y = vy;
            state.phase = 3;
            if ctx.input.net_mode == 2 {
                let failed = if found { 0 } else { 1 };
                return yield_at(state, 3, call_with(PLAYER_CALL_TELEPORT_NET, &[kind.style(), failed], &[state.locals_f[0], state.locals_f[1]]));
            }
            finish(state, done())
        }
        3 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// MagicConch (pristine 56889-56953): the landing point on the side away from the centre (or the other side), else the position.
fn magic_conch_search(g: &crate::tile_grid::Grid, input: &PlayerWorldInput, flags: teleport_search::WorldFlags, r: &PlayerRecord) -> Result<(bool, f32, f32), i32> {
    let flag = (r.position_x / 16f32) < ((input.max_tiles_x / 2) as f32);
    let num4 = if flag { 1 } else { -1 };
    let player = conch_player(r);
    let mut landing = teleport_search::request_magic_conch(g, input, flags, player, -num4, flag)?;
    if landing.is_none() {
        landing = teleport_search::request_magic_conch(g, input, flags, player, num4, !flag)?;
    }
    match landing {
        Some((lx, ly)) => {
            // landingPoint.ToWorldCoordinates(8f, 16f) - new Vector2(width / 2, height)
            let x = (lx as f32) * 16f32 + 8f32 - ((r.width / 2) as f32);
            let y = (ly as f32) * 16f32 + 16f32 - (r.height as f32);
            Ok((true, x, y))
        }
        None => Ok((false, 0f32, 0f32)),
    }
}

/// DemonConch (pristine 56974-57054): the search in six boxes (and two more on a coin toss), then the teleport.
fn demon_conch_search(g: &crate::tile_grid::Grid, input: &PlayerWorldInput, flags: teleport_search::WorldFlags, rng: &mut UnifiedRandom, r: &PlayerRecord) -> Result<(bool, f32, f32), i32> {
    let s = spot_settings(r, input, ConchKind::Demon);
    let mut num = input.max_tiles_x / 2;
    let num2 = 100;
    let num3 = num2 / 2;
    let start_y = (input.max_tiles_y - 200) + 20;
    let range_y = 80;
    let mut st = BoxSearch { can: false, v: (0f32, 0f32) };
    box_search(&mut st, g, input, flags, rng, &s, num - num3, num2, start_y, range_y)?;
    if !st.can {
        box_search(&mut st, g, input, flags, rng, &s, num - num2, num3, start_y, range_y)?;
    }
    if !st.can {
        box_search(&mut st, g, input, flags, rng, &s, num + num3, num3, start_y, range_y)?;
    }
    if !st.can {
        let flag = rng.next_range(0, 2).map_err(|_| PLAYER_ERR_RNG)? == 0;
        num = if flag { num2 * 3 } else { input.max_tiles_x - num2 * 3 };
        box_search(&mut st, g, input, flags, rng, &s, num - num3, num3, start_y, range_y)?;
        if !st.can {
            box_search(&mut st, g, input, flags, rng, &s, num - num2, num3, start_y, range_y)?;
        }
        if !st.can {
            box_search(&mut st, g, input, flags, rng, &s, num + num3, num3, start_y, range_y)?;
        }
        if !st.can {
            num = if flag { input.max_tiles_x - num2 * 3 } else { num2 * 3 };
            box_search(&mut st, g, input, flags, rng, &s, num - num3, num3, start_y, range_y)?;
            if !st.can {
                box_search(&mut st, g, input, flags, rng, &s, num - num2, num3, start_y, range_y)?;
            }
            if !st.can {
                box_search(&mut st, g, input, flags, rng, &s, num + num3, num3, start_y, range_y)?;
            }
        }
    }
    Ok((st.can, st.v.0, st.v.1))
}

/// The demon conch's running `canSpawn` and the last vector of its box searches.
struct BoxSearch {
    can: bool,
    v: (f32, f32),
}

/// One `CheckForGoodTeleportationSpot(ref canSpawn, ...)` of the demon conch's sequence: the flag and the vector are kept.
fn box_search(st: &mut BoxSearch, g: &crate::tile_grid::Grid, input: &PlayerWorldInput, flags: teleport_search::WorldFlags, rng: &mut UnifiedRandom, s: &teleport_search::SpotSettings, start_x: i32, range_x: i32, start_y: i32, range_y: i32) -> Result<(), i32> {
    let (c, x, y) = teleport_search::check_for_good_spot(g, input, flags, rng, s, st.can, start_x, range_x, start_y, range_y)?;
    st.can = c;
    st.v = (x, y);
    Ok(())
}

/// TeleportationPotion (pristine 57056-57095): one search over the world's width and the underworld.
fn potion_search(g: &crate::tile_grid::Grid, input: &PlayerWorldInput, flags: teleport_search::WorldFlags, rng: &mut UnifiedRandom, r: &PlayerRecord) -> Result<(bool, f32, f32), i32> {
    let s = spot_settings(r, input, ConchKind::Potion);
    let (can, x, y) = teleport_search::check_for_good_spot(g, input, flags, rng, &s, false, 100, input.max_tiles_x - 200, 100, input.max_tiles_y - 200)?;
    Ok((can, x, y))
}
