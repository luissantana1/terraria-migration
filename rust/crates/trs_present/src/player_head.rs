//! The head layers (plan 69, 7e4): `Player.GetHelmetDrawOffset` and its addons (Player.cs 4640-4760), `ArmorIDs.Head.Sets.
//! FrontToBackID` (ArmorIDs.cs 14), and `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319).

use crate::player_body::{named_tex, players_tex, BodyDraw, BodyEnv, OFFSETS_PLAYER_HEADGEAR_Y};
use crate::player_colour::{color_clamped, get_immune_alpha, get_immune_alpha_pure, multiply, WHITE};
use crate::player_colour::Rgba;
use crate::player_quad::DrawData;

/// `Directions` (Player.cs 3833): `(direction, gravDir)`.
type Dirs = [f32; 2];

pub(crate) fn mul(v: [f32; 2], d: Dirs) -> [f32; 2] {
    [v[0] * d[0], v[1] * d[1]]
}

pub(crate) fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

/// `ArmorIDs.Head.Sets.FrontToBackID` (ArmorIDs.cs 14). `CreateIntSet(-1, ...)` takes (head, back head) pairs; every other
/// head has -1.
pub fn front_to_back_id(head: i32) -> i32 {
    match head {
        242 => 246,
        243 => 247,
        244 => 248,
        245 => 249,
        133 => 252,
        224 => 253,
        _ => -1,
    }
}

/// `GetHelmetOffsetAddonFromFaceHead` (Player.cs 4683): a face head (10-13, 15-18) moves some helmets.
fn addon_face_head(head: i32, face_head: i32, d: Dirs) -> [f32; 2] {
    if !matches!(face_head, 12 | 13 | 10 | 11 | 17 | 18 | 15 | 16) {
        return [0.0, 0.0];
    }
    let v = match head {
        16 | 21 | 24 | 65 | 67 | 94 | 95 | 96 | 159 | 222 | 231 | 250 => [2.0, 0.0],
        59 | 64 | 106 | 138 | 181 | 220 => [0.0, -2.0],
        26 | 51 | 60 | 81 | 289 => [2.0, -2.0],
        97 => [-2.0, 0.0],
        117 => [-4.0, 0.0],
        _ => return [0.0, 0.0],
    };
    mul(v, d)
}

/// `GetHelmetOffsetAddonFromMount` (Player.cs 4730): only the velociraptor (mount 54) moves helmets.
fn addon_mount(head: i32, mount_type: i32, d: Dirs) -> [f32; 2] {
    if mount_type != 54 {
        return [0.0, 0.0];
    }
    let v = match head {
        13 | 15 | 16 | 59 | 60 | 63 | 64 | 81 | 126 | 231 | 279 => [0.0, -2.0],
        2 | 5 | 10 | 12 | 25 | 84 | 85 | 116 | 117 | 138 | 141 | 143 | 160 | 178 | 183 | 191 | 194 | 197 | 217 | 218 | 233 | 245
        | 265 | 274 | 277 => [-2.0, 0.0],
        163 | 228 | 229 | 235 => [-2.0, 2.0],
        222 | 242 | 243 | 244 => [0.0, 2.0],
        73 | 91 | 227 | 280 => [-2.0, -2.0],
        195 => [-4.0, -2.0],
        241 => [-4.0, -14.0],
        272 => [-4.0, 4.0],
        203 => [0.0, -4.0],
        267 => [-2.0, -4.0],
        _ => return [0.0, 0.0],
    };
    mul(v, d)
}

/// `Player.GetHelmetDrawOffset(minimap = false)` (Player.cs 4640): the head-specific offsets, then the face-head and mount
/// addons.
pub fn helmet_draw_offset(head: i32, hair: i32, face_head: i32, mount_type: i32, direction: i32, grav_dir: f32) -> [f32; 2] {
    let d: Dirs = [direction as f32, grav_dir];
    let mut r = [0.0f32, 0.0];
    if head == 270 {
        r = mul([-10.0, 0.0], d);
        if direction == -1 {
            r[0] -= 2.0;
        }
    } else if head == 268 {
        r = mul([0.0, -6.0], d);
    } else if head == 222 {
        let y = if matches!(hair, 15 | 76 | 108) { 4.0 } else { 0.0 };
        r = mul([0.0, y], d);
    } else if head == 272 {
        if matches!(hair, 15 | 76 | 108) {
            r = mul([0.0, 4.0], d);
        }
    } else if head == 275 {
        r = mul([0.0, -4.0], d);
    }
    r = add(r, addon_face_head(head, face_head, d));
    r = add(r, addon_mount(head, mount_type, d));
    r
}

/// `colorArmorHead` after the head glow switch (PlayerDrawSet.cs 572-580): heads 171 and 189 use the immune-alpha colour of
/// (250, 250, 250), the counters' value (62.5 * (1 + 3)).
fn armour_colour(b: &BodyDraw) -> Rgba {
    if b.head == 171 || b.head == 189 {
        return get_immune_alpha_pure(Rgba { r: 250, g: 250, b: 250, a: 255 }, b.immune_alpha, b.shimmer_transparency, b.shadow);
    }
    b.color_armor_head
}

