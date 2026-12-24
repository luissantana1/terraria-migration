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

pub mod collision_remaining;
pub mod content_sets;
pub mod content_sets_ffi;
/// The value an export returns when its body panicked. A caller that sees it should treat the call
/// as failed rather than as a result, which is why gameplay replacements return a status and write
/// their output through a pointer instead of returning the value directly.
pub mod layout;
pub mod ffi_slice;
pub mod hooks;
pub mod item;
pub mod item_fx;
pub mod item_record;
pub mod item_sorting;
pub mod item_sorting_layers;
pub mod item_sorting_tables;
pub mod chest_store;
pub mod secret_seed;
pub mod secret_seed_tables;
pub mod liquid;
pub mod liquid_bridge;
pub mod liquid_scheduler;
pub mod npc;
pub mod player;
pub mod projectile;
pub mod golf_tee;
pub mod hit_tile;
pub mod liquid_place;
pub mod npc_new;
pub mod npc_hit;
pub mod npc_vfx;
pub mod player_misc;
pub mod player_visuals;
pub mod proj_burst;
pub mod proj_explode;
pub mod proj_status;
pub mod sim;
pub mod snapshot;
pub mod tile_dust;
pub mod tile_drops;
pub mod tile_object;
pub mod tile_kill;
pub mod wall_kill;
pub mod tile_place;
pub mod tile_use;
pub mod chest_use;
pub mod smart_interact;
pub mod town_rooms;
pub mod tile_grid;
pub mod unified_random;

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
    39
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

