//! Native `ItemSorting`, part 2 (plan 70, 8d2e E2-2). Vanilla: `pristine/Terraria/UI/ItemSorting.cs`: the 52 layer
//! comparators (39-1140), `SortIndicesStable` (1142), `CompareWithPrioritySet` (1155, in `item_sorting`),
//! `AddSortingPrioritiesBasedOnPlayerDamage` (1356), `SetupSortingPriorities` (1381), `Sort` (1436), `SortInventory()`
//! (1560), `SortChest` (1573), `SortInventory(Chest, withSync, withFeedback)` (1599).
//!
//! Pure functions over rows. Each entry takes the rows by reference and returns a new row order plus the effects:
//! glow (`ItemSlot.SetGlow`, presentation), overflow spawns (`QuickSpawnItem` from `SortCoins`) and the sync slots
//! (`NetMessage.SendData(32, ...)`). Nothing is played, spawned or sent here; the caller does that (E2-3).
//!
//! Every comparator goes through `sort_indices_stable`, which breaks ties by the slot index, as C#'s
//! `SortIndicesStable` does. So no comparator in this file lacks the index tie-break; `compare_layer` returns 0 for
//! equal keys and the caller's sort adds the index.
//!
//! Decisions recorded in plan 70 "8d2e E2-2 status": the white lists are computed at run time (`setup_white_lists`
//! over the caller's default records); `OriginalRarity`, `OriginalDamage` and `OriginalDefense` are the type's default
//! record's `rare`, `damage` and `defense` (`records[type + 48]`); names are ASCII only, and a sorted name with
//! non-ASCII characters returns `SortError::Unsupported` before anything is written.

use crate::content_sets::buff::SORTING_PRIORITY_FOOD_BUFFS;
use crate::item::id_sets::{
    IdSet, IS_BASIC_FISH, IS_FISHING_CRATE, SORTING_PRIORITY_EXTRACTIBLES, SORTING_PRIORITY_MATERIALS,
    SORTING_PRIORITY_MISC_ACORNS, SORTING_PRIORITY_MISC_BOSS_BAGS, SORTING_PRIORITY_MISC_GEMS,
    SORTING_PRIORITY_MISC_HERBS_AND_SEEDS, SORTING_PRIORITY_MISC_IMPORTANTS, SORTING_PRIORITY_PAINTING,
    SORTING_PRIORITY_POTIONS_BUFFS, SORTING_PRIORITY_POTIONS_DYE_MATERIAL, SORTING_PRIORITY_ROPES,
    SORTING_PRIORITY_TERRAFORMING, SORTING_PRIORITY_TOOLS_FISHING, SORTING_PRIORITY_TOOLS_GOLF,
    SORTING_PRIORITY_TOOLS_INSTRUMENTS, SORTING_PRIORITY_TOOLS_KEYS, SORTING_PRIORITY_TOOLS_KITES,
    SORTING_PRIORITY_TOOLS_MISC, SORTING_PRIORITY_WEAPONS_RANGED, SORTING_PRIORITY_WIRING,
};
use crate::item::stacking::can_stack;
use crate::item_record::ItemRecord;
use crate::item_sorting::{
    changed_slots, cmp_i32, cmp_names_ordinal_ignore_case, compare_with_priority_set, damage_ranking_order, in_layer,
    sort_ammo, sort_coins, sort_indices_stable, MemoryStamp, SetDefaultsFn, SortLookups,
    WhiteLists, Layer, LAYER_COUNT, TYPE_OFFSET,
};

/// `BuffID.Count` (the bound of the food-buff comparison). `npc.rs` records 401; not re-read from the pristine enum.
pub const BUFF_ID_COUNT: i32 = 401;

/// The inventory length the player sort needs (`Player.inventory`, slot 58 is the trash slot).
pub const INVENTORY_LEN: usize = 59;

/// The slots `SortInventory()` does not sort: the hotbar 0..=9 and the coin, ammo and trash slots 50..=58.
pub const INVENTORY_IGNORE: [usize; 19] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 50, 51, 52, 53, 54, 55, 56, 57, 58];

/// `ItemSlot.SetGlow(i, 0.31f, chest: false)` in `FillAmmoFromInventory`.
const AMMO_GLOW: f32 = 0.31;

/// The rows and lookups the sort reads. `records[k]` is `netDefaults(k - 48)` and `names[k]` the item name of that
/// type, both with the `type + 48` index of `SetupWhiteLists`.
pub struct SortTables<'a> {
    pub records: &'a [ItemRecord],
    pub names: &'a [String],
    pub white: &'a WhiteLists,
    pub lk: &'a dyn SortLookups,
}

/// One `ItemSlot.SetGlow(slot, value, chest)` call, in call order.
#[derive(Clone, Debug, PartialEq)]
pub struct GlowEffect {
    pub slot: usize,
    pub value: f32,
    pub chest: bool,
}

/// The effects of one sort, in the order vanilla produces them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SortEffects {
    pub glow: Vec<GlowEffect>,
    /// `(type, stack)` pairs `SortCoins` spawns with `QuickSpawnItem` (the coins that did not fit).
    pub overflow_spawns: Vec<(i32, i32)>,
    /// Slots whose stamp changed, for message 32 (`NetMessage.SendData(32, ..., chest, slot)`).
    pub sync_slots: Vec<usize>,
}

/// The new row order and the effects.
#[derive(Clone, Debug, PartialEq)]
pub struct SortOutput {
    pub rows: Vec<ItemRecord>,
    pub effects: SortEffects,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SortError {
    /// A sorted name has non-ASCII characters (the ordinal ignore-case compare is ASCII only here).
    Unsupported(String),
    /// A state vanilla would throw on (an item in no layer; `_sort_counts[0]` runs out).
    Invariant(String),
    /// The caller's rows or tables do not fit the tables (a type outside the defaults table, a short inventory).
    BadInput(String),
}

/// The rows, the defaults and the names as the comparators see them.
pub struct SortCtx<'a> {
    pub rows: &'a [ItemRecord],
    pub records: &'a [ItemRecord],
    pub names: &'a [String],
}

