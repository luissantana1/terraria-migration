//! The keyboard alone (plan 86), steps 8 and 9: the aim in the world, which works as with a controller (user). Four keys are its D-pad: they move a square around the
//! character, tile by tile. With the smart cursor on they are its stick: they give the direction, and the keys of walking do too. One key locks on to an enemy, and two
//! are the buttons of the mouse. Only the pointer and the buttons come from here: what happens and how fast are the game's rules.

use std::time::{Duration, Instant};

use terraria_rs::sim::input as bits;
use trs_input::xna_gen::Keys;

/// The keys that move the square (user): up, down, left, right.
pub const MOVES: [&str; 4] = ["U", "J", "H", "K"];
const STEPS: [[i32; 2]; 4] = [[0, -1], [0, 1], [-1, 0], [1, 0]];
/// The key that changes what those four do (user): they move the cursor, or they use the item in the hand in their direction. Back to moving, the cursor is right in
/// front of the character again.
pub const MODE: &str = "L";
/// The two buttons of the mouse in the world; the first only when `PLACE` heals.
pub const CLICKS: [&str; 2] = ["Z", "O"];
/// The left button of the mouse while the four keys move the cursor (user), whatever is in the hand. While they use the item it only places something to build, where one of them is
/// held or else ahead, and heals otherwise. Whenever it does not heal, `CLICKS[0]` does.
pub const PLACE: &str = "G";
/// Keeps held what is held at that moment, and lets it go again (user): one can take the hands off the keys while a bridge is built.
pub const HOLDS: [&str; 2] = ["LeftAlt", "RightAlt"];
/// What of the game's own keys it keeps: walking and jumping, with what the line on the screen calls them.
const KEPT: [(u32, &str); 5] = [(bits::IN_LEFT, "Walk left"), (bits::IN_RIGHT, "Walk right"), (bits::IN_UP, "Up"), (bits::IN_DOWN, "Down"), (bits::IN_JUMP, "Jump")];
const SIDES: u32 = bits::IN_LEFT | bits::IN_RIGHT;
/// So many pixels at once are no walking: the character was taken elsewhere.
const AWAY: f32 = 160.0;
/// Locks on to an enemy, to another one, or lets it go.
pub const LOCK: &str = "I";
/// A key that is held goes on after `FIRST`, then every `NEXT`; with something to build in the hand as fast as that is placed.
const FIRST: Duration = Duration::from_millis(250);
const NEXT: Duration = Duration::from_millis(70);
/// A short press lasts so long, that the game sees it.
const TAP: Duration = Duration::from_millis(50);
/// So long the game has to say which enemies there are.
const WAIT: Duration = Duration::from_millis(300);
/// So many pixels the mouse moves before it aims again.
const MOVED: u32 = 3;
/// What is left of the stick's way after a tick in which it was let go (`PlayerInput.GamePadInput`).
const BACK_BY: f32 = 0.81;
/// How far a hand reaches without anything (`Player.tileRangeX`, `tileRangeY`).
pub const REACH: [i32; 2] = [5, 4];

/// What a key is for the game. `ours`: the mode is on, and its letters do nothing else. What was on H and J (healing and mana) is on G (user) and X then.
/// `places`: `PLACE` is the left button now, so healing is on Z.
pub fn game_key(key: Keys, ours: bool, places: bool) -> Option<Keys> {
    match key {
        _ if !ours => Some(key),
        Keys::G if places => None,
        Keys::Z if places => Some(Keys::H),
        Keys::U | Keys::H | Keys::J | Keys::K | Keys::L | Keys::I | Keys::Z | Keys::O => None,
        Keys::G => Some(Keys::H),
        Keys::X => Some(Keys::J),
        _ => Some(key),
    }
}

/// The character as the last tick had it.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// It looks to the right.
    pub right: bool,
    /// It hangs upside down, and the picture with it.
    pub upside_down: bool,
    /// How many tiles the square may go away with the item in its hand.
    pub reach: [i32; 2],
    /// The keys of walking, as they are on the screen.
    pub walk: [i32; 2],
    /// The item in its hand shoots: it then looks where it aims, not where it walks.
    pub shoots: bool,
    /// How long one of what it builds with takes.
    pub pace: Option<Duration>,
    /// The smart cursor is on.
    pub smart: bool,
    /// The game's own keys that are down, without those that are only kept held.
    pub keys: u32,
    pub life: i32,
    /// The kind of the item in its hand; 0: none.
    pub item: i32,
    /// There is ground ahead where the kept keys walk (`footing`).
    pub footing: bool,
    /// With a block or a platform in its hand: the tile where the next one goes in each of the four directions.
    pub spots: Option<Spots>,
}
/// In the order of `MOVES`; `None`: there is no place for one.
pub type Spots = [Option<[i32; 2]>; 4];

/// Whether `spots` can say where it goes: blocks and platforms. Grass and moss grow on what is there; torches, walls and the like have their own ways in the smart cursor.
pub fn builds(create_tile: i32) -> bool {
    use trs_world::tables::{main, tile_sets};
    let Some(t) = u32::try_from(create_tile).ok() else { return false };
    let grows = [&tile_sets::conversion::GRASS, &tile_sets::conversion::JUNGLE_GRASS, &tile_sets::conversion::MUSHROOM_GRASS, &tile_sets::conversion::MOSS].iter().any(|s| s.has(t));
    tile_sets::PLATFORMS.has(t) || main::TILE_SOLID.has(t) && !main::TILE_SOLID_TOP.has(t) && !main::TILE_FRAME_IMPORTANT.has(t) && !grows
}

