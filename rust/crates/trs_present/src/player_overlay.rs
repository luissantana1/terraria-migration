//! Plan 69 (7e7): the overlay layers of the player draw (PlayerDrawLayers.cs): the electrified debuff (`DrawPlayer_04_ElectrifiedDebuffBack`
//! at 260 and `DrawPlayer_34_ElectrifiedDebuffFront` at 4020) and the ice barrier (`DrawPlayer_35_IceBarrier`, 4040). The inputs
//! they read are one group, `PlayerOverlay`, carried in the snapshot (version 30, 7e7-s1) and in `PlayerDrawInput`. Each layer draws
//! its quads when its condition holds; the arithmetic follows vanilla, the `(int)` casts and integer divisions included.

use super::player_body::{BodyDraw, BodyEnv};
use super::player_colour::{multiply, Rgba};
use super::player_debuff::body_debuff_anchor;
use super::player_quad::DrawData;
use super::player_body::named_tex;
use terraria_rs::sim::snapshot::PlayerSnap;

/// The overlay inputs of one player (the `Player` fields the layers read).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerOverlay {
    /// `electrified` (the electrified debuff, 04 and 34).
    pub electrified: bool,
    /// `iceBarrier` and `iceBarrierFrame` (35).
    pub ice_barrier: bool,
    pub ice_barrier_frame: u8,
    /// `ownedLargeGems` as its byte (36, CTG).
    pub owned_large_gems: u8,
    /// `setForbidden` and `setForbiddenCooldownLocked` (05, the forbidden set ring).
    pub set_forbidden: bool,
    pub set_forbidden_cooldown_locked: bool,
    /// `eyebrellaCloud` (38).
    pub eyebrella_cloud: bool,
    /// `beetleOffense`, `beetleDefense`, `beetleOrbs`, `beetleFrame` and the orbs' `beetlePos` and `beetleVel` (37).
    pub beetle_offense: bool,
    pub beetle_defense: bool,
    pub beetle_orbs: i32,
    pub beetle_frame: i32,
    pub beetle_pos: [[f32; 2]; 3],
    pub beetle_vel: [[f32; 2]; 3],
}

impl PlayerOverlay {
    /// The overlay of a snapshot row (the row is packed: each field is copied by value).
    pub fn from_snap(p: &PlayerSnap) -> Self {
        let p = *p;
        let pos = p.beetle_pos;
        let vel = p.beetle_vel;
        Self {
            electrified: p.electrified != 0,
            ice_barrier: p.ice_barrier != 0,
            ice_barrier_frame: p.ice_barrier_frame,
            owned_large_gems: p.owned_large_gems,
            set_forbidden: p.set_forbidden != 0,
            set_forbidden_cooldown_locked: p.set_forbidden_cooldown_locked != 0,
            eyebrella_cloud: p.eyebrella_cloud != 0,
            beetle_offense: p.beetle_offense != 0,
            beetle_defense: p.beetle_defense != 0,
            beetle_orbs: p.beetle_orbs,
            beetle_frame: p.beetle_frame,
            beetle_pos: [[pos[0], pos[1]], [pos[2], pos[3]], [pos[4], pos[5]]],
            beetle_vel: [[vel[0], vel[1]], [vel[2], vel[3]], [vel[4], vel[5]]],
        }
    }

