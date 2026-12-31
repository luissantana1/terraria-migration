//! Plan 82, 14c-1: what mods do with items, projectiles, buffs and NPCs, and the functions the translated code calls for it (ModSource.cs).

use crate::game::Game;
use crate::state::{item, net_message, npc, player, projectile, projectile_key};
use std::cell::RefCell;
use std::rc::Rc;
use terraria_rs::projectile::PROJECTILE_TYPES;
use trs_worldgen::rt::Ref;
use trs_worldgen::vals::Vector2;

pub type Npc = Ref<npc::Object>;
pub type Player = Ref<player::Object>;
pub type Projectile = Ref<projectile::Object>;
pub type Item = Ref<item::Object>;

/// A shot that is about to be made.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub at: Vector2,
    pub speed: Vector2,
    pub kind: i32,
    pub damage: i32,
    pub knock_back: f32,
}

/// What a mod does with a kind of thing. A `bool` says whether vanilla's own code runs too.
#[allow(unused_variables)]
pub trait Hooks {
    fn pre_ai(&self, g: &Game, n: &Npc) -> bool {
        true
    }
    fn post_ai(&self, g: &Game, n: &Npc) {}

    /// How likely it appears at this tile now, 0 to 1; `None`: as its file says.
    fn spawn_chance(&self, g: &Game, p: &Player, x: i32, y: i32) -> Option<f32> {
        None
    }
    /// It was hit; it is dying when its life is 0 or less.
    fn npc_hit(&self, g: &Game, n: &Npc, direction: i32, damage: i32) {}
    fn npc_hit_player(&self, g: &Game, n: &Npc, p: &Player) {}
    /// It dies. False: without what it leaves and what vanilla does then.
    fn npc_kill(&self, g: &Game, n: &Npc) -> bool {
        true
    }
    /// Whether a townsperson may move in; `None`: as its file says.
    fn arrives(&self, g: &Game) -> Option<bool> {
        None
    }
    fn chat(&self, g: &Game, n: &Npc) -> Option<String> {
        None
    }
    /// Before each tick of a world (not at the computers of those who have joined).
    fn world_tick(&self, g: &Game) {}
    /// Once in a new world, after vanilla's passes and the ores of mods.
    fn world_generate(&self, g: &Game) {}
    /// False: vanilla lets nothing appear by itself this tick.
    fn world_spawn(&self, g: &Game) -> bool {
        true
    }
    /// So many times as often, and so many times as many, as vanilla has it around him.
    fn spawn_rate(&self, g: &Game, p: &Player) -> Option<f32> {
        None
    }
    fn spawn_most(&self, g: &Game, p: &Player) -> Option<f32> {
        None
    }
    /// After each tick, for the one who plays here: what is drawn, heard and hidden until the next one (`mods::show`).
    fn draw(&self, g: &Game, p: &Player) {}
    /// Whether `player_around` is to be called.
    fn looks_around(&self) -> bool {
        false
    }
    /// About once a second for each player: the tiles around him are counted (`biomes::tiles_around`); it says in which of its biomes he is.
    fn player_around(&self, g: &Game, p: &Player) {}
    /// Whether what a drop with `when = "asks:n"` waits for is so now (`world_drops`).
    fn world_holds(&self, g: &Game, n: i32) -> bool {
        false
    }
    /// The same for what an NPC leaves (its place, or -1) or what is in the bag this player opens (or -1); without a `world_drops` it is `world_holds`.
    fn world_drops(&self, g: &Game, n: i32, npc: i32, player: i32) -> bool {
        self.world_holds(g, n)
    }
    /// Whether a thing with `asks = n` in `shops.toml` is sold now.
    fn sells(&self, g: &Game, npc: i32, n: i32) -> bool {
        true
    }
    /// Its word (prefix) is on something worn.
    fn prefix_equip(&self, g: &Game, p: &Player) {}
    /// A mount: each tick; false: it has chosen its picture itself; its ability; somebody gets on or off (false: without vanilla's dust).
    fn mount_tick(&self, g: &Game, p: &Player) {}
    fn mount_frame(&self, g: &Game, p: &Player, state: i32, speed: Vector2) -> bool {
        true
    }
    fn mount_ability(&self, g: &Game, p: &Player, at: Vector2, on: bool) {}
    fn mount_on(&self, g: &Game, p: &Player) -> bool {
        true
    }
    fn mount_off(&self, g: &Game, p: &Player) -> bool {
        true
    }
    /// Something drawn with a number was clicked (0 left, 1 right).
    fn click(&self, g: &Game, p: &Player, id: i32, button: i32) {}
    /// His own button in a talk (`talks.toml`).
    fn talk(&self, g: &Game, p: &Player, n: &Npc, name: &str) {}
    /// The words behind `/` it knows.
    fn commands(&self) -> &[String] {
        &[]
    }
    fn command(&self, g: &Game, p: &Player, name: &str, rest: &str) {}
    /// What its own copy at another computer has sent (`wire::send`); `from`: the player's slot, -1 the server.
    fn message(&self, g: &Game, from: i32, what: &[u8]) {}
    /// The mod's.
    fn name(&self) -> &str {
        ""
    }

