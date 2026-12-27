//! What buffs do to a player's look (`PlayerDrawSet.BoringSetup`, PlayerDrawSet.cs 980-1486; plan 80, V-8): the flames, drops and hearts around him, and the
//! tint of his colours. Vanilla makes them while it draws, on a tick's first draw; so the caller calls [`particles`] once a tick. The lightning buffs' sparks
//! are effects of the orchestrator: `Effects` in the client begins them.
use crate::dust::{Color, CustomData, Spawn, Vec2};
use crate::player_shampoo::{BodyDust, BodyGore};
use terraria_rs::unified_random::UnifiedRandom;

/// The bits of [`Buffs::on`]; `trs_game/src/looks.rs` writes them in this order.
pub const HONEY: u32 = 1;
pub const DRYAD_WARD: u32 = 1 << 1;
pub const POISONED: u32 = 1 << 2;
pub const VENOM: u32 = 1 << 3;
pub const CHLOROPHYTE_SPORE: u32 = 1 << 4;
pub const ON_FIRE: u32 = 1 << 5;
pub const ON_FIRE2: u32 = 1 << 6;
pub const ON_FIRE3: u32 = 1 << 7;
pub const DRIPPING: u32 = 1 << 8;
pub const DRIPPING_SLIME: u32 = 1 << 9;
pub const DRIPPING_SPARKLE_SLIME: u32 = 1 << 10;
pub const ICHOR: u32 = 1 << 11;
pub const ELECTRIFIED: u32 = 1 << 12;
pub const BURNED: u32 = 1 << 13;
pub const ON_FROST_BURN: u32 = 1 << 14;
pub const ON_FROST_BURN2: u32 = 1 << 15;
pub const NO_ITEMS: u32 = 1 << 16;
pub const BLIND: u32 = 1 << 17;
pub const BLEED: u32 = 1 << 18;
/// With less life than he could have.
pub const PALLADIUM_REGEN: u32 = 1 << 19;
pub const LOVE_STRUCK: u32 = 1 << 20;
pub const STINKY: u32 = 1 << 21;
pub const SLOW_OGRE_SPIT: u32 = 1 << 22;
pub const WITHERED_ARMOR: u32 = 1 << 23;
/// While he uses something that does damage.
pub const WITHERED_WEAPON: u32 = 1 << 24;
/// `Main.vampireSeed`.
pub const VAMPIRE_SEED: u32 = 1 << 25;
pub const BLUE_LIGHTNING: u32 = 1 << 26;
pub const RED_LIGHTNING: u32 = 1 << 27;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buffs {
    pub on: u32,
    /// `nebulaLevelLife`, `nebulaLevelMana`, `nebulaLevelDamage`.
    pub nebula: [u8; 3],
}

/// What becomes of the colours: fire shows them unlit, the rest is a factor for red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BuffTint {
    Unlit,
    Factor([f32; 3]),
}

impl Buffs {
    fn has(&self, bits: u32) -> bool {
        self.on & bits != 0
    }

