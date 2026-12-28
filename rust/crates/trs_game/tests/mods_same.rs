//! Plan 82, 14g: the same code as a module and built into the game plays the same, tick by tick; the compiled module is kept; a set with mistakes is found
//! without a window.
#![cfg(feature = "wasm")]

use std::path::{Path, PathBuf};
use std::rc::Rc;
use trs_game::game::Game;
use trs_game::mods::hooks::{Hooks, Npc, Of};
use trs_game::mods::load::What;
use trs_game::mods::reach::{self, numbers::npc as field};
use trs_game::mods::{baked, check};
use trs_game::state::{npc, projectile, world_gen};
use trs_worldgen::rt::Rand;

#[path = "../../../mods/twin/code/src/ai.rs"]
mod ai;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn module(name: &str) -> Vec<u8> {
    static BUILDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = BUILDING.lock().unwrap_or_else(|e| e.into_inner());
    let of = root().join("rust/mods").join(name);
    assert!(std::process::Command::new(root().join("tools/build-mod.sh")).arg(&of).status().unwrap().success());
    std::fs::read(of.join("mod.wasm")).unwrap()
}
fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trs-same-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Modded")).unwrap();
    d
}
fn put(d: &Path, name: &str, text: impl AsRef<[u8]>) {
    let f = d.join(name);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}
fn deep<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(1 << 28).spawn(f).unwrap().join().unwrap()
}

struct Baked;
struct Here<'a>(&'a Game);
impl ai::World for Here<'_> {
    fn get(&self, n: i32, f: i32) -> f32 {
        reach::value(self.0, 1, n, f, None).unwrap() as f32
    }
    fn set(&self, n: i32, f: i32, v: f32) {
        reach::value(self.0, 1, n, f, Some(v as f64)).unwrap();
    }
    fn solid(&self, x: i32, y: i32) -> bool {
        reach::solid(self.0, x, y)
    }
    fn random(&self, below: i32) -> i32 {
        reach::random(self.0, below)
    }
    fn shoot(&self, n: i32, at: (f32, f32), speed: (f32, f32)) {
        reach::npc_shoot(self.0, n, at.0, at.1, speed.0, speed.1, 1, 5, 1.0, 0.0, 0.0).unwrap();
    }
}
impl Hooks for Baked {
    fn pre_ai(&self, g: &Game, n: &Npc) -> bool {
        ai::walk(&Here(g), &ai::Fields { x: field::X, y: field::Y, speed_x: field::SPEED_X, speed_y: field::SPEED_Y, ai0: field::AI0, ai1: field::AI1 }, n.who_am_i.get());
        false
    }
}

/// 600 ticks of twenty walkers and what they shoot; every place and speed of every tick.
fn played(d: PathBuf) -> Vec<u32> {
    // Read from the files each time, as in a new program.
    trs_game::mods::load::forget();
    deep(move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        assert!(g.mods.notes.borrow().is_empty() && g.mods.loaded.mods.len() == 1, "{:?} {:?}", g.mods.loaded.report, g.mods.notes.borrow());
        (g.main.my_player.set(0), g.main.net_mode.set(0));
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        let g = &g;
        for x in 60..240 {
            world_gen::place_tile(g, x, 100, 1, true, false, -1, 0);
            if x % 23 == 0 {
                world_gen::place_tile(g, x, 99, 1, true, false, -1, 0);
            }
        }
        // Without a player near they are taken away.
        let p = g.main.player.get().at(0).get();
        (p.active.set(true), p.position.set(trs_worldgen::vals::Vector2::new_f32_f32(2200.0, 700.0)));
        let kind = g.mods.loaded.number(What::Npc, "twin:walker").unwrap();
        for i in 0..20 {
            assert_eq!(reach::spawn_npc(g, 1200.0 + i as f32 * 100.0, 1590.0, kind, [0.0; 4]), Ok(i));
        }
        let mut all = vec![];
        for _ in 0..600 {
            for i in 0..200 {
                let n = g.main.npc.get().at(i).get();
                if n.active.get() {
                    npc::update_npc(g, &n, i as i32);
                    let (p, v) = (n.position.get(), n.velocity.get());
                    all.extend([p.x, p.y, v.x, v.y].map(f32::to_bits));
                }
            }
            for i in 0..1000 {
                let n = g.main.projectile.get().at(i).get();
                if n.active.get() {
                    projectile::update(g, &n, i as i32);
                    all.extend([n.position.get().x, n.position.get().y].map(f32::to_bits));
                }
            }
            all.push(reach::random(g, 1 << 30) as u32);
        }
        assert!(g.mods.failed.borrow().is_empty());
        all
    })
}

