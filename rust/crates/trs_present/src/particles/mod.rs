//! The particles of `ParticleOrchestrator` and `Main.ParticleSystem_World_*` (plan 80, V-6): what each kind is
//! (`Graphics/Renderers/*Particle.cs`), how it moves in a tick and how it is drawn. `spawn` holds the effects themselves (most of it
//! made by a converter from `ParticleOrchestrator.cs`), `critters` the flies and the shadows of fish, `storm` the lightning.
//!
//! A sheet is asked for by name when it is drawn; until it is there the particle is not drawn (vanilla waits for it).

pub mod critters;
mod made;
pub mod spawn;
pub mod storm;

use trs_render::{Blend, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::dust::{new_dust, Color, CustomData, Dust, DustEnv, DustPool, Rect, Spawn, Vec2};
use crate::dust_draw::lerp as lerp_colour;
use crate::gore::{new_gore, new_gore_perfect, Gore, GoreEnv, GorePool};
use crate::item_world::{item_icon, ItemDraw};

pub use crate::gore::GoreWorld as World;

const PI: f32 = std::f32::consts::PI;
pub const WHITE: Color = Color::new(255, 255, 255, 255);

/// `ParticleOrchestraSettings`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settings {
    pub position: Vec2,
    pub movement: Vec2,
    pub info: i32,
    pub player: u8,
}

/// What the effects read of a player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Who {
    pub position: Vec2,
    pub velocity: Vec2,
    pub mounted_center: Vec2,
    /// `StormLightningParticle.GetPlayerAnchorPos`.
    pub hand: Vec2,
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub c_head: i32,
    pub c_flame_waker: i32,
    pub c_mount: i32,
    pub direction: i32,
    pub grav_dir: f32,
}

impl Who {
    fn hitbox(&self) -> Rect {
        Rect { x: self.position.x as i32, y: self.position.y as i32, width: self.width, height: self.height }
    }
}

/// What they read of a projectile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Proj {
    pub slot: i32,
    pub kind: i32,
    pub key: u32,
    pub center: Vec2,
    pub top: Vec2,
    pub ai: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tex {
    #[default]
    None,
    Projectile(i32),
    Extra(i32),
    Item(i32),
    Star(i32),
    Spark,
}

#[allow(non_snake_case)]
impl Tex {
    pub fn name(self) -> String {
        match self {
            Tex::None => String::new(),
            Tex::Projectile(k) => format!("Images/Projectile_{k}"),
            Tex::Extra(k) => format!("Images/Extra_{k}"),
            Tex::Item(k) => format!("Images/Item_{k}"),
            Tex::Star(k) => format!("Images/Star_{k}"),
            Tex::Spark => "Images/UI/Creative/Research_Spark".into(),
        }
    }
}

/// `Texture.Frame(columns, rows, column, row)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid(pub i32, pub i32, pub i32, pub i32);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Frame {
    #[default]
    Whole,
    Part(Rect),
    Grid(Grid),
}

