//! The generic projectile draw (plan 69, 7d1): the part of vanilla's `Main.DrawProjDirect` (pristine Main.cs 28421-35770)
//! that every projectile without a per-type case takes, in vanilla's call order and float order.
//!
//! Ported here:
//! * the projectile colour (`Lighting.GetColor` at the centre, or at the owner's `MountedCenter` for `usesOwnerLight`;
//!   type 14 white), Main.cs 30158-30166; the light values are inputs, so a check feeds both sides the same light;
//! * the offsets `num151`, `num152`, `num153` (30167-30618, every per-type line of them: they are plain assignments);
//! * the `SpriteEffects` (30619-30627) and the `aiStyle` 1 `PhoenixQuivered` sparkle (30628-30645, `Extra_91`);
//! * the final `else` branch's shared draws: the frame draw of `projFrames > 1` (35048-35258, the draw at 35161) and the
//!   single-sheet draw of a non-bobber with its glow mask (35567-35624: the `ownerHitCheck` facing under reversed gravity, the
//!   body, `GlowMask[glowMask]` in `(250, 250, 250, alpha)`);
//! * `Projectile.GetAlpha`'s generic part (Projectile.cs 80624-80631, the `aiStyle` 1 features, and the tail 81524-81539).
//!
//! Not ported (7d3-7d6): every per-type case of `DrawProjDirect` and of `GetAlpha`. [`route`] names the first case a
//! projectile can take (the generated [`crate::proj_draw_tables::draw_case`] / `alpha_case`, a conservative reading of
//! vanilla's conditions); [`draw`] draws nothing for such a projectile and returns the route.
//! `flag` (the display-doll flag) is false: the world's projectiles never have it.

use trs_render::{Blend, Sprite, TextureId};

use crate::npc_draw::{clerp, cmul, Rgba};
use crate::proj_draw_tables::{alpha_case, draw_case, proj_frames};

/// One entry of a projectile's trail (snapshot version 10, the trail side table): `oldPos[k]`, `oldRot[k]`,
/// `oldSpriteDirection[k]`, newest first as vanilla's arrays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjTrailPoint {
    pub pos: [f32; 2],
    pub rot: f32,
    pub sprite_direction: i32,
}

/// The owner's state the projectile draws read through `Main.player[proj.owner]` (plan 69, 7d2; snapshot version 10: the
/// player's entity row and its player side-table row). Checked against pristine `DrawProjDirect` (Main.cs 28421-35770),
/// the `DrawProj_*` methods, `DrawProjWithStarryTrail`, `DrawWhip` (`Projectile.FillWhipControlPoints`), `DrawKite`,
/// `DrawContinuousTrail`, `Projectile.GetAlpha`, `GetLastPrismHue`, `GetFairyQueenWeaponsColorFull` and
/// `AI_019_Spears_GetExtensionHitbox`. [`ProjOwner::default`] is a fresh `Player` (what `Main.player[255]`, the world's
/// owner slot, holds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjOwner {
    /// The slot (`whoAmI`).
    pub index: i32,
    /// `position`, `width`, `height`, `velocity`, `direction`, `gravDir`, `dead` (the entity row).
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub velocity: [f32; 2],
    pub direction: i32,
    pub grav_dir: f32,
    pub dead: bool,
    /// `MountedCenter`, `gfxOffY`, `fullRotation`.
    pub mounted_center: [f32; 2],
    pub gfx_off_y: f32,
    pub full_rotation: f32,
    /// `mount.Type` when `mount.Active`, else -1; `mount.PlayerOffset`.
    pub mount_type: i32,
    pub mount_player_offset: i32,
    /// `GetArmPosition()`.
    pub arm_position: [f32; 2],
    /// `sleeping.isSleeping` and its offset; `sitting.isSitting`, its offset and seat adjustment (`RotatedRelativePoint`).
    pub sleeping: bool,
    pub sleep_offset: [f32; 2],
    pub sitting: bool,
    pub sit_offset: [f32; 2],
    pub sit_seat: f32,
    /// `bodyFrame` Y (pixels), Width, Height.
    pub body_frame: [i32; 3],
    pub item_animation: i32,
    pub item_animation_max: i32,
    /// The held item (`inventory[selectedItem]`): type, `holdStyle`, `useStyle`, the sample's `useAnimation`, `ranged`,
    /// `fishingPole != 0`, `ItemID.Sets.Yoyo`, `ItemID.Sets.IsAKite`.
    pub held_type: i32,
    pub held_hold_style: i32,
    pub held_use_style: i32,
    pub held_use_animation: i32,
    pub held_ranged: bool,
    pub held_fishing_pole: bool,
    pub held_yoyo: bool,
    pub held_kite: bool,
    pub shirt_color: Rgba,
    pub under_shirt_color: Rgba,
    pub head: i32,
    pub body: i32,
    pub string_color: i32,
    pub stealth: f32,
    pub shroomite_stealth: bool,
    pub set_vortex: bool,
    pub ghost_fade: f32,
    pub melee_speed: f32,
    pub whip_range_multiplier: f32,
    pub max_minions: i32,
    /// `petting.proj` when `petting.isPetting`.
    pub petting: Option<i32>,
    /// `ownedProjectileCounts[722]`, `[970]`.
    pub owned_722: i32,
    pub owned_970: i32,
    pub c_pet: i32,
    pub wet: bool,
    pub slow_magic_use: bool,
    pub display_doll: bool,
    /// The developer name index + 1 (`crate::proj_trail_readers::DEV_NAMES`), 0 for any other name.
    pub name_id: u8,
}

