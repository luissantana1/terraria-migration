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
fn between_the_hotbar_and_the_bag() {
    use trs_game::commands::run;
    deep("side", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        let is = |n: usize| (bag.at(n).get().type_.get(), bag.at(n).get().stack.get());
        give(g, &bag.at(2).get(), 9, 50);
        give(g, &bag.at(10).get(), 4, 1);
        give(g, &bag.at(30).get(), 9, 9990);
        bag.at(2).get().favorited.set(true);
        // Onto its kind, the rest into the last empty slot, with its mark.
        assert!(run(g, &p, 34, [2, 0, 0]));
        assert_eq!((is(2), is(49), is(30)), ((0, 0), (9, 41), (9, 9999)));
        assert!(bag.at(49).get().favorited.get());
        assert!(run(g, &p, 34, [49, 0, 0]));
        assert_eq!((is(0), is(49)), ((9, 41), (0, 0)));
        // Not with something in the hand, not without room, and never coins, ammunition or nothing.
        give(g, &g.main.mouse_item.get(), 3, 1);
        run(g, &p, 34, [0, 0, 0]);
        assert_eq!(is(0), (9, 41));
        g.main.mouse_item.set(item::new(g));
        // Another kind: two of the same would stack.
        (1..10).for_each(|n| give(g, &bag.at(n).get(), 1, 1));
        run(g, &p, 34, [10, 0, 0]);
        assert_eq!(is(10), (4, 1));
        assert!(!run(g, &p, 34, [50, 0, 0]) && !run(g, &p, 34, [-1, 0, 0]) && !run(g, &p, 34, [20, 0, 0]));
    });
}

#[test]
fn two_slots_change_places() {
    use trs_game::commands::run;
    deep("exchange", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let (bag, bank) = (p.inventory.get(), p.bank.get().item.get());
        let is = |a: &trs_worldgen::rt::Arr<Item>, n: usize| (a.at(n).get().type_.get(), a.at(n).get().stack.get());
        give(g, &bag.at(2).get(), 9, 50);
        give(g, &bag.at(21).get(), 4, 1);
        bag.at(2).get().favorited.set(true);
        // Two items, and back; nothing with nothing, a slot with itself, a shop.
        assert!(run(g, &p, 35, [0, 21, 2]));
        assert_eq!((is(&bag, 2), is(&bag, 21)), ((4, 1), (9, 50)));
        assert!(run(g, &p, 35, [0, 21, 2]));
        assert!(!run(g, &p, 35, [0, 20, 5]) && !run(g, &p, 35, [0, 2, 2]) && !run(g, &p, 35, [15, 0, 2]));
        assert!(run(g, &p, 35, [0, 20, 2]));
        assert_eq!((is(&bag, 2), is(&bag, 20), bag.at(20).get().favorited.get()), ((0, 0), (9, 50), true));
        // Within the hotbar too. No wood among the ammunition; into the piggy bank only while it is open.
        give(g, &bag.at(4).get(), 9, 7);
        assert!(run(g, &p, 35, [0, 6, 4]));
        run(g, &p, 35, [2, 54, 6]);
        run(g, &p, 35, [4, 3, 6]);
        assert_eq!((is(&bag, 6), is(&bag, 54), is(&bank, 3)), ((9, 7), (0, 0), (0, 0)));
        p.chest.set(-2);
        assert!(run(g, &p, 35, [4, 3, 6]));
        assert_eq!((is(&bag, 6), is(&bank, 3)), ((0, 0), (9, 7)));
        // Neither of them in the hotbar: the bag and the bank, and of one kind the other one is filled.
        assert!(run(g, &p, 35, [0, 21, 4 << 16 | 3]));
        assert_eq!((is(&bag, 21), is(&bank, 3)), ((9, 7), (4, 1)));
        assert!(run(g, &p, 35, [0, 21, 20]));
        assert_eq!((is(&bag, 21), is(&bag, 20)), ((0, 0), (9, 57)));
        assert!(!run(g, &p, 35, [0, 21, 4 << 16 | 200]) && !run(g, &p, 35, [0, 21, -1]));
    });
}

