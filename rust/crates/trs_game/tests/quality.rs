//! Quality of life (`trs_game::quality`): each option off, as vanilla, and on.
use std::path::PathBuf;
use trs_game::game::Game;
use trs_game::mods::{self, settings};
use trs_game::state::{item, npc, player, world_gen};
use trs_worldgen::rt::{Rand, Ref};
use trs_worldgen::vals::Vector2;

type Item = Ref<item::Object>;

fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trs-quality-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Worlds")).unwrap();
    d
}
fn deep(name: &'static str, f: impl FnOnce(&Game, &dyn Fn(&str, &str)) + Send + 'static) {
    let of = move || {
        let d = fresh(name);
        let mut g = Game::start(d.to_str().unwrap());
        g.initialize(Rand::new(1));
        g.main.my_player.set(0);
        g.main.net_mode.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        (60..640).for_each(|x| assert!(world_gen::place_tile(&g, x, 300, 1, true, false, -1, 0)));
        let p = g.main.player.get().at(0).get();
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(150.0 * 16.0, 300.0 * 16.0 - 42.0));
        let set = |key: &str, v: &str| {
            settings::save(&d.join("Mods"), &format!("quality_of_life:{key}"), Some(v.into())).unwrap();
            settings::tick(&g);
        };
        f(&g, &set);
        std::fs::remove_dir_all(&d).unwrap();
    };
    if let Err(e) = std::thread::Builder::new().stack_size(1 << 28).spawn(of).unwrap().join() {
        if let Some(e) = e.downcast_ref::<trs_worldgen::rt::Exception>() {
            println!("an exception of the game: {}", e.0);
        }
        std::panic::resume_unwind(e);
    }
}
fn give(g: &Game, at: &Item, kind: i32, n: i32) {
    trs_game::given::item_set_defaults(g, at, kind, Default::default());
    at.stack.set(n);
}
fn kind(g: &Game, x: i32, y: i32) -> i32 {
    let t = g.grid.at(x, y);
    if t.s_tile_header.get() & 32 != 0 { t.type_.get() as i32 } else { -1 }
}

/// The key of the list and a right click: the tile goes in, and with the next click out.
#[test]
fn vein_tile() {
    deep("vein-tile", |g, set| {
        let p = g.main.player.get().at(0).get();
        let file = PathBuf::from(g.save_path().0.as_deref().unwrap()).join("Mods/settings.txt");
        let t = g.grid.at(200, 310);
        (t.s_tile_header.set(t.s_tile_header.get() | 32), t.type_.set(1));
        let bit = 1u64 << (settings::now(g).iter().position(|k| k.0 == "quality_of_life:vein_tile").unwrap());
        let listed = || settings::list(g, "quality_of_life:vein_list").unwrap().contains(&1);
        // One tick; whether the click is still there for the game afterwards.
        let tick = |key: bool, right: bool, x: i32| {
            settings::pressed(g, if key { bit } else { 0 });
            trs_game::input::press(g, &p, if right { &["MouseRight"] } else { &[] });
            g.main.screen_position.set(Vector2::new_f32_f32(x as f32 * 16.0 - 100.0, 310.0 * 16.0 - 100.0));
            (g.main.mouse_x.set(108), g.main.mouse_y.set(108));
            mods::player_start(g, p.clone());
            settings::tick(g);
            g.main.mouse_right.get()
        };
        assert!(tick(true, true, 200) && !listed(), "Vein Mining is off");
        tick(false, false, 200);
        set("vein", "true");
        assert!(tick(false, true, 200) && !listed(), "without the key");
        tick(false, false, 200);
        assert!(!tick(true, true, 200) && listed());
        assert!(std::fs::read_to_string(&file).unwrap().contains(",DesertFossil,Stone"));
        // Held on, it is still the same click, also when the key is up already.
        assert!(!tick(true, true, 200) && !tick(false, true, 200) && listed());
        tick(true, false, 200);
        assert!(!tick(true, true, 200) && !listed(), "the second click");
        assert!(!std::fs::read_to_string(&file).unwrap().contains("vein_list"), "it is as at first");
        // Air.
        tick(true, false, 201);
        let before = settings::list(g, "quality_of_life:vein_list").unwrap();
        tick(true, true, 201);
        assert_eq!(settings::list(g, "quality_of_life:vein_list").unwrap(), before);
    });
}

