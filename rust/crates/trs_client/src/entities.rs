//! Entity stand-ins (plan 69, 7a): entities drawn as coloured rectangles at their interpolated position, behind
//! `TRS_ENTITIES=1`. The stand-in is `trs_present::entity::standin`, dispatched per kind through `trs_present`'s table.
//!
//! The source is a fixture for now: the native client has no live entity snapshot until the simulation is native
//! (steps 10-11), and the C# host's snapshot is not read here yet.

use trs_present::dispatch::Dispatch;
use trs_present::entity::{self, EntityView, Kind};
use trs_present::DrawList;
use trs_render::Sprite;

/// A few entities in window pixels: a player, an NPC, a projectile and an item, one of them moving between ticks and one
/// invisible (vanilla's `alpha` 255).
pub fn fixture() -> Vec<EntityView> {
    vec![
        EntityView { kind: Kind::Player, type_: 0, prev: [100.0, 300.0], cur: [130.0, 300.0], size: [20.0, 42.0], alpha: 0 },
        EntityView { kind: Kind::Npc, type_: 1, prev: [400.0, 200.0], cur: [400.0, 260.0], size: [30.0, 30.0], alpha: 0 },
        EntityView { kind: Kind::Projectile, type_: 9, prev: [600.0, 120.0], cur: [640.0, 120.0], size: [8.0, 8.0], alpha: 0 },
        EntityView { kind: Kind::Item, type_: 58, prev: [800.0, 400.0], cur: [800.0, 400.0], size: [16.0, 16.0], alpha: 255 },
    ]
}

/// The stand-ins for `entities` at interpolation `alpha` (0 = the previous tick, 1 = the current one), appended to `out`
/// in draw order.
pub fn stand_ins(entities: &[EntityView], alpha: f32, out: &mut Vec<Sprite>) {
    let dispatch = Dispatch::new(entity::standin);
    let mut list = DrawList::default();
    for e in entities {
        dispatch.draw(e, alpha, &mut list);
    }
    list.append_sorted(out);
}
