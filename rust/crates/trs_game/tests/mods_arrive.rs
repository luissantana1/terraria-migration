//! Townspeople of mods in a world that was made without the mods: they move into houses there as vanilla's do. `TRS_ARRIVE_WORLD` is any world (only read),
//! `TRS_ARRIVE_MODS` a folder with translated mods, `TRS_ARRIVE_WHO` who should come (`mod:name mod:name`), `TRS_ARRIVE_MARKS` what has happened in the
//! world (`mod:mark ...`). A platinum coin is in the piggy bank and Skeletron is beaten. Without the variables there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::state::{main, npc, tile, world_file, world_gen};
use trs_game::{files, mods, mods::load::What};
use trs_worldgen::rt::{Rand, Str};

/// A room of wood with a table, a chair, a torch and a platform as its door; gives a place in it.
fn house(g: &Game, x: i32, y: i32) -> (i32, i32) {
    let put = |x, y, kind| {
        world_gen::place_tile(g, x, y, kind, true, false, -1, 0);
        assert_eq!(g.grid.at(x, y).type_.get() as i32, kind, "at {x}, {y}");
    };
    (-1..13).for_each(|i| (-1..10).for_each(|j| tile::clear_everything(g, g.grid.at(x + i, y + j))));
    (0..12).for_each(|i| [y, y + 8].into_iter().for_each(|y| put(x + i, y, 30)));
    (1..8).for_each(|j| [x, x + 11].into_iter().for_each(|x| put(x, y + j, 30)));
    (1..11).for_each(|i| (1..8).for_each(|j| world_gen::place_wall(g, x + i, y + j, 4, true)));
    tile::clear_everything(g, g.grid.at(x + 5, y));
    put(x + 5, y, 19);
    put(x + 3, y + 7, 14);
    put(x + 6, y + 7, 15);
    put(x + 1, y + 3, 4);
    (x + 8, y + 5)
}

#[test]
fn townspeople_of_mods_come_to_an_old_world() {
    let var = |n: &str| std::env::var(n).ok();
    let (Some(world), Some(from), Some(who)) = (var("TRS_ARRIVE_WORLD"), var("TRS_ARRIVE_MODS"), var("TRS_ARRIVE_WHO")) else { return println!("TRS_ARRIVE_... are not set") };
    let marks = var("TRS_ARRIVE_MARKS").unwrap_or_default();
    let d = std::env::temp_dir().join(format!("trs-arrive-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Modded/Worlds")).unwrap();
    std::os::unix::fs::symlink(std::path::Path::new(&from).canonicalize().unwrap(), d.join("Mods")).unwrap();
    let file = d.join("Modded/Worlds/w.wld");
    std::fs::copy(world, &file).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(file.to_str().unwrap()), false));
        files::load_world_or_backup(&mut g).unwrap();
        println!("{}", g.mods.loaded.report.join("\n"));
        let g = &g;
        let who: Vec<_> = who.split(' ').map(|w| (w, g.mods.loaded.number(What::Npc, w).unwrap_or_else(|| panic!("there is no {w}")))).collect();
        let p = g.main.player.get().at(0).get();
        p.active.set(true);
        trs_game::given::item_set_defaults(g, &p.bank.get().item.get().at(5).get(), 74, Default::default());
        g.npc.downed_boss3.set(true);
        // A mod sets back what it knows of the world when it comes into one.
        (0..3).for_each(|_| mods::tick(g));
        marks.split_whitespace().for_each(|m| drop(mods::set_mark(g, m, 1)));
        g.main.day_time.set(true);
        g.main.day_rate.set(1);
        let rooms: Vec<_> = (0..60).map(|n| house(g, 1000 + n % 30 * 14, 100 + n / 30 * 14)).collect();
        for room in rooms {
            mods::tick(g);
            g.main.check_for_spawns.set(1 << 20);
            main::update_time_spawn_town_np_cs(g);
            g.world_gen.npc_spawn_delay.set(1 << 20);
            world_gen::try_spawning_town_npc(g, room.0, room.1);
        }
        let there: Vec<_> = (0..200).map(|i| g.main.npc.get().at(i).get()).filter(|n| n.active.get() && n.town_npc.get()).map(|n| (n.type_.get(), n.homeless.get())).collect();
        println!("there: {there:?}");
        let missing: Vec<_> = who.iter().filter(|w| !there.contains(&(w.1, false))).collect();
        assert!(missing.is_empty() && who.iter().all(|w| npc::any_np_cs(g, w.1)), "did not come: {missing:?}");
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
