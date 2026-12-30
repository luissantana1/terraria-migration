//! Plan 84, stages 2 to 6: what the mod translator makes of its own `test/FullTest` does what the C# says. `TRS_FULL` is the folder with the translated mod; without it there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::mods;
use trs_game::mods::load::What;
use trs_game::state::{chest, item, npc, player, projectile, teleport_pylons_system, tile_object, world_gen};
use trs_worldgen::rt::{Rand, Ref};
use trs_worldgen::vals::Vector2;

fn full(name: &str, f: impl FnOnce(&Game) + Send + 'static) {
    let Some(from) = std::env::var_os("TRS_FULL") else { return println!("TRS_FULL is not set") };
    let d = std::env::temp_dir().join(format!("trs-full-{name}-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Mods")).unwrap();
    std::os::unix::fs::symlink(std::path::Path::new(&from).join("full_test").canonicalize().unwrap(), d.join("Mods/full_test")).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        println!("{}", g.mods.loaded.report.join("\n"));
        assert_eq!(g.mods.loaded.mods.len(), 1);
        g.main.my_player.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        let p = me(&g);
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(8000.0, 8000.0));
        f(&g);
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
fn me(g: &Game) -> Ref<player::Object> {
    g.main.player.get().at(0).get()
}
fn number(g: &Game, what: What, name: &str) -> i32 {
    g.mods.loaded.number(what, &format!("full_test:{name}")).unwrap()
}
fn an_item(g: &Game, kind: i32) -> Ref<item::Object> {
    let i = me(g).inventory.get().at(0).get();
    trs_game::given::item_set_defaults(g, &i, kind, Default::default());
    i
}
fn a_shot(g: &Game, kind: i32) -> Ref<projectile::Object> {
    let p = g.main.projectile.get().at(3).get();
    projectile::set_defaults(g, &p, kind);
    p.who_am_i.set(3);
    p.position.set(Vector2::new_f32_f32(8000.0, 8000.0));
    p.active.set(true);
    p
}

#[test]
fn rules_change_what_is_vanillas() {
    full("rules", |g| {
        // The copper shortsword: 5 damage, 13 ticks.
        let (i, was) = (an_item(g, 3507), 13);
        assert_eq!((i.damage.get(), i.use_time.get()), (77, was / 2));
        // Jester's arrow goes on for ever (-1): and 4 more, then at least 1.
        let p = a_shot(g, 5);
        assert_eq!((p.penetrate.get(), p.uses_local_npc_immunity.get(), p.local_npc_hit_cooldown.get()), (3, true, 8));
        assert_eq!(p.max_penetrate.get(), p.penetrate.get());
    });
}

#[test]
fn a_mod_sees_the_banks() {
    full("banks", |g| {
        let i = an_item(g, g.mods.loaded.id("full_test:saver").unwrap());
        let none = player::get_weapon_damage(g, &me(g), i.clone());
        let coin = |bank: &Ref<trs_game::state::chest::Object>, at: usize| trs_game::given::item_set_defaults(g, &bank.item.get().at(at).get(), 74, Default::default());
        coin(&me(g).bank.get(), 39);
        assert_eq!(player::get_weapon_damage(g, &me(g), i.clone()), none + 3);
        coin(&me(g).bank4.get(), 1);
        assert_eq!(player::get_weapon_damage(g, &me(g), i.clone()), none + 3);
        coin(&me(g).bank4.get(), 2);
        assert_eq!(player::get_weapon_damage(g, &me(g), i), none + 7);
    });
}

#[test]
fn damage_has_its_fixed_parts() {
    full("damage", |g| {
        let i = an_item(g, g.mods.loaded.id("full_test:lash").unwrap());
        // (20 + 4) * 1.5 + 3
        assert_eq!(player::get_weapon_damage(g, &me(g), i), 39);
        // Half of it and one, when all is counted.
        assert_eq!(mods::player_blow(g, me(g), Default::default(), 40, 1, -1, false, true), 21);
    });
}