    /// The inverse of [`PlayerOverlay::from_snap`]: writes the overlay fields of a snapshot row.
    pub fn write_snap(&self, p: &mut PlayerSnap) {
        let mut pos = [0f32; 6];
        let mut vel = [0f32; 6];
        for k in 0..3 {
            pos[2 * k] = self.beetle_pos[k][0];
            pos[2 * k + 1] = self.beetle_pos[k][1];
            vel[2 * k] = self.beetle_vel[k][0];
            vel[2 * k + 1] = self.beetle_vel[k][1];
        }
        p.electrified = u8::from(self.electrified);
        p.ice_barrier = u8::from(self.ice_barrier);
        p.ice_barrier_frame = self.ice_barrier_frame;
        p.owned_large_gems = self.owned_large_gems;
        p.set_forbidden = u8::from(self.set_forbidden);
        p.set_forbidden_cooldown_locked = u8::from(self.set_forbidden_cooldown_locked);
        p.eyebrella_cloud = u8::from(self.eyebrella_cloud);
        p.beetle_offense = u8::from(self.beetle_offense);
        p.beetle_defense = u8::from(self.beetle_defense);
        p.beetle_orbs = self.beetle_orbs;
        p.beetle_frame = self.beetle_frame;
        p.beetle_pos = pos;
        p.beetle_vel = vel;
    }
}

/// `drawinfo.colorElectricity` (PlayerDrawSet.cs 456): a constant, `new Color(255, 255, 255, 100)`.
const COLOR_ELECTRICITY: Rgba = Rgba { r: 255, g: 255, b: 255, a: 100 };

/// One quad of an overlay: texture `name`, source, colour, rotation, origin, scale 1, the player's effect, no dye shader.
fn push(b: &mut BodyDraw, env: &BodyEnv, name: &str, pos: [f32; 2], source: Option<[i32; 4]>, color: Rgba, rotation: f32, origin: [f32; 2]) {
    let tex = named_tex(env, name);
    let d = DrawData::new8(tex, pos, source, color, rotation, origin, 1f32, b.player_effect);
    b.push(d);
}

/// The electrified debuff of one side (PlayerDrawLayers.cs 260 for the back, 4020 for the front). `miscCounter / 5` picks the
/// frame; the loop runs twice, adding 3 to the counter after each, and each side draws the frames its own range selects.
fn electrified_layer(b: &mut BodyDraw, env: &BodyEnv, back: bool) {
    if !b.overlay.electrified || b.shadow != 0f32 {
        return;
    }
    let (w, h) = (env.size)("Images/Glow_25");
    let pos = body_debuff_anchor(b, env, 0f32);
    let mut num = b.misc_counter / 5;
    for _ in 0..2 {
        num %= 7;
        let on = if back { num <= 1 || num >= 5 } else { num > 1 && num < 5 };
        if on {
            let source = [0, num * h / 7, w, h / 7];
            push(b, env, "Images/Glow_25", pos, Some(source), COLOR_ELECTRICITY, b.body_rotation, [(w / 2) as f32, (h / 14) as f32]);
        }
        num += 3;
    }
}

/// `DrawPlayer_04_ElectrifiedDebuffBack` (PlayerDrawLayers.cs 260).
pub fn draw_04_electrified_back(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    electrified_layer(b, env, true);
}

/// `DrawPlayer_34_ElectrifiedDebuffFront` (PlayerDrawLayers.cs 4020).
pub fn draw_34_electrified_front(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    electrified_layer(b, env, false);
}

/// `DrawPlayer_35_IceBarrier` (PlayerDrawLayers.cs 4040): the barrier's frame `iceBarrierFrame` (a band of `Height / 12` rows),
/// white, origined at the centre of the `Frozen` sheet (the vanilla origin reads `TextureAssets.Frozen`, not the barrier).
pub fn draw_35_ice_barrier(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !b.overlay.ice_barrier || b.shadow != 0f32 {
        return;
    }
    let (iw, ih) = (env.size)("Images/IceBarrier");
    let num = ih / 12;
    let (fw, fh) = (env.size)("Images/Frozen");
    let pos = body_debuff_anchor(b, env, 0f32);
    let source = [0, num * b.overlay.ice_barrier_frame as i32, iw, num];
    let white = Rgba { r: 255, g: 255, b: 255, a: 255 };
    push(b, env, "Images/IceBarrier", pos, Some(source), white, 0f32, [(fw / 2) as f32, (fh / 2) as f32]);
}