    fn can_use(&self, g: &Game, p: &Player, i: &Item) -> bool {
        true
    }
    fn use_item(&self, g: &Game, p: &Player, i: &Item) {}
    fn hold(&self, g: &Game, p: &Player, i: &Item) {}
    fn shoot(&self, g: &Game, p: &Player, i: &Item, s: Shot) -> bool {
        true
    }
    fn item_hit_npc(&self, g: &Game, p: &Player, i: &Item, n: &Npc, damage: i32, knock_back: f32, crit: bool) {}

    fn projectile_pre_ai(&self, g: &Game, p: &Projectile) -> bool {
        true
    }
    fn projectile_post_ai(&self, g: &Game, p: &Projectile) {}
    fn kill(&self, g: &Game, p: &Projectile) -> bool {
        true
    }
    /// It met a tile; `before` is the speed it had. False: it goes on.
    fn collide(&self, g: &Game, p: &Projectile, before: Vector2) -> bool {
        true
    }
    /// Whether its speed carries it.
    fn moves(&self, g: &Game, p: &Projectile) -> bool {
        true
    }
    fn may_leave(&self, g: &Game, n: &Npc) -> bool {
        true
    }
    fn may_die(&self, g: &Game, n: &Npc) -> bool {
        true
    }
    /// It chooses its picture by `frame.y`, counted in pictures. False: it does not.
    fn npc_frame(&self, g: &Game, n: &Npc) -> bool {
        false
    }
    /// Vanilla's buffs have counted for its `life_regen`; back comes how much it loses at once (-1: as vanilla does).
    fn npc_regen(&self, g: &Game, n: &Npc, damage: i32) -> i32 {
        damage
    }
    /// The same of a player: what hurts him, what heals him, and what comes by itself with time.
    fn player_bad_regen(&self, g: &Game, p: &Player) {}
    fn player_regen(&self, g: &Game, p: &Player) {}
    fn player_natural_regen(&self, g: &Game, p: &Player, regen: f32) -> f32 {
        regen
    }
    /// Whether it hurts what it touches although it stands among the pets.
    fn contact(&self, g: &Game, p: &Projectile) -> bool {
        false
    }
    fn can_damage(&self, g: &Game, p: &Projectile) -> bool {
        true
    }
    fn can_hit_npc(&self, g: &Game, p: &Projectile, n: i32) -> bool {
        true
    }
    fn can_hit_player(&self, g: &Game, p: &Projectile, who: i32) -> bool {
        true
    }
    /// Whether it meets something. Both: left, top, width, height. `None`: as vanilla has it.
    fn meets(&self, g: &Game, p: &Projectile, own: [i32; 4], other: [i32; 4]) -> Option<bool> {
        None
    }
    /// The damage of a hit; the rest of the hit is in `g.mods.hit`.
    fn damages(&self, g: &Game, p: &Projectile, n: &Npc, damage: i32) -> i32 {
        damage
    }
    /// Whether what it is made of hurts him.
    fn npc_can_hit(&self, g: &Game, n: &Npc, p: &Player) -> bool {
        true
    }
    /// Whether the right button uses it too.
    fn alt_use(&self, g: &Game, p: &Player, i: &Item) -> bool {
        false
    }
    fn projectile_hit_npc(&self, g: &Game, p: &Projectile, n: &Npc, damage: i32, knock_back: f32, crit: bool) {}
    fn projectile_hit_player(&self, g: &Game, p: &Projectile, who: &Player) {}