impl Frame {
    fn rect(self, (w, h): (i32, i32)) -> Rect {
        match self {
            Frame::Whole => Rect { x: 0, y: 0, width: w, height: h },
            Frame::Part(r) => r,
            Frame::Grid(Grid(cols, rows, x, y)) => Rect { x: w / cols * x, y: h / rows * y, width: w / cols, height: h / rows },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum What {
    #[default]
    Fading,
    /// With a player's dye.
    FadingPlayer,
    Sparkle,
    /// Another of its frames every few ticks: how many, how long each, and the count.
    Randomized { frames: i32, each: i32, count: i32 },
    Flame,
    Gas { id: i32 },
    Bloody { inner: f32 },
    Shock { key: u32, offset: Vec2, start: Vec2 },
    /// A spark that shrinks (`CreativeSacrificeParticle`): how much each tick.
    Spark { shrink: f32 },
    Item(Box<ItemMove>),
    Critter(critters::Critter),
    Fish(Box<critters::Fish>),
    Storm(Box<storm::Storm>),
}

/// An item on its way (`ItemTransferParticle`).
#[derive(Clone, Debug)]
pub struct ItemMove {
    pub item: i32,
    pub from: Vec2,
    pub to: Vec2,
    pub from_offset: Vec2,
    pub to_offset: Vec2,
    pub bend: [Vec2; 2],
    pub transition_in: bool,
    pub fullbright: bool,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub what: What,
    pub tex: Tex,
    pub frame: Frame,
    pub acceleration_per_frame: Vec2,
    pub velocity: Vec2,
    pub local_position: Vec2,
    pub rotation: f32,
    pub rotation_velocity: f32,
    pub rotation_acceleration: f32,
    pub scale: Vec2,
    pub scale_velocity: Vec2,
    pub scale_acceleration: Vec2,
    pub fade_in_normalized_time: f32,
    pub fade_out_normalized_time: f32,
    pub color_tint: Color,
    pub delay: i32,
    pub follow_player_index: i32,
    pub time_to_live: f32,
    pub opacity: f32,
    pub additive_amount: f32,
    pub fade_in_end: f32,
    pub fade_out_start: f32,
    pub fade_out_end: f32,
    pub draw_horizontal_axis: bool,
    pub draw_vertical_axis: bool,
    pub slowdown_scalar: f32,
    pub light_color_tint: Color,
    pub initial_scale: f32,
    pub fullbright: bool,
    /// The dye it is drawn with, and whose.
    pub shader: i32,
    pub player: i32,
    /// Ticks since it began.
    pub age: f32,
    pub done: bool,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            what: What::Fading,
            tex: Tex::None,
            frame: Frame::Whole,
            acceleration_per_frame: Vec2::ZERO,
            velocity: Vec2::ZERO,
            local_position: Vec2::ZERO,
            rotation: 0.0,
            rotation_velocity: 0.0,
            rotation_acceleration: 0.0,
            scale: Vec2::ZERO,
            scale_velocity: Vec2::ZERO,
            scale_acceleration: Vec2::ZERO,
            fade_in_normalized_time: 0.0,
            fade_out_normalized_time: 1.0,
            color_tint: WHITE,
            delay: 0,
            follow_player_index: -1,
            time_to_live: 0.0,
            opacity: 0.0,
            additive_amount: 1.0,
            fade_in_end: 20.0,
            fade_out_start: 30.0,
            fade_out_end: 45.0,
            draw_horizontal_axis: true,
            draw_vertical_axis: true,
            slowdown_scalar: 0.95,
            light_color_tint: Color::TRANSPARENT,
            initial_scale: 1.0,
            fullbright: true,
            shader: 0,
            player: 0,
            age: 0.0,
            done: false,
        }
    }
}

/// `FetchFromPool` of each kind.
impl Particle {
    pub fn fading() -> Self {
        Self::default()
    }
    pub fn fading_player() -> Self {
        Self { what: What::FadingPlayer, ..Self::default() }
    }
    pub fn flame() -> Self {
        Self { what: What::Flame, ..Self::default() }
    }
    pub fn randomized() -> Self {
        Self { what: What::Randomized { frames: 0, each: 0, count: 0 }, ..Self::default() }
    }
    pub fn sparkle() -> Self {
        Self { what: What::Sparkle, color_tint: Color::TRANSPARENT, fade_in_normalized_time: 0.05, fade_out_normalized_time: 0.9, time_to_live: 60.0, ..Self::default() }
    }
    pub fn gas(id: i32) -> Self {
        Self { what: What::Gas { id }, color_tint: Color::TRANSPARENT, fade_in_normalized_time: 0.25, fade_out_normalized_time: 0.75, time_to_live: 80.0, ..Self::default() }
    }
    pub fn bloody() -> Self {
        Self { what: What::Bloody { inner: 0.0 }, fade_in_normalized_time: 0.1, fade_out_normalized_time: 0.9, time_to_live: 20.0, ..Self::default() }
    }

    pub fn set_basic(&mut self, tex: Tex, frame: Frame, velocity: Vec2, position: Vec2) {
        (self.tex, self.frame, self.velocity, self.local_position) = (tex, frame, velocity, position);
    }
    pub fn set_fading(&mut self, live: f32, fullbright: bool) {
        (self.time_to_live, self.fullbright) = (live, fullbright);
    }
    pub fn set_flame(&mut self, live: f32, player: i32, shader: i32) {
        (self.time_to_live, self.player, self.shader) = (live, player, shader);
    }
    pub fn set_randomized(&mut self, frames: i32, each: i32, live: f32, rng: &mut UnifiedRandom) {
        self.what = What::Randomized { frames, each, count: 0 };
        self.time_to_live = live;
        self.frame = Frame::Grid(Grid(1, frames, 0, rng.next_max(frames)));
    }

