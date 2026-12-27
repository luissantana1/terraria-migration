//! The flies (`LittleFlyingCritterParticle.cs`) and the shadows of fish that a bobber draws (`FakeFishParticle.cs`).

use super::*;
use crate::item_world::textures_of;
use crate::npc_draw::item_draw_frame;
use crate::vertex_strip::wrap_angle;

#[derive(Clone, Debug)]
pub struct Critter {
    butterfly: bool,
    row: i32,
    wide: bool,
    home: Vec2,
    position: Vec2,
    velocity: Vec2,
    added: Vec2,
    floor: f32,
    age: i32,
    live: i32,
    colour: Color,
    decay: i32,
}

impl Critter {
    /// `Prepare`.
    pub fn new(butterfly: bool, at: Vec2, colour: Color, decay: i32, rng: &mut UnifiedRandom) -> Self {
        let (row, wide) = (rng.next_max(8), rng.next_max(5) == 0);
        let position = at + circular(rng, 4.0, 8.0);
        let velocity = circular(rng, 1.0, 1.0);
        Self { butterfly, row, wide, home: at, position, velocity, added: Vec2::ZERO, floor: at.y + 8.0, age: 0, live: 300 + rng.next_max(6) * 60, colour, decay }
    }

    pub fn update(&mut self, rng: &mut UnifiedRandom) -> bool {
        self.age += 1;
        let done = self.age >= self.live;
        let (pull, turn) = if self.butterfly { (0.01, 600) } else { (0.02, 30) };
        let sign = |v: f32| if v == 0.0 { 0.0 } else { v.signum() };
        self.velocity += Vec2::new(sign(self.home.x - self.position.x), sign(self.home.y - self.position.y)) * pull;
        if self.age % turn == 0 && rng.next_max(2) == 0 {
            self.velocity = circular(rng, 1.0, 1.0);
            if rng.next_max(2) == 0 {
                self.velocity /= 2.0;
            }
        }
        self.added *= 0.98;
        if self.added.length() < 0.01 {
            self.added = Vec2::ZERO;
        }
        self.position += self.velocity + self.added;
        if self.position.y > self.floor {
            self.position.y = self.floor;
            self.velocity.y = -self.velocity.y.abs();
            self.added.y = -self.added.y.abs();
        }
        done
    }

    /// Whether it left the picture, which ends it.
    pub fn draw(&self, d: &Look, out: &mut Vec<Drawn>) -> bool {
        let at = self.position - d.screen;
        if at.x < -10.0 || at.x > d.size.x + 10.0 || at.y < -10.0 || at.y > d.size.y + 10.0 {
            return true;
        }
        let v = self.velocity + self.added;
        let age = self.age as f32;
        let fade = remap(age, 0.0, 90.0, 0.0, 1.0) * remap(age, (self.live - 90) as f32, self.live as f32, 1.0, 0.0);
        let light = (d.light)(to_tile(self.position));
        let mut put = |id, r: Rect, c: Color, origin, scale: f32, flip| {
            let mut s = sprite(id, r, at, c * fade, 0.0, origin, splat(scale));
            s.flip_x = flip;
            out.push(Drawn::Sprite(s, 0, 1));
        };
        if self.butterfly {
            let Some((id, _)) = (d.sheet)("Images/Extra_281") else { return false };
            let r = Rect { x: if self.wide { 10 } else { 0 }, y: (self.row * 2 + self.age % 10 / 5) * 10, width: if self.wide { 14 } else { 8 }, height: 8 };
            put(id, r, light, Vec2::new(r.width as f32, 8.0) / 2.0, 0.75, v.x < 0.0);
            return false;
        }
        let Some((id, (w, h))) = (d.sheet)("Images/Extra_262") else { return false };
        let r = Rect { x: 0, y: h / 6 * (self.age % 6 / 3), width: w, height: h / 6 };
        let origin = Vec2::new(if v.x > 0.0 { 3.0 } else { 1.0 }, 3.0);
        if self.colour == Color::TRANSPARENT {
            put(id, r, light, origin, 1.0, v.x > 0.0);
        } else {
            put(id, Rect { y: r.y + 12, ..r }, tinted(self.colour, light), origin, 1.0, v.x > 0.0);
            put(id, Rect { y: r.y + 24, ..r }, light, origin, 1.0, v.x > 0.0);
        }
        false
    }