    /// Its turn has come, as grass has it to grow.
    fn tile_tick(&self, g: &Game, x: i32, y: i32) {}
    /// Used with the right button. True: vanilla does nothing more.
    fn tile_use(&self, g: &Game, p: &Player, x: i32, y: i32) -> bool {
        false
    }
    /// It is gone (of a larger object: once, with its upper left tile).
    fn tile_break(&self, g: &Game, x: i32, y: i32) {}

    /// Whether the player's object may stand with its origin there; `other`: which of its other ways of standing. And: he has put it.
    fn tile_may(&self, g: &Game, x: i32, y: i32, with: [i32; 4]) -> bool {
        true
    }
    fn tile_placed(&self, g: &Game, x: i32, y: i32, with: [i32; 4]) {}
    /// It is laid out to fit those around it. True: the mod has done it itself, and it falls only when it is broken.
    fn tile_laid(&self, g: &Game, x: i32, y: i32) -> bool {
        false
    }
    /// The own player clicks a slot with shift (`context` as in `ItemSlot`). True: vanilla does nothing more.
    fn shift_click(&self, g: &Game, p: &Player, context: i32, slot: i32) -> bool {
        false
    }
    /// The file of the world is about to be written.
    fn world_save(&self, g: &Game) {}
    /// It is struck, before anything happens. `how` and the answer: 1 it only cracks, 2 only dust and sound, 4 it leaves nothing.
    fn tile_hit(&self, g: &Game, x: i32, y: i32, how: i32) -> i32 {
        how
    }
    /// Whether `tile_near` is to be called.
    fn sees_tiles(&self) -> bool {
        false
    }
    /// Each tick, of the one who plays here: it is around him; `seen`: on his screen.
    fn tile_near(&self, g: &Game, x: i32, y: i32, seen: bool) {}
    /// Each tick it lies in the world; its slot there.
    fn item_tick(&self, g: &Game, slot: i32) {}
    /// How far around him it is drawn to a player.
    fn item_range(&self, g: &Game, p: &Player, slot: i32, range: i32) -> i32 {
        range
    }
    /// It flies to him. False: vanilla does not pull it too.
    fn item_pull(&self, g: &Game, p: &Player, slot: i32) -> bool {
        true
    }
    /// He has reached it. False: it is gone, and nothing comes into his bag.
    fn item_pickup(&self, g: &Game, p: &Player, slot: i32) -> bool {
        true
    }

