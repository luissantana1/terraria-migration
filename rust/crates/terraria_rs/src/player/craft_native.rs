//! Plan 70 8d6c2 (decisions 86-88): the native craft, kind 11 (`PLAYER_LOCAL_CMD_CRAFT`), entry 905, for a click the verdict
//! ([`super::craft_cmd::craft_verdict`]) marks `Craftable`. The pristine path is `CraftingRequests.CraftItem` (`CraftingRequests.cs`
//! 97-120) with `CraftLocally` (133) and `CraftItem_GrantItem` (Main.cs 43509), run `num` times (`superFastStack + 1`, times 10
//! with Shift), then `CraftingEffects.OnCraft` once (sound 7 and the glow).
//!
//! Per craft, as vanilla: the first craft is unconditional; a later one runs only while `CollectedEnoughItemsToCraft` and
//! `CursorHasSpaceToCraftRecipe` hold. The ingredients are consumed in `requiredItemQuickLookup` order: the inventory's 58 rows
//! first, then the chests of `Recipe._recipeChests` in order (`ConsumeItemsFrom`, the first matching rows). The result is
//! `CreateResult` (the recipe's `createItem` with its defaults and stack; `OnCreated` and the prefix roll decline) and
//! `CraftItem_GrantItem`: the result's stack gains the carried stack, and the result becomes the carried item. The host part of
//! each craft is CALL op 13 (`SLOT_FX_CRAFT_GRANTED`, `player.rs`); the glow flag is set on every grant (idempotent for a click,
//! since `OnCraft` runs once after the loop with the same values). Sound 7 is yielded once, after the last grant.
//!
//! Two passes, as the shop buy (`shop_buy.rs`): [`plan`] runs the whole click on copies, so a decline never comes after an
//! effect. Then one craft per resume: the rows are read again, the craft is run, the changed rows are written, and its CALL is
//! yielded. Owned counts are recomputed from the rows each time, which equals vanilla's per-key subtraction when no two keys of
//! the recipe overlap (`craft_cmd::keys_overlap`, a decline).
//!
//! Named gaps (each is also in the 8d6c2 status): the managed `Recipe._ownedItems` and `Main._currentRecipeBeingCrafted` are not
//! updated natively (the managed UI recomputes them); the nearby chests' in-use state is not read (passed as false).

use super::craft_cmd::{chest_ids_of, facts_for, CraftFacts, CraftWord, CRAFT_INV_SLOTS};
use super::shop_buy::shop_sound;
use super::*;
use crate::chest_store::{container_len, container_row, container_set};
use crate::item::defaults::apply_defaults;
use crate::item::prefix::can_have_prefixes;
use crate::item::recipe::{Lookup, FAKE_ITEM_ID_OFFSET};
use crate::item::recipe_avail::{collected_enough, owned_for_player, RecipeChest};
use crate::item::recipe_export;
use crate::item::recipe_table::{RecipeGroupDef, RECIPE_GROUPS};
use crate::item::stacking::can_stack;
use crate::item::world_native::NativeDefaults;
use std::cell::Cell;
use std::collections::HashMap;

/// The phase after a yield (the craft's resume).
pub const P_CRAFT_AFTER: u16 = 1;

const L_I: usize = 0;
const L_NUM: usize = 1;
const L_RECIPE: usize = 2;
const L_WORD: usize = 3;
const L_BUTTON: usize = 4;
const L_SPLIT: usize = 5;
const L_SOUNDED: usize = 6;

/// The loose carried row (`Main.mouseItem`).
const MOUSE_ROW: i32 = PLAYER_ITEM_ROW_LOOSE_0;
/// The sound of `SoundEngine.PlaySound(7)` (`OnCraft`).
const CRAFT_SOUND: i32 = 7;

/// One world chest the craft reads: its store index and its rows `(record, present)`.
#[derive(Clone, PartialEq)]
pub struct ChestRows {
    pub id: u32,
    pub rows: Vec<(ItemRecord, u8)>,
}

