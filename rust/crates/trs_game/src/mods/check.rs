//! Plan 82, 14g: a set of mods is looked at without a window (`trs_host --check-mods FOLDER`, `tools/check-mods.sh`): the game starts with it, makes one of
//! each new thing and runs it for a while on a small floor. What only shows in a longer game, and mods against each other, is not looked for.

use super::manage::State;
use crate::game::Game;
use crate::given;
use crate::state::{npc, player, projectile, world_gen};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use trs_worldgen::rt::{Exception, Rand};
use trs_worldgen::vals::Vector2;

/// The report, and how many mistakes there are.
pub fn set(folder: &Path) -> (Vec<String>, usize) {
    // A game of its own, so that nothing is written beside the mods.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let own = std::env::temp_dir().join(format!("trs-check-mods-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&own);
    let made = std::fs::create_dir_all(own.join("Modded")).and_then(|_| copy(folder, &own.join("Mods")));
    let r = match made {
        Ok(()) => match catch_unwind(AssertUnwindSafe(|| look(&own))) {
            Ok(r) => r,
            Err(e) => (vec![format!("MISTAKE: the game does not start with these mods: {}", why(e))], 1),
        },
        Err(e) => (vec![format!("MISTAKE: {}: {e}", folder.display())], 1),
    };
    let _ = std::fs::remove_dir_all(&own);
    r
}
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (f, name) = (e.path(), e.file_name());
        if f.is_dir() {
            // The source of a mod's code is not a part of it.
            if name != "code" {
                copy(&f, &to.join(name))?;
            }
        } else {
            std::fs::copy(&f, to.join(name))?;
        }
    }
    Ok(())
}
fn why(e: Box<dyn std::any::Any + Send>) -> String {
    match e.downcast_ref::<Exception>() {
        Some(e) => format!("{}", e.0),
        None => e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "it broke off".into()),
    }
}

fn look(own: &Path) -> (Vec<String>, usize) {
    #[cfg(feature = "wasm")]
    super::wasm::TRIAL.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut g = Game::start(&own.join("Modded").to_string_lossy());
    let l = g.mods.loaded.clone();
    let mut all = l.report.clone();
    let mut bad: Vec<String> = l.seen.iter().filter_map(|s| match &s.state { State::Broken(why) => Some(format!("{}: {why}", s.name)), _ => None }).collect();
    g.initialize(Rand::new(1));
    bad.extend(g.mods.notes.borrow().iter().cloned());
    g.main.my_player.set(0);
    g.main.net_mode.set(0);
    g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    let g = &g;
    (100..300).for_each(|x| drop(world_gen::place_tile(g, x, 100, 1, true, false, -1, 0)));
    let p = g.main.player.get().at(0).get();
    p.active.set(true);
    p.position.set(Vector2::new_f32_f32(3200.0, 1558.0));
    let mut one = |what: &str, key: &str, f: &dyn Fn() -> Result<(), String>| {
        let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|e| Err(why(e)));
        // The mod's own code has failed meanwhile: the words are those for the chat.
        let mut said: Vec<String> = std::mem::take(&mut *g.mods.said.borrow_mut()).into_iter().filter(|t| !g.mods.failed.borrow().is_empty() && t.contains("is switched off")).collect();
        if said.is_empty() {
            // A tick has shown them already.
            said = g.mods.failed.borrow().iter().map(|m| format!("the mod {m} failed, its reason stands above")).collect();
        }
        g.mods.failed.borrow_mut().clear();
        said.extend(g.mods.lame.borrow_mut().drain(..).map(|l| l.1));
        bad.extend(r.err().into_iter().chain(said).map(|e| format!("{what} {key}: {e}")));
    };
    let air = |x: i32| (x..x + 8).for_each(|x| (88..100).for_each(|y| drop(world_gen::kill_tile(g, x, y, false, false, true))));
    for (id, i) in l.items() {
        one("item", &i.key, &|| {
            let it = g.main.item.get().at(0).get().inner.get();
            given::item_set_defaults(g, &it, id, Default::default());
            (it.type_.get() == id).then_some(()).ok_or("it does not become one".into())
        });
    }
    for (id, n) in l.npcs() {
        one("npc", &n.key, &|| {
            let at = super::reach::spawn_npc(g, 3400.0, 1500.0, id, [0.0; 4])?;
            let n = g.main.npc.get().at(at as usize).get();
            for _ in 0..240 {
                if n.active.get() {
                    npc::update_npc(g, &n, at);
                }
            }
            let fine = n.position.get().x.is_finite() && n.position.get().y.is_finite();
            if n.active.get() {
                npc::strike_npc_no_interaction(g, &n, 1_000_000, 1.0, 1);
            }
            n.active.set(false);
            fine.then_some(()).ok_or("its place is no number any more".into())
        });
    }
    for (id, n) in l.projectiles() {
        one("projectile", &n.key, &|| {
            let at = super::reach::shoot(g, 0, 3300.0, 1500.0, 3.0, -2.0, id, 1, 0.0, 0.0, 0.0)?;
            let n = g.main.projectile.get().at(at as usize).get();
            for _ in 0..240 {
                if n.active.get() {
                    projectile::update(g, &n, at);
                }
            }
            n.active.set(false);
            Ok(())
        });
    }
    for (id, t) in l.tiles() {
        one("tile", &t.key, &|| {
            air(150);
            // What hangs, hangs from a beam.
            (150..158).for_each(|x| drop(world_gen::place_tile(g, x, 90, 1, true, false, -1, 0)));
            for at in [(152, 99), (152, 98), (152, 97), (152, 91), (152, 95)] {
                if super::reach::place_tile(g, at.0, at.1, id)? == 1 {
                    world_gen::tile_frame(g, at.0, at.1, false, false);
                    world_gen::kill_tile(g, at.0, at.1, false, false, false);
                    return Ok(());
                }
            }
            // Some stand only on a wall or on what belongs to them: no mistake.
            Ok(())
        });
    }
    air(150);
    one("the game", "with all of them", &|| {
        for _ in 0..240 {
            g.main.game_update_count.set(g.main.game_update_count.get() + 1);
            super::tick(g);
            super::player_start(g, p.clone());
            super::item_tick(g, g.main.item.get().at(0).get());
            player::update_equips(g, &p, 0);
            super::player_tick(g, p.clone());
            super::after(g);
        }
        for x in 200..240 {
            world_gen::kill_tile(g, x, 100, x % 2 == 0, false, false);
        }
        g.mods.each_world(|m| m.world_generate(g));
        Ok(())
    });
    all.extend(bad.iter().map(|b| format!("MISTAKE: {b}")));
    all.push(if bad.is_empty() { format!("{} mods, no mistakes", l.mods.len()) } else { format!("{} mods, {} mistakes", l.mods.len(), bad.len()) });
    (all, bad.len())
}