    /// It is worn and works.
    fn item_equip(&self, g: &Game, p: &Player) {}
    /// All parts of the set are worn.
    fn set_equip(&self, g: &Game, p: &Player) {}
    /// Each tick, when all that is worn has counted.
    fn player_tick(&self, g: &Game, p: &Player) {}
    /// The start of each tick, also of one who is dead.
    fn player_start(&self, g: &Game, p: &Player) {}
    /// The one who plays here has come into a world.
    fn player_enter(&self, g: &Game, p: &Player) {}
    /// His file is about to be written.
    fn player_save(&self, g: &Game, p: &Player) {}
    /// The own player is about to be hurt: the damage before defense. What is returned is in its place; 0: not hurt.
    fn player_hurt(&self, g: &Game, p: &Player, damage: i32, direction: i32) -> i32 {
        damage
    }
    /// A creature is about to be struck, by a projectile or a player (-1: neither), when what stands for the projectile's kind has had its say: the damage
    /// before its defense; the rest of the hit is in `g.mods.hit`.
    fn struck(&self, g: &Game, n: &Npc, projectile: i32, player: i32, damage: i32) -> i32 {
        damage
    }
    /// The one who plays here is about to be hurt by a creature or a projectile (-1: something else), before vanilla lets him dodge: the damage before
    /// defense; `None`: it does not touch him.
    fn hurts(&self, g: &Game, p: &Player, npc: i32, projectile: i32, damage: i32, direction: i32, cooldown: i32, dodgeable: bool) -> Option<i32> {
        Some(damage)
    }
    /// Whether he spends something to dodge it, after vanilla's belt and brain.
    fn dodges(&self, g: &Game, p: &Player, damage: i32, direction: i32) -> bool {
        false
    }
    /// He loses so much life now; `after`: he has, and vanilla is done with it.
    fn was_hurt(&self, g: &Game, p: &Player, damage: i32, direction: i32, cooldown: i32, after: bool) {}
    fn player_died(&self, g: &Game, p: &Player) {}
    /// What multiplies the damage of a weapon, and its critical chance. `at`: its place in what he carries, -1 none.
    fn weapon_damage(&self, g: &Game, p: &Player, at: i32, damage: f32) -> f32 {
        damage
    }
    fn weapon_crit(&self, g: &Game, p: &Player, at: i32, crit: f32) -> f32 {
        crit
    }
    /// Whether a shot takes one of the ammunition; how many times as fast it is used; each tick its place in the hand is set; and what its blade leaves in the air.
    fn uses_ammo(&self, g: &Game, p: &Player) -> bool {
        true
    }
    /// One of it is about to be taken by its use, at this place of his things (-1: not among them); `false`: it is not.
    fn uses_up(&self, g: &Game, p: &Player, at: i32) -> bool {
        true
    }
    fn use_speed(&self, g: &Game, p: &Player) -> f32 {
        1.0
    }
    fn use_style(&self, g: &Game, p: &Player, hold: bool) {}
    fn blade(&self, g: &Game, p: &Player, at: [i32; 4]) {}
    /// Whether what is swung may hit it.
    fn may_strike(&self, g: &Game, p: &Player, n: &Npc) -> bool {
        true
    }
    /// The right button on it in the bag, and whether one of it is gone then.
    fn can_open(&self, g: &Game, p: &Player, at: i32) -> bool {
        false
    }
    fn open(&self, g: &Game, p: &Player, at: i32) -> bool {
        true
    }
    /// A wire at the tile is lit. `None`: it has nothing to say to that.
    fn tile_wire(&self, g: &Game, x: i32, y: i32) -> Option<()> {
        None
    }
    fn tile_explodes(&self, g: &Game, x: i32, y: i32) -> bool {
        true
    }
    /// Its numbers are set, before those of a harder world.
    fn npc_born(&self, g: &Game, n: &Npc) {}
    /// A harder world, or more players, have been counted into its numbers.
    fn npc_scaled(&self, g: &Game, n: &Npc, players: i32, balance: f32, boost: f32) {}
    /// False: does not die.
    fn player_dies(&self, g: &Game, p: &Player) -> bool {
        true
    }

    fn player_buff(&self, g: &Game, p: &Player, slot: i32) {}
    fn npc_buff(&self, g: &Game, n: &Npc, slot: i32) {}
}

/// Which things a hook listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Of {
    Item,
    Projectile,
    Npc,
    Buff,
    World,
    Tile,
    Set,
    Player,
    Prefix,
    Mount,
}

type List = Vec<Vec<Rc<dyn Hooks>>>;

/// Who listens, by the kind of the thing.
#[derive(Default)]
pub struct Table {
    items: List,
    projectiles: List,
    npcs: List,
    buffs: List,
    worlds: List,
    tiles: List,
    sets: List,
    players: List,
    prefixes: List,
    mounts: List,
}

impl Table {
    /// From who listens to which kind (`None`: all), in the order of loading.
    pub fn new(g: &Game, all: Vec<(Of, Option<i32>, Rc<dyn Hooks>)>) -> Table {
        let make = |of: Of, count: i32| {
            let mut l: List = vec![];
            for (_, kind, h) in all.iter().filter(|a| a.0 == of) {
                l.resize_with(l.len().max(count as usize), Vec::new);
                match kind {
                    Some(k) => l[*k as usize].push(h.clone()),
                    None => l.iter_mut().for_each(|v| v.push(h.clone())),
                }
            }
            l
        };
        Table { items: make(Of::Item, g.item_id.count.get() as i32), projectiles: make(Of::Projectile, g.projectile_id.count.get() as i32), npcs: make(Of::Npc, g.npcid.count.get() as i32), buffs: make(Of::Buff, g.buff_id.count.get()), worlds: make(Of::World, 1), tiles: make(Of::Tile, g.tile_id.count.get() as i32), sets: make(Of::Set, g.mods.loaded.content.gear.set_count()), players: make(Of::Player, 1), prefixes: make(Of::Prefix, g.prefix_id.count.get() as i32), mounts: make(Of::Mount, g.mount_id.count.get() as i32) }
    }
    fn list(&self, of: Of) -> &List {
        match of {
            Of::Item => &self.items,
            Of::Projectile => &self.projectiles,
            Of::Npc => &self.npcs,
            Of::Buff => &self.buffs,
            Of::World => &self.worlds,
            Of::Tile => &self.tiles,
            Of::Set => &self.sets,
            Of::Player => &self.players,
            Of::Prefix => &self.prefixes,
            Of::Mount => &self.mounts,
        }
    }
}

