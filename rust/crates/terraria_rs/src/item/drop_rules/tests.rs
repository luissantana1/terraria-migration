//! Tests for the drop database (ABI 40 unit 53). The end-to-end references follow pristine's ItemDropResolver and
//! CommonCode call order line by line: each draw below is the `Main.rand` call pristine makes at that point.

use super::*;
use crate::item::drop_table::slime_drop_range;

fn rng(seed: i32) -> UnifiedRandom {
    UnifiedRandom::new(seed)
}

fn base_ctx(net_id: i32) -> DropContext {
    DropContext {
        npc: NpcDrop {
            net_id,
            kind: net_id,
            value: 10.0,
            life_max: 100,
            damage: 10,
            defense: 5,
            pos_x: 100.0,
            pos_y: 200.0,
            center_x: 108.0,
            width: 16,
            height: 16,
            ai1: 0.0,
            flags: 0,
            given_name_key: None,
            statue_item: 0,
        },
        player: PlayerDrop { luck: 0.0, center_x: 300.0, center_y: 400.0, flags: 0 },
        world: WorldDrop {
            flags: 0,
            wave_number: 0,
            world_surface: 100.0,
            rock_layer: 200.0,
            underworld_layer: 300,
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            enemy_money_mult: 1.0,
            enemy_damage_mult: 1.0,
            active_players: 1,
            net_mode: 0,
            item_count: 6000,
            no_gravity_items: vec![],
            cached_spawn_items: vec![],
            players: vec![],
        },
        is_in_simulation: false,
        is_expert: false,
        is_master: false,
    }
}

/// `Item.NewItem`'s velocity draws for a plain drop (pristine `NewItem`, the non-gravity branch).
fn velocity(r: &mut UnifiedRandom) -> (f32, f32) {
    let x = r.next_range(-30, 31).unwrap() as f32 * 0.1_f32;
    let y = r.next_range(-40, -15).unwrap() as f32 * 0.1_f32;
    (x, y)
}

fn spawn(item: i32, stack: i32, x: f32, y: f32, v: (f32, f32)) -> DropEffect {
    spawn_with(item, stack, x, y, v, 0)
}

fn spawn_with(item: i32, stack: i32, x: f32, y: f32, v: (f32, f32), prefix: i32) -> DropEffect {
    DropEffect::Spawn { item, stack, x, y, velocity: v, owner: DropOwner::Shared, prefix }
}

/// `NewItem`'s `Prefix(-1)` draw for `ty` (no world flags): the same call the resolver makes before the velocity.
fn prefix_draw(r: &mut UnifiedRandom, ty: i32) -> i32 {
    super::roll_spawn_prefix(0, ty, r).unwrap()
}

/// A database with one custom rule registered to `target`.
fn one_rule(target: i32, kind: Kind) -> DropDatabase {
    let mut db = DropDatabase::default();
    let id = db.add_node(Node { kind, chains: vec![] });
    db.register(target, id);
    db
}

fn resolve(db: &DropDatabase, ctx: &DropContext, r: &mut UnifiedRandom) -> Vec<DropEffect> {
    // The registry count the native SetDefaults reads (`ItemID.Count`, the material book).
    let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
    resolve_drops(db, ctx, r).unwrap()
}

// ----------------------------------------------------------------- builtin data

#[test]
fn builtin_database_shape_and_generated_slime_table() {
    let db = DropDatabase::builtin();
    assert_eq!(db.global_rules().len(), 19, "pristine RegisterGlobalRules and the yoyo/key rules");
    assert_eq!(db.rules_for_target(50).len(), 5, "King Slime: trophy, bag, master drops, the NotExpert leading rule");
    assert_eq!(db.rules_for_target(85).len(), 5, "Mimic: the five leading rules");
    assert_eq!(slime_drop_range(8), (5, 10));
    assert_eq!(slime_drop_range(2), (10, 25));
    assert_eq!(slime_drop_range(71), (50, 99));
    assert_eq!(slime_drop_range(1), (1, 1), "an item not in the switch drops one");
}

