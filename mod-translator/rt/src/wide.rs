//! What `src/Calls.cs` and `src/Reach.cs` write for: boxes, colors by hue, vanilla's helpers of numbers, going through what is active, and the item a class is about.

use crate::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
impl Rect {
    pub fn inflate(&mut self, x: i32, y: i32) { *self = Rect(self.0 - x, self.1 - y, self.2 + x * 2, self.3 + y * 2) }
    pub fn right(self) -> i32 { self.0 + self.2 }
    pub fn bottom(self) -> i32 { self.1 + self.3 }
    pub fn centre(self) -> Pt { Pt(self.0 + self.2 / 2, self.1 + self.3 / 2) }
    pub fn middle(self) -> V2 { self.part(0.5, 0.5) }
    pub fn size(self) -> V2 { V2(self.2 as f32, self.3 as f32) }
    pub fn part(self, x: f32, y: f32) -> V2 { V2(self.0 as f32 + self.2 as f32 * x, self.1 as f32 + self.3 as f32 * y) }
    pub fn meets(self, b: Rect) -> bool { b.0 < self.right() && self.0 < b.right() && b.1 < self.bottom() && self.1 < b.bottom() }
    pub fn holds(self, p: Pt) -> bool { self.0 <= p.0 && p.0 < self.right() && self.1 <= p.1 && p.1 < self.bottom() }
    pub fn holds_box(self, b: Rect) -> bool { self.0 <= b.0 && b.right() <= self.right() && self.1 <= b.1 && b.bottom() <= self.bottom() }
    pub fn around(at: V2, size: V2) -> Rect { Rect((at.0 - size.0 / 2.0) as i32, (at.1 - size.1 / 2.0) as i32, size.0 as i32, size.1 as i32) }
    pub fn some_place(self) -> V2 { V2(self.0 as f32 + next_float() * self.2 as f32, self.1 as f32 + next_float() * self.3 as f32) }
    pub fn nearest(self, p: V2) -> V2 { V2(p.0.max(self.0 as f32).min(self.right() as f32), p.1.max(self.1 as f32).min(self.bottom() as f32)) }
}
impl Hashed for Rect { fn print(&self) -> u64 { (self.0 as u64) ^ (self.1 as u64) << 20 ^ (self.2 as u64) << 40 ^ (self.3 as u64) << 52 } }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3(pub f32, pub f32, pub f32);
impl std::ops::Mul<f32> for V3 { type Output = V3; fn mul(self, b: f32) -> V3 { V3(self.0 * b, self.1 * b, self.2 * b) } }
impl std::ops::Mul<V3> for f32 { type Output = V3; fn mul(self, b: V3) -> V3 { b * self } }
impl std::ops::Mul for V3 { type Output = V3; fn mul(self, b: V3) -> V3 { V3(self.0 * b.0, self.1 * b.1, self.2 * b.2) } }
impl std::ops::Div<f32> for V3 { type Output = V3; fn div(self, b: f32) -> V3 { self * (1.0 / b) } }
impl std::ops::Sub for V3 { type Output = V3; fn sub(self, b: V3) -> V3 { V3(self.0 - b.0, self.1 - b.1, self.2 - b.2) } }
impl std::ops::Add for V3 { type Output = V3; fn add(self, b: V3) -> V3 { V3(self.0 + b.0, self.1 + b.1, self.2 + b.2) } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V4(pub f32, pub f32, pub f32, pub f32);
impl std::ops::Mul<f32> for V4 { type Output = V4; fn mul(self, b: f32) -> V4 { V4(self.0 * b, self.1 * b, self.2 * b, self.3 * b) } }
impl std::ops::Mul for V4 { type Output = V4; fn mul(self, b: V4) -> V4 { V4(self.0 * b.0, self.1 * b.1, self.2 * b.2, self.3 * b.3) } }
impl std::ops::Div<f32> for V4 { type Output = V4; fn div(self, b: f32) -> V4 { self * (1.0 / b) } }
impl std::ops::Sub for V4 { type Output = V4; fn sub(self, b: V4) -> V4 { V4(self.0 - b.0, self.1 - b.1, self.2 - b.2, self.3 - b.3) } }
impl std::ops::Add for V4 { type Output = V4; fn add(self, b: V4) -> V4 { V4(self.0 + b.0, self.1 + b.1, self.2 + b.2, self.3 + b.3) } }

impl Rgb {
    /// As the game keeps it: red in the lowest byte.
    pub fn packed(v: f64) -> Rgb { let [r, g, b, a] = (v as u32).to_le_bytes(); Rgb(r, g, b, a) }
    pub fn pack(self) -> f64 { u32::from_le_bytes([self.0, self.1, self.2, self.3]) as f64 }
    pub fn v3(self) -> V3 { V3(self.0 as f32 / 255.0, self.1 as f32 / 255.0, self.2 as f32 / 255.0) }
    pub fn times(self, b: Rgb) -> Rgb { let c = |a: u8, b: u8| (a as i32 * b as i32 / 255) as u8; Rgb(c(self.0, b.0), c(self.1, b.1), c(self.2, b.2), 255) }
    /// `Main.hslToRgb`.
    /// `Main.rgbToHsl`.
    pub fn to_hsl(self) -> V3 {
        let (r, g, b) = (self.0 as f32 / 255.0, self.1 as f32 / 255.0, self.2 as f32 / 255.0); let (most, least) = (r.max(g).max(b), r.min(g).min(b)); let l = (most + least) / 2.0;
        if most == least { return V3(0.0, 0.0, l); } let d = most - least; let s = if l > 0.5 { d / (2.0 - most - least) } else { d / (most + least) };
        let h = if most == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if most == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 }; V3(h / 6.0, s, l)
    }
    pub fn hsl(h: f32, s: f32, l: f32, a: u8) -> Rgb {
        if s == 0.0 { let v = (l as f64 * 255.0).round_ties_even() as u8; return Rgb(v, v, v, a); }
        let (h, s, l) = (h as f64, s as f64, l as f64);
        let y = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let x = 2.0 * l - y;
        let part = |t: f64| {
            let t = if t < 0.0 { t + 1.0 } else if t > 1.0 { t - 1.0 } else { t };
            let v = if 6.0 * t < 1.0 { x + (y - x) * 6.0 * t } else if 2.0 * t < 1.0 { y } else if 3.0 * t < 2.0 { x + (y - x) * (2.0 / 3.0 - t) * 6.0 } else { x };
            (v * 255.0).round_ties_even() as u8
        };
        Rgb(part(h + 1.0 / 3.0), part(h), part(h - 1.0 / 3.0), a)
    }
}
pub fn disco() -> Rgb { Rgb::of(of_world(world::DISCO_R) as i32, of_world(world::DISCO_G) as i32, of_world(world::DISCO_B) as i32, 255) }

