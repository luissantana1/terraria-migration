//! Plan 82, 14c-3c to 14f: what holds something and opens, and what a mod does with the whole game, by the example `rust/mods/hearth` itself.
//! TRS_MOD_WORLD=a copy of any world: what lies in its chest and hangs in its frame through a save with the mod, without it, and with it again.
#![cfg(feature = "wasm")]

use std::path::{Path, PathBuf};
use trs_game::game::Game;
use trs_game::mods::load::{self, What};
use trs_game::mods::{self, biomes, settings, show, wire};
use trs_game::state::{chest, item, npc, sign, te_item_frame, tile_entity, world_file, world_gen};
use trs_game::files;
use trs_worldgen::rt::{Rand, Ref, Str};
use trs_worldgen::vals::Vector2;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten().filter(|e| e.file_name() != "code") {
        let (f, t) = (e.path(), to.join(e.file_name()));
        if f.is_dir() { copy(&f, &t) } else { drop(std::fs::copy(f, t).unwrap()) }
    }
}
fn fresh(name: &str, with: bool) -> PathBuf {
    static BUILT: std::sync::Once = std::sync::Once::new();
    let of = root().join("rust/mods/hearth");
    BUILT.call_once(|| {
        if !of.join("mod.wasm").is_file() {
            assert!(std::process::Command::new(root().join("tools/build-mod.sh")).arg(&of).status().unwrap().success());
        }
    });
    let d = std::env::temp_dir().join(format!("trs-whole-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Modded/Worlds")).unwrap();
    if with {
        copy(&of, &d.join("Mods/hearth"));
    }
    d
}
fn start(d: &Path) -> Game {
    let g = Game::start(d.join("Modded").to_str().unwrap());
    g.initialize(Rand::new(1));
    println!("{}", g.mods.loaded.report.join("\n"));
    println!("{}", g.mods.notes.borrow().join("\n"));
    assert!(g.mods.notes.borrow().is_empty());
    g
}
fn deep(f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().stack_size(1 << 28).spawn(f).unwrap().join() {
        if let Some(e) = e.downcast_ref::<trs_worldgen::rt::Exception>() {
            println!("an exception of the game: {}", e.0);
        }
        std::panic::resume_unwind(e);
    }
}
fn number(g: &Game, what: What, name: &str) -> i32 {
    g.mods.loaded.number(what, &format!("hearth:{name}")).unwrap()
}
fn kind(g: &Game, x: i32, y: i32) -> i32 {
    let t = g.grid.at(x, y);
    if t.s_tile_header.get() & 32 != 0 { t.type_.get() as i32 } else { -1 }
}
fn left(g: &Game) -> Vec<i32> {
    let all = g.main.item.get().to_list().to_vec().into_iter().map(|i| i.inner.get()).filter(|i| i.type_.get() > 0 && i.stack.get() > 0).collect::<Vec<_>>();
    all.into_iter().map(|i| { let n = i.type_.get(); item::turn_to_air(g, &i); n }).collect()
}
/// A grid, a floor, and the one who plays at its middle.
fn place(g: &mut Game) {
    g.main.my_player.set(0);
    g.main.net_mode.set(0);
    g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    (60..240).for_each(|x| assert!(world_gen::place_tile(g, x, 100, 1, true, false, -1, 0)));
    let p = g.main.player.get().at(0).get();
    p.active.set(true);
    p.position.set(Vector2::new_f32_f32(150.0 * 16.0, 100.0 * 16.0 - 42.0));
}