    pub fn tint(&self) -> Option<BuffTint> {
        let mut c = [1f32; 3];
        let mut by = |bit: u32, k: [f32; 3]| {
            if self.has(bit) {
                (0..3).for_each(|i| c[i] *= k[i]);
            }
        };
        by(POISONED, [0.65, 1.0, 0.75]);
        by(VENOM, [0.75, 0.45, 1.0]);
        by(CHLOROPHYTE_SPORE, [0.65, 1.0, 0.75]);
        by(ON_FIRE, [1.0, 0.7, 0.6]);
        by(ON_FIRE3, [1.0, 0.7, 0.6]);
        by(DRIPPING_SLIME, [0.8, 0.8, 1.0]);
        by(DRIPPING_SPARKLE_SLIME, [0.94, 0.82, 1.0]);
        by(ICHOR, [1.0, 1.0, 0.0]);
        if self.has(BURNED) {
            c = [1.0, c[1] * 0.7, c[2] * 0.6];
        }
        let mut by = |bit: u32, k: [f32; 3]| {
            if self.has(bit) {
                (0..3).for_each(|i| c[i] *= k[i]);
            }
        };
        by(ON_FROST_BURN, [0.5, 0.7, 1.0]);
        by(ON_FROST_BURN2, [0.5, 0.7, 1.0]);
        by(ON_FIRE2, [1.0, 0.7, 0.6]);
        by(NO_ITEMS, [0.65, 0.8, 1.0]);
        by(BLIND, [0.7, 0.65, 1.0]);
        by(BLEED, [1.0, 0.9, 0.9]);
        by(STINKY, [0.7, 1.0, 0.55]);
        by(SLOW_OGRE_SPIT, [0.6, 1.0, 0.45]);
        by(WITHERED_ARMOR, [0.75, 0.5, 1.0]);
        if c == [1f32; 3] {
            None
        } else if self.has(ON_FIRE | ON_FIRE2 | ON_FIRE3 | ON_FROST_BURN | ON_FROST_BURN2) {
            Some(BuffTint::Unlit)
        } else {
            Some(BuffTint::Factor(c))
        }
    }
}

/// The player the particles come from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Emitter {
    pub index: usize,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub gfx_off_y: f32,
    pub misc_counter: i32,
    pub dead: bool,
}

