//! Plan 82, 14c-3a: the tiles and walls of mods. In the world they have their own numbers; vanilla's lists treat each as the one it is `like` (`lists`),
//! and what goes by the number of one tile sees that one's meanwhile (`enter_tile` to `leave_tile`, called from ModSource.cs). A piece of furniture stands
//! as vanilla's data of objects says (`frame_tile`). Veins of ore come into a world when it is loaded for the first time (`spread`).

use super::content::same_sets;
use super::hooks::{Of, Player};
use super::load::{Ore, What, VANILLA_TILES, VANILLA_WALLS};
use crate::game::Game;
use crate::state::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use trs_worldgen::check::Field;
use trs_worldgen::rt::{Arr, List, Rand, Ref, Var};
use trs_worldgen::tile::{TileData, TileRef};

#[derive(Default)]
pub struct Tiles {
    /// The ores that are in this world already, by `mod:name`. Kept with it (`saves`).
    pub ores: RefCell<BTreeSet<String>>,
    /// The world was made just now.
    pub fresh: Cell<bool>,
}

/// `Tile.active()`.
const ACTIVE: u16 = 32;

pub(super) fn active(t: TileRef) -> bool {
    !t.is_null() && t.s_tile_header.get() & ACTIVE != 0
}
pub(super) fn inside(g: &Game, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < g.main.max_tiles_x.get() && y < g.main.max_tiles_y.get()
}

// ---- As the one it is like

#[inline]
pub fn enter_tile(g: &Game, t: TileRef) -> i32 {
    let own = if t.is_null() { 0 } else { t.type_.get() as i32 };
    if own < VANILLA_TILES {
        return -1;
    }
    let Some(m) = g.mods.loaded.tile(own) else { return -1 };
    t.type_.set(m.like as u16);
    own
}
#[inline]
pub fn leave_tile(g: &Game, t: TileRef, own: i32) {
    // Vanilla's code may have made it into another one.
    if own >= 0 && g.mods.loaded.tile(own).is_some_and(|m| m.like == t.type_.get() as i32) {
        t.type_.set(own as u16);
    }
}
#[inline]
pub fn enter_tile_at(g: &Game, x: i32, y: i32) -> i32 {
    if g.mods.loaded.tiles.is_empty() || !inside(g, x, y) { -1 } else { enter_tile(g, g.grid.at(x, y)) }
}
#[inline]
pub fn leave_tile_at(g: &Game, x: i32, y: i32, own: i32) {
    if own >= 0 {
        leave_tile(g, g.grid.at(x, y), own);
    }
}
#[inline]
pub fn enter_wall(g: &Game, t: TileRef) -> i32 {
    let own = if t.is_null() { 0 } else { t.wall.get() as i32 };
    if own < VANILLA_WALLS {
        return -1;
    }
    let Some(m) = g.mods.loaded.wall(own) else { return -1 };
    t.wall.set(m.like as u16);
    own
}
#[inline]
pub fn leave_wall(g: &Game, t: TileRef, own: i32) {
    if own >= 0 && g.mods.loaded.wall(own).is_some_and(|m| m.like == t.wall.get() as i32) {
        t.wall.set(own as u16);
    }
}

/// How much a hit of a pickaxe does; `damage` is what it would do to the one it is like.
pub fn pick_damage(g: &Game, own: i32, power: i32, damage: i32) -> i32 {
    let Some(m) = g.mods.loaded.tile(own) else { return damage };
    let n = match m.min_pick {
        Some(least) if power < least => 0,
        Some(_) => power,
        None => damage,
    };
    if n <= 0 { 0 } else { ((n as f32 / m.hardness) as i32).max(1) }
}

// ---- What it leaves

