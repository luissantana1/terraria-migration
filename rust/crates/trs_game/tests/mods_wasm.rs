//! Plan 82, 14c-1: a mod's new projectile, buff and sound, its code, and what can go wrong with that. The module is `rust/mods/test/code`.
#![cfg(feature = "wasm")]

use std::path::{Path, PathBuf};
use trs_game::game::Game;
use trs_game::mods::{self, load};
use trs_game::state::{item, npc, player, projectile};
use trs_worldgen::rt::{Rand, Ref};
use trs_worldgen::vals::Vector2;

const BOLT: i32 = 1136;
const GLOW: i32 = 401;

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
    put(&d, "Mods/t/items.toml", "[[item]]\nname = \"blade\"\nlike = \"CopperShortsword\"\nshoot = \"test:bolt\"\nbuff = \"test:glow\"\nbuff_time = 60\nuse_sound = \"test:zap\"\n[[item]]\nname = \"bow\"\nlike = \"WoodenBow\"\nuse_sound = \"Item12\"\nshoot = \"FireArrow\"");
    put(&d, "Mods/t/projectiles.toml", "[[projectile]]\nname = \"bolt\"\nlike = \"WoodenArrowFriendly\"\npenetrate = 5");
    put(&d, "Mods/t/buffs.toml", "[[buff]]\nname = \"glow\"\nlike = \"Regeneration\"\ndebuff = true");
    let wav = [b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0data\x04\0\0\0".as_slice(), &[1, 0, 2, 0]].concat();
    put(&d, "Mods/t/Sounds/zap.wav", &wav);
    put(&d, "Mods/t/Replace/Sounds/Item_1.wav", &wav);
    put(&d, "Mods/t/mod.wasm", module());
    d
}

fn game(name: &str, f: impl FnOnce(&Game) + Send + 'static) {
    let d = fresh(name);
    let run = move || {
        let g = Game::start(d.to_str().unwrap());
        g.initialize(Rand::new(1));
        assert!(g.unstarted.borrow().iter().all(|u| u.1.starts_with("later: ")), "{:?}", g.unstarted.borrow());
        println!("{}", g.mods.loaded.report.join("\n"));
        assert_eq!(g.mods.loaded.mods.len(), 1);
        g.main.my_player.set(0);
        f(&g);
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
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
fn code_that_fails_or_hangs_is_switched_off() {
    // The blue slime's reaches for an NPC that cannot be, the zombie's does not come back.
    for kind in [1, 3] {
        game(&format!("fails{kind}"), move |g| {
            let (n, other) = (beast(g, 0, kind), beast(g, 1, 2));
            assert!(mods::pre_ai(g, other.clone()));
            mods::post_ai(g, other.clone());
            assert_eq!(other.ai.get().at(3).get(), 1.0);
            assert!(mods::pre_ai(g, n), "vanilla's runs in its place");
            let t = std::time::Instant::now();
            mods::post_ai(g, other.clone());
            assert!(other.ai.get().at(3).get() == 1.0 && t.elapsed().as_millis() < 100, "it is not asked again");
        });
    }
}

#[test]
fn a_mod_with_wrong_code_stays_out() {
    let cases: [(&str, &str, &[u8], &str); 5] = [
        ("noitem", "items.toml", b"", "the function item_blade_can_use: nothing is called blade"),
        ("nocode", "mod.wasm", b"no module", "mod.wasm: "),
        ("nosound", "Sounds/zap.wav", b"RIFF", "zap.wav: "),
        ("noshot", "items.toml", b"[[item]]\nname = \"blade\"\nlike = \"Wood\"\nshoot = \"test:bolts\"", "there is no projectile \"test:bolts\""),
        ("frames", "projectiles.toml", b"[[projectile]]\nname = \"bolt\"\nlike = \"FireArrow\"\nframes = 3", "frames without a picture"),
    ];
    for (name, file, text, why) in cases {
        let d = fresh(name);
        put(&d, &format!("Mods/t/{file}"), text);
        let said = load::read(&d.join("Mods")).report.join("\n");
        assert!(said.contains("NOT LOADED") && said.contains(why), "{name}: {said}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