/// The rows a craft touches: the inventory's 58 rows, the carried row and the chests the click may draw from.
#[derive(Clone, PartialEq)]
pub struct World {
    pub inv: Vec<ItemRecord>,
    pub carried: ItemRecord,
    pub chests: Vec<ChestRows>,
}

/// `Item.CanHavePrefixes()` of an instance.
fn may_prefix(r: &ItemRecord) -> bool {
    can_have_prefixes(r.type_, r.accessory != 0, r.vanity != 0)
}

fn pair(r: &ItemRecord) -> (i32, i32) {
    (r.type_, r.stack)
}

/// `RequiredItemEntry.Matches`: a type key matches its type; a group key matches the group's members. Air never matches.
fn matches(key: i32, t: i32, groups: &[RecipeGroupDef]) -> bool {
    if t == 0 {
        return false;
    }
    if key >= FAKE_ITEM_ID_OFFSET {
        groups.get((key - FAKE_ITEM_ID_OFFSET) as usize).map_or(false, |g| g.items.contains(&t))
    } else {
        key == t
    }
}

/// `ConsumeItemsFrom`'s take from one row: the row gives `need` (keeping its other fields), or it empties to `new Item()`.
fn take(rec: &mut ItemRecord, need: &mut i32) {
    if rec.stack > *need {
        rec.stack -= *need;
        *need = 0;
    } else {
        *need -= rec.stack;
        *rec = ItemRecord::new_item();
    }
}

/// `Recipe.Consume` for one ingredient: the inventory's rows, then the chests of `order` in order (a repeated id reads the
/// same rows again, as vanilla's shared `chest.item`). A shortfall declines (vanilla's `Invariant.Assert`).
fn consume(w: &mut World, order: &[u32], l: Lookup, groups: &[RecipeGroupDef]) -> Result<(), i32> {
    let mut need = l.stack;
    for rec in w.inv.iter_mut() {
        if need <= 0 {
            break;
        }
        if matches(l.key, rec.type_, groups) {
            take(rec, &mut need);
        }
    }
    for id in order {
        if need <= 0 {
            break;
        }
        let chest = w.chests.iter_mut().find(|c| c.id == *id).ok_or(PLAYER_ERR_DECLINED)?;
        for (rec, present) in chest.rows.iter_mut() {
            if need <= 0 {
                break;
            }
            if *present != 0 && matches(l.key, rec.type_, groups) {
                take(rec, &mut need);
                *present = 1;
            }
        }
    }
    if need > 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    Ok(())
}

/// `Main.CursorHasSpaceToCraftRecipe`: the carried item is air, or it cannot have prefixes, stacks with the result, and the
/// stack fits.
fn cursor_space(carried: &ItemRecord, created: &ItemRecord) -> bool {
    if carried.type_ == 0 {
        return true;
    }
    !may_prefix(carried) && can_stack(carried.type_, carried.prefix, created.type_, created.prefix) && carried.stack + created.stack <= carried.max_stack
}

/// The owned counts of `Recipe.CollectItemsToCraftWithFrom` over the rows (no banks, no pending requests: the verdict's inputs).
fn owned_of(w: &World, ids: &[u32], groups: &[RecipeGroupDef]) -> Result<HashMap<i32, i32>, i32> {
    let inv: Vec<(i32, i32)> = w.inv.iter().map(pair).collect();
    let mut slot_sets: Vec<Vec<(i32, i32)>> = Vec::with_capacity(ids.len());
    for id in ids {
        let c = w.chests.iter().find(|c| c.id == *id).ok_or(PLAYER_ERR_DECLINED)?;
        slot_sets.push(c.rows.iter().map(|(r, p)| if *p != 0 { pair(r) } else { (0, 0) }).collect());
    }
    let list: Vec<RecipeChest> = ids
        .iter()
        .zip(slot_sets.iter())
        .map(|(id, s)| RecipeChest { id: *id, locked_or_in_use: false, slots: s, max_items: s.len() })
        .collect();
    owned_for_player(&inv, &list, groups).map_err(|_| PLAYER_ERR_DECLINED)
}

