//! Plan 69 (7f7a): `Terraria.GameContent.Skies.AmbientSky` (pristine `AmbientSky.cs`, 1,538 lines), ported literally: the
//! entity kinds that `Spawn` creates (butterflies, lost kite, pegasus, vulture, pixie posse, birds, seagulls, gastropods,
//! slime balloons, hell bats, bats, wyvern, airship, air balloons, the eye kinds, meteors), their `Update`, `UpdateVelocity`,
//! `GetColor` and `Draw` overrides, the group `CreateGroup`s, and the sky's own `Update`, `Draw`, `Spawn`.
//!
//! Not here: `BoneSerpentSkyEntity` (its class is never created by `Spawn`: nothing spawns it). The draw runs through
//! `CommonDraw` (the `Draw` of `SpriteBatch`, recorded as `Sheet::Ambient`). The entity constructors draw from the
//! `FastRandom` the spawn packet's seed gives (`Spawn`), never from `Main.rand`: the sky has no draw-time random.
//! The slot list is `SlotVector<SkyEntity>(500)` in vanilla; its iteration order is an open point until the probe read-out
//! (plan 69, "7f7a status"); here a removed slot is reused by the next `add` (lowest free index first).

use crate::bg_draw::{BgDraw, Dst, Sheet};
use crate::sky_registry::{CustomSky, SkyRegistry, SkyWorld};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use trs_world::light::FastRandom;

/// `SkyEntityType` (pristine `GameContent/Ambience/SkyEntityType.cs`), in vanilla's enum order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyEntityType {
    BirdsV = 0,
    Wyvern,
    Airship,
    AirBalloon,
    Eyeball,
    Meteor,
    BoneSerpent,
    Bats,
    Butterflies,
    LostKite,
    Vulture,
    PixiePosse,
    Seagulls,
    SlimeBalloons,
    Gastropods,
    Pegasus,
    EaterOfSouls,
    Crimera,
    Hellbats,
}

/// The entity classes (every `FadingSkyEntity` subclass that `Spawn` creates, one kind per class).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Butterflies,
    LostKite,
    Pegasus,
    Vulture,
    PixiePosse,
    BirdsPack,
    Seagull,
    Gastropod,
    SlimeBalloon,
    HellBat,
    Bat,
    Wyvern,
    Airship,
    AirBalloon,
    Eoc,
    Crimera,
    Eos,
    Meteor,
}

/// `SpriteFrame` (pristine `DataStructures/SpriteFrame.cs`): the padding is 2, and it is 1 px less in a one-column or
/// one-row direction only when that direction has more than one cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cols: u8,
    pub rows: u8,
    pub cur_col: u8,
    pub cur_row: u8,
}

impl Frame {
    pub fn new(cols: u8, rows: u8) -> Frame {
        Frame { cols, rows, cur_col: 0, cur_row: 0 }
    }

    /// `GetSourceRectangle(texture)`.
    pub fn source(&self, tw: i32, th: i32) -> [i32; 4] {
        let num = tw / i32::from(self.cols);
        let num2 = th / i32::from(self.rows);
        [
            i32::from(self.cur_col) * num,
            i32::from(self.cur_row) * num2,
            num - if self.cols != 1 { 2 } else { 0 },
            num2 - if self.rows != 1 { 2 } else { 0 },
        ]
    }
}

/// One entity (`SkyEntity` and its `FadingSkyEntity` fields, plus the group and kind fields).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyEntity {
    pub kind: Kind,
    pub pos: [f32; 2],
    pub tex: &'static str,
    pub frame: Frame,
    pub depth: f32,
    /// `SpriteEffects`: 0 none, 1 horizontal flip.
    pub fx: i32,
    pub active: bool,
    pub rotation: f32,
    pub life_time: i32,
    pub vel: [f32; 2],
    pub framing: i32,
    pub t_spawn: i32,
    pub opacity: f32,
    pub bright: f32,
    pub final_mul: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub frame_offset: i32,
    /// Group members: `_magnetAccelerations`, `_magnetPointTarget`, `_positionVsMagnet`, `_velocityVsMagnet`.
    pub mag_acc: [f32; 2],
    pub mag_target: [f32; 2],
    pub pos_vs_mag: [f32; 2],
    pub vel_vs_mag: [f32; 2],
    /// `EOCSkyEntity`: `_state` (1 zigzag, 2 chasing the player), `_direction`, `_waviness`.
    pub eoc_state: i32,
    pub eoc_dir: i32,
    pub waviness: f32,
    /// `PixiePosseSkyEntity.pixieType`.
    pub pixie_type: i32,
}

/// `VirtualCamera(player)`: `Position = Center - Size * 0.5`, `Size = (maxScreenW, maxScreenH)`, `Center = player.Center`.
#[derive(Clone, Copy, Debug)]
struct Cam {
    center: [f32; 2],
    pos: [f32; 2],
    size: [f32; 2],
}

fn cam_of(w: &SkyWorld, player: usize) -> Cam {
    let center = w.players[player].center;
    let size = w.max_screen;
    let half = [size[0] * 0.5, size[1] * 0.5];
    Cam { center, pos: [center[0] - half[0], center[1] - half[1]], size }
}

// Vector2 helpers, in the float order of XNA's Vector2 operators.
fn v_add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn v_sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn v_mul(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] * b[0], a[1] * b[1]]
}
fn v_scale(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}
fn v_length(a: [f32; 2]) -> f32 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}
fn v_clamp(a: [f32; 2], lo: f32, hi: f32) -> [f32; 2] {
    [a[0].clamp(lo, hi), a[1].clamp(lo, hi)]
}
/// `Velocity.ToRotation()`: `(float)Math.Atan2(y, x)`.
fn to_rotation(v: [f32; 2]) -> f32 {
    (v[1] as f64).atan2(v[0] as f64) as f32
}
/// `f.ToRotationVector2()`: `((float)Math.Cos(f), (float)Math.Sin(f))`.
pub(crate) fn to_rotation_vector2(f: f32) -> [f32; 2] {
    [(f as f64).cos() as f32, (f as f64).sin() as f32]
}
/// `Math.Sign(float)` as an int.
fn sign(f: f32) -> i32 {
    if f > 0.0 {
        1
    } else if f < 0.0 {
        -1
    } else {
        0
    }
}
/// `Utils.GetLerpValue(from, to, t, clamped)` (Utils.cs 315).
pub fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