#[test]
fn a_favourite_is_marked() {
    use trs_game::commands::run;
    deep("favourite", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        give(g, &bag.at(12).get(), 9, 50);
        for want in [true, false] {
            assert!(run(g, &p, 2, [0, 12, 3]));
            assert_eq!((bag.at(12).get().favorited.get(), bag.at(12).get().stack.get()), (want, 50));
        }
        assert!(!run(g, &p, 2, [0, 13, 3]) && !bag.at(13).get().favorited.get());
    });
}

#[test]
fn into_the_trash() {
    use trs_game::commands::run;
    deep("trash", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        let trash = || (p.trash_item.get().type_.get(), p.trash_item.get().stack.get());
        give(g, &bag.at(12).get(), 9, 50);
        bag.at(12).get().favorited.set(true);
        assert!(!run(g, &p, 5, [0, 12, 3]));
        assert_eq!((bag.at(12).get().stack.get(), trash().0), (50, 0), "a favourite stays");
        bag.at(12).get().favorited.set(false);
        assert!(run(g, &p, 5, [0, 12, 3]));
        assert_eq!((bag.at(12).get().type_.get(), trash()), (0, (9, 50)));
        // An empty slot does not take the place of what lies there.
        assert!(!run(g, &p, 5, [0, 12, 3]));
        assert_eq!(trash(), (9, 50));
        // A click with Shift takes it back.
        assert!(run(g, &p, 30, [6, 0, 1 | 1 << 4]));
        assert_eq!(((0..50).map(|n| bag.at(n).get()).filter(|i| i.type_.get() == 9).map(|i| i.stack.get()).sum::<i32>(), trash().0), (50, 0));
    });
}

#[test]
fn a_recipe_is_made_into_the_bag() {
    use trs_game::commands::run;
    deep("make", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        (0..58).for_each(|n| give(g, &bag.at(n).get(), 0, 0));
        let count = |kind: i32| (0..58).map(|n| bag.at(n).get()).filter(|i| i.type_.get() == kind).map(|i| i.stack.get()).sum::<i32>();
        // Torches: a gel and a wood give three, without a station. The wooden sword does not stack and needs a work bench.
        let of = |kind: i32| (0..g.recipe.num_recipes.get()).find(|n| g.main.recipe.get().at(*n as usize).get().create_item.get().type_.get() == kind).unwrap();
        let torch = of(8);
        give(g, &bag.at(10).get(), 9, 14);
        give(g, &bag.at(11).get(), 23, 12);
        assert!(run(g, &p, 39, [torch, 1, 0]));
        assert_eq!((count(8), count(9), count(23), g.main.mouse_item.get().type_.get()), (3, 13, 11, 0));
        assert!(run(g, &p, 39, [torch, 10, 0]));
        assert_eq!((count(8), count(9), count(23)), (33, 3, 1));
        assert!(run(g, &p, 39, [torch, 10, 0]), "as many as there is gel for");
        assert_eq!((count(8), count(9), count(23)), (36, 2, 0));
        assert!(!run(g, &p, 39, [torch, 1, 0]));
        let sword = of(24);
        give(g, &bag.at(10).get(), 9, 30);
        assert!(!run(g, &p, 39, [sword, 1, 0]), "no work bench");
        p.adj_tile.get().at(18).set(true);
        assert!(run(g, &p, 39, [sword, 1, 0]));
        assert_eq!((count(24), g.main.mouse_item.get().type_.get()), (1, 0));
        // No room: nothing is used up.
        for n in 0..58 {
            if bag.at(n).get().type_.get() == 0 {
                give(g, &bag.at(n).get(), 4, 1);
            }
        }
        let wood = count(9);
        assert!(!run(g, &p, 39, [sword, 1, 0]));
        assert_eq!(count(9), wood);
    });
}

