//! Plan 72, 10a.6 item 3: the crafting window's gate and inputs that the client can build from the snapshot.
//!
//! - [`try_allowing_to_craft`]: `Main.TryAllowingToCraftRecipe` (pristine Main.cs 43216-43249), the managed gate of the craft click
//!   (`allowed_to_craft` in `trs_ui::crafting::CraftGate`, Main.cs 43180 and 43213). It reads the carried item (`mouseItem`, the
//!   snapshot's row 12), the fake cursor item (a client static, `FakeCursorItem`: air until the cursor code is wired), and the
//!   personal-inventory fit (`ItemSpace(mouseItem).CanTakeItemToPersonalInventory` and `GetItem`), which is the caller's (owed:
//!   `ItemSpace` is not ported; see [`PersonalFit`]).
//! - [`craft_owned_and_available`]: the recipe book's owned counts and the available recipes from the owner's inventory and the
//!   containers the host sent in the nearby chests block (plan 72, 10a.6 A2: `HostLink::nearby`, in vanilla's order), the
//!   environment from the stations section (`craft_inputs`).
//!
//! Plan 72, 10a.6 item 4: [`CraftFacts`] (the book, the strings, the nearby containers, the stations and the zones of the frame) and
//! [`recipe_frame`] (the owned counts, the available list and the environment of the frame). The inventory layer draws the pip view
//! and the crafting window from them (`inventory_layer`). `focusRecipe` is `PipsState::focus` (decision 73).

use std::collections::HashMap;

use terraria_rs::item::prefix::can_have_prefixes;
use terraria_rs::item::recipe::RecipeBook;
use terraria_rs::item::recipe_avail::{Environment, RecipeChest};
use terraria_rs::item::stacking::can_stack;
use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::StationsSection;
use trs_lang::map_legend::{station_text, MapLegend};

use crate::craft_inputs::{craft_available, craft_environment, craft_owned};
use crate::host_link::NearbyChest;
use crate::item_inputs::SlotInput;

/// The crafting frame's facts: the book (built once), `Lang.inter` (English), the nearby containers (the last block the host sent),
/// the stations section and the owner's zones `(snow, graveyard, unlocked biome torches)`.
pub struct CraftFacts<'a> {
    pub book: &'a RecipeBook,
    pub inter: &'a [String],
    pub nearby: &'a [NearbyChest],
    pub stations: &'a StationsSection,
    pub zones: (bool, bool, bool),
    /// `WorldGen.crimson` (the world's evil; the altar's legend name, `Recipe.GetRequiredTileStyle`).
    pub crimson: bool,
    /// `guideItem`: its type (0: there is none) and its name.
    pub guide: (i32, &'a str),
}

/// `Lang.GetMapObjectName` of a crafting station that stands in the world; `style` is its `GetTileBaseOption`.
pub fn station_name(tile: i32, style: i32) -> String {
    let own = terraria_rs::item::modded::tile(tile).map(|t| t.title);
    own.or_else(|| trs_lang::map_legend::built_in()?.name(tile, style).map(str::to_string)).unwrap_or_else(|| station_text(None, tile, false))
}