fn fx_of(flip: bool) -> i32 {
    if flip { 1 } else { 0 }
}

/// `Effects = (!(Main.WindForVisuals > 0f)) ? FlipHorizontally : None`.
fn wind_flip(w: &SkyWorld) -> bool {
    !(w.wind_for_visuals > 0.0)
}

/// `position.X = cam.Position.X + cam.Size.X + 100` when flipped, else `cam.Position.X - 100` (the entity enters from the side
/// its effects face).
fn side_x(cam: &Cam, fx: i32) -> f32 {
    if fx == 1 { cam.pos[0] + cam.size[0] + 100.0 } else { cam.pos[0] - 100.0 }
}

fn blank(kind: Kind) -> SkyEntity {
    SkyEntity {
        kind,
        pos: [0.0; 2],
        tex: "",
        frame: Frame::new(1, 1),
        depth: 0.0,
        fx: 0,
        active: true,
        rotation: 0.0,
        life_time: 0,
        vel: [0.0; 2],
        framing: 1,
        t_spawn: -1,
        opacity: 0.0,
        bright: 0.0,
        final_mul: 1.0,
        fade_in: 0.1,
        fade_out: 0.9,
        frame_offset: 0,
        mag_acc: [0.0; 2],
        mag_target: [0.0; 2],
        pos_vs_mag: [0.0; 2],
        vel_vs_mag: [0.0; 2],
        eoc_state: 0,
        eoc_dir: 0,
        waviness: 0.0,
        pixie_type: 0,
    }
}

/// `Color.Lerp(a, b, amount)` (XNA): amount clamped to 0..1, each channel `(int)(a + (b - a) * amount)`.
pub(crate) fn color_lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| ((f32::from(x) + (f32::from(y) - f32::from(x)) * t) as i32).clamp(0, 255) as u8;
    [ch(a[0], b[0]), ch(a[1], b[1]), ch(a[2], b[2]), ch(a[3], b[3])]
}

/// `Color * float` (XNA): each channel `(int)((float)channel * scale)`, clamped.
pub(crate) fn color_mul(c: [u8; 4], s: f32) -> [u8; 4] {
    c.map(|v| ((f32::from(v) * s) as i32).clamp(0, 255) as u8)
}

impl SkyEntity {
    /// `SetPositionInWorldBasedOnScreenSpace(actual)`.
    fn set_pos_screen(&mut self, w: &SkyWorld, actual: [f32; 2]) {
        let vector = v_sub(actual, w.camera_center);
        self.pos = v_add(w.camera_center, v_scale(vector, self.depth / 3.0));
    }

    fn next_frame(&mut self) {
        self.frame.cur_row = ((i32::from(self.frame.cur_row) + 1) % i32::from(self.frame.rows)) as u8;
    }

    /// `Helper_GetOpacityWithAccountingForOceanWaterLine`.
    fn ocean_opacity(&self, w: &SkyWorld, sizes: &Sizes) -> f32 {
        let vector = v_sub(self.draw_pos_by_depth(w), w.camera_unscaled);
        let (tw, th) = sizes.get(self.tex);
        let num = self.frame.source(tw, th)[3] / 2;
        let t = vector[1] + num as f32;
        let y = w.ocean_line_y;
        let mut lerp = get_lerp_value(y - 10.0, y - 2.0, t, true);
        lerp *= w.ocean_opacity;
        1.0 - lerp
    }

    fn draw_pos_by_depth(&self, w: &SkyWorld) -> [f32; 2] {
        let k = [1.0 / self.depth, 0.9 / self.depth];
        v_add(v_mul(v_sub(self.pos, w.camera_center), k), w.camera_center)
    }

    /// `GetColor(backgroundColor)` for the entity's class (the default is `FadingSkyEntity`'s).
    fn color(&self, bg: [u8; 4], w: &SkyWorld, sizes: &Sizes) -> [u8; 4] {
        let f = &w.bg_alpha_front_layer;
        let base = |x: [u8; 4]| -> [u8; 4] {
            let c = color_lerp(x, WHITE, self.bright);
            let c = color_mul(c, self.opacity);
            let c = color_mul(c, self.final_mul);
            color_mul(c, self.ocean_opacity(w, sizes))
        };
        match self.kind {
            Kind::Gastropod => {
                // Color.Lerp(backgroundColor, Colors.AmbientNPCGastropodLight, BrightnessLerper) * Opacity * FinalOpacityMultiplier
                let c = color_lerp(bg, GASTROPOD_LIGHT, self.bright);
                color_mul(color_mul(c, self.opacity), self.final_mul)
            }
            Kind::HellBat => {
                // Color.Lerp(White, Gray, Depth / 15) * Opacity * Final * Helper_..BackgroundsOff()
                let c = color_lerp(WHITE, GRAY, self.depth / 15.0);
                let c = color_mul(c, self.opacity);
                let c = color_mul(c, self.final_mul);
                color_mul(c, if w.net_mode == 2 || w.background_enabled { 1.0 } else { 0.0 })
            }
            Kind::Bat => color_mul(base(bg), max_of(&[f[3], f[0], f[10], f[11], f[12]])),
            Kind::Pegasus => color_mul(base(bg), f[6]),
            Kind::Vulture => color_mul(base(bg), f[2].max(f[5].max(f[14]).max(f[13]))),
            Kind::Seagull => color_mul(base(bg), f[4]),
            Kind::Crimera => color_mul(base(bg), f[8]),
            Kind::Eos => color_mul(base(bg), f[1]),
            _ => base(bg),
        }
    }

    /// `Draw(spriteBatch, depthScale, minDepth, maxDepth)` of the entity's class, through `CommonDraw`.
    fn draw(&self, depth_scale: f32, min: f32, max: f32, w: &SkyWorld, sizes: &Sizes, out: &mut Vec<BgDraw>) {
        let ds = match self.kind {
            Kind::PixiePosse | Kind::Gastropod => depth_scale - 0.1,
            Kind::Seagull => depth_scale - 1.5,
            _ => depth_scale,
        };
        self.common_draw(ds, min, max, w, sizes, out);
    }

