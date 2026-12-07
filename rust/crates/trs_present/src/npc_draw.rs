//! The generic NPC draw (plan 69, 7c part 3 step 2): the part of vanilla's `Main.DrawNPCDirect` that every common NPC
//! takes (pristine `Main.cs`, the `default:` of the type switch at 25859-25901 and the `else` of the `aiStyle`/type chain
//! that leads to it, 25413-25763). Written as sprites in vanilla's call order, into the draw list of the frame.
//!
//! Inputs are the NPC's drawn state, read from the snapshot (v3) or from the probe's dump: the position, size, scale,
//! rotation, direction, frame rectangle, `gfxOffY`, alpha, `color`, and the lighting at the NPC's centre (`light`,
//! `Lighting.GetColor`, an input so the check can feed the same stub on both sides). The texture and its size are the
//! renderer's (`tex`, `tex_size`); `npcFrameCount` comes from [`crate::npc_frame_count`].
//!
//! Scope (what this function does NOT do; each is a later batch, see plan 69 "7c part 3 status"):
//! * the per-type offsets `num45`, `num46`, `num47` (vanilla's `NPCAddHeight` and the `num46` switch at 23237-23370) are
//!   inputs, 0 for the types this step covers;
//! * the type-specific draws before and after the generic one (glow masks, chains, `aiStyle` 7 and 13, the bestiary and
//!   portrait dummies, the shader sparkle of the `aiStyle` 7 default case) and the `confused` draw: not in this step;
//! * the buff tint (`GetNPCColorTintedByBuffs`), the `aiAction`/`ai`-dependent `GetAlpha` exceptions of the listed types,
//!   and the shimmer state (`shimmer` input, 0 when not shimmering): inputs.
//! * Deerclops (668) and Faeling (677) have their own draw functions and do not come here.

use trs_render::{Blend, Sprite, TextureId};

use crate::npc_frame_count::frame_count;

/// A colour as vanilla's `Microsoft.Xna.Framework.Color` (unpremultiplied bytes).
pub type Rgba = [u8; 4];

/// What the generic draw reads from the NPC and the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcDraw {
    pub npc_type: i32,
    /// `position` (top left of the hitbox) in world pixels.
    pub position: [f32; 2],
    /// `width` and `height` of the hitbox (integers in vanilla).
    pub width: i32,
    pub height: i32,
    /// `scale` and `rotation`.
    pub scale: f32,
    pub rotation: f32,
    /// `spriteDirection == 1` flips the texture horizontally (vanilla's `spriteEffects`).
    pub sprite_direction: i32,
    /// `gfxOffY`.
    pub gfx_offset_y: f32,
    /// `alpha` (0 opaque, 255 invisible).
    pub alpha: i32,
    /// `color` (the NPC's own tint; `default` is all zero and skips the second draw).
    pub color: Rgba,
    /// `frame`: the source rectangle (x, y, width, height), already set by `SetFrameSize`/`FindFrame`.
    pub frame: [i32; 4],
    /// `Lighting.GetColor` at the NPC's centre (the lighting's input for this draw).
    pub light: Rgba,
    /// `shimmerTransparency` (0 when the NPC is not shimmering; `CurrentlyShimmerTransparent` is the caller's test).
    pub shimmer: f32,
    /// `num45`, `num46`, `num47`: the per-type offsets (0 for the covered types).
    pub num45: f32,
    pub num46: f32,
    pub num47: f32,
    /// The screen position (`screenPos`).
    pub screen: [f32; 2],
}

/// `Main.DrawNPCDirect`'s generic draw: the texture, the frame's source rectangle and vanilla's call order (the alpha
/// draw, then the tint draw when `color` is set).
pub fn generic_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    let (tex_w, tex_h) = tex_size;
    let frames = frame_count(n.npc_type).max(1);
    // halfSize: Width() / 2 and Height() / npcFrameCount / 2, in integer arithmetic, then float.
    let half = [(tex_w / 2) as f32, ((tex_h / frames) / 2) as f32];
    let flip = n.sprite_direction == 1;
    // vanilla's `position27`, in the same operation order as the C# expression (float, left to right).
    let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_w as f32 * n.scale / 2f32
        + half[0] * n.scale
        + n.num45;
    let y = n.position[1] - n.screen[1] + n.height as f32 - tex_h as f32 * n.scale / frames as f32
        + 4f32
        + half[1] * n.scale
        + n.num47
        + n.num46
        + n.gfx_offset_y;
    let src = [
        n.frame[0] as f32,
        n.frame[1] as f32,
        n.frame[2] as f32,
        n.frame[3] as f32,
    ];
    let alpha = get_alpha(n, n.light);
    out.push(sprite(
        tex,
        src,
        [x, y],
        alpha,
        n.rotation,
        half,
        n.scale,
        flip,
    ));
    if n.color != [0, 0, 0, 0] {
        let tint = get_color(n, n.light);
        out.push(sprite(
            tex,
            src,
            [x, y],
            tint,
            n.rotation,
            half,
            n.scale,
            flip,
        ));
    }
}

