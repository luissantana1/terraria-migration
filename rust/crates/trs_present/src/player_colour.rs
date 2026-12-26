//! Plan 69 (7e1 part 2b): the colours of `PlayerDrawSet.BoringSetup` (vanilla `DataStructures/PlayerDrawSet.cs`): the defaults
//! at lines 421-457 (the lighting samples, `GetImmuneAlpha` / `GetImmuneAlphaPure` of the skin, hair, eyes and armour
//! colours), the armour branches of the head, body and legs chains (519-811: only the six that set a colour), the hat-rack
//! and display-doll blocks (902-930; the display-doll path is not ported), the mouse-text and ghost tints (938-968) and the
//! shadow block (970-980).
//!
//! Inputs are explicit, as the probe prints them (csharp/spike/headless/DrawRecordProbe.cs, `[draw-input]` and
//! `[draw-color]`): the packed colours of the player, the immune state, the mouse-text pulse, the ghost fade, the hair colour
//! `GetHairColor()` (its dye shader is 7g; the probe passes its output), and the raw light vectors at the six sample tiles
//! (`Lighting.GetColorClamped` reads them). The sample tiles themselves are computed here from the draw position, with
//! BoringSetup's own expressions, so the checker can compare them with the probe's.
//!
//! Not in this module (listed, not masked): the glow colours and glow masks (the layers read them: 7e2 and 7g), and the
//! `Lighting.gameMenu` stub (the probe runs with the menu off, so `GetColorClamped` takes the engine's vector).

use crate::player_buffs::BuffTint;
use crate::player_drawset::Unported;

/// `Microsoft.Xna.Framework.Color`: four bytes, `PackedValue` = R | G << 8 | B << 16 | A << 24.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// `Color.Transparent` (all zero).
pub const TRANSPARENT: Rgba = Rgba { r: 0, g: 0, b: 0, a: 0 };
/// `Color.White`.
pub const WHITE: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };

impl Rgba {
    pub fn from_packed(p: u32) -> Self {
        Rgba { r: p as u8, g: (p >> 8) as u8, b: (p >> 16) as u8, a: (p >> 24) as u8 }
    }

    pub fn packed(self) -> u32 {
        self.r as u32 | (self.g as u32) << 8 | (self.b as u32) << 16 | (self.a as u32) << 24
    }

    /// `Color.ToVector3`: each channel over 255, as floats.
    pub fn to_vector3(self) -> [f32; 3] {
        [self.r as f32 / 255f32, self.g as f32 / 255f32, self.b as f32 / 255f32]
    }
}

/// `new Color(Vector3)` (the engine's constructor from a float vector): each channel times 255, stored as a byte.
/// The probe's sweep checks this against vanilla's colours (see the checker's notes in plan 69).
pub fn color_from_vector3(v: [f32; 3]) -> Rgba {
    Rgba {
        r: (v[0] * 255f32) as u8,
        g: (v[1] * 255f32) as u8,
        b: (v[2] * 255f32) as u8,
        a: 255,
    }
}

/// `Color.Multiply(Color, float)`: each channel times the scale, truncated to a byte (alpha included).
pub fn multiply(c: Rgba, scale: f32) -> Rgba {
    Rgba {
        r: (c.r as f32 * scale) as u8,
        g: (c.g as f32 * scale) as u8,
        b: (c.b as f32 * scale) as u8,
        a: (c.a as f32 * scale) as u8,
    }
}

/// `Lighting.GetColorClamped(x, y, oldColor)` with the vector the engine gives at (x, y): the vector's components are
/// clamped to 1, multiplied by the colour's vector, and converted to a colour (`Main.gameMenu` is off).
pub fn color_clamped(light: [f32; 3], old: Rgba) -> Rgba {
    let ov = old.to_vector3();
    let clamped = [light[0].min(1f32), light[1].min(1f32), light[2].min(1f32)];
    color_from_vector3([clamped[0] * ov[0], clamped[1] * ov[1], clamped[2] * ov[2]])
}