#[test]
fn built_in_and_wasm_play_the_same_ticks() {
    let (wasm, built_in, none) = (fresh("wasm"), fresh("baked"), fresh("none"));
    for d in [&wasm, &built_in, &none] {
        put(d, "Mods/twin/mod.toml", "name = \"twin\"\nversion = \"1\"");
        put(d, "Mods/twin/npcs.toml", "[[npc]]\nname = \"walker\"\nlike = \"Zombie\"\nlife_max = 500");
    }
    put(&wasm, "Mods/twin/mod.wasm", module("twin"));
    let a = played(wasm.clone());
    let again = played(wasm.clone());
    let c = played(none.clone());
    // What is kept is not believed when the module is another one, or when it is damaged.
    let kept = wasm.join("ModCache/twin.bin");
    let was = std::fs::read(&kept).unwrap();
    std::fs::write(&kept, &was[..was.len() / 2]).unwrap();
    assert!(played(wasm.clone()) == a);
    assert_eq!(std::fs::read(&kept).unwrap().len(), was.len());
    baked::add("twin", |_| vec![(Of::Npc, Some(697), Rc::new(Baked) as Rc<dyn Hooks>)]);
    let b = played(built_in.clone());
    assert!(a.len() > 600 * 80);
    assert_eq!(a.iter().zip(&b).position(|(a, b)| a != b), None);
    assert_eq!(a.len(), b.len());
    assert!(a == again, "from the kept module too");
    assert!(a != c, "without code it is a zombie");

    [wasm, built_in, none].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
}

#[test]
fn a_set_is_checked_without_a_window() {
    let d = fresh("set");
    let of = |set: &str| {
        let f = d.join(set);
        deep(move || check::set(&f))
    };
    for name in ["sample", "frost", "hearth"] {
        let from = root().join("rust/mods").join(name);
        module(name);
        assert!(std::process::Command::new("cp").arg("-r").arg(&from).arg(d.join("Modded")).status().unwrap().success());
    }
    let (all, bad) = of("Modded");
    println!("{}", all.join("\n"));
    assert_eq!((bad, all.last().unwrap().as_str()), (0, "3 mods, no mistakes"));
    assert!(!d.join("Modded/ModCache").exists() && !d.join("ModCache").exists());

    // One that does not read, one that needs what is not there, one whose code fails on its own NPC.
    put(&d, "Bad/a/mod.toml", "name = \"a\"");
    put(&d, "Bad/a/items.toml", "[[item]]\nname = \"x\"\nlike = \"Nothing\"");
    put(&d, "Bad/b/mod.toml", "name = \"b\"\nneeds = [\"c\"]");
    put(&d, "Bad/twin/mod.toml", "name = \"twin\"");
    put(&d, "Bad/twin/npcs.toml", "[[npc]]\nname = \"walker\"\nlike = \"Zombie\"");
    // (module (func (export "npc_walker_post_ai") (param i32) unreachable))
    let fails = [b"\0asm\x01\0\0\0\x01\x05\x01\x60\x01\x7f\0\x03\x02\x01\0\x07\x16\x01\x12npc_walker_post_ai\0\0".as_slice(), b"\x0a\x05\x01\x03\0\0\x0b"].concat();
    put(&d, "Bad/twin/mod.wasm", fails);
    let (all, bad) = of("Bad");
    println!("{}", all.join("\n"));
    assert_eq!(bad, 3);
    assert!(all.iter().any(|l| l.contains("MISTAKE: npc twin:walker") && l.contains("failed")));
    std::fs::remove_dir_all(d).unwrap();
}
