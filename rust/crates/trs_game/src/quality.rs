//! Quality of life: what the player can switch on for himself (`quality.toml`; user, 2026-12-30). All of it is off at first, and the game is vanilla's then.
//! The options are read, shown and saved as the settings of a mod called `quality_of_life` (`mods::settings`), in games without mods too. Vanilla's code asks
//! here through `Host.ModHooks` (tools/worldgen-translate/ModSource.cs).

use crate::game::Game;
use crate::mods::settings::{self, Key, Setting};
use crate::state::{achievements_helper, chest, collision, item, item_slot, main, net_message, npc, player, tile, world_gen};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;
use trs_worldgen::rt::{Arr, Ref};
use trs_worldgen::vals::Vector2;

pub const NAME: &str = "quality_of_life";
pub const TITLE: &str = "Quality of Life";
/// The one that needs another: the menu does not let it be switched on without.
pub const NEEDS: (&str, &str) = ("quality_of_life:lasting_bank", "quality_of_life:lasting_potions");

/// What belongs to an option: the menu shows it behind the option's own button.
const PARTS: [(&str, &str); 10] = [
    ("lasting_bank", "lasting_potions"),
    ("magnet_range", "magnet"),
    ("vein_most", "vein"),
    ("vein_diagonal", "vein"),
    ("vein_list", "vein"),
    ("vein_mine", "vein"),
    ("vein_tile", "vein"),
    ("journey_items", "journey"),
    ("journey_npcs", "journey"),
    ("journey_enemies", "journey"),
];
/// The option a setting or a key (`quality_of_life:name`) is a part of.
pub fn part_of(key: &str) -> Option<String> {
    let name = key.strip_prefix(NAME)?.strip_prefix(':')?;
    PARTS.iter().find(|p| p.0 == name).map(|p| format!("{NAME}:{}", p.1))
}

static ALL: LazyLock<(Vec<Setting>, Vec<Key>)> = LazyLock::new(|| settings::built_in(NAME, include_str!("quality.toml")).expect("quality.toml is right"));
pub fn all() -> &'static (Vec<Setting>, Vec<Key>) {
    &ALL
}

type Player = Ref<player::Object>;
type Item = Ref<item::Object>;

/// The options as numbers, so that asking costs nothing.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct On {
    housing: bool,
    recall: bool,
    no_tombstones: bool,
    lasting: bool,
    bank_potions: bool,
    bank_items: bool,
    stack: bool,
    swap: bool,
    /// In pixels; 0: off.
    magnet: i32,
    growth: bool,
    vein: bool,
    vein_most: i32,
    diagonal: bool,
    all_items: bool,
    npcs: bool,
    enemies: bool,
}
#[derive(Default)]
struct Vein {
    kind: i32,
    pick: i32,
    left: i32,
    next: VecDeque<(i32, i32)>,
    seen: HashSet<(i32, i32)>,
}
#[derive(Default)]
pub struct State {
    on: Cell<On>,
    vein: RefCell<Vein>,
    /// The right button is still down from the click that changed the list.
    clicked: Cell<bool>,
    /// The largest stack of a mod's kind.
    most: RefCell<HashMap<i32, i32>>,
}

/// The settings were read or changed.
pub fn changed(g: &Game) {
    let of = |name: &str| settings::setting(g, &format!("{NAME}:{name}")).unwrap_or(0.0);
    let is = |name: &str| of(name) != 0.0;
    let new = On {
        housing: is("fast_housing"),
        recall: is("fast_recall"),
        no_tombstones: is("no_tombstones"),
        lasting: is("lasting_potions"),
        bank_potions: is("lasting_potions") && is("lasting_bank"),
        bank_items: is("bank_items"),
        stack: is("stack_all"),
        swap: is("hotbar_swap"),
        magnet: if is("magnet") { of("magnet_range") as i32 * 16 } else { 0 },
        growth: is("fast_growth"),
        vein: is("vein"),
        vein_most: of("vein_most") as i32,
        diagonal: is("vein_diagonal"),
        all_items: is("journey") && is("journey_items"),
        npcs: is("journey") && is("journey_npcs"),
        enemies: is("journey") && is("journey_enemies"),
    };
    let old = g.mods.quality.on.replace(new);
    if old.stack != new.stack {
        restack(g);
    }
}
fn on(g: &Game) -> On {
    g.mods.quality.on.get()
}

