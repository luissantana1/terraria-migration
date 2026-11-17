//! The Rust side of the strangler migration.
//!
//! Every exported function obeys the boundary rules in `../../../../RUST_MIGRATION_GUIDE.md`:
//!
//! - It is `extern "C"` and `#[no_mangle]`, so Mono's P/Invoke can find it by name.
//! - Its whole body runs inside [`std::panic::catch_unwind`]. A panic crossing the C boundary
//!   aborts the process, which here means taking the game down.
//! - It takes pointers to blittable data, never managed objects. C# copies what it needs into a
//!   native buffer first, because `Tile` is a class on that side.
//! - It never calls back into C#.
//!
//! Nothing in here is a gameplay replacement yet. `trs_add` exists to prove the library loads and
//! the call returns under the game's bundled Mono (Step 2).

/// The value an export returns when its body panicked. A caller that sees it should treat the call
/// as failed rather than as a result, which is why gameplay replacements return a status and write
/// their output through a pointer instead of returning the value directly.
const FAILED: i32 = i32::MIN;

/// Run `f`, turning a panic into [`FAILED`] instead of unwinding into C#.
fn guard<F: FnOnce() -> i32 + std::panic::UnwindSafe>(f: F) -> i32 {
    std::panic::catch_unwind(f).unwrap_or(FAILED)
}

/// Step 2's smoke test: add two integers. Pure, so it is safe to call from anywhere.
#[no_mangle]
pub extern "C" fn trs_add(a: i32, b: i32) -> i32 {
    guard(|| a.wrapping_add(b))
}

/// The ABI version the C# side checks at startup. Bump it whenever an exported signature changes,
/// so a stale `.so` beside a fresh host fails loudly instead of corrupting state silently.
#[no_mangle]
pub extern "C" fn trs_abi_version() -> i32 {
    1
}

/// `Main.CalculateDamageNPCsTake` (server/Terraria/Main.cs:67646).
///
/// The original subtracts half the defense from the damage in f64 and floors the result at 1.0.
/// (Described rather than copied: decompiled source is never committed to this project. Cite the
/// method and line, read it locally.)
///
/// The operation order is reproduced exactly, per the guide's float rules: the multiply happens
/// first, then the subtract, in f64. No `mul_add` -- the C# does not fuse, and fusing here would
/// change the result in the last bit.
///
/// Pure: no global state, no RNG, output depends only on the arguments. That is what makes it a
/// legitimate Step 3 unit. It is also the function the oracle's mutation test targets, so the gate
/// is known to detect a change here.
#[no_mangle]
pub extern "C" fn trs_calc_damage_npcs_take(damage: i32, defense: i32) -> f64 {
    // No `guard` here: this returns a value rather than a status, so there is no sentinel that
    // could not also be a legitimate result. The body cannot panic -- it is three float
    // operations on two integers -- and the caller compares against C# anyway.
    let mut num = f64::from(damage) - f64::from(defense) * 0.5;
    if num < 1.0 {
        num = 1.0;
    }
    num
}

/// `Main.CalculateDamagePlayersTake` (server/Terraria/Main.cs:67671).
///
/// Three branches, checked in this order: master, then expert, then the default. Master is checked
/// first and wins, so a master-mode player never takes expert-mode damage. `difficulty` is 0
/// classic, 1 expert, 2 master, computed by the C# caller from `masterMode` and `expertMode`, so
/// this function reads no global state.
///
/// The master branch is integer arithmetic in the original: it subtracts the two `int`s and only
/// then widens to `double`. The other two branches widen first and subtract in f64. The values
/// agree over the realistic input range, but the order is reproduced anyway, because `int`
/// subtraction can wrap where the f64 form cannot. C# integer arithmetic is unchecked by default,
/// so the wrap is `wrapping_sub`.
#[no_mangle]
pub extern "C" fn trs_calc_damage_players_take(damage: i32, defense: i32, difficulty: i32) -> f64 {
    let mut num = f64::from(damage) - f64::from(defense) * 0.5;
    if difficulty >= 2 {
        num = f64::from(damage.wrapping_sub(defense));
    } else if difficulty >= 1 {
        num = f64::from(damage) - f64::from(defense) * 0.75;
    }
    if num < 1.0 {
        num = 1.0;
    }
    num
}