/// `Main.GetRecipeRequirementsText(recipe, explicitNone)` (Main.cs 43098-43125): `Lang.inter[22]`, a space, then the requirements
/// joined by `", "` in vanilla's order (the station first, then water, honey, lava, snow, graveyard, the torch god's favour), or
/// `Lang.inter[23]` (none) when `explicitNone` and nothing is required. The station is `Recipe.GetRequiredTileName` (the map legend
/// name, `trs_lang::map_legend`; [`trs_lang::map_legend::STATION_PLACEHOLDER`] when the generated table is absent).
pub fn recipe_requirements_text(inter: &[String], entry: &terraria_rs::item::recipe::RecipeEntry, explicit_none: bool, legend: Option<&MapLegend>, crimson: bool) -> String {
    use terraria_rs::item::recipe_table::{RECIPE_NEED_GRAVEYARD_BIOME, RECIPE_NEED_HONEY, RECIPE_NEED_LAVA, RECIPE_NEED_SHIMMER, RECIPE_NEED_SNOW_BIOME, RECIPE_NEED_TORCH_GODS_FAVOR, RECIPE_NEED_WATER};
    // (flag, Lang.inter index) in vanilla's order: water 53, honey 58, lava 56, snow 123, graveyard 124, torch god's favour 125.
    let order = [
        (RECIPE_NEED_WATER, 53usize),
        (RECIPE_NEED_HONEY, 58),
        (RECIPE_NEED_LAVA, 56),
        (RECIPE_NEED_SNOW_BIOME, 123),
        (RECIPE_NEED_GRAVEYARD_BIOME, 124),
        (RECIPE_NEED_TORCH_GODS_FAVOR, 125),
    ];
    let mut parts: Vec<String> = Vec::new();
    if entry.station >= 0 {
        parts.push(terraria_rs::item::modded::tile(entry.station).map_or_else(|| station_text(legend, entry.station, crimson), |t| t.title));
    }
    parts.extend(order.iter().filter(|(f, _)| entry.flags & f != 0).map(|(_, i)| inter[*i].clone()));
    // Of mods only; vanilla has no word for it here.
    if entry.flags & RECIPE_NEED_SHIMMER != 0 {
        parts.push("Shimmer".into());
    }
    if explicit_none && parts.is_empty() {
        parts.push(inter[23].clone());
    }
    format!("{} {}", inter[22], parts.join(", "))
}

/// `GetReasonForRecipeNotAvailable`: `Lang.inter[22]` and what is missing around the player; empty when it is materials.
pub fn missing_text(inter: &[String], missing: &[terraria_rs::item::recipe_avail::Missing], legend: Option<&MapLegend>, crimson: bool) -> String {
    use terraria_rs::item::recipe_avail::Missing;
    let word = |i: usize| inter.get(i).cloned().unwrap_or_default();
    let names: Vec<String> = missing
        .iter()
        .map(|m| match m {
            Missing::Tile(t) => terraria_rs::item::modded::tile(*t).map_or_else(|| station_text(legend, *t, crimson), |t| t.title),
            Missing::Water => word(53),
            Missing::Honey => word(58),
            Missing::Lava => word(56),
            Missing::Shimmer => "Shimmer".into(),
            Missing::SnowBiome => word(123),
            Missing::GraveyardBiome => word(124),
            Missing::TorchGodsFavor => word(125),
        })
        .collect();
    if names.is_empty() {
        return String::new();
    }
    format!("{} {}", word(22), names.join(", "))
}

/// The recipe state of one frame: the owned counts, the available recipes (book indices, in book order) and the environment.
pub struct RecipeFrame {
    pub owned: HashMap<i32, i32>,
    pub available: Vec<usize>,
    pub env: Environment,
}

/// `Recipe.UpdateRecipeList` for the frame: the owner's items (the first slots of `inventory`), then the nearby containers, then the
/// environment. With an item in the Guide's slot the list is what uses that item, whatever the player has. `Err` is the first container row the counts refuse (`craft_owned_and_available`).
pub fn recipe_frame(cf: &CraftFacts, inventory: &[SlotInput]) -> Result<RecipeFrame, usize> {
    let (owned, mut available) = craft_owned_and_available(cf.book, inventory, cf.nearby, cf.stations, cf.zones)?;
    if cf.guide.0 > 0 {
        available = cf.book.that_use(cf.guide.0);
    }
    let env = craft_environment(cf.stations, cf.zones.0, cf.zones.1, cf.zones.2);
    Ok(RecipeFrame { owned, available, env })
}

/// `Item.IsAir` (Item.cs 386): `type` not positive, or the stack not positive.
pub fn is_air(i: &ItemRecord) -> bool {
    i.type_ <= 0 || i.stack <= 0
}