/// The data of the object a tile is a part of; null for a block.
pub(super) fn object(g: &Game, kind: i32) -> Ref<tile_object_data::Object> {
    if g.main.tile_frame_important.get().at(kind as usize).get() { tile_object_data::get_tile_data_i32_i32_i32(g, kind, 0, 0) } else { Ref::default() }
}
pub(super) fn size(g: &Game, kind: i32) -> (i32, i32) {
    let d = object(g, kind);
    if d.is_null() { (1, 1) } else { (tile_object_data::get_width(g, &d), tile_object_data::get_height(g, &d)) }
}
pub(super) fn left(g: &Game, what: What, kind: i32) -> i32 {
    g.mods.loaded.content.left.get(&(what, kind)).copied().unwrap_or(-1)
}

/// `whole`: the object goes in one, as when another takes its place.
#[inline]
pub fn tile_drop(g: &Game, t: TileRef, whole: bool) -> i32 {
    let own = t.type_.get() as i32;
    if own < VANILLA_TILES {
        return 0;
    }
    // Of a larger object only the whole leaves something (`fall`).
    if !whole && size(g, own) != (1, 1) { -1 } else { left(g, What::Tile, own) }
}
#[inline]
pub fn wall_drop(g: &Game, t: TileRef) -> i32 {
    let own = t.wall.get() as i32;
    if own < VANILLA_WALLS { 0 } else { left(g, What::Wall, own) }
}

/// Which style of its kind stands there (`TileObjectData.GetTileStyle`).
fn style_of(g: &Game, d: &Ref<tile_object_data::Object>, t: TileRef) -> i32 {
    use tile_object_data as data;
    let (x, y) = (t.frame_x.get() as i32 / data::get_coordinate_full_width(g, d).max(1), t.frame_y.get() as i32 / data::get_coordinate_full_height(g, d).max(1));
    let (wrap, each) = (data::get_style_wrap_limit(g, d), data::get_style_multiplier(g, d).max(1));
    if wrap == 0 || !data::get_style_horizontal(g, d) { 0 } else { (x + y * wrap) / each }
}
/// The item that puts this style of the tile, or the one that puts the first.
fn item_of(g: &Game, kind: i32, style: i32) -> i32 {
    let l = &g.mods.loaded;
    let puts = |id: i32| g.content_samples.items_by_type.get().get(&id);
    let own = (style > 0).then(|| l.items().map(|i| i.0).find(|id| { let i = puts(*id); !i.is_null() && i.create_tile.get() == kind && i.place_style.get() == style })).flatten();
    own.unwrap_or_else(|| left(g, What::Tile, kind))
}

fn say_broken(g: &Game, x: i32, y: i32, kind: i32) {
    g.mods.who(Of::Tile, kind).iter().for_each(|m| m.tile_break(g, x, y));
}
/// A tile is gone; `kind` is what it was.
#[inline]
pub fn tile_broken(g: &Game, x: i32, y: i32, kind: i32) {
    if g.mods.hooks.get().is_some() && (kind < VANILLA_TILES || size(g, kind) == (1, 1)) {
        say_broken(g, x, y, kind);
    }
}

