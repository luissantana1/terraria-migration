//! Plan 69 (7f5): the stars, the sun and the moon. Vanilla's `Star.cs` (`SpawnStars`, `Fall`, `Update`, `UpdateStars`,
//! `StarFall`) and `Main.cs` 64225-64553 (`DrawSunAndMoon`, `DrawStarsInBackground`, `DrawStar`).
//!
//! The stars' spawn uses vanilla's `FastRandom` (Guid-seeded in the game; the probe seeds it per state, and the client keeps
//! its own seed). Draw time calls no random function (checked by grep of Main.cs 64225-64553). Not here: `starGame` (the fallen-stars event), `drunkWorldGen`'s smiley moon, the shimmer
//! branches of the stars (shimmer is a client stand-in until 7f2 closes), and `LastCelestialBodyPosition` (read by other
//! code, not by these draws). Each of these asserts that it is off.

use crate::bg_draw::{BgDraw, Dst, Sheet, SkySheet};
use trs_world::draw::color_mul;
use trs_world::light::FastRandom;
use trs_world::rng::UnifiedRandom;

/// `Main.star` has 400 slots.
pub const STAR_COUNT: usize = 400;

/// `Main.SceneArea` (the area the sky draws in): `bgTopY`, `totalWidth`, `totalHeight`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SceneArea {
    pub bg_top_y: i32,
    pub total_width: i32,
    pub total_height: i32,
}

/// The sizes of the sky's textures (`Width()` and `Height()`), the inputs the origins and the moon's frames read.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SkySizes {
    pub sun: (i32, i32),
    pub sun2: (i32, i32),
    pub sun3: (i32, i32),
    pub extra280: (i32, i32),
    pub moon: [(i32, i32); 9],
    pub smiley: (i32, i32),
    pub pumpkin: (i32, i32),
    pub snow: (i32, i32),
    pub star: [(i32, i32); 4],
    /// `TextureAssets.Cloud[i]`, indexed by the cloud type.
    pub cloud: Vec<(i32, i32)>,
    /// The two pictures of the glow around the sun (`bg_horizon`).
    pub flares: [(i32, i32); 2],
}

/// Vanilla's `Star` fields.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Star {
    pub position: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub type_: i32,
    pub twinkle: f32,
    pub twinkle_speed: f32,
    pub rotation_speed: f32,
    pub falling: bool,
    pub hidden: bool,
    pub fall_speed: [f32; 2],
    pub fall_time: i32,
    pub velocity: [f32; 2],
    pub fade_in: f32,
}

/// `Main.star`, `Main.numStars`, `Star.dayCheck`, `Star.starFallCount`, `Star.starfallBoost`.
#[derive(Clone, Debug, PartialEq)]
pub struct StarState {
    pub stars: Vec<Star>,
    pub num_stars: i32,
    pub day_check: bool,
    pub star_fall_count: i32,
    pub starfall_boost: f32,
}

impl Default for StarState {
    fn default() -> Self {
        StarState { stars: vec![Star::default(); STAR_COUNT], num_stars: 0, day_check: false, star_fall_count: 0, starfall_boost: 1f32 }
    }
}

/// The game values `Star.UpdateStars` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarTick {
    pub day_time: bool,
    pub time: f64,
    pub game_menu: bool,
    pub generating_world: bool,
    pub secret_seed_active: bool,
    pub star_game: bool,
    pub day_rate: i32,
    pub max_world_view: [i32; 2],
}

/// `Star.SpawnStars(s)` (Star.cs). `s` is -1 for the world start (sets `numStars`), or the index of one star to respawn.
pub fn spawn_stars(st: &mut StarState, s: i32, rng: &mut FastRandom) {
    let num = rng.next_range(200, 400);
    let mut num2 = 0;
    let mut num3 = num;
    if s >= 0 {
        num2 = s;
        num3 = s + 1;
    }
    for i in num2..num3 {
        let iu = i as usize;
        st.stars[iu] = Star::default();
        if s >= 0 {
            st.stars[iu].fade_in = 1f32;
            let num4 = 10;
            let mut num5: i32 = -2000;
            for _ in 0..num4 {
                let num6 = rng.next_max(1921) as f32;
                let mut num7: i32 = 2000;
                for k in 0..st.num_stars {
                    let ku = k as usize;
                    if k != s && !st.stars[ku].hidden && !st.stars[ku].falling {
                        let num8 = (num6 - st.stars[ku].position[0]).abs() as i32;
                        if num8 < num7 {
                            num7 = num8;
                        }
                    }
                }
                if s == 0 || num7 > num5 {
                    num5 = num7;
                    st.stars[iu].position[0] = num6;
                }
            }
        } else {
            st.stars[iu].position[0] = rng.next_max(1921) as f32;
        }
        st.stars[iu].position[1] = rng.next_max(1201) as f32;
        st.stars[iu].rotation = rng.next_max(628) as f32 * 0.01f32;
        st.stars[iu].scale = rng.next_range(70, 130) as f32 * 0.006f32;
        st.stars[iu].type_ = rng.next_range(0, 4);
        st.stars[iu].twinkle = rng.next_range(60, 101) as f32 * 0.01f32;
        st.stars[iu].twinkle_speed = rng.next_range(30, 110) as f32 * 0.0001f32;
        let v = st.stars[iu].velocity;
        st.stars[iu].velocity = [v[0] * 0f32, v[1] * 0f32];
        if rng.next_max(2) == 0 {
            st.stars[iu].twinkle_speed *= -1f32;
        }
        st.stars[iu].rotation_speed = rng.next_range(5, 50) as f32 * 0.0001f32;
        if rng.next_max(2) == 0 {
            st.stars[iu].rotation_speed *= -1f32;
        }
        if rng.next_max(40) == 0 {
            st.stars[iu].scale *= 2f32;
            st.stars[iu].twinkle_speed /= 2f32;
            st.stars[iu].rotation_speed /= 2f32;
        }
    }
    if s == -1 {
        st.num_stars = num;
    }
}