impl super::Mods {
    pub fn each_world(&self, f: impl Fn(&dyn Hooks)) {
        self.who(Of::World, 0).iter().for_each(|m| f(&**m));
    }
    #[inline]
    pub(super) fn who(&self, of: Of, kind: i32) -> &[Rc<dyn Hooks>] {
        self.hooks.get().and_then(|t| t.list(of).get(kind as usize)).map_or(&[], |v| v)
    }
}

/// Every mod is asked, also after one has said no (as in tModLoader).
pub(super) fn ask(all: &[Rc<dyn Hooks>], f: impl Fn(&dyn Hooks) -> bool) -> bool {
    all.iter().fold(true, |vanilla, m| f(&**m) && vanilla)
}

// ---- Items

#[inline]
pub fn can_use_item(g: &Game, p: Player, i: Item) -> bool {
    ask(g.mods.who(Of::Item, i.type_.get()), |m| m.can_use(g, &p, &i))
}
#[inline]
pub fn alt_use(g: &Game, p: Player, i: Item) -> bool {
    g.mods.who(Of::Item, i.type_.get()).iter().any(|m| m.alt_use(g, &p, &i))
}
#[inline]
pub fn use_item(g: &Game, p: Player, i: Item) {
    g.mods.who(Of::Item, i.type_.get()).iter().for_each(|m| m.use_item(g, &p, &i));
}
#[inline]
pub fn hold_item(g: &Game, p: Player, i: Item) {
    g.mods.who(Of::Item, i.type_.get()).iter().for_each(|m| m.hold(g, &p, &i));
}
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn shoot(g: &Game, p: Player, i: Item, at: Vector2, x: f32, y: f32, kind: i32, damage: i32, knock_back: f32) -> bool {
    ask(g.mods.who(Of::Item, i.type_.get()), |m| m.shoot(g, &p, &i, Shot { at, speed: Vector2::new_f32_f32(x, y), kind, damage, knock_back }))
}
#[inline]
pub fn item_hit_npc(g: &Game, p: Player, i: Item, n: Npc, damage: i32, knock_back: f32, crit: bool) {
    g.mods.who(Of::Item, i.type_.get()).iter().for_each(|m| m.item_hit_npc(g, &p, &i, &n, damage, knock_back, crit));
}

// ---- Buffs

#[inline]
pub fn player_buff(g: &Game, p: Player, slot: i32) {
    if g.mods.hooks.get().is_some() {
        g.mods.who(Of::Buff, p.buff_type.get().at(slot as usize).get()).iter().for_each(|m| m.player_buff(g, &p, slot));
    }
}
#[inline]
pub fn npc_buff(g: &Game, n: Npc, slot: i32) {
    if g.mods.hooks.get().is_some() {
        g.mods.who(Of::Buff, n.buff_type.get().at(slot as usize).get()).iter().for_each(|m| m.npc_buff(g, &n, slot));
    }
}

// ---- Projectiles

/// A mod's projectile while vanilla's code sees the number of the one it is like.
struct Worn {
    who: Projectile,
    /// Its own number, 0 when there is nothing to put back.
    own: i32,
    like: i32,
}

/// Those that wear another's number now, the innermost last.
#[derive(Default)]
pub struct Wearing(RefCell<Vec<Worn>>);