    /// `ABasicParticle.Update`.
    fn step(&mut self) {
        self.velocity += self.acceleration_per_frame;
        self.local_position += self.velocity;
        self.rotation_velocity += self.rotation_acceleration;
        self.rotation += self.rotation_velocity;
        self.scale_velocity += self.scale_acceleration;
        self.scale += self.scale_velocity;
    }

    fn update<W: World>(&mut self, cx: &mut Cx<W>) {
        match &mut self.what {
            What::Critter(c) => return self.done |= c.update(cx.rng),
            What::Fish(f) => return self.done |= f.update(cx),
            What::Storm(s) => return self.done |= s.update(cx),
            What::Item(_) => {
                self.age += 1.0;
                return self.done = self.age >= self.time_to_live;
            }
            What::Spark { shrink } => {
                self.velocity += self.acceleration_per_frame;
                self.local_position += self.velocity;
                self.scale += splat(*shrink);
                return self.done = self.scale.x <= 0.0;
            }
            What::Shock { start, .. } if self.age == 0.0 => *start = self.local_position,
            _ => {}
        }
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        self.step();
        self.age += 1.0;
        let t = self.age / self.time_to_live;
        let faded = |p: &Self| (remap(t, 0.0, p.fade_in_normalized_time, 0.0, 1.0) * remap(t, p.fade_out_normalized_time, 1.0, 1.0, 0.0)).clamp(0.0, 1.0);
        let mut lit = false;
        match self.what.clone() {
            What::Sparkle => self.opacity = self.fade(t),
            What::Randomized { frames, each, count } => {
                let again = count + 1 >= each;
                if again {
                    self.frame = Frame::Grid(Grid(1, frames, 0, cx.rng.next_max(frames)));
                }
                self.what = What::Randomized { frames, each, count: if again { 0 } else { count + 1 } };
            }
            What::Gas { id } => {
                self.scale = Vec2::ONE * self.initial_scale * remap(t, 0.0, 0.95, 1.0, 1.3);
                self.opacity = faded(self) * 0.85;
                self.rotation = id as f32 * 0.400_202_9 + self.age * (PI * 2.0) / 480.0 * 0.5;
                self.velocity *= self.slowdown_scalar;
                lit = true;
            }
            What::Bloody { .. } => {
                self.scale = Vec2::ONE * self.initial_scale * remap(t, 0.0, 0.3, 0.5, 1.0);
                self.opacity = faded(self) * 0.4;
                let inner = (remap(t, 0.0, self.fade_in_normalized_time * 0.75, 0.0, 1.0) * remap(t, 0.3, 0.45, 1.0, 0.0)).clamp(0.0, 1.0) * 0.4;
                self.what = What::Bloody { inner };
                if self.age == 3.0 {
                    let r = centered(self.local_position, splat(16.0));
                    for i in 0..50 {
                        let mut velocity = cx.circular_edge(4.0, 4.0);
                        if i % 2 == 0 {
                            velocity *= 0.5;
                        }
                        let scale = 1.25 + cx.float() * 0.5;
                        let d = cx.dust(Vec2::new(r.x as f32, r.y as f32), r.width, r.height, 5, 0.0, 0.0, 100, Color::TRANSPARENT, scale);
                        (cx.d(d).velocity, cx.d(d).no_gravity) = (velocity, i % 3 == 0);
                    }
                }
                lit = true;
            }
            What::Shock { key, offset, start } => {
                self.scale = Vec2::ONE * self.initial_scale * multi_lerp(t, &[0.2, 0.9, 1.3, 0.9]);
                self.opacity = faded(self) * 0.5;
                self.local_position = cx.projs.iter().find(|p| p.key == key).map_or(start, |p| p.top) + offset * t;
            }
            _ => {}
        }
        if lit && self.light_color_tint != Color::TRANSPARENT {
            let c = self.light_color_tint * self.opacity;
            cx.light(self.local_position, [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0));
        }
        self.done = self.age >= self.time_to_live;
    }

