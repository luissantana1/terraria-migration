//! Plan 72 10b-8 part 5 (a) stop 2 (unit 61, entries 983..986): `UpdatePortableStoolUsage()` (pristine Player.cs 29447),
//! `TryPortalJumping()` (57549), `UpdatePetLight(int i)` (17425) and `UpdateMinionTarget()` (57817).
//!
//! State they use that the record carries since this stop (decision 2026-12-21, question 4): `portableStoolInfo` (has a stool, in
//! use, height boost, visual and map Y offsets) and the derived `isLockedToATile` (sitting or sleeping; the host packs it, the
//! native side never writes it); and the facts bit [`PLAYER_HELPER_HIDE_MISC_1`] for `hideMisc[1]`.
//!
//! * **UpdatePortableStoolUsage** native: the flag test, `CanFitSpace(HeightBoost)` (`Collision.IsClearSpotTest(position + (0,
//!   height - num) + velocity, 16, width, num, fallThrough, fall2)` on the native grid; a grid that is off fails the entry, which runs
//!   managed), `IsInUse = true`, then `ResizeHitbox` (the native entry as an entry CALL; the host repacks the facts after it).
//! * **TryPortalJumping** native guard (`!mount.Active && !dead && !isLockedToATile`); the portal system (`PortalHelper`) is the
//!   service [`PJ_SVC_PORTALS`].
//! * **UpdatePetLight** native: the local-player and `miscEquips[1]` (row 92) tests, `FindBuffIndex` (with the 27, 102, 101
//!   fallbacks), the `Utils.SelectRandom(Main.rand, 27, 102, 101)` draw (`Next(3)`), `AddBuff(num, 3600)` and the use sound
//!   (unit 60's presentation 260020). `Main.vanityPet` / `lightPet` and `Main.runningCollectorsEdition` are the service
//!   [`PL_SVC_FILTER`].
//! * **UpdateMinionTarget** native: the local-player test, the rest point's 1000 distance, the attack target's validity
//!   (service [`MT_SVC_TARGET`]: `CanBeChasedBy(this)` and the hitbox distance 3000, NPC state the pump reads through the
//!   host) and the stardust guardian's dust (presentation [`MT_PRESENT_STARDUST`]).

use super::buffs;
use super::u14_gate::item_rec;
use super::u60_quick::QB_PRESENT_SOUND;
use super::*;

pub const PL_SVC_FILTER: i32 = player_unit_id(PLAYER_UNIT_MISC, 140);
pub const PJ_SVC_PORTALS: i32 = player_unit_id(PLAYER_UNIT_MISC, 150);
pub const MT_SVC_TARGET: i32 = player_unit_id(PLAYER_UNIT_MISC, 160);
pub const MT_PRESENT_STARDUST: i32 = player_unit_id(PLAYER_UNIT_MISC, 25);

const P_RESIZE: u16 = 1;
const P_FILTER: u16 = 2;
const P_ADD: u16 = 3;
const P_SOUND: u16 = 4;
const P_PORTALS: u16 = 5;
const P_TARGET: u16 = 6;
const P_DUST: u16 = 7;
const P_BLACKLIST: u16 = 8;
const P_KILL: u16 = 9;