/// It is struck. While a world is made nobody is asked.
#[inline]
pub fn hit_tile(g: &Game, x: i32, y: i32, fail: bool, effect_only: bool, no_item: bool) -> i32 {
    let how = fail as i32 | (effect_only as i32) << 1 | (no_item as i32) << 2;
    if g.mods.hooks.get().is_none() || g.world_gen.is_generating_or_loading_world.get() {
        return how;
    }
    g.mods.who(Of::Tile, g.grid.at(x, y).type_.get() as i32).iter().fold(how, |how, m| m.tile_hit(g, x, y, how))
}
/// Whether the player's object may stand there, and that he has put it.
#[inline]
pub fn may_place(g: &Game, _p: Player, x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32) -> bool {
    g.mods.hooks.get().is_none() || g.mods.who(Of::Tile, kind).iter().all(|m| m.tile_may(g, x, y, [kind, style, way, other]))
}
#[inline]
pub fn placed(g: &Game, _p: Player, x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32) {
    if g.mods.hooks.get().is_some() {
        g.mods.who(Of::Tile, kind).iter().for_each(|m| m.tile_placed(g, x, y, [kind, style, way, other]));
    }
}
#[inline]
pub fn shift_click(g: &Game, _inv: Arr<Ref<item::Object>>, context: i32, slot: i32) -> bool {
    if g.mods.hooks.get().is_none() {
        return false;
    }
    let p = g.main.player.get().at(g.main.my_player.get() as usize).get();
    g.mods.who(Of::Player, 0).iter().any(|m| m.shift_click(g, &p, context, slot))
}
/// Tells the mods that ask for it which tiles are around the one who plays here: on his screen, and as far as vanilla looks for biomes (85 and 62 tiles).
pub fn near(g: &Game, p: &Player) {
    let any = |k: i32| g.mods.who(Of::Tile, k).iter().any(|m| m.sees_tiles());
    let kinds: Vec<bool> = (0..g.tile_id.count.get() as i32).map(any).collect();
    if !kinds.contains(&true) {
        return;
    }
    let (at, s) = (p.position.get(), g.main.screen_position.get());
    let middle = ((at.x / 16.0) as i32, (at.y / 16.0) as i32);
    let (left, top) = ((s.x / 16.0) as i32, (s.y / 16.0) as i32);
    let (right, low) = (left + g.main.screen_width.get() / 16 + 1, top + g.main.screen_height.get() / 16 + 1);
    let mut go = |x: std::ops::Range<i32>, y: std::ops::Range<i32>, seen: bool| {
        for x in x.start.max(0)..x.end.min(g.main.max_tiles_x.get()) {
            for y in y.start.max(0)..y.end.min(g.main.max_tiles_y.get()) {
                let t = g.grid.at(x, y);
                if active(t) && kinds.get(t.type_.get() as usize) == Some(&true) {
                    g.mods.who(Of::Tile, t.type_.get() as i32).iter().filter(|m| m.sees_tiles()).for_each(|m| m.tile_near(g, x, y, seen));
                }
            }
        }
    };
    go(middle.0 - 85..middle.0 + 85, middle.1 - 62..middle.1 + 62, false);
    go(left..right, top..low, true);
}

// ---- Furniture

/// `WorldGen.TileFrameImportant` of a mod's tile: the object it is a part of falls when a part is missing or it could not be put there any more.
pub fn frame_tile(g: &Game, x: i32, y: i32, kind: i32) -> bool {
    if g.mods.loaded.tile(kind).is_none() {
        return false;
    }
    // One that hangs in the air and that its mod lays out itself falls only when it is broken.
    if !g.world_gen.is_generating_or_loading_world.get() && size(g, kind) == (1, 1) && g.mods.who(Of::Tile, kind).iter().fold(false, |done, m| m.tile_laid(g, x, y) || done) {
        return true;
    }
    let (w, d) = (&g.world_gen, object(g, kind));
    if d.is_null() || w.destroy_object.get() || w.is_generating_or_loading_world.get() {
        return true;
    }
    let Some(((left, top), (wide, high))) = super::objects::whole_of(g, x, y, kind) else { return true };
    let parts: Vec<(i32, i32)> = (0..wide).flat_map(|i| (0..high).map(move |j| (left + i, top + j))).collect();
    if parts.iter().any(|p| !inside(g, p.0, p.1)) {
        return true;
    }
    let there = |p: &(i32, i32)| Some(g.grid.at(p.0, p.1)).filter(|t| active(*t) && t.type_.get() as i32 == kind);
    let style = parts.iter().find_map(|p| there(p)).map_or(0, |t| style_of(g, &d, t));
    if parts.iter().any(|p| there(p).is_none()) || !stands(g, kind, &d, (left, top), &parts) && super::objects::may_go(g, kind, (left, top)) {
        w.destroy_object.set(true);
        for p in &parts {
            if there(p).is_some() {
                world_gen::kill_tile(g, p.0, p.1, false, false, false);
            }
        }
        w.destroy_object.set(false);
        super::objects::forget(g, kind, (left, top));
        fall(g, kind, style, (left, top), (wide, high));
        for i in left - 1..=left + wide {
            for j in top - 1..=top + high {
                world_gen::tile_frame(g, i, j, false, false);
            }
        }
    }
    true
}

