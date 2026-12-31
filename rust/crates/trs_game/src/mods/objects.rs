//! Plan 82, 14c-3c: objects of mods that hold something or open. While vanilla's code uses, opens, wires or looks at one, the whole object stands as the one
//! of vanilla it is like (`enter_object` to `leave_object`, called from ModSource.cs), so that this code finds what it knows. Afterwards what is left of it
//! has its own number again; a door that has opened is the tile its `open` names.

use super::load::VANILLA_TILES;
use super::tiles::{active, inside, object};
use crate::game::Game;
use crate::state::*;
use std::cell::RefCell;
use trs_worldgen::rt::Ref;
use trs_worldgen::tile::TileData;

/// An object that wears another's number now.
struct Stood {
    own: i32,
    /// Its tiles.
    parts: Vec<(i32, i32)>,
    /// What stood in its reach before.
    around: Vec<((i32, i32), TileData)>,
}
#[derive(Default)]
pub struct Objects(RefCell<Vec<Stood>>);

/// Vanilla opens a door one or two tiles away from where it stood.
const REACH: i32 = 2;

/// The upper left tile and the size of the object a tile is a part of; `None` for a block.
pub fn whole_of(g: &Game, x: i32, y: i32, kind: i32) -> Option<((i32, i32), (i32, i32))> {
    use tile_object_data as data;
    let d = object(g, kind);
    if d.is_null() {
        return None;
    }
    let t = g.grid.at(x, y);
    let (wide, high) = (data::get_width(g, &d), data::get_height(g, &d));
    let (full_w, full_h) = (data::get_coordinate_full_width(g, &d).max(1), data::get_coordinate_full_height(g, &d).max(1));
    let (part_w, padding) = (data::get_coordinate_width(g, &d), data::get_coordinate_padding(g, &d));
    let (in_x, mut in_y) = ((t.frame_x.get() as i32).rem_euclid(full_w), (t.frame_y.get() as i32).rem_euclid(full_h));
    let heights = data::get_coordinate_heights(g, &d);
    let mut row = 0;
    while row + 1 < high && in_y >= heights.at(row as usize).get() + padding {
        in_y -= heights.at(row as usize).get() + padding;
        row += 1;
    }
    Some(((x - (in_x / (part_w + padding).max(1)).min(wide - 1), y - row), (wide, high)))
}

pub fn enter_object(g: &Game, x: i32, y: i32) -> i32 {
    let l = &g.mods.loaded;
    if l.tiles.is_empty() || !inside(g, x, y) || g.grid.at(x, y).is_null() {
        return -1;
    }
    let own = g.grid.at(x, y).type_.get() as i32;
    let Some(m) = l.tile(own) else { return -1 };
    let ((left, top), (wide, high)) = whole_of(g, x, y, own).unwrap_or(((x, y), (1, 1)));
    let mut s = Stood { own, parts: vec![], around: vec![] };
    for i in left - REACH..left + wide + REACH {
        for j in top - REACH..top + high + REACH {
            if inside(g, i, j) && !g.grid.at(i, j).is_null() {
                let t = g.grid.at(i, j);
                if (left..left + wide).contains(&i) && (top..top + high).contains(&j) && t.type_.get() as i32 == own {
                    t.type_.set(m.like as u16);
                    s.parts.push((i, j));
                }
                s.around.push(((i, j), t.data()));
            }
        }
    }
    let mut all = g.mods.objects.0.borrow_mut();
    all.push(s);
    all.len() as i32 - 1
}
pub fn leave_object(g: &Game, n: i32) {
    if n < 0 {
        return;
    }
    let l = &g.mods.loaded;
    // An exception may have left some behind.
    while let Some(s) = { let mut all = g.mods.objects.0.borrow_mut(); if all.len() as i32 > n { all.pop() } else { None } } {
        let like = l.tile(s.own).map_or(0, |m| m.like);
        let other = l.content.turns.get(&s.own).copied();
        let mut changed: Option<[i32; 4]> = None;
        for ((x, y), before) in s.around {
            let t = g.grid.at(x, y);
            let now = t.type_.get() as i32;
            let new = t.data() != before;
            if new && active(t) {
                let c = changed.get_or_insert([x, y, x, y]);
                *c = [c[0].min(x), c[1].min(y), c[2].max(x), c[3].max(y)];
            }
            if now == like && (new && active(t) || s.parts.contains(&(x, y))) {
                t.type_.set(s.own as u16);
            } else if let Some(o) = other.filter(|o| new && active(t) && l.tile(*o).is_some_and(|m| m.like == now)) {
                t.type_.set(o as u16);
            }
        }
        // What vanilla has told the others meanwhile spoke of the one it is like.
        if let Some([x0, y0, x1, y1]) = changed.filter(|_| g.main.net_mode.get() != 0) {
            net_message::send_tile_square_i32_i32_i32_i32_i32_tile_change_type(g, -1, x0, y0, x1 - x0 + 1, y1 - y0 + 1, 0);
        }
    }
}
/// The number a tile has when it does not wear another's: what a mod reads is this one, also while vanilla handles the object.
#[inline]
pub fn own_kind(g: &Game, x: i32, y: i32) -> i32 {
    let now = g.grid.at(x, y).type_.get() as i32;
    g.mods.objects.0.borrow().iter().rev().find(|s| s.parts.contains(&(x, y)) && now < VANILLA_TILES).map_or(now, |s| s.own)
}
#[inline]
pub fn tile_like(g: &Game, kind: i32) -> i32 {
    if kind < VANILLA_TILES { kind } else { g.mods.loaded.tile(kind).map_or(kind, |m| m.like) }
}

/// The pointer shows the item of vanilla's: a mod's object shows its own.
pub fn point_at(g: &Game, p: Ref<player::Object>, x: i32, y: i32) {
    if g.mods.loaded.tiles.is_empty() || !inside(g, x, y) || g.grid.at(x, y).is_null() || p.cursor_item_icon_id.get() <= 0 {
        return;
    }
    let item = super::tiles::left(g, super::load::What::Tile, g.grid.at(x, y).type_.get() as i32);
    if item > 0 {
        p.cursor_item_icon_id.set(item);
    }
}

/// Whether it may go: a chest with something in it stays, also when what it stands on is gone.
pub fn may_go(g: &Game, kind: i32, (x, y): (i32, i32)) -> bool {
    !g.main.tile_container.get().at(kind as usize).get() || chest::can_destroy_chest(g, x, y)
}
/// The object is gone: so is what belonged to its place. What it held has fallen with its tiles (`WorldGen.KillTile`).
pub fn forget(g: &Game, kind: i32, (x, y): (i32, i32)) {
    if g.main.tile_container.get().at(kind as usize).get() {
        chest::destroy_chest(g, x, y);
    }
    if g.main.tile_sign.get().at(kind as usize).get() {
        sign::kill_sign(g, x, y);
    }
    let mut e = Ref::default();
    if g.tile_entity.by_position.get().try_get_value(&point16::new_i32_i32(g, x, y), &mut e) {
        tile_entity::remove(g, e, false);
    }
}
