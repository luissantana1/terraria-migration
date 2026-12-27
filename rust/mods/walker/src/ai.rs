//! One AI, the same source for every kind of mod: walks to its target, looks at the tiles ahead, jumps over what stands there, shoots now and then.

/// The numbers of an NPC the AI uses, by their place in the copy.
pub const X: usize = 0;
pub const Y: usize = 1;
pub const SPEED_X: usize = 2;
pub const SPEED_Y: usize = 3;
pub const DIRECTION: usize = 4;
pub const WIDTH: usize = 5;
pub const HEIGHT: usize = 6;
pub const TARGET_X: usize = 7;
pub const TARGET_Y: usize = 8;
pub const TIMER: usize = 9;
pub const FIELDS: usize = 10;
/// The ones it changes.
pub const CHANGED: [usize; 4] = [SPEED_X, SPEED_Y, DIRECTION, TIMER];

pub trait Npc {
    fn get(&self, field: usize) -> f32;
    fn set(&mut self, field: usize, v: f32);
}

pub trait World {
    fn solid(&mut self, x: i32, y: i32) -> bool;
    fn random(&mut self, below: i32) -> i32;
    fn shoot(&mut self, x: f32, y: f32, speed_x: f32, speed_y: f32) -> i32;
}

pub fn walk(n: &mut impl Npc, w: &mut impl World) {
    let (x, y) = (n.get(X) + n.get(WIDTH) * 0.5, n.get(Y) + n.get(HEIGHT));
    let away = n.get(TARGET_X) - x;
    let way = if away < 0.0 { -1.0f32 } else { 1.0 };
    n.set(DIRECTION, way);
    n.set(SPEED_X, (n.get(SPEED_X) + way * 0.08).clamp(-2.0, 2.0));
    // The six tiles above the feet, in the four columns ahead.
    let (column, feet) = ((x / 16.0) as i32, (y / 16.0) as i32 - 1);
    let mut wall = 0;
    for ahead in 1..=4 {
        for up in 0..6 {
            if w.solid(column + ahead * way as i32, feet - up) {
                wall = wall.max(up + 1);
            }
        }
    }
    if wall > 0 && w.solid(column, feet + 1) {
        n.set(SPEED_Y, -(4.0 + wall as f32 * 0.8));
    }
    n.set(TIMER, n.get(TIMER) + 1.0);
    if n.get(TIMER) > 60.0 && w.random(60) == 0 {
        let fall = n.get(TARGET_Y) - y;
        let far = (away * away + fall * fall).sqrt().max(1.0);
        if w.shoot(x, y - 24.0, away / far * 6.0, fall / far * 6.0) >= 0 {
            n.set(TIMER, 0.0);
        }
    }
}