/// `Color.Lerp(c, Color.White, t)` (XNA: each channel `(int)(a + (b - a) * t)`, clamped amount).
fn lerp_white(c: Rgba, t: f32) -> Rgba {
    let ch = |a: u8| (a as f32 + (255f32 - a as f32) * t) as i32 as u8;
    Rgba { r: ch(c.r), g: ch(c.g), b: ch(c.b), a: ch(c.a) }
}

/// `Color.MultiplyRGB(other)` (Utils.cs 2111): each channel `(byte)((float)(a * b) / 255)`; the three-argument `Color` gives alpha 255.
fn multiply_rgb(a: Rgba, o: Rgba) -> Rgba {
    let ch = |x: u8, y: u8| ((x as i32 * y as i32) as f32 / 255f32) as u8;
    Rgba { r: ch(a.r, o.r), g: ch(a.g, o.g), b: ch(a.b, o.b), a: 255 }
}

/// `new Vector2(x, y).ToRotationVector2()` as (cos, sin).
fn rotation_vector(angle: f32) -> [f32; 2] {
    [angle.cos(), angle.sin()]
}

/// One quad with a dye shader (the body's `copied` id; 0 for none).
fn push_shaded(b: &mut BodyDraw, env: &BodyEnv, name: &str, pos: [f32; 2], source: Option<[i32; 4]>, color: Rgba, rotation: f32, origin: [f32; 2], shader: i32) {
    let tex = named_tex(env, name);
    let mut d = DrawData::new8(tex, pos, source, color, rotation, origin, 1f32, b.player_effect);
    d.shader = shader;
    b.push(d);
}

/// The screen offset of the body (`Position - screen`).
fn screen_pos(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    [b.position[0] - env.screen[0], b.position[1] - env.screen[1]]
}

/// `DrawPlayer_05_ForbiddenSetRing` (PlayerDrawLayers.cs 280): the ring's sheet (Extra 74, tinted by the body's armour) and its
/// four glow copies (GlowMask 217) turning round it. The cooldown lock stops the turn and dims the glow.
pub fn draw_05_forbidden_ring(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !(b.overlay.set_forbidden && b.shadow == 0f32) {
        return;
    }
    let tau = std::f32::consts::PI * 2f32;
    let mut color = lerp_white(b.color_armor_body, 0.7f32);
    let (vw, vh) = (env.size)("Images/Extra_74");
    let mc = b.misc_counter as f32;
    let mut num = ((mc / 300f32 * tau).sin() * 6f32) as i32;
    let mut num2 = (mc / 75f32 * tau).cos() * 4f32;
    let base = Rgba { r: 80, g: 70, b: 40, a: 0 };
    let mut color2 = multiply(multiply(base, num2 / 8f32 + 0.5f32), 0.8f32);
    let unlocked = !b.overlay.set_forbidden_cooldown_locked;
    if !unlocked {
        num = 0;
        num2 = 2f32;
        color2 = multiply(base, 0.3f32);
        color = multiply_rgb(color, Rgba { r: 127, g: 127, b: 255, a: 255 });
    }
    let mut vector = anchor_0(b, env);
    let (mut num3, mut num4) = (10i32, 20i32);
    if b.head == 238 {
        num3 += 4;
        num4 += 4;
    }
    let grav = b.grav_dir;
    vector[0] += (-b.direction * num3) as f32;
    vector[1] += (-num4) as f32 * grav + num as f32 * grav;
    let origin = [vw as f32 / 2f32, vh as f32 / 2f32];
    push_shaded(b, env, "Images/Extra_74", vector, None, color, b.body_rotation, origin, b.copied.body);
    for k in 0..4 {
        let r = rotation_vector(k as f32 * (std::f32::consts::PI / 2f32));
        let at = [vector[0] + r[0] * num2, vector[1] + r[1] * num2];
        push_shaded(b, env, "Images/Glow_217", at, None, color2, b.body_rotation, origin, 0);
    }
}