/// The numbers are those of `ModHooks.cs`.
#[inline]
pub fn quality(g: &Game, what: i32) -> i32 {
    let on = on(g);
    match what {
        0 => on.no_tombstones as i32,
        1 => on.lasting as i32,
        2 => on.bank_potions as i32,
        _ => on.magnet,
    }
}

// ---- Journey worlds

/// Every item can be duplicated.
pub fn all_items(g: &Game) -> bool {
    on(g).all_items && main::get_is_journey_mode(g)
}
/// The rows of the menu (item, how many were given, how many are wanted; `host_write::research`), as if all were given. Only the window reads it: nothing of it is saved.
pub fn as_if_given(rows: &mut [u8]) {
    rows.chunks_exact_mut(12).for_each(|r| r.copy_within(8..12, 4));
}

/// The summon buttons: `kind` is a net id. A boss comes as its item would call it, everything else stands beside the player.
/// A townsperson is there only once: who is there already comes. Only in one's own world: a server would not know of it.
pub fn summon(g: &Game, p: &Player, kind: i32, enemy: bool) -> bool {
    let o = on(g);
    let known = g.content_samples.npcs_by_net_id.get();
    if !main::get_is_journey_mode(g) || !(if enemy { o.enemies } else { o.npcs }) || g.main.net_mode.get() != 0 || p.dead.get() || kind == 0 || !known.contains_key(&kind) {
        return false;
    }
    let like = known.get(&kind);
    let me = p.who_am_i.get();
    let own_way = match kind {
        // Only over the lava of the underworld.
        113 => {
            npc::spawn_wof(g, p.position.get());
            return npc::any_np_cs(g, 113);
        }
        // It needs its altar; its pieces come with it.
        245 => false,
        13 => true,
        _ => like.boss.get(),
    };
    if own_way {
        npc::spawn_on_player(g, me, kind, 0.0, 0.0, 0.0, 0.0);
        return true;
    }
    let (w, h) = (like.width.get(), like.height.get());
    let feet = p.position.get().y + p.height.get() as f32;
    let middle = p.position.get().x + p.width.get() as f32 / 2.0;
    // Enemies a little farther away; the nearest place that is free, or where the player is.
    let far = if enemy { 20 } else { 4 };
    let side = p.direction.get();
    let places = [side, -side].into_iter().flat_map(|s| (0..=far).rev().map(move |x| s * x)).flat_map(|x| [0, -1, 1, -2, 2, -3, 3, -4, 4].map(|y| (x, y)));
    let at = places.map(|(x, y)| (middle + x as f32 * 16.0, feet + y as f32 * 16.0)).find(|&(x, y)| {
        let corner = Vector2::new_f32_f32(x - w as f32 / 2.0, y - h as f32);
        world_gen::in_world_i32_i32_i32(g, (x / 16.0) as i32, (y / 16.0) as i32, 10) && !collision::solid_collision_vector2_i32_i32(g, corner, w, h)
    });
    let (x, y) = at.unwrap_or((middle, feet));
    let all = g.main.npc.get();
    let there = like.town_npc.get().then(|| (0..g.main.max_np_cs.get()).map(|i| all.at(i as usize).get()).find(|n| n.active.get() && n.type_.get() == like.type_.get())).flatten();
    if let Some(n) = there {
        n.position.set(Vector2::new_f32_f32(x - n.width.get() as f32 / 2.0, y - n.height.get() as f32));
        n.velocity.set(Default::default());
        return true;
    }
    let n = npc::new_npc(g, npc::get_spawn_source_for_natural_spawn(g), x as i32, y as i32, kind, 0, 0.0, 0.0, 0.0, 0.0, 255);
    if n >= g.main.max_np_cs.get() {
        return false;
    }
    let n = all.at(n as usize).get();
    if n.town_npc.get() {
        n.homeless.set(true);
        n.home_tile_x.set((x / 16.0) as i32);
        n.home_tile_y.set((y / 16.0) as i32);
    }
    true
}