#[test]
fn the_hotbar_and_the_row_under_it_turn() {
    use trs_game::commands::run;
    deep("rows", |g, _| {
        let p = g.main.player.get().at(0).get();
        // The bag is closed.
        g.main.player_inventory.set(false);
        let bag = p.inventory.get();
        (0..20).for_each(|n| give(g, &bag.at(n).get(), 0, 0));
        assert!(!run(g, &p, 38, [0; 3]), "nothing there");
        give(g, &bag.at(0).get(), 9, 5);
        bag.at(0).get().favorited.set(true);
        give(g, &bag.at(10).get(), 3, 7);
        give(g, &bag.at(19).get(), 2, 8);
        give(g, &bag.at(20).get(), 4, 1);
        let kinds = || [0, 9, 10, 19, 20].map(|n| bag.at(n).get().type_.get());
        assert!(run(g, &p, 38, [0; 3]));
        assert_eq!((kinds(), bag.at(10).get().favorited.get()), ([3, 2, 9, 0, 4], true));
        assert!(run(g, &p, 38, [0; 3]));
        assert_eq!(kinds(), [9, 0, 3, 2, 4]);
        // Not in the middle of a use.
        p.item_animation.set(5);
        assert!(!run(g, &p, 38, [0; 3]));
    });
}

#[test]
fn an_item_is_used_from_the_bag() {
    use trs_game::commands::run;
    use trs_game::state::player_selected_item_state;
    deep("use", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        // Wood is not used but taken into the hand, one by one, as by a right click; nothing is chosen. With nothing there nothing happens.
        give(g, &bag.at(12).get(), 9, 5);
        for n in 1..3 {
            assert!(run(g, &p, 37, [0, 12, 0]));
            let hand = g.main.mouse_item.get();
            assert_eq!((hand.type_.get(), hand.stack.get(), bag.at(12).get().stack.get()), (9, n, 5 - n));
        }
        g.main.mouse_item.set(trs_game::state::item::new(g));
        assert!(!run(g, &p, 37, [0, 15, 0]));
        let state = || p.selected_item_state.get();
        assert_eq!((state().selected, state().buffered), (0, -1));
        // An ironskin potion is the chosen one for one use, and then the hotbar's slot again.
        give(g, &bag.at(20).get(), 292, 5);
        assert!(run(g, &p, 37, [0, 20, 0]));
        assert!(!run(g, &p, 37, [0, 20, 0]), "one after the other");
        let update = || {
            let mut s = state();
            player_selected_item_state::update(g, &mut s);
            p.selected_item_state.set(s);
        };
        trs_game::quality::player_start(g, &p);
        update();
        assert_eq!((state().selected, g.player_input.fast_use_memory.get().should_fast_use), (20, true));
        trs_game::quality::player_start(g, &p);
        update();
        assert_eq!((state().selected, g.player_input.fast_use_memory.get().should_fast_use), (0, false));
        // A helmet is put on.
        give(g, &bag.at(21).get(), 89, 1);
        assert!(run(g, &p, 37, [0, 21, 0]));
        assert_eq!(p.armor.get().at(0).get().type_.get(), 89);
        // A staff is used too, and its minion comes to him, wherever the pointer is.
        give(g, &bag.at(22).get(), 1309, 1);
        g.main.mouse_x.set(-900);
        assert!(run(g, &p, 37, [0, 22, 0]));
        trs_game::quality::player_start(g, &p);
        update();
        let (at, him) = (trs_game::state::main::get_mouse_world(g), p.position.get());
        assert!((at.x - him.x - p.width.get() as f32 / 2.0).abs() <= 2.0 && (at.y - him.y - p.height.get() as f32 / 2.0).abs() <= 2.0);
        assert_eq!(state().selected, 22);
    });
}