impl Star {
    /// `Star.Fall` (Star.cs): a falling star with `Main.rand` speeds, unless the secret seed forbids it.
    pub fn fall(&mut self, rng: &mut UnifiedRandom, secret_seed_active: bool, star_game: bool) {
        if !secret_seed_active || star_game {
            self.fall_time = 0;
            self.falling = true;
            self.fall_speed[1] = rng.next_range(700, 1001) as f32 * 0.01f32;
            self.fall_speed[0] = rng.next_range(-400, 401) as f32 * 0.01f32;
        }
    }

    /// `Star.Update` (Star.cs): the twinkle, the rotation and the fade-in, or the fall of a falling star.
    pub fn update(&mut self, day_rate: i32, star_game: bool, max_world_view: [i32; 2]) {
        let _ = max_world_view;
        if self.falling && !self.hidden {
            self.fall_time += day_rate;
            let k = (day_rate + 99) as f32;
            self.position[0] += self.fall_speed[0] * k / 100f32;
            self.position[1] += self.fall_speed[1] * k / 100f32;
            if self.position[1] > 1500f32 {
                self.hidden = true;
            }
            let len = (self.position[0] * self.position[0] + self.position[1] * self.position[1]).sqrt();
            if star_game && len > 99999f32 {
                self.hidden = true;
            }
            self.twinkle += self.twinkle_speed * 3f32;
            if self.twinkle > 1f32 {
                self.twinkle = 1f32;
                self.twinkle_speed *= -1f32;
            } else if (self.twinkle as f64) < 0.6 {
                self.twinkle = 0.6f32;
                self.twinkle_speed *= -1f32;
            }
            self.rotation += 0.5f32;
            if (self.rotation as f64) > 6.28 {
                self.rotation -= 6.28f32;
            }
            if self.rotation < 0f32 {
                self.rotation += 6.28f32;
            }
            return;
        }
        if self.fade_in > 0f32 {
            let mut num = 6.172_839_5e-5f32 * (day_rate as f32);
            num *= 10f32;
            self.fade_in -= num;
            if self.fade_in < 0f32 {
                self.fade_in = 0f32;
            }
        }
        self.twinkle += self.twinkle_speed;
        if self.twinkle > 1f32 {
            self.twinkle = 1f32;
            self.twinkle_speed *= -1f32;
        } else if (self.twinkle as f64) < 0.6 {
            self.twinkle = 0.6f32;
            self.twinkle_speed *= -1f32;
        }
        self.rotation += self.rotation_speed;
        if (self.rotation as f64) > 6.28 {
            self.rotation -= 6.28f32;
        }
        if self.rotation < 0f32 {
            self.rotation += 6.28f32;
        }
    }
}

/// `Star.StarFall` (Star.cs): counts a fall and starts the visible star nearest to `position_x`.
pub fn star_fall(st: &mut StarState, position_x: f32, right_world: f32, rng: &mut UnifiedRandom, secret_seed_active: bool, star_game: bool, max_world_view_x: i32) {
    st.star_fall_count += 1;
    let mut num: i32 = -1;
    let mut num2: f32 = -1f32;
    let num3 = position_x / right_world * (max_world_view_x as f32);
    for i in 0..st.num_stars as usize {
        if !st.stars[i].hidden && !st.stars[i].falling {
            let num4 = (st.stars[i].position[0] - num3).abs();
            if num2 == -1f32 || num4 < num2 {
                num = i as i32;
                num2 = num4;
            }
        }
    }
    if num >= 0 {
        st.stars[num as usize].fall(rng, secret_seed_active, star_game);
    }
}