/// `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319): the back-head armour drawn behind the body, for the heads with a
/// `FrontToBackID` entry. The position is `helmetOffset` plus the body's origin, `headPosition` and `headVect`.
fn draw_01_3_head_part(b: &mut BodyDraw, env: &mut BodyEnv) {
    let num = front_to_back_id(b.head);
    if num < 0 {
        return;
    }
    // pos = helmetOffset, then ApplyHeadOffsetFromMount (the v16 mount frame).
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let helmet = add(helmet_draw_offset(b.head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir), head_offset_from_mount(b.mount_type, b.mount_frame, d));
    let bf = b.body_frame;
    let ix = (b.position[0] - env.screen[0] - (bf[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let iy = (b.position[1] - env.screen[1] + b.height as f32 - bf[3] as f32 + 4.0) as i32;
    let head_vect = [b.leg_frame[2] as f32 * 0.5, b.leg_frame[3] as f32 * 0.4];
    let pos = [
        helmet[0] + ix as f32 + b.head_position[0] + head_vect[0],
        helmet[1] + iy as f32 + b.head_position[1] + head_vect[1],
    ];
    let tex = named_tex(env, &format!("Images/Armor_Head_{num}"));
    let mut d = DrawData::new8(tex, pos, Some(bf), armour_colour(b), b.head_rotation, head_vect, 1.0, b.player_effect);
    d.shader = b.c_head;
    b.push(d);
}

/// `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319): the back head part, then `DrawPlayer_ChippysHeadband` for face 23.
pub fn draw_01_3_back_head(b: &mut BodyDraw, env: &mut BodyEnv) {
    draw_01_3_head_part(b, env);
    if b.face == 23 {
        draw_chippys_headband(b, env);
    }
}

/// `Utils.MultiLerp` (Utils.cs 279) with float arithmetic.
fn multi_lerp(percent: f32, floats: &[f32]) -> f32 {
    let num = 1f32 / (floats.len() as f32 - 1f32);
    let mut num2 = num;
    let mut num3 = 0usize;
    while percent / num2 > 1f32 && num3 < floats.len() - 2 {
        num2 += num;
        num3 += 1;
    }
    lerp_f(floats[num3], floats[num3 + 1], (percent - num * num3 as f32) / num)
}

/// `Vector2.Distance` (float: the square root of the squared differences).
fn distance(a: [f32; 2], c: [f32; 2]) -> f32 {
    let dx = a[0] - c[0];
    let dy = a[1] - c[1];
    (dx * dx + dy * dy).sqrt()
}

/// Sets the shader of the quads from `start` whose texture name starts with `prefix` (the layer's dye, 7e4-e2).
pub(crate) fn tag_shaders(b: &mut BodyDraw, start: usize, prefix: &str, shader: i32) {
    for q in b.cache[start..].iter_mut() {
        if q.texture.as_ref().map_or(false, |t| t.name.starts_with(prefix)) {
            q.shader = shader;
        }
    }
}

/// `DrawPlayer_ChippysHeadband` (PlayerDrawLayers.cs 2690), drawn from 01_3 for face 23 (7e4-e2). The rope's angle and
/// the swing come from the advanced shadows (`GetAdvancedShadow(k).Position`, k up to 30) and `Main.WindForVisuals`
/// (the snapshot's world wind).
fn draw_chippys_headband(b: &mut BodyDraw, env: &mut BodyEnv) {
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let tex = named_tex(env, "Images/Extra_279");
    let (tw, th) = tex.as_ref().map_or((0, 0), |t| (t.w, t.h));

    // The shadows: num11 = min(count - 1, 30); num12 = the sum of the distances from the oldest to the newest; num10 =
    // the angle from the player's position to shadow 1 (set on the last step, num13 == 1).
    let num11 = (b.adv_shadow_count - 1).min(30);
    let mut num12 = 0f32;
    let mut num10 = 0f32;
    let mut num13 = num11;
    while num13 > 0 {
        let a = b.adv_shadow_pos[num13 as usize];
        let c = b.adv_shadow_pos[(num13 - 1) as usize];
        if num13 == 1 {
            let dx = b.player_position[0] - a[0];
            let dy = b.player_position[1] - a[1];
            num10 = (dy as f64).atan2(dx as f64) as f32;
        }
        num12 += distance(a, c);
        num13 -= 1;
    }
    let num6 = (num12 / 160f32).clamp(0f32, 1f32);
    // The wind sway: -WindForVisuals * 0.45 * Directions.Y, times the MultiLerp of the misc counter.
    let mut num7 = (0f32 - env.wind) * 0.45f32 * d[1];
    let misc = b.misc_counter as f32;
    let num14 = multi_lerp((misc % 100f32) / 100f32, &[0.3, 0.5, 0.8, 1.0, 0.8, 1.0, 0.7, 0.6, 0.8, 0.3]);
    num7 *= num14;
    // The frame: 0 (below 0.4), a frame of 1..6 (0.4 to 0.8), or 7..12 (0.8 and up); `(int)Utils.Lerp` in double.
    let num4: i32 = if num6 >= 0.8f32 {
        let num15 = (misc % 18f32) / 18f32;
        (7.0f64 + (12.0 - 7.0) * num15 as f64) as i32
    } else if num6 >= 0.4f32 {
        let num15 = (misc % 24f32) / 24f32;
        (1.0f64 + (6.0 - 1.0) * num15 as f64) as i32
    } else {
        0
    };
    let mut num5 = num10;
    if num5 != 0f32 && d[0] == -1f32 {
        num5 += std::f32::consts::PI;
    }
    num5 += num7;
    num5 %= std::f32::consts::PI * 2f32;

    // The frame rectangle: Frame(1, 13, 0, num4) over the texture.
    let fh = th / 13;
    let src = [0, fh * num4, tw, fh];
    let mut origin = [26f32, 22f32];
    if d[0] == -1f32 {
        origin[0] = 46f32;
    }
    if d[1] == -1f32 {
        origin[1] = 56f32 - origin[1];
    }
    // vector3 = (int)(X - screen.X - rw/2 + width/2, Y - screen.Y + height - rh + 4) + headPosition + origin.
    let ix = (b.position[0] - env.screen[0] - (src[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let iy = (b.position[1] - env.screen[1] + b.height as f32 - src[3] as f32 + 4.0) as i32;
    let v3 = [((ix as f32) + b.head_position[0]) + origin[0], ((iy as f32) + b.head_position[1]) + origin[1]];
    // faceDrawOffset (GetFaceDrawOffset(23) is zero) + the mount vector, then + (1, -2) * Directions, then + vector3 + vector4.
    // On the velociraptor the head's offset, less the helmet's own unless the head is 241.
    let mount = if b.mount_type == 54 {
        let (h, a) = (head_offset_from_mount(54, b.mount_frame, d), addon_mount(b.head, 54, d));
        if b.head == 241 { h } else { [h[0] - a[0], h[1] - a[1]] }
    } else {
        mount_face_vector(b.mount_type, b.mount_frame, d)
    };
    let fo = add(mount, mul([1.0, -2.0], d));
    // vector4 = Main.OffsetsPlayerHeadgear[bodyFrame.Y / bodyFrame.Height] with Y - 2, times Directions.Y.
    let row = if b.body_frame[3] > 0 { (b.body_frame[1] / b.body_frame[3]) as usize } else { 0 };
    let oy = crate::player_body::OFFSETS_PLAYER_HEADGEAR_Y.get(row).copied().unwrap_or(0.0) - 2.0;
    let v4 = [0.0f32 * d[1], oy * d[1]];
    let pos = add(add(add(fo, [0.0, 0.0]), v3), v4);
    let colour = b.color_armor_head;
    let mut dd = DrawData::new8(tex, pos, Some(src), colour, num5, origin, 1.0, b.player_effect);
    dd.shader = b.c_face;
    b.push(dd);
}

/// `ArmorIDs.Head.Sets.HidesHead` (ArmorIDs.cs 18): the heads that hide the face.
pub(crate) const HIDES_HEAD: &[i32] = &[38, 135, 269, 282, 288];
/// `ArmorIDs.Face.Sets.DrawInFaceUnderHairLayer` (ArmorIDs.cs 2184).
pub(crate) const FACE_UNDER_HAIR: &[i32] = &[5];
/// `ArmorIDs.Face.Count` (ArmorIDs.cs 2243).
pub(crate) const FACE_COUNT: i32 = 24;

/// `headVect` (PlayerDrawSet.cs 1758): the leg frame's width times 0.5 and height times 0.4.
fn head_vect(b: &BodyDraw) -> [f32; 2] {
    [b.leg_frame[2] as f32 * 0.5, b.leg_frame[3] as f32 * 0.4]
}

/// The integer draw origin of the head layers: `(int)(Position.X - screen.X - bodyFrame.Width/2 + width/2)` and
/// `(int)(Position.Y - screen.Y + height - bodyFrame.Height + 4)`.
fn head_origin(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let bf = b.body_frame;
    let x = (b.position[0] - env.screen[0] - (bf[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let y = (b.position[1] - env.screen[1] + b.height as f32 - bf[3] as f32 + 4.0) as i32;
    [x as f32, y as f32]
}

/// `Player.GetFaceHeadOffsetFromHelmet` (Player.cs 4874): a face head moves under some helmets (`* Directions`).
pub(crate) fn face_head_offset_from_helmet(head: i32, face_head: i32, d: Dirs) -> [f32; 2] {
    if !matches!(face_head, 12 | 13 | 10 | 11 | 17 | 18 | 15 | 16) {
        return [0.0, 0.0];
    }
    let v = match head {
        20 | 221 => [0.0, -2.0],
        196 => [2.0, 0.0],
        _ => return [0.0, 0.0],
    };
    mul(v, d)
}

/// `Main.OffsetsPlayerHeadgear[bodyFrame.Y / bodyFrame.Height]` with `y -= 2`, times `-(flipped ? 1 : -1)` (eyelid).
fn eyelid_offset(b: &BodyDraw) -> [f32; 2] {
    let row = if b.body_frame[3] > 0 { (b.body_frame[1] / b.body_frame[3]) as usize } else { 0 };
    let y = crate::player_body::OFFSETS_PLAYER_HEADGEAR_Y.get(row).copied().unwrap_or(0.0) - 2.0;
    let sign = if b.player_effect & crate::player_quad::FLIP_V != 0 { -1.0f32 } else { 1.0f32 };
    [0.0f32 * sign, y * sign]
}

/// `DrawPlayer_21_Head_TheFace` (PlayerDrawLayers.cs 2574) and its eyelid (2654): the face, the skin and the eyes, the
/// eyelid of the eye frame, the darkness sheet and the face under the hair. Only the non-mount case is ported (a mount's
/// face and eyelid need `mountHandlesHeadDraw` and the mount frame: unported). The rest of `DrawPlayer_21_Head` (the hair,
/// the armour and the special heads) is not ported: its quads are not comparable (see `PARTIAL_LAYERS`).
pub fn draw_21_head(b: &mut BodyDraw, env: &mut BodyEnv) {
    // mountHandlesHeadDraw (mount 54): the renderer skips this call; 23_MountFront draws it (`draw_21_head_mounted`).
    if b.mount_type == 54 {
        return;
    }
    head21_body(b, env, false);
}

/// `DrawPlayer_21_Head` with mountHandlesHeadDraw, from 23_MountFront (PlayerDrawLayers.cs 3019), for the velociraptor (7e6-d2).
pub fn draw_21_head_mounted(b: &mut BodyDraw, env: &mut BodyEnv) {
    head21_body(b, env, true);
}

fn head21_body(b: &mut BodyDraw, env: &mut BodyEnv, mounted: bool) {
    let d: Dirs = [b.direction as f32, b.grav_dir];
    // The face mask under the head layer (flag5: no head, or a head in DrawFaceMaskUnderHeadLayer): not ported (7e4-e).
    // `pos` (ApplyHeadOffsetFromMount on zero): the mount's head offset, zero with no mount.
    let pos = head_offset_from_mount(b.mount_type, b.mount_frame, d);
    let origin = head_origin(b, env);
    let hv = head_vect(b);
    let hp = b.head_position;
    // DrawPlayer_21_Head: TheFace first (7e4-a), then the hair chain (7e4-b), then the armour (7e4-c).
    if mounted {
        the_face_mounted(b, env, origin, hv, hp, pos);
    } else {
        the_face(b, env, origin, hv, hp, pos);
    }
    // The face mask under the head layer (flag5: no head, or a head in DrawFaceMaskUnderHeadLayer; the mount-54 case
    // returned above): faceDrawOffset + pos + helmetOffset + origin + headPosition + headVect.
    let fm = b.face_mask;
    if fm > 0 && fm < FACE_COUNT && (b.head <= 0 || MASK_UNDER_HEAD.contains(&b.head)) {
        let helmet = helmet_draw_offset(b.head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir);
        let p = add(add(add(add(add(face_draw_offset(fm, b.head, d), pos), helmet), origin), hp), hv);
        let tex = named_tex(env, &format!("Images/Acc_Face_{fm}"));
        let mut dd = DrawData::new8(tex, p, Some(b.body_frame), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_face_mask;
        b.push(dd);
    }
    let hair_start = b.cache.len();
    draw_hair(b, env, hp, hv, pos);
    tag_shaders(b, hair_start, "Images/Player_Hair", b.hair_dye_packed);
    // The armour head quads take the head dye (cHead); the hair quads of the armour take the hair dye.
    let start = b.cache.len();
    draw_armour(b, env, hp, hv, pos);
    // The generic armour head (shader2) takes the skin dye for `UseSkinColor` heads (274, 277), else cHead.
    let armour_shader = if matches!(b.head, 274 | 277) { b.skin_dye } else { b.c_head };
    tag_shaders(b, start, "Images/Armor_Head_", armour_shader);
    tag_shaders(b, start, "Images/Player_Hair", b.hair_dye_packed);
    draw_beard(b, env, add(pos, add(add(origin, hp), hv)), hv);
    // The babyBird after the armour (PlayerDrawLayers.cs 2487, outside the head-137 block) (7e8-s4).
    draw_baby_bird(b, env, origin, hp, hv);
}

/// `ArmorIDs.Head.Sets.PreventBeardDraw` (ArmorIDs.cs 26).
pub(crate) const BEARD_PREVENT: &[i32] = &[118, 119, 107, 129, 127, 125, 136, 162, 168, 210, 213, 28, 135, 31, 17, 261, 169, 186, 47, 22, 105, 102, 120, 137, 199, 207, 260, 132, 155, 179, 108, 153, 164, 172, 208, 241, 271, 48, 154, 188, 187, 209, 46, 123, 269, 185, 276];

/// `Player.GetBeardOffsetAddonFromHelmet`.
pub(crate) fn beard_helmet_offset(head: i32, d: Dirs) -> [f32; 2] {
    match head {
        165 => mul([8.0, 0.0], d),
        146 | 148 | 150 | 152 => mul([2.0, 0.0], d),
        _ => [0.0, 0.0],
    }
}

/// The beard of `DrawPlayer_21_Head` (PlayerDrawLayers.cs 2428): 2, 3 and 4 have the hair's colour.
fn draw_beard(b: &mut BodyDraw, env: &mut BodyEnv, at: [f32; 2], hv: [f32; 2]) {
    let beard = env.extra.beard;
    let rider = b.mount_type == 54;
    if beard <= 0 || (BEARD_PREVENT.contains(&b.head) && !rider) {
        return;
    }
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let mut off = beard_helmet_offset(b.head, d);
    if rider && beard <= 4 {
        off = add(off, mul([8.0, 4.0], d));
        off = add(off, mul(match b.mount_frame { 6 => [0.0, 2.0], 7 => [-2.0, 4.0], _ => [0.0, 0.0] }, d));
    }
    let c = if (2..=4).contains(&beard) { b.color_hair } else { b.color_armor_head };
    let mut q = DrawData::new8(named_tex(env, &format!("Images/Acc_Beard_{beard}")), add(off, at), Some(b.body_frame), c, b.head_rotation, hv, 1.0, b.player_effect);
    q.shader = b.copied.beard;
    b.push(q);
}

/// The raw light vector at the mounted centre's tile (`(int)MountedCenter.X / 16`), the sample of GetColorClamped (7e8-s4).
fn mounted_light(b: &BodyDraw, env: &BodyEnv) -> Option<[f32; 3]> {
    let mc = b.mounted_center;
    env.light.map(|f| f((mc[0] as i32) / 16, (mc[1] as i32) / 16))
}

/// `DrawPlayer_21_Head`'s babyBird (PlayerDrawLayers.cs 2487-2513): the bird (Extra 100) on the head, whatever the head is.
/// Its colour is the armour head colour; on mounts 52 and 54 `GetImmuneAlphaPure(GetColorClamped(mounted centre, White))`.
/// Without a light sample on those mounts the bird is not drawn (recorded).
fn draw_baby_bird(b: &mut BodyDraw, env: &mut BodyEnv, origin: [f32; 2], hp: [f32; 2], hv: [f32; 2]) {
    if !b.baby_bird {
        return;
    }
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let mut pos2 = [0f32, 0f32];
    let mut color9 = b.color_armor_head;
    if b.mount_type == 52 || b.mount_type == 54 {
        let Some(light) = mounted_light(b, env) else {
            b.unported.push("21_Head 137 babyBird on mount 52/54: no light sample (BodyEnv::light)");
            return;
        };
        color9 = get_immune_alpha_pure(color_clamped(light, WHITE), b.immune_alpha, b.shimmer_transparency, b.shadow);
    }
    if b.mount_type == 52 {
        pos2 = [0f32 * d[0], 6f32 * d[1]];
    }
    if b.mount_type == 54 {
        let off = head_offset_from_mount(b.mount_type, b.mount_frame, d);
        pos2 = [pos2[0] + off[0], pos2[1] + off[1]];
        pos2 = [pos2[0] + -2f32 * d[0], pos2[1] + 2f32 * d[1]];
    }
    let row = if b.body_frame[3] > 0 { (b.body_frame[1] / b.body_frame[3]) as usize } else { 0 };
    let headgear = [0f32, crate::player_body::OFFSETS_PLAYER_HEADGEAR_Y.get(row).copied().unwrap_or(0.0)];
    let x = ((pos2[0] + origin[0]) + hp[0]) + hv[0] + headgear[0] * b.grav_dir;
    let y = ((pos2[1] + origin[1]) + hp[1]) + hv[1] + headgear[1] * b.grav_dir;
    let bf = b.body_frame;
    let bf7 = [bf[0], 0, bf[2], bf[3]];
    let t = named_tex(env, "Images/Extra_100");
    b.push(DrawData::new8(t, [x, y], Some(bf7), color9, b.head_rotation, hv, 1.0, b.player_effect));
}

/// `DrawPlayer_21_Head_TheFace` with mountHandlesHeadDraw (PlayerDrawLayers.cs 2579): the velociraptor's eyelid (2583),
/// then the face under the hair where the mount allows it. The skin and the face head are the non-mount branch. The
/// eyelid's colour on a head other than 288 is a lighting sample at the mounted centre, not in the snapshot: not ported.
fn the_face_mounted(b: &mut BodyDraw, env: &mut BodyEnv, origin: [f32; 2], hv: [f32; 2], hp: [f32; 2], pos: [f32; 2]) {
    let bf = b.body_frame;
    // `pos + Vector2(ix, iy) + headPosition + headVect` (the eyelid's `vector` is the headgear offset).
    let pbase = [((pos[0] + origin[0]) + hp[0]) + hv[0], ((pos[1] + origin[1]) + hp[1]) + hv[1]];
    let eyelid = players_tex(env, b.skin_var, 15);
    if eyelid.as_ref().map_or(false, |t| t.w > 0 && t.h > 0) {
        let t = eyelid.unwrap();
        if b.head == 288 {
            // The eyelid is black in frame 2 (`mountDrawsEyelid && head == 288`).
            let fh = t.h / 3;
            let src = [0, 2 * fh, t.w, fh];
            let v = eyelid_offset(b);
            let mut e = DrawData::new8(Some(t), [pbase[0] + v[0], pbase[1] + v[1]], Some(src), Rgba { r: 0, g: 0, b: 0, a: 255 }, b.head_rotation, hv, 1.0, b.player_effect);
            e.shader = b.skin_dye;
            b.push(e);
        } else if b.mount_type == 54 {
            // The velociraptor's eyelid colour: GetImmuneAlpha(GetColorClamped(MountedCenter / 16, (158, 92, 67))) (7e8-s4).
            match mounted_light(b, env) {
                Some(light) => {
                    let c = get_immune_alpha(color_clamped(light, Rgba { r: 158, g: 92, b: 67, a: 255 }), b.immune_alpha, b.shimmer_transparency, b.shadow);
                    let fh = t.h / 3;
                    let src = [0, b.eye_frame * fh, t.w, fh];
                    let v = eyelid_offset(b);
                    let mut e = DrawData::new8(Some(t), [pbase[0] + v[0], pbase[1] + v[1]], Some(src), c, b.head_rotation, hv, 1.0, b.player_effect);
                    // vanilla: `shader = drawPlayer.cMount` on the mount-54 eyelid (PlayerDrawLayers.cs 2658).
                    e.shader = b.c_mount;
                    b.push(e);
                }
                None => b.unported.push("21_Head eyelid on mount 54: no light sample (BodyEnv::light)"),
            }
        } else {
            // A head other than 288 on another mount: the eyelid takes the head colour and the eye frame.
            let fh = t.h / 3;
            let src = [0, b.eye_frame * fh, t.w, fh];
            let v = eyelid_offset(b);
            let mut e = DrawData::new8(Some(t), [pbase[0] + v[0], pbase[1] + v[1]], Some(src), b.color_head, b.head_rotation, hv, 1.0, b.player_effect);
            e.shader = b.skin_dye;
            b.push(e);
        }
    }
    // The face under the hair: on the velociraptor only the CanDrawOnVelociraptorMount faces (2586).
    let face = b.face;
    let face_head = b.face_head;
    if face > 0 && FACE_UNDER_HAIR.contains(&face) && FACE_ON_VELOCIRAPTOR.contains(&face) {
        let num = if face == 5 && (10..=13).contains(&face_head) { 2.0 * b.direction as f32 } else { 0.0 };
        let p = [((pos[0] + (origin[0] + num)) + hp[0]) + hv[0], ((pos[1] + origin[1]) + hp[1]) + hv[1]];
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_face;
        b.push(dd);
    }
}

/// `DrawPlayer_21_Head_TheFace` (7e4-a). See `draw_21_head`.
fn the_face(b: &mut BodyDraw, env: &mut BodyEnv, origin: [f32; 2], hv: [f32; 2], hp: [f32; 2], pos: [f32; 2]) {
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let bf = b.body_frame;
    // `new Vector2(ix, iy) + headPosition + headVect` (the `pos` of the mount case is zero here).
    let base = [(origin[0] + hp[0]) + hv[0], (origin[1] + hp[1]) + hv[1]];
    let face = b.face;
    let face_head = b.face_head;
    let hides = b.head >= 0 && HIDES_HEAD.contains(&b.head);
    let under_hair = face > 0 && FACE_UNDER_HAIR.contains(&face);

    if !hides && face_head > 0 && face_head < FACE_COUNT {
        // The face head, then the face under the hair (the faceHead branch; `num` moves it for face 5).
        let v = add(face_head_offset_from_helmet(b.head, face_head, d), pos);
        let tex = named_tex(env, &format!("Images/Acc_Face_{face_head}"));
        b.push(DrawData::new8(tex, [base[0] + v[0], base[1] + v[1]], Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
        if !under_hair {
            return;
        }
        let num = if face == 5 && (10..=13).contains(&face_head) { 2.0 * b.direction as f32 } else { 0.0 };
        let p = [((pos[0] + (origin[0] + num)) + hp[0]) + hv[0], ((pos[1] + origin[1]) + hp[1]) + hv[1]];
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        b.push(DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
        return;
    }
    if b.invis || hides {
        return;
    }
    // The `pos`-prefixed draws (`pos + Vector2(ix, iy) + headPosition + headVect`).
    let pbase = [((pos[0] + origin[0]) + hp[0]) + hv[0], ((pos[1] + origin[1]) + hp[1]) + hv[1]];
    // The skin, the eye whites and the eyes: TextureAssets.Players[skinVar, 0..2].
    let skin = b.skin_var;
    let parts = [(0, b.color_head), (1, b.color_eye_whites), (2, b.color_eyes)];
    for (k, colour) in parts {
        let tex = players_tex(env, skin, k);
        let colour = if k == 0 { b.color_head } else { colour };
        let mut d_skin = DrawData::new8(tex, base, Some(bf), colour, b.head_rotation, hv, 1.0, b.player_effect);
        if k == 0 {
            d_skin.shader = b.skin_dye;
        }
        b.push(d_skin);
    }
    // The eyelid (`DrawPlayer_21_Head_TheFace_Eyelid`): sheet 15, three frames, the frame of `eyeHelper`.
    let eyelid = players_tex(env, skin, 15);
    if eyelid.as_ref().map_or(false, |t| t.w > 0 && t.h > 0) {
        let t = eyelid.unwrap();
        let v = eyelid_offset(b);
        let fh = t.h / 3;
        let src = [0, b.eye_frame * fh, t.w, fh];
        let p = [pbase[0] + v[0], pbase[1] + v[1]];
        let mut e = DrawData::new8(Some(t), p, Some(src), b.color_head, b.head_rotation, hv, 1.0, b.player_effect);
        e.shader = b.skin_dye;
        b.push(e);
    }
    if b.yoraiz0r_darkness {
        let tex = named_tex(env, "Images/Extra_67");
        let mut e = DrawData::new8(tex, pbase, Some(bf), b.color_head, b.head_rotation, hv, 1.0, b.player_effect);
        e.shader = b.skin_dye;
        b.push(e);
    }
    if under_hair {
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        b.push(DrawData::new8(tex, pbase, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
    }
}

/// Heads whose `DrawPlayer_21_Head` chain draws special hair or armour (the 270, 282, flag, 259 branches): not ported (7e4-c).
const SPECIAL_CHAIN_HEADS: &[i32] = &[270, 282, 14, 56, 114, 158, 69, 180, 259];
/// `ArmorIDs.Face.Sets.PreventHairDraw` (ArmorIDs.cs 2180): the faces that hide the hair in 21_Head.
const FACE_PREVENTS_HAIR_DRAW: &[i32] = &[2, 3, 4, 19];

/// `hairFrontFrame` (PlayerDrawSet.cs 1783-1793): the body frame less two rows, its Y less 336 (not below 0); height 0 when
/// the hair is hidden, 26 under back hair.
fn hair_front_frame(b: &BodyDraw, hide: bool, back: bool) -> [i32; 4] {
    let bf = b.body_frame;
    let mut f = [bf[0], bf[1] - 336, bf[2], bf[3] - 2];
    if f[1] < 0 {
        f[1] = 0;
    }
    if hide {
        f[3] = 0;
    } else if back {
        f[3] = 26;
    }
    f
}

/// `DrawPlayer_21_Head`'s hair position: the floored body origin, then `headPosition` and `headVect`, the flip's row
/// offset, then `hairOffset` (PlayerDrawLayers.cs 2110-2119).
fn hair_position(b: &BodyDraw, env: &BodyEnv, front: [i32; 4], hat: bool, hp: [f32; 2], hv: [f32; 2], pos: [f32; 2]) -> [f32; 2] {
    let vx = (-(b.body_frame[2] / 2) + b.width / 2) as f32;
    let vy = (b.height - b.body_frame[3] + 4) as f32;
    let fx = ((b.position[0] - env.screen[0]) + vx).trunc();
    let fy = ((b.position[1] - env.screen[1]) + vy).trunc();
    let mut p = [fx + hp[0] + hv[0] + pos[0], fy + hp[1] + hv[1] + pos[1]];
    if b.player_effect & crate::player_quad::FLIP_V != 0 {
        p[1] += (b.body_frame[3] - front[3]) as f32;
    }
    let off = crate::player_body::hair_draw_offset(b.hair, hat, b.direction as f32, b.grav_dir);
    [p[0] + off[0], p[1] + off[1]]
}

/// The hair chain of `DrawPlayer_21_Head` (PlayerDrawLayers.cs 2110-2437), non-mount (7e4-b): the full-hair hair (the
/// full-hair armour is unported), the hat hair (Player_HairAlt), and the hair in front when no helmet is worn (the chain's
/// last branch: head -1 or 0, or 28; a face in PreventHairDraw hides it). Heads of the special chain are unported.
fn draw_hair(b: &mut BodyDraw, env: &mut BodyEnv, hp: [f32; 2], hv: [f32; 2], pos: [f32; 2]) {
    if !flag4(b) {
        return;
    }
    let st = crate::player_body::hair_settings(b.head, b.hair, b.face, b.face_head);
    let hide = st.hide_hair || b.hide_except_helmets;
    let front = hair_front_frame(b, hide, st.back_hair_draw);
    if b.head == 259 {
        // The head-259 branch draws its hair itself, after its hats (draw_head_259).
        return;
    }

    let pos = hair_position(b, env, front, st.hat_hair, hp, hv, pos);
    let hair_tex = |env: &BodyEnv, k: i32| named_tex(env, &format!("Images/Player_Hair_{}", k + 1));
    let alt_tex = |env: &BodyEnv, k: i32| named_tex(env, &format!("Images/Player_HairAlt_{}", k + 1));
    if st.full_hair && !b.invis {
        let t = hair_tex(env, b.hair);
        b.push(DrawData::new8(t, pos, Some(front), b.color_hair, b.head_rotation, hv, 1.0, b.player_effect));
    }
    if st.hat_hair && !b.invis {
        let t = alt_tex(env, b.hair);
        b.push(DrawData::new8(t, pos, Some(front), b.color_hair, b.head_rotation, hv, 1.0, b.player_effect));
    }
    let no_helmet = b.head <= 0 || b.head == 28;
    if no_helmet && !b.invis && (b.face < 0 || !FACE_PREVENTS_HAIR_DRAW.contains(&b.face)) {
        let t = hair_tex(env, b.hair);
        b.push(DrawData::new8(t, pos, Some(front), b.color_hair, b.head_rotation, hv, 1.0, b.player_effect));
    }
}

/// `ArmorIDs.Head.Sets.UseSkinColor` (ArmorIDs.cs): the heads whose armour takes the skin colour.
pub(crate) const USE_SKIN_COLOR: &[i32] = &[274, 277];

/// `headGlowMask` and `headGlowColor` (PlayerDrawSet.cs 520-650) for the heads whose glow is ported. The counters num2..num5
/// are 3 (the reset after their increments). `None` is no glow; `Err` is a glow not ported (the TV screen 309 and its head
/// 271, the random 273, the chicken bones 284 and the Luna 292 colours).
/// `MathHelper.Lerp` (a + (b - a) * t) and `Utils.GetLerpValue` (Utils.cs 315), `Utils.Remap` (clamped), `Utils.WrappedLerp`.
fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Color.Lerp` (per channel, truncated), with the amount clamped to [0, 1].
pub(crate) fn lerp_colour(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0f32, 1f32);
    let ch = |x: u8, y: u8| lerp_f(x as f32, y as f32, t) as u8;
    Rgba { r: ch(a.r, b.r), g: ch(a.g, b.g), b: ch(a.b, b.b), a: ch(a.a, b.a) }
}
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0f32;
            }
            if t > to {
                return 1f32;
            }
        } else {
            if t < to {
                return 1f32;
            }
            if t > from {
                return 0f32;
            }
        }
    }
    (t - from) / (to - from)
}
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp_f(to_min, to_max, get_lerp_value(from_min, from_max, v, true))
}
fn wrapped_lerp(v1: f32, v2: f32, percent: f32) -> f32 {
    let mut n = percent * 2f32;
    if n > 1f32 {
        n = 2f32 - n;
    }
    lerp_f(v1, v2, n)
}
/// `Color.Transparent` when the player is hidden (hideEntirePlayer, or the except-helmets flag), else the colour.
fn hidden(b: &BodyDraw) -> bool {
    b.hide_entire_player || b.hide_except_helmets
}
/// `PlayerDrawLayers.GetLunaGlowColor(scaleByShadow: false)` (PlayerDrawLayers.cs 183): (255,255,255,100) times the remap of the misc counter.
fn luna_colour(b: &BodyDraw) -> Rgba {
    if hidden(b) {
        return Rgba { r: 0, g: 0, b: 0, a: 0 };
    }
    let n = remap(wrapped_lerp(0f32, 1f32, (b.misc_counter % 100) as f32 / 100f32), 0f32, 1f32, 0.85f32, 1f32);
    multiply(Rgba { r: 255, g: 255, b: 255, a: 100 }, n)
}
/// `PlayerDrawLayers.GetChickenBonesGlowColor(scaleByShadow: false)` (PlayerDrawLayers.cs 164), for the head glow.
fn chicken_bones_colour(b: &BodyDraw) -> Rgba {
    if hidden(b) {
        return Rgba { r: 0, g: 0, b: 0, a: 0 };
    }
    let n = remap(wrapped_lerp(0f32, 1f32, (b.misc_counter % 100) as f32 / 100f32), 0f32, 1f32, 0.8f32, 1f32);
    multiply(Rgba { r: 255, g: 255, b: 255, a: 0 }, n)
}

fn head_glow(b: &BodyDraw) -> Result<Option<(i32, Rgba)>, &'static str> {
    // Stealth fades it with the other glows.
    let g = head_glow_bright(b)?;
    Ok(if b.glow_fade == 1f32 { g } else { g.map(|(mask, c)| (mask, multiply(c, b.glow_fade))) })
}

fn head_glow_bright(b: &BodyDraw) -> Result<Option<(i32, Rgba)>, &'static str> {
    let t = |a: u8| Rgba { r: 250, g: 250, b: 250, a };
    let w = |a: u8| Rgba { r: 255, g: 255, b: 255, a };
    let g = |c: u8, a: u8| Rgba { r: c, g: c, b: c, a };
    let mouse = b.mouse_text_color as f32 / 255f32;
    Ok(match b.head {
        169 => Some((15, t(0))),
        216 => Some((256, g(127, 0))),
        210 => Some((242, g(127, 0))),
        214 => Some((245, b.arkhalis_color)),
        240 => Some((273, Rgba { r: 230, g: 230, b: 230, a: 60 })),
        267 => Some((301, Rgba { r: 230, g: 230, b: 230, a: 60 })),
        268 => {
            let n = mouse * mouse;
            Some((302, multiply(w(255), n)))
        }
        269 => Some((304, Rgba { r: 200, g: 200, b: 200, a: 255 })),
        270 => Some((305, Rgba { r: 200, g: 200, b: 200, a: 150 })),
        271 => Some((309, Rgba { r: 255, g: 255, b: 255, a: 255 })),
        170 => Some((16, t(0))),
        189 => Some((184, t(0))),
        175 => Some((41, w(0))),
        193 => Some((209, w(127))),
        109 => Some((208, w(0))),
        178 => Some((96, w(0))),
        282 => {
            let n = mouse * mouse;
            Some((357, multiply(w(0), n)))
        }
        285 => Some((367, w(0))),
        291 => Some((375, w(255))),
        284 => Some((365, chicken_bones_colour(b))),
        292 => Some((378, luna_colour(b))),
        _ => None,
    })
}

/// Heads of the generic armour branch that draw more than the armour and the glow: not ported (7e4-c's declared rest).
/// Heads whose generic armour is drawn but whose extra quads are not ported yet (214: the lerped glow, its stealth colour;
/// 137: the jack-o-lantern flames, which need `itemFlamePos`, and the babyBird chain).
const GENERIC_UNPORTED_HEADS: &[i32] = &[214, 137];

/// The armour sub-draws of `DrawPlayer_21_Head` (PlayerDrawLayers.cs 2110-2330): the full-hair armour (line 2116), and the
/// plain helmet (the generic branch: `head > 0`, not 28, not in the special chain) with its glow mask (the head glow switch).
fn draw_armour(b: &mut BodyDraw, env: &mut BodyEnv, hp: [f32; 2], hv: [f32; 2], pos: [f32; 2]) {
    if !flag4(b) {
        return;
    }
    let st = crate::player_body::hair_settings(b.head, b.hair, b.face, b.face_head);
    let helmet = add(helmet_draw_offset(b.head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir), pos);
    let bf = b.body_frame;
    let ix = (b.position[0] - env.screen[0] - (bf[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let iy = (b.position[1] - env.screen[1] + b.height as f32 - bf[3] as f32 + 4.0) as i32;
    // helmetOffset + Vector2(ix, iy) + headPosition + headVect
    let at = |x: f32, y: f32| -> [f32; 2] { [((x + ix as f32) + hp[0]) + hv[0], ((y + iy as f32) + hp[1]) + hv[1]] };
    let skin = USE_SKIN_COLOR.contains(&b.head);
    // colorHead, or colorDisplayDollSkin for a display doll (the v16 input).
    let skin_col = if b.display_doll { b.color_display_doll_skin } else { b.color_head };
    let armour_col = if skin { skin_col } else { armour_colour(b) };
    let tex_name = format!("Images/Armor_Head_{}", b.head);
    if st.full_hair && !SPECIAL_CHAIN_HEADS.contains(&b.head) && b.head > 0 {
        let p = at(helmet[0], helmet[1]);
        let t = named_tex(env, &tex_name);
        b.push(DrawData::new8(t, p, Some(bf), armour_col, b.head_rotation, hv, 1.0, b.player_effect));
    }
    let p = at(helmet[0], helmet[1]);
    if b.head == 270 {
        // The `flag4 && head == 270` branch: the helmet and its glow, the body frame two columns wider.
        let mut bfw = bf;
        bfw[2] += 2;
        let t = named_tex(env, &tex_name);
        b.push(DrawData::new8(t, p, Some(bfw), armour_col, b.head_rotation, hv, 1.0, b.player_effect));
        if let Ok(Some((mask, colour))) = head_glow(b) {
            let t = named_tex(env, &format!("Images/Glow_{mask}"));
            b.push(DrawData::new8(t, p, Some(bfw), colour, b.head_rotation, hv, 1.0, b.player_effect));
        }
        return;
    }
    if b.head == 282 {
        // The `flag4 && head == 282` branch: a helmet frame that cycles with miscCounter, its headgear offset, and the
        // glow of the whole sheet's first frame (headGlowColor, the mouse text colour squared).
        let num4 = (b.misc_counter % 36) / 4;
        let mut bf2 = bf;
        bf2[1] = bf[3] * num4;
        let bf3 = [0, 0, bf[2], bf[3]];
        let idx = (bf[1] / 56) as usize;
        let idx = if idx >= 20 { 0 } else { idx };
        let sign = if b.player_effect & crate::player_quad::FLIP_V != 0 { -1f32 } else { 1f32 };
        let v2 = [0f32 * sign, (OFFSETS_PLAYER_HEADGEAR_Y[idx] - 2f32) * sign];
        let p2 = at(v2[0] + helmet[0], v2[1] + helmet[1]);
        let t = named_tex(env, &tex_name);
        b.push(DrawData::new8(t, p2, Some(bf2), armour_col, b.head_rotation, hv, 1.0, b.player_effect));
        if let Ok(Some((mask, colour))) = head_glow(b) {
            let t = named_tex(env, &format!("Images/Glow_{mask}"));
            b.push(DrawData::new8(t, p2, Some(bf3), colour, b.head_rotation, hv, 1.0, b.player_effect));
        }
        return;
    }
    if b.head == 13 {
        // The `head == 13` hats (GetHatStacks 205) stand in for the generic armour quad.
        let n = hat_stacks(b, 205);
        let num10 = std::f32::consts::PI / 60f32;
        let num11 = (num10 * b.position[0]) % (std::f32::consts::PI * 2f32);
        for i in 0..n {
            let a = (num11 + num10 * i as f32) as f64;
            let nx = -(a.sin() as f32) * (i as f32 / 30f32) * 2f32;
            let yr = ((((b.position[1] - env.screen[1]) + b.height as f32) - bf[3] as f32) + 4f32) - (4 * i) as f32;
            let x = ix as f32 + nx;
            let y = yr as i32 as f32;
            let q = [((helmet[0] + x) + hp[0]) + hv[0], ((helmet[1] + y) + hp[1]) + hv[1]];
            let t = named_tex(env, &tex_name);
            b.push(DrawData::new8(t, q, Some(bf), armour_col, b.head_rotation, hv, 1.0, b.player_effect));
        }
        return;
    }
    if b.head == 265 {
        draw_head_265(b, env, helmet, hp, hv, armour_col);
        return;
    }
    if FLAG_HEADS.contains(&b.head) {
        // The `flag4 & flag` branch: one helmet quad, with the body frame less 8 rows (and headVect moved at a non-zero frame row).
        let mut bf4 = bf;
        let mut hv4 = hv;
        if b.grav_dir == 1f32 {
            if bf4[1] != 0 {
                bf4[1] -= 2;
                hv4[1] += 2f32;
            }
            bf4[3] -= 8;
        } else if bf4[1] != 0 {
            bf4[1] -= 2;
            hv4[1] -= 10f32;
            bf4[3] -= 8;
        }
        let t = named_tex(env, &tex_name);
        b.push(DrawData::new8(t, p, Some(bf4), armour_col, b.head_rotation, hv4, 1.0, b.player_effect));
        return;
    }
    if b.head == 259 {
        draw_head_259(b, env, helmet, hp, hv, pos, armour_col);
        return;
    }
    let generic = b.head > 0 && b.head < 293 && b.head != 28 && !SPECIAL_CHAIN_HEADS.contains(&b.head);
    if !generic {
        return;
    }
    if b.invis && (b.head == 38 || b.head == 39) {
        return;
    }
    // bodyFrame5: the body frame less four rows; headVect2 is headVect, and y less four when gravity is reversed.
    let bf5 = [bf[0], bf[1], bf[2], bf[3] - 4];
    let hv2 = if b.grav_dir == 1f32 { hv } else { [hv[0], hv[1] - 4f32] };
    let t = named_tex(env, &tex_name);
    b.push(DrawData::new8(t, p, Some(bf5), armour_col, b.head_rotation, hv2, 1.0, b.player_effect));
    if b.head == 292 {
        // The skin-coloured overlay Extra[300] (colorHead, or the display doll's skin).
        let skin_col = if b.display_doll { b.color_display_doll_skin } else { b.color_head };
        let t = named_tex(env, "Images/Extra_300");
        b.push(DrawData::new8(t, p, Some(bf5), skin_col, b.head_rotation, hv2, 1.0, b.player_effect));
    }
    if b.head == 109 {
        // The overlay Extra[276], in the armour colour.
        let t = named_tex(env, "Images/Extra_276");
        b.push(DrawData::new8(t, p, Some(bf5), armour_col, b.head_rotation, hv2, 1.0, b.player_effect));
    }
    match head_glow(b) {
        Err(reason) => b.unported.push(reason),
        Ok(None) => {}
        Ok(Some((309, colour))) => {
            // The TV screen (DrawPlayer_Head_GetTVScreen picks the frame column): one 6x4 sheet frame, shifted by the headgear.
            let num19 = tv_screen(&b.tv);
            if num19 != 0 {
                let s = if b.player_effect & crate::player_quad::FLIP_V != 0 { -1f32 } else { 1f32 };
                let idx = match b.body_frame[1] / 56 {
                    i if i >= 20 => 0usize,
                    i => i as usize,
                };
                let v5 = [0f32 * s, (OFFSETS_PLAYER_HEADGEAR_Y[idx] - 2f32) * s];
                let mut frame_y = (b.misc_counter % 20) / 5;
                if num19 == 5 {
                    frame_y = 0;
                    if b.eye_frame > 0 {
                        frame_y = 2;
                    }
                }
                let (w, h) = (env.size)("Images/Glow_309");
                let (fw, fh) = (w / 6, h / 4);
                let rect = [fw * num19, fh * frame_y, fw - 2, fh];
                let pos = at(v5[0] + helmet[0], v5[1] + helmet[1]);
                let t = named_tex(env, "Images/Glow_309");
                b.push(DrawData::new8(t, pos, Some(rect), colour, b.head_rotation, hv, 1.0, b.player_effect));
            }
        }
        Ok(Some((273, colour))) => {
            // The random glow (240): two quads, each offset by two Main.rand draws (x, then y) of eighth-pixels.
            for _ in 0..2 {
                let rx = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                let ry = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                let q = at(helmet[0] + rx, helmet[1] + ry);
                let t = named_tex(env, "Images/Glow_273");
                b.push(DrawData::new8(t, q, Some(bf5), colour, b.head_rotation, hv2, 1.0, b.player_effect));
            }
        }
        Ok(Some((mask, colour))) => {
            let t = named_tex(env, &format!("Images/Glow_{mask}"));
            b.push(DrawData::new8(t, p, Some(bf5), colour, b.head_rotation, hv2, 1.0, b.player_effect));
        }
    }
    if b.head == 211 {
        // Four glow sparks of GlowMask[241], positioned by a seeded RandomInt (seed = miscCounter / 4 + 100).
        let mut seed = (b.misc_counter / 4 + 100) as i64 as u64;
        for _ in 0..4 {
            let x3 = rand_int_range(&mut seed, -10, 11) as f32 * 0.2f32;
            let y = rand_int_range(&mut seed, -14, 1) as f32 * 0.15f32;
            let q = [p[0] + x3, p[1] + y];
            let t = named_tex(env, "Images/Glow_241");
            b.push(DrawData::new8(t, q, Some(bf), Rgba { r: 100, g: 100, b: 100, a: 0 }, b.head_rotation, hv, 1.0, b.player_effect));
        }
    }
    if b.head == 205 {
        // The overlay Extra[77] (colorHead, the full body frame).
        let t = named_tex(env, "Images/Extra_77");
        b.push(DrawData::new8(t, p, Some(bf), b.color_head, b.head_rotation, hv, 1.0, b.player_effect));
    }
    if b.head == 214 && !b.invis {
        // The lerped glow Extra[90]: colour from the misc counter (Color.Lerp from transparent), scaled by stealth and shadow.
        let bf6 = [bf[0], 0, bf[2], bf[3]];
        let num22 = b.misc_counter as f32 / 300f32;
        let mut c7 = Rgba { r: 0, g: 0, b: 0, a: 0 };
        if num22 >= 0.8f32 {
            c7 = lerp_colour(Rgba { r: 0, g: 0, b: 0, a: 0 }, Rgba { r: 200, g: 200, b: 200, a: 0 }, get_lerp_value(0.8f32, 0.9f32, num22, true));
        }
        if num22 >= 0.9f32 {
            c7 = lerp_colour(Rgba { r: 0, g: 0, b: 0, a: 0 }, Rgba { r: 200, g: 200, b: 200, a: 0 }, get_lerp_value(1f32, 0.9f32, num22, true));
        }
        c7 = multiply(c7, b.stealth * (1f32 - b.shadow));
        // Unlike the other overlays, this one subtracts Main.OffsetsPlayerHeadgear[bodyFrame.Y / bodyFrame.Height] outright.
        let row = if b.body_frame[3] > 0 { (b.body_frame[1] / b.body_frame[3]) as usize } else { 0 };
        let off = crate::player_body::OFFSETS_PLAYER_HEADGEAR_Y.get(row).copied().unwrap_or(0.0);
        let p = [p[0], p[1] - off];
        let t = named_tex(env, "Images/Extra_90");
        b.push(DrawData::new8(t, p, Some(bf6), c7, b.head_rotation, hv, 1.0, b.player_effect));
    }
    if b.head == 137 {
        // The jack hat, then seven flames at itemFlamePos (half scale), each after two Main.rand draws that the flame
        // then overwrites (the draws still advance the stream).
        let t = named_tex(env, "Images/JackHat");
        b.push(DrawData::new8(t, p, Some(bf), Rgba { r: 255, g: 255, b: 255, a: 255 }, b.head_rotation, hv, 1.0, b.player_effect));
        for l in 0..7usize {
            let c = (110 - l as i32 * 10) as u8;
            env.rand.next_range(-10, 11).ok();
            env.rand.next_range(-10, 11).ok();
            let f = b.item_flame_pos[l];
            let v7 = [f[0] * 0.5f32, f[1] * 0.5f32];
            let q = [p[0] + v7[0], p[1] + v7[1]];
            let t = named_tex(env, "Images/JackHat");
            b.push(DrawData::new8(t, q, Some(bf), Rgba { r: c, g: c, b: c, a: c }, b.head_rotation, hv, 1.0, b.player_effect));
        }
    }
}

/// `Utils.RandomNextSeed` / `Utils.RandomNext` (Utils.cs 2415): the 48-bit linear congruential step, then the top `bits`.
fn rand_next(seed: &mut u64, bits: u32) -> i32 {
    *seed = seed.wrapping_mul(25214903917).wrapping_add(11) & 0xFFFF_FFFF_FFFF;
    (*seed >> (48 - bits)) as i32
}

/// `Utils.RandomInt(ref seed, max)` (Utils.cs 2431): a power of two uses the top bits, else rejects an overflowing draw.
fn rand_int(seed: &mut u64, max: i32) -> i32 {
    if max & -max == max {
        return ((max as i64 * rand_next(seed, 31) as i64) >> 31) as i32;
    }
    loop {
        let num = rand_next(seed, 31);
        let num2 = num % max;
        if num.wrapping_sub(num2).wrapping_add(max - 1) >= 0 {
            return num2;
        }
    }
}

/// `Utils.RandomInt(ref seed, min, max)` (Utils.cs 2448): `RandomInt(max - min) + min`.
pub(crate) fn rand_int_range(seed: &mut u64, min: i32, max: i32) -> i32 {
    rand_int(seed, max - min) + min
}

/// `GetHatStacks` (PlayerDrawLayers.cs 2541): the stacks of the hat `hat_id` in the effective head slots (0 and 10), capped at 2.
/// The snapshot carries the effective item type and stack of those slots (v16).
pub fn hat_stacks(b: &BodyDraw, hat_id: i32) -> i32 {
    let mut n = 0;
    for slot in 0..2 {
        if b.eff_head_type[slot] == hat_id && b.eff_head_stack[slot] > 0 {
            n += b.eff_head_stack[slot];
        }
    }
    n.min(2)
}

/// `DrawPlayer_Head_GetTVScreen` (PlayerDrawLayers.cs 2516): the TV's frame column, by priority.
pub(crate) fn tv_screen(tv: &crate::player_body::TvInputs) -> i32 {
    if tv.any_danger {
        return 4;
    }
    if tv.stat_life <= tv.stat_life_max / 4 {
        return 1;
    }
    if tv.zone_corrupt || tv.zone_crimson || tv.zone_graveyard {
        return 0;
    }
    if tv.wet {
        return 2;
    }
    if tv.town_npcs >= 3 || tv.party_up || tv.lantern_up {
        return 5;
    }
    3
}

/// The flag heads of `DrawPlayer_21_Head` (PlayerDrawLayers.cs 2099): the `flag4 & flag` branch, one helmet quad each.
const FLAG_HEADS: &[i32] = &[14, 56, 114, 158, 69, 180];

/// Head 259, the `flag4 && head == 259` branch (PlayerDrawLayers.cs 2234-2274): the rabbit-order hats (`GetHatStacks` 4955,
/// up to two) on a 27-frame sheet at `GetSpecialHatDrawPosition`, then the hair (PlayerHair, not invisible).
/// `helmet` is `helmetOffset` (with the mount offset) and `armour_col` the head's colour.
#[allow(clippy::too_many_arguments)]
fn draw_head_259(b: &mut BodyDraw, env: &mut BodyEnv, helmet: [f32; 2], hp: [f32; 2], hv: [f32; 2], pos: [f32; 2], armour_col: Rgba) {
    let name = "Images/Armor_Head_259";
    let (w, h) = (env.size)(name);
    let fh = h / 27;
    let rect = [0, b.rabbit_order_frame * fh, w, fh];
    let origin = [w as f32 / 2f32, fh as f32 / 2f32];
    // GetSpecialHatDrawPosition(helmetOffset, hatOffset = (1 + 2 * babyBird, -26 - 6 * babyBird)).
    let bb = b.baby_bird as i32;
    let v3 = special_hat_position(b, env, helmet, [(1 + bb * 2) as f32, (-26 + bb * -6) as f32], hp, hv);
    // The hats: num7 = pi / 60, num8 = num7 * position.X mod 2pi; each hat's offset is UnitY.RotatedBy(num8 + num7 * i).X.
    let n = hat_stacks(b, 4955);
    let num7 = std::f32::consts::PI / 60f32;
    let num8 = (num7 * b.position[0]) % (std::f32::consts::PI * 2f32);
    for i in (0..n).rev() {
        let a = (num8 + num7 * i as f32) as f64;
        let rx = -(a.sin() as f32);
        let x = rx * (i as f32 / 30f32) * 2f32 - (i * 2 * b.direction as i32) as f32;
        let y = (i * -14) as f32 * b.grav_dir;
        let p = [v3[0] + x, v3[1] + y];
        let tex = named_tex(env, name);
        b.push(DrawData::new8(tex, p, Some(rect), armour_col, b.head_rotation, origin, 1f32, b.player_effect));
    }
    // The hair: the hair position and front frame, PlayerHair (not the alt), colorHair, when not invisible.
    if !b.invis {
        let st = crate::player_body::hair_settings(b.head, b.hair, b.face, b.face_head);
        let hide = st.hide_hair || b.hide_except_helmets;
        let front = hair_front_frame(b, hide, st.back_hair_draw);
        let hp2 = hair_position(b, env, front, st.hat_hair, hp, hv, pos);
        let t = named_tex(env, &format!("Images/Player_Hair_{}", b.hair + 1));
        b.push(DrawData::new8(t, hp2, Some(front), b.color_hair, b.head_rotation, hv, 1.0, b.player_effect));
    }
}

/// `DrawPlayer_21_Head_GetSpecialHatDrawPosition` (PlayerDrawLayers.cs 2561): the hat's origin for the special heads.
/// `hat_off` is the unscaled hatOffset; the Directions scale it and the headgear offset. Every `Vector2.Floor()` is an
/// `(int)` cast (truncation toward zero).
fn special_hat_position(b: &BodyDraw, env: &BodyEnv, helmet: [f32; 2], hat_off: [f32; 2], hp: [f32; 2], hv: [f32; 2]) -> [f32; 2] {
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let idx = ((b.body_frame[1] / b.body_frame[3]) as usize).min(OFFSETS_PLAYER_HEADGEAR_Y.len() - 1);
    let headgear = [0f32 * d[0], OFFSETS_PLAYER_HEADGEAR_Y[idx] * d[1]];
    let ho = [hat_off[0] * d[0], hat_off[1] * d[1]];
    let cx = (-(b.body_frame[2] / 2) + b.width / 2) as f32;
    let cy = (b.height - b.body_frame[3] + 4) as f32;
    let vx = ((((b.position[0] - env.screen[0]) + helmet[0]) + cx) + ho[0]) + headgear[0];
    let vy = ((((b.position[1] - env.screen[1]) + helmet[1]) + cy) + ho[1]) + headgear[1];
    let mut v = [vx.trunc(), vy.trunc()];
    v = [v[0] + (hp[0] + hv[0]), v[1] + (hp[1] + hv[1])];
    if b.grav_dir == -1f32 {
        v[1] += 12f32;
    }
    [v[0].trunc(), v[1].trunc()]
}

/// Head 265, the `head == 265` branch (PlayerDrawLayers.cs 2296-2330): six-frame rabbit-order hats (GetHatStacks 5004),
/// with a frame cycle and the flicker of the clock (`(GlobalTimeWrappedHourly + 180) % 600 < 60` hides the frame-3 hats).
fn draw_head_265(b: &mut BodyDraw, env: &mut BodyEnv, helmet: [f32; 2], hp: [f32; 2], hv: [f32; 2], armour_col: Rgba) {
    let name = "Images/Armor_Head_265";
    let (w, h) = (env.size)(name);
    let fh = h / 6;
    let mut rect = [0, b.rabbit_order_frame * fh, w, fh];
    let origin = [w as f32 / 2f32, fh as f32 / 2f32];
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let v4 = special_hat_position(b, env, helmet, [0f32, -9f32], hp, hv);
    let n = hat_stacks(b, 5004);
    let num13 = std::f32::consts::PI / 60f32;
    let num14 = (num13 * b.position[0]) % (std::f32::consts::PI * 2f32);
    let num15 = n * 4 + 2;
    let mut num16 = 0i32;
    let flag6 = (env.global_time + 180f32) % 600f32 < 60f32;
    for i in (0..num15).rev() {
        let mut num18 = 0;
        if i == num15 - 1 {
            rect[1] = 0;
            num18 = 2;
        } else if i == 0 {
            rect[1] = fh * 5;
        } else {
            rect[1] = fh * (num16 % 4 + 1);
            num16 += 1;
        }
        if !((rect[1] == fh * 3) && flag6) {
            let a = (num14 + num13 * i as f32) as f64;
            let rx = -(a.sin() as f32);
            let x2 = rx * (i as f32 / 10f32) * 4f32 - (i as f32 * 0.1f32) * d[0];
            let y2 = ((i * -4 + num18) as f32) * d[1];
            let p = [v4[0] + x2, v4[1] + y2];
            let t = named_tex(env, name);
            b.push(DrawData::new8(t, p, Some(rect), armour_col, b.head_rotation, origin, 1f32, b.player_effect));
        }
    }
}

/// `Vector2.Floor()` (Utils.cs 1790) is an `(int)` cast on each axis, so it truncates toward zero (`trunc`, not `floor`).
/// `MountID.Sets.PlayerIsHidden` (MountID.cs 27): the mounts that hide the player's hair, armour and head chain (`flag4`).
const PLAYER_IS_HIDDEN: &[i32] = &[52, 55, 56, 61];

/// `Player.ApplyHeadOffsetFromMount` (Player.cs 52264): the head's offset on a mount, by its type and frame (`Directions`
/// scaled). Zero with no mount.
pub fn head_offset_from_mount(mount_type: i32, mount_frame: i32, d: Dirs) -> [f32; 2] {
    match mount_type {
        61 => mul([-2.0, 20.0], d),
        56 => {
            let v = mul([6.0, 18.0], d);
            if matches!(mount_frame, 1 | 2 | 6 | 7 | 8 | 9) {
                add(v, mul([0.0, 2.0], d))
            } else {
                v
            }
        }
        54 => {
            let v = mul([23.0, -8.0], d);
            let a = match mount_frame {
                5 => Some([0.0, 4.0]),
                6 => Some([2.0, 2.0]),
                7 => Some([2.0, 0.0]),
                8 | 9 | 11 | 12 | 13 | 15 | 16..=20 => Some([4.0, 4.0]),
                10 | 14 => Some([4.0, 2.0]),
                _ => None,
            };
            match a {
                Some(a) => add(v, mul(a, d)),
                None => v,
            }
        }
        55 => {
            let v = mul([0.0, 18.0], d);
            let a = match mount_frame {
                1 => Some([-2.0, 0.0]),
                2 | 3 => Some([-4.0, -2.0]),
                4..=11 => Some([4.0, 2.0]),
                12 | 13 => Some([6.0, 0.0]),
                14 => Some([6.0, 2.0]),
                15 => Some([4.0, 2.0]),
                _ => None,
            };
            match a {
                Some(a) => add(v, mul(a, d)),
                None => v,
            }
        }
        _ => [0.0, 0.0],
    }
}

/// `DrawPlayer_GetMountOffsetForFaceAcc` (PlayerDrawLayers.cs 2775) for the mounts other than 54: mount 52's (28, -2)
/// times Directions, and the head offset of 55, 56 and 61 (the helmet addon is the velociraptor's only). Zero otherwise.
pub(crate) fn mount_face_vector(mount_type: i32, mount_frame: i32, d: Dirs) -> [f32; 2] {
    match mount_type {
        52 => mul([28.0, -2.0], d),
        55 | 56 | 61 => head_offset_from_mount(mount_type, mount_frame, d),
        _ => [0.0, 0.0],
    }
}

/// `ArmorIDs.Head.Sets.CanDrawOnVelociraptorMount` (ArmorIDs.cs 30): the heads a velociraptor's rider keeps visible.
const HEAD_ON_VELOCIRAPTOR: &[i32] = &[212, 241, 274, 277, 5, 278, 34, 205, 41, 42, 30, 8, 84, 79, 33, 91, 90, 99, 35, 4, 256, 257, 36, 85, 80, 1, 112, 2, 215, 201, 202, 199, 194, 206, 262, 259, 234, 226, 238, 250, 280, 232, 225, 223, 224, 219, 220, 216, 263, 273, 264, 267, 18, 19, 24, 21, 26, 25, 16, 14, 12, 275, 65, 51, 56, 40, 29, 81, 94, 95, 62, 67, 44, 68, 121, 114, 116, 113, 92, 106, 100, 96, 97, 141, 143, 145, 139, 140, 144, 126, 130, 133, 159, 158, 161, 166, 183, 181, 178, 184, 182, 13, 64, 60, 59, 73, 63, 117, 138, 160, 10, 235, 197, 195, 203, 191, 228, 233, 227, 217, 218, 245, 243, 244, 242, 231, 229, 222, 265, 272, 279, 15, 163, 288, 289, 290];

/// `flag4` of 21_Head (PlayerDrawLayers.cs 2102): the hair, the armour and the chain are drawn unless the mount hides them.
/// The velociraptor (54) hides them only from a head outside `HEAD_ON_VELOCIRAPTOR` (not from any head).
fn flag4(b: &BodyDraw) -> bool {
    if b.mount_type == 54 {
        return !(b.head >= 0 && !HEAD_ON_VELOCIRAPTOR.contains(&b.head));
    }
    !(b.mount_type >= 0 && PLAYER_IS_HIDDEN.contains(&b.mount_type))
}

/// `ArmorIDs.Head.Sets.DrawFaceMaskUnderHeadLayer` (ArmorIDs.cs 20).
pub(crate) const MASK_UNDER_HEAD: &[i32] = &[26, 51, 289, 81, 92, 106, 291, 10, 12, 178, 198, 267, 279, 160, 52, 53, 71, 55, 166, 167, 278, 203];
/// `ArmorIDs.Head.Sets.PreventFaceMaskDraw` (ArmorIDs.cs 24).
pub(crate) const MASK_PREVENT: &[i32] = &[27, 20, 107, 108, 127, 162, 168, 118, 123, 164, 155, 150, 137, 186, 125, 136, 153, 154, 169, 148, 165, 151, 173, 146, 147, 175, 193, 271, 268, 260, 221, 236, 208, 209, 207, 187, 192, 188, 276, 270, 58, 77, 142, 152, 241, 210, 22, 196];
/// `ArmorIDs.Head.Sets.PreventFaceFlowerDraw` (ArmorIDs.cs 22).
pub(crate) const FLOWER_PREVENT: &[i32] = &[92, 275];

/// `Player.GetFaceDrawOffset(face)` (Player.cs 4549) for the faces with an offset, times the directions. The head is the
/// visible head slot. `zero += v * Directions` is kept as `0 + v * d` (the sign of a zero component matches vanilla).
pub(crate) fn face_draw_offset(face: i32, head: i32, d: Dirs) -> [f32; 2] {
    let v: [f32; 2] = match face {
        1 | 6 | 8 | 9 => match head {
            268 => [0.0, 6.0],
            270 => [8.0, 0.0],
            _ => return [0.0, 0.0],
        },
        19 => [0.0, -6.0],
        22 => match head {
            283 => [2.0, 0.0],
            3 | 7 | 8 | 9 | 17 | 32 | 49 | 61 | 66 | 70 | 78 | 83 | 86 | 89 | 101 | 103 | 104 | 105 | 109 | 110 | 111 | 117
            | 120 | 122 | 134 | 152 | 160 | 171 | 176 | 177 | 189 | 204 | 237 | 256 | 282 => [0.0, -2.0],
            37 | 98 | 149 => [0.0, -4.0],
            269 => [0.0, -6.0],
            119 | 129 | 132 | 135 | 172 | 214 | 240 => [2.0, -2.0],
            275 => [0.0, 2.0],
            _ => return [0.0, 0.0],
        },
        _ => return [0.0, 0.0],
    };
    add([0.0, 0.0], mul(v, d))
}

/// `ArmorIDs.Face.Sets.CanDrawOnVelociraptorMount` (ArmorIDs.cs 2194): the faces the velociraptor's rider can wear.
const FACE_ON_VELOCIRAPTOR: &[i32] = &[1, 6, 7, 8, 9, 19, 20, 21, 23];

/// `DrawPlayer_22_FaceAcc` (PlayerDrawLayers.cs 2803): the face, the face mask, the face flower, the unicorn horn and the
/// angel halo. The table calls it for every mount but 54; 23_MountFront calls `draw_22_face_acc_mounted` for 54.
pub fn draw_22_face_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.mount_type == 54 {
        return;
    }
    face_acc_body(b, env);
    crate::player_acc::front_part_at_the_neck(b, env);
}

/// `DrawPlayer_22_FaceAcc` with mountHandlesHeadDraw, from 23_MountFront (PlayerDrawLayers.cs 3020), for the velociraptor.
pub fn draw_22_face_acc_mounted(b: &mut BodyDraw, env: &mut BodyEnv) {
    face_acc_body(b, env);
}

/// The body of `DrawPlayer_22_FaceAcc`. `vector` is `DrawPlayer_GetMountOffsetForFaceAcc`: zero without a mount, mount
/// 52's and 55/56/61's (`mount_face_vector`), and the velociraptor's head offset less the helmet addon (isVelociraptor).
/// The addon also moves the face and the halo when the head is 241 (hasRockGolemHead).
fn face_acc_body(b: &mut BodyDraw, env: &mut BodyEnv) {
    let velo = b.mount_type == 54;
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let bf = b.body_frame;
    let head = b.head;
    let addon = addon_mount(head, b.mount_type, d);
    let vector = if velo {
        let h = head_offset_from_mount(b.mount_type, b.mount_frame, d);
        [h[0] - addon[0], h[1] - addon[1]]
    } else {
        mount_face_vector(b.mount_type, b.mount_frame, d)
    };
    let rock = velo && head == 241;
    let rock_addon = if rock { addon } else { [0.0, 0.0] };
    let origin = head_origin(b, env);
    let hv = head_vect(b);
    let hp = b.head_position;

    let face = b.face;
    if face > 0 && face < FACE_COUNT && !FACE_UNDER_HAIR.contains(&face) && (!velo || FACE_ON_VELOCIRAPTOR.contains(&face)) {
        let fo = add(add(face_draw_offset(face, head, d), rock_addon), vector);
        let p = add(add(add(fo, origin), hp), hv);
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_face;
        b.push(dd);
    }
    // The mask and the flower add `helmetOffset` (GetHelmetDrawOffset) before the origin.
    let helmet = helmet_draw_offset(head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir);
    let fm = b.face_mask;
    let mask_ok = fm > 0 && fm < FACE_COUNT && !(head > 0 && (MASK_UNDER_HEAD.contains(&head) || MASK_PREVENT.contains(&head))) && (!velo || FACE_ON_VELOCIRAPTOR.contains(&fm));
    if mask_ok {
        let fo = add(add(face_draw_offset(fm, head, d), rock_addon), vector);
        let p = add(add(add(add(fo, helmet), origin), hp), hv);
        let tex = named_tex(env, &format!("Images/Acc_Face_{fm}"));
        let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_face_mask;
        b.push(dd);
    }
    let ff = b.face_flower;
    let flower_ok = ff > 0 && ff < FACE_COUNT && !(head > 0 && FLOWER_PREVENT.contains(&head)) && (!velo || FACE_ON_VELOCIRAPTOR.contains(&ff));
    if flower_ok {
        let fo = add(add(face_draw_offset(ff, head, d), rock_addon), vector);
        let p = add(add(add(add(fo, helmet), origin), hp), hv);
        let tex = named_tex(env, &format!("Images/Acc_Face_{ff}"));
        let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_face_flower;
        b.push(dd);
    }
    // The unicorn horn (Extra_143) at the head origin, then the angel halo (AccFace_7, the immune alpha colour times stealth).
    // Both add the mount vector; the halo adds (-4, -14) * Directions with the addon on the rock-golem head.
    if b.has_unicorn_horn {
        let tex = named_tex(env, "Images/Extra_143");
        let p = add(add(add(add(vector, rock_addon), origin), hp), hv);
        let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_unicorn_horn;
        b.push(dd);
    }
    if b.has_angel_halo {
        let tex = named_tex(env, "Images/Acc_Face_7");
        let pure = get_immune_alpha_pure(Rgba { r: 200, g: 200, b: 200, a: 150 }, b.immune_alpha, b.shimmer_transparency, b.shadow);
        let colour = multiply(pure, b.stealth);
        let halo_extra = if rock { add(addon, mul([-4.0, -14.0], d)) } else { [0.0, 0.0] };
        let p = add(add(add(add(vector, halo_extra), origin), hp), hv);
        let mut dd = DrawData::new8(tex, p, Some(bf), colour, b.head_rotation, hv, 1.0, b.player_effect);
        dd.shader = b.c_angel_halo;
        b.push(dd);
    }
}

/// `DrawPlayer_21_1_Magiluminescence` (PlayerDrawLayers.cs 2673): the glow mask 310 in a colour that fades with the body
/// armour's brightness (`Color(140, 140, 35, 12)` lerped to transparent). Only with neck 11, shadow 0 and no hide flags.
/// Its shader (`cNeck`) is not in the snapshot: drawn without a dye shader.
pub fn draw_21_1_magiluminescence(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !(b.shadow == 0.0 && b.neck == 11 && !b.hide_entire_player && !b.hide_except_helmets) {
        return;
    }
    let c = b.color_armor_body;
    let amount = ((c.r as i32 + c.g as i32 + c.b as i32) as f32) / 3f32 / 255f32;
    let transparent = Rgba { r: 0, g: 0, b: 0, a: 0 };
    let value = lerp_colour(Rgba { r: 140, g: 140, b: 35, a: 12 }, transparent, amount);
    if value == transparent {
        return;
    }
    let bf = b.body_frame;
    let origin = head_origin(b, env);
    // `(int)` origin + bodyPosition + (bodyFrame.Width / 2, bodyFrame.Height / 2) (integer halves).
    let p = add(add(origin, b.body_position), [(bf[2] / 2) as f32, (bf[3] / 2) as f32]);
    let tex = named_tex(env, "Images/Glow_310");
    let mut dd = DrawData::new8(tex, p, Some(bf), value, b.body_rotation, b.body_vect, 1.0, b.player_effect);
    dd.shader = b.c_neck;
    b.push(dd);
}

/// `DrawPlayer_20_NeckAcc` (PlayerDrawLayers.cs 2083): the neck accessory (`AccNeck[neck]`, neck 1 to 14) at the body's
/// origin, in the body armour's colour; shader `cNeck` (7e4-e2).
pub fn draw_20_neck_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !(b.neck > 0 && b.neck < 15) {
        return;
    }
    let bf = b.body_frame;
    let origin = head_origin(b, env);
    let p = add(add(origin, b.body_position), [(bf[2] / 2) as f32, (bf[3] / 2) as f32]);
    let tex = named_tex(env, &format!("Images/Acc_Neck_{}", b.neck));
    let mut dd = DrawData::new8(tex, p, Some(bf), b.color_armor_body, b.body_rotation, b.body_vect, 1.0, b.player_effect);
    dd.shader = b.c_neck;
    b.push(dd);
}

/// The front shoulder of head 269 (`DrawPlayer_28_ArmOverItemComposite`, PlayerDrawLayers.cs 3800; 7e4-f), drawn inside the
/// front shoulders when they are not hidden: Extra_214 and GlowMask 308 at the head's position (the helmet offset, the
/// `(int)` origin, headPosition and headVect, then the mount's head offset), the glow in head 269's glow colour; both take
/// the head dye (cHead).
pub(crate) fn front_shoulder_head_269(b: &mut BodyDraw, env: &mut BodyEnv) {
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let origin = head_origin(b, env);
    let hv = head_vect(b);
    let helmet = helmet_draw_offset(b.head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir);
    let base = add(add(add(helmet, origin), b.head_position), hv);
    let pos = add(base, head_offset_from_mount(b.mount_type, b.mount_frame, d));
    let bf = b.body_frame;
    let tex = named_tex(env, "Images/Extra_214");
    let mut q = DrawData::new8(tex, pos, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect);
    q.shader = b.c_head;
    b.push(q);
    let glow = head_glow(b).ok().flatten().map(|(_, c)| c).unwrap_or(Rgba { r: 200, g: 200, b: 200, a: 255 });
    let tex = named_tex(env, "Images/Glow_308");
    let mut q = DrawData::new8(tex, pos, Some(bf), glow, b.head_rotation, hv, 1.0, b.player_effect);
    q.shader = b.c_head;
    b.push(q);
}