/// `Main.CalculateDamagePlayersTakeInPVP(Damage, Defense)` (pristine Main.cs 67649): `Damage - Defense * 0.5`, floored at 1.
pub fn calc_damage_players_take_in_pvp(damage: i32, defense: i32) -> f64 {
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
        num3 = if no_gravity {
            num3 * -0.5
        } else {
            num3 * -0.75
        };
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

/// `Collision.CheckAABBvAABBCollision` (Collision.cs:186), arithmetic only. Four strict float comparisons,
/// in the decompiled order: A (p1.x < p2.x + d2.x), B (p1.y < p2.y + d2.y), C (p1.x + d1.x > p2.x), and
/// the result D (p1.y + d1.y > p2.y) when A, B and C all hold. Touching boxes are not a collision.
///
/// Returns 1 for a collision and 0 otherwise. Plain f32 arithmetic, no widening, no fused operations.
#[no_mangle]
pub extern "C" fn trs_aabb_vs_aabb(
    p1x: f32,
    p1y: f32,
    d1x: f32,
    d1y: f32,
    p2x: f32,
    p2y: f32,
    d2x: f32,
    d2y: f32,
) -> i32 {
    if p1x < p2x + d2x && p1y < p2y + d2y && p1x + d1x > p2x {
        (p1y + d1y > p2y) as i32
    } else {
        0
    }
}

/// Unit 1 (`Collision.CheckAABBvAABBCollision`, Collision.cs:186), shared by unit 5 as the C# does.
fn aabb_overlap(p1: [f32; 2], d1: [f32; 2], p2: [f32; 2], d2: [f32; 2]) -> bool {
    p1[0] < p2[0] + d2[0] && p1[1] < p2[1] + d2[1] && p1[0] + d1[0] > p2[0] && p1[1] + d1[1] > p2[1]
}

/// `Vector2.RotatedBy(radians)` about the origin, as Utils.cs:1752 computes it: cos and sin in double, cast to
/// float, every product and sum in float. The `0.0 +` and `- 0.0` keep the C# operation sequence exactly,
/// including the sign of zero.
fn rotated_by(p: [f32; 2], radians: f64) -> [f32; 2] {
    let num = radians.cos() as f32;
    let num2 = radians.sin() as f32;
    let vx = p[0] - 0.0f32;
    let vy = p[1] - 0.0f32;
    [
        0.0f32 + (vx * num - vy * num2),
        0.0f32 + (vx * num2 + vy * num),
    ]
}

/// `Vector2.Length()`: float sum of squares, square root in double, cast to float.
fn vector_length(v: [f32; 2]) -> f32 {
    ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32
}

/// `Collision.CheckAABBvLineCollision` with a line width (Collision.cs:276-358). Returns the result and the
/// final collision point. The early return without writing the point is kept: the caller's input value is
/// returned unchanged on that path.
pub(crate) fn line_width_collision(
    obj_p: [f32; 2],
    obj_d: [f32; 2],
    ls: [f32; 2],
    le: [f32; 2],
    line_width: f32,
    cp_in: f32,
) -> (bool, f32) {
    let num = line_width * 0.5f32;
    let mut position = ls;
    let mut dimensions = [le[0] - ls[0], le[1] - ls[1]];
    if dimensions[0] > 0.0f32 {
        dimensions[0] += line_width;
        position[0] -= num;
    } else {
        position[0] += dimensions[0] - num;
        dimensions[0] = 0.0f32 - dimensions[0] + line_width;
    }
    if dimensions[1] > 0.0f32 {
        dimensions[1] += line_width;
        position[1] -= num;
    } else {
        position[1] += dimensions[1] - num;
        dimensions[1] = 0.0f32 - dimensions[1] + line_width;
    }
    if !aabb_overlap(obj_p, obj_d, position, dimensions) {
        return (false, cp_in);
    }
    let vector = [obj_p[0] - ls[0], obj_p[1] - ls[1]];
    let spinningpoint = [vector[0] + obj_d[0], vector[1] + obj_d[1]];
    let spinningpoint2 = [vector[0], spinningpoint[1]];
    let spinningpoint3 = [spinningpoint[0], vector[1]];
    let v2 = [le[0] - ls[0], le[1] - ls[1]];
    let num2 = vector_length(v2);
    let num3 = (v2[1] as f64).atan2(v2[0] as f64) as f32;
    let r = (0.0f32 - num3) as f64;
    let array = [
        rotated_by(vector, r),
        rotated_by(spinningpoint3, r),
        rotated_by(spinningpoint, r),
        rotated_by(spinningpoint2, r),
    ];
    let mut cp = num2;
    let mut result = false;
    for i in 0..4 {
        if array[i][1].abs() < num && array[i][0] < cp && array[i][0] >= 0.0f32 {
            cp = array[i][0];
            result = true;
        }
    }
    let vector3 = [0.0f32, num];
    let vector4 = [num2, num];
    let vector5 = [0.0f32, 0.0f32 - num];
    let vector6 = [num2, 0.0f32 - num];
    for j in 0..4 {
        let nj = (j + 1) % 4;
        let v7 = [vector4[0] - vector3[0], vector4[1] - vector3[1]];
        let v8 = [array[nj][0] - array[j][0], array[nj][1] - array[j][1]];
        let num5 = v7[0] * v8[1] - v7[1] * v8[0];
        if num5 != 0.0f32 {
            let v9 = [array[j][0] - vector3[0], array[j][1] - vector3[1]];
            let num6 = (v9[0] * v8[1] - v9[1] * v8[0]) / num5;
            if num6 >= 0.0f32 && num6 <= 1.0f32 {
                let num7 = (v9[0] * v7[1] - v9[1] * v7[0]) / num5;
                if num7 >= 0.0f32 && num7 <= 1.0f32 {
                    result = true;
                    let hit = vector3[0] + num6 * v7[0];
                    cp = if cp < hit { cp } else { hit };
                }
            }
        }
        let v7b = [vector6[0] - vector5[0], vector6[1] - vector5[1]];
        let num5b = v7b[0] * v8[1] - v7b[1] * v8[0];
        if num5b == 0.0f32 {
            continue;
        }
        let v10 = [array[j][0] - vector5[0], array[j][1] - vector5[1]];
        let num8 = (v10[0] * v8[1] - v10[1] * v8[0]) / num5b;
        if num8 >= 0.0f32 && num8 <= 1.0f32 {
            let num9 = (v10[0] * v7b[1] - v10[1] * v7b[0]) / num5b;
            if num9 >= 0.0f32 && num9 <= 1.0f32 {
                result = true;
                let hit = vector5[0] + num8 * v7b[0];
                cp = if cp < hit { cp } else { hit };
            }
        }
    }
    (result, cp)
}

/// `Collision.CheckAABBvLineCollision` (lineWidth overload, Collision.cs:276). Returns 1 or 0. The final collision
/// point is written through `out_cp` on every path, carrying the input value on the early-return path.
#[no_mangle]
pub extern "C" fn trs_line_width_collision(
    obj_px: f32,
    obj_py: f32,
    obj_dx: f32,
    obj_dy: f32,
    ls_x: f32,
    ls_y: f32,
    le_x: f32,
    le_y: f32,
    line_width: f32,
    cp_in: f32,
    out_cp: *mut f32,
) -> i32 {
    if out_cp.is_null() {
        return -1;
    }
    let (result, cp) = line_width_collision(
        [obj_px, obj_py],
        [obj_dx, obj_dy],
        [ls_x, ls_y],
        [le_x, le_y],
        line_width,
        cp_in,
    );
    unsafe {
        *out_cp = cp;
    }
    result as i32
}

/// `Collision.CheckAABBvLineCollision2` (Collision.cs:265). The gate `Utils.RectangleLineCollision` stays in C# and
/// arrives as `gate`: true returns true; false runs the line-width overload with width 0.0001 and collision point 0
/// (Collision.cs:270), exactly as the C# delegation does.
#[no_mangle]
pub extern "C" fn trs_line_collision2(
    gate: i32,
    obj_px: f32,
    obj_py: f32,
    obj_dx: f32,
    obj_dy: f32,
    ls_x: f32,
    ls_y: f32,
    le_x: f32,
    le_y: f32,
) -> i32 {
    if gate != 0 {
        return 1;
    }
    line_width_collision(
        [obj_px, obj_py],
        [obj_dx, obj_dy],
        [ls_x, ls_y],
        [le_x, le_y],
        0.0001f32,
        0.0f32,
    )
    .0 as i32
}

/// `Math.Max(float, float)` as the Mono runtime the game runs on computes it: `a > b ? a : b`. For equal values,
/// including +0 and -0, the second argument is returned. Measured under Mono, not taken from the .NET Core docs: the
/// oracle's C# returned -0 for Max(0f, -0f) (u6-bits run, FindOverlapPoints mismatches).
fn net_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// `Math.Min(float, float)` as the Mono runtime computes it: `a < b ? a : b`. Equal values return the second argument.
fn net_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

/// `Collision.DistFromSeg` (Collision.cs:122), the distance from `p` to the segment `q0`-`q1`. The subtractions are
/// float and are widened to double, as the C# does (`double num = q1.X - q0.X;`); everything after is double. `radius`
/// and `ref float u` are unused by the decompiled body and are not taken. Returns None where the C# throws
/// (`num5 < Epsilon`, a degenerate segment).
fn dist_from_seg(p: [f32; 2], q0: [f32; 2], q1: [f32; 2], eps: f32) -> Option<f64> {
    let num = (q1[0] - q0[0]) as f64;
    let num2 = (q1[1] - q0[1]) as f64;
    let num3 = (q0[0] - p[0]) as f64;
    let num4 = (q0[1] - p[1]) as f64;
    let num5 = (num * num + num2 * num2).sqrt();
    if num5 < eps as f64 {
        return None;
    }
    Some((num * num4 - num3 * num2).abs() / num5)
}

/// `Collision.DistFromSeg` as a shadow export. Returns 1 with the distance, or 2 where the C# throws.
#[no_mangle]
pub extern "C" fn trs_dist_from_seg(
    px: f32,
    py: f32,
    q0x: f32,
    q0y: f32,
    q1x: f32,
    q1y: f32,
    eps: f32,
    out_dist: *mut f64,
) -> i32 {
    if out_dist.is_null() {
        return -1;
    }
    match dist_from_seg([px, py], [q0x, q0y], [q1x, q1y], eps) {
        Some(d) => {
            unsafe {
                *out_dist = d;
            }
            1
        }
        None => {
            unsafe {
                *out_dist = 0.0;
            }
            2
        }
    }
}

/// `Collision.PointOnLine` (Collision.cs:136): `DistFromSeg(...) < Epsilon`. Returns 1 true, 0 false, 2 where it throws.
#[no_mangle]
pub extern "C" fn trs_point_on_line(
    px: f32,
    py: f32,
    a1x: f32,
    a1y: f32,
    a2x: f32,
    a2y: f32,
    eps: f32,
) -> i32 {
    match dist_from_seg([px, py], [a1x, a1y], [a2x, a2y], eps) {
        Some(d) => (d < eps as f64) as i32,
        None => 2,
    }
}

/// `Collision.FindOverlapPoints` (Collision.cs:169). Returns the count (0, 1 or 2) and writes the two values through the
/// out pointers; the count is the semantic result. The values for count 1 is the first; the second is 0 and unused.
#[no_mangle]
pub extern "C" fn trs_find_overlap(
    rp1: f32,
    rp2: f32,
    out_count: *mut i32,
    out_a: *mut f32,
    out_b: *mut f32,
) -> i32 {
    if out_count.is_null() || out_a.is_null() || out_b.is_null() {
        return -1;
    }
    let val = net_min(rp1, rp2);
    let val2 = net_max(rp1, rp2);
    let num = net_max(0.0, val);
    let num2 = net_min(1.0, val2);
    let (count, a, b) = if num > num2 {
        (0, 0.0f32, 0.0f32)
    } else if num != num2 {
        (2, num, num2)
    } else {
        (1, num, 0.0f32)
    };
    unsafe {
        *out_count = count;
        *out_a = a;
        *out_b = b;
    }
    0
}

/// `Player.GetPickaxeDamage` (Player.cs:54636) arithmetic, plus the 128/269/334 walk outcome. The rule-table lookups and
/// the position and world predicates are resolved in C# and arrive as booleans; the walk blocks' only effect on the
/// arithmetic is `num = 0`, passed as `walk_zero`. Integer arithmetic: `/` truncates toward zero, and sums and products
/// wrap, as C# unchecked arithmetic does. Branch order follows the decompile, including G5i, which skips the later
/// else-if branches when type 137 enters its block.
fn pick_chain(
    ty: i32,
    pp: i32,
    gw: bool,
    no_fail: bool,
    dungeon: bool,
    cloud: bool,
    rope: bool,
    infected: bool,
    below: bool,
    underworld: bool,
    outer: bool,
    f137_gate: bool,
    f137_in: bool,
    walk_zero: bool,
) -> i32 {
    let mut num: i32 = 0;
    if no_fail {
        num = 100;
    }
    if !dungeon && ty != 58 && ty != 25 && ty != 117 && ty != 203 {
        if ty == 85 {
            num = if !gw {
                num.wrapping_add(pp)
            } else {
                num.wrapping_add(pp / 4)
            };
        } else if ty != 48 && ty != 232 && !cloud {
            if ty == 226 {
                num = num.wrapping_add(pp / 4);
            } else if ty != 107 && ty != 221 {
                if ty != 108 && ty != 222 {
                    if ty == 111 || ty == 223 {
                        num = num.wrapping_add(pp / 4);
                    } else {
                        num = if ty != 211 {
                            num.wrapping_add(pp)
                        } else {
                            num.wrapping_add(pp / 5)
                        };
                    }
                } else {
                    num = num.wrapping_add(pp / 3);
                }
            } else {
                num = num.wrapping_add(pp / 2);
            }
        } else {
            num = num.wrapping_add(pp.wrapping_mul(2));
        }
    } else {
        num = num.wrapping_add(pp / 2);
    }
    if ty == 211 && pp < 200 {
        num = 0;
    }
    if !infected && (ty == 25 || ty == 203) && pp < 65 {
        num = 0;
    } else if ty == 117 && pp < 65 {
        num = 0;
    } else if ty == 37 && pp < 50 {
        num = 0;
    } else if (ty == 22 || ty == 204) && below && pp < 55 {
        num = 0;
    } else if ty == 56 && pp < 55 {
        num = 0;
    } else if ty == 77 && pp < 65 && underworld {
        num = 0;
    } else if ty == 58 && pp < 65 {
        num = 0;
    } else if (ty == 226 || ty == 237) && pp < 210 {
        num = 0;
    } else if ty == 137 && pp < 210 && f137_gate {
        if f137_in {
            num = 0;
        }
    } else if dungeon && pp < 100 && below {
        if outer {
            num = 0;
        }
    } else if (ty == 107 || ty == 221) && pp < 100 {
        num = 0;
    } else if (ty == 108 || ty == 222) && pp < 110 {
        num = 0;
    } else if (ty == 111 || ty == 223) && pp < 150 {
        num = 0;
    }
    if matches!(ty, 147 | 0 | 40 | 53 | 57 | 59 | 123 | 224 | 397) {
        num = num.wrapping_add(pp);
    }
    if ty == 404 {
        num = num.wrapping_add(5);
    }
    if ty == 165 || rope || ty == 199 {
        num = 100;
    }
    if walk_zero {
        num = 0;
    }
    num
}

/// `Player.GetPickaxeDamage` as a shadow export. Returns the damage before the canKill and doubling gates.
#[no_mangle]
pub extern "C" fn trs_pick_chain(
    ty: i32,
    pp: i32,
    gw: i32,
    no_fail: i32,
    dungeon: i32,
    cloud: i32,
    rope: i32,
    infected: i32,
    below: i32,
    underworld: i32,
    outer: i32,
    f137_gate: i32,
    f137_in: i32,
    walk_zero: i32,
) -> i32 {
    pick_chain(
        ty,
        pp,
        gw != 0,
        no_fail != 0,
        dungeon != 0,
        cloud != 0,
        rope != 0,
        infected != 0,
        below != 0,
        underworld != 0,
        outer != 0,
        f137_gate != 0,
        f137_in != 0,
        walk_zero != 0,
    )
}

/// `PickTile_DetermineDamage` (Player.cs:54561) after GetPickaxeDamage: the `CanKillTile` gate zeroes the damage, then
/// `getGoodWorld` doubles it. Order matches the C#: zero first, then doubling (zero doubled is zero).
fn pick_gate(num: i32, can_kill: bool, gw: bool) -> i32 {
    let mut d = if can_kill { num } else { 0 };
    if gw {
        d = d.wrapping_mul(2);
    }
    d
}

#[no_mangle]
pub extern "C" fn trs_pick_gate(num: i32, can_kill: i32, gw: i32) -> i32 {
    pick_gate(num, can_kill != 0, gw != 0)
}

#[cfg(test)]
mod pick_tests {
    use super::*;

    /// Dirt (type 0) with pickPower 35 and no flags: the chain gives it pp (else-branch) plus pp (trailing list) = 70.
    #[test]
    fn dirt_is_two_pickpowers_per_call() {
        assert_eq!(
            pick_chain(
                0, 35, false, false, false, false, false, false, false, false, false, false, false,
                false
            ),
            70
        );
    }

    /// Grass (type 2) gets one pickPower: it is not in the trailing list.
    #[test]
    fn grass_is_one_pickpower_per_call() {
        assert_eq!(
            pick_chain(
                2, 35, false, false, false, false, false, false, false, false, false, false, false,
                false
            ),
            35
        );
    }

    /// Integer truncation: pp / 4 with pp = 35 is 8, not 8.75. Type 85 in a getGoodWorld world takes pp / 4 and nothing
    /// later zeroes it (226, which also takes pp / 4, is zeroed by G5h when pp < 210).
    #[test]
    fn integer_division_truncates() {
        assert_eq!(
            pick_chain(
                85, 35, true, false, false, false, false, false, false, false, false, false, false,
                false
            ),
            8
        );
    }

    /// Type 108 with pp below 110 is zeroed by G5l, after the G2b-3 third-part damage.
    #[test]
    fn type_108_below_110_is_zeroed() {
        assert_eq!(
            pick_chain(
                108, 100, false, false, false, false, false, false, false, false, false, false,
                false, false
            ),
            0
        );
    }

    /// Type 137 enters its block and skips the later else-ifs: with the frame in range it is zeroed.
    #[test]
    fn type_137_block_skips_later_branches() {
        assert_eq!(
            pick_chain(
                137, 100, false, false, false, false, false, false, false, false, false, true,
                true, false
            ),
            0
        );
    }

    /// Rope tile: G8 sets 100.
    #[test]
    fn rope_is_one_hundred() {
        assert_eq!(
            pick_chain(
                5, 35, false, false, false, false, true, false, false, false, false, false, false,
                false
            ),
            100
        );
    }

    /// The walk zero overrides everything.
    #[test]
    fn walk_zero_zeroes() {
        assert_eq!(
            pick_chain(
                0, 35, false, false, false, false, false, false, false, false, false, false, false,
                true
            ),
            0
        );
    }

    /// The gate: canKill false zeroes; getGoodWorld doubles; wrapping at the top of the range.
    #[test]
    fn gate_zero_then_double_and_wrap() {
        assert_eq!(pick_gate(70, false, true), 0);
        assert_eq!(pick_gate(70, true, true), 140);
        assert_eq!(pick_gate(i32::MAX, true, true), i32::MAX.wrapping_mul(2));
    }
}

#[cfg(test)]
mod unit6_tests {
    use super::*;

    /// A point at distance 1 above the segment (0,0)-(10,0). The segment must be longer than Epsilon: the decompiled
    /// method throws for any segment shorter than Epsilon, not only for zero-length ones (Collision.cs:129).
    #[test]
    fn dist_from_seg_perpendicular() {
        assert_eq!(
            dist_from_seg([5.0, 1.0], [0.0, 0.0], [10.0, 0.0], 2.7182817),
            Some(1.0)
        );
    }

    /// A segment of length 1 (below Epsilon) throws in C#, even though it is not zero-length.
    #[test]
    fn dist_from_seg_short_nonzero_segment_throws() {
        assert_eq!(
            dist_from_seg([0.5, 1.0], [0.0, 0.0], [1.0, 0.0], 2.7182817),
            None
        );
    }

    /// A zero-length segment throws in C#: the port reports the degenerate status.
    #[test]
    fn dist_from_seg_degenerate_is_none() {
        assert_eq!(
            dist_from_seg([0.5, 1.0], [1.0, 1.0], [1.0, 1.0], 2.7182817),
            None
        );
    }

    /// Exactly Epsilon long: not degenerate, because the test is strict (num5 < Epsilon).
    #[test]
    fn dist_from_seg_length_exactly_epsilon_proceeds() {
        let e = 2.7182817f32;
        assert!(dist_from_seg([0.0, 1.0], [0.0, 0.0], [e, 0.0], e).is_some());
    }

    /// Distance exactly Epsilon: PointOnLine is false (strict <), above and below. The segment (0,0)-(10,0) is long
    /// enough not to throw; the computed distance is exactly Epsilon in double.
    #[test]
    fn point_on_line_exact_epsilon_is_false() {
        let e = 2.7182817f32;
        assert_eq!(trs_point_on_line(5.0, e, 0.0, 0.0, 10.0, 0.0, e), 0);
        assert_eq!(trs_point_on_line(5.0, -e, 0.0, 0.0, 10.0, 0.0, e), 0);
    }

    /// Distance zero (point on the segment) is true.
    #[test]
    fn point_on_line_on_segment_is_true() {
        let e = 2.7182817f32;
        assert_eq!(trs_point_on_line(5.0, 0.0, 0.0, 0.0, 10.0, 0.0, e), 1);
    }

    /// Degenerate segment throws in C#: the port reports the status.
    #[test]
    fn point_on_line_degenerate_status() {
        assert_eq!(
            trs_point_on_line(0.5, 0.0, 1.0, 1.0, 1.0, 1.0, 2.7182817),
            2
        );
    }

    /// Touching points give one element; straddling gives two; disjoint gives none.
    #[test]
    fn find_overlap_counts() {
        let mut c = 0i32;
        let mut a = 0f32;
        let mut b = 0f32;
        unsafe { trs_find_overlap(0.5, 0.5, &mut c, &mut a, &mut b) };
        assert_eq!((c, a), (1, 0.5));
        unsafe { trs_find_overlap(0.25, 0.75, &mut c, &mut a, &mut b) };
        assert_eq!((c, a, b), (2, 0.25, 0.75));
        unsafe { trs_find_overlap(-2.0, -1.0, &mut c, &mut a, &mut b) };
        assert_eq!(c, 0);
    }

    /// Mono's Max and Min return the second argument for equal values: Max(0, -0) is -0, and Min(-0, 0) is 0.
    /// Measured against the oracle's C# under Mono, not against the .NET Core documentation.
    #[test]
    fn net_max_and_min_sign_of_zero_under_mono() {
        assert!(net_max(0.0, -0.0).is_sign_negative());
        assert!(net_min(-0.0, 0.0).is_sign_positive());
        assert!(net_min(0.0, -0.0).is_sign_negative());
    }
}

#[cfg(test)]
mod line_collision2_tests {
    use super::*;

    /// The gate true is a collision regardless of the line.
    #[test]
    fn gate_true_is_a_collision() {
        assert_eq!(
            trs_line_collision2(1, 9.0, 9.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0),
            1
        );
    }

    /// The gate false and the line wholly outside the box: the delegated test is false.
    #[test]
    fn gate_false_line_outside_is_not_a_collision() {
        assert_eq!(
            trs_line_collision2(0, 5.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0),
            0
        );
    }

    /// The gate false but the line crosses the box: the delegated test (width 0.0001) finds it.
    #[test]
    fn gate_false_line_through_box_is_a_collision() {
        assert_eq!(
            trs_line_collision2(0, 0.0, -0.5, 1.0, 1.0, -2.0, 0.0, 3.0, 0.0),
            1
        );
    }
}

#[cfg(test)]
mod line_width_tests {
    use super::*;

    fn call(
        obj_p: [f32; 2],
        obj_d: [f32; 2],
        ls: [f32; 2],
        le: [f32; 2],
        lw: f32,
        cp: f32,
    ) -> (bool, f32) {
        line_width_collision(obj_p, obj_d, ls, le, lw, cp)
    }

    /// A horizontal line through the middle of a box collides, and the point is the entry x on the left side.
    #[test]
    fn line_through_box_collides_at_entry() {
        let (r, cp) = call([1.0, -0.5], [1.0, 1.0], [0.0, 0.0], [3.0, 0.0], 0.0, 99.0);
        assert!(r);
        assert!((cp - 1.0).abs() < 1e-5, "entry x should be 1.0, got {cp}");
    }

    /// A line wholly outside on the left side: the AABB test fails and the input point is returned unchanged.
    #[test]
    fn line_outside_left_returns_false_with_input_point() {
        let (r, cp) = call([5.0, 0.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0], 0.0, 7.5);
        assert!(!r);
        assert_eq!(cp, 7.5);
    }

    /// A degenerate segment (a1 == a2) inside the box with lineWidth 0: the corner test needs |Y| < 0, which
    /// never holds, so the decompiled method returns false. Hand-derived from Collision.cs:309-316.
    #[test]
    fn degenerate_zero_width_point_never_collides() {
        // Past the AABB test the decompile sets collisionPoint = num2 (Collision.cs:316-area, `collisionPoint = num2`),
        // which is 0 for a zero-length segment, so the input value is not returned on this path.
        let (r, cp) = call([0.0, 0.0], [2.0, 2.0], [1.0, 1.0], [1.0, 1.0], 0.0, 5.0);
        assert!(!r);
        assert_eq!(cp, 0.0);
    }

    /// A zero-length segment with width 1 inside a 2x2 box returns FALSE. A quirk of the decompiled method, not
    /// of the port: the only detection is corner proximity (|Y| < num = 0.5), and no corner is that close to the
    /// line, so a zero-length segment is never seen against a box larger than its width. Hand-derived.
    #[test]
    fn degenerate_segment_with_width_inside_large_box_is_not_detected() {
        let (r, _) = call([0.0, 0.0], [2.0, 2.0], [1.0, 1.0], [1.0, 1.0], 1.0, 5.0);
        assert!(!r);
    }

    /// Exactly touching along the box edge: the strict AABB test rejects it.
    #[test]
    fn line_touching_box_edge_is_not_a_collision() {
        let (r, cp) = call([1.0, -0.5], [1.0, 1.0], [-1.0, 0.0], [0.0, 0.0], 0.0, 4.0);
        assert!(!r);
        assert_eq!(cp, 4.0);
    }

    /// A large line width widens the box: the same line that misses with width 0 is caught with width 4.
    /// The object sits at y in [1.5, 2.5], clear of the line at y = 0 but inside the widened band |y| < 2.
    #[test]
    fn large_line_width_widens_the_box() {
        let (narrow, _) = call([0.0, 1.5], [1.0, 1.0], [-2.0, 0.0], [3.0, 0.0], 0.0, 9.0);
        let (wide, _) = call([0.0, 1.5], [1.0, 1.0], [-2.0, 0.0], [3.0, 0.0], 4.0, 9.0);
        assert!(!narrow);
        assert!(wide);
    }

    /// The export writes the point through the out pointer and returns the flag.
    #[test]
    fn export_writes_the_point_and_returns_the_flag() {
        let mut cp = 0.0f32;
        let r = unsafe {
            trs_line_width_collision(0.0, -0.5, 1.0, 1.0, 0.0, 0.0, 3.0, 0.0, 0.0, 99.0, &mut cp)
        };
        assert_eq!(r, 1);
        assert!((cp - 0.0).abs() < 1e-5);
    }

    #[test]
    fn export_rejects_null_pointer() {
        let r = unsafe {
            trs_line_width_collision(
                0.0,
                0.0,
                1.0,
                1.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(r, -1);
    }
}

#[cfg(test)]
mod aabb_tests {
    use super::*;

    /// One box entirely left of the other: A is false.
    #[test]
    fn aabb_branch_a_false() {
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.0, 1.0, 1.0, 5.0, 0.0, 1.0, 1.0), 0);
    }

    /// Overlapping in x, separated in y: B is false.
    #[test]
    fn aabb_branch_b_false() {
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.0, 1.0, 1.0, 0.0, 5.0, 1.0, 1.0), 0);
    }

    /// Overlapping on the top and bottom but p1 starts at or after p2 ends in x: C is false.
    #[test]
    fn aabb_branch_c_false() {
        // p1 spans [0,1] in x; p2 is [1,2] in x: p1.x + d1.x == p2.x exactly, so C is strict-false.
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0), 0);
    }

    /// A, B and C hold but D fails: p1's top edge is at or below p2's bottom edge.
    #[test]
    fn aabb_branch_d_false() {
        // p1 spans y in [-1, 0]; p2 spans y in [0, 1]: p1.y + d1.y == p2.y exactly, so D is strict-false.
        assert_eq!(
            trs_aabb_vs_aabb(0.0, -1.0, 1.0, 1.0, -0.5, 0.0, 1.0, 1.0),
            0
        );
    }

    /// All four comparisons hold: a real overlap.
    #[test]
    fn aabb_branch_d_true() {
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0), 1);
    }

    /// A zero-dimension point strictly inside the other box is a collision: all four comparisons hold.
    #[test]
    fn aabb_zero_dimension_point_strictly_inside_collides() {
        // p1 = (0.5, 0.5), zero size; p2 = [0,1]^2: A (0.5 < 1), B (0.5 < 1), C (0.5 > 0), D (0.5 > 0).
        assert_eq!(trs_aabb_vs_aabb(0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0), 1);
    }

    /// A zero-dimension point exactly on the left edge of the other box does not collide: C is strict-false.
    #[test]
    fn aabb_zero_dimension_point_on_edge_does_not_collide() {
        // p1 = (0, 0.5), zero size; p2 = [0,1]^2: C (0 > 0) is false.
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0), 0);
    }

    /// Exactly touching along x: C is false, so not a collision.
    #[test]
    fn aabb_exact_touch_is_not_a_collision() {
        assert_eq!(trs_aabb_vs_aabb(0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0), 0);
    }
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
            assert!(
                (got as f64 - want).abs() < 1e-3,
                "k={k}: got {got}, want {want}"
            );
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
    fn knock(
        vx: f32,
        vy: f32,
        knockback: f32,
        resist: f32,
        hit_dir: i32,
        life_max: i32,
    ) -> (f32, f32) {
        npc_knockback_core(
            vx, vy, knockback, resist, false, 12, life_max, false, false, false, hit_dir, 1,
        )
        .unwrap()
    }

    #[test]
    fn knockback_gate_is_closed_without_knockback_or_resist() {
        assert_eq!(
            npc_knockback_core(0.0, 0.0, 0.0, 1.0, false, 12, 60, false, false, false, 1, 1),
            None
        );
        assert_eq!(
            npc_knockback_core(0.0, 0.0, 3.0, 0.0, false, 12, 60, false, false, false, 1, 1),
            None
        );
        assert_eq!(
            npc_knockback_core(0.0, 0.0, -1.0, 1.0, false, 12, 60, false, false, false, 1, 1),
            None
        );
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
        let r = npc_knockback_core(0.0, 0.0, 3.0, 1.0, true, 12, 60, false, false, false, 1, 1)
            .unwrap();
        assert!((r.0 - 4.2).abs() < 1e-5);
    }

    /// Damage 6 against life 60: normal gives 60, not > 60, so branch 2 (the else). Expert gives
    /// 90 > 60, so branch 1. Starting vel_y of -5 separates them: branch 1 leaves it alone
    /// (-5 is not > -2.25), while branch 2 overwrites it with -2.25.
    #[test]
    fn knockback_expert_moves_the_damage_into_the_other_branch() {
        let normal =
            npc_knockback_core(0.0, -5.0, 3.0, 1.0, false, 6, 60, false, false, false, 1, 1)
                .unwrap();
        let expert =
            npc_knockback_core(0.0, -5.0, 3.0, 1.0, false, 6, 60, true, false, false, 1, 1)
                .unwrap();
        assert_eq!(normal, (3.0, -2.25));
        assert_eq!(expert, (3.0, -5.0));
    }

    #[test]
    fn knockback_no_gravity_halves_the_vertical_term() {
        // Branch 2 (num8 = 60, not > 60): Y = -num3 * 0.5 * resist with no gravity.
        let r =
            npc_knockback_core(0.0, 0.0, 3.0, 1.0, false, 6, 60, false, true, false, 1, 1).unwrap();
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
        let r = npc_knockback_core(
            0.0, 0.0, 3.0, 1.0, false, 12, 60, false, false, false, 1, 185,
        )
        .unwrap();
        assert_eq!(r.1, -3.0 * 1.5 * 0.75);
    }

    /// The unsafe export's contract: a null out-pointer is a failure, not a write.
    #[test]
    fn knockback_export_rejects_null_pointers() {
        let mut y = 0.0f32;
        let status = unsafe {
            trs_npc_knockback(
                0.0,
                0.0,
                3.0,
                1.0,
                0,
                12,
                60,
                0,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                &mut y,
            )
        };
        assert_eq!(status, FAILED);
    }

    #[test]
    fn knockback_export_reports_status_and_values() {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let status = unsafe {
            trs_npc_knockback(0.0, 0.0, 3.0, 1.0, 0, 12, 60, 0, 0, 0, 1, 1, &mut x, &mut y)
        };
        assert_eq!(status, 1);
        assert_eq!((x, y), (3.0, -2.25));
        let status = unsafe {
            trs_npc_knockback(0.0, 0.0, 0.0, 1.0, 0, 12, 60, 0, 0, 0, 1, 1, &mut x, &mut y)
        };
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
