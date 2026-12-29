//! Plan 84, stage 5: things of mods that are used, opened, lit by a wire and blown up.

use super::hooks::{Item, Npc, Of, Player};
use crate::game::Game;
use trs_worldgen::rt::{Arr, Ref};
use trs_worldgen::vals::Rectangle;

#[inline]
pub fn uses_ammo(g: &Game, p: Player, i: Item) -> bool {
    super::hooks::ask(g.mods.who(Of::Item, i.type_.get()), |m| m.uses_ammo(g, &p))
}
pub fn use_time(g: &Game, p: Player, i: Item, frames: i32) -> i32 {
    let speed = g.mods.who(Of::Item, i.type_.get()).iter().fold(1.0, |s, m| s * m.use_speed(g, &p));
    if speed == 1.0 || frames <= 0 { frames } else { ((frames as f32 / speed) as i32).max(1) }
}
#[inline]
pub fn use_style(g: &Game, p: Player, i: Item, hold: bool) {
    g.mods.who(Of::Item, i.type_.get()).iter().for_each(|m| m.use_style(g, &p, hold));
}
#[inline]
pub fn blade(g: &Game, p: Player, i: Item, r: Rectangle) {
    g.mods.who(Of::Item, i.type_.get()).iter().for_each(|m| m.blade(g, &p, [r.x, r.y, r.width, r.height]));
}
#[inline]
pub fn may_strike(g: &Game, p: Player, i: Item, n: Npc) -> bool {
    super::hooks::ask(g.mods.who(Of::Item, i.type_.get()), |m| m.may_strike(g, &p, &n))
}
/// Only what lies in his own bag, and once for each click.
pub fn open_item(g: &Game, inv: Arr<Ref<crate::state::item::Object>>, context: i32, slot: i32) -> bool {
    if context != 0 || !g.main.mouse_right.get() || g.mods.hooks.get().is_none() {
        return false;
    }
    let p = g.main.player.get().at(g.main.my_player.get() as usize).get();
    let i = inv.at(slot as usize).get();
    let all = g.mods.who(Of::Item, i.type_.get());
    if i.stack.get() <= 0 || p.item_animation.get() > 0 || !all.iter().any(|m| m.can_open(g, &p, slot)) {
        return false;
    }
    if g.main.mouse_right_release.get() {
        g.main.mouse_right_release.set(false);
        g.main.stack_split.set(30);
        if super::hooks::ask(all, |m| m.open(g, &p, slot)) {
            i.stack.set(i.stack.get() - 1);
            if i.stack.get() <= 0 {
                crate::given::item_set_defaults(g, &i, 0, Default::default());
            }
        }
    }
    true
}
pub fn tile_wire(g: &Game, x: i32, y: i32) -> bool {
    let kind = super::reach::tile(g, x, y);
    let all = g.mods.who(Of::Tile, kind);
    all.iter().filter(|m| m.tile_wire(g, x, y).is_some()).count() > 0 && kind >= super::load::VANILLA_TILES
}
pub fn tile_explodes(g: &Game, x: i32, y: i32) -> bool {
    super::hooks::ask(g.mods.who(Of::Tile, super::reach::tile(g, x, y)), |m| m.tile_explodes(g, x, y))
}
