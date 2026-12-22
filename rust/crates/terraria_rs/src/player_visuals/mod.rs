//! Plan 72, 10b-9h2d: the player's armour and accessory visuals, native. `Player.UpdateVisibleAccessories` (pristine Player.cs 37103-37184) with
//! `ItemIsVisuallyIncompatible` (37186-37209) and `UpdateVisibleAccessory` (37220-37352), `Player.SetMatch` (37527-37770),
//! `SetArmorEffectVisuals` (37354-37525), `ApplyArmorSoundAndDustChanges` (38526-38545), `ShouldDrawFootball` (36089-36097), and the glue
//! unit 58 runs around them (the hermes step-sound defaults, the football arm, the PlayerFrame mount block).
//!
//! The player stays managed; every field read and write is one host operation by field id ([`fields`], generated with the C# accessors by
//! `tools/gen-player-visuals.py`), and the managed calls (the mount's methods, the dust, `SetCompositeArmBack`) are host operations too.

pub mod ffi;
pub mod fields;

use fields as f;

pub trait VisualEnv {
    /// Field `f` (index `a`) as an int (bool 0/1, float as its bits).
    fn get(&mut self, f: i32, a: i32) -> i32;
    fn set(&mut self, f: i32, a: i32, v: i32);
    fn rand_next(&mut self, max: i32) -> i32;
    /// `p.mount.CanHover()`.
    fn mount_can_hover(&mut self) -> bool;
    /// `p.mount.TryBeginningFlight(p, state)`.
    fn mount_try_beginning_flight(&mut self, state: i32);
    /// `p.mount.UpdateFrame(p, state, p.velocity)`.
    fn mount_update_frame(&mut self, state: i32);
    /// `p.mount.TryLanding(p)`.
    fn mount_try_landing(&mut self);
    /// `p.mount.GetIntendedGroundedFrame(p)`.
    fn mount_grounded_frame(&mut self) -> i32;
    /// `Dust.NewDust(new Vector2(x, y), 20, 10, 64, sx, sy, 255)`, then `velocity *= 0.1f` and `noLight = true`.
    fn mount_dust(&mut self, x: f32, y: f32, sx: f32, sy: f32);
    /// `p.SetCompositeArmBack(enabled: true, CompositeArmStretchAmount.Full, rotation)`.
    fn football_arm(&mut self, rotation: f32);
}

struct V<'a, E: VisualEnv>(&'a mut E);

impl<E: VisualEnv> V<'_, E> {
    fn i(&mut self, id: i32) -> i32 {
        self.0.get(id, 0)
    }
    fn ia(&mut self, id: i32, a: i32) -> i32 {
        self.0.get(id, a)
    }
    fn b(&mut self, id: i32) -> bool {
        self.0.get(id, 0) != 0
    }
    fn ba(&mut self, id: i32, a: i32) -> bool {
        self.0.get(id, a) != 0
    }
    fn fl(&mut self, id: i32) -> f32 {
        f32::from_bits(self.0.get(id, 0) as u32)
    }
    fn set(&mut self, id: i32, v: i32) {
        self.0.set(id, 0, v);
    }
    fn on(&mut self, id: i32) {
        self.0.set(id, 0, 1);
    }
}

/// `ItemIsVisuallyIncompatible(GetEffectiveArmor(slot))`.
fn item_visually_incompatible(v: &mut V<impl VisualEnv>, slot: i32) -> bool {
    if v.b(f::COMPOSITE_BACK_ARM) && v.ia(f::ITEM_SHIELD_SLOT, slot) > 0 {
        return true;
    }
    if v.ia(f::ITEM_SHIELD_SLOT, slot) > 0 && v.b(f::HELD_IS_FOOD) {
        return true;
    }
    if v.i(f::BODY) == 96 && v.ia(f::ITEM_BACK, slot) > 0 && v.ia(f::ITEM_BACK, slot) < v.i(f::BACK_COUNT) {
        let back = v.ia(f::ITEM_BACK, slot);
        if v.ba(f::SET_BACK_TAIL, back) {
            return true;
        }
    }
    if v.i(f::LEGS) > 0 {
        let legs = v.i(f::LEGS);
        if v.ba(f::SET_LEGS_FROG, legs) && v.ia(f::ITEM_SHOE, slot) == 15 {
            return true;
        }
    }
    if v.ia(f::ITEM_BALLOON, slot) == 18 && (v.i(f::BODY) == 93 || v.i(f::BODY) == 83) {
        return true;
    }
    false
}

