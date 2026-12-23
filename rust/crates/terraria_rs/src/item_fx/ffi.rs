//! The C ABI of the module. The host (C# `ItemFxBridge`) passes the item row, the context and the HitEffect frame's operation callback; a
//! host operation that throws stops the native body and the bridge rethrows the managed exception.
use super::craft::{craft_item, Container, CraftRow, Order};
use super::shimmer::HostShimmer;
use super::*;
use crate::item::id_sets::IS_A_PICKUP;
use crate::item::inventory::{can_fill_empty_ammo_slot, can_void_vault_accept, is_a_coin};
use crate::item::recipe_export;
use crate::item::recipe_table::RECIPE_ALCHEMY;
use crate::item::stacking::can_stack;
use crate::item::world_native::NativeDefaults;
use crate::item::world_shimmer::get_shimmered;
use crate::item_record::ItemRecord;
use crate::npc_hit::ffi::{HostEnv, HostOp, Stop};
use crate::npc_hit::HitNpc;
use std::cell::Cell;

/// The status of a run: 0 it ran, 1 refused before any effect (the managed body runs), 2 a host operation threw, 3 a panic or a table error.
fn run(host: HostOp, f: impl FnOnce(&mut HostEnv) -> bool) -> i32 {
    let mut env = HostEnv::new(host, HitNpc::default());
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut env))) {
        Ok(true) => 0,
        Ok(false) => 3,
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}

/// The struct sizes, for the host's layout check: context, NPC row, slot row, and the item row.
#[no_mangle]
pub extern "C" fn trs_item_fx_layout(out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    let sizes = [std::mem::size_of::<ItemFxCtx>(), std::mem::size_of::<NpcPick>(), std::mem::size_of::<SpaceSlot>(), std::mem::size_of::<WorldItemC>()];
    for (i, s) in sizes.iter().enumerate() {
        // SAFETY: the host passes room for four ints.
        unsafe { *out.add(i) = *s as i32 };
    }
    0
}

/// `which`: 0 `GetPickedUpByMonsters_Special`, 1 `GetPickedUpByMonsters_Money`, 2 `UpdateItem_VisualEffects`, 3 `GetShimmered`.
#[no_mangle]
pub extern "C" fn trs_item_fx(which: i32, row: *mut WorldItemC, ctx: *const ItemFxCtx, npcs: *const NpcPick, host: Option<HostOp>) -> i32 {
    let (Some(op), false, false, false) = (host, row.is_null(), ctx.is_null(), npcs.is_null()) else { return 1 };
    // SAFETY: the host's pointers live for the call.
    let x = unsafe { *ctx };
    match which {
        0 => run(op, |e| {
            pickup_special(e, unsafe { &mut *row }, &x, npcs);
            true
        }),
        1 => run(op, |e| {
            pickup_money(e, row, &x, npcs);
            true
        }),
        2 => run(op, |e| {
            visual_effects(e, &unsafe { *row }, &x);
            true
        }),
        3 => {
            let Ok(book) = recipe_export::book() else { return 1 };
            run(op, |e| {
                let fault = Cell::new(0);
                let mut me = unsafe { *row }.to_item();
                let mut env = HostShimmer { e, defs: NativeDefaults::new(x.flags & fx_flag::REMIX != 0, &fault), ctx: x, row, book };
                let ok = get_shimmered(&mut env, &mut me).is_ok();
                unsafe { (*row).store(&me) };
                ok && fault.get() == 0
            })
        }
        _ => 1,
    }
}

/// `WorldItem.ShimmerEffect(new Vector2(x, y))`.
#[no_mangle]
pub extern "C" fn trs_item_fx_shimmer_effect(x: f32, y: f32, net_mode: i32, host: Option<HostOp>) -> i32 {
    let Some(op) = host else { return 1 };
    run(op, |e| {
        shimmer_effect(e, x, y, net_mode);
        true
    })
}

/// `Main.ReforgeItemInReforgeSlot()`; `(x, y)` is `LocalPlayer.MountedCenter`.
#[no_mangle]
pub extern "C" fn trs_item_fx_reforge(x: f32, y: f32, grav_dir: f32, host: Option<HostOp>) -> i32 {
    let Some(op) = host else { return 1 };
    run(op, |e| {
        reforge(e, (x, y), grav_dir);
        true
    })
}