#[test]
fn chests_doors_signs_and_frames() {
    deep(|| {
        let d = fresh("things", true);
        let mut g = start(&d);
        place(&mut g);
        let g = &g;
        let tile = |n: &str| number(g, What::Tile, n);
        let item = |n: &str| number(g, What::Item, n);

        let c = tile("chest");
        let n = world_gen::place_chest(g, 100, 99, c as u16, false, 0);
        assert!(n >= 0 && kind(g, 100, 99) == c && kind(g, 101, 98) == c && chest::find_chest(g, 100, 98) == n);
        world_gen::tile_frame(g, 100, 99, false, false);
        let holds = g.main.chest.get().at(n as usize).get().item.get().at(3).get();
        trs_game::given::item_set_defaults(g, &holds, 178, Default::default());
        world_gen::kill_tile(g, 101, 99, false, false, false);
        assert!(kind(g, 101, 99) == c && left(g).is_empty(), "it is not empty: it stays");
        item::turn_to_air(g, &holds);
        world_gen::kill_tile(g, 101, 99, false, false, false);
        assert_eq!((kind(g, 100, 98), kind(g, 101, 99), chest::find_chest(g, 100, 98), left(g)), (-1, -1, -1, vec![item("chest")]));

        // A door in a wall, opened and shut from either side.
        let (shut, open) = (tile("door"), tile("door_open"));
        (92..97).for_each(|y| assert!(world_gen::place_tile(g, 110, y, 1, true, false, -1, 0)));
        assert!((97..100).any(|y| mods::reach::place_tile(g, 110, y, shut) == Ok(1)));
        assert!((97..100).all(|y| kind(g, 110, y) == shut));
        for way in [1, -1] {
            assert!(world_gen::open_door(g, 110, 98, way));
            assert!((97..100).all(|y| kind(g, 110, y) == open && kind(g, 110 + way, y) == open), "{way}");
            world_gen::tile_frame(g, 110, 98, false, false);
            println!("{:?}", (108..113).map(|x| (96..101).map(|y| (kind(g, x, y), g.grid.at(x, y).frame_x.get(), g.grid.at(x, y).frame_y.get())).collect::<Vec<_>>()).collect::<Vec<_>>());
            assert!(world_gen::close_door(g, 110, 98, false));
            assert!((97..100).all(|y| kind(g, 110, y) == shut && kind(g, 110 + way, y) == -1), "{way}");
        }
        world_gen::kill_tile(g, 110, 98, false, false, false);
        assert_eq!((kind(g, 110, 97), left(g)), (-1, vec![item("door")]));

        let s = tile("sign");
        assert_eq!((mods::reach::place_tile(g, 120, 99, s), kind(g, 120, 99)), (Ok(1), s));
        let at = sign::read_sign(g, 120, 99, true);
        sign::text_sign(g, at, Str::new("warm"));
        assert_eq!(sign::read_sign(g, 121, 98, false), at);
        world_gen::kill_tile(g, 121, 98, false, false, false);
        assert_eq!((left(g), g.main.sign.get().at(at as usize).get().is_null()), (vec![item("sign")], true));
        std::fs::remove_dir_all(d).unwrap();
    });
}

#[test]
fn a_biome_with_its_music_sky_and_creatures() {
    deep(|| {
        let d = fresh("biome", true);
        let mut g = start(&d);
        place(&mut g);
        let g = &g;
        let p = g.main.player.get().at(0).get();
        let (brick, wisp) = (number(g, What::Tile, "brick"), number(g, What::Npc, "wisp"));
        let music = number(g, What::Music, "embers");
        assert_eq!(music, 105);
        let tick = || (0..70).for_each(|_| { g.main.game_update_count.set(g.main.game_update_count.get() + 1); mods::tick(g); mods::after(g) });
        tick();
        let shown = || modded_show(g);
        assert!(!biomes::in_biome(g, &p, "hearth:hearthlands") && shown().music == 0 && shown().sky.is_none());
        assert_eq!(mods::spawn_rate(g, p.clone(), 600), 600);

        // By the chat.
        assert!(settings::is_command(g, "/hearth 50") && !settings::is_command(g, "/hearths"));
        settings::command(g, 0, "/hearth 50");
        assert_eq!((60..240).filter(|x| kind(g, *x, 100) == brick).count(), 50);
        tick();
        let s = shown();
        assert!(biomes::in_biome(g, &p, "hearth:hearthlands") && s.music == music && s.sky.is_some());
        assert_eq!(s.shaders.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["hearth:aurora", "hearth:heat"]);
        assert_eq!(mods::spawn_rate(g, p.clone(), 600), 300);
        // A boss has its own music.
        let n = g.main.npc.get().at(0).get();
        npc::set_defaults(g, &n, 4, Default::default());
        (n.active.set(true), n.boss.set(true));
        tick();
        assert_eq!(shown().music, 0);
        n.active.set(false);

        // Its window: a click on `Own life bar` hides vanilla's.
        assert!(s.hidden.is_empty() && s.drawn.iter().any(|d| d.id == 1));
        show::clicked(g, 0, 1, 0);
        show::clicked(g, 7, 2, 0);
        tick();
        assert_eq!(shown().hidden, ["Vanilla: Resource Bars"]);
        assert!(show::frame(g).is_some() && show::frame(g).is_none(), "sent when it changes");

        // Banners: kills count, and one that hangs near helps.
        let banner = mods::npc_banner(g, wisp);
        assert_eq!((banner, mods::npc_banner(g, 1)), (293, 0));
        (0..50).for_each(|_| biomes::banner_kill(g, banner, 0));
        assert_eq!((biomes::banner_kills(g, banner), left(g)), (50, vec![number(g, What::Item, "wisp_banner")]));
        assert!(!biomes::banner_near(g, p.clone(), banner));
        world_gen::place_tile(g, 150, 90, 1, true, false, -1, 0);
        assert_eq!(mods::reach::place_tile(g, 150, 91, number(g, What::Tile, "wisp_banner")), Ok(1));
        tick();
        assert!(biomes::banner_near(g, p, banner));
        std::fs::remove_dir_all(d).unwrap();
    });
}
fn modded_show(g: &Game) -> show::Show {
    show::now(g)
}