/// `UpdateVisibleAccessory(slot, GetEffectiveArmor(slot))`.
fn update_visible_accessory(v: &mut V<impl VisualEnv>, slot: i32) {
    let it = |v: &mut V<_>, id| v.ia(id, slot);
    let ty = it(v, f::ITEM_TYPE);
    if ty == 5540 || ty == 5541 {
        v.set(f::STRING_COLOR, 29);
    }
    let sc = it(v, f::ITEM_STRING_COLOR);
    if sc > 0 {
        v.set(f::STRING_COLOR, sc);
    }
    let x = it(v, f::ITEM_HAND_ON);
    if x > 0 {
        v.set(f::HANDON, x);
    }
    let x = it(v, f::ITEM_HAND_OFF);
    if x > 0 {
        v.set(f::HANDOFF, x);
    }
    let back = it(v, f::ITEM_BACK);
    if back > 0 {
        if v.ba(f::SET_BACK_BACKPACK, back) {
            v.set(f::BACKPACK, back);
        } else if v.ba(f::SET_BACK_TAIL, back) {
            v.set(f::TAIL, back);
        } else {
            v.set(f::BACK, back);
            v.set(f::FRONT, -1);
        }
    }
    let x = it(v, f::ITEM_FRONT);
    if x > 0 {
        v.set(f::FRONT, x);
    }
    if v.b(f::SITTING) {
        v.set(f::BACK, -1);
    }
    let x = it(v, f::ITEM_SHOE);
    if x > 0 {
        v.set(f::SHOE, x);
        let shoe = v.i(f::SHOE);
        if !v.b(f::MALE) && v.ia(f::SET_SHOE_M2F, shoe) > 0 {
            let m = v.ia(f::SET_SHOE_M2F, shoe);
            v.set(f::SHOE, m);
        }
    }
    for (src, dst) in [(f::ITEM_WAIST, f::WAIST), (f::ITEM_SHIELD_SLOT, f::SHIELD), (f::ITEM_NECK, f::NECK)] {
        let x = it(v, src);
        if x > 0 {
            v.set(dst, x);
        }
    }
    let face = it(v, f::ITEM_FACE);
    if face > 0 {
        if v.ba(f::SET_FACE_HEAD, face) {
            v.set(f::FACE_HEAD, face);
        } else if v.ba(f::SET_FACE_MASK, face) {
            v.set(f::FACE_MASK, face);
        } else if v.ba(f::SET_FACE_FLOWER, face) {
            v.set(f::FACE_FLOWER, face);
        } else {
            v.set(f::FACE, face);
        }
    }
    let balloon = it(v, f::ITEM_BALLOON);
    if balloon > 0 {
        if v.ba(f::SET_BALLOON_FRONT, balloon) {
            v.set(f::BALLOON_FRONT, balloon);
        } else {
            v.set(f::BALLOON, balloon);
        }
    }
    for (src, dst) in [(f::ITEM_BEARD, f::BEARD), (f::ITEM_WING_SLOT, f::WINGS)] {
        let x = it(v, src);
        if x > 0 {
            v.set(dst, x);
        }
    }
    let ty = it(v, f::ITEM_TYPE);
    if ty == 3580 {
        v.set(f::YORAIZ0R_EYE, slot - 2);
    }
    for (t, flag) in [(3581, f::YORAIZ0R_DARKNESS), (3929, f::LEINFORS_HAIR), (4404, f::HAS_FLOATING_TUBE), (4563, f::HAS_UNICORN_HORN), (1987, f::HAS_ANGEL_HALO), (5075, f::HAS_RAINBOW_CURSOR)] {
        if ty == t {
            v.on(flag);
        }
    }
    if ty == 5587 {
        v.set(f::COAT, 251);
    }
}