#[test]
fn a_shot_remembers_as_many_places_as_it_says() {
    full("trail", |g| {
        let kind = number(g, What::Projectile, "spark");
        assert_eq!((g.projectile_id_sets.trailing_mode.get().at(kind as usize).get(), g.projectile_id_sets.trail_cache_length.get().at(kind as usize).get()), (2, 7));
        let p = a_shot(g, kind);
        assert_eq!(p.old_pos.get().len(), 7);
        projectile::update(g, &p, 3);
        assert_eq!(p.ai.get().at(1).get(), 14.0);
        // Vines stand as vanilla's do.
        assert_eq!(g.mods.loaded.tile(number(g, What::Tile, "glow_vines")).unwrap().like, 52);
    });
}

#[test]
fn the_world_is_built_on() {
    full("world", |g| {
        g.main.world_surface.set(200.0);
        g.mods.tiles.fresh.set(true);
        mods::tiles::spread(g);
        let at = |x: i32, y: i32| g.grid.at(x, y);
        let is = |x: i32, y: i32| (at(x, y).s_tile_header.get() & 32 != 0).then(|| at(x, y).type_.get());
        // A block of iron with an edge of gold, its second row painted, wood behind it.
        assert_eq!((is(300, 300), is(319, 309), is(305, 305), is(320, 305), is(299, 300)), (Some(8), Some(8), Some(6), None, None));
        assert_eq!((at(305, 301).s_tile_header.get() & 31, at(305, 302).s_tile_header.get() & 31, at(305, 305).wall.get()), (5, 0, 4));
        // The chest and what lies in it.
        let n = chest::find_chest(g, 344, 308);
        assert!(n >= 0, "there is no chest");
        let c = g.main.chest.get().at(n as usize).get();
        let in_it = |n: usize| (c.item.get().at(n).get().type_.get(), c.item.get().at(n).get().stack.get());
        assert_eq!((in_it(0), in_it(1)), ((8, 12), (g.mods.loaded.id("full_test:lash").unwrap(), 1)));
        // 66 of the table, 10 of the points, 16 of what they are.
        assert_eq!((0..200).filter(|i| is(400 + i, 300) == Some(7)).count(), 92);
        assert_eq!(is(500, 320), Some(26));
    });
}

#[test]
fn rules_behind_an_interface_are_asked() {
    full("resists", |g| {
        let n = g.main.npc.get().at(2).get();
        npc::set_defaults(g, &n, 1, Default::default());
        n.who_am_i.set(2);
        n.active.set(true);
        let blow = |kind: i32, ai: f32| {
            let p = a_shot(g, kind);
            p.ai.get().at(0).set(ai);
            mods::modify_hit(g, p, n.clone(), 100, 1.0, 1, false)
        };
        assert_eq!((blow(5, 0.0), blow(2, 0.0), blow(1, 3.0), blow(1, 0.0)), (50, 100, 25, 100));
    });
}