/// In the real game the window with the settings is another program, which only writes the file.
#[test]
fn set_by_another_program() {
    deep("other", |g, _| {
        let file = PathBuf::from(g.save_path().0.as_deref().unwrap()).join("Mods/settings.txt");
        let range = || {
            (0..15).for_each(|_| settings::tick(g));
            mods::quality(g, 3)
        };
        assert_eq!(range(), 0);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "quality_of_life:magnet\ttrue\n").unwrap();
        assert_eq!(range(), 400);
        std::fs::write(&file, "").unwrap();
        assert_eq!(range(), 0);
    });
}

#[test]
fn stacks() {
    deep("stacks", |g, set| {
        let p = g.main.player.get().at(0).get();
        let at = |n: usize| p.inventory.get().at(n).get();
        let (sword, other) = (at(0), at(1));
        let put = || {
            for (i, prefix) in [(&sword, 39), (&other, 81)] {
                give(g, i, 4, 1);
                assert!(trs_game::given::item_prefix_i32(g, i, prefix), "damaged, and legendary");
            }
        };
        put();
        assert_eq!(sword.max_stack.get(), 9999, "vanilla's own");
        assert!(!item::can_stack(g, sword.clone(), other.clone()) && sword.prefix.get() == 39);
        set("stack_all", "true");
        assert!(item::can_stack(g, sword.clone(), other.clone()));
        assert_eq!((sword.prefix.get(), other.prefix.get(), sword.damage.get() == other.damage.get(), sword.stack.get()), (81, 81, true, 1));
        put();
        assert!(item::can_stack(g, other.clone(), sword.clone()) && sword.prefix.get() == 81);
        // Of another kind never.
        give(g, &other, 6, 1);
        assert!(!item::can_stack(g, sword.clone(), other.clone()));
    });
}

#[test]
fn hotbar_swap() {
    use trs_game::commands::run;
    deep("swap", |g, set| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let (bag, bank) = (p.inventory.get(), p.bank.get().item.get());
        let is = |a: &trs_worldgen::rt::Arr<Item>, n: usize| (a.at(n).get().type_.get(), a.at(n).get().stack.get());
        give(g, &bag.at(2).get(), 4, 1);
        give(g, &bag.at(20).get(), 9, 5);
        // Off: the key chooses the slot.
        assert!(run(g, &p, 31, [0, 20, 2]));
        assert_eq!((is(&bag, 2), is(&bag, 20), p.change_item.get()), ((4, 1), (9, 5), 2));
        p.change_item.set(-1);
        set("hotbar_swap", "true");
        bag.at(20).get().favorited.set(true);
        assert!(run(g, &p, 31, [0, 20, 2]));
        assert_eq!((is(&bag, 2), is(&bag, 20), p.change_item.get(), bag.at(2).get().favorited.get()), ((9, 5), (4, 1), -1, true));
        // Into an empty hotbar slot, and nothing is there twice.
        run(g, &p, 31, [0, 20, 7]);
        assert_eq!((is(&bag, 7), is(&bag, 20)), ((4, 1), (0, 0)));
        // An empty slot, or the slot itself: the key chooses.
        run(g, &p, 31, [0, 20, 5]);
        assert_eq!(p.change_item.get(), 5);
        // The piggy bank: only while it is open; of one kind the hotbar's is filled first, and the mark of a favourite is gone.
        give(g, &bank.at(3).get(), 9, 9996);
        p.chest.set(-1);
        run(g, &p, 31, [4, 3, 2]);
        assert_eq!(is(&bag, 2), (9, 5));
        p.chest.set(-2);
        run(g, &p, 31, [4, 3, 2]);
        assert_eq!((is(&bag, 2), is(&bank, 3)), ((9, 9999), (9, 2)));
        run(g, &p, 31, [4, 3, 2]);
        assert_eq!((is(&bag, 2), is(&bank, 3), bag.at(2).get().favorited.get()), ((9, 2), (9, 9999), false));
        // No wood among the ammunition; not while an item is in use or in the hand; not with the inventory shut.
        give(g, &bag.at(54).get(), 40, 50);
        run(g, &p, 31, [2, 54, 2]);
        assert_eq!((is(&bag, 2), is(&bag, 54)), ((9, 2), (40, 50)));
        let stays = |why: &str| {
            run(g, &p, 31, [4, 3, 7]);
            assert_eq!((is(&bag, 7), is(&bank, 3)), ((4, 1), (9, 9999)), "{why}");
        };
        p.item_animation.set(5);
        stays("in use");
        p.item_animation.set(0);
        give(g, &g.main.mouse_item.get(), 3, 1);
        stays("in the hand");
        g.main.mouse_item.set(item::new(g));
        g.main.player_inventory.set(false);
        stays("shut");
        g.main.player_inventory.set(true);
        // Nor in a shop, nor out of the row.
        assert!(run(g, &p, 31, [15, 0, 7]) && !run(g, &p, 31, [4, 3, 10]) && !run(g, &p, 31, [4, 3, -1]));
        assert_eq!(is(&bag, 7), (4, 1));
        run(g, &p, 31, [4, 3, 7]);
        assert_eq!((is(&bag, 7), is(&bank, 3)), ((9, 9999), (4, 1)));
    });
}

