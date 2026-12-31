//! Plan 82, 14a and 14b: the mods' folder, what they change without code, and their items through a save with the mod, without it, and with it again.
//! TRS_MOD_WORLD=a copy of any world: the world's part too (it is only read; the test works on its own copy).

use std::path::{Path, PathBuf};
use trs_game::game::Game;
use trs_game::state::{item, npc, player, tile_entity, town_room_manager, world_file};
use trs_game::{files, given, mods, mods::load, mods::load::What};
use trs_worldgen::rt::{Rand, Ref, Str};
use trs_worldgen::vals::Vector2;

const FIRST: i32 = 6196;

fn put(folder: &Path, name: &str, text: impl AsRef<[u8]>) {
    let f = folder.join(name);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}
fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trs-mods-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn deep(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(1 << 28).spawn(f).unwrap().join().unwrap();
}
fn game(saves: &Path) -> Game {
    let g = Game::start(saves.join("Modded").to_str().unwrap());
    g.initialize(Rand::new(1));
    // Three values of later steps are always missing.
    assert!(g.unstarted.borrow().iter().all(|u| u.1.starts_with("later: ")), "{:?}", g.unstarted.borrow());
    g
}

const BLADE: &str = r#"
[[item]]
name = "blade"
like = "CopperShortsword"
title = "Test Blade"
tooltip = "One line\nand another"
damage = 77
knock_back = 9
auto_reuse = true
[[item]]
name = "gem"
like = "Ruby"
max_stack = 50
"#;

const ROCK: &str = r#"
[[tile]]
name = "rock"
like = "Cobalt"
ore = { veins = 4, depth = ["rock", "bottom"], size = [3, 5], length = [3, 5], old_worlds = true }
[[wall]]
name = "bricks"
like = "GrayBrick"
"#;

#[test]
fn order_and_reasons() {
    let d = fresh("order");
    put(&d, "zz/mod.toml", "name = \"alpha\"\nversion = \"1.2\"\nneeds = [\"zeta\"]");
    put(&d, "zz/items.toml", BLADE);
    put(&d, "yy/mod.toml", "name = \"zeta\"");
    put(&d, "yy/items.toml", "[[item]]\nname = \"a\"\nlike = \"Wood\"");
    put(&d, "a/mod.toml", "name = \"off\"");
    put(&d, "b/mod.toml", "name = \"alone\"\nneeds = [\"nobody\"]");
    put(&d, "c/mod.toml", "name = \"ring_a\"\nneeds = [\"ring_b\"]");
    put(&d, "d/mod.toml", "name = \"ring_b\"\nneeds = [\"ring_a\"]");
    put(&d, "e/mod.toml", "name = \"Upper\"");
    put(&d, "f/mod.toml", "name = \"typo\"");
    put(&d, "f/items.toml", "[[item]]\nname = \"x\"\nlike = \"Wood\"\ndamge = 4");
    put(&d, "g/mod.toml", "name = \"typo2\"");
    put(&d, "g/items.toml", "[[item]]\nname = \"x\"\nlike = \"Wod\"");
    put(&d, "h/mod.toml", "name = \"picture\"");
    put(&d, "h/items.toml", "[[item]]\nname = \"x\"\nlike = \"Wood\"");
    put(&d, "h/Images/x.png", "no picture");
    put(&d, "zy/mod.toml", "name = \"zeta\"");
    put(&d, "no mod/readme", "");
    put(&d, "disabled.txt", "off\n");
    let l = load::read(&d);
    let text = l.report.join("\n");
    println!("{text}");
    assert_eq!(l.mods.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["zeta", "alpha"]);
    assert_eq!([l.id("zeta:a"), l.id("alpha:blade"), l.id("alpha:gem"), l.id("off:x")], [Some(FIRST), Some(FIRST + 1), Some(FIRST + 2), None]);
    assert!(l.item(FIRST - 1).is_none() && l.item(-5).is_none() && l.item(FIRST + 3).is_none());
    for part in ["off 0: disabled", "alone 0: NOT LOADED: it needs nobody", "ring_a 0: NOT LOADED: it needs ring_b", "folder e: NOT LOADED: mod.toml: the name", "damge is not known", "vanilla has no item \"Wod\"", "Images/x.png", "another mod called zeta", "alpha 1.2: loaded, 2 items"] {
        assert!(text.contains(part), "{part}");
    }
    assert!(load::read(&d.join("nowhere")).report.is_empty());
    std::fs::remove_dir_all(d).unwrap();
}