/// Where the next block goes. The game's smart cursor finds none as soon as the ground or a wall is where the stick points. To the side: the first gap in the floor, for a bridge; without
/// one the lowest free tile right in front, for a wall, but not when he `walks` that way (-1, 0, 1). Down: under his feet, also after a jump. Up: at the ceiling.
pub fn spots(world: &trs_world::World, s: &Stand, walks: i32) -> Spots {
    use trs_world::tables::{main, tile_sets};
    let tile = |x: i32, y: i32| ((0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y)).then(|| world.tile(x, y));
    let open = |x: i32, y: i32| tile(x, y).is_some_and(|t| !t.active() || main::TILE_CUT.has(u32::from(t.tile_type)) || tile_sets::BREAKABLE_WHEN_PLACING.has(u32::from(t.tile_type)));
    // Something to hold on to: a block beside it, or a wall behind it.
    let holds = |x: i32, y: i32| {
        let beside = STEPS.iter().any(|d| tile(x + d[0], y + d[1]).is_some_and(|t| t.active() && main::TILE_SOLID.has(u32::from(t.tile_type))));
        beside || tile(x, y).is_some_and(|t| t.wall > 0)
    };
    let [low, high] = s.room();
    let near = |x: i32, y: i32| (low[0]..=high[0]).contains(&x) && (low[1]..=high[1]).contains(&y);
    let fits = |x: i32, y: i32| near(x, y) && open(x, y) && holds(x, y);
    // The tiles he is in.
    let first = [0, 1].map(|i| (s.position[i] / 16.0).floor() as i32);
    let last = [0, 1].map(|i| ((s.position[i] + s.size[i] - 0.01) / 16.0).floor() as i32);
    let middle = (s.middle()[0] / 16.0).floor() as i32;
    // Towards the feet.
    let (feet, head, down) = if s.upside_down { (first[1], last[1], -1) } else { (last[1], first[1], 1) };
    // As far as nothing is in the way.
    let along = |from: i32, step: i32| {
        [middle, first[0], last[0]].into_iter().find_map(|x| (0..).map(|n| from + step * n).take_while(|y| near(x, *y) && open(x, *y)).find(|y| fits(x, *y)).map(|y| [x, y]))
    };
    let side = |step: i32| {
        let edge = if step > 0 { last[0] } else { first[0] };
        let floor = (0..).map(|n| edge + step * n).take_while(|x| near(*x, feet) && open(*x, feet)).find(|x| fits(*x, feet + down)).map(|x| [x, feet + down]);
        let front = edge + step;
        let wall = || (0..).map(|n| feet - down * n).take_while(|y| near(front, *y)).find(|y| fits(front, *y)).map(|y| [front, y]);
        floor.or_else(|| if walks == step { None } else { wall() })
    };
    [along(head - down, -down), along(feet + down, down), side(-1), side(1)]
}

/// Whether the character still stands on something when it stops walking now. `speed`: pixels in a tick. It slows down by 0.2 in each (`Player.runSlowdown`), and what
/// is known of it is a few ticks old. One tile up or down counts as ground too.
pub fn footing(world: &trs_world::World, position: [f32; 2], size: [f32; 2], speed: f32, side: i32, upside_down: bool) -> bool {
    use trs_world::tables::main::{TILE_SOLID, TILE_SOLID_TOP};
    if side == 0 {
        return true;
    }
    let far = 8.0 + speed.abs() * 3.0 + speed * speed / 0.4;
    let front = if side > 0 { position[0] + size[0] } else { position[0] };
    let ends = [front, front + far * side as f32].map(|x| (x / 16.0).floor() as i32);
    let row = ((if upside_down { position[1] - 2.0 } else { position[1] + size[1] + 2.0 }) / 16.0).floor() as i32;
    let ground = |x: i32, y: i32| {
        let inside = (0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y);
        if !inside {
            return false;
        }
        let t = world.tile(x, y);
        t.nactive() && (TILE_SOLID.has(u32::from(t.tile_type)) || TILE_SOLID_TOP.has(u32::from(t.tile_type)))
    };
    (ends[0].min(ends[1])..=ends[0].max(ends[1])).all(|x| (row - 1..=row + 1).any(|y| ground(x, y)))
}

/// What is kept held, and how things stood in the last frame.
#[derive(Clone, Copy, Debug)]
struct Hold {
    keys: u32,
    down: [bool; 4],
    hands: [bool; 2],
    place: bool,
    item: i32,
    life: i32,
    at: [f32; 2],
}
impl Hold {
    /// It uses the item in the hand.
    fn uses(&self) -> bool {
        self.hands[0] || self.place || self.down.contains(&true)
    }
}

impl Stand {
    fn middle(&self) -> [f32; 2] {
        [0, 1].map(|i| self.position[i] + self.size[i] / 2.0)
    }
    /// The first and the last tile in reach (`TileReachCheckSettings.GetTileRegion`).
    fn room(&self) -> [[i32; 2]; 2] {
        let low = [0, 1].map(|i| (self.position[i] / 16.0) as i32 - self.reach[i]);
        let high = [0, 1].map(|i| ((self.position[i] + self.size[i]) / 16.0).ceil() as i32 - 1 + self.reach[i]);
        [low, high]
    }
}

/// An enemy that can be locked on to, as the game tells it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    pub npc: i32,
    pub corner: [f32; 2],
    pub size: [f32; 2],
    /// Where to aim: a little ahead of it, and higher for what falls as it flies.
    pub aim: [f32; 2],
    /// Nothing is in the way of the item in the hand.
    pub free: bool,
    /// It can be seen.
    pub lit: bool,
}

/// The target that lies best in the direction from `from` to `to` (`LockOnHelper.GetClosestTarget`).
fn best(targets: &[Target], from: [f32; 2], to: [f32; 2]) -> Option<i32> {
    let way = |at: [f32; 2]| {
        let [x, y] = [at[0] - from[0], at[1] - from[1]];
        let long = x.hypot(y).max(0.001);
        [x / long, y / long]
    };
    let to = way(to);
    let fits = |t: &Target| {
        let at = way([0, 1].map(|i| t.corner[i] + t.size[i] / 2.0));
        at[0] * to[0] + at[1] * to[1]
    };
    targets.iter().filter(|t| t.lit).max_by(|a, b| fits(a).total_cmp(&fits(b))).map(|t| t.npc)
}