    fn common_draw(&self, depth_scale: f32, min: f32, max: f32, w: &SkyWorld, sizes: &Sizes, out: &mut Vec<BgDraw>) {
        if !(self.depth <= min) && !(self.depth > max) {
            let p = self.draw_pos_by_depth(w);
            let color = color_mul(self.color(w.color_of_the_skies, w, sizes), w.atmo);
            let (tw, th) = sizes.get(self.tex);
            let src = self.frame.source(tw, th);
            let origin = [src[2] as f32 / 2.0, src[3] as f32 / 2.0];
            let scale = depth_scale / self.depth;
            let dst = v_sub(p, w.camera_unscaled);
            out.push(BgDraw {
                sheet: Sheet::Ambient(self.tex),
                dst: Dst::Pos(dst),
                src: Some(src),
                color,
                rot: self.rotation,
                origin,
                scale: [scale, scale],
                fx: self.fx,
                depth: 0.0,
                corners: None,
            });
        }
    }

    fn movement_done(&mut self, fc: i32) -> bool {
        if self.t_spawn == -1 {
            self.t_spawn = fc;
        }
        if fc - self.t_spawn >= self.life_time {
            self.active = false;
            return true;
        }
        false
    }

    fn update_opacity(&mut self, fc: i32) {
        let num = fc - self.t_spawn;
        let life = self.life_time as f32;
        if num as f32 >= life * self.fade_out {
            self.opacity = get_lerp_value(life, life * self.fade_out, num as f32, true);
        } else {
            self.opacity = get_lerp_value(0.0, life * self.fade_in, num as f32, true);
        }
    }

    /// `StartFadingOut(currentFrameCount)`.
    fn start_fading_out(&mut self, cur: i32) {
        let num = ((self.life_time as f32) * self.fade_out) as i32;
        let num2 = cur - num;
        if num2 < self.t_spawn {
            self.t_spawn = num2;
        }
    }

    /// `FadingSkyEntity.Update(frameCount)`.
    fn base_update(&mut self, fc: i32, w: &SkyWorld) {
        if !self.movement_done(fc) {
            self.update_opacity(fc);
            if (fc + self.frame_offset) % self.framing == 0 {
                self.next_frame();
            }
            self.update_velocity(fc, w);
            self.pos = v_add(self.pos, self.vel);
        }
    }

    /// `Update(frameCount)` of the class (the overrides fade the entity out in the conditions the class names).
    fn update(&mut self, fc: i32, w: &SkyWorld) {
        let gone = w.raining || !w.day_time || w.eclipse;
        match self.kind {
            Kind::LostKite => {
                if w.storming {
                    self.framing = 4;
                }
                self.fx = fx_of(wind_flip(w));
                self.base_update(fc, w);
                if !w.day_time || w.eclipse {
                    self.start_fading_out(fc);
                }
            }
            Kind::Butterflies | Kind::Pegasus | Kind::Vulture | Kind::BirdsPack | Kind::Seagull | Kind::Bat | Kind::Airship | Kind::AirBalloon => {
                self.base_update(fc, w);
                if gone {
                    self.start_fading_out(fc);
                }
            }
            Kind::PixiePosse => {
                self.base_update(fc, w);
                let t = self.pixie_type;
                if (t == 1 && !w.day_time)
                    || (t == 2 && w.day_time)
                    || w.raining
                    || w.eclipse
                    || w.blood_moon
                    || w.pumpkin_moon
                    || w.snow_moon
                {
                    self.start_fading_out(fc);
                }
            }
            Kind::Gastropod => {
                self.base_update(fc, w);
                if w.raining || w.day_time || w.blood_moon || w.pumpkin_moon || w.snow_moon {
                    self.start_fading_out(fc);
                }
            }
            Kind::SlimeBalloon => {
                self.base_update(fc, w);
                if !w.happy_windy_day || w.raining || !w.day_time || w.eclipse {
                    self.start_fading_out(fc);
                }
            }
            Kind::HellBat | Kind::Wyvern | Kind::Eoc | Kind::Crimera | Kind::Eos | Kind::Meteor => self.base_update(fc, w),
        }
    }

    /// `UpdateVelocity(frameCount)` of the class.
    fn update_velocity(&mut self, fc: i32, w: &SkyWorld) {
        let wind = w.wind_for_visuals.abs();
        let dir = if self.fx != 1 { 1.0f32 } else { -1.0 };
        match self.kind {
            Kind::Butterflies => {
                let num = 0.1 + wind * 0.05;
                self.vel = [num * dir, 0.0];
            }
            Kind::LostKite => {
                let mut num = 1.2 + wind * 3.0;
                if w.storming {
                    num *= 1.5;
                }
                self.vel = [num * dir, 0.0];
            }
            Kind::Pegasus => {
                let num = 1.5 + wind * 0.6;
                self.vel = [num * dir, 0.0];
            }
            Kind::Vulture => {
                let num = 3.0 + wind * 0.8;
                self.vel = [num * dir, 0.0];
            }
            Kind::PixiePosse => {
                let num = 0.12 + wind * 0.08;
                self.vel = [num * dir, 0.0];
            }
            Kind::BirdsPack => {
                let num = 3.0 + wind * 0.8;
                self.vel = [num * dir, 0.0];
            }
            Kind::Seagull => {
                self.magnet_step();
                let x = 4.0 * dir;
                self.vel = v_add([x, 0.0], self.vel_vs_mag);
            }
            Kind::Gastropod => {
                self.magnet_step();
                let x = (1.5 + wind * 0.2) * dir;
                self.vel = v_add([x, 0.0], self.vel_vs_mag);
                self.rotation = self.vel[0] * 0.1;
            }
            Kind::SlimeBalloon => {
                self.magnet_step();
                let x = (1.0 + wind * 1.0) * dir;
                self.vel = v_add([x, -0.01], self.vel_vs_mag);
                self.rotation = self.vel[0] * 0.1;
            }
            Kind::HellBat | Kind::Bat => {
                self.magnet_step();
                let x = (3.0 + wind * 0.8) * dir;
                self.vel = v_add([x, 0.0], self.vel_vs_mag);
            }
            Kind::Wyvern => {
                let num = 3.0 + wind * 0.8;
                self.vel = [num * dir, 0.0];
            }
            Kind::Airship => {
                let num = 6.0 + wind * 1.6;
                self.vel = [num * dir, 0.0];
            }
            Kind::AirBalloon => {
                let x = w.wind_for_visuals * 4.0;
                let mut num = 3.0 + wind * 1.0;
                if (self.pos[1] as f64) < w.world_surface * 12.0 {
                    num *= 0.5;
                }
                if (self.pos[1] as f64) < w.world_surface * 8.0 {
                    num *= 0.5;
                }
                if (self.pos[1] as f64) < w.world_surface * 4.0 {
                    num *= 0.5;
                }
                self.vel = [x, 0.0 - num];
            }
            Kind::Eoc | Kind::Crimera | Kind::Eos => {
                match self.eoc_state {
                    1 => {
                        // ZigzagMove
                        self.vel = [(self.eoc_dir * 3) as f32, ((fc as f32 / 1200.0 * (PI * 2.0)) as f64).cos() as f32 * self.waviness];
                    }
                    2 => {
                        // ChasePlayerTop
                        let target = v_add(w.local().center, [0.0, -500.0]);
                        let vector = v_sub(target, self.pos);
                        if v_length(vector) >= 100.0 {
                            self.vel[0] += 0.1 * sign(vector[0]) as f32;
                            self.vel[1] += 0.1 * sign(vector[1]) as f32;
                            self.vel = v_clamp(self.vel, -18.0, 18.0);
                        }
                    }
                    _ => {}
                }
                self.rotation = to_rotation(self.vel);
            }
            Kind::Meteor => {}
        }
    }

