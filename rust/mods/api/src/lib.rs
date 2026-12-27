//! Writing a mod's code. The mod is a library (`crate-type = ["cdylib"]`) whose functions the game finds by their names:
//!
//! ```text
//! item_NAME_can_use(player: i32) -> i32              0: it cannot be used now
//! item_NAME_use(player: i32)                         a use begins
//! item_NAME_hold(player: i32)                        each tick it is in the hand
//! item_NAME_shoot(player: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32) -> i32      0: vanilla's shot is not made
//! item_NAME_hit_npc(player: i32, npc: i32, damage: i32, knock_back: f32, crit: i32)
//! projectile_NAME_pre_ai(projectile: i32) -> i32     0: vanilla's code does not move it
//! projectile_NAME_ai(projectile: i32)                in the place of vanilla's
//! projectile_NAME_post_ai(projectile: i32)
//! projectile_NAME_kill(projectile: i32) -> i32       it ends; 0: without what vanilla does then
//! projectile_NAME_collide(projectile: i32, speed_x: f32, speed_y: f32) -> i32       it met a tile with this speed; 0: it goes on
//! projectile_NAME_hit_npc(projectile: i32, npc: i32, damage: i32, knock_back: f32, crit: i32)
//! projectile_NAME_hit_player(projectile: i32, player: i32)
//! buff_NAME_player(player: i32, slot: i32)           each tick a player has it
//! buff_NAME_npc(npc: i32, slot: i32)
//! npc_NAME_pre_ai(npc: i32) -> i32, npc_NAME_ai(npc: i32), npc_NAME_post_ai(npc: i32)
//! npc_NAME_spawn_chance(player: i32, x: i32, y: i32) -> f32       how likely it appears at this tile, 0 to 1, in the place of what the file says
//! npc_NAME_hit(npc: i32, direction: i32, damage: i32)             it was hit; it dies when its life is 0 or less
//! npc_NAME_hit_player(npc: i32, player: i32)         its body hurt a player
//! npc_NAME_kill(npc: i32) -> i32                     it dies; 0: without its drops and what vanilla does then
//! npc_NAME_can_arrive() -> i32                       whether a townsperson may move in, in the place of what the file says
//! npc_NAME_chat(npc: i32)                            it is talked to: `talk` says what it says
//! tile_NAME_tick(x: i32, y: i32)                      its turn has come, as grass has it to grow (each tile about every few minutes)
//! tile_NAME_use(player: i32, x: i32, y: i32) -> i32   the right button; 1: vanilla does nothing more
//! tile_NAME_break(x: i32, y: i32)                     it is gone (of a larger object: once, with its upper left tile)
//! item_NAME_equip(player: i32)                        each tick it is worn and works
//! set_NAME_equip(player: i32)                         each tick all parts of the set are worn
//! player_tick(player: i32)                            each tick, for each player, when what he wears has counted
//! player_hurt(player: i32, damage: i32, direction: i32) -> i32       the one who plays here is about to be hurt (before defense): the damage; 0: none
//! player_die(player: i32) -> i32                      the same one dies; 0: he does not, with at least 1 life
//! world_tick()                                       before each tick of a world
//! ```
//!
//! NAME is a thing of the mod (`ember_staff`), one of vanilla (`CopperShortsword`), or `all`. Each is written as
//! `#[no_mangle] pub extern "C" fn …`. The numbers handed over are slots: `Projectile(slot)`, `Npc(slot)`, `Player(slot)`.

pub mod numbers;
pub use numbers::{names, npc, player, projectile, what, world};

