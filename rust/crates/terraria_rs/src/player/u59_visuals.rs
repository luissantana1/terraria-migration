//! Plan 72 10b-8 part 3 (unit 59, entries 944..953): the player's presentation methods and two small state methods.
//!
//! * `ResetVisibleAccessories` (31425) and `UpdateSocialShadow` (16697) are native state: field writes and the social shadow's
//!   three-step history (the record carries `shadowPos`, `shadowRotation`, `shadowOrigin` and `shadowDirection` since this part).
//! * `RocketBootVisuals` (29584), `WingAirVisuals` (31049), `UpdateArmorLights` (31448), `Yoraiz0rEye` (12534),
//!   `UpdateHairDyeDust` (24458), `UpdateParticles` (28805), `DoDeadCellsBeheadedParticles` (24489) and
//!   `UpdateAdvancedShadows` (4313) only show or play something: the method's own early-outs are native (they read the record,
//!   the facts and the world flags), and what is left is one presentation of this unit (id `player_unit_id(59, n)`), whose
//!   body is the pristine code verbatim in `PlayerUnit59Visuals.cs`, `Main.rand` draws included, so the draws keep pristine's
//!   order against `Dust.NewDust`'s. `UpdateAdvancedShadows` keeps its ring of 60 `AdvancedPlayerShadow`s in the managed object
//!   (a presentation structure the client rebuilds later).
//! * `DoubleJumpVisuals` (22070) is not an entry: its branch choice and its one state write (`sandStorm`) are inline in the
//!   `Update` body (u3_body_c.rs, `double_jump_visuals_write`) and its dust is the deferred CALL 863 (found already native).
//!
//! No `Main.rand` draw is native in this unit. Entries take no arguments and return nothing.

use super::*;

pub const PV_ROCKET_BOOTS: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 0);
pub const PV_WING_AIR: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 1);
pub const PV_ARMOR_LIGHTS: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 2);
pub const PV_YORAIZ0R_EYE: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 3);
pub const PV_HAIR_DYE_DUST: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 4);
pub const PV_PARTICLES: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 5);
pub const PV_ADVANCED_SHADOWS: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 6);
pub const PV_DEAD_CELLS: i32 = player_unit_id(PLAYER_UNIT_VISUALS, 7);

pub fn admits(entry: i32) -> bool {
    (PLAYER_ENTRY_ROCKET_BOOT_VISUALS..=PLAYER_ENTRY_RESET_VISIBLE_ACCESSORIES).contains(&entry)
}

/// `Main.netMode != 2 && !Main.gamePaused && !dead && !ghost && !stoned && !frozen` (the shared guard of the two dust methods).
fn client_alive(r: &PlayerRecord, input: &PlayerWorldInput) -> bool {
    input.net_mode != 2 && input.world_flags & PLAYER_WORLD_GAME_PAUSED == 0 && r.dead == 0 && r.ghost == 0 && r.stoned == 0 && r.frozen == 0
}

/// The presentation an entry plays, or `None` when the method returns early.
pub fn plan(entry: i32, r: &PlayerRecord, f: &PlayerFacts, input: &PlayerWorldInput) -> Option<i32> {
    match entry {
        PLAYER_ENTRY_ROCKET_BOOT_VISUALS => (r.vanity_rocket_boots != 0).then_some(PV_ROCKET_BOOTS),
        // Every branch of WingAirVisuals tests `wings`; wings 0 matches none of them.
        PLAYER_ENTRY_WING_AIR_VISUALS => (r.wings != 0).then_some(PV_WING_AIR),
        PLAYER_ENTRY_UPDATE_ARMOR_LIGHTS => (r.vortex_stealth_active == 0).then_some(PV_ARMOR_LIGHTS),
        PLAYER_ENTRY_YORAIZ0R_EYE => Some(PV_YORAIZ0R_EYE),
        // `hairDye == TeamDyeShaderIndex` is a runtime shader id: tested in the presentation, after the draws' guard.
        PLAYER_ENTRY_UPDATE_HAIR_DYE_DUST => client_alive(r, input).then_some(PV_HAIR_DYE_DUST),
        PLAYER_ENTRY_UPDATE_PARTICLES => (r.velocity_x != 0.0 || r.velocity_y != 0.0).then_some(PV_PARTICLES),
        PLAYER_ENTRY_UPDATE_ADVANCED_SHADOWS => Some(PV_ADVANCED_SHADOWS),
        PLAYER_ENTRY_DEAD_CELLS_BEHEADED => {
            let hidden_mount = f.mount_active() && f.mount_type >= 0 && crate::content_sets::mount::PLAYER_IS_HIDDEN.get(f.mount_type) != 0;
            (client_alive(r, input) && r.head == 282 && !f.helper(PLAYER_HELPER_SITTING) && !f.helper(PLAYER_HELPER_SLEEPING) && !hidden_mount).then_some(PV_DEAD_CELLS)
        }
        _ => None,
    }
}