impl V2 {
    pub fn is_none(self) -> bool { self.0.is_nan() || self.1.is_nan() }
    pub fn floor(self) -> V2 { V2(self.0.floor(), self.1.floor()) }
    pub fn ceil(self) -> V2 { V2(self.0.ceil(), self.1.ceil()) }
    pub fn kept(self, low: V2, high: V2) -> V2 { V2(clamp(self.0, low.0, high.0), clamp(self.1, low.1, high.1)) }
    pub fn smooth(self, b: V2, t: f32) -> V2 { V2(smooth_step(self.0, b.0, t), smooth_step(self.1, b.1, t)) }
    pub fn mirrored(self, n: V2) -> V2 { self - n * (2.0 * self.dot(n)) }
    pub fn towards(self, to: V2, most: f32) -> V2 { let d = to - self; let l = d.length(); if l <= most || l == 0.0 { to } else { self + d * (most / l) } }
}
pub fn smooth_step(a: f32, b: f32, t: f32) -> f32 { let t = clamp(t, 0.0, 1.0); lerp(a, b, t * t * (3.0 - 2.0 * t)) }
pub fn lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to { if t < from { return 0.0 } if t > to { return 1.0 } } else { if t < to { return 1.0 } if t > from { return 0.0 } }
    }
    (t - from) / (to - from)
}
pub fn lerp_value_exact(from: f64, to: f64, t: f64, clamped: bool) -> f64 {
    if clamped {
        if from < to { if t < from { return 0.0 } if t > to { return 1.0 } } else { if t < to { return 1.0 } if t > from { return 0.0 } }
    }
    (t - from) / (to - from)
}
pub fn remap(v: f32, from: f32, from_to: f32, to: f32, to_to: f32, clamped: bool) -> f32 { lerp(to, to_to, lerp_value(from, from_to, v, clamped)) }
pub fn angle_lerp(a: f32, b: f32, t: f32) -> f32 { let tau = std::f32::consts::TAU; wrap_angle(if b < a { if b + tau - a > a - b { lerp(a, b, t) } else { lerp(a, b + tau, t) } } else if b > a { if b - tau - a < a - b { lerp(a, b, t) } else { lerp(a, b - tau, t) } } else { a }) }
pub fn angle_towards(a: f32, to: f32, most: f32) -> f32 {
    let (a, to) = (wrap_angle(a), wrap_angle(to)); let tau = std::f32::consts::TAU;
    let to = if a < to { if to - a > std::f32::consts::PI { to - tau } else { to } } else if a - to > std::f32::consts::PI { to + tau } else { to };
    a + clamp(to - a, -most, most)
}
pub fn tidy<T: PartialOrd>(v: T, low: T, high: T) -> T { if v > high { high } else if v < low { low } else { v } }
/// `Collision.CheckAABBvLineCollision`: how far along the line it meets the box first, both grown by half its width.
pub fn line_meets(at: V2, size: V2, from: V2, to: V2, width: f32) -> Option<f32> {
    let (low, high) = (at - V2(width, width) * 0.5, at + size + V2(width, width) * 0.5);
    let d = to - from; let (mut a, mut b) = (0.0f32, 1.0f32);
    for (p, d, l, h) in [(from.0, d.0, low.0, high.0), (from.1, d.1, low.1, high.1)] {
        if d == 0.0 { if p < l || p > h { return None } continue }
        let (x, y) = ((l - p) / d, (h - p) / d);
        a = a.max(x.min(y)); b = b.min(x.max(y));
    }
    (a <= b).then(|| d.length() * a)
}