/// `NPC.GetAlpha(newColor)` for the generic case: the light scaled by the alpha, then the shimmer. The type-specific
/// returns of `GetAlpha` (types 25, 30, 59, 60, 402, 484, 542-545, 681, 694 and the type 1 `ai[1]` cases) are not in
/// this step: the covered types do not reach them with their `ai` values (a probe check of the seeded state, plan 69).
pub fn get_alpha(n: &NpcDraw, new_color: Rgba) -> Rgba {
    let f = (255 - n.alpha) as f32 / 255f32;
    let mut r = (new_color[0] as i32 as f32 * f) as i32;
    let mut g = (new_color[1] as i32 as f32 * f) as i32;
    let mut b = (new_color[2] as i32 as f32 * f) as i32;
    let mut a = new_color[3] as i32 - n.alpha;
    if n.shimmer > 0f32 {
        let k = 1f32 - n.shimmer;
        r = (r as f32 * k) as u8 as i32;
        g = (g as f32 * k) as u8 as i32;
        b = (b as f32 * k) as u8 as i32;
        a = (a as f32 * k) as u8 as i32;
    }
    bytes([clamp(r), clamp(g), clamp(b), clamp(a)])
}

/// `NPC.GetColor(newColor)` for the generic case: the NPC's own `color` applied to the light. Type 1 (the blue slime)
/// multiplies the three channels instead of adding to them.
pub fn get_color(n: &NpcDraw, new_color: Rgba) -> Rgba {
    let c = n.color;
    let (mut r, mut g, mut b) = if n.npc_type == 1 {
        (
            (c[0] as i32 * new_color[0] as i32) / 255,
            (c[1] as i32 * new_color[1] as i32) / 255,
            (c[2] as i32 * new_color[2] as i32) / 255,
        )
    } else {
        (
            c[0] as i32 - (255 - new_color[0] as i32),
            c[1] as i32 - (255 - new_color[1] as i32),
            c[2] as i32 - (255 - new_color[2] as i32),
        )
    };
    let mut a = c[3] as i32 - (255 - new_color[3] as i32);
    r = clamp(r);
    g = clamp(g);
    b = clamp(b);
    a = clamp(a);
    if n.shimmer > 0f32 {
        let k = 1f32 - n.shimmer;
        r = (r as f32 * k) as u8 as i32;
        g = (g as f32 * k) as u8 as i32;
        b = (b as f32 * k) as u8 as i32;
        a = (a as f32 * k) as u8 as i32;
    }
    bytes([clamp(r), clamp(g), clamp(b), clamp(a)])
}

fn clamp(v: i32) -> i32 {
    v.clamp(0, 255)
}

fn bytes(c: [i32; 4]) -> Rgba {
    [c[0] as u8, c[1] as u8, c[2] as u8, c[3] as u8]
}

/// One sprite of the generic draw: the source rectangle at `pos` (where the origin lands), scaled, with the colour as
/// unpremultiplied bytes converted to 0..1 (the same convention as the gore draw).
fn sprite(
    tex: TextureId,
    src: [f32; 4],
    pos: [f32; 2],
    color: Rgba,
    rot: f32,
    origin: [f32; 2],
    scale: f32,
    flip_x: bool,
) -> Sprite {
    Sprite {
        texture: tex,
        src,
        dst: [pos[0], pos[1], src[2] * scale, src[3] * scale],
        color: [
            color[0] as f32 / 255f32,
            color[1] as f32 / 255f32,
            color[2] as f32 / 255f32,
            color[3] as f32 / 255f32,
        ],
        corners: None,
        rot,
        origin,
        flip_x,
        flip_y: false,
        blend: Blend::Alpha,
    }
}