#[derive(Debug, Default)]
pub struct Aim {
    /// Where the square is, in tiles from the character's. `None`: it was not used yet.
    from_him: Option<[i32; 2]>,
    /// The tile it is on now, and the point that is aimed at. `None`: the keys are not for the world.
    tile: Option<[i32; 2]>,
    point: Option<[f32; 2]>,
    /// The point without the enemy that is locked on to: there the cursor is drawn. And a key gives a direction now.
    cursor: Option<[f32; 2]>,
    pushed: bool,
    /// How far the smart cursor is pushed, in pixels.
    stick: [f32; 2],
    smart: bool,
    before: Option<Instant>,
    /// Which way the character looked.
    right: bool,
    /// The keys aim, not the mouse; and where the mouse lay since then.
    leads: bool,
    mouse: Option<[i32; 2]>,
    down: [bool; 4],
    fresh: [bool; 4],
    next: [Option<Instant>; 4],
    hands: [bool; 2],
    tapped: [bool; 2],
    until: [Option<Instant>; 2],
    /// `MODE` was pressed; the four keys use the item.
    turn: bool,
    uses: bool,
    /// `PLACE` heals now, else it is the left button; it is down for that, or was pressed.
    heals: bool,
    place: bool,
    put: bool,
    /// The keys find the place for a block themselves; and there is one.
    block: bool,
    room: bool,
    /// Whether the smart cursor was on before that, where its key switches it; and until when that key is held for it.
    was_smart: Option<bool>,
    switch: Option<Instant>,
    /// The key was pressed; until then the first list is waited for; the enemy; what the game was told.
    asks: bool,
    waits: Option<Instant>,
    lock: Option<i32>,
    locked: Option<Target>,
    told: bool,
    /// What is kept held; `HOLDS` was pressed, or a key that is kept; the game's keys in the last frame.
    hold: Option<Hold>,
    wants: bool,
    again: bool,
    keys: u32,
    /// Walking on would lead off the edge of what is built.
    edge: bool,
    /// It has begun (true) or ended, for the sound.
    said: Option<bool>,
}