/// The loop's condition for a craft after the first: `CollectedEnoughItemsToCraft` and `CursorHasSpaceToCraftRecipe`.
fn can_continue(w: &World, ids: &[u32], lookups: &[Lookup], groups: &[RecipeGroupDef], created: &ItemRecord) -> Result<bool, i32> {
    let owned = owned_of(w, ids, groups)?;
    Ok(collected_enough(lookups, &owned) && cursor_space(&w.carried, created))
}

/// One craft: the ingredients consumed in order, then `CraftItem_GrantItem` (the stack gains the carried stack, the result
/// becomes the carried item). Returns the granted stack.
fn craft_once(w: &mut World, ids: &[u32], lookups: &[Lookup], groups: &[RecipeGroupDef], created: &ItemRecord) -> Result<i32, i32> {
    for l in lookups {
        consume(w, ids, *l, groups)?;
    }
    let mut out = created.clone();
    out.stack = created.stack + w.carried.stack;
    w.carried = out.clone();
    Ok(out.stack)
}

/// The whole click on copies: the granted stacks in order. `Err` when any craft declines (nothing is written yet).
pub fn plan(w0: &World, ids: &[u32], lookups: &[Lookup], groups: &[RecipeGroupDef], created: &ItemRecord, num: i32) -> Result<Vec<i32>, i32> {
    let mut w = w0.clone();
    let mut granted = Vec::new();
    for i in 0..num {
        if i > 0 && !can_continue(&w, ids, lookups, groups, created)? {
            break;
        }
        granted.push(craft_once(&mut w, ids, lookups, groups, created)?);
    }
    Ok(granted)
}

/// `CreateResult`'s item: the recipe's `createItem` (`SetDefaults(type)` and its stack).
fn created_record(result: (i32, i32), remix: bool) -> Result<ItemRecord, i32> {
    let fault = Cell::new(0);
    let env = NativeDefaults::new(remix, &fault);
    let mut c = ItemRecord::new_item();
    apply_defaults(&mut c, result.0, &env).map_err(|_| PLAYER_ERR_DECLINED)?;
    c.stack = result.1;
    if fault.get() != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    Ok(c)
}

/// The rows of the inventory, the carried row and the chests `ids` name.
pub fn load_world(ctx: &PlayerContext, ids: &[u32]) -> Result<World, i32> {
    let mut inv = Vec::with_capacity(CRAFT_INV_SLOTS);
    for r in 0..CRAFT_INV_SLOTS as i32 {
        inv.push(ctx.item_record(r).ok_or(PLAYER_ERR_DECLINED)?);
    }
    let carried = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_DECLINED)?;
    let mut chests: Vec<ChestRows> = Vec::new();
    for &id in ids {
        if chests.iter().any(|c| c.id == id) {
            continue;
        }
        let key = id as i32;
        let len = container_len(key);
        if len == 0 {
            return Err(PLAYER_ERR_DECLINED);
        }
        let mut rows = Vec::with_capacity(len);
        for s in 0..len as i32 {
            rows.push(container_row(key, s).ok_or(PLAYER_ERR_DECLINED)?);
        }
        chests.push(ChestRows { id, rows });
    }
    Ok(World { inv, carried, chests })
}

/// Writes the rows that changed: the inventory and the carried row through `set_item`, the chests through the store.
fn write_world(state: &mut PlayerState, ctx: &PlayerContext, before: &World, after: &World) -> Result<(), i32> {
    for r in 0..CRAFT_INV_SLOTS {
        if after.inv[r] != before.inv[r] {
            set_item(state, ctx, r as i32, after.inv[r].clone())?;
        }
    }
    if after.carried != before.carried {
        set_item(state, ctx, MOUSE_ROW, after.carried.clone())?;
    }
    for (b, a) in before.chests.iter().zip(after.chests.iter()) {
        for (s, (rec, present)) in a.rows.iter().enumerate() {
            if b.rows[s] != a.rows[s] {
                container_set(a.id as i32, s as i32, rec.clone(), *present)?;
            }
        }
    }
    Ok(())
}