#[test]
fn settings_keys_and_messages() {
    deep(|| {
        let d = fresh("set", true);
        settings::save(&d.join("Mods"), "hearth:crowd", Some("4.5".into())).unwrap();
        settings::save(&d.join("Mods"), "hearth:sky", Some("Green".into())).unwrap();
        settings::save(&d.join("Mods"), "hearth:flare", Some("LeftShift".into())).unwrap();
        settings::save(&d.join("Mods"), "other:thing", Some("1".into())).unwrap();
        let mut g = start(&d);
        place(&mut g);
        let g = &g;
        assert_eq!((settings::setting(g, "hearth:crowd"), settings::setting(g, "hearth:sky")), (Ok(4.5), Ok(1.0)), "what is not one of the choices does not count");
        assert_eq!(settings::now(g)[0], ("hearth:flare".to_string(), "LeftShift".to_string()));
        // The server's word on the shared one only.
        settings::take_shared(g, b"hearth:crowd\t3\nhearth:window\tfalse\n");
        assert_eq!((settings::setting(g, "hearth:crowd"), settings::setting(g, "hearth:window")), (Ok(3.0), Ok(1.0)));
        assert!(settings::shared(g).starts_with(b"hearth:crowd\t3\nquality_of_life:"));

        // Held down it is one flare; alone the mod hears itself.
        let flares = || show::now(g).drawn.iter().find_map(|d| match &d.what { show::DrawnWhat::Text(t) => t.strip_prefix("Flares: ")?.split(' ').next()?.parse::<i32>().ok(), _ => None }).unwrap();
        let tick = || { mods::tick(g); mods::player_tick(g, g.main.player.get().at(0).get()); mods::after(g) };
        tick();
        println!("mode {} active {}", g.main.net_mode.get(), g.main.player.get().at(0).get().active.get());
        assert_eq!(flares(), 0);
        settings::pressed(g, 1);
        (0..5).for_each(|_| tick());
        settings::pressed(g, 0);
        (0..2).for_each(|_| tick());
        assert_eq!(flares(), 1);

        // The lists of two computers.
        let l = &g.mods.loaded;
        let mine = wire::version(l);

        let none = wire::version(&load::Loaded::default());
        let (a, b) = (wire::why_not(&none, &mine).unwrap(), wire::why_not(&mine, &none).unwrap());
        assert!(a.contains("Hearth") || a.contains("hearth"), "{a}");
        assert!(b.contains("hearth") && a != b, "{b}");
        let other = mine.replace(" 1.0 ", " 1.1 ");
        assert_ne!(other, mine);
        println!("{a}\n{b}\n{}", wire::why_not(&mine, &other).unwrap());
        std::fs::remove_dir_all(d).unwrap();
    });
}