/// Plan 72 10b-8 part 5 (piece c): an Update body runs a visual entry's plan inline and yields its presentation itself,
/// instead of CALLing the wrapper that runs the entry (two host hops fewer per call). The inputs are the ones the entry
/// reads at this point: the record and facts the body holds (the host's values from its last answer; no host code ran
/// since), and the world input. `None` when the entry would return early; the body then goes on at its next phase, as it
/// does after the entry's DONE. The entries stay admitted for the managed callers.
pub fn inline_presentation(entry: i32, r: &PlayerRecord, f: &PlayerFacts, input: &PlayerWorldInput) -> Option<PlayerCommand> {
    plan(entry, r, f, input).map(presentation)
}

/// `ResetVisibleAccessories()` (31425).
pub fn reset_visible_accessories(r: &mut PlayerRecord) {
    r.handon = -1;
    r.handoff = -1;
    r.back = -1;
    r.front = -1;
    r.shoe = -1;
    r.waist = -1;
    r.shield = -1;
    r.neck = -1;
    r.face = -1;
    r.balloon = -1;
    r.backpack = -1;
    r.tail = -1;
    r.face_head = -1;
    r.face_flower = -1;
    r.face_mask = -1;
    r.balloon_front = -1;
    r.beard = -1;
    r.coat = -1;
    r.voice_override = 0;
}