    /// The two ends of a life: `GetLerpValue(0, in) * GetLerpValue(1, out)`.
    fn fade(&self, t: f32) -> f32 {
        lerp_value(0.0, self.fade_in_normalized_time, t) * lerp_value(1.0, self.fade_out_normalized_time, t)
    }

    fn draw(&mut self, d: &Look, out: &mut Vec<Drawn>) {
        let at = self.local_position - d.screen;
        let t = self.age / self.time_to_live;
        let whole = |tex: Tex, colour: Color, rotation: f32, scale: Vec2, out: &mut Vec<Drawn>| {
            if let Some((id, (w, h))) = (d.sheet)(&tex.name()) {
                out.push(Drawn::Sprite(sprite(id, Rect { x: 0, y: 0, width: w, height: h }, at, colour, rotation, Vec2::new((w / 2) as f32, (h / 2) as f32), scale), 0, 1));
            }
        };
        let light = || (d.light)(to_tile(self.local_position));
        match &mut self.what {
            What::Critter(c) => self.done |= c.draw(d, out),
            What::Fish(f) => f.draw(d, out),
            What::Storm(s) => s.draw(d, out),
            What::Item(m) => m.draw(d, t, out),
            What::Gas { .. } => {
                let c = lerp_colour(light(), self.color_tint, 0.2) * self.opacity;
                whole(Tex::Projectile(1007), c, self.rotation, self.scale, out);
                whole(Tex::Projectile(1007), c * 0.25, self.rotation, self.scale * (1.0 + self.opacity * 1.5), out);
            }
            What::Bloody { inner } => {
                let c = lerp_colour(tinted(light(), self.color_tint), self.color_tint, 0.65);
                whole(Tex::Extra(174), c * self.opacity, self.rotation, self.scale * (1.1 + 0.15 * t), out);
                whole(Tex::Extra(267), c * *inner, self.rotation, self.scale * (1.0 + 0.05 * t), out);
            }
            What::Shock { .. } => {
                let c = lerp_colour(tinted(light(), self.color_tint), self.color_tint, 0.75) * self.opacity;
                whole(Tex::Extra(268), c, self.rotation, self.scale, out);
            }
            What::Sparkle => {
                let mut bright = WHITE * self.opacity * 0.9;
                bright.a /= 2;
                let mut tint = self.color_tint * self.opacity * 0.5;
                tint.a = (f32::from(tint.a) * (1.0 - self.additive_amount)) as u8;
                let ticks = t * 60.0;
                let num = lerp_value(0.0, self.fade_in_end, ticks) * lerp_value(self.fade_out_end, self.fade_out_start, ticks);
                let (across, up) = (Vec2::new(0.3, 2.0) * num * self.scale, Vec2::new(0.3, 1.0) * num * self.scale);
                let Some((id, (w, h))) = (d.sheet)("Images/Extra_98") else { return };
                let origin = Vec2::new(w as f32, h as f32) / 2.0;
                for (c, size) in [(tint * num, 1.0), (bright * 0.5 * num, 0.6)] {
                    for (on, turn, scale) in [(self.draw_horizontal_axis, PI / 2.0, across), (self.draw_vertical_axis, 0.0, up)] {
                        if on {
                            out.push(Drawn::Sprite(sprite(id, Rect { x: 0, y: 0, width: w, height: h }, at, c, turn + self.rotation, origin, scale * size), 0, 1));
                        }
                    }
                }
            }
            _ => {
                let Some((id, size)) = (d.sheet)(&self.tex.name()) else { return };
                let r = self.frame.rect(size);
                let middle = Vec2::new(r.width as f32, r.height as f32) / 2.0;
                match self.what {
                    What::Flame => {
                        let c = Color::new(120, 120, 120, 60) * lerp_value(1.0, self.fade_out_normalized_time, t);
                        let mut seed = d.seed ^ ((self.local_position.x as u64) << 32 | u64::from(self.local_position.y as u32));
                        for _ in 0..4 {
                            let x = crate::player_head::rand_int_range(&mut seed, -2, 3) as f32;
                            let y = crate::player_head::rand_int_range(&mut seed, -2, 3) as f32;
                            let s = sprite(id, r, at + Vec2::new(x, y) * self.scale, c, self.rotation, Vec2::new((r.width / 2) as f32, (r.height - 2) as f32), self.scale);
                            out.push(Drawn::Sprite(s, self.shader, d.who(self.player).direction));
                        }
                    }
                    What::Spark { .. } => {
                        let c = lerp_colour(WHITE, Color::new(255, 255, 255, 0), (self.scale.x - 0.1) / 0.4);
                        out.push(Drawn::Sprite(sprite(id, r, at, c, 0.0, middle, self.scale), 0, 1));
                    }
                    _ => {
                        let mut c = self.color_tint;
                        if !self.fullbright {
                            let l = light();
                            c = tinted(c, Color::new(l.r, l.g, l.b, 255));
                        }
                        let moved = if self.follow_player_index != -1 { at + d.who(self.follow_player_index).mounted_center } else { at };
                        let s = sprite(id, r, moved, c * lerp_value(0.0, self.fade_in_normalized_time, t) * lerp_value(1.0, self.fade_out_normalized_time, t), self.rotation, middle, self.scale);
                        out.push(Drawn::Sprite(s, self.shader, 1));
                    }
                }
            }
        }
    }
}

impl ItemMove {
    fn draw(&self, d: &Look, t: f32, out: &mut Vec<Drawn>) {
        let amount = remap(t, 0.5, 0.9, remap(t, 0.1, 0.5, 0.0, 0.85), 1.0);
        let mut at = hermite(self.from, self.bend[0], self.to, self.bend[1], amount);
        at += if t <= 0.15 {
            lerp_v(Vec2::ZERO, self.from_offset, t / 0.15)
        } else if t <= 0.5 {
            lerp_v(self.from_offset, self.to_offset, (t - 0.15) / 0.35)
        } else {
            lerp_v(self.to_offset, Vec2::ZERO, remap(t, 0.85, 0.95, 0.0, 1.0))
        };
        let size = remap(t, 0.0, 0.15, if self.transition_in { 0.0 } else { 1.0 }, 1.0) * remap(t, 0.85, 0.95, 1.0, 0.0);
        let c = if self.fullbright { WHITE } else { (d.light)(to_tile(at)) };
        let item = (d.item)(self.item);
        let item = ItemDraw { scale: item.scale * size, light: [c.r, c.g, c.b, c.a], ..item };
        let mut all = Vec::new();
        let place = at - d.screen;
        item_icon(&item, [place.x, place.y], 32.0, false, d.sheet, &mut all);
        out.extend(all.into_iter().map(|s| Drawn::Sprite(s, 0, 1)));
    }
}

/// What a draw gives: a sprite with the dye it wears (0: none) and the direction of who wears it, or a strip of lightning.
pub enum Drawn {
    Sprite(Sprite, i32, i32),
    Strip(storm::Strip),
}

/// What the draws read.
pub struct Look<'a> {
    pub screen: Vec2,
    pub size: Vec2,
    pub sheet: &'a dyn Fn(&str) -> Option<(TextureId, (i32, i32))>,
    pub light: &'a dyn Fn((i32, i32)) -> Color,
    pub item: &'a dyn Fn(i32) -> ItemDraw,
    pub who: &'a [Who],
    /// `Main.TileFrameSeed`.
    pub seed: u64,
}

