//! Native `ItemSorting` building blocks (plan 70, 8d2e E2-1). Vanilla: `pristine/Terraria/UI/ItemSorting.cs`.
//!
//! E2-1 holds, as pure functions over `ItemRecord` rows:
//! - the layer membership of `SetupWhiteLists` (1272-1354): the `Where` predicate of each layer, in the
//!   `SetupWhiteLists` layer order, with each item taken by the first layer that matches (the removal chain). The
//!   comparators of the layers are NOT here (E2-2); membership does not depend on them;
//! - `Validate` (the white-list filter), `GetSortingLayer` / `GetSortingLayerIndex`;
//! - `SortCoins` (1715), `FillAmmoFromInventory` (1632), `ClearAmmoSlotSpaces` (1694), `RefillItemStack` (1826),
//!   `TrySlidingUp` (1858), `SortAmmo` (1626);
//! - the comparison helpers the layers use: `SortIndicesStable` (1142, index tie-break), `CompareWithPrioritySet`
//!   (1155), `Descending` (1371, the damage ranking), `MemoryStamp` equality (1186) and the changed-slot scan of
//!   `SortInventory(Chest...)` (1599-1624), plus C#'s `CompareTo` for `int` and `float`, and `string.Compare` with
//!   `OrdinalIgnoreCase` (the names of the `LastTiles` and `LastNotTrash` comparators).
//!
//! Not here (E2-2 and E2-3): `Sort` (1436), the layer comparators and the layer list order of `SetupSortingPriorities`
//! (1381), `SortInventory` and `SortChest` (the sync and the glow effects), and the host call wiring.
//!
//! The defaults are `SetDefaults` on an existing record, as the callers pass it (`set_defaults(rec, t)`): vanilla
//! `SetDefaults` does not reset every field, so a helper never replaces a record with a fresh one.

use std::cmp::Ordering;

use crate::content_sets;
use crate::item::id_sets::{
    IdSet, IS_BASIC_FISH, IS_FISHING_CRATE, IS_FOOD, SORTING_PRIORITY_EXTRACTIBLES, SORTING_PRIORITY_MATERIALS,
    SORTING_PRIORITY_MISC_ACORNS, SORTING_PRIORITY_MISC_BOSS_BAGS, SORTING_PRIORITY_MISC_GEMS,
    SORTING_PRIORITY_MISC_HERBS_AND_SEEDS, SORTING_PRIORITY_MISC_IMPORTANTS, SORTING_PRIORITY_PAINTING,
    SORTING_PRIORITY_POTIONS_BUFFS, SORTING_PRIORITY_POTIONS_DYE_MATERIAL, SORTING_PRIORITY_ROPES,
    SORTING_PRIORITY_TERRAFORMING, SORTING_PRIORITY_TOOLS_FISHING, SORTING_PRIORITY_TOOLS_GOLF,
    SORTING_PRIORITY_TOOLS_INSTRUMENTS, SORTING_PRIORITY_TOOLS_KEYS, SORTING_PRIORITY_TOOLS_KITES,
    SORTING_PRIORITY_TOOLS_MISC, SORTING_PRIORITY_WEAPONS_RANGED, SORTING_PRIORITY_WIRING,
};
use crate::item::lookup_table::{LIGHT_PET, VANITY_PET};
use crate::item::native_lookups;
use crate::item::stacking::is_air;
use crate::item::inventory::{can_fill_empty_ammo_slot, fits_ammo_slot};
use crate::item_record::ItemRecord;

/// `Item.CommonMaxStack` (pristine Item.cs 85).
pub const COMMON_MAX_STACK: i32 = 9999;

/// `SetupWhiteLists` indexes `inv` by `type + 48` (the list runs from type -48 to `ItemID.Count - 1`).
pub const TYPE_OFFSET: i32 = 48;

/// `SetDefaults(type)` on an existing record (the caller's defaults table).
pub type SetDefaultsFn<'a> = &'a dyn Fn(&mut ItemRecord, i32);

/// The layers of `SetupWhiteLists`, in its order (`LayerCount` = 52). The index is the layer index that
/// `_layerIndexForItemType` stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    WeaponsMelee,
    WeaponsRanged,
    WeaponsMagic,
    WeaponsMinions,
    WeaponsAssorted,
    WeaponsAmmo,
    ToolsPicksaws,
    ToolsHamaxes,
    ToolsPickaxes,
    ToolsAxes,
    ToolsHammers,
    ToolsTerraforming,
    ToolsFishing,
    ToolsGolf,
    ToolsInstruments,
    ToolsKeys,
    ToolsKites,
    ToolsAmmoLeftovers,
    ToolsMisc,
    ArmorCombat,
    ArmorVanity,
    ArmorAccessories,
    EquipGrapple,
    EquipMount,
    EquipCart,
    EquipLightPet,
    EquipVanityPet,
    PotionsDyes,
    PotionsHairDyes,
    PotionsLife,
    PotionsJustTheMushroom,
    PotionsMana,
    PotionsElixirs,
    PotionsBuffs,
    PotionsFood,
    MiscValuables,
    MiscPainting,
    MiscWiring,
    MiscMaterials,
    MiscJustTheGlowingMushroom,
    MiscRopes,
    MiscHerbsAndSeeds,
    MiscAcorns,
    MiscGems,
    MiscBossBags,
    MiscCritters,
    MiscExtractinator,
    LastMaterials,
    LastTilesImportant,
    LastTilesCommon,
    LastNotTrash,
    LastTrash,
}

/// `LayerCount` (the length of the `SetupWhiteLists` list).
pub const LAYER_COUNT: usize = 52;

