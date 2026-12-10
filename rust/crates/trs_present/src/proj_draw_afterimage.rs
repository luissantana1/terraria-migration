//! The afterimage and glow group of vanilla's `Main.DrawProjDirect` (plan 69, 7d4): pristine Main.cs 30699-31747, the
//! long type list of 30699 (the trail of `oldPos` afterimages, the extra glows, the body and the after-body glows) and the
//! `else if (proj.type == 672)` case of 31718, each line in vanilla's order and float order. Both sit in the `if` / `else
//! if` / `else` chain whose `else` is the final branch (`proj_draw_cases_a/b/c`): a projectile that takes either never
//! reaches the final branch, so both cases are terminal for the dispatch.
//!
//! Ported: every type of the 30699 list but the three below (the per-type numbers of the trail loop, its colours and
//! `TrailingMode` 2-4 rotations and facings, 916's trail on `_tempSeededRandom` seeded with `timeLeft`, 976's light per
//! trail point, the golf balls' trail and resting test, 661's `Extra_75` and 864's glow copies, 873/931/1039's
//! `Extra_98` star, 755, 684, 964/965, the body with its per-type colour and scale, 894's `Glow_282`, 503's `Extra_36`,
//! 533's `Glow_128`, 261's `Glow_252`, 601's white copy) and 672 (`MagicPixel` bars, `DrawElderEye` on `Extra_78`).
//! The colour helpers ported literally: `Projectile.AI_156_GetColor`, `AI_171_GetColor`, `AI_173_GetColor`,
//! `GetFairyQueenWeaponsColor` (`GetFairyQueenWeaponsColorFull` with its developer-name switch), `GetConstellationColor`,
//! `GetFloatingDaggerMinionGlowColor`, `GetGolfTrailColor`, `GolfHelper.IsGolfBallResting`, `Main.DrawElderEye`.
//!
//! Ported with 7g4 s4: 933 and 1100 (the Zenith and its clone: the item sheet of `ai[1]`, or `Item_4956` / `Item_5669` for a
//! display doll; the 60-point trail; the sparkle with the `FinalFractalHelper` profile). The strip is built by the caller.
//!
//! Not ported (the dispatch still routes it to 30699, `DRAW_PORTED_EXCEPT`):
//! * 1049: `DrawProjWithStarryTrail` (7d6).
//!
//! Inputs beyond [`ProjDraw`] ([`ProjEnv`]): `NPC.ShouldEmpressBeEnraged()` and `Main.time` (`AI_171_GetColor` and
//! `AI_173_GetColor` of 873, 872), `Lighting.GetColor` at the trail points (976), `Main.timeForVisualEffects` (894).
//!
//! Skipped (not draws of the projectile): the golf balls' aiming block (the local player holding a club,
//! `proj.owner == myPlayer`, `MouseWorld`, `GolfHelper.ValidateShot` and `DrawPredictionLine`) and the resting ball's
//! `GolfBallOutline` (`IsPlayerHoldingClub(LocalPlayer)`, `IsGolfShotValid`): the local player's aiming interaction,
//! for the client's input UI, as 7d2b's `DespawnItemIcon`. Their conditions are taken as false (the probe's owner and
//! local player hold no club either). 454's last branch ends with `&& 0 == 1` and never draws.
//!
//! No case here calls `Main.rand`: 916's jitter and colours draw from `Main._tempSeededRandom`, seeded with the
//! projectile's `timeLeft` on every draw, the same on every client.

use std::f32::consts::PI;

use trs_render::{Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, lerp_value, wrapped_lerp, Rgba};
use crate::proj_draw::{get_alpha, opacity, ProjDraw, ProjOwner, Route};
use crate::proj_draw_cases_a::{add, center, color_f, length, lerp, light, mul, put, rf, rot_vec, rotated_by, safe_normalize, sheet, size_of, smooth_step, sub, Ctx, V, BLUE, TRANSPARENT, WHITE};
use crate::proj_draw_cases_c::net_i32;
use crate::proj_draw_tables::{is_a_golf_ball, proj_frames, trail_cache_length, trailing_mode};
use crate::proj_trail_readers::dev_name;

/// `ItemID.Count` (pristine ID/ItemID.cs): `TextureAssets.Item.IndexInRange`.
const ITEM_COUNT: i32 = 6196;

/// The extra sheets a type's case here draws with (besides `Images/Projectile_<type>`), by asset name.
pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        // Only with `ai[2] == 1`.
        582 | 902 => &["Images/Extra_263"],
        661 => &["Images/Extra_75"],
        873 | 931 | 1039 => &["Images/Extra_98"],
        894 => &["Images/Glow_282"],
        503 => &["Images/Extra_36"],
        533 => &["Images/Glow_128"],
        261 => &["Images/Glow_252"],
        672 => &["Images/MagicPixel", "Images/Extra_78"],
        // Item sheets: with `flag` Item_4956 / Item_5669; otherwise `Item_<ai[1]>` (the layer requests it by name).
        933 => &["Images/Extra_98", "Images/Item_4956"],
        1100 => &["Images/Extra_98", "Images/Item_5669"],
        _ => &[],
    }
}

/// The types of the 30699 list (`ProjectileID.Sets.IsAGolfBall` included).
pub fn in_list(t: i32) -> bool {
    matches!(
        t,
        408 | 435 | 436 | 438 | 452 | 454 | 459 | 462 | 503 | 532 | 533 | 573 | 582 | 585 | 592 | 601 | 636 | 638 | 640 | 639
            | 424 | 425 | 426 | 1037 | 1049 | 660 | 661 | 671 | 664 | 666 | 668 | 675 | 680 | 682 | 684 | 686 | 700 | 706
            | 709 | 710 | 711 | 261 | 729 | 732 | 731 | 755 | 811 | 814 | 819 | 864 | 873 | 872 | 833 | 834 | 835 | 818
            | 902 | 894 | 901 | 909 | 916 | 931 | 933 | 1100 | 964 | 965 | 977 | 976 | 1001 | 1039 | 1026 | 1045 | 1055
            | 1097
    ) || is_a_golf_ball(t)
}

/// `SpriteEffects` as (FlipHorizontally, FlipVertically).
type Fx = (bool, bool);

const BLACK: Rgba = [0, 0, 0, 255];
const RED: Rgba = [255, 0, 0, 255];
const LIME_GREEN: Rgba = [50, 205, 50, 255];
const PURPLE: Rgba = [128, 0, 128, 255];
const CRIMSON: Rgba = [220, 20, 60, 255];
const ORANGE_RED: Rgba = [255, 69, 0, 255];
const VIOLET: Rgba = [238, 130, 238, 255];
const HOT_PINK: Rgba = [255, 105, 180, 255];
const YELLOW: Rgba = [255, 255, 0, 255];
/// `Main.OurFavoriteColor` (Main.cs 886).
const OUR_FAVORITE_COLOR: Rgba = [255, 231, 69, 255];