/// The window hears nothing of mods, only the keys of the port's own options (`trs_game::quality`).
fn only_our_keys(g: &trs_game::game::Game) -> bool {
    use terraria_rs::item::modded::{decode, Mods};
    let all = decode(&trs_game::mods::apply::frame(g).unwrap()).unwrap();
    let keys = [("vein_mine", "OemTilde"), ("vein_tile", "OemTilde"), ("quick_recall", "V")].map(|(k, key)| (format!("quality_of_life:{k}"), key.into())).to_vec();
    all == Mods { keys, ..Default::default() }
}

#[test]
fn a_mod_without_content_changes_no_number() {
    let d = fresh("empty");
    put(&d, "Mods/nothing/mod.toml", "name = \"nothing\"");
    deep(move || {
        let g = game(&d);
        assert_eq!((g.mods.loaded.mods.len(), g.item_id.count.get() as i32), (1, FIRST));
        assert!(only_our_keys(&g));
        std::fs::remove_dir_all(d).unwrap();
    });
}

type Item = Ref<item::Object>;
fn make(g: &Game, i: &Item, key: &str, stack: i32, prefix: i32) {
    given::item_set_defaults(g, i, g.mods.loaded.id(key).unwrap(), Default::default());
    i.stack.set(stack);
    given::item_prefix_i32(g, i, prefix);
}
fn is(g: &Game, i: &Item, key: &str, stack: i32, prefix: u8) {
    assert_eq!((g.mods.loaded.item(i.type_.get()).map(|m| m.key.as_str()), i.stack.get(), i.prefix.get()), (Some(key), stack, prefix));
}

