//! A walker that shoots, written once: the module calls it through `trs_mod`, `trs_game/tests/mods_same.rs` straight in the game.

pub trait World {
    fn get(&self, n: i32, field: i32) -> f32;
    fn set(&self, n: i32, field: i32, v: f32);
    fn solid(&self, x: i32, y: i32) -> bool;
    fn random(&self, below: i32) -> i32;
    fn shoot(&self, n: i32, at: (f32, f32), speed: (f32, f32));
}
/// The numbers of the fields used (`rust/mods/api/src/numbers.rs`, `npc`).
pub struct Fields {
    pub x: i32,
    pub y: i32,
    pub speed_x: i32,
    pub speed_y: i32,
    pub ai0: i32,
    pub ai1: i32,
}

pub fn walk(w: &impl World, f: &Fields, n: i32) {
    let (x, y) = (w.get(n, f.x), w.get(n, f.y));
    let ahead = if w.get(n, f.ai0) == 0.0 { 1.0 } else { -1.0f32 };
    let (tx, ty) = (((x + 9.0) / 16.0 + ahead * 1.5) as i32, ((y + 20.0) / 16.0) as i32);
    if w.solid(tx, ty) || !w.solid(tx, ty + 2) && w.random(3) == 0 {
        w.set(n, f.ai0, (ahead > 0.0) as i32 as f32);
    }
    w.set(n, f.speed_x, (w.get(n, f.speed_x) * 0.9 + ahead * 0.37).clamp(-3.0, 3.0));
    if w.get(n, f.speed_y) == 0.0 && w.random(40) == 0 {
        w.set(n, f.speed_y, -4.0 - w.random(100) as f32 / 37.0);
    }
    let due = w.get(n, f.ai1) + 1.0;
    w.set(n, f.ai1, due % 50.0);
    if due >= 50.0 {
        w.shoot(n, (x + 9.0, y), (ahead * 5.3, w.random(200) as f32 / 100.0 - 2.0));
    }
}