impl<'a> SortCtx<'a> {
    fn row(&self, i: usize) -> &ItemRecord {
        &self.rows[i]
    }

    /// `ContentSamples.ItemsByType[type]` for the row's type (the `OriginalRarity`, `OriginalDamage`, `OriginalDefense`).
    fn defaults(&self, i: usize) -> &ItemRecord {
        &self.records[(self.rows[i].type_ + TYPE_OFFSET) as usize]
    }

    fn name(&self, i: usize) -> &str {
        &self.names[(self.rows[i].type_ + TYPE_OFFSET) as usize]
    }
}

/// `a.CompareTo(b)` on a row value, then `then`: the next key only when this one ties (C# `if (num == 0)`).
fn then(first: i32, next: impl FnOnce() -> i32) -> i32 {
    if first == 0 {
        next()
    } else {
        first
    }
}

/// C# `bool.CompareTo`: false sorts before true.
fn bool_cmp(a: bool, b: bool) -> i32 {
    cmp_i32(a as i32, b as i32)
}

/// `inv[y].OriginalRarity.CompareTo(inv[x].OriginalRarity)`: highest rarity first.
fn rarity_desc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(c.defaults(y).rare, c.defaults(x).rare)
}

/// `inv[y].OriginalDamage.CompareTo(inv[x].OriginalDamage)`: highest first.
fn damage_desc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(c.defaults(y).damage, c.defaults(x).damage)
}

/// `inv[y].OriginalDefense.CompareTo(inv[x].OriginalDefense)`: highest first.
fn defense_desc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(c.defaults(y).defense, c.defaults(x).defense)
}

/// `inv[y].stack.CompareTo(inv[x].stack)`: largest stack first.
fn stack_desc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(c.row(y).stack, c.row(x).stack)
}

/// `inv[x].type.CompareTo(inv[y].type)`: lowest type first.
fn type_asc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(c.row(x).type_, c.row(y).type_)
}

/// `Set[x.type].CompareTo(Set[y.type])`: lowest priority first.
fn set_asc(set: &IdSet, c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(set.get(c.row(x).type_), set.get(c.row(y).type_))
}

/// `Set[y.type].CompareTo(Set[x.type])`: highest priority first.
fn set_desc(set: &IdSet, c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_i32(set.get(c.row(y).type_), set.get(c.row(x).type_))
}

/// `CompareWithPrioritySet(set, x.type, y.type)`.
fn prio(set: &IdSet, c: &SortCtx, x: usize, y: usize) -> i32 {
    compare_with_priority_set(set, c.row(x).type_, c.row(y).type_)
}

/// `string.Compare(inv[x].Name, inv[y].Name, OrdinalIgnoreCase)`.
fn name_asc(c: &SortCtx, x: usize, y: usize) -> i32 {
    cmp_names_ordinal_ignore_case(c.name(x), c.name(y))
}

