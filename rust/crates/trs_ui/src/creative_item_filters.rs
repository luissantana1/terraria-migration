//! The creative item filters (plan 70, 8g8e): `GameContent/Creative/ItemFilters.cs` (473). Pure fns over the caller's item records
//! ([`ItemEntry`]): every field a filter reads is a field of the record, and each table lookup of vanilla (`Main.tileFrameImportant`,
//! `Main.lightPet`, `Main.vanityPet`, `Main.projHook`, `ItemID.Sets.SortingPriorityMiscImportants`) is the caller's value.
//!
//! The filters of the infinite items window (`UICreativeInfiniteItemsDisplay` constructor, 8g8b) are [`WINDOW_FILTERS`] in
//! vanilla's order, with [`ItemFilter::MiscFallback`] last. [`entry_fits`] is `EntryFilterer.FitsFilter` for that window: the search
//! mask first, then the active filters (no always-active filter: the window has none); with no active filter every entry fits.
//!
//! Gaps: the search text is the caller's (the OS keyboard, decision 127), the tooltip lines are the caller's
//! (`Main.MouseText_DrawItemTooltip_GetLinesInfo` with stack 1). `OrdinalIgnoreCase` is taken per char with a simple upper-case
//! mapping (a char whose upper case is more than one char keeps itself).

use crate::creative_filters::{FilterInput, FilterSet};

/// The texture of the filter icons (`Images/UI/Creative/Infinite_Icons`, 11 frames in one row).
pub const ICONS: &str = "Images/UI/Creative/Infinite_Icons";
/// The search filter's icon (`Images/UI/Bestiary/Icon_Rank_Light`, the whole texture).
pub const SEARCH_ICON: &str = "Images/UI/Bestiary/Icon_Rank_Light";
/// The icon frames per row (`framesPerRow`), the size offset (`frameSizeOffsetX` -2, `frameSizeOffsetY` 0).
pub const FRAMES_PER_ROW: i32 = 11;
pub const FRAME_SIZE_OFFSET: [i32; 2] = [-2, 0];

/// The item record the filters and the sort steps read. The fields are the ones vanilla reads from `Item` and from the tables; the
/// defaults of [`ItemEntry::new`] are the `Item` defaults (`-1` for the tile, wall, wand and armour slots, `mountType` -1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemEntry {
    /// `Item.type`.
    pub item_type: i32,
    /// `Item.Name` (the alphabetical step).
    pub name: String,
    /// The tooltip lines of the item at stack 1 (`GetLinesInfo`'s `numLines` lines; at least one). The search reads them.
    pub tooltip_lines: Vec<String>,
    /// `Item.damage` (the weapon filter).
    pub damage: i32,
    /// `Item.bodySlot`, `headSlot`, `legSlot` (the armour filter) and `vanity`.
    pub body_slot: i32,
    pub head_slot: i32,
    pub leg_slot: i32,
    pub vanity: bool,
    /// `Item.createTile`, `createWall`, `tileWand` (building blocks, furniture, consumables, tools).
    pub create_tile: i32,
    pub create_wall: i32,
    pub tile_wand: i32,
    /// `Main.tileFrameImportant[createTile]`: read only when `create_tile >= 0`.
    pub tile_frame_important: bool,
    /// `Item.pick`, `axe`, `hammer`, `fishingPole` (the tools filter).
    pub pick: i32,
    pub axe: i32,
    pub hammer: i32,
    pub fishing_pole: i32,
    /// `Item.consumable`, `accessory`, `material`.
    pub consumable: bool,
    pub accessory: bool,
    pub material: bool,
    /// `Item.mountType`, `buffType`, `shoot`; `Main.lightPet[buffType]` and `Main.vanityPet[buffType]` (read only when
    /// `buff_type > 0`) and `Main.projHook[shoot]` (read only in the misc equipment test's last branch).
    pub mount_type: i32,
    pub buff_type: i32,
    pub shoot: i32,
    pub light_pet: bool,
    pub vanity_pet: bool,
    pub proj_hook: bool,
    /// `ItemID.Sets.SortingPriorityMiscImportants[type] != -1` (the gameplay items filter).
    pub misc_important: bool,
    /// `ContentSamples.ItemCreativeSortingId[type]`: the group and the order in the group (the sort step; the caller maps the enum).
    pub creative_group: i32,
    pub creative_order: i32,
    /// The research state of the type (`ItemsSacrificedUnlocksTracker.IsNewlyResearched` / `IsFullyResearched`): caller input.
    pub newly_researched: bool,
    pub fully_researched: bool,
}

