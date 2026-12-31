//! What the mod translator makes of a mod with windows and things at tiles that keep something: `TRS_STORAGE` is the folder with Magic Storage translated and what it
//! needs, for whoever has it. Without it there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::mods::load::What;
use trs_game::mods::{self, saves, show};
use trs_game::state::{item, item_slot, player, tile_object, world_gen};
use trs_game::given;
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
fn items(g: &Game) -> Vec<(i32, i32)> {
    show::now(g).drawn.iter().filter_map(|d| match &d.what { show::DrawnWhat::Item { kind, stack } => Some((*kind, *stack)), _ => None }).collect()
}
/// As vanilla does it with the right button: the object wears its vanilla tile meanwhile.
fn click_on(g: &Game, x: i32, y: i32) -> bool {
    let p = me(g);
    [&p.tile_interact_attempted, &p.release_use_tile, &p.control_use_tile].iter().for_each(|v| v.set(true));
    g.main.player_inventory.set(false);
    player::tile_interactions_check(g, &p, x, y);
    g.main.player_inventory.get()
}
/// As the player puts it, with its lower right tile there.
fn put(g: &Game, name: &str, x: i32, y: i32, style: i32) -> bool {
    let kind = g.mods.loaded.number(What::Tile, &format!("magic_storage:{name}")).unwrap();
    let mut o = tile_object::Struct::default();
    if !tile_object::can_place(g, x, y, kind, style, 1, &mut o, false, None) || !mods::may_place(g, me(g), x, y, kind, style, 1, o.alternate) {
        return false;
    }
    let done = tile_object::place(g, o);
    world_gen::square_tile_frame(g, x, y, true);
    if done {
        mods::placed(g, me(g), x, y, kind, style, 1, o.alternate);
    }
    done
}
fn give(g: &Game, slot: i32, kind: i32, stack: i32) {
    let i = item::new(g);
    given::item_set_defaults(g, &i, kind, Default::default());
    i.stack.set(stack);
    me(g).inventory.get().at(slot as usize).set(i);
}
fn bag(g: &Game, slot: i32) -> (i32, i32) {
    let i = me(g).inventory.get().at(slot as usize).get();
    (i.type_.get(), i.stack.get())
}
fn told(g: &Game, when: &str) {
    println!("---- {when}: {:?} {:?}", words(g), items(g));
    g.mods.notes.borrow_mut().drain(..).for_each(|n| println!("NOTE {n}"));
}

