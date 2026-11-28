use super::*;

const FLOOR: usize = 100;
const DOOR_X: usize = 60;

/// A 200 x 200 native grid: tile type 1 (solid) from row FLOOR down, optionally a closed door (type 10, not solid)
/// three cells tall standing on the floor at column DOOR_X. Hold the guard while the grid is used.
fn grid(door: bool) -> std::sync::MutexGuard<'static, ()> {
    let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let (w, h) = (200i32, 200i32);
    let mut tiles = std::ptr::null_mut();
    assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
    let mut solid = [0u8; 1024];
    solid[1] = 1;
    let zero = [0u8; 1024];
    assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
    assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
    assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 1024), 0);
    for x in 0..w as usize {
        for y in 0..h as usize {
            let mut t = crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() };
            if y >= FLOOR {
                t.tile_type = 1;
                t.s_header = 0x20;
            } else if door && x == DOOR_X && y >= FLOOR - 3 {
                t.tile_type = 10;
                t.s_header = 0x20;
            }
            unsafe { *tiles.add(x * h as usize + y) = t }
        }
    }
    guard
}

fn input() -> NpcAiInput {
    NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, world_surface: 50.0, rock_layer: 150.0, bottom_world: 3200.0, ever_lasting_ticker: 9, ..NpcAiInput::default() }
}

fn tables(px: f32) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
    let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
    ps[0] = NpcPlayer { active: 1, index: 0, position_x: px, position_y: (FLOOR * 16) as f32 - 42.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
    (ps, vec![NpcPeer::default(); NPC_SLOTS])
}

/// A fighter of `ty` standing on the floor at tile column `tx`.
fn fighter(ty: i32, tx: f32) -> NpcRecord {
    let y = (FLOOR * 16) as f32 - 40.0;
    NpcRecord {
        active: 1,
        npc_type: ty,
        ai_style: 3,
        position_x: tx * 16.0,
        position_y: y,
        old_position_x: tx * 16.0 - 1.0,
        old_position_y: y,
        width: 18,
        height: 40,
        direction: 1,
        sprite_direction: 1,
        target: 0,
        old_target: 0,
        life: 100,
        life_max: 100,
        def_life_max: 100,
        damage: 10,
        def_damage: 10,
        scale: 1.0,
        time_left: 750,
        ..NpcRecord::default()
    }
}

/// Run one AI call; `host` answers every command and may edit the record (the C# loop's repack).
fn run_with(record: NpcRecord, input: NpcAiInput, px: f32, seed: i32, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult) -> Result<(NpcRecord, Vec<NpcCommand>), i32> {
    let (ps, ns) = tables(px);
    let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
    let mut rng = UnifiedRandom::new(seed);
    let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 3, input, record, ..NpcAiState::default() };
    let mut out = Vec::new();
    let mut c = advance(&mut state, None, &ctx, &mut rng)?;
    while c.kind != NPC_CMD_DONE {
        out.push(c);
        assert!(out.len() < 64, "runaway pump");
        let h = host(&c, &mut state.record);
        c = advance(&mut state, Some(&h), &ctx, &mut rng)?;
    }
    Ok((state.record, out))
}

fn run(record: NpcRecord, input: NpcAiInput, px: f32, seed: i32) -> (NpcRecord, Vec<NpcCommand>) {
    run_with(record, input, px, seed, |_, _| NpcHostResult::default()).expect("pump")
}

fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
    cs.iter().map(|c| (c.kind, c.ints[0])).collect()
}

#[test]
fn zombie_at_night_targets_and_walks_toward_the_player() {
    let _g = grid(false);
    let mut z = fighter(3, 40.0);
    z.direction = -1;
    let (r, cs) = run(z, input(), 900.0, 1);
    assert!(cs.iter().all(|c| c.kind == NPC_CMD_SOUND), "only the idle moan may yield: {:?}", ids(&cs));
    assert_eq!({ r.direction }, 1, "faces the player");
    assert!((r.velocity_x - 0.07).abs() < 1e-6, "accelerates: {}", { r.velocity_x });
    assert_eq!({ r.target_set_frame }, 9);
}