impl ItemEntry {
    /// An entry with the `Item` defaults: no tile, wall, wand, armour slot, mount or buff; no research.
    pub fn new(item_type: i32, name: &str) -> Self {
        ItemEntry {
            item_type,
            name: name.to_string(),
            tooltip_lines: vec![name.to_string()],
            damage: 0,
            body_slot: -1,
            head_slot: -1,
            leg_slot: -1,
            vanity: false,
            create_tile: -1,
            create_wall: -1,
            tile_wand: -1,
            tile_frame_important: false,
            pick: 0,
            axe: 0,
            hammer: 0,
            fishing_pole: 0,
            consumable: false,
            accessory: false,
            material: false,
            mount_type: -1,
            buff_type: 0,
            shoot: 0,
            light_pet: false,
            vanity_pet: false,
            proj_hook: false,
            misc_important: false,
            creative_group: 0,
            creative_order: 0,
            newly_researched: false,
            fully_researched: false,
        }
    }
}

/// The filters (`ItemFilters.*`) and the search filter (`BySearch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemFilter {
    Weapon,
    Armor,
    Vanity,
    BuildingBlock,
    Furniture,
    Accessories,
    MiscAccessories,
    Consumables,
    Tools,
    Materials,
    GameplayItems,
    MiscFallback,
}

/// The filters of the infinite items window in vanilla's list order (`list2`): the ten filters, then `MiscFallback` over them.
pub const WINDOW_FILTERS: [ItemFilter; 11] = [
    ItemFilter::Weapon,
    ItemFilter::Armor,
    ItemFilter::Vanity,
    ItemFilter::BuildingBlock,
    ItemFilter::Furniture,
    ItemFilter::Accessories,
    ItemFilter::MiscAccessories,
    ItemFilter::Consumables,
    ItemFilter::Tools,
    ItemFilter::Materials,
    ItemFilter::MiscFallback,
];

/// The filters `MiscFallback` checks against (`list`, the ten before it in the window).
const FALLBACK_CHECKS: [ItemFilter; 10] = [
    ItemFilter::Weapon,
    ItemFilter::Armor,
    ItemFilter::Vanity,
    ItemFilter::BuildingBlock,
    ItemFilter::Furniture,
    ItemFilter::Accessories,
    ItemFilter::MiscAccessories,
    ItemFilter::Consumables,
    ItemFilter::Tools,
    ItemFilter::Materials,
];

/// The item types the tools filter accepts (`_itemIdsThatAreAccepted`).
const TOOL_IDS: [i32; 58] = [
    213, 5295, 509, 850, 851, 3612, 3625, 3611, 510, 849, 3620, 1071, 1543, 1072, 1544, 1100, 1545, 50, 3199, 3124, 5358, 5359, 5360, 5361,
    5437, 1326, 5335, 3384, 4263, 4819, 4262, 946, 4707, 205, 206, 207, 1128, 3031, 4820, 5302, 5364, 4460, 4608, 4872, 3032, 5303, 5304,
    1991, 4821, 3183, 779, 5134, 1299, 4711, 4049, 114, 5667, 6174,
];

