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

use super::*;
use crate::chest_store::{with_store, WORLD_CHESTS};
use crate::item::prefix::can_have_prefixes;
use crate::item::recipe::{Lookup, RecipeBook, RecipeEntry, FAKE_ITEM_ID_OFFSET};
use crate::item::stacking::can_stack;
use crate::item::recipe_avail::{collected_enough, owned_for_player, player_meets_environment, recipe_chests, Environment, RecipeChest};
use crate::item::recipe_export;
use crate::item::recipe_table::{RECIPE_ALCHEMY, RECIPE_GROUPS, RECIPE_NEED_GRAVEYARD_BIOME, RECIPE_NEED_SNOW_BIOME};
use crate::sim::snapshot::{StationsSection, STATION_FLAG_HONEY, STATION_FLAG_LAVA, STATION_FLAG_MECHDUSA, STATION_FLAG_WATER, STATION_TILES};
use std::sync::Mutex;

/// `Recipe.CollectItemsToCraftWithFrom` reads the inventory's first 58 slots (`ConsumeItemsFrom(inventory, 58, ...)`).
pub const CRAFT_INV_SLOTS: usize = 58;
/// `Player.NearbyChests` range in pixels (`NearbyChests.GetChestsInRangeOf`, the same as `craft_inputs` on the client).
pub const CRAFT_NEARBY_RANGE: f32 = 600.0;
/// The void bag item type (`Player.useVoidBag`).
const VOID_BAG_TYPE: i32 = 4131;
/// The reserved bits of the facts word: 28..31 (a negative word has bit 31 set and is caught here too).
const CRAFT_WORD_RESERVED: i32 = !((1 << 28) - 1);

/// The stations section as the last tick pushed it (`trs_sim_snapshot_push_stations`). `None` until the first push.
static STATIONS: Mutex<Option<StationsSection>> = Mutex::new(None);

/// Replaces the stations the craft reads (called by the stations push, once per tick).
pub fn set_stations(section: StationsSection) {
    *STATIONS.lock().unwrap_or_else(|e| e.into_inner()) = Some(section);
}

/// The stations the craft reads: the last push, or the section at rest when none has come.
pub fn stations() -> StationsSection {
    STATIONS.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or_else(StationsSection::none)
}

/// `NearbyChests.GetChestsInRangeOf`: the chest centre `(x*16+16, y*16+16)` within [`CRAFT_NEARBY_RANGE`] of the player's
/// top-left pixel corner (the rule of `trs_client::craft_inputs::chest_in_craft_range`).
pub fn chest_in_craft_range(x: i32, y: i32, player_px: [f32; 2]) -> bool {
    let (cx, cy) = ((x * 16 + 16) as f32, (y * 16 + 16) as f32);
    let (dx, dy) = (cx - player_px[0], cy - player_px[1]);
    (dx * dx + dy * dy).sqrt() <= CRAFT_NEARBY_RANGE
}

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

/// The entry arguments (`PLAYER_ENTRY_CRAFT`) of a kind 11 record: the three ints as they are.
pub fn craft_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// One chest the recipes may draw from, as the verdict reads it: the chest index (for the de-duplication), its `(type, stack)`
/// rows (air where the managed item is null), its `maxItems` and whether it is locked or in use. The in-use state is not
/// read natively yet, so the caller passes `false` (a named gap; see the module comment).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearbyChest {
    pub id: u32,
    pub slots: Vec<(i32, i32)>,
    pub max_items: usize,
    pub locked_or_in_use: bool,
}

/// The carried item (`Main.mouseItem`, row 59) as the verdict reads it. `may_prefix` is `Item.CanHavePrefixes()` of the instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarriedFact {
    pub type_: i32,
    pub stack: i32,
    pub prefix: u8,
    pub max_stack: i32,
    pub may_prefix: bool,
}

