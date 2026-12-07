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
//! 576/577 DD2 ogres (`frame.Y` state machine and `frame.Width` 80, 68460-68587) and 668 Deerclops (`frame.Y`,
//! `frame.Width` 180, the attack helpers, 67649-67721) are ported too. Not ported yet: 656 (the cross-NPC `localAI`
//! write, 69502-). The draw-only frame writes of the types above are not ported (not read by gameplay).
//!
//! The `frame` fields of the record are not written here. A mod adds a case by adding a function and one arm in [`apply`].

use super::NpcRecord;

/// `DeerclopsStep` is emitted as presentation `npc_family_id(123, 7)` (aiStyle 123 is Deerclops; the managed side plays
/// `SoundID.DeerclopsStep` at `Bottom` in `NpcStyle123.cs`).
pub const P_DEERCLOPS_STEP: i32 = super::npc_family_id(123, 7);

/// The frame of the Deerclops walk, the attack sequences and the 668 `frame.Y` index (NPC.cs 6617-6633).
const DEERCLOPS_ATTACK1: [i32; 12] = [12, 13, 14, 13, 14, 13, 14, 13, 14, 15, 16, 17];
const DEERCLOPS_ATTACK2: [i32; 13] = [12, 15, 16, 17, 17, 17, 17, 13, 18, 18, 18, 18, 12];
const DEERCLOPS_ATTACK3: [i32; 16] = [19, 20, 21, 22, 21, 22, 21, 22, 23, 24, 23, 24, 23, 24, 20, 19];

/// The vanilla `FindFrame` cases that the simulation runs, as (type list, function). One dispatch point (§10 rule 3).
/// Returns `true` when 668 takes a walk step (vanilla plays `SoundID.DeerclopsStep`); the caller emits the sound.
pub fn apply(r: &mut NpcRecord) -> bool {
    let mut step_sound = false;
    match r.npc_type {
        430..=436 | 591 | 494 | 495 => armed_facing(r),
        469 => possessed(r),
        620 => goblin_shark(r),
        461 => creature_from_the_deep(r),
        586 => zombie_merman(r),
        472 | 521 => aistyle86_facing(r),
        576 | 577 => dd2_ogre(r),
        668 => step_sound = deerclops(r),
        _ => {}
    }
    if r.ai_style == 39 && r.npc_type != 417 {
        aistyle39_tail(r);
    }
    step_sound
}

/// Whether [`apply`] runs for this record (the types and the aiStyle 39 tail). The caller skips the managed
/// `FindFrame` for these only; every other type keeps the managed call.
pub fn covers(npc_type: i32, ai_style: i32) -> bool {
    matches!(npc_type, 430..=436 | 591 | 494 | 495 | 469 | 620 | 461 | 586 | 472 | 521 | 576 | 577 | 668)
        || (ai_style == 39 && npc_type != 417)
}

/// `NPC_FRAME_SIM=1` turns the simulation frame update on (read once per process).
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NPC_FRAME_SIM").as_deref() == Ok("1"))
}

/// Harness dump (plan 69, 7c part 2, step 3): with `NPC_FRAME_DUMP=<path>` the native path writes the same JSON line
/// per type as the managed `NpcFrameDump.cs` (before and after [`apply`]), for the types in `NPC_FRAME_DUMP_TYPES`
/// (the same default list). Writes nothing into the game state.
pub fn dump_path() -> Option<String> {
    static PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| std::env::var("NPC_FRAME_DUMP").ok().filter(|p| !p.is_empty())).clone()
}

fn dump_type_listed(npc_type: i32) -> bool {
    static LIST: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| {
        let raw = std::env::var("NPC_FRAME_DUMP_TYPES").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| {
            "620,461,586,469,472,521,430,431,432,433,434,435,436,591,576,577,668,390,488,221,144,374,357,448,484,606,485,486,487,516,121,660,153,154".to_string()
        });
        raw.split(',').filter_map(|part| part.trim().parse::<i32>().ok()).collect()
    });
    list.contains(&npc_type)
}

