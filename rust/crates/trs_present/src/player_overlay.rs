//! Plan 69 (7e7): the overlay layers of the player draw (PlayerDrawLayers.cs): the electrified debuff (`DrawPlayer_04_ElectrifiedDebuffBack`
//! at 260 and `DrawPlayer_34_ElectrifiedDebuffFront` at 4020) and the ice barrier (`DrawPlayer_35_IceBarrier`, 4040). The inputs
//! they read are one group, `PlayerOverlay`, carried in the snapshot (version 30, 7e7-s1) and in `PlayerDrawInput`. Each layer draws
//! its quads when its condition holds; the arithmetic follows vanilla, the `(int)` casts and integer divisions included.

use super::player_body::{BodyDraw, BodyEnv};
use super::player_colour::Rgba;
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