// ---- Townspeople

/// By day too, when he is not at home; the caller sees to it that nobody looks.
#[inline]
pub fn goes_home(g: &Game, _n: Ref<npc::Object>, x: i32, y: i32, home_x: i32, home_y: i32) -> bool {
    on(g).housing && ((x - home_x).abs() > 4 || (y - home_y).abs() > 4)
}

// ---- Potions

/// Those that do something of their own at the end of their use.
const POTIONS: [i32; 5] = [2350, 2351, 2756, 2997, 4870];
fn is_potion(i: &Item) -> bool {
    POTIONS.contains(&i.type_.get()) || i.consumable.get() && (i.heal_life.get() > 0 || i.heal_mana.get() > 0 || i.buff_type.get() > 0 && !i.summon.get())
}
#[inline]
pub fn uses_up(g: &Game, _p: Player, i: Item) -> bool {
    !(on(g).lasting && is_potion(&i))
}
fn in_bank(b: &Ref<chest::Object>) -> Vec<Item> {
    (0..b.max_items.get()).map(|n| b.item.get().at(n as usize).get()).filter(|i| !i.is_null() && i.type_.get() > 0 && i.stack.get() > 0).collect()
}
/// What the potions he carries do does not run out.
fn last(g: &Game, p: &Player) {
    let mut all: Vec<Item> = (0..58).map(|n| p.inventory.get().at(n).get()).collect();
    if player::use_void_bag(g, p) {
        all.extend(in_bank(&p.bank4.get()));
    }
    if on(g).bank_potions {
        all.extend(in_bank(&p.bank.get()));
    }
    let (kinds, times) = (p.buff_type.get(), p.buff_time.get());
    for i in all.iter().filter(|i| i.stack.get() > 0 && i.buff_type.get() > 0 && is_potion(i)) {
        let full = if i.buff_time.get() > 0 { i.buff_time.get() } else { 3600 };
        for n in 0..kinds.len() as usize {
            if kinds.at(n).get() == i.buff_type.get() && (1..full).contains(&times.at(n).get()) {
                times.at(n).set(full);
            }
        }
    }
}

// ---- Recall

/// When it does what it does, in ticks before the end of its use.
fn recalls_at(i: &Item) -> Option<i32> {
    match i.type_.get() {
        50 | 3124 | 3199 | 4263 | 4819 | 5358..=5361 => Some(i.use_time.get() / 2),
        2350 | 4870 => Some(20),
        _ => None,
    }
}
/// Its use starts just before that.
#[inline]
pub fn use_time(g: &Game, i: &Item, frames: i32) -> i32 {
    if !on(g).recall { frames } else { recalls_at(i).map_or(frames, |at| frames.min(at + 1)) }
}
/// And ends just after.
fn end_recall(g: &Game, p: &Player) {
    let i = p.inventory.get().at(player::get_selected_item(g, p) as usize).get();
    if recalls_at(&i).is_some_and(|at| (1..=at).contains(&p.item_time.get())) {
        p.item_time.set(0);
        p.item_animation.set(0);
    }
}

// ---- The piggy bank

/// What only shows something. The lucky clover is told by the same code, but it does something.
pub fn bank_items(g: &Game, p: Player) {
    if !on(g).bank_items {
        return;
    }
    for i in in_bank(&p.bank.get()) {
        let kind = i.type_.get();
        if kind != 5574 {
            player::refresh_info_accs_from_item_type(g, &p, kind);
        }
        // Wires and rulers; not what changes how one builds or picks up.
        match kind {
            3611 | 3619 => p.info_acc_mech_show_wires.set(true),
            _ => {}
        }
        if matches!(kind, 486 | 3611) {
            p.ruler_line.set(true);
        }
        if matches!(kind, 2799 | 3611) {
            p.ruler_grid.set(true);
        }
    }
}

