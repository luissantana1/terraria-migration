//! Plan 69 (7f3): the sprite draws of the background layers, as vanilla's calls (the `DrawRecorder` record of the probe).
//!
//! What is here: the draw record ([`BgDraw`]) with its canonical text and digest (the same bytes as the probe's
//! `DrawRecorder`: the texture name, the source, the destination, rotation, origin, scale, colour, effects, depth and the
//! corner colours, floats as their bits), the lighting helpers of `Lighting.cs` that the layers call (`GetColor`,
//! `GetColor9Slice`, `GetColor4Slice`, `GetCornerColors`, with vanilla's float and integer order), the wall-light test of
//! `ShouldDrawBackgroundTileAt`, and the underworld layers (`DrawUnderworldBackgroundLayer`, Main.cs 53796-53911).
//!
//! The layers' own draw loops are in [`crate::bg_layers`] (they interleave with the state writes, as vanilla's do).
//! Not here: the sky draws of `DrawUnderworldBackground` (`SkyManager.DrawToDepth`, `DrawRemainingDepth`) and the
//! `DrawChangeOverlay` call (7f4-7f7).

use crate::bg_surface::{ieee_remainder, sky_remaining, sky_to_depth, SkyCalls};

/// The texture a draw uses: a `TextureAssets.Background[i]` sheet, a `TextureAssets.Underworld[i]` sheet, or `BlackTile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Background(i32),
    Underworld(i32),
    BlackTile,
    /// `TextureAssets.MagicPixel` (the change overlay's fill, Main.cs 62443).
    MagicPixel,
    /// The sun, moon and star sheets (7f5, `bg_sky`).
    Sky(SkySheet),
    /// `TextureAssets.Rain` (the rain drop sheet, 7f6, `bg_weather`).
    Rain,
    /// An ambient sky sheet, by its asset path (7f7a, `Images/Backgrounds/Ambience/...`).
    Ambient(&'static str),
    /// An event or boss sky sheet, by its asset path (7f7b, `Images/Misc/...`, `Images/Extra_N`, `Images/Glow_N`).
    Event(&'static str),
}

impl Sheet {
    /// The asset name the probe's draw record gives the texture (`DrawRecorder.Name`).
    pub fn name(self) -> String {
        match self {
            Sheet::Background(i) => format!("Images/Background_{i}"),
            Sheet::Underworld(i) => format!("Images/Backgrounds/Underworld {i}"),
            Sheet::BlackTile => "Images/Black_Tile".to_string(),
            Sheet::MagicPixel => "Images/MagicPixel".to_string(),
            Sheet::Sky(k) => k.name(),
            Sheet::Rain => "Images/Rain".to_string(),
            Sheet::Ambient(p) => p.to_string(),
            Sheet::Event(p) => p.to_string(),
        }
    }
}

/// The sky's sheets (plan 69, 7f5): the names the probe's `DrawRecorder.Name` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkySheet {
    Sun,
    Sun2,
    Sun3,
    Extra280,
    Moon(i32),
    MoonSmiley,
    MoonPumpkin,
    MoonSnow,
    Star(i32),
}

impl SkySheet {
    pub fn name(self) -> String {
        match self {
            SkySheet::Sun => "Images/Sun".to_string(),
            SkySheet::Sun2 => "Images/Sun2".to_string(),
            SkySheet::Sun3 => "Images/Sun3".to_string(),
            SkySheet::Extra280 => "Images/Extra_280".to_string(),
            SkySheet::Moon(i) => format!("Images/Moon_{i}"),
            SkySheet::MoonSmiley => "Images/Moon_Smiley".to_string(),
            SkySheet::MoonPumpkin => "Images/Moon_Pumpkin".to_string(),
            SkySheet::MoonSnow => "Images/Moon_Snow".to_string(),
            SkySheet::Star(i) => format!("Images/Star_{i}"),
        }
    }
}

/// The destination of a draw: a position (`Draw(texture, Vector2, ...)`) or a rectangle (`Draw(texture, Rectangle, ...)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dst {
    Pos([f32; 2]),
    Rect([i32; 4]),
}