/// What the verdict reads (all from the sim's own rows, the stations section and the chest store).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftFacts {
    /// `Main.mouseItem` (row 59).
    pub carried: CarriedFact,
    /// `ints[0]`: the recipe index (`Main.recipe` order).
    pub recipe: i32,
    /// `ints[1]`: 0 left, 1 right.
    pub button: i32,
    /// `Main.netMode`.
    pub net_mode: i32,
    pub word: CraftWord,
    /// The inventory's rows 0..58 as `(type, stack)`.
    pub inventory: Vec<(i32, i32)>,
    /// `Player.chest < -1`: a bank or the void vault is open (its rows are not native).
    pub open_bank: bool,
    /// `Player.GetCurrentContainer()` when a world chest is open (`Player.chest >= 0`).
    pub current: Option<NearbyChest>,
    /// The chests within range (`NearbyChests.GetChestsInRangeOf`), in chest-index order.
    pub nearby: Vec<NearbyChest>,
    /// `Player.whoAmI`: the stations section must belong to this owner.
    pub who_am_i: i32,
    pub stations: StationsSection,
    /// `Player.unlockedBiomeTorches`.
    pub unlocked_biome_torches: bool,
    /// `Player.alchemyTable`.
    pub alchemy_table: bool,
}

/// The verdict for one craft click. Every variant declines in this subset (the entry writes nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftVerdict {
    /// The recipe index is out of the book, the button is not 0 or 1, or the inventory is not 58 rows of pairs.
    Malformed,
    /// `Main.netMode != 0`: the multiplayer request path is managed (decision 75).
    Multiplayer,
    /// Pending inventory actions: `RightClick`-style early return, left to the managed body.
    Pending,
    /// `quickCraft` (bit 27): `CraftItem_GrantItem` then moves the result out of the carried item with `LocalPlayer.GetItem`
    /// (Main.cs 43514-43523), which is not native, so the managed `CraftItem(recipe, 1, quickCraft: true)` runs.
    QuickCraft,
    /// A bank or the void vault is open (`Player.chest < -1`): its rows are not native.
    OpenBank,
    /// The void bag is in the inventory: bank4 is a source that is not native.
    VoidBag,
    /// The stations section is not the local owner's (or none was pushed).
    StationsOther,
    /// A zone condition (snow, graveyard) that the sim cannot read.
    ZoneNotNative,
    /// A station, water, honey, lava, torch gods or Mechdusa condition is not met (`PlayerMeetsEnvironmentConditions`).
    NoStation,
    /// The owned counts (inventory and the chests in range) do not reach the ingredients (`CollectedEnoughItemsToCraft`).
    NotAvailable,
    /// The alchemy table would save ingredients with `Main.rand` (`GetIngredientCraftingDiscount`).
    AlchemyRoll,
    /// `CreateResult` rolls a prefix (`Prefix(-1)`, a single prefixable item).
    PrefixRoll,
    /// The carried item cannot take the result (`CraftItem_GrantItem`'s `CanStack` assert, or the stack would pass the max, or
    /// the carried item may have a prefix): declined, the managed body decides.
    CarriedFull,
    /// Two ingredient keys share an item (a group and one of its members, or two groups): vanilla's owned-count subtraction
    /// is per key and would differ from the rows, so the craft declines (`keys_overlap`).
    SharedIngredients,
    /// `Item.OnCreated` changes the created item (type 5437 becomes 5358): declined.
    OnCreatedHook,
    /// Every check passed: the craft runs natively (`craft_native`), the host part is CALL op 13.
    Craftable,
}

/// `Item.OnCreated`'s one vanilla rule (type 5437 is replaced by `SetDefaults(5358)`).
pub fn on_created_hook(item_type: i32) -> bool {
    item_type == 5437
}

/// Whether two lookup keys can match the same item type (a type and a group that contains it, or two groups that share a
/// member). Identical keys and disjoint keys do not overlap, and vanilla's per-key subtraction is then exact.
pub fn keys_overlap(lookups: &[Lookup], groups: &[crate::item::recipe_table::RecipeGroupDef]) -> bool {
    let members = |key: i32| -> Option<Vec<i32>> {
        if key >= FAKE_ITEM_ID_OFFSET {
            groups.get((key - FAKE_ITEM_ID_OFFSET) as usize).map(|g| g.items.to_vec())
        } else {
            None
        }
    };
    for (i, a) in lookups.iter().enumerate() {
        for b in &lookups[i + 1..] {
            if a.key == b.key {
                continue;
            }
            let (ma, mb) = (members(a.key), members(b.key));
            let overlap = match (ma, mb) {
                (None, None) => false,
                (Some(m), None) => m.contains(&b.key),
                (None, Some(m)) => m.contains(&a.key),
                (Some(x), Some(y)) => x.iter().any(|t| y.contains(t)),
            };
            if overlap {
                return true;
            }
        }
    }
    false
}

fn rc(c: &NearbyChest) -> RecipeChest<'_> {
    RecipeChest { id: c.id, locked_or_in_use: c.locked_or_in_use, slots: &c.slots, max_items: c.max_items }
}