/// The result of the gate: `allowed` is the return value, `moved` the out parameter `movedAnItemToAllowCrafting`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllowOut {
    pub allowed: bool,
    pub moved: bool,
}

/// The personal-inventory fit of the carried item (`LocalPlayer.ItemSpace(mouseItem).CanTakeItemToPersonalInventory` and
/// `LocalPlayer.GetItem(mouseItem, ...)`): a caller value. `can_take` is the space check; `take` returns the carried item that is
/// left after the inventory took what it could (air when all of it went in). Until `ItemSpace` is ported, the client passes
/// [`PersonalFit::none`], which never fits (the gate then answers on the carried item only).
pub struct PersonalFit<'a> {
    pub can_take: bool,
    /// `GetItem`: the caller's move (it changes the player's inventory and returns what is left of the carried item).
    pub take: Option<&'a mut dyn FnMut(&ItemRecord) -> ItemRecord>,
}

impl<'a> PersonalFit<'a> {
    /// No personal inventory fit (owed `ItemSpace`): the gate never moves an item.
    pub fn none() -> PersonalFit<'a> {
        PersonalFit { can_take: false, take: None }
    }
}

/// `TryAllowingToCraftRecipe(currentRecipe, tryFittingItemInInventoryToAllowCrafting, out movedAnItemToAllowCrafting)` (Main.cs
/// 43216-43249). `mouse` is `Main.mouseItem`, `fake` is `FakeCursorItem.Item` (air when none), `create` is the recipe's created item,
/// `try_fitting` the flag (the click passes `usingGamepad`, the update passes false).
pub fn try_allowing_to_craft(mouse: &ItemRecord, fake: &ItemRecord, create: &ItemRecord, try_fitting: bool, fit: &mut PersonalFit) -> AllowOut {
    let mut moved = false;
    let mut item = *mouse;
    let mut flag = false;
    if !is_air(fake) {
        item = *fake;
        flag = true;
    }
    if is_air(&item) {
        return AllowOut { allowed: true, moved };
    }
    if !can_have_prefixes(item.type_, item.accessory != 0, item.vanity != 0) && can_stack(item.type_, item.prefix, create.type_, create.prefix) && item.stack + create.stack <= item.max_stack {
        return AllowOut { allowed: true, moved };
    }
    if let (true, false, Some(take)) = (try_fitting, flag, fit.take.as_mut()) {
        if !fit.can_take {
            return AllowOut { allowed: false, moved };
        }
        // `GetItem` moves what the inventory takes; the carried item becomes what is left.
        let left = take(mouse);
        if is_air(&left) {
            return AllowOut { allowed: true, moved: true };
        }
        // Vanilla re-reads `mouseItem` after the move (the checks below use the new value).
        let after = left;
        if !can_have_prefixes(after.type_, after.accessory != 0, after.vanity != 0) && can_stack(after.type_, after.prefix, create.type_, create.prefix) && after.stack + create.stack <= after.max_stack {
            moved = true;
            return AllowOut { allowed: true, moved };
        }
        return AllowOut { allowed: false, moved };
    }
    AllowOut { allowed: false, moved }
}