/// `UpdateSocialShadow()` (16697).
pub fn update_social_shadow(r: &mut PlayerRecord) {
    let mut dir = r.shadow_direction;
    for k in (1..=2).rev() {
        dir[k] = dir[k - 1];
    }
    dir[0] = r.direction;
    r.shadow_direction = dir;
    r.shadow_count += 1;
    let count = r.shadow_count;
    let (mut px, mut py, mut rot, mut ox, mut oy) = (r.shadow_pos_x, r.shadow_pos_y, r.shadow_rotation, r.shadow_origin_x, r.shadow_origin_y);
    if count == 1 {
        px[2] = px[1];
        py[2] = py[1];
        rot[2] = rot[1];
        ox[2] = ox[1];
        oy[2] = oy[1];
    } else if count == 2 {
        px[1] = px[0];
        py[1] = py[0];
        rot[1] = rot[0];
        ox[1] = ox[0];
        oy[1] = oy[0];
    } else if count >= 3 {
        r.shadow_count = 0;
        px[0] = r.position_x;
        py[0] = r.position_y + r.gfx_off_y;
        rot[0] = r.full_rotation;
        ox[0] = r.full_rotation_origin_x;
        oy[0] = r.full_rotation_origin_y;
    }
    r.shadow_pos_x = px;
    r.shadow_pos_y = py;
    r.shadow_rotation = rot;
    r.shadow_origin_x = ox;
    r.shadow_origin_y = oy;
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let entry = state.args.kind as i32;
    match (state.phase, host) {
        (0, None) => {
            match entry {
                PLAYER_ENTRY_RESET_VISIBLE_ACCESSORIES => {
                    reset_visible_accessories(&mut state.record);
                    return finish(state, done());
                }
                PLAYER_ENTRY_UPDATE_SOCIAL_SHADOW => {
                    update_social_shadow(&mut state.record);
                    return finish(state, done());
                }
                _ => {}
            }
            match plan(entry, &state.record, &state.facts, ctx.input) {
                Some(id) => yield_at(state, 1, presentation(id)),
                None => finish(state, done()),
            }
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_presentation_is_the_entry_plan() {
        let f = PlayerFacts::default();
        let input = PlayerWorldInput::default();
        let mut r = PlayerRecord::default();
        // Wings decide WingAirVisuals; no wings, no presentation (the entry's own early-out).
        assert_eq!(inline_presentation(PLAYER_ENTRY_WING_AIR_VISUALS, &r, &f, &input), None);
        r.wings = 4;
        assert_eq!(inline_presentation(PLAYER_ENTRY_WING_AIR_VISUALS, &r, &f, &input), Some(presentation(PV_WING_AIR)));
        // Rocket boots need the vanity item; the armour lights need the vortex stealth to be off.
        r.vanity_rocket_boots = 0;
        assert_eq!(inline_presentation(PLAYER_ENTRY_ROCKET_BOOT_VISUALS, &r, &f, &input), None);
        r.vanity_rocket_boots = 1;
        assert_eq!(inline_presentation(PLAYER_ENTRY_ROCKET_BOOT_VISUALS, &r, &f, &input), Some(presentation(PV_ROCKET_BOOTS)));
        r.vortex_stealth_active = 1;
        assert_eq!(inline_presentation(PLAYER_ENTRY_UPDATE_ARMOR_LIGHTS, &r, &f, &input), None);
        // The inline form and the entry's own plan agree for every visual entry.
        for entry in PLAYER_ENTRY_ROCKET_BOOT_VISUALS..=PLAYER_ENTRY_RESET_VISIBLE_ACCESSORIES {
            assert_eq!(inline_presentation(entry, &r, &f, &input), plan(entry, &r, &f, &input).map(presentation));
        }
    }


    fn run(entry: i32, r: PlayerRecord, f: PlayerFacts, input: PlayerWorldInput) -> (Vec<i32>, PlayerRecord) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry, record: r, facts: f, ..PlayerState::default() };
        state.args = PlayerCommand { kind: entry as u16, ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let mut ids = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..6 {
            let c = advance(&mut state, host.as_ref(), &ctx, &mut rng).expect("step");
            if c.kind == PLAYER_CMD_DONE {
                return (ids, state.record);
            }
            ids.push(c.ints[0]);
            host = Some(PlayerHostResult::default());
        }
        panic!("no DONE");
    }

    #[test]
    fn early_outs_play_nothing_and_the_rest_one_presentation() {
        let (ids, _) = run(PLAYER_ENTRY_ROCKET_BOOT_VISUALS, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert!(ids.is_empty());
        let r = PlayerRecord { vanity_rocket_boots: 2, ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_ROCKET_BOOT_VISUALS, r, PlayerFacts::default(), PlayerWorldInput::default()).0, vec![PV_ROCKET_BOOTS]);
        let r = PlayerRecord { wings: 6, ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_WING_AIR_VISUALS, r, PlayerFacts::default(), PlayerWorldInput::default()).0, vec![PV_WING_AIR]);
        let r = PlayerRecord { vortex_stealth_active: 1, ..PlayerRecord::default() };
        assert!(run(PLAYER_ENTRY_UPDATE_ARMOR_LIGHTS, r, PlayerFacts::default(), PlayerWorldInput::default()).0.is_empty());
        assert_eq!(run(PLAYER_ENTRY_UPDATE_PARTICLES, PlayerRecord { velocity_x: 1.0, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput::default()).0, vec![PV_PARTICLES]);
        assert!(run(PLAYER_ENTRY_UPDATE_PARTICLES, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default()).0.is_empty());
        assert_eq!(run(PLAYER_ENTRY_YORAIZ0R_EYE, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default()).0, vec![PV_YORAIZ0R_EYE]);
        assert_eq!(run(PLAYER_ENTRY_UPDATE_ADVANCED_SHADOWS, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default()).0, vec![PV_ADVANCED_SHADOWS]);
    }

    #[test]
    fn dust_methods_skip_on_a_dedicated_server_and_when_dead() {
        let alive = PlayerWorldInput::default();
        assert_eq!(run(PLAYER_ENTRY_UPDATE_HAIR_DYE_DUST, PlayerRecord::default(), PlayerFacts::default(), alive).0, vec![PV_HAIR_DYE_DUST]);
        let server = PlayerWorldInput { net_mode: 2, ..PlayerWorldInput::default() };
        assert!(run(PLAYER_ENTRY_UPDATE_HAIR_DYE_DUST, PlayerRecord::default(), PlayerFacts::default(), server).0.is_empty());
        let dead = PlayerRecord { dead: 1, ..PlayerRecord::default() };
        assert!(run(PLAYER_ENTRY_UPDATE_HAIR_DYE_DUST, dead, PlayerFacts::default(), alive).0.is_empty());
        let beheaded = PlayerRecord { head: 282, ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_DEAD_CELLS_BEHEADED, beheaded, PlayerFacts::default(), alive).0, vec![PV_DEAD_CELLS]);
        let sitting = PlayerFacts { helper_flags: PLAYER_HELPER_SITTING, ..PlayerFacts::default() };
        assert!(run(PLAYER_ENTRY_DEAD_CELLS_BEHEADED, beheaded, sitting, alive).0.is_empty());
        let hidden = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 52, ..PlayerFacts::default() };
        assert!(run(PLAYER_ENTRY_DEAD_CELLS_BEHEADED, beheaded, hidden, alive).0.is_empty());
    }

    #[test]
    fn reset_visible_accessories_clears_every_slot() {
        let r = PlayerRecord { handon: 3, back: 4, face: 5, coat: 2, voice_override: 7, shield: 1, beard: 2, ..PlayerRecord::default() };
        let (_, r) = run(PLAYER_ENTRY_RESET_VISIBLE_ACCESSORIES, r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(({ r.handon }, { r.back }, { r.face }, { r.coat }, { r.voice_override }, { r.shield }, { r.beard }, { r.balloon_front }), (-1, -1, -1, -1, 0, -1, -1, -1));
    }

    #[test]
    fn the_social_shadow_shifts_its_history_every_third_tick() {
        let mut r = PlayerRecord { direction: 1, position_x: 10.0, position_y: 20.0, gfx_off_y: 2.0, full_rotation: 0.5, ..PlayerRecord::default() };
        let mut x = r.shadow_pos_x;
        x[1] = 7.0;
        r.shadow_pos_x = x;
        update_social_shadow(&mut r);
        assert_eq!(({ r.shadow_count }, { r.shadow_pos_x }[2], { r.shadow_direction }[0]), (1, 7.0, 1));
        update_social_shadow(&mut r);
        update_social_shadow(&mut r);
        // The third tick stores the position (Y with gfxOffY) and restarts the count.
        assert_eq!(({ r.shadow_count }, { r.shadow_pos_x }[0], { r.shadow_pos_y }[0], { r.shadow_rotation }[0]), (0, 10.0, 22.0, 0.5));
    }
}