impl Layer {
    /// All layers in `SetupWhiteLists` order.
    pub const ALL: [Layer; LAYER_COUNT] = [
        Layer::WeaponsMelee,
        Layer::WeaponsRanged,
        Layer::WeaponsMagic,
        Layer::WeaponsMinions,
        Layer::WeaponsAssorted,
        Layer::WeaponsAmmo,
        Layer::ToolsPicksaws,
        Layer::ToolsHamaxes,
        Layer::ToolsPickaxes,
        Layer::ToolsAxes,
        Layer::ToolsHammers,
        Layer::ToolsTerraforming,
        Layer::ToolsFishing,
        Layer::ToolsGolf,
        Layer::ToolsInstruments,
        Layer::ToolsKeys,
        Layer::ToolsKites,
        Layer::ToolsAmmoLeftovers,
        Layer::ToolsMisc,
        Layer::ArmorCombat,
        Layer::ArmorVanity,
        Layer::ArmorAccessories,
        Layer::EquipGrapple,
        Layer::EquipMount,
        Layer::EquipCart,
        Layer::EquipLightPet,
        Layer::EquipVanityPet,
        Layer::PotionsDyes,
        Layer::PotionsHairDyes,
        Layer::PotionsLife,
        Layer::PotionsJustTheMushroom,
        Layer::PotionsMana,
        Layer::PotionsElixirs,
        Layer::PotionsBuffs,
        Layer::PotionsFood,
        Layer::MiscValuables,
        Layer::MiscPainting,
        Layer::MiscWiring,
        Layer::MiscMaterials,
        Layer::MiscJustTheGlowingMushroom,
        Layer::MiscRopes,
        Layer::MiscHerbsAndSeeds,
        Layer::MiscAcorns,
        Layer::MiscGems,
        Layer::MiscBossBags,
        Layer::MiscCritters,
        Layer::MiscExtractinator,
        Layer::LastMaterials,
        Layer::LastTilesImportant,
        Layer::LastTilesCommon,
        Layer::LastNotTrash,
        Layer::LastTrash,
    ];

    /// The layer's name (`ItemSortingLayer.Name`).
    pub fn name(self) -> &'static str {
        match self {
            Layer::WeaponsMelee => "Weapons - Melee",
            Layer::WeaponsRanged => "Weapons - Ranged",
            Layer::WeaponsMagic => "Weapons - Magic",
            Layer::WeaponsMinions => "Weapons - Minions",
            Layer::WeaponsAssorted => "Weapons - Assorted",
            Layer::WeaponsAmmo => "Weapons - Ammo",
            Layer::ToolsPicksaws => "Tools - Picksaws",
            Layer::ToolsHamaxes => "Tools - Hamaxes",
            Layer::ToolsPickaxes => "Tools - Pickaxes",
            Layer::ToolsAxes => "Tools - Axes",
            Layer::ToolsHammers => "Tools - Hammers",
            Layer::ToolsTerraforming => "Tools - Terraforming",
            Layer::ToolsFishing => "Tools - Fishing",
            Layer::ToolsGolf => "Tools - Golf",
            Layer::ToolsInstruments => "Tools - Instruments",
            Layer::ToolsKeys => "Tools - Keys",
            Layer::ToolsKites => "Tools - Kites",
            Layer::ToolsAmmoLeftovers => "Weapons - Ammo Leftovers",
            Layer::ToolsMisc => "Tools - Misc",
            Layer::ArmorCombat => "Armor - Combat",
            Layer::ArmorVanity => "Armor - Vanity",
            Layer::ArmorAccessories => "Armor - Accessories",
            Layer::EquipGrapple => "Equip - Grapple",
            Layer::EquipMount => "Equip - Mount",
            Layer::EquipCart => "Equip - Cart",
            Layer::EquipLightPet => "Equip - Light Pet",
            Layer::EquipVanityPet => "Equip - Vanity Pet",
            Layer::PotionsDyes => "Potions - Dyes",
            Layer::PotionsHairDyes => "Potions - Hair Dyes",
            Layer::PotionsLife => "Potions - Life",
            Layer::PotionsJustTheMushroom => "Potions - Just The Mushroom",
            Layer::PotionsMana => "Potions - Mana",
            Layer::PotionsElixirs => "Potions - Elixirs",
            Layer::PotionsBuffs => "Potions - Buffs",
            Layer::PotionsFood => "Potions - Food",
            Layer::MiscValuables => "Misc - Importants",
            Layer::MiscPainting => "Misc - Painting",
            Layer::MiscWiring => "Misc - Wiring",
            Layer::MiscMaterials => "Misc - Materials",
            Layer::MiscJustTheGlowingMushroom => "Misc - Just The Glowing Mushroom",
            Layer::MiscRopes => "Misc - Ropes",
            Layer::MiscHerbsAndSeeds => "Misc - Herbs And Seeds",
            Layer::MiscAcorns => "Misc - Acorns",
            Layer::MiscGems => "Misc - Gems",
            Layer::MiscBossBags => "Misc - Boss Bags",
            Layer::MiscCritters => "Misc - Critters",
            Layer::MiscExtractinator => "Misc - Extractinator",
            Layer::LastMaterials => "Last - Materials",
            Layer::LastTilesImportant => "Last - Tiles (Frame Important)",
            Layer::LastTilesCommon => "Last - Tiles (Common), Walls",
            Layer::LastNotTrash => "Last - Not Trash",
            Layer::LastTrash => "Last - Trash",
        }
    }
}

/// The lookups the predicates read that are not in `ItemRecord` or `ItemID.Sets`: `ItemID.Count`, `Main.projHook`,
/// `Main.lightPet`, `Main.vanityPet`, `MountID.Sets.Cart` and `Main.tileFrameImportant`.
pub trait SortLookups {
    fn item_count(&self) -> i32;
    fn proj_hook(&self, projectile: i32) -> bool;
    fn light_pet(&self, buff: i32) -> bool;
    fn vanity_pet(&self, buff: i32) -> bool;
    fn mount_cart(&self, mount: i32) -> bool;
    fn tile_frame_important(&self, tile: i32) -> bool;
}

/// The production lookups: the native tables (`native_lookups`, `lookup_table`, `content_sets`).
pub struct NativeSortLookups {
    pub item_count: i32,
}

