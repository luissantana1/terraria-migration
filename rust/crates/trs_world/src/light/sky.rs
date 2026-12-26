//! The sky and daylight colours: a port of vanilla's `Main.SetBackColor` (`Main.cs` 64833-65307) followed by
//! `Main.ApplyColorOfTheSkiesToTiles` (64554), with the helpers they call: `DontStarveSeed.ModifyNightColor`,
//! `ModifyMinimumLightColorAtNight` and `FixBiomeDarkness`, `NextHorizonRenderer.ModifyHorizonLight` (with
//! `GetVisibilities` and `SunGradients`), `AuroraSky.ModifyTileColor` and `Main.HorizonPhase`. Also
//! `Main.UpdateAtmosphereTransparencyToSkyColor` (64564), which both call sites run right after the tile colour.
//!
//! Pure functions: everything vanilla reads from globals is a field of [`SkyInputs`]; the one global SetBackColor
//! writes besides `ColorOfTheSkies` (`Main.eclipseLight`, a per-frame fade) comes back in [`SkyColors`].
//!
//! Order at both call sites (`Main.DoDraw` 63338 and `Main.DrawCapture` 57968): `SetBackColor`, then
//! `ApplyColorOfTheSkiesToTiles` (so `Main.tileColor` is computed from the sky *before* the atmosphere fade), then
//! `UpdateAtmosphereTransparencyToSkyColor(screen centre y)`, which rewrites `ColorOfTheSkies` and `Main.atmo`. The
//! `atmo` SetBackColor and `GetVisibilities` read is therefore the previous frame's.
//!
//! Vanilla reads no `Main.rand` (or any other randomness) on these paths.
//!
//! Number semantics:
//! - `Main.time` is `double`; everything else is `float` as in the C#, with the same casts. Rust does not fuse
//!   `a * b + c`, and neither does the CLR. (If the reference runtime were an old Mono that evaluates `float` in double
//!   precision, a last-ulp difference could flip a truncation; the pristine build targets `net40` on FNA.)
//! - C# `(byte)floatExpr` (unchecked) truncates toward zero; every such cast here is in range, see [`byte_cast`].
//! - FNA `Color` construction from computed values is [`fna_color_channel`] (the single place to change).

/// `Microsoft.Xna.Framework.Color.White`.
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `Color.Black` (opaque).
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// `Main.InfoToSetBackColor` (`Main.cs` 201). At `Main.DoDraw` (63338) it is filled from `SceneMetrics` tile counts
/// over their maxima (`EvilTileCount / CorruptionTileMax`, ...), `SmoothedMushroomLightInfluence`,
/// `GraveyardVisualIntensity`, `bloodMoon || SceneMetrics.BloodMoonMonolith` and `LanternNight.LanternsUp`; at
/// `DrawCapture` (57968) from the capture biome as 0/1 values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfoToSetBackColor {
    /// `gameMenu || netMode == 2`.
    pub is_in_game_menu_or_is_server: bool,
    pub corruption_biome_influence: f32,
    pub crimson_biome_influence: f32,
    pub jungle_biome_influence: f32,
    pub mushroom_biome_influence: f32,
    pub graveyard_influence: f32,
    pub blood_moon_active: bool,
    /// Carried for completeness: SetBackColor does not read it.
    pub lantern_night_active: bool,
}

impl Default for InfoToSetBackColor {
    fn default() -> Self {
        Self {
            is_in_game_menu_or_is_server: false,
            corruption_biome_influence: 0.0,
            crimson_biome_influence: 0.0,
            jungle_biome_influence: 0.0,
            mushroom_biome_influence: 0.0,
            graveyard_influence: 0.0,
            blood_moon_active: false,
            lantern_night_active: false,
        }
    }
}