#[test]
fn magnet() {
    deep("magnet", |g, set| {
        let p = g.main.player.get().at(0).get();
        let i = item::new(g);
        give(g, &i, 9, 1);
        let range = || player::get_item_grab_range_item(g, &p, i.clone());
        let vanilla = range();
        set("magnet_range", "50");
        assert_eq!(range(), vanilla);
        set("magnet", "true");
        assert_eq!(range(), vanilla + 800);
    });
}

#[test]
fn growth() {
    deep("growth", |g, set| {
        (200..240).for_each(|x| g.grid.at(x, 300).type_.set(2));
        let grown = || {
            (0..20).filter(|n| {
                let x = 200 + n * 2;
                let t = g.grid.at(x, 299);
                t.s_tile_header.set(t.s_tile_header.get() | 32);
                (t.type_.set(82), t.frame_x.set(0));
                mods::tile_tick(g, x, 299);
                kind(g, x, 299) == 83
            }).count()
        };
        assert_eq!(grown(), 0);
        set("fast_growth", "true");
        assert!(grown() >= 18);
        // A sapling on grass, with room above.
        (300..330).for_each(|x| g.grid.at(x, 300).type_.set(2));
        g.main.world_surface.set(400.0);
        let trees = (302..328).step_by(6).filter(|&x| {
            for y in [298, 299] {
                let t = g.grid.at(x, y);
                (t.s_tile_header.set(t.s_tile_header.get() | 32), t.type_.set(20), t.frame_y.set(if y == 298 { 0 } else { 18 }), t.frame_x.set(0));
            }
            mods::tile_tick(g, x, 299);
            kind(g, x, 299) == 5
        }).count();
        assert!(trees >= 4, "{trees}");
    });
}

#[test]
fn potions() {
    deep("potions", |g, set| {
        let p = g.main.player.get().at(0).get();
        (p.stat_life_max.set(400), p.stat_life_max2.set(400), p.stat_life.set(100));
        let bank = |n: i32| p.bank.get().item.get().at(n as usize).get();
        let (heal, iron) = (p.inventory.get().at(0).get(), p.inventory.get().at(1).get());
        let drink = |i: &Item| player::can_consume_consumable_item(g, &p, i.clone());
        (give(g, &heal, 28, 2), give(g, &iron, 292, 2));
        let bomb = p.inventory.get().at(2).get();
        give(g, &bomb, 166, 5);
        player::quick_heal(g, &p);
        assert_eq!((heal.stack.get(), p.stat_life.get()), (1, 150));
        player::quick_buff(g, &p);
        assert_eq!(iron.stack.get(), 1);
        let time = || (0..44).find(|n| p.buff_type.get().at(*n).get() == 5).map(|n| p.buff_time.get().at(n).get()).unwrap_or(0);
        (0..44).for_each(|n| p.buff_time.get().at(n).set(p.buff_time.get().at(n).get().min(100)));
        mods::player_tick(g, p.clone());
        assert_eq!(time(), 100, "vanilla's runs out");

        set("lasting_potions", "true");
        assert!(!drink(&heal) && !drink(&iron) && drink(&bomb), "bombs are used up");
        mods::player_tick(g, p.clone());
        assert_eq!(time(), iron.buff_time.get());
        p.potion_delay.set(0);
        player::quick_heal(g, &p);
        assert_eq!((heal.stack.get(), p.stat_life.get()), (1, 200));
        // From the piggy bank only with its own option.
        (give(g, &bank(0), 28, 1), give(g, &bank(1), 292, 1), give(g, &bank(2), 110, 1));
        (item::turn_to_air(g, &heal), item::turn_to_air(g, &iron));
        (0..44).for_each(|n| p.buff_time.get().at(n).set(p.buff_time.get().at(n).get().min(100)));
        p.potion_delay.set(0);
        player::quick_heal(g, &p);
        mods::player_tick(g, p.clone());
        assert_eq!((p.stat_life.get(), time()), (200, 100));
        set("lasting_bank", "true");
        player::quick_heal(g, &p);
        mods::player_tick(g, p.clone());
        assert_eq!((p.stat_life.get(), time(), bank(0).stack.get()), (250, bank(1).buff_time.get(), 1));
        (0..44).for_each(|n| (p.buff_time.get().at(n).set(0), p.buff_type.get().at(n).set(0)).0);
        player::quick_buff(g, &p);
        assert!(time() > 1000 && bank(1).stack.get() == 1);
        assert_eq!(player::quick_mana_get_item_to_use(g, &p).type_.get(), 110);
        // It does nothing without the first one.
        set("lasting_potions", "false");
        assert!(player::quick_mana_get_item_to_use(g, &p).is_null());
    });
}