/// The knockback computation from `StrikeNPC_Inner`'s knockback block (server/Terraria/NPC.cs,
/// the `if (knockBack > 0f && knockBackResist > 0f)` block; method at NPC.cs:82228). Described,
/// not copied; the decompile is the reference.
///
/// Returns `None` when the block's gate is false, and otherwise the new velocity. The C# block
/// mutates `velocity` in place through several reads of the previous value, so each read is kept
/// in the same order here, with the same f32 operations.
fn npc_knockback_core(
    mut vel_x: f32,
    mut vel_y: f32,
    knockback: f32,
    resist: f32,
    crit: bool,
    damage: i32,
    life_max: i32,
    expert: bool,
    no_gravity: bool,
    on_fire2: bool,
    hit_direction: i32,
    npc_type: i32,
) -> Option<(f32, f32)> {
    if !(knockback > 0.0 && resist > 0.0) {
        return None;
    }
    let mut num3 = knockback * resist;
    if on_fire2 {
        num3 *= 1.1;
    }
    // Four diminishing stages: each takes the excess over its threshold, scales it, and adds it
    // back. The scales are not equal; they are 0.9, 0.8, 0.7 and 0.6, in that order.
    if num3 > 8.0 {
        let mut excess = num3 - 8.0;
        excess *= 0.9;
        num3 = 8.0 + excess;
    }
    if num3 > 10.0 {
        let mut excess = num3 - 10.0;
        excess *= 0.8;
        num3 = 10.0 + excess;
    }
    if num3 > 12.0 {
        let mut excess = num3 - 12.0;
        excess *= 0.7;
        num3 = 12.0 + excess;
    }
    if num3 > 14.0 {
        let mut excess = num3 - 14.0;
        excess *= 0.6;
        num3 = 14.0 + excess;
    }
    if num3 > 16.0 {
        num3 = 16.0;
    }
    // Crit comes after the stages and the cap, so it can push past 16.
    if crit {
        num3 *= 1.4;
    }
    // Integer product, as in the C#. Expert uses 15 where the normal case uses 10.
    let num8 = if expert {
        damage.wrapping_mul(15)
    } else {
        damage.wrapping_mul(10)
    };
    if num8 > life_max {
        if hit_direction < 0 && vel_x > 0.0 - num3 {
            if vel_x > 0.0 {
                vel_x -= num3;
            }
            vel_x -= num3;
            if vel_x < 0.0 - num3 {
                vel_x = 0.0 - num3;
            }
        } else if hit_direction > 0 && vel_x < num3 {
            if vel_x < 0.0 {
                vel_x += num3;
            }
            vel_x += num3;
            if vel_x > num3 {
                vel_x = num3;
            }
        }
        if npc_type == 185 {
            num3 *= 1.5;
        }
        num3 = if no_gravity { num3 * -0.5 } else { num3 * -0.75 };
        if vel_y > num3 {
            vel_y += num3;
            if vel_y < num3 {
                vel_y = num3;
            }
        }
    } else {
        vel_y = if no_gravity {
            (0.0 - num3) * 0.5 * resist
        } else {
            (0.0 - num3) * 0.75 * resist
        };
        vel_x = num3 * (hit_direction as f32) * resist;
    }
    Some((vel_x, vel_y))
}