/// Everything `SetBackColor` and its callees read. The default is vanilla at noon on a normal day, on the surface, in a
/// plain world, in game (not the menu).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyInputs {
    /// `Main.time` (ticks since dawn or dusk).
    pub time: f64,
    /// `Main.dayTime`.
    pub day_time: bool,
    /// The info struct the caller builds.
    pub info: InfoToSetBackColor,
    /// `Main.moonPhase` (0 = full ... 4 = empty; `Main.GetMoonPhase()` casts it to `MoonPhase`).
    pub moon_phase: i32,
    /// `Main.bloodMoon` (read by `DontStarveSeed.ModifyMinimumLightColorAtNight`, not `info.BloodMoonActive`).
    pub blood_moon: bool,
    /// `Main.eclipse`.
    pub eclipse: bool,
    /// `Main.eclipseLight` before this call (SetBackColor fades it; the new value is [`SkyColors::eclipse_light`]).
    pub eclipse_light: f32,
    /// `Main.cloudAlpha` (rain/cloud darkening).
    pub cloud_alpha: f32,
    /// `Main.atmo` (the previous frame's, from `UpdateAtmosphereTransparencyToSkyColor`).
    pub atmo: f32,
    /// `Main.SmoothedMushroomLightInfluence` (read by `NextHorizonRenderer.GetVisibilities`; equals
    /// `info.mushroom_biome_influence` at `DoDraw`, but not at `DrawCapture`).
    pub smoothed_mushroom_light_influence: f32,
    /// `Main.lightning` (lightning flash, 0-1).
    pub lightning: f32,
    /// `Main.remixWorld`.
    pub remix_world: bool,
    /// `WorldGen.remixWorldGen`.
    pub remix_world_gen: bool,
    /// `WorldGen.drunkWorldGen`.
    pub drunk_world_gen: bool,
    /// `Main.dontStarveWorld` (Constant seed).
    pub dont_starve_world: bool,
    /// `Main.gameMenu` (read directly by the remix check, `ShouldDrawSurfaceBackground` and `GetVisibilities`).
    pub game_menu: bool,
    /// `Main.mapFullscreen` (read by `ShouldDrawSurfaceBackground`).
    pub map_fullscreen: bool,
    /// `Lighting.NotRetro` (`Lighting.Mode` is neither Retro nor Trippy).
    pub lighting_not_retro: bool,
    /// `Main.instance.HorizonRenderer is NextHorizonRenderer` (the default; `ToggleHorizonRenderer` swaps in
    /// `EmptyHorizonRenderer`, whose `ModifyHorizonLight` does nothing).
    pub next_horizon_renderer: bool,
    /// `SkyManager.Instance["Aurora"]` `_opacity` (0 when the sky is not active).
    pub aurora_opacity: f32,
    /// `AuroraSky._lastSkyColor` (written by the aurora's own draw).
    pub aurora_last_sky_color: [u8; 4],
}

impl Default for SkyInputs {
    fn default() -> Self {
        Self {
            time: 27000.0,
            day_time: true,
            info: InfoToSetBackColor::default(),
            moon_phase: 0,
            blood_moon: false,
            eclipse: false,
            eclipse_light: 0.0,
            cloud_alpha: 0.0,
            atmo: 1.0,
            smoothed_mushroom_light_influence: 0.0,
            lightning: 0.0,
            remix_world: false,
            remix_world_gen: false,
            drunk_world_gen: false,
            dont_starve_world: false,
            game_menu: false,
            map_fullscreen: false,
            lighting_not_retro: true,
            next_horizon_renderer: true,
            aurora_opacity: 0.0,
            aurora_last_sky_color: [0, 0, 0, 0],
        }
    }
}

/// What `SetBackColor` + `ApplyColorOfTheSkiesToTiles` produce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyColors {
    /// `Main.ColorOfTheSkies` as SetBackColor leaves it (before the atmosphere fade; see
    /// [`update_atmosphere_transparency_to_sky_color`]).
    pub sky: [u8; 4],
    /// The `sunColor` out parameter.
    pub sun: [u8; 4],
    /// The `moonColor` out parameter (white unless `info.BloodMoonActive`).
    pub moon: [u8; 4],
    /// `Main.tileColor` RGB (its alpha is 255).
    pub tile: [u8; 3],
    /// `Main.eclipseLight` after the call.
    pub eclipse_light: f32,
}

/// C# unchecked `(byte)floatExpr`: truncation toward zero, then the low 8 bits. Vanilla only casts in-range values here
/// (each formula stays within 0-255 for its time window), where every runtime agrees.
fn byte_cast(v: f32) -> u8 {
    v as i32 as u8
}

/// FNA `new Color(int r, int g, int b, int a)` per channel, as used by FNA's `Color.Lerp`, which computes
/// `(int)MathHelper.Lerp(a, b, amount)` per channel and passes it here. ASSUMPTION (FNA source not on disk): the int
/// constructor clamps to 0-255, and `Color.Lerp` truncates (no rounding) after clamping `amount` to 0-1 — the same
/// reading as `draw/tile_data.rs`. XNA 4.0 used 16.16 fixed point instead; change it here if FNA turns out to differ.
fn fna_color_channel(v: f32) -> u8 {
    (v as i32).clamp(0, 255) as u8
}

/// `MathHelper.Lerp` (FNA): `value1 + (value2 - value1) * amount`.
fn lerp(value1: f32, value2: f32, amount: f32) -> f32 {
    value1 + (value2 - value1) * amount
}