/// The owned counts and the available recipes from the owner's inventory, the containers of the nearby chests block (`nearby`,
/// in the order the host sent them: the open container, the void bag, the banks, then the world chests; each row counts by its
/// type and stack, as `Recipe.CollectItems` does) and the stations. The host sends only the containers vanilla's crafting reads, so
/// none is filtered here (`locked_or_in_use` is false). `Err` is the first row the recipe counts refuse (`craft_owned`).
pub fn craft_owned_and_available(
    book: &RecipeBook,
    inventory: &[SlotInput],
    nearby: &[NearbyChest],
    st: &StationsSection,
    zones: (bool, bool, bool),
) -> Result<(HashMap<i32, i32>, Vec<usize>), usize> {
    let pairs: Vec<Vec<(i32, i32)>> = nearby.iter().map(|c| c.rows.iter().map(|r| (r.rec.type_, r.rec.stack)).collect()).collect();
    let chests: Vec<RecipeChest> = nearby
        .iter()
        .zip(pairs.iter())
        .map(|(c, p)| RecipeChest { id: c.key as u32, locked_or_in_use: false, slots: p.as_slice(), max_items: p.len() })
        .collect();
    let owned = craft_owned(inventory, &chests)?;
    let env = craft_environment(st, zones.0, zones.1, zones.2);
    let available = craft_available(book, &owned, &env);
    Ok((owned, available))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: i32, stack: i32, max: i32) -> ItemRecord {
        ItemRecord { type_: t, stack, max_stack: max, ..ItemRecord::default() }
    }

    #[test]
    fn nearby_chest_rows_count_towards_the_owned_items_after_the_inventory() {
        use crate::item_inputs::SlotInput;
        use terraria_rs::item::recipe::RecipeBook;
        use terraria_rs::sim::snapshot::{ItemRow, StationsSection};
        // Inventory: 3 of item 9. A nearby chest row: 4 of item 9. Owned: 7 (`Recipe.CollectItems` sums the chests too).
        // The inventory is the player's 58 slots (`Recipe.CollectItems` reads all of them): slot 0 holds the 3.
        let mut inv = vec![SlotInput { list: 0, slot: 0, item: ItemRecord::default(), color: [0; 4] }; 58];
        inv[0].item = rec(9, 3, 99);
        let row = ItemRow { list: 13, slot: 0, rec: rec(9, 4, 99), color: [0; 4] };
        let nearby = vec![NearbyChest { key: 12, open: true, bank: false, rows: vec![row] }];
        let book = RecipeBook::build().unwrap();
        let st = StationsSection::default();
        let (owned, _) = craft_owned_and_available(&book, &inv, &nearby, &st, (false, false, false)).unwrap();
        assert_eq!(owned.get(&9), Some(&7));
        let (owned0, _) = craft_owned_and_available(&book, &inv, &[], &st, (false, false, false)).unwrap();
        assert_eq!(owned0.get(&9), Some(&3));
    }

    #[test]
    fn air_carried_item_allows_crafting() {
        let mut fit = PersonalFit::none();
        assert_eq!(try_allowing_to_craft(&rec(0, 0, 0), &rec(0, 0, 0), &rec(5, 1, 99), false, &mut fit), AllowOut { allowed: true, moved: false });
    }

    #[test]
    fn a_stackable_carried_item_of_the_result_type_with_room_allows_crafting() {
        let mut fit = PersonalFit::none();
        let create = rec(5, 2, 99);
        // 10 + 2 <= 99 and the item is not prefixable (a plain stackable): allowed without a move.
        assert_eq!(try_allowing_to_craft(&rec(5, 10, 99), &rec(0, 0, 0), &create, false, &mut fit), AllowOut { allowed: true, moved: false });
        // No room: 98 + 2 > 99.
        assert_eq!(try_allowing_to_craft(&rec(5, 98, 99), &rec(0, 0, 0), &create, false, &mut fit), AllowOut { allowed: false, moved: false });
    }

    #[test]
    fn the_fake_cursor_item_takes_the_place_of_the_carried_item() {
        let mut fit = PersonalFit::none();
        let create = rec(5, 1, 99);
        // The carried item is air, but the fake cursor holds a full stack: the fake item is checked, and it is not allowed.
        assert_eq!(try_allowing_to_craft(&rec(0, 0, 0), &rec(5, 99, 99), &create, false, &mut fit), AllowOut { allowed: false, moved: false });
    }

    #[test]
    fn a_personal_fit_that_takes_everything_moves_the_item() {
        let mut take = |_: &ItemRecord| ItemRecord::default();
        let mut fit = PersonalFit { can_take: true, take: Some(&mut take) };
        let create = rec(5, 1, 99);
        // Full stack carried (not allowed by itself); the inventory takes it all: allowed and moved.
        let out = try_allowing_to_craft(&rec(9, 3, 1), &rec(0, 0, 0), &create, true, &mut fit);
        assert_eq!(out, AllowOut { allowed: true, moved: true });
    }

    #[test]
    fn no_fit_is_tried_without_the_flag_or_with_a_fake_cursor() {
        let mut calls = 0;
        let mut take = |_: &ItemRecord| {
            calls += 1;
            ItemRecord::default()
        };
        {
            let mut fit = PersonalFit { can_take: true, take: Some(&mut take) };
            // try_fitting false: not tried.
            assert!(!try_allowing_to_craft(&rec(9, 3, 1), &rec(0, 0, 0), &rec(5, 1, 99), false, &mut fit).allowed);
            // A fake cursor item: not tried (flag true).
            assert!(!try_allowing_to_craft(&rec(9, 3, 1), &rec(7, 1, 1), &rec(5, 1, 99), true, &mut fit).allowed);
        }
        assert_eq!(calls, 0);
    }
}