impl Default for ProjOwner {
    /// A fresh `Player`'s values (Player.cs field initialisers: 20x42, direction 1, gravDir 1, bodyFrame 40x56, stealth 1,
    /// meleeSpeed 1, maxMinions 1, head/body -1, the default shirt colours, no mount).
    fn default() -> Self {
        ProjOwner {
            index: 255,
            position: [0.0; 2],
            width: 20,
            height: 42,
            velocity: [0.0; 2],
            direction: 1,
            grav_dir: 1.0,
            dead: false,
            mounted_center: [10.0, 21.0],
            gfx_off_y: 0.0,
            full_rotation: 0.0,
            mount_type: -1,
            mount_player_offset: 0,
            arm_position: [0.0; 2],
            sleeping: false,
            sleep_offset: [0.0; 2],
            sitting: false,
            sit_offset: [0.0; 2],
            sit_seat: 0.0,
            body_frame: [0, 40, 56],
            item_animation: 0,
            item_animation_max: 0,
            held_type: 0,
            held_hold_style: 0,
            held_use_style: 0,
            held_use_animation: 0,
            held_ranged: false,
            held_fishing_pole: false,
            held_yoyo: false,
            held_kite: false,
            shirt_color: [175, 165, 140, 255],
            under_shirt_color: [160, 180, 215, 255],
            head: -1,
            body: -1,
            string_color: 0,
            stealth: 1.0,
            shroomite_stealth: false,
            set_vortex: false,
            ghost_fade: 0.0,
            melee_speed: 1.0,
            whip_range_multiplier: 0.0,
            max_minions: 1,
            petting: None,
            owned_722: 0,
            owned_970: 0,
            c_pet: 0,
            wet: false,
            slow_magic_use: false,
            display_doll: false,
            name_id: 0,
        }
    }
}