/// FNA `Color.Lerp(value1, value2, amount)`.
fn color_lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = fna_color_channel(lerp(a[i] as f32, b[i] as f32, t));
    }
    out
}

/// `Utils.GetLerpValue(from, to, t, clamped)` (float).
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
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

/// `Utils.Remap(fromValue, fromMin, fromMax, toMin, toMax, clamped: true)` (float overload).
fn remap(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, from_value, true))
}

/// `Main.SetBackColor` followed by `Main.ApplyColorOfTheSkiesToTiles`. `SkyManager.ProcessTileColor` is taken as the
/// identity: it only changes the colour while a custom sky that overrides `OnTileColor` is active (the four pillar
/// skies and the Moon Lord sky: `SolarSky`, `VortexSky`, `NebulaSky`, `StardustSky`, `MoonLordSky`), not ported here.
pub fn set_back_color(i: &SkyInputs) -> SkyColors {
    let num = i.time;
    let info = &i.info;
    let mut bg = WHITE;
    let mut sun = WHITE;
    let mut moon = WHITE;
    let mut num2: f32;
    let is_in_game_menu_or_is_server = info.is_in_game_menu_or_is_server;
    if i.day_time {
        if num < 13500.0 {
            num2 = (num / 13500.0) as f32;
            sun[0] = byte_cast(num2 * 200.0 + 55.0);
            sun[1] = byte_cast(num2 * 180.0 + 75.0);
            sun[2] = byte_cast(num2 * 250.0 + 5.0);
            bg[0] = byte_cast(num2 * 230.0 + 25.0);
            bg[1] = byte_cast(num2 * 220.0 + 35.0);
            bg[2] = byte_cast(num2 * 220.0 + 35.0);
        }
        if num > 45900.0 {
            num2 = (1.0 - (num / 54000.0 - 0.85) * 6.666666666666667) as f32;
            sun[0] = byte_cast(num2 * 120.0 + 55.0);
            sun[1] = byte_cast(num2 * 100.0 + 25.0);
            sun[2] = byte_cast(num2 * 120.0 + 55.0);
            bg[0] = byte_cast(num2 * 200.0 + 35.0);
            bg[1] = byte_cast(num2 * 85.0 + 35.0);
            bg[2] = byte_cast(num2 * 135.0 + 35.0);
        } else if num > 37800.0 {
            num2 = (1.0 - (num / 54000.0 - 0.7) * 6.666666666666667) as f32;
            sun[0] = byte_cast(num2 * 80.0 + 175.0);
            sun[1] = byte_cast(num2 * 130.0 + 125.0);
            sun[2] = byte_cast(num2 * 100.0 + 155.0);
            bg[0] = byte_cast(num2 * 20.0 + 235.0);
            bg[1] = byte_cast(num2 * 135.0 + 120.0);
            bg[2] = byte_cast(num2 * 85.0 + 170.0);
        }
    }
    if !i.day_time {
        if info.blood_moon_active {
            // Both halves end with the same moon and sky formulas (vanilla overwrites the first moon triple).
            if num < 16200.0 {
                num2 = (1.0 - num / 16200.0) as f32;
            } else {
                num2 = ((num / 32400.0 - 0.5) * 2.0) as f32;
            }
            moon[0] = byte_cast(num2 * 10.0 + 205.0);
            moon[1] = byte_cast(num2 * 170.0 + 55.0);
            moon[2] = byte_cast(num2 * 200.0 + 55.0);
            bg[0] = byte_cast(40.0 - num2 * 40.0 + 35.0);
            bg[1] = byte_cast(num2 * 20.0 + 15.0);
            bg[2] = byte_cast(num2 * 20.0 + 15.0);
        } else if num < 16200.0 {
            num2 = (1.0 - num / 16200.0) as f32;
            moon[0] = byte_cast(num2 * 10.0 + 205.0);
            moon[1] = byte_cast(num2 * 70.0 + 155.0);
            moon[2] = byte_cast(num2 * 100.0 + 155.0);
            bg[0] = byte_cast(num2 * 30.0 + 5.0);
            bg[1] = byte_cast(num2 * 30.0 + 5.0);
            bg[2] = byte_cast(num2 * 30.0 + 5.0);
        } else if num >= 16200.0 {
            num2 = ((num / 32400.0 - 0.5) * 2.0) as f32;
            moon[0] = byte_cast(num2 * 50.0 + 205.0);
            moon[1] = byte_cast(num2 * 100.0 + 155.0);
            moon[2] = byte_cast(num2 * 100.0 + 155.0);
            bg[0] = byte_cast(num2 * 20.0 + 5.0);
            bg[1] = byte_cast(num2 * 30.0 + 5.0);
            bg[2] = byte_cast(num2 * 30.0 + 5.0);
        }
        if i.dont_starve_world {
            dont_starve_modify_night_color(i, &mut bg);
        }
    }
    if i.cloud_alpha > 0.0 && !i.remix_world {
        let num3 = 1.0 - i.cloud_alpha * 0.9 * i.atmo;
        scale_rgb(&mut bg, num3);
    }
    if info.graveyard_influence > 0.0 && !i.remix_world {
        let num4 = 1.0 - info.graveyard_influence * 0.6;
        scale_rgb(&mut bg, num4);
    }
    if is_in_game_menu_or_is_server && !i.day_time {
        bg[0] = 35;
        bg[1] = 35;
        bg[2] = 35;
    }
    if info.corruption_biome_influence > 0.0 {
        let n = info.corruption_biome_influence.min_vanilla(1.0);
        let (mut r, mut g, mut b) = (bg[0] as i32, bg[1] as i32, bg[2] as i32);
        r -= (90.0 * n * (bg[0] as f32 / 255.0)) as i32;
        g -= (140.0 * n * (bg[1] as f32 / 255.0)) as i32;
        b -= (70.0 * n * (bg[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        fix_biome_darkness(i, &bg, &mut r, &mut g, &mut b);
        set_rgb(&mut bg, r, g, b);
        let (mut r, mut g, mut b) = (sun[0] as i32, sun[1] as i32, sun[2] as i32);
        r -= (100.0 * n * (sun[0] as f32 / 255.0)) as i32;
        g -= (100.0 * n * (sun[1] as f32 / 255.0)) as i32;
        b -= (0.0 * n * (sun[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        set_rgb(&mut sun, r, g, b);
    }
    if info.crimson_biome_influence > 0.0 {
        let n = info.crimson_biome_influence.min_vanilla(1.0);
        let (mut r, mut g, mut b) = (bg[0] as i32, bg[1] as i32, bg[2] as i32);
        // Vanilla scales the red loss by the green channel.
        r -= (40.0 * n * (bg[1] as f32 / 255.0)) as i32;
        g -= (110.0 * n * (bg[1] as f32 / 255.0)) as i32;
        b -= (140.0 * n * (bg[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        fix_biome_darkness(i, &bg, &mut r, &mut g, &mut b);
        set_rgb(&mut bg, r, g, b);
        let (mut r, mut g, mut b) = (sun[0] as i32, sun[1] as i32, sun[2] as i32);
        g -= (90.0 * n * (sun[1] as f32 / 255.0)) as i32;
        b -= (110.0 * n * (sun[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        set_rgb(&mut sun, r, g, b);
    }
    if info.jungle_biome_influence > 0.0 {
        let n = info.jungle_biome_influence.min_vanilla(1.0);
        let (mut r, mut g, mut b) = (bg[0] as i32, bg[1] as i32, bg[2] as i32);
        r -= (40.0 * n * (bg[0] as f32 / 255.0)) as i32;
        b -= (70.0 * n * (bg[2] as f32 / 255.0)) as i32;
        g = g.min(255);
        if g < 15 {
            g = 15;
        }
        r = r.min(255);
        if r < 15 {
            r = 15;
        }
        if b < 15 {
            b = 15;
        }
        fix_biome_darkness(i, &bg, &mut r, &mut g, &mut b);
        set_rgb(&mut bg, r, g, b);
        let (mut r, mut g, mut b) = (sun[0] as i32, sun[1] as i32, sun[2] as i32);
        r -= (30.0 * n * (sun[0] as f32 / 255.0)) as i32;
        b -= (10.0 * n * (sun[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        set_rgb(&mut sun, r, g, b);
    }
    if info.mushroom_biome_influence > 0.0 {
        // Not clamped to 1 in vanilla.
        let n = info.mushroom_biome_influence;
        let (mut r, mut g, mut b) = (bg[0] as i32, bg[1] as i32, bg[2] as i32);
        g -= (250.0 * n * (bg[1] as f32 / 255.0)) as i32;
        r -= (250.0 * n * (bg[0] as f32 / 255.0)) as i32;
        b -= (250.0 * n * (bg[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        fix_biome_darkness(i, &bg, &mut r, &mut g, &mut b);
        set_rgb(&mut bg, r, g, b);
        let (mut r, mut g, mut b) = (sun[0] as i32, sun[1] as i32, sun[2] as i32);
        g -= (10.0 * n * (sun[1] as f32 / 255.0)) as i32;
        r -= (30.0 * n * (sun[0] as f32 / 255.0)) as i32;
        b -= (10.0 * n * (sun[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        set_rgb(&mut sun, r, g, b);
        let (mut r, mut g, mut b) = (moon[0] as i32, moon[1] as i32, moon[2] as i32);
        // Vanilla crosses the channels here: green loses by red, red by green.
        g -= (140.0 * n * (moon[0] as f32 / 255.0)) as i32;
        r -= (170.0 * n * (moon[1] as f32 / 255.0)) as i32;
        b -= (190.0 * n * (moon[2] as f32 / 255.0)) as i32;
        floor15(&mut r, &mut g, &mut b);
        set_rgb(&mut moon, r, g, b);
    }
    let mut minimal_light: u8 = match i.moon_phase {
        4 => 11,
        3 | 5 => 13,
        2 | 6 => 15,
        1 | 7 => 17,
        0 => 19,
        _ => 15,
    };
    if i.dont_starve_world {
        // `DontStarveSeed.ModifyMinimumLightColorAtNight`.
        minimal_light = if i.moon_phase == 0 { 45 } else { 1 };
        if i.blood_moon {
            minimal_light = minimal_light.max(35);
        }
    }
    for c in &mut bg[..3] {
        if *c < minimal_light {
            *c = minimal_light;
        }
    }
    if info.blood_moon_active {
        for c in &mut bg[..3] {
            if *c < 25 {
                *c = 25;
            }
        }
    }
    let mut eclipse_light = i.eclipse_light;
    if i.eclipse && i.day_time {
        let num8: f32 = 1242.0;
        eclipse_light = (num / num8 as f64) as f32;
        if eclipse_light > 1.0 {
            eclipse_light = 1.0;
        }
    } else if eclipse_light > 0.0 {
        eclipse_light -= 0.01;
        if eclipse_light < 0.0 {
            eclipse_light = 0.0;
        }
    }
    if eclipse_light > 0.0 {
        let num9 = 1.0 - 0.925 * eclipse_light;
        let num10 = 1.0 - 0.96 * eclipse_light;
        let num11 = 1.0 - 1.0 * eclipse_light;
        let num12 = (bg[0] as f32 * num9) as i32;
        let num13 = (bg[1] as f32 * num10) as i32;
        let num14 = (bg[2] as f32 * num11) as i32;
        bg[0] = num12 as u8;
        bg[1] = num13 as u8;
        bg[2] = num14 as u8;
        sun[0] = 255;
        sun[1] = 127;
        sun[2] = 67;
        if bg[0] < 20 {
            bg[0] = 20;
        }
        if bg[1] < 10 {
            bg[1] = 10;
        }
        if !i.lighting_not_retro {
            if bg[0] < 20 {
                bg[0] = 20;
            }
            if bg[1] < 14 {
                bg[1] = 14;
            }
            if bg[2] < 6 {
                bg[2] = 6;
            }
        }
    }
    if (i.remix_world && !i.game_menu) || i.remix_world_gen {
        bg[0] = 1;
        bg[1] = 1;
        bg[2] = 1;
    }
    if i.lightning > 0.0 {
        for c in &mut bg[..3] {
            let v = lerp(*c as f32 / 255.0, 1.0, i.lightning);
            *c = byte_cast(v * 255.0);
        }
    }
    if !info.blood_moon_active {
        moon = WHITE;
    }
    if i.next_horizon_renderer {
        modify_horizon_light(i, &mut bg);
    }
    aurora_modify_tile_color(i, &mut bg, 0.08);
    SkyColors { sky: bg, sun, moon, tile: apply_color_of_the_skies_to_tiles(bg), eclipse_light }
}

/// `Main.ApplyColorOfTheSkiesToTiles` without `SkyManager.ProcessTileColor` (identity when no custom sky is active).
pub fn apply_color_of_the_skies_to_tiles(sky: [u8; 4]) -> [u8; 3] {
    let (r, g, b) = (sky[0] as i32, sky[1] as i32, sky[2] as i32);
    [((r + g + b + r * 7) / 10) as u8, ((r + g + b + g * 7) / 10) as u8, ((r + g + b + b * 7) / 10) as u8]
}

/// `Main.UpdateAtmosphereTransparencyToSkyColor(y)`: returns the new `Main.atmo` and the faded `ColorOfTheSkies`.
/// `y` is the screen centre in world pixels (`screenPosition.Y + screenHeight / 2` at `DoDraw`);
/// `game_menu_or_server` is `gameMenu || netMode == 2`.
pub fn update_atmosphere_transparency_to_sky_color(
    sky: [u8; 4],
    y: f32,
    max_tiles_x: i32,
    world_surface: f64,
    game_menu_or_server: bool,
) -> (f32, [u8; 4]) {
    let mut num = max_tiles_x as f32 / 4200.0;
    num *= num;
    let mut atmo = ((y / 16.0 - (65.0 + 10.0 * num)) as f64 / (world_surface / 5.0)) as f32;
    if atmo < 0.0 {
        atmo = 0.0;
    }
    if atmo > 1.0 {
        atmo = 1.0;
    }
    if game_menu_or_server {
        atmo = 1.0;
    }
    let mut c = sky;
    for v in &mut c[..3] {
        *v = byte_cast(*v as f32 * atmo);
    }
    if atmo as f64 <= 0.01 {
        c = BLACK;
    }
    (atmo, c)
}

/// `float` `if (x > max) x = max` as vanilla writes it (NaN passes through, unlike `f32::min`).
trait MinVanilla {
    fn min_vanilla(self, max: f32) -> f32;
}

impl MinVanilla for f32 {
    fn min_vanilla(self, max: f32) -> f32 {
        if self > max {
            max
        } else {
            self
        }
    }
}

/// `c.R = (byte)((float)(int)c.R * s)` for R, G and B.
fn scale_rgb(c: &mut [u8; 4], s: f32) {
    for v in &mut c[..3] {
        *v = byte_cast(*v as f32 * s);
    }
}

/// The `if (x < 15) x = 15;` triple after each biome subtraction.
fn floor15(r: &mut i32, g: &mut i32, b: &mut i32) {
    for v in [r, g, b] {
        if *v < 15 {
            *v = 15;
        }
    }
}

/// `c.R = (byte)r; ...` (int to byte: the low 8 bits).
fn set_rgb(c: &mut [u8; 4], r: i32, g: i32, b: i32) {
    c[0] = r as u8;
    c[1] = g as u8;
    c[2] = b as u8;
}

/// `DontStarveSeed.FixBiomeDarkness(ref bgColor, ref R, ref G, ref B)`: in a Constant world the biome tint can only
/// darken. `bg` is the colour before this biome's subtraction is stored.
fn fix_biome_darkness(i: &SkyInputs, bg: &[u8; 4], r: &mut i32, g: &mut i32, b: &mut i32) {
    if i.dont_starve_world {
        *r = (bg[0] as i32).min(*r) as u8 as i32;
        *g = (bg[1] as i32).min(*g) as u8 as i32;
        *b = (bg[2] as i32).min(*b) as u8 as i32;
    }
}

/// `DontStarveSeed.ModifyNightColor(ref bgColorToSet, ref moonColor)` (it does not change the moon): outside full moon,
/// the night sky fades to black at midnight and back.
fn dont_starve_modify_night_color(i: &SkyInputs, bg: &mut [u8; 4]) {
    if i.moon_phase != 0 {
        let from_value = (i.time / 32400.0) as f32;
        let value = *bg;
        let value2 = *bg;
        let amount = remap(from_value, 0.0, 0.5, 0.0, 1.0);
        let amount2 = remap(from_value, 0.5, 1.0, 0.0, 1.0);
        *bg = color_lerp(color_lerp(value, BLACK, amount), value2, amount2);
    }
}

/// `Main.HorizonPhase`.
pub fn horizon_phase(i: &SkyInputs) -> i32 {
    let mut num = i.moon_phase;
    if i.day_time && i.time < 27000.0 {
        num -= 1;
    }
    if num < 0 {
        num += 8;
    }
    num
}

/// `Main.ShouldDrawSurfaceBackground()`.
fn should_draw_surface_background(i: &SkyInputs) -> bool {
    let mut result = false;
    if (!i.remix_world || (i.game_menu && !i.remix_world_gen)) && (!i.remix_world_gen || !i.drunk_world_gen) {
        result = true;
    }
    if i.map_fullscreen {
        result = false;
    }
    result
}

/// `NextHorizonRenderer.GetVisibilities`: `(sunsetVisibility, sunriseVisibility)` (the celestial power is unused by
/// `ModifyHorizonLight`).
fn horizon_visibilities(i: &SkyInputs) -> (f32, f32) {
    let (s, r, _) = horizon_visibilities3(i);
    (s, r)
}

/// `NextHorizonRenderer.GetCelestialEffectPower` (Main.time, dayTime): the celestial body's fade, with the 1800-tick ramps.
pub fn celestial_effect_power(time: f64, day_time: bool) -> f32 {
    let num: f32 = 1800.0;
    let num2: f32 = 1800.0;
    let to_max: f32 = 0.0;
    if day_time {
        return remap(time as f32, 0.0, num * 2.0, 0.0, 1.0) * remap(time as f32, 54000.0 - num, 54000.0, 1.0, to_max);
    }
    remap(time as f32, 0.0, num2 * 2.0, 0.0, 1.0) * remap(time as f32, 32400.0 - num2, 32400.0, 1.0, 0.0)
}

/// `NextHorizonRenderer.GetVisibilities`: `(sunsetVisibility, sunriseVisibility, celestialVisibility)`.
pub fn horizon_visibilities3(i: &SkyInputs) -> (f32, f32, f32) {
    let celestial = celestial_effect_power(i.time, i.day_time);
    let (s, r) = horizon_visibilities_sun(i);
    (s, r, celestial)
}

fn horizon_visibilities_sun(i: &SkyInputs) -> (f32, f32) {
    let mut sunset_visibility: f32 = 1.0;
    let mut sunrise_visibility: f32 = 1.0;
    let mut num: f32 = 1.0;
    num *= i.atmo;
    let num2 = 1.0 - i.cloud_alpha;
    num *= num2 * num2;
    num *= 1.0 - i.smoothed_mushroom_light_influence;
    sunrise_visibility *= num;
    sunset_visibility *= num;
    let time = i.time as f32;
    let num3: f64 = 54000.0;
    if i.day_time {
        let from_min: f32 = 3600.0;
        let num4: i32 = 2700;
        let from_max: f32 = 10800.0;
        let num5: f32 = -10800.0;
        let num6: f32 = -3600.0;
        sunrise_visibility *= remap(time, 0.0, num4 as f32, 0.0, 1.0) * remap(time, from_min, from_max, 1.0, 0.0);
        let num7 = remap(time, num3 as f32 + num5, num3 as f32 + num6, 0.0, 1.0);
        let num8 = remap(time, num3 as f32 + num6, num3 as f32, 1.0, 0.0);
        sunset_visibility *= num7 * num8 * num8;
        if i.eclipse {
            sunset_visibility = 0.0;
            sunrise_visibility = 0.0;
        }
    } else {
        sunrise_visibility = 0.0;
        sunset_visibility = 0.0;
    }
    if i.game_menu && i.drunk_world_gen {
        sunset_visibility = 0.0;
        sunrise_visibility = 0.0;
    }
    (sunset_visibility, sunrise_visibility)
}

/// `SunGradients.Sunrises` (`Blue`, `Violet`, `Yellow`, `Aluminum`), middle entry (`gradient[15 / 2]`) of each:
/// `BlendColor(ref color, Color[] gradient, opacity)` only reads `gradient[gradient.Length / 2]`.
const SUNRISE_MIDDLES: [[u8; 4]; 4] =
    [[68, 144, 149, 255], [106, 92, 142, 255], [69, 92, 102, 255], [138, 95, 155, 255]];

/// `SunGradients.Sunsets` (`Blue`, `Dark`, `Pink`, `Red`), middle entries.
const SUNSET_MIDDLES: [[u8; 4]; 4] = [[171, 103, 125, 255], [47, 23, 45, 255], [173, 93, 145, 255], [64, 32, 45, 255]];

/// `NextHorizonRenderer.BlendColor(ref color, Color colorToChoose, opacity)`.
fn blend_color(color: &mut [u8; 4], choose: [u8; 4], opacity: f32) {
    if !(opacity <= 0.0) {
        let mut value2 = [0u8; 4];
        for k in 0..4 {
            value2[k] = color[k].max(choose[k]);
        }
        *color = color_lerp(*color, value2, opacity);
    }
}

/// `NextHorizonRenderer.ModifyHorizonLight(ref color)`: brightens the sky toward the sunset, then the sunrise gradient.
fn modify_horizon_light(i: &SkyInputs, color: &mut [u8; 4]) {
    if should_draw_surface_background(i) {
        let (sunset_visibility, sunrise_visibility) = horizon_visibilities(i);
        // HorizonPhase is 0-7 for moon phases 0-7, so the C# `%` and Rust `rem_euclid` agree.
        let index = horizon_phase(i).rem_euclid(4) as usize;
        blend_color(color, SUNSET_MIDDLES[index], sunset_visibility);
        blend_color(color, SUNRISE_MIDDLES[index], sunrise_visibility);
    }
}

/// `AuroraSky.ModifyTileColor(ref tileColor, intensity)` (applied to the sky colour by SetBackColor).
fn aurora_modify_tile_color(i: &SkyInputs, color: &mut [u8; 4], intensity: f32) {
    let opacity = i.aurora_opacity;
    // `MoonPhase.QuarterAtLeft` is 3.
    if !(opacity <= 0.0) && i.moon_phase != 3 {
        let mut last_sky_color = i.aurora_last_sky_color;
        last_sky_color[3] = 255;
        *color = color_lerp(*color, last_sky_color, opacity * intensity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_white() {
        // 27000: no daytime branch runs; the horizon visibilities are 0 at noon.
        let c = set_back_color(&SkyInputs::default());
        assert_eq!(c.sky, WHITE);
        assert_eq!(c.sun, WHITE);
        assert_eq!(c.moon, WHITE);
        assert_eq!(c.tile, [255, 255, 255]);
        assert_eq!(c.eclipse_light, 0.0);
    }

    #[test]
    fn midnight_full_moon() {
        // 16200 at night: num2 = 0, sky 5,5,5, raised to the full-moon minimum 19; the moon resets to white.
        let i = SkyInputs { time: 16200.0, day_time: false, ..SkyInputs::default() };
        let c = set_back_color(&i);
        assert_eq!(c.sky, [19, 19, 19, 255]);
        assert_eq!(c.moon, WHITE);
        assert_eq!(c.sun, WHITE);
        // (19 * 3 + 19 * 7) / 10.
        assert_eq!(c.tile, [19, 19, 19]);
        // Empty moon: minimum 11.
        let c = set_back_color(&SkyInputs { moon_phase: 4, ..i });
        assert_eq!(c.sky, [11, 11, 11, 255]);
    }

    #[test]
    fn dawn_with_sunrise_horizon() {
        // 6750: num2 = 0.5; sun (155, 165, 130), sky (140, 145, 145). Sunrise visibility
        // Remap(6750, 3600, 10800, 1, 0) = 0.5625; HorizonPhase = 0 - 1 + 8 = 7 -> Sunrise_Aluminum[7] =
        // (138, 95, 155).
        // Lerp toward max(sky, gradient) = (140, 145, 155): B = (int)(145 + 10 * 0.5625) = 150.
        let i = SkyInputs { time: 6750.0, ..SkyInputs::default() };
        let c = set_back_color(&i);
        assert_eq!(c.sun, [155, 165, 130, 255]);
        assert_eq!(c.sky, [140, 145, 150, 255]);
        // Sum 435: R (435 + 980) / 10, G (435 + 1015) / 10, B (435 + 1050) / 10.
        assert_eq!(c.tile, [141, 145, 148]);
        // Without the horizon renderer the sky stays as SetBackColor's formulas leave it.
        let c = set_back_color(&SkyInputs { next_horizon_renderer: false, ..i });
        assert_eq!(c.sky, [140, 145, 145, 255]);
    }

    #[test]
    fn blood_moon_tint() {
        // 8100 at night: num2 = 0.5; moon (210, 140, 155), sky (40 - 20 + 35, 25, 25).
        let info = InfoToSetBackColor { blood_moon_active: true, ..InfoToSetBackColor::default() };
        let i = SkyInputs { time: 8100.0, day_time: false, blood_moon: true, info, ..SkyInputs::default() };
        let c = set_back_color(&i);
        assert_eq!(c.moon, [210, 140, 155, 255]);
        assert_eq!(c.sky, [55, 25, 25, 255]);
        // Sum 105: R (105 + 385) / 10, G and B (105 + 175) / 10.
        assert_eq!(c.tile, [49, 28, 28]);
    }

    #[test]
    fn eclipse_fades_out() {
        // Not an eclipse any more: eclipseLight drops by 0.01 and still tints (sun becomes the eclipse orange).
        let i = SkyInputs { eclipse_light: 0.5, ..SkyInputs::default() };
        let c = set_back_color(&i);
        let e = 0.5f32 - 0.01;
        assert_eq!(c.eclipse_light, e);
        assert_eq!(c.sun, [255, 127, 67, 255]);
        // 255 * (1 - 0.925e), 255 * (1 - 0.96e), 255 * (1 - e): 139, 135, 130.
        let r = (255.0 * (1.0 - 0.925 * e)) as u8;
        let g = (255.0 * (1.0 - 0.96 * e)) as u8;
        let b = (255.0 * (1.0 - 1.0 * e)) as u8;
        assert_eq!(c.sky, [r, g, b, 255]);
    }

    #[test]
    fn atmosphere_fade() {
        let (atmo, c) = update_atmosphere_transparency_to_sky_color(WHITE, 0.0, 4200, 300.0, false);
        assert_eq!(atmo, 0.0);
        assert_eq!(c, BLACK);
        let (atmo, c) = update_atmosphere_transparency_to_sky_color([200, 100, 50, 255], 0.0, 4200, 300.0, true);
        assert_eq!(atmo, 1.0);
        assert_eq!(c, [200, 100, 50, 255]);
    }
}