impl ItemFilter {
    /// `GetDisplayNameKey` (the caller localizes it).
    pub fn display_key(self) -> &'static str {
        match self {
            ItemFilter::Weapon => "CreativePowers.TabWeapons",
            ItemFilter::Armor => "CreativePowers.TabArmor",
            ItemFilter::Vanity => "CreativePowers.TabVanity",
            ItemFilter::BuildingBlock => "CreativePowers.TabBlocks",
            ItemFilter::Furniture => "CreativePowers.TabFurniture",
            ItemFilter::Accessories => "CreativePowers.TabAccessories",
            ItemFilter::MiscAccessories => "CreativePowers.TabAccessoriesMisc",
            ItemFilter::Consumables => "CreativePowers.TabConsumables",
            ItemFilter::Tools => "CreativePowers.TabTools",
            ItemFilter::Materials => "CreativePowers.TabMaterials",
            ItemFilter::GameplayItems | ItemFilter::MiscFallback => "CreativePowers.TabMisc",
        }
    }

    /// The frame of `GetImage` in [`ICONS`] (`Frame(11, 1, x).OffsetSize(-2, 0)`): the frame index `x`.
    pub fn icon_frame(self) -> i32 {
        match self {
            ItemFilter::Weapon => 0,
            ItemFilter::Armor => 2,
            ItemFilter::Vanity => 8,
            ItemFilter::BuildingBlock => 4,
            ItemFilter::Furniture => 7,
            ItemFilter::Accessories => 1,
            ItemFilter::MiscAccessories => 9,
            ItemFilter::Consumables => 3,
            ItemFilter::Tools => 6,
            ItemFilter::Materials => 10,
            ItemFilter::GameplayItems | ItemFilter::MiscFallback => 5,
        }
    }

    /// `FitsFilter` of the filter over one entry.
    pub fn fits(self, e: &ItemEntry) -> bool {
        match self {
            ItemFilter::Weapon => e.damage > 0,
            ItemFilter::Armor => is_armor_matching(e, false),
            ItemFilter::Vanity => is_armor_matching(e, true),
            ItemFilter::BuildingBlock => fits_building_block(e),
            ItemFilter::Furniture => e.create_tile != -1 && e.tile_frame_important,
            ItemFilter::Accessories => is_accessory_of_type(e, false),
            ItemFilter::MiscAccessories => is_accessory_of_type(e, true),
            ItemFilter::Consumables => fits_consumable(e),
            ItemFilter::Tools => fits_tool(e),
            ItemFilter::Materials => e.material,
            ItemFilter::GameplayItems => e.misc_important,
            ItemFilter::MiscFallback => !FALLBACK_CHECKS.iter().any(|f| f.fits(e)),
        }
    }
}

/// `AArmor.IsAnArmorThatMatchesSocialState`.
fn is_armor_matching(e: &ItemEntry, should_be_social: bool) -> bool {
    if e.body_slot != -1 || e.head_slot != -1 || e.leg_slot != -1 {
        return e.vanity == should_be_social;
    }
    false
}

/// `BuildingBlock.FitsFilter`: a wall, a wand, or a tile that is not a furniture-type frame.
fn fits_building_block(e: &ItemEntry) -> bool {
    if e.create_wall != -1 {
        return true;
    }
    if e.tile_wand != -1 {
        return true;
    }
    if e.create_tile == -1 {
        return false;
    }
    !e.tile_frame_important
}

/// `AAccessories.IsMiscEquipment`: a mount-less item whose buff is not a light or vanity pet and whose shot is a hook; or any other
/// mount or pet buff counts as misc.
pub fn is_misc_equipment(e: &ItemEntry) -> bool {
    if e.mount_type == -1 && (e.buff_type <= 0 || !e.light_pet) && (e.buff_type <= 0 || !e.vanity_pet) {
        return e.proj_hook;
    }
    true
}

/// `AAccessories.IsAnAccessoryOfType`: `Misc` is the misc equipment; `NonMisc` is an accessory that is not misc equipment.
fn is_accessory_of_type(e: &ItemEntry, misc: bool) -> bool {
    let flag = is_misc_equipment(e);
    if flag && misc {
        return true;
    }
    !flag && !misc && e.accessory
}

/// `Consumables.FitsFilter`: the two special types, or a consumable that places nothing.
fn fits_consumable(e: &ItemEntry) -> bool {
    if e.item_type == 267 || e.item_type == 1307 {
        return true;
    }
    let flag = e.create_tile != -1 || e.create_wall != -1 || e.tile_wand != -1;
    if e.consumable {
        return !flag;
    }
    false
}

/// `Tools.FitsFilter`: a pick, axe, hammer, fishing pole, a wand, or an accepted type.
fn fits_tool(e: &ItemEntry) -> bool {
    if e.pick > 0 || e.axe > 0 || e.hammer > 0 || e.fishing_pole > 0 || e.tile_wand != -1 {
        return true;
    }
    TOOL_IDS.contains(&e.item_type)
}

/// `EntryFilterer`'s search text as the filter takes it: `SetSearchFilter` clears the search when the text is blank (`IsNullOrWhiteSpace`).
pub fn normalize_search(text: &str) -> Option<&str> {
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// `BySearch.FitsFilter`: no search fits every entry; otherwise one of the tooltip lines contains the text (`OrdinalIgnoreCase`).
pub fn search_fits(search: Option<&str>, e: &ItemEntry) -> bool {
    match search {
        None => true,
        Some(text) => e.tooltip_lines.iter().any(|line| contains_ignore_case(line, text)),
    }
}

/// `IndexOf(_search, OrdinalIgnoreCase) != -1`, with a simple per-char upper-case mapping.
pub fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    let h: Vec<char> = haystack.chars().map(simple_upper).collect();
    let n: Vec<char> = needle.chars().map(simple_upper).collect();
    if n.is_empty() {
        return true;
    }
    h.windows(n.len()).any(|w| w == n.as_slice())
}