/// The particles of one tick, in vanilla's order.
pub fn particles(b: &Buffs, p: &Emitter, sink: &mut dyn BodyDust, rng: &mut UnifiedRandom) {
    if b.on & !VAMPIRE_SEED == 0 && b.nebula == [0; 3] {
        return;
    }
    let (w, h) = (p.width, p.height);
    let v = Vec2::new(p.velocity[0], p.velocity[1]);
    let at = Vec2::new(p.position[0], p.position[1]);
    let near = Vec2::new(at.x - 2f32, at.y - 2f32);
    let centre = Vec2::new(at.x + w as f32 / 2f32, at.y + h as f32 / 2f32);
    let one_in = |rng: &mut UnifiedRandom, n: i32| rng.next_max(n).unwrap_or(0) == 0;
    let spawn = |position: Vec2, width: i32, height: i32, kind: i32, alpha: i32, scale: f32| Spawn { position, width, height, kind, speed_x: 0.0, speed_y: 0.0, alpha, color: Color::TRANSPARENT, scale };

    if b.has(HONEY) && one_in(rng, 30) {
        let i = sink.new_dust(spawn(at, w, h, 152, 150, 1.0), rng);
        // `Next(3, 4)` is always 3.
        let more = rng.next_range(3, 4).unwrap_or(3) as f32 * 0.1f32;
        let d = sink.dust(i);
        d.velocity.y = 0.3;
        d.velocity.x *= 0.1;
        d.scale += more;
        d.alpha = 100;
        d.no_gravity = true;
        d.velocity.x += v.x * 0.1;
        d.velocity.y += v.y * 0.1;
    }
    if b.has(DRYAD_WARD) && v.x != 0f32 && one_in(rng, 4) {
        let i = sink.new_dust(spawn(Vec2::new(at.x - 2f32, at.y + h as f32 - 2f32), w + 4, 4, 163, 100, 1.5), rng);
        let d = sink.dust(i);
        (d.no_gravity, d.no_light, d.velocity) = (true, true, Vec2::new(0.0, 0.0));
    }
    if b.has(POISONED) && one_in(rng, 50) {
        let i = sink.new_dust(spawn(at, w, h, 46, 150, 0.2), rng);
        let d = sink.dust(i);
        (d.no_gravity, d.fade_in) = (true, 1.9);
    }
    if b.has(VENOM) && one_in(rng, 10) {
        let i = sink.new_dust(spawn(at, w, h, 171, 100, 0.5), rng);
        let d = sink.dust(i);
        (d.no_gravity, d.fade_in) = (true, 1.5);
    }
    let moving = |s: Spawn| Spawn { speed_x: v.x * 0.4f32, speed_y: v.y * 0.4f32, ..s };
    if b.has(CHLOROPHYTE_SPORE) && rng.next_max(5).unwrap_or(0) < 4 {
        let i = sink.new_dust(moving(spawn(at, w, h, 157, 180, 1.95)), rng);
        let falls = one_in(rng, 4);
        let d = sink.dust(i);
        d.no_gravity = !falls;
        d.velocity.x *= 0.75 * 0.75;
        d.velocity.y = d.velocity.y * 0.75 - 1.0;
        if falls {
            d.scale *= 0.5;
        }
    }
    let flame = |sink: &mut dyn BodyDust, rng: &mut UnifiedRandom, kind: i32, scale: f32, up: f32| {
        let i = sink.new_dust(moving(spawn(near, w + 4, h + 4, kind, 100, scale)), rng);
        let d = sink.dust(i);
        d.no_gravity = true;
        d.velocity.x *= 1.8;
        d.velocity.y = d.velocity.y * 1.8 - up;
    };
    if b.has(ON_FIRE) && b.has(VAMPIRE_SEED) {
        for k in 0..5 {
            let i = sink.new_dust(moving(spawn(near, w + 10, h + 10, 6, 100, 3.0)), rng);
            let d = sink.dust(i);
            d.no_gravity = true;
            d.velocity.x *= 2.3;
            d.velocity.y = d.velocity.y * 2.3 - 0.8;
            if k == 0 {
                d.velocity.x *= 0.5;
                d.velocity.y -= 1.5;
                d.no_gravity = false;
                d.scale *= 0.4;
            }
        }
    } else if b.has(ON_FIRE) && one_in(rng, 4) {
        flame(sink, rng, 6, 3.0, 0.5);
    }
    if b.has(ON_FIRE3) && one_in(rng, 4) {
        flame(sink, rng, 6, 3.0, 0.5);
    }
    if b.has(DRIPPING) && !one_in(rng, 4) {
        let small = one_in(rng, 2);
        let s = if small { spawn(near, w + 4, h + 2, 211, 50, 0.8) } else { spawn(near, w + 8, h + 8, 211, 50, 1.1) };
        let i = sink.new_dust(s, rng);
        let more = 25 * (i32::from(one_in(rng, 2)) + i32::from(one_in(rng, 2)));
        let d = sink.dust(i);
        d.alpha += more;
        d.no_light = true;
        d.no_gravity |= !small;
        d.velocity.x = d.velocity.x * 0.2 + v.x;
        d.velocity.y = d.velocity.y * 0.2 + if small { 0.2 } else { 1.0 } + v.y;
    }
    if b.has(DRIPPING_SLIME) && !one_in(rng, 4) && one_in(rng, 2) {
        let s = Spawn { color: Color { r: 0, g: 80, b: 255, a: 100 }, ..spawn(near, w + 4, h + 2, 4, 175, 1.4) };
        let i = sink.new_dust(s, rng);
        let more = 25 * (i32::from(one_in(rng, 2)) + i32::from(one_in(rng, 2)));
        let d = sink.dust(i);
        d.alpha += more;
        d.no_light = true;
        d.velocity.x = d.velocity.x * 0.2 + v.x;
        d.velocity.y = d.velocity.y * 0.2 + 0.2 + v.y;
    }
    if b.has(DRIPPING_SPARKLE_SLIME) && !one_in(rng, 4) {
        if one_in(rng, 4) {
            let c = crate::npc_draw::hsl_to_rgb(0.7f32 + 0.2f32 * rng.next_double() as f32, 1f32, 0.5f32);
            let s = Spawn { color: Color { r: c[0], g: c[1], b: c[2], a: c[3] / 2 }, ..spawn(near, w + 4, h + 2, 4, 100, 0.65) };
            let i = sink.new_dust(s, rng);
            let more = 25 * (i32::from(one_in(rng, 2)) + i32::from(one_in(rng, 2)));
            let d = sink.dust(i);
            d.alpha += more;
            d.no_light = true;
            d.velocity.x = d.velocity.x * 0.2 + v.x * 0.7;
            d.velocity.y = d.velocity.y * 0.2 + v.y * 0.7;
            d.fade_in = 0.8;
        }
        if one_in(rng, 30) {
            // Vanilla picks a colour here and does not use it.
            let _ = rng.next_double();
            let s = Spawn { color: Color { r: 127, g: 127, b: 127, a: 0 }, ..spawn(near, w + 4, h + 2, 43, 254, 0.45) };
            let i = sink.new_dust(s, rng);
            let d = sink.dust(i);
            (d.no_light, d.fade_in) = (true, 0.6);
            d.velocity.x = 0.0;
            d.velocity.y *= 0.03;
        }
    }
    let spark = |sink: &mut dyn BodyDust, rng: &mut UnifiedRandom, kind: i32, alpha: i32| {
        let i = sink.new_dust(spawn(near, w + 4, h + 4, kind, alpha, 0.5), rng);
        let d = sink.dust(i);
        d.velocity.x *= 1.6;
        d.velocity.y = d.velocity.y * 1.6 - 1.0;
        d.position.x += (centre.x - d.position.x) * 0.5;
        d.position.y += (centre.y - d.position.y) * 0.5;
    };
    if b.has(ELECTRIFIED) && one_in(rng, 3) {
        spark(sink, rng, 226, 100);
    }
    if b.has(BURNED) {
        flame(sink, rng, 6, 2.0, 0.75);
    }
    if b.has(ON_FROST_BURN) && one_in(rng, 4) {
        flame(sink, rng, 135, 3.0, 0.5);
    }
    if b.has(ON_FROST_BURN2) && one_in(rng, 4) {
        flame(sink, rng, 135, 3.0, 0.5);
    }
    if b.has(ON_FIRE2) && one_in(rng, 4) {
        flame(sink, rng, 75, 3.0, 0.5);
    }
    if b.has(BLEED) && !p.dead && one_in(rng, 20) {
        let i = sink.new_dust(spawn(at, w, h, 5, 0, 1.0), rng);
        let d = sink.dust(i);
        d.velocity.y = (d.velocity.y + 0.5) * 0.25;
        d.velocity.x *= 0.25;
    }
    if b.has(PALLADIUM_REGEN) && p.misc_counter % 10 == 0 {
        // Vanilla draws a place in the player first and throws it away.
        let _ = (rng.next_max(w), rng.next_max(h));
        let x = at.x + (w / 2) as f32 - 6f32 - rng.next_range(-10, 11).unwrap_or(0) as f32;
        let y = at.y + (h / 2) as f32 - 6f32 - rng.next_range(-20, 21).unwrap_or(0) as f32;
        let speed = Vec2::new(rng.next_range(-10, 11).unwrap_or(0) as f32 * 0.1, rng.next_range(-20, -10).unwrap_or(0) as f32 * 0.1);
        let scale = rng.next_range(80, 120).unwrap_or(80) as f32 * 0.01;
        sink.new_gore(BodyGore { position: Vec2::new(x, y), velocity: speed, kind: 331, scale, keep: 1.0, up: 0.0, sticky: true });
    }
    // A direction with its x made smaller (`NaN` for no direction, as in vanilla: then nothing is seen; here it goes up).
    let direction = |rng: &mut UnifiedRandom| {
        let (x, y) = (rng.next_range(-10, 11).unwrap_or(0) as f32, rng.next_range(-10, 11).unwrap_or(0) as f32);
        let l = (x * x + y * y).sqrt();
        if l == 0f32 { Vec2::new(0.0, -1.0) } else { Vec2::new(x / l * 0.66, y / l) }
    };
    if b.has(LOVE_STRUCK) && one_in(rng, 5) {
        let dir = direction(rng);
        let place = Vec2::new(at.x + rng.next_max(w + 1).unwrap_or(0) as f32, at.y + rng.next_max(h + 1).unwrap_or(0) as f32);
        let k = rng.next_range(3, 6).unwrap_or(3) as f32 * 0.33;
        let scale = rng.next_range(40, 121).unwrap_or(40) as f32 * 0.01;
        sink.new_gore(BodyGore { position: place, velocity: Vec2::new(dir.x * k, dir.y * k), kind: 331, scale, keep: 0.4, up: 0.6, sticky: false });
    }
    if b.has(STINKY) && one_in(rng, 5) {
        let dir = direction(rng);
        let k = rng.next_range(3, 5).unwrap_or(3) as f32 * 0.25;
        let s = Spawn { speed_x: dir.x * k, speed_y: dir.y.abs() * k * 0.5, ..spawn(at, w, h, 188, 100, 1.5) };
        let i = sink.new_dust(s, rng);
        let d = sink.dust(i);
        d.velocity.x *= 0.1;
        d.velocity.y = d.velocity.y * 0.1 - 0.5;
    }
    if b.has(SLOW_OGRE_SPIT) {
        if one_in(rng, 5) {
            let kind = [4, 256][rng.next_max(2).unwrap_or(0) as usize];
            let i = sink.new_dust(spawn(at, w, h, kind, 100, 1.0), rng);
            let scale = 0.8 + rng.next_double() as f32 * 0.6;
            let d = sink.dust(i);
            (d.scale, d.fade_in, d.no_light) = (scale, 0.5, true);
            d.velocity.x *= 0.05;
            d.velocity.y *= 0.05;
            if kind == 4 {
                d.color = Color { r: 80, g: 170, b: 40, a: 120 };
            }
        }
        if one_in(rng, 5) {
            let place = Vec2::new(at.x + rng.next_double() as f32 * w as f32, at.y + rng.next_double() as f32 * h as f32);
            let kind = 1024 + rng.next_max(3).unwrap_or(0);
            sink.new_gore(BodyGore { position: place, velocity: Vec2::new(0.0, 0.0), kind, scale: 0.65, keep: 0.05, up: 0.0, sticky: true });
        }
    }
    // The nebula boosters' rings.
    for (k, (kind, sign, radius)) in [(90, 1f32, 10f32), (88, -1.0, 20.0), (86, 1.0, 30.0)].into_iter().enumerate() {
        let n = b.nebula[k];
        for j in 0..n {
            let turn = std::f32::consts::PI * 2f32;
            let angle = sign * (p.misc_counter as f32 / 180f32 * turn + turn / n as f32 * j as f32);
            let i = sink.new_dust(spawn(at, w, h, kind, 100, 1.5), rng);
            let d = sink.dust(i);
            d.no_gravity = true;
            d.velocity = Vec2::new(0.0, 0.0);
            d.position = Vec2::new(centre.x + angle.cos() * radius, centre.y + p.gfx_off_y + angle.sin() * radius);
            d.custom_data = CustomData::Player(p.index);
        }
    }
    if b.has(WITHERED_WEAPON) && one_in(rng, 3) {
        spark(sink, rng, 272, 50);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tint_follows_the_buffs() {
        let of = |on: u32| Buffs { on, nebula: [0; 3] }.tint();
        assert_eq!((of(0), of(HONEY | VAMPIRE_SEED)), (None, None));
        assert_eq!(of(POISONED), Some(BuffTint::Factor([0.65, 1.0, 0.75])));
        assert_eq!(of(ICHOR), Some(BuffTint::Factor([1.0, 1.0, 0.0])));
        assert_eq!(of(ON_FIRE | POISONED), Some(BuffTint::Unlit));
        // `burned` gives the red back that poison took.
        assert_eq!(of(BURNED | POISONED), Some(BuffTint::Factor([1.0, 0.7, 0.75 * 0.6])));
    }
}