/// What the projectile draw reads from the projectile, its owner and the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjDraw<'a> {
    pub proj_type: i32,
    /// `aiStyle` (the instance's value).
    pub ai_style: i32,
    /// `position` (top left of the hitbox) in world pixels; `width`, `height`.
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub velocity: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub sprite_direction: i32,
    pub direction: i32,
    pub gfx_offset_y: f32,
    pub alpha: i32,
    /// `frame` (the index; the sheet is `projFrames` cells high).
    pub frame: i32,
    pub ai: [f32; 3],
    pub local_ai: [f32; 3],
    /// `glowMask` (-1: none).
    pub glow_mask: i32,
    pub bobber: bool,
    pub owner_hit_check: bool,
    pub uses_owner_light: bool,
    /// `isAPreviewDummy`, `isAPreviewDisplayDoll` (false for the world's projectiles).
    pub preview_dummy: bool,
    pub preview_display_doll: bool,
    /// `owner` (the slot), `whoAmI`, `IndexForVisuals`, `damage`, `extraUpdates`.
    pub owner_index: i32,
    pub who_am_i: i32,
    pub visual_index: i32,
    pub damage: i32,
    pub extra_updates: i32,
    /// `Lighting.GetColor` at the projectile's centre, and at the owner's `MountedCenter` (for `usesOwnerLight`).
    pub light: Rgba,
    pub owner_light: Rgba,
    /// `Main.player[owner]` (`ownerHitCheck` under reversed gravity reads its `direction` and `gravDir`).
    pub owner: ProjOwner,
    /// The trail (`oldPos`, `oldRot`, `oldSpriteDirection`); empty when the type's draw does not read it
    /// ([`crate::proj_trail_readers::is_trail_reader`]).
    pub trail: &'a [ProjTrailPoint],
    pub screen: [f32; 2],
    /// `Main.GlobalTimeWrappedHourly` (the `PhoenixQuivered` sparkle).
    pub global_time: f32,
}

/// Where a projectile's draw goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The generic path only: [`draw`] draws it.
    Generic,
    /// A per-type case of `DrawProjDirect` at this pristine Main.cs line: not ported.
    Case(u32),
    /// A per-type case of `GetAlpha` at this pristine Projectile.cs line: not ported.
    AlphaCase(u32),
}

/// The first per-type case the projectile can take, or [`Route::Generic`].
pub fn route(p: &ProjDraw) -> Route {
    if let Some(l) = draw_case(p.proj_type, p.ai_style, p.bobber) {
        return Route::Case(l);
    }
    if let Some(l) = alpha_case(p.proj_type, p.ai_style) {
        return Route::AlphaCase(l);
    }
    Route::Generic
}

const WHITE: Rgba = [255, 255, 255, 255];

/// `Opacity`: `1f - (float)alpha / 255f`.
fn opacity(p: &ProjDraw) -> f32 {
    1f32 - p.alpha as f32 / 255f32
}

/// `AI_001_Features(ai[2])`: the bits of the float's representation (`FloatIntUnion`).
fn ai1_feature(p: &ProjDraw, bit: u32) -> bool {
    (p.ai[2].to_bits() as i32) & (1 << bit) != 0
}

/// `Projectile.GetAlpha`, the generic part (for a projectile whose [`route`] has no `GetAlpha` case).
pub fn get_alpha(p: &ProjDraw, new_color: Rgba) -> Rgba {
    // 80624-80631: the aiStyle 1 features (PhoenixQuivered bit 2, SeraphNecklaced bit 3).
    if p.ai_style == 1 && (ai1_feature(p, 2) || ai1_feature(p, 3)) {
        return cmul(WHITE, opacity(p));
    }
    // 81524-81539.
    let num14 = (255 - p.alpha) as f32 / 255f32;
    let r = (new_color[0] as i32 as f32 * num14) as i32;
    let g = (new_color[1] as i32 as f32 * num14) as i32;
    let b = (new_color[2] as i32 as f32 * num14) as i32;
    let num15 = (new_color[3] as i32 - p.alpha).clamp(0, 255);
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, num15 as u8]
}