/// `Star.NightSetup` (Star.cs): the night's starfall boost, from `Main.rand`.
pub fn night_setup(st: &mut StarState, rng: &mut UnifiedRandom, tenth_anniversary_world: bool) {
    st.starfall_boost = 1f32;
    let mut max_value = 10;
    let mut max_value2 = 3;
    if tenth_anniversary_world {
        max_value = 5;
        max_value2 = 2;
    }
    if rng.next_max(max_value) == 0 {
        st.starfall_boost = rng.next_range(300, 501) as f32 * 0.01f32;
    } else if rng.next_max(max_value2) == 0 {
        st.starfall_boost = rng.next_range(100, 151) as f32 * 0.01f32;
    }
    st.star_fall_count = 0;
}

/// `Star.UpdateStars` (Star.cs): respawns hidden stars at the day's start, steps every star, and (only in the menu with the
/// secret seed) the stars' attraction. `spawn_rng` is the stream of the respawn (vanilla's Guid-seeded `FastRandom`).
pub fn update_stars(st: &mut StarState, env: &StarTick, spawn_rng: &mut FastRandom) {
    if !env.day_time {
        st.day_check = false;
    } else if !st.day_check && env.time >= 27000.0 {
        for i in 0..st.num_stars as usize {
            if st.stars[i].hidden {
                spawn_stars(st, i as i32, spawn_rng);
            }
        }
    }
    for j in 0..st.num_stars as usize {
        st.stars[j].update(env.day_rate, env.star_game, env.max_world_view);
    }
    if !env.game_menu || !env.generating_world || !env.secret_seed_active {
        return;
    }
    let n = st.num_stars as usize;
    for k in 0..n {
        if st.stars[k].falling || st.stars[k].hidden || !(st.stars[k].scale > 0f32) {
            continue;
        }
        for l in 0..n {
            let (sk, sl) = (st.stars[k], st.stars[l]);
            if k == l || sl.falling || sl.hidden || (sl.position[0] == sk.position[0] && sl.position[1] == sk.position[1]) {
                continue;
            }
            let vx = sl.position[0] - sk.position[0];
            let vy = sl.position[1] - sk.position[1];
            let num = vx * vx + vy * vy;
            let f = 0.005f32 * sl.scale;
            let (wx, wy) = (vx * f, vy * f);
            let kk = &mut st.stars[k];
            if num != 0f32 {
                if wx != 0f32 {
                    kk.velocity[0] += wx / num / kk.scale;
                }
                if wy != 0f32 {
                    kk.velocity[1] += wy / num / kk.scale;
                }
            }
            if !kk.velocity[0].is_finite() || !kk.velocity[1].is_finite() {
                kk.velocity = [0f32, 0f32];
                kk.position = [0f32, 0f32];
                kk.hidden = true;
            }
        }
        let max_x = env.max_world_view[0] as f32;
        let max_y = env.max_world_view[1] as f32;
        let kk = &mut st.stars[k];
        kk.position[0] += kk.velocity[0];
        kk.position[1] += kk.velocity[1];
        kk.rotation += kk.velocity[0] * 0.02f32;
        if kk.position[0] < 0f32 {
            kk.velocity[0] = kk.velocity[0].abs();
        }
        if kk.position[0] > max_x {
            kk.velocity[0] = -kk.velocity[0].abs();
        }
        if kk.position[1] < 0f32 {
            kk.velocity[1] = kk.velocity[1].abs();
        }
        if kk.position[1] > max_y {
            kk.velocity[1] = -kk.velocity[1].abs();
        }
    }
}

fn sprite_rot(sheet: Sheet, pos: [f32; 2], src: Option<[i32; 4]>, color: [u8; 4], rot: f32, origin: [f32; 2], scale: f32) -> BgDraw {
    BgDraw { sheet, dst: Dst::Pos(pos), src, color, rot, origin, scale: [scale, scale], fx: 0, depth: 0.0, corners: None }
}

/// C#'s `(byte)` of a float: the value truncates to an int and the int's low byte is kept (a negative value wraps).
fn cs_byte(f: f32) -> u8 {
    (f as i32) as u8
}

/// The inputs of `DrawSunAndMoon` the port reads from the game.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyEnv<'a> {
    pub time: f64,
    pub day_time: bool,
    pub moon_type: i32,
    pub moon_phase: i32,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub eclipse: bool,
    /// `!gameMenu && player[myPlayer].head == 12`.
    pub head12: bool,
    pub game_menu: bool,
    pub remix_world: bool,
    pub remix_world_gen: bool,
    pub star_game: bool,
    pub cloud_alpha: f32,
    pub atmo: f32,
    /// `SetBackColor`'s sun and moon colours, packed as RGBA.
    pub sun_color: [u8; 4],
    pub moon_color: [u8; 4],
    /// `tempMushroomInfluence`.
    pub temp_mushroom_influence: f32,
    pub scene: SceneArea,
    pub sizes: &'a SkySizes,
    pub horizon: crate::bg_horizon::Horizon,
    pub mouse: Option<MenuMouse>,
}

/// The mouse over the title screen, where the sun and the moon can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MenuMouse {
    pub x: i32,
    pub y: i32,
    pub left: bool,
}