impl SortLookups for NativeSortLookups {
    fn item_count(&self) -> i32 {
        self.item_count
    }
    fn proj_hook(&self, projectile: i32) -> bool {
        native_lookups::proj_hook(projectile)
    }
    fn light_pet(&self, buff: i32) -> bool {
        LIGHT_PET.get(buff) != 0
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        VANITY_PET.get(buff) != 0
    }
    fn mount_cart(&self, mount: i32) -> bool {
        content_sets::mount::CART.get(mount) != 0
    }
    fn tile_frame_important(&self, tile: i32) -> bool {
        content_sets::main::TILE_FRAME_IMPORTANT.get(tile) != 0
    }
}

/// `ItemSortingLayer`'s `Where` clause (the membership test of `SortingMethod`), for one record.
///
/// `orig` is `ContentSamples.ItemsByType[type]` (the defaults of the type). Only `LastNotTrash` reads it (its
/// `OriginalRarity`). In `SetupWhiteLists` the record is itself the defaults, so the caller passes it twice.
pub fn in_layer<L: SortLookups + ?Sized>(layer: Layer, r: &ItemRecord, orig: &ItemRecord, lk: &L) -> bool {
    let t = r.type_;
    let n = lk.item_count();
    let body_head_leg = r.body_slot >= 0 || r.head_slot >= 0 || r.leg_slot >= 0;
    let consumable = r.consumable != 0;
    let prio = |set: &IdSet| t > 0 && set.get(t) > -1;
    match layer {
        Layer::WeaponsMelee => {
            r.damage > 0 && !consumable && r.ammo == 0 && r.melee != 0 && r.pick < 1 && r.hammer < 1 && r.axe < 1
        }
        Layer::WeaponsRanged => {
            (r.damage > 0 && !consumable && r.ammo == 0 && r.ranged != 0)
                || (t >= 0 && SORTING_PRIORITY_WEAPONS_RANGED.get(t) > -1)
        }
        Layer::WeaponsMagic => r.damage > 0 && !consumable && r.ammo == 0 && r.magic != 0,
        Layer::WeaponsMinions => r.damage > 0 && !consumable && r.summon != 0,
        Layer::WeaponsAssorted => r.damage > 0 && r.ammo == 0 && r.pick == 0 && r.axe == 0 && r.hammer == 0,
        Layer::WeaponsAmmo => r.ammo > 0 && r.damage > 0,
        Layer::ToolsPicksaws => r.pick > 0 && r.axe > 0,
        Layer::ToolsHamaxes => r.hammer > 0 && r.axe > 0,
        Layer::ToolsPickaxes => r.pick > 0,
        Layer::ToolsAxes => r.axe > 0,
        Layer::ToolsHammers => r.hammer > 0,
        Layer::ToolsTerraforming => prio(&SORTING_PRIORITY_TERRAFORMING),
        Layer::ToolsFishing => {
            r.fishing_pole > 0
                || r.bait > 0
                || r.quest_item != 0
                || (t > 0
                    && (IS_FISHING_CRATE.get(t) != 0
                        || IS_BASIC_FISH.get(t) != 0
                        || SORTING_PRIORITY_TOOLS_FISHING.get(t) > -1))
        }
        Layer::ToolsGolf => prio(&SORTING_PRIORITY_TOOLS_GOLF),
        Layer::ToolsInstruments => prio(&SORTING_PRIORITY_TOOLS_INSTRUMENTS),
        Layer::ToolsKeys => prio(&SORTING_PRIORITY_TOOLS_KEYS),
        Layer::ToolsKites => prio(&SORTING_PRIORITY_TOOLS_KITES),
        Layer::ToolsAmmoLeftovers => {
            r.ammo > 0
                && t >= 0
                && t < n
                && IS_FOOD.get(t) == 0
                && SORTING_PRIORITY_MISC_ACORNS.get(t) == -1
        }
        Layer::ToolsMisc => prio(&SORTING_PRIORITY_TOOLS_MISC),
        Layer::ArmorCombat => body_head_leg && r.vanity == 0,
        Layer::ArmorVanity => body_head_leg && r.vanity != 0,
        Layer::ArmorAccessories => r.accessory != 0,
        Layer::EquipGrapple => lk.proj_hook(r.shoot),
        Layer::EquipMount => r.mount_type != -1 && !lk.mount_cart(r.mount_type),
        Layer::EquipCart => r.mount_type != -1 && lk.mount_cart(r.mount_type),
        Layer::EquipLightPet => r.buff_type > 0 && lk.light_pet(r.buff_type),
        Layer::EquipVanityPet => r.buff_type > 0 && lk.vanity_pet(r.buff_type),
        Layer::PotionsDyes => r.dye > 0 || (t >= 0 && SORTING_PRIORITY_POTIONS_DYE_MATERIAL.get(t) > -1),
        Layer::PotionsHairDyes => r.hair_dye >= 0,
        Layer::PotionsLife => consumable && r.heal_life > 0 && r.heal_mana < 1 && t != 5,
        Layer::PotionsJustTheMushroom => t == 5,
        Layer::PotionsMana => consumable && r.heal_life < 1 && r.heal_mana > 0,
        Layer::PotionsElixirs => consumable && r.heal_life > 0 && r.heal_mana > 0,
        Layer::PotionsBuffs => {
            (consumable && r.buff_type > 0 && t >= 0 && t < n && IS_FOOD.get(t) == 0)
                || (t >= 0 && SORTING_PRIORITY_POTIONS_BUFFS.get(t) > -1)
        }
        Layer::PotionsFood => consumable && r.buff_type > 0 && t >= 0 && t < n && IS_FOOD.get(t) != 0,
        Layer::MiscValuables => prio(&SORTING_PRIORITY_MISC_IMPORTANTS),
        Layer::MiscPainting => prio(&SORTING_PRIORITY_PAINTING) || r.paint > 0,
        Layer::MiscWiring => prio(&SORTING_PRIORITY_WIRING) || r.mech != 0,
        Layer::MiscMaterials => prio(&SORTING_PRIORITY_MATERIALS),
        Layer::MiscJustTheGlowingMushroom => t == 183,
        Layer::MiscRopes => prio(&SORTING_PRIORITY_ROPES),
        Layer::MiscHerbsAndSeeds => prio(&SORTING_PRIORITY_MISC_HERBS_AND_SEEDS),
        Layer::MiscAcorns => prio(&SORTING_PRIORITY_MISC_ACORNS),
        Layer::MiscGems => prio(&SORTING_PRIORITY_MISC_GEMS),
        Layer::MiscBossBags => prio(&SORTING_PRIORITY_MISC_BOSS_BAGS),
        Layer::MiscCritters => r.make_npc > 0,
        Layer::MiscExtractinator => prio(&SORTING_PRIORITY_EXTRACTIBLES),
        Layer::LastMaterials => r.create_tile < 0 && r.create_wall < 1 && r.rare != -1,
        Layer::LastTilesImportant => r.create_tile >= 0 && lk.tile_frame_important(r.create_tile),
        Layer::LastTilesCommon => r.create_wall > 0 || r.create_tile >= 0,
        Layer::LastNotTrash => orig.rare >= 0,
        Layer::LastTrash => true,
    }
}