#[test]
fn lists_buffs_and_methods_only_named() {
    full("more", |g| {
        // Swiftness gives a tenth less.
        let p = me(g);
        p.buff_type.get().at(0).set(3);
        p.buff_time.get().at(0).set(100);
        let was = p.move_speed.get();
        mods::player_tick(g, p.clone());
        assert!((p.move_speed.get() - (was - 0.1)).abs() < 1e-5, "{} from {was}", p.move_speed.get());
        // The class below says what the one above only names.
        let gun = a_shot(g, number(g, What::Projectile, "held_gun"));
        projectile::ai(g, &gun);
        assert_eq!(gun.ai.get().at(0).get(), 9.0);
        assert!(!mods::contact(g, gun));
        // Among the pets, and it hurts what it touches all the same.
        let kind = number(g, What::Projectile, "biter");
        let biter = a_shot(g, kind);
        assert!(g.main.proj_pet.get().at(kind as usize).get() && g.projectile_id_sets.minion_shot.get().at(kind as usize).get());
        assert!(mods::contact(g, biter.clone()) && projectile::damage_can_deal_damage(g, &biter));
        // A drop that waits for what the mod's code says.
        let (nobody, who) = (Ref::<npc::Object>::default(), me(g));
        // The third one of those that ask: the digger's two come first.
        assert!(!mods::marked(g, 2, nobody.clone(), who.clone()));
        g.npc.downed_golem_boss.set(true);
        assert!(mods::marked(g, 2, nobody, who));
        let snack = g.mods.loaded.items().find(|(_, i)| i.key == "full_test:snack").unwrap();
        assert_eq!((snack.1.frames, snack.1.hold), ([3, 5, 0], [-5, 2]));
        assert!(g.item_id_sets.item_no_gravity.get().at(snack.0 as usize).get());
    });
}

#[test]
fn what_is_in_a_bag() {
    full("bag", |g| {
        let pouch = number(g, What::Item, "pouch");
        let (c, p) = (&g.mods.loaded.content, me(g));
        assert_eq!(c.starts, [(pouch, 2)]);
        assert_eq!(c.potions.get(&number(g, What::Npc, "grub")), Some(&499));
        let inv = p.inventory.get();
        (0..inv.len() as usize).for_each(|n| inv.at(n).set(trs_game::state::item::new(g)));
        // Everything that came into the other places or lies on the ground, by kind; and it is gone.
        let lying = |g: &Game| {
            let mut all = std::collections::BTreeMap::new();
            let ground = (0..400).map(|n| g.main.item.get().at(n).get().inner.get());
            for i in ground.chain((0..inv.len() as usize).filter(|n| *n != 10).map(|n| inv.at(n).get())) {
                if i.type_.get() > 0 && i.stack.get() > 0 {
                    *all.entry(i.type_.get()).or_insert(0) += i.stack.get();
                    trs_game::state::item::turn_to_air(g, &i);
                }
            }
            all
        };
        let hold = |g: &Game, kind: i32, n: i32| {
            trs_game::given::item_set_defaults(g, &inv.at(10).get(), kind, Default::default());
            inv.at(10).get().stack.set(n);
            g.main.mouse_right.set(true);
            g.main.mouse_right_release.set(true);
        };
        lying(g);
        hold(g, pouch, 2);
        trs_game::state::item_slot::right_click(g, inv.clone(), 0, 10);
        let got = lying(g);
        println!("{got:?}");
        assert_eq!(inv.at(10).get().stack.get(), 1);
        assert_eq!([20, 703, number(g, What::Item, "snack")].iter().filter(|k| got.contains_key(k)).count(), 1);
        assert_eq!((got.get(&8), got.get(&23), got.get(&178), got.get(&166)), (Some(&4), None, None, Some(&2)));
        assert!([71, 72, 73].iter().any(|c| got.contains_key(c)));
        g.npc.downed_golem_boss.set(true);
        p.stat_life.set(7);
        g.main.mouse_right_release.set(true);
        trs_game::state::item_slot::right_click(g, inv.clone(), 0, 10);
        let got = lying(g);
        assert_eq!((got.get(&8), got.get(&23), got.get(&178), inv.at(10).get().type_.get()), (None, Some(&7), Some(&1), 0));
        // One of vanilla's, without what the mod takes out of it.
        for _ in 0..8 {
            hold(g, 3318, 1);
            trs_game::state::item_slot::right_click(g, inv.clone(), 0, 10);
            let got = lying(g);
            assert!(got.get(&179) == Some(&5) && got.len() > 1 && !got.contains_key(&2585), "{got:?}");
        }
    });
}