/// One `SpriteBatch.Draw` or `TileBatch.Draw` call of a background layer, with the arguments vanilla passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgDraw {
    pub sheet: Sheet,
    pub dst: Dst,
    pub src: Option<[i32; 4]>,
    pub color: [u8; 4],
    pub rot: f32,
    pub origin: [f32; 2],
    pub scale: [f32; 2],
    pub fx: i32,
    pub depth: f32,
    /// The four corner colours of a `TileBatch` quad (top left, top right, bottom left, bottom right).
    pub corners: Option<[[u8; 4]; 4]>,
}

pub const WHITE: [u8; 4] = [255, 255, 255, 255];

impl BgDraw {
    /// `Draw(texture, position, source, color)`: no rotation, origin 0, scale 1, depth 0.
    pub fn sprite(sheet: Sheet, pos: [f32; 2], src: [i32; 4], color: [u8; 4]) -> BgDraw {
        BgDraw { sheet, dst: Dst::Pos(pos), src: Some(src), color, rot: 0.0, origin: [0.0; 2], scale: [1.0; 2], fx: 0, depth: 0.0, corners: None }
    }

    /// `Draw(texture, position, source, color, 0f, Vector2.Zero, scale, SpriteEffects.None, 0f)` (the float-scale overload).
    pub fn sprite_scaled(sheet: Sheet, pos: [f32; 2], src: [i32; 4], color: [u8; 4], scale: f32) -> BgDraw {
        BgDraw { scale: [scale, scale], ..BgDraw::sprite(sheet, pos, src, color) }
    }

    /// `Draw(texture, position, source, color, 0f, Vector2.Zero, scale, effects, 0f)` with an optional source (`None` for
    /// `GetBackgroundRect`'s null): the surface draws of 7f4a.
    pub fn sprite_full(sheet: Sheet, pos: [f32; 2], src: Option<[i32; 4]>, color: [u8; 4], scale: f32, fx: i32) -> BgDraw {
        BgDraw { src, fx, ..BgDraw::sprite_scaled(sheet, pos, [0, 0, 0, 0], color, scale) }
    }

    /// `Draw(texture, destinationRectangle, color)`: a fill of one rectangle (no source).
    pub fn rect(sheet: Sheet, rect: [i32; 4], color: [u8; 4]) -> BgDraw {
        BgDraw { sheet, dst: Dst::Rect(rect), src: None, color, rot: 0.0, origin: [0.0; 2], scale: [1.0; 2], fx: 0, depth: 0.0, corners: None }
    }

    /// `TileBatch.Draw(texture, position, source, colors, Vector2.Zero)`: the colour is white and the corners carry the tint.
    pub fn tile(sheet: Sheet, pos: [f32; 2], src: [i32; 4], corners: [[u8; 4]; 4]) -> BgDraw {
        BgDraw { color: WHITE, corners: Some(corners), ..BgDraw::sprite(sheet, pos, src, WHITE) }
    }

    /// The canonical text of the draw, the bytes the probe's `DrawRecorder` digests (`Canon` in DrawRecorder.cs).
    pub fn canonical(&self) -> String {
        let src = match self.src {
            Some([x, y, w, h]) => format!("{x},{y},{w},{h}"),
            None => "-".to_string(),
        };
        let dst = match self.dst {
            Dst::Pos([x, y]) => format!("p:{:08x},{:08x}", x.to_bits(), y.to_bits()),
            Dst::Rect([x, y, w, h]) => format!("r:{x},{y},{w},{h}"),
        };
        let corners = match self.corners {
            None => "-".to_string(),
            Some(c) => c.iter().flat_map(|k| k.iter()).map(|v| v.to_string()).collect::<Vec<_>>().join(","),
        };
        let [c0, c1, c2, c3] = self.color;
        format!(
            "{}|{}|{}|{:08x}|{:08x},{:08x}|{:08x},{:08x}|{},{},{},{}|{}|{:08x}|{}",
            self.sheet.name(),
            src,
            dst,
            self.rot.to_bits(),
            self.origin[0].to_bits(),
            self.origin[1].to_bits(),
            self.scale[0].to_bits(),
            self.scale[1].to_bits(),
            c0,
            c1,
            c2,
            c3,
            self.fx,
            self.depth.to_bits(),
            corners
        )
    }

