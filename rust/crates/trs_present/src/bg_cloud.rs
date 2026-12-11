//! Plan 69 (7f5): the clouds. Vanilla's `Cloud.cs` (the state: `resetClouds`, `addCloud`, `RollRareCloud`, `Update`,
//! `UpdateClouds`, `GetParallax`, `UpdateCloudParallax`) and the cloud draws of `Main.cs` 60983-61060 (`DrawClouds_Closest`,
//! `DrawClouds_Closer`, `DrawClouds_Distant`, which call `HorizonRenderer.DrawCloud`).
//!
//! The cloud stream is `Cloud.rand` (vanilla's private static `UnifiedRandom`), not `Main.rand`: the sweep seeds it per state
//! through the probe's reflection, and the client seeds its own. The draw record here is the arguments of
//! `HorizonRenderer.DrawCloud` (what `Main.cs` passes); the shader pass that draws them is 7g1.
//!
//! Inputs the functions read from the game (the [`CloudEnv`] fields): the screen size, the wind (`windSpeedCurrent`,
//! `windSpeedTarget`), the local player's horizontal velocity, `cloudAlpha`, `cloudBGActive`, `numClouds`, the bosses'
//! flags, `hardMode`, `WorldGen.crimson`, the world flags, `bgAlphaFrontLayer[4]` and `dayRate`. The texture sizes come from
//! [`CloudEnv::sizes`] (`TextureAssets.Cloud[i].Width()/Height()`).

use trs_world::rng::UnifiedRandom;

/// `Main.cloud` has 200 slots.
pub const CLOUD_COUNT: usize = 200;

/// Vanilla's `Cloud` fields (`position`, `scale`, `rotation`, `rSpeed`, `sSpeed`, `active`, `spriteDir`, `type`, `width`,
/// `height`, `Alpha`, `kill`). `sprite_dir` is `SpriteEffects` (0 none, 1 flip horizontally).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Cloud {
    pub position: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub r_speed: f32,
    pub s_speed: f32,
    pub active: bool,
    pub sprite_dir: i32,
    pub type_: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: f32,
    pub kill: bool,
}