/// Lists of things: what the mod says, what the player and the code made of it, and what the server says.
#[test]
fn settings_that_are_lists() {
    use load::What;
    deep(|| {
        let d = fresh("list", true);
        let (mods, file) = (d.join("Mods"), d.join("Mods/hearth/settings.toml"));
        let own = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, own + "\n[[setting]]\nname = \"ores\"\nof = \"tiles\"\ndefault = [\"Copper\", \"Tin\"]\nshared = true\n[[setting]]\nname = \"foes\"\nof = \"npcs\"\ndefault = []\n").unwrap();
        let g = start(&d);
        let g = &g;
        let l = g.mods.loaded.clone();
        assert!(l.settings().any(|s| s.key == "hearth:ores"), "{:?}", l.report);
        assert_eq!((settings::list(g, "hearth:ores"), settings::list(g, "hearth:foes")), (Ok(vec![7, 166]), Ok(vec![])));
        // Every name in the menu is one that can be read again.
        for (what, least) in [(What::Item, 5000), (What::Tile, 700), (What::Npc, 700), (What::Projectile, 1000), (What::Buff, 380)] {
            let all = settings::things(&l, what);
            assert!(all.len() > least && all.iter().all(|t| !t.0.contains(',') && !t.1.is_empty()), "{what:?}: {}", all.len());
        }
        assert_eq!(["CopperOre", "TNTBarrel", "Statue2x3", "Mouse4"].map(settings::spaced), ["Copper Ore", "TNT Barrel", "Statue 2x3", "Mouse 4"]);
        assert_eq!(["OemTilde", "D4", "F11", "LeftShift", "G"].map(settings::key_title), ["~", "4", "F11", "Left Shift", "G"]);
        // The player changes it while the game runs; one of a mod that is off stays in the file.
        settings::save(&mods, "hearth:ores", Some("Copper,gone:ore,Iron".into())).unwrap();
        mods::after(g);
        assert_eq!(settings::list(g, "hearth:ores"), Ok(vec![7, 6]));
        // The code changes it.
        settings::set_list(g, "hearth:ores", &[7, 6, 8]).unwrap();
        assert_eq!(settings::saved(&mods)["hearth:ores"], "gone:ore,Copper,Iron,Gold");
        mods::after(g);
        assert_eq!(settings::list(g, "hearth:ores"), Ok(vec![7, 6, 8]));
        assert!(settings::set_list(g, "hearth:ores", &[-3]).is_err() && settings::set_list(g, "hearth:crowd", &[]).is_err());
        // Empty is not as the mod says it.
        settings::set_list(g, "hearth:ores", &[]).unwrap();
        settings::save(&mods, "hearth:ores", Some(String::new())).unwrap();
        mods::after(g);
        assert_eq!(settings::list(g, "hearth:ores"), Ok(vec![]));
        // In someone else's game: his list, and nothing of it in the own file.
        g.main.net_mode.set(1);
        settings::take_shared(g, b"hearth:ores\tCopper\n");
        settings::set_list(g, "hearth:ores", &[7, 9]).unwrap();
        settings::save(&mods, "hearth:foes", Some("BlueSlime".into())).unwrap();
        mods::after(g);
        assert_eq!((settings::list(g, "hearth:ores"), settings::list(g, "hearth:foes")), (Ok(vec![7, 9]), Ok(vec![1])));
        assert_eq!(settings::saved(&mods)["hearth:ores"], "");
        std::fs::remove_dir_all(d).unwrap();
    });
}

#[test]
fn vanillas_generator_without_a_pass_and_with_the_mods_own() {
    deep(|| {
        let d = fresh("world", true);
        let mut g = start(&d);
        assert_eq!(g.mods.loaded.no_passes(), ["Pots"]);
        place(&mut g);
        let g = &g;
        (0..g.main.max_tiles_x.get()).for_each(|x| (500..502).for_each(|y| drop(world_gen::place_tile(g, x, y, 1, true, false, -1, 0))));
        g.main.rock_layer.set(498.0);
        g.mods.tiles.fresh.set(true);
        mods::tiles::spread(g);
        let made = mods::mark(g, "hearth:hearths");
        assert!(made > 5, "{made}");
        assert!(!g.world_gen.generating_world.get());
        std::fs::remove_dir_all(d).unwrap();
    });
}