/// The result of `SetupWhiteLists`: each layer's members (types, in input order; the comparator order is E2-2), and
/// the layer index of each type (`_layerIndexForItemType`; a type in no layer has index 0, as the C# array does).
#[derive(Clone, Debug, PartialEq)]
pub struct WhiteLists {
    pub members: Vec<Vec<i32>>,
    pub layer_index_for_type: Vec<usize>,
}

/// `SetupWhiteLists` membership. `records[k]` is `netDefaults(k - 48)`: the defaults of type `k - 48` (the caller
/// builds them with the defaults table). The removal chain: each layer takes the remaining records its predicate
/// matches; `LastTrash` takes what is left. Returns an error when `LastNotTrash` is not empty (the C# invariant) or a
/// member has a negative type (the C# array index would throw).
pub fn setup_white_lists<L: SortLookups + ?Sized>(
    lk: &L,
    records: &[ItemRecord],
    count: usize,
) -> Result<WhiteLists, String> {
    let mut remaining = vec![true; records.len()];
    let mut members: Vec<Vec<i32>> = Vec::with_capacity(LAYER_COUNT);
    for layer in Layer::ALL {
        let mut picked: Vec<usize> = Vec::new();
        for k in 0..records.len() {
            if !remaining[k] {
                continue;
            }
            let hit = layer == Layer::LastTrash || in_layer(layer, &records[k], &records[k], lk);
            if hit {
                picked.push(k);
            }
        }
        for &k in &picked {
            remaining[k] = false;
        }
        let types: Vec<i32> = picked.iter().map(|&k| records[k].type_).collect();
        if layer == Layer::LastNotTrash && !types.is_empty() {
            return Err(format!("An item has been added which doesn't fit into any sorting layer: {types:?}"));
        }
        members.push(types);
    }
    let mut layer_index_for_type = vec![0usize; count];
    for (j, layer_members) in members.iter().enumerate() {
        for &t in layer_members {
            if t < 0 {
                return Err(format!("layer {} has a negative member {t}", Layer::ALL[j].name()));
            }
            if let Some(slot) = layer_index_for_type.get_mut(t as usize) {
                *slot = j;
            }
        }
    }
    Ok(WhiteLists { members, layer_index_for_type })
}

/// `GetSortingLayer(itemType)`: the name of the first layer whose white list has the type (`None` when none).
/// C# iterates a `Dictionary`; the insertion order (the `SetupWhiteLists` order) is used here.
pub fn get_sorting_layer(lists: &WhiteLists, item_type: i32) -> Option<&'static str> {
    lists
        .members
        .iter()
        .enumerate()
        .find(|(_, m)| m.contains(&item_type))
        .map(|(j, _)| Layer::ALL[j].name())
}

/// `GetSortingLayerIndex(itemType)`: `_layerIndexForItemType[itemType]`; 0 for a type no layer lists.
pub fn get_sorting_layer_index(lists: &WhiteLists, item_type: i32) -> usize {
    usize::try_from(item_type).ok().and_then(|t| lists.layer_index_for_type.get(t).copied()).unwrap_or(0)
}

/// `ItemSortingLayer.Validate`: keeps the indexes whose type is in the layer's white list (`members`, the list of the
/// layer). `types[i]` is the type of inventory slot `i`.
pub fn validate_indexes(indexes: &[usize], types: &[i32], members: &[i32]) -> Vec<usize> {
    indexes.iter().copied().filter(|&i| members.contains(&types[i])).collect()
}

/// `SortIndicesStable`: sorts the indexes by `cmp` (a C#-style sign: negative, zero, positive) and then by the index
/// itself. The index tie-break makes the order total, so the result does not depend on the sort algorithm (C#
/// `List.Sort` is an unstable introsort; with this tie-break the output is the same for any correct algorithm).
pub fn sort_indices_stable(list: &mut [usize], cmp: impl Fn(usize, usize) -> i32) {
    list.sort_by(|&x, &y| {
        let n = cmp(x, y);
        if n == 0 {
            x.cmp(&y)
        } else {
            n.cmp(&0)
        }
    });
}

/// C# `int.CompareTo` as a sign (-1, 0, 1).
pub fn cmp_i32(a: i32, b: i32) -> i32 {
    (a > b) as i32 - (a < b) as i32
}

/// C# `float.CompareTo`: NaN is less than every other value and equal to NaN; -0 equals +0.
pub fn cmp_f32(a: f32, b: f32) -> i32 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        _ => cmp_i32((a > b) as i32 - (a < b) as i32, 0),
    }
}

