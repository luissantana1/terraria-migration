//! Plan 82, 14c-2: the mods' NPCs. While vanilla's code runs for one, it has the number of the one of vanilla it is like (`enter_npc`, `leave_npc`); for its
//! own code, its death, its drops and its name it has its own.

use super::apply::{holds, FIRST_SHOP};
use super::content::npc_field;
use super::hooks::{ask, Hooks, Npc, Of, Player};
use super::load::{Arrives, What};
use crate::game::Game;
use crate::state::*;
use std::cell::{Cell, OnceCell, RefCell};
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
    /// The kind it is like is marked for a moment as one that grows with a harder world.
    grows: Cell<bool>,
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
    if own.is_some() {
        let many = g.npcid_sets.trail_cache_length.get().at(kind as usize).get();
        if many as usize != n.old_pos.get().len() as usize {
            n.old_pos.set(trs_worldgen::rt::Arr::new(many));
            n.old_rot.set(trs_worldgen::rt::Arr::new(many));
        }
    }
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
/// Vanilla's numbers are set, before a harder world counts: of those that stand in the world.
pub fn npc_born(g: &Game, n: Npc, kind: i32) {
    // `NPCID.Sets.NeedsExpertScaling`: vanilla's code sees the one it is like, which has it not.
    if needs_scaling(g, kind) {
        let list = g.npcid_sets.needs_expert_scaling.get();
        let like = list.at(n.type_.get() as usize);
        g.mods.npcs.grows.set(!like.get());
        like.set(true);
    }
    if g.main.npc.get().at(n.who_am_i.get() as usize).get().same(&n) {
        g.mods.who(Of::Npc, kind).iter().for_each(|m| m.npc_born(g, &n));
    }
}
/// Of a mod's own: it grows with a harder world though it does no harm by touch.
fn needs_scaling(g: &Game, kind: i32) -> bool {
    kind >= VANILLA_NPCS && super::reach::marked_so(g, "NPCID.Sets.NeedsExpertScaling", kind) == Ok(1)
}
pub fn npc_made(g: &Game, n: Npc, kind: i32) {
    let needs = needs_scaling(g, kind);
    if g.mods.npcs.grows.take() {
        g.npcid_sets.needs_expert_scaling.get().at(n.type_.get() as usize).set(false);
    }
    if g.mods.loaded.npc(kind).is_some() {
        n.type_.set(kind);
        n.net_id.set(kind);
    }
    let all = g.mods.who(Of::Npc, kind);
    // Of those that stand in the world, and as vanilla does it: only what fights.
    let fights = needs || n.life_max.get() > 5 && n.damage.get() != 0 && !n.friendly.get() && !n.town_npc.get();
    if all.is_empty() || !fights || !main::get_expert_mode(g) || !g.main.npc.get().at(n.who_am_i.get() as usize).get().same(&n) {
        return;
    }
    let players = n.stats_are_scaled_for_this_many_players.get().max(1);
    let (mut balance, mut boost) = (1.0, 1.0);
    npc::get_stat_scaling_factors(g, players, &mut balance, &mut boost);
    // tModLoader's last number is not vanilla's `boost`: 0.85 in a master world, else 1.
    let boss = if main::get_master_mode(g) { 0.85 } else { 1.0 };
    all.iter().for_each(|m| m.npc_scaled(g, &n, players, balance, boss));
    n.life.set(n.life_max.get());
    n.def_damage.set(n.damage.get());
    n.def_defense.set(n.defense.get());
    n.def_life_max.set(n.life_max.get());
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
/// The kind of the NPC whose function runs.
pub(super) fn at_hand(g: &Game) -> Option<i32> {
    g.mods.npcs.worn.borrow().last().map(|w| if w.own != 0 { w.own } else { w.who.type_.get() })
}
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

/// `attack = { kind = "throw", shoot = "mod:bolt", damage = 20, knock_back = 2, cooldown = 30, more_cooldown = 15, delay = 1, speed = 8, rise = 10, spread = 0, time = 90, chance = 30,
/// range = 700 }` of a townsperson. What is not said is as with the one he is like.
#[derive(Debug, Clone, Default)]
pub struct Attack {
    /// Damage, pause, more pause by chance, what is thrown, after how many ticks.
    pub whole: [Option<i32>; 5],
    /// Knock-back, speed, how much higher it aims, how wide.
    part: [Option<f32>; 4],
    pub shoot: Option<String>,
    kind: Option<i32>,
    time: Option<i32>,
    chance: Option<i32>,
    range: Option<i32>,
}
const ATTACKS: [&str; 4] = ["throw", "shoot", "magic", "swing"];
pub(super) fn read_attack(mut t: toml::Table) -> Result<Attack, String> {
    use super::load::{nothing_left, part, text, whole};
    let mut n = |key: &str, least: i64| t.remove(key).map(|v| whole(&v, least, 1_000_000)).transpose().map_err(|e| format!("{key} {e}"));
    let whole = [n("damage", 0)?, n("cooldown", 0)?, n("more_cooldown", 0)?, None, n("delay", 0)?];
    let (time, chance, range) = (n("time", 1)?, n("chance", 0)?, n("range", 0)?);
    let mut p = |key: &str| t.remove(key).map(|v| part(&v)).transpose().map_err(|e| format!("{key} {e}"));
    let part = [p("knock_back")?, p("speed")?, p("rise")?, p("spread")?];
    let kind = text(&mut t, "kind")?.map(|k| ATTACKS.iter().position(|a| *a == k).map(|n| n as i32).ok_or(format!("kind is none of {}", ATTACKS.join(", ")))).transpose()?;
    let shoot = text(&mut t, "shoot")?;
    nothing_left(&t)?;
    Ok(Attack { whole, part, shoot, kind, time, chance, range })
}
/// The classes have started: vanilla's lists have the numbers of the mods' townspeople.
pub(super) fn attacks(g: &Game) {
    let s = &g.npcid_sets;
    for (id, a) in &g.mods.loaded.content.attacks {
        for (list, v) in [(&s.attack_type, a.kind), (&s.attack_time, a.time), (&s.attack_average_chance, a.chance), (&s.danger_detect_range, a.range)] {
            v.into_iter().for_each(|v| list.get().at(*id as usize).set(v));
        }
    }
}
fn attack<'a>(g: &'a Game, n: &Npc) -> Option<&'a Attack> {
    let all = &g.mods.loaded.content.attacks;
    if all.is_empty() { None } else { all.get(&npc_kind(g, n)) }
}
/// In `NPC.AI_007_TownEntities`, when vanilla has chosen the numbers of an attack.
pub fn town_whole(g: &Game, n: Npc, what: i32, vanilla: i32) -> i32 {
    // Vanilla takes a chance below the additional pause, which is at least one.
    attack(g, &n).and_then(|a| a.whole[what as usize]).unwrap_or(vanilla).max(if what == 2 { 1 } else { i32::MIN })
}
pub fn town_part(g: &Game, n: Npc, what: i32, vanilla: f32) -> f32 {
    attack(g, &n).and_then(|a| a.part[what as usize]).unwrap_or(vanilla)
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
    g.mods.marks_changed.update(|n| n.wrapping_add(1));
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
/// Of a drop: `n` is the NPC that leaves it, `p` who gets it; either may be nobody.
pub fn marked(g: &Game, mark: i32, n: Npc, p: super::hooks::Player) -> bool {
    let name = mark_name(g, mark);
    let who = (if n.is_null() { -1 } else { n.who_am_i.get() }, if p.is_null() { -1 } else { p.who_am_i.get() });
    if n.is_null() {
        return mark_holds_for(g, &name, who);
    }
    enter_npc(g, n.clone(), false);
    let r = mark_holds_for(g, &name, who);
    leave_npc(g, n);
    r
}
/// The item a boss leaves to heal with: vanilla's, or what a mod says of it.
pub fn boss_potion(g: &Game, n: Npc, vanilla: i32) -> i32 {
    g.mods.loaded.content.potions.get(&npc_kind(g, &n)).copied().unwrap_or(vanilla)
}
/// A mark of the world, or (`?MOD:n`, from `asks:n`) what the mod's own code says of it.
pub(super) fn mark_holds(g: &Game, name: &str) -> bool {
    mark_holds_for(g, name, (-1, -1))
}
pub(super) fn mark_holds_for(g: &Game, name: &str, (npc, player): (i32, i32)) -> bool {
    match name.strip_prefix('?').and_then(|w| w.split_once(':')) {
        Some((of, n)) => g.mods.who(super::hooks::Of::World, 0).iter().any(|m| m.name() == of && m.world_drops(g, n.parse().unwrap_or(-1), npc, player)),
        None => mark(g, name) != 0,
    }
}

/// The number of an NPC by its name, a mod's or vanilla's.
pub fn npc_number(g: &Game, name: &str) -> Option<i32> {
    g.mods.loaded.number(What::Npc, name).or_else(|| npcid::search_id(name))
}
