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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_panic_becomes_a_failure_value() {
        assert_eq!(guard(|| panic!("boom")), FAILED);
    }
}