/// CALL 866 op 13 (`SLOT_FX_CRAFT_GRANTED`): i2 the recipe, i3 the created type, i4 the granted stack, i5 the prefix, i6 the flags.
fn craft_call(recipe: i32, created: &ItemRecord, granted: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX)
        .int(SLOT_FX_CRAFT_GRANTED)
        .int(recipe)
        .int(created.type_)
        .int(granted)
        .int(created.prefix as i32)
        .int(CRAFT_FX_GLOW)
        .build()
}

/// `RefreshStackSplitCooldown` (ItemSlot.cs 1752): 30 when the split is 0, else the stack delay.
fn refresh_split(split: i32, stack_delay: i32) -> i32 {
    if split == 0 {
        30
    } else {
        stack_delay
    }
}

/// The start of a native craft (the verdict was `Craftable`): the whole click is planned on copies, then the first craft runs.
pub fn begin(state: &mut PlayerState, ctx: &PlayerContext, f: &CraftFacts) -> Result<PlayerCommand, i32> {
    let book = recipe_export::book().map_err(|_| PLAYER_ERR_TABLE)?;
    let r = usize::try_from(f.recipe).map_err(|_| PLAYER_ERR_DECLINED)?;
    let entry = book.entries.get(r).ok_or(PLAYER_ERR_DECLINED)?;
    let lookups = book.lookups.get(r).ok_or(PLAYER_ERR_DECLINED)?;
    let created = created_record(entry.result, ctx.input.has(PLAYER_WORLD_REMIX))?;
    let ids = chest_ids_of(f);
    // `num = superFastStack + 1`, times 10 with Shift (`ItemSlot.ShiftInUse`).
    let num = if f.word.shift_held { (f.word.super_fast_stack + 1) * 10 } else { f.word.super_fast_stack + 1 };
    let w0 = load_world(ctx, &ids)?;
    plan(&w0, &ids, lookups, RECIPE_GROUPS, &created, num)?;
    state.locals[L_I] = 0;
    state.locals[L_NUM] = num;
    state.locals[L_RECIPE] = f.recipe;
    state.locals[L_WORD] = f.word.encode();
    state.locals[L_BUTTON] = f.button;
    state.locals[L_SPLIT] = refresh_split(f.word.stack_split, f.word.stack_delay);
    state.locals[L_SOUNDED] = 0;
    drive(state, ctx)
}

/// One resume: the next craft (its CALL op 13 yielded after its rows are written), then sound 7 once, then DONE with the new
/// `Main.stackSplit`.
pub fn drive(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let recipe = state.locals[L_RECIPE];
    let button = state.locals[L_BUTTON];
    let word = CraftWord::decode(state.locals[L_WORD]).ok_or(PLAYER_ERR_DECLINED)?;
    let facts = facts_for(&*state, ctx, recipe, button, word)?;
    let ids = chest_ids_of(&facts);
    let book = recipe_export::book().map_err(|_| PLAYER_ERR_TABLE)?;
    let r = usize::try_from(recipe).map_err(|_| PLAYER_ERR_DECLINED)?;
    let entry = book.entries.get(r).ok_or(PLAYER_ERR_DECLINED)?;
    let lookups = book.lookups.get(r).ok_or(PLAYER_ERR_DECLINED)?;
    let created = created_record(entry.result, ctx.input.has(PLAYER_WORLD_REMIX))?;
    let i = state.locals[L_I];
    let mut w = load_world(ctx, &ids)?;
    let more = i < state.locals[L_NUM] && (i == 0 || can_continue(&w, &ids, lookups, RECIPE_GROUPS, &created)?);
    if !more {
        if state.locals[L_SOUNDED] == 0 {
            state.locals[L_SOUNDED] = 1;
            return yield_at(state, P_CRAFT_AFTER, shop_sound(CRAFT_SOUND));
        }
        let c = OutWriter::done().int(state.locals[L_SPLIT]).build()?;
        return finish(state, c);
    }
    let before = w.clone();
    // The first pass proved every craft of this click runs; an error here is a broken invariant, not a vanilla case.
    let granted = craft_once(&mut w, &ids, lookups, RECIPE_GROUPS, &created).map_err(|_| PLAYER_ERR_TABLE)?;
    write_world(state, ctx, &before, &w)?;
    state.locals[L_I] = i + 1;
    let call = craft_call(recipe, &created, granted)?;
    yield_at(state, P_CRAFT_AFTER, call)
}

