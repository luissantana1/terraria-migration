//! Plan 82, 14c-2: the mods' NPCs. While vanilla's code runs for one, it has the number of the one of vanilla it is like (`enter_npc`, `leave_npc`); for its
//! own code, its death, its drops and its name it has its own.

use super::apply::{holds, FIRST_SHOP};
use super::content::npc_field;
use super::hooks::{ask, Hooks, Npc, Of, Player};
use super::load::{Arrives, What};
use crate::game::Game;
use crate::state::*;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use terraria_rs::item::modded::{FIRST_HEAD, VANILLA_NPCS};
use trs_worldgen::rt::{Ref, Str};

/// An NPC and the numbers it had before.
struct Worn {
    who: Npc,
    /// Its own number, 0 when there is nothing to put back.
    own: i32,
    before: (i32, i32),
    now: i32,
    /// It is a boss of a mod that dies: its mark is set when this ends, after its drops are chosen.
    beaten: bool,
}

#[derive(Default)]
pub struct Npcs {
    worn: RefCell<Vec<Worn>>,
    /// Townspeople of mods with a shop, in the order of their numbers.
    shops: OnceCell<Vec<i32>>,
    /// The marks drops ask for, by the number they know them by.
    marks: RefCell<Vec<String>>,
    /// What code wants to have said (`talk`).
    pub talk: RefCell<Option<String>>,
}

#[inline]
fn none(g: &Game) -> bool {
    g.mods.loaded.npcs.is_empty()
}

/// `NPC.SetDefaults`: which kind vanilla makes it as. What is made anew wears nothing any more.
#[inline]
pub fn npc_like(g: &Game, n: Npc, kind: i32) -> i32 {
    if none(g) {
        return kind;
    }
    g.mods.npcs.worn.borrow_mut().iter_mut().filter(|w| w.who.same(&n)).for_each(|w| w.own = 0);
    npc_like_kind(g, kind)
}
/// The kind of vanilla a number stands for.
#[inline]
pub fn npc_like_kind(g: &Game, kind: i32) -> i32 {
    g.mods.loaded.npc(kind).map_or(kind, |m| m.like)
}

/// In `NPC.SetDefaults`, before the difficulty; `id` also below 0, `kind` is what was asked for.
pub fn npc_numbers(g: &Game, n: Npc, id: i32, kind: i32) {
    let own = g.mods.loaded.npc(kind);
    let set = |(name, v): &(String, toml::Value)| npc_field(&n, name, v).expect("checked when it was read");
    if own.is_some_and(|m| m.image.is_some()) {
        // A slime's picture is grey and gets its colour here; its own has its colours.
        n.alpha.set(0);
        n.color.set(Default::default());
    }
    own.into_iter().flat_map(|m| &m.changes).for_each(set);
    if let Some(s) = own.and_then(|_| g.mods.loaded.content.npc_sounds.get(&kind)) {
        let sound = |s: &Option<i32>| s.and_then(|s| crate::given::sound_of_number(g, s));
        sound(&s[0]).into_iter().for_each(|s| n.hit_sound.set(s));
        sound(&s[1]).into_iter().for_each(|s| n.death_sound.set(s));
    }
    let all = &g.mods.loaded.content.npcs;
    if !all.is_empty() {
        all.get(&if own.is_some() { kind } else { id }).into_iter().flatten().for_each(set);
    }
}
/// At its end: a mod's gets its own number.
#[inline]
pub fn npc_made(g: &Game, n: Npc, kind: i32) {
    if g.mods.loaded.npc(kind).is_some() {
        n.type_.set(kind);
        n.net_id.set(kind);
    }
}

/// Its own number, whatever it wears now.
pub fn npc_kind(g: &Game, n: &Npc) -> i32 {
    let now = n.type_.get();
    if none(g) || now >= VANILLA_NPCS {
        return now;
    }
    g.mods.npcs.worn.borrow().iter().rev().find(|w| w.own != 0 && w.now == now && w.who.same(n)).map_or(now, |w| w.own)
}

/// `NPC.BannerID`: `id` is what vanilla says.
pub fn npc_own_kind(g: &Game, n: Npc, id: i32) -> i32 {
    let own = npc_kind(g, &n);
    if own >= VANILLA_NPCS { own } else { id }
}

/// `like`: vanilla's code sees the one it is like; else its own number.
#[inline]
pub fn enter_npc(g: &Game, n: Npc, like: bool) {
    if none(g) {
        return;
    }
    let own = npc_kind(g, &n);
    let before = (n.type_.get(), n.net_id.get());
    let m = g.mods.loaded.npc(own);
    let now = m.map_or(own, |m| if like { m.like } else { own });
    if m.is_some() {
        n.type_.set(now);
        n.net_id.set(now);
    }
    g.mods.npcs.worn.borrow_mut().push(Worn { who: n, own: if m.is_some() { own } else { 0 }, before, now, beaten: false });
}
#[inline]
pub fn leave_npc(g: &Game, n: Npc) {
    if none(g) {
        return;
    }
    // An exception may have left some behind.
    while let Some(w) = { g.mods.npcs.worn.borrow_mut().pop() } {
        if let Some(m) = g.mods.loaded.npc(w.own).filter(|_| w.beaten) {
            set_mark(g, &m.key, 1);
        }
        // Vanilla's code may have made it into another kind.
        if w.own != 0 && w.who.type_.get() == w.now {
            w.who.type_.set(w.before.0);
            w.who.net_id.set(w.before.1);
        }
        if w.who.same(&n) {
            break;
        }
    }
}

