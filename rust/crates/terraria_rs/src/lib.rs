//! What the client and the game share: the snapshot and the input between them (`sim`), the commands of the local player (`player`), and
//! tables and rules of vanilla that the client's windows and drawing ask (items, recipes, prefixes, drops, seeds, collision).
//!
//! The simulation itself is `trs_game`. This crate was its forerunner (written part by part beside the C# game); what nothing used any more was
//! removed on 2026-12-25 (it is in the git history before that day). Only what another crate uses is `pub`; everything else is `pub(crate)`, so the
//! compiler reports what falls out of use. Keep it that way.

pub mod content_sets;
pub(crate) mod ffi_slice;
pub mod item;
pub mod item_record;
pub mod item_sorting;
pub mod chest_store;
pub mod secret_seed;
pub mod secret_seed_tables;
pub mod npc;
pub mod player;
pub mod projectile;
pub mod sim;
pub mod tile_dust;
pub mod tile_grid;
pub mod unified_random;

const FAILED: i32 = i32::MIN;

/// `f`, or [`FAILED`] if it panics.
fn guard<F: FnOnce() -> i32 + std::panic::UnwindSafe>(f: F) -> i32 {
    std::panic::catch_unwind(f).unwrap_or(FAILED)
}