/// The body-frame anchor of the overlays (`Position - screen`, the bodyFrame and width/height terms, `bodyPosition` and the frame's
/// centre). The same expression as `player_debuff::body_debuff_anchor` with no extra y.
fn anchor_0(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    super::player_debuff::body_debuff_anchor(b, env, 0f32)
}

/// `DrawPlayer_05_2_SafemanSun` (PlayerDrawLayers.cs 349): Safeman's sun over a head 238, with the same turn as the ring. A mount
/// 55 or 56 (and 61) lowers it by 22.
pub fn draw_05_2_safeman_sun(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if b.head != 238 || b.shadow != 0f32 {
        return;
    }
    let tau = std::f32::consts::PI * 2f32;
    let color = lerp_white(b.color_armor_body, 0.7f32);
    let (vw, vh) = (env.size)("Images/Extra_152");
    let mc = b.misc_counter as f32;
    let num = ((mc / 300f32 * tau).sin() * 6f32) as i32;
    let num2 = (mc / 75f32 * tau).cos() * 4f32;
    let color2 = multiply(multiply(Rgba { r: 80, g: 70, b: 40, a: 0 }, num2 / 8f32 + 0.5f32), 0.8f32);
    let mut vector = anchor_0(b, env);
    let (num3, mut num4) = (8i32 + 4, 20i32 + 4);
    if b.mount_active {
        let t = b.mount_type;
        if (55..=56).contains(&t) || t == 61 {
            num4 -= 22;
        }
    }
    let grav = b.grav_dir;
    vector[0] += (-b.direction * num3) as f32;
    vector[1] += (-num4) as f32 * grav + num as f32 * grav;
    let origin = [vw as f32 / 2f32, vh as f32 / 2f32];
    let shader = b.copied.head;
    push_shaded(b, env, "Images/Extra_152", vector, None, color, b.body_rotation, origin, shader);
    for k in 0..4 {
        let r = rotation_vector(k as f32 * (std::f32::consts::PI / 2f32));
        let at = [vector[0] + r[0] * num2, vector[1] + r[1] * num2];
        push_shaded(b, env, "Images/Extra_152", at, None, color2, b.body_rotation, origin, shader);
    }
}

/// `DrawPlayer_37_BeetleBuff` (PlayerDrawLayers.cs 4130): each beetle orb as five fading trail copies (the armour colour darkened
/// by `0.5 - 0.1 j`, trailing back along the orb's velocity) and the orb in the armour colour.
pub fn draw_37_beetle_buff(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if (!b.overlay.beetle_offense && !b.overlay.beetle_defense) || b.shadow != 0f32 {
        return;
    }
    let (bw, bh) = (env.size)("Images/BeetleOrb");
    let s = screen_pos(b, env);
    let source = |frame: i32| [0, bh / 3 * frame + 1, bw, bh / 3 - 2];
    let origin = [(bw / 2) as f32, (bh / 6) as f32];
    let base_x = (s[0] + (b.width / 2) as f32) as i32 as f32;
    let base_y = (s[1] + (b.height / 2) as f32) as i32 as f32;
    for i in 0..b.overlay.beetle_orbs.max(0) as usize {
        let pos = b.overlay.beetle_pos[i];
        let vel = b.overlay.beetle_vel[i];
        for j in 0..5 {
            let num = 0.5f32 - (j as f32) * 0.1f32;
            let colour = multiply(b.color_armor_body, num);
            let vector = [-vel[0] * j as f32, -vel[1] * j as f32];
            let at = [base_x + pos[0] + vector[0], base_y + pos[1] + vector[1]];
            push_shaded(b, env, "Images/BeetleOrb", at, Some(source(b.overlay.beetle_frame)), colour, 0f32, origin, 0);
        }
        let at = [base_x + pos[0], base_y + pos[1]];
        let colour = b.color_armor_body;
        push_shaded(b, env, "Images/BeetleOrb", at, Some(source(b.overlay.beetle_frame)), colour, 0f32, origin, 0);
    }
}

