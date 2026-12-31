//! What translated mods stand on: C#'s and XNA's arithmetic, vanilla's small helpers, and the variables a mod's classes keep for each projectile, NPC or player.
//! It reaches the game through `trs_mod` only, so a mod can be a WASM module or be built into the game.

pub use trs_mod::{self, *};
pub mod whole;
pub mod whole_game;
mod more;
pub use more::*;
mod wide;
pub use wide::*;
mod drawn;
mod shown;
pub use shown::*;
pub use drawn::*;
mod build;
pub use build::*;
mod houses;
pub use houses::*;
mod land;
pub use land::*;
mod things;
pub use things::*;
use std::ops::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2(pub f32, pub f32);
macro_rules! each {
    ($($t:ident $f:ident $o:tt;)*) => { $(
        impl $t for V2 { type Output = V2; fn $f(self, b: V2) -> V2 { V2(self.0 $o b.0, self.1 $o b.1) } }
        impl $t<f32> for V2 { type Output = V2; fn $f(self, b: f32) -> V2 { V2(self.0 $o b, self.1 $o b) } }
    )* };
}
each! { Add add +; Sub sub -; Mul mul *; }
impl Div for V2 { type Output = V2; fn div(self, b: V2) -> V2 { V2(self.0 / b.0, self.1 / b.1) } }
/// XNA multiplies with one part in the number.
impl Div<f32> for V2 { type Output = V2; fn div(self, b: f32) -> V2 { let n = 1.0 / b; V2(self.0 * n, self.1 * n) } }
impl Mul<V2> for f32 { type Output = V2; fn mul(self, b: V2) -> V2 { b * self } }
impl Neg for V2 { type Output = V2; fn neg(self) -> V2 { V2(-self.0, -self.1) } }
impl V2 {
    pub fn length_squared(self) -> f32 { self.0 * self.0 + self.1 * self.1 }
    pub fn length(self) -> f32 { (self.length_squared() as f64).sqrt() as f32 }
    pub fn normal(self) -> V2 { self * (1.0 / self.length()) }
    pub fn dot(self, b: V2) -> f32 { self.0 * b.0 + self.1 * b.1 }
    pub fn lerp(self, b: V2, t: f32) -> V2 { V2(lerp(self.0, b.0, t), lerp(self.1, b.1, t)) }
    pub fn safe_normal(self, none: V2) -> V2 { if self == V2(0.0, 0.0) || self.0.is_nan() || self.1.is_nan() { none } else { let n = self.normal(); if n.0.is_nan() || n.1.is_nan() { none } else { n } } }
    pub fn angle(self) -> f32 { (self.1 as f64).atan2(self.0 as f64) as f32 }
    pub fn turned(self, by: f64, around: V2) -> V2 {
        let (c, s, v) = (by.cos() as f32, by.sin() as f32, self - around);
        V2(around.0 + v.0 * c - v.1 * s, around.1 + v.0 * s + v.1 * c)
    }
}
pub fn angled(a: f32) -> V2 { V2((a as f64).cos() as f32, (a as f64).sin() as f32) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// As XNA has it: the lower end counts last.
pub fn clamp(v: f32, low: f32, high: f32) -> f32 { let v = if v > high { high } else { v }; if v < low { low } else { v } }
pub fn wrap_angle(a: f32) -> f32 {
    let r = |a: f64, b: f64| a - b * (a / b).round_ties_even();
    let a = r(a as f64, std::f64::consts::TAU) as f32;
    if a <= -std::f32::consts::PI { a + std::f32::consts::TAU } else if a > std::f32::consts::PI { a - std::f32::consts::TAU } else { a }
}

// Vanilla's random numbers: `next` is what C#'s Next() draws.
pub fn next() -> i32 { random_below(i32::MAX) }
pub fn between(a: i32, b: i32) -> i32 { a + random_below(b - a) }
pub fn next_double() -> f64 { next() as f64 * (1.0 / i32::MAX as f64) }
pub fn next_float() -> f32 { next_double() as f32 }
pub fn unit(start: f32, range: f32) -> V2 { angled(start + range * next_float()) }
pub fn circular(w: f32, h: f32) -> V2 { let v = unit(0.0, std::f32::consts::TAU) * V2(w, h); v * next_float() }

/// Whether something falls in the pumpkin or the frost moon: the later the wave, the more often.
pub fn moon_gate(player: i32, frost: bool) -> bool {
    if of_world(if frost { world::SNOW_MOON } else { world::PUMPKIN_MOON }) == 0.0 { return false }
    let expert = of_world(world::EXPERT) != 0.0; let wave = of_world(world::WAVE_NUMBER) as i32 + if expert { 5 } else { 0 };
    let of = (((if frost { 28 } else { 24 }) - wave) as f64 / 2.5) as i32 - if !expert { 0 } else if frost { 2 } else { 1 };
    roll_luck(player, of.max(1)) == 0
}
/// `Player.RollLuck`.
pub fn roll_luck(p: i32, of: i32) -> i32 {
    let luck = if p < 0 { 0.0 } else { Player(p).exact(player::LUCK) as f32 };
    if luck > 0.0 && next_float() < luck { let least = of / 2; return random_below((least + random_below((of - least).max(1))).max(1)) }
    if luck < 0.0 && next_float() < -luck { return random_below((of + random_below(of.max(1))).max(1)) }
    random_below(of.max(1))
}
/// Whom a drop falls from and to (`DropAttemptInfo`).
#[derive(Clone, Copy)] pub struct Falls { pub npc: Npc, pub player: Player }
/// A blow, as `NPC.HitInfo` and `Player.HurtInfo` say it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit { pub damage: i32, pub knock_back: f32, pub crit: bool, pub direction: i32, pub pvp: bool, pub source: i32, pub cooldown: i32, pub cancel: bool }
impl Hit {
    /// The damage before anything was taken from it; where that is not known, what it is now.
    pub fn before(self) -> i32 { if self.source > 0 { self.source } else { self.damage } }
}

macro_rules! place {
    ($t:ident, $m:ident) => {
        impl Thing for $t {
            fn position(self) -> V2 { { let (x, y) = self.pair($m::X); V2(x, y) } }
            fn put_position(self, v: V2) { self.set($m::X, v.0); self.set($m::Y, v.1) }
            fn velocity(self) -> V2 { V2(self.get($m::SPEED_X), self.get($m::SPEED_Y)) }
            fn put_velocity(self, v: V2) { self.set($m::SPEED_X, v.0); self.set($m::SPEED_Y, v.1) }
            fn size(self) -> V2 { { let (w, h) = self.pair($m::WIDTH); V2(w, h) } }
            fn slot(self) -> i32 { self.0 }
        }
    };
}
pub trait Thing: Copy {
    fn position(self) -> V2;
    fn put_position(self, v: V2);
    fn velocity(self) -> V2;
    fn put_velocity(self, v: V2);
    fn size(self) -> V2;
    fn slot(self) -> i32;
    /// The point so far into it (0.5, 0.5: its middle).
    fn part(self, x: f32, y: f32) -> V2 { self.position() + self.size() * V2(x, y) }
    fn put_part(self, x: f32, y: f32, v: V2) { self.put_position(v - self.size() * V2(x, y)) }
}
place!(Projectile, projectile);
place!(Npc, npc);
place!(Player, player);
place!(Dust, dust);
place!(Item, item);

pub fn me() -> i32 { of_world(world::ME) as i32 }
pub fn players() -> impl Iterator<Item = Player> { (0..255).map(Player) }
pub fn npcs() -> impl Iterator<Item = Npc> { (0..Npc::SLOTS).map(Npc) }
pub fn projectiles() -> impl Iterator<Item = Projectile> { (0..Projectile::SLOTS).map(Projectile) }
/// `Dust.NewDustPerfect`: exactly there, with exactly this speed.
pub fn dust_at(at: V2, kind: i32, speed: Option<V2>, alpha: i32, scale: f32) -> Dust {
    let d = Dust::new((at.0, at.1), (0, 0), kind, (0.0, 0.0), alpha, scale);
    d.put_position(at);
    if let Some(v) = speed { d.put_velocity(v) }
    d
}

/// What fits into a variable of a class.
pub trait Bits: Copy { fn out(self) -> u64; fn of(b: u64) -> Self; }
macro_rules! bits { ($($t:ty: $o:expr, $i:expr;)*) => { $(impl Bits for $t { fn out(self) -> u64 { $o(self) } fn of(b: u64) -> $t { $i(b) } })* }; }
bits! {
    i8: |v| v as u8 as u64, |b| b as i8; u16: |v| v as u64, |b| b as u16; u64: |v| v, |b| b;
    i32: |v| v as u32 as u64, |b| b as i32; u32: |v| v as u64, |b| b as u32; i64: |v| v as u64, |b| b as i64; i16: |v| v as u16 as u64, |b| b as i16; u8: |v| v as u64, |b| b as u8;
    bool: |v| v as u64, |b| b != 0; f32: |v: f32| v.to_bits() as u64, |b| f32::from_bits(b as u32); f64: f64::to_bits, f64::from_bits;
    V2: |v: V2| (v.0.to_bits() as u64) << 32 | v.1.to_bits() as u64, |b| V2(f32::from_bits((b >> 32) as u32), f32::from_bits(b as u32));
}
/// Numbers that lie still. Plain ones and not atomic ones: the compiler looks at each cell of an array of atomics when it reads a `static`, and a big mod
/// has millions of them (Calamity: six minutes); an array of plain numbers it takes at once.
struct Cells<const N: usize>(std::cell::UnsafeCell<[u64; N]>);
// Each cell is only reached as an atomic one.
unsafe impl<const N: usize> Sync for Cells<N> {}
impl<const N: usize> Cells<N> {
    const fn new(b: u64) -> Cells<N> { Cells(std::cell::UnsafeCell::new([b; N])) }
    fn at(&self, slot: i32) -> &AtomicU64 { if slot as usize >= N { more::outside(slot, N as i32) } unsafe { AtomicU64::from_ptr((self.0.get() as *mut u64).add(slot as usize)) } }
}
const _: () = assert!(align_of::<u64>() == align_of::<AtomicU64>());

/// A variable of a class, one for each slot; a static one has a single slot. `B`: the bits it begins with.
pub struct Kept<const N: usize, const B: u64 = 0>(Cells<N>);
impl<const N: usize, const B: u64> Kept<N, B> {
    pub const fn new() -> Kept<N, B> { Kept(Cells::new(B)) }
    pub fn begin(&self, slot: i32) { self.0.at(slot).store(B, Relaxed) }
    pub fn get<T: Bits>(&self, slot: i32) -> T { T::of(self.0.at(slot).load(Relaxed)) }
    pub fn set<T: Bits>(&self, slot: i32, v: T) { self.0.at(slot).store(v.out(), Relaxed) }
}

/// Counts the ticks, so that a slot in which another one lives now is noticed. Only where the world is.
static TICK: AtomicU64 = AtomicU64::new(2);
pub fn a_tick() { TICK.fetch_add(1, Relaxed); }
pub struct Seen<const N: usize>(Cells<N>);
impl<const N: usize> Seen<N> {
    pub const fn new() -> Seen<N> { Seen(Cells::new(0)) }
    /// Whether it was not here in the last tick.
    pub fn is_new(&self, slot: i32) -> bool { let now = TICK.load(Relaxed); self.0.at(slot).swap(now, Relaxed) + 1 < now }
    /// The same, only asked.
    pub fn due(&self, slot: i32) -> bool { self.0.at(slot).load(Relaxed) + 1 < TICK.load(Relaxed) }
    pub fn gone(&self, slot: i32) { self.0.at(slot).store(0, Relaxed) }
}