/// `Main.ActiveNPCs` and its like.
#[derive(Clone, Copy, Debug)]
pub struct Walk<T>(i32, std::marker::PhantomData<T>);
pub trait Walked: Copy { const MOST: i32; fn at(i: i32) -> Self; fn there(self) -> bool; }
macro_rules! walked { ($($t:ident $n:expr;)*) => { $(impl Walked for $t { const MOST: i32 = $n; fn at(i: i32) -> $t { $t(i) } fn there(self) -> bool { self.active() } })* }; }
walked! { Npc 200; Projectile 1000; Player 255; }
impl<T: Walked> Walk<T> {
    pub fn new() -> Walk<T> { Walk(-1, std::marker::PhantomData) }
    pub fn move_next(&mut self) -> bool { loop { self.0 += 1; if self.0 >= T::MOST { return false } if T::at(self.0).there() { return true } } }
    pub fn current(self) -> T { T::at(self.0) }
}
impl<T: Walked> Default for Walk<T> { fn default() -> Walk<T> { Walk::new() } }
impl<T: Walked> Iterator for Walk<T> { type Item = T; fn next(&mut self) -> Option<T> { self.move_next().then(|| self.current()) } }

/// `Terraria.Entity`: any of them. The numbers of what they share are the same for all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body { Projectile(Projectile), Npc(Npc), Player(Player), Item(Item) }
impl Default for Body { fn default() -> Body { Body::Projectile(Projectile(-1)) } }
macro_rules! bodies { ($($t:ident)*) => {
    $(impl From<$t> for Body { fn from(v: $t) -> Body { Body::$t(v) } }
    impl From<Body> for $t { fn from(v: Body) -> $t { match v { Body::$t(v) => v, _ => $t(-1) } } })*
    impl Body {
        pub fn get(self, f: i32) -> f32 { match self { $(Body::$t(v) => v.get(f)),* } }
        pub fn whole(self, f: i32) -> i32 { match self { $(Body::$t(v) => v.whole(f)),* } }
        pub fn is(self, f: i32) -> bool { self.whole(f) != 0 }
        pub fn set(self, f: i32, to: f32) { match self { $(Body::$t(v) => v.set(f, to)),* } }
        pub fn put(self, f: i32, to: impl Into<i32>) { match self { $(Body::$t(v) => v.put(f, to)),* } }
        pub fn active(self) -> bool { self.is(projectile::ACTIVE) }
        pub fn centre(self) -> (f32, f32) { let c = Thing::part(self, 0.5, 0.5); (c.0, c.1) }
    }
    impl Nul for Body { fn null() -> Body { Body::default() } fn is_null(&self) -> bool { self.slot() < 0 } }
}; }
bodies! { Projectile Npc Player Item }
impl Thing for Body {
    fn position(self) -> V2 { V2(self.get(projectile::X), self.get(projectile::Y)) }
    fn put_position(self, v: V2) { self.set(projectile::X, v.0); self.set(projectile::Y, v.1) }
    fn velocity(self) -> V2 { V2(self.get(projectile::SPEED_X), self.get(projectile::SPEED_Y)) }
    fn put_velocity(self, v: V2) { self.set(projectile::SPEED_X, v.0); self.set(projectile::SPEED_Y, v.1) }
    fn size(self) -> V2 { V2(self.get(projectile::WIDTH), self.get(projectile::HEIGHT)) }
    fn slot(self) -> i32 { match self { Body::Projectile(v) => v.0, Body::Npc(v) => v.0, Body::Player(v) => v.0, Body::Item(v) => v.0 } }
}