pub fn admits(entry: i32) -> bool {
    matches!(entry, PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE | PLAYER_ENTRY_TRY_PORTAL_JUMPING | PLAYER_ENTRY_UPDATE_PET_LIGHT | PLAYER_ENTRY_UPDATE_MINION_TARGET | PLAYER_ENTRY_UPDATE_PET | PLAYER_ENTRY_REMOVE_ALL_GRAPPLING_HOOKS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.args.kind as i32, state.phase, host) {
        (PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE, 0, None) => stool(state, ctx),
        (PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE, P_RESIZE, Some(_)) => finish(state, done()),
        (PLAYER_ENTRY_TRY_PORTAL_JUMPING, 0, None) => {
            if !state.facts.mount_active() && state.record.dead == 0 && state.record.is_locked_to_a_tile == 0 {
                return yield_at(state, P_PORTALS, service(PJ_SVC_PORTALS));
            }
            finish(state, done())
        }
        (PLAYER_ENTRY_TRY_PORTAL_JUMPING, P_PORTALS, Some(_)) => finish(state, done()),
        (PLAYER_ENTRY_UPDATE_PET_LIGHT, _, _) => pet_light(state, host, ctx, rng),
        (PLAYER_ENTRY_UPDATE_MINION_TARGET, _, _) => minion_target(state, host, ctx),
        (PLAYER_ENTRY_UPDATE_PET, _, _) => update_pet(state, host, ctx),
        (PLAYER_ENTRY_REMOVE_ALL_GRAPPLING_HOOKS, _, _) => remove_hooks(state, host, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `UpdatePortableStoolUsage()` (pristine 29447).
fn stool(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let mut flag = r.portable_stool_has_a_stool != 0
        && r.control_up != 0
        && r.grav_control == 0
        && !state.facts.mount_active()
        && r.velocity_x == 0.0
        && r.velocity_y == 0.0
        && r.pulley == 0
        && r.grappling_at(0) == -1;
    if flag {
        flag = can_fit_space(r, ctx.input, r.portable_stool_height_boost)?;
    }
    if flag {
        state.record.portable_stool_is_in_use = 1;
        return yield_at(state, P_RESIZE, OutWriter::call_entry(PLAYER_ENTRY_RESIZE_HITBOX).build()?);
    }
    finish(state, done())
}

/// `CanFitSpace(heightBoost)` (pristine 4217): `num = 42 + heightBoost`, the clear-spot test of the box under the feet.
pub fn can_fit_space(r: &PlayerRecord, input: &PlayerWorldInput, height_boost: i32) -> Result<bool, i32> {
    let num = 42 + height_boost;
    let x = r.position_x + 0.0 + r.velocity_x;
    let y = r.position_y + (r.height - num) as f32 + r.velocity_y;
    let mut result = 0;
    let mut out = crate::tile_grid::TrsCollisionState::default();
    let status = crate::tile_grid::trs_is_clear_spot(x, y, 16.0, r.width, num, 1, 1, 1, 1, 0, input.max_tiles_x, input.max_tiles_y, crate::tile_grid::TrsCollisionState::default(), &mut result, &mut out);
    if status != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    Ok(result != 0)
}

/// `UpdatePetLight(i)` (pristine 17425). Args: ints[0] = i.
fn pet_light(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    const ROW: i32 = PLAYER_ITEM_ROW_MISC_EQUIP + 1;
    match (state.phase, host) {
        (0, None) => {
            let i = state.args.ints[0];
            let s = item_rec(ctx, ROW)?;
            if i != ctx.input.my_player || s.buff_type < 1 || s.stack < 1 {
                return finish(state, done());
            }
            let mut c = service(PL_SVC_FILTER);
            c.ints[1] = s.buff_type;
            c.ints[2] = s.type_;
            yield_at(state, P_FILTER, c)
        }
        (P_FILTER, Some(h)) => {
            // Bits: 1 neither a vanity nor a light pet, 2 the collector's-edition item test.
            let bits = h.int_value;
            if bits & 1 != 0 || state.facts.helper(PLAYER_HELPER_HIDE_MISC_1) || bits & 2 != 0 {
                return finish(state, done());
            }
            let s = item_rec(ctx, ROW)?;
            let mut num = s.buff_type;
            let mut num2 = buffs::find_buff_index(&state.record, num)?;
            if num == 27 && num2 == -1 {
                num2 = buffs::find_buff_index(&state.record, 102)?;
            }
            if num == 27 && num2 == -1 {
                num2 = buffs::find_buff_index(&state.record, 101)?;
            }
            if num2 == -1 {
                if num == 27 {
                    num = [27, 102, 101][rng.next_max(3).map_err(|_| PLAYER_ERR_RNG)? as usize];
                }
                if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, num, 3600, false)? {
                    return yield_at(state, P_ADD, c);
                }
                return pet_sound(state, ctx);
            }
            finish(state, done())
        }
        (P_ADD, Some(_)) => pet_sound(state, ctx),
        (P_SOUND, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn pet_sound(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut c = presentation(QB_PRESENT_SOUND);
    c.ints[1] = item_rec(ctx, PLAYER_ITEM_ROW_MISC_EQUIP + 1)?.type_;
    yield_at(state, P_SOUND, c)
}

/// `UpdatePet(int i)` (pristine 17412): `miscEquips[0]` (row 91), the filter service (bits 1 neither a vanity nor a light pet, 2 the collector's
/// edition item test, 4 `hideMisc[0]`), `FindBuffIndex(num) == -1`, `AddBuff(num, 3600)` and the use sound.
fn update_pet(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    const ROW: i32 = PLAYER_ITEM_ROW_MISC_EQUIP;
    match (state.phase, host) {
        (0, None) => {
            let i = state.args.ints[0];
            let s = item_rec(ctx, ROW)?;
            if i != ctx.input.my_player || s.buff_type < 1 || s.stack < 1 {
                return finish(state, done());
            }
            let mut c = service(super::u63_small::S63_PET_FILTER);
            c.ints[1] = s.buff_type;
            c.ints[2] = s.type_;
            yield_at(state, P_FILTER, c)
        }
        (P_FILTER, Some(h)) => {
            if h.int_value != 0 {
                return finish(state, done());
            }
            let num = item_rec(ctx, ROW)?.buff_type;
            if buffs::find_buff_index(&state.record, num)? == -1 {
                if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, num, 3600, false)? {
                    return yield_at(state, P_ADD, c);
                }
                return pet_sound_row(state, ctx, ROW);
            }
            finish(state, done())
        }
        (P_ADD, Some(_)) => pet_sound_row(state, ctx, ROW),
        (P_SOUND, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn pet_sound_row(state: &mut PlayerState, ctx: &PlayerContext, row: i32) -> Result<PlayerCommand, i32> {
    let mut c = presentation(QB_PRESENT_SOUND);
    c.ints[1] = item_rec(ctx, row)?.type_;
    yield_at(state, P_SOUND, c)
}

/// `RemoveAllGrapplingHooks()` (pristine 33893): `ClearGrapplingBlacklist()` (a host set: service), `grappling[0] = -1`, `grapCount = 0`, then
/// `Kill()` of every active projectile of this owner with `aiStyle == 7` in index order (the projectile CALL).
fn remove_hooks(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => yield_at(state, P_BLACKLIST, service(super::u63_small::S63_CLEAR_BLACKLIST)),
        (P_BLACKLIST, Some(_)) => {
            state.record.grappling[0] = -1;
            state.record.grap_count = 0;
            state.locals[0] = 0;
            hook_scan(state, ctx)
        }
        (P_KILL, Some(_)) => {
            state.locals[0] += 1;
            hook_scan(state, ctx)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn hook_scan(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let owner = state.record.who_am_i as i32;
    let mut j = state.locals[0];
    while j < 1000 {
        let row = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if row.active != 0 && { row.owner } == owner && { row.ai_style } == 7 {
            state.locals[0] = j;
            return yield_at(state, P_KILL, OutWriter::call(PLAYER_CALL_PROJECTILE_KILL).int(j).build()?);
        }
        j += 1;
    }
    finish(state, done())
}

/// `UpdateMinionTarget()` (pristine 57817).
fn minion_target(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if state.record.who_am_i != ctx.input.my_player {
                return finish(state, done());
            }
            let r = &mut state.record;
            let (cx, cy) = (r.position_x + (r.width / 2) as f32, r.position_y + (r.height / 2) as f32);
            let (dx, dy) = (cx - r.minion_rest_target_point_x, cy - r.minion_rest_target_point_y);
            if ((dx * dx + dy * dy) as f64).sqrt() as f32 > 1000.0 {
                r.minion_rest_target_point_x = 0.0;
                r.minion_rest_target_point_y = 0.0;
            }
            let target = r.minion_attack_target_npc;
            if target != -1 {
                let mut c = service(MT_SVC_TARGET);
                c.ints[1] = target;
                return yield_at(state, P_TARGET, c);
            }
            stardust(state)
        }
        (P_TARGET, Some(h)) => {
            if h.bool_value == 0 && h.int_value == 0 {
                state.record.minion_attack_target_npc = -1;
            }
            stardust(state)
        }
        (P_DUST, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn stardust(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let has_rest = r.minion_rest_target_point_x != 0.0 || r.minion_rest_target_point_y != 0.0;
    if r.stardust_guardian != 0 && has_rest {
        return yield_at(state, P_DUST, presentation(MT_PRESENT_STARDUST));
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_record::ItemRecord;

    fn run(entry: i32, rec: PlayerRecord, facts: PlayerFacts, my: i32, ints0: i32, rows: &[PlayerItemRow], mut answer: impl FnMut(u16, i32) -> PlayerHostResult) -> (Vec<(u16, i32)>, PlayerState) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        // The world size is the installed grid's when a test installed one.
        let (mx, my_) = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|g| (g.width as i32, g.height as i32)).unwrap_or((8400, 2400));
        let input = PlayerWorldInput { my_player: my, max_tiles_x: mx, max_tiles_y: my_, ..Default::default() };
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = rows.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry, record: rec, facts, ..PlayerState::default() };
        state.args = PlayerCommand { kind: entry as u16, ints: [ints0, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let (mut out, mut host) = (Vec::new(), None);
        for _ in 0..20 {
            let c = match advance(&mut state, host.as_ref(), &ctx, &mut rng) {
                Ok(c) => c,
                // The buff table is pushed by the host: a run that reaches `AddBuff` ends there in a unit test.
                Err(PLAYER_ERR_TABLE) if !out.is_empty() => return (out, state),
                Err(e) => panic!("step {e} after {out:?}"),
            };
            if c.kind == PLAYER_CMD_DONE {
                return (out, state);
            }
            out.push((c.kind, c.ints[0]));
            host = Some(answer(c.kind, c.ints[0]));
        }
        panic!("no DONE {out:?}");
    }

    fn rows_with_pet(buff: i32, stack: i32, ty: i32) -> Vec<PlayerItemRow> {
        let mut rows = crate::player::tests::item_table();
        for k in 59..PLAYER_ITEM_ROWS {
            rows[k].record = ItemRecord::new_item();
            rows[k].present = 1;
        }
        rows[92].record.buff_type = buff;
        rows[92].record.stack = stack;
        rows[92].record.type_ = ty;
        rows
    }

    #[test]
    fn the_stool_needs_its_flag_and_stillness_and_the_entries_are_admitted() {
        assert!(admits(PLAYER_ENTRY_UPDATE_PET_LIGHT) && admits(PLAYER_ENTRY_UPDATE_MINION_TARGET) && player_admitted(PLAYER_ENTRY_TRY_PORTAL_JUMPING));
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_PET_LIGHT), PLAYER_ITEM_ROWS);
        let rec = PlayerRecord { portable_stool_has_a_stool: 1, control_up: 1, velocity_x: 1.0, grappling: [-1; 20], ..PlayerRecord::default() };
        let (cmds, state) = run(PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE, rec, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default());
        assert!(cmds.is_empty(), "moving: the stool stays off");
        assert_eq!({ state.record.portable_stool_is_in_use }, 0);
        let rec = PlayerRecord { pulley: 1, ..rec };
        assert!(run(PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE, rec, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default()).0.is_empty());
    }

    #[test]
    fn portal_jumping_asks_the_portal_system_only_for_a_free_walker() {
        let rec = PlayerRecord::default();
        let (cmds, _) = run(PLAYER_ENTRY_TRY_PORTAL_JUMPING, rec, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default());
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, PJ_SVC_PORTALS)]);
        for blocked in [PlayerRecord { dead: 1, ..rec }, PlayerRecord { is_locked_to_a_tile: 1, ..rec }] {
            assert!(run(PLAYER_ENTRY_TRY_PORTAL_JUMPING, blocked, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default()).0.is_empty());
        }
        let mounted = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, ..PlayerFacts::default() };
        assert!(run(PLAYER_ENTRY_TRY_PORTAL_JUMPING, rec, mounted, 0, 0, &[], |_, _| PlayerHostResult::default()).0.is_empty());
    }

    #[test]
    fn pet_light_needs_the_local_player_a_pet_item_and_no_hidden_slot() {
        let rows = rows_with_pet(40, 1, 1927);
        // Another player's slot: nothing.
        assert!(run(PLAYER_ENTRY_UPDATE_PET_LIGHT, PlayerRecord::default(), PlayerFacts::default(), 0, 1, &rows, |_, _| PlayerHostResult::default()).0.is_empty());
        // The local player: the filter service; "not a pet" ends it.
        let mut not_pet = PlayerHostResult::default();
        not_pet.int_value = 1;
        let (cmds, _) = run(PLAYER_ENTRY_UPDATE_PET_LIGHT, PlayerRecord::default(), PlayerFacts::default(), 0, 0, &rows, |_, _| not_pet);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, PL_SVC_FILTER)]);
        // A pet, the slot visible and no such buff yet: AddBuff (the host-pushed table is absent here, the run stops at it).
        let (cmds, _) = run(PLAYER_ENTRY_UPDATE_PET_LIGHT, PlayerRecord::default(), PlayerFacts::default(), 0, 0, &rows, |_, _| PlayerHostResult::default());
        assert_eq!(cmds[0], (PLAYER_CMD_SERVICE, PL_SVC_FILTER));
        // The slot hidden: nothing after the filter.
        let hidden = PlayerFacts { helper_flags: PLAYER_HELPER_HIDE_MISC_1, ..PlayerFacts::default() };
        assert_eq!(run(PLAYER_ENTRY_UPDATE_PET_LIGHT, PlayerRecord::default(), hidden, 0, 0, &rows, |_, _| PlayerHostResult::default()).0.len(), 1);
        // The buff already running: nothing after the filter.
        let (mut types, mut times) = ({ PlayerRecord::default().buff_type }, { PlayerRecord::default().buff_time });
        types[2] = 40;
        times[2] = 100;
        let rec = PlayerRecord { buff_type: types, buff_time: times, ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_UPDATE_PET_LIGHT, rec, PlayerFacts::default(), 0, 0, &rows, |_, _| PlayerHostResult::default()).0.len(), 1);
    }

    #[test]
    fn minion_target_resets_a_far_rest_point_and_a_dead_target_and_draws_the_stardust() {
        let rec = PlayerRecord { who_am_i: 0, width: 20, height: 42, minion_rest_target_point_x: 5000.0, minion_rest_target_point_y: 0.0, minion_attack_target_npc: 7, stardust_guardian: 1, ..PlayerRecord::default() };
        let (cmds, state) = run(PLAYER_ENTRY_UPDATE_MINION_TARGET, rec, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default());
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, MT_SVC_TARGET)]);
        assert_eq!(({ state.record.minion_rest_target_point_x }, { state.record.minion_attack_target_npc }), (0.0, -1));
        // A near rest point and a valid target: the stardust guardian's dust.
        let rec = PlayerRecord { minion_rest_target_point_x: 10.0, ..rec };
        let (cmds, state) = run(PLAYER_ENTRY_UPDATE_MINION_TARGET, rec, PlayerFacts::default(), 0, 0, &[], |k, _| {
            let mut h = PlayerHostResult::default();
            h.bool_value = (k == PLAYER_CMD_SERVICE) as u8;
            h
        });
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, MT_SVC_TARGET), (PLAYER_CMD_PRESENTATION, MT_PRESENT_STARDUST)]);
        assert_eq!({ state.record.minion_attack_target_npc }, 7);
        // Another player's slot: nothing.
        assert!(run(PLAYER_ENTRY_UPDATE_MINION_TARGET, rec, PlayerFacts::default(), 3, 0, &[], |_, _| PlayerHostResult::default()).0.is_empty());
    }

    /// Installs a `w` x `h` native grid (type 0 solid) and holds the shared grid lock until the guard drops.
    fn install(w: i32, h: i32, f: impl Fn(usize, usize) -> crate::tile_grid::TileRecord) -> std::sync::MutexGuard<'static, ()> {
        use crate::tile_grid::TileRecord;
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        let mut solid = [0u8; 1024];
        solid[1] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
        let zero_i8 = [0i8; 1024];
        let zero_i32 = [0i32; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_collision_completion_rules(zero_i8.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero_i32.as_ptr(), zero.as_ptr(), 1024), 0);
        for x in 0..w as usize {
            for y in 0..h as usize {
                unsafe { *tiles.add(x * h as usize + y) = f(x, y) }
            }
        }
        guard
    }

    #[test]
    fn the_stool_goes_into_use_when_the_space_is_clear_and_asks_for_the_hitbox_resize() {
        use crate::tile_grid::TileRecord;
        let rec = PlayerRecord { portable_stool_has_a_stool: 1, portable_stool_height_boost: 26, control_up: 1, grappling: [-1; 20], position_x: 200.0, position_y: 200.0, width: 20, height: 42, ..PlayerRecord::default() };
        // Clear air: IsInUse and the ResizeHitbox entry CALL.
        let g = install(40, 40, |_, _| TileRecord { present: 1, ..Default::default() });
        let (cmds, state) = run(PLAYER_ENTRY_UPDATE_PORTABLE_STOOL_USAGE, rec, PlayerFacts::default(), 0, 0, &[], |_, _| PlayerHostResult::default());
        assert_eq!(cmds, vec![(PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_RESIZE_HITBOX)]);
        assert_eq!({ state.record.portable_stool_is_in_use }, 1);
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
        drop(g);
    }

    #[test]
    fn update_pet_asks_the_filter_then_adds_the_buff_and_only_for_the_local_player() {
        assert!(admits(PLAYER_ENTRY_UPDATE_PET) && admits(PLAYER_ENTRY_REMOVE_ALL_GRAPPLING_HOOKS) && player_admitted(PLAYER_ENTRY_UPDATE_PET));
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_PET), PLAYER_ITEM_ROWS);
        let mut rows = rows_with_pet(0, 0, 0);
        rows[91].record.buff_type = 8;
        rows[91].record.stack = 1;
        rows[91].record.type_ = 603;
        // Another player's slot: nothing.
        let (cmds, _) = run(PLAYER_ENTRY_UPDATE_PET, PlayerRecord::default(), PlayerFacts::default(), 1, 0, &rows, |_, _| PlayerHostResult::default());
        assert!(cmds.is_empty());
        // The local player: the filter, refused (bits 4: hidden) -> done.
        let refuse = |_: u16, _: i32| PlayerHostResult { int_value: 4, ..PlayerHostResult::default() };
        let (cmds, _) = run(PLAYER_ENTRY_UPDATE_PET, PlayerRecord::default(), PlayerFacts::default(), 0, 0, &rows, refuse);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, super::super::u63_small::S63_PET_FILTER)]);
        // Accepted: the filter, then AddBuff (the unit test has no buff table: the run ends at the table error).
        let (cmds, _) = run(PLAYER_ENTRY_UPDATE_PET, PlayerRecord::default(), PlayerFacts::default(), 0, 0, &rows, |_, _| PlayerHostResult::default());
        assert_eq!(cmds[0], (PLAYER_CMD_SERVICE, super::super::u63_small::S63_PET_FILTER));
        // No pet item (no buff): nothing.
        rows[91].record.buff_type = 0;
        assert!(run(PLAYER_ENTRY_UPDATE_PET, PlayerRecord::default(), PlayerFacts::default(), 0, 0, &rows, |_, _| PlayerHostResult::default()).0.is_empty());
    }

    #[test]
    fn remove_all_grappling_hooks_clears_the_blacklist_then_kills_its_owners_hooks_in_order() {
        let mut js = vec![PlayerProjectilePeer::default(); 1000];
        for (k, (owner, style, active)) in [(3usize, (0, 7, 1)), (5, (1, 7, 1)), (9, (0, 7, 1)), (12, (0, 6, 1)), (20, (0, 7, 0))] {
            js[k] = PlayerProjectilePeer { active, owner, ai_style: style, index: k as i32, ..PlayerProjectilePeer::default() };
        }
        let (ps, ns, _) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let rec = PlayerRecord { who_am_i: 0, grap_count: 2, grappling: [4; 20], ..PlayerRecord::default() };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry: PLAYER_ENTRY_REMOVE_ALL_GRAPPLING_HOOKS, record: rec, ..PlayerState::default() };
        state.args = PlayerCommand { kind: PLAYER_ENTRY_REMOVE_ALL_GRAPPLING_HOOKS as u16, ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let (mut seen, mut host) = (Vec::new(), None);
        for _ in 0..12 {
            let c = advance(&mut state, host.as_ref(), &ctx, &mut rng).unwrap();
            if c.kind == PLAYER_CMD_DONE {
                break;
            }
            seen.push((c.kind, c.ints[0], c.ints[1]));
            host = Some(PlayerHostResult::default());
        }
        assert_eq!(seen, vec![(PLAYER_CMD_SERVICE, super::super::u63_small::S63_CLEAR_BLACKLIST, 0), (PLAYER_CMD_CALL, PLAYER_CALL_PROJECTILE_KILL, 3), (PLAYER_CMD_CALL, PLAYER_CALL_PROJECTILE_KILL, 9)]);
        assert_eq!(({ state.record.grap_count }, { state.record.grappling }[0]), (0, -1));
    }
}