// ---- Hotbar swap

/// The item the player points at and the one in a hotbar slot change places; of one kind, the hotbar's stack is filled first. `false`: there is nothing to
/// change here, the key chooses the hotbar slot as in vanilla.
pub fn hotbar_swap(g: &Game, p: &Ref<player::Object>, inv: &Arr<Item>, context: i32, slot: usize, hot: usize) -> bool {
    let bar = p.inventory.get();
    let (a, b) = (inv.at(slot).get(), bar.at(hot).get());
    if !on(g).swap || item::get_is_air(g, &a) || a.same(&b) {
        return false;
    }
    // As a click on a slot: not while something is in use or in the hand, nor where the other item may not lie.
    let air = item::get_is_air(g, &b);
    if main::local_player_has_pending_inventory_actions(g)
        || !item::get_is_air(g, &g.main.mouse_item.get())
        || p.item_animation.get() != 0
        || p.item_time.get() != 0
        || !air && item_slot::pick_item_movement_action(g, inv.clone(), context, slot as i32, b.clone()) != 0
    {
        return true;
    }
    a.new_and_shiny.set(false);
    let room = b.max_stack.get() - b.stack.get();
    if !air && room > 0 && item::can_stack(g, a.clone(), b.clone()) {
        let n = room.min(a.stack.get());
        b.stack.set(b.stack.get() + n);
        a.stack.set(a.stack.get() - n);
        if a.stack.get() <= 0 {
            inv.at(slot).set(item::new(g));
        }
    } else {
        // Two references: what lies in the chest is never the one in the hotbar too.
        inv.at(slot).set(if air { item::new(g) } else { b });
        bar.at(hot).set(a);
        if !unsafe { g.item_slot.retain_favorite_on_move_at.r() }.at(context as usize).get() {
            inv.at(slot).get().favorited.set(false);
            bar.at(hot).get().favorited.set(false);
        }
    }
    if !(0..=2).contains(&context) {
        achievements_helper::notify_item_pickup_player_item(g, p.clone(), bar.at(hot).get());
    }
    crate::effects::sound_of_near(g, 7, -1, -1, 1, 1.0, 0.0);
    if context == 3 && g.main.net_mode.get() == 1 {
        net_message::send_data(g, 32, -1, -1, Default::default(), p.chest.get(), slot as f32, 0.0, 0.0, 0, 0, 0);
    }
    true
}

// ---- Stacks

/// In vanilla everything but coins and what is used at once stacks to 9999 already, if the modifier is the same. So what is left is the modifier, and the items
/// of mods, which can have a limit of their own.
const MOST: i32 = 9999;
/// What an item is made with.
#[inline]
pub fn stack(g: &Game, kind: i32, most: i32) -> i32 {
    if on(g).stack && crate::mods::own_item(kind) { most.max(MOST) } else { most }
}
/// A stack from the time when it was on is not cut when it is off.
#[inline]
pub fn most_stack(_g: &Game, i: Item) -> i32 {
    if crate::mods::own_item(i.type_.get()) { i.max_stack.get().max(MOST) } else { i.max_stack.get() }
}
/// Two of one kind that are about to be stacked: both get the better modifier, so that nothing good is lost whichever way they go. An item is worth more the
/// better its modifier is.
pub fn stacks_with(g: &Game, a: Item, b: Item) -> bool {
    if !on(g).stack || a.type_.get() <= 0 {
        return false;
    }
    let (worse, better) = if a.value.get() < b.value.get() { (&a, &b) } else { (&b, &a) };
    let (prefix, special) = (better.prefix.get(), worse.shop_special_currency.get());
    item::reset_prefix(g, worse);
    if prefix != 0 {
        crate::given::item_prefix_i32(g, worse, prefix as i32);
    }
    worse.shop_special_currency.set(special);
    true
}
/// The items of mods that are there already.
fn restack(g: &Game) {
    let fit = |i: &Item| {
        if i.is_null() || !crate::mods::own_item(i.type_.get()) {
            return;
        }
        let kind = i.type_.get();
        let known = g.mods.quality.most.borrow().get(&kind).copied();
        let most = known.unwrap_or_else(|| {
            let new = item::new(g);
            crate::given::item_set_defaults(g, &new, kind, Default::default());
            g.mods.quality.most.borrow_mut().insert(kind, new.max_stack.get());
            new.max_stack.get()
        });
        i.max_stack.set(most);
    };
    g.mods.quality.most.borrow_mut().clear();
    let of_chest = |c: &Ref<chest::Object>| {
        if !c.is_null() && !c.item.get().is_null() {
            c.item.get().to_list().to_vec().iter().for_each(fit);
        }
    };
    let m = &g.main;
    for p in m.player.get().to_list().to_vec().iter().filter(|p| !p.is_null()) {
        for list in [p.inventory.get(), p.armor.get(), p.dye.get(), p.misc_equips.get(), p.misc_dyes.get()] {
            if !list.is_null() {
                list.to_list().to_vec().iter().for_each(fit);
            }
        }
        [p.bank.get(), p.bank2.get(), p.bank3.get(), p.bank4.get()].iter().for_each(of_chest);
        fit(&p.trash_item.get());
    }
    m.chest.get().to_list().to_vec().iter().for_each(of_chest);
    m.item.get().to_list().to_vec().iter().filter(|i| !i.is_null()).for_each(|i| fit(&i.inner.get()));
    m.recipe.get().to_list().to_vec().iter().filter(|r| !r.is_null()).for_each(|r| fit(&r.create_item.get()));
    fit(&m.mouse_item.get());
    fit(&m.reforge_item.get());
}

