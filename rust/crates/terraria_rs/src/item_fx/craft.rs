//! `CraftingRequests.CraftItem` for the local player (`CraftLocally`, `Consume`, `ConsumeItemsFrom`, the alchemy table's discount,
//! `CollectedEnoughItemsToCraft`, `CursorHasSpaceToCraftRecipe`): what each craft takes, from which slots, and when the loop ends. The host
//! gives the slots as `(type, stack)` rows, grants the result (`CraftItem_GrantItem`: the prefix roll, the cursor or the inventory, the popup,
//! the achievements) and fills the rows again. The multiplayer request (`CraftViaRequest`) stays managed until step 13.
use super::call;
use crate::item::recipe::{Lookup, FAKE_ITEM_ID_OFFSET};
use crate::item::recipe_table::{RecipeGroupDef, RECIPE_GROUPS};
use crate::item::stacking::can_stack;
use crate::npc_hit::HitEnv;

/// One slot of a container.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CraftRow {
    pub ty: i32,
    pub stack: i32,
}

/// One container: its rows `start..start + len` in the row buffer. The first is the inventory's 58 slots, then `Recipe._recipeChests`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Container {
    pub start: i32,
    pub len: i32,
}

/// The click: `qty` crafts at most; `quick` is `quickCraft`; `discount` is `recipe.alchemy && player.alchemyTable`.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub qty: i32,
    pub quick: bool,
    pub discount: bool,
    /// `recipe.createItem`: its type, prefix and stack.
    pub result: (i32, u8, i32),
}

/// `RequiredItemEntry.Matches`.
fn matches(key: i32, t: i32, groups: &[RecipeGroupDef]) -> bool {
    if key < FAKE_ITEM_ID_OFFSET {
        return key == t;
    }
    groups.get((key - FAKE_ITEM_ID_OFFSET) as usize).is_some_and(|g| g.items.contains(&t))
}

/// `Main.CursorHasSpaceToCraftRecipe`.
fn cursor_space(e: &mut impl HitEnv, result: (i32, u8, i32)) -> bool {
    let mut c = [0i32; 6];
    e.call_with(call::CRAFT_CURSOR, &mut c);
    let [air, may_prefix, t, prefix, stack, max] = c;
    air != 0 || (may_prefix == 0 && can_stack(t, prefix as u8, result.0, result.1) && stack + result.2 <= max)
}

/// `Consume(req, chests, null, fromChests: true)`: what is still missing.
fn consume(e: &mut impl HitEnv, req: Lookup, rows: *mut CraftRow, boxes: &[Container]) -> i32 {
    let mut need = req.stack;
    for (k, b) in boxes.iter().enumerate() {
        if need <= 0 {
            break;
        }
        for i in 0..b.len {
            // SAFETY: the host's buffer holds every container's rows; a host call may rewrite them, so each is read in place.
            let row = unsafe { &mut *rows.add((b.start + i) as usize) };
            if !matches(req.key, row.ty, RECIPE_GROUPS) {
                continue;
            }
            let left = if row.stack > need {
                let left = row.stack - need;
                need = 0;
                *row = CraftRow { ty: row.ty, stack: left };
                left
            } else {
                need -= row.stack;
                *row = CraftRow::default();
                0
            };
            e.call_with(call::CRAFT_TAKE, &mut [k as i32, i, left]);
            if need <= 0 {
                break;
            }
        }
    }
    need
}

/// `CraftingRequests.CraftItem`. `needs` is `requiredItemQuickLookup` up to its first empty entry, `owned` the count of each key in
/// `Recipe._ownedItems` (0 when absent).
pub fn craft_item(e: &mut impl HitEnv, o: Order, needs: &[Lookup], owned: &mut [i32], rows: *mut CraftRow, boxes: &[Container]) {
    let mut list: Vec<Lookup> = Vec::with_capacity(needs.len());
    for i in 0..o.qty {
        if i > 0 && !(needs.iter().zip(owned.iter()).all(|(n, &have)| have / n.stack > 0) && cursor_space(e, o.result)) {
            break;
        }
        list.clear();
        for n in needs {
            let mut stack = n.stack;
            if o.discount {
                for _ in 0..n.stack {
                    if e.rand_next(3) == 0 {
                        stack -= 1;
                    }
                }
            }
            if stack > 0 {
                list.push(Lookup { key: n.key, stack });
            }
        }
        for l in &list {
            if consume(e, *l, rows, boxes) != 0 {
                e.call_with(call::CRAFT_SHORT, &mut []);
            }
        }
        e.call_with(call::CRAFT_GRANT, &mut [o.quick as i32]);
        for l in &list {
            for (n, have) in needs.iter().zip(owned.iter_mut()) {
                if n.key == l.key {
                    *have = (*have - l.stack).max(0);
                }
            }
            e.call_with(call::CRAFT_SUBTRACT, &mut [l.key, l.stack]);
        }
    }
    e.call_with(call::CRAFT_DONE, &mut [o.quick as i32]);
}