/// `string.Compare(a, b, StringComparison.OrdinalIgnoreCase)` as a sign. Compares UTF-16 units after an ASCII upper
/// case. Non-ASCII letters are not case-folded (C# uses the invariant upper case); item names are ASCII.
pub fn cmp_names_ordinal_ignore_case(a: &str, b: &str) -> i32 {
    let fold = |s: &str| -> Vec<u16> { s.encode_utf16().map(|u| if (b'a' as u16..=b'z' as u16).contains(&u) { u - 32 } else { u }).collect() };
    let (fa, fb) = (fold(a), fold(b));
    match fa.cmp(&fb) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// `CompareWithPrioritySet(prioritySet, typeOne, typeTwo)`: types outside the set (or negative) are equal to each
/// other and after the listed ones.
pub fn compare_with_priority_set(set: &IdSet, type_one: i32, type_two: i32) -> i32 {
    if type_one < 0 || type_two < 0 {
        return 0;
    }
    let (p1, p2) = (set.get(type_one), set.get(type_two));
    if p1 >= 0 && p2 < 0 {
        return -1;
    }
    if p1 < 0 && p2 >= 0 {
        return 1;
    }
    if p1 < 0 && p2 < 0 {
        return 0;
    }
    cmp_i32(p1, p2)
}

/// `Descending` over the four damage layers (`_damageRankings`, 1371): the order of the entries `[melee, ranged,
/// magic, minions]` by damage multiplier, highest first; equal multipliers keep the entry order (index tie-break).
pub fn damage_ranking_order(multipliers: [f32; 4]) -> [usize; 4] {
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&x, &y| {
        let n = cmp_f32(multipliers[y], multipliers[x]);
        if n == 0 {
            x.cmp(&y)
        } else {
            n.cmp(&0)
        }
    });
    order
}

/// `Item.IsAir` on a row.
fn air(r: &ItemRecord) -> bool {
    is_air(r.type_, r.stack)
}

fn turn_to_air(r: &mut ItemRecord, set_defaults: SetDefaultsFn) {
    // Item.TurnToAir: SetDefaults(0) unless the row is already air-typed with no stack.
    if r.type_ != 0 || r.stack != 0 {
        set_defaults(r, 0);
    }
}

/// `Utils.CoinsCount(out _, inv, ignore)`: copper 1, silver 100, gold 10000, platinum 1000000 times the stack, over
/// all slots not in `ignore`. Overflow is never set (as in C#).
pub fn coins_count(inv: &[ItemRecord], ignore: &[usize]) -> i64 {
    let mut num: i64 = 0;
    for (i, r) in inv.iter().enumerate() {
        if ignore.contains(&i) {
            continue;
        }
        let s = r.stack as i64;
        match r.type_ {
            71 => num += s,
            72 => num += s * 100,
            73 => num += s * 10000,
            74 => num += s * 1000000,
            _ => {}
        }
    }
    num
}

/// `Utils.CoinsSplit(count)`: `[copper, silver, gold, platinum]` counts (each coin's own unit).
pub fn coins_split(count: i64) -> [i32; 4] {
    let mut array = [0i32; 4];
    let mut num: i64 = 0;
    let mut num2: i64 = 1000000;
    for k in (0..4).rev() {
        array[k] = ((count - num) / num2) as i32;
        num += array[k] as i64 * num2;
        num2 /= 100;
    }
    array
}

fn is_coin(t: i32) -> bool {
    (71..=74).contains(&t)
}

/// `ItemSorting.SortCoins` (1715). `inv` is the player's inventory (main slots 0..58, the coin slots and the
/// placement slots 0..54). Rewrites the coins as the fewest coin stacks, placing them in the free slots 50..54 first,
/// then 0..50. Returns the coins that did not fit (C# `QuickSpawnItem`s, the caller spawns them as `(type, stack)`).
/// Does nothing when there are not enough coin slots to hold the result (the C# early return).
pub fn sort_coins(inv: &mut [ItemRecord], set_defaults: SetDefaultsFn) -> Vec<(i32, i32)> {
    let count = coins_count(inv, &[58]);
    let mut array = coins_split(count);
    let mut num: i32 = 0;
    for &a in array.iter().take(3) {
        let mut num2 = a;
        while num2 > 0 {
            num2 -= 99;
            num += 1;
        }
    }
    let mut num3 = array[3];
    while num3 > COMMON_MAX_STACK {
        num3 -= COMMON_MAX_STACK;
        num += 1;
    }
    let num4 = (0..58).filter(|&j| is_coin(inv[j].type_) && inv[j].stack > 0).count() as i32;
    if num4 < num {
        return Vec::new();
    }
    for k in 0..58 {
        if is_coin(inv[k].type_) && inv[k].stack > 0 {
            turn_to_air(&mut inv[k], set_defaults);
        }
    }
    let mut tries = 100;
    loop {
        let num6 = match (0..4).rev().find(|&i| array[i] > 0) {
            Some(i) => i,
            None => break,
        };
        let mut num8 = array[num6];
        if num6 == 3 && num8 > COMMON_MAX_STACK {
            num8 = COMMON_MAX_STACK;
        }
        let mut placed = false;
        for l in 50..54 {
            if air(&inv[l]) {
                set_defaults(&mut inv[l], 71 + num6 as i32);
                inv[l].stack = num8;
                array[num6] -= num8;
                placed = true;
                break;
            }
        }
        if !placed {
            for m in 0..50 {
                if air(&inv[m]) {
                    set_defaults(&mut inv[m], 71 + num6 as i32);
                    inv[m].stack = num8;
                    array[num6] -= num8;
                    break;
                }
            }
        }
        tries -= 1;
        if tries > 0 {
            continue;
        }
        let mut overflow = Vec::new();
        for num9 in (0..4).rev() {
            if array[num9] > 0 {
                overflow.push((71 + num9 as i32, array[num9]));
            }
        }
        return overflow;
    }
    Vec::new()
}

/// `RefillItemStack(inv, itemToRefill, loopStartIndex, loopEndIndex)` with the target as a slot index. Adds stacks of
/// the target's type from `start..end` into the target up to its max stack. The target itself is skipped: in C# it is
/// only ever in the loop range when it is favorited, and a favorited row is never taken.
pub fn refill_item_stack(inv: &mut [ItemRecord], target: usize, start: usize, end: usize, set_defaults: SetDefaultsFn) {
    let mut num = inv[target].max_stack - inv[target].stack;
    if num <= 0 {
        return;
    }
    for i in start..end {
        if i == target {
            continue;
        }
        let item = inv[i];
        if item.stack >= 1 && item.type_ == inv[target].type_ && item.favorited == 0 {
            let mut num2 = item.stack;
            if num2 > num {
                num2 = num;
            }
            num -= num2;
            inv[target].stack += num2;
            inv[i].stack -= num2;
            if inv[i].stack <= 0 {
                turn_to_air(&mut inv[i], set_defaults);
            }
            if num <= 0 {
                break;
            }
        }
    }
}

