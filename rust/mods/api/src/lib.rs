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
//! tile_NAME_may_place(x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32) -> i32      0: the player's object may not stand with its origin there
//! tile_NAME_placed(x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32)               he has put it
//! tile_NAME_laid(x: i32, y: i32) -> i32               it is laid out to fit those around it; 1: this mod has done it
//! player_shift_click(player: i32, context: i32, slot: i32) -> i32      a slot clicked with shift; 1: vanilla does nothing more
//! world_save()                                        the world's file is about to be written
//! tile_NAME_break(x: i32, y: i32)                     it is gone (of a larger object: once, with its upper left tile)
//! tile_NAME_struck(x: i32, y: i32, how: i32) -> i32    before anything happens to it; how, and how it goes on: 1 it only cracks, 2 only dust and sound, 4 it leaves nothing
//! tile_NAME_near(x: i32, y: i32, seen: i32)           each tick, of the one who plays here: it is around him (85 and 62 tiles far); seen: once more, on his screen
//! item_NAME_tick(item: i32)                           each tick it lies in the world: `Item(item)`
//! item_NAME_range(player: i32, item: i32, range: i32) -> i32       from how far it is drawn to him (the world's points)
//! item_NAME_pull(player: i32, item: i32) -> i32        it flies to him; 0: vanilla does not pull it too
//! item_NAME_pickup(player: i32, item: i32) -> i32      he has reached it; 0: it is gone and does not come into his bag
//! item_NAME_equip(player: i32)                        each tick it is worn and works
//! set_NAME_equip(player: i32)                         each tick all parts of the set are worn
//! player_tick(player: i32)                            each tick, for each player, when what he wears has counted
//! player_start(player: i32)                           the start of each tick, also of one who is dead
//! player_enter(player: i32)                           the one who plays here has come into a world
//! player_save(player: i32)                            his file is about to be written: `keep_text`
//! player_hurt(player: i32, damage: i32, direction: i32) -> i32       the one who plays here is about to be hurt (before defense): the damage; 0: none
//! player_struck(npc: i32, projectile: i32, player: i32, damage: i32, knock_back: f32, direction: i32, crit: i32) -> i32      a creature is about to be struck, by a projectile, by what is in a hand (projectile -1) or by nobody (player -1): the damage before defense
//! player_hurts(player: i32, npc: i32, projectile: i32, damage: i32, direction: i32, cooldown: i32, dodgeable: i32) -> i32      the same for a player; the least number there is: he is not hurt
//! player_dodges(player: i32, damage: i32, direction: i32) -> i32       1: he dodges, before vanilla's own ways to
//! player_was_hurt(player: i32, damage: i32, direction: i32, cooldown: i32, after: i32)      0 before the blow's sound and text, 1 when all is done
//! player_died(player: i32)
//! player_weapon_damage / player_weapon_crit(player: i32, at: i32, v: f32) -> f32       what his damage (so many times) and chance are with the weapon at this place of his things; -1: not among them
//! item_NAME_uses_ammo(player: i32) -> i32, item_NAME_use_speed(player: i32) -> f32
//! item_NAME_uses_up(player: i32, at: i32) -> i32       one of it is about to be taken by its use, at this place of his things (-1: not among them); 0: it is not
//! item_NAME_style(player: i32, hold: i32), item_NAME_blade(player: i32, x: i32, y: i32, width: i32, height: i32)      how it lies in the hand, and what its blade is in
//! item_NAME_may_strike(player: i32, npc: i32) -> i32
//! item_NAME_can_open(player: i32, at: i32) -> i32, item_NAME_open(player: i32, at: i32) -> i32       the right button on it among his things; 0: it is not used up
//! tile_NAME_wire(x: i32, y: i32), tile_NAME_explodes(x: i32, y: i32) -> i32
//! npc_NAME_born(npc: i32)                            its numbers are set, before those of a harder world
//! npc_NAME_scaled(npc: i32, players: i32, balance: f32, boss: f32)        a harder world has counted; `boss`: 0.85 in a master world, else 1
//! player_die(player: i32) -> i32                      the same one dies; 0: he does not, with at least 1 life
//! awake()                                            once, before anything else; called again after a mistake in it, so it can go on behind it
//! npc_x_frame(npc: i32)                               which of its pictures shows: `FRAME_Y`, counted in pictures; without `frame_time` in npcs.toml. A sheet with columns: `FRAME_X` and the width of one, below zero, in `FRAME_WIDTH`
//! npc_x_regen(npc: i32, damage: i32) -> i32          vanilla's buffs have counted for its `LIFE_REGEN`; back: how much it loses at once
//! player_bad_regen / player_regen(player: i32)       what hurts and what heals him has counted
//! player_natural_regen(player: i32, regen: f32) -> f32
//! player_spawn_rate(player: i32) -> f32               so many times as often as vanilla something appears around him; `player_spawn_most`: so many times as many
//! player_draw(player: i32)                            after each tick, for the one who plays here: what is drawn, heard and hidden until the next (`text`, `picture`, …)
//! player_click(player: i32, id: i32, button: i32)     something drawn with this number was clicked (0 left, 1 right)
//! player_message(from: i32, length: i32)              the mod at another computer has sent something (`send_to`); `heard` reads it. from: a player, -1 the server
//! command_NAME(player: i32)                           somebody has written /NAME in the chat; `heard` reads what follows
//! talk_NAME(player: i32, npc: i32)                    the button NAME of `talks.toml` was used; `talk` says what the NPC answers
//! player_around(player: i32)                          about once a second, for each player, when the tiles around him are counted (`tiles_around`): `set_biome` says in which biomes with `code = true` he is
//! npc_NAME_sells(npc: i32, n: i32) -> i32             whether what `shops.toml` has with `asks = n` is sold now by the townsperson of this kind (not a slot)
//! prefix_NAME_equip(player: i32)                      each tick something worn has this word (prefix)
//! mount_NAME_tick(player: i32)                        each tick he rides it
//! mount_NAME_frame(player: i32, state: i32, speed_x: f32, speed_y: f32) -> i32      which of its pictures shows; 0: vanilla does not choose
//! mount_NAME_ability(player: i32, x: f32, y: f32, on: i32)
//! mount_NAME_on(player: i32) -> i32, mount_NAME_off(player: i32) -> i32              he gets on or off; 0: without vanilla's dust
//! world_tick()                                       before each tick of a world (only where the world is: alone or at the server)
//! world_spawn() -> i32                                0: vanilla lets nothing appear by itself this tick
//! world_generate()                                    once in a new world, after vanilla's passes and the ores
//! world_step(n) -> i32                               the same in steps, asked for 0, 1, 2 and on until it gives 0; one that fails costs only itself
//! ```
//!
//! NAME is a thing of the mod (`ember_staff`), one of vanilla (`CopperShortsword`), or `all`. Each is written as
//! `#[no_mangle] pub extern "C" fn …`. The numbers handed over are slots: `Projectile(slot)`, `Npc(slot)`, `Player(slot)`.