/// Whether the object could be put where it is: vanilla is asked while its tiles are away.
fn stands(g: &Game, kind: i32, d: &Ref<tile_object_data::Object>, (left, top): (i32, i32), parts: &[(i32, i32)]) -> bool {
    let was: Vec<TileData> = parts.iter().map(|p| g.grid.at(p.0, p.1).data()).collect();
    for p in parts {
        let t = g.grid.at(p.0, p.1);
        t.s_tile_header.set(t.s_tile_header.get() & !ACTIVE);
        t.liquid.set(0);
    }
    g.mods.pylons.stays.set(true);
    // The other ways it can stand (turned round, on a wall) may have another tile under the cursor.
    let ways = tile_object_data::get_alternates_count(g, d);
    let fits = (0..=ways).any(|n| {
        let d = tile_object_data::get_tile_data_i32_i32_i32(g, kind, 0, n);
        if d.is_null() {
            return false;
        }
        let (at, mut o) = (tile_object_data::get_origin(g, &d), tile_object::Struct::default());
        // Only the ways that face as this one: an open door fits its frame both ways, and the first that fits is taken.
        let faces = match tile_object_data::get_direction(g, &d) {
            1 => -1,
            2 => 1,
            _ => 0,
        };
        tile_object::can_place(g, left + at.x as i32, top + at.y as i32, kind, 0, faces, &mut o, false, Some(0)) && (o.x_coord, o.y_coord) == (left, top)
    });
    g.mods.pylons.stays.set(false);
    parts.iter().zip(was).for_each(|(p, d)| g.grid.at(p.0, p.1).set_data(d));
    fits
}

/// An object is gone: what it leaves.
fn fall(g: &Game, kind: i32, style: i32, (x, y): (i32, i32), (wide, high): (i32, i32)) {
    // A single one has left its item by itself.
    if (wide, high) == (1, 1) {
        return;
    }
    let item = item_of(g, kind, style);
    if item > 0 {
        let of = entity_source_wiring::new(g, x, y);
        item::new_item_i_entity_source_i32_i32_i32_i32_i32_i32_bool_i32_new_item_ownership_nullable_vector2_new_item_modifier(g, of, x * 16, y * 16, wide * 16, high * 16, item, 1, false, 0, 0, None, Default::default());
    }
    say_broken(g, x, y, kind);
}

// ---- Code

/// Vanilla looks at this tile of the world now, as it does for grass to grow.
#[inline]
pub fn tile_tick(g: &Game, x: i32, y: i32) {
    crate::quality::grow(g, x, y);
    if g.mods.hooks.get().is_some() {
        let t = g.grid.at(x, y);
        if active(t) {
            g.mods.who(Of::Tile, t.type_.get() as i32).iter().for_each(|m| m.tile_tick(g, x, y));
        }
    }
}
/// A player uses a tile (the right button). True: vanilla does nothing more.
pub fn use_tile(g: &Game, p: Player, x: i32, y: i32) -> bool {
    let t = g.grid.at(x, y);
    active(t) && g.mods.who(Of::Tile, super::objects::own_kind(g, x, y)).iter().fold(false, |done, m| m.tile_use(g, &p, x, y) || done)
}

// ---- Vanilla's lists