impl Look<'_> {
    fn who(&self, i: i32) -> Who {
        usize::try_from(i).ok().and_then(|i| self.who.get(i)).copied().unwrap_or_default()
    }
}

fn sprite(texture: TextureId, r: Rect, at: Vec2, c: Color, rot: f32, origin: Vec2, scale: Vec2) -> Sprite {
    Sprite {
        texture,
        src: [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
        dst: [at.x, at.y, r.width as f32 * scale.x, r.height as f32 * scale.y],
        color: [c.r, c.g, c.b, c.a].map(|v| f32::from(v) / 255.0),
        corners: None,
        rot,
        origin: [origin.x, origin.y],
        flip_x: false,
        flip_y: false,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None,
        dye_image: None,
        clip: None,
        sampler: trs_render::SpriteSampler::Point,
    }
}

/// A sound of an effect, by its name in `SoundID`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub name: &'static str,
    pub at: Vec2,
    pub pitch: f32,
    pub volume: f32,
}

/// What the effects read and write: the tick's world, the dust and gore, and the new particles.
pub struct Cx<'a, W: World> {
    pub dusts: &'a mut DustPool,
    pub gores: &'a mut GorePool,
    pub denv: &'a DustEnv,
    pub genv: &'a GoreEnv,
    pub w: &'a mut W,
    pub rng: &'a mut UnifiedRandom,
    pub who: &'a [Who],
    pub projs: &'a [Proj],
    pub water_style: i32,
    /// How many flies there are (`_natureFlies`, `_poolFlies`).
    pub flies: i32,
    pub behind: Vec<Particle>,
    pub over: Vec<Particle>,
    pub sounds: Vec<Sound>,
    /// `SceneState.outsideWeatherEffectIntensity`: 1 under the open sky.
    pub outside: f32,
    /// Where lightning of a storm struck: the screen shakes that way, so hard, and the sky flashes.
    pub strikes: Vec<(Vec2, Vec2, f32)>,
}