impl Aim {
    /// A key goes down or up in the world. True: it is one of these.
    pub fn key(&mut self, name: &str, down: bool) -> bool {
        // One of its own keys ends it, any of the four while they use the item.
        self.again |= down && self.hold.is_some_and(|h| (h.place || h.down.contains(&true)) && (name == MODE || self.uses && MOVES.contains(&name)) || h.place && name == PLACE || (0..2).any(|n| h.hands[n] && CLICKS[n] == name));
        if let Some(n) = MOVES.iter().position(|k| *k == name) {
            self.down[n] = down;
            self.fresh[n] |= down;
        } else if name == PLACE && (!self.heals || self.place) {
            self.place = down;
            self.put |= down;
        } else if name == CLICKS[0] && !self.heals && down {
            // It heals now.
        } else if let Some(n) = CLICKS.iter().position(|k| *k == name) {
            self.hands[n] = down;
            self.tapped[n] |= down;
        } else if name == MODE {
            self.turn |= down;
        } else if name == LOCK {
            self.asks |= down;
        } else if HOLDS.contains(&name) {
            self.wants |= down;
        } else {
            return false;
        }
        true
    }
    /// Nothing is kept held any more. False: nothing was.
    pub fn stop(&mut self) -> bool {
        let was = self.hold.take().is_some();
        if was {
            self.said = Some(false);
        }
        was
    }
    /// What is kept held begins or ends in this frame, or goes on: until one of its keys is pressed, the character is hurt or taken elsewhere, or the item is used up.
    fn keep(&mut self, s: &Stand) {
        let pressed = s.keys & !std::mem::replace(&mut self.keys, s.keys);
        let (wants, again) = (std::mem::take(&mut self.wants), std::mem::take(&mut self.again));
        if let Some(h) = &mut self.hold {
            let own = h.keys | if h.keys & SIDES != 0 { SIDES } else { 0 };
            let away = (0..2).any(|i| (s.position[i] - h.at[i]).abs() > AWAY);
            let ends = wants || again || pressed & own != 0 || s.life < h.life || away || h.uses() && s.item != h.item;
            (h.life, h.at) = (s.life, s.position);
            // One walks faster than one builds.
            self.edge = h.uses() && s.pace.is_some() && !s.footing;
            if ends {
                self.stop();
            }
        } else if wants {
            let keys = KEPT.iter().fold(0, |all, k| all | s.keys & k.0);
            // The keys that only move the cursor are not kept: it stays where it is, seen from the character.
            let h = Hold { keys, down: if self.uses { self.down } else { [false; 4] }, hands: self.hands, place: self.place, item: s.item, life: s.life, at: s.position };
            if keys != 0 || h.uses() || h.hands[1] {
                (self.hold, self.edge, self.said) = (Some(h), false, Some(true));
            }
        }
    }
    /// The game's keys that are kept held, as far as they count now.
    pub fn held(&self) -> u32 {
        self.hold.map_or(0, |h| if self.edge { h.keys & !SIDES } else { h.keys })
    }
    /// The side to which the kept keys walk: -1, 0 or 1.
    pub fn held_side(&self) -> i32 {
        let on = |bit: u32| i32::from(self.hold.is_some_and(|h| h.keys & bit != 0));
        on(bits::IN_RIGHT) - on(bits::IN_LEFT)
    }
    /// It has begun (true) or ended, once.
    pub fn said(&mut self) -> Option<bool> {
        self.said.take()
    }
    /// What is kept held, for the line at the bottom of the screen.
    pub fn line(&self) -> Option<crate::keyboard_mode::Line> {
        let h = self.hold?;
        let own = [(h.uses(), "Use the item"), (h.hands[1], "Right button")];
        let names = KEPT.iter().filter(|k| h.keys & k.0 != 0).map(|k| k.1).chain(own.iter().filter(|o| o.0).map(|o| o.1));
        let mut line = crate::keyboard_mode::Line::default();
        let all = names.enumerate().map(|(n, name)| (if n == 0 { "HELD" } else { "+" }, name)).chain([("Alt", "Let go")]);
        line.iter_mut().zip(all).for_each(|(to, part)| *to = part);
        Some(line)
    }
    /// The keys and the buttons that are down or kept held.
    fn all_down(&self) -> [bool; 4] {
        [0, 1, 2, 3].map(|n| self.down[n] || self.hold.is_some_and(|h| h.down[n]))
    }
    fn all_hands(&self) -> [bool; 2] {
        [0, 1].map(|n| self.hands[n] || self.hold.is_some_and(|h| h.hands[n]))
    }
    /// No key is down.
    pub fn let_go(&mut self) {
        self.stop();
        (self.wants, self.again, self.place, self.put) = (false, false, false, false);
        (self.down, self.fresh, self.next) = ([false; 4], [false; 4], [None; 4]);
        (self.hands, self.tapped, self.until, self.turn, self.asks) = ([false; 2], [false; 2], [None; 2], false, false);
    }
    /// The enemy is let go.
    pub fn unlock(&mut self) {
        (self.lock, self.locked, self.waits) = (None, None, None);
    }
    /// One frame. `stand` is `None` while the bag or a page is open, a text is written, the character is dead, or the mode is off. True: another enemy, or none any more.
    pub fn frame(&mut self, stand: Option<Stand>, targets: &[Target], now: Instant) -> bool {
        let Some(s) = stand else {
            self.let_go();
            (self.tile, self.point, self.cursor, self.before) = (None, None, None, None);
            return false;
        };
        self.keep(&s);
        let (down, hands) = (self.all_down(), self.all_hands());
        let passed = self.before.replace(now).map_or(Duration::ZERO, |b| now.saturating_duration_since(b)).min(Duration::from_millis(200));
        let (fresh, tapped, turn, asks) = (std::mem::take(&mut self.fresh), std::mem::take(&mut self.tapped), std::mem::take(&mut self.turn), std::mem::take(&mut self.asks));
        let put = std::mem::take(&mut self.put);
        if turn || asks || put || fresh.contains(&true) || tapped.contains(&true) {
            (self.leads, self.mouse) = (true, None);
        }
        self.uses ^= turn;
        // A direction in which something is used is always that of a stick, and the game finds the tile there.
        let spots = s.spots.filter(|_| self.uses);
        let smart = (s.smart || self.uses) && spots.is_none();
        // As long as it is down it stays that, so that it does not heal when the last block is gone.
        self.heals = self.uses && s.pace.is_none() && !self.place;
        let places = self.uses && (put || self.place || self.hold.is_some_and(|h| h.place));
        let home = [if s.right { 1 } else { -1 }, 0];
        // Who turns round by walking takes the square to the other side (user). Not who is turned by his own shot, or walks away from what he shoots at.
        if s.right != std::mem::replace(&mut self.right, s.right) {
            let shoots = s.shoots && (hands[0] || tapped[0] || put || self.place || self.hold.is_some_and(|h| h.place) || self.uses);
            if s.walk[0] == home[0] && !shoots {
                self.from_him = self.from_him.map(|o| [-o[0], o[1]]);
            }
        }
        let middle = s.middle();
        let (at, [low, high]) = (middle.map(|v| (v / 16.0).floor() as i32), s.room());
        let within = |o: [i32; 2]| [0, 1].map(|i| o[i].clamp(low[i] - at[i], high[i] - at[i]));
        // Up on the screen is down in the world for who hangs upside down.
        let up = if s.upside_down { -1 } else { 1 };
        let (mut go, mut push) = ([0; 2], [0; 2]);
        for n in 0..4 {
            let step = [STEPS[n][0], STEPS[n][1] * up];
            if fresh[n] || down[n] {
                push = [push[0] + step[0], push[1] + step[1]];
            }
            if fresh[n] || down[n] && self.next[n].is_some_and(|t| now >= t) {
                self.next[n] = Some(now + if fresh[n] { FIRST } else { s.pace.unwrap_or(NEXT) });
                go = [go[0] + step[0], go[1] + step[1]];
            }
        }
        if turn {
            (self.from_him, self.stick) = (Some(home), [0.0; 2]);
        } else if self.leads {
            // From where it shows: a tool with a shorter reach may hold it nearer than it was set.
            let from = self.from_him.unwrap_or(home);
            self.from_him = Some(if smart || spots.is_some() || go == [0; 2] {
                from
            } else {
                let shown = within(from);
                within([shown[0] + go[0], shown[1] + go[1]])
            });
        }
        let shown = within(self.from_him.unwrap_or(home));
        let tile = [at[0] + shown[0], at[1] + shown[1]];
        self.tile = Some(tile);
        self.smart = smart;
        let mut point = tile.map(|v| v as f32 * 16.0 + 8.0);
        if smart {
            // The stick: to the edge of the reach at once, and back to the character when it is let go.
            if push == [0; 2] && places {
                push = home;
            }
            if push == [0; 2] {
                push = [s.walk[0], s.walk[1] * up];
            }
            self.pushed = push != [0; 2];
            let mut ahead = 0.0;
            if push != [0; 2] {
                let long = (push[0] as f32).hypot(push[1] as f32);
                self.stick = [0, 1].map(|i| push[i] as f32 / long * s.reach[i] as f32 * 16.0);
            } else {
                let by = BACK_BY.powf(passed.as_secs_f32() * 60.0);
                self.stick = self.stick.map(|v| v * by);
                ahead = home[0] as f32 * 10.0;
            }
            point = [middle[0] + self.stick[0] + ahead, middle[1] + self.stick[1]];
        } else {
            self.stick = [0.0; 2];
        }
        self.block = spots.is_some();
        if let Some(spots) = spots {
            let way = (0..4).find(|n| fresh[*n] || down[*n]).unwrap_or(if s.right { 3 } else { 2 });
            self.room = spots[way].is_some();
            if let Some(at) = spots[way] {
                self.tile = Some(at);
                point = at.map(|v| v as f32 * 16.0 + 8.0);
            }
        }
        for n in 0..2 {
            if tapped[n] || n == 0 && (put || self.uses && fresh.contains(&true)) {
                self.until[n] = Some(now + TAP);
            }
        }
        let was = self.lock;
        if asks && self.lock.is_none() && targets.is_empty() {
            // The game tells them only when it is asked.
            self.waits = Some(now + WAIT);
        } else if asks || self.waits.is_some() && !targets.is_empty() {
            // The one it already is: it is let go.
            self.lock = best(targets, middle, point).filter(|n| Some(*n) != was);
            self.waits = None;
        } else if self.waits.is_some_and(|t| now > t) {
            self.waits = None;
        }
        self.locked = targets.iter().find(|t| Some(t.npc) == self.lock).copied();
        if self.locked.is_none() {
            self.lock = None;
        }
        self.cursor = Some(point);
        self.point = Some(self.locked.filter(|t| t.free && !self.block).map_or(point, |t| t.aim));
        self.lock != was
    }
    /// The mouse in this frame: when it moves or is pressed it aims again.
    pub fn mouse(&mut self, mouse: [i32; 2], pressed: bool) {
        let was = *self.mouse.get_or_insert(mouse);
        if pressed || (0..2).any(|i| was[i].abs_diff(mouse[i]) > MOVED) {
            // Without the aim of the keys nothing is built any more.
            if self.leads && self.hold.is_some_and(|h| h.uses() || h.hands[1]) {
                self.stop();
            }
            self.leads = false;
            self.unlock();
        }
    }
    /// The game is to begin or to stop telling the enemies, once for each change.
    pub fn tells(&mut self) -> Option<bool> {
        let wants = self.lock.is_some() || self.waits.is_some();
        (std::mem::replace(&mut self.told, wants) != wants).then_some(wants)
    }
    /// The tile with the cursor, while the keys aim. With the smart cursor the game marks its own.
    pub fn tile(&self) -> Option<[i32; 2]> {
        self.tile.filter(|_| self.leads && !self.smart)
    }
    /// The enemy that is aimed at.
    pub fn locked(&self) -> Option<Target> {
        self.locked.filter(|_| self.leads && self.tile.is_some())
    }
    /// The point in the world that the keys aim at.
    pub fn point(&self) -> Option<[f32; 2]> {
        self.point.filter(|_| self.leads)
    }
    /// Where the cursor is drawn, in the world: not on the enemy that is locked on to, so that one sees which way the next one is looked for.
    pub fn cursor(&self) -> Option<[f32; 2]> {
        self.cursor.filter(|_| self.leads)
    }
    /// The smart cursor is on and no key gives a direction: its cursor fades then (`PlayerInput.PostInput`).
    pub fn rests(&self) -> bool {
        self.smart && !self.pushed && !self.uses
    }
    /// The two buttons of the mouse, as the keys have them.
    pub fn buttons(&self, now: Instant) -> [bool; 2] {
        let used = self.uses && self.all_down().contains(&true) || self.place || self.hold.is_some_and(|h| h.place);
        // No place for a block: nothing is tried.
        let none = self.block && !self.room;
        let hands = self.all_hands();
        [0, 1].map(|n| self.point().is_some() && !(n == 0 && none) && (hands[n] || n == 0 && used || self.until[n].is_some_and(|t| now < t)))
    }
    /// The four keys use the item, in the world: the smart cursor is needed, but not for blocks.
    pub fn uses(&self) -> bool {
        self.uses && !self.block && self.point().is_some()
    }
    /// `PLACE` is the left button, and healing is on another key.
    pub fn places(&self) -> bool {
        !self.heals
    }
    /// The smart cursor's own key, as it has to be held for that. `toggles`: a press switches it, and it is `on` now; it is then put back as it was.
    pub fn smart_key(&mut self, on: bool, toggles: bool, now: Instant) -> bool {
        if !toggles {
            self.was_smart = None;
            return self.uses();
        }
        if self.point.is_none() {
            self.switch = None;
            return false;
        }
        if let Some(t) = self.switch {
            // Held, then let go for as long, so that the game sees both.
            if now < t + TAP {
                return now < t;
            }
            self.switch = None;
        }
        let wanted = if self.uses() {
            self.was_smart.get_or_insert(on);
            true
        } else {
            self.was_smart.take().unwrap_or(on)
        };
        if wanted != on {
            self.switch = Some(now + TAP);
        }
        wanted != on
    }
}