/// Two folders of saves with the same files: the mods of one are read once per program.
fn moved(from: &Path, to: &Path, names: &[&str]) {
    for n in names {
        std::fs::create_dir_all(to.join(n).parent().unwrap()).unwrap();
        std::fs::copy(from.join(n), to.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
}

#[test]
fn a_character_with_the_mod_without_and_with_it_again() {
    let (with, without, again) = (fresh("p1"), fresh("p2"), fresh("p3"));
    [&with, &again].iter().for_each(|d| {
        put(d, "Mods/m/mod.toml", "name = \"test\"");
        put(d, "Mods/m/items.toml", BLADE);
        // A buff may have the name of an item.
        put(d, "Mods/m/buffs.toml", "[[buff]]\nname = \"gem\"\nlike = \"Regeneration\"\n[[buff]]\nname = \"short\"\nlike = \"Swiftness\"\nno_save = true");
    });
    // Another mod before it: the numbers are others now.
    put(&again, "Mods/a/mod.toml", "name = \"aaa\"");
    put(&again, "Mods/a/items.toml", "[[item]]\nname = \"a\"\nlike = \"Wood\"");
    put(&again, "Mods/a/buffs.toml", "[[buff]]\nname = \"a\"\nlike = \"OnFire\"");
    const FILES: [&str; 2] = ["Modded/Players/Ann.plr", "Modded/Players/Ann.plr.mods"];
    deep(move || {
        let g = game(&with);
        assert_eq!(g.item_id.count.get() as i32, FIRST + 2);
        assert_eq!(g.content_samples.items_by_type.get().get(&FIRST).damage.get(), 77);
        assert_eq!(g.content_samples.item_persistent_ids_by_net_ids.get().get(&FIRST), Str::new("test:blade"));
        let blade = item::new(&g);
        make(&g, &blade, "test:blade", 1, -1);
        assert!(item::can_have_prefixes(&g, &blade) && !item::can_have_prefixes(&g, &g.content_samples.items_by_type.get().get(&(FIRST + 1))));
        let p = player::new(&g);
        p.name.set(Str::new("Ann"));
        let inv = p.inventory.get();
        make(&g, &inv.at(3).get(), "test:blade", 1, 81);
        inv.at(3).get().favorited.set(true);
        assert!(inv.at(3).get().damage.get() > 77 && inv.at(3).get().auto_reuse.get(), "the word makes it better");
        make(&g, &inv.at(9).get(), "test:gem", 33, 0);
        make(&g, &p.bank2.get().item.get().at(7).get(), "test:gem", 50, 0);
        make(&g, &p.loadouts.get().at(1).get().dye.get().at(2).get(), "test:gem", 1, 0);
        make(&g, &g.main.mouse_item.get(), "test:gem", 4, 0);
        let buffs = |p: &Ref<player::Object>| (0..4).map(|n| (p.buff_type.get().at(n).get(), p.buff_time.get().at(n).get())).collect::<Vec<_>>();
        for (n, b) in [(402, 50), (401, 900), (3, 700)].into_iter().enumerate() {
            p.buff_type.get().at(n).set(b.0);
            p.buff_time.get().at(n).set(b.1);
        }
        let f = files::create_player(&g, &p).unwrap();
        assert_eq!(buffs(&p), [(402, 50), (401, 900), (3, 700), (0, 0)]);
        // What he carries is as it was; a second save leaves a backup.
        is(&g, &inv.at(3).get(), "test:blade", 1, 81);
        is(&g, &g.main.mouse_item.get(), "test:gem", 4, 0);
        files::save_player(&g, &f).unwrap();
        assert!(with.join("Modded/Players/Ann.plr.mods.bak").is_file());

        moved(&with, &without, &FILES);
        let g = game(&without);
        let at = |d: &Path| Str::new(d.join(FILES[0]).to_str().unwrap());
        let f = files::get_player_file(&g, &at(&without));
        let p = f.player_file_data_player.get();
        assert_eq!(p.load_status.get(), g.status_id.ok.get());
        assert_eq!(buffs(&p)[..2], [(3, 700), (0, 0)]);
        assert!([3, 9].iter().all(|n| item::get_is_air(&g, &p.inventory.get().at(*n).get())));
        // Something lies in the gem's place now.
        given::item_set_defaults(&g, &p.inventory.get().at(9).get(), 9, Default::default());
        files::save_player(&g, &f).unwrap();
        // The list of characters is read again while he plays, and he is saved again.
        g.main.active_player_file_data.set(f.clone());
        files::players(&g);
        files::players(&g);
        files::save_player(&g, &f).unwrap();

        moved(&without, &again, &FILES);
        let g = game(&again);
        let f = files::get_player_file(&g, &at(&again));
        let p = f.player_file_data_player.get();
        let inv = p.inventory.get();
        assert_eq!(g.mods.loaded.id("test:blade"), Some(FIRST + 1));
        is(&g, &inv.at(3).get(), "test:blade", 1, 81);
        assert!(inv.at(3).get().favorited.get());
        assert_eq!(buffs(&p)[..3], [(3, 700), (402, 900), (0, 0)]);
        assert_eq!(inv.at(9).get().type_.get(), 9);
        is(&g, &inv.at(0).get(), "test:gem", 33, 0);
        is(&g, &p.bank2.get().item.get().at(7).get(), "test:gem", 50, 0);
        is(&g, &p.loadouts.get().at(1).get().dye.get().at(2).get(), "test:gem", 1, 0);
        is(&g, &p.temporary_item_slots.get().at(0).get(), "test:gem", 4, 0);
        files::erase_player(&at(&again)).unwrap();
        assert_eq!(std::fs::read_dir(again.join("Modded/Players")).unwrap().count(), 0);
        [with, without, again].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    });
}

#[test]
fn a_world_with_the_mod_without_and_with_it_again() {
    let Ok(world) = std::env::var("TRS_MOD_WORLD") else { return println!("no TRS_MOD_WORLD: not run") };
    let (with, without, again) = (fresh("w1"), fresh("w2"), fresh("w3"));
    [&with, &again].iter().for_each(|d| {
        put(d, "Mods/m/mod.toml", "name = \"test\"");
        put(d, "Mods/m/items.toml", BLADE);
        put(d, "Mods/m/tiles.toml", ROCK);
        put(d, "Mods/m/npcs.toml", "[[npc]]\nname = \"beast\"\nlike = \"BlueSlime\"\n[[npc]]\nname = \"friend\"\nlike = \"Merchant\"");
    });
    put(&again, "Mods/a/mod.toml", "name = \"aaa\"");
    put(&again, "Mods/a/npcs.toml", "[[npc]]\nname = \"a\"\nlike = \"Zombie\"");
    put(&again, "Mods/a/tiles.toml", "[[tile]]\nname = \"a\"\nlike = \"Stone\"\n[[wall]]\nname = \"a\"\nlike = \"Stone\"");
    const FILES: [&str; 2] = ["Modded/Worlds/w.wld", "Modded/Worlds/w.wld.mods"];
    std::fs::create_dir_all(with.join("Modded/Worlds")).unwrap();
    std::fs::copy(world, with.join(FILES[0])).unwrap();
    fn open(d: &Path) -> Game {
        let mut g = game(d);
        g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(d.join(FILES[0]).to_str().unwrap()), false));
        files::load_world_or_backup(&mut g).unwrap();
        g
    }
    deep(move || {
        let g = open(&with);
        let chests = g.main.chest.get();
        let place = (0..chests.len() as usize).find(|n| !chests.at(*n).get().is_null()).expect("a world with a chest");
        make(&g, &chests.at(place).get().item.get().at(5).get(), "test:gem", 21, 0);
        // A frame stands somewhere: the world needs no tile for it to be saved.
        let frame: Ref<tile_entity::Object> = trs_game::state::te_item_frame::new(&g);
        frame.position.set(trs_game::state::point16::Struct { x: 300, y: 300 });
        frame.id.set(9000);
        frame.type_.set(1);
        make(&g, &frame.te_item_frame_item.get(), "test:blade", 1, 0);
        g.tile_entity.by_id.get().set(9000, frame.clone());
        g.tile_entity.by_position.get().set(frame.position.get(), frame);
        // 14c-2: a townsperson with a room, one that is only an enemy, and a mark.
        let (friend, slot) = (g.mods.loaded.number(What::Npc, "test:friend").unwrap(), 150);
        for (i, kind) in [(slot, friend), (slot + 1, friend - 1)] {
            let n = g.main.npc.get().at(i).get();
            npc::set_defaults(&g, &n, kind, Default::default());
            n.active.set(true);
            n.position.set(Vector2::new_f32_f32(4000.0, 3200.0));
            (n.home_tile_x.set(260), n.home_tile_y.set(200), n.homeless.set(false));
            npc::set_given_name2(&g, &n, Str::new("Bo/2"));
        }
        let town = |g: &Game| g.world_gen.town_manager.get();
        town_room_manager::set_room_i32_i32_i32(&g, &town(&g), friend, 260, 200);
        g.npc.shimmered_town_np_cs.get().at(friend as usize).set(true);
        mods::set_mark(&g, "test:beast", 4);
        // 14c-3a: the ore came when the world was loaded; a wall by hand; one that is something else by the time the mod is back.
        let count = |g: &Game, kind: i32| {
            let all = (0..g.main.max_tiles_x.get()).flat_map(|x| (0..g.main.max_tiles_y.get()).map(move |y| (x, y)));
            all.filter(|p| { let t = g.grid.at(p.0, p.1); t.s_tile_header.get() & 32 != 0 && t.type_.get() as i32 == kind }).collect::<Vec<_>>()
        };
        let veins = count(&g, 754);
        assert!(veins.len() > 300 && veins.iter().all(|v| v.1 as f64 > g.main.rock_layer.get() - 20.0), "{}", veins.len());
        g.grid.at(300, 300).wall.set(367);
        let tiles = |g: &Game| veins.iter().map(|v| g.grid.at(v.0, v.1).data().type_).collect::<Vec<_>>();
        files::save_world(&g, false, false).unwrap();
        assert!(npc::any_np_cs(&g, friend) && npc::any_np_cs(&g, friend - 1) && town_room_manager::has_room_quick(&g, &town(&g), friend), "all is as before the save");
        assert!(count(&g, 754) == veins && g.grid.at(300, 300).wall.get() == 367 && g.tile_id.count.get() == 755);
        let text = std::fs::read_to_string(with.join(FILES[1])).unwrap();
        assert!(text.contains("test:gem") && text.contains("entity/300,300/frame/0"), "{text}");
        is(&g, &chests.at(place).get().item.get().at(5).get(), "test:gem", 21, 0);
        drop(g);

        moved(&with, &without, &FILES);
        let g = open(&without);
        assert!(item::get_is_air(&g, &g.main.chest.get().at(place).get().item.get().at(5).get()));
        assert_eq!(mods::mark(&g, "test:beast"), 4, "a mark needs no mod");
        assert!(tiles(&g).iter().all(|t| *t == 107) && g.grid.at(300, 300).wall.get() == 5, "as those they are like");
        g.grid.at(veins[0].0, veins[0].1).type_.set(1);
        assert!(g.main.npc.get().to_list().to_vec().iter().all(|n| n.type_.get() < 697));
        files::save_world(&g, false, false).unwrap();
        files::save_world(&g, false, false).unwrap();
        drop(g);

        moved(&without, &again, &FILES);
        let g = open(&again);
        is(&g, &g.main.chest.get().at(place).get().item.get().at(5).get(), "test:gem", 21, 0);
        // Another mod came before it: his number is another one.
        let new = g.mods.loaded.number(What::Npc, "test:friend").unwrap();
        assert_ne!(new, friend);
        let all = g.main.npc.get().to_list().to_vec();
        let he = all.iter().filter(|n| n.active.get() && n.type_.get() >= 697).collect::<Vec<_>>();
        assert_eq!((he.len(), he[0].type_.get(), npc::get_given_name2(&g, he[0]), he[0].home_tile_x.get(), he[0].homeless.get(), he[0].position.get().x), (1, new, Str::new("Bo/2"), 260, false, 4000.0));
        assert!(town_room_manager::has_room_quick(&g, &town(&g), new) && g.npc.shimmered_town_np_cs.get().at(new as usize).get());
        assert_eq!(mods::mark(&g, "test:beast"), 4);
        let now = tiles(&g);
        assert!(now[0] == 1 && now[1..].iter().all(|t| *t == 755) && g.grid.at(300, 300).wall.get() == 368);
        assert_eq!(count(&g, 755).len(), veins.len() - 1, "no second time");
        [with, without, again].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    });
}