/// `SoundStyle`: which, how loud, how high.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Noise(pub i32, pub f32, pub f32);
/// `None`: it is heard everywhere.
pub fn play_noise(n: Noise, at: Option<V2>) { play(n.0, at.map_or_else(|| Player(me()).centre(), |v| (v.0, v.1)), n.1, n.2) }

/// `Language.GetTextValue` with a key that is not known before.
pub fn told(all: &[(&str, &str)], key: &Str, with: &[&dyn Show]) -> Str {
    let k = key.show(); let mut s = all.binary_search_by(|t| t.0.cmp(&k)).map_or(k.clone(), |n| all[n].1.to_string());
    with.iter().enumerate().for_each(|(n, v)| s = s.replace(&format!("{{{n}}}"), &v.show())); Str::of(&s)
}

/// `Collision.LaserScan`: how far each of the rays gets before a solid tile. It looks every half tile.
pub fn laser_scan(from: V2, way: V2, wide: f32, most: f32, out: &List<f32>) {
    let n = out.count(); let side = V2(-way.1, way.0);
    for i in 0..n {
        let part = if n > 1 { i as f32 / (n - 1) as f32 - 0.5 } else { 0.0 }; let at = from + side * part * wide; let mut far = 0.0f32;
        while far < most { let p = at + way * far; let t = Tile::at((p.0 / 16.0) as i32, (p.1 / 16.0) as i32); if solid_or_sloped(t) { break; } far += 8.0; }
        out.put(i, far.min(most));
    }
}

/// `Projectile.CanBeReflected`.
pub fn can_be_reflected(p: Projectile) -> bool {
    p.active() && p.is(projectile::FRIENDLY) && !p.is(projectile::HOSTILE) && p.whole(projectile::DAMAGE) > 0 && (matches!(p.kind(), 728 | 955) || matches!(p.whole(projectile::AI_STYLE), 1 | 2 | 8 | 21 | 24 | 28 | 29 | 131))
}

static COOLDOWNS: std::sync::Mutex<Vec<(i32, String, u64)>> = std::sync::Mutex::new(Vec::new());
fn tick_now() -> u64 { of_world(world::TICKS) as u64 }
pub fn has_cooldown(p: Player, id: &Str) -> bool {
    let (now, id) = (tick_now(), id.show()); COOLDOWNS.lock().unwrap().iter().any(|c| c.0 == p.0 && c.2 > now && c.1 == id)
}
pub fn add_cooldown(p: Player, id: &Str, time: i32, anew: bool) {
    if !anew && has_cooldown(p, id) { return; } let (now, id) = (tick_now(), id.show()); let mut all = COOLDOWNS.lock().unwrap();
    all.retain(|c| c.2 > now && !(c.0 == p.0 && c.1 == id)); all.push((p.0, id, now + time.max(0) as u64));
}