    pub fn repel(&mut self, at: Vec2, radius: f32, rng: &mut UnifiedRandom) {
        let near = remap((self.position - at).length() - radius, 0.0, 100.0, 1.0, 0.0);
        if near > 0.0 {
            let away = safe_normalize(self.position - at, Vec2::new(0.0, -1.0));
            self.added = rotated_random(rng, away, 0.523_598_790_168_762_2) * 3.5 * near;
            self.age += self.decay;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Free,
    Interested,
    Latched,
    Jumping,
}

#[derive(Clone, Debug)]
pub struct Fish {
    pub position: Vec2,
    pub velocity: Vec2,
    rotation: f32,
    item: i32,
    size: f32,
    age: i32,
    live: i32,
    wait: i32,
    state: State,
    jump: i32,
    diagonal: bool,
    inanimate: bool,
    wanted: Vec2,
    bobber: Vec2,
    /// The projectile it hangs on: its slot and type.
    hook: (i32, i32),
    steer: i32,
    sonar: (i32, i32),
    sonar_colour: Color,
    sonar_mine: bool,
    was_wet: bool,
    delay: i32,
    repelled: bool,
}

/// `ItemID.Sets.IsFishingCrate` and `FakeFishInanimate`.
fn lifeless(item: i32) -> bool {
    matches!(item, 2334..=2336 | 3203..=3208 | 4405 | 4407 | 4877 | 5002 | 3979..=3987 | 4406 | 4408 | 4878 | 5003 | 2423)
}
const UP: Vec2 = Vec2::new(0.0, -1.0);

impl Fish {
    /// `Prepare`, and `TryJumping` for one that jumps.
    pub fn new(at: Vec2, item: i32, live: i32, movement: Vec2, jumping: bool, rng: &mut UnifiedRandom) -> Self {
        let size = 0.6 + 0.15 * rng.next_float();
        let interested = rng.next_max(3) != 0;
        let inanimate = lifeless(item);
        let mut f = Self {
            position: at,
            velocity: Vec2::ZERO,
            rotation: 0.0,
            item,
            size,
            age: 0,
            live,
            wait: 0,
            state: if interested && !inanimate { State::Interested } else { State::Free },
            jump: 0,
            diagonal: !inanimate && item != 2342,
            inanimate,
            wanted: Vec2::ZERO,
            bobber: movement + Vec2::new(0.0, 8.0),
            hook: (-1, 0),
            steer: 0,
            sonar: (0, 0),
            sonar_colour: Color::TRANSPARENT,
            sonar_mine: false,
            was_wet: true,
            delay: 0,
            repelled: false,
        };
        f.pick(None, rng);
        f.steer = rng.next_range(30, 121);
        if jumping {
            f.velocity = movement;
            if !inanimate {
                f.jump = (f.velocity.y / -0.2) as i32 * 2;
                f.state = State::Jumping;
                f.delay = rng.next_range(0, 11);
            }
        }
        f
    }

    /// `PickNewVelocity`.
    fn pick(&mut self, hook: Option<Vec2>, rng: &mut UnifiedRandom) {
        self.wanted = circular(rng, 1.5, 0.6);
        match (self.state, hook) {
            (State::Interested, _) => self.wanted = safe_normalize(self.bobber - self.position, UP) * (0.7 + 0.5 * rng.next_float()),
            (State::Latched, Some(at)) => self.wanted = safe_normalize(at - self.position, UP) * 0.7,
            _ => {}
        }
    }

    fn rotate(&mut self, instant: bool) {
        let turn = if instant { PI * 2.0 } else if self.inanimate { 0.1 * 0.05 } else { 0.1 };
        let to = match self.state {
            State::Interested | State::Latched => to_rot(self.bobber - self.position),
            _ if self.velocity != Vec2::ZERO => to_rot(self.velocity),
            _ => return,
        };
        // `AngleTowards`.
        let (from, to) = (wrap_angle(self.rotation), wrap_angle(to));
        let by = wrap_angle(to - from).clamp(-turn, turn);
        self.rotation = wrap_angle(from + by);
    }

    /// `SetAndGetLatchDetails`: the place and how far from it.
    fn latch(&mut self, center: Vec2) -> (Vec2, Vec2) {
        let ideal = center + Vec2::new(8.0, 13.0);
        let v = ideal - self.position;
        let mut off = safe_normalize(v, UP) * 6.0;
        off.y = -off.y.abs() - 3.0;
        off.x += if v.x > 0.0 { -4.0 } else if v.x < 0.0 { 4.0 } else { 0.0 };
        (self.wanted, self.bobber) = (off, ideal);
        self.age = self.age.min((self.live as f32 * 0.85) as i32);
        (ideal, off)
    }

    fn reached(&self, p: Proj, can_hit: &dyn Fn(Vec2, Vec2) -> bool) -> bool {
        (p.center - self.position).length() <= 80.0 && can_hit(p.center, self.position)
    }
    pub fn magnetize(&mut self, p: Proj, item: Option<i32>, can_hit: &dyn Fn(Vec2, Vec2) -> bool, _rng: &mut UnifiedRandom) -> bool {
        if item.is_some_and(|i| i != self.item) || !self.reached(p, can_hit) {
            return false;
        }
        self.hook = (p.slot, p.kind);
        self.state = State::Latched;
        self.latch(p.center);
        self.rotate(true);
        true
    }
    pub fn push_away(&mut self, p: Proj, item: i32, can_hit: &dyn Fn(Vec2, Vec2) -> bool, rng: &mut UnifiedRandom) {
        if self.state != State::Jumping && item != self.item && self.reached(p, can_hit) {
            self.velocity += safe_normalize(self.position - p.center, Vec2::new(0.0, 1.0)) * (1.0 + rng.next_float());
        }
    }
    pub fn ping(&mut self, p: Proj, item: i32, can_hit: &dyn Fn(Vec2, Vec2) -> bool) {
        if self.reached(p, can_hit) {
            self.sonar = (60 + (p.center - self.position).length() as i32 / 10, 60);
            self.sonar_mine = item == self.item;
            self.sonar_colour = if self.sonar_mine { Color::new(255, 220, 30, 0) } else { Color::new(30, 200, 255, 0) * 0.05 };
        }
    }

    pub fn repel(&mut self, at: Vec2, radius: f32, w: &mut impl World, rng: &mut UnifiedRandom) {
        if self.inanimate || self.repelled || matches!(self.state, State::Jumping | State::Latched) {
            return;
        }
        let far = (self.position - at).length() - radius;
        if far >= 100.0 {
            return;
        }
        let away = safe_normalize(self.position - at, to_vec(to_rot(self.velocity)));
        self.velocity = rotated_random(rng, away, 0.785_398_185_253_143_3) * remap(far, 100.0, 0.0, 2.0, 5.0);
        self.rotation = to_rot(self.velocity);
        self.position -= self.velocity;
        self.wanted = self.velocity;
        if self.velocity != Vec2::ZERO && !w.wet_collision(self.position + safe_normalize(self.velocity, Vec2::ZERO) * 32.0, 0, 0) {
            self.pick(None, rng);
            self.velocity = self.wanted * 0.1;
        }
        self.delay = -1;
        self.steer = rng.next_range(30, 121);
        self.state = State::Free;
        self.repelled = true;
        let live = self.live as f32;
        if (self.age as f32) < live * 0.7 {
            let t = remap(self.age as f32 / live, 0.0, 0.25, 0.0, 1.0);
            self.age = (live * if t == 1.0 { 0.7 } else { 1.0 + (0.85 - 1.0) * t }) as i32;
        }
    }

    /// `EmitWaterPulse` (a fish in shimmer does not exist: no line catches one there).
    fn splash<W: World>(&self, cx: &mut Cx<W>) {
        let v = self.position - splat(4.0);
        let (x, y) = to_tile(self.position);
        let near = [cx.w.tile(x, y), cx.w.tile(x, y + 1)];
        let is = |f: fn(&crate::dust::TileFlags) -> bool| near.iter().flatten().any(|t| t.liquid > 0 && f(t));
        let (kind, up, high, alpha) = if is(|t| t.honey) {
            (152, 1.0, 8.0, 100)
        } else if is(|t| t.lava) {
            (35, 1.5, 8.0, 100)
        } else {
            (crate::bg_weather::dust_water(cx.water_style), 4.0, 0.0, 100)
        };
        for _ in 0..10 {
            let i = cx.dust(Vec2::new(v.x - 6.0, v.y + 4.0 - high), 20, 24, kind, 0.0, 0.0, 0, Color::TRANSPARENT, 1.0);
            let d = cx.d(i);
            d.velocity.y -= up;
            d.velocity.x *= 2.5;
            (d.scale, d.alpha, d.no_gravity) = (1.3, alpha, true);
        }
        cx.sounds.push(Sound { name: "FishSplash", at: v, pitch: 1.0, volume: 1.0 });
        cx.w.queue_ripple(self.position);
    }

    pub fn update<W: World>(&mut self, cx: &mut Cx<W>) -> bool {
        self.delay -= 1;
        if self.delay + 1 >= 0 {
            return false;
        }
        self.age += 1;
        let mut done = self.age >= self.live;
        self.sonar.0 = (self.sonar.0 - 1).max(0);
        let wet = cx.w.wet_collision(self.position, 2, 2);
        if wet != self.was_wet {
            self.splash(cx);
        }
        self.was_wet = wet;
        let hooked = |f: &Self, cx: &Cx<W>| cx.projs.iter().find(|p| p.slot == f.hook.0 && p.kind == f.hook.1).copied();
        if self.state == State::Jumping {
            self.velocity.y += 0.2;
            self.rotation = to_rot(self.velocity);
            self.position += self.velocity;
            self.jump -= 1;
            if self.jump > 0 {
                return done;
            }
            self.state = State::Free;
            self.pick(None, cx.rng);
            self.velocity *= 0.15;
        }
        if self.age as f32 / self.live as f32 >= 0.15 && self.velocity.length() < 0.1 {
            self.wait -= 1;
            if self.wait <= 0 {
                self.wait = cx.range(30, 121);
                let at = hooked(self, cx).map(|p| p.center);
                self.pick(at, cx.rng);
                self.steer = cx.range(30, 121);
            }
        }
        self.steer -= 1;
        if self.steer > 0 {
            self.velocity = lerp_v(self.velocity, to_vec(self.rotation), 1.0 / 30.0);
            self.velocity = lerp_v(self.velocity, self.wanted, 0.05);
        } else if self.velocity.length() > 0.3 {
            self.velocity *= 0.975;
        }
        if self.state == State::Interested && (self.position - self.bobber).length() < 16.0 {
            self.velocity *= 0.9;
            if self.velocity.length() < 0.02 {
                self.velocity = safe_normalize(self.bobber - self.position, Vec2::ZERO) * -(0.3 + 1.4 * cx.float());
            }
        }
        if self.state == State::Latched {
            // `CheckLatch`.
            let p = hooked(self, cx).filter(|p| (self.position - p.center).length() <= 80.0);
            let holds = p.is_some_and(|p| !(p.ai[0] == 0.0 && p.ai[1] >= 0.0) && p.ai[0] != 1.0);
            if !holds {
                self.state = State::Free;
                self.pick(None, cx.rng);
                done |= p.is_some_and(|p| p.ai[0] == 1.0 && p.ai[1] == self.item as f32);
            } else if let Some(p) = p {
                let (ideal, off) = self.latch(p.center);
                self.position = lerp_v(self.position, ideal - off, 0.05);
            }
        }
        self.position += self.velocity;
        self.rotate(false);
        if self.live - self.age > 20 && !wet {
            self.age = self.live - 20;
        }
        if self.velocity.y < 0.0 && !cx.w.wet_collision(self.position + Vec2::new(0.0, -20.0), 0, 0) {
            self.steer = 0;
            self.velocity.y *= 0.92;
        }
        let turn_back = |f: &mut Self, cx: &mut Cx<W>| {
            f.steer = 0;
            let at = hooked(f, cx).map(|p| p.center);
            f.pick(at, cx.rng);
            f.velocity *= 0.92;
        };
        if self.velocity != Vec2::ZERO && !cx.w.wet_collision(self.position + safe_normalize(self.velocity, Vec2::ZERO) * 32.0, 0, 0) {
            turn_back(self, cx);
        }
        if self.velocity != Vec2::ZERO {
            for k in 0..4 {
                let v = to_vec(PI * 2.0 * k as f32 * 0.25) * 16.0;
                let ahead = safe_normalize(self.velocity, Vec2::new(0.0, 1.0));
                if v.x * ahead.x + v.y * ahead.y >= 0.0 && !cx.w.wet_collision(self.position + v, 0, 0) {
                    turn_back(self, cx);
                    break;
                }
            }
        }
        done
    }

    pub fn draw(&self, d: &Look, out: &mut Vec<Drawn>) {
        let item = (d.item)(self.item);
        let names = textures_of(self.item, item.glow_mask);
        let Some((id, size)) = (d.sheet)(&names[0]) else { return };
        let t = self.age as f32 / self.live as f32;
        let at = self.position - d.screen;
        let fade = remap(t, 0.0, 0.25, 0.0, 1.0) * remap(t, 0.85, 1.0, 1.0, 0.0);
        let wave = to_vec(PI * 2.0 * t * 6.0);
        let scale = splat(item.scale * self.size) + Vec2::new(wave.y * 0.014, wave.x * 0.012);
        let mut rot = self.rotation + if self.diagonal { PI / 4.0 } else { 0.0 };
        let v = if self.diagonal && matches!(self.state, State::Interested | State::Latched) { self.wanted } else { self.velocity };
        let flip = v.x < 0.0;
        if flip && self.diagonal {
            rot -= PI / 2.0;
        }
        let [x, y, w, h] = item_draw_frame(self.item, size, item.ticks).map(|v| v as i32);
        let r = Rect { x, y, width: w, height: h };
        let mut put = |id, at: Vec2, c| {
            let mut s = sprite(id, r, at, c, rot, Vec2::new(w as f32, h as f32) / 2.0, scale);
            s.flip_y = flip;
            out.push(Drawn::Sprite(s, 0, 1));
        };
        let dark = lerp_c(WHITE, Color::new(0, 0, 0, 255), 0.8);
        let mut c = dark * 0.7;
        let (left, start) = self.sonar;
        if left > 0 && left <= start {
            let p = 1.0 - left as f32 / start as f32;
            let on = remap(p, 0.0, 0.2, 0.0, 1.0) * remap(p, 0.2, 1.0, 1.0, 0.0);
            c = lerp_c(c, WHITE, if self.sonar_mine { on } else { on * 0.4 });
            for k in 0..4 {
                put(id, at + to_vec(k as f32 * PI / 2.0 + rot) * 2.0 * scale, self.sonar_colour * on * fade);
            }
        }
        put(id, at, c * fade);
        if item.glow_mask >= 0 {
            if let Some((glow, _)) = names.get(1).and_then(|n| (d.sheet)(n)) {
                put(glow, at, dark * fade * 0.7);
            }
        }
    }
}
