//! For `trs_game/tests/mods_same.rs`: the same code in WASM and built in must play the same.
mod ai;
use trs_mod::{npc, random_below, is_solid, Npc};

struct Here;
impl ai::World for Here {
    fn get(&self, n: i32, field: i32) -> f32 {
        Npc(n).get(field)
    }
    fn set(&self, n: i32, field: i32, v: f32) {
        Npc(n).set(field, v)
    }
    fn solid(&self, x: i32, y: i32) -> bool {
        is_solid(x, y)
    }
    fn random(&self, below: i32) -> i32 {
        random_below(below)
    }
    fn shoot(&self, n: i32, at: (f32, f32), speed: (f32, f32)) {
        Npc(n).shoot(at, speed, 1, 5, 1.0, [0.0; 2]);
    }
}
#[no_mangle]
pub extern "C" fn npc_walker_ai(n: i32) {
    ai::walk(&Here, &ai::Fields { x: npc::X, y: npc::Y, speed_x: npc::SPEED_X, speed_y: npc::SPEED_Y, ai0: npc::AI0, ai1: npc::AI1 }, n);
}