/// After `Main.Initialize`: a mod's tile stands where the one it is like stands.
pub fn lists(g: &Game) {
    let l = &g.mods.loaded;
    if l.tiles.is_empty() && l.walls.is_empty() {
        return;
    }
    let of_main = |start: &'static str| move |f: &mut dyn FnMut(&str, &dyn Field)| g.main.visit(&mut |n, v| if n.starts_with(start) { f(n, v) });
    let grow = |id: i32, like: i32| {
        move |_: &str, v: &dyn Field| {
            let Some(v) = v.any() else { return };
            if let Some(a) = v.downcast_ref::<Var<Arr<i32>>>().filter(|a| !a.get().is_null()) {
                let mut all = a.get().to_list().to_vec();
                if all.contains(&like) {
                    all.push(id);
                    a.set(Arr::from_vec(all));
                }
            } else if let Some(a) = v.downcast_ref::<Var<List<i32>>>().map(|a| a.get()).filter(|a| !a.is_null() && a.contains(&like)) {
                a.add(id);
            }
        }
    };
    for (id, t) in l.tiles() {
        same_sets(of_main("Terraria.Main.tile"), id, t.like);
        same_sets(|f| g.tile_id_sets.visit(f), id, t.like);
        same_sets(|f| g.tile_id_sets_conversion.visit(f), id, t.like);
        same_sets(|f| g.tile_id_sets_for_advanced_collision.visit(f), id, t.like);
        same_sets(|f| g.tile_id_sets_room_needs.visit(f), id, t.like);
        same_sets(|f| g.tile_id_sets_tile_cut_ignore.visit(f), id, t.like);
        same_sets(|f| g.tile_id_sets_wiring.visit(f), id, t.like);
        // Lists of numbers: what makes a room, and what counts for a biome.
        g.tile_id_sets_room_needs.visit(&mut |n, v| if n.ends_with("Types") { grow(id, t.like)(n, v) });
        g.tile_id_sets.visit(&mut |n, v| if n.ends_with("CountCollection") { grow(id, t.like)(n, v) });
        let merge = g.main.tile_merge.get();
        if !merge.is_null() && !merge.at(t.like as usize).get().is_null() {
            merge.at(id as usize).set(merge.at(t.like as usize).get().copy());
            for row in (0..merge.len()).map(|n| merge.at(n as usize).get()).filter(|r| !r.is_null() && r.len() > id) {
                row.at(id as usize).set(row.at(t.like as usize).get());
            }
        }
        recipe::add_tile_counts_as(g, id, t.like);
        let data = g.tile_object_data.data.get();
        data.set(id, if t.pylon.is_some() { super::pylons::plan(g, data.get(t.like)) } else { data.get(t.like) });
        if let Some(size) = t.size.filter(|_| !data.get(id).is_null()) {
            data.set(id, of_size(g, data.get(id), size, t.image.as_ref().map_or(0, |i| i.1 .1)));
        }
        if (t.floating || t.style_frames > 1) && !data.get(id).is_null() {
            let of = data.get(id);
            let was = g.tile_object_data.read_only_data.get();
            // Never on the plan it shares with vanilla's.
            let o = if t.size.is_some() { of } else { of_size(g, of.clone(), (tile_object_data::get_width(g, &of), tile_object_data::get_height(g, &of)), t.image.as_ref().map_or(0, |i| i.1 .1)) };
            g.tile_object_data.read_only_data.set(false);
            if t.floating {
                tile_object_data::set_anchor_bottom(g, &o, Default::default());
            }
            if t.style_frames > 1 {
                tile_object_data::set_style_horizontal(g, &o, true);
                tile_object_data::set_style_multiplier(g, &o, t.style_frames);
                tile_object_data::set_style_wrap_limit(g, &o, t.style_frames);
            }
            tile_object_data::calculate(g, &o);
            g.tile_object_data.read_only_data.set(was);
            data.set(id, o);
        }
        if t.stand_on {
            g.main.tile_solid_top.get().at(id as usize).set(true);
        }
        if g.main.tile_frame_important.get().at(id as usize).get() && data.get(id).is_null() {
            g.mods.notes.borrow_mut().push(format!("{}: vanilla has no plan of what it is like: every tile of it stands alone", t.key));
        }
    }
    for (id, w) in l.walls() {
        same_sets(of_main("Terraria.Main.wall"), id, w.like);
        same_sets(|f| g.wall_id_sets.visit(f), id, w.like);
        same_sets(|f| g.wall_id_sets_conversion.visit(f), id, w.like);
    }
}