/// Appends one dump line (phase `before` or `after`) when `NPC_FRAME_DUMP` is set and the type is listed.
pub fn dump(phase: &str, tick: u32, r: &NpcRecord) {
    let Some(path) = dump_path() else { return };
    if !dump_type_listed(r.npc_type) {
        return;
    }
    let line = format!(
        "{{\"tick\":{tick},\"phase\":\"{phase}\",\"who\":{who},\"type\":{ty},\"dir\":{dir},\"sdir\":{sdir},\"rot\":{rot},\"fx\":{fx},\"fy\":{fy},\"fw\":{fw},\"fh\":{fh},\"fc\":{fc},\"la\":[{la0},{la1},{la2},{la3}],\"ai\":[{ai0},{ai1},{ai2},{ai3}],\"px\":{px},\"py\":{py},\"vx\":{vx},\"vy\":{vy}}}\n",
        who = { r.who_am_i },
        ty = { r.npc_type },
        dir = { r.direction },
        sdir = { r.sprite_direction },
        rot = { r.rotation },
        fx = { r.frame_x },
        fy = { r.frame_y },
        fw = { r.frame_width },
        fh = { r.frame_height },
        fc = { r.frame_counter },
        la0 = { r.local_ai[0] },
        la1 = { r.local_ai[1] },
        la2 = { r.local_ai[2] },
        la3 = { r.local_ai[3] },
        ai0 = { r.ai[0] },
        ai1 = { r.ai[1] },
        ai2 = { r.ai[2] },
        ai3 = { r.ai[3] },
        px = { r.position_x },
        py = { r.position_y },
        vx = { r.velocity_x },
        vy = { r.velocity_y },
    );
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// `FindFrame_FromSequence`: the index clamped to the last entry. A negative index (C# would throw) is clamped to 0.
fn sequence_frame(frames: &[i32], sequence: i32) -> i32 {
    let n = (sequence.max(0) as usize).min(frames.len() - 1);
    frames[n]
}

/// 576, 577 DD2 ogres (NPC.cs 68460-68587). `frame.Y` is an index; its state machine advances from its own value.
/// `frame.Width = 80` is written first, as vanilla does (read by `HoverOverNPCs`). With `ai[0] > 0` the state is `ai[1]`:
/// 0, 2 and 1 are the three attack animations; anything else (`ai[0] <= 0`, or an `ai[1]` not listed) is the walk/idle state.
fn dd2_ogre(r: &mut NpcRecord) {
    r.frame_width = 80;
    let mut n = r.frame_y;
    if r.ai[0] > 0.0 && r.ai[1] == 0.0 {
        r.sprite_direction = r.direction;
        if n < 11 || n > 20 {
            n = 11;
            r.frame_counter = 0.0;
        }
        let num146 = if n == 13 || n == 19 {
            8.0
        } else if n == 14 || n == 18 {
            2.0
        } else {
            4.0
        };
        r.frame_counter += 1.0;
        if r.frame_counter >= num146 && n < 20 {
            r.frame_counter = 0.0;
            n += 1;
        }
    } else if r.ai[0] > 0.0 && r.ai[1] == 2.0 {
        r.sprite_direction = r.direction;
        if n < 37 || n > 47 {
            n = 39;
            r.frame_counter = 0.0;
        }
        let num147 = match n {
            42 => 6.0,
            45 => 8.0,
            46 => 4.0,
            47 => 26.0,
            37 | 38 => 7.0,
            _ => 5.0,
        };
        let mut count = true;
        if n == 46 && r.velocity_y != 0.0 {
            count = false;
        }
        if n == 38 {
            count = false;
        }
        if count {
            r.frame_counter += 1.0;
        }
        if r.frame_counter >= num147 {
            if n < 47 {
                r.frame_counter = 0.0;
                n += 1;
            } else {
                n = 37;
                r.frame_counter = 0.0;
            }
        }
    } else if r.ai[0] > 0.0 && r.ai[1] == 1.0 {
        r.sprite_direction = r.direction;
        if n < 21 || n > 38 {
            n = 21;
            r.frame_counter = 0.0;
        }
        r.frame_counter += 1.0;
        if r.frame_counter >= 5.0 && n < 38 {
            r.frame_counter = 0.0;
            n += 1;
        }
    } else {
        if r.velocity_y == 0.0 {
            r.sprite_direction = r.direction;
        }
        if r.velocity_y != 0.0 {
            r.frame_counter = 0.0;
            n = 43;
        } else if r.velocity_x == 0.0 {
            r.frame_counter = 0.0;
            n = 0;
        } else {
            r.frame_counter += r.velocity_x.abs() as f64;
            if r.frame_counter >= 60.0 || r.frame_counter < 0.0 {
                r.frame_counter = 0.0;
            }
            n = 1 + (r.frame_counter / 6.0) as i32;
        }
    }
    r.frame_y = n;
}

/// 668 Deerclops (NPC.cs 67649-67721). `frame.Y` is the index from the attack sequences or the walk; `frame.Width = 180`
/// (read by `HoverOverNPCs`). Returns `true` for a walk step that changes `frame.Y` to 4 or 9 (the step sound). The
/// bestiary dummy check of vanilla is not here: dummies are not simulated.
fn deerclops(r: &mut NpcRecord) -> bool {
    let before = r.frame_y;
    let mut y = r.frame_y;
    let mut step_sound = false;
    r.frame_width = 180;
    let ai0 = r.ai[0];
    if ai0 == 1.0 || ai0 == 4.0 {
        r.sprite_direction = r.direction;
        r.frame_counter = r.ai[1] as f64;
        y = sequence_frame(&DEERCLOPS_ATTACK1, (r.frame_counter as i32) / 4);
    } else if ai0 == 2.0 {
        r.sprite_direction = r.direction;
        r.frame_counter = r.ai[1] as f64;
        y = sequence_frame(&DEERCLOPS_ATTACK2, (r.frame_counter as i32) / 4);
        r.sprite_direction = r.direction;
    } else if ai0 == 3.0 || ai0 == 5.0 || ai0 == 7.0 || ai0 == 8.0 {
        r.sprite_direction = r.direction;
        r.frame_counter = r.ai[1] as f64;
        y = sequence_frame(&DEERCLOPS_ATTACK3, (r.frame_counter as i32) / 4);
        if y == 21 {
            r.sprite_direction = r.direction;
        }
    } else {
        if r.velocity_y == 0.0 {
            r.sprite_direction = r.direction;
        }
        if r.velocity_y > 0.0 || r.local_ai[0] == 1.0 {
            r.frame_counter = 0.0;
            y = 1;
        } else if r.velocity_x == 0.0 {
            r.frame_counter = 0.0;
            y = 0;
        } else {
            r.frame_counter += r.velocity_x.abs() as f64;
            if r.frame_counter >= 150.0 || r.frame_counter < 0.0 {
                r.frame_counter = 0.0;
            }
            y = 2 + (r.frame_counter / 15.0) as i32;
            if before != y && (y == 4 || y == 9) {
                step_sound = true;
            }
        }
    }
    r.frame_y = y;
    step_sound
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
    out_of_water_decay(r);
    grounded_sprite_from_direction(r);
}

/// The out-of-water `rotation` decay of 620 and 461 (vanilla 69371-69381 and 76312-76322): wrap above 3.14 by 6.28,
/// zero inside (-0.01, 0.01), else scale by 0.9. Run in the simulation (plan 69, 7c part 2), since the next wet turn
/// blends from this value.
fn out_of_water_decay(r: &mut NpcRecord) {
    if (r.rotation as f64) > 3.14 {
        r.rotation -= 6.28;
    }
    if (r.rotation as f64) > -0.01 && (r.rotation as f64) < 0.01 {
        r.rotation = 0.0;
    } else {
        r.rotation *= 0.9;
    }
}

/// 461 CreatureFromTheDeep (aiStyle 3). Wet: [`wet_turn`] with the 3.14 and 6.28 constants. Out of water the rotation
/// decay, then the grounded facing.
fn creature_from_the_deep(r: &mut NpcRecord) {
    if r.wet != 0 {
        wet_turn(r, 3.14, 6.28);
        return;
    }
    out_of_water_decay(r);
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
    fn goblin_shark_and_creature_decay_rotation_out_of_water() {
        for t in [620, 461] {
            let mut r = rec(t);
            r.rotation = 1.0;
            apply(&mut r);
            let rot = r.rotation;
            assert!((rot - 0.9).abs() < 1e-6, "type {t}: {rot}");
        }
        let mut r = rec(461);
        r.rotation = 0.005;
        apply(&mut r);
        let rot = r.rotation;
        assert_eq!(rot, 0.0);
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

    #[test]
    fn ogre_sets_frame_width_80_on_every_state() {
        for (ai0, ai1) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
            let mut r = rec(576);
            r.ai[0] = ai0;
            r.ai[1] = ai1;
            r.frame_width = 0;
            apply(&mut r);
            assert_eq!({ r.frame_width }, 80, "ai={ai0},{ai1}");
        }
    }

    #[test]
    fn ogre_out_of_range_frame_resets_to_the_first_attack_frame() {
        // ai[0] > 0, ai[1] == 0: frame 5 is outside 11..=20, so it becomes 11; frameCounter 0 -> 1 (< 4), no step.
        let mut r = rec(576);
        r.ai[0] = 1.0;
        r.frame_y = 5;
        apply(&mut r);
        assert_eq!(({ r.frame_y }, { r.frame_counter }), (11, 1.0));
    }

    #[test]
    fn ogre_attack_steps_when_the_counter_reaches_its_length() {
        // frame 11 (length 4): counter 3 -> 4 >= 4 and 11 < 20, so frame 12 and the counter restarts at 0.
        let mut r = rec(577);
        r.ai[0] = 1.0;
        r.frame_y = 11;
        r.frame_counter = 3.0;
        apply(&mut r);
        assert_eq!(({ r.frame_y }, { r.frame_counter }), (12, 0.0));
    }

    #[test]
    fn ogre_walk_frame_follows_the_velocity_and_wraps_at_60() {
        let mut r = rec(576);
        r.velocity_x = 3.0;
        r.frame_counter = 57.0;
        apply(&mut r);
        // 57 + 3 = 60 >= 60: the counter resets; frame = 1 + 0 / 6 = 1.
        assert_eq!(({ r.frame_y }, { r.frame_counter }), (1, 0.0));
    }

    #[test]
    fn ogre_airborne_uses_the_fall_frame() {
        let mut r = rec(576);
        r.velocity_y = -1.0;
        r.frame_counter = 7.0;
        r.direction = 1;
        apply(&mut r);
        assert_eq!(({ r.frame_y }, { r.frame_counter }), (43, 0.0));
    }

    #[test]
    fn deerclops_attack_frame_is_the_sequence_entry() {
        let mut r = rec(668);
        r.ai[0] = 1.0;
        r.ai[1] = 8.0;
        r.direction = -1;
        let sound = apply(&mut r);
        // ai[1] 8 / 4 = sequence 2 of attack 1 = 14; the width is 180 and there is no step sound.
        assert_eq!(({ r.frame_y }, { r.frame_width }, { r.sprite_direction }, sound), (14, 180, -1, false));
    }

    #[test]
    fn deerclops_attack_sequence_clamps_to_the_last_frame() {
        let mut r = rec(668);
        r.ai[0] = 3.0;
        r.ai[1] = 400.0;
        apply(&mut r);
        assert_eq!({ r.frame_y }, 19, "attack 3 past its end holds the last entry");
    }

    #[test]
    fn deerclops_walk_steps_and_flags_the_sound_on_frame_4() {
        let mut r = rec(668);
        r.velocity_x = 30.0;
        r.frame_y = 3;
        let sound = apply(&mut r);
        // counter 30 -> frame 2 + 30 / 15 = 4: a step.
        assert_eq!(({ r.frame_y }, sound), (4, true));
    }

    #[test]
    fn deerclops_idle_and_airborne_frames() {
        let mut idle = rec(668);
        idle.local_ai[0] = 1.0;
        apply(&mut idle);
        assert_eq!({ idle.frame_y }, 1);
        let mut still = rec(668);
        assert!(!apply(&mut still));
        assert_eq!({ still.frame_y }, 0);
    }

    #[test]
    fn covers_matches_the_dispatch_list() {
        assert!(covers(668, 123) && covers(576, 107) && covers(430, 3) && covers(153, 39));
        assert!(!covers(417, 39), "417 is excluded from the aiStyle 39 tail");
        assert!(!covers(656, 22), "656 keeps the managed FindFrame (its cross-NPC write is not ported)");
    }
}