    /// The group members' magnetization step (`UpdateVelocity`'s first three lines).
    fn magnet_step(&mut self) {
        let vector = v_mul(
            self.mag_acc,
            [sign(self.mag_target[0] - self.pos_vs_mag[0]) as f32, sign(self.mag_target[1] - self.pos_vs_mag[1]) as f32],
        );
        self.vel_vs_mag = v_add(self.vel_vs_mag, vector);
        self.pos_vs_mag = v_add(self.pos_vs_mag, self.vel_vs_mag);
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const GRAY: [u8; 4] = [128, 128, 128, 255];
const GASTROPOD_LIGHT: [u8; 4] = [102, 0, 63, 255];


fn max_of(v: &[f32]) -> f32 {
    v.iter().fold(f32::MIN, |a, &b| a.max(b))
}

/// The texture sizes the entities read (`Texture.Value.Width` and `Height`), by asset path. The caller fills them from the
/// game's sheets (the probe logs them as `[amb-size]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes(pub BTreeMap<&'static str, (i32, i32)>);

impl Sizes {
    pub(crate) fn get(&self, tex: &str) -> (i32, i32) {
        self.0.get(tex).copied().unwrap_or((0, 0))
    }
}

/// Spawn one entity into the list (the constructor's own random draws happen in the caller, in vanilla's order).
/// `new ButterfliesSkyEntity(player, random)`.
fn butterflies(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::Butterflies);
    e.fx = fx_of(wind_flip(w));
    e.pos[0] = side_x(cam, e.fx);
    e.pos[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 4000.0) + 4000.0;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    let num2 = r.next_max(2) + 1;
    e.tex = if num2 == 2 { "Images/Backgrounds/Ambience/ButterflySwarm2" } else { "Images/Backgrounds/Ambience/ButterflySwarm1" };
    e.frame = Frame::new(1, if num2 == 2 { 19 } else { 17 });
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.15;
    e.fade_out = 0.85;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 5;
    e
}


/// The `Y` span of the sky kinds that enter from the side: `worldSurface * 16 - 1600 - 2400` above `2400`.
fn sky_band(w: &SkyWorld) -> (f32, f32) {
    let span = (w.world_surface as f32) * 16.0 - 1600.0 - 2400.0;
    (2400.0, span)
}

/// Builds a side-entering entity of the band kinds (`Y` in the sky band), the common form of the Pegasus, Vulture, Birds,
/// Seagull, Wyvern and Airship constructors (their `Y` line, `Depth`, texture, frame, life and fades).
fn band_entity(kind: Kind, w: &SkyWorld, cam: &Cam, r: &mut FastRandom, tex: &'static str, rows: u8, life: (i32, i32), fade: (f32, f32), bright: f32, framing: i32) -> SkyEntity {
    let mut e = blank(kind);
    e.fx = fx_of(wind_flip(w));
    e.pos[0] = side_x(cam, e.fx);
    let (base, span) = sky_band(w);
    e.pos[1] = r.next_float() * span + base;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    e.tex = tex;
    e.frame = Frame::new(1, rows);
    e.life_time = r.next_range(life.0, life.1) * 60;
    e.fade_in = fade.0;
    e.fade_out = fade.1;
    e.bright = bright;
    e.final_mul = 1.0;
    e.framing = framing;
    e
}

/// `new LostKiteSkyEntity(player, random)`: the band constructor, then a random start row (`Next(42)` steps).
fn lost_kite(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = band_entity(Kind::LostKite, w, cam, r, "Images/Backgrounds/Ambience/LostKite", 42, (60, 121), (0.15, 0.85), 0.2, 6);
    let num2 = r.next_max(42);
    for _ in 0..num2 {
        e.next_frame();
    }
    e
}

/// `new PegasusSkyEntity(player, random)`.
fn pegasus(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    band_entity(Kind::Pegasus, w, cam, r, "Images/Backgrounds/Ambience/Pegasus", 11, (60, 121), (0.15, 0.85), 0.2, 5)
}

/// `new VultureSkyEntity(player, random)`.
fn vulture(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    band_entity(Kind::Vulture, w, cam, r, "Images/Backgrounds/Ambience/Vulture", 10, (60, 121), (0.15, 0.85), 0.2, 5)
}

/// `new BirdsPackSkyEntity(player, random)`.
fn birds(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    band_entity(Kind::BirdsPack, w, cam, r, "Images/Backgrounds/Ambience/BirdsVShape", 4, (60, 121), (0.15, 0.85), 0.2, 5)
}

/// `new WyvernSkyEntity(player, random)`.
fn wyvern(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    band_entity(Kind::Wyvern, w, cam, r, "Images/Backgrounds/Ambience/Wyvern", 5, (40, 71), (0.15, 0.85), 0.2, 4)
}

/// `new AirshipSkyEntity(player, random)`: the effects come first (`random.Next(2)`).
fn airship(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let fx = fx_of(r.next_max(2) != 0);
    let mut e = blank(Kind::Airship);
    e.fx = fx;
    e.pos[0] = side_x(cam, fx);
    let (base, span) = sky_band(w);
    e.pos[1] = r.next_float() * span + base;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    e.tex = "Images/Backgrounds/Ambience/FlyingShip";
    e.frame = Frame::new(1, 4);
    e.life_time = r.next_range(40, 71) * 60;
    e.fade_in = 0.05;
    e.fade_out = 0.95;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 4;
    e
}

/// `new PixiePosseSkyEntity(player, random)`: the sky band is `worldSurface * 16 - 4000` above `4000`; depth `2 + 3 * r`.
fn pixie(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::PixiePosse);
    e.fx = fx_of(wind_flip(w));
    e.pos[0] = side_x(cam, e.fx);
    e.pos[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 4000.0) + 4000.0;
    e.depth = r.next_float() * 3.0 + 2.0;
    e.set_pos_screen(w, e.pos);
    e.pixie_type = if w.day_time { 1 } else { 2 };
    e.tex = if e.pixie_type == 2 { "Images/Backgrounds/Ambience/PixiePosse2" } else { "Images/Backgrounds/Ambience/PixiePosse1" };
    e.frame = Frame::new(1, 25);
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.15;
    e.fade_out = 0.85;
    e.bright = 0.6;
    e.final_mul = 1.0;
    e.framing = 5;
    e
}