/// `DrawPlayer_JimsDroneRadio` (PlayerDrawLayers.cs 2056): the radio of Jim's drone (held 5451 or 5738) on the waist, when the
/// item is not in use.
pub fn draw_jims_drone_radio(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !(b.held_type == 5451 || b.held_type == 5738) || b.item_animation != 0 {
        return;
    }
    let bf = b.body_frame;
    let s = screen_pos(b, env);
    let (bw, bh) = (bf[2], bf[3]);
    let x = (s[0] - (bw / 2) as f32 + (b.width / 2) as f32) as i32 + b.direction * 2;
    let y = (s[1] + b.height as f32 - bh as f32 + 4f32 + 14f32) as i32 as f32;
    let pos = [x as f32 + b.body_position[0] + (bw / 2) as f32, y + b.body_position[1] + (bh / 2) as f32];
    let shader = b.copied.waist;
    let colour = b.color_armor_legs;
    push_shaded(b, env, "Images/Extra_261", pos, Some(bf), colour, b.leg_rotation, b.leg_vect, shader);
}

/// `DrawPlayer_36_CTG` (PlayerDrawLayers.cs 4051): the owned large gems turning round the head, each at a radius that shrinks with
/// the count. Its colour and scale read `Main.mouseTextColor` (the client's UI value: `b.mouse_text_color`).
pub fn draw_36_ctg(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    let owned = b.overlay.owned_large_gems;
    if b.shadow != 0f32 || owned == 0 {
        return;
    }
    let tau = std::f32::consts::PI * 2f32;
    let count = (0..7).filter(|i| owned & (1 << i) != 0).count() as f32;
    let num2 = 1f32 - count * 0.06f32;
    let mut num3 = (count - 1f32) * 4f32;
    num3 += match count as i32 {
        2 => 10f32,
        3 => 8f32,
        4 | 5 => 6f32,
        6 => 2f32,
        _ => 0f32,
    };
    let num4 = b.misc_counter as f32 / 300f32 * tau;
    if !(count > 0f32) {
        return;
    }
    let num5 = tau / count;
    let mut num6 = 0f32;
    let num7 = 38f32 - b.height_offset_visual;
    let s = screen_pos(b, env);
    let centre_x = (s[0] + (b.width / 2) as f32) as i32 as f32;
    let base = [centre_x, (s[1] - num7) as i32 as f32];
    let mouse = b.mouse_text_color;
    for j in 0..7 {
        if owned & (1 << j) == 0 {
            num6 += 1f32;
            continue;
        }
        let v3 = rotation_vector(num4 + num5 * (j as f32 - num6));
        let (w, h) = (env.size)(&format!("Images/Gem_{j}"));
        let at = [base[0] + v3[0] * num3, base[1] + v3[1] * num3];
        let colour = Rgba { r: 250, g: 250, b: 250, a: (mouse / 2) as u8 };
        let scale = (mouse as f32 / 1000f32 + 0.8f32) * num2;
        let tex = named_tex(env, &format!("Images/Gem_{j}"));
        let d = DrawData::new8(tex, at, None, colour, 0f32, [w as f32 / 2f32, h as f32 / 2f32], scale, 0);
        b.push(d);
    }
}

/// `DrawPlayer_31_ProjectileOverArm` (PlayerDrawLayers.cs 3889): with a selected drawn projectile whose `drawLayer` is 8 and no
/// shadow, `projectileDrawPosition` is the draw cache's count at this call. The render draws the held projectile at that index
/// (`DrawPlayer_RenderAllLayers`, PlayerDrawLayers.cs 4318). The layer queues no quads of its own.
pub fn draw_31_projectile_over_arm(b: &mut BodyDraw, _env: &mut BodyEnv<'_>) {
    if b.held_proj != -1 && b.shadow == 0f32 && b.held_proj_draw_layer == 8 {
        b.projectile_draw_position = (b.layers_before + b.cache.len()) as i32;
    }
}