/// The plan of `like` for another number of tiles, that stands on the ground. `picture`: how high its picture is.
fn of_size(g: &Game, like: Ref<tile_object_data::Object>, (wide, high): (i32, i32), picture: i32) -> Ref<tile_object_data::Object> {
    use tile_object_data as d;
    let was = g.tile_object_data.read_only_data.get();
    g.tile_object_data.read_only_data.set(false);
    let o = d::new(g, Ref::default());
    d::full_copy_from_tile_object_data(g, &o, like);
    d::set_alternates2(g, &o, List::from_vec(vec![]));
    d::set_width(g, &o, wide);
    d::set_height(g, &o, high);
    let mut heights = vec![16; high as usize];
    if picture % 18 == 2 || picture % (high * 18 + 2) == 0 {
        heights[high as usize - 1] = 18;
    }
    d::set_coordinate_heights(g, &o, Arr::from_vec(heights));
    d::set_origin(g, &o, crate::state::point16::new_i32_i32(g, wide / 2, high - 1));
    d::set_anchor_top(g, &o, Default::default());
    d::set_anchor_bottom(g, &o, crate::state::anchor_data::new(g, SOLID_TILE, wide, 0));
    d::set_anchor_wall(g, &o, false);
    d::calculate(g, &o);
    g.tile_object_data.read_only_data.set(was);
    o
}
/// `AnchorType.SolidTile`.
const SOLID_TILE: i32 = 1;

// ---- Ore

/// Each step of the world's making is told on a line `[STEP] mod<tab>number`.
pub static TELL_STEPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A world was read: the veins of the mods' ores that are not in it yet.
pub fn spread(g: &Game) {
    let fresh = g.mods.tiles.fresh.take();
    for (id, t) in g.mods.loaded.tiles() {
        let Some(o) = t.ore.as_ref().filter(|o| fresh || o.old_worlds) else { continue };
        if g.mods.tiles.ores.borrow_mut().insert(t.key.clone()) {
            let n = veins(g, id, &t.key, o);
            println!("[MODS] {}: {n} veins in {}", t.key, g.main.world_name.get().0.as_deref().unwrap_or("the world"));
        }
    }
    if fresh {
        let before = g.main.rand.get();
        g.main.rand.set(Ref::new(Rand::new(main::get_world_id(g))));
        let made = g.world_gen.generating_world.get();
        g.world_gen.generating_world.set(true);
        g.mods.each_world(|m| m.world_generate(g));
        g.world_gen.generating_world.set(made);
        g.main.rand.set(before);
    }
}

fn veins(g: &Game, id: i32, key: &str, o: &Ore) -> i32 {
    let (wide, high) = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    let at = |depth: usize| [10, g.main.world_surface.get() as i32, g.main.rock_layer.get() as i32, high - 200, high - 10][depth].clamp(10, high - 10);
    let (top, bottom) = (at(o.depth.0), at(o.depth.1));
    if top >= bottom || wide <= 20 {
        return 0;
    }
    // The same world gets the same veins, whatever else has used the game's random numbers.
    let seed = key.bytes().fold(main::get_world_id(g), |n, b| (n ^ b as i32).wrapping_mul(16_777_619));
    let before = g.main.rand.get();
    g.main.rand.set(Ref::new(Rand::new(seed)));
    let made = g.world_gen.generating_world.get();
    g.world_gen.generating_world.set(true);
    let n = (wide as f64 * high as f64 / 100_000.0 * o.veins).ceil() as i32;
    for _ in 0..n {
        let r = g.rand();
        let (x, y) = (r.next_i32_i32(10, wide - 10), r.next_i32_i32(top, bottom));
        let (size, length) = (r.next_i32_i32(o.size.0, o.size.1 + 1), r.next_i32_i32(o.length.0, o.length.1 + 1));
        world_gen::ore_runner(g, x, y, size as f64, length, id, -1, None, -1, -1);
    }
    g.world_gen.generating_world.set(made);
    g.main.rand.set(before);
    n
}