/// `Factory.CreateNamedSet(...).RegisterBoolSet(...)`: for each kind whether it is in the set. There are never more kinds than this of anything.
const KINDS: i32 = 16384;
pub fn named_set(first: bool, of: List<i32>) -> List<bool> {
    let all = List::sized(KINDS, first); for k in of.all() { if (0..KINDS).contains(&k) { all.put(k, !first) } } all
}
pub fn named_numbers(first: i32, of: List<i32>) -> List<i32> {
    let all = List::sized(KINDS, first); for p in of.all().chunks(2) { if p.len() == 2 && (0..KINDS).contains(&p[0]) { all.put(p[0], p[1]) } } all
}

/// `NPC.FindClosestPlayer`: who, and how far; 255 where there is nobody.
pub fn nearest_player(from: V2) -> (i32, f32) {
    players().filter(|p| p.is(player::ACTIVE) && !p.is(player::DEAD)).map(|p| { let c = p.centre(); (p.0, (V2(c.0, c.1) - from).length()) }).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((255, -1.0))
}
/// `Collision.ExpandVertically`: from a place up and down to the next solid tiles.
pub fn open_column(x: i32, y: i32, up: i32, down: i32) -> (i32, i32) {
    let (mut a, mut b) = (y, y);
    if !in_world(x, y, 10) { return (a, b) }
    for _ in 0..up { if a < 10 || solid_or_sloped(Tile::at(x, a)) { break } a -= 1 }
    for _ in 0..down { if b >= of_world(world::HEIGHT) as i32 - 10 || solid_or_sloped(Tile::at(x, b)) { break } b += 1 }
    (a, b)
}

static THIS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// The item whose class runs now, and whose it is (256: nobody's).
pub fn with_item(i: Item) { THIS.store(i.0, Relaxed) }
pub fn this_item() -> Item { let i = THIS.load(Relaxed); if i < 0 { Player(me()).held() } else { Item(i) } }
pub fn whose_item() -> i32 { let i = this_item().0; if i >= 1000 { (i - 1000) / 100 } else { 256 } }
/// What `UseItem` said: with `true` its use has begun, and what is used up by it goes (vanilla does so itself for what it knows: potions, shots, tiles).
pub fn used(p: Player, said: Option<bool>) {
    let i = p.held();
    let vanillas = [item::HEAL_LIFE, item::HEAL_MANA, item::BUFF, item::SHOOT].iter().any(|f| i.whole(*f) > 0) || i.whole(item::TILE) >= 0 || i.whole(item::WALL) >= 0;
    if said == Some(true) && i.whole(item::CONSUMABLE) != 0 && !vanillas {
        let long = i.whole(item::USE_TIME).max(1);
        p.put(player::ITEM_TIME_MAX, long);
        // One more: it is counted down once before vanilla looks whether it has just begun.
        p.put(player::ITEM_TIME, long + 1);
    }
}
/// The one of this kind that is worn, or else the one in the hand.
pub fn with_worn(p: i32, kind: i32) { with_item((60..80).map(|i| Item::of(Player(p), i)).find(|i| i.kind() == kind).unwrap_or(Player(p).held())) }

/// How many hearts, fruits and stars he has eaten: vanilla keeps only what they came to.
pub fn eaten(p: Player, what: i32) -> i32 {
    let life = p.whole(player::STAT_LIFE_MAX);
    match what { 0 => (p.whole(player::STAT_MANA_MAX) - 20) / 20, 1 => (life.min(400) - 100) / 20, _ => (life - 400) / 5 }.clamp(0, [9, 15, 20][what as usize])
}
pub fn has_eaten(p: Player, what: i32, n: i32) {
    if what == 0 { return p.put(player::STAT_MANA_MAX, 20 + 20 * n.clamp(0, 9)); }
    let (hearts, fruits) = if what == 1 { (n.clamp(0, 15), eaten(p, 2)) } else { (eaten(p, 1), n.clamp(0, 20)) };
    p.put(player::STAT_LIFE_MAX, 100 + 20 * hearts + 5 * fruits);
}
/// Whether he reaches a tile as he does to use it.
pub fn reaches(p: Player, x: i32, y: i32) -> bool {
    let (at, size, wide, high) = (p.position(), p.size(), p.whole(player::LAST_TILE_RANGE_X).min(20), p.whole(player::LAST_TILE_RANGE_Y).min(20));
    let end = |v: f32| (v / 16.0).ceil() as i32 - 1;
    x >= (at.0 / 16.0) as i32 - wide && x <= end(at.0 + size.0) + wide && y >= (at.1 / 16.0) as i32 - high && y <= end(at.1 + size.1) + high
}