/// The sun and moon state the draw writes: `sunModY`, `moonModY`, `starsHit`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SkyState {
    pub sun_mod_y: i16,
    pub moon_mod_y: i16,
    pub stars_hit: i32,
    /// `LastCelestialBodyPosition * ScreenSize` (pixels) of the last sun or moon draw; zero before the first.
    pub celestial_px: [f32; 2],
    /// `alreadyGrabbingSunOrMoon`, and the time the dragged sun or moon stands for.
    pub grabbing: bool,
    pub grabbed_time: Option<f64>,
}

/// `Main.DrawSunAndMoon` (Main.cs 64225-64407), without the event branches (asserted off).
pub fn draw_sun_and_moon(st: &mut SkyState, env: &SkyEnv, out: &mut Vec<BgDraw>) {
    assert!(!env.star_game, "starGame is not ported (7f5)");
    let sizes = env.sizes;
    let num = env.moon_type.clamp(0, 8) as usize;
    let (moon_w, _) = sizes.moon[num];
    let (sun_w, sun_h) = sizes.sun;
    let num2 = env.scene.bg_top_y;
    let num3 = ((env.time / 54000.0) * ((env.scene.total_width as f32 + (sun_w * 2) as f32) as f64)) as i32 - sun_w;
    let mut num4: i32 = 0;
    let mut num5: f32 = 1f32;
    let rotation = ((env.time / 54000.0) as f32) * 2f32 - 7.3f32;
    let num6 = ((env.time / 32400.0) * ((env.scene.total_width as f32 + (moon_w * 2) as f32) as f64)) as i32 - moon_w;
    let mut num7: i32 = 0;
    let mut num8: f32 = 1f32;
    let num9 = ((env.time / 32400.0) as f32) * 2f32 - 7.3f32;
    if env.day_time {
        let num10 = (env.time / 54000.0 * 2.0 - 1.0).abs().powf(2.0);
        num4 = ((num2 as f64) + num10 * 250.0 + 180.0) as i32;
        num5 = (1.2 - num10 * 0.4) as f32;
    } else {
        let num11 = (env.time / 32400.0 * 2.0 - 1.0).abs().powf(2.0);
        num7 = ((num2 as f64) + num11 * 250.0 + 180.0) as i32;
        num8 = (1.2 - num11 * 0.4) as f32;
    }
    st.stars_hit = 0;
    if env.day_time {
        if (env.remix_world && !env.game_menu) || env.remix_world_gen {
            return;
        }
        num5 *= 1.1f32;
        let mut num12 = 1f32 - env.temp_mushroom_influence;
        num12 -= env.cloud_alpha * 1.5f32 * env.atmo;
        if num12 < 0f32 {
            num12 = 0f32;
        }
        let s = env.sun_color;
        let mut color = [cs_byte(255f32 * num12), cs_byte(s[1] as f32 * num12), cs_byte(s[2] as f32 * num12), cs_byte(255f32 * num12)];
        let mut color2 = [cs_byte(s[0] as f32 * num12), cs_byte(s[1] as f32 * num12), cs_byte(s[2] as f32 * num12), cs_byte(s[2] as f32 * num12)];
        if !env.eclipse {
            color = [255, 255, 255, 255];
        }
        let mut flag = false;
        let mut flag2 = false;
        let mut sheet = Sheet::Sky(SkySheet::Sun);
        let mut value = sizes.sun;
        if env.eclipse {
            sheet = Sheet::Sky(SkySheet::Sun3);
            value = sizes.sun3;
            flag = true;
        } else if !env.game_menu && env.head12 {
            sheet = Sheet::Sky(SkySheet::Sun2);
            value = sizes.sun2;
            flag2 = true;
            flag = true;
        }
        if flag {
            color2 = [cs_byte(s[0] as f32 * num12), cs_byte(s[1] as f32 * num12), cs_byte(s[2] as f32 * num12), cs_byte((s[2] as i32 - 60) as f32 * num12)];
        }
        let origin = [value.0 as f32 / 2f32, value.1 as f32 / 2f32];
        let vector = [num3 as f32, (num4 + st.sun_mod_y as i32) as f32];
        out.push(sprite_rot(sheet, vector, None, color, rotation, origin, num5));
        out.push(sprite_rot(sheet, vector, None, color2, rotation, origin, num5));
        crate::bg_horizon::draw_sun_glow(&env.horizon, vector, sizes.flares, out);
        if flag2 {
            let color3 = [color[0], color[1], color[2], 100];
            out.push(sprite_rot(Sheet::Sky(SkySheet::Extra280), vector, None, color3, rotation, origin, num5));
        }
    }
    if !env.day_time {
        let mut num13 = 1f32 - env.cloud_alpha * 1.5f32 * env.atmo;
        if num13 < 0f32 {
            num13 = 0f32;
        }
        let mc = color_mul(env.moon_color, num13);
        let position = [num6 as f32, (num7 + st.moon_mod_y as i32) as f32];
        if env.pumpkin_moon {
            let pw = sizes.pumpkin.0;
            out.push(sprite_rot(
                Sheet::Sky(SkySheet::MoonPumpkin),
                position,
                Some([0, pw * env.moon_phase, pw, pw]),
                mc,
                num9,
                [(pw / 2) as f32, (pw / 2) as f32],
                num8,
            ));
        } else if env.snow_moon {
            let sw = sizes.snow.0;
            out.push(sprite_rot(
                Sheet::Sky(SkySheet::MoonSnow),
                position,
                Some([0, sw * env.moon_phase, sw, sw]),
                mc,
                num9,
                [(sw / 2) as f32, (sw / 2) as f32],
                num8,
            ));
        } else {
            out.push(sprite_rot(
                Sheet::Sky(SkySheet::Moon(num as i32)),
                position,
                Some([0, moon_w * env.moon_phase, moon_w, moon_w]),
                mc,
                num9,
                [(moon_w / 2) as f32, (moon_w / 2) as f32],
                num8,
            ));
        }
    }
    let hit = if env.day_time {
        let half = |v: i32| v as f64 * 0.5 * num5 as f64;
        [(num3 as f64 - half(sun_w)) as i32, (num4 as f64 - half(sun_h) + st.sun_mod_y as f64) as i32, (sun_w as f32 * num5) as i32]
    } else {
        let half = moon_w as f64 * 0.5 * num8 as f64;
        [(num6 as f64 - half) as i32, (num7 as f64 - half + st.moon_mod_y as f64) as i32, (moon_w as f32 * num8) as i32]
    };
    st.sun_mod_y = ((st.sun_mod_y as f64) * 0.999) as i16;
    st.moon_mod_y = ((st.moon_mod_y as f64) * 0.999) as i16;
    st.grabbed_time = None;
    if let Some(m) = env.mouse {
        let over = (hit[0]..hit[0] + hit[2]).contains(&m.x) && (hit[1]..hit[1] + hit[2]).contains(&m.y);
        st.grabbing = m.left && (over || st.grabbing);
        if st.grabbing {
            let (length, w) = if env.day_time { (54000.0, sun_w) } else { (32400.0, moon_w) };
            let time = length * ((m.x + w) as f32 / (env.scene.total_width as f32 + (w * 2) as f32)) as f64;
            if env.day_time {
                st.sun_mod_y = (m.y - num4) as i16;
            } else {
                st.moon_mod_y = (m.y - num7) as i16;
            }
            st.grabbed_time = Some(time.min(length - 10.0).max(10.0));
        }
    }
    // Main.cs 64404 (after the decay at 64361): `LastCelestialBodyPosition` in pixels, before the division by ScreenSize.
    // Not set on the remix early return above (vanilla returns before it too).
    st.celestial_px = if env.day_time { [num3 as f32, (num4 + st.sun_mod_y as i32) as f32] } else { [num6 as f32, (num7 + st.moon_mod_y as i32) as f32] };
}

