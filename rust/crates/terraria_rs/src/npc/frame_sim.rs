//! NPC frame simulation (plan 69, 7c part 2): the part of vanilla's `NPC.FindFrame` that gameplay reads, run in the
//! simulation. Drawing keeps computing frames at draw time (the 2026-12-06 decision); only the frame-state writes that
//! the AI or the melee boxes read are ported here.
//!
//! Source: pristine `NPC.cs` `FindFrame` (67547-78323). The server's form: `num` is 1 (`Main.dedServ`), so `frame.Y` is
//! an index. Each vanilla case is one entry in [`apply`]; the aiStyle 39 tail runs after the switch, as in vanilla.
//!
//! Ported in this step (the types and writes; line numbers are pristine NPC.cs):
//! * 430-436, 591 (armed zombies), 494, 495: `spriteDirection` from `direction` when grounded, after the `ai[2] > 0`
//!   swing branch (71793-71818, 70571-70600).
//! * 469 ThePossessed: `ai[2] == 1` branch: `rotation`, `direction` from `velocity.X`, `spriteDirection`; else the
//!   `rotation = 0` and the grounded `spriteDirection` (76616-76660).
//! * 620 GoblinShark: the wet branch (`direction`, `spriteDirection`, `rotation` blend); the grounded `spriteDirection`
//!   (69326-69369, 69383-69391).
//! * 461 CreatureFromTheDeep: the wet branch (`direction`, `spriteDirection`, `rotation` blend); the grounded
//!   `spriteDirection` (76266-76335).
//! * 586 ZombieMerman: the wet branch (`direction`, `spriteDirection`); the grounded `spriteDirection` (76362-76400).
//! * 472 ShadowFlameApparition, 521 AncientCultistSquidhead: `direction` from `velocity.X` (aiStyle 86), with the
//!   `spriteDirection` and `rotation` they set from it (72286-72300, 73048-73062).
//! * aiStyle 39 tail (78244-78277), for 153 ShadowFlame and 154 IceTortoise and every other aiStyle 39 type except
//!   417: `rotation` and `spriteDirection` (the frame and `frameCounter` writes are draw-only).
//!
//! Not ported yet (the next part of 7c part 2): 576/577 DD2 ogres (the `frame.Y` state machine, 68460-68587), 668
//! Deerclops (`frame.Y`, `frame.Width` 180, the attack helpers, 67649-67721) and 656 (the cross-NPC `localAI` write,
//! 69502-). The draw-only frame writes of the types above are not ported (not read by gameplay).
//!
//! The `frame` fields of the record are not written here. A mod adds a case by adding a function and one arm in [`apply`].

use super::NpcRecord;

/// The vanilla `FindFrame` cases that the simulation runs, as (type list, function). One dispatch point (§10 rule 3).
pub fn apply(r: &mut NpcRecord) {
    match r.npc_type {
        430..=436 | 591 | 494 | 495 => armed_facing(r),
        469 => possessed(r),
        620 => goblin_shark(r),
        461 => creature_from_the_deep(r),
        586 => zombie_merman(r),
        472 | 521 => aistyle86_facing(r),
        _ => {}
    }
    if r.ai_style == 39 && r.npc_type != 417 {
        aistyle39_tail(r);
    }
}

/// Vanilla's `direction` from `velocity.X` with the `if (x < 0) ... if (x > 0) ...` pair: an exact zero keeps it.
fn direction_from_velocity_x(r: &mut NpcRecord) {
    if r.velocity_x < 0.0 {
        r.direction = -1;
    }
    if r.velocity_x > 0.0 {
        r.direction = 1;
    }
}

/// The grounded `spriteDirection = direction` (`velocity.Y == 0`), written only when `direction` is exactly 1 or -1.
fn grounded_sprite_from_direction(r: &mut NpcRecord) {
    if r.velocity_y == 0.0 {
        if r.direction == 1 {
            r.sprite_direction = 1;
        }
        if r.direction == -1 {
            r.sprite_direction = -1;
        }
    }
}

/// 430-436 and 591 (armed zombies, aiStyle 3) and 494, 495 (the same facing rule): the `ai[2] > 0` swing branch does
/// not touch facing; otherwise the grounded facing from `direction`.
fn armed_facing(r: &mut NpcRecord) {
    if r.ai[2] > 0.0 {
        return;
    }
    grounded_sprite_from_direction(r);
}

/// 469 ThePossessed (aiStyle 3). `ai[2] == 1`: the rotation toward the velocity, `direction` from `velocity.X`, and
/// `spriteDirection = direction`. Otherwise `rotation = 0` and the grounded facing.
fn possessed(r: &mut NpcRecord) {
    if r.ai[2] == 1.0 {
        r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32 + 1.57f32;
        direction_from_velocity_x(r);
        r.sprite_direction = r.direction;
        return;
    }
    r.rotation = 0.0;
    grounded_sprite_from_direction(r);
}