/// `DrawPlayer_38_EyebrellaCloud` (PlayerDrawLayers.cs 4157): two orbiting copies and a centre copy of the eyebrella cloud
/// (projectile sheet 238, six frames). Its colour is `Lighting.GetColor` at `Top + (0, -30)`, each channel clamped to 170
/// and alpha 100: the light sample is `env.light` at that tile (plan 69, 7e8-s4); with no sample the layer draws nothing.
pub fn draw_38_eyebrella_cloud(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !b.overlay.eyebrella_cloud || b.shadow != 0f32 {
        return;
    }
    let Some(t) = named_tex(env, "Images/Projectile_238") else { return };
    let (w, fh) = (t.w, t.h / 6);
    let frame_y = b.misc_counter % 18 / 6;
    let src = [0, frame_y * fh, w, fh];
    let origin = [(w / 2) as f32, (fh / 2) as f32];
    // Player.Top = (position.X + width / 2, position.Y); then (0, -30), ToTileCoordinates ((int)(x / 16f)).
    let top_x = b.player_position[0] + b.width as f32 / 2f32;
    let top_y = b.player_position[1] + -30f32;
    let tile = [(top_x / 16f32) as i32, (top_y / 16f32) as i32];
    let Some(light) = env.light.map(|f| f(tile[0], tile[1])) else {
        b.unported.push("38_EyebrellaCloud: no light sample (the caller's light map)");
        return;
    };
    // pos = (0, -70) + the mount's head offset; on the velociraptor (54) (-14, 0) * Directions.
    let d = [b.direction as f32, b.grav_dir];
    let off = crate::player_head::head_offset_from_mount(b.mount_type, b.mount_frame, d);
    let mut pos = [0f32 + off[0], -70f32 + off[1]];
    if b.mount_type == 54 {
        pos = [pos[0] + -14f32 * d[0], pos[1] + 0f32 * d[1]];
    }
    let mc = b.mounted_center;
    let hh = b.height as f32 * 0.5f32;
    // MountedCenter - (0, height / 2) + pos - Main.screenPosition.
    let vector = [((mc[0] - 0f32) + pos[0]) - env.screen[0], ((mc[1] - hh) + pos[1]) - env.screen[1]];
    let c = crate::player_colour::lighting_get_color(light);
    let clamp = |v: u8| v.min(170);
    let color2 = crate::player_colour::Rgba { r: clamp(c.r), g: clamp(c.g), b: clamp(c.b), a: 100 };
    let num2 = (b.misc_counter % 50) as f32 / 50f32;
    let num3 = 3f32;
    let effect = if b.grav_dir == -1f32 { super::player_quad::FLIP_V } else { 0 };
    for i in 0..2 {
        let s = if i == 0 { -num3 } else { num3 };
        let sign = if i == 0 { 1f32 } else { -1f32 };
        let v2 = rot([s, 0f32], num2 * (std::f32::consts::PI * 2f32) * sign);
        let p = [vector[0] + v2[0], vector[1] + v2[1]];
        let col = multiply(color2, 0.65f32);
        let mut dd = DrawData::new8(named_tex(env, "Images/Projectile_238"), p, Some(src), col, 0f32, origin, 1f32, effect);
        dd.shader = b.c_head;
        dd.ignore_player_rotation = true;
        b.push(dd);
    }
    let mut dd = DrawData::new8(named_tex(env, "Images/Projectile_238"), vector, Some(src), color2, 0f32, origin, 1f32, effect);
    dd.shader = b.c_head;
    dd.ignore_player_rotation = true;
    b.push(dd);
}

/// `Vector2.RotatedBy(radians)` (the same form as `player_wings::rotated_by`).
fn rot(v: [f32; 2], a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