/// 14c-3a: an ore for new worlds only: not in one that was played, once in one that was made just now, and the same veins each time.
#[test]
fn ore_for_new_worlds() {
    let Ok(world) = std::env::var("TRS_MOD_WORLD") else { return println!("no TRS_MOD_WORLD: not run") };
    let run = move |name: &str, made_now: bool| {
        let (d, world) = (fresh(name), world.clone());
        put(&d, "Mods/m/mod.toml", "name = \"test\"");
        put(&d, "Mods/m/tiles.toml", ROCK.replace("old_worlds = true", "old_worlds = false"));
        let file = d.join("Modded/Worlds/w.wld");
        std::fs::create_dir_all(d.join("Modded/Worlds")).unwrap();
        std::fs::copy(world, &file).unwrap();
        if made_now {
            mods::saves::new_world(&file);
        }
        let mut g = game(&d);
        let mut open = |save: bool| {
            g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(file.to_str().unwrap()), false));
            files::load_world_or_backup(&mut g).unwrap();
            if save {
                files::save_world(&g, false, false).unwrap();
            }
            let all = (0..g.main.max_tiles_x.get()).flat_map(|x| (0..g.main.max_tiles_y.get()).map(move |y| (x, y)));
            all.filter(|p| g.grid.at(p.0, p.1).type_.get() == 754).collect::<Vec<_>>()
        };
        let (first, second) = (open(true), open(false));
        assert!(first == second, "{name}: {} and then {}", first.len(), second.len());
        std::fs::remove_dir_all(d).unwrap();
        first
    };
    deep(move || {
        assert!(run("ore1", false).is_empty());
        let (a, b) = (run("ore2", true), run("ore3", true));
        assert!(a.len() > 300 && a == b, "{} and {}", a.len(), b.len());
    });
}