#[link(wasm_import_module = "game")]
extern "C" {
    fn get(what: i32, slot: i32, field: i32) -> f64;
    fn set(what: i32, slot: i32, field: i32, v: f64);
    fn solid(x: i32, y: i32) -> i32;
    fn clear_line(x: f32, y: f32, to_x: f32, to_y: f32) -> i32;
    fn random(below: i32) -> i32;
    fn shoot(owner: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> i32;
    fn kill(projectile: i32);
    fn hurt_npc(player: i32, npc: i32, damage: i32, knock_back: f32, direction: i32, crit: i32);
    fn heal(player: i32, life: i32);
    fn add_buff(what: i32, slot: i32, buff: i32, ticks: i32);
    fn dust(x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32, floats: i32);
    fn light(x: f32, y: f32, red: f32, green: f32, blue: f32);
    fn sound(sound: i32, x: f32, y: f32, volume: f32, pitch: f32);
    fn drop_item(x: f32, y: f32, item: i32, stack: i32) -> i32;
    fn number(what: i32, name: *const u8, len: i32) -> i32;
    fn spawn_npc(x: f32, y: f32, kind: i32, ai0: f32, ai1: f32, ai2: f32, ai3: f32) -> i32;
    fn summon(player: i32, kind: i32);
    fn npc_shoot(npc: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> i32;
    fn count_npcs(kind: i32) -> i32;
    fn target(npc: i32, turn: i32) -> i32;
    fn mark(name: *const u8, len: i32) -> i32;
    fn set_mark(name: *const u8, len: i32, v: i32);
    fn add_class(player: i32, class: i32, damage: f32, crit: i32);
    fn player_value(player: i32, name: *const u8, len: i32) -> i32;
    fn set_player_value(player: i32, name: *const u8, len: i32, v: i32);
    fn message(text: *const u8, len: i32, red: i32, green: i32, blue: i32);
    fn tile(x: i32, y: i32) -> i32;
    fn wall(x: i32, y: i32) -> i32;
    fn place_tile(x: i32, y: i32, kind: i32) -> i32;
    fn place_wall(x: i32, y: i32, kind: i32) -> i32;
    fn break_tile(x: i32, y: i32, leave: i32);
    fn talk(text: *const u8, len: i32);
    fn say(text: *const u8, len: i32);
}

macro_rules! things {
    ($($name:ident $what:ident;)*) => { $(
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name(pub i32);
        impl $name {
            /// A value by its number (`numbers`); true and false are 1 and 0.
            pub fn get(self, field: i32) -> f32 {
                unsafe { get(what::$what, self.0, field) as f32 }
            }
            pub fn whole(self, field: i32) -> i32 {
                unsafe { get(what::$what, self.0, field) as i32 }
            }
            pub fn is(self, field: i32) -> bool {
                self.whole(field) != 0
            }
            pub fn set(self, field: i32, v: f32) {
                unsafe { set(what::$what, self.0, field, v as f64) }
            }
            /// For whole numbers of any size, and true or false.
            pub fn put(self, field: i32, v: impl Into<i32>) {
                unsafe { set(what::$what, self.0, field, v.into() as f64) }
            }
            pub fn add(self, field: i32, v: f32) {
                self.set(field, self.get(field) + v)
            }
            pub fn active(self) -> bool {
                self.is(projectile::ACTIVE)
            }
            pub fn kind(self) -> i32 {
                self.whole(projectile::KIND)
            }
            /// Its middle.
            pub fn centre(self) -> (f32, f32) {
                (self.get(projectile::X) + self.get(projectile::WIDTH) * 0.5, self.get(projectile::Y) + self.get(projectile::HEIGHT) * 0.5)
            }
            pub fn speed(self) -> (f32, f32) {
                (self.get(projectile::SPEED_X), self.get(projectile::SPEED_Y))
            }
            pub fn set_speed(self, (x, y): (f32, f32)) {
                self.set(projectile::SPEED_X, x);
                self.set(projectile::SPEED_Y, y);
            }
        }
    )* };
}
things! { Projectile PROJECTILE; Npc NPC; Player PLAYER; }

impl Projectile {
    pub const SLOTS: i32 = 1000;
    /// By `owner` (a player's slot); his damage and knock-back count.
    pub fn new(owner: i32, at: (f32, f32), speed: (f32, f32), kind: i32, damage: i32, knock_back: f32, ai: [f32; 2]) -> Projectile {
        Projectile(unsafe { shoot(owner, at.0, at.1, speed.0, speed.1, kind, damage, knock_back, ai[0], ai[1]) })
    }
    pub fn owner(self) -> Player {
        Player(self.whole(projectile::OWNER))
    }
    pub fn kill(self) {
        unsafe { kill(self.0) }
    }
}
impl Npc {
    pub const SLOTS: i32 = 200;
    /// With its feet at a place. Not active: there was no room.
    pub fn new(at: (f32, f32), kind: i32, ai: [f32; 4]) -> Npc {
        Npc(unsafe { spawn_npc(at.0, at.1, kind, ai[0], ai[1], ai[2], ai[3]) }.min(Npc::SLOTS - 1))
    }
    /// The nearest player, who is its target from now on. `turn`: it looks at him.
    pub fn target(self, turn: bool) -> Player {
        Player(unsafe { target(self.0, turn as i32) })
    }
    /// A shot that hurts players (in expert worlds twice what is said here, in master worlds three times, as vanilla does).
    pub fn shoot(self, from: (f32, f32), speed: (f32, f32), kind: i32, damage: i32, knock_back: f32, ai: [f32; 2]) -> Projectile {
        Projectile(unsafe { npc_shoot(self.0, from.0, from.1, speed.0, speed.1, kind, damage, knock_back, ai[0], ai[1]) })
    }
    /// A hit by a player.
    pub fn hurt(self, by: Player, damage: i32, knock_back: f32, direction: i32, crit: bool) {
        unsafe { hurt_npc(by.0, self.0, damage, knock_back, direction, crit as i32) }
    }
    pub fn add_buff(self, buff: i32, ticks: i32) {
        unsafe { add_buff(what::NPC, self.0, buff, ticks) }
    }
}
impl Player {
    pub fn heal(self, life: i32) {
        unsafe { heal(self.0, life) }
    }
    pub fn add_buff(self, buff: i32, ticks: i32) {
        unsafe { add_buff(what::PLAYER, self.0, buff, ticks) }
    }
    /// More of a kind of damage of a mod, until the next tick: `equip = { classes = … }` by code. 0.1 is a tenth.
    pub fn add_class(self, class: i32, damage: f32, crit: i32) {
        unsafe { add_class(self.0, class, damage, crit) }
    }
    /// What the mod keeps with this character, by a name; 0 when there is nothing. It is saved with him, and only known where he plays.
    pub fn value(self, name: &str) -> i32 {
        unsafe { player_value(self.0, name.as_ptr(), name.len() as i32) }
    }
    pub fn set_value(self, name: &str, v: i32) {
        unsafe { set_player_value(self.0, name.as_ptr(), name.len() as i32, v) }
    }
    /// Where he points at in the world. Only known of the one who plays here.
    pub fn cursor(self) -> (f32, f32) {
        (self.get(player::CURSOR_X), self.get(player::CURSOR_Y))
    }
}

/// Whether a tile (not a place in the world: that divided by 16) is solid.
pub fn is_solid(x: i32, y: i32) -> bool {
    unsafe { solid(x, y) != 0 }
}
/// The number of the tile there, or -1; `number_of(names::TILE, …)` has those of names.
pub fn tile_at(x: i32, y: i32) -> i32 {
    unsafe { tile(x, y) }
}
/// 0: none.
pub fn wall_at(x: i32, y: i32) -> i32 {
    unsafe { wall(x, y) }
}
/// Whether it is there now: only where a player could put it.
pub fn put_tile(x: i32, y: i32, kind: i32) -> bool {
    unsafe { place_tile(x, y, kind) != 0 }
}
pub fn put_wall(x: i32, y: i32, kind: i32) -> bool {
    unsafe { place_wall(x, y, kind) != 0 }
}
/// `leave`: with its item.
pub fn remove_tile(x: i32, y: i32, leave: bool) {
    unsafe { break_tile(x, y, leave as i32) }
}
/// Whether no tile stands between two places.
pub fn sees(from: (f32, f32), to: (f32, f32)) -> bool {
    unsafe { clear_line(from.0, from.1, to.0, to.1) != 0 }
}
/// 0 to below `below`, from the world's own random numbers.
pub fn random_below(below: i32) -> i32 {
    unsafe { random(below) }
}
/// `floats`: it does not fall. `kind`: the number of vanilla's `DustID`.
pub fn make_dust(at: (f32, f32), size: (i32, i32), kind: i32, speed: (f32, f32), scale: f32, floats: bool) {
    unsafe { dust(at.0, at.1, size.0, size.1, kind, speed.0, speed.1, 0, scale, floats as i32) }
}
pub fn add_light(at: (f32, f32), [red, green, blue]: [f32; 3]) {
    unsafe { light(at.0, at.1, red, green, blue) }
}
/// Volume 1 and pitch 0 are the sound as it is.
pub fn play(sound_number: i32, at: (f32, f32), volume: f32, pitch: f32) {
    unsafe { sound(sound_number, at.0, at.1, volume, pitch) }
}
pub fn drop(at: (f32, f32), item: i32, stack: i32) -> i32 {
    unsafe { drop_item(at.0, at.1, item, stack) }
}
/// The number of a thing by its name; `of` is one of `names`. A mod's own needs no `mod:` in front. A name nobody knows switches the mod off.
/// It stays the same as long as the game runs: ask once.
pub fn number_of(of: i32, name: &str) -> i32 {
    unsafe { number(of, name.as_ptr(), name.len() as i32) }
}
/// A boss comes for a player, as when its item is used.
pub fn call_boss(player: Player, kind: i32) {
    unsafe { summon(player.0, kind) }
}
pub fn npcs_of(kind: i32) -> i32 {
    unsafe { count_npcs(kind) }
}
/// A value of the world by its number (`world::HARD_MODE`).
pub fn of_world(field: i32) -> f32 {
    unsafe { get(what::WORLD, 0, field) as f32 }
}
/// What has happened in this world, by a name; 0 when nothing has. It is kept with the world, and files can ask for it (`when = "after:MOD:NAME"`).
/// A boss of a mod sets the mark of its name to 1 when it dies. Without `MOD:` it is the mod's own.
pub fn marked(name: &str) -> i32 {
    unsafe { mark(name.as_ptr(), name.len() as i32) }
}
pub fn set_marked(name: &str, v: i32) {
    unsafe { set_mark(name.as_ptr(), name.len() as i32, v) }
}
/// A line in the chat.
pub fn announce(text: &str, [red, green, blue]: [i32; 3]) {
    unsafe { message(text.as_ptr(), text.len() as i32, red, green, blue) }
}
/// Only in `npc_NAME_chat`.
pub fn talks(text: &str) {
    unsafe { talk(text.as_ptr(), text.len() as i32) }
}
/// A line on the game's console.
pub fn tell(text: &str) {
    unsafe { say(text.as_ptr(), text.len() as i32) }
}

/// A number that is asked for once: `static BOLT: Number = Number::new(names::PROJECTILE, "ember_bolt");`, then `BOLT.get()`.
pub struct Number(i32, &'static str, std::sync::atomic::AtomicI32);
impl Number {
    pub const fn new(of: i32, name: &'static str) -> Number {
        Number(of, name, std::sync::atomic::AtomicI32::new(i32::MIN))
    }
    pub fn get(&self) -> i32 {
        use std::sync::atomic::Ordering::Relaxed;
        let known = self.2.load(Relaxed);
        if known != i32::MIN {
            return known;
        }
        let n = number_of(self.0, self.1);
        self.2.store(n, Relaxed);
        n
    }
}