/// `Lighting.GetColor(x, y)` of the raw vector: `new Color(vector * GlobalBrightness)` (1.2), each channel times 255,
/// clamped (the same conversion as `trs_world`'s `LightView::color`).
pub fn lighting_get_color(light: [f32; 3]) -> Rgba {
    let k = 1.2f32 * 255f32;
    let ch = |v: f32| ((v * k) as i32).clamp(0, 255) as u8;
    Rgba { r: ch(light[0]), g: ch(light[1]), b: ch(light[2]), a: 255 }
}

/// The player fields the colours read (the probe prints each on `[draw-input]` / `[draw-color]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColourInput {
    /// `GetHairColor()` (`GameShaders.Hair.GetColor` of the light sample: the shader is 7g; the probe passes its output).
    pub hair_color_in: u32,
    pub eye_color: u32,
    pub skin_color: u32,
    pub shirt_color: u32,
    pub under_shirt_color: u32,
    pub pants_color: u32,
    pub shoe_color: u32,
    /// `immuneAlpha` and `shimmerTransparency` (the immune state of `GetImmuneAlpha`).
    pub immune_alpha: i32,
    pub shimmer_transparency: f32,
    /// `Main.mouseTextColor` (the pulse of the mouse text, 0..255) and `ghostFade`.
    pub mouse_text_color: i32,
    pub ghost_fade: f32,
    /// `isHatRackDoll`, `isDisplayDollOrInanimate` (the display path is not ported), `isFullbright`.
    pub is_hat_rack_doll: bool,
    pub is_display_doll: bool,
    pub is_fullbright: bool,
    /// The ghost costume; the credits' player, who has his own colours and an opacity (1 when off); the shroomite and vortex stealth, and held item 3106 (its stealth branch).
    pub social_ghost: bool,
    pub social_ignore_light: bool,
    pub opacity_for_animation: f32,
    pub shroomite_stealth: bool,
    pub set_vortex: bool,
    pub held_type: i32,
    /// `Player.stealth` and `Main.gFade`.
    pub stealth: f32,
    pub g_fade: u8,
    /// What his buffs do to the colours, and `GetHairColor(false)`.
    pub buff_tint: Option<crate::player_buffs::BuffTint>,
    pub hair_color_unlit: u32,
    /// The raw light vector at each sample tile (vanilla's `ILightingEngine.GetColor`), in the order of [`ColourSamples`].
    pub light_eye: [f32; 3],
    pub light_body: [f32; 3],
    pub light_legs: [f32; 3],
    pub light_armor_head: [f32; 3],
    pub light_armor_body: [f32; 3],
    pub light_armor_legs: [f32; 3],
}

/// The sample tiles of BoringSetup, as vanilla computes them (`Lighting.GetColorClamped(...)` arguments). The eyes, body
/// and legs divide the double by 16.0; the armour ones divide the int cast by 16 (integer division). For a positive draw
/// position the two forms agree; both are computed as vanilla writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourSamples {
    pub x: i32,
    pub eye_y: i32,
    pub body_y: i32,
    pub legs_y: i32,
    pub armor_head_y: i32,
    pub armor_body_y: i32,
    pub armor_legs_y: i32,
}

/// The player's size and the draw state the colours read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColourArgs {
    /// `Position` (after the mount height adjustment; the front section's `FrontDraw.position`).
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub shadow: f32,
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    /// `hideEntirePlayer` and `hideEntirePlayerExceptHelmetsAndFaceAccessories` (set by the mounts, PlayerDrawSet.cs 1827-1912).
    pub hide_entire_player: bool,
    pub hide_except_helmets: bool,
}