/// `Player.UpdateVisibleAccessories()`.
pub fn update_visible_accessories(env: &mut impl VisualEnv) {
    let v = &mut V(env);
    for i in 3..10 {
        if !v.ba(f::SLOT_USABLE, i) {
            continue;
        }
        for raised in [false, true] {
            let cond = if raised { v.b(f::SHIELD_RAISED) } else { v.i(f::EOC_DASH) > 0 };
            if cond && v.i(f::SHIELD) == -1 && v.ia(f::ITEM_SHIELD_SLOT, i) != -1 {
                let s = v.ia(f::ITEM_SHIELD_SLOT, i);
                v.set(f::SHIELD, s);
                let fb = v.i(f::C_SHIELD_FALLBACK);
                if fb != -1 {
                    v.set(f::C_SHIELD, fb);
                }
            }
        }
        if item_visually_incompatible(v, i) {
            continue;
        }
        let wing = v.ia(f::ITEM_WING_SLOT, i);
        if wing > 0 {
            if v.ba(f::HIDE_VISIBLE, i) && (v.fl(f::VEL_Y) == 0.0 || v.b(f::MOUNT_ACTIVE)) {
                continue;
            }
            v.set(f::WINGS, wing);
        }
        if !v.ba(f::HIDE_VISIBLE, i) {
            update_visible_accessory(v, i);
        }
    }
    for j in 13..20 {
        if v.ba(f::SLOT_USABLE, j) && !item_visually_incompatible(v, j) {
            update_visible_accessory(v, j);
        }
    }
    if v.i(f::HELD_TYPE) == 4760 && v.ia(f::OWNED_PROJ, 866) < 1 {
        v.set(f::SHIELD, 9);
        v.set(f::C_SHIELD, 0);
    }
    if v.b(f::MOUNT_ACTIVE) {
        let shoe = match v.i(f::MOUNT_TYPE) {
            57 => 27,
            58 => 28,
            59 => 29,
            60 => 30,
            _ => return,
        };
        v.set(f::SHOE, shoe);
        let m = v.i(f::C_MOUNT);
        v.set(f::C_SHOE, m);
    }
}