/// 14b: the sample mod changes one of each.
#[test]
fn a_mod_changes_vanilla_without_code() {
    use trs_game::state::chest;
    let d = fresh("changes");
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/sample");
    for part in ["", "Images", "Sounds"] {
        let files = std::fs::read_dir(sample.join(part)).unwrap().flatten().filter(|f| f.path().is_file());
        files.for_each(|f| put(&d, &format!("Mods/s/{part}/{}", f.file_name().to_str().unwrap()), std::fs::read(f.path()).unwrap()));
    }
    // A second one: another mod's item, a set, a condition, and a removal that finds nothing.
    put(&d, "Mods/t/mod.toml", "name = \"two\"\nneeds = [\"sample\"]");
    put(&d, "Mods/t/items.toml", "[[item]]\nname = \"lamp\"\nlike = \"Torch\"\nresearch = 0\n[[change]]\nitem = \"sample:ration\"\nheal_life = 61\nsets = { ItemNoGravity = true }");
    put(&d, "Mods/t/npcs.toml", "[[change]]\nnpc = \"GreenSlime\"\nlife_max = 33");
    put(&d, "Mods/t/shops.toml", "[[sell]]\nnpc = \"Merchant\"\nitem = \"Meowmere\"\nwhen = \"hardmode\"");
    put(&d, "Mods/t/drops.toml", "[[drop]]\nnpc = \"all\"\nitem = \"two:lamp\"\n[[remove]]\nnpc = \"BlueSlime\"\nitem = \"Zenith\"");
    let plain = fresh("plain");
    deep(move || {
        let (g, v) = (game(&d), game(&plain));
        let text = g.mods.loaded.report.join("\n");
        println!("{text}");
        let (blade, ration, lamp) = (FIRST, FIRST + 1, FIRST + 11);
        assert_eq!(g.mods.loaded.id("two:lamp"), Some(lamp), "{text}");
        let item = |g: &Game, id: i32| g.content_samples.items_by_type.get().get(&id);
        let shortsword = trs_game::state::item_id::search_id("CopperShortsword").unwrap();
        assert_eq!((item(&g, shortsword).damage.get(), item(&g, shortsword).use_time.get()), (25, item(&v, shortsword).use_time.get()));
        assert_eq!(item(&g, ration).heal_life.get(), 61);
        let sets = &g.item_id_sets;
        assert!(sets.item_no_gravity.get().at(ration as usize).get() && !sets.item_no_gravity.get().at(blade as usize).get());
        assert!(sets.torches.get().at(lamp as usize).get(), "as the torch it is like");

        // NPCs and projectiles; the other slimes are kinds of their own.
        let life = |g: &Game, id: i32| {
            let n = npc::new(g);
            npc::set_defaults(g, &n, id, Default::default());
            (n.life.get(), n.life_max.get(), n.damage.get())
        };
        assert_eq!((life(&g, 1), life(&g, -3).0), ((60, 60, 12), 33));
        assert_eq!((life(&g, 3), life(&g, -4)), (life(&v, 3), life(&v, -4)));
        let arrow = |g: &Game| g.content_samples.projectiles_by_type.get().get(&1).penetrate.get();
        assert_eq!((arrow(&g), g.content_samples.projectiles_by_type.get().get(&1).max_penetrate.get()), (3, 3));
        assert_eq!(arrow(&v), 1);

        // Recipes: made, removed, and what follows from them.
        let recipes = |g: &Game, of: i32| (0..g.recipe.num_recipes.get() as usize).map(|i| g.main.recipe.get().at(i).get()).filter(|r| r.create_item.get().type_.get() == of).collect::<Vec<_>>();
        assert_eq!((recipes(&g, blade).len(), recipes(&g, blade)[0].required_tile.get()), (1, 755));
        assert_eq!(recipes(&g, ration)[0].create_item.get().stack.get(), 3);
        assert!(recipes(&g, 40).is_empty() && !recipes(&v, 40).is_empty());
        let gone = recipes(&v, 40).len() as i32;
        assert_eq!(g.recipe.num_recipes.get(), v.recipe.num_recipes.get() + 10 - gone);
        assert!(sets.is_a_material.get().at(ration as usize).get(), "a fruit");

        // Drops.
        let has = |g: &Game, npc: i32, item: i32| g.main.item_drops_db.get().entries_by_npc_net_id.get().get(&npc).to_vec().iter().any(|r| r.common_drop_item_id.get() == item);
        assert!(has(&g, 1, ration) && !has(&g, 3, 216) && has(&v, 3, 216));
        assert!(g.main.item_drops_db.get().global_entries.get().to_vec().iter().any(|r| r.common_drop_item_id.get() == lamp));
        let notes = g.mods.notes.borrow().join("\n");
        assert_eq!(notes, "drops.toml: BlueSlime has no rule for Zenith: nothing removed");
        assert!(std::fs::read_to_string(d.join("Mods/last-load.txt")).unwrap().contains(&notes));

        // The shop.
        let shop = |g: &Game| {
            let c = chest::create_shop(g);
            chest::setup_shop(g, &c, 1);
            c.item.get().to_list().to_vec().iter().filter(|i| i.type_.get() > 0).map(|i| { assert!(i.is_a_shop_item.get()); (i.type_.get(), i.shop_custom_price.get()) }).collect::<Vec<_>>()
        };
        let mut wanted = shop(&v);
        wanted.retain(|i| i.0 != 8);
        wanted.push((ration, Some(500)));
        assert_eq!(shop(&g), wanted);
        g.main.hard_mode.set(true);
        assert_eq!(shop(&g).last(), Some(&(3063, None)));
        g.main.hard_mode.set(false);

        // Journey.
        let need = |id: i32| g.creative_item_sacrifices_catalog.instance.get().sacrifice_count_needed_by_item_id.get().get(&id);
        assert_eq!((need(ration), need(blade)), (3, need(3508)));
        assert!(!g.creative_item_sacrifices_catalog.instance.get().sacrifice_count_needed_by_item_id.get().contains_key(&lamp));

        // What the window is told; its recipes are the game's.
        assert!(only_our_keys(&v));
        let all = terraria_rs::item::modded::decode(&trs_game::mods::apply::frame(&g).unwrap()).unwrap();
        assert_eq!((all.items.len(), all.changed.len(), all.recipes.len() as i32), (12, 1, g.recipe.num_recipes.get()));
        assert_eq!((all.tiles.len(), all.walls.len(), all.stations.clone(), all.tiles[1].like, !all.tiles[1].image.is_empty()), (2, 1, vec![755], 16, true));
        assert_eq!(all.changed[0].title.as_deref(), Some("Sharpened Shortsword"));
        [d, plain].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    });
}