    /// The JSON line of the draw (the probe's record fields; `dst` is `[x, y]` or `[x, y, w, h]`, floats in shortest form).
    pub fn json(&self) -> String {
        let src = match self.src {
            Some([x, y, w, h]) => format!("[{x},{y},{w},{h}]"),
            None => "null".to_string(),
        };
        let dst = match self.dst {
            Dst::Pos([x, y]) => format!("[{x},{y}]"),
            Dst::Rect([x, y, w, h]) => format!("[{x},{y},{w},{h}]"),
        };
        let corners = match self.corners {
            None => String::new(),
            Some(c) => format!(
                ",\"corners\":[[{},{},{},{}],[{},{},{},{}],[{},{},{},{}],[{},{},{},{}]]",
                c[0][0], c[0][1], c[0][2], c[0][3], c[1][0], c[1][1], c[1][2], c[1][3], c[2][0], c[2][1], c[2][2], c[2][3], c[3][0], c[3][1], c[3][2], c[3][3]
            ),
        };
        let [c0, c1, c2, c3] = self.color;
        format!(
            "{{\"tex\":\"{}\",\"src\":{},\"dst\":{},\"rot\":{},\"origin\":[{},{}],\"scale\":[{},{}],\"color\":[{},{},{},{}],\"fx\":{},\"depth\":{}{}}}",
            self.sheet.name(),
            src,
            dst,
            self.rot,
            self.origin[0],
            self.origin[1],
            self.scale[0],
            self.scale[1],
            c0,
            c1,
            c2,
            c3,
            self.fx,
            self.depth,
            corners
        )
    }
}

/// The digest of a tick's draws (count and FNV-1a 64 of each canonical text and a newline), as `DrawRecorder.TakeDigest`.
pub fn digest(draws: &[BgDraw]) -> (usize, u64) {
    let mut h: u64 = 14695981039346656037;
    for d in draws {
        for b in d.canonical().bytes().chain(std::iter::once(b'\n')) {
            h ^= u64::from(b);
            h = h.wrapping_mul(1099511628211);
        }
    }
    (draws.len(), h)
}

/// What the layers read from the world's tiles, walls and lights (the game's `Main.tile`, `Lighting` and `WallLightAt`).
/// The client answers from its world and light map; the sweep answers from its fixed pattern and white light.
pub trait BgLightEnv {
    /// `Lighting`'s engine colour at a cell (`_activeEngine.GetColor(x, y)`), before `GlobalBrightness`.
    fn engine_light(&self, x: i32, y: i32) -> [f32; 3];
    /// `Main.gameMenu`: `Lighting.GetColor` answers white.
    fn game_menu(&self) -> bool {
        false
    }
    /// `WorldGen.InWorld(x, y, fluff)`.
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool;
    /// `Main.tile[x, y].active()`.
    fn tile_active(&self, x: i32, y: i32) -> bool;
    /// `WallLightAt(x, y)` (Main.cs 56318): a light wall, or an invisible wall the player cannot see.
    fn wall_light_at(&self, x: i32, y: i32) -> bool;
    /// `Lighting.NotRetro` (the light mode is neither retro nor trippy).
    fn not_retro(&self) -> bool {
        true
    }
}

fn clamp255(i: i32) -> u8 {
    i.clamp(0, 255) as u8
}

/// `Lighting.GetColor(x, y)` (Lighting.cs 222-250): `(int)(light * (GlobalBrightness * 255))`, clamped, opaque.
pub fn light_color(env: &dyn BgLightEnv, gb: f32, x: i32, y: i32) -> [u8; 4] {
    if env.game_menu() {
        return WHITE;
    }
    let c = env.engine_light(x, y);
    let num = gb * 255f32;
    [clamp255((c[0] * num) as i32), clamp255((c[1] * num) as i32), clamp255((c[2] * num) as i32), 255]
}

