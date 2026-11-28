use super::*;

fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
    let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
    ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 400.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
    (ps, vec![NpcPeer::default(); NPC_SLOTS])
}

/// A 64 x 64 grid with a solid floor from row 40 down.
fn floor_grid() -> std::sync::MutexGuard<'static, ()> {
    let g = super::super::ai_118::tests::grid_tiles(64, 64, |_, y| crate::tile_grid::TileRecord {
        present: 1,
        tile_type: if y >= 40 { 1 } else { 0 },
        s_header: if y >= 40 { 0x20 } else { 0 },
        ..crate::tile_grid::TileRecord::default()
    });
    let mut solid = [0u8; 1024];
    solid[1] = 1;
    let zero = [0u8; 1024];
    assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
    g
}

fn guide() -> NpcRecord {
    NpcRecord {
        active: 1,
        npc_type: 22,
        ai_style: 7,
        town_npc: 1,
        friendly: 1,
        who_am_i: 3,
        position_x: 480.0,
        position_y: 640.0 - 40.0,
        width: 18,
        height: 40,
        direction: 1,
        life: 250,
        life_max: 250,
        def_life_max: 250,
        home_tile_x: 30,
        home_tile_y: 39,
        target: 255,
        old_target: 255,
        ..NpcRecord::default()
    }
}

/// Run one AI call; `host` answers every command.
fn run(record: NpcRecord, input: NpcAiInput, seed: i32, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult) -> (NpcRecord, Vec<NpcCommand>) {
    let (ps, ns) = tables();
    let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
    let mut rng = UnifiedRandom::new(seed);
    let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 7, input, record, ..NpcAiState::default() };
    let mut out = Vec::new();
    let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
    while c.kind != NPC_CMD_DONE {
        out.push(c);
        assert!(out.len() < 64, "runaway pump: {:?}", ids(&out));
        let h = host(&c, &mut state.record);
        c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
    }
    (state.record, out)
}

fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
    cs.iter().map(|c| (c.kind, c.ints[0])).collect()
}

fn input() -> NpcAiInput {
    NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, day_time: 1, ..NpcAiInput::default() }
}

/// The default host: rest spot = home, flag5 off, tile loaded, nothing in danger.
fn host(floor: (i32, i32)) -> impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult {
    move |c, _| {
        let mut h = NpcHostResult::default();
        if c.kind == NPC_CMD_SERVICE {
            match c.ints[0] {
                S_PRELUDE => h.float_value = 1.0,
                S_SETUP => {
                    h.int_value = (floor.0 + 1) | (floor.1 + 1) << 15;
                    h.bool_value = 2;
                }
                S_WALK_PREDICT => h.int_value = 0,
                S_GRAVITY => h.float_value = 0.3,
                _ => {}
            }
        }
        h
    }
}

#[test]
fn idle_guide_counts_down_and_asks_the_walk_prediction() {
    let _g = floor_grid();
    let mut g = guide();
    g.ai = [0.0, 10.0, 0.0, 0.0];
    let (r, cs) = run(g, input(), 1, host((30, 39)));
    let ids = ids(&cs);
    assert_eq!(&ids[..3], &[(NPC_CMD_SERVICE, S_PRELUDE), (NPC_CMD_SERVICE, S_SETUP), (NPC_CMD_SERVICE, S_DANGER)]);
    assert!(ids.contains(&(NPC_CMD_SERVICE, S_WALK_PREDICT)));
    assert_eq!({ r.ai }[1], 9.0);
    assert_eq!({ r.direction_y }, -1);
}

#[test]
fn walking_guide_accelerates_and_turns_into_idle_when_the_timer_runs_out() {
    let _g = floor_grid();
    let mut g = guide();
    g.ai = [1.0, 100.0, 0.0, 0.0];
    let (r, cs) = run(g, input(), 2, host((30, 39)));
    assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_DROWN)));
    assert!(({ r.velocity_x } - 0.07).abs() < 1e-6, "walks right at 0.07 per tick");
    assert_eq!({ r.ai }[1], 99.0);
    let mut g = guide();
    g.ai = [1.0, 1.0, 0.0, 0.0];
    let (r, _) = run(g, input(), 3, host((30, 39)));
    assert_eq!({ r.ai }[0], 0.0);
    assert!({ r.ai }[1] >= 300.0);
}

#[test]
fn transformed_critter_stops_after_the_prelude() {
    let (r, cs) = run(guide(), input(), 4, |c, _| NpcHostResult { int_value: if c.ints[0] == S_PRELUDE { PRE_STOP } else { 0 }, ..NpcHostResult::default() });
    assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PRELUDE)]);
    assert_eq!({ r.ai }, { guide().ai });
}

