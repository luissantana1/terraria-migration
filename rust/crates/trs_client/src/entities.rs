//! Entity stand-ins (plan 69, 7a): entities drawn as coloured rectangles at their interpolated position, behind
//! `TRS_ENTITIES=1`. The stand-in is `trs_present::entity::standin`, dispatched per kind through `trs_present`'s table.
//!
//! The source is the fixture unless `TRS_SNAPSHOT_DUMP` names a snapshot dump (written by the C# host with
//! `SIM_SNAPSHOT_DUMP=<path>`, plan 69 7a): then the entities are the dump's rows. The native client has no live entity
//! snapshot until the simulation is native (steps 10-11).

use terraria_rs::sim::snapshot::{self, EntitySnap, Snapshot};
use trs_present::dispatch::Dispatch;
use trs_present::entity::{self, EntityView, Kind};
use trs_present::DrawList;
use trs_render::Sprite;

/// A snapshot row as the stand-ins see it (`None` for a row of an unknown kind).
pub fn view_of(row: &EntitySnap) -> Option<EntityView> {
    let kind = match row.kind {
        snapshot::SNAP_PLAYER => Kind::Player,
        snapshot::SNAP_NPC => Kind::Npc,
        snapshot::SNAP_PROJECTILE => Kind::Projectile,
        snapshot::SNAP_ITEM => Kind::Item,
        _ => return None,
    };
    Some(EntityView {
        kind,
        type_: row.type_,
        prev: [row.prev_x, row.prev_y],
        cur: [row.x, row.y],
        size: [row.width as f32, row.height as f32],
        alpha: row.alpha,
    })
}

/// The stand-in views of a decoded snapshot, in row order.
pub fn views_of(snap: &Snapshot) -> Vec<EntityView> {
    snap.entities.iter().filter_map(view_of).collect()
}

/// The client-effect rows of a decoded snapshot, in emission order (version 51, plan 70 8d3d, decision 56): the sim's copy of
/// the client kinds for that tick, cleared at each tick's start. Empty for a snapshot without them.
pub fn client_effects_of(snap: &Snapshot) -> Vec<terraria_rs::sim::effect::Effect> {
    snap.client_fx.rows.clone()
}

/// The snapshot of the dump named by `TRS_SNAPSHOT_DUMP` (rows and the trail table); empty when none is named or it does
/// not read. The NPC layer's source (plan 69, 7c part 3 and 4).
pub fn source_snapshot() -> Snapshot {
    match std::env::var("TRS_SNAPSHOT_DUMP") {
        Ok(path) if !path.is_empty() => match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| snapshot::decode_dump(&b)) {
            Ok(snap) => snap,
            Err(e) => {
                eprintln!("TRS_SNAPSHOT_DUMP {path}: {e}; no rows");
                Snapshot::default()
            }
        },
        _ => Snapshot::default(),
    }
}

/// The entities to draw: the rows of the dump named by `TRS_SNAPSHOT_DUMP` when it reads, else the fixture.
pub fn source() -> Vec<EntityView> {
    match std::env::var("TRS_SNAPSHOT_DUMP") {
        Ok(path) if !path.is_empty() => match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| snapshot::decode_dump(&b)) {
            Ok(snap) => views_of(&snap),
            Err(e) => {
                eprintln!("TRS_SNAPSHOT_DUMP {path}: {e}; using the fixture");
                fixture()
            }
        },
        _ => fixture(),
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_row_becomes_a_stand_in_view() {
        let row = EntitySnap { kind: snapshot::SNAP_NPC, type_: 13, prev_x: 1.0, prev_y: 2.0, x: 3.0, y: 4.0, width: 16, height: 8, alpha: 0, ..EntitySnap::default() };
        let v = view_of(&row).unwrap();
        assert_eq!((v.kind, v.type_, v.prev, v.cur, v.size, v.alpha), (Kind::Npc, 13, [1.0, 2.0], [3.0, 4.0], [16.0, 8.0], 0));
        assert!(view_of(&EntitySnap { kind: 9, ..EntitySnap::default() }).is_none());
    }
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

#[cfg(test)]
mod client_fx_tests {
    use super::*;
    use terraria_rs::sim::effect::{Effect, FX_PLAYER};

    #[test]
    fn the_client_effects_are_the_section_rows_in_order() {
        let row = |k: i32| Effect { source: FX_PLAYER, kind: 24, ints: [k, 0, 0, 0, 0, 0, 0, 0], ..Effect::default() };
        let snap = Snapshot { client_fx: snapshot::pack_client_fx(&[row(3), row(4)], 1), ..Snapshot::default() };
        let got = client_effects_of(&snap);
        assert_eq!(got.iter().map(|e| e.ints[0]).collect::<Vec<_>>(), vec![3, 4]);
        assert!(client_effects_of(&Snapshot::default()).is_empty());
    }
}