impl<W: World> Cx<'_, W> {
    pub fn d(&mut self, i: usize) -> &mut Dust {
        &mut self.dusts.dust[i]
    }
    pub fn g(&mut self, i: usize) -> &mut Gore {
        &mut self.gores.gore[i]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn dust(&mut self, position: Vec2, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, color: Color, scale: f32) -> usize {
        new_dust(self.dusts, self.denv, self.w, self.rng, Spawn { width, height, speed_x, speed_y, alpha, color, scale, ..Spawn::at(position, kind) })
    }
    pub fn dust_perfect(&mut self, position: Vec2, kind: i32, velocity: Option<Vec2>, alpha: i32, color: Color, scale: f32) -> usize {
        let i = self.dust(position, 0, 0, kind, 0.0, 0.0, alpha, color, scale);
        self.d(i).position = position;
        if let Some(v) = velocity {
            self.d(i).velocity = v;
        }
        i
    }
    pub fn clone_dust(&mut self, i: usize) -> usize {
        crate::dust::clone_dust(self.dusts, self.denv, self.w, self.rng, i)
    }
    /// `Dust.HackFrame`: it looks like a dust of another kind.
    pub fn hack_frame(&mut self, i: usize, kind: i32) {
        let (mut x, mut y, mut left) = (10 * kind, 10 * self.rng.next_max(3), kind);
        while left >= 100 {
            left -= 100;
            x -= 1000;
            y += 30;
        }
        let d = self.d(i);
        (d.frame.x, d.frame.y) = (x, y);
    }
    pub fn gore(&mut self, at: Vec2, velocity: Vec2, kind: i32, scale: f32) -> usize {
        new_gore(self.gores, self.genv, self.w, self.rng, at, velocity, kind, scale)
    }
    pub fn gore_perfect(&mut self, at: Vec2, velocity: Vec2, kind: i32, scale: f32) -> usize {
        new_gore_perfect(self.gores, self.genv, self.w, self.rng, at, velocity, kind, scale)
    }
    pub fn player(&self, i: i32) -> Who {
        usize::try_from(i).ok().and_then(|i| self.who.get(i)).copied().unwrap_or_default()
    }
    pub fn light(&mut self, at: Vec2, rgb: [f32; 3]) {
        self.w.add_light((at.x / 16.0) as i32, (at.y / 16.0) as i32, rgb[0], rgb[1], rgb[2]);
    }

    /// `Next()`: any number that is not negative.
    pub fn any(&mut self) -> i32 {
        self.rng.next()
    }
    pub fn next(&mut self, max: i32) -> i32 {
        self.rng.next_max(max)
    }
    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        self.rng.next_range(min, max)
    }
    pub fn float(&mut self) -> f32 {
        self.rng.next_float()
    }
    pub fn dir(&mut self) -> f32 {
        self.rng.next_float_direction()
    }
    fn unit(&mut self) -> Vec2 {
        to_vec(PI * 2.0 * self.float())
    }
    pub fn circular(&mut self, x: f32, y: f32) -> Vec2 {
        circular(self.rng, x, y)
    }
    pub fn circular_edge(&mut self, x: f32, y: f32) -> Vec2 {
        self.unit() * Vec2::new(x, y)
    }
    pub fn in_rect(&mut self, r: Rect) -> Vec2 {
        let x = r.x as f32 + self.float() * r.width as f32;
        Vec2::new(x, r.y as f32 + self.float() * r.height as f32)
    }
    /// `NextVector2Square` and `RandomVector2`.
    pub fn square(&mut self, min: f32, max: f32) -> Vec2 {
        let x = (max - min) * self.float() + min;
        Vec2::new(x, (max - min) * self.float() + min)
    }
    pub fn vector(&mut self, min: f32, max: f32) -> Vec2 {
        self.square(min, max)
    }
    pub fn rotated_random(&mut self, v: Vec2, max: f64) -> Vec2 {
        rotated_random(self.rng, v, max)
    }
}