/// The craft verdict, in the order of the pristine checks (the click gate, `UpdateRecipeList`, `CraftItem`, `CreateResult`).
pub fn craft_verdict(f: &CraftFacts, book: &RecipeBook) -> CraftVerdict {
    if f.recipe < 0 || f.recipe as usize >= book.entries.len() || !(0..=1).contains(&f.button) || f.inventory.len() < CRAFT_INV_SLOTS {
        return CraftVerdict::Malformed;
    }
    if f.net_mode != 0 {
        return CraftVerdict::Multiplayer;
    }
    if f.word.pending {
        return CraftVerdict::Pending;
    }
    if f.word.quick_craft {
        return CraftVerdict::QuickCraft;
    }
    if f.open_bank {
        return CraftVerdict::OpenBank;
    }
    if f.inventory.iter().take(CRAFT_INV_SLOTS).any(|&(t, s)| t == VOID_BAG_TYPE && s > 0) {
        return CraftVerdict::VoidBag;
    }
    if f.stations.owner as i32 != f.who_am_i {
        return CraftVerdict::StationsOther;
    }
    let entry: &RecipeEntry = &book.entries[f.recipe as usize];
    if entry.has_flag(RECIPE_NEED_SNOW_BIOME | RECIPE_NEED_GRAVEYARD_BIOME) {
        return CraftVerdict::ZoneNotNative;
    }
    let env: Environment = craft_environment(&f.stations, f.unlocked_biome_torches);
    if !player_meets_environment(entry, &env, None) {
        return CraftVerdict::NoStation;
    }
    let current = f.current.as_ref().map(rc);
    let nearby: Vec<RecipeChest> = f.nearby.iter().map(rc).collect();
    let list = recipe_chests(current, None, f.word.craft_from_nearby, &[], &nearby);
    let Ok(owned) = owned_for_player(&f.inventory, &list, RECIPE_GROUPS) else {
        return CraftVerdict::Malformed;
    };
    let lookups = &book.lookups[f.recipe as usize];
    if !collected_enough(lookups, &owned) {
        return CraftVerdict::NotAvailable;
    }
    if keys_overlap(lookups, RECIPE_GROUPS) {
        return CraftVerdict::SharedIngredients;
    }
    let (result_type, result_stack) = entry.result;
    if on_created_hook(result_type) {
        return CraftVerdict::OnCreatedHook;
    }
    if f.carried.type_ != 0 {
        let c = f.carried;
        if c.may_prefix || !can_stack(c.type_, c.prefix, result_type, 0) || c.stack + result_stack > c.max_stack {
            return CraftVerdict::CarriedFull;
        }
    }
    if entry.has_flag(RECIPE_ALCHEMY) && f.alchemy_table {
        return CraftVerdict::AlchemyRoll;
    }
    if result_stack <= 1 && (can_have_prefixes(result_type, false, false) || can_have_prefixes(result_type, true, false)) {
        return CraftVerdict::PrefixRoll;
    }
    CraftVerdict::Craftable
}

/// `Recipe.PlayerMeetsEnvironmentConditions`'s inputs from the stations section (the mirror of `trs_client::craft_inputs`).
/// The zone flags are false: a recipe that needs one is declined before this is read ([`CraftVerdict::ZoneNotNative`]).
pub fn craft_environment(st: &StationsSection, unlocked_biome_torches: bool) -> Environment {
    Environment {
        adj_tiles: STATION_TILES.iter().copied().filter(|&t| st.adj_tile(t)).collect(),
        adj_water_source: st.flags & STATION_FLAG_WATER != 0,
        adj_honey: st.flags & STATION_FLAG_HONEY != 0,
        adj_lava: st.flags & STATION_FLAG_LAVA != 0,
        zone_snow: false,
        zone_graveyard: false,
        unlocked_biome_torches,
        mechdusa_seed: st.flags & STATION_FLAG_MECHDUSA != 0,
    }
}

/// The open world chest as a [`NearbyChest`] (air where the managed item is null); `None` when the index has no chest.
pub(super) fn chest_snapshot(index: i32, locked_or_in_use: bool) -> Option<NearbyChest> {
    with_store(|s| {
        let c = s.get(index).ok()?;
        Some(NearbyChest { id: index as u32, slots: chest_pairs(c), max_items: c.items.len(), locked_or_in_use })
    })
}