// ---- In the file of the world

/// Runs `write` while every tile and wall of a mod is the one it is like; where they are, by `tiles/x,y,height;…` and `walls/…`, with that one's number.
pub fn without_tiles<R>(g: &Game, write: impl FnOnce() -> R) -> (Vec<(String, String, i32)>, R) {
    let l = &g.mods.loaded;
    if l.tiles.is_empty() && l.walls.is_empty() {
        return (vec![], write());
    }
    type Runs = Vec<Vec<(i32, i32, i32)>>;
    fn put(runs: &mut Runs, n: usize, x: i32, y: i32) {
        match runs[n].last_mut() {
            Some(r) if r.0 == x && r.1 + r.2 == y => r.2 += 1,
            _ => runs[n].push((x, y, 1)),
        }
    }
    let (mut tiles, mut walls): (Runs, Runs) = (vec![vec![]; l.tiles.len()], vec![vec![]; l.walls.len()]);
    for x in 0..g.main.max_tiles_x.get() {
        for y in 0..g.main.max_tiles_y.get() {
            let t = g.grid.at(x, y);
            if t.is_null() {
                continue;
            }
            let own = enter_tile(g, t);
            if own >= 0 {
                put(&mut tiles, (own - VANILLA_TILES) as usize, x, y);
            }
            let own = enter_wall(g, t);
            if own >= 0 {
                put(&mut walls, (own - VANILLA_WALLS) as usize, x, y);
            }
        }
    }
    let counts = (g.tile_id.count.get(), g.wall_id.count.get());
    g.tile_id.count.set(VANILLA_TILES as u16);
    g.wall_id.count.set(VANILLA_WALLS as u16);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(write));
    g.tile_id.count.set(counts.0);
    g.wall_id.count.set(counts.1);
    let back = |runs: &Runs, first: i32, set: &dyn Fn(TileRef, u16)| {
        for (id, all) in (first..).zip(runs) {
            all.iter().for_each(|&(x, y, h)| (y..y + h).for_each(|y| set(g.grid.at(x, y), id as u16)));
        }
    };
    back(&tiles, VANILLA_TILES, &|t, id| t.type_.set(id));
    back(&walls, VANILLA_WALLS, &|t, id| t.wall.set(id));
    let text = |what: &str, runs: &[(i32, i32, i32)]| format!("{what}/{}", runs.iter().map(|(x, y, h)| format!("{x},{y},{h}")).collect::<Vec<_>>().join(";"));
    let rows = l.tiles().zip(&tiles).filter(|t| !t.1.is_empty()).map(|((_, t), r)| (text("tiles", r), t.key.clone(), t.like));
    let rows = rows.chain(l.walls().zip(&walls).filter(|w| !w.1.is_empty()).map(|((_, w), r)| (text("walls", r), w.key.clone(), w.like))).collect();
    (rows, r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
}

/// Puts the tiles or walls of one row back, where the one they are like still stands. False: the row says nothing.
pub fn put_back(g: &Game, walls: bool, runs: &str, like: i32, own: i32) -> bool {
    let read = |r: &str| match r.split(',').map(|n| n.parse::<i32>().ok()).collect::<Option<Vec<_>>>().as_deref() {
        Some(&[x, y, h]) => Some((x, y, h)),
        _ => None,
    };
    let Some(all) = runs.split(';').map(read).collect::<Option<Vec<_>>>() else { return false };
    for (x, y, h) in all {
        for y in y..y.saturating_add(h.clamp(0, 100_000)) {
            let t = if inside(g, x, y) { g.grid.at(x, y) } else { continue };
            if walls && !t.is_null() && t.wall.get() as i32 == like {
                t.wall.set(own as u16);
            } else if !walls && active(t) && t.type_.get() as i32 == like {
                t.type_.set(own as u16);
            }
        }
    }
    true
}