/// `StrikeNPC_Inner`'s knockback block, as a function of its inputs only. Flags are `i32` (0 or 1)
/// because C# `bool` is not a stable C ABI type.
///
/// Status: 1 = applied, the two outputs hold the new velocity; 0 = the gate was false, nothing
/// to apply. `FAILED` (i32::MIN) = a panic was caught; the caller must not use the outputs.
///
/// # Safety
/// `out_x` and `out_y` must be valid, writable `f32` pointers. A null pointer returns `FAILED`
/// rather than writing.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn trs_npc_knockback(
    vel_x: f32,
    vel_y: f32,
    knockback: f32,
    resist: f32,
    crit: i32,
    damage: i32,
    life_max: i32,
    expert: i32,
    no_gravity: i32,
    on_fire2: i32,
    hit_direction: i32,
    npc_type: i32,
    out_x: *mut f32,
    out_y: *mut f32,
) -> i32 {
    if out_x.is_null() || out_y.is_null() {
        return FAILED;
    }
    let result = std::panic::catch_unwind(|| {
        npc_knockback_core(
            vel_x,
            vel_y,
            knockback,
            resist,
            crit != 0,
            damage,
            life_max,
            expert != 0,
            no_gravity != 0,
            on_fire2 != 0,
            hit_direction,
            npc_type,
        )
    });
    match result {
        Ok(Some((x, y))) => {
            *out_x = x;
            *out_y = y;
            1
        }
        Ok(None) => 0,
        Err(_) => FAILED,
    }
}

/// Scaling step of `Main.DamageVar` (server/Terraria/Main.cs:67617): `dmg * (1 + k * 0.01)`, in f32.
///
/// Pure. The roll `k` is drawn in C#, from the game's shared `Main.rand` stream, and only the
/// arithmetic moves here. The order is the C#'s: the multiply by 0.01 happens first, then the add to
/// 1, then the product with `dmg`. No fused multiply-add, which would change the last bit.
#[no_mangle]
pub extern "C" fn trs_damage_var_scale(dmg: f32, k: i32) -> f32 {
    dmg * (1.0 + (k as f32) * 0.01)
}