fn chest_pairs(c: &crate::chest_store::ChestRec) -> Vec<(i32, i32)> {
    c.items
        .iter()
        .enumerate()
        .map(|(i, it)| if c.present.get(i).copied().unwrap_or(0) != 0 { (it.type_, it.stack) } else { (0, 0) })
        .collect()
}

/// The chests within range of `player_px`, in chest-index order (the caller applies the craft-from-nearby setting).
pub(super) fn nearby_chests(player_px: [f32; 2]) -> Vec<NearbyChest> {
    with_store(|s| {
        let mut out = Vec::new();
        for i in 0..WORLD_CHESTS as i32 {
            if let Ok(c) = s.get(i) {
                if chest_in_craft_range(c.x, c.y, player_px) {
                    out.push(NearbyChest { id: i as u32, slots: chest_pairs(c), max_items: c.items.len(), locked_or_in_use: false });
                }
            }
        }
        out
    })
}

/// The entry (`PLAYER_ENTRY_CRAFT`): decodes the arguments, reads the sim's rows, the stations and the chests, and runs the
/// verdict. In this subset every verdict declines, so nothing is written and the managed `CraftItem` runs.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let recipe = a.int()?;
    let button = a.int()?;
    let word = CraftWord::decode(a.int()?).ok_or(PLAYER_ERR_DECLINED)?;
    let book = recipe_export::book().map_err(|_| PLAYER_ERR_TABLE)?;
    let facts = facts_for(state, ctx, recipe, button, word)?;
    match craft_verdict(&facts, book) {
        CraftVerdict::Craftable => super::craft_native::begin(state, ctx, &facts),
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The chests a click may draw from, in `Recipe._recipeChests` order: the open chest, then the nearby chests when the setting is
/// on (the same list the verdict counts; the void bag and the banks are not native).
pub(super) fn chest_ids_of(f: &CraftFacts) -> Vec<u32> {
    let mut ids: Vec<u32> = f.current.iter().map(|c| c.id).collect();
    if f.word.craft_from_nearby {
        ids.extend(f.nearby.iter().map(|c| c.id));
    }
    ids
}

/// The facts of one click: the inventory's 58 rows, the carried row, the open and nearby chests, the stations and the
/// player's flags. Reads only; the verdict and the native craft both use it. A missing row declines.
pub(super) fn facts_for(state: &PlayerState, ctx: &PlayerContext, recipe: i32, button: i32, word: CraftWord) -> Result<CraftFacts, i32> {
    let mut inventory = Vec::with_capacity(CRAFT_INV_SLOTS);
    for row in 0..CRAFT_INV_SLOTS as i32 {
        let rec = ctx.item_record(row).ok_or(PLAYER_ERR_DECLINED)?;
        inventory.push((rec.type_, rec.stack));
    }
    let carried_rec = ctx.item_record(PLAYER_ITEM_ROW_LOOSE_0).ok_or(PLAYER_ERR_DECLINED)?;
    let carried = CarriedFact {
        type_: carried_rec.type_,
        stack: carried_rec.stack,
        prefix: carried_rec.prefix,
        max_stack: carried_rec.max_stack,
        may_prefix: can_have_prefixes(carried_rec.type_, carried_rec.accessory != 0, carried_rec.vanity != 0),
    };
    let chest = state.record.chest;
    Ok(CraftFacts {
        recipe,
        button,
        net_mode: state.input.local_net_mode(),
        word,
        inventory,
        carried,
        open_bank: chest < -1,
        current: if chest >= 0 { chest_snapshot(chest, false) } else { None },
        nearby: nearby_chests([state.record.position_x, state.record.position_y]),
        who_am_i: state.record.who_am_i,
        stations: stations(),
        unlocked_biome_torches: state.record.unlocked_biome_torches != 0,
        alchemy_table: state.record.alchemy_table != 0,
    })
}

#[cfg(test)]
mod craft_tests {
    use super::*;
    use crate::item::recipe_table::{
        RECIPE_ALCHEMY as ALCH, RECIPE_NEED_HONEY, RECIPE_NEED_LAVA, RECIPE_NEED_MECHDUSA, RECIPE_NEED_TORCH_GODS_FAVOR as TORCH,
        RECIPE_NEED_WATER,
    };

    /// The tests build their own book (the shared one needs the registry count the bridge sets).
    fn book() -> &'static RecipeBook {
        static BOOK: std::sync::OnceLock<RecipeBook> = std::sync::OnceLock::new();
        BOOK.get_or_init(|| RecipeBook::build().unwrap())
    }

    /// A recipe with plain ingredients, no groups, no environment flag except its station, and no zone condition.
    fn plain(e: &RecipeEntry) -> bool {
        let env_flags = RECIPE_NEED_WATER | RECIPE_NEED_HONEY | RECIPE_NEED_LAVA | RECIPE_NEED_SNOW_BIOME | RECIPE_NEED_GRAVEYARD_BIOME;
        e.result.0 > 0
            && !e.ingredients.is_empty()
            && e.groups.is_empty()
            && e.ingredients.iter().all(|&(t, s)| t > 0 && s > 0)
            && e.flags & (env_flags | RECIPE_NEED_MECHDUSA | TORCH) == 0
    }

    fn find(pred: impl Fn(&RecipeEntry) -> bool) -> usize {
        book().entries.iter().position(pred).expect("the recipe book has a recipe of this shape")
    }

    /// The stations section for `e`'s station (owner 0), or the section at rest when it needs none.
    fn stations_for(e: &RecipeEntry) -> StationsSection {
        let tiles = match STATION_TILES.iter().position(|&t| t == e.station) {
            Some(k) if e.station >= 0 => 1u64 << k,
            _ => 0,
        };
        StationsSection { owner: 0, flags: 0, tiles }
    }

    /// The inventory that holds exactly `e`'s ingredients, one row each.
    fn inventory_for(e: &RecipeEntry) -> Vec<(i32, i32)> {
        let mut inv = vec![(0, 0); CRAFT_INV_SLOTS];
        for (k, &(t, s)) in e.ingredients.iter().enumerate() {
            inv[k] = (t, s);
        }
        inv
    }

    fn facts(recipe: usize, e: &RecipeEntry) -> CraftFacts {
        CraftFacts {
            recipe: recipe as i32,
            button: 1,
            net_mode: 0,
            word: CraftWord::default(),
            inventory: inventory_for(e),
            carried: CarriedFact::default(),
            open_bank: false,
            current: None,
            nearby: Vec::new(),
            who_am_i: 0,
            stations: stations_for(e),
            unlocked_biome_torches: false,
            alchemy_table: false,
        }
    }

    #[test]
    fn the_craft_command_is_kind_11_and_entry_905() {
        assert_eq!(PLAYER_LOCAL_CMD_CRAFT, 11);
        assert_eq!(PLAYER_ENTRY_CRAFT, 905);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_CRAFT));
        assert!(player_admitted(PLAYER_ENTRY_CRAFT));
        assert!(player_admitted(PLAYER_ENTRY_REFORGE), "906 is the reforge (kind 12, plan 70 8d6d)");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "921 is not wired (907 to 916: kinds 13 to 22; 920 is kind 26)");
        assert_eq!(player_item_rows(PLAYER_ENTRY_CRAFT), PLAYER_ITEM_ROWS_ABI33);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_CRAFT, reserved: 0, ints: [7, 1, 0x1234] };
        let a = craft_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [7, 1, 0x1234]);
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
    fn a_bad_index_or_button_is_malformed() {
        let r = find(plain);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.recipe = book().entries.len() as i32;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Malformed);
        f.recipe = -1;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Malformed);
        let mut g = facts(r, e);
        g.button = 2;
        assert_eq!(craft_verdict(&g, book()), CraftVerdict::Malformed);
    }

    #[test]
    fn multiplayer_and_pending_decline_before_anything_is_read() {
        let r = find(plain);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.net_mode = 1;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Multiplayer);
        let mut g = facts(r, e);
        g.word.pending = true;
        assert_eq!(craft_verdict(&g, book()), CraftVerdict::Pending);
    }

    #[test]
    fn a_quick_craft_declines_to_the_managed_path() {
        let r = find(plain);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.word.quick_craft = true;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::QuickCraft);
    }

    #[test]
    fn a_missing_ingredient_is_not_available() {
        let r = find(|e| plain(e) && e.station < 0);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.inventory = vec![(0, 0); CRAFT_INV_SLOTS];
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::NotAvailable);
    }

    #[test]
    fn a_nearby_chest_supplies_the_ingredients_only_when_craft_from_nearby_is_set() {
        let r = find(|e| plain(e) && e.station < 0 && !can_have_prefixes(e.result.0, false, false));
        let e = &book().entries[r];
        let chest = NearbyChest { id: 9, slots: inventory_for(e), max_items: CRAFT_INV_SLOTS, locked_or_in_use: false };
        let mut f = facts(r, e);
        f.inventory = vec![(0, 0); CRAFT_INV_SLOTS];
        f.nearby = vec![chest.clone()];
        f.word.craft_from_nearby = false;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::NotAvailable, "the setting is off: the chest is not a source");
        f.word.craft_from_nearby = true;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Craftable, "the chest counts, and the craft needs the host effects");
        let mut locked = chest;
        locked.locked_or_in_use = true;
        f.nearby = vec![locked];
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::NotAvailable, "a locked or in-use chest is not a source");
    }

    #[test]
    fn the_range_is_six_hundred_pixels_from_the_chest_centre() {
        // Chest 37 has its centre at x = 608; a player at x = 8 is exactly 600 away.
        assert!(chest_in_craft_range(37, 0, [8.0, 16.0]));
        assert!(!chest_in_craft_range(37, 0, [7.0, 16.0]));
    }

    #[test]
    fn a_station_is_checked_before_the_ingredients() {
        let r = find(|e| plain(e) && e.station >= 0);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.stations = StationsSection::none();
        f.who_am_i = 0;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::StationsOther, "no owner pushed: the section is not the local player's");
        f.stations = StationsSection { owner: 0, flags: 0, tiles: 0 };
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::NoStation, "the owner is right but the station is not next to the player");
        f.stations = stations_for(e);
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Craftable);
    }

    #[test]
    fn another_owners_stations_decline() {
        let r = find(|e| plain(e) && e.station < 0);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.who_am_i = 1;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::StationsOther);
    }

    #[test]
    fn a_zone_or_an_open_bank_or_a_void_bag_declines() {
        let snow = find(|e| e.has_flag(RECIPE_NEED_SNOW_BIOME));
        let se = &book().entries[snow];
        assert_eq!(craft_verdict(&facts(snow, se), book()), CraftVerdict::ZoneNotNative);
        let r = find(|e| plain(e) && e.station < 0);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.open_bank = true;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::OpenBank);
        let mut g = facts(r, e);
        g.inventory[0] = (VOID_BAG_TYPE, 1);
        assert_eq!(craft_verdict(&g, book()), CraftVerdict::VoidBag);
    }

    #[test]
    fn an_alchemy_table_draws_the_rng() {
        let r = find(|e| plain(e) && e.has_flag(ALCH) && e.station >= 0);
        let e = &book().entries[r];
        let mut f = facts(r, e);
        f.alchemy_table = false;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Craftable);
        f.alchemy_table = true;
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::AlchemyRoll);
    }

    #[test]
    fn a_single_prefixable_result_needs_the_prefix_roll() {
        let r = find(|e| plain(e) && e.result.1 <= 1 && !e.has_flag(ALCH) && can_have_prefixes(e.result.0, false, false));
        let e = &book().entries[r];
        let f = facts(r, e);
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::PrefixRoll);
    }

    #[test]
    fn a_carried_item_that_cannot_take_the_result_declines() {
        let r = find(|e| plain(e) && e.station < 0 && !can_have_prefixes(e.result.0, false, false));
        let e = &book().entries[r];
        let mut f = facts(r, e);
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::Craftable, "air takes the result");
        f.carried = CarriedFact { type_: 9, stack: 1, prefix: 0, max_stack: 99, may_prefix: false };
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::CarriedFull, "another type does not stack");
        let (rt, rs) = e.result;
        f.carried = CarriedFact { type_: rt, stack: 99 - rs + 1, prefix: 0, max_stack: 99, may_prefix: false };
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::CarriedFull, "the stack would pass the max");
        f.carried = CarriedFact { type_: rt, stack: 1, prefix: 0, max_stack: 99, may_prefix: true };
        assert_eq!(craft_verdict(&f, book()), CraftVerdict::CarriedFull, "a carried item that may have a prefix declines");
    }

    #[test]
    fn the_on_created_hook_is_the_one_vanilla_rule() {
        assert!(on_created_hook(5437));
        assert!(!on_created_hook(5358));
    }

    #[test]
    fn the_station_tiles_are_the_table_of_the_snapshot() {
        // Every station a plain recipe names is one of the 35 tiles of the stations section (else the bit cannot be set).
        for e in book().entries.iter().filter(|e| e.station >= 0) {
            assert!(STATION_TILES.contains(&e.station), "station {} is not in STATION_TILES", e.station);
        }
    }
}