/// `TrySlidingUp(inv, slot, minimumIndex)`: swaps the slot with the first air slot in `min..slot`.
pub fn try_sliding_up(inv: &mut [ItemRecord], slot: usize, minimum_index: usize) {
    for i in minimum_index..slot {
        if air(&inv[i]) {
            inv.swap(i, slot);
            break;
        }
    }
}

/// `ClearAmmoSlotSpaces` (1694): tops up the ammo slots 54..58 from the later ammo slots (or from all of them for a
/// favorited slot), then slides the ammo up.
pub fn clear_ammo_slot_spaces(inv: &mut [ItemRecord], set_defaults: SetDefaultsFn) {
    for i in 54..58 {
        let item = inv[i];
        if !air(&item) && item.ammo != 0 && item.stack < item.max_stack {
            let loop_start = if item.favorited != 0 { 54 } else { i + 1 };
            refill_item_stack(inv, i, loop_start, 58, set_defaults);
        }
    }
    for j in 54..58 {
        if inv[j].type_ > 0 && inv[j].favorited == 0 {
            try_sliding_up(inv, j, 54);
        }
    }
}

/// `FillAmmoFromInventory` (1632). Returns the slots that get `ItemSlot.SetGlow(i, 0.31f, chest: false)`, in call
/// order (54..58); the glow is presentation and the caller plays it.
pub fn fill_ammo_from_inventory(inv: &mut [ItemRecord], set_defaults: SetDefaultsFn) -> Vec<usize> {
    let glow: Vec<usize> = (54..58).collect();
    let mut accepted: Vec<i32> = Vec::new();
    let mut empty: Vec<usize> = Vec::new();
    for i in 54..58 {
        if air(&inv[i]) {
            empty.push(i);
        } else if inv[i].ammo != 0 {
            let t = inv[i].type_;
            if !accepted.contains(&t) {
                accepted.push(t);
            }
            refill_item_stack(inv, i, 0, 50, set_defaults);
        }
    }
    if empty.is_empty() {
        return glow;
    }
    for j in 0..50 {
        let item = inv[j];
        let item_type = item.type_;
        if item.stack >= 1 && can_fill_empty_ammo_slot(&item) && accepted.contains(&item_type) && item.favorited == 0 {
            let num = empty.remove(0);
            inv.swap(j, num);
            refill_item_stack(inv, num, 0, 50, set_defaults);
            if empty.is_empty() {
                break;
            }
        }
    }
    if empty.is_empty() {
        return glow;
    }
    for k in 0..50 {
        let item = inv[k];
        if item.stack >= 1 && can_fill_empty_ammo_slot(&item) && fits_ammo_slot(&item) && item.favorited == 0 {
            let num2 = empty.remove(0);
            inv.swap(k, num2);
            refill_item_stack(inv, num2, 0, 50, set_defaults);
            if empty.is_empty() {
                break;
            }
        }
    }
    glow
}

/// `SortAmmo` (1626): `ClearAmmoSlotSpaces` then `FillAmmoFromInventory`. Returns the glow slots of the fill.
pub fn sort_ammo(inv: &mut [ItemRecord], set_defaults: SetDefaultsFn) -> Vec<usize> {
    clear_ammo_slot_spaces(inv, set_defaults);
    fill_ammo_from_inventory(inv, set_defaults)
}

/// `MemoryStamp`: the type, stack and prefix that `SortInventory(Chest...)` compares before and after the sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryStamp {
    pub item_type: i32,
    pub stack: i32,
    pub prefix: i32,
}

impl MemoryStamp {
    /// `new MemoryStamp(item)`.
    pub fn of(r: &ItemRecord) -> Self {
        MemoryStamp { item_type: r.type_, stack: r.stack, prefix: r.prefix as i32 }
    }
}