// ----------------------------------------------------------------- rule classes

#[test]
fn common_rule_draws_roll_stack_and_velocity_in_order() {
    let db = one_rule(999, Kind::Common { item: 23, denom: 1, numer: 1, min: 1, max: 4 });
    let ctx = base_ctx(999);
    let mut got = rng(42);
    let effects = resolve(&db, &ctx, &mut got);
    // Reference: luck 0 means `Luck.RollLuck` is one `Next(denom)`; the stack is `Next(min, max + 1)`.
    let mut want = rng(42);
    let roll = want.next_max(1).unwrap();
    assert!(roll < 1);
    let stack = want.next_range(1, 5).unwrap();
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn(23, stack, 108.0, 208.0, v)]);
    assert_eq!(got.next_double(), want.next_double(), "the rng ends where pristine leaves it");
}

#[test]
fn failed_roll_draws_once_and_drops_nothing() {
    let db = one_rule(999, Kind::Common { item: 23, denom: 1000, numer: 1, min: 1, max: 1 });
    // Find a seed whose first draw is not 0 (a failed 1-in-1000 roll).
    let seed = (1..200).find(|s| rng(*s).next_max(1000).unwrap() != 0).unwrap();
    let mut r = rng(seed);
    assert!(resolve(&db, &base_ctx(999), &mut r).is_empty());
    let mut want = rng(seed);
    want.next_max(1000).unwrap();
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn rerolls_short_circuit_after_the_first_success() {
    // `flag = flag || RollLuck(...) < numer`: after a success the later rolls are not drawn.
    let db = one_rule(999, Kind::Rerolls { item: 1, denom: 2, numer: 1, min: 1, max: 1, times: 3 });
    let seed = (1..200).find(|s| rng(*s).next_max(2).unwrap() == 0).unwrap();
    let mut r = rng(seed);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(seed);
    assert_eq!(want.next_max(2).unwrap(), 0);
    let stack = want.next_range(1, 2).unwrap();
    let p = prefix_draw(&mut want, 1);
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn_with(1, stack, 108.0, 208.0, v, p)]);
    assert_eq!(r.next_double(), want.next_double(), "no further rerolls were drawn");
}

#[test]
fn not_scaling_rule_rolls_with_next_not_luck() {
    let db = one_rule(999, Kind::NotScalingWithLuck { item: 5, denom: 3, numer: 1, min: 2, max: 2 });
    let mut r = rng(7);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(7);
    let roll = want.next_max(3).unwrap();
    if roll < 1 {
        let stack = want.next_range(2, 3).unwrap();
        let v = velocity(&mut want);
        assert_eq!(effects, vec![spawn(5, stack, 108.0, 208.0, v)]);
    } else {
        assert!(effects.is_empty());
    }
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn one_from_options_picks_one_option_after_the_roll() {
    let db = one_rule(999, Kind::OneFromOptions { denom: 1, numer: 1, options: vec![256, 257, 258] });
    let mut r = rng(9);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(9);
    assert_eq!(want.next_max(1).unwrap(), 0);
    let idx = want.next_max(3).unwrap() as usize;
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn([256, 257, 258][idx], 1, 108.0, 208.0, v)]);
}

#[test]
fn one_from_options_with_no_options_is_an_error_not_a_drop() {
    let db = one_rule(999, Kind::OneFromOptions { denom: 1, numer: 1, options: vec![] });
    let mut r = rng(9);
    assert_eq!(resolve_drops(&db, &base_ctx(999), &mut r), Err(DropError::EmptyOptions));
}