/// The game's values the cloud code reads (see the module note).
#[derive(Clone, Debug, PartialEq)]
pub struct CloudEnv {
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.windSpeedCurrent` (for `resetClouds`, the caller passes the target as this value).
    pub wind_speed_current: f32,
    /// `Main.player[Main.myPlayer].velocity.X`.
    pub player_velocity_x: f32,
    pub game_menu: bool,
    pub cloud_alpha: f32,
    pub cloud_bg_active: f32,
    pub num_clouds: i32,
    /// `NPC.downedBoss1`, `downedBoss2`, `downedBoss3`, `Main.hardMode`, `WorldGen.crimson`.
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    pub hard_mode: bool,
    pub crimson: bool,
    /// `Main.dontStarveWorld`, `Main.tenthAnniversaryWorld`.
    pub dont_starve_world: bool,
    pub tenth_anniversary_world: bool,
    /// `Main.bgAlphaFrontLayer[4]`.
    pub bg_alpha_front_layer4: f32,
    /// `Main.dayRate`.
    pub day_rate: i32,
    /// `Main.netMode == 2` (the server keeps no clouds).
    pub server: bool,
    /// `TextureAssets.Cloud[i]` width and height, indexed by the cloud type.
    pub sizes: Vec<(i32, i32)>,
}

/// `Cloud.Sets.RareClouds_Normal` (CloudID.cs): 22 to 41.
const RARE_NORMAL: [i32; 20] = [22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41];
/// `Cloud.Sets.RareClouds_Celebration`: 22 to 36, then 41.
const RARE_CELEBRATION: [i32; 16] = [22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 41];

/// `TextureAssets.Cloud[t].Width()`; a type with no size (no install) is the client's 1x1 stand-in.
fn tex_w(env: &CloudEnv, t: i32) -> i32 {
    env.sizes.get(t as usize).map_or(1, |s| s.0)
}

/// `TextureAssets.Cloud[t].Height()` (1x1 when the size is missing, as [`tex_w`]).
fn tex_h(env: &CloudEnv, t: i32) -> i32 {
    env.sizes.get(t as usize).map_or(1, |s| s.1)
}

/// `Cloud.GetParallax` (Cloud.cs), with vanilla's float order.
pub fn parallax(scale: f32) -> f32 {
    let num: f32;
    let mut num2: f32;
    if scale < 1f32 {
        num = 0.07f32;
        num2 = scale + 0.15f32;
        num2 = (num2 + 1f32) / 2f32;
    } else if (scale as f64) <= 1.15 {
        num = 0.19f32;
        num2 = scale - 0.075f32;
    } else {
        num = 0.23f32;
        num2 = scale - 0.15f32 - 0.075f32;
    }
    num2 *= num2;
    num * num2
}

/// `Rectangle.Intersects` (XNA): the two rectangles overlap (touching edges do not count).
fn rect_intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

/// `Cloud.RollRareCloud` (Cloud.cs): a rare type, rejected until its boss or world condition holds.
fn roll_rare_cloud(env: &CloudEnv, rng: &mut UnifiedRandom) -> i32 {
    loop {
        let num = if !env.tenth_anniversary_world {
            RARE_NORMAL[rng.next_max(RARE_NORMAL.len() as i32) as usize]
        } else {
            RARE_CELEBRATION[rng.next_max(RARE_CELEBRATION.len() as i32) as usize]
        };
        let flag = match num {
            31 => env.downed_boss3,
            36 => env.downed_boss2 && env.crimson,
            25 | 26 => env.downed_boss1,
            30 | 35 | 41 => env.hard_mode,
            28 => rng.next_max(10) == 0,
            37..=40 => {
                if env.dont_starve_world {
                    true
                } else {
                    rng.next_max(10) == 0
                }
            }
            _ => true,
        };
        if flag {
            return num;
        }
    }
}

/// `Cloud.addCloud` (Cloud.cs): puts a new cloud in the first inactive slot (the stream order is vanilla's).
pub fn add_cloud(cl: &mut [Cloud], env: &CloudEnv, rng: &mut UnifiedRandom) {
    if env.server {
        return;
    }
    let mut num: i32 = -1;
    for (i, c) in cl.iter().enumerate().take(CLOUD_COUNT) {
        if !c.active {
            num = i as i32;
            break;
        }
    }
    if num < 0 {
        return;
    }
    let n = num as usize;
    cl[n].kill = false;
    cl[n].r_speed = 0f32;
    cl[n].s_speed = 0f32;
    cl[n].scale = rng.next_range(70, 131) as f32 * 0.01f32;
    cl[n].rotation = rng.next_range(-10, 11) as f32 * 0.01f32;
    // The width and height use the type the slot holds now (vanilla reads `type` before it is drawn again).
    cl[n].width = (tex_w(env, cl[n].type_) as f32 * cl[n].scale) as i32;
    cl[n].height = (tex_h(env, cl[n].type_) as f32 * cl[n].scale) as i32;
    cl[n].alpha = 0f32;
    cl[n].sprite_dir = 0;
    if rng.next_max(2) == 0 {
        cl[n].sprite_dir = 1;
    }
    let mut num2 = env.wind_speed_current;
    if !env.game_menu {
        num2 = env.wind_speed_current - env.player_velocity_x * 0.1f32;
    }
    let mut num3: i32 = 0;
    let mut num4: i32 = 0;
    if num2 > 0f32 {
        num3 -= 200;
    }
    if num2 < 0f32 {
        num4 += 200;
    }
    let num5: i32 = 300;
    let x = rng.next_range(num3 - num5, env.screen_width + num4 + num5) as f32;
    cl[n].alpha = 0f32;
    cl[n].position[1] = rng.next_range(((-(env.screen_height)) as f32 * 0.25f32) as i32, (env.screen_height as f32 * 0.15f32) as i32) as f32;
    if rng.next_max(3) == 0 {
        cl[n].position[1] -= rng.next_max((env.screen_height as f32 * 0.1f32) as i32) as f32;
    }
    cl[n].type_ = rng.next_max(4);
    let h = env.screen_height;
    if (env.cloud_alpha > 0f32 && rng.next_max(4) != 0) || (env.cloud_bg_active >= 1f32 && rng.next_max(2) == 0) {
        cl[n].type_ = rng.next_range(18, 22);
        if (cl[n].scale as f64) >= 1.15 {
            cl[n].position[1] -= 150f32;
        }
        if cl[n].scale >= 1f32 {
            cl[n].position[1] -= 150f32;
        }
    } else if env.cloud_bg_active <= 0f32
        && env.cloud_alpha == 0f32
        && cl[n].scale < 1f32
        && cl[n].position[1] < (-(h) as f32) * 0.15f32
        && (env.num_clouds as f64) <= 80.0
    {
        cl[n].type_ = rng.next_range(9, 14);
    } else if (((cl[n].scale as f64) < 1.15 && cl[n].position[1] < (-(h) as f32) * 0.3f32)
        || ((cl[n].scale as f64) < 0.85 && cl[n].position[1] < (h as f32) * 0.15f32))
        && ((env.num_clouds as f64) > 70.0 || env.cloud_bg_active >= 1f32)
    {
        cl[n].type_ = rng.next_range(4, 9);
    } else if cl[n].position[1] > (-(h) as f32) * 0.15f32 && rng.next_max(2) == 0 && (env.num_clouds as f64) > 20.0 {
        cl[n].type_ = rng.next_range(14, 18);
    }
    let rare_mod = if env.dont_starve_world || env.tenth_anniversary_world { 25 } else { 150 };
    if rng.next_max(rare_mod) == 0 {
        cl[n].type_ = roll_rare_cloud(env, rng);
    } else if env.tenth_anniversary_world && rng.next_max(3) == 0 {
        cl[n].type_ = roll_rare_cloud(env, rng);
    }
    if (cl[n].scale as f64) > 1.2 {
        cl[n].position[1] += 100f32;
    }
    if (cl[n].scale as f64) > 1.3 {
        cl[n].scale = 1.3f32;
    }
    if (cl[n].scale as f64) < 0.7 {
        cl[n].scale = 0.7f32;
    }
    cl[n].active = true;
    cl[n].position[0] = x;
    if cl[n].position[0] > (env.screen_width + 400) as f32 {
        cl[n].alpha = 1f32;
    }
    let tw = tex_w(env, cl[n].type_) as f32;
    if cl[n].position[0] + tw * cl[n].scale < -400f32 {
        cl[n].alpha = 1f32;
    }
    let c = cl[n];
    let rect = (c.position[0] as i32, c.position[1] as i32, c.width, c.height);
    for j in 0..CLOUD_COUNT {
        if n != j && cl[j].active {
            let other = (cl[j].position[0] as i32, cl[j].position[1] as i32, cl[j].width, cl[j].height);
            if rect_intersects(rect, other) {
                cl[n].active = false;
            }
        }
    }
}

/// `Cloud.Update` (Cloud.cs): one cloud's step (drift with the wind, fade, spin, the end of its life).
pub fn update(c: &mut Cloud, env: &CloudEnv, rng: &mut UnifiedRandom) {
    // `WorldGen.drunkWorldGenText && Main.gameMenu` (the title screen's clouds) is not ported: the sweep and the client are
    // in game, and the title screen is outside the background layer.
    if c.scale == 1f32 {
        c.scale -= 0.0001f32;
    }
    if (c.scale as f64) == 1.15 {
        c.scale -= 0.0001f32;
    }
    c.position[0] += env.wind_speed_current * 9f32 * parallax(c.scale) * (env.day_rate as f32);
    let num = 600f32;
    if env.bg_alpha_front_layer4 == 1f32 && c.position[1] > 200f32 {
        c.kill = true;
        c.alpha -= 0.005f32 * (env.day_rate as f32);
    }
    if !c.kill {
        if c.alpha < 1f32 {
            c.alpha += 0.001f32 * (env.day_rate as f32);
            if c.alpha > 1f32 {
                c.alpha = 1f32;
            }
        }
    } else {
        c.alpha -= 0.001f32 * (env.day_rate as f32);
        if c.alpha <= 0f32 {
            c.active = false;
        }
    }
    let tw = tex_w(env, c.type_) as f32;
    if c.position[0] + tw * c.scale < 0f32 - num || c.position[0] > (env.screen_width as f32) + num {
        c.active = false;
    }
    c.r_speed += (rng.next_range(-10, 11) as f32) * 2e-5f32;
    if (c.r_speed as f64) > 0.0002 {
        c.r_speed = 0.0002f32;
    }
    if (c.r_speed as f64) < -0.0002 {
        c.r_speed = -0.0002f32;
    }
    if (c.rotation as f64) > 0.02 {
        c.rotation = 0.02f32;
    }
    if (c.rotation as f64) < -0.02 {
        c.rotation = -0.02f32;
    }
    c.rotation += c.r_speed;
    c.width = (tex_w(env, c.type_) as f32 * c.scale) as i32;
    c.height = (tex_h(env, c.type_) as f32 * c.scale) as i32;
    if (9..=13).contains(&c.type_) && (env.cloud_alpha > 0f32 || env.cloud_bg_active >= 1f32) {
        c.kill = true;
    }
}

/// `Cloud.UpdateClouds` (Cloud.cs): steps the active clouds, keeps them sorted by scale (the swaps are vanilla's), and adds
/// or kills one cloud when the count is off `numClouds`.
pub fn update_clouds(cl: &mut [Cloud], env: &CloudEnv, rng: &mut UnifiedRandom) {
    if env.server {
        return;
    }
    let mut num: i32 = 0;
    for i in 0..CLOUD_COUNT {
        if cl[i].active {
            update(&mut cl[i], env, rng);
            if !cl[i].kill {
                num += 1;
            }
        }
    }
    for j in 0..CLOUD_COUNT {
        if cl[j].active {
            if j > 1 && (!cl[j - 1].active || (cl[j - 1].scale as f64) > (cl[j].scale as f64) + 0.02) {
                cl.swap(j - 1, j);
            }
            if j < 199 && (!cl[j].active || (cl[j + 1].scale as f64) < (cl[j].scale as f64) - 0.02) {
                cl.swap(j, j + 1);
            }
        }
    }
    if num < env.num_clouds {
        add_cloud(cl, env, rng);
    } else if num > env.num_clouds {
        let mut num2 = rng.next_max(num) as usize;
        let mut num3 = 0;
        while cl[num2].kill && num3 < 100 {
            num3 += 1;
            num2 = rng.next_max(num) as usize;
        }
        cl[num2].kill = true;
    }
}

/// `Cloud.resetClouds` (Cloud.cs, the non-dedicated branch): the wind is the target (the caller sets it), every cloud is
/// inactive, `numClouds` clouds are added and every slot's Alpha is 1.
pub fn reset_clouds(cl: &mut [Cloud], env: &CloudEnv, rng: &mut UnifiedRandom) {
    for c in cl.iter_mut().take(CLOUD_COUNT) {
        c.active = false;
    }
    for j in 0..env.num_clouds.max(0) as usize {
        add_cloud(cl, env, rng);
        cl[j].alpha = 1f32;
    }
    for c in cl.iter_mut().take(CLOUD_COUNT) {
        c.alpha = 1f32;
    }
}

/// `Cloud.UpdateCloudParallax` (Cloud.cs): moves the clouds by the camera's horizontal step. `last` is `lastCameraCenter.X`
/// (vanilla keeps the whole centre; only its X is read here).
pub fn update_cloud_parallax(cl: &mut [Cloud], camera_center_x: f32, last: &mut Option<f32>) {
    let mut num = 0f32;
    if let Some(l) = *last {
        num = camera_center_x - l;
    }
    *last = Some(camera_center_x);
    if num == 0f32 {
        return;
    }
    for c in cl.iter_mut().take(CLOUD_COUNT) {
        if c.active {
            c.position[0] -= num * parallax(c.scale);
        }
    }
}

/// One `HorizonRenderer.DrawCloud` call: the arguments vanilla's `DrawCloud` passes (the cloud as it is at the call).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudDraw {
    pub alpha: f32,
    pub cloud: Cloud,
    pub pass: i32,
    pub cy: f32,
    /// How many of the surface's draws come before this cloud (`draw_surface_bg` sets it: vanilla draws a pass's clouds at
    /// the pass's `CloudsEnd`, between the surface layers, plan 69 7g1 e).
    pub after: usize,
    /// The colour of the draw: `cloud_colour` of the sky colour, the atmosphere and the global alpha (set by `draw_surface_bg`).
    pub color: [u8; 4],
}

/// The colour of one cloud's draw (plan 69, 7g1 e): vanilla's `Cloud.cloudColor(ColorOfTheSkies)` (the scale times the cloud's
/// alpha, clamped to 1, scales each channel, truncated), then `OriginalColorsForCloud` (pass 1 scales R and G), then
/// `Main.atmo` when it is below 1, then the draw's colour times the global cloud alpha. XNA's `Color * float` truncates.
/// `BetterColorsForClouds` has no caller in `NextHorizonRenderer.DrawCloud`, so it is not part of the draw.
pub fn cloud_colour(sky: [u8; 4], cloud: &Cloud, pass: i32, atmo: f32, global_alpha: f32) -> [u8; 4] {
    let mut num = cloud.scale * cloud.alpha;
    if num > 1.0 {
        num = 1.0;
    }
    let mut c = [0u8; 4];
    for (out, &v) in c.iter_mut().zip(sky.iter()) {
        *out = ((f32::from(v) * num) as i32) as u8;
    }
    if pass == 1 {
        let n1 = cloud.scale * 0.8f32;
        let n2 = (cloud.scale + 1f32) / 2f32 * 0.9f32;
        c[0] = ((f32::from(c[0]) * n1) as i32) as u8;
        c[1] = ((f32::from(c[1]) * n2) as i32) as u8;
    }
    let scale = |v: u8, k: f32| ((f32::from(v) * k) as i32).clamp(0, 255) as u8;
    if atmo < 1.0 {
        c = c.map(|v| scale(v, atmo));
    }
    c.map(|v| scale(v, global_alpha))
}

impl CloudDraw {
    /// The canonical text the probe's cloud digest hashes (`DrawRecorder.FeedCloud`): every float as its bits.
    pub fn canonical(&self) -> String {
        let c = &self.cloud;
        format!(
            "alpha={:08x} pos={:08x},{:08x} scale={:08x} rot={:08x} A={:08x} type={} dir={} w={} h={} pass={} cY={:08x} color={},{},{},{}",
            self.alpha.to_bits(),
            c.position[0].to_bits(),
            c.position[1].to_bits(),
            c.scale.to_bits(),
            c.rotation.to_bits(),
            c.alpha.to_bits(),
            c.type_,
            c.sprite_dir,
            c.width,
            c.height,
            self.pass,
            self.cy.to_bits(),
            self.color[0],
            self.color[1],
            self.color[2],
            self.color[3]
        )
    }
}

/// The count and the FNV-1a 64 of the cloud draws (over each canonical text and a newline), as the probe's `[bg-sky-draw]`.
pub fn cloud_digest(draws: &[CloudDraw]) -> (usize, u64) {
    let mut h: u64 = 14695981039346656037;
    for d in draws {
        for b in d.canonical().bytes().chain(std::iter::once(b'\n')) {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
    }
    (draws.len(), h)
}

/// The screen gate of the cloud draws: `(double)screenPosition.Y < worldSurface * 16.0 + 16.0`.
pub fn surface_gate(screen_y: f32, world_surface: f64) -> bool {
    (screen_y as f64) < world_surface * 16.0 + 16.0
}

/// `DrawClouds_Closest` (Main.cs 60983): the clouds of scale 1.15 and up, pass 3.
pub fn draw_clouds_closest(cl: &[Cloud], alpha: f32, bg_top_y: f32, screen_y: f32, world_surface: f64, screen_height: i32, out: &mut Vec<CloudDraw>) {
    let num = bg_top_y * 1.01f32 - 150f32;
    if !surface_gate(screen_y, world_surface) {
        return;
    }
    for c in cl.iter().take(CLOUD_COUNT) {
        if c.active && c.scale >= 1.15f32 {
            let num2 = c.position[1] * ((screen_height as f32) / 600f32) - 100f32;
            out.push(CloudDraw { alpha, cloud: *c, pass: 3, cy: num2 + num, after: 0, color: [0; 4] });
        }
    }
}

/// `DrawClouds_Closer` (Main.cs 61003): the clouds from scale 1 to under 1.15, pass 2.
pub fn draw_clouds_closer(cl: &[Cloud], alpha: f32, bg_top_y: f32, screen_y: f32, world_surface: f64, screen_height: i32, out: &mut Vec<CloudDraw>) {
    let num = bg_top_y - 50f32;
    if !surface_gate(screen_y, world_surface) {
        return;
    }
    for c in cl.iter().take(CLOUD_COUNT) {
        if c.active && (c.scale as f64) < 1.15 && c.scale >= 1f32 {
            let num2 = c.position[1] * ((screen_height as f32) / 600f32);
            out.push(CloudDraw { alpha, cloud: *c, pass: 2, cy: num2 + num + 200f32, after: 0, color: [0; 4] });
        }
    }
}

/// `DrawClouds_Distant` (Main.cs 61023): the clouds under scale 1, pass 1. `draw_background` is the caller's `flag`.
#[allow(clippy::too_many_arguments)]
pub fn draw_clouds_distant(
    cl: &[Cloud],
    draw_background: bool,
    magic: f32,
    push: i32,
    sc_adj: f32,
    alpha: f32,
    screen_y: f32,
    world_surface: f64,
    out: &mut Vec<CloudDraw>,
) {
    if !draw_background {
        return;
    }
    let num = magic * 750f32 + 830f32 + sc_adj + (push as f32);
    if !surface_gate(screen_y, world_surface) {
        return;
    }
    for c in cl.iter().take(CLOUD_COUNT) {
        if c.active && c.scale < 1f32 {
            let y = c.position[1];
            out.push(CloudDraw { alpha, cloud: *c, pass: 1, cy: y + num, after: 0, color: [0; 4] });
        }
    }
}

// ---- L3 part 2 (plan 69, 7g4 "the real HorizonClouds"): the cloud pass's inputs and its quads ----

/// `HorizonHelper.GetCelestialBodyColors`: the sun's colour (a constant) and the moon's (the moon table times the phase's strength).
pub const SUN_COLOUR: [u8; 3] = [255, 246, 204];

/// `HorizonHelper.MoonColors`, by `Main.moonType`.
const MOON_COLOURS: [[u8; 3]; 9] = [[230, 235, 255], [250, 235, 160], [230, 255, 230], [160, 240, 255], [180, 255, 255], [230, 255, 230], [255, 180, 255], [255, 200, 180], [225, 180, 255]];

/// The sun and moon colours of `HorizonHelper.GetCelestialBodyColors` (`GetMoonColor`: pumpkin, snow and drunk overrides in
/// that order; `GetMoonStrength` = `Remap(|4 - moonPhase|, 0, 4, 0, 1)`; `Color * float` truncates each channel).
pub fn celestial_body_colours(moon_type: i32, moon_phase: i32, pumpkin_moon: bool, snow_moon: bool, drunk_world_gen: bool) -> ([u8; 3], [u8; 3]) {
    let mut c = MOON_COLOURS[moon_type.clamp(0, 8) as usize];
    if pumpkin_moon {
        c = [255, 225, 180];
    }
    if snow_moon {
        c = [220, 220, 255];
    }
    if drunk_world_gen {
        c = [255, 255, 255];
    }
    let strength = ((4 - moon_phase).abs() as f32 / 4.0).clamp(0.0, 1.0);
    (SUN_COLOUR, c.map(|v| ((f32::from(v) * strength) as i32).clamp(0, 255) as u8))
}

/// The cloud pass's `uColor` colour (`CloudsEnd`): the sun's colour by day, the moon's by night, through
/// `AuroraSky.ModifyTileColor(ref tileColor, 1f)`. That step lerps toward the aurora's `_lastSkyColor` while the aurora is
/// on; the aurora's last sky colour is not ported, so `aurora_opacity` above 0 is an error (not a stand-in).
pub fn cloud_tile_colour(day_time: bool, sun: [u8; 3], moon: [u8; 3], aurora_opacity: f32) -> Result<[u8; 3], String> {
    if aurora_opacity > 0.0 {
        return Err("AuroraSky._lastSkyColor is not ported (the aurora is on)".to_string());
    }
    Ok(if day_time { sun } else { moon })
}

/// `NextHorizonRenderer.CloudsEnd`'s `num`: the visibility the pass reads as `uShaderSpecificData.z`.
pub fn cloud_visibility(sunset: f32, sunrise: f32, celestial: f32, day_time: bool, cloud_bg_alpha: f32) -> f32 {
    let mut num = sunset.max(sunrise) * celestial;
    if !day_time {
        num = num.max(celestial * 0.15);
    }
    num * (1.0 - cloud_bg_alpha).clamp(0.0, 1.0)
}

/// One cloud's quad as `NextHorizonRenderer.DrawCloud` builds its `DrawData` and `SpriteDrawBuffer` places it: the centre at
/// `DrawData.position` (the cloud's corner plus half the texture), the corners of SpriteBatch (`TL, TR, BL, BR`) turned and
/// scaled about the origin (the texture's centre), `t0` the texture's 0-1 coordinates (mirrored for `FlipHorizontally`), the
/// colour the draw's colour. The positions are in the same pixel space as `DrawData.position` (unzoomed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudQuad {
    pub positions: [[f32; 3]; 4],
    pub uv: [[f32; 3]; 4],
    pub color: [u8; 4],
    /// `DrawData.position`, the pass's `uDrawPosition`.
    pub draw_position: [f32; 2],
}

pub fn cloud_quad(c: &CloudDraw, tex: (u32, u32)) -> CloudQuad {
    let (w, h) = (tex.0 as f32, tex.1 as f32);
    let (ox, oy) = (w / 2.0, h / 2.0);
    let position = [c.cloud.position[0] + ox, c.cy + oy];
    let (sin, cos) = c.cloud.rotation.sin_cos();
    let scale = c.cloud.scale;
    let flip = c.cloud.sprite_dir == 1;
    let corners = [(0.0f32, 0.0f32), (w, 0.0), (0.0, h), (w, h)];
    let uvs = [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
    let mut positions = [[0.0f32; 3]; 4];
    let mut uv = [[0.0f32; 3]; 4];
    for k in 0..4 {
        let (x, y) = ((corners[k].0 - ox) * scale, (corners[k].1 - oy) * scale);
        positions[k] = [position[0] + cos * x - sin * y, position[1] + sin * x + cos * y, 0.0];
        let u = if flip { 1.0 - uvs[k].0 } else { uvs[k].0 };
        uv[k] = [u, uvs[k].1, 0.0];
    }
    CloudQuad { positions, uv, color: c.color, draw_position: position }
}

#[cfg(test)]
mod horizon_tests {
    use super::*;

    #[test]
    fn moon_colours_follow_the_overrides_and_the_phase_strength() {
        // Full moon (phase 4): strength 0, the moon is black; new moon-phase 0: strength 1, the table's colour.
        assert_eq!(celestial_body_colours(0, 4, false, false, false), (SUN_COLOUR, [0, 0, 0]));
        assert_eq!(celestial_body_colours(0, 0, false, false, false).1, [230, 235, 255]);
        // Pumpkin wins over the table; snow over pumpkin; drunk over both.
        assert_eq!(celestial_body_colours(3, 0, true, false, false).1, [255, 225, 180]);
        assert_eq!(celestial_body_colours(3, 0, true, true, false).1, [220, 220, 255]);
        assert_eq!(celestial_body_colours(3, 0, true, true, true).1, [255, 255, 255]);
        // A moon type out of range uses the clamped entry (8).
        assert_eq!(celestial_body_colours(99, 0, false, false, false).1, [225, 180, 255]);
        // Truncation: 230 * 0.5 = 115.0; 235 * (1 - 0.125 ... ) is the phase 3 strength 0.25: 230 * 0.25 = 57.5 -> 57.
        assert_eq!(celestial_body_colours(0, 3, false, false, false).1[0], 57);
    }

    #[test]
    fn cloud_colour_is_the_sun_by_day_and_refuses_an_active_aurora() {
        let (s, m) = ([255, 246, 204], [1, 2, 3]);
        assert_eq!(cloud_tile_colour(true, s, m, 0.0), Ok(s));
        assert_eq!(cloud_tile_colour(false, s, m, 0.0), Ok(m));
        assert!(cloud_tile_colour(true, s, m, 0.4).is_err());
    }

    #[test]
    fn cloud_visibility_rules() {
        // Day: the larger of the two horizon visibilities times the celestial power.
        assert_eq!(cloud_visibility(0.2, 0.5, 0.8, true, 0.0), 0.5 * 0.8);
        // Night: at least 0.15 of the celestial power.
        assert!((cloud_visibility(0.0, 0.0, 1.0, false, 0.0) - 0.15).abs() < 1e-6);
        // The cloud background darkens it: 1 - cloudBGAlpha, clamped.
        assert!((cloud_visibility(0.0, 0.0, 1.0, false, 0.5) - 0.075).abs() < 1e-6);
        assert_eq!(cloud_visibility(0.0, 0.0, 1.0, false, 2.0), 0.0);
    }

    #[test]
    fn a_cloud_quad_is_the_spritebatch_quad_about_its_centre() {
        let cloud = Cloud { position: [100.0, 50.0], scale: 2.0, rotation: 0.0, r_speed: 0.0, s_speed: 0.0, active: true, sprite_dir: 1, type_: 1, width: 10, height: 6, alpha: 1.0, kill: false };
        let c = CloudDraw { alpha: 1.0, cloud, pass: 1, cy: 20.0, after: 0, color: [9, 8, 7, 6] };
        let q = cloud_quad(&c, (10, 6));
        // Centre (100 + 5, 20 + 3) = (105, 23); TL = centre + (-5, -3) * 2 = (95, 17).
        assert_eq!(q.draw_position, [105.0, 23.0]);
        assert_eq!(q.positions[0], [95.0, 17.0, 0.0]);
        assert_eq!(q.positions[3], [115.0, 29.0, 0.0]);
        // FlipHorizontally mirrors the texture coordinates, not the geometry.
        assert_eq!(q.uv[0], [1.0, 0.0, 0.0]);
        assert_eq!(q.uv[3], [0.0, 1.0, 0.0]);
        assert_eq!(q.color, [9, 8, 7, 6]);
    }
}