/// `Main.LastCelestialBodyPosition`: the pixel position times 1 / `ScreenSize` (Main.cs 64405), as the cloud and sky shaders read
/// it after `* ScreenSize` (`NextHorizonRenderer.GetCelestialBodyPosition`).
pub fn last_celestial_body_position(st: &SkyState, screen: [f32; 2]) -> [f32; 2] {
    [st.celestial_px[0] / screen[0], st.celestial_px[1] / screen[1]]
}

/// The inputs of `DrawStarsInBackground` the port reads from the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarDraw {
    /// `ColorOfTheSkies` (after `SetBackColor`), packed RGBA.
    pub sky: [u8; 4],
    pub cloud_alpha: f32,
    pub atmo: f32,
    pub remix_world: bool,
    pub graveyard_visual_intensity: f32,
    pub world_surface: f64,
    /// `artificial`: the stars before the black that shimmer puts over the background, which come as the others go.
    pub artificial: bool,
    /// `shimmerAlpha`: the stars change their colours in the shimmer.
    pub shimmer_alpha: f32,
    pub scene: SceneArea,
    /// `TextureAssets.Star[i]` width and height.
    pub star_sizes: [(i32, i32); 4],
}

/// `Main.DrawStarsInBackground` (Main.cs 64408): every star, unless the sky is too bright for them.
pub fn draw_stars_in_background(st: &mut StarState, env: &StarDraw, out: &mut Vec<BgDraw>) {
    let mut num = 1f32;
    if env.graveyard_visual_intensity > 0f32 {
        let num2 = 1f32 - env.graveyard_visual_intensity * 1.4f32;
        if num2 <= 0f32 {
            return;
        }
        num *= num2;
    }
    let mut sky = env.sky;
    if env.shimmer_alpha > 0f32 {
        sky = color_mul(sky, 1f32 - env.shimmer_alpha);
    }
    let bright = 255f32 * (1f32 - env.cloud_alpha * env.atmo) - (sky[0] as f32) - 25f32 <= 0f32;
    if env.remix_world || !bright {
        for i in 0..st.num_stars as usize {
            draw_star(&mut st.stars[i], i, env, sky, num, out);
        }
    }
}