#[test]
fn a_change_with_a_mistake_keeps_the_mod_out() {
    let d = fresh("mistakes");
    let files = [
        ("npcs", "[[change]]\nnpc = \"BlueSlme\"\nlife_max = 1", "vanilla has no NPC \"BlueSlme\""),
        ("npcs", "[[change]]\nnpc = \"BigHornetLeafy\"\nlife_max = 1", "only another size"),
        ("npcs", "[[change]]\nnpc = \"BlueSlime\"\nlife_max = 0", "life_max is not between"),
        ("projectiles", "[[change]]\nprojectile = \"WoodenArrowFriendly\"\ndamage = 3", "damage is not known"),
        ("recipes", "[[recipe]]\nresult = \"Wood\"\ningredients = [\"Gel\"]", "ingredients is not"),
        ("recipes", "[[recipe]]\nresult = \"other:x\"\ningredients = [[\"Gel\", 1]]", "there is no item \"other:x\""),
        ("recipes", "[[recipe]]\nresult = \"Wood\"\ningredients = [[\"Gel\", 1]]\nstation = \"Wood\"", "nothing is made at Wood"),
        ("drops", "[[drop]]\nnpc = \"Zombie\"\nitem = \"Gel\"\nchance = [3, 2]", "3 is more than 2"),
        ("shops", "[[sell]]\nnpc = \"Zombie\"\nitem = \"Gel\"", "Zombie has no shop"),
        ("shops", "[[sell]]\nnpc = \"Merchant\"\nitem = \"Gel\"\nwhen = \"later\"", "when: \"later\""),
        ("items", "[[change]]\nitem = \"Wood\"\nsets = { IsAMaterial = true }", "IsAMaterial is not known"),
        ("items", "[[change]]\nitem = \"Wood\"\ngroups = [\"Metal\"]", "no recipe group \"Metal\""),
        ("items", "[[chnge]]\nitem = \"Wood\"", "chnge is not known"),
        ("texts", "a.b = \"c\"", "a is not a text"),
    ];
    for (n, (file, text, _)) in files.iter().enumerate() {
        put(&d, &format!("{n:02}/mod.toml"), format!("name = \"m{n}\""));
        put(&d, &format!("{n:02}/{file}.toml"), text);
    }
    let l = load::read(&d);
    assert!(l.mods.is_empty(), "{:?}", l.report);
    for (n, (file, _, why)) in files.iter().enumerate() {
        assert!(l.report.iter().any(|r| r.contains(&format!("m{n} 0: NOT LOADED: {file}.toml")) && r.contains(why)), "{why}: {:#?}", l.report);
    }
    std::fs::remove_dir_all(d).unwrap();
}