pub fn circular(rng: &mut UnifiedRandom, x: f32, y: f32) -> Vec2 {
    let unit = to_vec(PI * 2.0 * rng.next_float());
    unit * Vec2::new(x, y) * rng.next_float()
}
pub fn rotated_random(rng: &mut UnifiedRandom, v: Vec2, max: f64) -> Vec2 {
    let a = rng.next_double() * max;
    rotated(v, a - rng.next_double() * max)
}
pub fn splat(v: f32) -> Vec2 {
    Vec2::new(v, v)
}
pub fn mul_f32(s: f32, v: Vec2) -> Vec2 {
    v * s
}
pub fn to_vec(angle: f32) -> Vec2 {
    let (s, c) = f64::from(angle).sin_cos();
    Vec2::new(c as f32, s as f32)
}
pub fn to_rot(v: Vec2) -> f32 {
    f64::from(v.y).atan2(f64::from(v.x)) as f32
}
pub fn rotated(v: Vec2, by: f64) -> Vec2 {
    let (s, c) = by.sin_cos();
    let (s, c) = (s as f32, c as f32);
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}
pub fn safe_normalize(v: Vec2, other: Vec2) -> Vec2 {
    if v == Vec2::ZERO || v.x.is_nan() || v.y.is_nan() {
        return other;
    }
    let mut n = v;
    n.normalize();
    n
}
pub fn lerp_v(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}
pub fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    lerp_colour(a, b, t)
}
/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
pub fn lerp_value(from: f32, to: f32, t: f32) -> f32 {
    crate::npc_draw::lerp_value(from, to, t, true)
}
/// `Utils.Remap`, clamped; a range of no width counts as reached (a division by zero in vanilla gives the same).
pub fn remap(v: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (d - c) * lerp_value(a, b, v)
}
pub fn centered(at: Vec2, size: Vec2) -> Rect {
    Rect { x: (at.x - size.x / 2.0) as i32, y: (at.y - size.y / 2.0) as i32, width: size.x as i32, height: size.y as i32 }
}
pub fn to_tile(at: Vec2) -> (i32, i32) {
    ((at.x as i32) >> 4, (at.y as i32) >> 4)
}
pub fn hsl(h: f32, s: f32, l: f32, a: u8) -> Color {
    let [r, g, b, _] = crate::npc_draw::hsl_to_rgb(h, s, l);
    Color::new(r, g, b, a)
}
pub fn rgba_f(r: f32, g: f32, b: f32, a: f32) -> Color {
    let [r, g, b, a] = crate::proj_draw_cases_a::color_f(r, g, b, a);
    Color::new(r, g, b, a)
}
/// `Color.PackedValue = v`.
pub fn unpack(v: i32) -> Color {
    let [r, g, b, a] = v.to_le_bytes();
    Color::new(r, g, b, a)
}
use crate::proj_draw_tables::proj_frames;