#[test]
fn what_is_stored_stays_and_comes_back() {
    let Some(from) = std::env::var_os("TRS_STORAGE") else { return println!("TRS_STORAGE is not set") };
    let from = std::path::PathBuf::from(from).canonicalize().unwrap();
    let d = std::env::temp_dir().join(format!("trs-storage-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::os::unix::fs::symlink(&from, d.join("Mods")).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        println!("{}", g.mods.loaded.report.join("\n"));
        g.main.my_player.set(0);
        g.main.net_mode.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        let g = &g;
        for x in 80..140 {
            for y in 100..104 {
                world_gen::place_tile(g, x, y, 1, true, true, -1, 0);
            }
        }
        let p = me(g);
        p.active.set(true);
        p.name.set(Str::new("Bea"));
        p.position.set(Vector2 { x: 100.0 * 16.0, y: 97.0 * 16.0 });
        g.main.screen_position.set(Vector2 { x: 100.0 * 16.0 - 960.0, y: 97.0 * 16.0 - 540.0 });
        look(g, 0, 0, 0);
        ticks(g, 5);
        told(g, "in the world");
        assert!(put(g, "storage_heart", 101, 99, 0));
        // On top of it, with nothing else under it; and beside it.
        assert!(put(g, "storage_unit", 101, 97, 0), "a unit does not hang in the air");
        assert!(put(g, "storage_connector", 102, 99, 0));
        assert!(put(g, "storage_unit", 104, 99, 0));
        assert!(!put(g, "storage_heart", 106, 99, 0), "two hearts in one storage");
        ticks(g, 5);
        told(g, "it is built");
        assert!(click_on(g, 100, 98), "the heart does not open");
        ticks(g, 60);
        told(g, "it is open");
        give(g, 10, 3, 500);
        give(g, 11, 9, 77);
        for slot in [10, 11] {
            g.shift_key.set(true);
            g.main.mouse_left.set(true);
            g.main.mouse_left_release.set(true);
            item_slot::left_click(g, me(g).inventory.get(), 0, slot);
            g.main.mouse_left.set(false);
            g.shift_key.set(false);
            ticks(g, 30);
        }
        told(g, "two stacks are in it");
        assert_eq!((bag(g, 10).0, bag(g, 11).0), (0, 0), "they are still in the bag");
        assert!(items(g).contains(&(3, 500)) && items(g).contains(&(9, 77)));
        // The crafting window reads the storage and the recipes.
        assert!(put(g, "crafting_access", 103, 101, 0) || put(g, "crafting_access", 100, 97, 0) || put(g, "crafting_access", 106, 99, 0), "no place for the crafting window");
        let at = (90..112).flat_map(|x| (90..104).map(move |y| (x, y))).find(|&(x, y)| g.grid.at(x, y).type_.get() as i32 == g.mods.loaded.number(What::Tile, "magic_storage:crafting_access").unwrap()).unwrap();
        ticks(g, 5);
        // Within reach: nothing here works out how far that is.
        me(g).position.set(Vector2 { x: at.0 as f32 * 16.0, y: at.1 as f32 * 16.0 - 8.0 });
        assert!(click_on(g, at.0, at.1), "the crafting window does not open");
        ticks(g, 120);
        told(g, "crafting is open");
        assert!(items(g).contains(&(36, 1)), "no work bench to be made of the wood");
        // A work bench out of what is stored: the recipe, then the button.
        let at = show::now(g).drawn.iter().find(|d| matches!(d.what, show::DrawnWhat::Item { kind: 36, .. })).map(|d| d.at).unwrap();
        for held in [0, 1, 0] {
            look(g, at[0] as i32, at[1] as i32, held);
            ticks(g, 3);
        }
        ticks(g, 30);
        told(g, "the work bench is chosen");
        let at = show::now(g).drawn.iter().find(|d| matches!(&d.what, show::DrawnWhat::Letters { text, .. } if text == "Craft") || matches!(&d.what, show::DrawnWhat::Text(t) if t == "Craft")).map(|d| d.at).unwrap();
        for held in [0, 1, 0] {
            look(g, at[0] as i32 + 8, at[1] as i32 + 8, held);
            ticks(g, 1);
        }
        ticks(g, 60);
        told(g, "it is crafted");
        me(g).position.set(Vector2 { x: 100.0 * 16.0, y: 97.0 * 16.0 });
        assert!(click_on(g, 100, 98));
        ticks(g, 30);
        told(g, "back at the heart");
        assert!(items(g).contains(&(36, 1)) && items(g).contains(&(9, 67)), "the work bench is not made of what is stored");
        // Saved with the world, and read again.
        let (text, _) = saves::world_without(g, || ());
        let f = d.join("Modded/w.wld");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(saves::beside_of(&f), text.unwrap()).unwrap();
        saves::world_loaded(g, &f);
        let q = trs_game::files::create_player(g, &me(g)).unwrap();
        let q = trs_game::files::get_player_file(g, &q.path.get()).player_file_data_player.get();
        q.active.set(true);
        q.position.set(me(g).position.get());
        g.main.player.get().at(0).set(q);
        ticks(g, 10);
        assert!(click_on(g, 100, 98));
        ticks(g, 60);
        told(g, "again in the world");
        assert!(items(g).contains(&(3, 500)) && items(g).contains(&(9, 67)));
        // Taken out: a click on it.
        let at = show::now(g).drawn.iter().find(|d| matches!(d.what, show::DrawnWhat::Item { kind: 9, .. })).map(|d| d.at).unwrap();
        for held in [0, 1, 0] {
            look(g, at[0] as i32, at[1] as i32, held);
            ticks(g, 3);
        }
        told(g, "taken out");
        assert_eq!((g.main.mouse_item.get().type_.get(), g.main.mouse_item.get().stack.get()), (9, 67));
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