/// `Projectile.SetDefaults`: which kind vanilla makes it as. What is made anew wears nothing any more.
#[inline]
pub fn projectile_like(g: &Game, p: Projectile, kind: i32) -> i32 {
    if g.mods.loaded.projectiles.is_empty() {
        return kind;
    }
    g.mods.wearing.0.borrow_mut().iter_mut().filter(|w| w.who.same(&p)).for_each(|w| w.own = 0);
    g.mods.loaded.projectile(kind).map_or(kind, |m| m.like)
}
#[inline]
pub(super) fn shot_at_hand(g: &Game) -> Option<i32> {
    g.mods.wearing.0.borrow().last().map(|w| if w.own != 0 { w.own } else { w.who.type_.get() })
}
pub fn enter_projectile(g: &Game, p: Projectile) {
    if !g.mods.loaded.projectiles.is_empty() {
        let own = p.type_.get();
        let like = g.mods.loaded.projectile(own).map_or(own, |m| m.like);
        p.type_.set(like);
        g.mods.wearing.0.borrow_mut().push(Worn { who: p, own: if own == like { 0 } else { own }, like });
    }
}
#[inline]
pub fn leave_projectile(g: &Game, p: Projectile) {
    if g.mods.loaded.projectiles.is_empty() {
        return;
    }
    // An exception may have left some behind.
    while let Some(w) = g.mods.wearing.0.borrow_mut().pop() {
        // Vanilla's code may have made it into another kind.
        if w.own != 0 && w.who.type_.get() == w.like {
            w.who.type_.set(w.own);
        }
        if w.who.same(&p) {
            break;
        }
    }
}

/// Asks the mods about a projectile, which has its own number meanwhile.
fn own<R>(g: &Game, p: &Projectile, none: R, f: impl FnOnce(&[Rc<dyn Hooks>]) -> R) -> R {
    if g.mods.hooks.get().is_none_or(|t| t.projectiles.is_empty()) {
        return none;
    }
    let now = p.type_.get();
    let own = if now >= PROJECTILE_TYPES as i32 { now } else { g.mods.wearing.0.borrow().iter().rev().find(|w| w.own != 0 && w.like == now && w.who.same(p)).map_or(now, |w| w.own) };
    let all = g.mods.who(Of::Projectile, own);
    if all.is_empty() {
        return none;
    }
    p.type_.set(own);
    let r = f(all);
    if p.type_.get() == own {
        p.type_.set(now);
    }
    r
}