/// Asks the mods about an NPC, which has its own number meanwhile.
fn own<R>(g: &Game, n: &Npc, nobody: R, f: impl FnOnce(&[Rc<dyn Hooks>]) -> R) -> R {
    let all = g.mods.who(Of::Npc, npc_kind(g, n));
    if all.is_empty() {
        return nobody;
    }
    enter_npc(g, n.clone(), false);
    let r = f(all);
    leave_npc(g, n.clone());
    r
}

#[inline]
pub fn pre_ai(g: &Game, n: Npc) -> bool {
    own(g, &n, true, |all| ask(all, |m| m.pre_ai(g, &n)))
}
#[inline]
pub fn post_ai(g: &Game, n: Npc) {
    own(g, &n, (), |all| all.iter().for_each(|m| m.post_ai(g, &n)));
}
pub fn npc_hit(g: &Game, n: Npc, direction: i32, damage: f64) {
    own(g, &n, (), |all| all.iter().for_each(|m| m.npc_hit(g, &n, direction, damage as i32)));
}
#[inline]
pub fn may_leave(g: &Game, n: Npc) -> bool {
    own(g, &n, true, |all| ask(all, |m| m.may_leave(g, &n)))
}
#[inline]
pub fn may_die(g: &Game, n: Npc) -> bool {
    own(g, &n, true, |all| ask(all, |m| m.may_die(g, &n)))
}
#[inline]
pub fn npc_frame(g: &Game, n: Npc) -> bool {
    own(g, &n, false, |all| all.iter().fold(false, |a, m| m.npc_frame(g, &n) || a))
}
#[inline]
pub fn npc_regen(g: &Game, n: Npc, damage: i32) -> i32 {
    own(g, &n, damage, |all| all.iter().fold(damage, |d, m| m.npc_regen(g, &n, d)))
}
#[inline]
pub fn npc_can_hit(g: &Game, n: Npc, p: Player) -> bool {
    own(g, &n, true, |all| ask(all, |m| m.npc_can_hit(g, &n, &p)))
}
pub fn npc_hit_player(g: &Game, n: Npc, p: Player) {
    own(g, &n, (), |all| all.iter().for_each(|m| m.npc_hit_player(g, &n, &p)));
}
/// Before what it leaves. It wears its own number now (`NPC.NPCLoot`).
pub fn pre_loot(g: &Game, n: Npc) -> bool {
    let vanilla = own(g, &n, true, |all| ask(all, |m| m.npc_kill(g, &n)));
    if g.mods.loaded.npc(npc_kind(g, &n)).is_some_and(|m| m.boss) {
        g.mods.npcs.worn.borrow_mut().iter_mut().rev().find(|w| w.who.same(&n)).into_iter().for_each(|w| w.beaten = true);
    }
    vanilla
}

/// `ContentSamples`: the name an NPC has in saves.
pub fn npc_key(g: &Game, id: i32) -> Str {
    g.mods.loaded.npc(id).map_or_else(|| npcid::search_name(id), |m| Str::new(&m.key))
}
/// The number of the head of a townsperson of a mod, or 0. (A boss's is in `NPCID.Sets.BossHeadTextures`.)
pub fn npc_head(g: &Game, kind: i32) -> i32 {
    g.mods.loaded.npc(kind).filter(|m| m.head.is_some() && !m.boss).map_or(0, |_| FIRST_HEAD + kind - VANILLA_NPCS)
}

/// What it says when it is talked to; null: vanilla's.
pub fn chat(g: &Game, n: Npc) -> Str {
    let said = own(g, &n, None, |all| all.iter().filter_map(|m| m.chat(g, &n)).last());
    let lines = || g.mods.loaded.npc(npc_kind(g, &n)).map(|m| &m.chat).filter(|c| !c.is_empty()).map(|c| c[g.rand().next_i32(c.len() as i32) as usize].clone());
    said.or_else(lines).map_or(Str::default(), |s| Str::new(&s))
}