#[test]
fn from_options_without_repeats_drops_distinct_items() {
    let db = one_rule(999, Kind::FromOptionsWithoutRepeats { count: 2, options: vec![10, 20, 30] });
    let mut r = rng(3);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(3);
    let mut left = vec![10, 20, 30];
    let mut expect = Vec::new();
    for _ in 0..2 {
        let i = want.next_max(left.len() as i32).unwrap() as usize;
        let item = left.remove(i);
        let p = prefix_draw(&mut want, item);
        let v = velocity(&mut want);
        expect.push(spawn_with(item, 1, 108.0, 208.0, v, p));
    }
    assert_eq!(effects, expect);
    assert_ne!(effects[0], effects[1]);
}

#[test]
fn local_per_client_spawns_instanced_and_clears_npc_value() {
    let db = one_rule(999, Kind::LocalPerClient { item: 3318, denom: 1, numer: 1, min: 1, max: 1, cond: None });
    let mut r = rng(5);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(5);
    want.next_max(1).unwrap();
    let stack = want.next_range(1, 2).unwrap();
    let v = velocity(&mut want);
    assert_eq!(
        effects,
        vec![
            DropEffect::Spawn {
                item: 3318,
                stack,
                x: 108.0,
                y: 208.0,
                velocity: v,
                owner: DropOwner::LocalPerClient { interaction_required: true },
                prefix: 0,
            },
            DropEffect::ClearNpcValue,
        ]
    );
}

#[test]
fn drop_nothing_and_leading_rules_drop_nothing_themselves() {
    let db = one_rule(999, Kind::DropNothing);
    let mut r = rng(1);
    assert!(resolve(&db, &base_ctx(999), &mut r).is_empty());
    let db = one_rule(999, Kind::Leading { cond: Cond::AlwaysTrue });
    let mut r = rng(1);
    assert!(resolve(&db, &base_ctx(999), &mut r).is_empty());
    let mut want = rng(1);
    assert_eq!(r.next_double(), want.next_double(), "no draw");
}

#[test]
fn chained_on_failed_roll_fires_only_after_a_failed_roll() {
    let mut db = DropDatabase::default();
    let fallback = db.add_node(Node { kind: Kind::Common { item: 2, denom: 1, numer: 1, min: 1, max: 1 }, chains: vec![] });
    let first = db.add_node(Node {
        kind: Kind::Common { item: 1, denom: 1000, numer: 1, min: 1, max: 1 },
        chains: vec![Chain { kind: ChainKind::OnFailedRoll, rule: fallback }],
    });
    db.register(999, first);
    let seed = (1..200).find(|s| rng(*s).next_max(1000).unwrap() != 0).unwrap();
    let mut r = rng(seed);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(seed);
    want.next_max(1000).unwrap();
    // The fallback is a 1-in-1 roll: its draw is `Next(1) == 0`, always true, then its stack and velocity.
    assert_eq!(want.next_max(1).unwrap(), 0);
    let stack = want.next_range(1, 2).unwrap();
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn(2, stack, 108.0, 208.0, v)]);
}

#[test]
fn on_success_chain_does_not_fire_after_a_failed_roll() {
    let mut db = DropDatabase::default();
    let child = db.add_node(Node { kind: Kind::Common { item: 2, denom: 1, numer: 1, min: 1, max: 1 }, chains: vec![] });
    let first = db.add_node(Node {
        kind: Kind::Common { item: 1, denom: 1000, numer: 1, min: 1, max: 1 },
        chains: vec![Chain { kind: ChainKind::OnSuccess, rule: child }],
    });
    db.register(999, first);
    let seed = (1..200).find(|s| rng(*s).next_max(1000).unwrap() != 0).unwrap();
    let mut r = rng(seed);
    assert!(resolve(&db, &base_ctx(999), &mut r).is_empty());
}