/// `Main.DrawStar` (Main.cs 64438). A falling star's trail draws, and its fade-in is cleared.
fn draw_star(s: &mut Star, i: usize, env: &StarDraw, bg: [u8; 4], star_opacity: f32, out: &mut Vec<BgDraw>) {
    if s.hidden {
        return;
    }
    let num2 = 1f32 - s.fade_in;
    let mut num3 = ((255 - bg[0] as i32 - 100) as f32 * s.twinkle * num2) as i32;
    let num4 = ((255 - bg[1] as i32 - 100) as f32 * s.twinkle * num2) as i32;
    let num5 = ((255 - bg[2] as i32 - 100) as f32 * s.twinkle * num2) as i32;
    num3 = (num3 + num5 + num4) / 3;
    if num3 <= 0 {
        return;
    }
    num3 = ((num3 as f64) * 1.4) as i32;
    if num3 > 255 {
        num3 = 255;
    }
    let v = num3 as u8;
    let mut color = color_mul([v, v, v, 0], star_opacity);
    let k = env.shimmer_alpha;
    if k > 0f32 {
        // One colour of each star twinkles more than the others.
        let c = [1, 2, 0][i % 3];
        let to = ((color[c] as f32) * s.twinkle * s.twinkle) as u8;
        color[c] = (color[c] as f32 + (to as f32 - color[c] as f32) * k) as u8;
        color = color_mul(color, if env.artificial { k } else { 1f32 - k });
    }
    let vx = s.position[0] / 1920f32;
    let vy = s.position[1] / 1200f32;
    let mut num6 = env.scene.bg_top_y;
    if env.world_surface <= 30.0 {
        num6 = 0;
    }
    let tw = env.scene.total_width as f32;
    let th = env.scene.total_height as f32;
    let mut p = [vx * tw + 0f32, vy * th + num6 as f32];
    if !s.falling {
        if p[0] < 0f32 {
            p[0] += tw;
        }
        if p[0] > tw {
            p[0] -= tw;
        }
        if p[1] < 0f32 {
            p[1] += th;
        }
        if p[1] > th {
            p[1] -= th;
        }
    }
    let (sw, sh) = env.star_sizes[s.type_ as usize];
    let origin = [sw as f32 / 2f32, sh as f32 / 2f32];
    let sheet = Sheet::Sky(SkySheet::Star(s.type_));
    if s.falling {
        s.fade_in = 0f32;
        let mut num7 = s.fall_time;
        let num8 = 30f32;
        if (num7 as f32) > num8 {
            num7 = num8 as i32;
        }
        for j in 1..num7 {
            let jf = j as f32;
            let vec3 = [s.fall_speed[0] * jf * 0.4f32, s.fall_speed[1] * jf * 0.4f32];
            let num9 = s.scale * (1f32 - jf * 1f32 / num8);
            let color2 = color_mul(color, 1f32 - jf * 1f32 / num8);
            out.push(sprite_rot(sheet, [p[0] - vec3[0], p[1] - vec3[1]], None, color2, s.rotation, origin, num9 * s.twinkle));
        }
    }
    out.push(sprite_rot(sheet, p, None, color, s.rotation, origin, s.scale * s.twinkle));
}

/// The sky's per-tick inputs (the values `DoUpdate`, `DrawBG` and `DrawSunAndMoon` read at the tick).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyIn {
    /// The surface gate of DoUpdate and DrawSky: `screenPosition.Y < worldSurface * 16 + 16`.
    pub gate_sky: bool,
    /// `DrawSunAndMoon`'s own gate: `screenPosition.Y / 16 < worldSurface + 2`.
    pub gate_sun: bool,
    pub day_time: bool,
    pub time: f64,
    pub moon_type: i32,
    pub moon_phase: i32,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub eclipse: bool,
    pub head12: bool,
    pub cloud_alpha: f32,
    pub atmo: f32,
    /// `Main.windSpeedCurrent`.
    pub wind: f32,
    /// `Main.player[myPlayer].velocity.X`.
    pub player_velocity_x: f32,
    pub cloud_bg_active: f32,
    pub num_clouds: i32,
    /// `NPC.downedBoss1..3`.
    pub downed: [bool; 3],
    pub hard_mode: bool,
    pub crimson: bool,
    pub dont_starve_world: bool,
    pub tenth_anniversary_world: bool,
    /// `GraveyardVisualIntensity`.
    pub graveyard: f32,
    pub world_surface: f64,
    /// `Main.MaxWorldViewSize`.
    pub max_world_view: [i32; 2],
    /// `ColorOfTheSkies` (after SetBackColor), `sunColor` and `moonColor` (SetBackColor's outputs).
    pub sky_color: [u8; 4],
    pub sun_color: [u8; 4],
    pub moon_color: [u8; 4],
    pub remix_world: bool,
    pub shimmer_alpha: f32,
    /// `Main.dayRate`.
    pub day_rate: i32,
    pub scene: SceneArea,
    /// `tempMushroomInfluence` (the sweep: 0).
    pub temp_mushroom_influence: f32,
    pub game_menu: bool,
    pub horizon: crate::bg_horizon::Horizon,
    pub mouse: Option<MenuMouse>,
}