/// One slice of `Lighting.GetColor9Slice(x, y, ref Color[])` (Lighting.cs 252-283): `(int)(255f * light * GlobalBrightness)`.
fn slice_color(c: [f32; 3], gb: f32) -> [u8; 4] {
    [clamp255((255f32 * c[0] * gb) as i32), clamp255((255f32 * c[1] * gb) as i32), clamp255((255f32 * c[2] * gb) as i32), 255]
}

/// `Lighting.GetColor9Slice(x, y, ref Color[] slices)` (the `Color[]` overload, Lighting.cs 252): the 3x3 cells around
/// (x, y), slice `dx + 3 * dy` for the cell at (x - 1 + dx, y - 1 + dy).
pub fn light_slice9(env: &dyn BgLightEnv, gb: f32, x: i32, y: i32) -> [[u8; 4]; 9] {
    let mut out = [[0u8; 4]; 9];
    for dy in 0..3 {
        for dx in 0..3 {
            out[dx + 3 * dy] = slice_color(env.engine_light(x - 1 + dx as i32, y - 1 + dy as i32), gb);
        }
    }
    out
}

/// `Lighting.GetColor4Slice(x, y, ref Color[] slices)` (the `Color[]` overload, Lighting.cs 384-...): per quarter, the
/// brighter of its two edge neighbours (`>=` on the sums of the three channels), as vanilla picks them.
pub fn light_slice4(env: &dyn BgLightEnv, gb: f32, x: i32, y: i32) -> [[u8; 4]; 4] {
    let up = env.engine_light(x, y - 1);
    let down = env.engine_light(x, y + 1);
    let left = env.engine_light(x - 1, y);
    let right = env.engine_light(x + 1, y);
    let sum = |c: [f32; 3]| c[0] + c[1] + c[2];
    let (s_up, s_down, s_left, s_right) = (sum(up), sum(down), sum(left), sum(right));
    [
        if s_up >= s_left { slice_color(left, gb) } else { slice_color(up, gb) },
        if s_up >= s_right { slice_color(right, gb) } else { slice_color(up, gb) },
        if s_down >= s_left { slice_color(left, gb) } else { slice_color(down, gb) },
        if s_down >= s_right { slice_color(right, gb) } else { slice_color(down, gb) },
    ]
}

/// `Lighting.GetCornerColors(x, y, out vertices, scale)` (Lighting.cs 297-...): top left, top right, bottom left and bottom
/// right, each the sum of four cells times `GlobalBrightness * scale * 63.75`, in vanilla's summation order.
pub fn corner_colors(env: &dyn BgLightEnv, gb: f32, x: i32, y: i32, scale: f32) -> [[u8; 4]; 4] {
    let c = env.engine_light(x, y);
    let up = env.engine_light(x, y - 1);
    let down = env.engine_light(x, y + 1);
    let left = env.engine_light(x - 1, y);
    let right = env.engine_light(x + 1, y);
    let ul = env.engine_light(x - 1, y - 1);
    let ur = env.engine_light(x + 1, y - 1);
    let dl = env.engine_light(x - 1, y + 1);
    let dr = env.engine_light(x + 1, y + 1);
    let num = gb * scale * 63.75f32;
    let corner = |a: [f32; 3], b: [f32; 3], d: [f32; 3]| {
        let ch = |i: usize| clamp255(((a[i] + b[i] + d[i] + c[i]) * num) as i32);
        [ch(0), ch(1), ch(2), 255]
    };
    [corner(up, ul, left), corner(up, ur, right), corner(down, dl, left), corner(down, dr, right)]
}

/// `ShouldDrawBackgroundTileAt(i, j)` (Main.cs 56290): a light wall here, or (with `caveParallax` set) beside it.
pub fn should_draw_bg_tile_at(env: &dyn BgLightEnv, cave_parallax: f32, x: i32, y: i32) -> bool {
    if cave_parallax != 0f32 {
        env.wall_light_at(x, y) || env.wall_light_at(x - 1, y) || env.wall_light_at(x + 1, y)
    } else {
        env.wall_light_at(x, y)
    }
}

