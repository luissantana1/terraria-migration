//! Plan 84, stage 5: things of mods that are used, opened, lit by a wire and blown up.

use super::hooks::{Item, Npc, Of, Player};
use crate::game::Game;
use crate::state::player;
use trs_worldgen::rt::{Arr, Ref};
use trs_worldgen::vals::Rectangle;

#[inline]
pub fn uses_ammo(g: &Game, p: Player, i: Item) -> bool {
    super::hooks::ask(g.mods.who(Of::Item, i.type_.get()), |m| m.uses_ammo(g, &p))
}
/// Whether a use takes one of the stack: the mods are asked first, as they may do something then, and the player's own setting after them.
#[inline]
pub fn uses_up(g: &Game, p: Player, i: Item) -> bool {
    let all = g.mods.who(Of::Item, i.type_.get());
    let taken = all.is_empty() || {
        let at = super::blows::place(&p, &i);
        super::hooks::ask(all, |m| m.uses_up(g, &p, at))
    };
    taken && crate::quality::uses_up(g, p, i)
}
pub fn use_time(g: &Game, p: Player, i: Item, frames: i32) -> i32 {
    let speed = g.mods.who(Of::Item, i.type_.get()).iter().fold(1.0, |s, m| s * m.use_speed(g, &p));
    let frames = crate::quality::use_time(g, &i, frames);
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
    // Vanilla opens its own bags (`leave_bag`).
    if let Some(bag) = g.mods.loaded.content.bags.get(&i.type_.get()).filter(|_| super::own_item(i.type_.get()) && i.stack.get() > 0 && p.item_animation.get() == 0) {
        if g.main.mouse_right_release.get() {
            empty_bag(g, &p, i.type_.get(), bag);
            i.stack.set(i.stack.get() - 1);
            if i.stack.get() <= 0 {
                crate::given::item_set_defaults(g, &i, 0, Default::default());
            }
            crate::effects::sound_of_near(g, 7, -1, -1, 1, 1.0, 0.0);
            g.main.stack_split.set(30);
            g.main.mouse_right_release.set(false);
        }
        return true;
    }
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
/// Around vanilla's opening of one of its bags: what mods take out of it (`kept_out`), and what they add.
pub fn enter_bag(g: &Game, i: Item) {
    g.mods.opening.set(i.type_.get());
}
pub fn leave_bag(g: &Game, i: Item, p: Player, opened: bool) {
    g.mods.opening.set(0);
    if let Some(bag) = g.mods.loaded.content.bags.get(&i.type_.get()).filter(|_| opened) {
        empty_bag(g, &p, i.type_.get(), bag);
    }
}
pub fn kept_out(g: &Game, item: i32) -> bool {
    let bag = g.mods.opening.get();
    bag != 0 && g.mods.loaded.content.no_bags.contains(&(bag, item))
}
/// What is in a bag, to who opens it.
fn empty_bag(g: &Game, p: &Player, kind: i32, bag: &[super::content::Inside]) {
    let from = player::get_item_source_open_item(g, p, kind);
    let give = |item: i32, n: i32| player::quick_spawn_item_i_entity_source_i32_i32(g, p, from.clone(), item, n);
    let so = |one: &super::content::Inside| one.when.as_ref().is_none_or(|w| match w {
        super::content::When::Mark(name) => super::npcs::mark_holds_for(g, name, (-1, p.who_am_i.get())),
        w => super::apply::holds(g, w),
    });
    let falls = |one: &super::content::Inside| so(one) && g.rand().next_i32(one.chance.1) < one.chance.0;
    let mut tried: Vec<&str> = vec![];
    for one in bag {
        let picked: Vec<&super::content::Inside> = match one.group.as_ref() {
            None => if falls(one) { vec![one] } else { vec![] },
            Some((word, _)) if tried.contains(&word.as_str()) => continue,
            Some((word, least)) => {
                tried.push(word);
                let all: Vec<_> = bag.iter().filter(|o| o.group.as_ref().is_some_and(|w| w.0 == *word)).collect();
                let any = || all[g.rand().next_i32(all.len() as i32) as usize];
                if *least {
                    let some: Vec<_> = all.iter().copied().filter(|o| falls(o)).collect();
                    if some.is_empty() { Some(any()).filter(|o| so(o)).into_iter().collect() } else { some }
                } else {
                    Some(any()).filter(|o| falls(o)).into_iter().collect()
                }
            }
        };
        for one in picked {
            match one.item {
                Ok(item) => give(item, g.rand().next_i32_i32(one.stack.0, one.stack.1 + 1)),
                Err(npc) => coins_of(g, npc).into_iter().for_each(|(item, n)| give(item, n)),
            }
        }
    }
}
/// As vanilla's bags have them: the worth of the boss, now and then a little more.
fn coins_of(g: &Game, kind: i32) -> Vec<(i32, i32)> {
    let n = crate::state::npc::new(g);
    crate::state::npc::set_defaults(g, &n, kind, Default::default());
    let mut worth = n.value.get();
    for (often, least, most) in [(5, 5, 11), (10, 10, 21), (15, 15, 31), (20, 20, 41)] {
        if g.rand().next_i32(often) == 0 {
            worth *= 1.0 + g.rand().next_i32_i32(least, most) as f32 * 0.01;
        }
    }
    let mut left = worth as i64;
    [(74, 1_000_000), (73, 10_000), (72, 100), (71, 1)].into_iter().filter_map(|(item, each)| {
        let n = left / each;
        left %= each;
        (n > 0).then_some((item, n as i32))
    }).collect()
}
pub fn tile_wire(g: &Game, x: i32, y: i32) -> bool {
    let kind = super::reach::tile(g, x, y);
    let all = g.mods.who(Of::Tile, kind);
    all.iter().filter(|m| m.tile_wire(g, x, y).is_some()).count() > 0 && kind >= super::load::VANILLA_TILES
}
pub fn tile_explodes(g: &Game, x: i32, y: i32) -> bool {
    super::hooks::ask(g.mods.who(Of::Tile, super::reach::tile(g, x, y)), |m| m.tile_explodes(g, x, y))
}