// ---- Growth

/// A tile's turn: vanilla lets a sapling or a herb grow in one of 5 to 50 of them.
pub fn grow(g: &Game, x: i32, y: i32) {
    if !on(g).growth {
        return;
    }
    let kind = || if tile::active(g, g.grid.at(x, y)) { g.grid.at(x, y).type_.get() as i32 } else { -1 };
    match kind() {
        20 | 590 | 595 | 615 => drop(world_gen::attempt_to_grow_tree_from_sapling(g, x, y, y as f64 > g.main.world_surface.get(), 0, false)),
        82 => {
            for _ in 0..200 {
                world_gen::grow_alch(g, x, y);
                if kind() != 82 {
                    break;
                }
            }
        }
        _ => {}
    }
}

// ---- Vein mining

fn mine(g: &Game, p: &Player) -> bool {
    g.main.net_mode.get() != 2 && p.who_am_i.get() == g.main.my_player.get()
}
/// The kind of a tile of the list, while the key is held.
#[inline]
pub fn vein_before(g: &Game, p: Player, x: i32, y: i32) -> i32 {
    if !on(g).vein || !mine(g, &p) || !tile::active(g, g.grid.at(x, y)) {
        return -1;
    }
    let kind = g.grid.at(x, y).type_.get() as i32;
    let held = settings::key(g, &p, "quality_of_life:vein_mine").is_ok_and(|k| k != 0);
    if held && settings::list(g, "quality_of_life:vein_list").is_ok_and(|l| l.contains(&kind)) { kind } else { -1 }
}
/// It was struck; when it is gone, the vein begins there.
pub fn vein_after(g: &Game, p: Player, x: i32, y: i32, pick: i32, kind: i32) {
    if tile::active(g, g.grid.at(x, y)) && g.grid.at(x, y).type_.get() as i32 == kind {
        return;
    }
    let mut v = g.mods.quality.vein.borrow_mut();
    if v.next.is_empty() || v.kind != kind {
        *v = Vein { kind, pick, left: on(g).vein_most - 1, ..Vein::default() };
    }
    v.seen.insert((x, y));
    around(g, &mut v, x, y);
    let _ = p;
}
fn around(g: &Game, v: &mut Vein, x: i32, y: i32) {
    for (dx, dy) in [(0, -1), (-1, 0), (1, 0), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
        if dx != 0 && dy != 0 && !on(g).diagonal {
            continue;
        }
        let at = (x + dx, y + dy);
        if world_gen::in_world_i32_i32_i32(g, at.0, at.1, 5) && v.seen.insert(at) {
            v.next.push_back(at);
        }
    }
}
/// A few tiles each tick, as the player's own strokes would mine them.
fn dig(g: &Game, p: &Player) {
    const A_TICK: i32 = 12;
    let mut v = std::mem::take(&mut *g.mods.quality.vein.borrow_mut());
    let mut done = 0;
    while done < A_TICK && v.left > 0 {
        let Some((x, y)) = v.next.pop_front() else { break };
        let t = g.grid.at(x, y);
        if !tile::active(g, t) || t.type_.get() as i32 != v.kind {
            continue;
        }
        let (mut slot, mut damage) = (0, 0);
        player::pick_tile_determine_damage(g, p, x, y, v.pick, t, true, &mut slot, &mut damage);
        if damage <= 0 {
            continue;
        }
        world_gen::kill_tile(g, x, y, false, false, false);
        if g.main.net_mode.get() == 1 {
            net_message::send_data(g, 17, -1, -1, Default::default(), 0, x as f32, y as f32, 0.0, 0, 0, 0);
        }
        (done, v.left) = (done + 1, v.left - 1);
        if !tile::active(g, g.grid.at(x, y)) {
            around(g, &mut v, x, y);
        }
    }
    if v.left > 0 && !v.next.is_empty() {
        *g.mods.quality.vein.borrow_mut() = v;
    }
}