#[inline]
pub fn pre_projectile_ai(g: &Game, p: Projectile) -> bool {
    own(g, &p, true, |all| ask(all, |m| m.projectile_pre_ai(g, &p)))
}
#[inline]
pub fn post_projectile_ai(g: &Game, p: Projectile) {
    own(g, &p, (), |all| all.iter().for_each(|m| m.projectile_post_ai(g, &p)));
    if let Some(m) = g.mods.loaded.projectile(p.type_.get()).filter(|m| m.frame_time > 0) {
        let n = p.frame_counter.get() + 1;
        p.frame_counter.set(n % m.frame_time);
        if n >= m.frame_time {
            p.frame.set((p.frame.get() + 1) % m.frames.max(1));
        }
    }
}
/// It ends. Without vanilla's code it only goes away, and the others are told.
pub fn pre_kill(g: &Game, p: Projectile) -> bool {
    let vanilla = own(g, &p, true, |all| ask(all, |m| m.kill(g, &p)));
    // The mod itself may have ended it.
    if !vanilla && p.active.get() {
        p.time_left.set(0);
        if p.owner.get() == g.main.my_player.get() {
            player::try_cancel_channel(g, &g.main.player.get().at(p.owner.get() as usize).get(), p.clone());
            let at = p.position.get();
            net_message::send_data(g, 29, -1, -1, Default::default(), projectile_key::op_implicit_to_i32_projectile_key(g, p.key.get()), at.x, at.y, 0.0, 0, 0, 0);
        }
        p.active.set(false);
    }
    vanilla && p.active.get()
}
#[inline]
pub fn tile_collide(g: &Game, p: Projectile, before: Vector2) -> bool {
    own(g, &p, true, |all| ask(all, |m| m.collide(g, &p, before)))
}
#[inline]
pub fn moves(g: &Game, p: Projectile) -> bool {
    own(g, &p, true, |all| ask(all, |m| m.moves(g, &p)))
}
#[inline]
pub fn contact(g: &Game, p: Projectile) -> bool {
    own(g, &p, false, |all| all.iter().any(|m| m.contact(g, &p)))
}
#[inline]
pub fn can_damage(g: &Game, p: Projectile) -> bool {
    own(g, &p, true, |all| ask(all, |m| m.can_damage(g, &p)))
}
#[inline]
pub fn can_hit(g: &Game, p: Projectile, what: i32, slot: i32) -> bool {
    own(g, &p, true, |all| ask(all, |m| if what == 0 { m.can_hit_npc(g, &p, slot) } else { m.can_hit_player(g, &p, slot) }))
}
#[inline]
pub fn meets(g: &Game, p: Projectile, a: trs_worldgen::vals::Rectangle, b: trs_worldgen::vals::Rectangle) -> i32 {
    own(g, &p, -1, |all| all.iter().fold(-1, |last, m| m.meets(g, &p, [a.x, a.y, a.width, a.height], [b.x, b.y, b.width, b.height]).map_or(last, i32::from)))
}
/// What a hit does beside its damage, while the mods are asked and right after.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub knock_back: f32,
    pub direction: i32,
    pub crit: bool,
    /// The mods have been asked already: the strike that follows does not ask again.
    pub settled: bool,
}
#[inline]
pub fn modify_hit(g: &Game, p: Projectile, n: Npc, damage: i32, knock_back: f32, direction: i32, crit: bool) -> i32 {
    g.mods.hit.set(Hit { knock_back, direction, crit, settled: false });
    let damage = own(g, &p, damage, |all| all.iter().fold(damage, |d, m| m.damages(g, &p, &n, d)));
    super::blows::settle(g, &n, p.who_am_i.get(), if p.owner.get() < 255 { p.owner.get() } else { -1 }, damage)
}
pub fn hit_knock_back(g: &Game) -> f32 {
    g.mods.hit.get().knock_back
}
pub fn hit_direction(g: &Game) -> i32 {
    g.mods.hit.get().direction
}
pub fn hit_crit(g: &Game) -> bool {
    g.mods.hit.get().crit
}
#[inline]
pub fn projectile_hit_npc(g: &Game, p: Projectile, n: Npc, damage: i32, knock_back: f32, crit: bool) {
    own(g, &p, (), |all| all.iter().for_each(|m| m.projectile_hit_npc(g, &p, &n, damage, knock_back, crit)));
}
#[inline]
pub fn projectile_hit_player(g: &Game, p: Projectile, who: Player) {
    own(g, &p, (), |all| all.iter().for_each(|m| m.projectile_hit_player(g, &p, &who)));
}

// ---- 14d: spawning. Each function has the last word of the mods before it.

/// False: vanilla lets nothing appear this tick.
#[inline]
pub fn spawn_npcs(g: &Game) -> bool {
    ask(g.mods.who(Of::World, 0), |m| m.world_spawn(g))
}
/// About one in so many ticks something appears.
pub fn spawn_rate(g: &Game, p: Player, rate: i32) -> i32 {
    let more = g.mods.who(Of::Player, 0).iter().filter_map(|m| m.spawn_rate(g, &p)).fold(1.0, |a, b| a * b.max(0.0));
    if more == 1.0 { rate } else if more <= 0.0 { i32::MAX } else { ((rate as f32 / more) as i32).max(1) }
}
#[inline]
pub fn player_bad_regen(g: &Game, p: Player) {
    g.mods.who(Of::Player, 0).iter().for_each(|m| m.player_bad_regen(g, &p));
}
#[inline]
pub fn player_regen(g: &Game, p: Player) {
    g.mods.who(Of::Player, 0).iter().for_each(|m| m.player_regen(g, &p));
}
#[inline]
pub fn player_natural_regen(g: &Game, p: Player, regen: f32) -> f32 {
    g.mods.who(Of::Player, 0).iter().fold(regen, |r, m| m.player_natural_regen(g, &p, r))
}
/// How many there are at most around a player.
pub fn most_spawns(g: &Game, p: Player, most: i32) -> i32 {
    let more = g.mods.who(Of::Player, 0).iter().filter_map(|m| m.spawn_most(g, &p)).fold(1.0, |a, b| a * b.max(0.0));
    if more == 1.0 { most } else { ((most as f32 * more) as i32).clamp(0, 150) }
}