#[test]
fn danger_makes_the_guide_flee_and_shoot_states_fire() {
    let _g = floor_grid();
    let mut g = guide();
    g.ai = [0.0, 10.0, 0.0, 0.0];
    // A danger on the right (num16 = 7), formula num14 = 1: flee left.
    let mut base = host((30, 39));
    let (r, cs) = run(g, input(), 5, move |c, rec| {
        if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_DANGER {
            return NpcHostResult { int_value: 2 | (8 << 12) | (1 << 21), float_value: 100.0, ..NpcHostResult::default() };
        }
        base(c, rec)
    });
    assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_WALK_PREDICT)));
    assert_eq!({ r.ai }[0], 1.0, "fleeing walk");
    assert_eq!({ r.direction }, -1);
    // The shoot state fires on its tick.
    let mut g = guide();
    g.ai = [12.0, 29.0, 0.0, 0.0];
    g.local_ai[3] = 0.0;
    let (r, cs) = run(g, input(), 6, host((30, 39)));
    assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_FIRE_SHOOT)), "{:?}", ids(&cs));
    assert_eq!({ r.ai }[1], 28.0);
}

#[test]
fn shimmer_state_rises_and_finishes() {
    let _g = floor_grid();
    let mut g = guide();
    g.ai = [25.0, 80.0, 0.0, 0.0];
    g.shimmer_transparency = 0.0;
    let (r, cs) = run(g, input(), 7, host((30, 39)));
    let ids = ids(&cs);
    assert_eq!(ids[1], (NPC_CMD_PRESENTATION, P_SHIMMER_FX));
    assert_eq!(*ids.last().unwrap(), (NPC_CMD_SERVICE, S_SHIMMER_DONE));
    assert_eq!(({ r.ai }[0], { r.velocity_y }, { r.town_npc_variation_index }), (0.0, -4.0, 1));
}

#[test]
fn every_state_runs_without_error() {
    let _g = floor_grid();
    for (ty, state) in [(22, 2.0), (22, 3.0), (22, 5.0), (22, 6.0), (17, 10.0), (54, 14.0), (18, 13.0), (207, 15.0), (20, 24.0), (209, 12.0), (160, 14.0), (22, 9.0)] {
        for seed in 0..4 {
            let mut g = guide();
            g.npc_type = ty;
            g.ai = [state, 1.0, 0.0, 0.0];
            let (_, cs) = run(g, input(), seed, host((30, 39)));
            assert!(!cs.is_empty());
        }
    }
    // Town pets, slimes and critters too.
    for ty in [637, 670, 46, 300, 616, 369, 368, 37, 453] {
        for a0 in [0.0, 1.0] {
            let mut g = guide();
            g.npc_type = ty;
            g.ai = [a0, 1.0, 0.0, 0.0];
            run(g, input(), 9, host((30, 39)));
        }
    }
}

#[test]
fn random_states_and_host_answers_never_error() {
    let _g = floor_grid();
    let types = [17, 18, 19, 20, 22, 37, 38, 54, 107, 108, 124, 142, 148, 160, 178, 207, 208, 209, 227, 228, 229, 353, 368, 369, 441, 453, 550, 588, 614, 616, 625, 633, 637, 638, 656, 663, 670, 681, 687, 46, 299, 300, 361];
    let mut dice = UnifiedRandom::new(77);
    for round in 0..600 {
        let mut g = guide();
        g.npc_type = types[round % types.len()];
        g.ai = [dice.next_max(26).unwrap() as f32, dice.next_max(300).unwrap() as f32 - 20.0, 0.0, 0.0];
        g.local_ai = [0.0, 0.0, dice.next_max(10).unwrap() as f32, dice.next_max(60).unwrap() as f32];
        g.wet = (dice.next_max(4).unwrap() == 0) as u8;
        g.velocity_x = dice.next_max(5).unwrap() as f32 - 2.0;
        g.velocity_y = if dice.next_max(3).unwrap() == 0 { 1.0 } else { 0.0 };
        g.direction = if dice.next_max(2).unwrap() == 0 { 1 } else { -1 };
        g.sprite_direction = g.direction;
        g.close_door = (dice.next_max(5).unwrap() == 0) as u8;
        let mut inp = input();
        inp.day_time = (round % 3 != 0) as u8;
        let mut d2 = UnifiedRandom::new(round as i32);
        run(g, inp, round as i32, move |c, _| {
            let mut h = NpcHostResult::default();
            if c.kind == NPC_CMD_SERVICE {
                h.bool_value = d2.next_max(2).unwrap() as u8;
                h.int_value = match c.ints[0] {
                    S_PRELUDE => d2.next_max(16).unwrap() & !PRE_STOP,
                    S_SETUP => (31 | 40 << 15) | 0,
                    S_DANGER => (d2.next_max(1 << 22).unwrap()) & !(0x1ff << 3 | 0x1ff << 12) | (5 << 3),
                    S_PICK_TARGET | S_NURSE_SCAN | S_SWING_NEXT => d2.next_max(3).unwrap() - 1,
                    _ => d2.next_max(8).unwrap(),
                };
                if c.ints[0] == S_SETUP {
                    h.bool_value = 2 | (d2.next_max(2).unwrap() as u8);
                }
                h.float_value = if c.ints[0] == S_PRELUDE { 1.0 } else if c.ints[0] == S_GRAVITY { 0.3 } else { d2.next_max(3).unwrap() as f32 - 1.0 };
            }
            h
        });
    }
}