/// The key of the list is held and a tile is clicked with the right button: it goes into the list, or out of it. The click does nothing else then.
fn vein_tile(g: &Game, p: &Player) {
    let clicked = &g.mods.quality.clicked;
    if !g.main.mouse_right.get() {
        return clicked.set(false);
    }
    if !clicked.get() {
        let held = settings::key(g, p, "quality_of_life:vein_tile").is_ok_and(|k| k != 0);
        if !held || !g.main.mouse_right_release.get() || p.mouse_interface.get() || p.dead.get() || g.main.map_fullscreen.get() {
            return;
        }
        clicked.set(true);
        change_tile(g);
    }
    g.main.mouse_right.set(false);
    crate::input::let_go(g, "MouseRight");
}
fn change_tile(g: &Game) {
    const LIST: &str = "quality_of_life:vein_list";
    let (m, at) = (&g.main, g.main.screen_position.get());
    let (x, y) = (((m.mouse_x.get() as f32 + at.x) / 16.0) as i32, ((m.mouse_y.get() as f32 + at.y) / 16.0) as i32);
    if !world_gen::in_world_i32_i32_i32(g, x, y, 0) || !tile::active(g, g.grid.at(x, y)) {
        return;
    }
    let kind = g.grid.at(x, y).type_.get() as i32;
    let Ok(mut all) = settings::list(g, LIST) else { return };
    let had = all.contains(&kind);
    if had {
        all.retain(|k| *k != kind);
    } else {
        all.push(kind);
    }
    let name = settings::tile_title(g, kind);
    match settings::set_list(g, LIST, &all) {
        Ok(()) if had => crate::mods::reach::message(g, &format!("{name} removed from Vein Mining"), 255, 165, 0),
        Ok(()) => crate::mods::reach::message(g, &format!("{name} added to Vein Mining"), 80, 220, 80),
        Err(e) => eprintln!("[QUALITY] the tile was not taken: {e}"),
    }
}

/// Each tick of a player who lives.
#[inline]
pub fn player_tick(g: &Game, p: &Player) {
    let on = on(g);
    if !mine(g, p) {
        return;
    }
    if on.lasting {
        last(g, p);
    }
    if on.vein && !g.mods.quality.vein.borrow().next.is_empty() {
        dig(g, p);
    }
}
/// The start of each, before he uses what he holds.
#[inline]
pub fn player_start(g: &Game, p: &Player) {
    let on = on(g);
    if on.recall && mine(g, p) {
        end_recall(g, p);
    }
    if on.vein && mine(g, p) {
        vein_tile(g, p);
    }
}