/// The offsets `num151`, `num152` (ints) and `num153` (float) of Main.cs 30167-30618, literally; `tex_w` is the sheet's width.
pub fn offsets(p: &ProjDraw, tex_w: i32) -> (i32, i32, f32) {
    let t = p.proj_type;
    let mut num151 = 0i32;
    let mut num152 = 0i32;
    if t == 1022 { num151 += 1; }
    if t == 175 { num151 = 10; }
    if t == 392 { num151 = -2; }
    if t == 1036 { num151 = -4; }
    if t == 1025 { num151 = 22; }
    if t == 499 { num151 = 12; }
    if t == 765 { num151 = 22; num152 = -16; }
    if t == 966 { num151 = -26; num152 = -6; }
    if p.bobber { num151 = 8; }
    if t == 519 { num151 = 6; num152 -= 6; }
    if t == 520 { num151 = 12; }
    if t == 492 { num152 -= 4; num151 += 5; }
    if t == 498 { num151 = 6; }
    if t == 489 { num151 = -2; }
    if t == 486 { num151 = -6; }
    if t == 525 { num151 = 5; }
    if t == 488 { num152 -= 8; }
    if t == 373 { num152 = -10; num151 = 6; }
    if t == 375 { num152 = -11; num151 = 12; }
    if t == 423 { num152 = -5; }
    if t == 346 { num151 = 4; }
    if t == 331 { num152 = -4; }
    if t == 254 { num151 = 3; }
    if t == 273 { num152 = 2; }
    if t == 335 { num151 = 6; }
    if t == 162 { num151 = 1; num152 = 1; }
    if t == 377 { num151 = -6; }
    if t == 353 { num151 = 36; num152 = -12; }
    if t == 324 { num151 = 22; num152 = -6; }
    if t == 266 { num151 = 6; num152 = -13; }
    if t == 319 { num151 = 10; num152 = -12; }
    if t == 315 { num151 = -13; num152 = -6; }
    if t == 313 && p.height != 54 { num152 = -12; num151 = 20; }
    if t == 314 { num152 = -8; num151 = 0; }
    if t == 269 { num151 = 18; num152 = -14; }
    if t == 268 { num151 = 22; num152 = -2; }
    if t == 18 { num151 = 3; num152 = 3; }
    if t == 16 { num151 = 6; }
    if t == 17 || t == 31 { num151 = 2; }
    if t == 25 || t == 26 || t == 35 || t == 63 || t == 154 { num151 = 6; num152 -= 6; }
    if t == 947 || t == 948 { num151 = 4; num152 -= 4; }
    if t == 28 || t == 37 || t == 75 || t == 1077 { num151 = 8; }
    if t == 29 || t == 470 || t == 637 { num151 = 11; }
    if t == 43 { num151 = 4; }
    if t == 208 { num151 = 2; num152 -= 12; }
    if t == 209 { num151 = 4; num152 -= 8; }
    if t == 210 { num151 = 2; num152 -= 22; }
    if t == 251 { num151 = 18; num152 -= 10; }
    if t == 163 || t == 310 || t == 1009 || t == 1010 || t == 1011 || t == 1008 { num151 = 10; }
    if t == 69 || t == 70 { num151 = 4; num152 = 4; }
    let mut num153 = (tex_w - p.width) as f32 * 0.5f32 + p.width as f32 * 0.5f32;
    if t == 50 || t == 53 || t == 515 || t == 870 { num152 = -8; }
    if t == 473 { num152 = -6; num151 = 2; }
    if t == 72 || t == 86 || t == 87 { num152 = -16; num151 = 8; }
    if t == 74 { num152 = -6; }
    if matches!(t, 99 | 727 | 1013 | 1014 | 1047 | 1048 | 1053 | 1054 | 1055 | 1057) { num151 = 1; }
    if t == 655 { num151 = 1; }
    if t == 111 { num151 = 18; num152 = -16; }
    if t == 875 { num151 = 16; num152 = -16; }
    if t == 881 { num151 = 14; num152 = -8; }
    if t == 934 { num151 = 14; num152 = -20; }
    if t == 884 { num151 = 16; num152 = -12; }
    if t == 890 { num151 = 26; num152 = -9; }
    if t == 891 { num151 = 30; num152 = -12; }
    if t == 897 { num151 = 38; num152 = -13; }
    if t == 899 { num151 = 28; num152 = -12; }
    if t == 900 { num151 = 54; num152 = -30; }
    if t == 334 { num152 = -18; num151 = 8; }
    if t == 816 { num152 = -19; num151 = 6; }
    if t == 821 { num152 = -10; num151 = 6; }
    if t == 825 { num152 = -19; num151 = 14; }
    if t == 854 { num152 = -14; num151 = 10; }
    if t == 858 { num152 = -8; num151 = 16; }
    if t == 859 { num152 = -8; num151 = 8; }
    if t == 860 { num152 = -8; num151 = 34; }
    if t == 958 { num152 = -20; num151 = 48; }
    if t == 960 { num152 = -14; num151 = 24; }
    if t == 956 { num152 = -12; num151 = 16; }
    if t == 959 { num152 = -14 + if p.sprite_direction == -1 { -8 } else { 0 }; num151 = 40; }
    if t == 1095 || t == 1096 { num152 = -14 + if p.sprite_direction == -1 { -8 } else { 0 }; num151 = 40; }
    if t == 994 { num152 = -10; num151 = 18; }
    if t == 998 { num152 = -10; num151 = 14; }
    if t == 1003 { num152 = -18 + if p.sprite_direction == 1 { 8 } else { 0 }; num151 = 22; }
    if t == 1004 { num152 = -18 + if p.sprite_direction == 1 { 6 } else { 0 }; num151 = 26; }
    if t == 1027 { num152 = -6; num151 = 4; }
    if t == 200 { num151 = 12; num152 = -12; }
    if t == 211 { num151 = 14; num152 = 0; }
    if t == 236 { num151 = 30; num152 = -14; }
    if (191..=194).contains(&t) { num151 = 26; num152 = if p.direction != 1 { -22 } else { -10 }; }
    if (390..=392).contains(&t) { num152 = 4 * p.direction; }
    if t == 112 { num151 = 14; num152 = -8 + 4 * p.sprite_direction; }
    if t == 517 || t == 681 { num151 = 6; }
    if t == 516 { num151 = 6; }
    if t == 127 { num151 = 8; }
    if t == 155 { num151 = 3; num152 = 3; }
    if t == 397 { num153 -= 1f32; num151 = -2; num152 = -2; }
    (num151, num152, num153)
}