/// `Color.ToVector3() * backgroundColor` back to a `Color` (`new Color(Vector3)`): each channel `c / 255 * k`, then
/// `value * 255` truncated and clamped; alpha 255 (the dirt quads' bottom corners).
pub fn tint_unit(c: [u8; 4], k: f32) -> [u8; 4] {
    let unit = |v: u8| (f32::from(v) / 255f32) * k;
    let byte = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8;
    [byte(unit(c[0])), byte(unit(c[1])), byte(unit(c[2])), 255]
}

/// `(byte)((float)(int)channel * s)` (the layers' colour scaling): truncated.
pub fn scale_channel(c: u8, s: f32) -> u8 {
    (f32::from(c) * s) as u8
}

/// `(byte)((float)(int)c.X * s)` for R, G and B, A unchanged (the layers scale a colour by the background's 0.9).
pub fn scale_rgb(c: [u8; 4], x: f32, y: f32, z: f32) -> [u8; 4] {
    [scale_channel(c[0], x), scale_channel(c[1], y), scale_channel(c[2], z), c[3]]
}

/// `(byte)((float)(int)c * s)` on all four channels (`color7.A = ...` included).
pub fn scale_all(c: [u8; 4], s: f32) -> [u8; 4] {
    [scale_channel(c[0], s), scale_channel(c[1], s), scale_channel(c[2], s), scale_channel(c[3], s)]
}

/// `Color *= s` (XNA's `Color * float`): each channel `(int)(channel * s)` clamped, through the int constructor.
pub fn color_times(c: [u8; 4], s: f32) -> [u8; 4] {
    let ch = |v: u8| ((f32::from(v) * s) as i32).clamp(0, 255) as u8;
    [ch(c[0]), ch(c[1]), ch(c[2]), ch(c[3])]
}

/// `(color.R + other.R) / 2` per channel (int division), as the layers' slice averages.
pub fn average(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    let avg = |x: u8, y: u8| ((i32::from(x) + i32::from(y)) / 2) as u8;
    [avg(a[0], b[0]), avg(a[1], b[1]), avg(a[2], b[2]), a[3]]
}

/// The layers' `(int)(float)Math.Round(0f - (float)Math.IEEERemainder((float)bgStartX + screenPosition.X, 16.0))`, with
/// -8 read as 8 (the sub-tile phase of the tile columns).
pub fn phase_x(bg_start_x: i32, screen_x: f32) -> i32 {
    let rem = ieee_remainder(f64::from(bg_start_x as f32 + screen_x), 16.0) as f32;
    let v = 0f32 - rem;
    let n = (f64::from(v)).round_ties_even() as f32 as i32;
    if n == -8 { 8 } else { n }
}

/// The nine slices of `DrawBackground_DrawMagmaLayer` and its two siblings (the `switch (m)`): the cell's width and height,
/// the offsets `num6`/`num7` (x, y) inside the 16 px cell, and the neighbour whose tile decides whether the slice is lit.
pub fn nine_cell(m: usize) -> (i32, i32, i32, i32, Option<(i32, i32)>) {
    match m {
        0 => (4, 4, 0, 0, Some((-1, -1))),
        1 => (8, 4, 4, 0, Some((0, -1))),
        2 => (4, 4, 12, 0, Some((1, -1))),
        3 => (4, 8, 0, 4, Some((-1, 0))),
        4 => (8, 8, 4, 4, None),
        5 => (4, 8, 12, 4, Some((1, 0))),
        6 => (4, 4, 0, 12, Some((-1, 1))),
        7 => (8, 4, 4, 12, Some((0, 1))),
        _ => (4, 4, 12, 12, Some((1, 1))),
    }
}

/// `DrawUnderworldBackground`'s inputs (Main.cs 53777-53794): the five layers' sheets, their sizes, the world's
/// `UnderworldLayer` (`maxTilesY - 200`), the screen, `GlobalTimeWrappedHourly` and the camera zoom.
#[derive(Clone, Debug, PartialEq)]
pub struct UnderworldEnv {
    /// `mapFullscreen`: the `DrawRemainingDepth` after the layers is skipped.
    pub map_fullscreen: bool,
    /// `underworldBG[0..5]`: the sheet index of each layer.
    pub underworld_bg: [i32; 5],
    /// `TextureAssets.Underworld[i].Value.Width` and `.Height`, by sheet index.
    pub sheets: Vec<(i32, i32)>,
    pub max_tiles_y: i32,
    pub screen_x: f32,
    pub screen_y: f32,
    pub screen_width: i32,
    pub screen_height: i32,
    pub global_time_hourly: f32,
    /// `GameZoomTarget` (the `zoomForPushUp` argument).
    pub zoom: f32,
}

