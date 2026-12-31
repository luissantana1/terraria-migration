//! Plan 82, 14c-1: a mod's new projectile, buff and sound, its code, and what can go wrong with that. The module is `rust/mods/test/code`.
#![cfg(feature = "wasm")]

use std::path::{Path, PathBuf};
use trs_game::game::Game;
use trs_game::mods::{self, load};
use trs_game::state::{item, mount, npc, player, projectile, world_gen};
use trs_worldgen::rt::{Rand, Ref, Str};
use trs_worldgen::vals::Vector2;

const BOLT: i32 = 1136;
const GLOW: i32 = 401;
const BEAST: i32 = 697;
const FRIEND: i32 = 698;

/// A picture of one point.
const PIXEL: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0d\x49\x44\x41\x54\x78\xda\x63\xf8\xdf\xc0\xf0\x1f\x00\x06\x80\x02\x7f\xcf\x12\x09\xf1\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

/// Builds the test's module when it is not there.
fn module() -> Vec<u8> {
    static BUILT: std::sync::Once = std::sync::Once::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let file = root.join("rust/mods/test/mod.wasm");
    BUILT.call_once(|| {
        if !file.is_file() {
            let went = std::process::Command::new(root.join("tools/build-mod.sh")).arg(root.join("rust/mods/test")).status();
            assert!(went.unwrap().success(), "tools/build-mod.sh rust/mods/test");
        }
    });
    std::fs::read(file).unwrap()
}

fn put(folder: &Path, name: &str, text: impl AsRef<[u8]>) {
    let f = folder.join(name);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}
fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trs-code-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    put(&d, "Mods/t/mod.toml", "name = \"test\"");
    put(&d, "Mods/t/items.toml", "[[item]]\nname = \"blade\"\nlike = \"CopperShortsword\"\nshoot = \"test:bolt\"\nbuff = \"test:glow\"\nbuff_time = 60\nuse_sound = \"test:zap\"\n[[item]]\nname = \"bow\"\nlike = \"WoodenBow\"\nuse_sound = \"Item12\"\nshoot = \"FireArrow\"
[[item]]
name = \"hat\"
like = \"CopperHelmet\"
worn = \"look\"
defense = 3
equip = { defense = 2, life = 50, melee_damage = 0.25, crit = 3, classes = { \"test:fire\" = { damage = 0.25, crit = 2 } } }
[[item]]
name = \"shirt\"
like = \"CopperChainmail\"
worn = \"look\"
[[item]]
name = \"boots\"
like = \"Aglet\"
equip = { works_like = [\"HermesBoots\"], no_knock_back = true }
[[item]]
name = \"torch\"
like = \"AmethystStaff\"
class = \"test:fire\"
[[item]]
name = \"saddle\"
like = \"SlimySaddle\"
mount = \"test:steed\"
[[item]]
name = \"wings\"
like = \"AngelWings\"
worn = \"look\"
wing_time = 77");
    put(&d, "Mods/t/equipment.toml", "[[class]]\nname = \"fire\"\ntitle = \"fire damage\"\nlike = \"magic\"\n[[prefix]]\nname = \"hot\"\ntitle = \"Hot\"\nfor = [\"sword\", \"magic\"]\ndamage = 1.5\ncrit = 4\n[[prefix]]\nname = \"thick\"\nfor = [\"accessory\"]\nequip = { defense = 6 }\n[[set]]\nname = \"suit\"\nhead = [\"test:hat\"]\nbody = [\"test:shirt\"]\nbonus = \"It fits\"\nequip = { mana = 60 }");
    put(&d, "Mods/t/mounts.toml", "[[mount]]\nname = \"steed\"\nlike = \"SlimySaddle\"\nbuff = \"test:glow\"\nrun_speed = 11");
    put(&d, "Mods/t/Images/look.png", PIXEL);
    put(&d, "Mods/t/Images/steed_mount_back.png", PIXEL);
    put(&d, "Mods/t/projectiles.toml", "[[projectile]]\nname = \"bolt\"\nlike = \"WoodenArrowFriendly\"\npenetrate = 5");
    put(&d, "Mods/t/buffs.toml", "[[buff]]\nname = \"glow\"\nlike = \"Regeneration\"\ndebuff = true");
    put(&d, "Mods/t/npcs.toml", "[[npc]]\nname = \"beast\"\nlike = \"BlueSlime\"\ntitle = \"The Beast\"\nboss = true\nlife_max = 300\ndamage = 9\n[[npc]]\nname = \"friend\"\nlike = \"Merchant\"\nnames = [\"Bo\"]\nchat = [\"Hello\"]\n[[change]]\nnpc = \"test:friend\"\ndefense = 44");
    put(&d, "Mods/t/tiles.toml", "[[tile]]\nname = \"rock\"\nlike = \"Cobalt\"\nmin_pick = 60\nhardness = 2\ndrop = \"Ruby\"\n[[tile]]\nname = \"bench\"\nlike = \"Anvils\"\ndrop = \"Topaz\"\n[[wall]]\nname = \"bricks\"\nlike = \"GrayBrick\"\ndrop = \"Emerald\"");
    put(&d, "Mods/t/drops.toml", "[[drop]]\nnpc = \"test:beast\"\nitem = \"Ruby\"\n[[drop]]\nnpc = \"test:beast\"\nitem = \"Emerald\"\nwhen = \"after:test:beast\"\n[[drop]]\nnpc = \"BlueSlime\"\nitem = \"Topaz\"");
    put(&d, "Mods/t/shops.toml", "[[sell]]\nnpc = \"test:friend\"\nitem = \"Ruby\"\n[[sell]]\nnpc = \"test:friend\"\nitem = \"Topaz\"\nwhen = \"after:test:beast\"");
    let wav = [b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0data\x04\0\0\0".as_slice(), &[1, 0, 2, 0]].concat();
    put(&d, "Mods/t/Sounds/zap.wav", &wav);
    put(&d, "Mods/t/Replace/Sounds/Item_1.wav", &wav);
    put(&d, "Mods/t/mod.wasm", module());
    d
}

fn game(name: &str, f: impl FnOnce(&Game) + Send + 'static) {
    let d = fresh(name);
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        assert!(g.unstarted.borrow().iter().all(|u| u.1.starts_with("later: ")), "{:?}", g.unstarted.borrow());
        println!("{}", g.mods.loaded.report.join("\n"));
        assert_eq!(g.mods.loaded.mods.len(), 1);
        g.main.my_player.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        f(&g);
        std::fs::remove_dir_all(d).unwrap();
    };
    if let Err(e) = std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join() {
        // The game's own exceptions say nothing by themselves.
        if let Some(e) = e.downcast_ref::<trs_worldgen::rt::Exception>() {
            println!("an exception of the game: {}", e.0);
        }
        std::panic::resume_unwind(e);
    }
}

fn shot(g: &Game, i: usize, kind: i32) -> Ref<projectile::Object> {
    let p = g.main.projectile.get().at(i).get();
    projectile::set_defaults(g, &p, kind);
    p.who_am_i.set(i as i32);
    p.active.set(true);
    p
}
fn beast(g: &Game, i: usize, kind: i32) -> Ref<npc::Object> {
    let n = g.main.npc.get().at(i).get();
    npc::set_defaults(g, &n, kind, Default::default());
    n.who_am_i.set(i as i32);
    n.active.set(true);
    n
}
fn me(g: &Game) -> Ref<player::Object> {
    g.main.player.get().at(0).get()
}

#[test]
fn new_things_have_their_numbers_and_lists() {
    game("things", |g| {
        let (p, arrow) = (shot(g, 0, BOLT), shot(g, 1, 1));
        assert_eq!((p.type_.get(), p.ai_style.get(), p.arrow.get(), p.penetrate.get(), p.max_penetrate.get()), (BOLT, 1, true, 5, 5));
        assert_eq!((arrow.type_.get(), arrow.penetrate.get(), g.projectile_id.count.get() as i32, g.buff_id.count.get()), (1, 1, BOLT + 1, GLOW + 1));
        // The one of vanilla it is like, while vanilla's code runs; once more inside; then its own again.
        mods::enter_projectile(g, p.clone());
        assert_eq!(p.type_.get(), 1);
        mods::enter_projectile(g, p.clone());
        mods::leave_projectile(g, p.clone());
        assert_eq!(p.type_.get(), 1);
        mods::post_projectile_ai(g, p.clone());
        assert_eq!((p.local_ai.get().at(1).get(), p.type_.get()), (1.0, 1), "its code sees its own number");
        mods::leave_projectile(g, p.clone());
        assert_eq!(p.type_.get(), BOLT);
        // Made into another one meanwhile.
        mods::enter_projectile(g, p.clone());
        projectile::set_defaults(g, &p, 1);
        mods::leave_projectile(g, p.clone());
        assert_eq!(p.type_.get(), 1);

        let blade = g.content_samples.items_by_type.get().get(&g.mods.loaded.id("test:blade").unwrap());
        let bow = g.content_samples.items_by_type.get().get(&g.mods.loaded.id("test:bow").unwrap());
        assert_eq!((blade.shoot.get(), blade.buff_type.get(), blade.use_sound.get().legacy_sound_style_sound_id.get()), (BOLT, GLOW, load::FIRST_SOUND));
        assert_eq!((bow.shoot.get(), bow.use_sound.get().legacy_sound_style_sound_id.get(), bow.use_sound.get().legacy_sound_style_style.get()), (2, 2, 12));
        let of = |a: &trs_worldgen::rt::Var<trs_worldgen::rt::Arr<bool>>, n: i32| a.get().at(n as usize).get();
        assert!(of(&g.main.debuff, GLOW) && !of(&g.main.debuff, 2) && !of(&g.main.buff_no_save, GLOW));
        let all = trs_game::mods::apply::frame(g).map(|b| terraria_rs::item::modded::decode(&b).unwrap()).unwrap();
        assert_eq!((all.projectiles.len(), all.buffs.len(), all.sounds.len(), all.projectiles[0].like), (1, 1, 1, 1));
        assert_eq!(g.mods.loaded.replaced().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Sounds/Item_1"]);
    });
}

#[test]
fn code_of_items_projectiles_and_buffs_runs() {
    game("runs", |g| {
        let p = me(g);
        let blade = item::new(g);
        trs_game::given::item_set_defaults(g, &blade, g.mods.loaded.id("test:blade").unwrap(), Default::default());
        p.stat_mana.set(13);
        assert!(!mods::can_use_item(g, p.clone(), blade.clone()));
        mods::use_item(g, p.clone(), blade.clone());
        assert_eq!(p.stat_mana.get(), 7);
        assert!(mods::can_use_item(g, p.clone(), blade.clone()));
        assert!(!mods::shoot(g, p.clone(), blade, Vector2::new_f32_f32(50.0, 60.0), 3.0, 4.0, 1, 10, 2.5), "in the place of vanilla's");
        let made = g.main.projectile.get().to_list().to_vec().into_iter().find(|p| p.active.get()).expect("the shot");
        assert_eq!((made.type_.get(), made.damage.get(), made.knock_back.get(), made.velocity.get().y, made.ai.get().at(0).get()), (BOLT, 20, 2.5, 4.0, 1.0));
        assert!(!mods::tile_collide(g, made.clone(), Vector2::new_f32_f32(1.0, 0.0)) && mods::tile_collide(g, made.clone(), Vector2::new_f32_f32(9.0, 0.0)));
        made.active.set(false);

        // A module that waits for the game is asked again.
        let two = [shot(g, 5, BOLT), shot(g, 6, BOLT)];
        projectile::kill(g, &two[0]);
        assert_eq!(two.iter().map(|p| (p.active.get(), p.local_ai.get().at(0).get())).collect::<Vec<_>>(), [(false, 101.0), (false, 1.0)]);

        p.buff_type.get().at(2).set(GLOW);
        mods::player_buff(g, p.clone(), 2);
        mods::player_buff(g, p.clone(), 1);
        assert_eq!(p.life_regen.get(), 42);
        let n = beast(g, 0, 3);
        n.buff_type.get().at(0).set(GLOW);
        mods::npc_buff(g, n.clone(), 0);
        assert_eq!(n.life_regen.get(), -8);
    });
}

#[test]
fn a_new_npc_is_vanillas_for_vanilla_and_its_own_for_itself() {
    game("npcs", |g| {
        let n = beast(g, 0, BEAST);
        assert_eq!((n.type_.get(), n.net_id.get(), n.ai_style.get(), n.life_max.get(), n.life.get(), n.boss.get()), (BEAST, BEAST, 1, 300, 300, true));
        assert_eq!((g.npcid.count.get() as i32, g.main.npc_frame_count.get().len()), (FRIEND + 1, FRIEND + 1));
        assert_eq!(beast(g, 1, FRIEND).defense.get(), 44, "a change of a mod's own");
        // Worn as the slime, once more as itself inside.
        mods::enter_npc(g, n.clone(), true);
        assert_eq!((n.type_.get(), n.net_id.get(), mods::npc_kind(g, &n)), (1, 1, BEAST));
        assert!(!mods::pre_ai(g, n.clone()), "its code is in the place of the slime's");
        assert_eq!((n.type_.get(), n.local_ai.get().at(0).get()), (1, 1.0));
        mods::enter_npc(g, n.clone(), false);
        assert_eq!(n.type_.get(), BEAST);
        mods::leave_npc(g, n.clone());
        mods::leave_npc(g, n.clone());
        assert_eq!((n.type_.get(), n.net_id.get()), (BEAST, BEAST));
        // Made into another one meanwhile.
        mods::enter_npc(g, n.clone(), true);
        npc::set_defaults(g, &n, 3, Default::default());
        mods::leave_npc(g, n.clone());
        assert_eq!((n.type_.get(), mods::npc_kind(g, &n)), (3, 3));
        // The real update.
        let n = beast(g, 0, BEAST);
        n.position.set(Vector2::new_f32_f32(3000.0, 3000.0));
        npc::update_npc(g, &n, 0);
        assert_eq!(n.type_.get(), BEAST);
        mods::npc_hit_player(g, n, me(g));
        assert_eq!(me(g).stat_mana.get(), 3);
        let all = trs_game::mods::apply::frame(g).map(|b| terraria_rs::item::modded::decode(&b).unwrap()).unwrap();
        println!("{:?}", all.pages);
        assert_eq!(all.npcs.iter().map(|n| (n.like, n.boss)).collect::<Vec<_>>(), [(1, true), (17, false)]);
        let page = all.pages.iter().find(|p| p.npc == BEAST).unwrap();
        assert_eq!((page.life_max, page.damage, page.drops.len(), page.drops[1].notes.join("")), (300, 9, 2, "After The Beast".to_string()));
        assert!(all.pages.iter().any(|p| p.npc == 1 && p.drops.len() > 1), "the slime's page has the topaz");
    });
}

#[test]
fn hits_death_drops_marks_and_shops() {
    game("death", |g| {
        let dropped = |g: &Game| {
            let all = g.main.item.get().to_list().to_vec();
            all.iter().filter(|i| trs_game::state::world_item::get_active(g, i)).map(|i| i.inner.get().type_.get()).collect::<Vec<_>>()
        };
        let sold = |g: &Game| {
            let shop = trs_game::state::chest::create_shop(g);
            trs_game::state::chest::setup_shop(g, &shop, 26);
            shop.item.get().to_list().to_vec().iter().map(|i| i.type_.get()).filter(|t| *t > 0).collect::<Vec<_>>()
        };
        assert_eq!((sold(g), mods::shops(g), mods::shop_owner(g, 0)), (vec![178], 1, FRIEND));
        for (round, gems) in [(0, vec![178]), (1, vec![178, 179])] {
            g.main.item.get().to_list().to_vec().iter().for_each(|i| trs_game::state::world_item::turn_to_air(g, i));
            g.main.npc.get().to_list().to_vec().iter().for_each(|n| n.active.set(false));
            let n = beast(g, 0, BEAST);
            n.position.set(Vector2::new_f32_f32(3000.0, 3000.0));
            npc::strike_npc(g, &n, 20, 0.0, 1, false, false, 0);
            assert!(n.local_ai.get().at(1).get() > 5.0 && n.life.get() < 300 && n.type_.get() == BEAST);
            npc::strike_npc(g, &n, 5000, 0.0, 1, false, false, 0);
            let mut all = dropped(g);
            all.retain(|i| [178, 179, 180, 23].contains(i));
            all.sort();
            assert_eq!((n.active.get(), all), (false, gems), "round {round}: its own drops, not the slime's; the emerald once it is beaten");
            assert_eq!((mods::mark(g, "test:beast"), mods::mark(g, "test:left")), (1, 2), "the dying one still counts");
        }
        assert_eq!(sold(g), [178, 180]);
        mods::set_mark(g, "test:quiet", 1);
        g.main.item.get().to_list().to_vec().iter().for_each(|i| trs_game::state::world_item::turn_to_air(g, i));
        npc::strike_npc(g, &beast(g, 5, BEAST), 5000, 0.0, 1, false, false, 0);
        assert!(!dropped(g).contains(&178), "its code said no");
        // Arrival, talk, the world's own code.
        assert_eq!((mods::arrivals(g, 0), mods::arrivals(g, 22)), (FRIEND, 22));
        assert!(g.main.town_npc_can_spawn.get().at(FRIEND as usize).get());
        let f = beast(g, 6, FRIEND);
        assert_eq!(npc::get_chat(g, &f), Str::new("Hello"));
        g.main.hard_mode.set(true);
        assert_eq!(npc::get_chat(g, &f), Str::new("It is hard now"));
        assert_eq!(mods::arrivals(g, 0), 0, "he is here");
        trs_game::given::town_npc_data(g, FRIEND, 6);
        assert_eq!(npc::get_given_name2(g, &f), Str::new("Bo"));
        mods::tick(g);
        mods::tick(g);
        assert_eq!(mods::mark(g, "test:ticks"), 2);
    });
}

/// What the mod's own code throws costs that one creature, as in vanilla, and not the function: also after many times, each with much on the module's stack.
#[test]
fn what_a_mod_throws_costs_that_one_only() {
    use trs_worldgen::rt::{attempt, Flow};
    game("throws", |g| {
        let went = |n: &Ref<npc::Object>, how: f32| {
            n.local_ai.get().at(0).set(how);
            attempt(|| { mods::pre_ai(g, n.clone()); Flow::<()>::Next }).is_some()
        };
        for round in 0..100 {
            let (a, b) = (beast(g, 0, 21), beast(g, 1, 21));
            assert!(!went(&a, 1.0) && !went(&a, 2.0), "round {round}: vanilla's loop hears of it");
            assert!(went(&b, 0.0) && b.local_ai.get().at(1).get() == 1.0, "round {round}: the others go on");
        }
        assert!(g.mods.lame.borrow().len() == 1 && g.mods.failed.borrow().is_empty(), "said once");
        let n = beast(g, 2, 21);
        assert!(went(&n, 3.0) && n.type_.get() == 3, "its kind is only a number until its defaults are set");
    });
}

#[test]
fn a_function_that_fails_or_hangs_is_left_out() {
    // The blue slime's stops with a mistake, the zombie's does not come back.
    for kind in [1, 3] {
        game(&format!("fails{kind}"), move |g| {
            let (n, other) = (beast(g, 0, kind), beast(g, 1, 2));
            assert!(mods::pre_ai(g, other.clone()));
            mods::post_ai(g, other.clone());
            assert_eq!(other.ai.get().at(3).get(), 1.0);
            assert!(mods::pre_ai(g, n.clone()), "vanilla's runs in its place");
            let t = std::time::Instant::now();
            assert!(mods::pre_ai(g, n) && t.elapsed().as_millis() < 100, "it is not asked again");
            mods::post_ai(g, other.clone());
            assert_eq!(other.ai.get().at(3).get(), 2.0, "the rest of the mod goes on");
        });
    }
}

#[test]
fn a_mod_with_wrong_code_stays_out() {
    let cases: [(&str, &str, &[u8], &str); 8] = [
        ("nonpc", "npcs.toml", b"[[npc]]\nname = \"beast\"\nlike = \"BlueSlme\"", "beast: vanilla has no NPC \"BlueSlme\""),
        ("place", "npcs.toml", b"[[npc]]\nname = \"beast\"\nlike = \"BlueSlime\"\nspawn = { chance = [1, 2], where = [\"moon\"] }", "\"moon\" is no biome of a mod (mod:name) and none of"),
        ("when", "npcs.toml", b"[[npc]]\nname = \"beast\"\nlike = \"BlueSlime\"\narrives = \"soon\"", "beast: arrives: \"soon\" is not"),
        ("noitem", "items.toml", b"", "the function item_blade_can_use: nothing is called blade"),
        ("nocode", "mod.wasm", b"no module", "mod.wasm: "),
        ("nosound", "Sounds/zap.wav", b"RIFF", "zap.wav: "),
        ("noshot", "items.toml", b"[[item]]\nname = \"blade\"\nlike = \"Wood\"\nshoot = \"test:bolts\"", "there is no projectile \"test:bolts\""),
        ("frames", "projectiles.toml", b"[[projectile]]\nname = \"bolt\"\nlike = \"FireArrow\"\nframes = 3", "frames without a picture"),
    ];
    for (name, file, text, why) in cases {
        let d = fresh(name);
        ["equipment.toml", "mounts.toml"].iter().for_each(|f| std::fs::remove_file(d.join("Mods/t").join(f)).unwrap());
        put(&d, &format!("Mods/t/{file}"), text);
        let said = load::read(&d.join("Mods")).report.join("\n");
        assert!(said.contains("NOT LOADED") && said.contains(why), "{name}: {said}");
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// 14c-3a: blocks, a piece of furniture and walls: put, hit, broken, what they leave, and their code.
#[test]
fn tiles_and_walls_of_a_mod() {
    game("tiles", |g| {
        const ROCK: i32 = 754;
        const BENCH: i32 = 755;
        const BRICKS: i32 = 367;
        let kind = |x: i32, y: i32| { let t = g.grid.at(x, y); if t.s_tile_header.get() & 32 != 0 { t.type_.get() as i32 } else { -1 } };
        let left = || {
            let all = g.main.item.get().to_list().to_vec().into_iter().map(|i| i.inner.get()).filter(|i| i.type_.get() > 0 && i.stack.get() > 0).collect::<Vec<_>>();
            all.into_iter().map(|i| { let n = (i.type_.get(), i.stack.get()); item::turn_to_air(g, &i); n }).collect::<Vec<_>>()
        };
        assert_eq!((g.tile_id.count.get(), g.wall_id.count.get()), (756, 368));
        assert!(g.main.tile_solid.get().at(ROCK as usize).get() && g.main.tile_frame_important.get().at(BENCH as usize).get() && !g.main.tile_frame_important.get().at(ROCK as usize).get());
        assert_eq!((mods::pick_damage(g, ROCK, 59, 30), mods::pick_damage(g, ROCK, 60, 30), mods::pick_damage(g, BENCH, 60, 30), mods::pick_damage(g, -1, 60, 30)), (0, 30, 30, 30));

        // A floor of vanilla's, furniture on it.
        (100..106).for_each(|x| assert!(world_gen::place_tile(g, x, 100, 1, true, false, -1, 0)));
        assert_eq!(mods::reach::place_tile(g, 102, 99, BENCH), Ok(1));
        assert_eq!((kind(102, 99), kind(103, 99), g.grid.at(103, 99).frame_x.get()), (BENCH, BENCH, 18));
        assert_eq!(mods::reach::place_tile(g, 103, 95, BENCH), Ok(0), "nothing under it");
        world_gen::tile_frame(g, 102, 99, false, false);
        assert_eq!((kind(102, 99), left()), (BENCH, vec![]), "it stands");
        assert!(mods::use_tile(g, me(g), 103, 99) && !mods::use_tile(g, me(g), 103, 100));
        // One half goes: all of it, one item, its code once.
        world_gen::kill_tile(g, 103, 99, false, false, false);
        assert_eq!((kind(102, 99), kind(103, 99), left()), (-1, -1, vec![(180, 1)]));
        assert_eq!((mods::mark(g, "test:benches"), mods::mark(g, "test:bench_at")), (1, 102 * 10_000 + 99));
        // The floor goes from under it.
        assert_eq!(mods::reach::place_tile(g, 102, 99, BENCH), Ok(1));
        world_gen::kill_tile(g, 103, 100, false, false, true);
        assert_eq!((kind(102, 99), kind(103, 99), left(), mods::mark(g, "test:benches")), (-1, -1, vec![(180, 1)], 2));

        // A block: it grows by its code, with a wall behind.
        assert_eq!(mods::reach::place_tile(g, 101, 99, ROCK), Ok(1));
        mods::tile_tick(g, 101, 99);
        assert_eq!((kind(101, 98), g.grid.at(101, 98).wall.get() as i32), (ROCK, BRICKS));
        world_gen::kill_tile(g, 101, 98, true, false, false);
        assert_eq!((kind(101, 98), left()), (ROCK, vec![]), "a hit alone");
        world_gen::kill_tile(g, 101, 98, false, false, false);
        world_gen::kill_wall(g, 101, 98, false);
        assert_eq!((kind(101, 98), g.grid.at(101, 98).wall.get(), left()), (-1, 0, vec![(178, 1), (179, 1)]));
        assert!(mods::reach::place_tile(g, 1, 1, 756).is_err() && mods::reach::tile(g, -5, 99999) == -1);
    });
}

/// 14c-3b: what is worn has its own look and gives what the file and the code say; sets, kinds of damage, prefixes and mounts.
#[test]
fn equipment_of_a_mod() {
    game("worn", |g| {
        let (p, id) = (me(g), |n: &str| g.mods.loaded.id(&format!("test:{n}")).unwrap());
        p.active.set(true);
        let set = |i: &Ref<item::Object>, n: &str, prefix: i32| {
            trs_game::given::item_set_defaults(g, i, id(n), Default::default());
            trs_game::given::item_prefix_i32(g, i, prefix);
        };
        let armor = |n: usize| p.armor.get().at(n).get();
        // The numbers of the looks, and vanilla's lists with them.
        set(&armor(0), "hat", 0);
        set(&armor(1), "shirt", 0);
        assert_eq!((armor(0).head_slot.get(), armor(1).body_slot.get(), g.armor_i_ds_head.count.get(), g.armor_i_ds_legs.count.get(), g.armor_i_ds_wing.count.get()), (293, 262, 294, 254, 53));
        let wings = g.armor_i_ds_wing_sets.stats.get();
        let (own, like) = (wings.at(52).get(), wings.at(2).get());
        assert_eq!((own.fly_time, own.acc_run_speed_override), (77, like.acc_run_speed_override));

        let tick = || {
            player::reset_effects(g, &p);
            player::update_equips(g, &p, 0);
            player::update_armor_sets(g, &p, 0);
            mods::player_tick(g, p.clone());
        };
        tick();
        assert_eq!((p.stat_defense.get(), p.stat_life_max2.get() - p.stat_life_max.get(), p.melee_damage.get(), p.melee_crit.get(), p.max_minions.get()), (3 + 2 + armor(1).defense.get(), 50, 1.25, 7, 2));
        assert_eq!(p.stat_mana_max2.get() - p.stat_mana_max.get(), 60, "the set of two parts");
        // Hat and set: for the weapons of its kind only, besides vanilla's of the kind it is like.
        let (fire, magic) = (item::new(g), item::new(g));
        set(&fire, "torch", 0);
        trs_game::given::item_set_defaults(g, &magic, 739, Default::default());
        assert!(fire.magic.get() && !fire.melee.get());
        assert_eq!((player::get_weapon_damage_multiplier(g, &p, fire.clone()), player::get_weapon_damage_multiplier(g, &p, magic.clone())), (1.75, 1.0));
        assert_eq!(player::get_weapon_crit(g, &p, fire.clone()) - fire.crit.get(), player::get_weapon_crit(g, &p, magic.clone()) - magic.crit.get() + 9);
        assert_eq!(mods::gear::bonuses(g), [(0.75, 9)]);
        // Without the shirt there is no set.
        item::turn_to_air(g, &armor(1));
        tick();
        assert_eq!((p.stat_mana_max2.get() - p.stat_mana_max.get(), mods::gear::bonuses(g)), (0, vec![(0.25, 2)]));

        // An accessory with a prefix, which works like another one too.
        let words = |n: &str| g.mods.loaded.number(load::What::Prefix, n).unwrap();
        set(&armor(3), "boots", words("test:thick"));
        assert_eq!((armor(3).prefix.get(), words("test:hot"), g.prefix_id.count.get()), (99, 98, 100));
        let before = (p.stat_defense.get(), p.acc_run_speed.get());
        tick();
        assert_eq!((p.stat_defense.get() - before.0, p.no_knockback.get(), p.acc_run_speed.get()), (6, true, 6.0));
        let plain = (fire.damage.get(), fire.crit.get());
        set(&fire, "torch", 98);
        assert_eq!((fire.damage.get(), fire.crit.get(), fire.prefix.get()), ((plain.0 as f32 * 1.5) as i32, plain.1 + 4, 98));
        // It comes by itself too, on what it is for.
        let rolled = |i: &str| (0..400).filter(|_| { let it = item::new(g); set(&it, i, -1); it.prefix.get() == 98 }).count();
        assert!(rolled("torch") > 0 && rolled("boots") == 0);

        // The mount: vanilla's kind with its own values, known by its buff.
        assert_eq!((g.content_samples.items_by_type.get().get(&id("saddle")).mount_type.get(), g.mount_id.count.get()), (66, 67));
        let m = p.mount.get();
        mount::set_mount(g, &m, 66, p.clone());
        assert_eq!((m.type_.get(), mods::mount_number(g, m.clone()), m.data.get().run_speed.get(), m.data.get().buff.get()), (3, 66, 11.0, GLOW));
        assert!(m.active.get() && p.buff_type.get().to_list().to_vec().contains(&GLOW));
        mount::set_mount(g, &m, 3, p.clone());
        assert_eq!((m.type_.get(), mods::mount_number(g, m.clone())), (3, 3));
        mount::dismount(g, &m, p.clone(), false);

        // He is hurt, and dies the second time.
        assert_eq!((mods::player_hurt(g, p.clone(), 40, -1, false), mods::player_hurt(g, p.clone(), 1, 1, false), mods::player_hurt(g, p.clone(), 40, 1, true)), (20, i32::MIN, 40));
        p.stat_life.set(0);
        assert!(!mods::player_dies(g, p.clone()) && p.stat_life.get() == 1 && mods::player_dies(g, p.clone()));
        assert_eq!((mods::gear::value(g, &p, "test:ticks"), mods::gear::value(g, &p, "test:from"), mods::gear::value(g, &p, "test:none")), (3, 1, 0));

        let all = mods::apply::frame(g).map(|b| terraria_rs::item::modded::decode(&b).unwrap()).unwrap();
        assert_eq!((all.worn.iter().map(|w| (w.at, w.own)).collect::<Vec<_>>(), all.mounts.len(), all.prefixes.len(), all.classes, all.classed), (vec![(0, 293), (1, 262), (9, 52)], 1, 2, vec!["fire damage".to_string()], vec![(id("torch"), 0)]));
        assert!(all.mounts[0].images[0].ends_with("steed_mount_back.png") && all.mounts[0].images[1].is_empty());
    });
}

/// What code keeps with a character and prefixes of mods, saved, without the mod, and back.
#[test]
fn a_character_keeps_prefixes_and_values() {
    game("kept", |g| {
        let p = player::new(g);
        p.name.set(Str::new("Bea"));
        let inv = p.inventory.get();
        let word = |n: usize| (inv.at(n).get().type_.get(), inv.at(n).get().prefix.get());
        for (n, kind) in [(2, 1), (5, g.mods.loaded.id("test:torch").unwrap())] {
            trs_game::given::item_set_defaults(g, &inv.at(n).get(), kind, Default::default());
            trs_game::given::item_prefix_i32(g, &inv.at(n).get(), 98);
        }
        mods::gear::set_value(g, &p, "test:level", 12);
        mods::gear::set_value(g, &p, "other:kept", 5);
        let f = trs_game::files::create_player(g, &p).unwrap();
        assert_eq!((word(2).1, word(5).1), (98, 98), "what he carries is as it was");
        let q = trs_game::files::get_player_file(g, &f.path.get()).player_file_data_player.get();
        let inv = q.inventory.get();
        let damage = |n: usize| (inv.at(n).get().prefix.get(), inv.at(n).get().damage.get());
        assert_eq!((damage(2), damage(5)), ((98, p.inventory.get().at(2).get().damage.get()), (98, p.inventory.get().at(5).get().damage.get())));
        assert_eq!((mods::gear::value(g, &q, "test:level"), mods::gear::value(g, &q, "other:kept")), (12, 5));
        // Vanilla's file has no word of a mod.
        let beside = trs_game::mods::saves::beside_of(Path::new(f.path.get().0.as_deref().unwrap()));
        std::fs::remove_file(beside).unwrap();
        let q = trs_game::files::get_player_file(g, &f.path.get()).player_file_data_player.get();
        assert_eq!((q.inventory.get().at(2).get().prefix.get(), q.inventory.get().at(5).get().type_.get(), mods::gear::value(g, &q, "test:level")), (0, 0, 0));
    });
}

#[test]
fn equipment_with_a_mistake_keeps_the_mod_out() {
    let cases = [
        ("items.toml", "[[item]]\nname = \"a\"\nlike = \"Wood\"\nworn = \"look\"", "is not seen when it is worn"),
        ("items.toml", "[[item]]\nname = \"a\"\nlike = \"CopperHelmet\"\nworn = \"gone\"", "there is no picture Images/gone.png"),
        ("items.toml", "[[item]]\nname = \"a\"\nlike = \"CopperHelmet\"\nequip = { speed = 1 }", "equip: speed is not known"),
        ("items.toml", "[[item]]\nname = \"a\"\nlike = \"CopperHelmet\"\nhead_slot = 1", "how it looks when worn is `worn`"),
        ("items.toml", "[[item]]\nname = \"a\"\nlike = \"WoodenSword\"\nclass = \"m:no\"", "there is no class \"m:no\""),
        ("equipment.toml", "[[class]]\nname = \"a\"\nlike = \"fire\"", "like is not melee, ranged, magic or summon"),
        ("equipment.toml", "[[prefix]]\nname = \"a\"\nfor = [\"hats\"]", "\"hats\" is none of weapon, sword"),
        ("equipment.toml", "[[prefix]]\nname = \"a\"\nfor = [\"sword\"]\nequip = { defense = 1 }", "accessories only"),
        ("equipment.toml", "[[set]]\nname = \"a\"\nhead = [\"CopperHelmet\"]", "at least two"),
        ("equipment.toml", "[[sets]]\nname = \"a\"", "sets is not known"),
        ("mounts.toml", "[[mount]]\nname = \"a\"\nlike = \"Wood\"\nbuff = \"m:b\"", "no item of vanilla that calls a mount"),
        ("mounts.toml", "[[mount]]\nname = \"a\"\nlike = \"SlimySaddle\"\nbuff = \"Swiftness\"", "there is no buff of a mod"),
    ];
    for (n, (file, text, why)) in cases.into_iter().enumerate() {
        let d = std::env::temp_dir().join(format!("trs-gear-{n}-{}", std::process::id()));
        put(&d, "m/mod.toml", "name = \"m\"");
        put(&d, "m/Images/look.png", PIXEL);
        put(&d, &format!("m/{file}"), text);
        let l = load::read(&d);
        assert!(l.mods.is_empty() && l.report[0].contains(why), "{text}: {:?}", l.report);
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// The plain values that come together (`lately` in `rust/mods/api` puts them back by their numbers) are those that come one by one.
#[test]
fn plain_values_together_are_those_one_by_one() {
    use mods::reach::{self, numbers};
    use numbers::what;
    game("together", |g| {
        let (n, p) = (g.main.npc.get().at(3).get(), g.main.projectile.get().at(7).get());
        // Each value another, as far as it can.
        for (what, slot, last) in [(what::NPC, 3, numbers::npc::NET_UPDATE), (what::PROJECTILE, 7, numbers::projectile::HIDE)] {
            for f in (0..=last).filter(|f| *f != numbers::npc::KIND) {
                reach::value(g, what, slot, f, Some((f * 3 % 50) as f64 + 0.5 * (f % 3) as f64)).unwrap();
            }
        }
        (n.type_.set(BEAST), p.type_.set(BOLT));
        for (what, slot, last, lists) in [
            (what::NPC, 3, numbers::npc::CHASED, numbers::npc::AI0..=numbers::npc::LOCAL3),
            (what::PROJECTILE, 7, numbers::projectile::HIDE, numbers::projectile::AI0..=numbers::projectile::LOCAL2),
            (what::WORLD, 0, numbers::world::WINDY, 1..=0),
        ] {
            let alone: Vec<f64> = (0..=last).filter(|f| !lists.contains(f)).map(|f| reach::value(g, what, slot, f, None).unwrap()).collect();
            let mut all = vec![];
            reach::block(g, what, slot, 1, |v| all.extend_from_slice(v)).unwrap();
            assert_eq!(all, alone, "of {what}");
        }
        // A search through all creatures brings what it wants, each to the same place; of an empty slot only that it is empty.
        let mut one_by_one = vec![];
        reach::block(g, what::NPC, 0, 200, |v| one_by_one.push(v.to_vec())).unwrap();
        for all in [false, true] {
            let mut to = vec![0xffu8; 200 * 27 * 8];
            reach::search_npcs(g, all, &mut to).unwrap();
            for (slot, (row, own)) in to.chunks_exact(27 * 8).zip(&one_by_one).enumerate() {
                assert_eq!(own.len(), 27);
                for (f, (b, v)) in row.chunks_exact(8).zip(own).enumerate() {
                    let brought = f == 6 || own[6] != 0.0 && (all || [0, 1, 4, 5, 10, 11, 20, 22, 26].contains(&f));
                    assert_eq!(b, if brought { v.to_le_bytes() } else { [0xff; 8] }, "value {f} of {slot}");
                }
            }
        }
        assert!(one_by_one.iter().any(|v| v[6] != 0.0) && one_by_one.iter().any(|v| v[6] == 0.0));
        assert!(reach::search_npcs(g, false, &mut [0; 8]).is_err());
        // What a creature is under comes at once, and is what each place says by itself.
        reach::part(g, what::NPC, 1, numbers::npc_list::BUFF_TYPE, 3, Some(24.0)).unwrap();
        reach::part(g, what::NPC, 1, numbers::npc_list::BUFF_TIME, 3, Some(77.0)).unwrap();
        for slot in [0, 1, 199] {
            let alone: Vec<f64> = [numbers::npc_list::BUFF_TYPE, numbers::npc_list::BUFF_TIME]
                .iter()
                .flat_map(|l| (0..20).map(|i| reach::part(g, what::NPC, slot, *l, i, None).unwrap()))
                .collect();
            let mut all = vec![];
            reach::block(g, what::NPC | 1 << 8, slot, 1, |v| all.extend_from_slice(v)).unwrap();
            assert_eq!(all, alone, "of {slot}");
        }
        // A shot goes from one creature within its reach to the next: the same ones as when each is looked at.
        let shot = g.main.projectile.get().at(7).get();
        for (kind, x, y) in [(1, 0, 0), (1, 3, -9), (76, 0, 0), (1, 5000, 0)] {
            shot.type_.set(kind);
            let near = g.main.npc.get().at(one_by_one.iter().position(|v| v[6] != 0.0).unwrap()).get().position.get();
            let hit = trs_game::state::Rectangle::new(near.x as i32 + x, near.y as i32 + y, 10, 10);
            let looked: Vec<i32> = (0..200)
                .filter(|i| {
                    let n = g.main.npc.get().at(*i as usize).get();
                    let r = trs_game::state::npc::get_rect(g, &n);
                    let meets = r.x - 8 < hit.x + 10 && hit.x < r.x + r.width + 8 && r.y - 8 < hit.y + 10 && hit.y < r.y + r.height + 8;
                    n.active.get() && (kind == 76 || meets)
                })
                .collect();
            let mut went = vec![];
            let mut at = trs_game::tell::next_in_reach(g, shot.clone(), 0, hit);
            while at < 200 {
                went.push(at);
                at = trs_game::tell::next_in_reach(g, shot.clone(), at + 1, hit);
            }
            assert_eq!(went, looked, "of the kind {kind} at {x} {y}");
        }
        // Tiles, one below the other, past the end of the world too.
        let high = g.main.max_tiles_y.get();
        for (x, y) in [(100, 300), (5, high - 9), (g.main.max_tiles_x.get() + 3, 0)] {
            for field in 0..=numbers::tile::YELLOW_WIRE {
                let mut run = vec![];
                reach::block(g, what::TILE | field << 8, x << 16 | y, 20, |v| run.extend_from_slice(v)).unwrap();
                let alone: Vec<f64> = (0..20).map(|n| reach::value(g, what::TILE, x << 16 | (y + n), field, None).unwrap()).collect();
                assert_eq!(run, alone, "value {field} at {x} {y}");
            }
        }
        assert!(reach::block(g, what::NPC, 0, 202, |_| {}).is_err() && reach::block(g, what::PLAYER, 0, 1, |_| {}).is_err());
    });
}

/// The way of a shot to its target, written out for mods (`reach::clear_line`), against vanilla's.
#[test]
fn a_clear_line_is_vanillas() {
    use trs_worldgen::vals::Vector2;
    game("line", |g| {
        let mut n = 7u32;
        let mut next = |below: u32| {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            (n >> 8) % below
        };
        let (wide, high) = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        // Few and many tiles, some of them switched off, platforms, and at each edge of the world.
        for (x0, y0) in [(300, 300), (0, 0), (wide - 60, high - 60)] {
            for x in x0..x0 + 60 {
                for y in y0..y0 + 60 {
                    let t = g.grid.at(x, y);
                    t.type_.set([1, 19, 0, 4][next(4) as usize]);
                    t.s_tile_header.set(if next(if x < x0 + 30 { 40 } else { 9 }) > 0 { 0 } else { [32, 32, 96][next(3) as usize] });
                }
            }
        }
        let (mut clear, mut all) = (0, 0);
        for (x0, y0) in [(300, 300), (0, 0), (wide - 60, high - 60)] {
            for _ in 0..60000 {
                let far = [3, 12, 60][next(3) as usize];
                let (x, y) = (next(60) as i32, next(60) as i32);
                let mut place = |d: i32, x: i32| (d + x) as f32 * 16.0 + next(160) as f32 / 10.0;
                let from = Vector2 { x: place(x0, x), y: place(y0, y) };
                let (dx, dy) = (next(far) as i32, next(far) as i32);
                let to = Vector2 { x: ((x0 + dx + x.min(60 - far as i32)) * 16) as f32, y: ((y0 + dy + y.min(60 - far as i32)) * 16) as f32 };
                let vanilla = trs_game::state::collision::can_hit_line(g, from, 0, 0, to, 0, 0);
                assert_eq!(mods::reach::clear_line(g, from.x, from.y, to.x, to.y), vanilla, "{from:?} {to:?}");
                (clear, all) = (clear + vanilla as i32, all + 1);
            }
        }
        assert!(clear > all / 20 && clear < all * 19 / 20, "{clear} of {all}");
    });
}