/// `new SeagullsGroupSkyEntity` member's constructor (the random draws of the member, in order: `Y`, `Depth`, the frame offset
/// and the start row).
fn seagull_member(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::Seagull);
    e.fx = fx_of(wind_flip(w));
    e.pos[0] = side_x(cam, e.fx);
    let (base, span) = sky_band(w);
    e.pos[1] = r.next_float() * span + base;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    e.tex = "Images/Backgrounds/Ambience/Seagull";
    e.frame = Frame::new(1, 9);
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.1;
    e.fade_out = 0.9;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 4;
    e.frame_offset = r.next_range(0, 9);
    let num2 = r.next_max(9);
    for _ in 0..num2 {
        e.next_frame();
    }
    e
}

/// `SeagullsGroupSkyEntity.CreateGroup`.
fn seagull_group(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> Vec<SkyEntity> {
    let mut list = Vec::new();
    let num = 100.0f32;
    let num2 = r.next_range(5, 9);
    let fx = fx_of(wind_flip(w));
    let mut vector = [side_x(cam, fx), 0.0];
    vector[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 1600.0 - 2400.0) + 2400.0;
    let num4 = r.next_float() * 2.0 + 1.0;
    let num5 = r.next_range(30, 61) * 60;
    let vector2 = [r.next_float() * 0.5 + 0.5, r.next_float() * 0.5 + 0.5];
    let target = v_scale([r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0], num);
    for _ in 0..num2 {
        // `new XSkyEntity(player, random)`: FastRandom is a struct, so the constructor draws from a copy and the
        // caller's stream does not advance (the group loop then draws from the same state; AmbientSky.cs).
        let mut copy = *r;
        let mut e = seagull_member(w, cam, &mut copy);
        e.depth = num4 + r.next_float() * 0.5;
        let off = v_scale([r.next_float() * 20.0 - 10.0, r.next_float() * 3.0], 50.0);
        e.pos = v_add(vector, off);
        e.fx = fx;
        let p = e.pos;
        e.set_pos_screen(w, p);
        e.life_time = num5 + r.next_range(0, 301);
        e.mag_acc = v_scale(v_scale(vector2, r.next_float() * 0.3 + 0.85), 0.05);
        e.mag_target = target;
        list.push(e);
    }
    list
}

/// `GastropodGroupSkyEntity` member's constructor (`Y`, `Depth`, the life; the frame is fixed).
fn gastropod_member(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let _ = cam;
    let mut e = blank(Kind::Gastropod);
    let (base, span) = (3200.0f32, (w.world_surface as f32) * 16.0 - 1600.0 - 3200.0);
    e.pos[1] = r.next_float() * span + base;
    e.depth = r.next_float() * 3.0 + 2.0;
    e.set_pos_screen(w, e.pos);
    e.tex = "Images/Backgrounds/Ambience/Gastropod";
    e.frame = Frame::new(1, 1);
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.1;
    e.fade_out = 0.9;
    e.bright = 0.75;
    e.final_mul = 1.0;
    e.framing = i32::MAX;
    e
}

/// `GastropodGroupSkyEntity.CreateGroup`.
fn gastropod_group(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> Vec<SkyEntity> {
    let mut list = Vec::new();
    let num2 = r.next_range(3, 8);
    let fx = fx_of(wind_flip(w));
    let mut vector = [side_x(cam, fx), 0.0];
    vector[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 1600.0 - 3200.0) + 3200.0;
    let num3 = r.next_float() * 3.0 + 2.0;
    let num4 = r.next_range(30, 61) * 60;
    let vector2 = [r.next_float() * 0.1 + 0.1, r.next_float() * 0.3 + 0.3];
    let target = v_scale([r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0], 120.0);
    for _ in 0..num2 {
        // `new XSkyEntity(player, random)`: FastRandom is a struct, so the constructor draws from a copy and the
        // caller's stream does not advance (the group loop then draws from the same state; AmbientSky.cs).
        let mut copy = *r;
        let mut e = gastropod_member(w, cam, &mut copy);
        e.depth = num3 + r.next_float() * 0.5;
        let off = v_scale([r.next_float() * 20.0 - 10.0, r.next_float() * 3.0], 60.0);
        e.pos = v_add(vector, off);
        e.fx = fx;
        let p = e.pos;
        e.set_pos_screen(w, p);
        e.life_time = num4 + r.next_range(0, 301);
        e.mag_acc = v_scale(v_scale(vector2, r.next_float() * 0.5), 0.05);
        e.mag_target = target;
        list.push(e);
    }
    list
}

/// `SlimeBalloonGroupSkyEntity` member's constructor (`Y`, `Depth`, the start row, the life).
fn slime_member(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let _ = cam;
    let mut e = blank(Kind::SlimeBalloon);
    e.pos[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 1600.0 - 4000.0) + 4000.0;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    e.tex = "Images/Backgrounds/Ambience/SlimeBalloons";
    e.frame = Frame::new(1, 7);
    e.frame.cur_row = r.next_max(7) as u8;
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.025;
    e.fade_out = 0.975;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = i32::MAX;
    e
}

/// `SlimeBalloonGroupSkyEntity.CreateGroup`.
fn slime_group(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> Vec<SkyEntity> {
    let mut list = Vec::new();
    let num2 = r.next_range(5, 10);
    let fx = fx_of(wind_flip(w));
    let mut vector = [side_x(cam, fx), 0.0];
    vector[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 1600.0 - 2400.0) + 2400.0;
    let num3 = r.next_float() * 3.0 + 3.0;
    let num4 = r.next_range(80, 121) * 60;
    let vector2 = [r.next_float() * 0.1 + 0.1, r.next_float() * 0.1 + 0.1];
    let target = v_scale([r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0], 150.0);
    for _ in 0..num2 {
        // `new XSkyEntity(player, random)`: FastRandom is a struct, so the constructor draws from a copy and the
        // caller's stream does not advance (the group loop then draws from the same state; AmbientSky.cs).
        let mut copy = *r;
        let mut e = slime_member(w, cam, &mut copy);
        e.depth = num3 + r.next_float() * 0.5;
        let off = v_scale([r.next_float() * 20.0 - 10.0, r.next_float() * 3.0], 80.0);
        e.pos = v_add(vector, off);
        e.fx = fx;
        let p = e.pos;
        e.set_pos_screen(w, p);
        e.life_time = num4 + r.next_range(0, 301);
        e.mag_acc = v_scale(v_scale(vector2, r.next_float() * 0.2), 0.05);
        e.mag_target = target;
        list.push(e);
    }
    list
}

/// `HellBatsGoupSkyEntity` member's constructor: `Y`, `Depth`, the texture (`HellBat1` or `2`), the life, the frame offset and
/// the start row.
fn hellbat_member(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let _ = cam;
    let mut e = blank(Kind::HellBat);
    e.pos[1] = r.next_float() * 400.0 + (w.underworld_layer * 16) as f32;
    e.depth = r.next_float() * 5.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    let t = r.next_range(1, 3);
    e.tex = if t == 1 { "Images/Backgrounds/Ambience/HellBat1" } else { "Images/Backgrounds/Ambience/HellBat2" };
    e.frame = Frame::new(1, 10);
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.1;
    e.fade_out = 0.9;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 4;
    e.frame_offset = r.next_range(0, 10);
    let num2 = r.next_max(10);
    for _ in 0..num2 {
        e.next_frame();
    }
    e
}

/// `HellBatsGoupSkyEntity.CreateGroup`.
fn hellbat_group(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> Vec<SkyEntity> {
    let mut list = Vec::new();
    let num2 = r.next_range(20, 40);
    let fx = fx_of(wind_flip(w));
    let mut vector = [side_x(cam, fx), 0.0];
    vector[1] = r.next_float() * 800.0 + (w.underworld_layer * 16) as f32;
    let num3 = r.next_float() * 5.0 + 3.0;
    let num4 = r.next_range(30, 61) * 60;
    let vector2 = [r.next_float() * 0.5 + 0.5, r.next_float() * 0.5 + 0.5];
    let target = v_scale([r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0], 100.0);
    for _ in 0..num2 {
        // `new XSkyEntity(player, random)`: FastRandom is a struct, so the constructor draws from a copy and the
        // caller's stream does not advance (the group loop then draws from the same state; AmbientSky.cs).
        let mut copy = *r;
        let mut e = hellbat_member(w, cam, &mut copy);
        e.depth = num3 + r.next_float() * 0.5;
        let off = v_scale([r.next_float() * 20.0 - 10.0, r.next_float() * 3.0], 50.0);
        e.pos = v_add(vector, off);
        e.fx = fx;
        let p = e.pos;
        e.set_pos_screen(w, p);
        e.life_time = num4 + r.next_range(0, 301);
        e.mag_acc = v_scale(v_scale(vector2, r.next_float() * 0.3 + 0.85), 0.05);
        e.mag_target = target;
        list.push(e);
    }
    list
}

/// `BatsGroupSkyEntity` member's constructor: `Y`, `Depth`, the texture (`Bat1`..`3`), the life, the frame offset and the row.
fn bat_member(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let _ = cam;
    let mut e = blank(Kind::Bat);
    let (base, span) = (2400.0f32, (w.world_surface as f32) * 16.0 - 1600.0 - 2400.0);
    e.pos[1] = r.next_float() * span + base;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.set_pos_screen(w, e.pos);
    let t = r.next_range(1, 4);
    e.tex = match t {
        1 => "Images/Backgrounds/Ambience/Bat1",
        2 => "Images/Backgrounds/Ambience/Bat2",
        _ => "Images/Backgrounds/Ambience/Bat3",
    };
    e.frame = Frame::new(1, 10);
    e.life_time = r.next_range(60, 121) * 60;
    e.fade_in = 0.1;
    e.fade_out = 0.9;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 4;
    e.frame_offset = r.next_range(0, 10);
    let num2 = r.next_max(10);
    for _ in 0..num2 {
        e.next_frame();
    }
    e
}

/// `BatsGroupSkyEntity.CreateGroup`.
fn bat_group(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> Vec<SkyEntity> {
    let mut list = Vec::new();
    let num2 = r.next_range(20, 40);
    let fx = fx_of(wind_flip(w));
    let mut vector = [side_x(cam, fx), 0.0];
    vector[1] = r.next_float() * ((w.world_surface as f32) * 16.0 - 1600.0 - 2400.0) + 2400.0;
    let num3 = r.next_float() * 3.0 + 3.0;
    let num4 = r.next_range(30, 61) * 60;
    let vector2 = [r.next_float() * 0.5 + 0.5, r.next_float() * 0.5 + 0.5];
    let target = v_scale([r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0], 100.0);
    for _ in 0..num2 {
        // `new XSkyEntity(player, random)`: FastRandom is a struct, so the constructor draws from a copy and the
        // caller's stream does not advance (the group loop then draws from the same state; AmbientSky.cs).
        let mut copy = *r;
        let mut e = bat_member(w, cam, &mut copy);
        e.depth = num3 + r.next_float() * 0.5;
        let off = v_scale([r.next_float() * 20.0 - 10.0, r.next_float() * 3.0], 50.0);
        e.pos = v_add(vector, off);
        e.fx = fx;
        let p = e.pos;
        e.set_pos_screen(w, p);
        e.life_time = num4 + r.next_range(0, 301);
        e.mag_acc = v_scale(v_scale(vector2, r.next_float() * 0.3 + 0.85), 0.05);
        e.mag_target = target;
        list.push(e);
    }
    list
}

/// `AirBalloonSkyEntity`: the effects, then the `X` from the player's tile column, `Y` from the surface, `Depth`, the texture
/// (`Large` or `Small`), the frame row, the life.
fn air_balloon(w: &SkyWorld, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::AirBalloon);
    let x = (w.local().center[0] / 16.0) as i32;
    e.fx = fx_of(r.next_max(2) != 0);
    e.pos[0] = (x as f32 + 100.0 * (r.next_float() * 2.0 - 1.0)) * 16.0;
    e.pos[1] = (w.world_surface as f32) * 16.0 - (r.next_range(50, 81) as f32) * 16.0;
    e.depth = r.next_float() * 3.0 + 3.0;
    e.tex = if r.next_max(2) == 0 { "Images/Backgrounds/Ambience/AirBalloons_Large" } else { "Images/Backgrounds/Ambience/AirBalloons_Small" };
    e.frame = Frame::new(1, 5);
    e.frame.cur_row = r.next_max(5) as u8;
    e.life_time = r.next_range(20, 51) * 60;
    e.fade_in = 0.05;
    e.fade_out = 0.95;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = i32::MAX;
    e
}

/// `EOCSkyEntity(player, random)`: depth, the zigzag or chase choice, the position.
fn eoc(w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::Eoc);
    e.tex = "Images/Backgrounds/Ambience/EOC";
    e.frame = Frame::new(1, 3);
    e.depth = r.next_float() * 3.0 + 4.5;
    if r.next_max(4) != 0 {
        let dir = if r.next_max(2) == 1 { 1 } else { -1 };
        // BeginZigZag
        e.eoc_state = 1;
        e.life_time = r.next_range(18, 31) * 60;
        e.eoc_dir = dir;
        e.waviness = r.next_float() * 1.0 + 1.0;
        e.pos[1] = cam.pos[1];
        e.pos[0] = if dir == 1 { cam.pos[0] - 100.0 } else { cam.pos[0] + cam.size[0] + 100.0 };
    } else {
        // BeginChasingPlayer
        e.eoc_state = 2;
        e.life_time = r.next_range(18, 31) * 60;
        let fx = r.next_float();
        let fy = r.next_float();
        e.pos = v_add(cam.pos, v_mul(cam.size, [fx, fy]));
    }
    e.set_pos_screen(w, e.pos);
    e.fade_in = 0.1;
    e.fade_out = 0.9;
    e.bright = 0.2;
    e.final_mul = 1.0;
    e.framing = 5;
    e
}

/// `CrimeraSkyEntity` and `EOSSkyEntity`: the base `EOCSkyEntity` draws, then the texture and frame by depth.
fn eoc_kind(kind: Kind, w: &SkyWorld, cam: &Cam, r: &mut FastRandom) -> SkyEntity {
    let mut e = eoc(w, cam, r);
    e.kind = kind;
    let mut num = 3;
    if e.depth <= 6.0 {
        num = 2;
    }
    if e.depth <= 5.0 {
        num = 1;
    }
    match kind {
        Kind::Crimera => {
            e.tex = match num {
                1 => "Images/Backgrounds/Ambience/Crimera1",
                2 => "Images/Backgrounds/Ambience/Crimera2",
                _ => "Images/Backgrounds/Ambience/Crimera3",
            };
            e.frame = Frame::new(1, 3);
        }
        _ => {
            e.tex = match num {
                1 => "Images/Backgrounds/Ambience/EOS1",
                2 => "Images/Backgrounds/Ambience/EOS2",
                _ => "Images/Backgrounds/Ambience/EOS3",
            };
            e.frame = Frame::new(1, 4);
        }
    }
    e
}

/// `MeteorSkyEntity(player, random)`: the effects, the depth, the direction (`MathF.PI / 4 + r * PI / 2`), the start position
/// (the player's centre with a random offset of 100, back along the velocity), the life (1200).
fn meteor(w: &SkyWorld, r: &mut FastRandom) -> SkyEntity {
    let mut e = blank(Kind::Meteor);
    e.fx = fx_of(r.next_max(2) != 0);
    e.depth = r.next_float() * 3.0 + 3.0;
    e.tex = "Images/Backgrounds/Ambience/Meteor";
    e.frame = Frame::new(1, 4);
    let vector = to_rotation_vector2(PI / 4.0 + r.next_float() * (PI / 2.0));
    let num = ((w.world_surface * 16.0 - 0.0) as f32) / vector[1];
    let num2 = 1200.0f32;
    let num3 = num / num2;
    e.vel = v_scale(vector, num3);
    let num4 = 100;
    let rx = r.next_range(-num4, num4 + 1) as f32;
    let ry = r.next_range(-num4, num4 + 1) as f32;
    let c = w.local().center;
    e.pos = v_sub(v_add(c, [rx, ry]), v_scale(v_scale(e.vel, num2), 0.5));
    e.life_time = num2 as i32;
    e.fade_in = 0.05;
    e.fade_out = 0.95;
    e.bright = 0.5;
    e.final_mul = 1.0;
    e.framing = 5;
    e.rotation = to_rotation(e.vel) + PI / 2.0;
    e
}

/// `AmbientSky` (`CustomSky`): the entity list (`SlotVector<SkyEntity>(500)`), the frame counter and the sky's own flag.
#[derive(Default)]
pub struct AmbientSky {
    active: bool,
    entities: Vec<Option<SkyEntity>>,
    frame_counter: i32,
    pub sizes: Sizes,
}

impl AmbientSky {
    pub fn new() -> Self {
        AmbientSky::default()
    }

    /// `_entities`, in slot order (the iteration order of vanilla's enumerator).
    pub fn entities(&self) -> impl Iterator<Item = &SkyEntity> {
        self.entities.iter().filter_map(|e| e.as_ref())
    }

    pub fn entity_count(&self) -> usize {
        self.entities.iter().filter(|e| e.is_some()).count()
    }

    pub fn frame_counter(&self) -> i32 {
        self.frame_counter
    }

    fn add(&mut self, e: SkyEntity) {
        match self.entities.iter().position(|s| s.is_none()) {
            Some(i) => self.entities[i] = Some(e),
            None => self.entities.push(Some(e)),
        }
    }

    /// `AnActiveSkyConflictsWithAmbience`: `MonolithMoonLord` active, or `MoonLord` active when it is not.
    fn conflicts(lookup: &dyn Fn(&str) -> bool) -> bool {
        if !lookup("MonolithMoonLord") { lookup("MoonLord") } else { true }
    }

    /// `AmbientSky.Update(gameTime)`.
    pub fn update(&mut self, w: &SkyWorld, lookup: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        self.frame_counter += 1;
        if w.net_mode != 2 && Self::conflicts(lookup) && self.active {
            self.active = false;
        }
        let fc = self.frame_counter;
        let mut i = 0;
        while i < self.entities.len() {
            if let Some(mut e) = self.entities[i].take() {
                e.update(fc, w);
                if !e.active {
                    // _entities.Remove(item.Id): the slot stays free.
                    if w.net_mode != 2 && self.entity_count() == 0 && self.active {
                        self.active = false;
                    }
                } else {
                    self.entities[i] = Some(e);
                }
            }
            i += 1;
        }
    }

    /// `AmbientSky.Draw(spriteBatch, minDepth, maxDepth)`.
    pub fn draw(&mut self, w: &SkyWorld, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if w.game_menu && w.net_mode == 0 && self.active {
            self.entities.clear();
            self.active = false;
        }
        for e in self.entities.iter().flatten() {
            e.draw(3.0, min, max, w, &self.sizes, out);
        }
    }

    /// `AmbientSky.Spawn(player, type, seed)`: the entities the type creates (in the order of `Spawn`'s switch), then the
    /// sky's own activation when no conflict holds and it is not active. Returns true when the caller must activate it on
    /// the registry (so it moves to the end of the active list, as vanilla's `SkyManager.Activate` does).
    pub fn spawn(&mut self, w: &SkyWorld, player: usize, ty: SkyEntityType, seed: i32, lookup: &dyn Fn(&str) -> bool) -> bool {
        let mut r = FastRandom::new(seed as i64 as u64);
        let cam = cam_of(w, player);
        match ty {
            SkyEntityType::AirBalloon => self.add(air_balloon(w, &mut r)),
            SkyEntityType::Airship => self.add(airship(w, &cam, &mut r)),
            SkyEntityType::BirdsV => self.add(birds(w, &cam, &mut r)),
            SkyEntityType::Eyeball => self.add(eoc(w, &cam, &mut r)),
            SkyEntityType::Meteor => self.add(meteor(w, &mut r)),
            SkyEntityType::Wyvern => self.add(wyvern(w, &cam, &mut r)),
            SkyEntityType::Bats => {
                for e in bat_group(w, &cam, &mut r) {
                    self.add(e);
                }
            }
            SkyEntityType::Butterflies => self.add(butterflies(w, &cam, &mut r)),
            SkyEntityType::LostKite => self.add(lost_kite(w, &cam, &mut r)),
            SkyEntityType::Vulture => self.add(vulture(w, &cam, &mut r)),
            SkyEntityType::PixiePosse => self.add(pixie(w, &cam, &mut r)),
            SkyEntityType::Seagulls => {
                for e in seagull_group(w, &cam, &mut r) {
                    self.add(e);
                }
            }
            SkyEntityType::SlimeBalloons => {
                for e in slime_group(w, &cam, &mut r) {
                    self.add(e);
                }
            }
            SkyEntityType::Gastropods => {
                for e in gastropod_group(w, &cam, &mut r) {
                    self.add(e);
                }
            }
            SkyEntityType::Pegasus => self.add(pegasus(w, &cam, &mut r)),
            SkyEntityType::EaterOfSouls => self.add(eoc_kind(Kind::Eos, w, &cam, &mut r)),
            SkyEntityType::Crimera => self.add(eoc_kind(Kind::Crimera, w, &cam, &mut r)),
            SkyEntityType::Hellbats => {
                for e in hellbat_group(w, &cam, &mut r) {
                    self.add(e);
                }
            }
            SkyEntityType::BoneSerpent => {}
        }
        if w.net_mode != 2 && !Self::conflicts(lookup) && !self.active {
            self.active = true;
            return true;
        }
        false
    }
}

impl CustomSky for AmbientSky {
    fn update(&mut self, w: &SkyWorld, lookup: &dyn Fn(&str) -> bool) {
        AmbientSky::update(self, w, lookup);
    }
    fn draw(&mut self, w: &SkyWorld, _lookup: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        AmbientSky::draw(self, w, min, max, out);
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        self.active = true;
    }
    fn deactivate(&mut self) {
        self.active = false;
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// `SkyManager.Instance.Activate` for the ambient sky's spawn: the sky's spawn, then the registry's activation when it
/// asks for one (the registry moves the sky to the end of its active list).
pub fn spawn_on_registry(reg: &mut SkyRegistry, name: &str, w: &SkyWorld, player: usize, ty: SkyEntityType, seed: i32) -> Result<(), crate::sky_registry::MissingEffect> {
    let snap = reg.snapshot_lookup();
    let lookup = |n: &str| snap.get(n);
    let need = match reg.get_as_mut::<AmbientSky>(name) {
        Some(a) => a.spawn(w, player, ty, seed, &lookup),
        None => return Err(crate::sky_registry::MissingEffect(name.to_string())),
    };
    if need {
        reg.activate(name, [0.0, 0.0])?;
    }
    Ok(())
}