/// The slots whose stamp changed (`SortInventory(Chest...)` sends message 32 for each, when `withSync` and netMode 1).
pub fn changed_slots(pre: &[MemoryStamp], post: &[MemoryStamp]) -> Vec<usize> {
    pre.iter().zip(post.iter()).enumerate().filter(|(_, (a, b))| a != b).map(|(k, _)| k).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of type `t` with the vanilla air-type defaults for the slots the predicates read.
    fn row(t: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = if t == 0 { 0 } else { 1 };
        r.max_stack = 1;
        r.mount_type = -1;
        r.create_tile = -1;
        r.create_wall = 0;
        r.rare = 0;
        r
    }

    struct Fake {
        hook: i32,
    }

    impl SortLookups for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn proj_hook(&self, p: i32) -> bool {
            p == self.hook
        }
        fn light_pet(&self, _b: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _b: i32) -> bool {
            false
        }
        fn mount_cart(&self, _m: i32) -> bool {
            false
        }
        fn tile_frame_important(&self, _t: i32) -> bool {
            false
        }
    }

    /// Only the type and stack: the defaults closure for the sort helpers (SetDefaults keeps the rest).
    fn plain_defaults(r: &mut ItemRecord, t: i32) {
        r.type_ = t;
        r.stack = if t == 0 { 0 } else { 1 };
        r.max_stack = if (71..=74).contains(&t) { COMMON_MAX_STACK } else { 100 };
    }

    fn member_layer(r: &ItemRecord) -> Option<Layer> {
        let lk = Fake { hook: 7 };
        Layer::ALL.iter().copied().find(|&l| in_layer(l, r, r, &lk))
    }

    #[test]
    fn layer_table_has_52_layers_in_setup_order() {
        assert_eq!(Layer::ALL.len(), LAYER_COUNT);
        assert_eq!(Layer::ALL[0].name(), "Weapons - Melee");
        assert_eq!(Layer::ALL[6].name(), "Tools - Picksaws");
        assert_eq!(Layer::ALL[17].name(), "Weapons - Ammo Leftovers");
        assert_eq!(Layer::ALL[51].name(), "Last - Trash");
    }

    #[test]
    fn melee_sword_is_melee() {
        let mut r = row(1);
        r.damage = 10;
        r.melee = 1;
        assert_eq!(member_layer(&r), Some(Layer::WeaponsMelee));
    }

    #[test]
    fn ammo_with_damage_skips_the_weapon_layers_and_is_weapons_ammo() {
        let mut r = row(1);
        r.damage = 5;
        r.ammo = 1;
        r.ranged = 1;
        assert_eq!(member_layer(&r), Some(Layer::WeaponsAmmo));
    }

    #[test]
    fn pick_and_axe_is_picksaw_and_not_a_pickaxe() {
        let mut r = row(1);
        r.pick = 35;
        r.axe = 10;
        assert_eq!(member_layer(&r), Some(Layer::ToolsPicksaws));
        let mut p = row(1);
        p.pick = 35;
        assert_eq!(member_layer(&p), Some(Layer::ToolsPickaxes));
    }

    #[test]
    fn healing_potion_is_life_and_the_mushroom_is_its_own_layer() {
        let mut p = row(1);
        p.consumable = 1;
        p.heal_life = 20;
        assert_eq!(member_layer(&p), Some(Layer::PotionsLife));
        let mut m = row(5);
        m.consumable = 1;
        assert_eq!(member_layer(&m), Some(Layer::PotionsJustTheMushroom));
    }

    #[test]
    fn grapple_projectile_is_equip_grapple() {
        let mut r = row(1);
        r.shoot = 7;
        r.head_slot = -1;
        r.body_slot = -1;
        r.leg_slot = -1;
        assert_eq!(member_layer(&r), Some(Layer::EquipGrapple));
    }

    #[test]
    fn plain_record_with_no_material_fields_is_trash() {
        let mut r = row(1);
        r.head_slot = -1;
        r.body_slot = -1;
        r.leg_slot = -1;
        r.rare = -1;
        assert_eq!(member_layer(&r), Some(Layer::LastTrash));
    }

    #[test]
    fn setup_white_lists_uses_the_first_matching_layer_and_last_trash_takes_the_rest() {
        // netDefaults(-48..=-1) gives real positive types in vanilla; the test uses air rows (type 0) for them.
        let mut records = Vec::new();
        for k in 0..(2 + TYPE_OFFSET + 1) {
            let t = (k - TYPE_OFFSET).max(0);
            let mut r = row(t);
            r.head_slot = -1;
            r.body_slot = -1;
            r.leg_slot = -1;
            r.rare = -1;
            records.push(r);
        }
        records[(1 + TYPE_OFFSET) as usize].damage = 10;
        records[(1 + TYPE_OFFSET) as usize].melee = 1;
        records[(2 + TYPE_OFFSET) as usize].consumable = 1;
        records[(2 + TYPE_OFFSET) as usize].heal_life = 20;
        let lk = Fake { hook: 7 };
        let lists = setup_white_lists(&lk, &records, 6196).expect("no unmatched item");
        assert_eq!(lists.members.len(), LAYER_COUNT);
        assert_eq!(lists.members[0], vec![1]);
        assert_eq!(lists.members[Layer::PotionsLife as usize], vec![2]);
        assert_eq!(get_sorting_layer(&lists, 1), Some("Weapons - Melee"));
        assert_eq!(get_sorting_layer_index(&lists, 1), 0);
        assert_eq!(get_sorting_layer_index(&lists, 2), Layer::PotionsLife as usize);
        assert_eq!(get_sorting_layer(&lists, 9999), None);
        let trash = &lists.members[Layer::LastTrash as usize];
        assert!(trash.contains(&0) && !trash.contains(&1) && !trash.contains(&2));
        assert!(lists.members[Layer::LastNotTrash as usize].is_empty());
    }

    #[test]
    fn validate_keeps_only_listed_types() {
        let types = [5, 7, 9, 7];
        assert_eq!(validate_indexes(&[0, 1, 2, 3], &types, &[7, 9]), vec![1, 2, 3]);
        assert!(validate_indexes(&[0], &types, &[]).is_empty());
    }

    #[test]
    fn stable_sort_breaks_ties_by_index() {
        let mut list = vec![3usize, 1, 2];
        sort_indices_stable(&mut list, |x, y| cmp_i32([0, 1, 1, 0][x] as i32, [0, 1, 1, 0][y] as i32));
        // keys: index 0 -> 0, 1 -> 1, 2 -> 1, 3 -> 0: ties by index ascending.
        assert_eq!(list, vec![3, 1, 2]);
        let mut list2 = vec![3usize, 1, 2];
        sort_indices_stable(&mut list2, |_, _| 0);
        assert_eq!(list2, vec![1, 2, 3]);
    }

    #[test]
    fn csharp_compare_helpers() {
        assert_eq!(cmp_i32(4, 9), -1);
        assert_eq!(cmp_i32(9, 9), 0);
        assert_eq!(cmp_f32(f32::NAN, 1.0), -1);
        assert_eq!(cmp_f32(1.0, f32::NAN), 1);
        assert_eq!(cmp_f32(f32::NAN, f32::NAN), 0);
        assert_eq!(cmp_f32(-0.0, 0.0), 0);
        assert_eq!(cmp_names_ordinal_ignore_case("abc", "ABD"), -1);
        assert_eq!(cmp_names_ordinal_ignore_case("Ab", "aB"), 0);
        assert_eq!(cmp_names_ordinal_ignore_case("a", "ab"), -1);
    }

    #[test]
    fn priority_set_compare_matches_the_csharp_branches() {
        let set = IdSet { default: -1, entries: &[(10, 3), (11, 1)] };
        assert_eq!(compare_with_priority_set(&set, 10, 11), 1);
        assert_eq!(compare_with_priority_set(&set, 10, 99), -1);
        assert_eq!(compare_with_priority_set(&set, 99, 10), 1);
        assert_eq!(compare_with_priority_set(&set, 99, 98), 0);
        assert_eq!(compare_with_priority_set(&set, -1, 10), 0);
    }

    #[test]
    fn damage_ranking_is_descending_with_entry_order_on_ties() {
        // melee 1.0, ranged 1.5, magic 1.5, minions 0.5 -> ranged, magic, melee, minions.
        assert_eq!(damage_ranking_order([1.0, 1.5, 1.5, 0.5]), [1, 2, 0, 3]);
    }

    #[test]
    fn memory_stamp_reports_changed_slots() {
        let a = MemoryStamp { item_type: 1, stack: 1, prefix: 0 };
        let b = MemoryStamp { item_type: 1, stack: 2, prefix: 0 };
        let c = MemoryStamp { item_type: 1, stack: 1, prefix: 3 };
        assert_eq!(changed_slots(&[a, a, a, a, a], &[a, a, b, a, c]), vec![2, 4]);
    }

    #[test]
    fn coins_split_and_count_by_hand() {
        // 360 copper = 3 silver and 60 copper; 1,000,000 is one platinum.
        assert_eq!(coins_split(360), [60, 3, 0, 0]);
        assert_eq!(coins_split(1000000), [0, 0, 0, 1]);
        let mut inv = vec![row(0); 59];
        inv[0].type_ = 71;
        inv[0].stack = 150;
        inv[1].type_ = 72;
        inv[1].stack = 2;
        inv[58].type_ = 74;
        inv[58].stack = 1;
        assert_eq!(coins_count(&inv, &[58]), 150 + 200);
    }

    #[test]
    fn sort_coins_does_nothing_without_enough_coin_slots() {
        let mut inv = vec![row(0); 59];
        inv[0].type_ = 71;
        inv[0].stack = 150; // 150 copper = 1 silver + 50 copper = 2 stacks, but only 1 coin slot.
        let before = inv.clone();
        assert!(sort_coins(&mut inv, &plain_defaults).is_empty());
        assert_eq!(inv, before);
    }

    #[test]
    fn sort_coins_merges_into_the_fewest_stacks_in_the_top_free_slots() {
        let mut inv = vec![row(0); 59];
        inv[0].type_ = 71;
        inv[0].stack = 150;
        inv[1].type_ = 71;
        inv[1].stack = 10;
        inv[2].type_ = 72;
        inv[2].stack = 2;
        // 360 copper: [60 copper, 3 silver]. Placement: silver first into slot 50, then copper into 51.
        let overflow = sort_coins(&mut inv, &plain_defaults);
        assert!(overflow.is_empty());
        assert_eq!((inv[50].type_, inv[50].stack), (72, 3));
        assert_eq!((inv[51].type_, inv[51].stack), (71, 60));
        assert!(inv[0].type_ == 0 && inv[0].stack == 0 && inv[1].type_ == 0 && inv[2].type_ == 0);
    }

    #[test]
    fn sort_coins_spawns_the_overflow_when_no_slot_is_free() {
        let mut inv = vec![row(1); 59];
        for k in 54..58 {
            inv[k].type_ = 71;
            inv[k].stack = 50;
        }
        // 200 copper = 2 silver; slots 0..54 are full, so 100 tries fail and the silver is spawned.
        let overflow = sort_coins(&mut inv, &plain_defaults);
        assert_eq!(overflow, vec![(72, 2)]);
        for k in 54..58 {
            assert_eq!({inv[k].type_}, 0);
        }
    }

    #[test]
    fn fill_ammo_stacks_into_the_ammo_slot_and_returns_the_glow_slots() {
        let mut inv = vec![row(0); 59];
        inv[55] = row(10);
        inv[55].stack = 5;
        inv[55].max_stack = 100;
        inv[55].ammo = 1;
        inv[0] = row(10);
        inv[0].stack = 4;
        inv[0].max_stack = 100;
        inv[0].ammo = 1;
        let glow = fill_ammo_from_inventory(&mut inv, &plain_defaults);
        assert_eq!(glow, vec![54, 55, 56, 57]);
        assert_eq!({inv[55].stack}, 9);
        assert_eq!({inv[0].type_}, 0);
    }

    #[test]
    fn fill_ammo_moves_a_fitting_stack_into_an_empty_ammo_slot() {
        let mut inv = vec![row(0); 59];
        inv[3] = row(10);
        inv[3].stack = 6;
        inv[3].max_stack = 100;
        inv[3].ammo = 1;
        fill_ammo_from_inventory(&mut inv, &plain_defaults);
        assert_eq!((inv[54].type_, inv[54].stack), (10, 6));
        assert_eq!({inv[3].type_}, 0);
    }

    #[test]
    fn clear_ammo_slot_spaces_tops_up_and_slides_up() {
        let mut inv = vec![row(0); 59];
        inv[54] = row(10);
        inv[54].stack = 2;
        inv[54].max_stack = 100;
        inv[54].ammo = 1;
        inv[56] = row(10);
        inv[56].stack = 3;
        inv[56].max_stack = 100;
        inv[56].ammo = 1;
        clear_ammo_slot_spaces(&mut inv, &plain_defaults);
        assert_eq!({inv[54].stack}, 5);
        assert_eq!({inv[56].type_}, 0);

        let mut slide = vec![row(0); 59];
        slide[55] = row(10);
        slide[55].ammo = 1;
        slide[55].max_stack = 100;
        clear_ammo_slot_spaces(&mut slide, &plain_defaults);
        assert_eq!({slide[54].type_}, 10);
        assert_eq!({slide[55].type_}, 0);
    }

    #[test]
    fn refill_item_stack_caps_at_max_stack() {
        let mut inv = vec![row(0); 59];
        inv[57] = row(10); // the target
        inv[57].stack = 98;
        inv[57].max_stack = 100;
        inv[0] = row(10);
        inv[0].stack = 5;
        inv[0].max_stack = 100;
        refill_item_stack(&mut inv, 57, 0, 58, &plain_defaults);
        assert_eq!({inv[57].stack}, 100);
        assert_eq!({inv[0].stack}, 3);
    }
}