/// `Player.SetArmorEffectVisuals(drawPlayer)` (the draw player's fields are the `D_*` ids).
pub fn set_armor_effect_visuals(env: &mut impl VisualEnv) {
    let v = &mut V(env);
    let (h, b, l) = (v.i(f::D_HEAD), v.i(f::D_BODY), v.i(f::D_LEGS));
    let set3 = |hh: i32, bb: i32, ll: i32| h == hh && b == bb && l == ll;
    if set3(111, 73, 62) || set3(134, 95, 79) {
        v.on(f::FX_SHADOW_SUBTLE);
        v.on(f::FX_OUTLINES);
    }
    if set3(107, 69, 58) || set3(108, 70, 59) || set3(109, 71, 60) || set3(110, 72, 61) {
        v.on(f::FX_SHADOW_SUBTLE);
        v.on(f::FX_SHADOW);
    }
    if set3(193, 194, 134) {
        v.on(f::FX_SHADOW_SUBTLE);
        v.on(f::FX_SHADOW_LOKIS);
        v.on(f::FX_OUTLINES);
    }
    if (h == 101 || h == 156) && b == 66 && l == 55 {
        v.on(f::SOCIAL_GHOST);
    }
    let mount_active = v.b(f::D_MOUNT_ACTIVE);
    let mount_type = v.i(f::D_MOUNT_TYPE);
    if mount_active && mount_type == 3 && v.fl(f::D_VEL_Y) != 0.0 && !v.b(f::D_SLIME_DONT_HYPER_JUMP) {
        v.on(f::FX_SHADOW);
    }
    if mount_active && mount_type == 10 && v.fl(f::D_VEL_X).abs() > v.fl(f::D_MOUNT_DASH_SPEED) - v.fl(f::D_MOUNT_RUN_SPEED) / 2.0 {
        v.on(f::FX_SHADOW);
    }
    if mount_active && mount_type == 44 && v.fl(f::D_VEL_X).abs() > v.fl(f::D_MOUNT_DASH_SPEED) - v.fl(f::D_MOUNT_RUN_SPEED) / 4.0 {
        v.on(f::FX_SHADOW);
    }
    if mount_active && mount_type == 45 && v.fl(f::D_VEL_X).abs() > v.fl(f::D_MOUNT_DASH_SPEED) * 0.9 {
        v.on(f::FX_SHADOW);
    }
    if mount_active && mount_type == 14 && v.fl(f::D_VEL_X).abs() > v.fl(f::D_MOUNT_RUN_SPEED) / 2.0 {
        v.on(f::FX_SHADOW_BASILISK);
    }
    if mount_active && mount_type == 48 {
        v.on(f::FX_OUTLINES);
        v.on(f::FX_SHADOW);
    }
    if v.b(f::D_DOWN_DASH) {
        v.on(f::FX_SHADOW);
    }
    if b == 67 && l == 56 && (103..=105).contains(&h) {
        v.on(f::FX_SHADOW);
    }
    if matches!(h, 80 | 79 | 78 | 283) && b == 51 && l == 47 {
        v.on(f::FX_SHADOW_SUBTLE);
    }
    if set3(200, 198, 142) {
        v.on(f::FX_SHADOW_LOKIS);
        v.on(f::FX_OUTLINES_FORBIDDEN);
    }
    if set3(171, 177, 112) {
        v.on(f::FX_SHADOW);
        v.on(f::FX_OUTLINES);
    }
    if set3(169, 175, 110) {
        v.on(f::FX_SHADOW);
    }
    if set3(170, 176, 111) {
        v.on(f::FX_SHADOW_LOKIS);
        v.on(f::FX_OUTLINES);
    }
    if b == 209 && l == 159 {
        v.on(f::FX_SHADOW);
    }
    if v.i(f::D_EOC_DASH) > 0 {
        v.on(f::FX_SHADOW_EOC_SHIELD);
    } else if v.i(f::D_DASH_DELAY) < 0 {
        v.on(f::FX_SHADOW);
    }
    if set3(5, 5, 5) || set3(74, 48, 44) || set3(76, 49, 45) || set3(7, 7, 7) || set3(22, 14, 14) {
        v.on(f::FX_SHADOW);
    }
    if v.ia(f::D_DYE, 0) == 30 && v.ia(f::D_DYE, 1) == 30 && v.ia(f::D_DYE, 2) == 30 && set3(4, 27, 26) {
        v.on(f::FX_SHADOW);
        v.on(f::FX_OUTLINES);
    }
    if set3(189, 190, 130) {
        v.on(f::FX_OUTLINES);
    }
    if b == 17 && l == 16 && matches!(h, 29 | 30 | 31) {
        v.on(f::FX_SHADOW);
    }
    if b == 19 && l == 18 && matches!(h, 35 | 36 | 37) {
        v.on(f::FX_OUTLINES);
    }
    if (b == 24 || b == 229) && (l == 23 || l == 212) && matches!(h, 43 | 41 | 42 | 254 | 255 | 256 | 257 | 258) {
        v.on(f::FX_OUTLINES);
        v.on(f::FX_SHADOW);
    }
    // `if (head == 157 && legs == 98 && body != 105) { _ = body; _ = 106; }` has no effect.
    if b == 36 && h == 56 {
        v.on(f::FX_OUTLINES);
    }
    if h == 267 {
        v.on(f::YORAIZ0R_DARKNESS);
    }
    if v.b(f::D_STONED) || v.fl(f::D_STEALTH) != 1.0 {
        v.set(f::FX_OUTLINES, 0);
        v.set(f::FX_SHADOW, 0);
        v.set(f::FX_SHADOW_SUBTLE, 0);
    }
}