/// `MultiplyRGBA`.
fn tinted(a: Color, b: Color) -> Color {
    let m = |a: u8, b: u8| (i32::from(a) * i32::from(b) / 255) as u8;
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}
/// `Utils.MultiLerp`.
fn multi_lerp(t: f32, all: &[f32]) -> f32 {
    let step = 1.0 / (all.len() as f32 - 1.0);
    let (mut end, mut i) = (step, 0);
    while t / end > 1.0 && i < all.len() - 2 {
        end += step;
        i += 1;
    }
    all[i] + (all[i + 1] - all[i]) * ((t - step * i as f32) / step)
}
/// `Vector2.Hermite`.
fn hermite(a: Vec2, ta: Vec2, b: Vec2, tb: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    let axis = |a: f32, ta: f32, b: f32, tb: f32| match t {
        0.0 => a,
        1.0 => b,
        _ => (2.0 * a - 2.0 * b + tb + ta) * t3 + (3.0 * b - 3.0 * a - 2.0 * ta - tb) * t2 + ta * t + a,
    };
    Vec2::new(axis(a.x, ta.x, b.x, tb.x), axis(a.y, ta.y, b.y, tb.y))
}

/// `Main.ParticleSystem_World_BehindPlayers` and `_OverPlayers`.
#[derive(Default)]
pub struct Particles {
    pub behind: Vec<Particle>,
    pub over: Vec<Particle>,
    /// The places items fly to and for how many ticks a chest there opens for them; whoever draws the chests empties it.
    pub meals: Vec<(Vec2, i32)>,
}

impl Particles {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn len(&self) -> usize {
        self.behind.len() + self.over.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn flies(&self) -> i32 {
        self.over.iter().filter(|p| matches!(p.what, What::Critter(_))).count() as i32
    }
    /// The effect `kind` (`ParticleOrchestraType`) begins.
    pub fn spawn<W: World>(&mut self, cx: &mut Cx<W>, kind: i32, s: Settings) {
        cx.flies = self.flies();
        spawn::spawn(cx, kind, s);
        // `Chest.AskForChestToEatItem`.
        if let (24, Some(Particle { what: What::Item(m), time_to_live, .. })) = (kind, cx.over.last()) {
            self.meals.push((m.to, *time_to_live as i32 + 10));
        }
        self.take(cx);
    }
    fn take<W: World>(&mut self, cx: &mut Cx<W>) {
        self.behind.append(&mut cx.behind);
        self.over.append(&mut cx.over);
    }
    /// `ParticleRenderer.Update` of both, once a tick.
    pub fn update<W: World>(&mut self, cx: &mut Cx<W>) {
        for list in [&mut self.behind, &mut self.over] {
            list.retain(|p| !p.done);
            list.iter_mut().for_each(|p| p.update(cx));
        }
        self.take(cx);
    }
    pub fn draw(&mut self, over: bool, d: &Look, out: &mut Vec<Drawn>) {
        let list = if over { &mut self.over } else { &mut self.behind };
        list.iter_mut().filter(|p| !p.done).for_each(|p| p.draw(d, out));
    }
    /// `ParticleOrchestrator.RepelAt`.
    pub fn repel(&mut self, at: Vec2, radius: f32, w: &mut impl World, rng: &mut UnifiedRandom) {
        for p in self.behind.iter_mut().chain(&mut self.over) {
            match &mut p.what {
                What::Critter(c) => c.repel(at, radius, rng),
                What::Fish(f) => f.repel(at, radius, w, rng),
                _ => {}
            }
        }
    }
    /// `PingFakeFish` (1), `PushAwayFakeFish` (2) and `MagnetFakeFish` (3): the bobber `p` has `item` on its hook.
    pub fn fish(&mut self, call: i32, p: Proj, item: i32, can_hit: &dyn Fn(Vec2, Vec2) -> bool, rng: &mut UnifiedRandom) {
        let mut all: Vec<&mut critters::Fish> = self.behind.iter_mut().filter_map(|q| if let What::Fish(f) = &mut q.what { Some(&mut **f) } else { None }).collect();
        all.sort_by(|a, b| (a.position - p.center).length().total_cmp(&(b.position - p.center).length()));
        match call {
            1 => all.iter_mut().for_each(|f| f.ping(p, item, can_hit)),
            2 => all.iter_mut().for_each(|f| f.push_away(p, item, can_hit, rng)),
            _ => {
                if !all.iter_mut().any(|f| f.magnetize(p, Some(item), can_hit, rng)) {
                    all.iter_mut().any(|f| f.magnetize(p, None, can_hit, rng));
                }
            }
        }
    }
}