#[test]
fn recall() {
    deep("recall", |g, set| {
        let p = g.main.player.get().at(0).get();
        let i = p.inventory.get().at(0).get();
        let frames = |kind: i32| {
            give(g, &i, kind, 1);
            mods::use_time(g, p.clone(), i.clone(), i.use_time.get())
        };
        let vanilla = (frames(50), frames(2350), frames(4));
        set("fast_recall", "true");
        assert_eq!((frames(50), frames(2350), frames(4)), (vanilla.0 / 2 + 1, 21, vanilla.2));
        // Its end.
        give(g, &i, 50, 1);
        (p.item_time.set(vanilla.0 / 2), p.item_animation.set(vanilla.0 / 2));
        mods::player_start(g, p.clone());
        assert_eq!((p.item_time.get(), p.item_animation.get()), (0, 0));
    });
}

#[test]
fn tombstones_and_bank_items() {
    deep("bank", |g, set| {
        let p = g.main.player.get().at(0).get();
        let stones = || g.main.projectile.get().to_list().to_vec().into_iter().filter(|x| x.active.get()).count();
        player::drop_tombstone(g, &p, 0, Default::default(), 1);
        assert_eq!(stones(), 1);
        set("no_tombstones", "true");
        player::drop_tombstone(g, &p, 0, Default::default(), 1);
        assert_eq!(stones(), 1);

        // A gold watch, a compass, wire glasses, and the clover that does something.
        for (n, kind) in [17, 393, 3619, 5574].into_iter().enumerate() {
            give(g, &p.bank.get().item.get().at(n).get(), kind, 1);
        }
        let shows = || {
            (p.info_acc_mech_show_wires.set(false), p.acc_watch.set(0), p.acc_compass.set(0));
            player::update_equips(g, &p, 0);
            (p.acc_watch.get(), p.acc_compass.get(), p.info_acc_mech_show_wires.get(), p.has_luck_lucky_clover.get())
        };
        assert_eq!(shows(), (0, 0, false, false));
        set("bank_items", "true");
        assert_eq!(shows(), (3, 1, true, false));
    });
}

#[test]
fn housing() {
    deep("housing", |g, set| {
        // Far from who looks: he stands at 150, the house is at 550 and the guide at 600.
        g.main.day_time.set(true);
        (g.main.right_world.set(1e6), g.main.bottom_world.set(1e6));
        let n = g.main.npc.get().at(0).get();
        let away = || {
            npc::set_defaults(g, &n, 22, Default::default());
            (n.active.set(true), n.homeless.set(false), n.home_tile_x.set(500), n.home_tile_y.set(300));
            n.position.set(Vector2::new_f32_f32(600.0 * 16.0, 300.0 * 16.0 - 40.0));
            npc::ai_007_town_entities(g, &n);
            (n.position.get().x / 16.0) as i32
        };
        assert!(away() >= 599);
        set("fast_housing", "true");
        assert!((away() - 500).abs() < 4);
        // While somebody looks he stays.
        g.main.player.get().at(0).get().position.set(Vector2::new_f32_f32(590.0 * 16.0, 300.0 * 16.0 - 42.0));
        assert!(away() >= 599);
    });
}