/// Final rounding of `Main.DamageVar`: `(int)Math.Round(num)`, with `num` a float.
///
/// The original is .NET `Math.Round`, which rounds ties to **even** (banker's rounding). Rust's
/// `f32::round` rounds ties away from zero, which is the wrong function here, so
/// `round_ties_even` is used.
///
/// C# has no `float` overload of `Math.Round`, so the value is widened to `double` and rounded
/// there. An f32 widens exactly and a tie stays a tie, so rounding in f32 gives the same answer.
///
/// The cast saturates at the i32 range. The damage values involved are far inside it.
#[no_mangle]
pub extern "C" fn trs_damage_var_round(num: f32) -> i32 {
    num.round_ties_even() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scaling reference is read off the C# formula, not off the engine: with k = 0 the
    /// result is exactly dmg, and for the ends of the range it is within f32 error of the
    /// percentage it names.
    #[test]
    fn damage_var_scale_matches_the_percentage() {
        assert_eq!(trs_damage_var_scale(100.0, 0), 100.0);
        assert!((trs_damage_var_scale(100.0, 15) - 115.0).abs() < 1e-4);
        assert!((trs_damage_var_scale(100.0, -15) - 85.0).abs() < 1e-4);
        assert!((trs_damage_var_scale(20.0, 1) - 20.2).abs() < 1e-4);
    }

    #[test]
    fn damage_var_scale_covers_the_full_roll_range() {
        for k in -15..=15 {
            let got = trs_damage_var_scale(40.0, k);
            let want = 40.0 * (1.0 + k as f64 * 0.01);
            assert!((got as f64 - want).abs() < 1e-3, "k={k}: got {got}, want {want}");
        }
    }

    /// The tie test the plan makes mandatory. Ties go to even: 2.5 -> 2 and 3.5 -> 4. Rust's
    /// `round()` would give 3 and 4 respectively, so this is the test that tells the two apart.
    #[test]
    fn damage_var_round_ties_go_to_even() {
        assert_eq!(trs_damage_var_round(0.5), 0);
        assert_eq!(trs_damage_var_round(1.5), 2);
        assert_eq!(trs_damage_var_round(2.5), 2);
        assert_eq!(trs_damage_var_round(3.5), 4);
        assert_eq!(trs_damage_var_round(-0.5), 0);
        assert_eq!(trs_damage_var_round(-1.5), -2);
        assert_eq!(trs_damage_var_round(-2.5), -2);
        // Off the tie, rounding is ordinary.
        assert_eq!(trs_damage_var_round(2.4), 2);
        assert_eq!(trs_damage_var_round(2.6), 3);
        assert_eq!(trs_damage_var_round(-2.6), -3);
    }

    /// Guards the claim in the comment: `round()` and `round_ties_even()` really do differ at a
    /// tie, so the test above is not vacuous.
    #[test]
    fn round_ties_even_differs_from_round_at_a_tie() {
        assert_eq!(2.5f32.round(), 3.0);
        assert_eq!(2.5f32.round_ties_even(), 2.0);
    }

    /// Convenience: the common call with no crit, no expert, no gravity change, a plain NPC type.
    /// `damage` 12 against `life_max` 60 takes the first branch (120 > 60), as the schedule does.
    fn knock(vx: f32, vy: f32, knockback: f32, resist: f32, hit_dir: i32, life_max: i32) -> (f32, f32) {
        npc_knockback_core(vx, vy, knockback, resist, false, 12, life_max, false, false, false, hit_dir, 1).unwrap()
    }

    #[test]
    fn knockback_gate_is_closed_without_knockback_or_resist() {
        assert_eq!(npc_knockback_core(0.0, 0.0, 0.0, 1.0, false, 12, 60, false, false, false, 1, 1), None);
        assert_eq!(npc_knockback_core(0.0, 0.0, 3.0, 0.0, false, 12, 60, false, false, false, 1, 1), None);
        assert_eq!(npc_knockback_core(0.0, 0.0, -1.0, 1.0, false, 12, 60, false, false, false, 1, 1), None);
    }

    #[test]
    fn knockback_below_every_stage_is_linear() {
        // num3 = 3 * 1 = 3, no stage (threshold 8). Hit from the left (dir +1), velocity 0 < 3,
        // so vel_x = 0 + 3 then clamped to 3. Branch 1: 120 > 60.
        assert_eq!(knock(0.0, 0.0, 3.0, 1.0, 1, 60), (3.0, -2.25));
    }

    #[test]
    fn knockback_stage_one_at_eight() {
        // num3 = 10: stage one gives 8 + 2 * 0.9 = 9.8. Stage two does not fire (9.8 < 10).
        let (x, _) = knock(0.0, 0.0, 10.0, 1.0, 1, 60);
        assert!((x - 9.8).abs() < 1e-5);
    }

    #[test]
    fn knockback_stage_two_at_ten() {
        // num3 = 12: stage one gives 8 + 4 * 0.9 = 11.6, then stage two (11.6 > 10) gives
        // 10 + 1.6 * 0.8 = 11.28. Stage three does not fire.
        let (x, _) = knock(0.0, 0.0, 12.0, 1.0, 1, 60);
        assert!((x - 11.28).abs() < 1e-5);
    }

    #[test]
    fn knockback_stage_three_at_twelve() {
        // num3 = 14 * 1 = 14. Stage 1: 6 * 0.9 = 5.4 -> 13.4. Stage 2: 3.4 * 0.8 = 2.72 -> 12.72.
        // Stage 3: 0.72 * 0.7 = 0.504 -> 12.504.
        let (x, _) = knock(0.0, 0.0, 14.0, 1.0, 1, 60);
        assert!((x - 12.504).abs() < 1e-4);
    }

    #[test]
    fn knockback_stages_compound_at_sixteen() {
        // num3 = 16: stage one 8 + 8 * 0.9 = 15.2; stage two 10 + 5.2 * 0.8 = 14.16; stage three
        // 12 + 2.16 * 0.7 = 13.512. Stage four does not fire (13.512 < 14).
        let (x, _) = knock(0.0, 0.0, 16.0, 1.0, 1, 60);
        assert!((x - 13.512).abs() < 1e-4);
    }

    #[test]
    fn knockback_all_four_stages_fire_above_fourteen() {
        // num3 = 20: 18.8, then 17.04, then 15.528, then 14 + 1.528 * 0.6 = 14.9168. No cap.
        let (x, _) = knock(0.0, 0.0, 20.0, 1.0, 1, 60);
        assert!((x - 14.9168).abs() < 1e-3);
    }

    #[test]
    fn knockback_cap_at_sixteen() {
        // num3 = 100: the four stages give 311.27 -> 16 by the cap. Without the cap the result
        // would be far larger, so an exact 16 shows the cap fired.
        let (x, _) = knock(0.0, 0.0, 100.0, 1.0, 1, 60);
        assert_eq!(x, 16.0);
    }

    #[test]
    fn knockback_crit_applies_after_the_stages() {
        // num3 = 3; crit -> 3 * 1.4 = 4.2, applied to the hit side.
        let r = npc_knockback_core(0.0, 0.0, 3.0, 1.0, true, 12, 60, false, false, false, 1, 1).unwrap();
        assert!((r.0 - 4.2).abs() < 1e-5);
    }

    /// Damage 6 against life 60: normal gives 60, not > 60, so branch 2 (the else). Expert gives
    /// 90 > 60, so branch 1. Starting vel_y of -5 separates them: branch 1 leaves it alone
    /// (-5 is not > -2.25), while branch 2 overwrites it with -2.25.
    #[test]
    fn knockback_expert_moves_the_damage_into_the_other_branch() {
        let normal = npc_knockback_core(0.0, -5.0, 3.0, 1.0, false, 6, 60, false, false, false, 1, 1).unwrap();
        let expert = npc_knockback_core(0.0, -5.0, 3.0, 1.0, false, 6, 60, true, false, false, 1, 1).unwrap();
        assert_eq!(normal, (3.0, -2.25));
        assert_eq!(expert, (3.0, -5.0));
    }

    #[test]
    fn knockback_no_gravity_halves_the_vertical_term() {
        // Branch 2 (num8 = 60, not > 60): Y = -num3 * 0.5 * resist with no gravity.
        let r = npc_knockback_core(0.0, 0.0, 3.0, 1.0, false, 6, 60, false, true, false, 1, 1).unwrap();
        assert_eq!(r.1, -1.5);
    }

    #[test]
    fn knockback_hit_from_the_right_pushes_left() {
        // hit_direction -1, velocity 0: vel_x > -3 holds, so 0 - 3 = -3, clamped to -3.
        let (x, _) = knock(0.0, 0.0, 3.0, 1.0, -1, 60);
        assert_eq!(x, -3.0);
    }

    #[test]
    fn knockback_stacks_on_existing_velocity_and_clamps() {
        // Already moving right at 2 (> 0), hit from the left: subtract twice, clamp to -3.
        let (x, _) = knock(2.0, 0.0, 3.0, 1.0, -1, 60);
        assert_eq!(x, -3.0);
    }

    #[test]
    fn knockback_moving_away_then_hit_from_behind_adds_twice() {
        // Moving left at -5, hit from the right (dir +1): -5 < 3, and -5 < 0 adds 3 (-2), then
        // the unconditional add adds 3 again (1). The clamp to 3 does not fire.
        let (x, _) = knock(-5.0, 0.0, 3.0, 1.0, 1, 60);
        assert_eq!(x, 1.0);
    }

    #[test]
    fn knockback_zero_direction_leaves_x_alone_in_branch_one() {
        // hit_direction 0 takes neither X arm. Y: 1 > -2.25, so 1 + -2.25 = -1.25.
        let (x, y) = knock(4.0, 1.0, 3.0, 1.0, 0, 60);
        assert_eq!(x, 4.0);
        assert_eq!(y, -1.25);
    }

    #[test]
    fn knockback_type_185_scales_the_vertical_term_in_branch_one() {
        let r = npc_knockback_core(0.0, 0.0, 3.0, 1.0, false, 12, 60, false, false, false, 1, 185).unwrap();
        assert_eq!(r.1, -3.0 * 1.5 * 0.75);
    }

    /// The unsafe export's contract: a null out-pointer is a failure, not a write.
    #[test]
    fn knockback_export_rejects_null_pointers() {
        let mut y = 0.0f32;
        let status = unsafe {
            trs_npc_knockback(0.0, 0.0, 3.0, 1.0, 0, 12, 60, 0, 0, 0, 1, 1, std::ptr::null_mut(), &mut y)
        };
        assert_eq!(status, FAILED);
    }

    #[test]
    fn knockback_export_reports_status_and_values() {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let status = unsafe { trs_npc_knockback(0.0, 0.0, 3.0, 1.0, 0, 12, 60, 0, 0, 0, 1, 1, &mut x, &mut y) };
        assert_eq!(status, 1);
        assert_eq!((x, y), (3.0, -2.25));
        let status = unsafe { trs_npc_knockback(0.0, 0.0, 0.0, 1.0, 0, 12, 60, 0, 0, 0, 1, 1, &mut x, &mut y) };
        assert_eq!(status, 0);
    }


    #[test]
    fn add_wraps_rather_than_panicking() {
        assert_eq!(trs_add(2, 3), 5);
        // C#'s `int` arithmetic is unchecked by default, so overflow has to wrap here too rather
        // than panic in a debug build.
        assert_eq!(trs_add(i32::MAX, 1), i32::MIN);
    }

    /// The reference values come from reading the C#, not from running it; the real check is
    /// shadow mode against the live game.
    #[test]
    fn damage_npcs_take_matches_the_reference_arithmetic() {
        // Ordinary case: 12 damage, 4 defense -> 12 - 2 = 10.
        assert_eq!(trs_calc_damage_npcs_take(12, 4), 10.0);
        // The floor at 1.0 bites when defense outweighs damage.
        assert_eq!(trs_calc_damage_npcs_take(4, 20), 1.0);
        assert_eq!(trs_calc_damage_npcs_take(0, 0), 1.0);
        // Odd defense keeps its half, because the result is a double, not an int.
        assert_eq!(trs_calc_damage_npcs_take(10, 5), 7.5);
        // Negative defense is possible in the reference and raises the damage.
        assert_eq!(trs_calc_damage_npcs_take(10, -4), 12.0);
    }

    /// Each branch on its own, then the floor, then negative defense. Reference values are read off
    /// the C#, not from running it; the real check is the oracle sweep.
    #[test]
    fn damage_players_take_classic_branch() {
        // 12 - 4 * 0.5 = 10.
        assert_eq!(trs_calc_damage_players_take(12, 4, 0), 10.0);
        // Odd defense keeps its half.
        assert_eq!(trs_calc_damage_players_take(10, 5, 0), 7.5);
    }

    #[test]
    fn damage_players_take_expert_branch() {
        // 12 - 4 * 0.75 = 9.
        assert_eq!(trs_calc_damage_players_take(12, 4, 1), 9.0);
        assert_eq!(trs_calc_damage_players_take(10, 4, 1), 7.0);
    }

    #[test]
    fn damage_players_take_master_branch_wins_over_expert() {
        // 12 - 4 = 8, not 12 - 4 * 0.75 = 9 and not 12 - 4 * 0.5 = 10.
        assert_eq!(trs_calc_damage_players_take(12, 4, 2), 8.0);
        // Master with defense 5: 7, where expert would give 8.25.
        assert_eq!(trs_calc_damage_players_take(12, 5, 2), 7.0);
    }

    #[test]
    fn damage_players_take_floors_at_one() {
        assert_eq!(trs_calc_damage_players_take(4, 20, 0), 1.0);
        assert_eq!(trs_calc_damage_players_take(4, 20, 1), 1.0);
        assert_eq!(trs_calc_damage_players_take(4, 20, 2), 1.0);
    }

    #[test]
    fn damage_players_take_negative_defense_raises_damage() {
        assert_eq!(trs_calc_damage_players_take(10, -4, 0), 12.0);
        assert_eq!(trs_calc_damage_players_take(10, -4, 1), 13.0);
        assert_eq!(trs_calc_damage_players_take(10, -4, 2), 14.0);
    }

    /// The master branch subtracts in `int`, so `i32::MIN - 1` wraps to `i32::MAX` before the
    /// widen. An f64 subtraction would give -2147483649.0 and floor to 1.0.
    #[test]
    fn damage_players_take_master_subtracts_in_int() {
        assert_eq!(trs_calc_damage_players_take(i32::MIN, 1, 2), 2147483647.0);
    }

    #[test]
    fn a_panic_becomes_a_failure_value() {
        assert_eq!(guard(|| panic!("boom")), FAILED);
    }
}