#[test]
fn mech_boss_spawners_is_a_global_rule_that_rolls_per_missing_boss() {
    // pos_y 4000 keeps the pirate map and the souls off, so the mechanical bosses' rule is the only roller.
    let mut ctx = base_ctx(9999);
    ctx.world.flags = W_HARDMODE;
    ctx.npc.pos_y = 4000.0;
    let db = DropDatabase::builtin();
    let mut r = rng(11);
    let effects = resolve(&db, &ctx, &mut r);
    // Global order: MechBossSpawners first. No mechanical boss is down: one Next(2500) per boss until a hit.
    let mut want = rng(11);
    let mut expect = Vec::new();
    for item in [556, 544, 557] {
        if want.next_max(2500).unwrap() == 0 {
            let v = velocity(&mut want);
            expect.push(spawn(item, 1, 108.0, 4008.0, v));
            break;
        }
    }
    assert_eq!(effects, expect);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn slime_body_drops_the_held_item_with_its_table_range() {
    let mut ctx = base_ctx(9999);
    ctx.npc.flags = NPC_SLIME_CAN_CONTAIN;
    ctx.npc.ai1 = 8.0;
    let mut db = DropDatabase::default();
    let id = db.add_node(Node { kind: Kind::SlimeBody, chains: vec![] });
    db.register_global(id);
    let mut r = rng(4);
    let effects = resolve(&db, &ctx, &mut r);
    let mut want = rng(4);
    let stack = want.next_range(5, 11).unwrap();
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn(8, stack, 108.0, 208.0, v)]);
}

#[test]
fn one_by_one_drops_scattered_chunks_with_position_draws() {
    let params = OneByOneParams {
        chance_numerator: 1,
        chance_denominator: 1,
        min_count: 12,
        max_count: 20,
        min_stack_base: 1,
        max_stack_base: 3,
        bonus_min_per_player: 0,
        bonus_max_per_player: 0,
    };
    let db = one_rule(999, Kind::OneByOne { item: 3458, params });
    let mut r = rng(21);
    let effects = resolve(&db, &base_ctx(999), &mut r);
    let mut want = rng(21);
    want.next_max(1).unwrap();
    let count = want.next_range(12, 21).unwrap();
    assert_eq!(effects.len(), count as usize);
    for effect in &effects {
        let stack = want.next_range(1, 4).unwrap();
        let x = 100 + want.next_max(17).unwrap();
        let y = 200 + want.next_max(17).unwrap();
        let v = velocity(&mut want);
        assert_eq!(*effect, spawn(3458, stack, x as f32, y as f32, v));
    }
    assert_eq!(r.next_double(), want.next_double());
}

// ----------------------------------------------------------------- conditions

#[test]
fn condition_truth_table() {
    let mut ctx = base_ctx(1);
    let mut r = rng(1);
    let mut t = |c: Cond, ctx: &DropContext| cond_holds(c, ctx, &mut r).unwrap();
    assert!(!t(Cond::NeverTrue, &ctx));
    assert!(t(Cond::Easymode, &ctx));
    ctx.world.flags |= W_HARDMODE;
    assert!(!t(Cond::Easymode, &ctx));
    assert!(t(Cond::IsHardmode, &ctx));
    assert!(t(Cond::NotExpert, &ctx));
    ctx.world.flags |= W_EXPERT;
    assert!(!t(Cond::NotExpert, &ctx));
    assert!(t(Cond::IsExpert, &ctx));
    ctx.world.wave_number = 15;
    assert!(t(Cond::FromCertainWaveAndAbove(15), &ctx));
    assert!(!t(Cond::FromCertainWaveAndAbove(16), &ctx));
    ctx.world.flags |= W_DOWNED_MECH1 | W_DOWNED_MECH2;
    assert!(!t(Cond::DownedAllMechBosses, &ctx), "the third mechanical boss is not down");
    ctx.world.flags |= W_DOWNED_MECH3;
    assert!(t(Cond::DownedAllMechBosses, &ctx));
    ctx.world.flags |= W_REMIX;
    assert!(t(Cond::RemixSeedHardmode, &ctx));
    assert!(!t(Cond::RemixSeedEasymode, &ctx));
    assert!(!t(Cond::NotRemixSeedHardmode, &ctx));
    ctx.npc.given_name_key = Some("GuideNames.Andrew".to_string());
    assert!(t(Cond::NamedNpc("GuideNames.Andrew"), &ctx));
    assert!(!t(Cond::NamedNpc("PainterNames.Jim"), &ctx));
}