pub trait Bodily: Thing { fn hitbox(self) -> Rect { let (p, s) = (self.position(), self.size()); Rect(p.0 as i32, p.1 as i32, s.0 as i32, s.1 as i32) } }
impl<T: Thing> Bodily for T {}
/// `Projectile.NewProjectile` with a third number for its `ai`.
pub fn third(p: Projectile, v: f32) -> Projectile { p.set(projectile::AI2, v); p }
pub fn more_for_all(p: Player, v: f32, crit: bool) {
    let all: &[i32] = if crit { &[player::MELEE_CRIT, player::RANGED_CRIT, player::MAGIC_CRIT] } else { &[player::MELEE_DAMAGE, player::RANGED_DAMAGE, player::MAGIC_DAMAGE, player::MINION_DAMAGE] };
    all.iter().for_each(|f| p.add(*f, v))
}
pub trait Buffed { fn buff_place(self, kind: i32) -> i32; fn has_buff(self, kind: i32) -> bool; fn end_buff(self, place: i32); }
macro_rules! buffed { ($($t:ident $m:ident $n:expr, $act:ident;)*) => { $(impl Buffed for $t {
    fn buff_place(self, kind: i32) -> i32 { (0..$n).find(|i| self.in_list($m::BUFF_TYPE, *i) as i32 == kind && self.in_list($m::BUFF_TIME, *i) >= 1.0).unwrap_or(-1) }
    fn has_buff(self, kind: i32) -> bool { self.buff_place(kind) >= 0 }
    fn end_buff(self, place: i32) { if place >= 0 { act(act::$act, self.0, [self.in_list($m::BUFF_TYPE, place) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]); } }
})* }; }
buffed! { Player player_list 44, CLEAR_BUFF; Npc npc_list 20, CLEAR_NPC_BUFF; }
pub trait Armed { fn weapon_damage(self, i: Item) -> i32; }
impl Armed for Player {
    fn weapon_damage(self, i: Item) -> i32 {
        let f = [(item::MELEE, player::MELEE_DAMAGE), (item::RANGED, player::RANGED_DAMAGE), (item::MAGIC, player::MAGIC_DAMAGE), (item::SUMMON, player::MINION_DAMAGE)].iter().find(|f| i.is(f.0)).map_or(1.0, |f| self.get(f.1));
        (i.get(item::DAMAGE) * f + 5e-6) as i32
    }
}
pub trait Sized2 { fn resize(self, w: i32, h: i32); }
impl Sized2 for Projectile { fn resize(self, w: i32, h: i32) { let c = Thing::part(self, 0.5, 0.5); self.put(projectile::WIDTH, w); self.put(projectile::HEIGHT, h); self.put_part(0.5, 0.5, c); } }