#[test]
fn one_key_buys_and_sells() {
    use trs_game::commands::run;
    use trs_game::state::{chest, shopping_settings};
    deep("deal", |g, _| {
        let p = g.main.player.get().at(0).get();
        g.main.player_inventory.set(true);
        let bag = p.inventory.get();
        let count = |kind: i32| (0..58).map(|n| bag.at(n).get()).filter(|i| i.type_.get() == kind).map(|i| i.stack.get()).sum::<i32>();
        give(g, &bag.at(50).get(), 73, 50);
        give(g, &bag.at(20).get(), 9, 50);
        // Without a shop nothing.
        assert!(!run(g, &p, 36, [0, 20, 1]));
        g.main.npc_shop.set(1);
        p.current_shopping_settings.set(shopping_settings::get_not_in_shop(g));
        let shop = g.shop.get().at(1).get();
        chest::setup_shop(g, &shop, 1);
        let kind = shop.item.get().at(0).get().type_.get();
        assert!(run(g, &p, 36, [15, 0, 1]));
        assert_eq!((count(kind), g.main.mouse_item.get().type_.get()), (1, 0));
        // Shift held in the game changes nothing.
        g.shift_key.set(true);
        assert!(run(g, &p, 36, [15, 2, 10]) && g.shift_key.get());
        g.shift_key.set(false);
        assert_eq!(count(shop.item.get().at(2).get().type_.get()), 10);
        // A favourite and the coins stay, the rest of the bag is sold.
        bag.at(20).get().favorited.set(true);
        run(g, &p, 36, [0, 20, 1]);
        assert_eq!(count(9), 50);
        bag.at(20).get().favorited.set(false);
        assert!(run(g, &p, 36, [0, 20, 1]));
        assert_eq!(count(9), 0);
        let gold = count(73);
        run(g, &p, 36, [1, 50, 1]);
        assert_eq!(count(73), gold);
        // Not without money, not with something in the hand.
        (0..58).for_each(|n| bag.at(n).set(item::new(g)));
        run(g, &p, 36, [15, 0, 1]);
        assert_eq!(count(kind), 0);
        give(g, &bag.at(20).get(), 9, 50);
        give(g, &g.main.mouse_item.get(), 3, 1);
        run(g, &p, 36, [0, 20, 1]);
        assert_eq!(count(9), 50);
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
        assert!(drink(&heal) && !drink(&iron) && drink(&bomb), "bombs are used up, and what heals");
        mods::player_tick(g, p.clone());
        assert_eq!(time(), iron.buff_time.get());
        p.potion_delay.set(0);
        player::quick_heal(g, &p);
        assert_eq!((heal.stack.get(), p.stat_life.get()), (0, 200));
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
        assert_eq!((p.stat_life.get(), time(), bank(0).stack.get()), (250, bank(1).buff_time.get(), 0));
        (0..44).for_each(|n| (p.buff_time.get().at(n).set(0), p.buff_type.get().at(n).set(0)).0);
        player::quick_buff(g, &p);
        assert!(time() > 1000 && bank(1).stack.get() == 1);
        assert_eq!(player::quick_mana_get_item_to_use(g, &p).type_.get(), 110);
        // Three of a kind are needed: those of the bag and of the piggy bank count together.
        set("lasting_count", "3");
        for (n, enough) in [(1, false), (2, true)] {
            give(g, &iron, 292, n);
            (0..44).for_each(|n| p.buff_time.get().at(n).set(p.buff_time.get().at(n).get().min(100)));
            mods::player_tick(g, p.clone());
            assert_eq!((drink(&iron), time() > 100), (!enough, enough), "{n}");
        }
        // A wormhole potion of the piggy bank is taken from there.
        give(g, &bank(3), 2997, 1);
        player::take_unity_potion(g, &p);
        assert_eq!(bank(3).stack.get(), 0);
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
fn an_effect_is_taken_away() {
    deep("effects", |g, _| {
        let p = g.main.player.get().at(0).get();
        let (kinds, times) = (p.buff_type.get(), p.buff_time.get());
        // Ironskin, poison, and the baby slime of a staff.
        for (n, kind) in [5, 20, 64].into_iter().enumerate() {
            (kinds.at(n).set(kind), times.at(n).set(600));
        }
        let has = || (0..4).map(|n| kinds.at(n).get()).collect::<Vec<_>>();
        let remove = |kind: i32| trs_game::commands::run(g, &p, 41, [kind, 0, 0]);
        assert!(!remove(20), "a harmful one stays");
        assert!(!remove(0) && !remove(7), "he does not have it");
        assert_eq!(has(), [5, 20, 64, 0]);
        assert!(remove(64));
        assert_eq!(has(), [5, 20, 0, 0]);
        assert!(remove(5));
        assert_eq!(has(), [20, 0, 0, 0]);
    });
}

#[test]
fn a_key_for_the_way_home() {
    deep("home", |g, _| {
        let p = g.main.player.get().at(0).get();
        let bag = p.inventory.get();
        let bit = 1u64 << settings::now(g).iter().position(|k| k.0 == "quality_of_life:quick_recall").unwrap();
        // It is pressed, and the tick after that it is not new any more.
        let press = || {
            settings::pressed(g, 0);
            settings::pressed(g, bit);
            trs_game::quality::player_start(g, &p);
            settings::tick(g);
        };
        let state = || p.selected_item_state.get();
        press();
        assert_eq!((state().buffered, p.delay_use_item.get()), (-1, false), "nothing that takes him home");
        // The potion waits until the sword has struck; the mirror comes before it.
        give(g, &bag.at(0).get(), 4, 1);
        give(g, &bag.at(20).get(), 2350, 3);
        (p.item_time.set(5), p.item_animation.set(5));
        press();
        assert_eq!((state().buffered, p.delay_use_item.get()), (-1, true));
        (p.item_time.set(0), p.item_animation.set(0));
        give(g, &bag.at(30).get(), 50, 1);
        trs_game::quality::player_start(g, &p);
        assert_eq!((state().selected, state().buffered, g.player_input.fast_use_memory.get().should_fast_use), (0, 30, true));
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

/// The summon lists have what the game's bestiary has.
#[test]
fn creatures() {
    use trs_game::creatures::Sort::{self, *};
    use trs_game::state::{boss_bestiary_info_element, i_bestiary_ui_collection_info_provider as rule, npc_net_id_bestiary_info_element as id_element};
    deep("creatures", |g, _| {
        let mut all: Vec<(i32, Sort)> = vec![];
        for e in g.main.bestiary_db.get().entries.get().to_vec() {
            let info: Vec<_> = e.info.get().to_vec();
            let ids: Vec<i32> = info.iter().filter(|i| id_element::is(i)).map(|i| i.npc_net_id_bestiary_info_element_net_id.get()).collect();
            assert_eq!(ids.len(), 1);
            // Ducks, the grebe, the seagull and the Old Man have several rules.
            let sort = match e.ui_info_provider.get().kind.get() {
                rule::KIND_TOWN_NPCUI_COLLECTION_INFO_PROVIDER => Town,
                rule::KIND_CRITTER_UI_COLLECTION_INFO_PROVIDER | rule::KIND_GOLD_CRITTER_UI_COLLECTION_INFO_PROVIDER => Friendly,
                _ if [37, 362, 364, 602, 608].contains(&ids[0]) => Friendly,
                _ if info.iter().any(boss_bestiary_info_element::is) => Boss,
                _ => Enemy,
            };
            all.push((ids[0], sort));
        }
        let mut ours: Vec<_> = trs_game::creatures::all().collect();
        (all.sort_by_key(|a| a.0), ours.sort_by_key(|a| a.0));
        if all != ours {
            for sort in [Town, Friendly, Enemy, Boss] {
                println!("ROW {sort:?} {:?}", all.iter().filter(|a| a.1 == sort).map(|a| a.0).collect::<Vec<_>>());
            }
            panic!("the rows of creatures.rs are not those of the bestiary");
        }
    });
}
