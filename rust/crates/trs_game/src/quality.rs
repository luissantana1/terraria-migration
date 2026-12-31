//! Quality of life: what the player can switch on for himself (`quality.toml`; user, 2026-12-30). All of it is off at first, and the game is vanilla's then.
//! The options are read, shown and saved as the settings of a mod called `quality_of_life` (`mods::settings`), in games without mods too. Vanilla's code asks
//! here through `Host.ModHooks` (tools/worldgen-translate/ModSource.cs).

use crate::game::Game;
use crate::mods::settings::{self, Key, Setting};
use crate::state::{achievements_helper, bits_byte, chest, collision, crafting_requests, host_write, item, item_slot, main, mount, net_message, npc, player, player_input_fast_use_item_memory, player_item_space_status, player_selected_item_state, tile, world_gen};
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
const PARTS: [(&str, &str); 11] = [
    ("lasting_count", "lasting_potions"),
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
    /// So many of a kind he has to carry; 0: off.
    lasting: i32,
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
    /// An item of the bag is used once (`use_from`): the slot that is in the hand again after it.
    back: Cell<Option<i32>>,
    /// So many ticks more the key of the way home waits until the hand is free.
    home: Cell<i32>,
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
        lasting: if is("lasting_potions") { (of("lasting_count") as i32).max(1) } else { 0 },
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
        1 => keeps_wormhole(g) as i32,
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
/// Not those that give back life or mana: they are used up as ever (user, 2026-12-31).
fn is_potion(i: &Item) -> bool {
    POTIONS.contains(&i.type_.get()) || i.consumable.get() && i.heal_life.get() <= 0 && i.heal_mana.get() <= 0 && i.buff_type.get() > 0 && !i.summon.get()
}
/// All that counts as carried.
fn carried(g: &Game, p: &Player) -> Vec<Item> {
    let mut all: Vec<Item> = (0..58).map(|n| p.inventory.get().at(n).get()).filter(|i| i.stack.get() > 0).collect();
    if player::use_void_bag(g, p) {
        all.extend(in_bank(&p.bank4.get()));
    }
    if on(g).bank_potions {
        all.extend(in_bank(&p.bank.get()));
    }
    all
}
/// Whether there are as many of this kind as the setting asks for (user, 2026-12-31).
fn enough(g: &Game, all: &[Item], kind: i32) -> bool {
    let most = on(g).lasting;
    most > 0 && all.iter().filter(|i| i.type_.get() == kind).map(|i| i.stack.get() as i64).sum::<i64>() >= most as i64
}
/// He goes to another player with a wormhole potion: whether vanilla takes none from the bag. The piggy bank it does not know, so one from there is taken here.
fn keeps_wormhole(g: &Game) -> bool {
    const KIND: i32 = 2997;
    let p = main::get_local_player(g);
    let one = |i: &Item| i.type_.get() == KIND && i.stack.get() > 0;
    if enough(g, &carried(g, &p), KIND) {
        return true;
    }
    if !on(g).bank_potions || (0..58).any(|n| one(&p.inventory.get().at(n).get())) {
        return false;
    }
    let Some(i) = in_bank(&p.bank.get()).into_iter().find(one) else { return false };
    i.stack.set(i.stack.get() - 1);
    if i.stack.get() <= 0 {
        item::turn_to_air(g, &i);
    }
    true
}
/// The same where vanilla's code does not say who uses it: whoever has it among his things.
#[inline]
pub fn runs_out(g: &Game, i: Item) -> bool {
    if on(g).lasting == 0 || !is_potion(&i) {
        return true;
    }
    let all = g.main.player.get();
    let whose = (0..255).map(|n| all.at(n).get()).find(|p| !p.is_null() && p.active.get() && (0..59).any(|n| p.inventory.get().at(n).get().same(&i)));
    whose.is_none_or(|p| uses_up(g, p, i))
}
/// Whether one of it is taken when this player uses it.
pub fn uses_up(g: &Game, p: Player, i: Item) -> bool {
    if on(g).lasting == 0 || !is_potion(&i) {
        return true;
    }
    let mut all = carried(g, &p);
    // It may be drunk from the pointer.
    if !all.iter().any(|o| o.same(&i)) {
        all.push(i.clone());
    }
    !enough(g, &all, i.type_.get())
}
fn in_bank(b: &Ref<chest::Object>) -> Vec<Item> {
    (0..b.max_items.get()).map(|n| b.item.get().at(n as usize).get()).filter(|i| !i.is_null() && i.type_.get() > 0 && i.stack.get() > 0).collect()
}
/// What the potions he carries enough of do does not run out.
fn last(g: &Game, p: &Player) {
    let all = carried(g, p);
    let (kinds, times) = (p.buff_type.get(), p.buff_time.get());
    for i in all.iter().filter(|i| i.buff_type.get() > 0 && is_potion(i) && enough(g, &all, i.type_.get())) {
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

/// What takes one home, the best first: what is not used up, then the potions of recall and of return.
const HOMEWARD: [i32; 6] = [50, 3199, 3124, 5358, 2350, 4870];
/// The key for it (user, 2026-12-30): one of these in the bag is used once. Who is using something stops that first.
fn quick_recall(g: &Game, p: &Player) {
    let home = &g.mods.quality.home;
    if settings::key(g, p, "quality_of_life:quick_recall").is_ok_and(|k| k == 3) {
        home.set(90);
    }
    if home.get() == 0 {
        return;
    }
    home.set(home.get() - 1);
    let bag = p.inventory.get();
    let found = HOMEWARD.iter().find_map(|kind| (0..50).find(|n| bag.at(*n).get().type_.get() == *kind && bag.at(*n).get().stack.get() > 0));
    let Some(slot) = found.filter(|_| !p.dead.get()) else { return home.set(0) };
    if free_hand(g, p) {
        home.set(0);
        use_once(g, p, slot as i32);
    } else {
        // The button counts again when it was let go.
        p.delay_use_item.set(true);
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

/// The mode for the keyboard alone (plan 86): the item in a slot of the hotbar goes to the rows under it, one from there to the hotbar. First onto stacks of its kind, what is
/// left into an empty slot, in the hotbar the first one, in the bag the last one, as what is picked up (user); else it stays. `false`: no such slot, or nothing in it.
pub fn other_side(g: &Game, p: &Ref<player::Object>, slot: i32) -> bool {
    let bag = p.inventory.get();
    let to = match slot {
        0..=9 => 10..50,
        10..=49 => 0..10,
        _ => return false,
    };
    let slot = slot as usize;
    let a = bag.at(slot).get();
    if !g.main.player_inventory.get() || item::get_is_air(g, &a) {
        return false;
    }
    // As a click on a slot: not while something is in use or in the hand.
    if main::local_player_has_pending_inventory_actions(g) || !item::get_is_air(g, &g.main.mouse_item.get()) || p.item_animation.get() != 0 || p.item_time.get() != 0 {
        return true;
    }
    let before = a.stack.get();
    for n in to.clone() {
        let b = bag.at(n).get();
        let room = b.max_stack.get() - b.stack.get();
        if a.stack.get() > 0 && !item::get_is_air(g, &b) && room > 0 && item::can_stack(g, a.clone(), b.clone()) {
            let n = room.min(a.stack.get());
            b.stack.set(b.stack.get() + n);
            a.stack.set(a.stack.get() - n);
            // The mark is not lost with the stack that had it.
            b.favorited.set(b.favorited.get() || a.favorited.get());
        }
    }
    let mut empty = to.filter(|n| item::get_is_air(g, &bag.at(*n).get()));
    let free = if slot < 10 { empty.next_back() } else { empty.next() };
    let mut moved = a.stack.get() != before;
    if a.stack.get() <= 0 {
        bag.at(slot).set(item::new(g));
    } else if let Some(n) = free {
        a.new_and_shiny.set(false);
        bag.at(slot).set(item::new(g));
        bag.at(n).set(a);
        moved = true;
    }
    if moved {
        crate::effects::sound_of_near(g, 7, -1, -1, 1, 1.0, 0.0);
    }
    true
}

/// The same mode: what is in two slots, given with their contexts, changes places, whether the option above is on or not. Of one kind, the stack `there` is filled first.
/// `false`: both are empty, or they are the same.
pub fn exchange(g: &Game, p: &Ref<player::Object>, here: (Arr<Item>, i32, usize), there: (Arr<Item>, i32, usize)) -> bool {
    let (a, b) = (here.0.at(here.2).get(), there.0.at(there.2).get());
    let (no_a, no_b) = (item::get_is_air(g, &a), item::get_is_air(g, &b));
    if no_a && no_b || a.same(&b) {
        return false;
    }
    // As a click on a slot: not while something is in use or in the hand, nor where one of them may not lie.
    let may = |i: &Item, to: &(Arr<Item>, i32, usize)| item::get_is_air(g, i) || item_slot::pick_item_movement_action(g, to.0.clone(), to.1, to.2 as i32, i.clone()) == 0;
    if main::local_player_has_pending_inventory_actions(g)
        || !item::get_is_air(g, &g.main.mouse_item.get())
        || p.item_animation.get() != 0
        || p.item_time.get() != 0
        || !may(&a, &there)
        || !may(&b, &here)
    {
        return true;
    }
    a.new_and_shiny.set(false);
    b.new_and_shiny.set(false);
    let room = b.max_stack.get() - b.stack.get();
    if !no_a && !no_b && room > 0 && item::can_stack(g, a.clone(), b.clone()) {
        let n = room.min(a.stack.get());
        b.stack.set(b.stack.get() + n);
        a.stack.set(a.stack.get() - n);
        if a.stack.get() <= 0 {
            here.0.at(here.2).set(item::new(g));
        }
    } else {
        here.0.at(here.2).set(if no_b { item::new(g) } else { b });
        there.0.at(there.2).set(if no_a { item::new(g) } else { a });
    }
    let bag = |context: i32| (0..=2).contains(&context);
    for (from, to) in [(&here, &there), (&there, &here)] {
        let item = to.0.at(to.2).get();
        if !unsafe { g.item_slot.retain_favorite_on_move_at.r() }.at(to.1 as usize).get() {
            item.favorited.set(false);
        }
        if bag(to.1) && !bag(from.1) && !item::get_is_air(g, &item) {
            achievements_helper::notify_item_pickup_player_item(g, p.clone(), item);
        }
        if to.1 == 3 && g.main.net_mode.get() == 1 {
            net_message::send_data(g, 32, -1, -1, Default::default(), p.chest.get(), to.2 as f32, 0.0, 0.0, 0, 0, 0);
        }
    }
    crate::effects::sound_of_near(g, 7, -1, -1, 1, 1.0, 0.0);
    true
}

/// The hotbar and the row under it change places, each item with the one above or below it (user, 2026-12-30, for the mode of the keyboard alone). The bag may be closed.
pub fn turn_rows(g: &Game, p: &Ref<player::Object>) -> bool {
    let bag = p.inventory.get();
    if (0..20).all(|n| item::get_is_air(g, &bag.at(n).get())) {
        return false;
    }
    // As a click on a slot: not while something is in use or in the hand.
    if p.dead.get()
        || main::local_player_has_pending_inventory_actions(g)
        || !item::get_is_air(g, &g.main.mouse_item.get())
        || player::get_using_or_reusing_item(g, p)
        || p.item_time.get() != 0
        || g.mods.quality.back.get().is_some()
    {
        return false;
    }
    for n in 0..10 {
        let (up, down) = (bag.at(n).get(), bag.at(n + 10).get());
        bag.at(n).set(down);
        bag.at(n + 10).set(up);
    }
    crate::effects::sound_of_near(g, 7, -1, -1, 1, 1.0, 0.0);
    true
}

// ---- Making into the bag

/// The recipe is made up to `n` times, and what it gives goes into the bag instead of the hand (user, 2026-12-30, for the mode of the keyboard alone). Each time the game is asked anew
/// whether it can be made, and there has to be room before anything is used up. The gamepad's quick craft would not do: it refuses all that does not stack. How often it was made.
pub fn make(g: &Game, p: &Ref<player::Object>, recipe: i32, n: i32, chests: bool) -> i32 {
    let recipes = g.main.recipe.get();
    if !g.main.player_inventory.get() || g.main.in_guide_craft_menu.get() || p.dead.get() || recipe < 0 || recipe >= recipes.len() {
        return 0;
    }
    // As a click on it: not while something is in use or in the hand, or flies to the chests.
    if main::local_player_has_pending_inventory_actions(g) || !item::get_is_air(g, &g.main.mouse_item.get()) || player::get_using_or_reusing_item(g, p) || player::is_stacking_items(g, p) || player::has_locked_inventory(g, p) {
        return 0;
    }
    let recipe = recipes.at(recipe as usize).get();
    let mut made = 0;
    while made < n.clamp(1, 10)
        && host_write::can_craft(g, p.clone(), recipe.clone(), false, chests)
        && player_item_space_status::get_can_take_item_to_personal_inventory(g, &mut player::item_space_item(g, p, recipe.create_item.get()))
        && item::get_is_air(g, &g.main.mouse_item.get())
    {
        crafting_requests::craft_item(g, recipe.clone(), 1, true);
        made += 1;
    }
    made
}

// ---- Effects

/// `Main.TryRemovingBuff`: what a right click on the icon of an effect does. A summon goes with its effect, who rides gets off, a pet is hidden so that it does not come back at
/// once. `false`: he does not have it, or it is a harmful one, or one of a thing that is worn (60 and 151).
pub fn remove_buff(g: &Game, p: &Ref<player::Object>, kind: i32) -> bool {
    let kinds = p.buff_type.get();
    let Some(slot) = (0..kinds.len()).find(|n| kind > 0 && kinds.at(*n as usize).get() == kind) else { return false };
    if g.main.debuff.get().at(kind as usize).get() || matches!(kind, 60 | 151) {
        return false;
    }
    let ridden = p.mount.get();
    let rides = mount::get_active2(g, &ridden) && ridden.data.get().buff.get() == kind;
    if rides {
        mount::dismount(g, &ridden, p.clone(), false);
    }
    for n in 0..2 {
        if p.misc_equips.get().at(n).get().buff_type.get() == kind {
            let mut hidden = p.hide_misc.get();
            bits_byte::set_item(g, &mut hidden, n as i32, true);
            p.hide_misc.set(hidden);
        }
    }
    crate::effects::sound_of_near(g, 12, -1, -1, 1, 1.0, 0.0);
    if !rides {
        player::del_buff(g, p, slot as i32);
    }
    true
}

// ---- Using from the bag

/// What becomes of an item that is to be used from where it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    /// A right click does it: it is worn, or a bag; of all that is not used it takes one into the hand (user).
    Click,
    /// Its use has begun.
    Started,
    No,
}
/// Used without aiming: potions, food, what calls a boss, crystals, mirrors. No weapons, tools, blocks, animals, nor what is thrown.
fn needs_no_aim(i: &Item) -> bool {
    i.use_style.get() != 0
        && i.damage.get() <= 0
        && i.create_tile.get() < 0
        && i.create_wall.get() < 0
        && i.make_npc.get() <= 0
        && i.shoot.get() <= 0
        && (i.consumable.get() || i.buff_type.get() > 0 || recalls_at(i).is_some())
}
/// It calls a minion or a sentry: it needs no aim either, for that comes to where he stands (`at_him`). Not a whip.
fn summons(i: &Item) -> bool {
    i.use_style.get() != 0 && i.summon.get() && (i.buff_type.get() > 0 || i.sentry.get())
}
/// The pointer is on him, a little to the side he looks to: what is summoned from the bag comes there, and not where the pointer lies over the bag.
fn at_him(g: &Game, p: &Player) {
    let (m, at, corner) = (&g.main, p.position.get(), g.main.screen_position.get());
    let [x, y] = [at.x + p.width.get() as f32 / 2.0 + p.direction.get() as f32, at.y + p.height.get() as f32 / 2.0];
    // Upside down the game mirrors it (`Main.MouseWorld`).
    let y = if p.grav_dir.get() == -1.0 { corner.y + m.screen_height.get() as f32 - y } else { y - corner.y };
    m.mouse_x.set((x - corner.x) as i32);
    m.mouse_y.set(y as i32);
}
/// The item in a slot is put on, opened or used once (user, 2026-12-30, for the mode of the keyboard alone). To be used it is for that time the chosen one, as if the hotbar had it, and
/// the game's own quick use of the gamepad presses the button (`FastUseItemMemory`). Only from the bag: what lies in a chest is never in the hand.
pub fn use_from(g: &Game, p: &Ref<player::Object>, i: &Item, context: i32, slot: i32) -> Use {
    if !g.main.player_inventory.get() || item::get_is_air(g, i) || p.dead.get() {
        return Use::No;
    }
    let opens = context == 0 && g.item_id_sets.openable_bag.get().at(i.type_.get() as usize).get();
    let worn = i.stack.get() == 1 && (item::can_be_equipped(g, i) || i.dye.get() as i32 > 0);
    let used = context == 0 && (0..50).contains(&slot) && (needs_no_aim(i) || summons(i));
    if !opens && !worn && !used {
        // With the same in the hand already it takes one more.
        return if main::local_player_has_pending_inventory_actions(g) { Use::No } else { Use::Click };
    }
    if !free_hand(g, p) {
        return Use::No;
    }
    if opens || worn {
        return Use::Click;
    }
    use_once(g, p, slot);
    Use::Started
}
/// As a click on a slot: not while something is in use or in the hand.
fn free_hand(g: &Game, p: &Player) -> bool {
    !main::local_player_has_pending_inventory_actions(g)
        && item::get_is_air(g, &g.main.mouse_item.get())
        && !player::get_using_or_reusing_item(g, p)
        && p.item_time.get() == 0
        && g.mods.quality.back.get().is_none()
}
/// The item in a slot of the bag is used once, and then the hotbar's slot is chosen again (`use_ends`).
fn use_once(g: &Game, p: &Player, slot: i32) {
    let item_type = p.inventory.get().at(slot as usize).get().type_.get();
    let mut state = p.selected_item_state.get();
    g.mods.quality.back.set(Some(state.selected));
    // `Update` of this tick chooses it. It asks the player what the hand holds, not this state, and goes back to the hotbar if that is nothing: with an
    // empty slot of the hotbar chosen, the item would not be used. Then it is the chosen one already.
    if item::get_is_air(g, &p.inventory.get().at(state.selected as usize).get()) {
        state.selected = slot;
    }
    state.buffered = slot;
    p.selected_item_state.set(state);
    p.release_use_item.set(true);
    g.player_input.fast_use_memory.set(player_input_fast_use_item_memory::Struct { slot, item_type, should_fast_use: true, is_mouse_item: false, player: p.clone() });
}
/// The tick after: the game goes back to what was chosen before as soon as the use is over, at once if it did not begin.
fn use_ends(g: &Game, p: &Player) {
    let mut state = p.selected_item_state.get();
    if player_selected_item_state::get_has_buffered_change(g, &mut state) {
        // It begins in this tick.
        if summons(&p.inventory.get().at(state.buffered as usize).get()) {
            at_him(g, p);
        }
        return;
    }
    if let Some(back) = g.mods.quality.back.take().filter(|b| *b != state.selected) {
        state.overridden = back;
        p.selected_item_state.set(state);
    }
    let mut memory = g.player_input.fast_use_memory.get();
    memory.should_fast_use = false;
    g.player_input.fast_use_memory.set(memory);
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
    if on.lasting > 0 {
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
    if g.mods.quality.back.get().is_some() && mine(g, p) {
        use_ends(g, p);
    }
    if on.recall && mine(g, p) {
        end_recall(g, p);
    }
    if mine(g, p) {
        quick_recall(g, p);
    }
    if on.vein && mine(g, p) {
        vein_tile(g, p);
    }
}