/// `Player.ApplyArmorSoundAndDustChanges()`.
pub fn apply_armor_sound_and_dust_changes(env: &mut impl VisualEnv) {
    let v = &mut V(env);
    let pick = |v: &mut V<_>, id, vanity, base| if v.ia(id, vanity) >= 0 { v.ia(id, vanity) } else { v.ia(id, base) };
    let mut num = pick(v, f::ITEM_HEAD_SLOT, 10, 0);
    let mut num2 = pick(v, f::ITEM_BODY_SLOT, 11, 1);
    let mut num3 = pick(v, f::ITEM_LEG_SLOT, 12, 2);
    if (v.b(f::WEREWOLF) || v.b(f::FORCE_WEREWOLF)) && !v.b(f::HIDE_WOLF) {
        num3 = 20;
        num2 = 21;
        num = 38;
    }
    if (num == 75 || num == 7) && num2 == 7 && num3 == 7 {
        v.on(f::BONE_ARMOR);
    }
    if num2 == 27 && num == 46 && num3 == 26 {
        v.on(f::FROST_ARMOR);
    }
}

/// `Player.ShouldDrawFootball()`.
pub fn should_draw_football(env: &mut impl VisualEnv) -> bool {
    let v = &mut V(env);
    let mut result = v.b(f::HAS_FOOTBALL) && !v.b(f::PULLEY) && !v.b(f::COMPOSITE_BACK_ARM);
    if v.i(f::HELD_TYPE) == 4743 && v.i(f::ITEM_ANIMATION) > 0 {
        result = false;
    }
    result
}

/// Unit 58's service 258103 (pristine PlayerFrame 36296-36316 without the two armour flags): the hermes step-sound defaults,
/// `ApplyArmorSoundAndDustChanges`, the legs-140 sound.
pub fn hermes_and_armor_sound(env: &mut impl VisualEnv) {
    {
        let v = &mut V(env);
        v.set(f::HERMES_SOUND_TYPE, 17);
        v.set(f::HERMES_SOUND_STYLE, -1);
        v.set(f::HERMES_COOLDOWN, 9);
    }
    apply_armor_sound_and_dust_changes(env);
    let v = &mut V(env);
    if v.i(f::LEGS) == 140 {
        v.set(f::HERMES_SOUND_TYPE, 2);
        v.set(f::HERMES_SOUND_STYLE, 24);
        v.set(f::HERMES_COOLDOWN, 6);
    }
}

/// Unit 58's service 258105: `drawingFootball = false; if (ShouldDrawFootball()) { SetCompositeArmBack(true, Full, MathF.PI / 10f *
/// (float)direction * -1f); drawingFootball = true; }`.
pub fn football(env: &mut impl VisualEnv) {
    env.set(f::DRAWING_FOOTBALL, 0, 0);
    if should_draw_football(env) {
        let dir = env.get(f::DIRECTION, 0);
        env.football_arm(std::f32::consts::PI / 10.0 * dir as f32 * -1.0);
        env.set(f::DRAWING_FOOTBALL, 0, 1);
    }
}

/// Unit 58's service 258104: the PlayerFrame mount block (`PlayerUnit58Player.PlayerFrameMountBlock`, pristine PlayerFrame); returns nothing (the
/// host answers `mount.BodyFrame`).
pub fn mount_block(env: &mut impl VisualEnv) {
    let v = &mut V(env);
    if v.fl(f::VEL_Y) != 0.0 && v.i(f::MOUNT_RUNNING_GRACE) <= 0 {
        if v.i(f::MOUNT_FLY_TIME) > 0 && v.i(f::JUMP) == 0 && v.b(f::CONTROL_JUMP) && !v.0.mount_can_hover() {
            if v.i(f::MOUNT_TYPE) == 0 {
                let offsets: [f32; 2] = if v.i(f::DIRECTION) > 0 { [-22.0, 12.0] } else { [-32.0, 2.0] };
                for off in offsets {
                    if v.0.rand_next(4) == 0 {
                        let (cx, py, h) = (v.fl(f::CENTER_X), v.fl(f::POS_Y), v.i(f::HEIGHT));
                        let (vx, vy) = (v.fl(f::VEL_X), v.fl(f::VEL_Y));
                        v.0.mount_dust(cx + off, py + h as f32 - 6.0, vx * 0.25, vy * 0.25);
                    }
                }
            }
            v.0.mount_try_beginning_flight(3);
            v.0.mount_update_frame(3);
            v.0.mount_try_landing();
        } else if v.b(f::WET) {
            v.0.mount_update_frame(4);
        } else {
            v.0.mount_try_beginning_flight(2);
            v.0.mount_update_frame(2);
            v.0.mount_try_landing();
        }
    } else {
        let g = v.0.mount_grounded_frame();
        v.0.mount_update_frame(g);
    }
}