fn simple_upper(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// `EntryFilterer.FitsFilter` for the infinite items window: the search mask, then the active filters (any of them fits; with none
/// active every entry fits). The window has no always-active filter.
pub fn entry_fits(search: Option<&str>, active: &[ItemFilter], e: &ItemEntry) -> bool {
    if !search_fits(search, e) {
        return false;
    }
    if active.is_empty() {
        return true;
    }
    active.iter().any(|f| f.fits(e))
}

/// The filter set of the window (`_filterer.AddFilters`): the available filters in [`WINDOW_FILTERS`] order, with the icon texture and
/// the frame size (`Frame(11, 1, x).OffsetSize(-2, 0)`) from the texture's size `icon_tex`.
pub fn window_filter_set(icon_tex: [u32; 2]) -> FilterSet {
    let frame_w = icon_tex[0] as i32 / FRAMES_PER_ROW + FRAME_SIZE_OFFSET[0];
    let frame_h = icon_tex[1] as i32 + FRAME_SIZE_OFFSET[1];
    FilterSet {
        available: WINDOW_FILTERS
            .iter()
            .map(|f| FilterInput { display_key: f.display_key().to_string(), icon: ICONS.to_string(), icon_size: [frame_w, frame_h] })
            .collect(),
        active: Vec::new(),
    }
}

/// The active filters of a set, as filter kinds in activation order.
pub fn active_kinds(set: &FilterSet) -> Vec<ItemFilter> {
    set.active.iter().filter_map(|&i| WINDOW_FILTERS.get(i).copied()).collect()
}

/// The icon frame rectangle of a filter in [`ICONS`]: `(frame x * cell width, 0, cell width + offset, height + offset)`.
pub fn icon_frame_rect(icon_tex: [u32; 2], f: ItemFilter) -> [i32; 4] {
    let w = icon_tex[0] as i32 / FRAMES_PER_ROW;
    [w * f.icon_frame(), 0, w + FRAME_SIZE_OFFSET[0], icon_tex[1] as i32 + FRAME_SIZE_OFFSET[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(item_type: i32) -> ItemEntry {
        ItemEntry::new(item_type, "Item")
    }

    fn weapon(item_type: i32) -> ItemEntry {
        ItemEntry { damage: 10, ..e(item_type) }
    }

    fn armour(item_type: i32, vanity: bool) -> ItemEntry {
        ItemEntry { body_slot: 3, vanity, ..e(item_type) }
    }

    #[test]
    fn the_window_has_eleven_filters_in_vanilla_order_and_the_fallback_last() {
        let set = window_filter_set([1100, 40]);
        assert_eq!(set.available.len(), 11);
        assert_eq!(set.available[0].display_key, "CreativePowers.TabWeapons");
        assert_eq!(set.available[10].display_key, "CreativePowers.TabMisc");
        assert_eq!(set.available[0].icon_size, [98, 40]);
    }

    #[test]
    fn a_weapon_has_damage_and_armour_and_vanity_split_by_the_vanity_flag() {
        assert!(ItemFilter::Weapon.fits(&weapon(1)));
        assert!(!ItemFilter::Weapon.fits(&e(1)));
        assert!(ItemFilter::Armor.fits(&armour(1, false)));
        assert!(!ItemFilter::Armor.fits(&armour(1, true)));
        assert!(ItemFilter::Vanity.fits(&armour(1, true)));
        assert!(!ItemFilter::Armor.fits(&e(1)), "no armour slot: not armour");
        assert!(!ItemFilter::Vanity.fits(&e(1)));
    }

    #[test]
    fn building_blocks_and_furniture_split_by_the_frame_rule() {
        let block = ItemEntry { create_tile: 0, ..e(2) };
        let chair = ItemEntry { create_tile: 15, tile_frame_important: true, ..e(3) };
        let wall = ItemEntry { create_wall: 4, ..e(4) };
        assert!(ItemFilter::BuildingBlock.fits(&block));
        assert!(!ItemFilter::BuildingBlock.fits(&chair));
        assert!(ItemFilter::BuildingBlock.fits(&wall));
        assert!(ItemFilter::Furniture.fits(&chair));
        assert!(!ItemFilter::Furniture.fits(&block));
        assert!(!ItemFilter::Furniture.fits(&wall));
    }

    #[test]
    fn the_accessory_split_is_misc_equipment_against_the_rest() {
        let acc = ItemEntry { accessory: true, ..e(5) };
        let hook = ItemEntry { proj_hook: true, accessory: true, ..e(6) };
        let mount_with_accessory = ItemEntry { mount_type: 2, accessory: true, ..e(7) };
        assert!(ItemFilter::Accessories.fits(&acc));
        assert!(!ItemFilter::MiscAccessories.fits(&acc));
        assert!(ItemFilter::MiscAccessories.fits(&hook));
        assert!(!ItemFilter::Accessories.fits(&hook));
        assert!(ItemFilter::MiscAccessories.fits(&mount_with_accessory));
    }

    #[test]
    fn a_light_pet_buff_is_misc_equipment_whatever_the_hook() {
        let pet = ItemEntry { buff_type: 9, light_pet: true, proj_hook: false, accessory: true, ..e(8) };
        assert!(is_misc_equipment(&pet));
        assert!(ItemFilter::MiscAccessories.fits(&pet));
        assert!(!ItemFilter::Accessories.fits(&pet));
    }

    #[test]
    fn consumables_exclude_anything_that_places() {
        let potion = ItemEntry { consumable: true, ..e(10) };
        let placed = ItemEntry { consumable: true, create_tile: 3, ..e(11) };
        assert!(ItemFilter::Consumables.fits(&potion));
        assert!(!ItemFilter::Consumables.fits(&placed));
        assert!(ItemFilter::Consumables.fits(&ItemEntry { consumable: false, ..e(267) }), "the special types always fit");
        assert!(!ItemFilter::Consumables.fits(&e(12)));
    }

    #[test]
    fn tools_take_the_tool_stats_the_wands_and_the_listed_ids() {
        assert!(ItemFilter::Tools.fits(&ItemEntry { pick: 35, ..e(13) }));
        assert!(ItemFilter::Tools.fits(&ItemEntry { tile_wand: 1, ..e(14) }));
        assert!(ItemFilter::Tools.fits(&e(213)));
        assert!(!ItemFilter::Tools.fits(&e(15)));
    }

    #[test]
    fn materials_and_gameplay_items_read_their_flags() {
        assert!(ItemFilter::Materials.fits(&ItemEntry { material: true, ..e(16) }));
        assert!(ItemFilter::GameplayItems.fits(&ItemEntry { misc_important: true, ..e(17) }));
        assert!(!ItemFilter::GameplayItems.fits(&e(17)));
    }

    #[test]
    fn misc_fallback_takes_what_no_other_window_filter_takes() {
        let other = ItemEntry { material: true, ..e(18) };
        assert!(!ItemFilter::MiscFallback.fits(&other));
        assert!(ItemFilter::MiscFallback.fits(&e(19)), "a plain item fits nothing else");
        assert!(!ItemFilter::MiscFallback.fits(&weapon(20)));
    }

    #[test]
    fn the_search_matches_a_tooltip_line_ignoring_case_and_blank_text_is_no_search() {
        let mut item = e(21);
        item.tooltip_lines = vec!["Wooden Sword".into(), "+5 damage".into()];
        assert!(search_fits(Some("sword"), &item));
        assert!(search_fits(Some("DAMAGE"), &item));
        assert!(!search_fits(Some("bow"), &item));
        assert!(search_fits(None, &item));
        assert_eq!(normalize_search("   "), None);
        assert_eq!(normalize_search(" a"), Some(" a"));
        assert!(contains_ignore_case("abc", ""));
    }

    #[test]
    fn the_entry_filter_applies_the_search_then_any_active_filter() {
        let w = weapon(30);
        assert!(entry_fits(None, &[], &w));
        assert!(entry_fits(None, &[ItemFilter::Tools, ItemFilter::Weapon], &w));
        assert!(!entry_fits(None, &[ItemFilter::Tools], &w));
        let mut named = w.clone();
        named.tooltip_lines = vec!["Blade".into()];
        assert!(!entry_fits(Some("nothing"), &[], &named));
    }

    #[test]
    fn the_active_kinds_follow_the_activation_order() {
        let mut set = window_filter_set([1100, 40]);
        set.click(4);
        set.click(0);
        assert_eq!(active_kinds(&set), vec![ItemFilter::Weapon]);
        set.click(0);
        assert!(active_kinds(&set).is_empty());
    }

    #[test]
    fn the_icon_frame_rectangle_is_the_cell_with_the_offset() {
        assert_eq!(icon_frame_rect([1100, 40], ItemFilter::Vanity), [800, 0, 98, 40]);
    }
}
