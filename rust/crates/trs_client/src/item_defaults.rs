//! Plan 72, 10a.9 round 4 item 4: `Item.SetDefaults(type)` for the client's hover producers. The bestiary's item lines
//! (`UIBestiaryInfoItemLine`: `_infoDisplayItem.SetDefaults(itemId)`) and the world item hover (a `SNAP_ITEM` row has the type and
//! the stack only) need the item's rarity, expert flag and, for the tooltip, its whole record. `terraria_rs::item::defaults_env`
//! runs the generated defaults; the registry values of the call are the vanilla constants here: `ItemID.Count`
//! (`VANILLA_ITEM_COUNT`), no projectile hooks and no materials (they set `shoot`-dependent and sorting flags only, never the
//! rarity, the value, the damage or the tooltip fields), no variant conditions, no infected seed and no dye shaders.
//!
//! Gap: a type whose defaults ask for another type's dye values (`ERR_DYE_REQUEST`, the dye or armour pieces that set
//! `type = 227`) is answered with zero dyes (the colour of those items is not read by the tooltip).

use std::cell::RefCell;
use std::collections::HashMap;

use terraria_rs::item::defaults_env::{run_defaults, Inputs};
use terraria_rs::item_record::ItemRecord;

/// `ItemID.Count` of the pristine game (ID/ItemID.cs).
pub const VANILLA_ITEM_COUNT: i32 = 6196;
/// `ProjectileID.Count` (ID/ProjectileID.cs): an item that shoots a type outside the table has no record, and so no tooltip.
const PROJECTILE_COUNT: usize = 1136;

thread_local! {
    static CACHE: RefCell<HashMap<i32, Option<(ItemRecord, [u8; 4])>>> = RefCell::new(HashMap::new());
}

/// The record `SetDefaults(ty)` gives (a stack of 1), cached per type; `None` for an id outside the table or a failed run.
pub fn defaults_for(ty: i32) -> Option<ItemRecord> {
    with_color(ty).map(|(r, _)| r)
}

/// `Item.color` of the type (the tint of its picture; the local player's own colours are left out).
pub fn color_for(ty: i32) -> [u8; 4] {
    with_color(ty).map_or([0; 4], |(_, c)| c)
}

fn with_color(ty: i32) -> Option<(ItemRecord, [u8; 4])> {
    let color = |o: terraria_rs::item::defaults_env::DefaultsResult| match o.color {
        terraria_rs::item::defaults::ColorValue::Literal(r, g, b, a) => [r, g, b, a].map(|v| v.clamp(0, 255) as u8),
        _ => [0; 4],
    };
    if let Some(i) = terraria_rs::item::modded::record(ty) {
        return Some(i);
    }
    if ty <= 0 || ty >= VANILLA_ITEM_COUNT {
        return None;
    }
    CACHE.with(|c| {
        *c.borrow_mut().entry(ty).or_insert_with(|| {
            let proj_hook = vec![0u8; PROJECTILE_COUNT];
            let materials = vec![0u8; VANILLA_ITEM_COUNT as usize];
            let mut rec = ItemRecord::new_item();
            let mut inputs = Inputs { item_count: VANILLA_ITEM_COUNT, proj_hook: &proj_hook, is_a_material: &materials, conditions: 0, infected_seed: false, dye_types: [ty, ty], dye: [(0, 0), (0, 0)] };
            let (r, request) = run_defaults(&inputs, &mut rec, ty, None);
            match (r, request) {
                (Ok(o), _) => Some((rec, color(o))),
                (Err(_), Some(other)) => {
                    // A nested type's dye values are asked for: answer them with zeros and run again.
                    let mut rec = ItemRecord::new_item();
                    inputs.dye_types = [ty, other];
                    run_defaults(&inputs, &mut rec, ty, None).0.ok().map(|o| (rec, color(o)))
                }
                _ => None,
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vanilla values by hand (the pristine `SetDefaults`): the Iron Pickaxe (type 1) is rarity 0 with a pick power of 40 (Item.cs 1401);
    /// the Zenith (type 4956) is rarity 10; an id outside the table has none.
    #[test]
    fn set_defaults_gives_the_rarity_of_vanilla() {
        let pick = defaults_for(1).expect("type 1");
        let (ty, rare, power) = (pick.type_, pick.rare, pick.pick);
        assert_eq!((ty, rare, power), (1, 0, 40));
        let zenith = defaults_for(4956).expect("type 4956");
        let rare = zenith.rare;
        assert_eq!(rare, 10);
        assert!(defaults_for(0).is_none() && defaults_for(VANILLA_ITEM_COUNT).is_none());
    }

    /// Every item has its record: the Cobwhip (5473) shoots projectile 1028 and had no tooltip while the hook table ended at 1024.
    #[test]
    fn every_vanilla_item_has_a_record() {
        let without: Vec<i32> = (1..VANILLA_ITEM_COUNT).filter(|t| defaults_for(*t).is_none()).collect();
        assert!(without.is_empty(), "{without:?}");
        let shoot = defaults_for(5473).unwrap().shoot;
        assert_eq!(shoot, 1028);
    }
}