/// `Player.SetMatch(request, ref somethingSpecial)` (pristine 37527): `slot` 0 head, 1 body, 2 legs; `mount` is `(mount.Active, mount.Type)`
/// of the request's player. Returns (result, the new `somethingSpecial` when it is set).
pub fn set_match(slot: i32, head: i32, body: i32, legs: i32, male: bool, mount: (bool, i32)) -> (i32, Option<bool>) {
    let num = match slot {
        1 => body,
        2 => legs,
        _ => head,
    };
    let mut num2 = -1;
    let mut special = None;
    if slot == 0 && num == 201 {
        num2 = if !mount.0 || mount.1 != 54 { if male { 201 } else { 202 } } else { 201 };
    }
    if slot == 1 {
        let mut flag = true;
        match num {
            15 => num2 = 88,
            36 => num2 = 89,
            41 => num2 = 97,
            42 => num2 = 90,
            58 => num2 = 91,
            59 => num2 = 92,
            60 => num2 = 93,
            61 => num2 = 94,
            62 => num2 = 95,
            63 => num2 = 96,
            77 => num2 = 121,
            165 => num2 = if !male { 99 } else { 118 },
            166 => {
                flag = false;
                num2 = if !male { 100 } else { 119 };
            }
            167 => num2 = if male { 101 } else { 102 },
            180 => num2 = 115,
            181 => num2 = 116,
            183 => num2 = if male { 136 } else { 123 },
            191 => num2 = 131,
            93 => num2 = 165,
            90 => num2 = 166,
            88 => num2 = 168,
            81 => {
                if legs == -1 || legs == 0 {
                    num2 = 169;
                }
            }
            213 => num2 = 187,
            215 => num2 = 189,
            219 => num2 = 196,
            221 => num2 = 199,
            223 => num2 = 204,
            231 => num2 = 214,
            232 => num2 = 215,
            233 => num2 = 216,
            241 => num2 = 229,
            256 => num2 = 244,
            _ => {}
        }
        if num2 != -1 {
            special = Some(flag);
        }
    }
    if slot == 2 {
        let male_only = [(83, 117), (84, 120), (132, 135), (57, 137), (158, 157)];
        let female_only = [(180, 179), (184, 183), (191, 192), (193, 194), (197, 198), (203, 202), (208, 207), (219, 220), (232, 233), (236, 248), (249, 250)];
        if let Some(&(_, r)) = male_only.iter().find(|(k, _)| *k == num) {
            if male {
                num2 = r;
            }
        } else if let Some(&(_, r)) = female_only.iter().find(|(k, _)| *k == num) {
            if !male {
                num2 = r;
            }
        } else if num == 146 {
            num2 = if male { 146 } else { 147 };
        } else if num == 154 {
            num2 = if male { 155 } else { 154 };
        }
    }
    (num2, special)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_match_cases() {
        assert_eq!(set_match(0, 201, 0, 0, false, (false, 0)), (202, None));
        assert_eq!(set_match(0, 201, 0, 0, false, (true, 54)), (201, None));
        assert_eq!(set_match(1, 0, 166, 0, true, (false, 0)), (119, Some(false)));
        assert_eq!(set_match(1, 0, 15, 0, true, (false, 0)), (88, Some(true)));
        assert_eq!(set_match(1, 0, 81, 5, true, (false, 0)), (-1, None));
        assert_eq!(set_match(2, 0, 0, 180, false, (false, 0)), (179, None));
        assert_eq!(set_match(2, 0, 0, 83, false, (false, 0)), (-1, None));
        assert_eq!(set_match(2, 0, 0, 154, false, (false, 0)), (154, None));
    }
}