/// `DrawUnderworldBackground` (Main.cs 53777): the five layers, far to near, when the screen is below the underworld's
/// top (`maxTilesY - 220`). Only the sprite draws: the sky calls and the change overlay are not here.
pub fn draw_underworld_background(u: &UnderworldEnv, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if u.screen_y + (u.screen_height as f32) < (u.max_tiles_y - 220) as f32 * 16f32 {
        return;
    }
    let screen_offset = [u.screen_x + (u.screen_width >> 1) as f32, u.screen_y + (u.screen_height >> 1) as f32];
    let push_up = (u.zoom - 1f32) * 0.5f32 * 200f32;
    // Main.cs 53783: ResetDepthTracker before the layers.
    if let Some(s) = sky.as_mut() {
        s.reg.reset_depth_tracker();
    }
    for num in (0..=4).rev() {
        underworld_layer(u, screen_offset, push_up, num, sky, out);
    }
    // Main.cs 53788-53791: DrawRemainingDepth unless the map is fullscreen.
    if !u.map_fullscreen {
        sky_remaining(sky, out);
    }
}

/// `DrawUnderworldBackgroundLayer` (Main.cs 53796-53911).
pub fn underworld_layer(u: &UnderworldEnv, screen_offset: [f32; 2], push_up: f32, layer: usize, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    let num = u.underworld_bg[layer];
    let (vw, vh) = u.sheets[num as usize];
    let mut vec = [vw as f32 * 0.5f32, vh as f32 * 0.5f32];
    let num2 = (layer * 2) as f32 + 3f32;
    let vector = [1f32 / num2; 2];
    let mut value2 = [0, 0, vw, vh];
    let mut num3 = 1.3f32;
    let mut zero = [0f32; 2];
    let num4 = 0f32;
    let half = |w: i32| w >> 1;
    match num {
        1 => {
            let num9 = ((u.global_time_hourly * 8f32) as i32) % 4;
            value2 = [(num9 >> 1) * half(vw), (num9 % 2) * half(vh), half(vw), half(vh)];
            vec = [vec[0] * 0.5f32, vec[1] * 0.5f32];
            zero[1] += 175f32;
        }
        2 => zero[1] += 100f32,
        3 => zero[1] += 75f32,
        4 => {
            num3 = 0.5f32;
            zero[1] -= 0f32;
        }
        5 => zero[1] += num4,
        6 => {
            let num8 = ((u.global_time_hourly * 8f32) as i32) % 4;
            value2 = [(num8 % 2) * half(vw), (num8 >> 1) * half(vh), half(vw), half(vh)];
            vec = [vec[0] * 0.5f32, vec[1] * 0.5f32];
            zero[1] += num4;
            zero[1] += -60f32;
        }
        7 => {
            let num7 = ((u.global_time_hourly * 8f32) as i32) % 4;
            value2 = [(num7 % 2) * half(vw), (num7 >> 1) * half(vh), half(vw), half(vh)];
            vec = [vec[0] * 0.5f32, vec[1] * 0.5f32];
            zero[1] += num4;
            zero[0] -= 400f32;
            zero[1] += 90f32;
        }
        8 => {
            let num6 = ((u.global_time_hourly * 8f32) as i32) % 4;
            value2 = [(num6 % 2) * half(vw), (num6 >> 1) * half(vh), half(vw), half(vh)];
            vec = [vec[0] * 0.5f32, vec[1] * 0.5f32];
            zero[1] += num4;
            zero[1] += 90f32;
        }
        9 => {
            zero[1] += num4;
            zero[1] -= 30f32;
        }
        10 => zero[1] += 250f32 * num2,
        11 => zero[1] += 100f32 * num2,
        12 => zero[1] += 20f32 * num2,
        13 => {
            zero[1] += 20f32 * num2;
            let num5 = ((u.global_time_hourly * 8f32) as i32) % 4;
            value2 = [(num5 % 2) * half(vw), (num5 >> 1) * half(vh), half(vw), half(vh)];
            vec = [vec[0] * 0.5f32, vec[1] * 0.5f32];
        }
        _ => {}
    }
    vec = [vec[0] * num3, vec[1] * num3];
    // Main.cs 53886: DrawToDepth(1 / vector.X) before the layer's draws.
    sky_to_depth(sky, 1f32 / vector[0], out);
    zero[1] -= push_up;
    let num10 = num3 * value2[2] as f32;
    // A sheet that did not load has no width: steps of nothing would never cross the screen (vanilla always has its sheets).
    if num10 < 1f32 {
        return;
    }
    let t = screen_offset[0] * vector[0] - vec[0] + zero[0] - (u.screen_width >> 1) as f32;
    let mut num11 = ((t as i32 as f32) / num10) as i32;
    vec = [vec[0] as i32 as f32, vec[1] as i32 as f32];
    let num12 = ((u.screen_width as f32) / num10).ceil() as i32;
    let num13 = (num3 * ((value2[2] - 1) as f32 / vector[0])) as i32;
    let a = [((num11 - 2) * num13) as f32, u.max_tiles_y_underworld_layer() as f32 * 16f32];
    let t1 = [a[0] + vec[0], a[1] + vec[1]];
    let t2 = [t1[0] - screen_offset[0], t1[1] - screen_offset[1]];
    let t3 = [t2[0] * vector[0], t2[1] * vector[1]];
    let t4 = [t3[0] + screen_offset[0], t3[1] + screen_offset[1]];
    let t5 = [t4[0] - u.screen_x, t4[1] - u.screen_y];
    let t6 = [t5[0] - vec[0], t5[1] - vec[1]];
    let mut vec2 = [t6[0] + zero[0], t6[1] + zero[1]];
    vec2 = [vec2[0] as i32 as f32, vec2[1] as i32 as f32];
    while vec2[0] + num10 < 0f32 {
        num11 += 1;
        vec2[0] += num10;
    }
    let src = [value2[0], value2[1], value2[2], value2[3]];
    for _i in (num11 - 2)..=(num11 + 4 + num12) {
        out.push(BgDraw::sprite_scaled(Sheet::Underworld(num), vec2, src, WHITE, num3));
        if layer == 0 {
            let num14 = (vec2[1] + value2[3] as f32 * num3) as i32;
            let w = (value2[2] as f32 * num3) as i32;
            let h = (u.screen_height - num14).max(0);
            out.push(BgDraw::rect(Sheet::BlackTile, [vec2[0] as i32, num14, w, h], [11, 3, 7, 255]));
        }
        vec2[0] += num10;
    }
}