#[cfg(test)]
mod craft_native_tests {
    use super::*;
    use crate::item::prefix::can_have_prefixes as prefixable;

    fn rec(t: i32, s: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = s;
        r.max_stack = 99;
        r
    }

    fn empty_inv() -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); CRAFT_INV_SLOTS]
    }

    fn world(inv: Vec<ItemRecord>, chests: Vec<ChestRows>) -> World {
        World { inv, carried: ItemRecord::new_item(), chests }
    }

    /// A type that can never have a prefix, for the stacking tests (the test fails if this ever changes).
    const PLAIN: i32 = 2;

    #[test]
    fn consumption_takes_the_inventory_first_then_the_chest() {
        assert!(!prefixable(PLAIN, false, false));
        let mut inv = empty_inv();
        inv[0] = rec(5, 2);
        let chest = ChestRows { id: 7, rows: vec![(rec(5, 9), 1), (ItemRecord::new_item(), 1)] };
        let mut w = world(inv, vec![chest]);
        consume(&mut w, &[7], Lookup { key: 5, stack: 3 }, &[]).unwrap();
        assert_eq!(w.inv[0], ItemRecord::new_item(), "the 2 in the inventory are taken whole");
        assert_eq!({ w.chests[0].rows[0].0.stack }, 8, "the last 1 comes from the chest: 9 - 1");
        assert_eq!(w.chests[0].rows[0].1, 1);
        assert_eq!(w.chests[0].rows[1].0, ItemRecord::new_item(), "the untouched row stays");
    }

    #[test]
    fn a_partial_row_keeps_its_other_fields() {
        let mut inv = empty_inv();
        let mut r = rec(5, 4);
        r.prefix = 3;
        inv[0] = r;
        let mut w = world(inv, vec![]);
        consume(&mut w, &[], Lookup { key: 5, stack: 1 }, &[]).unwrap();
        assert_eq!({ w.inv[0].stack }, 3);
        assert_eq!({ w.inv[0].prefix }, 3);
    }

    #[test]
    fn a_group_ingredient_takes_from_any_member_in_row_order() {
        let member = RECIPE_GROUPS[0].items[0];
        let mut inv = empty_inv();
        inv[0] = rec(member, 1);
        inv[1] = rec(member, 5);
        let mut w = world(inv, vec![]);
        consume(&mut w, &[], Lookup { key: FAKE_ITEM_ID_OFFSET, stack: 2 }, RECIPE_GROUPS).unwrap();
        assert_eq!(w.inv[0], ItemRecord::new_item());
        assert_eq!({ w.inv[1].stack }, 4);
        assert_eq!({ w.inv[1].type_ }, member);
    }

    #[test]
    fn a_shortfall_declines() {
        let mut inv = empty_inv();
        inv[0] = rec(5, 2);
        let mut w = world(inv, vec![]);
        assert_eq!(consume(&mut w, &[], Lookup { key: 5, stack: 10 }, &[]), Err(PLAYER_ERR_DECLINED));
    }

    #[test]
    fn the_result_goes_into_an_empty_carried_item() {
        let mut inv = empty_inv();
        inv[0] = rec(5, 1);
        let mut w = world(inv, vec![]);
        let granted = craft_once(&mut w, &[], &[Lookup { key: 5, stack: 1 }], &[], &rec(PLAIN, 2)).unwrap();
        assert_eq!(granted, 2);
        assert_eq!({ w.carried.type_ }, PLAIN);
        assert_eq!({ w.carried.stack }, 2);
    }

    #[test]
    fn a_plan_stacks_the_results_onto_the_carried_item() {
        let mut inv = empty_inv();
        inv[0] = rec(5, 3);
        let w0 = world(inv, vec![]);
        // Three ingredient units make three crafts; the fourth is not available. Each result stacks: 2, 4, 6.
        let granted = plan(&w0, &[], &[Lookup { key: 5, stack: 1 }], &[], &rec(PLAIN, 2), 5).unwrap();
        assert_eq!(granted, vec![2, 4, 6]);
        let mut w = w0.clone();
        for _ in 0..3 {
            craft_once(&mut w, &[], &[Lookup { key: 5, stack: 1 }], &[], &rec(PLAIN, 2)).unwrap();
        }
        assert_eq!(w.inv[0], ItemRecord::new_item(), "the three units are gone");
        assert_eq!({ w.carried.stack }, 6);
    }

    #[test]
    fn a_plan_that_cannot_consume_the_first_craft_declines_and_writes_nothing() {
        let w0 = world(empty_inv(), vec![]);
        assert_eq!(plan(&w0, &[], &[Lookup { key: 5, stack: 1 }], &[], &rec(PLAIN, 2), 1), Err(PLAYER_ERR_DECLINED));
    }

    #[test]
    fn the_cursor_space_rule() {
        let result = rec(PLAIN, 2);
        assert!(cursor_space(&ItemRecord::new_item(), &result), "air takes anything");
        assert!(cursor_space(&rec(PLAIN, 4), &result), "the same type stacks while it fits");
        assert!(!cursor_space(&rec(PLAIN, 98), &result), "98 + 2 is over the 99 max");
        assert!(!cursor_space(&rec(9, 1), &result), "another type does not stack");
        let mut other_prefix = rec(PLAIN, 1);
        other_prefix.prefix = 3;
        assert!(!cursor_space(&other_prefix, &result), "another prefix does not stack");
    }

    #[test]
    fn keys_that_overlap_are_detected() {
        let member = RECIPE_GROUPS[0].items[0];
        assert!(super::super::craft_cmd::keys_overlap(
            &[Lookup { key: member, stack: 1 }, Lookup { key: FAKE_ITEM_ID_OFFSET, stack: 1 }],
            RECIPE_GROUPS
        ));
        assert!(!super::super::craft_cmd::keys_overlap(&[Lookup { key: 5, stack: 1 }, Lookup { key: 6, stack: 1 }], RECIPE_GROUPS));
        assert!(!super::super::craft_cmd::keys_overlap(
            &[Lookup { key: 999_999, stack: 1 }, Lookup { key: FAKE_ITEM_ID_OFFSET, stack: 1 }],
            RECIPE_GROUPS
        ));
    }

    #[test]
    fn the_call_op_13_layout() {
        let c = craft_call(12, &rec(PLAIN, 2), 6).unwrap();
        let ints = { c.ints };
        assert_eq!(ints[0], PLAYER_CALL_SLOT_FX);
        assert_eq!(ints[1], SLOT_FX_CRAFT_GRANTED);
        assert_eq!(&ints[2..7], &[12, PLAIN, 6, 0, CRAFT_FX_GLOW]);
        assert_eq!(SLOT_FX_CRAFT_GRANTED, 13);
    }

    #[test]
    fn the_stack_split_refresh_matches_the_click() {
        assert_eq!(refresh_split(0, 17), 30);
        assert_eq!(refresh_split(5, 17), 17);
    }
}