/// The wet swimming turn shared by 620 GoblinShark and 461 CreatureFromTheDeep: `direction` from `velocity.X`, the
/// sprite flipped (and the rotation mirrored) on a change, and the rotation blended toward the velocity angle.
/// `threshold` and `two_pi` are vanilla's constants of each type: 620 compares with `MathF.PI` (float), 461 with 3.14
/// (double) and wraps by 6.28 (float).
fn wet_turn(r: &mut NpcRecord, threshold: f64, two_pi: f32) {
    direction_from_velocity_x(r);
    if r.sprite_direction != r.direction {
        r.rotation *= -1.0;
        r.sprite_direction = r.direction;
    }
    let d = r.direction as f32;
    let target = ((r.velocity_y * d) as f64).atan2((r.velocity_x * d) as f64) as f32;
    if ((r.rotation - target).abs() as f64) >= threshold {
        if target < r.rotation {
            r.rotation -= two_pi;
        } else {
            r.rotation += two_pi;
        }
    }
    r.rotation = (r.rotation * 4.0 + target) / 5.0;
}

/// 620 GoblinShark (aiStyle 107). The `ai[0] > 0 && ai[1] > 0` attack branch sets `spriteDirection` only. The wet branch
/// is [`wet_turn`]; out of water the grounded facing is from `direction` (the rotation decay is not in this step).
fn goblin_shark(r: &mut NpcRecord) {
    if r.ai[1] > 0.0 && r.ai[0] > 0.0 {
        r.sprite_direction = r.direction;
        return;
    }
    if r.wet != 0 {
        wet_turn(r, std::f32::consts::PI as f64, std::f32::consts::PI * 2.0);
        return;
    }
    grounded_sprite_from_direction(r);
}

/// 461 CreatureFromTheDeep (aiStyle 3). Wet: [`wet_turn`] with the 3.14 and 6.28 constants. Out of water the grounded
/// facing (the rotation decay is not in this step).
fn creature_from_the_deep(r: &mut NpcRecord) {
    if r.wet != 0 {
        wet_turn(r, 3.14, 6.28);
        return;
    }
    grounded_sprite_from_direction(r);
}

/// 586 ZombieMerman (aiStyle 3). Wet: `direction` from `velocity.X`, `spriteDirection = direction`. Else the grounded
/// facing.
fn zombie_merman(r: &mut NpcRecord) {
    if r.wet != 0 {
        direction_from_velocity_x(r);
        r.sprite_direction = r.direction;
        return;
    }
    if r.velocity_y == 0.0 {
        r.sprite_direction = r.direction;
    }
}

/// 472 ShadowFlameApparition and 521 AncientCultistSquidhead (aiStyle 86).
/// 472: `direction` is -1 for `velocity.X < 0`, else 1; `spriteDirection = direction`; `rotation` from the flipped
/// velocity.
/// 521: `direction` as above; `spriteDirection = direction` (always, it is never 0); `rotation` from the velocity
/// flipped by `spriteDirection`, plus `velocity.X * 0.1`.
fn aistyle86_facing(r: &mut NpcRecord) {
    let is_521 = r.npc_type == 521;
    r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
    if is_521 {
        r.sprite_direction = r.direction;
        let s = r.sprite_direction as f32;
        r.rotation = ((r.velocity_y * s) as f64).atan2((r.velocity_x * s) as f64) as f32 + r.velocity_x * 0.1;
    } else {
        r.sprite_direction = r.direction;
        let d = r.direction as f32;
        r.rotation = ((r.velocity_y * d) as f64).atan2((r.velocity_x * d) as f64) as f32;
    }
}