#[test]
fn zombie_breaks_the_door_after_sixty_ticks() {
    let _g = grid(true);
    // The probe tile is (position.X + width/2 + 15) / 16: put it on the door column.
    let mut z = fighter(3, (DOOR_X as f32) - 1.5);
    z.velocity_x = 0.5;
    z.ai[2] = 59.0;
    z.ai[1] = 0.0;
    let (r, cs) = run(z, input(), 2000.0, 7);
    let got = ids(&cs);
    assert!(got.contains(&(NPC_CMD_SERVICE, S_PLAYER_FACTS)), "{:?}", got);
    let door = cs.iter().find(|c| c.kind == NPC_CMD_SERVICE && c.ints[0] == S_DOOR).expect("door service");
    assert_eq!(({ door.ints }[1], { door.ints }[2]), (DOOR_X as i32, FLOOR as i32 - 2));
    assert_eq!({ r.ai[1] }, 0.0 + 5.0, "flag28 (no blood moon) resets then adds 5");
    assert_eq!({ r.ai[2] }, 0.0);
    assert_eq!({ r.velocity_x }, -0.5);
}

#[test]
fn skeleton_archer_fires_at_the_release_frame() {
    let _g = grid(false);
    let mut a = fighter(110, 40.0);
    a.ai[2] = 3.0;
    a.ai[1] = 36.0; // decremented to num164 = 70 / 2 = 35
    let (r, cs) = run(a, input(), 900.0, 3);
    let shot = cs.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("arrow");
    assert_eq!({ shot.ints }[0], 82);
    assert_eq!({ shot.ints }[1], 35);
    assert!(r.ai[2] >= 1.0 && r.ai[2] <= 5.0);
    assert_eq!({ r.net_update }, 1);
}

#[test]
fn shotgun_skeleton_loops_four_shots() {
    let _g = grid(false);
    let mut a = fighter(292, 40.0);
    a.ai[2] = 3.0;
    a.ai[1] = 61.0;
    let (_, cs) = run(a, input(), 900.0, 5);
    let shots: Vec<_> = cs.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).collect();
    assert_eq!(shots.len(), 4);
    assert!(shots.iter().all(|c| c.ints[0] == 180 && c.ints[1] == 50));
}

#[test]
fn vortex_shooter_asks_for_difficulty_damage() {
    let _g = grid(false);
    let mut a = fighter(424, 40.0);
    a.ai[2] = 3.0;
    a.ai[1] = 180.0; // num164 = 179
    let (_, cs) = run_with(a, input(), 900.0, 5, |c, _| {
        let mut h = NpcHostResult::default();
        if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_ATTACK_DAMAGE {
            h.int_value = 52;
        }
        h
    })
    .unwrap();
    let shots: Vec<_> = cs.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).collect();
    assert_eq!(shots.len(), 4);
    assert!(shots.iter().all(|c| c.ints[0] == 573 && c.ints[1] == 52));
}

#[test]
fn goblin_summoner_spawns_a_shadowflame_then_dusts() {
    let _g = grid(false);
    let mut s = fighter(471, 40.0);
    s.ai[3] = 1.0;
    s.ai[2] = 59.0;
    let (r, cs) = run(s, input(), 900.0, 2);
    assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_KB), (NPC_CMD_SPAWN_NPC, 40 * 16 + 9), (NPC_CMD_PRESENTATION, P_471_DUST)]);
    assert_eq!({ cs[1].ints }[2], 472);
    assert_eq!({ r.ai[2] }, 60.0);
}

#[test]
fn gnome_by_day_asks_the_wind() {
    let _g = grid(false);
    let g = fighter(624, 40.0);
    let day = NpcAiInput { day_time: 1, ..input() };
    let (_, cs) = run_with(g, day, 900.0, 4, |c, _| {
        let mut h = NpcHostResult::default();
        if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_WIND {
            h.bool_value = 1;
        }
        h
    })
    .unwrap();
    let got = ids(&cs);
    assert_eq!(got[0], (NPC_CMD_SERVICE, S_WIND));
    assert_eq!(got[1], (NPC_CMD_PRESENTATION, P_GNOME_DUST));
    assert_eq!({ cs[1].ints }[1], 6, "standing on solid ground: 1 + 5 puffs");
    assert_eq!(got[2], (NPC_CMD_SERVICE, S_GNOME_PLACE));
}