#[test]
fn what_falls_and_what_is_made() {
    use trs_game::state::{main, recipe};
    full("falls", |g| {
        let (c, p) = (&g.mods.loaded.content, me(g));
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(8000.0, 8000.0));
        main::set_game_mode(g, 0);
        let kill = |kind: i32, ai: f32| {
            let n = g.main.npc.get().at(0).get();
            npc::set_defaults(g, &n, kind, Default::default());
            n.active.set(true);
            n.position.set(p.position.get());
            n.ai.get().at(3).set(ai);
            n.player_interaction.get().at(0).set(true);
            npc::npc_loot(g, &n);
            n.active.set(false);
            let mut all = std::collections::BTreeMap::new();
            for i in (0..400).map(|n| g.main.item.get().at(n).get().inner.get()).filter(|i| i.type_.get() > 0) {
                *all.entry(i.type_.get()).or_insert(0) += i.stack.get();
                item::turn_to_air(g, &i);
            }
            all
        };
        let digger = number(g, What::Npc, "digger");
        let mut skull = false;
        for remix in [false, true] {
            g.main.remix_world.set(remix);
            for _ in 0..60 {
                let got = kill(digger, 0.0);
                assert_eq!([20, 703].iter().filter(|k| got.contains_key(k)).count(), 1, "one of two: {got:?}");
                // One in fifty each, and still there is always one.
                assert!([22, 704].iter().any(|k| got.get(k) == Some(&3)), "at least one: {got:?}");
                assert_eq!((got.contains_key(&178), got.contains_key(&180)), (remix, !remix), "{got:?}");
                skull |= [1273, 1313, 4993].iter().any(|k| got.contains_key(k));
                assert!(!got.contains_key(&179));
            }
        }
        g.main.remix_world.set(false);
        assert!(skull, "nothing of Skeletron's");
        // Angry Bones leave nothing before Skeletron.
        g.npc.downed_boss3.set(true);
        assert!(kill(21, 0.0).contains_key(&999) && kill(31, 0.0).contains_key(&999) && !kill(3, 0.0).contains_key(&999));
        assert!(kill(3, 7.0).contains_key(&179));
        assert!(c.drops.iter().any(|d| d.npc == 0 && d.hidden));

        let of = |kind: i32| (0..g.recipe.num_recipes.get() as usize).map(|i| g.main.recipe.get().at(i).get()).filter(|r| r.create_item.get().type_.get() == kind).collect::<Vec<_>>();
        let with = |r: &Ref<recipe::Object>| r.required_item.get().to_list().to_vec().iter().map(|i| (i.type_.get(), i.stack.get())).take_while(|i| i.0 > 0).collect::<Vec<_>>();
        let amber: Vec<_> = of(999).into_iter().filter(|r| (3..6).contains(&r.create_item.get().stack.get())).collect();
        assert_eq!(amber.len(), 3);
        let may = |n: usize| trs_game::mods::may_make(g, amber[n].clone(), p.clone());
        assert_eq!((may(0), may(1), may(2)), (false, true, false));
        let t = g.grid.at(505, 502);
        t.liquid.set(255);
        trs_game::state::tile::liquid_type_i32(g, t, 3);
        g.main.remix_world.set(true);
        assert_eq!((may(0), may(1), may(2)), (true, true, true));
        t.liquid.set(0);
        // Any food: a carrot and an apple too.
        let food = g.recipe_group.recipe_groups.get().get(&amber[1].accepted_groups.get().at(0).get());
        assert!([357, 4009, 5042].iter().all(|k| food.valid_items.get().contains(k)) && !food.valid_items.get().contains(&23));
        assert!(of(178).iter().any(|r| with(r) == [(23, 9)] && r.not_decraftable.get()) && of(180).iter().any(|r| with(r) == [(23, 9)]));
        // Vanilla's, changed.
        assert!(of(24).is_empty());
        assert!(of(8).iter().all(|r| with(r).last() == Some(&(178, 2))));
        let b = &of(55)[0];
        println!("{:?}", with(b));
        assert_eq!((with(b)[1], with(b)[2].1, b.create_item.get().stack.get(), b.accepted_groups.get().at(0).get() >= 0), ((19, 8), 6, 2, true));
        assert!([401, 402].iter().all(|k| of(*k)[0].required_tile.get() == 16));
        let to = g.item_id_sets.shimmer_transform_to_item.get();
        assert_eq!((to.at(178).get(), to.at(23).get()), (180, 180));
    });
}

