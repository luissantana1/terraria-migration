//! The keyboard alone (plan 86), steps 8 and 9: the aim in the world, which works as with a controller (user). Four keys are its D-pad: they move a square around the
//! character, tile by tile, or use the item on the nearest tile their way. With the smart cursor on they are its stick: they give the direction, and the keys of walking do too. One key locks on to an enemy, and two
//! are the buttons of the mouse. Only the pointer and the buttons come from here: what happens and how fast are the game's rules.

use std::time::{Duration, Instant};

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::input as bits;
use trs_input::xna_gen::Keys;

/// The keys that move the square (user): up, down, left, right.
pub const MOVES: [&str; 4] = ["U", "J", "H", "K"];
const STEPS: [[i32; 2]; 4] = [[0, -1], [0, 1], [-1, 0], [1, 0]];
/// The key that changes what those four do (user): they move the cursor, or they use the item in the hand in their direction. Back to moving, the cursor is right in
/// front of the character again. From the hook it goes to moving the cursor.
pub const MODE: &str = "OemSemicolon";
/// With it those four shoot the grappling hook in their direction, two together slanting; again: they do what they did before (user).
pub const HOOK: &str = "E";
/// So long a second direction is waited for before the hook flies: two fingers are not that exact, and a second hook is refused while the first one flies.
const CHORD: Duration = Duration::from_millis(100);
/// So many pixels away the hook is aimed at.
const HOOK_FAR: f32 = 240.0;
/// The two buttons of the mouse in the world; the first only when `PLACE` heals.
pub const CLICKS: [&str; 2] = ["Z", "G"];
/// The left button of the mouse while the four keys move the cursor (user), whatever is in the hand; beside them, for it is pressed while they aim. While they use the item it only places something to build, where one of them is
/// held or else ahead, and heals otherwise. Whenever it does not heal, `CLICKS[0]` does.
pub const PLACE: &str = "L";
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
/// So long the line at the bottom says what the four keys do now, or that the smart cursor went on or off (user).
const NEWS: Duration = Duration::from_millis(2000);
/// So many pixels the mouse moves before it aims again.
const MOVED: u32 = 3;
/// What is left of the stick's way after a tick in which it was let go (`PlayerInput.GamePadInput`).
const BACK_BY: f32 = 0.81;
/// They take the character to where they are aimed, or put a block there: never at an enemy (`ItemID.Sets.NeverLocksOn`).
const NEVER_LOCKS: [i32; 3] = [496, 1326, 5335];
/// How far a hand reaches without anything (`Player.tileRangeX`, `tileRangeY`).
pub const REACH: [i32; 2] = [5, 4];

/// What a key is for the game. `ours`: the mode is on, and its letters do nothing else. What was on H and J (healing and mana) is on L (user) and X then.
/// `places`: `PLACE` is the left button now, so healing is on Z.
pub fn game_key(key: Keys, ours: bool, places: bool) -> Option<Keys> {
    match key {
        _ if !ours => Some(key),
        Keys::L if places => None,
        Keys::Z if places => Some(Keys::H),
        Keys::U | Keys::H | Keys::J | Keys::K | Keys::G | Keys::I | Keys::Z | Keys::E | Keys::OemSemicolon => None,
        Keys::L => Some(Keys::H),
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
    /// The nearest tile for the item in its hand, each way (`nearest`). `None`: the smart cursor finds it (not that of a wall), or the item shoots.
    pub near: Option<Near>,
    /// The game's key that picks the tool is down (Shift): whether there is a tile where `near` points, each way.
    pub auto: Option<[[bool; 3]; 3]>,
    /// Then, with a torch in the bag: whether one can go where `near` points (`lights`).
    pub torch: Option<[[bool; 3]; 3]>,
    /// It hangs on its hook, or is pulled by it.
    pub hooked: bool,
}
/// By the direction in the world: `[y + 1][x + 1]`, with -1, 0 or 1 for each.
pub type Near = [[[i32; 2]; 3]; 3];
/// In the order of `MOVES`; `None`: there is no place for one.
pub type Spots = [Option<[i32; 2]>; 4];

/// Whether `spots` can say where it goes: blocks and platforms. Grass and moss grow on what is there; torches, walls and the like have their own ways in the smart cursor.
pub fn builds(create_tile: i32) -> bool {
    use trs_world::tables::{main, tile_sets};
    let Some(t) = u32::try_from(create_tile).ok() else { return false };
    let grows = [&tile_sets::conversion::GRASS, &tile_sets::conversion::JUNGLE_GRASS, &tile_sets::conversion::MUSHROOM_GRASS, &tile_sets::conversion::MOSS].iter().any(|s| s.has(t));
    tile_sets::PLATFORMS.has(t) || main::TILE_SOLID.has(t) && !main::TILE_SOLID_TOP.has(t) && !main::TILE_FRAME_IMPORTANT.has(t) && !grows
}

/// A block or a platform in the hand that can take the place of another one (`Player.TileReplacementEnabled`).
#[derive(Clone, Copy, Debug)]
pub struct Swap {
    pub kind: u32,
    pub style: i32,
}
impl Swap {
    /// Whether it can take the place of `t`, with `above` over that (`Player.PlaceThing_ValidTileForReplacement`, `WorldGen.IsTileReplaceable`). What the game knows better: whether
    /// his pickaxe is strong enough, and what a tile of a mod drops.
    fn fits(&self, t: &trs_world::Tile, above: Option<&trs_world::Tile>) -> bool {
        use trs_world::tables::{main, tile_sets, tile_sets::conversion};
        let (old, new) = (u32::from(t.tile_type), self.kind);
        let block = |t: u32| tile_sets::PLATFORMS.has(t) || main::TILE_SOLID.has(t) && !main::TILE_SOLID_TOP.has(t) && !main::TILE_FRAME_IMPORTANT.has(t);
        if !t.active() || t.wall == 350 || !block(old) || !block(new) || tile_sets::DOESNT_GET_REPLACED_WITH_TILE_REPLACEMENT.has(old) || tile_sets::DOESNT_PLACE_WITH_TILE_REPLACEMENT.has(new) {
            return false;
        }
        if old == new {
            return tile_sets::PLATFORMS.has(old) && i32::from(t.frame_y) != self.style * 18;
        }
        // What grows on dirt, mud and stone gives those back: that is no change.
        let same = match new {
            0 => conversion::GRASS.has(old),
            59 => conversion::JUNGLE_GRASS.has(old) || conversion::MUSHROOM_GRASS.has(old),
            1 => conversion::MOSS.has(old),
            _ => false,
        };
        // A tree or a cactus on it; or sand on sand, which would fall.
        let kept = above.filter(|a| a.active()).is_some_and(|a| {
            let a = u32::from(a.tile_type);
            matches!(a, 80 | 488) || tile_sets::PREVENTS_TILE_REPLACE_IF_ON_TOP_OF_IT.has(a) && a != old || tile_sets::FALLING.has(a) && tile_sets::FALLING.has(old) && !tile_sets::FALLING.has(new)
        });
        !same && !kept
    }
}

/// Where the next block goes. The game's smart cursor finds none as soon as the ground or a wall is where the stick points. To the side: the first gap in the floor, for a bridge; without
/// one the lowest free tile right in front, for a wall, but not when he `walks` that way (-1, 0, 1). Down: under his feet, also after a jump. Up: at the ceiling.
/// With `swap` one that he touches and that is of another kind is changed for it (user): to the side before a wall is built on it, up and down where there is no place.
pub fn spots(world: &trs_world::World, s: &Stand, walks: i32, swap: Option<Swap>) -> Spots {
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
    let swaps = |[x, y]: [i32; 2]| near(x, y) && swap.is_some_and(|new| tile(x, y).is_some_and(|t| new.fits(t, tile(x, y - 1))));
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
        // The middle one first, as with a pickaxe.
        let mut rows: Vec<i32> = (first[1]..=last[1]).collect();
        rows.sort_by_key(|y| ((y - (s.middle()[1] / 16.0).floor() as i32).abs(), -y * down));
        let change = || rows.iter().map(|y| [front, *y]).find(|at| swaps(*at));
        floor.or_else(change).or_else(|| if walks == step { None } else { wall() })
    };
    let over = |y: i32| [middle, first[0], last[0]].map(|x| [x, y]).into_iter().find(|at| swaps(*at));
    // On a slope or half a block his feet are in its tile.
    let under = || over(feet).filter(|at| tile(at[0], at[1]).is_some_and(|t| !tile_sets::PLATFORMS.has(u32::from(t.tile_type)))).or_else(|| over(feet + down));
    [along(head - down, -down).or_else(|| over(head - down)), along(feet + down, down).or_else(under), side(-1), side(1)]
}