/// The stars, clouds and sun/moon state a world carries across ticks, with the streams that move them.
pub struct SkyRun {
    pub stars: StarState,
    pub clouds: Vec<crate::bg_cloud::Cloud>,
    pub cloud_rng: UnifiedRandom,
    pub star_rng: FastRandom,
    pub sky: SkyState,
    /// `Main.resetClouds`: DrawBG resets the clouds once (the first DrawBG of a world, or of a sweep state).
    pub reset_pending: bool,
}

/// The sky's draws of one tick: the stars (DrawStarsInBackground) and the sun and moon (DrawSunAndMoon), each as the
/// sprites vanilla draws, in vanilla's order. A call that is not made gives no sprites.
#[derive(Default)]
pub struct SkyDraws {
    pub stars: Vec<BgDraw>,
    pub sun: Vec<BgDraw>,
    pub stars_called: bool,
    pub sun_called: bool,
    /// The stars before the shimmer's black.
    pub shimmer: Vec<BgDraw>,
}

impl SkyRun {
    /// The sweep's seeds (the probe's `ProbeSkyStateSeed`, state `sn`).
    pub fn for_sweep_state(sn: i32) -> SkyRun {
        let seed = 20261209u64 + sn as u64;
        let mut stars = StarState::default();
        spawn_stars(&mut stars, -1, &mut FastRandom::new(seed));
        SkyRun {
            stars,
            clouds: vec![crate::bg_cloud::Cloud::default(); crate::bg_cloud::CLOUD_COUNT],
            cloud_rng: UnifiedRandom::new(20261209 + sn),
            star_rng: FastRandom::new(seed ^ 0xA5A5_A5A5),
            sky: SkyState { sun_mod_y: (sn % 11 - 5) as i16, moon_mod_y: (sn % 13 - 6) as i16, stars_hit: 0, ..SkyState::default() },
            reset_pending: true,
        }
    }

    /// A world's own stream: the star spawn seed and the cloud stream seed (the client's; see VALIDATION_RULES.md).
    pub fn for_world(star_seed: u64, cloud_seed: i32) -> SkyRun {
        let mut stars = StarState::default();
        spawn_stars(&mut stars, -1, &mut FastRandom::new(star_seed));
        SkyRun {
            stars,
            clouds: vec![crate::bg_cloud::Cloud::default(); crate::bg_cloud::CLOUD_COUNT],
            cloud_rng: UnifiedRandom::new(cloud_seed),
            star_rng: FastRandom::new(star_seed ^ 0xA5A5_A5A5),
            sky: SkyState { sun_mod_y: 0, moon_mod_y: 0, stars_hit: 0, ..SkyState::default() },
            reset_pending: true,
        }
    }

    fn cloud_env(inp: &SkyIn, alpha4: f32, sizes: &SkySizes) -> crate::bg_cloud::CloudEnv {
        crate::bg_cloud::CloudEnv {
            screen_width: inp.scene.total_width,
            screen_height: inp.scene.total_height,
            wind_speed_current: inp.wind,
            player_velocity_x: inp.player_velocity_x,
            game_menu: inp.game_menu,
            cloud_alpha: inp.cloud_alpha,
            cloud_bg_active: inp.cloud_bg_active,
            num_clouds: inp.num_clouds,
            downed_boss1: inp.downed[0],
            downed_boss2: inp.downed[1],
            downed_boss3: inp.downed[2],
            hard_mode: inp.hard_mode,
            crimson: inp.crimson,
            dont_starve_world: inp.dont_starve_world,
            tenth_anniversary_world: inp.tenth_anniversary_world,
            bg_alpha_front_layer4: alpha4,
            day_rate: inp.day_rate,
            server: false,
            sizes: sizes.cloud.clone(),
        }
    }

    /// DoUpdate: `Star.UpdateStars` then `Cloud.UpdateClouds`, when the surface gate holds (Main.cs 17444-17453).
    /// `alpha4` is `Main.bgAlphaFrontLayer[4]` as the previous DrawBackground left it.
    pub fn update(&mut self, inp: &SkyIn, alpha4: f32, sizes: &SkySizes) {
        if !inp.gate_sky {
            return;
        }
        let tick = StarTick {
            day_time: inp.day_time,
            time: inp.time,
            game_menu: inp.game_menu,
            generating_world: false,
            secret_seed_active: false,
            star_game: false,
            day_rate: inp.day_rate,
            max_world_view: inp.max_world_view,
        };
        update_stars(&mut self.stars, &tick, &mut self.star_rng);
        let env = Self::cloud_env(inp, alpha4, sizes);
        crate::bg_cloud::update_clouds(&mut self.clouds, &env, &mut self.cloud_rng);
    }