/// The colours of the draw set (the fields BoringSetup sets; the glow colours are not here).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerColours {
    pub hair: Rgba,
    pub eye_whites: Rgba,
    pub eyes: Rgba,
    pub head: Rgba,
    pub body_skin: Rgba,
    pub legs: Rgba,
    pub shirt: Rgba,
    pub under_shirt: Rgba,
    pub pants: Rgba,
    pub shoes: Rgba,
    pub armor_head: Rgba,
    pub armor_body: Rgba,
    pub armor_legs: Rgba,
    pub mount: Rgba,
    pub floating_tube: Rgba,
    pub display_doll_skin: Rgba,
}

/// `Player.GetImmuneAlpha(newColor, alphaReduction)` (vanilla Player.cs 54944).
pub fn get_immune_alpha(c: Rgba, immune_alpha: i32, shimmer: f32, alpha_reduction: f32) -> Rgba {
    let mut num = (255 - immune_alpha) as f32 / 255f32;
    if alpha_reduction > 0f32 {
        num *= 1f32 - alpha_reduction;
    }
    if shimmer > 0f32 {
        if (shimmer as f64) >= 0.8 {
            return TRANSPARENT;
        }
        num *= 1f32 - shimmer;
        num *= 1f32 - shimmer;
        num *= 1f32 - shimmer;
    }
    if immune_alpha > 125 {
        return TRANSPARENT;
    }
    multiply(c, num)
}

/// `Player.GetImmuneAlphaPure(newColor, alphaReduction)` (vanilla Player.cs 54968): no immune cut-off, one shimmer factor.
pub fn get_immune_alpha_pure(c: Rgba, immune_alpha: i32, shimmer: f32, alpha_reduction: f32) -> Rgba {
    let mut num = (255 - immune_alpha) as f32 / 255f32;
    if alpha_reduction > 0f32 {
        num *= 1f32 - alpha_reduction;
    }
    if shimmer > 0f32 {
        num *= 1f32 - shimmer;
    }
    multiply(c, num)
}

/// The sample tiles of BoringSetup for a draw position (`Position`), with the player's width and height.
pub fn sample_tiles(position: [f32; 2], width: i32, height: i32) -> ColourSamples {
    let px = position[0] as f64;
    let py = position[1] as f64;
    let w = width as f64;
    let h = height as f64;
    ColourSamples {
        x: ((px + w * 0.5) as i32) / 16,
        eye_y: ((py + h * 0.25) / 16.0) as i32,
        body_y: ((py + h * 0.5) / 16.0) as i32,
        legs_y: ((py + h * 0.75) / 16.0) as i32,
        armor_head_y: ((py + h * 0.25) as i32) / 16,
        armor_body_y: ((py + h * 0.5) as i32) / 16,
        armor_legs_y: ((py + h * 0.75) as i32) / 16,
    }
}

/// `(byte)(62.5f * (float)(1 + num))` as vanilla casts it (num is 3 in vanilla's BoringSetup: the switches' increments are
/// overwritten by `num2 = num3 = num4 = num5 = 3`, PlayerDrawSet.cs 515-518).
fn armor_brightness(num: i32) -> u8 {
    (62.5f32 * (1 + num) as f32) as u8
}

/// `PlayerDrawHelper.DISPLAY_DOLL_DEFAULT_SKIN_COLOR`.
const DISPLAY_DOLL_SKIN: Rgba = Rgba { r: 163, g: 121, b: 92, a: 255 };