#[test]
fn vein() {
    deep("vein", |g, set| {
        let p = g.main.player.get().at(0).get();
        let lay = |kind: u16| {
            for (x, y) in (200..210).flat_map(|x| (310..313).map(move |y| (x, y))).chain([(210, 313), (220, 310)]) {
                let t = g.grid.at(x, y);
                (t.s_tile_header.set(t.s_tile_header.get() | 32), t.type_.set(kind));
            }
        };
        let left = |k: i32| (195..225).flat_map(|x| (305..320).map(move |y| (x, y))).filter(|&(x, y)| kind(g, x, y) == k).count();
        let bit = 1u64 << (settings::now(g).iter().position(|k| k.0 == "quality_of_life:vein_mine").unwrap());
        let strike = |held: bool, pick: i32| {
            settings::pressed(g, if held { bit } else { 0 });
            for _ in 0..40 {
                if kind(g, 200, 310) == -1 { break }
                player::pick_tile(g, &p, 200, 310, pick, -1);
            }
            (0..30).for_each(|_| mods::player_tick(g, p.clone()));
        };
        lay(7);
        strike(true, 100);
        assert_eq!(left(7), 31, "it is off");
        set("vein", "true");
        lay(7);
        strike(false, 100);
        assert_eq!(left(7), 31, "without the key");
        lay(7);
        strike(true, 100);
        assert_eq!(left(7), 1, "only the one that touches nothing is left");
        lay(7);
        set("vein_diagonal", "false");
        strike(true, 100);
        assert_eq!(left(7), 2);
        lay(7);
        set("vein_most", "10");
        strike(true, 100);
        assert_eq!(left(7), 22);
        // Not in the list; then it is.
        (set("vein_most", "500"), set("vein_diagonal", "true"));
        lay(1);
        strike(true, 100);
        assert_eq!(left(1), 31);
        set("vein_list", "Stone");
        lay(1);
        strike(true, 100);
        assert_eq!(left(1), 1);
        // A tile the pickaxe cannot mine stays.
        set("vein_list", "Chlorophyte");
        lay(211);
        strike(true, 40);
        assert_eq!(left(211), 32);
    });
}

/// Journey worlds: every item without research, people and enemies called.
#[test]
fn journey() {
    deep("journey", |g, set| {
        let p = g.main.player.get().at(0).get();
        p.direction.set(1);
        let all = || (0..200).map(|i| g.main.npc.get().at(i).get()).filter(|n| n.active.get()).collect::<Vec<_>>();
        let take = || trs_game::commands::run(g, &p, 30, [29, 757, 1 << 4]);
        let summon = |kind: i32, enemy: i32| trs_game::commands::run(g, &p, 33, [kind, enemy, 0]);
        set("journey", "true");
        assert!(!take() && !summon(1, 1), "in no other world");
        trs_game::state::main::set_game_mode(g, 3);
        p.difficulty.set(3);
        g.main.player_inventory.set(true);
        assert!(take());
        assert_eq!(g.main.mouse_item.get().type_.get(), 757);
        // A slime some way off, in free air.
        assert!(summon(-3, 1));
        let slime = all().pop().unwrap();
        assert_eq!((slime.net_id.get(), slime.type_.get()), (-3, 1));
        assert!((slime.position.get().x - p.position.get().x).abs() > 200.0);
        // The Guide once, wherever he was.
        assert!(summon(22, 0));
        let guide = all().into_iter().find(|n| n.type_.get() == 22).unwrap();
        assert!(guide.homeless.get() && !guide.given_name.get().0.as_deref().unwrap_or_default().is_empty());
        guide.position.set(Vector2::new_f32_f32(1000.0, 1000.0));
        assert!(summon(22, 0));
        assert_eq!(all().len(), 2);
        assert!((guide.position.get().x - p.position.get().x).abs() < 200.0);
        // A boss from beyond the screen.
        assert!(summon(4, 1));
        assert!(all().iter().any(|n| n.type_.get() == 4));
        // One of them alone, then all.
        g.main.mouse_item.set(item::new(g));
        set("journey_items", "false");
        assert!(!take() && summon(1, 1));
        set("journey_items", "true");
        set("journey", "false");
        assert!(!take() && !summon(1, 1) && !summon(17, 0));
    });
}