impl UnderworldEnv {
    /// `Main.UnderworldLayer` (`maxTilesY - 200`).
    pub fn max_tiles_y_underworld_layer(&self) -> i32 {
        self.max_tiles_y - 200
    }
}

#[cfg(test)]
mod underworld_tests {
    use super::*;

    /// A sheet without a width once made the loop over the screen endless.
    #[test]
    fn a_sheet_that_did_not_load_is_left_out() {
        let mut u = UnderworldEnv {
            map_fullscreen: true,
            underworld_bg: [10, 11, 12, 13, 9],
            sheets: vec![(1, 1); 14],
            max_tiles_y: 1200,
            screen_x: 30000.0,
            screen_y: 18000.0,
            screen_width: 1280,
            screen_height: 720,
            global_time_hourly: 0.0,
            zoom: 1.0,
        };
        let mut out = vec![];
        draw_underworld_background(&u, &mut None, &mut out);
        assert!(!out.iter().any(|d| d.sheet == Sheet::Underworld(13)), "half of one pixel is nothing");
        u.sheets = vec![(1024, 838); 14];
        out.clear();
        draw_underworld_background(&u, &mut None, &mut out);
        assert!(out.iter().any(|d| d.sheet == Sheet::Underworld(13)) && out.len() < 200);
    }
}
