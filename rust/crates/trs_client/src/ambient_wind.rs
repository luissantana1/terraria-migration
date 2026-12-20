//! `AmbientWindSystem` (GameContent/AmbientWindSystem.cs): in a graveyard the local player's surroundings spawn drifting mist
//! gore (floor clouds 1087-1090 and airborne clouds 1091/1093). Vanilla runs it in `Main.DoUpdate` on the client only (the host's
//! `Gore.NewGore` does nothing on a server), so the client runs it each tick with its own random.

use trs_present::dust::{DustWorld, Vec2};
use trs_present::gore::{new_gore_perfect, GoreEnv, GorePool, GoreWorld};
use trs_world::rng::UnifiedRandom;

/// The gore types the system spawns (their sheets are requested while a graveyard is near).
pub const MIST_GORE: std::ops::RangeInclusive<i32> = 1087..=1093;

pub struct AmbientWind {
    random: UnifiedRandom,
    spots: Vec<(i32, i32)>,
    counter: i32,
}

impl AmbientWind {
    pub fn new() -> Self {
        Self { random: UnifiedRandom::new(0x5eed), spots: Vec::new(), counter: 0 }
    }

    /// `Update()` for a local player in the graveyard whose centre is `center` (world pixels). `main_rng` is `Main.rand`.
    pub fn update(&mut self, pool: &mut GorePool, env: &GoreEnv, world: &mut (impl GoreWorld + DustWorld), main_rng: &mut UnifiedRandom, center: Vec2) {
        self.counter += 1;
        let (cx, cy) = (center.x as i32 >> 4, center.y as i32 >> 4);
        let (x0, y0, w, h) = (cx - 60, cy - 15, 120, 30);
        for i in x0..x0 + w {
            for j in y0..y0 + h {
                self.try_spawning(pool, env, world, main_rng, i, j);
            }
        }
        if self.counter % 30 == 0 {
            let spots = std::mem::take(&mut self.spots);
            for (x, y) in spots {
                self.spawn_airborne(pool, env, world, main_rng, x, y);
            }
        }
    }

    fn try_spawning(&mut self, pool: &mut GorePool, env: &GoreEnv, world: &mut (impl GoreWorld + DustWorld), main_rng: &mut UnifiedRandom, x: i32, y: i32) {
        // WorldGen.InWorld(x, y, 10)
        if x < 10 || x >= world.max_tiles_x() - 10 || y < 10 || y >= world.max_tiles_y() - 10 {
            return;
        }
        self.test_air_cloud(world, x, y);
        let Some(t) = world.tile(x, y) else { return };
        if !t.active || t.slope > 0 || t.half_brick || !t.solid {
            return;
        }
        if !trs_present::gore::solid_tile(world.tile(x, y - 1)) && self.random.next_max(120) == 0 {
            self.spawn_floor(pool, env, world, main_rng, x, y);
            if self.random.next_max(3) == 0 {
                self.spawn_floor(pool, env, world, main_rng, x, y - 1);
            }
        }
    }

    fn spawn_floor(&mut self, pool: &mut GorePool, env: &GoreEnv, world: &mut (impl GoreWorld + DustWorld), main_rng: &mut UnifiedRandom, x: i32, y: i32) {
        let mut position = Vec2::new(x as f32 * 16.0 + 8.0, (y - 1) as f32 * 16.0 + 8.0);
        let mut kind = 1087 + self.random.next_max(3);
        let num = 16.0 * self.random.next_float();
        position.y -= num;
        if num < 4.0 {
            kind = 1090;
        }
        let scale = 0.8 + self.random.next_float() * 0.2;
        let wind = world.wind_for_visuals();
        new_gore_perfect(pool, env, world, main_rng, position, Vec2::new(0.4 * wind, 0.0), kind, scale);
    }

    fn test_air_cloud(&mut self, world: &impl DustWorld, x: i32, y: i32) {
        if self.random.next_max(120000) != 0 {
            return;
        }
        let allows = |t: Option<trs_present::dust::TileFlags>| t.map_or(true, |t| !(t.active && t.solid));
        for i in -2..=2 {
            if i != 0 && (!allows(world.tile(x + i, y)) || !allows(world.tile(x, y + i))) {
                return;
            }
        }
        self.spots.push((x, y));
    }

    fn spawn_airborne(&mut self, pool: &mut GorePool, env: &GoreEnv, world: &mut (impl GoreWorld + DustWorld), main_rng: &mut UnifiedRandom, x: i32, y: i32) {
        let r = &mut self.random;
        let mut num = r.next_range(2, 6);
        let mut num2 = 1.1f32;
        let mut num3 = 2.2f32;
        let mut num4 = 0.023561945f32 * r.next_float_direction();
        let mut num5 = 0.023561945f32 * r.next_float_direction();
        while num5 > -0.011780973 && num5 < 0.011780973 {
            num5 = 0.023561945 * r.next_float_direction();
        }
        if r.next_max(4) == 0 {
            num = r.next_range(9, 16);
            num2 = 1.1;
            num3 = 1.2;
        } else if r.next_max(4) == 0 {
            num = r.next_range(9, 16);
            num2 = 1.1;
            num3 = 0.2;
        }
        let mut pos = Vec2::new(x as f32 * 16.0 + 8.0 + 10.0, y as f32 * 16.0 + 8.0);
        num4 -= num5 * num as f32 * 0.5;
        let mut num6 = num4;
        let wind = world.wind_for_visuals();
        for _ in 0..num {
            if main_rng.next_max(10) == 0 {
                num5 *= r.next_float_direction();
            }
            // NextVector2Circular(4, 4): unit vector at 2 pi * NextFloat, times the size, times NextFloat.
            let a = std::f32::consts::TAU * r.next_float();
            let f = r.next_float();
            let circ = Vec2::new(a.cos() * 4.0 * f, a.sin() * 4.0 * f);
            let kind = 1091 + r.next_max(2) * 2;
            let scale = num2 + r.next_float() * num3;
            let rot = num6 + num5;
            let step = Vec2::new(rot.cos() * 1.4, rot.sin() * 1.4);
            new_gore_perfect(pool, env, world, main_rng, Vec2::new(pos.x + circ.x, pos.y + circ.y), Vec2::new(step.x * wind, step.y * wind), kind, scale);
            pos = Vec2::new(pos.x + step.x * 6.5 * scale, pos.y + step.y * 6.5 * scale);
            num6 = rot;
        }
    }
}