/// The `SpriteEffects` of Main.cs 30619-30627: whether the draw is flipped horizontally.
pub fn flip_of(p: &ProjDraw) -> bool {
    let mut flip = p.sprite_direction == -1;
    if p.proj_type == 681 && p.velocity[0] > 0f32 {
        flip = !flip;
    }
    flip
}

/// The sheets [`draw`] may use besides the projectile's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sheets {
    /// `TextureAssets.GlowMask[glowMask]` and its size, when the projectile has one.
    pub glow: Option<(TextureId, (i32, i32))>,
    /// `TextureAssets.Extra[91]` and its size (the `PhoenixQuivered` sparkle).
    pub extra91: Option<(TextureId, (i32, i32))>,
}

/// One draw: the source rectangle at `pos` (where the origin lands), scaled per axis.
#[allow(clippy::too_many_arguments)]
fn sprite(tex: TextureId, src: [f32; 4], pos: [f32; 2], color: Rgba, rot: f32, origin: [f32; 2], scale: [f32; 2], flip_x: bool) -> Sprite {
    Sprite {
        texture: tex,
        src,
        dst: [pos[0], pos[1], src[2] * scale[0], src[3] * scale[1]],
        color: [color[0] as f32 / 255f32, color[1] as f32 / 255f32, color[2] as f32 / 255f32, color[3] as f32 / 255f32],
        corners: None,
        rot,
        origin,
        flip_x,
        flip_y: false,
        blend: Blend::Alpha,
    }
}

/// `Vector2.SafeNormalize(Vector2.Zero)`.
fn safe_normalize(v: [f32; 2]) -> [f32; 2] {
    if v[0] == 0f32 && v[1] == 0f32 {
        return [0f32, 0f32];
    }
    let len = ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32;
    let num = 1f32 / len;
    [v[0] * num, v[1] * num]
}