/// `PlayerDrawSet.BoringSetup`'s colour section, in vanilla's order.
pub fn colours(i: &ColourInput, a: &ColourArgs) -> Result<PlayerColours, Unported> {
    let im = i.immune_alpha;
    let sh = i.shimmer_transparency;
    let mut shadow = a.shadow;
    let skin = Rgba::from_packed(i.skin_color);

    // Defaults (PlayerDrawSet.cs 421-457).
    let mut c = PlayerColours::default();
    c.hair = get_immune_alpha(Rgba::from_packed(i.hair_color_in), im, sh, shadow);
    c.eye_whites = get_immune_alpha(color_clamped(i.light_eye, WHITE), im, sh, shadow);
    c.eyes = get_immune_alpha(color_clamped(i.light_eye, Rgba::from_packed(i.eye_color)), im, sh, shadow);
    c.head = get_immune_alpha(color_clamped(i.light_eye, skin), im, sh, shadow);
    c.body_skin = get_immune_alpha(color_clamped(i.light_body, skin), im, sh, shadow);
    c.legs = get_immune_alpha(color_clamped(i.light_legs, skin), im, sh, shadow);
    c.shirt = get_immune_alpha_pure(color_clamped(i.light_body, Rgba::from_packed(i.shirt_color)), im, sh, shadow);
    c.under_shirt = get_immune_alpha_pure(color_clamped(i.light_body, Rgba::from_packed(i.under_shirt_color)), im, sh, shadow);
    c.pants = get_immune_alpha_pure(color_clamped(i.light_legs, Rgba::from_packed(i.pants_color)), im, sh, shadow);
    c.shoes = get_immune_alpha_pure(color_clamped(i.light_legs, Rgba::from_packed(i.shoe_color)), im, sh, shadow);
    c.armor_head = get_immune_alpha_pure(color_clamped(i.light_armor_head, WHITE), im, sh, shadow);
    c.armor_body = get_immune_alpha_pure(color_clamped(i.light_armor_body, WHITE), im, sh, shadow);
    // colorMount is taken here, before the armour branches (vanilla line 457): it keeps the default body armour colour.
    c.mount = c.armor_body;
    c.armor_legs = get_immune_alpha_pure(color_clamped(i.light_armor_legs, WHITE), im, sh, shadow);
    c.floating_tube = get_immune_alpha_pure(color_clamped(i.light_armor_legs, WHITE), im, sh, shadow);
    c.display_doll_skin = c.body_skin;

    // The armour branches that set a colour (PlayerDrawSet.cs 519-811). num2..num5 are 3 (515-518); the brightness bytes:
    // b5 and b8 use num5, b6, b10 and b13 num4, b14 is (byte)(127 * (1 + num5)) (an int, truncated to a byte).
    let num = 3;
    let b_armor = armor_brightness(num); // b5 = b6 = b8 = b10 = b13 = 250
    let b14 = (127 * (1 + num)) as u8; // 252 after the byte truncation (508)
    // Head chain (521-640): 189 sets the head armour (b5), 171 the same (b6).
    if a.head == 189 {
        c.armor_head = get_immune_alpha_pure(Rgba { r: b_armor, g: b_armor, b: b_armor, a: 255 }, im, sh, shadow);
    } else if a.head == 171 {
        c.armor_head = get_immune_alpha_pure(Rgba { r: b_armor, g: b_armor, b: b_armor, a: 255 }, im, sh, shadow);
    }
    // Body chain (641-745): 190 sets the body armour (b8), 177 the same (b10).
    if a.body == 190 {
        c.armor_body = get_immune_alpha_pure(Rgba { r: b_armor, g: b_armor, b: b_armor, a: 255 }, im, sh, shadow);
    } else if a.body == 177 {
        c.armor_body = get_immune_alpha_pure(Rgba { r: b_armor, g: b_armor, b: b_armor, a: 255 }, im, sh, shadow);
    }
    // Legs chain (746-805): 112 sets the legs armour (b13), 130 the brightness b14.
    if a.legs == 112 {
        c.armor_legs = get_immune_alpha_pure(Rgba { r: b_armor, g: b_armor, b: b_armor, a: 255 }, im, sh, shadow);
    } else if a.legs == 130 {
        c.armor_legs = get_immune_alpha_pure(Rgba { r: b14, g: b14, b: b14, a: 255 }, im, sh, shadow);
    }

    // Hat-rack doll (902-913): the skin and hair colours are transparent.
    if i.is_hat_rack_doll {
        c.legs = TRANSPARENT;
        c.body_skin = TRANSPARENT;
        c.head = TRANSPARENT;
        c.hair = TRANSPARENT;
        c.eyes = TRANSPARENT;
        c.eye_whites = TRANSPARENT;
    }

    // Display doll (914-932).
    if i.is_display_doll && i.is_fullbright {
        for v in [&mut c.head, &mut c.body_skin, &mut c.legs, &mut c.eyes, &mut c.eye_whites, &mut c.armor_head, &mut c.armor_body, &mut c.armor_legs] {
            *v = WHITE;
        }
        c.display_doll_skin = DISPLAY_DOLL_SKIN;
    } else if i.is_display_doll {
        c.display_doll_skin = get_immune_alpha_pure(color_clamped(i.light_armor_body, DISPLAY_DOLL_SKIN), im, sh, shadow);
    }
    // Not a display doll (934-980): the mouse-text and ghost tints of the armour, then the shadow block.
    let doll = i.is_display_doll;
    if !doll && (a.head == 80 || a.head == 79 || a.head == 78 || a.head == 283) && a.body == 51 && a.legs == 47 {
        let mut num11 = i.mouse_text_color as f32 / 200f32 - 0.3f32;
        if shadow != 0f32 {
            num11 = 0f32;
        }
        tint_rgb(&mut c.armor_head, num11);
        tint_rgb(&mut c.armor_body, num11);
        tint_rgb(&mut c.armor_legs, num11);
    }
    if !doll && a.head == 193 && a.body == 194 && a.legs == 134 {
        let mut num12 = 0.6f32 - i.ghost_fade * 0.3f32;
        if shadow != 0f32 {
            num12 = 0f32;
        }
        tint_rgb(&mut c.armor_head, num12);
        tint_rgb(&mut c.armor_body, num12);
        tint_rgb(&mut c.armor_legs, num12);
    }
    // The buffs' tint (1413-1486).
    match i.buff_tint {
        None => {}
        Some(BuffTint::Unlit) => {
            let lit = |v: u32| get_immune_alpha(Rgba::from_packed(v), im, sh, shadow);
            let white = get_immune_alpha(WHITE, im, sh, shadow);
            (c.eye_whites, c.armor_head, c.armor_body, c.armor_legs) = (white, white, white, white);
            (c.eyes, c.hair, c.head, c.body_skin, c.legs) = (lit(i.eye_color), lit(i.hair_color_unlit), lit(i.skin_color), lit(i.skin_color), lit(i.skin_color));
            (c.shirt, c.under_shirt, c.pants, c.shoes) = (lit(i.shirt_color), lit(i.under_shirt_color), lit(i.pants_color), lit(i.shoe_color));
        }
        Some(BuffTint::Factor(k)) => {
            for v in [&mut c.eye_whites, &mut c.eyes, &mut c.hair, &mut c.head, &mut c.body_skin, &mut c.shirt, &mut c.under_shirt, &mut c.pants, &mut c.legs, &mut c.shoes, &mut c.armor_head, &mut c.armor_body, &mut c.armor_legs] {
                *v = Rgba { r: (v.r as f32 * k[0]) as u8, g: (v.g as f32 * k[1]) as u8, b: (v.b as f32 * k[2]) as u8, a: v.a };
            }
        }
    }
    // The ghost costume (`socialGhost`, Player.cs 37392; PlayerDrawSet.cs 1489): only the clothes, half seen through.
    if i.social_ghost || (matches!(a.head, 101 | 156) && a.body == 66 && a.legs == 55) {
        for v in [&mut c.eye_whites, &mut c.eyes, &mut c.hair, &mut c.head, &mut c.body_skin, &mut c.shirt, &mut c.under_shirt, &mut c.pants, &mut c.shoes, &mut c.legs, &mut c.display_doll_skin] {
            *v = TRANSPARENT;
        }
        for v in [&mut c.armor_head, &mut c.armor_body, &mut c.armor_legs] {
            v.a = v.a.min(i.g_fade);
        }
    }
    // The player on a stage (1518-1561): his own colours whatever the light; then what an animation leaves of him.
    if i.social_ignore_light || i.opacity_for_animation != 1f32 {
        let k = if i.opacity_for_animation != 1f32 { i.opacity_for_animation * i.opacity_for_animation } else { 1f32 };
        let own = |v: u32| multiply(Rgba::from_packed(v), k);
        (c.eye_whites, c.eyes, c.hair) = (multiply(WHITE, k), own(i.eye_color), own(i.hair_color_unlit));
        (c.head, c.body_skin, c.legs) = (own(i.skin_color), own(i.skin_color), own(i.skin_color));
        (c.shirt, c.under_shirt, c.pants, c.shoes) = (own(i.shirt_color), own(i.under_shirt_color), own(i.pants_color), own(i.shoe_color));
        let mut armor = WHITE;
        if i.opacity_for_animation != 1f32 {
            shadow = 1f32 - i.opacity_for_animation;
            armor = get_immune_alpha(WHITE, im, sh, shadow);
        }
        (c.armor_head, c.armor_body, c.armor_legs) = (armor, armor, armor);
        if doll {
            c.display_doll_skin = multiply(DISPLAY_DOLL_SKIN, k);
        }
    }
    if let Some((tint, fade)) = stealth_tint(i, shadow) {
        for v in [&mut c.armor_head, &mut c.armor_body, &mut c.armor_legs] {
            *v = match tint {
                Tint::Parts(k, blue) => Rgba { r: (v.r as f32 * k) as u8, g: (v.g as f32 * k) as u8, b: (v.b as f32 * blue) as u8, a: (v.a as f32 * k) as u8 },
                Tint::Colour(t) => {
                    let m = |x: u8, y: u8| ((i32::from(x) * i32::from(y)) as f32 / 255f32) as u8;
                    Rgba { r: m(v.r, t.r), g: m(v.g, t.g), b: m(v.b, t.b), a: m(v.a, t.a) }
                }
            };
        }
        for v in [&mut c.eye_whites, &mut c.eyes, &mut c.hair, &mut c.head, &mut c.body_skin, &mut c.shirt, &mut c.under_shirt, &mut c.pants, &mut c.shoes, &mut c.legs, &mut c.mount, &mut c.floating_tube, &mut c.display_doll_skin] {
            *v = multiply(*v, fade);
        }
    }
    if shadow > 0f32 {
        c.legs = TRANSPARENT;
        c.body_skin = TRANSPARENT;
        c.head = TRANSPARENT;
        c.hair = TRANSPARENT;
        c.eyes = TRANSPARENT;
        c.eye_whites = TRANSPARENT;
    }
    // The mounts that hide the player (PlayerDrawSet.cs 1688-1698): the except-helmets block first, then the hide block.
    // Their chained assignments set the listed colours to Color.Transparent (the glow colours are not here).
    if a.hide_except_helmets {
        c.display_doll_skin = TRANSPARENT;
        c.legs = TRANSPARENT;
        c.shoes = TRANSPARENT;
        c.pants = TRANSPARENT;
        c.under_shirt = TRANSPARENT;
        c.shirt = TRANSPARENT;
        c.body_skin = TRANSPARENT;
        c.eyes = TRANSPARENT;
        c.eye_whites = TRANSPARENT;
        c.armor_legs = TRANSPARENT;
        c.armor_body = TRANSPARENT;
    }
    if a.hide_entire_player {
        c.display_doll_skin = TRANSPARENT;
        c.legs = TRANSPARENT;
        c.shoes = TRANSPARENT;
        c.pants = TRANSPARENT;
        c.under_shirt = TRANSPARENT;
        c.shirt = TRANSPARENT;
        c.body_skin = TRANSPARENT;
        c.head = TRANSPARENT;
        c.hair = TRANSPARENT;
        c.eyes = TRANSPARENT;
        c.eye_whites = TRANSPARENT;
        c.armor_legs = TRANSPARENT;
        c.armor_body = TRANSPARENT;
        c.armor_head = TRANSPARENT;
    }
    Ok(c)
}