/// The comparator of one layer: `compare_layer(layer, c, x, y)` is the C# lambda of that layer, for slots `x` and `y`.
/// Every key is written in the order of the C# lambda; `then` moves to the next key only on a tie.
pub fn compare_layer(layer: Layer, c: &SortCtx, x: usize, y: usize) -> i32 {
    use Layer::*;
    let a = c.row(x);
    let b = c.row(y);
    match layer {
        WeaponsMelee | WeaponsMagic | WeaponsMinions | WeaponsAssorted | WeaponsAmmo | ToolsAmmoLeftovers => {
            then(rarity_desc(c, x, y), || damage_desc(c, x, y))
        }
        WeaponsRanged => then(
            then(prio(&SORTING_PRIORITY_WEAPONS_RANGED, c, x, y), || rarity_desc(c, x, y)),
            || damage_desc(c, x, y),
        ),
        ToolsPicksaws | ToolsPickaxes => cmp_i32(a.pick, b.pick),
        ToolsHamaxes | ToolsAxes => cmp_i32(a.axe, b.axe),
        ToolsHammers => cmp_i32(a.hammer, b.hammer),
        ToolsTerraforming => then(set_asc(&SORTING_PRIORITY_TERRAFORMING, c, x, y), || stack_desc(c, x, y)),
        ToolsFishing => {
            let n = prio(&SORTING_PRIORITY_TOOLS_FISHING, c, x, y);
            let n = then(n, || cmp_i32(b.fishing_pole, a.fishing_pole));
            let n = then(n, || cmp_i32(b.bait, a.bait));
            let n = then(n, || bool_cmp(b.quest_item != 0, a.quest_item != 0));
            let n = then(n, || {
                if b.type_ >= 0 && a.type_ >= 0 {
                    then(
                        bool_cmp(IS_FISHING_CRATE.get(b.type_) != 0, IS_FISHING_CRATE.get(a.type_) != 0),
                        || bool_cmp(IS_BASIC_FISH.get(b.type_) != 0, IS_BASIC_FISH.get(a.type_) != 0),
                    )
                } else {
                    0
                }
            });
            let n = then(n, || rarity_desc(c, x, y));
            then(n, || stack_desc(c, x, y))
        }
        ToolsGolf => then(
            then(set_asc(&SORTING_PRIORITY_TOOLS_GOLF, c, x, y), || rarity_desc(c, x, y)),
            || stack_desc(c, x, y),
        ),
        ToolsInstruments => then(
            then(set_asc(&SORTING_PRIORITY_TOOLS_INSTRUMENTS, c, x, y), || rarity_desc(c, x, y)),
            || stack_desc(c, x, y),
        ),
        ToolsKeys => then(
            then(set_asc(&SORTING_PRIORITY_TOOLS_KEYS, c, x, y), || rarity_desc(c, x, y)),
            || stack_desc(c, x, y),
        ),
        ToolsKites => then(
            then(set_asc(&SORTING_PRIORITY_TOOLS_KITES, c, x, y), || rarity_desc(c, x, y)),
            || stack_desc(c, x, y),
        ),
        ToolsMisc => then(
            then(set_asc(&SORTING_PRIORITY_TOOLS_MISC, c, x, y), || rarity_desc(c, x, y)),
            || stack_desc(c, x, y),
        ),
        ArmorCombat => then(then(rarity_desc(c, x, y), || defense_desc(c, x, y)), || type_asc(c, x, y)),
        ArmorVanity => then(rarity_desc(c, x, y), || type_asc(c, x, y)),
        ArmorAccessories => then(
            then(
                then(cmp_i32(a.vanity as i32, b.vanity as i32), || rarity_desc(c, x, y)),
                || defense_desc(c, x, y),
            ),
            || type_asc(c, x, y),
        ),
        EquipGrapple | EquipMount | EquipCart | EquipLightPet | EquipVanityPet => {
            then(rarity_desc(c, x, y), || type_asc(c, x, y))
        }
        PotionsDyes => then(
            then(
                then(rarity_desc(c, x, y), || cmp_i32(b.dye as i32, a.dye as i32)),
                || prio(&SORTING_PRIORITY_POTIONS_DYE_MATERIAL, c, x, y),
            ),
            || stack_desc(c, x, y),
        ),
        PotionsHairDyes => then(
            then(rarity_desc(c, x, y), || cmp_i32(b.hair_dye as i32, a.hair_dye as i32)),
            || stack_desc(c, x, y),
        ),
        PotionsLife | PotionsElixirs => then(cmp_i32(b.heal_life, a.heal_life), || stack_desc(c, x, y)),
        PotionsJustTheMushroom | MiscJustTheGlowingMushroom => stack_desc(c, x, y),
        PotionsMana => then(cmp_i32(b.heal_mana, a.heal_mana), || stack_desc(c, x, y)),
        PotionsBuffs => then(
            then(
                then(prio(&SORTING_PRIORITY_POTIONS_BUFFS, c, x, y), || rarity_desc(c, x, y)),
                || type_asc(c, x, y),
            ),
            || stack_desc(c, x, y),
        ),
        PotionsFood => {
            // `buffType` of y in range selects the food priority of y against x (as C#; x out of range reads the
            // set default here, where C# would throw: unreachable for valid buff ids).
            let n = if b.buff_type >= 0 && b.buff_type < BUFF_ID_COUNT {
                cmp_i32(SORTING_PRIORITY_FOOD_BUFFS.get(b.buff_type), SORTING_PRIORITY_FOOD_BUFFS.get(a.buff_type))
            } else {
                0
            };
            let n = then(n, || rarity_desc(c, x, y));
            let n = then(n, || type_asc(c, x, y));
            then(n, || stack_desc(c, x, y))
        }
        MiscValuables => then(set_asc(&SORTING_PRIORITY_MISC_IMPORTANTS, c, x, y), || stack_desc(c, x, y)),
        MiscPainting => {
            let n = set_desc(&SORTING_PRIORITY_PAINTING, c, x, y);
            let n = then(n, || cmp_i32(a.paint as i32, b.paint as i32));
            let n = then(n, || cmp_i32(a.paint_coating as i32, b.paint_coating as i32));
            then(n, || stack_desc(c, x, y))
        }
        MiscWiring => {
            let n = set_desc(&SORTING_PRIORITY_WIRING, c, x, y);
            let n = then(n, || rarity_desc(c, x, y));
            let n = then(n, || cmp_i32(b.type_, a.type_));
            then(n, || stack_desc(c, x, y))
        }
        MiscMaterials => then(set_desc(&SORTING_PRIORITY_MATERIALS, c, x, y), || stack_desc(c, x, y)),
        MiscRopes => then(set_desc(&SORTING_PRIORITY_ROPES, c, x, y), || stack_desc(c, x, y)),
        MiscHerbsAndSeeds => {
            then(set_desc(&SORTING_PRIORITY_MISC_HERBS_AND_SEEDS, c, x, y), || stack_desc(c, x, y))
        }
        MiscAcorns => then(set_desc(&SORTING_PRIORITY_MISC_ACORNS, c, x, y), || stack_desc(c, x, y)),
        MiscGems => then(set_desc(&SORTING_PRIORITY_MISC_GEMS, c, x, y), || stack_desc(c, x, y)),
        MiscBossBags => {
            // The one bag layer that is ascending on the set (`[x].CompareTo([y])`).
            let n = set_asc(&SORTING_PRIORITY_MISC_BOSS_BAGS, c, x, y);
            let n = then(n, || rarity_desc(c, x, y));
            then(n, || stack_desc(c, x, y))
        }
        MiscCritters => then(cmp_i32(a.make_npc as i32, b.make_npc as i32), || stack_desc(c, x, y)),
        MiscExtractinator => then(set_desc(&SORTING_PRIORITY_EXTRACTIBLES, c, x, y), || stack_desc(c, x, y)),
        LastMaterials => {
            let n = rarity_desc(c, x, y);
            let n = then(n, || cmp_i32(b.value, a.value));
            then(n, || stack_desc(c, x, y))
        }
        LastTilesImportant | LastTilesCommon => then(name_asc(c, x, y), || stack_desc(c, x, y)),
        LastNotTrash => {
            let n = rarity_desc(c, x, y);
            let n = then(n, || name_asc(c, x, y));
            then(n, || stack_desc(c, x, y))
        }
        LastTrash => then(cmp_i32(b.value, a.value), || stack_desc(c, x, y)),
    }
}

