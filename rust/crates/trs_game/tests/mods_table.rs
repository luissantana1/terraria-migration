//! What the mod translator makes of its own `test/TableTest`: a tile that keeps an item, the window for it, and rests drawn while they last. `TRS_TABLE` is its
//! translated folder. Without it there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::given;
use trs_game::mods::load::What;
use trs_game::mods::{self, saves, show};
use trs_game::state::{item, player, tile_object, world_gen};
use trs_worldgen::rt::{Rand, Ref, Str};
use trs_worldgen::vals::Vector2;

fn me(g: &Game) -> Ref<player::Object> {
    g.main.player.get().at(0).get()
}
fn look(g: &Game, x: i32, y: i32, held: u8) {
    let mut f = vec![0, 0, held, 0];
    [1920, 1080, 1f32.to_bits() as i32, x, y, 0, 0, 0].iter().for_each(|n| f.extend(n.to_le_bytes()));
    show::look(g, &f).unwrap();
}
fn ticks(g: &Game, n: usize) {
    for _ in 0..n {
        mods::tick(g);
        mods::player_start(g, me(g));
        mods::player_tick(g, me(g));
        mods::after(g);
    }
}
fn words(g: &Game) -> Vec<String> {
    show::now(g).drawn.iter().filter_map(|d| match &d.what { show::DrawnWhat::Letters { text, .. } => Some(text.clone()), show::DrawnWhat::Text(t) => Some(t.clone()), _ => None }).collect()
}
fn says(g: &Game, what: &str) -> bool {
    words(g).iter().any(|w| w.contains(what))
}
fn told(g: &Game, when: &str) {
    println!("---- {when}: {:?}", words(g));
    let notes: Vec<String> = g.mods.notes.borrow_mut().drain(..).map(|n| n.to_string()).collect();
    notes.iter().for_each(|n| println!("NOTE {n}"));
    assert!(!notes.iter().any(|n| n.contains("failed")), "{notes:?}");
}
fn click(g: &Game, x: i32, y: i32) {
    for held in [0, 1, 0] {
        look(g, x, y, held);
        ticks(g, 2);
    }
}
fn pointer(g: &Game) -> (i32, i32) {
    let i = g.main.mouse_item.get();
    (i.type_.get(), i.stack.get())
}

#[test]
fn a_desk_keeps_what_is_put_into_it() {
    let Some(from) = std::env::var_os("TRS_TABLE") else { return println!("TRS_TABLE is not set") };
    let from = std::path::PathBuf::from(from).canonicalize().unwrap();
    let d = std::env::temp_dir().join(format!("trs-table-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Mods")).unwrap();
    std::os::unix::fs::symlink(&from, d.join("Mods").join(from.file_name().unwrap())).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        println!("{}", g.mods.loaded.report.join("\n"));
        g.main.my_player.set(0);
        g.main.net_mode.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        let g = &g;
        for x in 80..140 {
            world_gen::place_tile(g, x, 100, 1, true, true, -1, 0);
        }
        let p = me(g);
        p.active.set(true);
        p.name.set(Str::new("Bea"));
        p.position.set(Vector2 { x: 100.0 * 16.0, y: 97.0 * 16.0 });
        look(g, 0, 0, 0);
        ticks(g, 5);
        told(g, "in the world");
        assert!(words(g).is_empty());
        let kind = g.mods.loaded.number(What::Tile, "table_test:desk_tile").unwrap();
        let mut o = tile_object::Struct::default();
        assert!(tile_object::can_place(g, 101, 99, kind, 0, 1, &mut o, false, None), "no place for the desk");
        assert!(tile_object::place(g, o));
        mods::placed(g, me(g), 101, 99, kind, 0, 1, 0);
        ticks(g, 10);
        assert!(mods::use_tile(g, me(g), 102, 99), "the desk does not open");
        ticks(g, 5);
        told(g, "it is open");
        assert!(says(g, "Turns many 0.5 2.0"), "the window does not count");
        assert!(says(g, "Hard rest 59"), "the rest is not there");
        assert!(says(g, "Hello 0"), "the popup did not come");
        // A part is used up by the use that puts it in, and by no other.
        let lamp = item::new(g);
        given::item_set_defaults(g, &lamp, g.mods.loaded.number(What::Item, "table_test:desk_lamp").unwrap(), Default::default());
        lamp.stack.set(3);
        p.inventory.get().at(0).set(lamp.clone());
        for (left, shines) in [(2, true), (2, false)] {
            p.buff_type.get().at(0).set(0);
            for tick in 0..40 {
                p.control_use_item.set(tick < 2);
                p.release_use_item.set(tick == 0);
                player::item_check(g, &p);
            }
            assert_eq!(lamp.stack.get(), left, "how many are left");
            assert_eq!(p.buff_type.get().at(0).get() == 11, shines, "what it does when it is used up");
        }
        // What is told by functions kept as values comes, is seen in the world, and goes.
        let seen: Vec<bool> = (0..100).map(|_| { ticks(g, 1); show::now(g).drawn.iter().any(|d| matches!(d.what, show::DrawnWhat::Sprite { .. }) && d.place == 1) }).collect();
        assert!(seen.iter().filter(|s| **s).count() > 20 && seen.iter().filter(|s| !**s).count() > 5, "the ward does not come and go: {seen:?}");
        let hand = item::new(g);
        given::item_set_defaults(g, &hand, 9, Default::default());
        hand.stack.set(77);
        g.main.mouse_item.set(hand);
        click(g, 320, 320);
        told(g, "77 wood are put into it");
        assert_eq!(pointer(g).1.min(pointer(g).0), 0, "they are still at the pointer");
        assert!(says(g, "77"));
        // Many items made meanwhile must not take its place.
        ticks(g, 3000);
        told(g, "later");
        assert!(says(g, "77") && !says(g, "Hard rest"), "the item is gone, or the rest is not");
        let (text, _) = saves::world_without(g, || ());
        let f = d.join("Modded/w.wld");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(saves::beside_of(&f), text.unwrap()).unwrap();
        saves::world_loaded(g, &f);
        ticks(g, 10);
        assert!(mods::use_tile(g, me(g), 100, 98), "the desk is not found again");
        ticks(g, 5);
        told(g, "again in the world");
        assert!(says(g, "77"), "what it held was not kept with the world");
        look(g, 0, 0, 0);
        ticks(g, 2);
        click(g, 320, 320);
        assert_eq!(pointer(g), (9, 77), "it does not come out again");
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
