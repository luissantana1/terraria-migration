//! The head layers (plan 69, 7e4): `Player.GetHelmetDrawOffset` and its addons (Player.cs 4640-4760), `ArmorIDs.Head.Sets.
//! FrontToBackID` (ArmorIDs.cs 14), and `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319).

use crate::player_body::{named_tex, players_tex, BodyDraw, BodyEnv};
use crate::player_quad::DrawData;

/// `Directions` (Player.cs 3833): `(direction, gravDir)`.
type Dirs = [f32; 2];

fn mul(v: [f32; 2], d: Dirs) -> [f32; 2] {
    [v[0] * d[0], v[1] * d[1]]
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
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

/// `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319): the back-head armour drawn behind the body, for the heads with a
/// `FrontToBackID` entry. The position is `helmetOffset` plus the body's origin, `headPosition` and `headVect`.
pub fn draw_01_3_back_head(b: &mut BodyDraw, env: &mut BodyEnv) {
    let num = front_to_back_id(b.head);
    if num < 0 {
        return;
    }
    if b.mount_type >= 0 {
        // `Player.ApplyHeadOffsetFromMount` moves the head for an active mount by its frame (mount.Frame is not in the
        // snapshot yet, the v16 step): the mount-active heads are not comparable.
        b.unported.push("01_3_BackHead with an active mount (ApplyHeadOffsetFromMount needs mount.Frame)");
        return;
    }
    let helmet = helmet_draw_offset(b.head, b.hair, b.face_head, b.mount_type, b.direction, b.grav_dir);
    let bf = b.body_frame;
    let ix = (b.position[0] - env.screen[0] - (bf[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let iy = (b.position[1] - env.screen[1] + b.height as f32 - bf[3] as f32 + 4.0) as i32;
    let head_vect = [b.leg_frame[2] as f32 * 0.5, b.leg_frame[3] as f32 * 0.4];
    let pos = [
        helmet[0] + ix as f32 + b.head_position[0] + head_vect[0],
        helmet[1] + iy as f32 + b.head_position[1] + head_vect[1],
    ];
    let tex = named_tex(env, &format!("Images/Armor_Head_{num}"));
    let d = DrawData::new8(tex, pos, Some(bf), b.color_armor_head, b.head_rotation, head_vect, 1.0, b.player_effect);
    b.push(d);
}

/// `ArmorIDs.Head.Sets.HidesHead` (ArmorIDs.cs 18): the heads that hide the face.
const HIDES_HEAD: &[i32] = &[38, 135, 269, 282, 288];
/// `ArmorIDs.Face.Sets.DrawInFaceUnderHairLayer` (ArmorIDs.cs 2184).
const FACE_UNDER_HAIR: &[i32] = &[5];
/// `ArmorIDs.Face.Count` (ArmorIDs.cs 2243).
const FACE_COUNT: i32 = 24;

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
fn face_head_offset_from_helmet(head: i32, face_head: i32, d: Dirs) -> [f32; 2] {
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
    if b.mount_type >= 0 {
        b.unported.push("21_Head face with an active mount (mountHandlesHeadDraw, ApplyHeadOffsetFromMount: 7e6 / v16)");
        return;
    }
    let d: Dirs = [b.direction as f32, b.grav_dir];
    let origin = head_origin(b, env);
    let hv = head_vect(b);
    let hp = b.head_position;
    let bf = b.body_frame;
    // `new Vector2(ix, iy) + headPosition + headVect` (the `pos` of the mount case is zero here).
    let base = [(origin[0] + hp[0]) + hv[0], (origin[1] + hp[1]) + hv[1]];
    let face = b.face;
    let face_head = b.face_head;
    let hides = b.head >= 0 && HIDES_HEAD.contains(&b.head);
    let under_hair = face > 0 && FACE_UNDER_HAIR.contains(&face);

    if !hides && face_head > 0 && face_head < FACE_COUNT {
        // The face head, then the face under the hair (the faceHead branch; `num` moves it for face 5).
        let v = face_head_offset_from_helmet(b.head, face_head, d);
        let tex = named_tex(env, &format!("Images/Acc_Face_{face_head}"));
        b.push(DrawData::new8(tex, [base[0] + v[0], base[1] + v[1]], Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
        if !under_hair {
            return;
        }
        let num = if face == 5 && (10..=13).contains(&face_head) { 2.0 * b.direction as f32 } else { 0.0 };
        let pos = [((origin[0] + num) + hp[0]) + hv[0], base[1]];
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        b.push(DrawData::new8(tex, pos, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
        return;
    }
    if b.invis || hides {
        return;
    }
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
        let pos = [base[0] + v[0], base[1] + v[1]];
        let mut e = DrawData::new8(Some(t), pos, Some(src), b.color_head, b.head_rotation, hv, 1.0, b.player_effect);
        e.shader = b.skin_dye;
        b.push(e);
    }
    if b.yoraiz0r_darkness {
        let tex = named_tex(env, "Images/Extra_67");
        let mut e = DrawData::new8(tex, base, Some(bf), b.color_head, b.head_rotation, hv, 1.0, b.player_effect);
        e.shader = b.skin_dye;
        b.push(e);
    }
    if under_hair {
        let tex = named_tex(env, &format!("Images/Acc_Face_{face}"));
        b.push(DrawData::new8(tex, base, Some(bf), b.color_armor_head, b.head_rotation, hv, 1.0, b.player_effect));
    }
    // The rest of DrawPlayer_21_Head (the hair, the armour, the special heads) is not ported.
    b.unported.push("21_Head quads outside the face sub-draw (hair, armour, special heads: not ported)");
}