/// `Utils.PingPongFrom01To010`.
fn ping_pong(mut value: f32) -> f32 {
    value %= 1f32;
    if value < 0f32 {
        value += 1f32;
    }
    if value >= 0.5f32 {
        return 2f32 - value * 2f32;
    }
    value * 2f32
}

/// Main.cs 30628-30645: the `PhoenixQuivered` sparkle of an `aiStyle` 1 projectile (two `Extra_91` draws, before the body).
fn phoenix_sparkle(p: &ProjDraw, sheet: (TextureId, (i32, i32)), out: &mut Vec<Sprite>) {
    let (tex, (w, h)) = sheet;
    let src = [0f32, 0f32, w as f32, h as f32];
    let origin7 = [w as f32 / 2f32, 10f32];
    let vector35 = [0.6f32, 0.8f32];
    let num154 = 0.5f32 + 0.05f32 * ((p.global_time % 1f32 * (std::f32::consts::PI * 2f32)) as f64).sin() as f32;
    let vector36 = [0f32, p.gfx_offset_y];
    let center = [p.position[0] + p.width as f32 / 2f32, p.position[1] + p.height as f32 / 2f32];
    let n = safe_normalize(p.velocity);
    let vector37 = [center[0] + n[0] * 2f32, center[1] + n[1] * 2f32];
    let mut color37 = clerp([255, 165, 0, 255], [255, 231, 69, 255], ping_pong(p.global_time % 3f32));
    color37[3] = 127;
    let num155 = 0f32;
    let rotation23 = (p.velocity[1] as f64).atan2(p.velocity[0] as f64) as f32 + std::f32::consts::PI / 2f32;
    let pos = [vector37[0] - p.screen[0] + vector36[0], vector37[1] - p.screen[1] + vector36[1]];
    // `vector35 * (1.5f + num155) * (0.8f + num154 * 0.1f)`: per component, left to right.
    let a = 1.5f32 + num155;
    let b1 = 0.8f32 + num154 * 0.1f32;
    out.push(sprite(tex, src, pos, cmul([255, 40, 0, 180], 0.75f32), rotation23, origin7, [vector35[0] * a * b1, vector35[1] * a * b1], false));
    out.push(sprite(tex, src, pos, color37, rotation23, origin7, [vector35[0] * a * num154, vector35[1] * a * num154], false));
}