/// The aiStyle 39 tail (vanilla 78244-78277): `rotation` is 0 in the `ai[0] == 0` state, and `spriteDirection` is the
/// direction on the ground. The other states write no facing.
fn aistyle39_tail(r: &mut NpcRecord) {
    if r.ai[0] == 0.0 {
        r.rotation = 0.0;
        if r.velocity_y == 0.0 {
            r.sprite_direction = r.direction;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: i32) -> NpcRecord {
        NpcRecord { npc_type: t, ..NpcRecord::default() }
    }

    #[test]
    fn armed_zombie_faces_its_direction_when_grounded() {
        let mut r = rec(430);
        r.direction = -1;
        apply(&mut r);
        assert_eq!({ r.sprite_direction }, -1);
        // Airborne: no facing write.
        let mut a = rec(591);
        a.direction = 1;
        a.velocity_y = 0.5;
        a.sprite_direction = -1;
        apply(&mut a);
        assert_eq!({ a.sprite_direction }, -1);
    }

    #[test]
    fn armed_zombie_swing_branch_keeps_facing() {
        let mut r = rec(435);
        r.direction = 1;
        r.ai[2] = 3.0;
        r.sprite_direction = -1;
        apply(&mut r);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn ds_494_and_495_share_the_zombie_facing() {
        let mut r = rec(495);
        r.direction = 1;
        r.ai[2] = 0.0;
        apply(&mut r);
        assert_eq!({ r.sprite_direction }, 1);
    }

    #[test]
    fn possessed_swing_turns_on_velocity_and_faces_it() {
        let mut r = rec(469);
        r.ai[2] = 1.0;
        r.velocity_x = -2.0;
        r.velocity_y = 0.0;
        apply(&mut r);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.sprite_direction }, -1);
        // atan2(0, -2) = pi, + 1.57.
        assert!((r.rotation - (std::f32::consts::PI + 1.57)).abs() < 1e-5);
    }

    #[test]
    fn possessed_idle_zeroes_rotation() {
        let mut r = rec(469);
        r.rotation = 0.7;
        r.direction = 1;
        apply(&mut r);
        assert_eq!({ r.rotation }, 0.0);
        assert_eq!({ r.sprite_direction }, 1);
    }

    #[test]
    fn goblin_shark_wet_turn_updates_direction_and_mirrors_rotation() {
        let mut r = rec(620);
        r.wet = 1;
        r.direction = 1;
        r.sprite_direction = 1;
        r.velocity_x = -3.0;
        r.velocity_y = 0.0;
        r.rotation = 0.5;
        apply(&mut r);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.sprite_direction }, -1);
        // rotation 0.5 is mirrored to -0.5 (the sprite changed). target = atan2(-0.0, 3) = -0.0; |-0.5| < pi, no wrap;
        // blend (-0.5 * 4 + -0.0) / 5 = -0.4.
        assert!((r.rotation - (-0.4)).abs() < 1e-6, "rotation {}", { r.rotation });
    }

    #[test]
    fn goblin_shark_attack_branch_only_sets_sprite() {
        let mut r = rec(620);
        r.ai[0] = 1.0;
        r.ai[1] = 5.0;
        r.direction = -1;
        r.sprite_direction = 1;
        r.wet = 1;
        r.velocity_x = 4.0;
        apply(&mut r);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn creature_from_the_deep_wet_direction_only_when_wet() {
        let mut r = rec(461);
        r.velocity_x = 2.0;
        apply(&mut r);
        assert_eq!({ r.direction }, 0);
        r.wet = 1;
        apply(&mut r);
        assert_eq!({ r.direction }, 1);
        assert_eq!({ r.sprite_direction }, 1);
    }

    #[test]
    fn zombie_merman_wet_faces_direction_always() {
        let mut r = rec(586);
        r.wet = 1;
        r.direction = -1;
        r.velocity_x = 0.0;
        apply(&mut r);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn shadow_flame_apparition_direction_and_rotation() {
        let mut r = rec(472);
        r.velocity_x = -1.0;
        r.velocity_y = 1.0;
        apply(&mut r);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.sprite_direction }, -1);
        // atan2(1 * -1, -1 * -1) = atan2(-1, 1) = -pi/4.
        assert!((r.rotation + std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    }

    #[test]
    fn ancient_cultist_squidhead_uses_sprite_for_rotation() {
        let mut r = rec(521);
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
        r.direction = -1;
        r.sprite_direction = -1;
        apply(&mut r);
        // velocity.X == 0 is not < 0, so direction = 1; rotation = atan2(0, 0) + 0 = 0.
        assert_eq!({ r.direction }, 1);
        assert_eq!({ r.sprite_direction }, 1);
        assert_eq!({ r.rotation }, 0.0);
    }

    #[test]
    fn aistyle39_tail_faces_and_zeroes_rotation_when_idle() {
        let mut r = rec(153);
        r.ai_style = 39;
        r.ai[0] = 0.0;
        r.rotation = 1.0;
        r.direction = -1;
        apply(&mut r);
        assert_eq!({ r.rotation }, 0.0);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn aistyle39_tail_leaves_the_other_states_alone() {
        let mut r = rec(154);
        r.ai_style = 39;
        r.ai[0] = 1.0;
        r.rotation = 1.0;
        r.sprite_direction = 1;
        r.direction = -1;
        apply(&mut r);
        assert_eq!({ r.rotation }, 1.0);
        assert_eq!({ r.sprite_direction }, 1);
    }

    #[test]
    fn unlisted_types_are_untouched() {
        let mut r = rec(1);
        r.direction = 1;
        r.sprite_direction = -1;
        apply(&mut r);
        assert_eq!({ r.sprite_direction }, -1);
    }
}