/// A pylon of a mod: one of its kind may stand, the list of pylons has it, it carries to another, and it falls with its item.
#[test]
fn a_pylon_of_its_own() {
    full("pylon", |g| {
        let (tile, thing) = (number(g, What::Tile, "ember_pylon"), number(g, What::Item, "ember_pylon_item"));
        let known = g.mods.loaded.tile(tile).unwrap();
        assert_eq!((known.like, known.light, known.pylon.map(|p| p.npcs)), (597, Some([1.0, 0.5, 0.2]), Some(0)));
        assert_eq!((known.crystal.as_ref().map(|c| c.1), known.sign.is_some()), (Some((30, 368)), true));
        assert_eq!(an_item(g, thing).create_tile.get(), tile);
        assert!(g.mods.loaded.content.sales.iter().filter(|s| s.item == thing).count() > 20);
        // Ground under both places, near the one who plays (8000, 8000 is the tile 500, 500).
        for x in 480..620 {
            let t = g.grid.at(x, 505);
            t.type_.set(1);
            t.s_tile_header.set(32);
        }
        let may = |x: i32| tile_object::can_place(g, x, 504, tile, 0, 1, &mut Default::default(), false, None);
        let ticks = || (0..25).for_each(|_| mods::pylons::tick(g));
        let list = || { let l = g.main.pylon_system.get().pylons.get(); (0..l.count()).map(|n| l.get(n)).map(|p| (p.position_in_tiles.x, p.position_in_tiles.y, p.type_of_pylon)).collect::<Vec<_>>() };
        assert!(may(502));
        assert!(world_gen::place_object(g, 502, 504, tile, false, 0, 0, -1, -1));
        ticks();
        assert_eq!(list(), [(501, 501, 11)]);
        assert!(!may(510), "one of its kind");
        // Vanilla makes its list anew: ours is in it again after the tick.
        teleport_pylons_system::request_immediate_update(g, &g.main.pylon_system.get());
        ticks();
        assert_eq!(list(), [(501, 501, 11)]);
        // It stays when it is looked at whether it can.
        world_gen::tile_frame(g, 502, 504, false, false);
        assert_eq!(g.grid.at(502, 504).type_.get() as i32, tile);
        // From itself to itself: away a little, then back at it.
        me(g).position.set(Vector2::new_f32_f32(8064.0, 8000.0));
        let to = g.main.pylon_system.get().pylons.get().get(0);
        assert!(mods::pylons::travel(g, to, 0));
        let at = me(g).position.get();
        assert!((at.x - (501.0 * 16.0 + 8.0)).abs() < 32.0, "{at:?}");
        // From far away it does not carry.
        me(g).position.set(Vector2::new_f32_f32(16000.0, 8000.0));
        assert!(mods::pylons::travel(g, to, 0));
        assert_eq!(me(g).position.get().x, 16000.0);
        me(g).position.set(Vector2::new_f32_f32(8000.0, 8000.0));
        // Broken: all of it goes, one item falls, and another may be placed.
        world_gen::kill_tile(g, 502, 503, false, false, false);
        world_gen::tile_frame(g, 502, 504, false, false);
        ticks();
        assert_eq!((list(), g.grid.at(501, 501).s_tile_header.get() & 32), (vec![], 0));
        let fell = (0..400).map(|n| g.main.item.get().at(n).get().inner.get()).filter(|i| i.type_.get() == thing && i.stack.get() == 1).count();
        assert_eq!(fell, 1);
        assert!(may(510));
    });
}