/// `(byte)f`: truncation to an int, then the low 8 bits.
fn fbyte(v: f32) -> u8 {
    net_i32(v) as u8
}
/// `new Color(int r, int g, int b, int a)`: each channel clamped.
fn ci(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a.clamp(0, 255) as u8]
}
/// `Vector2.Lerp` (FNA: per component `v1 + (v2 - v1) * amount`).
fn vlerp(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
/// `proj.oldPos[k]` (zero outside the trail the draw input carries).
fn old_pos(p: &ProjDraw, k: usize) -> V {
    p.trail.get(k).map_or([0f32, 0f32], |q| q.pos)
}
/// `Entity.Size`.
fn size(p: &ProjDraw) -> V {
    [p.width as f32, p.height as f32]
}
/// `bool.ToDirectionInt()`.
fn to_dir(b: bool) -> i32 {
    if b {
        1
    } else {
        -1
    }
}
/// `Vector2.Distance` (FNA: `(float)Math.Sqrt` of the float sum).
fn distance(a: V, b: V) -> f32 {
    let (x, y) = (a[0] - b[0], a[1] - b[1]);
    ((x * x + y * y) as f64).sqrt() as f32
}
/// `Utils.Turn01ToCyclic010`.
fn turn01_to_cyclic010(v: f32) -> f32 {
    1f32 - (((v * (PI * 2f32)) as f64).cos() as f32 * 0.5f32 + 0.5f32)
}
/// `Utils.PingPongFrom01To010`.
fn ping_pong_from01_to010(mut v: f32) -> f32 {
    v %= 1f32;
    if v < 0f32 {
        v += 1f32;
    }
    if v >= 0.5f32 {
        return 2f32 - v * 2f32;
    }
    v * 2f32
}
/// `c.A = (byte)((float)(int)c.A * k)`.
fn scale_a(mut c: Rgba, k: f32) -> Rgba {
    c[3] = fbyte(c[3] as i32 as f32 * k);
    c
}

/// `Projectile.AI_156_GetColor()` (Projectile.cs 52487-52499).
fn ai_156_get_color(p: &ProjDraw) -> Rgba {
    if p.ai_style != 156 {
        return TRANSPARENT;
    }
    if p.proj_type == 755 {
        return CRIMSON;
    }
    TRANSPARENT
}

/// The enraged colour of `AI_171_GetColor` / `AI_173_GetColor`: `Color.Lerp(White, OurFavoriteColor,
/// GetLerpValue(0, 60, (int)Main.time, clamped)) * Opacity`.
fn empress_enraged_color(p: &ProjDraw, ctx: &Ctx) -> Rgba {
    let lerp_v = lerp_value(0f32, 60f32, ctx.env.world_time as i32 as f32, true);
    cmul(clerp(WHITE, OUR_FAVORITE_COLOR, lerp_v), opacity(p))
}

/// `Projectile.AI_171_GetColor()` (Projectile.cs 46408-46416).
fn ai_171_get_color(p: &ProjDraw, ctx: &Ctx) -> Rgba {
    if ctx.env.empress_enraged {
        return empress_enraged_color(p, ctx);
    }
    cmul(hsl_to_rgb((p.ai[1] + 0.5f32) % 1f32, 1f32, 0.5f32), opacity(p))
}

/// `Projectile.AI_173_GetColor()` (Projectile.cs 46286-46294).
fn ai_173_get_color(p: &ProjDraw, ctx: &Ctx) -> Rgba {
    if ctx.env.empress_enraged {
        return empress_enraged_color(p, ctx);
    }
    cmul(hsl_to_rgb((p.ai[1] + 0f32) % 1f32, 1f32, 0.5f32), opacity(p))
}

/// `Projectile.GetConstellationColor(alphaChannelMultiplier)` (Projectile.cs 21762-21780; `lerpToWhite` 0, no hue
/// override).
fn constellation_color(p: &ProjDraw, alpha_channel_multiplier: f32) -> Rgba {
    let num = p.ai[1];
    let hue = (num + 0.5f32) % 1f32;
    let color = cmul(hsl_to_rgb(hue, 1f32, 0.5f32), opacity(p));
    scale_a(color, alpha_channel_multiplier)
}

/// `Projectile.GetFairyQueenWeaponsColor(alphaChannelMultiplier)` (Projectile.cs 21782-21790; `lerpToWhite` 0).
fn fairy_queen_weapons_color(p: &ProjDraw, alpha_channel_multiplier: f32) -> Rgba {
    fairy_queen_weapons_color_full(&p.owner, center(p), p.ai[1], alpha_channel_multiplier, 0f32, opacity(p), 0.5f32)
}

/// `Player.Center`.
fn owner_center(o: &ProjOwner) -> V {
    [o.position[0] + o.width as f32 / 2f32, o.position[1] + o.height as f32 / 2f32]
}

/// `Projectile.GetFairyQueenWeaponsColorFull` (Projectile.cs 21792-22058): the owner's name picks a hue range, a
/// luminance or a two-colour blend (the developer names of `proj_trail_readers::DEV_NAMES`). `playerIndex` is the
/// projectile's `owner`, never -1 here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fairy_queen_weapons_color_full(
    player: &ProjOwner,
    center: V,
    hue_raw: f32,
    mut alpha_channel_multiplier: f32,
    lerp_to_white: f32,
    opacity: f32,
    mut luminance: f32,
) -> Rgba {
    let saturation = 1f32;
    let mut num = (hue_raw + 0.5f32) % 1f32;
    let cos_amount = || ((hue_raw * (PI * 2f32)) as f64).cos() as f32 * 0.5f32 + 0.5f32;
    let blend = |a: Rgba, b: Rgba, amount: f32, alpha_channel_multiplier: f32| {
        let mut c = clerp(a, b, amount);
        if lerp_to_white != 0f32 {
            c = clerp(c, WHITE, lerp_to_white);
        }
        scale_a(c, alpha_channel_multiplier)
    };
    if player.active {
        match dev_name(player.name_id) {
            Some("Cenx") => {
                let mut a = ping_pong_from01_to010(num);
                a = smooth_step(0f32, 1f32, a);
                a = smooth_step(0f32, 1f32, a);
                return blend(color_f(0.3f32, 1f32, 0.2f32, 1f32), HOT_PINK, a, alpha_channel_multiplier);
            }
            Some("Crowno") => {
                luminance = lerp(0.25f32, 0.4f32, turn01_to_cyclic010(num));
                num = lerp(127f32 / 180f32, 47f32 / 60f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("Yoraiz0r") => num = lerp(0.9f32, 0.95f32, turn01_to_cyclic010(num)),
            Some("Jaxrud") => num = lerp(13f32 / 72f32, 0.43611112f32, turn01_to_cyclic010(num)),
            Some("Lazure") => num = lerp(8f32 / 15f32, 83f32 / 90f32, turn01_to_cyclic010(num)),
            Some("Leinfors") => num = lerp(0.7f32, 0.77f32, turn01_to_cyclic010(num)),
            Some("Grox The Great") => {
                num = lerp(0.31f32, 0.5f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 1f32, 0.8f32);
            }
            Some("Acamaeda") => {
                num = lerp(0.06f32, 0.28f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("Alchemystics") => {
                num = lerp(0.74f32, 0.96f32, turn01_to_cyclic010(num));
                luminance = 0.6f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("Antithesis") => {
                num = 0.51f32;
                luminance = lerp(0f32, 0.5f32, cos_amount());
            }
            Some("Artyrian") => {
                let mut a = ping_pong_from01_to010(num);
                a = smooth_step(0f32, 1f32, a);
                a = smooth_step(0f32, 1f32, a);
                return blend(color_f(1f32, 0.31f32, 0f32, 1f32), color_f(0.7f32, 0f32, 1f32, 1f32), a, alpha_channel_multiplier);
            }
            Some("Aurora3500") => {
                num = lerp(0.33f32, 0.8f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("Bame") => {
                let mut a = ping_pong_from01_to010(num);
                a = smooth_step(0f32, 1f32, a);
                a = smooth_step(0f32, 1f32, a);
                return blend(YELLOW, color_f(0.4f32, 0f32, 0.75f32, 1f32), a, alpha_channel_multiplier);
            }
            Some("CheesyPaninie") => {
                num = lerp(0.88f32, 1.09f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("Criddle") => {
                num = lerp(0.05f32, 0.15f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("Darthkitten") => {
                num = 1f32;
                luminance = lerp(1f32, 0.4f32, cos_amount());
            }
            Some("darthmorf") => {
                num = 0f32;
                luminance = lerp(0f32, 0.2f32, cos_amount());
            }
            Some("Discipile") => {
                num = 0.53f32;
                luminance = lerp(0.05f32, 0.5f32, cos_amount());
            }
            Some("Doylee") => {
                num = lerp(0.68f32, 1f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("Ghostar") => {
                num = 0.66f32;
                luminance = lerp(0.15f32, 0.85f32, cos_amount());
            }
            Some("GreyL1me") => {
                num = 0.13f32;
                luminance = lerp(0.4f32, 0.6f32, cos_amount());
                alpha_channel_multiplier = 0.3f32;
            }
            Some("Jenosis") => {
                num = lerp(0.9f32, 1.13f32, turn01_to_cyclic010(num)) % 1f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("jopojelly") | Some("Jopojelly") => {
                let vector = sub(owner_center(player), center);
                let num2 = 10f32;
                let amount8 = turn01_to_cyclic010(num);
                let value = lerp(0.072f32, 0.086f32, amount8);
                let value2 = lerp(0.47f32, 0.55f32, amount8);
                let amount9 = (vector[0] / num2).clamp(-1f32, 1f32) * 0.5f32 + 0.5f32;
                num = lerp(value, value2, amount9);
            }
            Some("Kazzymodus") => {
                num = 0.33f32;
                luminance = lerp(0.15f32, 0.4f32, cos_amount());
            }
            Some("Khaios") => {
                num = 0.33f32;
                luminance = lerp(0f32, 0.2f32, cos_amount());
            }
            Some("Loki") => {
                num = 0f32;
                luminance = lerp(0f32, 0.25f32, cos_amount());
            }
            Some("Luna") => num = lerp(0.49f32, 0.8f32, turn01_to_cyclic010(num)),
            Some("ManaUser") => num = lerp(0.41f32, 0.57f32, turn01_to_cyclic010(num)),
            Some("Mid") => {
                num = 0f32;
                luminance = lerp(0f32, 0.9f32, cos_amount());
            }
            Some("Nimbus") => {
                num = lerp(0.75f32, 1f32, turn01_to_cyclic010(num));
                luminance = 1f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.8f32);
            }
            Some("Nike Leon") => {
                num = lerp(0.04f32, 0.1f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("ppowersteef") => {
                num = lerp(0f32, 0.15f32, turn01_to_cyclic010(num));
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("RBrandon") => {
                num = 0.03f32;
                luminance = 0.3f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("Redigit") => num = 0.7f32,
            Some("Serenity") => {
                num = 0.85f32;
                luminance = lerp(1f32, 0.5f32, cos_amount());
            }
            Some("Shadouette") => num = lerp(0.91f32, 0.51f32, turn01_to_cyclic010(num)),
            Some("Sigma") => {
                num = lerp(0f32, 0.12f32, turn01_to_cyclic010(num));
                luminance = 0.5f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("teiull") => {
                num = lerp(0.66f32, 1f32, turn01_to_cyclic010(num));
                luminance = 0.5f32;
            }
            Some("Unit One") => {
                let mut a = ping_pong_from01_to010(num);
                a = smooth_step(0f32, 1f32, a);
                return blend(YELLOW, BLUE, a, alpha_channel_multiplier);
            }
            Some("Vulpes Inculta") => {
                num = lerp(0.65f32, 0.75f32, turn01_to_cyclic010(num));
                luminance = 0.5f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.5f32, 0.5f32);
            }
            Some("Waze3174") => {
                num = lerp(0.33f32, 0f32, turn01_to_cyclic010(num));
                luminance = 0.3f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            Some("Xman101") => {
                num = 0.06f32;
                luminance = lerp(0f32, 0.5f32, cos_amount());
            }
            Some("Zoomo") => {
                num = 0.77f32;
                luminance = 0.5f32;
                alpha_channel_multiplier = lerp(alpha_channel_multiplier, 0.6f32, 0.5f32);
            }
            _ => {}
        }
    }
    let mut color5 = cmul(hsl_to_rgb(num, saturation, luminance), opacity);
    if lerp_to_white != 0f32 {
        color5 = clerp(color5, WHITE, lerp_to_white);
    }
    scale_a(color5, alpha_channel_multiplier)
}

/// `Projectile.GetFloatingDaggerMinionGlowColor()` (Projectile.cs 80396-80400).
fn floating_dagger_minion_glow_color(p: &ProjDraw) -> Rgba {
    let num = (p.who_am_i % 6) as f32 / 6f32;
    cmul(hsl_to_rgb(0.66f32 + 0.33f32 * num, 0.7f32, 0.6f32), 0.7f32)
}

/// `Projectile.GetGolfTrailColor(proj)` (Projectile.cs 11155-11175).
fn golf_trail_color(t: i32) -> Rgba {
    match t {
        739 => ci(50, 50, 50, 80),
        740 => ci(30, 50, 255, 40),
        741 => ci(150, 90, 60, 90),
        742 => ci(30, 255, 170, 30),
        743 => ci(30, 255, 30, 40),
        744 => ci(190, 255, 30, 50),
        745 => ci(255, 130, 30, 50),
        746 => ci(255, 50, 110, 50),
        747 => ci(130, 10, 200, 40),
        748 => ci(255, 30, 50, 50),
        749 => ci(100, 180, 255, 30),
        750 => ci(50, 240, 160, 30),
        751 => ci(220, 80, 220, 70),
        752 => ci(255, 180, 50, 30),
        _ => ci(160, 160, 255, 50),
    }
}

/// `GolfHelper.IsGolfBallResting(golfBall)` (GolfHelper.cs 400-407). `oldPos.Length - 1` is the trail's last entry.
fn is_golf_ball_resting(p: &ProjDraw) -> bool {
    if net_i32(p.local_ai[1]) != 0 {
        let last = p.trail.len().max(1) - 1;
        return distance(p.position, old_pos(p, last)) < 1f32;
    }
    true
}

/// The case of `p` in Main.cs 30699-31747: `None` when the projectile takes neither case (the final branch draws it);
/// `Some(Route::Generic)` drawn, `Some(Route::Waiting)` a sheet is missing, `Some(Route::Case(30699))` a type of the list
/// left unported (1049; the dispatch routes it away before).
pub fn draw(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<Route> {
    let t = p.proj_type;
    if !in_list(t) && t != 672 {
        return None;
    }
    let mut local = Vec::new();
    let ok = if t == 672 { draw_672(p, ctx, &mut local) } else { draw_list(p, ctx, &mut local) };
    if ok {
        out.extend(local);
        Some(Route::Generic)
    } else {
        Some(Route::Waiting)
    }
}

/// `Main.DrawElderEye` (Main.cs 22535-22543): `Extra_78`, one of its 8 cells, origin (68, 94).
fn draw_elder_eye(out: &mut Vec<Sprite>, eye: (TextureId, (i32, i32)), world_position: V, screen: V, opacity: f32, scale: f32, frame_number: i32, passed_color: Rgba) {
    let (tex, (w, h)) = eye;
    let ch = h / 8;
    let value2 = [0, ch * frame_number, w, ch];
    let position = sub(world_position, screen);
    let passed_color = cmul(passed_color, opacity);
    put(out, tex, rf(value2), position, passed_color, 0f32, [68f32, 94f32], [scale, scale], (false, false));
}

/// 31718-31747: 672 (the Eternia crystal's eye).
fn draw_672(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> bool {
    let env = ctx.env;
    let mut position6 = sub(center(p), p.screen);
    if p.local_ai[1] == 0f32 {
        let Some((pixel, (pw, ph))) = sheet(env, "Images/MagicPixel") else { return false };
        position6[1] += 60f32;
        let num199 = p.local_ai[0] / 120f32;
        for num200 in 0..4 {
            let mut value20 = num199 * 2f32 - num200 as f32 / 3f32;
            value20 = value20.clamp(0f32, 1f32);
            let num201 = 1f32 - ((num199 - 0.8f32) / 0.2f32).clamp(0f32, 1f32);
            let color = cmul(cmul(color_f(0.4f32, 0.17f32, 0.4f32, 0f32), value20 * num201), 1.3f32);
            let origin = [pw as f32 / 2f32, ph as f32];
            let scale = [(value20 as f64).sqrt() as f32 * 100f32, value20 * 2f32];
            put(out, pixel, [0f32, 0f32, pw as f32, ph as f32], position6, color, 0f32, origin, scale, (false, false));
        }
    } else if p.local_ai[1] == 1f32 {
        let Some(eye) = sheet(env, "Images/Extra_78") else { return false };
        let num202 = (p.local_ai[0] / 30f32).min(1f32);
        let num203 = net_i32(p.global_time * 10f32) % 8;
        draw_elder_eye(out, eye, center(p), p.screen, 1f32, 1f32, num203, cmul(WHITE, num202));
        draw_elder_eye(out, eye, center(p), p.screen, 1f32, 1f32, (num203 + 1) % 8, cmul(color_f(0.2f32, 0.2f32, 0.2f32, 0f32), num202));
    } else if p.local_ai[1] == 2f32 {
        let Some(eye) = sheet(env, "Images/Extra_78") else { return false };
        let num204 = net_i32(p.global_time * 10f32) % 8;
        draw_elder_eye(out, eye, center(p), p.screen, 1f32, 1f32, num204, WHITE);
        draw_elder_eye(out, eye, center(p), p.screen, 1f32, 1f32, (num204 + 1) % 8, color_f(0.2f32, 0.2f32, 0.2f32, 0f32));
    }
    true
}

/// 30699-31717: the type list (1049 excepted, see [`draw`]).
#[allow(clippy::cognitive_complexity)]
fn draw_list(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> bool {
    let t = p.proj_type;
    let env = ctx.env;
    let flag = p.preview_display_doll || p.owner.display_doll;
    let mut projectile_color = ctx.projectile_color;
    let mut dir: Fx = (ctx.flip, false);
    let mut value15 = ctx.tex;
    let (mut tex_w, mut tex_h) = ctx.tex_size;
    let gfx = [0f32, p.gfx_offset_y];
    macro_rules! need {
        ($name:expr) => {
            match sheet(env, $name) {
                Some(s) => s,
                None => return false,
            }
        };
    }
    // 30701-30722: under `flag` (a display doll) 933 and 1100 draw their item's sheet (Zenith 4956, its clone 5669).
    if flag && (t == 933 || t == 1100) {
        let (tex, size) = need!(if t == 933 { "Images/Item_4956" } else { "Images/Item_5669" });
        value15 = tex;
        (tex_w, tex_h) = size;
    }
    let mut num161 = tex_h / proj_frames(t);
    let mut y11 = num161 * p.frame;
    if flag {
        num161 = tex_h;
        y11 = 0;
        dir = (false, false);
    }
    // 30723-30800.
    let mut rectangle4 = [0, y11, tex_w, num161];
    let mut origin8 = [size_of(rectangle4)[0] / 2f32, size_of(rectangle4)[1] / 2f32];
    let mut zero: V = [0f32, 0f32];
    let mut num162 = 0f32;
    if flag {
        origin8 = if t != 636 { [2f32, (rectangle4[3] - 2) as f32] } else { [(tex_w / 2) as f32, (tex_h / 2 + 20) as f32] };
    }
    if t == 503 {
        origin8[1] = 70f32;
    }
    if t == 686 || t == 711 || t == 1097 {
        origin8[1] = (rectangle4[3] - 70) as f32;
    }
    if t == 438 {
        rectangle4[1] = 0;
    }
    if t == 452 {
        rectangle4[1] = 0;
    }
    if t == 408 {
        rectangle4[1] = num161;
    }
    if t == 636 && !flag {
        origin8[1] = 10f32;
    }
    if t == 638 {
        origin8[1] = 2f32;
    }
    if t == 640 || t == 639 || t == 710 {
        origin8[1] = 5f32;
    }
    if t == 700 {
        origin8[0] = (if p.sprite_direction == 1 { rectangle4[2] - 20 } else { 20 }) as f32;
    }
    if t == 965 || t == 964 {
        origin8[0] = (if p.sprite_direction == 1 { rectangle4[2] - 20 } else { 20 }) as f32;
    }
    if t == 872 {
        rectangle4[2] /= 2;
        origin8[0] /= 2f32;
    }
    // 30776-30800: the Zenith and its clone draw the sword `ai[1]` names (`TextureAssets.Item.IndexInRange`).
    if t == 933 || t == 1100 {
        if flag {
            origin8 = [2f32, rectangle4[3] as f32 - 2f32];
            num162 = -PI / 4f32 * p.sprite_direction as f32;
        } else {
            let num163 = p.ai[1] as i32;
            if (0..ITEM_COUNT).contains(&num163) {
                let (tex, size) = need!(&format!("Images/Item_{num163}"));
                value15 = tex;
                rectangle4 = [0, 0, size.0, size.1];
                origin8 = [size_of(rectangle4)[0] / 2f32, size_of(rectangle4)[1] / 2f32];
                num162 = -PI / 4f32 * p.sprite_direction as f32;
            }
        }
    }
    if t == 833 && p.frame != 8 {
        zero[1] += (p.height / 2) as f32;
        origin8 = [size_of(rectangle4)[0] * 0.5f32, size_of(rectangle4)[1] * 1f32];
        origin8[1] -= 4f32;
        origin8[0] -= (7 * to_dir(dir.0)) as f32;
    }
    if (t == 834 || t == 835) && p.frame != 10 {
        zero[1] += (p.height / 2) as f32;
        origin8 = [size_of(rectangle4)[0] * 0.5f32, size_of(rectangle4)[1] * 1f32];
        origin8[1] -= 4f32;
        origin8[0] -= (2 * to_dir(dir.0)) as f32;
    }
    // 30801-31225: the trail's numbers.
    let mut num164: i32 = 8;
    let mut num165: i32 = 2;
    let mut num166: i32 = 1;
    let mut num167 = 1f32;
    let mut num168 = 15f32;
    let mut num169 = 0f32;
    let mut value16 = rectangle4;
    let mut unified_random: Option<UnifiedRandom> = None;
    if t == 1055 {
        num165 = 1;
        num164 = p.frame;
        if p.frame == 8 {
            num164 -= 1;
        }
        if p.frame == 9 {
            num164 -= 2;
        }
    }
    if t == 1026 {
        num166 = 8;
        num164 = 0;
        num165 = -2;
        num167 = 0.5f32;
    } else if t == 909 {
        num166 = 5;
        num164 = 0;
        num165 = -1;
    } else if t == 503 {
        num164 = 9;
        num165 = 3;
        num167 = 0.5f32;
    } else if t == 261 {
        num166 = 18;
        num164 = 0;
        num165 = -2;
        num167 = 1.3f32;
    } else if t == 833 || t == 834 || t == 835 {
        num166 = 6;
        num164 = 0;
        num165 = -1;
        num167 = 1.5f32;
    } else if t == 818 {
        num166 = 18;
        num164 = 0;
        num165 = -2;
        num167 = 1f32;
    } else if t == 729 || t == 977 || t == 1045 {
        num166 = 18;
        num164 = 0;
        num165 = -2;
        num167 = 1.3f32;
    } else if t == 1001 {
        num166 = 10;
        num164 = 0;
        num165 = -2;
        num167 = 1.3f32;
        dir = if p.sprite_direction != 1 { (false, true) } else { (false, false) };
    } else if t == 976 {
        num166 = 18;
        num164 = 0;
        num165 = -3;
        num167 = 1.3f32;
        rectangle4 = [0, 20 * p.frame, 32, 18];
        value16 = rectangle4;
        origin8 = [size_of(rectangle4)[0] / 2f32, size_of(rectangle4)[1] / 2f32];
    } else if t == 686 || t == 711 || t == 1097 {
        num166 = 19;
        num164 = 0;
        num165 = -3;
        num167 = 0.5f32;
    } else if is_a_golf_ball(t) {
        num166 = 0;
        num164 = 0;
        num165 = -1;
        num167 = 2f32;
    } else if t == 671 {
        num166 = 5;
        num164 = 0;
        num165 = -1;
        num167 = 2.6f32;
    } else if t == 811 {
        num166 = 5;
        num164 = 0;
        num165 = -1;
        num167 = 2.6f32;
        projectile_color = clerp(projectile_color, WHITE, crate::proj_draw_cases_a::remap(p.ai[0], 0f32, 15f32, 1f32, 0.3f32));
    } else if t == 814 {
        num166 = 18;
        num164 = 0;
        num165 = -1;
        num167 = 1f32;
        projectile_color = clerp(projectile_color, WHITE, 0.35f32);
    } else if t == 755 {
        num166 = 5;
        num164 = 0;
        num165 = -1;
        num167 = 2.6f32;
    } else if t == 700 || t == 965 || t == 964 {
        num164 = 5;
        num165 = 1;
        num167 = 2.6f32;
    } else if t == 731 {
        num166 = 19;
        num164 = 0;
        num165 = -1;
        num167 = 0.5f32;
    } else if t == 864 {
        num166 = 12;
        num164 = 0;
        num165 = -1;
        num167 = 1.4f32;
        value16[1] += value16[3];
    } else if t == 916 {
        num166 = 19;
        num164 = 0;
        num165 = -1;
        num167 = 1.4f32;
        value16[1] += value16[3];
        // `unifiedRandom = _tempSeededRandom; unifiedRandom.SetSeed(proj.timeLeft)`.
        unified_random = Some(UnifiedRandom::new(p.time_left));
    } else if t == 873 {
        num166 = 39;
        num168 = 40f32;
        num164 = 0;
        num165 = -1;
        num167 = 1.4f32;
    } else if t == 931 || t == 1039 {
        num166 = 19;
        num168 = 20f32;
        num164 = 0;
        num165 = -1;
        num167 = 0.7f32;
    } else if t == 933 || t == 1100 {
        if !flag {
            num166 = 60;
            num168 = 60f32;
            num164 = 0;
            num165 = -15;
            num167 = 1f32;
        }
    } else if t == 872 {
        num166 = 79;
        num168 = 10f32;
        num164 = 0;
        num165 = -1;
        num167 = 1f32;
        value16[0] += value16[2];
    } else if t == 664 || t == 666 || t == 668 {
        num164 = 8;
        num165 = 2;
        num167 = 0.4f32;
    } else if t == 582 || t == 902 {
        if p.ai[2] == 1f32 {
            value15 = need!("Images/Extra_263").0;
        }
        num164 = 10;
        num165 = 2;
        num167 = 0.7f32;
        num169 = 0.2f32;
    } else if t == 675 {
        num164 = 5;
        num165 = 1;
        num167 = 0.4f32;
    } else if t == 638 {
        num164 = 5;
        num165 = 1;
        num167 = 1f32;
    } else if t == 660 {
        num164 = 3;
        num165 = 1;
        num167 = 8f32;
        rectangle4 = [38 * p.frame, 0, 38, 38];
        value16 = rectangle4;
        origin8 = [size_of(rectangle4)[0] / 2f32, size_of(rectangle4)[1] / 2f32];
    } else if t == 684 {
        num164 = 8;
        num165 = 1;
        num167 = 0.75f32;
    } else if t == 639 {
        num164 = 10;
        num165 = 1;
        num167 = 1f32;
    } else if t == 710 {
        num166 = 9;
        num164 = 0;
        num165 = -2;
        num167 = 0.5f32;
    } else if t == 640 {
        num164 = 20;
        num165 = 1;
        num167 = 1f32;
    } else if t == 436 {
        num165 = 2;
        num167 = 0.5f32;
    } else if t == 424 || t == 425 || t == 426 || t == 1037 || t == 1049 {
        num164 = 10;
        num165 = 2;
        num167 = 0.6f32;
    } else if t == 438 {
        num164 = 10;
        num165 = 2;
        num167 = 1f32;
    } else if t == 452 {
        num164 = 10;
        num165 = 3;
        num167 = 0.5f32;
    } else if t == 454 {
        num164 = 5;
        num165 = 1;
        num167 = 0.2f32;
    } else if t == 462 {
        num164 = 7;
        num165 = 1;
        num167 = 0.2f32;
    } else if t == 661 {
        num164 = 0;
        num165 = 1;
        num167 = 0.5f32;
    } else if t == 706 {
        num166 = 9;
        num164 = 0;
        num165 = -2;
        num167 = 0.5f32;
    } else if t == 585 {
        num164 = 7;
        num165 = 1;
        num167 = 0.2f32;
    } else if t == 459 {
        num164 = net_i32(p.scale * 8f32);
        num165 = num164 / 4;
        if num165 < 1 {
            num165 = 1;
        }
        num167 = 0.3f32;
    } else if t == 709 {
        num164 = 8;
        num165 = num164 / 4;
        if num165 < 1 {
            num165 = 1;
        }
        num167 = 0.5f32;
    } else if t == 532 {
        num164 = 10;
        num165 = 1;
        num167 = 0.7f32;
        num169 = 0.2f32;
    } else if t == 592 {
        num164 = 10;
        num165 = 2;
        num167 = 1f32;
    } else if t == 601 {
        num164 = 8;
        num165 = 1;
        num167 = 0.3f32;
    } else if t == 636 {
        num164 = 20;
        num165 = 3;
        num167 = 0.5f32;
    } else if t == 680 {
        num164 = 9;
        num165 = 3;
        num167 = 0.5f32;
    } else if t == 533 {
        if p.ai[0] >= 6f32 && p.ai[0] <= 8f32 {
            num164 = if p.ai[0] == 6f32 { 8 } else { 4 };
            num165 = 1;
            if p.ai[0] != 7f32 {
                num169 = 0.2f32;
            }
        } else {
            num165 = 0;
            num164 = num165;
        }
    }
    // 31226-31476: the afterimages.
    let trail_len = p.trail.len() as i32;
    let trail_cache_length = trail_cache_length(t);
    let trailing_mode = trailing_mode(t);
    let flip_sign = -(to_dir(dir.0) as f32);
    let mut num170 = num166;
    while (num165 > 0 && num170 < num164) || (num165 < 0 && num170 > num164) {
        'body: {
            if num170 >= trail_len {
                break 'body;
            }
            let k = num170 as usize;
            let mut color38 = projectile_color;
            if t == 408 || t == 435 || t == 682 || t == 732 || t == 731 || t == 1026 {
                color38 = clerp(color38, BLUE, 0.5f32);
            } else if t == 436 {
                color38 = clerp(color38, LIME_GREEN, 0.5f32);
            } else if (424..=426).contains(&t) {
                color38 = clerp(color38, RED, 0.5f32);
            } else if t == 1037 || t == 1049 {
                color38 = clerp(color38, RED, 0.5f32);
            } else if t == 640 || t == 639 {
                color38[3] = 127;
            } else if t == 671 {
                color38 = clerp(color38, PURPLE, num170 as f32 / num164 as f32);
            } else if t == 811 {
                color38 = clerp(color38, cmul(CRIMSON, 0.5f32), num170 as f32 / num164 as f32);
            } else if t == 814 {
                color38 = clerp(color38, cmul(color38, 0.5f32), num170 as f32 / num164 as f32);
            } else if t == 261 {
                color38 = clerp(color38, ci(60, 60, 60, 60), num170 as f32 / num164 as f32);
            } else if is_a_golf_ball(t) {
                color38 = clerp(color38, ci(255, 230, 40, 20), num170 as f32 / num164 as f32);
            }
            color38 = get_alpha(p, color38);
            if t == 438 {
                color38[1] /= num170 as u8;
                color38[2] /= num170 as u8;
            } else if t == 755 {
                color38 = ai_156_get_color(p);
            } else if t == 873 {
                color38 = ai_171_get_color(p, ctx);
                color38[3] /= 2;
                color38 = cmul(color38, lerp_value(0f32, 20f32, p.time_left as f32, true));
            } else if t == 931 {
                color38 = fairy_queen_weapons_color(p, 0.5f32);
                color38 = cmul(color38, lerp_value(0f32, 20f32, p.time_left as f32, true));
            } else if t == 1039 {
                color38 = constellation_color(p, 0.5f32);
                color38 = cmul(color38, lerp_value(0f32, 20f32, p.time_left as f32, true));
            } else if t == 872 {
                color38 = ai_173_get_color(p, ctx);
                color38 = cmul(color38, 0.4f32);
                color38[3] = fbyte(color38[3] as i32 as f32 * 0.6f32);
                if num170 > 80 {
                    color38 = cmul(color38, 0.15f32 * lerp_value(120f32, 80f32, num170 as f32, true));
                }
            } else if t == 864 {
                color38 = floating_dagger_minion_glow_color(p);
                color38[3] /= 4;
            } else if t == 682 {
                color38[1] /= num170 as u8;
            } else if t == 686 {
                if old_pos(p, k) == [0f32, 0f32] {
                    break 'body;
                }
                let num171 = num170 as f32 / num166 as f32;
                color38 = if !(num171 < 0.5f32) {
                    clerp(PURPLE, BLACK, lerp_value(0.5f32, 1f32, num171, false))
                } else {
                    clerp(color38, PURPLE, lerp_value(0f32, 0.5f32, num171, false))
                };
            } else if t == 1097 {
                if old_pos(p, k) == [0f32, 0f32] {
                    break 'body;
                }
                let num172 = num170 as f32 / num166 as f32;
                color38 = if !(num172 < 0.5f32) {
                    clerp(ORANGE_RED, RED, lerp_value(0.5f32, 1f32, num172, false))
                } else {
                    clerp(color38, ORANGE_RED, lerp_value(0f32, 0.5f32, num172, false))
                };
                if p.ai[1] == 1f32 {
                    color38 = clerp(color38, RED, num172 * 3f32);
                    color38 = clerp(color38, BLACK, lerp_value(0.33f32, 0.66f32, num172, false));
                    color38 = clerp(color38, TRANSPARENT, lerp_value(0.66f32, 1f32, num172, false));
                    num167 *= 1.25f32;
                }
            } else if t == 711 {
                if old_pos(p, k) == [0f32, 0f32] {
                    break 'body;
                }
                let num173 = num170 as f32 / num166 as f32;
                color38 = if !(num173 < 0.5f32) {
                    clerp(ci(128, 0, 255, 180), BLACK, lerp_value(0.5f32, 1f32, num173, false))
                } else {
                    clerp(color38, ci(128, 0, 255, 180), lerp_value(0f32, 0.5f32, num173, false))
                };
            } else if t == 684 {
                if num170 == 1 {
                    color38[2] /= 2;
                    color38[1] /= 2;
                    color38[3] /= 2;
                }
                color38[2] /= num170 as u8;
                color38[1] /= num170 as u8;
                color38[3] /= num170 as u8;
            } else if t == 706 || t == 710 {
                color38[2] /= num170 as u8;
                color38[1] /= num170 as u8;
                color38[3] /= num170 as u8;
            } else if t == 818 {
                let num174 = 0.3f32;
                let num175 = lerp_value(0f32, num174, p.ai[0], true) * lerp_value(1f32, 1f32 - num174, p.ai[0], true);
                // Two `GetLerpValue` calls whose results vanilla discards.
                let value17 = ci(255, 255, 255, 0);
                let mut our_favorite_color = OUR_FAVORITE_COLOR;
                our_favorite_color[3] = 0;
                our_favorite_color = cmul(our_favorite_color, num175);
                color38 = clerp(our_favorite_color, value17, num175);
            } else if t == 833 || t == 834 || t == 835 {
                let lerp_value2 = lerp_value(0f32, 6f32, length(p.velocity), true);
                color38 = clerp(color38, WHITE, lerp_value2 * 0.5f32);
                color38[3] = 0;
                color38 = cmul(color38, lerp_value2);
            } else if t == 592 {
                color38[0] /= num170 as u8;
                color38[1] /= num170 as u8;
            } else if t == 640 {
                color38[0] /= num170 as u8;
                color38[3] /= num170 as u8;
            } else if (424..=426).contains(&t) || t == 1037 || t == 1049 {
                color38[2] /= num170 as u8;
                color38[1] /= num170 as u8;
                color38[3] /= num170 as u8;
            } else if t == 964 || t == 965 {
                color38 = cmul(BLACK, opacity(p));
            }
            let mut num176 = (num164 - num170) as f32;
            if num165 < 0 {
                num176 = (num166 - num170) as f32;
            }
            color38 = cmul(color38, num176 / (trail_cache_length as f32 * 1.5f32));
            let mut vector38 = old_pos(p, k);
            let mut num177 = p.rotation;
            let mut sprite_effects = dir;
            if trailing_mode == 2 || trailing_mode == 3 || trailing_mode == 4 {
                num177 = p.trail[k].rot;
                if t != 1001 && t != 933 && t != 1100 {
                    let sprite_effects2 = p.trail[k].sprite_direction == -1;
                    sprite_effects.0 ^= sprite_effects2;
                }
            }
            if vector38 == [0f32, 0f32] {
                break 'body;
            }
            if t == 916 {
                let r = unified_random.as_mut().expect("916 seeds the random above");
                value16[1] += value16[3];
                value16[1] %= value16[3] * proj_frames(t);
                let mut color39 = ci(0, 0, 0, 255);
                let num178 = r.next_max(3);
                if num178 == 2 || num178 == 1 {
                    color39 = clerp(ci(106, 90, 205, 127), BLACK, 0.2f32 + 0.8f32 * r.next_float());
                }
                color38 = color39;
                let num179 = lerp_value(0f32, trail_cache_length as f32 * 0.75f32, num176, true);
                color38 = cmul(color38, num179);
                // `NextVector2Circular(8, 8)`: `NextVector2Unit() * (8, 8) * NextFloat()`.
                let unit = rot_vec(0f32 + PI * 2f32 * r.next_float());
                let v = [unit[0] * 8f32, unit[1] * 8f32];
                let kf = r.next_float();
                vector38 = add(vector38, [v[0] * kf, v[1] * kf]);
            }
            if t == 976 {
                let num180 = value16[3] + 2;
                value16[1] += num180;
                value16[1] %= num180 * 7;
                let tile = add(add(vector38, zero), [size(p)[0] / 2f32, size(p)[1] / 2f32]);
                let c = light(p, env, net_i32(tile[0]) >> 4, net_i32(tile[1]) >> 4);
                let v3 = [c[0] as f32 / 255f32, c[1] as f32 / 255f32, c[2] as f32 / 255f32];
                let len = ((v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2]) as f64).sqrt() as f32;
                color38 = cmul(color38, len / 1.74f32);
            }
            if t == 933 || t == 1100 {
                if flag {
                    color38 = cmul(WHITE, opacity(p));
                } else {
                    let tt = p.local_ai[0] - num170 as f32;
                    let num181 = lerp_value(0f32, 20f32, tt, true) * lerp_value(68f32, 60f32, tt, true);
                    let lerp_value3 = lerp_value(0f32, trail_cache_length as f32, num176, true);
                    color38 = cmul(cmul(cmul(WHITE, lerp_value3), opacity(p)), num181);
                }
            }
            let position4 = add(sub(add(add(vector38, zero), [size(p)[0] / 2f32, size(p)[1] / 2f32]), p.screen), gfx);
            let rot = num177 + num162 + p.rotation * num169 * (num170 - 1) as f32 * flip_sign;
            let sc = lerp(p.scale, num167, num170 as f32 / num168);
            put(out, value15, rf(value16), position4, color38, rot, origin8, [sc, sc], sprite_effects);
        }
        num170 += num165;
    }
    // 31477-31482.
    if t == 661 {
        let (e75, _) = need!("Images/Extra_75");
        let color40 = ci(120, 40, 222, 120);
        for num182 in 0..4 {
            let pos = add(add(sub(center(p), p.screen), gfx), mul(rotated_by(rot_vec(p.rotation), (PI / 2f32 * num182 as f32) as f64), 4f32));
            put(out, e75, rf(rectangle4), pos, color40, p.rotation, origin8, [p.scale, p.scale], dir);
        }
    }
    // 31484-31493.
    if t == 864 {
        let mut glow = floating_dagger_minion_glow_color(p);
        glow[3] /= 4;
        let mut value18 = rectangle4;
        value18[1] += value18[3];
        for num183 in 0..4 {
            let pos = add(add(sub(center(p), p.screen), gfx), mul(rotated_by(rot_vec(p.rotation), (PI / 2f32 * num183 as f32) as f64), 2f32));
            put(out, value15, rf(value18), pos, glow, p.rotation, origin8, [p.scale, p.scale], dir);
        }
    }
    // 31495-31526.
    if t == 873 || t == 931 || t == 1039 {
        let (value19, vsize) = need!("Images/Extra_98");
        let mut color41 = cmul(ai_171_get_color(p, ctx), 0.5f32);
        color41[3] = 0;
        if t == 931 {
            color41 = fairy_queen_weapons_color(p, 0f32);
        }
        if t == 1039 {
            color41 = constellation_color(p, 0f32);
        }
        let vector39 = add(sub(center(p), p.screen), gfx);
        put(out, value15, rf(rectangle4), vector39, color41, p.rotation, origin8, [p.scale * 0.9f32, p.scale * 0.9f32], dir);
        let mut color42 = color41;
        let origin9 = [vsize.0 as f32 / 2f32, vsize.1 as f32 / 2f32];
        let mut color43 = cmul(color41, 0.5f32);
        let num184 = lerp_value(15f32, 30f32, p.time_left as f32, true)
            * lerp_value(240f32, 200f32, p.time_left as f32, true)
            * (1f32 + 0.2f32 * ((p.global_time % 30f32 / 0.5f32 * (PI * 2f32) * 3f32) as f64).cos() as f32)
            * 0.8f32;
        let position5 = add(vector39, mul(safe_normalize(p.velocity), lerp(0.5f32, 1f32, p.local_ai[0] / 60f32)));
        let mut vector40 = [0.5f32 * num184, 5f32 * num184];
        let mut vector41 = [0.5f32 * num184, 2f32 * num184];
        color42 = cmul(color42, num184);
        color43 = cmul(color43, num184);
        if t == 931 || t == 1039 {
            vector40 = mul(vector40, 0.4f32);
            vector41 = mul(vector41, 0.4f32);
        }
        let full = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
        put(out, value19, full, position5, color42, PI / 2f32, origin9, vector40, dir);
        put(out, value19, full, position5, color42, 0f32, origin9, vector41, dir);
        put(out, value19, full, position5, color43, PI / 2f32, origin9, mul(vector40, 0.6f32), dir);
        put(out, value19, full, position5, color43, 0f32, origin9, mul(vector41, 0.6f32), dir);
    }
    // 31527-31605.
    if t == 755 {
        let mut color44 = ai_156_get_color(p);
        color44[3] = 120;
        for num185 in 0..4 {
            let pos = add(add(sub(center(p), p.screen), gfx), mul(rotated_by(rot_vec(p.rotation), (PI / 2f32 * num185 as f32) as f64), 2f32));
            put(out, value15, rf(rectangle4), pos, color44, p.rotation, origin8, [p.scale, p.scale], dir);
        }
    } else if t == 684 {
        let x11 = rot_vec(p.local_ai[0] * (PI * 2f32) / 30f32)[0];
        let mut color45 = ci(220, 40, 30, 40);
        color45 = cmul(color45, 0.75f32 + 0.25f32 * x11);
        for num186 in 0..8 {
            let pos = add(add(sub(center(p), p.screen), gfx), mul(rotated_by(rot_vec(p.rotation), (PI / 4f32 * num186 as f32) as f64), 4f32 + 1f32 * x11));
            put(out, value15, rf(rectangle4), pos, color45, p.rotation, origin8, [p.scale, p.scale], dir);
        }
    } else if is_a_golf_ball(t) {
        // The aiming block (31560-31585) needs the local player holding a club (`proj.owner == myPlayer`, `MouseWorld`):
        // the client's input UI; not taken (see the module notes).
        if !is_golf_ball_resting(p) {
            let mut golf_trail_color = golf_trail_color(t);
            let mut num188 = length(p.velocity) / 16f32;
            if num188 > 1f32 {
                num188 = 1f32;
            }
            golf_trail_color = cmul(golf_trail_color, num188);
            if old_pos(p, 4) != [0f32, 0f32] {
                projectile_color = WHITE;
                let mut num189 = 0f32;
                while num189 <= 1f32 {
                    let pos = add(sub(add(vlerp(old_pos(p, 4), p.position, num189), [size(p)[0] / 2f32, size(p)[1] / 2f32]), p.screen), gfx);
                    let sc = p.scale * lerp(0.7f32, 1.5f32, num189);
                    put(out, value15, rf(rectangle4), pos, cmul(golf_trail_color, num189), p.rotation, origin8, [sc, sc], dir);
                    num189 += 0.04f32;
                }
            }
            let pos = add(sub(add(p.position, [size(p)[0] / 2f32, size(p)[1] / 2f32]), p.screen), gfx);
            put(out, value15, rf(rectangle4), pos, golf_trail_color, p.rotation, origin8, [p.scale * 1.5f32, p.scale * 1.5f32], dir);
        }
    } else if t == 1049 {
        // 31604: `DrawProjWithStarryTrail` (7d6), before the body; the chain's `else` is not taken (the body follows).
        if crate::proj_draw_methods::starry_trail(p, env, projectile_color, out).is_err() {
            return false;
        }
    }
    // 31607-31619.
    if t == 964 || t == 965 {
        let mut color46 = VIOLET;
        if t == 965 {
            color46 = clerp(RED, WHITE, 0.5f32);
        }
        let color47 = cmul(cmul(color46, 0.5f32), opacity(p));
        let num190: f32 = if t == 964 { 60f32 } else { 30f32 };
        for num191 in 0..4 {
            let ang = p.ai[0] / num190 * (PI * 2f32) + PI / 2f32 * num191 as f32;
            let pos = add(add(sub(center(p), p.screen), gfx), mul(rotated_by(rot_vec(p.rotation), ang as f64), 6f32));
            put(out, value15, rf(rectangle4), pos, color47, p.rotation, origin8, [p.scale, p.scale], dir);
        }
    }
    // 31620-31667: the body.
    let mut color48 = get_alpha(p, projectile_color);
    let mut num192 = p.scale;
    let rotation24 = p.rotation + num162;
    if t == 640 {
        color48 = TRANSPARENT;
    }
    if t == 684 {
        color48[3] = 127;
    }
    if t == 873 {
        color48[3] /= 2;
    }
    if t == 931 || t == 1039 {
        color48[3] /= 2;
    }
    if t == 872 {
        color48 = cmul(ci(255, 255, 255, 0), opacity(p));
        num192 *= 0.9f32;
    }
    if t == 818 {
        color48 = TRANSPARENT;
    }
    if t == 916 {
        color48 = BLACK;
    }
    if t == 964 || t == 965 {
        color48 = cmul(BLACK, opacity(p));
    }
    if t == 1097 && p.ai[0] == 0f32 {
        color48 = TRANSPARENT;
    }
    if (t == 933 || t == 1100) && !flag {
        let t2 = p.local_ai[0];
        let num193 = lerp_value(0f32, 20f32, t2, true) * lerp_value(68f32, 60f32, t2, true);
        color48 = cmul(color48, num193);
    }
    let body_pos = add(sub(add(center(p), zero), p.screen), [0f32, p.gfx_offset_y + ctx.num151 as f32]);
    put(out, value15, rf(rectangle4), body_pos, color48, rotation24, origin8, [num192, num192], dir);
    // 31668-31716.
    if t == 894 {
        let (g, _) = need!("Images/Glow_282");
        let num194 = wrapped_lerp(0.6f32, 1f32, ((env.time_for_visual_effects as i32) % 70) as f32 / 70f32);
        let color = color_f(num194, num194, num194, 150f32);
        let pos = add(sub(add(center(p), zero), p.screen), gfx);
        put(out, g, rf(rectangle4), pos, color, p.rotation, origin8, [p.scale, p.scale], dir);
    }
    if t == 503 {
        let (e36, _) = need!("Images/Extra_36");
        let pos = add(sub(center(p), p.screen), gfx);
        put(out, e36, rf(rectangle4), pos, WHITE, p.local_ai[0], origin8, [p.scale, p.scale], dir);
    } else if t == 533 {
        let (g, _) = need!("Images/Glow_128");
        let pos = add(sub(center(p), p.screen), gfx);
        put(out, g, rf(rectangle4), pos, cmul(WHITE, 0.3f32), p.rotation, origin8, [p.scale, p.scale], dir);
    } else if t == 261 {
        let (g, _) = need!("Images/Glow_252");
        let mut num195 = 0.7f32;
        let num196 = length(p.velocity);
        if num196 < 0.3f32 && p.velocity[1] == 0f32 {
            num195 = lerp_value(0.02f32, 0.3f32, num196, true) * 0.7f32;
        }
        let pos = add(sub(center(p), p.screen), gfx);
        put(out, g, rf(rectangle4), pos, cmul(WHITE, num195), p.rotation, origin8, [p.scale, p.scale], dir);
    } else if t == 601 {
        let mut white2 = WHITE;
        white2[3] = 0;
        let pos = add(sub(center(p), p.screen), gfx);
        put(out, value15, rf(rectangle4), pos, white2, p.rotation, origin8, [p.scale * 0.7f32, p.scale * 0.7f32], dir);
    }
    if !flag && (t == 933 || t == 1100) {
        // 31702-31716 (an `else if` of the chain above; neither type takes an earlier branch).
        let t3 = p.local_ai[0];
        let num197 = lerp_value(0f32, 20f32, t3, true) * lerp_value(68f32, 60f32, t3, true);
        let base = add(sub(add(center(p), zero), p.screen), [0f32, p.gfx_offset_y]);
        let c = cmul(cmul(ci(255, 255, 255, 127), opacity(p)), num197);
        put(out, value15, rf(rectangle4), base, c, rotation24, origin8, [num192 * 1.25f32, num192 * 1.25f32], dir);
        let (full_blade_length, profile_colour) = crate::strip_drawers::fractal_profile(p.ai[1] as i32);
        let mut trail_color3 = profile_colour;
        trail_color3[3] /= 2;
        let tip = mul(rot_vec(p.rotation - PI / 2f32), full_blade_length / 2f32);
        let e98 = need!("Images/Extra_98");
        crate::proj_draw_cases_b::pretty_star(out, e98, opacity(p), dir, add(base, tip), cmul(WHITE, num197), cmul(trail_color3, num197), p.local_ai[0], 15f32, 30f32, 30f32, 45f32, 0f32, [5f32, 2f32], [1f32, 1f32]);
    }
    // The resting golf ball's `GolfBallOutline` (`IsPlayerHoldingClub(LocalPlayer)`, `proj.owner == myPlayer`): the local
    // player's aiming UI, not taken. 454's branch ends with `&& 0 == 1`.
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_follow_vanilla() {
        assert_eq!(turn01_to_cyclic010(0f32), 0f32);
        assert_eq!(turn01_to_cyclic010(0.5f32), 1f32);
        assert_eq!(ping_pong_from01_to010(0.25f32), 0.5f32);
        assert_eq!(ping_pong_from01_to010(-0.25f32), 0.5f32);
        assert_eq!(golf_trail_color(721), [160, 160, 255, 50]);
        assert!(in_list(739) && in_list(1097) && in_list(1049) && !in_list(672) && !in_list(1));
        // A fresh owner (not active) takes the plain hue: hsl(0.5 + ai[1]) at full opacity.
        let o = ProjOwner::default();
        assert_eq!(fairy_queen_weapons_color_full(&o, [0f32, 0f32], 0f32, 1f32, 0f32, 1f32, 0.5f32), hsl_to_rgb(0.5f32, 1f32, 0.5f32));
    }

    /// Every type of the list reads its trail from the snapshot (the trail table carries `oldPos`/`oldRot`/
    /// `oldSpriteDirection` for them).
    #[test]
    fn list_types_are_trail_readers() {
        for t in 0..crate::proj_draw_tables::PROJ_TYPE_COUNT as i32 {
            if in_list(t) {
                assert!(crate::proj_trail_readers::is_trail_reader(t, 0), "{t}");
            }
        }
    }
}
