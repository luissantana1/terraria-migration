//! The GameInput port (plan 71, step 9): vanilla's `Terraria.GameInput` (`PlayerInput`, `TriggersSet`, `TriggersPack`,
//! `KeyConfiguration`, the profiles and presets, the cursor and gamepad rules), ported as the binding and action layer.
//! SDL only supplies raw events (PLATFORM_ARCHITECTURE.md section 5); no SDL type is used here, and no SDL type leaves
//! `trs_platform`.
//!
//! **Pure Rust, no dependency.** Everything here is a function over plain data (raw keyboard, mouse and gamepad states
//! as caller structs). The only file I/O will be the two settings files (`config.json`, `input profiles.json`), read and
//! written with a hand-written JSON reader (decision D12).
//!
//! Modules so far:
//! - `replay`: the scripted raw-input format (`tools/input-check/*.tsv`, read by the vanilla `InputProbe`) and the
//!   per-tick dump line that the probe and this harness both print, compared by `tools/input-check.py` (plan 71, T1).
//!
//! Mod-ready rule 1: no key or button count is assumed outside the generated name tables (9a2).

pub mod replay;