/// What the item in the hand looks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    Tool { pick: bool, axe: bool, hammer: bool },
    /// The game picks one of these by itself for the tile that is aimed at (`Player.SmartSelect_GetToolStrategy`): never for a wall.
    Auto { pick: bool, axe: bool, hammer: bool },
    /// It goes where nothing is yet, and holds on to something.
    Place,
    /// Where none is yet; or, with the kind of its own, where another one is that it can take the place of.
    Wall(Option<i32>),
    /// It changes a tile that is there: seeds of grass, a paintbrush.
    Touch,
    /// Whatever is right beside him.
    Other,
}
/// `None`: it shoots, and is only aimed. `swaps`: what is there may be changed for what is in the hand.
pub fn work(i: &ItemRecord, shoots: bool, swaps: bool) -> Option<Work> {
    use trs_world::tables::tile_sets::conversion::{GRASS, JUNGLE_GRASS, MOSS, MUSHROOM_GRASS};
    let grows = u32::try_from(i.create_tile).is_ok_and(|t| [&GRASS, &JUNGLE_GRASS, &MUSHROOM_GRASS, &MOSS].iter().any(|s| s.has(t)));
    Some(match i {
        _ if i.pick > 0 || i.axe > 0 || i.hammer > 0 => Work::Tool { pick: i.pick > 0, axe: i.axe > 0, hammer: i.hammer > 0 },
        _ if grows || matches!(i.type_, 1071 | 1543) => Work::Touch,
        _ if i.create_tile >= 0 => Work::Place,
        _ if i.create_wall > 0 => Work::Wall(swaps.then_some(i.create_wall)),
        _ if shoots => return None,
        _ => Work::Other,
    })
}

/// What the tools in the bag find while the game picks one of them, and how much further than a hand they reach. It takes the first of each kind.
pub fn tools<'a>(bag: impl Iterator<Item = &'a ItemRecord>) -> (Work, i32) {
    let mut first: [Option<i32>; 3] = [None; 3];
    for i in bag.take(50).filter(|i| i.stack > 0) {
        for (to, power) in first.iter_mut().zip([i.pick, i.axe, i.hammer]) {
            if power > 0 && to.is_none() {
                *to = Some(i.tile_boost);
            }
        }
    }
    let [pick, axe, hammer] = first.map(|f| f.is_some());
    (Work::Auto { pick, axe, hammer }, first.into_iter().flatten().min().unwrap_or(0))
}
/// Whether there is a tile for a tool where `near` points. A torch is none: it stays when the key is pressed again.
pub fn there(world: &trs_world::World, near: &Near) -> [[bool; 3]; 3] {
    near.map(|row| row.map(|[x, y]| (0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y) && world.tile(x, y).active() && !trs_world::tables::tile_sets::TORCHES.has(u32::from(world.tile(x, y).tile_type))))
}
/// Whether a torch can go there: on a wall behind (user), or on a block beside or under it. The game picks one for a tile where nothing is.
pub fn lights(world: &trs_world::World, near: &Near) -> [[bool; 3]; 3] {
    use trs_world::tables::main;
    let tile = |x: i32, y: i32| ((0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y)).then(|| world.tile(x, y));
    let solid = |x: i32, y: i32| tile(x, y).is_some_and(|t| t.nactive() && main::TILE_SOLID.has(u32::from(t.tile_type)) && !main::TILE_SOLID_TOP.has(u32::from(t.tile_type)));
    near.map(|row| row.map(|[x, y]| tile(x, y).is_some_and(|t| !t.active() && t.liquid == 0 && (t.wall > 0 || solid(x - 1, y) || solid(x + 1, y) || solid(x, y + 1)))))
}

