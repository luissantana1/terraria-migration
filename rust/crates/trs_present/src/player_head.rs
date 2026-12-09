//! The head layers (plan 69, 7e4): `Player.GetHelmetDrawOffset` and its addons (Player.cs 4640-4760), `ArmorIDs.Head.Sets.
//! FrontToBackID` (ArmorIDs.cs 14), and `DrawPlayer_01_3_BackHead` (PlayerDrawLayers.cs 319).

use crate::player_body::{named_tex, BodyDraw, BodyEnv};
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
