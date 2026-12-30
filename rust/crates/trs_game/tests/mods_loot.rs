//! What a whole mod gives and leaves, tried with Calamity translated: `TRS_LOOT_MODS` is a folder with it, `TRS_LOOT_WORLD` any world (only read). A new
//! character has the starter bag, it opens, bosses leave what they should, and the sea and the four layers of the abyss are known. Without the variables there is
//! nothing to test.
#![cfg(feature = "wasm")]

use std::collections::BTreeMap;
use trs_game::game::Game;
use trs_game::state::{item, item_slot, npc, tile, world_file, world_gen};
use trs_game::{files, given, mods, mods::load::What};
use trs_worldgen::rt::{Rand, Str};
use trs_worldgen::vals::Vector2;

fn name(g: &Game, kind: i32) -> String {
    g.mods.loaded.items().find(|i| i.0 == kind).map_or_else(|| kind.to_string(), |i| i.1.key.replace("calamity_mod:", ""))
}

#[test]
fn calamity_gives_what_it_should() {
    let var = |n: &str| std::env::var(n).ok();
    let (Some(from), Some(world)) = (var("TRS_LOOT_MODS"), var("TRS_LOOT_WORLD")) else { return println!("TRS_LOOT_... are not set") };
    let d = std::env::temp_dir().join(format!("trs-loot-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Modded/Worlds")).unwrap();
    std::fs::create_dir_all(d.join("Mods")).unwrap();
    std::os::unix::fs::symlink(std::path::Path::new(&from).join("calamity_mod").canonicalize().unwrap(), d.join("Mods/calamity_mod")).unwrap();
    let file = d.join("Modded/Worlds/w.wld");
    std::fs::copy(world, &file).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(file.to_str().unwrap()), false));
        files::load_world_or_backup(&mut g).unwrap();
        let g = &g;
        let number = |what, n: &str| g.mods.loaded.number(what, &format!("calamity_mod:{n}")).unwrap_or_else(|| panic!("there is no {n}"));

        // A new character, saved and read again.
        let new = files::NewCharacter { name: "Loot".into(), difficulty: 0, hair: 0, skin_variant: 0, voice_variant: 0, voice_pitch_offset: 0.0, colors: [[0; 4]; 7], life_and_mana: None, items: vec![], buff: None };
        let row = files::finish_character(g, &new).unwrap();
        let p = files::get_player_file(g, &Str::new(&row.path)).player_file_data_player.get();
        let inv = p.inventory.get();
        assert_eq!((inv.at(0).get().type_.get(), inv.at(0).get().stack.get()), (number(What::Item, "starter_bag"), 1));
        g.main.player.get().at(0).set(p.clone());
        g.main.my_player.set(0);
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(2000.0 * 16.0, 200.0 * 16.0));
        (0..3).for_each(|_| mods::tick(g));

        let took = |g: &Game| {
            let mut all = BTreeMap::new();
            let ground = (0..400).map(|n| g.main.item.get().at(n).get().inner.get());
            for i in ground.chain((0..inv.len() as usize).map(|n| inv.at(n).get())).filter(|i| i.type_.get() > 0) {
                *all.entry(name(g, i.type_.get())).or_insert(0) += i.stack.get();
                item::turn_to_air(g, &i);
            }
            all
        };
        let open = |g: &Game, kind: i32| {
            given::item_set_defaults(g, &inv.at(0).get(), kind, Default::default());
            g.main.mouse_right.set(true);
            g.main.mouse_right_release.set(true);
            item_slot::right_click(g, inv.clone(), 0, 0);
            took(g)
        };
        let starter = open(g, number(What::Item, "starter_bag"));
        println!("starter bag: {starter:?}");
        let has = |all: &BTreeMap<String, i32>, n: &str| all.contains_key(n);
        // The tools are of the world's own ore: copper or tin.
        assert!(has(&starter, "3507") != has(&starter, "3501") || has(&starter, "3508") != has(&starter, "3502"), "no sword");
        assert!(has(&starter, "squirrel_squire_staff") && has(&starter, "throwing_brick") && has(&starter, "lore_awakening") && !has(&starter, "starter_bag"));
        for bag in ["desert_scourge_bag", "astral_crate", "abyssal_treasure", "sulphuric_treasure"] {
            let all: Vec<_> = (0..3).map(|_| open(g, number(What::Item, bag))).collect();
            println!("{bag}: {all:?}");
            assert!(all.iter().any(|a| !a.is_empty() && !has(a, bag)));
        }
        println!("king slime's bag: {:?}", open(g, 3318));

        // What bosses leave, in a classic and in an expert world; alone, as on a server the bags go to each player by the network.
        g.main.net_mode.set(0);
        for mode in [0, 1] {
            trs_game::state::main::set_game_mode(g, mode);
            for boss in [number(What::Npc, "desert_scourge_head"), number(What::Npc, "hive_mind"), 262, 245, 222, 85] {
                let mut all: BTreeMap<String, i32> = BTreeMap::new();
                for _ in 0..40 {
                    let n = g.main.npc.get().at(0).get();
                    npc::set_defaults(g, &n, boss, Default::default());
                    n.active.set(true);
                    n.position.set(p.position.get());
                    n.player_interaction.get().at(0).set(true);
                    npc::npc_loot(g, &n);
                    n.active.set(false);
                    took(g).into_iter().for_each(|(k, _)| *all.entry(k).or_insert(0) += 1);
                }
                println!("mode {mode}, {boss}, of 40: {all:?}");
                assert!(all.len() > 1);
                // Every boss leaves its bag in an expert world, and there the coins are in it.
                let bag = match boss { 262 => "3328", 245 => "3329", 222 => "3322", 85 => continue, b if b == number(What::Npc, "hive_mind") => "hive_mind_bag", _ => "desert_scourge_bag" };
                assert_eq!((all.get(bag).copied(), has(&all, "73")), if mode == 1 { (Some(40), false) } else { (None, true) }, "{bag}");
            }
        }

        // Since the second round: a weapon of the hive mind's is always there in a classic world, skeletons leave bone dust, the bucket zombie what a zombie does.
        trs_game::state::main::set_game_mode(g, 0);
        let kill = |kind: i32| {
            let n = g.main.npc.get().at(0).get();
            npc::set_defaults(g, &n, kind, Default::default());
            n.active.set(true);
            n.position.set(p.position.get());
            n.player_interaction.get().at(0).set(true);
            npc::npc_loot(g, &n);
            n.active.set(false);
            took(g)
        };
        let c = &g.mods.loaded.content;
        let hive = number(What::Npc, "hive_mind");
        let sure: Vec<String> = c.drops.iter().filter(|d| d.npc == hive && d.group.as_ref().is_some_and(|w| w.1)).map(|d| name(g, d.item)).collect();
        println!("the hive mind's weapons: {sure:?}");
        assert!(sure.len() > 1 && (0..60).all(|_| { let got = kill(hive); sure.iter().any(|w| has(&got, w)) }));
        assert!((0..80).any(|_| has(&kill(21), "ancient_bone_dust")) && !(0..80).any(|_| has(&kill(3), "ancient_bone_dust")));
        assert!((0..400).any(|_| has(&kill(number(What::Npc, "bucket_zombie")), "216")), "no shackle");
        // What is made: beside Shimmer, of any food, and vanilla's own recipes as the mod has them.
        let of = |kind: i32| (0..g.recipe.num_recipes.get() as usize).map(|i| g.main.recipe.get().at(i).get()).filter(|r| r.create_item.get().type_.get() == kind).collect::<Vec<_>>();
        let with = |kind: i32| of(kind).iter().map(|r| r.required_item.get().to_list().to_vec().iter().map(|i| (name(g, i.type_.get()), i.stack.get())).take_while(|i| i.0 != "0").collect::<Vec<_>>()).collect::<Vec<_>>();
        for made in ["auric_ore", "mirrorof_kalandra", "the_camper"] {
            let kind = number(What::Item, made);
            println!("{made}: {:?}", with(kind));
            assert!(!of(kind).is_empty(), "{made} cannot be made");
            assert_eq!(of(kind).iter().any(|r| mods::may_make(g, r.clone(), p.clone())), made == "the_camper", "{made}");
        }
        for (kind, what) in [(4956, "the Zenith"), (55, "the enchanted boomerang"), (51, "jester's arrows"), (3468, "solar wings"), (2997, "a wormhole potion"), (321, "a tombstone")] {
            println!("{what}: {:?} at {:?}", with(kind), of(kind).iter().map(|r| r.required_tile.get()).collect::<Vec<_>>());
        }
        // Vanilla's recipe of the recon scope is gone, the mod's own (a rifle scope and putrid scent) is there.
        assert!(with(4005).len() == 1 && with(4005)[0][0].0 == "1300", "{:?}", with(4005));
        assert!(of(51)[0].create_item.get().stack.get() >= 50 && with(51)[0][0].1 == 50);
        assert!(with(4956)[0].iter().any(|i| *i == ("auric_bar".to_string(), 5)));
        assert_eq!(of(4956)[0].required_tile.get(), number(What::Tile, "cosmic_anvil"));

        // The sea at the edge and the abyss under it: their tiles, and where they lie.
        let left = [40, g.main.max_tiles_x.get() - 100];
        let deep = |part: f64| (g.main.rock_layer.get() + g.main.max_tiles_y.get() as f64 * part) as i32;
        let places = [
            ("sulphurous_sea_biome", "sulphurous_sand", g.main.world_surface.get() as i32 - 100),
            ("abyss_layer1_biome", "sulphurous_shale", g.main.world_surface.get() as i32 + 60),
            ("abyss_layer2_biome", "abyss_gravel", deep(0.06)),
            ("abyss_layer3_biome", "pyre_mantle", deep(0.17)),
            ("abyss_layer4_biome", "voidstone", deep(0.28)),
        ];
        for (biome, ground, y) in places {
            let kind = number(What::Tile, ground);
            let found: Vec<bool> = left.iter().map(|&x| {
                (0..60).for_each(|i| (0..20).for_each(|j| {
                    tile::clear_everything(g, g.grid.at(x + i, y + j));
                    if j > 9 {
                        world_gen::place_tile(g, x + i, y + j, kind, true, true, -1, 0);
                    }
                }));
                p.position.set(Vector2::new_f32_f32((x + 30) as f32 * 16.0, (y + 5) as f32 * 16.0));
                // Everybody has his turn once a second; the layers ask what the last turn found.
                for t in 0..240 {
                    g.main.game_update_count.set(t);
                    mods::biomes::tick(g);
                    mods::tick(g);
                }
                mods::biomes::in_biome(g, &p, &format!("calamity_mod:{biome}"))
            }).collect();
            println!("{biome}: {found:?}");
            assert!(found.contains(&true), "{biome} is never there");
        }
        println!("{}", g.mods.notes.borrow().iter().filter(|n| !n.contains("nothing removed")).cloned().collect::<Vec<_>>().join("\n"));
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