#[test]
fn missing_twin_checks_the_other_twin() {
    let mut ctx = base_ctx(125);
    let mut r = rng(1);
    assert!(cond_holds(Cond::MissingTwin, &ctx, &mut r).unwrap(), "Spazmatism is not alive");
    ctx.world.flags |= W_ALIVE_SPAZMATISM;
    assert!(!cond_holds(Cond::MissingTwin, &ctx, &mut r).unwrap());
    ctx.npc.kind = 126;
    ctx.world.flags = W_ALIVE_RETINAZER;
    assert!(!cond_holds(Cond::MissingTwin, &ctx, &mut r).unwrap(), "Retinazer is alive");
}

#[test]
fn mechdusa_needs_the_seed_and_no_other_target_alive() {
    let mut ctx = base_ctx(134);
    let mut r = rng(1);
    assert!(!cond_holds(Cond::MechdusaKill, &ctx, &mut r).unwrap(), "not the Mechdusa seed");
    ctx.world.flags = W_MECHDUSA;
    assert!(cond_holds(Cond::MechdusaKill, &ctx, &mut r).unwrap());
    ctx.world.flags |= W_ALIVE_PRIME;
    assert!(!cond_holds(Cond::MechdusaKill, &ctx, &mut r).unwrap());
}

#[test]
fn frost_moon_gating_chance_rolls_luck_once_when_the_moon_is_up() {
    let mut ctx = base_ctx(1);
    ctx.world.flags = W_SNOW_MOON;
    ctx.world.wave_number = 0;
    let mut r = rng(8);
    let got = cond_holds(Cond::FrostMoonDropGatingChance, &ctx, &mut r).unwrap();
    let mut want = rng(8);
    // (28 - 0) / 2.5 = 11 (truncated), luck 0, so one Next(11) and `== 0`.
    assert_eq!(got, want.next_max(11).unwrap() == 0);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn halloween_weapons_uses_the_sampled_difficulty_multipliers() {
    let mut ctx = base_ctx(1);
    ctx.world.flags = W_HALLOWEEN;
    ctx.npc.value = 100.0;
    ctx.npc.damage = 10;
    ctx.npc.defense = 5;
    let mut r = rng(1);
    assert!(cond_holds(Cond::HalloweenWeapons, &ctx, &mut r).unwrap());
    ctx.world.enemy_money_mult = 0.1; // limit 50: value 100 is no longer below it
    assert!(!cond_holds(Cond::HalloweenWeapons, &ctx, &mut r).unwrap());
}

// ----------------------------------------------------------------- end to end

#[test]
fn king_slime_normal_mode_runs_trophy_then_the_not_expert_chain_in_order() {
    let mut ctx = base_ctx(50);
    ctx.npc.flags = NPC_BOSS;
    let db = DropDatabase::builtin();
    let mut r = rng(77);
    let effects = resolve(&db, &ctx, &mut r);

    let mut want = rng(77);
    let mut expect = Vec::new();
    // Trophy (ByCondition LegacyHack_IsABoss, 1 in 10): one roll, dropped or not.
    if want.next_max(10).unwrap() == 0 {
        let v = velocity(&mut want);
        expect.push(spawn(2489, 1, 108.0, 208.0, v));
    }
    // ExpertMode: normal is DropNothing, so nothing. MasterCommonDrop and MasterMode: not master, nothing.
    // Leading NotExpert (true): OnSuccess chain in order.
    // 1. Common(2430, 4)
    if want.next_max(4).unwrap() < 1 {
        let stack = want.next_range(1, 2).unwrap();
        let v = velocity(&mut want);
        expect.push(spawn(2430, stack, 108.0, 208.0, v));
    }
    // 2. Common(2493, 7)
    if want.next_max(7).unwrap() < 1 {
        let stack = want.next_range(1, 2).unwrap();
        let v = velocity(&mut want);
        expect.push(spawn(2493, stack, 108.0, 208.0, v));
    }
    // 3. OneFromOptions(1, 256, 257, 258): always rolls, then one of three.
    assert_eq!(want.next_max(1).unwrap(), 0);
    let idx = want.next_max(3).unwrap() as usize;
    let v = velocity(&mut want);
    expect.push(spawn([256, 257, 258][idx], 1, 108.0, 208.0, v));
    // 4. NotScalingWithLuck(2585, 3); its OnFailedRoll Common(2610) runs when this one fails.
    if want.next_max(3).unwrap() < 1 {
        let stack = want.next_range(1, 2).unwrap();
        let v = velocity(&mut want);
        expect.push(spawn(2585, stack, 108.0, 208.0, v));
    } else {
        // Common(2610), denom 1: always succeeds.
        assert_eq!(want.next_max(1).unwrap(), 0);
        let stack = want.next_range(1, 2).unwrap();
        let v = velocity(&mut want);
        expect.push(spawn(2610, stack, 108.0, 208.0, v));
    }
    // 5. Common(998): denom 1.
    assert_eq!(want.next_max(1).unwrap(), 0);
    let stack = want.next_range(1, 2).unwrap();
    let v = velocity(&mut want);
    expect.push(spawn(998, stack, 108.0, 208.0, v));
    // 6. Common(1309, 30).
    if want.next_max(30).unwrap() < 1 {
        let stack = want.next_range(1, 2).unwrap();
        let v = velocity(&mut want);
        expect.push(spawn(1309, stack, 108.0, 208.0, v));
    }

    assert_eq!(effects, expect);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn king_slime_expert_mode_drops_the_bag_per_client_and_skips_the_normal_chain() {
    let mut ctx = base_ctx(50);
    ctx.npc.flags = NPC_BOSS;
    ctx.is_expert = true;
    ctx.world.flags = W_EXPERT;
    let db = DropDatabase::builtin();
    let mut r = rng(5);
    let effects = resolve(&db, &ctx, &mut r);

    let mut want = rng(5);
    let mut expect = Vec::new();
    // Trophy first (1 in 10).
    if want.next_max(10).unwrap() == 0 {
        let v = velocity(&mut want);
        expect.push(spawn(2489, 1, 108.0, 208.0, v));
    }
    // BossBag in expert: LocalPerClient(3318), 1 in 1; the stack is still `Next(1, 2)`, one draw.
    assert_eq!(want.next_max(1).unwrap(), 0);
    let stack = want.next_range(1, 2).unwrap();
    let v = velocity(&mut want);
    expect.push(DropEffect::Spawn {
        item: 3318,
        stack,
        x: 108.0,
        y: 208.0,
        velocity: v,
        owner: DropOwner::LocalPerClient { interaction_required: true },
        prefix: 0,
    });
    expect.push(DropEffect::ClearNpcValue);
    // Leading NotExpert is false in expert: no chain.
    assert_eq!(effects, expect);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn mimic_one_of_list_in_easymode() {
    let ctx = base_ctx(85);
    let db = DropDatabase::builtin();
    let mut r = rng(31);
    let effects = resolve(&db, &ctx, &mut r);
    let mut want = rng(31);
    let mut expect = Vec::new();
    // Leading rules in order: NotRemixSeedHardmode (false: hard mode off), RemixSeedHardmode (false),
    // Easymode (true): OneFromOptions(1, 49, 50, 53, 54, 5011, 975).
    assert_eq!(want.next_max(1).unwrap(), 0);
    let idx = want.next_max(6).unwrap() as usize;
    let item = [49, 50, 53, 54, 5011, 975][idx];
    let p = prefix_draw(&mut want, item);
    let v = velocity(&mut want);
    expect.push(spawn_with(item, 1, 108.0, 208.0, v, p));
    // Easymode: Common(930, 20), then Common(997, 20).
    for item in [930, 997] {
        if want.next_max(20).unwrap() < 1 {
            let stack = want.next_range(1, 2).unwrap();
            let p = prefix_draw(&mut want, item);
            let v = velocity(&mut want);
            expect.push(spawn_with(item, stack, 108.0, 208.0, v, p));
        }
    }
    assert_eq!(effects, expect);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn slime_gel_rule_uses_the_extra_gel_branch_only_in_a_seed_with_extra_gel() {
    // NPC 244: Gel(1, 1, 20) (ExtraGel: Common(23, 1, 1, 20) or Common(23, 1, 2, 40)), then Common(662, 1, 30, 60).
    let db = DropDatabase::builtin();
    let normal = {
        let mut r = rng(12);
        resolve(&db, &base_ctx(244), &mut r)
    };
    let mut want = rng(12);
    assert_eq!(want.next_max(1).unwrap(), 0);
    let stack = want.next_range(1, 21).unwrap();
    let v = velocity(&mut want);
    let mut expect = vec![spawn(23, stack, 108.0, 208.0, v)];
    assert_eq!(want.next_max(1).unwrap(), 0);
    let stack = want.next_range(30, 61).unwrap();
    let v = velocity(&mut want);
    expect.push(spawn(662, stack, 108.0, 208.0, v));
    assert_eq!(normal, expect);

    let mut extra_ctx = base_ctx(244);
    extra_ctx.world.flags = W_EXTRA_GEL;
    let extra = {
        let mut r = rng(12);
        resolve(&db, &extra_ctx, &mut r)
    };
    let mut want = rng(12);
    want.next_max(1).unwrap();
    let stack = want.next_range(2, 41).unwrap();
    let v = velocity(&mut want);
    assert_eq!(extra[0], spawn(23, stack, 108.0, 208.0, v));
}

#[test]
fn jungle_key_global_drops_in_a_jungle_in_hardmode_after_the_mech_bosses() {
    // Only the jungle key's condition holds among the globals: all three mechanical bosses are down (so the
    // spawner rule's CanDrop is false), the pirate map and living flames gates are off, and the souls need
    // NPC above rock layer.
    let mut ctx = base_ctx(9999);
    ctx.world.flags = W_HARDMODE | W_DOWNED_MECH1 | W_DOWNED_MECH2 | W_DOWNED_MECH3 | W_DOWNED_MECH_ANY;
    ctx.npc.pos_y = 4000.0;
    ctx.npc.value = 10.0;
    ctx.npc.life_max = 3;
    ctx.npc.damage = 0;
    ctx.player.flags = PLAYER_ZONE_JUNGLE;
    ctx.world.rock_layer = 1000.0;
    ctx.world.underworld_layer = 400;
    let db = DropDatabase::builtin();
    let mut r = rng(2);
    let effects = resolve(&db, &ctx, &mut r);
    let mut want = rng(2);
    let mut expect = Vec::new();
    if want.next_max(2500).unwrap() < 1 {
        // The centre: (int)pos.X + width / 2 = 108, (int)pos.Y + height / 2 = 4008.
        let v = velocity(&mut want);
        expect.push(spawn(1533, 1, 108.0, 4008.0, v));
    }
    assert_eq!(effects, expect);
    assert_eq!(r.next_double(), want.next_double());
}

#[test]
fn cached_item_spawn_merges_without_velocity_draws() {
    let db = one_rule(999, Kind::Common { item: 23, denom: 1, numer: 1, min: 3, max: 3 });
    let mut ctx = base_ctx(999);
    ctx.world.cached_spawn_items = vec![23];
    let mut r = rng(6);
    let effects = resolve(&db, &ctx, &mut r);
    assert_eq!(effects, vec![DropEffect::Merged { item: 23, stack: 3 }]);
    let mut want = rng(6);
    want.next_max(1).unwrap();
    want.next_range(3, 4).unwrap();
    assert_eq!(r.next_double(), want.next_double(), "NewItem returns before the velocity draws");
}

#[test]
fn variant_net_id_takes_its_type_rules_and_direct_ones_in_call_order() {
    // Net id -4 is a variant of type 7: type 7 registers rule A, then -4 directly registers B, then type 7 C.
    let mut db = DropDatabase::default();
    let a = db.add_node(Node { kind: Kind::DropNothing, chains: vec![] });
    let b = db.add_node(Node { kind: Kind::DropNothing, chains: vec![] });
    let c = db.add_node(Node { kind: Kind::DropNothing, chains: vec![] });
    db.register(7, a);
    db.register(-4, b);
    db.register(7, c);
    assert_eq!(db.rules_for_net_id(-4, &[(-4, 7)]), vec![a, b, c]);
    // A duplicate (the same rule twice) is dropped for a negative id, as TrimDuplicateRulesForNegativeIDs does.
    db.register(7, a);
    assert_eq!(db.rules_for_net_id(-4, &[(-4, 7)]), vec![a, b, c]);
    // A removal takes the first registration only.
    db.remove(7, a);
    assert_eq!(db.rules_for_net_id(-4, &[(-4, 7)]), vec![b, c, a]);
}

#[test]
fn removed_type_rule_is_not_in_the_variant_list() {
    // `RemoveFromMultipleNPCs(Gel(1, 1, 2), -6, -7, -8, -9, -4)`: the variant's copy of the type-1 rule is gone, so the
    // variant (type 1 here) gets the registrations that are left and no more.
    let db = DropDatabase::builtin();
    assert!(!db.excluded.is_empty(), "the generated table records the removals");
    let &(net, rule) = db.excluded.iter().find(|(n, _)| *n == -9).expect("a removal for -9");
    let with_type = db.rules_for_net_id(-9, &[(-9, 1)]);
    assert!(!with_type.contains(&rule));
    assert_eq!(net, -9);
}

#[test]
fn tenth_anniversary_swap_draws_once_then_the_spawn_draws() {
    // `NewItem` on type 58 in the tenth-anniversary world: `Main.rand.NextFromList(1734, 1867, 58)` is one `Next(3)`
    // draw, before the cache check and before `Prefix(-1)` and the velocity draws.
    let db = one_rule(999, Kind::Common { item: 58, denom: 1, numer: 1, min: 1, max: 1 });
    let mut ctx = base_ctx(999);
    ctx.world.flags = W_TENTH_ANNIVERSARY;
    let mut r = rng(11);
    let effects = resolve(&db, &ctx, &mut r);
    let mut want = rng(11);
    assert_eq!(want.next_max(1).unwrap(), 0, "the drop roll");
    let _stack = want.next_range(1, 2).unwrap();
    let idx = want.next_max(3).unwrap() as usize;
    let ty = [1734, 1867, 58][idx];
    let p = prefix_draw(&mut want, ty);
    let v = velocity(&mut want);
    assert_eq!(effects, vec![spawn_with(ty, 1, 108.0, 208.0, v, p)]);
    assert_eq!(r.next_double(), want.next_double());
}

fn expert_only(ctx: &DropContext, _: &mut UnifiedRandom) -> Result<bool, DropError> {
    Ok(has(ctx.world.flags, W_EXPERT))
}

#[test]
fn a_registered_condition_is_evaluated_like_a_builtin_one() {
    let c = register_drop_condition(expert_only);
    assert!(matches!(c, Cond::Custom(_)));
    let mut r = UnifiedRandom::new(3);
    let mut ctx = base_ctx(1);
    assert!(!cond_holds(c, &ctx, &mut r).unwrap());
    ctx.world.flags |= W_EXPERT;
    assert!(cond_holds(c, &ctx, &mut r).unwrap());
    assert_eq!(cond_holds(Cond::Custom(u32::MAX), &ctx, &mut r), Err(DropError::UnknownCondition(u32::MAX)));
}