/// `CraftingRequests.CraftItem(Main.recipe[recipe], qty, quick)`: `keys` and `owned` are out/in blocks of `needs` entries that the host fills
/// from [`trs_item_fx_recipe`]'s keys.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_item_fx_craft(
    recipe: i32,
    qty: i32,
    quick: i32,
    alchemy_table: i32,
    owned: *mut i32,
    rows: *mut CraftRow,
    boxes: *const Container,
    box_count: i32,
    host: Option<HostOp>,
) -> i32 {
    let (Some(op), false, false, false) = (host, owned.is_null(), rows.is_null(), boxes.is_null()) else { return 1 };
    let Ok(book) = recipe_export::book() else { return 1 };
    let (Some(entry), Some(needs)) = (book.entries.get(recipe as usize), book.lookups.get(recipe as usize)) else { return 1 };
    // SAFETY: the host sizes `owned` by the recipe's keys and `boxes` by `box_count`.
    let owned = unsafe { std::slice::from_raw_parts_mut(owned, needs.len()) };
    let boxes = unsafe { std::slice::from_raw_parts(boxes, box_count.max(0) as usize) };
    let order = Order { qty, quick: quick != 0, discount: entry.has_flag(RECIPE_ALCHEMY) && alchemy_table != 0, result: (entry.result.0, 0, entry.result.1) };
    run(op, |e| {
        craft_item(e, order, needs, owned, rows, boxes);
        true
    })
}

/// The keys of `Main.recipe[recipe]` (`requiredItemQuickLookup`) and its result, so the host can check that both sides read the same recipe:
/// `out` is `(key, stack)` pairs after `(result type, result stack)`. Returns the number of keys, or -1.
#[no_mangle]
pub extern "C" fn trs_item_fx_recipe(recipe: i32, out: *mut i32, cap: i32) -> i32 {
    let Ok(book) = recipe_export::book() else { return -1 };
    let (Some(entry), Some(needs)) = (book.entries.get(recipe as usize), book.lookups.get(recipe as usize)) else { return -1 };
    if out.is_null() || (needs.len() as i32 + 1) * 2 > cap {
        return -1;
    }
    // SAFETY: `cap` ints of room, checked above.
    unsafe {
        *out = entry.result.0;
        *out.add(1) = entry.result.1;
        for (i, n) in needs.iter().enumerate() {
            *out.add(2 + i * 2) = n.key;
            *out.add(3 + i * 2) = n.stack;
        }
    }
    needs.len() as i32
}

/// One slot as `Player.ItemSpace` reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SpaceSlot {
    pub ty: i32,
    pub stack: i32,
    pub max_stack: i32,
    /// The prefix in bits 0-7; bit 8: `favorited && OnlyNeedOneInInventory()`.
    pub flags: i32,
}

/// `Player.CanItemSlotAcceptPickup(slot, item)`.
fn accepts(s: &SpaceSlot, item: &ItemRecord) -> bool {
    s.ty == 0 || (s.flags & 256 == 0 && s.stack < s.max_stack && can_stack(item.type_, item.prefix, s.ty, s.flags as u8))
}

/// `Player.ItemSpace(item)` over the 58 inventory slots and the void vault's (`bank_len` 0 when it is off): bit 0 `CanTakeItem`, bit 1
/// `ItemIsGoingToVoidVault`.
pub fn item_space(item: &ItemRecord, inv: &[SpaceSlot], bank: &[SpaceSlot]) -> i32 {
    if IS_A_PICKUP.get(item.type_) != 0 {
        return 1;
    }
    if item.unique_stack != 0 && inv.iter().any(|s| s.stack > 0 && s.ty == item.type_) {
        return 0;
    }
    let reach = if is_a_coin(item) { 54 } else { 50 };
    if inv[..reach].iter().any(|s| accepts(s, item)) {
        return 1;
    }
    if item.ammo > 0 && item.not_ammo == 0 {
        let empty_ok = can_fill_empty_ammo_slot(item);
        if inv[54..58].iter().any(|s| (empty_ok || s.ty != 0) && accepts(s, item)) {
            return 1;
        }
    }
    if inv[54..58].iter().any(|s| s.ty > 0 && s.stack < s.max_stack && can_stack(item.type_, item.prefix, s.ty, s.flags as u8)) {
        return 1;
    }
    if can_void_vault_accept(item) && bank.iter().any(|s| accepts(s, item)) {
        return 3;
    }
    0
}

/// [`item_space`] for the host; -1 for a bad argument.
#[no_mangle]
pub extern "C" fn trs_item_fx_space(item: *const ItemRecord, slots: *const SpaceSlot, bank_len: i32) -> i32 {
    if item.is_null() || slots.is_null() || bank_len < 0 {
        return -1;
    }
    // SAFETY: the host passes the 58 inventory slots followed by `bank_len` bank slots.
    let all = unsafe { std::slice::from_raw_parts(slots, 58 + bank_len as usize) };
    let item = unsafe { item.read_unaligned() };
    std::panic::catch_unwind(|| item_space(&item, &all[..58], &all[58..])).unwrap_or(-1)
}