/// Where the mouse would lie on the window to point at `at` in the world. `corner`: the world's point at the upper left of the view. Upside down the picture is mirrored,
/// and the game mirrors the mouse again.
pub fn mouse_on(at: [f32; 2], corner: [f32; 2], zoom: f32, height: u32, upside_down: bool) -> [i32; 2] {
    let [x, y] = [0, 1].map(|i| ((at[i] - corner[i]) * zoom) as i32);
    [x, if upside_down { height as i32 - y } else { y }]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the left side of tile 101: its middle is in tile 100, its feet stand on row 53.
    fn stand() -> Stand {
        Stand { position: [101.0 * 16.0 - 20.0, 53.0 * 16.0 - 42.0], size: [20.0, 42.0], right: true, upside_down: false, reach: REACH, walk: [0; 2], shoots: false, pace: None, smart: false, keys: 0, life: 100, item: 9, footing: true, spots: None }
    }
    fn tap(a: &mut Aim, name: &str, now: Instant) {
        assert!(a.key(name, true));
        a.frame(Some(stand()), &[], now);
        a.key(name, false);
        a.frame(Some(stand()), &[], now);
    }

    #[test]
    fn the_square_walks_and_comes_back() {
        let (mut a, t) = (Aim::default(), Instant::now());
        a.frame(Some(stand()), &[], t);
        assert_eq!(a.tile(), None, "the mouse aims until a key is used");
        tap(&mut a, "J", t);
        assert_eq!(a.tile(), Some([101, 52]), "first in front of the character");
        let mut on = stand();
        on.position[0] += 32.0;
        a.frame(Some(on), &[], t);
        assert_eq!(a.tile(), Some([103, 52]), "it goes along");
        tap(&mut a, MODE, t);
        assert_eq!(a.tile(), None);
        tap(&mut a, MODE, t);
        assert_eq!(a.tile(), Some([101, 51]), "back to moving, it is in front of him");
        assert!(!a.key("X", true));
    }

    #[test]
    fn it_follows_the_side_he_looks_to() {
        let (mut a, t) = (Aim::default(), Instant::now());
        tap(&mut a, "K", t);
        tap(&mut a, "U", t);
        assert_eq!(a.tile(), Some([102, 50]));
        let left = Stand { right: false, walk: [-1, 0], ..stand() };
        a.frame(Some(left), &[], t);
        assert_eq!(a.tile(), Some([98, 50]));
        // It may be put behind him, and stays there while he walks on.
        (0..4).for_each(|_| {
            a.key("K", true);
            a.frame(Some(left), &[], t);
        });
        assert_eq!(a.tile(), Some([102, 50]));
        // His own shot turns him: the square stays. Walking away from it, he turns back and forth, and it stays too.
        a.frame(Some(Stand { shoots: true, ..stand() }), &[], t);
        assert_eq!(a.tile(), Some([102, 50]));
        a.key(PLACE, true);
        a.frame(Some(Stand { shoots: true, ..left }), &[], t);
        assert_eq!(a.tile(), Some([102, 50]));
    }

    #[test]
    fn it_stays_in_reach() {
        let (mut a, t) = (Aim::default(), Instant::now());
        (0..30).for_each(|_| tap(&mut a, "K", t));
        (0..30).for_each(|_| tap(&mut a, "U", t));
        assert_eq!(a.tile(), Some([105, 46]));
        // One step back counts at once.
        tap(&mut a, "H", t);
        assert_eq!(a.tile(), Some([104, 46]));
        // A tool with a shorter reach holds it nearer, only as long as it is in the hand.
        a.frame(Some(Stand { reach: [3, 2], ..stand() }), &[], t);
        assert_eq!(a.tile(), Some([103, 48]));
        a.frame(Some(stand()), &[], t);
        assert_eq!(a.tile(), Some([104, 46]));
    }

    #[test]
    fn a_held_key_goes_on_as_fast_as_it_builds() {
        let run = |pace: Option<Duration>| {
            let (mut a, t) = (Aim::default(), Instant::now());
            let s = Some(Stand { pace, ..stand() });
            a.key("K", true);
            a.frame(s, &[], t);
            a.frame(s, &[], t + FIRST / 2);
            assert_eq!(a.tile(), Some([102, 51]));
            a.frame(s, &[], t + FIRST);
            a.frame(s, &[], t + FIRST + NEXT);
            a.tile()
        };
        assert_eq!(run(None), Some([104, 51]));
        assert_eq!(run(Some(NEXT * 2)), Some([103, 51]));
    }

    #[test]
    fn a_key_is_the_button_until_the_bag_opens() {
        let (mut a, t) = (Aim::default(), Instant::now());
        tap(&mut a, PLACE, t);
        assert_eq!((a.buttons(t), a.buttons(t + TAP)), ([true, false], [false; 2]), "a short press is long enough for the game");
        a.key(PLACE, true);
        a.frame(Some(stand()), &[], t);
        assert_eq!(a.buttons(t + FIRST), [true, false]);
        a.frame(None, &[], t);
        assert_eq!((a.tile(), a.buttons(t)), (None, [false; 2]));
        a.frame(Some(stand()), &[], t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST)), (Some([101, 51]), [false; 2]), "the square is there again, the key counts with its next press");
    }

    /// He walks to the right and uses the item to the right, `HOLDS` is pressed, and all is let go.
    fn bridge(t: Instant) -> (Aim, Stand) {
        let mut a = Aim::default();
        let s = Stand { pace: Some(NEXT), ..stand() };
        tap(&mut a, MODE, t);
        a.key("K", true);
        a.key(HOLDS[0], true);
        a.frame(Some(Stand { keys: bits::IN_RIGHT | bits::IN_INV, ..s }), &[], t);
        (a.key(HOLDS[0], false), a.key("K", false));
        a.frame(Some(s), &[], t + FIRST);
        (a, s)
    }

    #[test]
    fn what_is_held_stays_held() {
        let t = Instant::now();
        let later = t + FIRST;
        let (mut a, s) = bridge(t);
        assert_eq!((a.held(), a.held_side(), a.buttons(later), a.said(), a.said()), (bits::IN_RIGHT, 1, [true, false], Some(true), None));
        assert_eq!(a.line().unwrap()[..4], [("HELD", "Walk right"), ("+", "Use the item"), ("Alt", "Let go"), ("", "")]);
        // At the edge he waits for the next block, and goes on building.
        a.frame(Some(Stand { footing: false, ..s }), &[], later);
        assert_eq!((a.held(), a.buttons(later)[0]), (0, true));
        a.frame(Some(s), &[], later);
        assert_eq!(a.held(), bits::IN_RIGHT);
        // The same key ends it.
        a.key(HOLDS[0], true);
        a.frame(Some(s), &[], later);
        assert_eq!((a.held(), a.buttons(later), a.said(), a.line()), (0, [false; 2], Some(false), None));
        // Nothing is held: nothing begins.
        a.key(HOLDS[0], true);
        a.frame(Some(s), &[], later);
        assert_eq!((a.said(), a.stop()), (None, false));
    }

    #[test]
    fn what_ends_it() {
        let t = Instant::now();
        let ends = |change: &dyn Fn(&mut Aim, &mut Stand)| {
            let (mut a, mut s) = bridge(t);
            change(&mut a, &mut s);
            a.frame(Some(s), &[], t + FIRST);
            a.held() == 0
        };
        assert!(ends(&|_, s| s.life = 99), "hurt");
        assert!(ends(&|_, s| s.item = 0), "used up");
        assert!(ends(&|_, s| s.position[0] += 400.0), "taken home");
        assert!(ends(&|_, s| s.keys = bits::IN_LEFT), "another side");
        assert!(ends(&|a, _| assert!(a.key("U", true))), "another direction");
        assert!(ends(&|a, _| a.let_go()), "the window is left");
        assert!(!ends(&|_, s| (s.life, s.position[0], s.keys) = (120, s.position[0] + 3.0, bits::IN_JUMP)));
        // The bag opens, or he is dead.
        let (mut a, _) = bridge(t);
        a.frame(None, &[], t + FIRST);
        assert_eq!((a.held(), a.line()), (0, None));
    }

    #[test]
    fn the_mouse_aims_when_it_moves() {
        let (mut a, t) = (Aim::default(), Instant::now());
        a.key(PLACE, true);
        a.frame(Some(stand()), &[], t);
        a.mouse([500, 400], false);
        a.mouse([502, 401], false);
        assert!(a.tile().is_some());
        a.mouse([510, 400], false);
        assert_eq!((a.tile(), a.buttons(t)), (None, [false; 2]));
        tap(&mut a, "U", t);
        a.mouse([510, 400], false);
        assert_eq!(a.tile(), Some([101, 50]));
    }

    #[test]
    fn with_the_smart_cursor_the_keys_are_a_stick() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let smart = Stand { smart: true, ..stand() };
        let middle = smart.middle();
        a.key("K", true);
        a.frame(Some(smart), &[], t);
        assert_eq!((a.point(), a.tile()), (Some([middle[0] + 80.0, middle[1]]), None));
        a.key("K", false);
        assert!(!a.rests());
        a.frame(Some(smart), &[], t + Duration::from_millis(100));
        assert!(a.rests());
        let x = a.point().unwrap()[0] - middle[0];
        assert!(x > 10.0 && x < 50.0, "it comes back: {x}");
        // The keys of walking aim too.
        a.frame(Some(Stand { walk: [0, 1], ..smart }), &[], t);
        assert_eq!(a.point(), Some([middle[0], middle[1] + 64.0]));
    }

    #[test]
    fn the_four_keys_use_the_item_their_way() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let middle = stand().middle();
        tap(&mut a, MODE, t);
        assert_eq!((a.uses(), a.buttons(t)), (true, [false; 2]), "not before a direction is given");
        a.key("J", true);
        a.frame(Some(stand()), &[], t);
        assert_eq!((a.buttons(t + FIRST), a.point()), ([true, false], Some([middle[0], middle[1] + 64.0])));
        a.key("J", false);
        a.frame(Some(stand()), &[], t);
        assert_eq!((a.buttons(t), a.buttons(t + TAP)), ([true, false], [false; 2]));
        tap(&mut a, MODE, t + FIRST);
        tap(&mut a, "J", t + FIRST);
        assert_eq!((a.uses(), a.buttons(t + FIRST), a.tile()), (false, [false; 2], Some([101, 52])), "now they move it again");
    }

    #[test]
    fn the_smart_cursor_is_on_for_that_and_then_as_it_was() {
        // Held: as long as it is needed.
        let (mut a, t) = (Aim::default(), Instant::now());
        tap(&mut a, MODE, t);
        assert!(a.smart_key(false, false, t));
        // Switched: one press on, one press off.
        let (mut on, mut held, mut presses) = (false, false, 0);
        let mut run = |a: &mut Aim, from: u32| {
            for n in from..from + 20 {
                let key = a.smart_key(on, true, t + TAP / 4 * n);
                if key && !held {
                    (on, presses) = (!on, presses + 1);
                }
                held = key;
            }
            (on, presses)
        };
        assert_eq!(run(&mut a, 0), (true, 1));
        tap(&mut a, MODE, t);
        assert_eq!(run(&mut a, 20), (false, 2));
        assert_eq!(run(&mut a, 40), (false, 2));
    }

    /// Ground on row 53 up to column 101, where he stands (`stand`).
    fn ground() -> trs_world::World {
        let mut w = trs_world::World::new(200, 100);
        (90..=101).for_each(|x| fill(&mut w, x, 53));
        w
    }
    fn fill(w: &mut trs_world::World, x: i32, y: i32) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        t.tile_type = 1;
    }

    #[test]
    fn a_block_finds_its_place() {
        let (mut w, s) = (ground(), stand());
        // A bridge to the right, a wall to the left, nothing over him and nothing under him.
        assert_eq!(spots(&w, &s, 0), [None, None, Some([98, 52]), Some([102, 53])]);
        assert_eq!(spots(&w, &s, -1)[2], None, "he does not wall himself in while he walks");
        fill(&mut w, 98, 52);
        assert_eq!(spots(&w, &s, 0)[2], Some([98, 51]), "the wall grows");
        // After a jump one goes under him.
        let up = Stand { position: [s.position[0], s.position[1] - 40.0], ..s };
        assert_eq!(spots(&w, &up, 0)[1], Some([100, 52]));
        fill(&mut w, 100, 47);
        assert_eq!(spots(&w, &s, 0)[0], Some([100, 48]), "at the ceiling");
        assert_eq!([1, 19, 2, 4, 14, -1].map(builds), [true, true, false, false, false, false]);
    }

    #[test]
    fn it_places_where_the_cursor_is() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let later = t + FIRST;
        // Whatever is in the hand.
        assert!(a.key(PLACE, true));
        a.frame(Some(stand()), &[], t);
        assert_eq!((a.places(), a.tile(), a.buttons(later)), (true, Some([101, 51]), [true, false]));
        a.key(PLACE, false);
        let s = Stand { pace: Some(NEXT), spots: Some([None, None, None, Some([102, 53])]), ..stand() };
        a.frame(Some(s), &[], t);
        assert!(a.places() && a.key("K", true));
        a.frame(Some(s), &[], t);
        a.key("K", false);
        assert!(a.key(PLACE, true));
        a.frame(Some(s), &[], t);
        assert_eq!((a.tile(), a.buttons(later)), (Some([102, 51]), [true, false]), "not where a gap is");
        // The cursor moves on meanwhile, also when it is kept held.
        a.key(HOLDS[0], true);
        a.frame(Some(s), &[], t);
        a.key(PLACE, false);
        a.key("U", true);
        a.frame(Some(s), &[], t);
        assert_eq!((a.tile(), a.buttons(later)), (Some([102, 50]), [true, false]));
        // The other key heals now.
        a.stop();
        assert!(a.key(CLICKS[0], true));
        a.frame(Some(s), &[], later);
        assert_eq!(a.buttons(later), [false; 2]);
    }

    #[test]
    fn a_key_places_blocks_in_the_use_mode() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let s = Stand { pace: Some(NEXT), spots: Some([None, None, Some([98, 52]), Some([102, 53])]), ..stand() };
        let later = t + FIRST;
        a.key(MODE, true);
        a.frame(Some(stand()), &[], t);
        assert!(!a.places() && !a.key(PLACE, true), "it heals");
        a.frame(Some(s), &[], t);
        assert_eq!((a.places(), a.uses(), a.buttons(later)), (true, false, [false; 2]));
        // Ahead of him, or where a direction is held.
        assert!(a.key(PLACE, true));
        a.frame(Some(s), &[], t);
        assert_eq!((a.tile(), a.buttons(later)), (Some([102, 53]), [true, false]));
        a.key("H", true);
        a.frame(Some(s), &[], t);
        assert_eq!((a.tile(), a.buttons(later)), (Some([98, 52]), [true, false]));
        a.key("H", false);
        a.key("U", true);
        a.frame(Some(s), &[], t);
        assert_eq!(a.buttons(t), [false; 2], "no place there");
        a.key("U", false);
        // The last one is gone: the key that is still down does not heal.
        a.frame(Some(stand()), &[], later);
        assert!(a.places());
        a.key(PLACE, false);
        a.frame(Some(stand()), &[], later);
        assert!(!a.places());
        // It can be kept held too.
        a.frame(Some(s), &[], later);
        (a.key(PLACE, true), a.key(HOLDS[0], true));
        a.frame(Some(s), &[], later);
        a.key(PLACE, false);
        a.frame(Some(s), &[], later + FIRST);
        assert_eq!(a.buttons(later + FIRST), [true, false]);
        a.key(PLACE, true);
        a.key(PLACE, false);
        a.frame(Some(s), &[], later + FIRST);
        assert_eq!(a.buttons(later + FIRST * 2), [false; 2]);
    }

    #[test]
    fn a_key_locks_on_and_lets_go() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let [x, y] = stand().middle();
        let target = |npc: i32, dx: f32| Target { npc, corner: [x + dx - 10.0, y - 10.0], size: [20.0; 2], aim: [x + dx, y - 5.0], free: true, lit: true };
        let all = [target(3, -200.0), target(7, 300.0), Target { lit: false, ..target(9, 100.0) }];
        a.key(LOCK, true);
        a.key(LOCK, false);
        assert!(!a.frame(Some(stand()), &[], t));
        assert_eq!((a.tells(), a.tells()), (Some(true), None), "the game is asked once");
        assert!(a.frame(Some(stand()), &all, t));
        assert_eq!((a.locked().map(|l| l.npc), a.point()), (Some(7), Some([x + 300.0, y - 5.0])), "the one in front, that can be seen");
        assert_eq!(a.cursor(), Some([101.0 * 16.0 + 8.0, 51.0 * 16.0 + 8.0]), "the cursor stays where the keys put it");
        // With something in the way the square is aimed at.
        let mut hidden = all;
        hidden[1].free = false;
        a.frame(Some(stand()), &hidden, t);
        assert_eq!((a.locked().map(|l| l.npc), a.point()), (Some(7), Some([101.0 * 16.0 + 8.0, 51.0 * 16.0 + 8.0])));
        // Aimed the other way it takes the other one, then lets it go.
        for _ in 0..3 {
            a.key("H", true);
            a.frame(Some(stand()), &all, t);
        }
        a.key(LOCK, true);
        assert!(a.frame(Some(stand()), &all, t));
        assert_eq!(a.locked().map(|l| l.npc), Some(3));
        a.key(LOCK, true);
        a.frame(Some(stand()), &all, t);
        assert_eq!((a.locked(), a.tells()), (None, Some(false)));
        // One that dies is let go too.
        a.key(LOCK, true);
        a.frame(Some(stand()), &all, t);
        assert!(a.locked().is_some() && a.frame(Some(stand()), &all[1..], t));
        assert_eq!(a.locked(), None);
        // Nobody is there: it does not wait for ever.
        a.key(LOCK, true);
        a.frame(Some(stand()), &[], t);
        a.frame(Some(stand()), &[], t + WAIT * 2);
        a.tells();
        a.frame(Some(stand()), &all, t + WAIT * 2);
        assert_eq!(a.locked(), None);
    }

    #[test]
    fn upside_down_the_keys_and_the_mouse_turn() {
        let (mut a, t) = (Aim::default(), Instant::now());
        a.key("U", true);
        a.frame(Some(Stand { upside_down: true, ..stand() }), &[], t);
        assert_eq!(a.tile(), Some([101, 52]), "up on the screen");
        assert_eq!(mouse_on([116.0, 208.0], [100.0, 200.0], 2.0, 600, false), [32, 16]);
        assert_eq!(mouse_on([116.0, 208.0], [100.0, 200.0], 2.0, 600, true), [32, 584]);
    }

    #[test]
    fn the_letters_do_nothing_else_and_healing_moves() {
        assert_eq!([Keys::H, Keys::J, Keys::Z, Keys::G, Keys::X, Keys::W].map(|k| game_key(k, true, false)), [None, None, None, Some(Keys::H), Some(Keys::J), Some(Keys::W)]);
        assert_eq!([Keys::Z, Keys::G].map(|k| game_key(k, true, true)), [Some(Keys::H), None], "while blocks are placed");
        assert_eq!(game_key(Keys::H, false, false), Some(Keys::H));
    }
}