/// `DrawProjDirect` for a projectile on the generic path. Returns the route: for anything but [`Route::Generic`] nothing is
/// drawn (its case is not ported).
pub fn draw(p: &ProjDraw, tex: TextureId, tex_size: (i32, i32), sheets: &Sheets, out: &mut Vec<Sprite>) -> Route {
    let r = route(p);
    if r != Route::Generic {
        return r;
    }
    let (tex_w, tex_h) = tex_size;
    let t = p.proj_type;
    // 30158-30166.
    let mut projectile_color = p.light;
    if p.uses_owner_light {
        projectile_color = p.owner_light;
    }
    if t == 14 {
        projectile_color = WHITE;
    }
    let (num151, num152, num153) = offsets(p, tex_w);
    let mut flip = flip_of(p);
    if p.ai_style == 1 && ai1_feature(p, 2) {
        if let Some(sheet) = sheets.extra91 {
            phoenix_sparkle(p, sheet, out);
        }
    }
    // The body's position, as vanilla writes it in every draw of the final branch.
    let pos = [
        p.position[0] - p.screen[0] + num153 + num152 as f32,
        p.position[1] - p.screen[1] + (p.height / 2) as f32 + p.gfx_offset_y,
    ];
    let origin = [num153, (p.height / 2 + num151) as f32];
    let frames = proj_frames(t);
    if frames > 1 {
        // 35048-35161: the frame draw.
        let num481 = tex_w;
        let num482 = tex_h / frames;
        let y25 = num482 * p.frame;
        let x15 = 0;
        let alpha14 = get_alpha(p, projectile_color);
        let src = [x15 as f32, y25 as f32, num481 as f32, (num482 - 1) as f32];
        out.push(sprite(tex, src, pos, alpha14, p.rotation, origin, [p.scale, p.scale], flip));
        return Route::Generic;
    }
    // 35567-35624: the single-sheet draw of a non-bobber.
    if p.owner_hit_check && p.owner.grav_dir == -1f32 {
        if p.owner.direction == 1 {
            flip = true;
        } else if p.owner.direction == -1 {
            flip = false;
        }
    }
    let src = [0f32, 0f32, tex_w as f32, tex_h as f32];
    out.push(sprite(tex, src, pos, get_alpha(p, projectile_color), p.rotation, origin, [p.scale, p.scale], flip));
    if p.glow_mask != -1 {
        if let Some((glow, _)) = sheets.glow {
            let color121 = [250, 250, 250, p.alpha.clamp(0, 255) as u8];
            out.push(sprite(glow, src, pos, color121, p.rotation, origin, [p.scale, p.scale], flip));
        }
    }
    Route::Generic
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(t: i32) -> ProjDraw<'static> {
        ProjDraw {
            proj_type: t,
            ai_style: 1,
            position: [6496f32, 4800f32],
            width: 10,
            height: 10,
            velocity: [3f32, -1.5f32],
            scale: 1f32,
            rotation: 0f32,
            sprite_direction: 1,
            direction: 1,
            gfx_offset_y: 0f32,
            alpha: 0,
            frame: 0,
            ai: [0f32; 3],
            local_ai: [0f32; 3],
            glow_mask: -1,
            bobber: false,
            owner_hit_check: false,
            uses_owner_light: false,
            preview_dummy: false,
            preview_display_doll: false,
            owner_index: 0,
            who_am_i: 0,
            visual_index: 0,
            damage: 0,
            extra_updates: 0,
            light: [0, 0, 0, 255],
            owner_light: [0, 0, 0, 255],
            owner: ProjOwner::default(),
            trail: &[],
            screen: [6000f32, 4500f32],
            global_time: 45.5f32,
        }
    }

    /// Projectile 1 (the wooden arrow) from the `p1` record: `proj 1s0` and `proj 1sl` (alpha 100, white light).
    #[test]
    fn arrow_matches_the_sweep_record() {
        let mut out = Vec::new();
        assert_eq!(draw(&base(1), TextureId(1), (14, 32), &Sheets::default(), &mut out), Route::Generic);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].dst[..2], [503f32, 305f32]);
        assert_eq!(out[0].origin, [7f32, 5f32]);
        let p = ProjDraw { alpha: 100, light: [255; 4], rotation: -0.5, ..base(1) };
        assert_eq!(get_alpha(&p, p.light), [155, 155, 155, 155]);
    }

    #[test]
    fn per_type_cases_are_routed_out() {
        assert_eq!(route(&ProjDraw { ai_style: 99, ..base(534) }), Route::Case(28456));
        assert_eq!(route(&base(229)), Route::Case(28430));
        assert!(matches!(route(&base(9)), Route::Case(_)));
    }

    /// `ownerHitCheck` under the owner's reversed gravity flips by the owner's facing (35567-35574): a drill (57) of an
    /// owner facing right is drawn flipped, facing left not.
    #[test]
    fn owner_hit_check_reads_the_owner() {
        let up = ProjOwner { grav_dir: -1.0, direction: 1, ..ProjOwner::default() };
        let p = ProjDraw { ai_style: 20, owner_hit_check: true, uses_owner_light: true, owner: up, ..base(57) };
        let mut out = Vec::new();
        assert_eq!(draw(&p, TextureId(1), (22, 22), &Sheets::default(), &mut out), Route::Generic);
        assert!(out[0].flip_x);
        let mut out = Vec::new();
        draw(&ProjDraw { owner: ProjOwner { direction: -1, ..up }, ..p }, TextureId(1), (22, 22), &Sheets::default(), &mut out);
        assert!(!out[0].flip_x);
    }
}