#[test]
fn a_chest_keeps_its_things_without_the_mod() {
    let Ok(world) = std::env::var("TRS_MOD_WORLD") else { return println!("no TRS_MOD_WORLD: not run") };
    const FILES: [&str; 2] = ["Modded/Worlds/w.wld", "Modded/Worlds/w.wld.mods"];
    deep(move || {
        let (with, without, again) = (fresh("w1", true), fresh("w2", false), fresh("w3", true));
        std::fs::copy(world, with.join(FILES[0])).unwrap();
        let open = |d: &Path| {
            let mut g = start(d);
            g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(d.join(FILES[0]).to_str().unwrap()), false));
            files::load_world_or_backup(&mut g).unwrap();
            g
        };
        let moved = |a: &Path, b: &Path| FILES.iter().for_each(|f| drop(std::fs::copy(a.join(f), b.join(f)).unwrap()));
        let g = open(&with);
        let (x, y) = (400, 60);
        for i in x - 5..x + 20 {
            (y - 6..y).for_each(|j| world_gen::kill_tile(&g, i, j, false, false, true));
            g.grid.at(i, y).s_tile_header.set(32);
            g.grid.at(i, y).type_.set(1);
        }
        let (c, s, f) = (number(&g, What::Tile, "chest"), number(&g, What::Tile, "sign"), number(&g, What::Tile, "frame"));
        let n = world_gen::place_chest(&g, x, y - 1, c as u16, false, 0);
        assert!(n >= 0);
        let slot = |g: &Game, k: usize| { let n = chest::find_chest(g, x, y - 2); g.main.chest.get().at(n as usize).get().item.get().at(k).get() };
        trs_game::given::item_set_defaults(&g, &slot(&g, 0), 178, Default::default());
        trs_game::given::item_set_defaults(&g, &slot(&g, 1), number(&g, What::Item, "brick"), Default::default());
        slot(&g, 1).stack.set(33);
        assert_eq!(mods::reach::place_tile(&g, x + 5, y - 1, s), Ok(1));
        sign::text_sign(&g, sign::read_sign(&g, x + 5, y - 1, true), Str::new("warm"));
        // The frame hangs on a wall.
        (x + 9..x + 13).for_each(|i| (y - 5..y).for_each(|j| g.grid.at(i, j).wall.set(4)));
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let t = g.grid.at(x + 10 + i, y - 4 + j);
            (t.s_tile_header.set(32), t.type_.set(f as u16), t.frame_x.set(i as i16 * 18), t.frame_y.set(j as i16 * 18));
        }
        te_item_frame::try_placing(&g, x + 10, y - 4, 178, 0, 1);
        let hangs = |g: &Game| {
            let mut e: Ref<tile_entity::Object> = Ref::default();
            let there = g.tile_entity.by_position.get().try_get_value(&trs_game::state::point16::new_i32_i32(g, x + 10, y - 4), &mut e);
            if there { e.te_item_frame_item.get().type_.get() } else { -1 }
        };
        world_gen::tile_frame(&g, x + 10, y - 4, false, false);
        println!("the frame holds {} after {:?}", hangs(&g), kind(&g, x + 10, y - 4));
        let text = |g: &Game| { let n = sign::read_sign(g, x + 5, y - 1, false); if n < 0 { Str::default() } else { g.main.sign.get().at(n as usize).get().text.get() } };
        files::save_world(&g, false, false).unwrap();
        let hung = hangs(&g);
        drop(g);

        moved(&with, &without);
        let g = open(&without);
        assert_eq!((kind(&g, x, y - 1), kind(&g, x + 5, y - 1), kind(&g, x + 10, y - 4)), (21, 55, 395));
        assert_eq!((slot(&g, 0).type_.get(), slot(&g, 1).type_.get(), text(&g), hangs(&g)), (178, 0, Str::new("warm"), hung));
        // Something is put in while the mod is away.
        trs_game::given::item_set_defaults(&g, &slot(&g, 2), 179, Default::default());
        files::save_world(&g, false, false).unwrap();
        drop(g);

        moved(&without, &again);
        let g = open(&again);
        assert_eq!((kind(&g, x, y - 1), kind(&g, x + 5, y - 1), kind(&g, x + 10, y - 4)), (c, s, f));
        assert_eq!((slot(&g, 0).type_.get(), slot(&g, 1).type_.get(), slot(&g, 1).stack.get(), slot(&g, 2).type_.get(), text(&g), hangs(&g)), (178, number(&g, What::Item, "brick"), 33, 179, Str::new("warm"), hung));
        [with, without, again].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    });
}