/// The nearest tile for the item in the hand in each direction, without the smart cursor (user). To the side it is looked for in all the rows the character is in, the middle one
/// first, so that a tunnel becomes as high as he is; up and down in his columns.
/// Slanting it is the nearest of the slanting line and of both sides, so that two keys always find what one of them would (user). Without one it is the tile right beside him.
pub fn nearest(world: &trs_world::World, s: &Stand, work: Work) -> Near {
    use trs_world::tables::{main, tile_sets};
    let tile = |x: i32, y: i32| ((0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y)).then(|| world.tile(x, y));
    let beside = |x: i32, y: i32, f: &dyn Fn(&trs_world::Tile) -> bool| STEPS.iter().any(|d| tile(x + d[0], y + d[1]).is_some_and(|t| f(t)));
    // `within`: the character is in this tile. A pickaxe takes only what is solid there, not the table he stands at.
    let fits = |x: i32, y: i32, within: bool| {
        let Some(t) = tile(x, y) else { return false };
        let kind = u32::from(t.tile_type);
        let solid = main::TILE_SOLID.has(kind) && !main::TILE_SOLID_TOP.has(kind);
        match work {
            Work::Tool { pick, axe, hammer } | Work::Auto { pick, axe, hammer } => {
                let (wood, altar) = (main::TILE_AXE.has(kind), main::TILE_HAMMER.has(kind));
                let torch = matches!(work, Work::Auto { .. }) && tile_sets::TORCHES.has(kind);
                pick && t.active() && !wood && !altar && !torch && !main::TILE_CUT.has(kind) && (solid || !within)
                    || axe && t.active() && wood
                    || hammer && t.active() && altar
                    || hammer && matches!(work, Work::Tool { .. }) && !t.active() && t.wall > 0 && (main::WALL_HOUSE.has(u32::from(t.wall)) || beside(x, y, &|o| o.wall == 0 || main::WALL_HOUSE.has(u32::from(o.wall))))
            }
            Work::Place => {
                let open = !t.active() || main::TILE_CUT.has(kind) || tile_sets::BREAKABLE_WHEN_PLACING.has(kind);
                open && (t.wall > 0 || beside(x, y, &|o| o.active() && main::TILE_SOLID.has(u32::from(o.tile_type))))
            }
            _ if t.active() && solid && matches!(work, Work::Wall(_)) => false,
            Work::Wall(_) if t.wall == 0 => beside(x, y, &|o| o.active() || o.wall > 0),
            // `WorldGen.NearFriendlyWall`.
            Work::Wall(new) => {
                let house = |w: u16| w == 0 || main::WALL_HOUSE.has(u32::from(w));
                new.is_some_and(|n| n != i32::from(t.wall)) && t.wall != 350 && (house(t.wall) || beside(x, y, &|o| house(o.wall)))
            }
            Work::Touch => t.active() && solid,
            Work::Other => false,
        }
    };
    let [low, high] = s.room();
    // The tiles he is in.
    let first = [0, 1].map(|i| (s.position[i] / 16.0).floor() as i32);
    let last = [0, 1].map(|i| ((s.position[i] + s.size[i] - 0.01) / 16.0).floor() as i32);
    let middle = s.middle().map(|v| (v / 16.0).floor() as i32);
    // The middle one first, then those beside it, at the feet before the head.
    let lanes = |i: usize| {
        let feet = if i == 1 && s.upside_down { -1 } else { 1 };
        let mut all: Vec<i32> = (first[i]..=last[i]).collect();
        all.sort_by_key(|v| ((v - middle[i]).abs(), -v * feet));
        all
    };
    let (columns, rows) = (lanes(0), lanes(1));
    let search = |way: [i32; 2]| {
        let edge = [0, 1].map(|i| if way[i] > 0 { last[i] } else if way[i] < 0 { first[i] } else { middle[i] });
        // Where each line begins, and its direction.
        let up_down = columns.iter().map(|x| ([*x, edge[1]], [0, way[1]]));
        let aside = rows.iter().map(|y| ([edge[0], *y], [way[0], 0]));
        let starts: Vec<([i32; 2], [i32; 2])> = match way {
            [0, _] => up_down.collect(),
            [_, 0] => aside.collect(),
            _ => std::iter::once((edge, way)).chain(aside).chain(up_down).collect(),
        };
        let near = |at: [i32; 2]| (0..2).all(|i| (low[i]..=high[i]).contains(&at[i]));
        let far = (high[0] - low[0]).max(high[1] - low[1]);
        let found = (0..=far).flat_map(|n| starts.iter().map(move |(s, d)| (n, [s[0] + d[0] * n, s[1] + d[1] * n]))).find(|(n, at)| near(*at) && fits(at[0], at[1], *n == 0));
        found.map_or([edge[0] + way[0], edge[1] + way[1]], |f| f.1)
    };
    [-1, 0, 1].map(|y| [-1, 0, 1].map(|x| if [x, y] == [0, 0] { middle } else { search([x, y]) }))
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
    /// `MODE` was pressed; the four keys move the cursor, else they use the item: that is how a world begins (user).
    turn: bool,
    free: bool,
    /// `HOOK` was pressed; the four keys shoot the hook; when it flies, and where to in the world.
    hook_turn: bool,
    hooks: bool,
    shot: Option<(Instant, [i32; 2])>,
    /// So long the key for jumping, which is held, counts as let go (`lets_jump_go`).
    drops: Option<Instant>,
    /// The keys found the tile themselves (`finds`).
    own: bool,
    /// The game picks the tool, and there is nothing for one where the keys point: a new press places a torch there where one can go (user), a held key does nothing.
    idle: bool,
    /// `PLACE` heals now, else it is the left button; it is down for that, or was pressed.
    heals: bool,
    place: bool,
    put: bool,
    /// The keys find the place for a block themselves; and there is one.
    block: bool,
    room: bool,
    /// The direction in which the item is used, in the world: that of the last key as long as its short press lasts, else ahead.
    way: [i32; 2],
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
    /// The line for a change, and until when; how the smart cursor was.
    news: Option<(Instant, crate::keyboard_mode::Line)>,
    was_smart: Option<bool>,
}