/// One of `load::PLACES`, or a biome of a mod, for a player and a tile near him.
pub fn is_so(g: &Game, p: &Player, x: i32, y: i32, water: bool, what: &str) -> bool {
    let (m, y) = (&g.main, y as f64);
    let (surface, rock, under) = (m.world_surface.get(), m.rock_layer.get(), main::get_underworld_layer(g) as f64);
    let _ = x;
    match what {
        "forest" => player::get_shopping_zone_forest(g, p),
        "surface" => y <= surface && !player::get_zone_sky_height(g, p),
        "sky" => player::get_zone_sky_height(g, p),
        "underground" => y > surface && y <= rock,
        "cavern" => y > rock && y <= under,
        "underworld" => y > under,
        "corruption" => player::get_zone_corrupt(g, p),
        "crimson" => player::get_zone_crimson(g, p),
        "hallow" => player::get_zone_hallow(g, p),
        "jungle" => player::get_zone_jungle(g, p),
        "snow" => player::get_zone_snow(g, p),
        "desert" => player::get_zone_desert(g, p),
        "beach" => player::get_zone_beach(g, p),
        "dungeon" => player::get_zone_dungeon(g, p),
        "glowing_mushroom" => player::get_zone_glowshroom(g, p),
        "graveyard" => player::get_zone_graveyard(g, p),
        "meteor" => player::get_zone_meteor(g, p),
        "underground_desert" => player::get_zone_underground_desert(g, p),
        "water" => water,
        "day" => m.day_time.get(),
        "night" => !m.day_time.get(),
        "rain" => m.raining.get(),
        "blood_moon" => m.blood_moon.get(),
        "eclipse" => m.eclipse.get(),
        // A biome of a mod.
        w if w.contains(':') => super::biomes::in_biome(g, p, w),
        _ => false,
    }
}

/// `Spawner.TrySpawnAnNPC` has found a place: whether an NPC of a mod appears there in the place of vanilla's. Not in towns and invasions.
pub fn spawn(g: &Game, s: Ref<npc_spawner::Object>, p: Player, x: i32, y: i32) -> bool {
    if none(g) || s.spawn_friendly.get() || s.invaders.get() {
        return false;
    }
    let water = s.water_tile.get();
    for (id, m) in g.mods.loaded.npcs() {
        let code = g.mods.who(Of::Npc, id).iter().filter_map(|h| h.spawn_chance(g, &p, x, y)).last();
        let comes = match (code, &m.spawn) {
            (Some(c), _) => c > 0.0 && g.rand().next_double() < c as f64,
            (None, Some(w)) => {
                let here = |k: &String| is_so(g, &p, x, y, water, k);
                (!water || w.places.iter().any(|k| k == "water")) && w.places.iter().all(here) && w.when.as_ref().is_none_or(|k| holds(g, k)) && g.rand().next_i32(w.chance.1) < w.chance.0
            }
            _ => false,
        };
        if comes {
            npc_spawner::spawn_npc_i32_i32_i32_i32_f32_f32_f32_f32_i32(g, &s, x * 16 + 8, y * 16, id, 0, 0.0, 0.0, 0.0, 0.0, p.who_am_i.get());
            return true;
        }
    }
    false
}

/// Who moves in next: `first` when vanilla has somebody.
pub fn arrivals(g: &Game, first: i32) -> i32 {
    let mut next = first;
    for (id, m) in g.mods.loaded.npcs() {
        let code = g.mods.who(Of::Npc, id).iter().filter_map(|h| h.arrives(g)).last();
        let may = code.unwrap_or(match &m.arrives {
            Some(Arrives::Always) => true,
            Some(Arrives::When(w)) => holds(g, w),
            None => false,
        });
        if may && !npc::any_np_cs(g, id) {
            g.main.town_npc_can_spawn.get().at(id as usize).set(true);
            if next == 0 {
                next = id;
            }
        }
    }
    next
}

/// `Main.shop` has a hundred places.
const MOST_SHOPS: usize = 100 - FIRST_SHOP as usize;

pub(super) fn shop_owners(g: &Game) -> &[i32] {
    g.mods.npcs.shops.get_or_init(|| {
        let sales = &g.mods.loaded.content.sales;
        g.mods.loaded.npcs().map(|n| n.0).filter(|n| sales.iter().any(|s| s.shop == *n)).take(MOST_SHOPS).collect()
    })
}
pub fn shops(g: &Game) -> i32 {
    shop_owners(g).len() as i32
}
pub fn shop_owner(g: &Game, n: i32) -> i32 {
    shop_owners(g)[n as usize]
}

pub fn mark(g: &Game, name: &str) -> i32 {
    g.mods.marks.borrow().get(name).copied().unwrap_or(0)
}
/// 0 takes it away.
pub fn set_mark(g: &Game, name: &str, v: i32) {
    super::wire::tell_mark(g, name, v);
    let mut all = g.mods.marks.borrow_mut();
    if v == 0 { drop(all.remove(name)) } else { drop(all.insert(name.to_string(), v)) }
}
pub(super) fn mark_number(g: &Game, name: &str) -> i32 {
    let mut all = g.mods.npcs.marks.borrow_mut();
    let n = all.iter().position(|m| m == name).unwrap_or_else(|| {
        all.push(name.to_string());
        all.len() - 1
    });
    n as i32
}
pub(super) fn mark_name(g: &Game, n: i32) -> String {
    g.mods.npcs.marks.borrow()[n as usize].clone()
}
pub fn marked(g: &Game, n: i32) -> bool {
    mark(g, &mark_name(g, n)) != 0
}

/// The number of an NPC by its name, a mod's or vanilla's.
pub fn npc_number(g: &Game, name: &str) -> Option<i32> {
    g.mods.loaded.number(What::Npc, name).or_else(|| npcid::search_id(name))
}
