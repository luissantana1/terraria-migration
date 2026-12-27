//! 14-0: the same AI baked and in WASM, and what it costs.

use super::{NpcHooks, Table};
use crate::game::Game;
use crate::state::{entity_source_wiring, npc, projectile, world_gen};
use std::cell::Cell;
use std::rc::Rc;
use trs_worldgen::rt::Ref;

#[path = "../../../../mods/walker/src/ai.rs"]
pub mod ai;

/// The NPC itself, read and written directly.
pub struct Direct<'a>(pub &'a Game, pub &'a Ref<npc::Object>);

impl ai::Npc for Direct<'_> {
    fn get(&self, field: usize) -> f32 {
        let (g, n) = (self.0, self.1);
        let target = || {
            let p = g.main.player.get().at(n.target.get().clamp(0, 254) as usize).get();
            (p.position.get().x + p.width.get() as f32 * 0.5, p.position.get().y + p.height.get() as f32 * 0.5)
        };
        match field {
            ai::X => n.position.get().x,
            ai::Y => n.position.get().y,
            ai::SPEED_X => n.velocity.get().x,
            ai::SPEED_Y => n.velocity.get().y,
            ai::DIRECTION => n.direction.get() as f32,
            ai::WIDTH => n.width.get() as f32,
            ai::HEIGHT => n.height.get() as f32,
            ai::TARGET_X => target().0,
            ai::TARGET_Y => target().1,
            _ => n.ai.get().at(0).get(),
        }
    }
    fn set(&mut self, field: usize, v: f32) {
        let n = self.1;
        let mut speed = n.velocity.get();
        match field {
            ai::SPEED_X => speed.x = v,
            ai::SPEED_Y => speed.y = v,
            ai::DIRECTION => return n.direction.set(v as i32),
            ai::TIMER => return n.ai.get().at(0).set(v),
            _ => return,
        }
        n.velocity.set(speed);
    }
}

pub struct Tiles<'a>(pub &'a Game);

impl ai::World for Tiles<'_> {
    fn solid(&mut self, x: i32, y: i32) -> bool {
        world_gen::solid_tile_i32_i32_bool(self.0, x, y, false)
    }
    fn random(&mut self, below: i32) -> i32 {
        self.0.rand().next_i32(below)
    }
    fn shoot(&mut self, x: f32, y: f32, speed_x: f32, speed_y: f32) -> i32 {
        let g = self.0;
        projectile::new_projectile_i_entity_source_f32_f32_f32_f32_i32_i32_f32_i32_f32_f32_f32_new_projectile_modifier(g, entity_source_wiring::new(g, 0, 0), x, y, speed_x, speed_y, 1, 1, 0.0, 0, 0.0, 0.0, 0.0, Default::default())
    }
}

struct Baked;
impl NpcHooks for Baked {
    fn pre_ai(&self, g: &Game, n: &Ref<npc::Object>) -> bool {
        ai::walk(&mut Direct(g, n), &mut Tiles(g));
        false
    }
}

/// The time spent in a mod's AI, finding the target left out.
struct Timed {
    of: Rc<dyn NpcHooks>,
    spent: Rc<Spent>,
}

#[derive(Default)]
pub struct Spent {
    pub calls: Cell<u64>,
    pub seconds: Cell<f64>,
}

impl NpcHooks for Timed {
    fn pre_ai(&self, g: &Game, n: &Ref<npc::Object>) -> bool {
        npc::target_closest(g, n, true);
        let t = std::time::Instant::now();
        let vanilla = self.of.pre_ai(g, n);
        self.spent.seconds.set(self.spent.seconds.get() + t.elapsed().as_secs_f64());
        self.spent.calls.set(self.spent.calls.get() + 1);
        vanilla
    }
}

/// Gives these kinds of NPC the test AI: `baked`, or `copied` and `asked` with the module in `TRS_MOD_WASM`.
pub fn load(g: &Game, how: &str, kinds: &[i32]) -> Result<Rc<Spent>, String> {
    let of: Rc<dyn NpcHooks> = match how {
        "baked" => Rc::new(Baked),
        #[cfg(feature = "wasm")]
        "copied" | "asked" => {
            let file = std::env::var("TRS_MOD_WASM").map_err(|_| "TRS_MOD_WASM names no module")?;
            let t = std::time::Instant::now();
            let m = super::wasm::Module::load(&std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?)?;
            println!("the module is ready after {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
            Rc::new(m.ai(&format!("ai_{how}"), how == "copied")?)
        }
        _ => return Err(format!("no kind of mod {how} (built without `wasm`?)")),
    };
    let spent = Rc::new(Spent::default());
    let hooks: Rc<dyn NpcHooks> = Rc::new(Timed { of, spent: spent.clone() });
    let mut t = Table::default();
    t.npcs.resize_with(g.npcid.count.get() as usize, Vec::new);
    kinds.iter().for_each(|k| t.npcs[*k as usize].push(hooks.clone()));
    g.mods.freeze(t);
    Ok(spent)
}
