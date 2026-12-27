//! `walker` as a WASM module, once with the NPC as a copy and once with a call for every number.
#[allow(dead_code)]
mod ai;
use ai::{Npc, World, FIELDS};

#[link(wasm_import_module = "game")]
extern "C" {
    fn get(field: i32) -> f32;
    fn set(field: i32, v: f32);
    fn solid(x: i32, y: i32) -> i32;
    fn random(below: i32) -> i32;
    fn shoot(x: f32, y: f32, speed_x: f32, speed_y: f32) -> i32;
    fn run_ai(npc: i32) -> i32;
}

struct Game;
impl World for Game {
    fn solid(&mut self, x: i32, y: i32) -> bool {
        unsafe { solid(x, y) != 0 }
    }
    fn random(&mut self, below: i32) -> i32 {
        unsafe { random(below) }
    }
    fn shoot(&mut self, x: f32, y: f32, speed_x: f32, speed_y: f32) -> i32 {
        unsafe { shoot(x, y, speed_x, speed_y) }
    }
}

struct Asked;
impl Npc for Asked {
    fn get(&self, field: usize) -> f32 {
        unsafe { get(field as i32) }
    }
    fn set(&mut self, field: usize, v: f32) {
        unsafe { set(field as i32, v) }
    }
}

struct Copied(*mut f32);
impl Npc for Copied {
    fn get(&self, field: usize) -> f32 {
        unsafe { *self.0.add(field) }
    }
    fn set(&mut self, field: usize, v: f32) {
        unsafe { *self.0.add(field) = v }
    }
}

static mut COPY: [f32; FIELDS] = [0.0; FIELDS];

/// Where the game puts the copy.
#[no_mangle]
pub extern "C" fn copy_at() -> *mut f32 {
    &raw mut COPY as *mut f32
}

#[no_mangle]
pub extern "C" fn ai_copied() {
    ai::walk(&mut Copied(copy_at()), &mut Game)
}

#[no_mangle]
pub extern "C" fn ai_asked() {
    ai::walk(&mut Asked, &mut Game)
}

// What can go wrong (tests of trs_game/src/mods.rs).

/// Never comes back.
#[no_mangle]
pub extern "C" fn stuck() {
    loop {
        std::hint::black_box(0);
    }
}

#[no_mangle]
pub extern "C" fn broken() {
    panic!()
}

/// Asks the game for something that calls this mod again, for the NPC 1, then goes on with its own.
#[no_mangle]
pub extern "C" fn nested() {
    unsafe {
        set(ai::TIMER as i32, get(ai::TIMER as i32) + 100.0);
        run_ai(1);
        set(ai::TIMER as i32, get(ai::TIMER as i32) + 1000.0);
    }
}
