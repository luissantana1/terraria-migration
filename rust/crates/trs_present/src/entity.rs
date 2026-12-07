//! An entity as presentation reads it, and its stand-in drawing: a coloured rectangle at the interpolated position,
//! until the vanilla draw code for its type is ported (plan 69, 7c-7e).

use trs_render::Sprite;

use crate::draw_list::{DrawList, SortKey};
use crate::interp;

/// The snapshot's `SNAP_*` kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Player = 0,
    Npc = 1,
    Projectile = 2,
    Item = 3,
}

/// One entity in the snapshot, with its previous tick's position for interpolation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntityView {
    pub kind: Kind,
    /// `type` (netID for an NPC, the item type, 0 for a player).
    pub type_: i32,
    /// Top-left of the hitbox at the previous and the current tick, in world pixels.
    pub prev: [f32; 2],
    pub cur: [f32; 2],
    pub size: [f32; 2],
    /// Vanilla's `alpha` (0 opaque, 255 invisible).
    pub alpha: i32,
}

/// The stand-in colour per kind (straight, not premultiplied).
pub fn standin_colour(kind: Kind) -> [f32; 4] {
    match kind {
        Kind::Player => [0.3, 0.6, 1.0, 1.0],
        Kind::Npc => [0.9, 0.25, 0.25, 1.0],
        Kind::Projectile => [1.0, 0.9, 0.3, 1.0],
        Kind::Item => [0.4, 0.9, 0.4, 1.0],
    }
}

/// Layer per kind: items under projectiles under NPCs under players.
fn layer(kind: Kind) -> i32 {
    kind as i32
}

/// The stand-in: a rectangle at the interpolated position, its opacity from `alpha`.
pub fn standin(e: &EntityView, alpha: f32, list: &mut DrawList) {
    let [x, y] = interp::position(e.prev, e.cur, alpha);
    let mut colour = standin_colour(e.kind);
    colour[3] = (255 - e.alpha.clamp(0, 255)) as f32 / 255.0;
    list.push(SortKey { layer: layer(e.kind), order: e.type_ }, Sprite::solid(x, y, e.size[0], e.size[1], colour));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standin_sits_between_the_ticks_and_fades_with_alpha() {
        let e = EntityView { kind: Kind::Npc, type_: 1, prev: [0.0, 0.0], cur: [10.0, 4.0], size: [2.0, 2.0], alpha: 255 };
        let mut list = DrawList::default();
        standin(&e, 0.5, &mut list);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        assert_eq!(out[0].dst, [5.0, 2.0, 2.0, 2.0]);
        assert_eq!(out[0].color[3], 0.0, "alpha 255 is invisible");
    }
}