/// `NPC.HitModifiers`: what a hit is changed by, and at last what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change { pub source: f32, pub last: f32, pub flat: f32, pub scaling: f32, pub crit_damage: f32, pub knock: f32, pub way: Option<i32>, pub through: f32, pub through_part: f32, pub defense: f32, pub effect: f32, pub crit: Option<bool>, pub most: i32, pub direction: i32, pub last_flat: f32, pub defense_flat: f32, pub knock_flat: f32, pub cancel: bool, pub cooldown: i32, knock_back: f32, was: bool }
impl Default for Change { fn default() -> Change { Change::new(0.0, 0, false) } }
impl Change {
    pub fn new(knock_back: f32, direction: i32, crit: bool) -> Change { Change { source: 1.0, last: 1.0, flat: 0.0, scaling: 0.0, crit_damage: 2.0, knock: 1.0, way: None, through: 0.0, through_part: 0.0, defense: 1.0, effect: 1.0, crit: None, most: i32::MAX, direction, last_flat: 0.0, defense_flat: 0.0, knock_flat: 0.0, cancel: false, cooldown: -1, knock_back, was: crit } }
    /// What a projectile's own code has said of the blow that is asked about next.
    pub fn keep(self) { KEPT.set(Some(self)) }
    pub fn kept(knock_back: f32, direction: i32, crit: bool) -> Change { KEPT.take().unwrap_or(Change::new(knock_back, direction, crit)) }
    /// What a blow does against so much defense, as tModLoader counts it.
    fn dealt(&self, damage: i32, defense: f32, part: f32, crit: bool) -> i32 {
        let mut much = damage as f32 * self.source + self.flat;
        much += self.scaling * much;
        let defense = (defense * self.defense + self.defense_flat).max(0.0);
        let defense = (defense - defense * self.through_part.clamp(0.0, 1.0) - self.through).max(0.0);
        much = (much - defense * part * self.effect).max(1.0);
        if crit { much *= self.crit_damage }
        ((much * self.last + self.last_flat) as i32).clamp(1, self.most.max(1))
    }
    /// A creature is struck: the damage before its defense that makes the game do just this much. The rest is told to the game.
    pub fn strike(self, n: Npc, damage: i32) -> i32 {
        let later = LATER.take();
        let crit = self.crit.unwrap_or(self.was);
        let defense = (n.whole(npc::DEFENSE) - if n.is(npc::ICHOR) { 15 } else { 0 } - if n.is(npc::BETSYS_CURSE) { 40 } else { 0 }).max(0) as f32;
        let mut hit = Hit { damage: self.dealt(damage, defense, 0.5, crit), knock_back: self.knock_back * self.knock + self.knock_flat, crit, direction: self.way.unwrap_or(self.direction), source: damage, cooldown: -1, ..Hit::default() };
        for f in later { f(&mut hit) }
        act(act::REST_OF_HIT, 0, [hit.knock_back, hit.direction as f32, hit.crit as i32 as f32, 0.0, 0.0, 0.0, 0.0]);
        (hit.damage.max(1) as f32 / if hit.crit { 2.0 } else { 1.0 } + defense * 0.5).ceil() as i32
    }
    /// A player is hurt: what it is, and the damage before his defense that makes the game do just this much. None: he is not hurt.
    pub fn hurt(self, p: Player, damage: i32) -> Option<(Hit, i32)> {
        let later = LATER.take();
        if self.cancel { return None }
        let part = if of_world(world::MASTER) != 0.0 { 1.0 } else if of_world(world::EXPERT) != 0.0 { 0.75 } else { 0.5 };
        let (defense, less) = (p.whole(player::DEFENSE).max(0) as f32, (1.0 - p.get(player::ENDURANCE)).max(0.01));
        let mut c = self;
        c.last *= less;
        let mut hit = Hit { damage: c.dealt(damage, defense, part, false), knock_back: 4.5 * self.knock + self.knock_flat, direction: self.way.unwrap_or(self.direction), source: damage, cooldown: self.cooldown, ..Hit::default() };
        for f in later { f(&mut hit) }
        if hit.cancel { return None }
        hit.damage = hit.damage.max(1);
        HURT.set(hit);
        Some((hit, (hit.damage as f32 / less + defense * part).ceil() as i32))
    }
}
thread_local! {
    static KEPT: std::cell::Cell<Option<Change>> = const { std::cell::Cell::new(None) };
    static LATER: std::cell::RefCell<Vec<Box<dyn FnOnce(&mut Hit)>>> = const { std::cell::RefCell::new(Vec::new()) };
    static BY: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((-1, -1)) };
    static HURT: std::cell::Cell<Hit> = const { std::cell::Cell::new(Hit { damage: 0, knock_back: 0.0, crit: false, direction: 0, pvp: false, source: 0, cooldown: -1, cancel: false }) };
    static FIXED: std::cell::RefCell<[f32; 4]> = const { std::cell::RefCell::new([0.0; 4]) };
}
/// `ModifyHurtInfo += f`, `ModifyHitInfo += f`: when all is counted.
pub fn after_blow(f: impl FnOnce(&mut Hit) + 'static) { LATER.with_borrow_mut(|l| l.push(Box::new(f))) }
/// What strikes the player now: the creature, the projectile.
pub fn blow_by(npc: i32, projectile: i32) { BY.set((npc, projectile)) }
pub fn blown_by() -> (i32, i32) { BY.get() }
pub fn blow_now(damage: i32, direction: i32) -> Hit { Hit { damage, direction, ..HURT.get() } }
/// The `Base` and `Flat` of a `StatModifier` a method is handed: 0 and 1 of the first one, 2 and 3 of the second.
pub fn fixed(n: usize) -> f32 { FIXED.with_borrow(|f| f[n]) }
pub fn fix(n: usize, v: f32) { FIXED.with_borrow_mut(|f| f[n] = v) }
pub fn unfixed() { FIXED.set([0.0; 4]) }
/// `Player.PickAmmo`: what is shot, how fast, the damage, the knock-back, the ammunition; whether there is any.
pub fn pick_ammo(p: Player, i: Item, keep: bool) -> (i32, f32, i32, f32, i32, bool) {
    let can = act(act::TAKE_AMMO, p.0, [i.0 as f32, keep as i32 as f32, 0.0, 0.0, 0.0, 0.0, 0.0]) != 0;
    let [a, b, c] = [0, 1, 2].map(|n| acted_at(act::ANSWER, n, [0.0; 7]));
    (a.0 as i32, a.1, b.0 as i32, b.1, c.0 as i32, can)
}
/// After `FindFrame`: one that cuts its sheet by its own measures says how high a picture is; the game counts in pictures.
pub fn in_pictures(n: Npc) {
    let (y, high) = (n.whole(npc::FRAME_Y), n.whole(npc::FRAME_HEIGHT));
    if high >= 16 && y >= high && y % high == 0 { n.tell(npc::FRAME_Y, (y / high) as f64); }
}
static COLUMNS: std::sync::Mutex<std::collections::BTreeMap<i32, i32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// For one whose sheet has columns too: the game is told the width of one, below zero, and its code sees it above zero. `said`: it names the width itself;
/// else the first column that is not the left one says it.
pub fn before_columns(n: Npc) { let w = n.whole(npc::FRAME_WIDTH); if w < 0 { n.tell(npc::FRAME_WIDTH, -w as f64); } }
pub fn in_columns(n: Npc, said: bool) {
    let mut all = COLUMNS.lock().unwrap(); let (kind, x) = (n.whole(npc::KIND), n.whole(npc::FRAME_X));
    let w = if said { n.whole(npc::FRAME_WIDTH) } else { if x > 0 { all.entry(kind).or_insert(x); } all.get(&kind).copied().unwrap_or(0) };
    if w > 0 { n.tell(npc::FRAME_WIDTH, -w as f64); }
}
/// For one whose picture's number runs on in the next column: `high` of them in each, `wide` wide.
pub fn by_column(n: Npc, wide: i32, high: i32) {
    let y = n.whole(npc::FRAME_Y);
    n.tell(npc::FRAME_X, (y / high * wide) as f64); n.tell(npc::FRAME_WIDTH, -wide as f64); n.tell(npc::FRAME_Y, (y % high) as f64);
}
/// Before its own drawing, which counts on through the columns as its `FindFrame` did: the number again.
pub fn one_number(n: Npc, wide: i32, high: i32) {
    n.tell(npc::FRAME_Y, (n.whole(npc::FRAME_X) / wide * high + n.whole(npc::FRAME_Y) / n.whole(npc::FRAME_HEIGHT).max(1)) as f64);
}
/// `NPC.SimpleFlyMovement`.
pub fn fly(n: Npc, to: V2, by: f32) {
    let one = |v: f32, to: f32| if v < to { let v = v + by; if v < 0.0 && to > 0.0 { v + by } else { v } } else if v > to { let v = v - by; if v > 0.0 && to < 0.0 { v - by } else { v } } else { v };
    let v = n.velocity(); n.put_velocity(V2(one(v.0, to.0), one(v.1, to.1)));
}
pub fn all_projectiles() -> List<Projectile> { List::of((0..1001).map(Projectile).collect()) }
/// `Main.CurrentFrameFlags.ActivePlayersCount`.
pub fn players_here() -> i32 { (0..255).filter(|&i| Player(i).is(player::ACTIVE)).count() as i32 }
pub fn all_npcs() -> List<Npc> { List::of((0..201).map(Npc).collect()) }
pub fn all_players() -> List<Player> { List::of((0..256).map(Player).collect()) }

/// Called by the game before anything else: code that stops says where and why.
#[no_mangle]
pub extern "C" fn _initialize() {
    std::panic::set_hook(Box::new(|i| {
        let why = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| i.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        tell(&format!("stopped at {}: {why}", i.location().map_or(String::new(), |l| format!("line {} of {}", l.line(), l.file().rsplit('/').next().unwrap_or("")))))
    }));
}