/// The layers of `SetupSortingPriorities` (1381), in order: the four damage layers first (ranked by the owner's damage
/// multipliers `[melee, ranged, magic, minion]`, `AddSortingPrioritiesBasedOnPlayerDamage`), then the fixed order.
pub fn layer_order(damage: [f32; 4]) -> Vec<Layer> {
    let damage_layers = [Layer::WeaponsMelee, Layer::WeaponsRanged, Layer::WeaponsMagic, Layer::WeaponsMinions];
    let mut list: Vec<Layer> = damage_ranking_order(damage).iter().map(|&k| damage_layers[k]).collect();
    list.extend_from_slice(&FIXED_LAYERS);
    list
}

const FIXED_LAYERS: [Layer; LAYER_COUNT - 4] = [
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

/// One layer's step of `Sort`: the candidates are the remaining slots the live predicate takes (the `Where`, `LastTrash`
/// takes all remaining), then `Validate` keeps the types on the layer's white list, then they leave `remaining` and
/// are sorted by the comparator. The result is the layer's slot list in sorted order.
fn take_layer(layer: Layer, c: &SortCtx, t: &SortTables, remaining: &mut Vec<usize>) -> Vec<usize> {
    let mut cand: Vec<usize> = if layer == Layer::LastTrash {
        remaining.clone()
    } else {
        remaining
            .iter()
            .copied()
            .filter(|&i| in_layer(layer, c.row(i), c.defaults(i), t.lk))
            .collect()
    };
    let members = &t.white.members[layer as usize];
    cand.retain(|&i| members.contains(&{ c.row(i).type_ }));
    remaining.retain(|i| !cand.contains(i));
    sort_indices_stable(&mut cand, |x, y| compare_layer(layer, c, x, y));
    cand
}

/// `Sort(withFeedback, inv, ignoreSlots)` (1436) over `inv`, in place. The stack merge, the layer loop and the placement
/// into the free slots, lowest first. `feedback` is `Some(chest)` when `withFeedback` (the glow's chest flag). On `Err`
/// the slice may be half-written; the public entries work on a copy and return nothing on `Err`.
fn sort_core(
    inv: &mut [ItemRecord],
    ignore: &[usize],
    damage: [f32; 4],
    t: &SortTables,
    feedback: Option<bool>,
    glow: &mut Vec<GlowEffect>,
) -> Result<(), SortError> {
    if t.names.len() != t.records.len() {
        return Err(SortError::BadInput("names and defaults differ in length".into()));
    }
    let layers = layer_order(damage);
    // `_sort_itemsToSort`: slots not ignored, not air, not favorited.
    let mut to_sort: Vec<usize> = (0..inv.len())
        .filter(|&i| !ignore.contains(&i) && inv[i].stack != 0 && inv[i].type_ != 0 && inv[i].favorited == 0)
        .collect();
    for &i in &to_sort {
        let k = inv[i].type_ + TYPE_OFFSET;
        if k < 0 || k as usize >= t.records.len() {
            return Err(SortError::BadInput(format!("slot {i} has type {} outside the defaults table", { inv[i].type_ })));
        }
    }
    // The stack merge (1446-1494). `j--` on a removal re-examines the same j (the C# loop re-runs it).
    let mut j = 0usize;
    while j < to_sort.len() {
        let i2 = to_sort[j];
        if inv[i2].stack >= inv[i2].max_stack {
            j += 1;
            continue;
        }
        let mut num = inv[i2].max_stack - inv[i2].stack;
        let mut removed = false;
        let mut k = j + 1;
        while k < to_sort.len() {
            let i3 = to_sort[k];
            if can_stack(inv[i2].type_, inv[i2].prefix, inv[i3].type_, inv[i3].prefix)
                && inv[i3].stack != inv[i3].max_stack
            {
                let mut num2 = inv[i3].stack;
                if num < num2 {
                    num2 = num;
                }
                inv[i2].stack += num2;
                inv[i3].stack -= num2;
                num -= num2;
                if inv[i3].stack == 0 {
                    inv[i3] = ItemRecord::new_item();
                    to_sort.remove(k);
                    removed = true;
                    break;
                }
                if num == 0 {
                    break;
                }
            }
            k += 1;
        }
        if !removed {
            j += 1;
        }
    }
    // The free slots (1495-1507): the sorted slots, plus the air slots that are not ignored, ascending.
    let mut avail: Vec<usize> = (0..inv.len())
        .filter(|&l| !ignore.contains(&l) && (to_sort.contains(&l) || inv[l].stack == 0 || inv[l].type_ == 0))
        .collect();
    for &i in &to_sort {
        let n = &t.names[(inv[i].type_ + TYPE_OFFSET) as usize];
        if !n.is_ascii() {
            return Err(SortError::Unsupported(format!("item name {n:?} (type {}) is not ASCII", { inv[i].type_ })));
        }
    }
    // The layer loop (1508-1516), on the rows as they are after the merge.
    let mut remaining = to_sort;
    let mut counts: Vec<i32> = Vec::new();
    let mut sorted: Vec<usize> = Vec::new();
    {
        let ctx = SortCtx { rows: &*inv, records: t.records, names: t.names };
        for layer in layers {
            let list = take_layer(layer, &ctx, t, &mut remaining);
            if !list.is_empty() {
                counts.push(list.len() as i32);
            }
            sorted.extend_from_slice(&list);
        }
    }
    if !remaining.is_empty() {
        // Vanilla clears the sorted slots, then the glow loop runs `_sort_counts[0]--` past the end and throws, which
        // loses the cached items. Here the sort declines before any row is written.
        return Err(SortError::Invariant(format!(
            "slots {remaining:?} fit no sorting layer (the live row and its type's white list disagree)"
        )));
    }
    // Clear the sorted slots (1518-1522), then place them lowest free slot first (1523-1540).
    let cache: Vec<ItemRecord> = sorted.iter().map(|&i| inv[i]).collect();
    for &i in &sorted {
        inv[i] = ItemRecord::new_item();
    }
    let num3 = 1.0f32 / counts.len() as f32;
    let mut num4 = num3 / 2.0;
    for item in cache {
        if avail.is_empty() {
            return Err(SortError::Invariant("no free slot for a sorted item".into()));
        }
        let slot = avail[0];
        if let Some(chest) = feedback {
            glow.push(GlowEffect { slot, value: num4, chest });
        }
        if counts.is_empty() {
            return Err(SortError::Invariant("the layer counts ran out".into()));
        }
        counts[0] -= 1;
        if counts[0] == 0 {
            counts.remove(0);
            num4 += num3;
        }
        inv[slot] = item;
        avail.remove(0);
    }
    Ok(())
}

/// `SortInventory()` (1560) for the local player: `HasLockedInventory` and `HasItem(905)` are the caller's answers.
/// Order: `SortCoins` (unless `has_item_905`), `SortAmmo`, then `Sort` over the non-ignored slots with feedback.
/// `player_chest` is `Main.player.chest` (the glow's chest flag is `player_chest != -1`).
pub fn sort_inventory(
    rows: &[ItemRecord],
    t: &SortTables,
    damage: [f32; 4],
    player_chest: i32,
    has_locked_inventory: bool,
    has_item_905: bool,
    set_defaults: SetDefaultsFn,
) -> Result<SortOutput, SortError> {
    let mut inv = rows.to_vec();
    let mut effects = SortEffects::default();
    if has_locked_inventory {
        return Ok(SortOutput { rows: inv, effects });
    }
    if inv.len() < INVENTORY_LEN {
        return Err(SortError::BadInput(format!("inventory has {} rows, needs {INVENTORY_LEN}", inv.len())));
    }
    if !has_item_905 {
        effects.overflow_spawns = sort_coins(&mut inv, set_defaults);
    }
    for slot in sort_ammo(&mut inv, set_defaults) {
        effects.glow.push(GlowEffect { slot, value: AMMO_GLOW, chest: false });
    }
    sort_core(&mut inv, &INVENTORY_IGNORE, damage, t, Some(player_chest != -1), &mut effects.glow)?;
    Ok(SortOutput { rows: inv, effects })
}

/// `SortChest()` (1573) with `SortInventory(Chest, withSync: true, withFeedback: true)` (1599). `rows` is the container
/// the caller resolved from `GetCurrentContainer()` (the world chest or a bank); `player_chest` is `Main.player.chest`;
/// `net_mode` is `Main.netMode`. Sync slots are returned only for a world chest (`player_chest > -1`) on a client.
pub fn sort_container(
    rows: &[ItemRecord],
    t: &SortTables,
    damage: [f32; 4],
    player_chest: i32,
    net_mode: i32,
) -> Result<SortOutput, SortError> {
    let mut inv = rows.to_vec();
    let mut effects = SortEffects::default();
    if player_chest == -1 {
        return Ok(SortOutput { rows: inv, effects });
    }
    let pre: Vec<MemoryStamp> = inv.iter().map(MemoryStamp::of).collect();
    sort_core(&mut inv, &[], damage, t, Some(player_chest != -1), &mut effects.glow)?;
    let post: Vec<MemoryStamp> = inv.iter().map(MemoryStamp::of).collect();
    if net_mode == 1 && player_chest > -1 {
        effects.sync_slots = changed_slots(&pre, &post);
    }
    Ok(SortOutput { rows: inv, effects })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_sorting::setup_white_lists;

    struct Fake;

    impl SortLookups for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn proj_hook(&self, _p: i32) -> bool {
            false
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

    /// A trash-like defaults record of type `t` (rare -1, no layer feature): LastTrash takes it.
    fn rec(t: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = 1;
        r.max_stack = 99;
        r.rare = -1;
        r
    }

    /// The defaults table: index `type + 48`; the types in `custom` replace their trash rows.
    fn make_records(count: i32, custom: &[ItemRecord]) -> Vec<ItemRecord> {
        let mut v: Vec<ItemRecord> = (0..(count + TYPE_OFFSET)).map(|k| rec((k - TYPE_OFFSET).max(0))).collect();
        for c in custom {
            v[(c.type_ + TYPE_OFFSET) as usize] = *c;
        }
        v
    }

    fn make_names(len: usize) -> Vec<String> {
        vec![String::new(); len]
    }

    fn sword(t: i32, damage: i32, rare: i32) -> ItemRecord {
        let mut r = rec(t);
        r.damage = damage;
        r.melee = 1;
        r.rare = rare;
        r
    }

    fn life_potion(t: i32, heal: i32) -> ItemRecord {
        let mut r = rec(t);
        r.consumable = 1;
        r.heal_life = heal;
        r.rare = 0;
        r
    }

    fn air() -> ItemRecord {
        ItemRecord::new_item()
    }

    fn plain_defaults(r: &mut ItemRecord, t: i32) {
        r.type_ = t;
        r.stack = if t == 0 { 0 } else { 1 };
        r.max_stack = 99;
    }

    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed >> 33
    }

    /// Sorted index list of `cands` by the comparator of `layer`, for `rows`.
    fn order(layer: Layer, rows: &[ItemRecord], records: &[ItemRecord], names: &[String], cands: &[usize]) -> Vec<usize> {
        let c = SortCtx { rows, records, names };
        let mut list = cands.to_vec();
        sort_indices_stable(&mut list, |x, y| compare_layer(layer, &c, x, y));
        list
    }

    #[test]
    fn melee_weapons_by_rarity_then_original_damage() {
        let rows = vec![sword(1, 10, 1), sword(2, 20, 1), sword(3, 5, 2)];
        let records = make_records(4, &rows);
        let names = make_names(records.len());
        // rarity 2 first; then the two rarity-1 swords by original damage, highest first.
        assert_eq!(order(Layer::WeaponsMelee, &rows, &records, &names, &[0, 1, 2]), vec![2, 1, 0]);
    }

    #[test]
    fn ranged_weapons_put_the_priority_set_first() {
        let set = &SORTING_PRIORITY_WEAPONS_RANGED;
        let member = set.entries[0].0;
        let plain = (1..).find(|&t| set.get(t) == set.default).expect("a type outside the set");
        let mut a = sword(plain, 50, 5);
        a.ranged = 1;
        a.melee = 0;
        let mut b = sword(member, 1, 0);
        b.ranged = 1;
        b.melee = 0;
        let rows = vec![a, b];
        let records = make_records(member.max(plain) + 1, &rows);
        let names = make_names(records.len());
        // the set member is first even with lower rarity and damage.
        assert_eq!(order(Layer::WeaponsRanged, &rows, &records, &names, &[0, 1]), vec![1, 0]);
    }

    #[test]
    fn armor_by_rarity_then_defense_then_type() {
        let mk = |t: i32, rare: i32, defense: i32| {
            let mut r = rec(t);
            r.body_slot = 0;
            r.rare = rare;
            r.defense = defense;
            r
        };
        let rows = vec![mk(20, 2, 10), mk(21, 2, 15), mk(22, 3, 1)];
        let records = make_records(23, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::ArmorCombat, &rows, &records, &names, &[0, 1, 2]), vec![2, 1, 0]);
    }

    #[test]
    fn accessories_put_non_vanity_first_then_rarity() {
        let mk = |t: i32, vanity: u8, rare: i32| {
            let mut r = rec(t);
            r.accessory = 1;
            r.vanity = vanity;
            r.rare = rare;
            r
        };
        let rows = vec![mk(30, 1, 5), mk(31, 0, 1)];
        let records = make_records(32, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::ArmorAccessories, &rows, &records, &names, &[0, 1]), vec![1, 0]);
    }

    #[test]
    fn pickaxes_ascending_by_pick_power() {
        let mk = |t: i32, pick: i32| {
            let mut r = rec(t);
            r.pick = pick;
            r
        };
        let rows = vec![mk(40, 65), mk(41, 35)];
        let records = make_records(42, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::ToolsPickaxes, &rows, &records, &names, &[0, 1]), vec![1, 0]);
    }

    #[test]
    fn tiles_by_name_ignoring_ascii_case_then_stack() {
        let mk = |t: i32, stack: i32| {
            let mut r = rec(t);
            r.create_tile = 0;
            r.stack = stack;
            r
        };
        let rows = vec![mk(50, 3), mk(51, 1), mk(52, 9)];
        let records = make_records(53, &rows);
        let mut names = make_names(records.len());
        names[(50 + TYPE_OFFSET) as usize] = "stone".into();
        names[(51 + TYPE_OFFSET) as usize] = "Dirt".into();
        names[(52 + TYPE_OFFSET) as usize] = "dirt".into();
        // "Dirt" and "dirt" tie on the name; the larger stack first; "stone" last.
        assert_eq!(order(Layer::LastTilesCommon, &rows, &records, &names, &[0, 1, 2]), vec![2, 1, 0]);
    }

    #[test]
    fn healing_potions_by_heal_then_stack() {
        let mk = |t: i32, heal: i32, stack: i32| {
            let mut p = life_potion(t, heal);
            p.stack = stack;
            p
        };
        let rows = vec![mk(60, 20, 2), mk(61, 50, 1), mk(62, 20, 5)];
        let records = make_records(63, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::PotionsLife, &rows, &records, &names, &[0, 1, 2]), vec![1, 2, 0]);
    }

    #[test]
    fn ammo_by_rarity_then_original_damage() {
        let mk = |t: i32, rare: i32, damage: i32| {
            let mut r = sword(t, damage, rare);
            r.ammo = 1;
            r.melee = 0;
            r.ranged = 1;
            r
        };
        let rows = vec![mk(70, 1, 5), mk(71, 3, 2), mk(72, 1, 9)];
        let records = make_records(73, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::WeaponsAmmo, &rows, &records, &names, &[0, 1, 2]), vec![1, 2, 0]);
    }

    #[test]
    fn trash_by_value_then_stack() {
        let mk = |t: i32, value: i32, stack: i32| {
            let mut r = rec(t);
            r.value = value;
            r.stack = stack;
            r
        };
        let rows = vec![mk(80, 500, 1), mk(81, 500, 3), mk(82, 900, 1)];
        let records = make_records(83, &rows);
        let names = make_names(records.len());
        assert_eq!(order(Layer::LastTrash, &rows, &records, &names, &[0, 1, 2]), vec![2, 1, 0]);
    }

    #[test]
    fn material_priority_set_is_descending() {
        let (hi_id, hi_p) = SORTING_PRIORITY_MATERIALS.entries[0];
        let (lo_id, lo_p) = SORTING_PRIORITY_MATERIALS.entries[1];
        assert!(hi_p != lo_p);
        let (first, second) = if hi_p > lo_p { (hi_id, lo_id) } else { (lo_id, hi_id) };
        let rows = vec![rec(second), rec(first)];
        let records = make_records(first.max(second) + 1, &rows);
        let names = make_names(records.len());
        // the higher priority comes first (`Set[y].CompareTo(Set[x])`), whatever the input order.
        assert_eq!(order(Layer::MiscMaterials, &rows, &records, &names, &[0, 1]), vec![1, 0]);
    }

    #[test]
    fn fishing_by_pole_then_bait() {
        let mk = |t: i32, pole: i32| {
            let mut r = rec(t);
            r.fishing_pole = pole;
            r
        };
        let rows = vec![mk(90, 10), mk(91, 20)];
        let records = make_records(92, &rows);
        let names = make_names(records.len());
        let free = |t: i32| SORTING_PRIORITY_TOOLS_FISHING.get(t) == -1 && IS_FISHING_CRATE.get(t) == 0 && IS_BASIC_FISH.get(t) == 0;
        if free(90) && free(91) {
            assert_eq!(order(Layer::ToolsFishing, &rows, &records, &names, &[0, 1]), vec![1, 0]);
        }
    }

    #[test]
    fn identical_rows_keep_the_index_order_in_every_family() {
        let same_melee = vec![sword(1, 10, 1), sword(1, 10, 1), sword(1, 10, 1)];
        let records = make_records(2, &same_melee);
        let names = make_names(records.len());
        assert_eq!(order(Layer::WeaponsMelee, &same_melee, &records, &names, &[2, 0, 1]), vec![0, 1, 2]);

        let trash = vec![rec(3), rec(3), rec(3)];
        let records = make_records(4, &trash);
        let names = make_names(records.len());
        assert_eq!(order(Layer::LastTrash, &trash, &records, &names, &[2, 0, 1]), vec![0, 1, 2]);

        let potions = vec![life_potion(4, 20), life_potion(4, 20)];
        let records = make_records(5, &potions);
        let names = make_names(records.len());
        assert_eq!(order(Layer::PotionsLife, &potions, &records, &names, &[1, 0]), vec![0, 1]);
    }

    #[test]
    fn layer_order_is_the_damage_ranking_then_the_fixed_list() {
        let list = layer_order([0.5, 2.0, 1.0, 0.0]);
        assert_eq!(list.len(), LAYER_COUNT);
        assert_eq!(
            &list[..4],
            &[Layer::WeaponsRanged, Layer::WeaponsMagic, Layer::WeaponsMelee, Layer::WeaponsMinions]
        );
        assert_eq!(list[4], Layer::WeaponsAssorted);
        assert_eq!(list[LAYER_COUNT - 1], Layer::LastTrash);
        let mut seen: Vec<usize> = list.iter().map(|&l| l as usize).collect();
        seen.sort();
        assert_eq!(seen, (0..LAYER_COUNT).collect::<Vec<usize>>());
    }

    #[test]
    fn non_ascii_name_is_unsupported_and_writes_nothing() {
        let mut row = rec(7);
        row.stack = 2;
        let records = make_records(8, &[]);
        let mut names = make_names(records.len());
        names[(7 + TYPE_OFFSET) as usize] = "\u{c9}p\u{e9}e".into();
        let white = setup_white_lists(&Fake, &records, 8).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        let mut inv = vec![air(); INVENTORY_LEN];
        inv[10] = row;
        let res = sort_inventory(&inv, &t, [1.0; 4], -1, false, true, &plain_defaults);
        assert!(matches!(res, Err(SortError::Unsupported(_))), "{res:?}");
    }

    #[test]
    fn ordinal_ignore_case_is_ascii_only_documented_limitation() {
        // The fold covers ASCII letters only (E2-2 decision). Non-ASCII letters differ by case and are not folded,
        // so this pair compares unequal even though C#'s invariant upper case would fold it.
        assert_ne!(cmp_names_ordinal_ignore_case("\u{e9}", "\u{c9}"), 0);
        assert_eq!(cmp_names_ordinal_ignore_case("Dirt", "dIRT"), 0);
    }

    #[test]
    fn a_live_row_that_no_layer_takes_is_an_invariant_error() {
        // The defaults say melee (type 3 is on the WeaponsMelee white list); the live row has no damage, so no live
        // predicate takes it and LastTrash cannot take it either.
        let defaults_row = sword(3, 10, 1);
        let records = make_records(4, &[defaults_row]);
        let names = make_names(records.len());
        let white = setup_white_lists(&Fake, &records, 4).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        let mut live = defaults_row;
        live.damage = 0;
        let mut inv = vec![air(); INVENTORY_LEN];
        inv[10] = live;
        let res = sort_inventory(&inv, &t, [1.0; 4], -1, false, true, &plain_defaults);
        assert!(matches!(res, Err(SortError::Invariant(_))), "{res:?}");
    }

    #[test]
    fn inventory_sort_places_the_weapon_before_the_potion_with_glow_in_call_order() {
        let sw = sword(1, 10, 1);
        let mut pot = life_potion(10, 20);
        pot.stack = 1;
        let records = make_records(11, &[sw, pot]);
        let names = make_names(records.len());
        let white = setup_white_lists(&Fake, &records, 11).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        let mut inv = vec![air(); INVENTORY_LEN];
        inv[10] = pot; // the potion is first in the slots; the weapon layer comes first in the order
        inv[11] = sw;
        let out = sort_inventory(&inv, &t, [1.0; 4], -1, false, false, &plain_defaults).expect("sort");
        assert_eq!((out.rows[10].type_, out.rows[11].type_), (1, 10));
        assert!(out.effects.overflow_spawns.is_empty());
        let ammo: Vec<GlowEffect> = (54..58).map(|slot| GlowEffect { slot, value: 0.31, chest: false }).collect();
        let mut want = ammo;
        want.push(GlowEffect { slot: 10, value: 0.25, chest: false });
        want.push(GlowEffect { slot: 11, value: 0.75, chest: false });
        assert_eq!(out.effects.glow, want);
        // the hotbar and the ignored slots stay where they were.
        assert!(out.rows[..10].iter().all(|r| r.type_ == 0));
    }

    #[test]
    fn container_merge_marks_the_changed_slots_for_sync_on_a_client_world_chest() {
        let stone = rec(9);
        let records = make_records(10, &[]);
        let names = make_names(records.len());
        let white = setup_white_lists(&Fake, &records, 10).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        let mut a = stone;
        a.stack = 10;
        a.max_stack = 9999;
        let mut b = stone;
        b.stack = 5;
        b.max_stack = 9999;
        let mut chest = vec![air(); 40];
        chest[0] = a;
        chest[1] = b;
        let out = sort_container(&chest, &t, [1.0; 4], 3, 1).expect("sort");
        assert_eq!((out.rows[0].type_, out.rows[0].stack), (9, 15));
        assert_eq!({ out.rows[1].type_ }, 0);
        assert_eq!(out.effects.sync_slots, vec![0, 1]);
        assert_eq!(out.effects.glow, vec![GlowEffect { slot: 0, value: 0.5, chest: true }]);
        // not a client world chest: no sync.
        let no_sync = sort_container(&chest, &t, [1.0; 4], 3, 0).expect("sort");
        assert!(no_sync.effects.sync_slots.is_empty());
        // a bank (player.chest < -1): no sync even on a client.
        let bank = sort_container(&chest, &t, [1.0; 4], -3, 1).expect("sort");
        assert!(bank.effects.sync_slots.is_empty());
        // no container open: nothing happens.
        let none = sort_container(&chest, &t, [1.0; 4], -1, 1).expect("sort");
        assert_eq!(none.rows, chest);
    }

    #[test]
    fn sort_output_is_a_permutation_of_the_input_without_merges() {
        // Full stacks: no merge can happen, so the multiset of rows must be the same before and after.
        let types = [1, 2, 9, 10];
        let mut seed = 7u64;
        let custom = [sword(1, 10, 1), {
            let mut p = rec(2);
            p.pick = 35;
            p
        }, life_potion(10, 20)];
        let records = make_records(11, &custom);
        let names = make_names(records.len());
        let white = setup_white_lists(&Fake, &records, 11).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        for _round in 0..20 {
            let mut inv = vec![air(); INVENTORY_LEN];
            for (slot, row) in inv.iter_mut().enumerate() {
                if INVENTORY_IGNORE.contains(&slot) {
                    continue;
                }
                let pick = types[(lcg(&mut seed) % 4) as usize];
                let base = records[(pick + TYPE_OFFSET) as usize];
                if lcg(&mut seed) % 4 == 0 {
                    continue;
                }
                let mut r = base;
                r.stack = r.max_stack;
                r.prefix = (lcg(&mut seed) % 2) as u8 * 3;
                r.favorited = (lcg(&mut seed) % 5 == 0) as u8;
                *row = r;
            }
            let out = sort_core_entry(&inv, &t);
            let mut before: Vec<String> = inv.iter().map(|r| format!("{r:?}")).collect();
            let mut after: Vec<String> = out.iter().map(|r| format!("{r:?}")).collect();
            before.sort();
            after.sort();
            assert_eq!(before, after);
            for (slot, r) in inv.iter().enumerate() {
                if r.favorited != 0 || INVENTORY_IGNORE.contains(&slot) {
                    assert_eq!(out[slot], *r, "fixed slot {slot} changed");
                }
            }
        }
    }

    #[test]
    fn sort_with_merges_keeps_the_stack_total_per_type_and_prefix() {
        let types = [1, 2, 9, 10];
        let mut seed = 99u64;
        let custom = [sword(1, 10, 1), {
            let mut p = rec(2);
            p.pick = 35;
            p
        }, life_potion(10, 20)];
        let records = make_records(11, &custom);
        let names = make_names(records.len());
        let white = setup_white_lists(&Fake, &records, 11).expect("white lists");
        let t = SortTables { records: &records, names: &names, white: &white, lk: &Fake };
        for _round in 0..20 {
            let mut inv = vec![air(); INVENTORY_LEN];
            for (slot, row) in inv.iter_mut().enumerate() {
                if INVENTORY_IGNORE.contains(&slot) || lcg(&mut seed) % 3 == 0 {
                    continue;
                }
                let base = records[(types[(lcg(&mut seed) % 4) as usize] + TYPE_OFFSET) as usize];
                let mut r = base;
                r.stack = 1 + (lcg(&mut seed) % 50) as i32;
                r.prefix = (lcg(&mut seed) % 2) as u8 * 3;
                r.favorited = (lcg(&mut seed) % 6 == 0) as u8;
                *row = r;
            }
            let out = sort_core_entry(&inv, &t);
            let totals = |rows: &[ItemRecord]| {
                let mut m = std::collections::BTreeMap::new();
                for r in rows.iter().filter(|r| r.type_ != 0) {
                    *m.entry((r.type_, r.prefix)).or_insert(0i64) += r.stack as i64;
                }
                m
            };
            assert_eq!(totals(&inv[..]), totals(&out[..]));
            assert!(out.iter().all(|r| r.stack <= r.max_stack), "a stack above its max");
            for (slot, r) in inv.iter().enumerate() {
                if r.favorited != 0 || INVENTORY_IGNORE.contains(&slot) {
                    assert_eq!(out[slot], *r, "fixed slot {slot} changed");
                }
            }
        }
    }

    /// The `sort_core` path over a copy, with the inventory ignore list and no feedback (the property tests).
    fn sort_core_entry(inv: &[ItemRecord], t: &SortTables) -> Vec<ItemRecord> {
        let mut rows = inv.to_vec();
        let mut glow = Vec::new();
        sort_core(&mut rows, &INVENTORY_IGNORE, [1.0; 4], t, None, &mut glow).expect("sort");
        rows
    }
}