#[cfg(test)]
mod requirement_text_tests {
    use super::recipe_requirements_text;
    use terraria_rs::item::recipe::RecipeEntry;
    use terraria_rs::item::recipe_table::{RECIPE_NEED_LAVA, RECIPE_NEED_WATER};

    fn entry(station: i32, flags: u16) -> RecipeEntry {
        RecipeEntry { result: (1, 1), ingredients: Vec::new(), groups: Vec::new(), station, flags, shimmer: Vec::new() }
    }

    fn inter() -> Vec<String> {
        let mut v: Vec<String> = (0..130).map(|i| format!("i{i}")).collect();
        v[22] = "Requires".into();
        v[23] = "None".into();
        v[53] = "Water".into();
        v[56] = "Lava".into();
        v
    }

    fn legend() -> trs_lang::map_legend::MapLegend {
        trs_lang::map_legend::MapLegend::parse("16\t0\tAnvil\n26\t0\tDemon Altar\n26\t1\tCrimson Altar\n").unwrap()
    }

    #[test]
    fn the_biome_and_liquid_requirements_join_in_vanilla_order() {
        // Lava is flagged before water in the bits, but water comes first in vanilla's order.
        let e = entry(-1, RECIPE_NEED_LAVA | RECIPE_NEED_WATER);
        assert_eq!(recipe_requirements_text(&inter(), &e, true, None, false), "Requires Water, Lava");
    }

    #[test]
    fn nothing_required_is_none_only_when_asked_explicitly() {
        let e = entry(-1, 0);
        assert_eq!(recipe_requirements_text(&inter(), &e, true, None, false), "Requires None");
        assert_eq!(recipe_requirements_text(&inter(), &e, false, None, false), "Requires ");
    }

    #[test]
    fn a_station_is_its_legend_name_first_then_the_other_requirements() {
        let l = legend();
        assert_eq!(recipe_requirements_text(&inter(), &entry(16, 0), true, Some(&l), false), "Requires Anvil");
        let e = entry(16, RECIPE_NEED_WATER);
        assert_eq!(recipe_requirements_text(&inter(), &e, true, Some(&l), false), "Requires Anvil, Water", "the station first");
    }

    #[test]
    fn the_altar_is_the_crimson_one_in_a_crimson_world() {
        let l = legend();
        assert_eq!(recipe_requirements_text(&inter(), &entry(26, 0), true, Some(&l), true), "Requires Crimson Altar");
        assert_eq!(recipe_requirements_text(&inter(), &entry(26, 0), true, Some(&l), false), "Requires Demon Altar");
    }

    #[test]
    fn with_no_generated_table_the_station_is_the_placeholder() {
        assert_eq!(recipe_requirements_text(&inter(), &entry(16, 0), true, None, false), format!("Requires {}", trs_lang::map_legend::STATION_PLACEHOLDER));
    }
}