/// What stealth does to the armour's colours: a factor for red, green and alpha and one for blue, or a colour.
enum Tint {
    Parts(f32, f32),
    Colour(Rgba),
}

/// The stealth of the Psycho Knife (3106), Shroomite and Vortex armour (PlayerDrawSet.cs 1563-1680): the armour's tint, and the factor of every other colour.
fn stealth_tint(i: &ColourInput, shadow: f32) -> Option<(Tint, f32)> {
    let mixed = i.held_type == 3106 || i.shroomite_stealth;
    if !mixed && !i.set_vortex {
        return None;
    }
    let mut k = i.stealth.max(0.03f32);
    let blue = (1f32 + k * 10f32) / 11f32;
    if !(k < 1f32 - shadow) && shadow > 0f32 {
        k = shadow * 0.5f32;
    }
    let tint = if mixed {
        Tint::Parts(k, blue)
    } else {
        let to = |v: f32| ((1f32 + (v - 1f32) * (1f32 - k)).clamp(0f32, 1f32) * 255f32) as u8;
        Tint::Colour(Rgba { r: to(0f32), g: to(0.12f32), b: to(0.16f32), a: to(0f32) })
    };
    Some((tint, k * k))
}

/// `drawinfo.stealth`, and the factor of the glow colours.
pub fn stealth_of(i: &ColourInput, shadow: f32) -> (f32, f32) {
    match stealth_tint(i, shadow) {
        None => (1f32, 1f32),
        Some((Tint::Parts(_, blue), fade)) => (blue, fade),
        Some((Tint::Colour(_), fade)) => (fade.sqrt(), fade),
    }
}

