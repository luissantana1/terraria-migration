//! Plan 70 8d6c (decisions 73, 75 and 85): the craft command, local command kind 11 (`PLAYER_LOCAL_CMD_CRAFT`), entry 905
//! (`PLAYER_ENTRY_CRAFT`, unit 56). The pristine click is `CraftingRequests.CraftItem(recipe, num)` (Main.cs 43180; the quick
//! craft in `UILinksInitializer.cs` 2228 is not this entry).
//!
//! The verdict ([`craft_verdict`]) reads the sim's own rows, the stations section (the holder [`set_stations`], pushed by
//! `trs_sim_snapshot_push_stations`) and the chest store. A [`CraftVerdict::Craftable`] craft runs natively in
//! `craft_native.rs` (plan 70 8d6c2, decisions 86-88): the ingredients are consumed, the result is granted into the carried
//! row, and the host part of each craft is CALL op 13 (`SLOT_FX_CRAFT_GRANTED`). Every other verdict declines and the managed
//! `CraftItem` runs.
//!
//! The declines (named for plan 70 8d6c):
//! 1. (Former stop, now answered by decision 88: op 13 covers the achievements, the craft text and glow, and `HandleWeirdCrafts`.)
//!    The host effects of `CraftItem_GrantItem` are no longer a decline.
//! 2. The alchemy table saves ingredients with `Main.rand.Next(3)` per unit (`Recipe.GetIngredientCraftingDiscount`). The
//!    native sim has no game RNG, so the craft declines. [`AlchemyRoll`].
//! 3. `CreateResult` runs `Prefix(-1)` for a single item, which draws the RNG for a prefixable type, and `OnCreated`. [`PrefixRoll`].
//! 4. The bank sources are not native: `NearbyChests.GetBanksInRangeOf` (projectiles and tiles), the void bag's bank4 and the open
//!    bank (chest -2..-5). The in-use state of a nearby chest (`IsLockedOrInUse`) is not read either. [`OpenBank`], [`VoidBag`].
//!    The owned counts here leave the banks out, which only moves a verdict toward a decline.
//! 5. The zone conditions (snow, graveyard) need `ZoneSnow` and `ZoneGraveyard`, which the sim's player record does not carry.
//!    A recipe that needs one declines. [`ZoneNotNative`].
//! 6. `CraftViaRequest` (netMode 2 and the multiplayer request path, decision 75) stays managed. [`Multiplayer`].
//!
//! Command layout (fixed here, for plan 70 8d6c; the sender does not exist yet, as for kinds 9 and 10):
//! `ints[0]` the recipe index into the recipe book (`recipe_export::book()`, the order of `Main.recipe`), `ints[1]` the button
//! (0 left, 1 right), `ints[2]` the client facts word [`CraftWord`]: bits 0..8 `Main.stackSplit`, 8..16 `Main.superFastStack`,
//! 16 `Player.Settings.CraftFromNearbyChests`, 17..25 `Main.stackDelay`, 25 `LocalPlayerHasPendingInventoryActions()`, 26
//! `ItemSlot.ShiftInUse`, 27 `quickCraft` (user-approved 2026-12-17: vanilla's `CraftItem(recipe, 1, quickCraft: true)`,
//! UILinksInitializer.cs 2228; the gamepad route `TryQuickCrafting` sets it); bits 28..31 reserved (must be 0; a negative word
//! declines). No input bit, no snapshot field.
//!
//! Output: `DONE` with the new `Main.stackSplit` (`ints[0]`) for a native craft; [`PLAYER_ERR_DECLINED`] for every decline.


/// The reserved bits of the facts word: 28..31 (a negative word has bit 31 set and is caught here too).
const CRAFT_WORD_RESERVED: i32 = !((1 << 28) - 1);

/// The facts word `ints[2]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftWord {
    pub stack_split: i32,
    pub super_fast_stack: i32,
    pub craft_from_nearby: bool,
    pub stack_delay: i32,
    pub pending: bool,
    pub shift_held: bool,
    /// `quickCraft` (bit 27): the result goes through `LocalPlayer.GetItem` and the glow is not set (`CraftingEffects.OnCraft`).
    pub quick_craft: bool,
}

impl CraftWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & CRAFT_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self {
            stack_split: word & 0xFF,
            super_fast_stack: (word >> 8) & 0xFF,
            craft_from_nearby: (word >> 16) & 1 != 0,
            stack_delay: (word >> 17) & 0xFF,
            pending: (word >> 25) & 1 != 0,
            shift_held: (word >> 26) & 1 != 0,
            quick_craft: (word >> 27) & 1 != 0,
        })
    }

    /// The word for these facts (the inverse of [`CraftWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.stack_split & 0xFF)
            | ((self.super_fast_stack & 0xFF) << 8)
            | ((self.craft_from_nearby as i32) << 16)
            | ((self.stack_delay & 0xFF) << 17)
            | ((self.pending as i32) << 25)
            | ((self.shift_held as i32) << 26)
            | ((self.quick_craft as i32) << 27)
    }
}

#[cfg(test)]
mod craft_tests {
    use crate::item::recipe::RecipeBook;
    use crate::sim::snapshot::STATION_TILES;
    use super::*;

    /// The tests build their own book (the shared one needs the registry count the bridge sets).
    fn book() -> &'static RecipeBook {
        static BOOK: std::sync::OnceLock<RecipeBook> = std::sync::OnceLock::new();
        BOOK.get_or_init(|| RecipeBook::build().unwrap())
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = CraftWord { stack_split: 3, super_fast_stack: 2, craft_from_nearby: true, stack_delay: 30, pending: false, shift_held: true, quick_craft: false };
        assert_eq!(CraftWord::decode(w.encode()), Some(w));
        let q = CraftWord { quick_craft: true, ..w };
        assert_eq!(q.encode() & (1 << 27), 1 << 27, "the quick-craft bit is bit 27");
        assert_eq!(CraftWord::decode(q.encode()), Some(q));
        assert_eq!(CraftWord::decode(1 << 27), Some(CraftWord { quick_craft: true, ..CraftWord::default() }));
        assert_eq!(CraftWord::decode(1 << 28), None, "bit 28 is reserved");
        assert_eq!(CraftWord::decode(-1), None, "a negative word is malformed");
        assert_eq!(CraftWord::decode(0), Some(CraftWord::default()));
    }

    #[test]
    fn the_station_tiles_are_the_table_of_the_snapshot() {
        // Every station a plain recipe names is one of the 35 tiles of the stations section (else the bit cannot be set).
        for e in book().entries.iter().filter(|e| e.station >= 0) {
            assert!(STATION_TILES.contains(&e.station), "station {} is not in STATION_TILES", e.station);
        }
    }
}