    /// DrawBG's first step: `resetClouds` (Main.cs 65367), once. The wind is the target there; the sweep's wind is 0.
    pub fn begin_draw_bg(&mut self, inp: &SkyIn, alpha4: f32, sizes: &SkySizes) {
        if self.reset_pending {
            let env = Self::cloud_env(inp, alpha4, sizes);
            // The client learns `numClouds` from the first snapshot (the world's value): a reset before it would add no clouds, and the
            // update then grows them from Alpha 0 over a thousand ticks. Wait for the world's number (a world with none stays pending).
            if env.num_clouds <= 0 {
                return;
            }
            crate::bg_cloud::reset_clouds(&mut self.clouds, &env, &mut self.cloud_rng);
            self.reset_pending = false;
        }
    }

    /// `DrawStarsInBackground` (at the surface gate) and `DrawSunAndMoon` (at the surface gate and its own gate).
    /// The sun's and the moon's modY and starsHit are carried in `self.sky`.
    pub fn draw(&mut self, inp: &SkyIn, sizes: &SkySizes) -> SkyDraws {
        let mut out = SkyDraws::default();
        let sdraw = StarDraw {
            sky: inp.sky_color,
            cloud_alpha: inp.cloud_alpha,
            atmo: inp.atmo,
            remix_world: inp.remix_world,
            graveyard_visual_intensity: inp.graveyard,
            world_surface: inp.world_surface,
            artificial: true,
            shimmer_alpha: inp.shimmer_alpha,
            scene: inp.scene,
            star_sizes: sizes.star,
        };
        if inp.shimmer_alpha > 0f32 {
            draw_stars_in_background(&mut self.stars, &sdraw, &mut out.shimmer);
        }
        if !inp.gate_sky || inp.shimmer_alpha == 1f32 {
            return out;
        }
        draw_stars_in_background(&mut self.stars, &StarDraw { artificial: false, ..sdraw }, &mut out.stars);
        out.stars_called = true;
        if inp.gate_sun {
            let env = SkyEnv {
                time: inp.time,
                day_time: inp.day_time,
                moon_type: inp.moon_type,
                moon_phase: inp.moon_phase,
                pumpkin_moon: inp.pumpkin_moon,
                snow_moon: inp.snow_moon,
                eclipse: inp.eclipse,
                head12: inp.head12,
                game_menu: inp.game_menu,
                remix_world: inp.remix_world,
                remix_world_gen: false,
                star_game: false,
                cloud_alpha: inp.cloud_alpha,
                atmo: inp.atmo,
                sun_color: inp.sun_color,
                moon_color: inp.moon_color,
                temp_mushroom_influence: inp.temp_mushroom_influence,
                scene: inp.scene,
                sizes,
                horizon: inp.horizon,
                mouse: inp.mouse,
            };
            draw_sun_and_moon(&mut self.sky, &env, &mut out.sun);
            out.sun_called = true;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon (time 27000, day): the draw list holds the sun's two sprites (the sun at 114 px, its colour white-ish).
    #[test]
    fn noon_draw_list_contains_the_sun() {
        let mut sizes = SkySizes::default();
        sizes.sun = (114, 114);
        sizes.star = [(12, 12); 4];
        let inp = SkyIn {
            shimmer_alpha: 0.0,
            gate_sky: true,
            gate_sun: true,
            day_time: true,
            time: 27000.0,
            moon_type: 0,
            moon_phase: 0,
            pumpkin_moon: false,
            snow_moon: false,
            eclipse: false,
            head12: false,
            cloud_alpha: 0.0,
            atmo: 0.0,
            wind: 0.0,
            player_velocity_x: 0.0,
            cloud_bg_active: 0.0,
            num_clouds: 60,
            downed: [false; 3],
            hard_mode: false,
            crimson: false,
            dont_starve_world: false,
            tenth_anniversary_world: false,
            graveyard: 0.0,
            world_surface: 150.0,
            max_world_view: [1920, 1200],
            sky_color: [90, 120, 200, 255],
            sun_color: [255, 255, 255, 255],
            moon_color: [255, 255, 255, 255],
            remix_world: false,
            day_rate: 1,
            scene: SceneArea { bg_top_y: -30, total_width: 960, total_height: 540 },
            temp_mushroom_influence: 0.0,
            game_menu: false,
            horizon: Default::default(),
            mouse: None,
        };
        let mut run = SkyRun::for_world(1, 1);
        let out = run.draw(&inp, &sizes);
        assert!(out.sun_called, "DrawSunAndMoon is called at noon");
        assert!(out.sun.len() >= 2, "the sun draws two sprites, got {}", out.sun.len());
        assert!(out.sun.iter().all(|d| matches!(d.sheet, Sheet::Sky(SkySheet::Sun))), "the sprites are the sun sheet");
    }
}