impl Aim {
    /// A key goes down or up in the world. True: it is one of these.
    pub fn key(&mut self, name: &str, down: bool) -> bool {
        // One of its own keys ends it, any of the four while they use the item.
        self.again |= down && self.hold.is_some_and(|h| (h.place || h.down.contains(&true)) && (name == MODE || !self.free && !self.hooks && MOVES.contains(&name)) || h.place && name == PLACE || (0..2).any(|n| h.hands[n] && CLICKS[n] == name));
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
        } else if name == HOOK {
            self.hook_turn |= down;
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
            let h = Hold { keys, down: if !self.free && !self.hooks { self.down } else { [false; 4] }, hands: self.hands, place: self.place, item: s.item, life: s.life, at: s.position };
            if keys != 0 || h.uses() || h.hands[1] {
                (self.hold, self.edge, self.said) = (Some(h), false, Some(true));
                self.news = None;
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
    /// What changed in this frame is said for a while.
    fn tell(&mut self, s: &Stand, turned: bool, now: Instant) {
        self.news = self.news.filter(|n| now < n.0);
        let smart = self.was_smart.replace(s.smart).is_some_and(|was| was != s.smart);
        if turned {
            self.news = None;
        }
        // The hook has its own line.
        let moves = ("U H J K", if s.smart { "Point" } else { "Move the cursor" });
        let parts = match (smart, self.hooks, self.free) {
            (true, false, true) => vec![("SMART CURSOR", if s.smart { "On" } else { "Off" }), moves],
            (true, ..) => vec![("SMART CURSOR", if s.smart { "On" } else { "Off" })],
            (false, false, true) if turned => vec![("CURSOR MODE", ""), moves, (PLACE, "Click"), (";", "Use mode")],
            (false, false, false) if turned => vec![("USE MODE", ""), ("U H J K", "Use the item"), (";", "Cursor mode")],
            _ => return,
        };
        let mut line = crate::keyboard_mode::Line::default();
        line.iter_mut().zip(parts).for_each(|(to, part)| *to = part);
        self.news = Some((now + NEWS, line));
    }
    /// What just changed, or what is kept held, for the line at the bottom of the screen.
    pub fn line(&self) -> Option<crate::keyboard_mode::Line> {
        if let Some((_, line)) = self.news.filter(|_| self.tile.is_some()) {
            return Some(line);
        }
        let Some(h) = self.hold else {
            let mut line = crate::keyboard_mode::Line::default();
            line[..3].copy_from_slice(&[("HOOK", ""), ("U H J K", "Shoot"), (HOOK, "Back")]);
            return (self.hooks && self.tile.is_some()).then_some(line);
        };
        let own = [(h.uses(), "Use the item"), (h.hands[1], "Right button")];
        let names = KEPT.iter().filter(|k| h.keys & k.0 != 0).map(|k| k.1).chain(own.iter().filter(|o| o.0).map(|o| o.1));
        let mut line = crate::keyboard_mode::Line::default();
        let all = names.enumerate().map(|(n, name)| (if n == 0 { "HELD" } else { "+" }, name)).chain([("Alt", "Let go")]);
        line.iter_mut().zip(all).for_each(|(to, part)| *to = part);
        Some(line)
    }
    /// The keys and the buttons that are down or kept held.
    fn all_down(&self) -> [bool; 4] {
        [0, 1, 2, 3].map(|n| self.down[n] && !self.hooks || self.hold.is_some_and(|h| h.down[n]))
    }
    fn all_hands(&self) -> [bool; 2] {
        [0, 1].map(|n| self.hands[n] || self.hold.is_some_and(|h| h.hands[n]))
    }
    /// No key is down.
    pub fn let_go(&mut self) {
        self.stop();
        (self.wants, self.again, self.place, self.put) = (false, false, false, false);
        (self.down, self.fresh, self.next) = ([false; 4], [false; 4], [None; 4]);
        (self.hook_turn, self.shot, self.drops) = (false, None, None);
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
        // On the hook the game lets go only with a new press of the key for jumping. Who holds it already and then walks to a side wants off (user).
        let new = s.keys & !self.keys;
        if s.hooked && (s.keys | self.held()) & bits::IN_JUMP != 0 && new & bits::IN_JUMP == 0 && new & SIDES != 0 {
            self.drops = Some(now + TAP);
        }
        self.keep(&s);
        let hook_turn = std::mem::take(&mut self.hook_turn);
        self.hooks ^= hook_turn;
        self.shoot(&s, now);
        let (down, hands) = (self.all_down(), self.all_hands());
        let passed = self.before.replace(now).map_or(Duration::ZERO, |b| now.saturating_duration_since(b)).min(Duration::from_millis(200));
        let (fresh, tapped, turn, asks) = (std::mem::take(&mut self.fresh), std::mem::take(&mut self.tapped), std::mem::take(&mut self.turn), std::mem::take(&mut self.asks));
        let put = std::mem::take(&mut self.put);
        if turn || hook_turn || asks || put || fresh.contains(&true) || tapped.contains(&true) {
            (self.leads, self.mouse) = (true, None);
        }
        if turn {
            self.free = !self.free || self.hooks;
            (self.hooks, self.shot) = (false, None);
        }
        self.tell(&s, turn || hook_turn, now);
        // A direction in which something is used is that of a stick. With the smart cursor the game finds the tile there, without it the nearest one is taken (user);
        // for blocks, platforms and walls always, so that they change places too (user).
        let spots = s.spots.filter(|_| !self.free);
        let near = s.near.filter(|_| !self.free);
        self.own = spots.is_some() || near.is_some();
        let smart = s.smart && !self.own;
        let stick = smart || !self.free && spots.is_none();
        // As long as it is down it stays that, so that it does not heal when the last block is gone.
        self.heals = !self.free && s.pace.is_none() && !self.place;
        let places = !self.free && (put || self.place || self.hold.is_some_and(|h| h.place));
        let home = [if s.right { 1 } else { -1 }, 0];
        // Who turns round by walking takes the square to the other side (user). Not who is turned by his own shot, or walks away from what he shoots at.
        if s.right != std::mem::replace(&mut self.right, s.right) {
            let shoots = s.shoots && (hands[0] || tapped[0] || put || self.place || self.hold.is_some_and(|h| h.place) || !self.free);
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
            self.from_him = Some(if stick || spots.is_some() || go == [0; 2] {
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
        if push != [0; 2] {
            self.way = push;
        } else if put || self.until[0].is_none_or(|t| now >= t) {
            self.way = home;
        }
        if stick {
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
            // With two directions the one that has a place, up and down first.
            let up_down = Some(self.way[1]).filter(|y| *y != 0).and_then(|y| spots[usize::from(y * up > 0)]);
            let aside = Some(self.way[0]).filter(|x| *x != 0).and_then(|x| spots[if x > 0 { 3 } else { 2 }]);
            let spot = up_down.or(aside);
            self.room = spot.is_some();
            if let Some(at) = spot {
                self.tile = Some(at);
                point = at.map(|v| v as f32 * 16.0 + 8.0);
            }
        } else if let Some(near) = near {
            let at = near[(self.way[1].signum() + 1) as usize][(self.way[0].signum() + 1) as usize];
            self.tile = Some(at);
            point = at.map(|v| v as f32 * 16.0 + 8.0);
        }
        let auto = s.auto.filter(|_| !self.free);
        let there = |all: [[bool; 3]; 3]| all[(self.way[1].signum() + 1) as usize][(self.way[0].signum() + 1) as usize];
        let idle = auto.is_some_and(|all| !there(all));
        let torch = idle && s.torch.is_some_and(there);
        self.idle = idle;
        for n in 0..2 {
            if tapped[n] || n == 0 && (put || !self.free && (!idle || torch) && fresh.contains(&true)) {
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
        // What shoots is aimed at it also with something in the way (user): a tool has work there instead.
        let shoots = s.shoots && s.near.is_none() && !NEVER_LOCKS.contains(&s.item);
        self.point = Some(self.locked.filter(|t| (t.free || shoots) && !self.block && auto.is_none()).map_or(point, |t| t.aim));
        // The hook goes before everything.
        if let Some((_, way)) = self.shot {
            let long = (way[0] as f32).hypot(way[1] as f32).max(1.0);
            let at = [0, 1].map(|i| middle[i] + way[i] as f32 / long * HOOK_FAR);
            (self.point, self.cursor) = (Some(at), Some(at));
        }
        self.lock != was
    }
    /// The four keys as those of the hook: it flies a moment after the first of them, where all of that moment lead.
    fn shoot(&mut self, s: &Stand, now: Instant) {
        // It begins with the first frame after its time, so that a slow one does not swallow it.
        let before = self.before;
        self.shot = self.shot.map(|t| if now >= t.0 && before.is_some_and(|b| b < t.0) { (now, t.1) } else { t }).filter(|t| self.hooks && now < t.0 + TAP);
        if !self.hooks || !self.fresh.contains(&true) {
            return;
        }
        let fresh = std::mem::take(&mut self.fresh);
        let up = if s.upside_down { -1 } else { 1 };
        let mut push = [0; 2];
        for n in (0..4).filter(|n| fresh[*n] || self.down[*n]) {
            push = [push[0] + STEPS[n][0], push[1] + STEPS[n][1] * up];
        }
        let (at, was) = self.shot.filter(|t| now < t.0).unwrap_or((now + CHORD, [0; 2]));
        let way = [0, 1].map(|i| if push[i] != 0 { push[i] } else { was[i] });
        (self.leads, self.mouse) = (true, None);
        self.shot = (way != [0; 2]).then_some((at, way));
    }
    /// The hook's key is down for the game.
    pub fn hook(&self, now: Instant) -> bool {
        self.point().is_some() && self.shot.is_some_and(|t| now >= t.0 && now < t.0 + TAP)
    }
    /// The key for jumping counts as let go for a moment, though it is held: when it counts again that is a new press for the game.
    pub fn lets_jump_go(&self, now: Instant) -> bool {
        self.drops.is_some_and(|t| now < t)
    }
    /// The keys found the tile for what is in the hand: the smart cursor must not take another.
    pub fn finds(&self) -> bool {
        self.own && self.point().is_some()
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
        self.smart && !self.pushed && self.free
    }
    /// The two buttons of the mouse, as the keys have them.
    pub fn buttons(&self, now: Instant) -> [bool; 2] {
        let used = !self.free && !self.idle && self.all_down().contains(&true) || self.place || self.hold.is_some_and(|h| h.place);
        // No place for a block: nothing is tried.
        let none = self.block && !self.room || self.own && self.shot.is_some();
        let hands = self.all_hands();
        [0, 1].map(|n| self.point().is_some() && !(n == 0 && none) && (hands[n] || n == 0 && used || self.until[n].is_some_and(|t| now < t)))
    }
    /// The four keys use the item, in the world, and the smart cursor that is on finds the tile: then also for what is placed.
    pub fn uses(&self) -> bool {
        !self.free && self.smart && self.point().is_some()
    }
    /// `PLACE` is the left button, and healing is on another key.
    pub fn places(&self) -> bool {
        !self.heals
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

    /// The four keys move the cursor.
    fn free() -> Aim {
        Aim { free: true, ..Default::default() }
    }

    #[test]
    fn a_world_begins_with_using_the_item() {
        let (mut a, t) = (Aim::default(), Instant::now());
        tap(&mut a, "K", t);
        assert_eq!((a.tile(), a.buttons(t)), (Some([101, 51]), [true, false]));
        tap(&mut a, MODE, t + FIRST);
        tap(&mut a, "K", t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST)), (Some([102, 51]), [false; 2]));
    }

    /// Against the left side of tile 101: its middle is in tile 100, its feet stand on row 53.
    fn stand() -> Stand {
        Stand { position: [101.0 * 16.0 - 20.0, 53.0 * 16.0 - 42.0], size: [20.0, 42.0], right: true, upside_down: false, reach: REACH, walk: [0; 2], shoots: false, pace: None, smart: false, keys: 0, life: 100, item: 9, footing: true, spots: None, near: None, auto: None, torch: None, hooked: false }
    }
    fn tap(a: &mut Aim, name: &str, now: Instant) {
        assert!(a.key(name, true));
        a.frame(Some(stand()), &[], now);
        a.key(name, false);
        a.frame(Some(stand()), &[], now);
    }

    #[test]
    fn the_square_walks_and_comes_back() {
        let (mut a, t) = (free(), Instant::now());
        a.frame(Some(stand()), &[], t);
        assert_eq!(a.tile(), None, "the mouse aims until a key is used");
        tap(&mut a, "J", t);
        assert_eq!(a.tile(), Some([101, 52]), "first in front of the character");
        let mut on = stand();
        on.position[0] += 32.0;
        a.frame(Some(on), &[], t);
        assert_eq!(a.tile(), Some([103, 52]), "it goes along");
        tap(&mut a, MODE, t);
        tap(&mut a, MODE, t);
        assert_eq!(a.tile(), Some([101, 51]), "back to moving, it is in front of him");
        assert!(!a.key("X", true));
    }

    #[test]
    fn it_follows_the_side_he_looks_to() {
        let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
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
            let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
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
        let mut a = free();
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
        let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
        let middle = stand().middle();
        tap(&mut a, MODE, t);
        assert_eq!((a.uses(), a.buttons(t)), (false, [false; 2]), "not before a direction is given");
        a.key("J", true);
        a.frame(Some(stand()), &[], t);
        assert_eq!((a.buttons(t + FIRST), a.point()), ([true, false], Some([middle[0], middle[1] + 64.0])));
        a.key("J", false);
        a.frame(Some(stand()), &[], t);
        assert_eq!((a.buttons(t), a.buttons(t + TAP)), ([true, false], [false; 2]));
        tap(&mut a, MODE, t + FIRST);
        tap(&mut a, "J", t + FIRST);
        assert_eq!((a.uses(), a.buttons(t + FIRST), a.tile()), (false, [false; 2], Some([101, 52])), "now they move it again");
        // The smart cursor finds the tile only when it is on.
        a.key(MODE, true);
        a.frame(Some(Stand { smart: true, ..stand() }), &[], t);
        assert!(a.uses());
    }

    #[test]
    fn a_change_is_said_for_a_while() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let first = |a: &Aim| a.line().map(|l| l[0]);
        let smart = Stand { smart: true, ..stand() };
        a.frame(Some(smart), &[], t);
        assert_eq!(first(&a), None, "nothing changed yet");
        a.frame(Some(stand()), &[], t);
        assert_eq!(first(&a), Some(("SMART CURSOR", "Off")));
        tap(&mut a, MODE, t);
        assert_eq!(first(&a), Some(("CURSOR MODE", "")));
        a.frame(Some(smart), &[], t);
        assert_eq!(a.line().unwrap()[..3], [("SMART CURSOR", "On"), ("U H J K", "Point"), ("", "")]);
        a.frame(Some(smart), &[], t + NEWS);
        assert_eq!(first(&a), None, "it is over");
        a.key(MODE, true);
        a.frame(Some(smart), &[], t + NEWS);
        assert_eq!(first(&a), Some(("USE MODE", "")));
        // Not over the bag.
        a.frame(None, &[], t + NEWS);
        assert_eq!(first(&a), None);
    }

    #[test]
    fn the_four_keys_shoot_the_hook() {
        let (mut a, t) = (free(), Instant::now());
        let [x, y] = stand().middle();
        tap(&mut a, HOOK, t);
        assert_eq!((a.hook(t), a.line().map(|l| l[0].0)), (false, Some("HOOK")));
        // Two directions, one shortly after the other.
        a.key("U", true);
        a.frame(Some(stand()), &[], t);
        a.key("U", false);
        a.key("K", true);
        a.frame(Some(stand()), &[], t + CHORD / 2);
        let fly = t + CHORD;
        a.frame(Some(stand()), &[], fly);
        let [to_x, to_y] = a.point().unwrap();
        assert!((to_x - x - 169.7).abs() < 0.1 && (y - to_y - 169.7).abs() < 0.1, "slanting");
        assert_eq!((a.hook(t), a.hook(fly), a.buttons(fly)), (false, true, [false; 2]));
        // Once for each press; then the cursor is back.
        a.frame(Some(stand()), &[], fly + TAP);
        assert_eq!((a.hook(fly + TAP), a.tile(), a.point()), (false, Some([101, 51]), Some([101.0 * 16.0 + 8.0, 51.0 * 16.0 + 8.0])));
        a.key("K", false);
        // Again: they move the cursor. The other key does that too, whatever they did before.
        tap(&mut a, HOOK, fly);
        tap(&mut a, "K", fly);
        assert_eq!((a.tile(), a.line().map(|l| l[0].0)), (Some([102, 51]), Some("CURSOR MODE")));
        for name in [MODE, HOOK, MODE] {
            tap(&mut a, name, fly);
        }
        tap(&mut a, "K", fly);
        assert_eq!((a.tile(), a.buttons(fly)), (Some([102, 51]), [false; 2]));
    }

    #[test]
    fn two_keys_find_what_one_would() {
        let (mut w, s) = (ground(), stand());
        let pick = Work::Tool { pick: true, axe: false, hammer: false };
        // Up and to the right: the slanting tile first, then the wall beside him, then the ceiling; the nearest of all.
        for at in [[101, 49], [101, 51], [100, 49], [102, 51]] {
            fill(&mut w, at[0], at[1]);
        }
        for at in [[101, 49], [101, 51], [100, 49], [102, 51]] {
            assert_eq!(nearest(&w, &s, pick)[0][2], at);
            w.tile_mut(at[0], at[1]).set_active(false);
        }
        assert_eq!(nearest(&w, &s, pick)[0][2], [101, 49], "nothing: slanting beside him");
        // A block goes to the side when there is no place up there.
        let (mut a, t) = (Aim::default(), Instant::now());
        let s = Stand { pace: Some(NEXT), spots: Some([None, Some([100, 54]), None, Some([102, 53])]), ..s };
        (a.key("U", true), a.key("K", true));
        a.frame(Some(s), &[], t);
        assert_eq!((a.tile(), a.buttons(t)), (Some([102, 53]), [true, false]));
        a.key("U", false);
        a.key("J", true);
        a.frame(Some(s), &[], t);
        assert_eq!(a.tile(), Some([100, 54]));
    }

    #[test]
    fn who_holds_jump_leaves_the_hook_with_a_step() {
        let (mut a, t) = (Aim::default(), Instant::now());
        let with = |keys: u32, hooked: bool| Some(Stand { keys, hooked, ..stand() });
        let (jump, right) = (bits::IN_JUMP, bits::IN_RIGHT);
        // In the air it is only a step, and what was held as the hook caught does nothing.
        a.frame(with(jump, false), &[], t);
        a.frame(with(jump | right, false), &[], t);
        a.frame(with(jump | right, true), &[], t);
        assert!(!a.lets_jump_go(t));
        a.frame(with(jump, true), &[], t);
        a.frame(with(jump | right, true), &[], t);
        assert!(a.lets_jump_go(t) && !a.lets_jump_go(t + TAP));
        // Without the key for jumping he stays on it.
        let later = t + FIRST;
        a.frame(with(0, true), &[], later);
        a.frame(with(right, true), &[], later);
        assert!(!a.lets_jump_go(later));
    }

    #[test]
    fn the_smart_cursor_waits_where_the_keys_find_the_tile() {
        let (mut a, t) = (free(), Instant::now());
        let smart = Stand { smart: true, ..stand() };
        tap(&mut a, MODE, t);
        a.frame(Some(smart), &[], t);
        assert_eq!((a.finds(), a.uses()), (false, true));
        a.frame(Some(Stand { spots: Some([None, None, None, Some([101, 51])]), ..smart }), &[], t);
        assert_eq!((a.finds(), a.uses(), a.point()), (true, false, Some([101.0 * 16.0 + 8.0, 51.0 * 16.0 + 8.0])));
        let wall = nearest(&ground(), &smart, Work::Wall(Some(4)));
        a.frame(Some(Stand { near: Some(wall), ..smart }), &[], t);
        assert_eq!((a.finds(), a.uses()), (true, false));
    }

    #[test]
    fn the_nearest_tile_that_way() {
        let (mut w, s) = (ground(), stand());
        let pick = Work::Tool { pick: true, axe: false, hammer: false };
        let to = |w: &trs_world::World, work: Work, x: i32, y: i32| nearest(w, &s, work)[(y + 1) as usize][(x + 1) as usize];
        assert_eq!(to(&w, pick, 0, 1), [100, 53], "under his feet");
        assert_eq!(to(&w, pick, 1, 0), [101, 51], "nothing is there: right beside him, not the floor");
        // A wall of blocks: the middle one, the one at the feet, the one at the head, then the next column.
        (101..=102).for_each(|x| (50..=52).for_each(|y| fill(&mut w, x, y)));
        for at in [[101, 51], [101, 52], [101, 50], [102, 51]] {
            assert_eq!(to(&w, pick, 1, 0), at);
            w.tile_mut(at[0], at[1]).set_active(false);
        }
        // A tree is for the axe only.
        w.tile_mut(97, 51).set_active(true);
        w.tile_mut(97, 51).tile_type = 5;
        assert_eq!(to(&w, pick, -1, 0), [98, 51]);
        assert_eq!(to(&w, Work::Tool { pick: false, axe: true, hammer: false }, -1, 0), [97, 51]);
        // A torch stands on the floor.
        assert_eq!(to(&w, Work::Place, -1, 0), [99, 52]);
        // The keys take it, also for a short press, and then the cursor is ahead of him again.
        let (mut a, t) = (free(), Instant::now());
        let s = Stand { near: Some(nearest(&w, &s, pick)), ..s };
        tap(&mut a, MODE, t);
        a.key("J", true);
        a.key("J", false);
        for at in [t, t + TAP / 2] {
            a.frame(Some(s), &[], at);
            assert_eq!((a.point(), a.buttons(at)), (Some([100.0 * 16.0 + 8.0, 53.0 * 16.0 + 8.0]), [true, false]));
        }
        a.frame(Some(s), &[], t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST)), (Some([102, 52]), [false; 2]));
    }

    #[test]
    fn the_game_picks_the_tool_for_the_nearest_tile() {
        let (mut w, s) = (ground(), stand());
        let item = |pick: i32, axe: i32, tile_boost: i32| ItemRecord { type_: 1, stack: 1, pick, axe, tile_boost, ..Default::default() };
        // The first of each kind counts; the hammer is missing.
        let (work, boost) = tools([item(0, 0, 9), item(35, 0, -1), item(0, 7, 2), item(100, 0, -3)].iter());
        assert_eq!((work, boost), (Work::Auto { pick: true, axe: true, hammer: false }, -1));
        assert_eq!(tools([].iter()), (Work::Auto { pick: false, axe: false, hammer: false }, 0));
        // A block to the right, a tree to the left, and a wall in between that is for no tool.
        fill(&mut w, 103, 51);
        w.tile_mut(97, 51).set_active(true);
        w.tile_mut(97, 51).tile_type = 5;
        w.tile_mut(101, 51).wall = 4;
        let near = nearest(&w, &s, Work::Auto { pick: true, axe: true, hammer: true });
        assert_eq!((near[1][2], near[1][0], near[0][1]), ([103, 51], [97, 51], [100, 49]));
        let auto = there(&w, &near);
        assert_eq!((auto[1][2], auto[1][0], auto[0][1]), (true, true, false));
        // Also with the smart cursor on, which waits. Where nothing is the keys do nothing, but one can still place there.
        let s = Stand { near: Some(near), auto: Some(auto), smart: true, ..s };
        let (mut a, t) = (Aim::default(), Instant::now());
        a.key("H", true);
        a.frame(Some(s), &[], t);
        assert_eq!((a.finds(), a.tile(), a.buttons(t)), (true, Some([97, 51]), [true, false]));
        a.key("H", false);
        a.key("U", true);
        a.frame(Some(s), &[], t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST)), (Some([100, 49]), [false; 2]));
        a.key("U", false);
        // On a wall a torch goes there, one for each press; it is not dug out again.
        w.tile_mut(100, 49).wall = 4;
        let lit = Stand { torch: Some(lights(&w, &near)), ..s };
        a.key("U", true);
        a.frame(Some(lit), &[], t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST), a.buttons(t + FIRST + TAP)), (Some([100, 49]), [true, false], [false; 2]));
        w.tile_mut(100, 49).set_active(true);
        w.tile_mut(100, 49).tile_type = 4;
        let again = nearest(&w, &s, Work::Auto { pick: true, axe: true, hammer: true });
        assert_eq!((again[0][1], there(&w, &again)[0][1], lights(&w, &again)[0][1]), ([100, 49], false, false));
        a.frame(Some(s), &[], t + FIRST + TAP);
        let s = Stand { pace: Some(NEXT), ..s };
        a.frame(Some(s), &[], t + FIRST);
        assert!(a.key(PLACE, true));
        a.frame(Some(s), &[], t + FIRST);
        assert_eq!((a.tile(), a.buttons(t + FIRST)), (Some([100, 49]), [true, false]));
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
        assert_eq!(spots(&w, &s, 0, None), [None, None, Some([98, 52]), Some([102, 53])]);
        assert_eq!(spots(&w, &s, -1, None)[2], None, "he does not wall himself in while he walks");
        fill(&mut w, 98, 52);
        assert_eq!(spots(&w, &s, 0, None)[2], Some([98, 51]), "the wall grows");
        // After a jump one goes under him.
        let up = Stand { position: [s.position[0], s.position[1] - 40.0], ..s };
        assert_eq!(spots(&w, &up, 0, None)[1], Some([100, 52]));
        fill(&mut w, 100, 47);
        assert_eq!(spots(&w, &s, 0, None)[0], Some([100, 48]), "at the ceiling");
        assert_eq!([1, 19, 2, 4, 14, -1].map(builds), [true, true, false, false, false, false]);
    }

    #[test]
    fn a_block_takes_the_place_of_another() {
        let (mut w, s) = (ground(), stand());
        // Wood in the hand, before a wall of two stones on a floor of stone.
        let wood = Some(Swap { kind: 30, style: 0 });
        fill(&mut w, 101, 52);
        fill(&mut w, 101, 51);
        for at in [[101, 51], [101, 52]] {
            assert_eq!(spots(&w, &s, 0, wood)[3], Some(at));
            w.tile_mut(at[0], at[1]).tile_type = 30;
        }
        assert_eq!(spots(&w, &s, 0, wood)[3], Some([101, 50]), "then the wall grows");
        assert_eq!(spots(&w, &s, 0, None)[1], None, "not when it is switched off");
        assert_eq!(spots(&w, &s, 0, wood)[1], Some([100, 53]), "the floor");
        // Under a tree it stays; dirt does not take the place of grass, but a platform that of another style.
        let t = |kind: u16| {
            let mut t = *w.tile(100, 53);
            t.tile_type = kind;
            t
        };
        let fits = |kind: u32, style: i32, old: u16, above: u16| Swap { kind, style }.fits(&t(old), Some(&t(above)));
        assert_eq!([fits(30, 0, 2, 5), fits(0, 0, 2, 1), fits(30, 0, 2, 1), fits(19, 0, 19, 1), fits(19, 2, 19, 1)], [false, false, true, false, true]);
        // A wall behind him: the nearest that is not of the same kind.
        for x in 90..110 {
            (45..53).for_each(|y| w.tile_mut(x, y).wall = 4);
        }
        assert_eq!(nearest(&w, &s, Work::Wall(Some(5)))[1][0], [99, 51]);
        assert_eq!(nearest(&w, &s, Work::Wall(Some(4)))[1][0], [98, 51], "none: right beside him");
    }

    #[test]
    fn it_places_where_the_cursor_is() {
        let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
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
        let (mut a, t) = (free(), Instant::now());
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
        // Not what shoots, but for the rods that take him there.
        for (item, at) in [(39, [x + 300.0, y - 5.0]), (NEVER_LOCKS[1], [101.0 * 16.0 + 8.0, 51.0 * 16.0 + 8.0])] {
            a.frame(Some(Stand { shoots: true, item, ..stand() }), &hidden, t);
            assert_eq!(a.point(), Some(at));
        }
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
        let (mut a, t) = (free(), Instant::now());
        a.key("U", true);
        a.frame(Some(Stand { upside_down: true, ..stand() }), &[], t);
        assert_eq!(a.tile(), Some([101, 52]), "up on the screen");
        assert_eq!(mouse_on([116.0, 208.0], [100.0, 200.0], 2.0, 600, false), [32, 16]);
        assert_eq!(mouse_on([116.0, 208.0], [100.0, 200.0], 2.0, 600, true), [32, 584]);
    }

    #[test]
    fn the_letters_do_nothing_else_and_healing_moves() {
        assert_eq!([Keys::H, Keys::J, Keys::Z, Keys::E, Keys::G, Keys::L, Keys::X, Keys::O].map(|k| game_key(k, true, false)), [None, None, None, None, None, Some(Keys::H), Some(Keys::J), Some(Keys::O)]);
        assert_eq!([Keys::Z, Keys::L, Keys::G].map(|k| game_key(k, true, true)), [Some(Keys::H), None, None], "while blocks are placed");
        assert_eq!(game_key(Keys::H, false, false), Some(Keys::H));
    }
}