#[test]
fn gnome_turned_to_stone_ends_the_call() {
    let _g = grid(false);
    let g = fighter(624, 40.0);
    let day = NpcAiInput { day_time: 1, ..input() };
    let (r, cs) = run_with(g, day, 900.0, 4, |_, _| NpcHostResult { bool_value: 1, ..NpcHostResult::default() }).unwrap();
    assert_eq!(cs.len(), 3);
    assert_eq!({ r.active }, 0);
}

#[test]
fn surface_day_zombie_asks_about_despawn_and_wanders() {
    let _g = grid(false);
    let mut z = fighter(3, 40.0);
    z.position_y = 30.0 * 16.0; // above world_surface (50 tiles); falling, so no ground probe
    z.velocity_y = 1.0;
    let day = NpcAiInput { day_time: 1, ..input() };
    let (r, cs) = run(z, day, 900.0, 4);
    assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_NOT_DISCOURAGED)]);
    assert_eq!({ r.despawn_encouraged }, 1, "the host said discouraged: EncourageDespawn(10)");
    assert_eq!({ r.time_left }, 10);
}

#[test]
fn bad_resume_is_refused() {
    let _g = grid(false);
    let (ps, ns) = tables(900.0);
    let input = input();
    let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
    let mut rng = UnifiedRandom::new(1);
    let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 3, input, record: fighter(3, 40.0), ..NpcAiState::default() };
    let h = NpcHostResult::default();
    assert_eq!(advance(&mut state, Some(&h), &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
    state.phase = 4321;
    assert_eq!(advance(&mut state, Some(&h), &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
}

/// Every type through the style with a spread of ai states, wet/dry, grounded/airborne and hit flags: the pump must
/// finish without an error code (no fallbacks) and never loop.
#[test]
fn sweep_every_type_and_state() {
    let _g = grid(true);
    let ais: [[f32; 4]; 12] = [
        [0.0; 4],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 36.0, 3.0, 0.0],
        [0.0, 0.0, 30.0, 1.0],
        [0.0, 0.0, -1.0, -1.0],
        [0.0, 0.0, -6.0, -2.0],
        [0.0, 0.0, 59.0, -3.0],
        [0.0, 60.0, -17.0, -4.0],
        [1000.0, 0.0, -200.0, 70.0],
        [0.0, 221.0, 20.0, -120.0],
        [0.0, 0.0, 60.0, 30.0],
        [0.0, 0.0, 99.0, 0.0],
    ];
    let mut n = 0;
    for ty in 1..700 {
        for (k, ai) in ais.iter().enumerate() {
            if ty == 383 && ai[2] < 0.0 {
                continue; // ai[2] - 1 indexes Main.npc: pristine throws for these states
            }
            for variant in 0..4 {
                let mut f = fighter(ty, if variant == 3 { DOOR_X as f32 - 1.5 } else { 40.0 + k as f32 });
                f.ai = *ai;
                f.local_ai = [k as f32 * 37.0, 0.0, if k % 2 == 0 { 25.0 } else { 0.0 }, k as f32];
                f.wet = (variant == 1) as u8;
                f.just_hit = (variant == 2) as u8;
                f.velocity_x = [0.0, 1.5, -2.5, 0.5][variant];
                f.velocity_y = if k % 3 == 0 { -1.0 } else { 0.0 };
                f.alpha = if k == 0 { 255 } else { 0 };
                f.life = if k % 2 == 0 { 20 } else { 100 };
                let mut inp = input();
                inp.expert_mode = (k % 2) as u8;
                inp.day_time = (k % 3 == 1) as u8;
                inp.net_mode = if k == 11 { 1 } else { 0 };
                let res = run_with(f, inp, if k % 2 == 0 { 900.0 } else { 300.0 }, ty * 13 + k as i32, |c, _| {
                    let mut h = NpcHostResult::default();
                    if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_GRAVITY {
                        h.float_value = 0.3;
                    }
                    if c.kind == NPC_CMD_SPAWN_NPC {
                        h.int_value = 7;
                    }
                    h
                });
                if let Err(e) = res {
                    panic!("type {ty} ai {ai:?} variant {variant}: error {e}");
                }
                n += 1;
            }
        }
    }
    assert!(n > 30000);
}