pub mod numbers;
pub use numbers::{act, build as building, projectile_list, npc_list, player_list, world_list, dust, item, names, npc, place, player, projectile, tile, what, world};

#[link(wasm_import_module = "game")]
extern "C" {
    #[link_name = "get"]
    fn ask(what: i32, slot: i32, field: i32) -> f64;
    /// The plain values (`lately`) of so many things at once; `now`: where the game counts up when they may have changed.
    fn block(what: i32, first: i32, count: i32, to: *mut f64, now: *mut u32);
    /// Of all creatures the plain values that searches ask for (`lately::SEARCHED`) or all of them, each in its place; of a slot without a creature only that there is none.
    fn search_npcs(all: i32, to: *mut f64, now: *mut u32);
    #[link_name = "set"]
    fn change(what: i32, slot: i32, field: i32, v: f64);
    fn solid(x: i32, y: i32) -> i32;
    fn clear_line(x: f32, y: f32, to_x: f32, to_y: f32) -> i32;
    fn random(below: i32) -> i32;
    fn shoot(owner: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> i32;
    fn kill(projectile: i32);
    fn hurt_npc(player: i32, npc: i32, damage: i32, knock_back: f32, direction: i32, crit: i32);
    fn heal(player: i32, life: i32);
    fn add_buff(what: i32, slot: i32, buff: i32, ticks: i32);
    fn new_dust(x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32) -> i32;
    #[link_name = "dust"]
    fn make(x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32, floats: i32);
    fn light(x: f32, y: f32, red: f32, green: f32, blue: f32);
    fn sound(sound: i32, x: f32, y: f32, volume: f32, pitch: f32);
    #[link_name = "part"]
    fn ask_part(what: i32, slot: i32, list: i32, i: i32) -> f64;
    #[link_name = "set_part"]
    fn change_part(what: i32, slot: i32, list: i32, i: i32, v: f64);
    #[link_name = "act"]
    fn does(how: i32, who: i32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32) -> i64;
    #[link_name = "rising_text"]
    fn text_rises(x: i32, y: i32, width: i32, height: i32, color: i32, text: *const u8, len: i32, dramatic: i32);
    fn drop_item(x: f32, y: f32, item: i32, stack: i32) -> i32;
    fn number(what: i32, name: *const u8, len: i32) -> i32;
    fn spawn_npc(x: f32, y: f32, kind: i32, ai0: f32, ai1: f32, ai2: f32, ai3: f32) -> i32;
    fn summon(player: i32, kind: i32);
    fn npc_shoot(npc: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> i32;
    fn count_npcs(kind: i32) -> i32;
    fn nearest_enemy(x: f32, y: f32, far: f32, seen: i32) -> i32;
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
    #[link_name = "build"]
    fn builds(how: i32, x: i32, y: i32, kind: i32, a: i32, b: i32) -> i32;
    fn chest(how: i32, chest: i32, slot: i32, v: i32) -> i32;
    #[link_name = "tiles_around"]
    fn how_many_around(kind: i32) -> i32;
    #[link_name = "set_biome"]
    fn put_biome(player: i32, name: *const u8, len: i32, on: i32);
    fn talk(text: *const u8, len: i32);
    fn say(text: *const u8, len: i32);
    #[link_name = "throw"]
    fn stop(why: *const u8, len: i32);
    fn setting(name: *const u8, len: i32) -> f64;
    #[link_name = "list_setting"]
    fn list_into(name: *const u8, len: i32, to: *mut i32, most: i32) -> i32;
    #[link_name = "set_list_setting"]
    fn list_from(name: *const u8, len: i32, from: *const i32, count: i32);
    fn key(player: i32, name: *const u8, len: i32) -> i32;
    #[link_name = "heard"]
    fn heard_into(to: *mut u8, most: i32) -> i32;
    fn send(to: i32, what: *const u8, len: i32);
    fn draw_text(place: i32, id: i32, x: f32, y: f32, scale: f32, color: i32, text: *const u8, len: i32);
    fn draw_box(place: i32, id: i32, x: f32, y: f32, width: f32, height: f32, color: i32);
    fn draw_picture(place: i32, id: i32, x: f32, y: f32, scale: f32, color: i32, name: *const u8, len: i32);
    fn hide_layer(name: *const u8, len: i32);
    fn draw_shape(with: *const f32, color: i32, rim: i32);
    fn draw_letters(with: *const f32, font: i32, color: i32, rim: i32, text: *const u8, len: i32);
    fn draw_item(x: f32, y: f32, limit: f32, scale: f32, color: i32, kind: i32, stack: i32);
    fn clip(x: f32, y: f32, width: f32, height: f32);
    #[link_name = "hint"]
    fn at_pointer(kind: i32, stack: i32, text: *const u8, len: i32);
    fn letters_size(font: i32, text: *const u8, len: i32) -> i64;
    fn picture_size(name: *const u8, len: i32) -> i64;
    #[link_name = "typed"]
    fn typed_into(to: *mut u8, most: i32) -> i32;
    #[link_name = "kept_text"]
    fn text_kept(player: i32, name: *const u8, len: i32, to: *mut u8, most: i32) -> i32;
    #[link_name = "keep_text"]
    fn text_keep(player: i32, name: *const u8, len: i32, from: *const u8, count: i32);
    fn about_kind(how: i32, kind: i32) -> i32;
    fn draw_sprite(place: i32, name: *const u8, len: i32, with: *const f32, color: i32, flip: i32);
    #[link_name = "facts"]
    fn facts_into(name: *const u8, len: i32, n: i32, to: *mut i32, most: i32) -> i32;
    #[link_name = "text_of"]
    fn text_into(key: *const u8, len: i32, to: *mut u8, most: i32) -> i32;
    #[link_name = "light_at"]
    fn light_there(x: i32, y: i32) -> i32;
    #[link_name = "text_size"]
    fn letters(text: *const u8, len: i32) -> i64;
    fn music(track: i32);
    fn sky(red: f32, green: f32, blue: f32, much: f32);
    fn shader(name: *const u8, len: i32, strength: f32, a: f32, b: f32, c: f32);
    fn in_biome(player: i32, name: *const u8, len: i32) -> i32;
    #[link_name = "frame_tile"]
    fn square_frame(x: i32, y: i32);
    #[link_name = "tell_tiles"]
    fn tell_square(x: i32, y: i32, size: i32, broken: i32);
    #[link_name = "dig_vein"]
    fn run_tiles(x: i32, y: i32, strength: f64, steps: i32, kind: i32);
    #[link_name = "tell_all"]
    fn say_to_all(text: *const u8, len: i32, color: i32);
    fn go_home(player: i32, how: i32);
    #[link_name = "teleport"]
    fn put_player(player: i32, x: f32, y: f32, style: i32);
    fn kills(npc: i32) -> i32;
    fn marked_so(kind: i32, list: *const u8, len: i32) -> i32;
    fn called(what: i32, kind: i32, inner: i32, to: *mut u8, most: i32) -> i32;
}

/// What was read lately. A mod that looks at every creature for each of its shots reads the same few values a million times a tick, and each question to the
/// game costs more than the answer. So the second question about one thing brings all its plain values (those before its lists, `AI0` to the last `LOCAL`, and those
/// after them), and with the fifth creature that is looked at all of them come, with the values that a search for a target needs. They count until the game has run or the thing was changed.
/// Who goes down a column of tiles gets a run of them, and what a mark or a list of vanilla says is kept by its name.
mod lately {
    use super::{npc, npc_list, projectile, tile, what, world};
    use std::cell::UnsafeCell;
    const fn plain(lists: std::ops::Range<i32>, last: i32) -> usize {
        (last + 1 - (lists.end - lists.start)) as usize
    }
    /// Where the value lies among the plain ones.
    #[inline(always)]
    fn place(lists: std::ops::Range<i32>, last: i32, field: i32) -> Option<usize> {
        if field < 0 || field > last || (field >= lists.start && field < lists.end) {
            None
        } else {
            Some(if field < lists.start { field } else { field - (lists.end - lists.start) } as usize)
        }
    }
    const NPC_LISTS: std::ops::Range<i32> = npc::AI0..npc::LOCAL3 + 1;
    const PROJECTILE_LISTS: std::ops::Range<i32> = projectile::AI0..projectile::LOCAL2 + 1;
    const NPC_VALUES: usize = plain(NPC_LISTS, npc::CHASED);
    const PROJECTILE_VALUES: usize = plain(PROJECTILE_LISTS, projectile::HIDE);
    /// Where it is, its size, and what says whether it is a target.
    const SEARCHED: u64 = {
        let plain = [npc::X, npc::Y, npc::WIDTH, npc::HEIGHT, npc::ACTIVE, npc::LIFE, npc::LIFE_MAX, npc::FRIENDLY, npc::BOSS, npc::CHASED];
        let (mut all, mut n) = (0, 0);
        while n < plain.len() {
            all |= 1 << (if plain[n] < NPC_LISTS.start { plain[n] } else { plain[n] - (NPC_LISTS.end - NPC_LISTS.start) });
            n += 1;
        }
        all
    };
    const WORLD_VALUES: usize = world::WINDY as usize + 1;
    /// Creatures that are asked about one by one before all of them come.
    const FEW: u32 = 4;

    struct Kept<const N: usize, const V: usize> {
        /// By slot: when it was asked about, and when its values came (`NOW` then).
        asked: [u32; N],
        came: [u32; N],
        /// Which of them came, and how many of the next searches ask for all values, as one before them wanted more than `SEARCHED`.
        has: [u64; N],
        wide: u32,
        /// How many were asked about, and when.
        many: (u32, u32),
        values: [[f64; V]; N],
    }
    impl<const N: usize, const V: usize> Kept<N, V> {
        const NONE: Self = Kept { asked: [0; N], came: [0; N], has: [0; N], wide: 0, many: (0, 0), values: [[0.0; V]; N] };
        #[inline(always)]
        unsafe fn get(&mut self, w: i32, slot: usize, field: i32, at: usize, all: bool) -> f64 {
            if self.came[slot] == now() && self.has[slot] >> at & 1 != 0 {
                // `--features trs_mod/check`: is it still so?
                #[cfg(feature = "check")]
                if super::ask(w, slot as i32, field).to_bits() != self.values[slot][at].to_bits() {
                    panic!("value {field} of {w} {slot} is old");
                }
                return self.values[slot][at];
            }
            self.fetch(w, slot, field, at, all)
        }
        #[inline(never)]
        unsafe fn fetch(&mut self, w: i32, slot: usize, field: i32, at: usize, all: bool) -> f64 {
            let (n, now) = (now(), NOW.0.get().cast());
            // It came with a search that never wanted this one, or that found no creature there: then all of its own values come below.
            let searched = self.came[slot] == n;
            if searched && self.values[slot][npc::ACTIVE as usize] != 0.0 {
                self.wide = 16;
                return self.search(slot, field, at);
            }
            if self.many.0 != n {
                self.many = (n, 0);
            }
            if !searched && self.asked[slot] != n {
                self.asked[slot] = n;
                self.many.1 += 1;
                if !all || self.many.1 <= FEW {
                    return super::ask(w, slot as i32, field);
                }
                self.many.1 = 0;
                return self.search(slot, field, at);
            }
            super::block(w, slot as i32, 1, self.values[slot].as_mut_ptr(), now);
            (self.came[slot], self.has[slot]) = (n, !0);
            self.values[slot][at]
        }
        #[inline(never)]
        unsafe fn search(&mut self, slot: usize, field: i32, at: usize) -> f64 {
            let all = self.wide > 0 || SEARCHED >> at & 1 == 0;
            self.wide = self.wide.saturating_sub(1);
            let values = if all { !0 } else { SEARCHED };
            super::search_npcs(all as i32, self.values.as_mut_ptr().cast(), NOW.0.get().cast());
            let n = now();
            for ((came, has), v) in self.came.iter_mut().zip(&mut self.has).zip(&self.values) {
                let new = if v[npc::ACTIVE as usize] != 0.0 { values } else { 1 << npc::ACTIVE };
                *has = if *came == n { *has | new } else { new };
                *came = n;
            }
            if self.has[slot] >> at & 1 == 0 {
                return super::ask(what::NPC, slot as i32, field);
            }
            self.values[slot][at]
        }
        fn gone(&mut self, slot: usize) {
            (self.asked[slot], self.came[slot]) = (0, 0);
        }
    }
    struct Cell<T>(UnsafeCell<T>);
    // SAFETY: a mod has one thread, and no reference into these outlives a call here.
    unsafe impl<T> Sync for Cell<T> {}
    /// The game's counters: whether it has run, and how often a mark has changed.
    static NOW: Cell<[u32; 2]> = Cell(UnsafeCell::new([1, 0]));
    #[inline(always)]
    unsafe fn now() -> u32 {
        NOW.0.get().cast::<u32>().read_volatile()
    }
    static NPC: Cell<Kept<200, NPC_VALUES>> = Cell(UnsafeCell::new(Kept::NONE));
    static PROJECTILE: Cell<Kept<1000, PROJECTILE_VALUES>> = Cell(UnsafeCell::new(Kept::NONE));
    static WORLD: Cell<Kept<1, WORLD_VALUES>> = Cell(UnsafeCell::new(Kept::NONE));

    #[inline]
    pub unsafe fn get(w: i32, slot: i32, field: i32) -> f64 {
        let s = slot as u32 as usize;
        let (npc, projectile, world) = (&mut *NPC.0.get(), &mut *PROJECTILE.0.get(), &mut *WORLD.0.get());
        match w {
            what::NPC if s < 200 => {
                if let Some(at) = place(NPC_LISTS, npc::CHASED, field) {
                    return npc.get(w, s, field, at, true);
                }
            }
            what::PROJECTILE if s < 1000 => {
                if let Some(at) = place(PROJECTILE_LISTS, projectile::HIDE, field) {
                    return projectile.get(w, s, field, at, false);
                }
            }
            what::WORLD if (field as u32 as usize) < WORLD_VALUES => return world.get(w, 0, field, field as usize, false),
            what::TILE if slot >= 0 && (field as u32 as usize) < TILE_VALUES => return (&mut *TILE.0.get())[field as usize].get(slot, field),
            _ => {}
        }
        super::ask(w, slot, field)
    }

    /// Two values side by side, as a place and a size are, with one look whether they still count: a shot that looks for its target asks for four such pairs a creature.
    #[inline]
    pub unsafe fn pair(w: i32, slot: i32, field: i32) -> (f64, f64) {
        #[inline(always)]
        fn both<const N: usize, const V: usize>(k: &Kept<N, V>, slot: usize, at: usize, now: u32) -> Option<(f64, f64)> {
            (slot < N && k.came[slot] == now && k.has[slot] >> at & 3 == 3).then(|| (k.values[slot][at], k.values[slot][at + 1]))
        }
        let (s, at) = (slot as u32 as usize, field as usize);
        let kept = match w {
            _ if cfg!(feature = "check") || !(0..npc::KIND).contains(&field) => None,
            what::NPC => both(&*NPC.0.get(), s, at, now()),
            what::PROJECTILE => both(&*PROJECTILE.0.get(), s, at, now()),
            _ => None,
        };
        kept.unwrap_or_else(|| (get(w, slot, field), get(w, slot, field + 1)))
    }

    /// One value of the tiles of a column, from `first` on. Each run that was used to its end makes the next one longer, so a single look costs one question.
    struct Run {
        now: u32,
        first: i32,
        count: i32,
        last: i32,
        values: [f64; LONGEST as usize],
    }
    const LONGEST: i32 = 256;
    const TILE_VALUES: usize = tile::YELLOW_WIRE as usize + 1;
    static TILE: Cell<[Run; TILE_VALUES]> = Cell(UnsafeCell::new([const { Run { now: 0, first: 0, count: 0, last: -1, values: [0.0; LONGEST as usize] } }; TILE_VALUES]));
    impl Run {
        #[inline(always)]
        unsafe fn get(&mut self, slot: i32, field: i32) -> f64 {
            let at = slot.wrapping_sub(self.first) as u32;
            if at < self.count as u32 && self.now == now() {
                #[cfg(feature = "check")]
                if super::ask(what::TILE, slot, field).to_bits() != self.values[at as usize].to_bits() {
                    panic!("value {field} of the tile {slot} is old");
                }
                self.last = slot;
                return self.values[at as usize];
            }
            self.fetch(slot, field)
        }
        #[inline(never)]
        unsafe fn fetch(&mut self, slot: i32, field: i32) -> f64 {
            // Downwards, a few at most left out; the next column begins anew.
            let on = slot > self.last && slot - self.last <= 8 && self.last >= 0;
            let used = on && self.now == now() && self.count > 0 && self.last >= self.first + self.count - 8;
            self.last = slot;
            if !on {
                self.count = 0;
                return super::ask(what::TILE, slot, field);
            }
            self.count = if used { (self.count * 4).min(LONGEST) } else { 16 }.min(0x10000 - (slot & 0xffff));
            super::block(what::TILE | field << 8, slot, self.count, self.values.as_mut_ptr(), NOW.0.get().cast());
            (self.first, self.now) = (slot, now());
            self.values[0]
        }
    }

    /// What was said of a name that lies in the program itself, by where it lies: such a one never changes.
    struct Said<const N: usize>([(usize, usize, i32, u32, i32); N]);
    impl<const N: usize> Said<N> {
        #[inline]
        fn get(&mut self, name: &str, of: i32, at: u32, ask: impl Fn() -> i32) -> i32 {
            #[cfg(target_arch = "wasm32")]
            {
                unsafe extern "C" {
                    static __global_base: u8;
                    static __data_end: u8;
                }
                let place = name.as_ptr() as usize;
                if place >= &raw const __global_base as usize && place < &raw const __data_end as usize {
                    let n = (place ^ (place >> 7) ^ (of as usize).wrapping_mul(61)) % N;
                    let key = (place, name.len(), of, at);
                    let kept = &mut self.0[n];
                    if (kept.0, kept.1, kept.2, kept.3) == key {
                        #[cfg(feature = "check")]
                        if ask() != kept.4 {
                            panic!("what is said of {name} {of} is old");
                        }
                        return kept.4;
                    }
                    let v = ask();
                    *kept = (place, name.len(), of, at, v);
                    return v;
                }
            }
            let _ = (of, at);
            ask()
        }
    }
    static MARKS: Cell<Said<256>> = Cell(UnsafeCell::new(Said([(0, 0, 0, 0, 0); 256])));
    static LISTS: Cell<Said<1024>> = Cell(UnsafeCell::new(Said([(0, 0, 0, 0, 0); 1024])));
    /// The marks this mod has changed itself since the game counted.
    static OWN: Cell<i32> = Cell(UnsafeCell::new(0));
    static KNOWN: Cell<bool> = Cell(UnsafeCell::new(false));
    pub unsafe fn mark(name: &str) -> i32 {
        // The game has to know where it counts.
        if !*KNOWN.0.get() {
            *KNOWN.0.get() = true;
            super::block(what::WORLD, 0, 0, NOW.0.get().cast(), NOW.0.get().cast());
            return super::mark(name.as_ptr(), name.len() as i32);
        }
        // Before the next call from the game its counter may be behind: what is asked in this one is not kept.
        let n = NOW.0.get().cast::<u32>();
        if n.read_volatile() == 1 {
            return super::mark(name.as_ptr(), name.len() as i32);
        }
        (*MARKS.0.get()).get(name, *OWN.0.get(), n.add(1).read_volatile(), || super::mark(name.as_ptr(), name.len() as i32))
    }
    pub unsafe fn mark_changed() {
        *OWN.0.get() += 1;
    }
    /// Only the lists about kinds (`ProjectileID.Sets.MinionShot`) stay as they are; those of `Main` may change.
    pub unsafe fn list(name: &str, kind: i32) -> i32 {
        let ask = || super::marked_so(kind, name.as_ptr(), name.len() as i32);
        if name.starts_with("Main.") { ask() } else { (*LISTS.0.get()).get(name, kind, 0, ask) }
    }
    /// What a creature is under, kinds and times: whoever asks for one place of it asks for all of them, and mostly of the same creature again.
    struct Buffs {
        now: u32,
        slot: i32,
        values: [f64; 2 * MOST_BUFFS],
    }
    const MOST_BUFFS: usize = 20;
    static BUFFS: Cell<Buffs> = Cell(UnsafeCell::new(Buffs { now: 0, slot: -1, values: [0.0; 2 * MOST_BUFFS] }));
    #[inline]
    pub unsafe fn part(w: i32, slot: i32, list: i32, i: i32) -> f64 {
        if w != what::NPC || !matches!(list, npc_list::BUFF_TYPE | npc_list::BUFF_TIME) || !(0..200).contains(&slot) || !(0..MOST_BUFFS as i32).contains(&i) {
            return super::ask_part(w, slot, list, i);
        }
        let b = &mut *BUFFS.0.get();
        if b.slot != slot || b.now != now() {
            super::block(what::NPC | 1 << 8, slot, 1, b.values.as_mut_ptr(), NOW.0.get().cast());
            (b.slot, b.now) = (slot, now());
        }
        let v = b.values[i as usize + if list == npc_list::BUFF_TIME { MOST_BUFFS } else { 0 }];
        #[cfg(feature = "check")]
        if super::ask_part(w, slot, list, i).to_bits() != v.to_bits() {
            panic!("buff {list} {i} of {slot} is old");
        }
        v
    }

    /// It was changed.
    pub unsafe fn gone(w: i32, slot: i32) {
        let s = slot as u32 as usize;
        match w {
            what::NPC if s < 200 => {
                (*NPC.0.get()).gone(s);
                (*BUFFS.0.get()).now = 0;
            }
            what::PROJECTILE if s < 1000 => (*PROJECTILE.0.get()).gone(s),
            what::WORLD => (*WORLD.0.get()).gone(0),
            what::TILE => (*TILE.0.get()).iter_mut().for_each(|r| r.now = 0),
            _ => {}
        }
    }
}
use lately::{get, part as list_part};
unsafe fn set(what: i32, slot: i32, field: i32, v: f64) {
    change(what, slot, field, v);
    lately::gone(what, slot);
}
unsafe fn put_list_part(what: i32, slot: i32, list: i32, i: i32, v: f64) {
    change_part(what, slot, list, i, v);
    lately::gone(what, slot);
}

macro_rules! things {
    ($($name:ident $what:ident;)*) => { $(
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name(pub i32);
        /// None of them: its values cannot be asked for.
        impl Default for $name {
            fn default() -> $name {
                $name(-1)
            }
        }
        impl $name {
            /// A value by its number (`numbers`); true and false are 1 and 0.
            pub fn get(self, field: i32) -> f32 {
                unsafe { get(what::$what, self.0, field) as f32 }
            }
            /// This one and the next: X and Y, WIDTH and HEIGHT.
            pub fn pair(self, field: i32) -> (f32, f32) {
                let (a, b) = unsafe { lately::pair(what::$what, self.0, field) };
                (a as f32, b as f32)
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
            /// One place of a list of it (`numbers::projectile_list` and its like); one that is not there stops the function, as in C#.
            pub fn in_list(self, list: i32, i: i32) -> f64 {
                unsafe { list_part(what::$what, self.0, list, i) }
            }
            pub fn set_in_list(self, list: i32, i: i32, v: f64) {
                unsafe { put_list_part(what::$what, self.0, list, i, v) }
            }
            /// For what does not fit into a part number, as times.
            pub fn exact(self, field: i32) -> f64 {
                unsafe { get(what::$what, self.0, field) }
            }
            pub fn tell(self, field: i32, v: f64) {
                unsafe { set(what::$what, self.0, field, v) }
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
things! { Projectile PROJECTILE; Npc NPC; Player PLAYER; Dust DUST; Item ITEM; Tile TILE; }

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
    /// `CanBeChasedBy`: whether shots and minions aim at it; `even_unhurt`: also at one that takes no damage now.
    #[inline]
    pub fn can_be_chased(self, even_unhurt: bool) -> bool {
        self.whole(npc::CHASED) > !even_unhurt as i32
    }
    pub const SLOTS: i32 = 200;
    /// The nearest enemy that can be hit, nearer than `far` pixels; `seen`: nothing solid between. Much faster than looking at all of them here: for shots that
    /// steer themselves.
    pub fn nearest(from: (f32, f32), far: f32, seen: bool) -> Option<Npc> {
        Some(Npc(unsafe { nearest_enemy(from.0, from.1, far, seen as i32) })).filter(|n| n.0 >= 0)
    }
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
impl Item {
    /// What he carries at this place (0 to 58; 0 to 9 the row at the top, 58 at the pointer), or from 60 on what he wears.
    pub fn of(by: Player, place: i32) -> Item {
        Item(1000 + by.0 * 100 + place)
    }
}
impl Tile {
    /// Its values: `numbers::tile`. Outside the world all are 0.
    pub fn at(x: i32, y: i32) -> Tile {
        Tile(if (0..32768).contains(&x) && (0..65536).contains(&y) { x << 16 | y } else { -1 })
    }
    pub fn place(self) -> (i32, i32) {
        (self.0 >> 16, self.0 & 0xffff)
    }
}
impl Dust {
    /// One that can be changed afterwards (`dust::SCALE`); `make_dust` is for the others.
    pub fn new(at: (f32, f32), size: (i32, i32), kind: i32, speed: (f32, f32), alpha: i32, scale: f32) -> Dust {
        Dust(unsafe { new_dust(at.0, at.1, size.0, size.1, kind, speed.0, speed.1, alpha, scale) })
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
    pub fn held(self) -> Item {
        Item(self.whole(player::HELD))
    }
    /// 0: to his bed or the world's start, 1: to the far sea, 2: to the underworld.
    pub fn go_home(self, how: i32) {
        unsafe { go_home(self.0, how) }
    }
    pub fn teleport(self, to: (f32, f32), style: i32) {
        unsafe { put_player(self.0, to.0, to.1, style) }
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
/// What vanilla's generator does at one place, by its number (`numbers::build`, which says what `kind`, `a` and `b` are). Without sound, item or message:
/// for `world_generate`.
pub fn build(how: i32, x: i32, y: i32, kind: i32, a: i32, b: i32) -> i32 {
    unsafe { builds(how, x, y, kind, a, b) }
}
/// A chest of the world by its number (`build(build::CHEST, …)` and `CHEST_AT` answer it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chest(pub i32);
impl Chest {
    pub const MOST: i32 = 8000;
    /// The tile at its upper left, if there is such a chest.
    pub fn place(self) -> Option<(i32, i32)> {
        unsafe { (chest(0, self.0, 0, 0) >= 0).then(|| (chest(0, self.0, 0, 0), chest(1, self.0, 0, 0))) }
    }
    pub fn slots(self) -> i32 {
        unsafe { chest(2, self.0, 0, 0) }
    }
    /// Kind (0: nothing), stack and prefix.
    pub fn item(self, slot: i32) -> (i32, i32, i32) {
        unsafe { (chest(3, self.0, slot, 0), chest(4, self.0, slot, 0), chest(5, self.0, slot, 0)) }
    }
    pub fn put(self, slot: i32, item: i32, stack: i32) {
        unsafe {
            chest(6, self.0, slot, item);
            chest(7, self.0, slot, stack);
        }
    }
    pub fn stack(self, slot: i32, stack: i32) {
        unsafe { chest(7, self.0, slot, stack) };
    }
    /// -1: one by chance.
    pub fn prefix(self, slot: i32, prefix: i32) {
        unsafe { chest(8, self.0, slot, prefix) };
    }
}
/// After a change by `Tile::put`: how it and those around it lie against each other is found anew.
pub fn frame_tile(x: i32, y: i32) {
    unsafe { square_frame(x, y) }
}
/// Tells the others about a square of tiles with its middle here; `broken`: that this one was broken.
pub fn tell_tiles(x: i32, y: i32, size: i32, broken: bool) {
    unsafe { tell_square(x, y, size, broken as i32) }
}
/// A vein as vanilla makes those of hard worlds (`OreRunner`), in the place of stone and earth.
pub fn dig_vein(x: i32, y: i32, strength: f64, steps: i32, kind: i32) {
    unsafe { run_tiles(x, y, strength, steps, kind) }
}
/// A line in everybody's chat, 0xRRGGBBAA; only where the world is.
pub fn tell_all(text: &str, color: u32) {
    unsafe { say_to_all(text.as_ptr(), text.len() as i32, color as i32) }
}
/// How many of its kind were killed in this world, as the bestiary counts them.
pub fn kills_of(n: Npc) -> i32 {
    unsafe { kills(n.0) }
}
/// Whether a list of vanilla has this number: `is_so("Main.tileSolid", 1)`, `is_so("TileID.Sets.Ore", 7)`.
pub fn is_so(list: &str, kind: i32) -> bool {
    unsafe { lately::list(list, kind) != 0 }
}
/// What a kind of `names` (ITEM, NPC, PROJECTILE, TILE) is called: as players see it, or (`inner`) as `number_of` knows it. PLAYER: the one in this slot.
pub fn name_of(of: i32, kind: i32, inner: bool) -> String {
    let mut b = vec![0; unsafe { called(of, kind, inner as i32, std::ptr::null_mut(), 0) } as usize];
    unsafe { called(of, kind, inner as i32, b.as_mut_ptr(), b.len() as i32) };
    String::from_utf8_lossy(&b).into_owned()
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
    unsafe { make(at.0, at.1, size.0, size.1, kind, speed.0, speed.1, 0, scale, floats as i32) }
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
pub fn exact_of_world(field: i32) -> f64 {
    unsafe { get(what::WORLD, 0, field) }
}
pub fn set_of_world(field: i32, v: f64) {
    unsafe { set(what::WORLD, 0, field, v) }
}
/// A place of one of `Main`'s lists (`numbers::world_list`): `world_part(world_list::PROJ_FRAMES, kind)`.
pub fn world_part(list: i32, i: i32) -> f64 {
    unsafe { list_part(what::WORLD, 0, list, i) }
}
/// One of the things of `numbers::act`; what is not needed is 0.
pub fn act(how: i32, who: i32, with: [f32; 7]) -> i32 {
    let [a, b, c, d, e, f, g] = with;
    unsafe { does(how, who, a, b, c, d, e, f, g) as i32 }
}
/// One that answers with a place.
pub fn acted_at(how: i32, who: i32, with: [f32; 7]) -> (f32, f32) {
    let [a, b, c, d, e, f, g] = with;
    let v = unsafe { does(how, who, a, b, c, d, e, f, g) } as u64;
    (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32))
}
/// A text that rises from a box in the world, as the numbers of a blow do.
pub fn rising_text([x, y, width, height]: [i32; 4], color: u32, text: &str, dramatic: bool) {
    unsafe { text_rises(x, y, width, height, color as i32, text.as_ptr(), text.len() as i32, dramatic as i32) }
}
/// What has happened in this world, by a name; 0 when nothing has. It is kept with the world, and files can ask for it (`when = "after:MOD:NAME"`).
/// A boss of a mod sets the mark of its name to 1 when it dies. Without `MOD:` it is the mod's own.
pub fn marked(name: &str) -> i32 {
    unsafe { lately::mark(name) }
}
pub fn set_marked(name: &str, v: i32) {
    unsafe {
        set_mark(name.as_ptr(), name.len() as i32, v);
        lately::mark_changed()
    }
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

/// `throw` in C#: this call ends here. In the `ai` of a creature or a shot it also takes that one away, as vanilla does with what throws; the function goes on for the
/// others. (A `panic!` leaves the function out until the next start.)
pub fn throw(why: &str) -> ! {
    unsafe { stop(why.as_ptr(), why.len() as i32) }
    unreachable!()
}

/// What the player has set (`settings.toml`): 1 or 0 of a switch, the place in the list of a choice.
pub fn set_to(name: &str) -> f32 {
    unsafe { setting(name.as_ptr(), name.len() as i32) as f32 }
}
/// What is in a setting that is a list (`of = "tiles"`): the numbers of the things that are there.
pub fn set_list(name: &str) -> Vec<i32> {
    let ask = |to: &mut Vec<i32>| unsafe { list_into(name.as_ptr(), name.len() as i32, to.as_mut_ptr(), to.len() as i32) } as usize;
    let mut all = vec![0; 64];
    let n = ask(&mut all);
    let more = n > all.len();
    all.resize(n, 0);
    if more {
        ask(&mut all);
    }
    all
}
/// Changes such a list. It is saved as if the player had done it.
pub fn change_list(name: &str, all: &[i32]) {
    unsafe { list_from(name.as_ptr(), name.len() as i32, all.as_ptr(), all.len() as i32) }
}
/// A key of the mod (`settings.toml`): is it down, and has it just gone down. Only of the one who plays here; what others must see too is sent (`send_to`).
pub fn key_down(player: Player, name: &str) -> bool {
    unsafe { key(player.0, name.as_ptr(), name.len() as i32) != 0 }
}
pub fn key_pressed(player: Player, name: &str) -> bool {
    unsafe { key(player.0, name.as_ptr(), name.len() as i32) == 3 }
}
/// What a command or a message brought.
pub fn heard() -> Vec<u8> {
    let mut b = vec![0; unsafe { heard_into(std::ptr::null_mut(), 0) } as usize];
    unsafe { heard_into(b.as_mut_ptr(), b.len() as i32) };
    b
}
pub fn heard_text() -> String {
    String::from_utf8_lossy(&heard()).into_owned()
}
/// To the same mod at another computer, at most 60,000 bytes: from a player always to the server, from the server to one player or (-1) to all. Alone the
/// mod hears itself.
pub fn send_to(player: i32, what: &[u8]) {
    unsafe { send(player, what.as_ptr(), what.len() as i32) }
}
/// How something is drawn: `at` is where (`place`), `color` 0xRRGGBBAA; with an `id` above 0 it can be clicked. All of these only in `player_draw`.
pub fn text(at: (i32, f32, f32), id: i32, scale: f32, color: u32, text: &str) {
    unsafe { draw_text(at.0, id, at.1, at.2, scale, color as i32, text.as_ptr(), text.len() as i32) }
}
pub fn panel(at: (i32, f32, f32), id: i32, size: (f32, f32), color: u32) {
    unsafe { draw_box(at.0, id, at.1, at.2, size.0, size.1, color as i32) }
}
/// `name`: of the mod's folder `Images`, or one of vanilla's files (`Images/Item_1`).
pub fn picture(at: (i32, f32, f32), id: i32, scale: f32, color: u32, name: &str) {
    unsafe { draw_picture(at.0, id, at.1, at.2, scale, color as i32, name.as_ptr(), name.len() as i32) }
}
/// A `part` (x, y, width, height) of a picture on the window, turned about `origin`; the `color` is multiplied with its alpha already, and with an alpha of 0
/// the picture adds up with what is behind it. `flip`: 1 left to right, 2 upside down, 4 not the picture but
/// a round shield of its size, in this color.
#[allow(clippy::too_many_arguments)]
pub fn sprite(at: (i32, f32, f32), name: &str, part: [f32; 4], color: [u8; 4], turn: f32, origin: (f32, f32), scale: (f32, f32), flip: i32) {
    let with = [at.1, at.2, part[0], part[1], part[2], part[3], turn, origin.0, origin.1, scale.0, scale.1];
    unsafe { draw_sprite(at.0, name.as_ptr(), name.len() as i32, with.as_ptr(), u32::from_be_bytes(color) as i32, flip) }
}
/// On the window: a box with round corners (upper left, upper right, lower right, lower left) and a border inside of it. Colors as they are, not multiplied
/// with their alpha.
pub fn shape(at: (f32, f32), size: (f32, f32), round: [f32; 4], color: [u8; 4], border: f32, rim: [u8; 4]) {
    let with = [at.0, at.1, size.0, size.1, round[0], round[1], round[2], round[3], border];
    unsafe { draw_shape(with.as_ptr(), u32::from_be_bytes(color) as i32, u32::from_be_bytes(rim) as i32) }
}
/// A text without marks in one of vanilla's fonts: 0 that of the stacks, 1 the usual one, 2 the large one.
pub fn letters_in(font: i32, at: (f32, f32), scale: (f32, f32), text: &str, color: [u8; 4], border: f32, rim: [u8; 4]) {
    let with = [at.0, at.1, scale.0, scale.1, border];
    unsafe { draw_letters(with.as_ptr(), font, u32::from_be_bytes(color) as i32, u32::from_be_bytes(rim) as i32, text.as_ptr(), text.len() as i32) }
}
pub fn size_in_font(font: i32, text: &str) -> (f32, f32) {
    let v = unsafe { letters_size(font, text.as_ptr(), text.len() as i32) } as u64;
    (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32))
}
/// An item as in a slot around this middle, no larger than `limit`; its number shows from two on.
pub fn item_icon(middle: (f32, f32), limit: f32, scale: f32, color: [u8; 4], kind: i32, stack: i32) {
    unsafe { draw_item(middle.0, middle.1, limit, scale, u32::from_be_bytes(color) as i32, kind, stack) }
}
/// What is drawn after this shows only inside of it, until `clip_ends`.
pub fn clip_to(at: (f32, f32), size: (f32, f32)) {
    unsafe { clip(at.0, at.1, size.0.max(0.0), size.1.max(0.0)) }
}
pub fn clip_ends() {
    unsafe { clip(0.0, 0.0, -1.0, 0.0) }
}
/// A text at the pointer, as vanilla has them.
pub fn hint(text: &str) {
    unsafe { at_pointer(0, 0, text.as_ptr(), text.len() as i32) }
}
/// What vanilla says about an item, at the pointer.
pub fn hint_of_item(kind: i32, stack: i32) {
    hint_of_item_with(kind, stack, "")
}
/// The same with more lines under those of the item.
pub fn hint_of_item_with(kind: i32, stack: i32, more: &str) {
    unsafe { at_pointer(kind, stack, more.as_ptr(), more.len() as i32) }
}
/// How large a picture is, in its own points.
pub fn size_of_picture(name: &str) -> (i32, i32) {
    let v = unsafe { picture_size(name.as_ptr(), name.len() as i32) };
    ((v >> 32) as i32, v as i32)
}
/// What was typed since this was asked last. As long as it is asked each tick in `player_draw`, the keys do nothing else. Keys that are no letters are control
/// characters: 8 back, 127 delete, 13 enter, 27 escape, 17 to 20 left, right, up and down, 1 and 5 home and end.
pub fn typed() -> String {
    let mut b = vec![0u8; 4096];
    let n = unsafe { typed_into(b.as_mut_ptr(), b.len() as i32) } as usize;
    b.truncate(n);
    String::from_utf8(b).unwrap_or_default()
}
/// A text the mod keeps with a character, also in his file (at most 60,000 letters); empty: there is none. It is best written in `player_save`.
pub fn kept_text(player: Player, name: &str) -> String {
    fn ask(p: Player, name: &str, b: &mut [u8]) -> usize {
        unsafe { text_kept(p.0, name.as_ptr(), name.len() as i32, b.as_mut_ptr(), b.len() as i32) as usize }
    }
    let mut b = vec![0; ask(player, name, &mut [])];
    ask(player, name, &mut b);
    String::from_utf8(b).unwrap_or_default()
}
pub fn keep_text(player: Player, name: &str, text: &str) {
    unsafe { text_keep(player.0, name.as_ptr(), name.len() as i32, text.as_ptr(), text.len() as i32) }
}
/// How many stars the bestiary gives an NPC.
pub fn stars_of(npc: i32) -> Option<i32> {
    Some(unsafe { about_kind(0, npc) }).filter(|v| *v != -1000)
}
pub fn rarity_of(item: i32) -> Option<i32> {
    Some(unsafe { about_kind(1, item) }).filter(|v| *v != -1000)
}
pub fn value_of(item: i32) -> i32 {
    unsafe { about_kind(2, item) }.max(0)
}
pub fn most_of(item: i32) -> i32 {
    unsafe { about_kind(3, item) }.max(1)
}
/// What the game knows, as a list of whole numbers: `facts("recipe", 12)`. The names and what each list holds stand in `trs_game/src/mods/facts.rs`; the
/// ones a mod mostly wants: `counts`, `item`, `npc`, `recipe`, `group`, `drops`, `near`, `available`, `hover`, `list:Main.tileSolid`, `held:inventory`.
pub fn facts(name: &str, n: i32) -> Vec<i32> {
    // Some lists change something or take long: they are asked for once, with room enough for nearly all.
    let mut all = vec![0; 20_000];
    let many = unsafe { facts_into(name.as_ptr(), name.len() as i32, n, all.as_mut_ptr(), all.len() as i32) } as usize;
    let more = many > all.len();
    all.resize(many, 0);
    if more {
        unsafe { facts_into(name.as_ptr(), name.len() as i32, n, all.as_mut_ptr(), all.len() as i32) };
    }
    all.shrink_to_fit();
    all
}
/// A text of the game by its key (`LegacyInterface.22`), in the language of the one who plays.
pub fn game_text(key: &str) -> Option<String> {
    let mut b = vec![0u8; 512];
    let n = unsafe { text_into(key.as_ptr(), key.len() as i32, b.as_mut_ptr(), b.len() as i32) };
    let n = usize::try_from(n).ok()?;
    if n > b.len() {
        b.resize(n, 0);
        unsafe { text_into(key.as_ptr(), key.len() as i32, b.as_mut_ptr(), b.len() as i32) };
    }
    b.truncate(n);
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// The light at a tile on the window (red, green, blue, 255), for what is drawn in the world.
pub fn light_at(x: i32, y: i32) -> [u8; 4] {
    (unsafe { light_there(x, y) } as u32).to_be_bytes()
}
/// The game's own picture of this one is not drawn; what the mod draws is.
pub fn hide_npc(n: Npc) {
    hide(&format!("Npc {}", n.0))
}
pub fn hide_projectile(p: Projectile) {
    hide(&format!("Projectile {}", p.0))
}
/// How large a text is in the letters of `text` at the scale 1.
pub fn size_of_text(text: &str) -> (f32, f32) {
    let v = unsafe { letters(text.as_ptr(), text.len() as i32) } as u64;
    (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32))
}
/// A layer of vanilla's interface is not drawn (`Resource Bars`, `Hotbar`, `Map / Minimap`, …).
pub fn hide(layer: &str) {
    unsafe { hide_layer(layer.as_ptr(), layer.len() as i32) }
}
/// Instead of what would play: a track of the mod (`names::MUSIC`) or the number of one of vanilla.
pub fn play_music(track: i32) {
    unsafe { music(track) }
}
/// The sky has so `much` (0 to 1) of this color.
pub fn color_sky([red, green, blue]: [f32; 3], much: f32) {
    unsafe { sky(red, green, blue, much) }
}
/// A shader of the mod's folder `Shaders` runs, with three numbers of its own.
pub fn run_shader(name: &str, strength: f32, own: [f32; 3]) {
    unsafe { shader(name.as_ptr(), name.len() as i32, strength, own[0], own[1], own[2]) }
}
pub fn is_in_biome(player: Player, name: &str) -> bool {
    unsafe { in_biome(player.0, name.as_ptr(), name.len() as i32) != 0 }
}
/// How many tiles of a kind are around the player of `player_around`: 85 tiles wide and 62 high, as vanilla counts for its biomes.
pub fn tiles_around(kind: i32) -> i32 {
    unsafe { how_many_around(kind) }
}
/// In `player_around`: whether he is in a biome of the mod with `code = true`.
pub fn set_biome(player: Player, name: &str, on: bool) {
    unsafe { put_biome(player.0, name.as_ptr(), name.len() as i32, on as i32) }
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