/// `Main.NPCAddHeight(theNPC)` (pristine Main.cs 22227-22413), the per-type height offset of the NPC draw (`num47`),
/// times the scale. `town_ai5` is `townNPC && ai[0] == 5` and `town_slime` is `NPCID.Sets.IsTownSlime[type]`: the
/// two town-NPC inputs of the tail (the snapshot has no town state yet).
pub fn npc_add_height(t: i32, scale: f32, town_ai5: bool, town_slime: bool) -> f32 {
    let mut num = 0f32;
    if t == 125 {
        num = 30f32;
    } else if t == 54 {
        num = 2f32;
    } else if t == 205 {
        num = 8f32;
    } else if t == 182 {
        num = 24f32;
    } else if t == 178 {
        num = 2f32;
    } else if t == 126 {
        num = 30f32;
    } else if t == 6 || t == 173 {
        num = 26f32;
    } else if t == 94 {
        num = 14f32;
    } else if t == 7 || t == 8 || t == 9 {
        num = 13f32;
    } else if t == 98 || t == 99 || t == 100 {
        num = 13f32;
    } else if t == 95 || t == 96 || t == 97 {
        num = 13f32;
    } else if t == 10 || t == 11 || t == 12 {
        num = 8f32;
    } else if t == 13 || t == 14 || t == 15 {
        num = 26f32;
    } else if t == 175 {
        num = 4f32;
    } else if t == 520 {
        num = 2f32;
    } else if t >= 412 && t <= 414 {
        num = 18f32;
    } else if t == 48 {
        num = 32f32;
    } else if t == 49 || t == 51 {
        num = 4f32;
    } else if t == 60 {
        num = 10f32;
    } else if t == 62 || t == 66 || t == 156 {
        num = 14f32;
    } else if t == 63 || t == 64 || t == 103 {
        num = 4f32;
    } else if t == 65 {
        num = 5f32;
    } else if t == 69 {
        num = 4f32;
    } else if t == 70 {
        num = -4f32;
    } else if t == 72 {
        num = -2f32;
    } else if t == 83 || t == 84 {
        num = 20f32;
    } else if t == 150 || t == 151 || t == 158 {
        num = 10f32;
    } else if t == 152 {
        num = 6f32;
    } else if t == 153 || t == 154 {
        num = 2f32;
    } else if t == 165 || t == 237 || t == 238 || t == 240 || t == 531 {
        num = 10f32;
    } else if t == 39 || t == 40 || t == 41 {
        num = 26f32;
    } else if t >= 87 && t <= 92 {
        num = 56f32;
    } else if t >= 134 && t <= 136 {
        num = 30f32;
    } else if t == 169 {
        num = 8f32;
    } else if t == 174 {
        num = 6f32;
    } else if t == 369 {
        num = 2f32;
    } else if t == 376 {
        num = 6f32;
    } else if t == 579 {
        num = -2f32;
    } else if t == 613 || t == 612 {
        num = 2f32;
    }
    match t {
        269 | 270 | 271 | 274 | 277 => num -= 2f32,
        _ => {}
    }
    if town_ai5 {
        num -= 4f32;
        if t == 124 {
            num -= 2f32;
        }
        if t == 637 || t == 656 || town_slime {
            num -= 10f32;
        }
    }
    if t == 671 || t == 672 || t == 673 || t == 674 || t == 675 {
        num += 10f32;
    }
    num * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slime(alpha: i32, color: Rgba) -> NpcDraw {
        NpcDraw {
            npc_type: 1,
            position: [100.0, 200.0],
            width: 20,
            height: 16,
            scale: 1.0,
            rotation: 0.0,
            sprite_direction: 1,
            gfx_offset_y: 0.0,
            alpha,
            color,
            frame: [0, 0, 32, 52],
            light: [255, 255, 255, 255],
            shimmer: 0.0,
            num45: 0.0,
            num46: 0.0,
            num47: 0.0,
            screen: [90.0, 190.0],
        }
    }

    #[test]
    fn generic_draw_places_the_origin_as_vanilla_does() {
        // Texture 32x52 with one frame (blue slime's count is 2 in vanilla: this test uses the count from the table).
        let n = slime(0, [0, 0, 0, 0]);
        let mut out = Vec::new();
        generic_draw(&n, TextureId(7), (32, 52), &mut out);
        assert_eq!(out.len(), 1, "no second draw when color is default");
        let s = out[0];
        assert!(s.flip_x, "spriteDirection 1 flips");
        assert_eq!(s.src, [0.0, 0.0, 32.0, 52.0]);
        assert_eq!(s.origin[0], 16.0);
    }

    #[test]
    fn a_set_color_adds_the_second_draw_and_alpha_fades_the_light() {
        let n = slime(255, [10, 20, 30, 255]);
        assert_eq!(
            get_alpha(&n, [200, 200, 200, 255]),
            [0, 0, 0, 0],
            "alpha 255 is invisible"
        );
        let mut out = Vec::new();
        generic_draw(&n, TextureId(7), (32, 52), &mut out);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn add_height_follows_the_table_and_the_scale() {
        assert_eq!(npc_add_height(169, 1.0, false, false), 8.0);
        assert_eq!(npc_add_height(125, 2.0, false, false), 60.0);
        assert_eq!(
            npc_add_height(1, 1.0, false, false),
            0.0,
            "not in the table"
        );
        assert_eq!(
            npc_add_height(269, 1.0, false, false),
            -2.0,
            "the switch's -2"
        );
    }

    #[test]
    fn type_one_tints_by_multiplication() {
        let n = slime(0, [128, 255, 0, 255]);
        assert_eq!(get_color(&n, [255, 128, 255, 255]), [128, 128, 0, 255]);
    }
}