/// `colorX.R = (byte)((float)(int)colorX.R * k)` for R, G and B (alpha is not changed).
fn tint_rgb(c: &mut Rgba, k: f32) {
    c.r = (c.r as f32 * k) as u8;
    c.g = (c.g as f32 * k) as u8;
    c.b = (c.b as f32 * k) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(head: i32, body: i32, legs: i32) -> ColourArgs {
        ColourArgs { position: [400.0, 300.0], width: 20, height: 42, shadow: 0.0, head, body, legs, hide_entire_player: false, hide_except_helmets: false }
    }

    fn input() -> ColourInput {
        ColourInput {
            hair_color_in: 0xFF10_2030,
            eye_color: 0xFF40_5060,
            skin_color: 0xFF70_8090,
            shirt_color: 0xFFA0_B0C0,
            under_shirt_color: 0xFF01_0203,
            pants_color: 0xFF0A_0B0C,
            shoe_color: 0xFF0D_0E0F,
            light_eye: [1.0, 0.5, 0.25],
            light_body: [0.5, 0.5, 0.5],
            light_legs: [0.25, 0.25, 0.25],
            light_armor_head: [1.0, 1.0, 1.0],
            light_armor_body: [1.0, 1.0, 1.0],
            light_armor_legs: [1.0, 1.0, 1.0],
            opacity_for_animation: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn packed_round_trip() {
        let c = Rgba::from_packed(0xFF10_2030);
        assert_eq!(c, Rgba { r: 0x30, g: 0x20, b: 0x10, a: 0xFF });
        assert_eq!(c.packed(), 0xFF10_2030);
    }

    #[test]
    fn immune_alpha_identity_and_cut_off() {
        let c = Rgba { r: 200, g: 100, b: 50, a: 255 };
        assert_eq!(get_immune_alpha(c, 0, 0.0, 0.0), c);
        assert_eq!(get_immune_alpha_pure(c, 0, 0.0, 0.0), c);
        // immuneAlpha above 125 makes GetImmuneAlpha transparent; the pure form only scales.
        assert_eq!(get_immune_alpha(c, 130, 0.0, 0.0), TRANSPARENT);
        assert_ne!(get_immune_alpha_pure(c, 130, 0.0, 0.0), TRANSPARENT);
        // shimmer at 0.8 or more makes GetImmuneAlpha transparent.
        assert_eq!(get_immune_alpha(c, 0, 0.8, 0.0), TRANSPARENT);
    }

    #[test]
    fn clamped_light_scales_the_colour() {
        // light 1.0 keeps the colour; light 0.5 halves it (within the byte truncation); above 1 clamps to 1.
        assert_eq!(color_clamped([1.0, 1.0, 1.0], WHITE), WHITE);
        assert_eq!(color_clamped([2.0, 2.0, 2.0], WHITE), WHITE);
        let half = color_clamped([0.5, 0.5, 0.5], WHITE);
        assert_eq!((half.r, half.g, half.b), (127, 127, 127));
    }

    #[test]
    fn sample_tiles_match_the_probe_expressions() {
        // Position (400, 300), width 20, height 42: x = 410 / 16 = 25; eye 310.5 / 16 = 19; body 321 / 16 = 20; legs 331.5 / 16 = 20.
        let s = sample_tiles([400.0, 300.0], 20, 42);
        assert_eq!((s.x, s.eye_y, s.body_y, s.legs_y), (25, 19, 20, 20));
        assert_eq!((s.armor_head_y, s.armor_body_y, s.armor_legs_y), (19, 20, 20));
    }

    #[test]
    fn armour_branches_set_the_fixed_brightness() {
        // Head 189: the head armour is the gray 250 (b5 with num5 = 3); legs 130 is the gray 252 (b14 = 508 as a byte).
        let c = colours(&input(), &args(189, -1, -1)).unwrap();
        assert_eq!(c.armor_head, Rgba { r: 250, g: 250, b: 250, a: 255 });
        let c = colours(&input(), &args(-1, -1, 130)).unwrap();
        assert_eq!(c.armor_legs, Rgba { r: 252, g: 252, b: 252, a: 255 });
        // colorMount keeps the default body armour, not the branch's colour (vanilla line 457).
        let c = colours(&input(), &args(-1, 190, -1)).unwrap();
        assert_eq!(c.armor_body, Rgba { r: 250, g: 250, b: 250, a: 255 });
        assert_eq!(c.mount, Rgba { r: 255, g: 255, b: 255, a: 255 });
    }

    #[test]
    fn a_shadow_and_a_ghost_costume_have_no_skin() {
        let mut a = args(-1, -1, -1);
        a.shadow = 0.5;
        let c = colours(&input(), &a).unwrap();
        assert_eq!(c.body_skin, TRANSPARENT);
        assert_eq!(c.hair, TRANSPARENT);
        let i = ColourInput { g_fade: 100, ..input() };
        let c = colours(&i, &args(101, 66, 55)).unwrap();
        assert_eq!((c.body_skin, c.armor_body), (TRANSPARENT, Rgba { r: 255, g: 255, b: 255, a: 100 }));
    }

    #[test]
    fn a_mannequin_has_skin_of_its_own() {
        let i = ColourInput { is_display_doll: true, ..input() };
        assert_eq!(colours(&i, &args(-1, -1, -1)).unwrap().display_doll_skin, DISPLAY_DOLL_SKIN);
    }

    #[test]
    fn stealth_fades_the_skin_more_than_the_armour() {
        let i = ColourInput { shroomite_stealth: true, stealth: 0.5, ..input() };
        let c = colours(&i, &args(-1, -1, -1)).unwrap();
        // Armour: red, green and alpha by 0.5, blue by 6/11; the rest by 0.25.
        assert_eq!(c.armor_body, Rgba { r: 127, g: 127, b: 139, a: 127 });
        assert_eq!(c.mount.a, 63);
        assert_eq!(stealth_of(&i, 0.0), (6.0 / 11.0, 0.25));
        assert_eq!(stealth_of(&input(), 0.0), (1.0, 1.0));
    }
}
