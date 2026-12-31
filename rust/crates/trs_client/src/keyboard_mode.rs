//! The mode for the keyboard alone (plan 86). It is off at first, and nothing here counts then. Step 1a: the option, among the controls. Step 1b: the highlight in
//! the open bag, moved with the keys of walking, while the character stands still and the world's keys do nothing. Steps 1c to 1g: while the keys lead, the pointer of the
//! interface lies on the highlight and two keys are its buttons, so what an item says and every click go the way they go with the mouse.
//! Step 2: the highlight walks on into the window of a chest (banks have the same), its buttons too. In the world a key shows letters on all that can be used (`furniture`, `people`).

use std::time::{Duration, Instant};
use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::input as bits;
use crate::town_client::HeadIcon;
use trs_ui::crafting::GridPlace;
use trs_ui::equip::EquipSlotPos;
use trs_ui::inworld::{chest_button, chest_slot_origin, container_slot_context, CHEST_ROWS, CHEST_SCALE};

/// Its row on the Controls page (with a `:`, as the keys of mods), and under which name it is kept beside the settings of the mods.
pub const OPTION: &str = "keyboard_only:on";
pub const TITLE: &str = "Keyboard Only";
/// What stands over the open bag for a while (not translated) when what is in the hand has no place in the bag.
pub const NO_ROOM: &str = "NO ROOM";
/// The keys for the left and the right button of the mouse. On the items of the bag and of a chest the second one takes the whole stack too, and puts it down (user); with Shift it is the right button,
/// which takes one.
pub const HANDS: [&str; 2] = ["G", "O"];

/// It sends a stack to the other side (the chest and the bag; without a chest the hotbar and the rest of the bag) or presses the button.
pub const ACT: &str = "I";
/// With one of these held it marks the item as a favourite, or takes the mark away (user).
const MARKS: [&str; 2] = ["LeftAlt", "RightAlt"];
/// With one of these held it puts the item of the bag into the trash (user), as a click with Ctrl.
const TRASHES: [&str; 2] = ["LeftControl", "RightControl"];
/// With a shop open it buys one there and sells the stack in the bag; so many are bought with Shift.
const MANY: i32 = 10;
/// The shop, as the window that is open: it lies where a chest does, without options. (`player.chest` is never this.)
pub const SHOP: i32 = i32::MIN;
/// In the world: it shows a letter on all that can be used from there, and the letter uses it. In the bag it does nothing.
pub const OPEN: &str = "F";
/// Those letters, for the nearest first: the left hand, then the right.
pub const HINTS: [&str; 26] = ["F", "D", "S", "A", "G", "R", "E", "W", "Q", "T", "V", "C", "X", "Z", "B", "H", "J", "K", "L", "U", "I", "O", "P", "N", "M", "Y"];
/// From one menu to the next (user): the bag, the window that is open, the armor, the equipment, the houses, and the bag again.
pub const OTHER: &str = "Tab";
/// The hotbar and the row under it change places (user): the key beside the 1, in the world too.
pub const SWAP: &str = "OemTilde";

/// It shows the letters of the rows: a letter and a number then name a slot, whose item changes places with the one under the highlight. A number alone goes to the hotbar.
pub const CHOOSE: &str = "Space";
/// What stands over the bag meanwhile; without the letters nothing does (user).
pub const VISUAL: &str = "VISUAL";
/// The rows of the bag (the hotbar has no letter, its keys are the numbers), those of the chest that show, the coins, the ammunition.
pub const ROWS: [&str; 11] = ["", "A", "S", "D", "F", "Z", "X", "C", "V", "Q", "E"];
/// The options of the chest, in the order of `chest_button`: Loot All, Deposit All, Quick Stack, Restock, Sort Items, Rename. Alone or after `CHOOSE`.
pub const OPTIONS: [&str; 6] = ["L", "B", "K", "R", "T", "N"];
/// Without a chest: what the two buttons beside the bag do, stacking into the chests nearby and sorting. With a chest open its own options have these keys, and the second one sorts
/// the bag with Shift.
pub const BAG_KEYS: [&str; 2] = ["K", "T"];
/// What they ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Stack,
    Sort,
}
/// The line at the bottom of the screen: keys and what they do now; the empty ones at its end are none.
pub type Line = [(&'static str, &'static str); 14];
/// The right click of the bag (user): uses the item under the highlight from where it lies, puts it on or opens it, and takes one of what cannot be used. `ACT` is the other one.
pub const USE: &str = "U";
/// Opens and closes the crafting window over the bag.
pub const CRAFT: &str = "M";
/// Searches in it: the key with the slash.
pub const FIND: &str = "OemQuestion";
/// From the bag to what is worn, and back.
pub const WEAR: &str = "P";
/// The page of the houses, after `CHOOSE`; its icon shows it then.
pub const HOUSE: &str = "H";
/// The letters of the slots of what is worn and of the houses, after `CHOOSE`: all but `WEAR` and `HOUSE`, which are the tabs'.
pub const GEAR_HINTS: [&str; 24] = ["F", "D", "S", "A", "G", "R", "E", "W", "Q", "T", "V", "C", "X", "Z", "B", "J", "K", "L", "U", "I", "O", "N", "M", "Y"];
/// On the recipes, after `CHOOSE`: the letters of the recipes, for the left hand, and those of the categories over them, for the right.
pub const RECIPE_HINTS: [&str; 15] = ["F", "D", "S", "A", "G", "R", "E", "W", "Q", "T", "V", "C", "X", "Z", "B"];
pub const CATEGORY_HINTS: [&str; trs_ui::creative_item_filters::WINDOW_FILTERS.len()] = ["H", "J", "K", "L", "U", "I", "O", "P", "N", "M", "Y"];
/// On the recipes the category before and after, on what is worn its other page; elsewhere they are rows (`ROWS`).
pub const TABS: [&str; 2] = ["Q", "E"];
/// So long the letter of a row, pressed alone, waits for its number.
const WAITS: Duration = Duration::from_millis(1500);
/// The rows of the bag need `CHOOSE` before their letter (user): A, S and D walk without it.
const ONLY_CHOSEN: [&str; 4] = ["A", "S", "D", "F"];
const CHEST_ROW: usize = 5;
const COIN_ROW: usize = 9;
const AMMO_ROW: usize = 10;
/// So long a number that was used here is kept from the hotbar, which hears of it a tick later.
const MUTED: Duration = Duration::from_millis(150);

/// The bag: 5 rows of 10. After them 4 slots of coins and 4 of ammunition, each a column of small ones at its right.
const WIDE: usize = 10;
const SLOTS: usize = 50;
const COINS: usize = 50;
const AMMO: usize = 54;
const SMALL: usize = 4;
/// The slot of the trash: under the last column of the bag, or of the chest that is open.
const TRASH: usize = 58;
/// The slots of the open chest are counted from here, its buttons (`chest_button`, without the two for its name) from there.
const CHEST: usize = 100;
const BUTTONS: usize = 100_000;
/// What is worn, as the page beside the bag shows it.
const GEAR: usize = 500_000;
/// The heads on the page of the houses.
const HOUSES: usize = 600_000;
/// The slot of the tinkerer's window, and where it lies (`trs_ui::reforge_panel`).
const FORGE: usize = 700_000;
const FORGE_AT: [f32; 2] = [trs_ui::reforge_panel::PANEL_X as f32, trs_ui::reforge_panel::PANEL_Y as f32];
/// So long what was put in there is waited for.
const PUT: Duration = Duration::from_millis(500);
/// The recipes of the crafting window that is open.
const RECIPES: usize = 1_000_000;
/// The side of a cell there.
pub const CELL: f32 = trs_ui::crafting_layout::CELL as f32;
const BUTTON_COUNT: usize = chest_button::SORT + 1;
/// `Main.instance.invBottom`: where a chest's window begins; its buttons, as `chest_panel` lays them.
const CHEST_TOP: i32 = 258;
const BUTTON_AT: [f32; 2] = [506.0, 298.0];
const BUTTON_HIGH: f32 = 26.0;
/// So far the mouse has to go before it leads.
const MOVED: i32 = 3;
/// A held key: the second step, and those after it.
const FIRST: Duration = Duration::from_millis(280);
const NEXT: Duration = Duration::from_millis(75);

const WALK: [u32; 4] = [bits::IN_UP, bits::IN_DOWN, bits::IN_LEFT, bits::IN_RIGHT];

/// What the bag's layer draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlight {
    pub at: [f32; 2],
    pub side: f32,
    /// `ItemSlot.Context` and the number there of the slot it is.
    pub slot: Option<(i32, i32)>,
    /// It is a button of the chest, as wide as its text.
    pub button: Option<usize>,
    /// It is a recipe, which gets a frame.
    pub cell: bool,
    pub word: &'static str,
    /// The area without the keys, which is darker: the bag, or so many slots of the chest.
    pub darker: Option<Darker>,
    /// The letters of the rows and the numbers of the columns show.
    pub labels: Option<Labels>,
    /// So many options of the chest have their letter beside them.
    pub options: usize,
    /// The two buttons beside the bag show, and have theirs.
    pub bag_keys: bool,
    pub line: Line,
}
/// `row`: the one that was chosen (`ROWS`); a number is waited for. `chest`: so many slots of the chest show. `grid`: the highlight is on the recipes, and only they have letters; `row`
/// is then the first of two (`grid_hint`). `gear`: the same on what is worn. The tab of the equipment has its letter too, but on the recipes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Labels {
    pub row: Option<usize>,
    pub chest: usize,
    pub grid: Option<GridPlace>,
    pub gear: bool,
    /// The highlight is on the houses, whose letters are drawn with them.
    pub houses: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Darker {
    Bag,
    Chest(usize),
}

#[derive(Debug, Default)]
pub struct KeyboardMode {
    slot: usize,
    /// The window of a chest or bank that is open: which (`player.chest`), and how many slots it has. The first row that shows.
    chest: Option<(i32, usize)>,
    top: usize,
    /// Where the highlight was in the bag, and in the chest.
    in_bag: usize,
    in_chest: usize,
    /// The recipes of the crafting window, while it is open, and where the highlight was on them.
    grid: Option<GridPlace>,
    in_grid: usize,
    /// `CRAFT` and `FIND` were pressed; what is made: the number in the grid, and how often.
    craft: bool,
    find: bool,
    makes: Vec<(usize, i32)>,
    /// The slots of what is worn, as they were just drawn; where the highlight was there; `WEAR` was pressed. Which page is to show, and whether the next category or the one before.
    gear: Vec<EquipSlotPos>,
    in_gear: usize,
    wear: bool,
    /// Something is in the hand.
    hand: bool,
    /// What is under the highlight in the bag can be put on.
    wearable: bool,
    page: Option<i32>,
    tab: Option<bool>,
    /// The category whose letter was pressed.
    category: Option<usize>,
    /// `ACT` was pressed: for the next frame, and in this one.
    act: bool,
    acts: bool,
    /// `WEAR` was pressed on what is worn, and `OTHER`.
    change: bool,
    round: bool,
    /// The heads as they were just drawn, where the highlight was, whether it is to go there, and what was asked for: the NPC (-1: whether the room is good), and whether it moves out.
    houses: Vec<HeadIcon>,
    in_house: usize,
    move_in: bool,
    homes: Vec<(i32, bool)>,
    /// The tinkerer's window is open: what lies in it. Until when something that was put in is waited for. It is to be reforged.
    forge: Option<ItemRecord>,
    put: Option<Instant>,
    reforge: bool,
    /// The letters show; inside it the row that was chosen.
    choosing: Option<Option<usize>>,
    /// The letter of a row was pressed alone: nothing shows, and any other key ends that and does what it always does. Until when it waits for a number.
    direct: bool,
    until: Option<Instant>,
    /// From the letters on until the Journey menu's key (C, also a row) is up again.
    quiet: bool,
    shift: bool,
    alt: bool,
    control: bool,
    /// Slots of the bag whose item goes into the trash (`PLAYER_LOCAL_CMD_SLOT_ALT`).
    trash: Vec<[i32; 2]>,
    /// The slots whose mark as a favourite changes: context and slot (`PLAYER_LOCAL_CMD_SLOT_TOGGLE`).
    marks: Vec<[i32; 2]>,
    /// The highlight was sent to a slot since the last frame.
    jumped: bool,
    muted: Option<Instant>,
    /// What the keys ask to be clicked away from the highlight, one after the other: the options of the chest. The one of this frame.
    clicks: std::collections::VecDeque<usize>,
    at: Option<usize>,
    /// Slots of the bag whose item goes from the hotbar to the rest or back, without a chest.
    moves: Vec<usize>,
    /// Two slots whose items change places: the context and number of the one, and the other in one number (`PLAYER_LOCAL_CMD_EXCHANGE`).
    swaps: Vec<[i32; 3]>,
    /// What is bought or sold: context, slot, how many (`PLAYER_LOCAL_CMD_DEAL`).
    deals: Vec<[i32; 3]>,
    orders: Vec<Order>,
    /// `SWAP` was pressed.
    turn: bool,
    /// What is used: context and slot (`PLAYER_LOCAL_CMD_USE_SLOT`).
    uses: Vec<[i32; 2]>,
    /// The left button was down in the last frame: a click needs one without it before.
    was_down: bool,
    /// The keys of walking that were down in the last frame.
    before: u32,
    /// The one that moves the highlight, and when it does so again.
    held: Option<(u32, Instant)>,
    /// The bag is open and the keys are its own.
    open: bool,
    /// The keys were used last, not the mouse; and where the mouse lay since then.
    leads: bool,
    mouse: Option<[i32; 2]>,
    /// The two keys of `HANDS` that are down, and those that went down in this frame (a short press may be over already).
    hands: [bool; 2],
    tapped: [bool; 2],
    /// The slot where the item in the hand was taken.
    from: Option<usize>,
    no_room: Option<Instant>,
    /// `OPEN` was pressed in the world; the letters that show there; what was chosen; its key, as long as it is down.
    asked: bool,
    /// It was with Shift: they are for the icons of the effects.
    on_buffs: bool,
    hints: Vec<(&'static str, Thing)>,
    picked: Option<Thing>,
    hint_key: Option<&'static str>,
    /// The square in the world.
    pub aim: crate::keyboard_aim::Aim,
}

/// Something in the world that can be used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// Its upper left tile.
    Tile([i32; 2]),
    /// Its number, and whether it is the Elder Slime, which is freed instead of talked to.
    Npc(i32, bool),
    /// An option of who is spoken to, or of a sign: the `kind` of its `Choice`. Its place is of the interface, not of the world.
    Talk(i32),
    /// The kind of an effect, whose icon lies on the interface too: it is taken away.
    Buff(i32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub what: What,
    /// Where it lies and its size, in pixels of the world.
    pub corner: [f32; 2],
    pub size: [f32; 2],
    /// The point to click: the middle of its tile that is nearest to the player; and how far that is.
    pub at: [f32; 2],
    pub far: f32,
}

/// The size in tiles of what often stands side by side in several styles, where the frames alone do not tell one from the next.
fn known_size(kind: u16) -> Option<[i32; 2]> {
    Some(match kind {
        10 => [1, 3],
        15 | 497 => [1, 2],
        16 | 18 | 29 | 134 => [2, 1],
        21 | 55 | 85 | 97 | 139 | 425 | 441 | 467 | 468 | 573 => [2, 2],
        17 | 26 | 77 | 86 | 88 | 89 | 114 | 133 => [3, 2],
        79 => [4, 2],
        101 | 102 | 463 => [3, 4],
        104 => [2, 5],
        491 => [3, 3],
        _ => return None,
    })
}
/// The upper left tile and the size of what a tile belongs to.
fn whole(world: &trs_world::World, x: i32, y: i32) -> Option<(u16, [i32; 2], [i32; 2])> {
    let face = |x: i32, y: i32| {
        let inside = (0..world.width as i32).contains(&x) && (0..world.height as i32).contains(&y);
        inside.then(|| world.tile(x, y)).filter(|t| t.active()).map(|t| (t.tile_type, i32::from(t.frame_x), i32::from(t.frame_y)))
    };
    let (kind, fx, fy) = face(x, y)?;
    if let Some(size) = known_size(kind) {
        // Chairs and toilets have a gap between their styles.
        let fy = if matches!(kind, 15 | 497) { fy % 40 } else { fy };
        return Some((kind, [x - fx / 18 % size[0], y - fy / 18 % size[1]], size));
    }
    // Others: as far as the picture goes on from tile to tile.
    let beside = |a: Option<(u16, i32, i32)>, b: Option<(u16, i32, i32)>| a.zip(b).is_some_and(|(a, b)| a.0 == b.0 && a.2 == b.2 && b.1 - a.1 == 18);
    let under = |a: Option<(u16, i32, i32)>, b: Option<(u16, i32, i32)>| a.zip(b).is_some_and(|(a, b)| a.0 == b.0 && a.1 == b.1 && (16..=22).contains(&(b.2 - a.2)));
    let (mut corner, mut size) = ([x, y], [1, 1]);
    while x - corner[0] < 5 && beside(face(corner[0] - 1, y), face(corner[0], y)) {
        corner[0] -= 1;
    }
    while y - corner[1] < 5 && under(face(x, corner[1] - 1), face(x, corner[1])) {
        corner[1] -= 1;
    }
    while size[0] < 6 && beside(face(corner[0] + size[0] - 1, y), face(corner[0] + size[0], y)) {
        size[0] += 1;
    }
    while size[1] < 6 && under(face(x, corner[1] + size[1] - 1), face(x, corner[1] + size[1])) {
        size[1] += 1;
    }
    Some((kind, corner, size))
}
/// Does the game do something at a click on this tile? What it lights up under the pointer (`TileID.Sets.HasOutlines`: chests, doors, beds, signs, levers, stations), and three more that
/// its search names (`TileSmartInteractCandidateProvider`): Void Vault, the tattered sign and pylons.
fn usable(kind: u16) -> bool {
    matches!(kind, 491 | 573 | 597) || trs_world::tables::tile_sets::HAS_OUTLINES.has(u32::from(kind))
}

/// What of the world's furniture the player reaches (`TileReachCheckSettings.Simple` without what makes the arm longer). `position` and `size` are his, in pixels.
pub fn furniture(world: &trs_world::World, position: [f32; 2], size: [f32; 2]) -> Vec<Thing> {
    const REACH: [i32; 2] = [5, 4];
    let low = [0, 1].map(|i| (position[i] / 16.0) as i32 - REACH[i]);
    let high = [0, 1].map(|i| ((position[i] + size[i]) / 16.0).ceil() as i32 - 1 + REACH[i]);
    let middle = [0, 1].map(|i| position[i] + size[i] / 2.0);
    let mut all: Vec<Thing> = Vec::new();
    for x in low[0]..=high[0] {
        for y in low[1]..=high[1] {
            let Some((kind, corner, size)) = whole(world, x, y).filter(|w| usable(w.0)) else { continue };
            // The lower half of a dresser is for clothes.
            if kind == 88 && y != corner[1] {
                continue;
            }
            let at = [x, y].map(|v| v as f32 * 16.0 + 8.0);
            let far = (at[0] - middle[0]).hypot(at[1] - middle[1]);
            let thing = Thing { what: What::Tile(corner), corner: corner.map(|v| v as f32 * 16.0), size: size.map(|v| v as f32 * 16.0), at, far };
            match all.iter_mut().find(|t| t.what == thing.what) {
                Some(t) if far < t.far => *t = thing,
                Some(_) => {}
                None => all.push(thing),
            }
        }
    }
    all
}
/// The icons of the effects, in their order: the kinds in his slots (0: none). Which of them can be taken away the game knows.
pub fn buffs(kinds: &[i32]) -> Vec<Thing> {
    let shown = kinds.iter().filter(|k| **k > 0).enumerate();
    shown
        .map(|(n, &kind)| {
            let corner = trs_ui::inworld::buff_place(n as i32).map(|v| v as f32);
            Thing { what: What::Buff(kind), corner, size: [32.0; 2], at: corner.map(|v| v + 16.0), far: n as f32 }
        })
        .collect()
}
/// The options under what someone says, or a sign, in their order: the `kind` and the place of each.
pub fn talk(options: &[(i32, [i32; 4])]) -> Vec<Thing> {
    options
        .iter()
        .enumerate()
        .map(|(n, &(kind, [x, y, w, h]))| {
            let (corner, size) = ([x as f32, y as f32], [w as f32, h as f32]);
            Thing { what: What::Talk(kind), corner, size, at: [corner[0] + size[0] / 2.0, corner[1] + size[1] / 2.0], far: n as f32 }
        })
        .collect()
}
/// Who can be talked to there, as `Main.HoverOverNPCs` decides it. `region`: what the player reaches, in pixels (`hover_client::world_region`).
pub fn people(rows: &[trs_ui::npc_hover::NpcRowIn], region: [i32; 4], player: [f32; 2]) -> Vec<Thing> {
    rows.iter()
        .filter(|r| r.active && r.shimmer_transparency <= 0.0 && (r.town_npc || r.type_ == 685 || trs_ui::npc_hover::TOWN_LIKE.contains(&r.type_)))
        .filter(|r| !matches!(r.type_, 488 | 690) && (r.type_ != 694 || r.ai[3] != 3.0))
        .filter(|r| (0..2).all(|i| region[i] < r.position[i] as i32 + r.size[i] && (r.position[i] as i32) < region[i] + region[i + 2]))
        .map(|r| {
            let (corner, size) = ([r.position[0], r.position[1]], [r.size[0] as f32, r.size[1] as f32]);
            let at = [0, 1].map(|i| corner[i] + size[i] / 2.0);
            Thing { what: What::Npc(r.index, r.type_ == 685), corner, size, at, far: (at[0] - player[0]).hypot(at[1] - player[1]) }
        })
        .collect()
}

/// Where a slot of the bag lies and how long its sides are, in points of the interface.
pub fn place(slot: usize) -> ([f32; 2], f32) {
    let small = |x: f32, n: usize| ([x, (85.0f32 + (n * 56) as f32 * 0.6 + 20.0).trunc()], 52.0 * 0.6);
    match slot {
        ..COINS => ([slot % WIDE, slot / WIDE].map(|i| (20.0f32 + (i * 56) as f32 * 0.85).trunc()), 52.0 * 0.85),
        COINS..AMMO => small(497.0, slot - COINS),
        _ => small(534.0, slot - AMMO),
    }
}

/// The first row of the recipes that shows whole, and how many do.
pub fn grid_shown(g: &GridPlace) -> (usize, usize) {
    let first = (g.view / CELL - 0.01).ceil().max(0.0) as usize;
    let end = ((g.view + g.list[1] - g.list[0]) / CELL + 0.01) as usize;
    (first, g.count.div_ceil(g.wide.max(1)).min(end).saturating_sub(first))
}
/// The first recipe that shows, and how many do.
pub fn grid_cells(g: &GridPlace) -> (usize, usize) {
    let (first, rows) = grid_shown(g);
    let from = first * g.wide.max(1);
    (from, g.count.saturating_sub(from).min(rows * g.wide.max(1)).min(RECIPE_HINTS.len() * RECIPE_HINTS.len()))
}
/// `Item.CanBeEquipped`, or a dye; more than one of a kind is not put on (`quality::use_from`).
pub fn wearable(i: &ItemRecord) -> bool {
    use terraria_rs::item::native_lookups::{light_pet, proj_hook, vanity_pet};
    i.type_ > 0
        && i.stack == 1
        && (i.head_slot >= 0 || i.body_slot >= 0 || i.leg_slot >= 0 || i.accessory != 0 || i.dye > 0 || i.mount_type >= 0 || i.shoot > 0 && proj_hook(i.shoot) || i.buff_type > 0 && (vanity_pet(i.buff_type) || light_pet(i.buff_type)))
}
/// The letters of the place `n` of `count` that show, as places among the `all` letters there are (`RECIPE_HINTS`, `GEAR_HINTS`): one as far as they go, the last ones two. No single letter
/// begins another's.
pub fn grid_hint(n: usize, count: usize, all: usize) -> (usize, Option<usize>) {
    let single = all - count.saturating_sub(all).div_ceil(all - 1).min(all);
    match n.checked_sub(single) {
        Some(m) if count > all => (single + m / all, Some(m % all)),
        _ => (n, None),
    }
}

impl KeyboardMode {
    /// One frame. `open`: the bag is open and the keys are its own. `controls`: the words of the keys, before `for_a_window`. The slot with the highlight, and whether it moved.
    pub fn frame(&mut self, open: bool, controls: u32, now: Instant) -> (Option<usize>, bool) {
        let down = controls & WALK.iter().fold(0, |a, b| a | b);
        let fresh = down & !std::mem::replace(&mut self.before, down);
        if !open {
            // Who walks as he opens it does not move the highlight with the same press.
            self.held = None;
            (self.open, self.hands, self.tapped, self.act, self.change) = (false, [false; 2], [false; 2], false, false);
            (self.round, self.move_in, self.put, self.reforge) = (false, false, None, false);
            self.homes.clear();
            (self.choosing, self.quiet, self.jumped) = (None, false, false);
            self.clicks.clear();
            self.moves.clear();
            self.swaps.clear();
            self.deals.clear();
            self.marks.clear();
            self.trash.clear();
            self.orders.clear();
            self.uses.clear();
            self.makes.clear();
            (self.craft, self.find, self.wear, self.page, self.tab, self.category) = (false, false, false, None, None, None);
            return (None, false);
        }
        if self.direct && self.until.is_some_and(|t| now > t) {
            self.choosing = None;
        }
        self.quiet = self.choosing.is_some() || self.quiet && controls & bits::IN_CREATIVE_MENU != 0;
        if !std::mem::replace(&mut self.open, true) {
            self.lead();
            if (GEAR..RECIPES).contains(&self.slot) {
                self.slot = self.in_bag;
            }
        }
        let from = self.slot;
        if std::mem::take(&mut self.change) {
            self.other_side();
        }
        if std::mem::take(&mut self.round) {
            self.next_menu();
        }
        let jumped = std::mem::take(&mut self.jumped);
        if self.shows() {
            // The keys of walking are letters now.
            self.held = None;
        } else if let Some(&key) = WALK.iter().find(|k| fresh & **k != 0) {
            self.lead();
            // A new press rolls over at the edge; a key that is held stops there.
            let was = self.slot;
            self.step(key);
            if self.slot == was {
                self.roll(key);
            }
            self.held = Some((key, now + FIRST));
        } else if let Some((key, at)) = self.held {
            if down & key == 0 {
                self.held = None;
            } else if now >= at {
                self.step(key);
                self.held = Some((key, now + NEXT));
            }
        }
        (Some(self.slot), jumped || self.slot != from)
    }
    fn lead(&mut self) {
        (self.leads, self.mouse) = (true, None);
    }
    /// A key, by its name. `writing`: it is a letter of a text.
    pub fn key(&mut self, name: &str, pressed: bool, repeat: bool, writing: bool) {
        if matches!(name, "LeftShift" | "RightShift") {
            self.shift = pressed;
        }
        if MARKS.contains(&name) {
            self.alt = pressed;
        }
        if TRASHES.contains(&name) {
            self.control = pressed;
        }
        if !pressed && self.hint_key == Some(name) {
            self.hint_key = None;
        }
        if name == SWAP {
            if pressed && !repeat && !writing {
                (self.turn, self.choosing) = (true, None);
                self.hints.clear();
                if self.open {
                    self.lead();
                }
            }
            return;
        }
        if pressed && !repeat && !writing && !self.open && self.hint(name) {
            return;
        }
        if !self.open && !repeat && self.aim.key(name, pressed && !writing) {
            return;
        }
        if let Some(n) = TABS.iter().position(|t| *t == name).filter(|_| self.open && pressed && !repeat && !writing && (self.worn() || self.slot >= RECIPES) && !self.shows()) {
            self.lead();
            if self.worn() {
                self.other_page();
            } else {
                self.tab = Some(n == 1);
                self.go_to(RECIPES);
            }
            (self.choosing, self.jumped) = (None, true);
            return;
        }
        if writing {
            self.choosing = None;
        } else if self.open && pressed && !repeat && self.choose(name) {
            self.lead();
            return;
        }
        // A head: that one moves into the room where the player stands, or out of the own one. Never the click of the mouse, which would take the head along.
        if self.at_home() && !writing && (HANDS.contains(&name) || name == ACT && !self.alt && !self.control) {
            if let Some(h) = self.houses.get(self.slot - HOUSES).filter(|h| self.open && pressed && !repeat && (name != HANDS[1] || h.slot >= 0)) {
                self.homes.push((h.slot, name == HANDS[1]));
                self.lead();
            }
            return;
        }
        if self.open && pressed && !repeat && !writing && (name == ACT || name == OTHER) {
            self.lead();
            if self.slot == FORGE && name == ACT {
                // It costs money: once for each press, and nothing else.
                self.reforge |= !self.alt && !self.control;
                return;
            }
            if name == ACT && (self.alt || self.control) {
                // Never the other job of the key. In a chest there are no favourites; into the trash goes only what is in the bag, and nothing while a shop is open, where it is sold.
                if self.slot < BUTTONS {
                    let (context, slot) = self.context(self.slot);
                    if self.alt {
                        self.marks.extend(matches!(context, 0..=2 | 32).then_some([context, slot]));
                    } else if self.slot < TRASH && !self.in_shop() {
                        self.trash.push([context, slot]);
                    }
                }
                return;
            }
            (self.act, self.round) = (self.act | (name == ACT), self.round | (name == OTHER));
            if self.slot >= RECIPES {
                if name == ACT {
                    self.makes.push((self.slot - RECIPES, if self.shift { MANY } else { 1 }));
                }
            } else if name == ACT && self.forge.is_some() && self.slot < SLOTS {
                // Into the tinkerer's window, by a click with Shift too.
                self.put = Some(Instant::now() + PUT);
            } else if self.slot == TRASH || self.slot >= GEAR {
                // What lies there is taken back, or off, by a click with Shift (`buttons`).
            } else if name == ACT && self.in_shop() {
                let (context, slot) = self.context(self.slot);
                self.deals.push([context, slot, if self.shift { MANY } else { 1 }]);
            } else if name == ACT && self.chest.is_none() {
                self.moves.push(self.slot);
            }
            return;
        }
        if self.open && pressed && !repeat && !writing && (name == CRAFT || name == FIND && self.grid.is_some()) {
            self.lead();
            if name == CRAFT {
                self.craft = true;
            } else {
                // What is found begins there.
                self.find = true;
                self.go_to(RECIPES);
            }
            return;
        }
        if name == WEAR && self.open && pressed && !repeat && !writing {
            self.lead();
            if self.worn() {
                self.change = true;
            } else {
                // The page of the houses or the camera shows none of it.
                self.wear = true;
                self.page = self.gear.is_empty().then_some(0);
            }
            return;
        }
        if name == USE && self.open && pressed && !repeat && !writing {
            self.lead();
            if self.slot < TRASH || (CHEST..BUTTONS).contains(&self.slot) && !self.in_shop() {
                self.uses.push(self.context(self.slot).into());
            }
            // It puts on, so it takes off too.
            self.act |= self.worn() || self.slot == FORGE;
            return;
        }
        // On what is worn the first of the hands takes it off into the bag, as `ACT` does; with an item in the hand it puts that on (user).
        // In the bag it puts on what can be worn, so that one key does both; with Shift it takes it into the hand.
        if name == HANDS[0] && self.open && pressed && !repeat && !writing && !self.hand {
            if self.worn() || self.slot == FORGE {
                self.lead();
                self.act = true;
                return;
            } else if self.wearable && self.slot < SLOTS && !self.shift {
                self.lead();
                self.uses.push(self.context(self.slot).into());
                return;
            }
        }
        let Some(mut n) = HANDS.iter().position(|h| *h == name).filter(|_| self.open && !repeat) else { return };
        if n == 1 && !pressed {
            // Whichever button it was: Shift may have changed since.
            self.hands = [false; 2];
        } else if n == 1 && !self.shift && self.slot < BUTTONS && !(self.slot >= CHEST && self.in_shop()) {
            n = 0;
        }
        self.hands[n] = pressed && !writing;
        if self.hands[n] {
            self.tapped[n] = true;
            self.lead();
        }
    }
    /// Nothing changes places with it: an option, the trash, a slot of the shop.
    fn fixed(&self, slot: usize) -> bool {
        slot >= BUTTONS || slot == TRASH || slot >= CHEST && self.in_shop()
    }
    /// The keys that name a slot: a number for the hotbar, or `CHOOSE`, a letter and a number, without `CHOOSE` too for the rows that are not in `ONLY_CHOSEN`. A number
    /// alone moves the highlight there; with Shift, or after `CHOOSE` or a letter, it stays and what is under it changes places with what is there (user). Where nothing can (`fixed`) it goes there too. And the keys of the chest's options. While the letters show, every key is theirs. True: the key
    /// counts for nothing else.
    fn choose(&mut self, name: &str) -> bool {
        // The numbers over the letters are called D1 to D9 and D0; 0 is the last of the row.
        let number = name.strip_prefix('D').and_then(|n| n.parse::<usize>().ok()).map(|n| (n + WIDE - 1) % WIDE);
        if let Some(n) = number {
            self.muted = Some(Instant::now() + MUTED);
            self.until = Some(Instant::now() + WAITS);
            // Without a row it is the hotbar.
            let row = self.choosing.flatten().filter(|_| self.slot < GEAR || self.slot == FORGE).unwrap_or(0);
            if let Some(slot) = self.slot_at(row, n) {
                if self.choosing.is_none() && !self.shift || self.fixed(self.slot) || self.fixed(slot) {
                    self.go_to(slot);
                } else if self.slot != slot {
                    let ((context, here), (other, there)) = (self.context(self.slot), self.context(slot));
                    self.swaps.push([context, here, other << 16 | there]);
                }
                self.choosing = None;
            }
            return true;
        }
        // The tab of the equipment (pets, mounts, the hook): there, and from there back to the armor (user).
        if name == WEAR && self.shows() && self.slot < RECIPES {
            if self.worn() {
                self.other_page();
            } else {
                (self.wear, self.page, self.in_gear) = (true, Some(2), GEAR);
            }
            self.choosing = None;
            return true;
        }
        if name == HOUSE && self.shows() && self.slot < RECIPES {
            if !self.at_home() {
                (self.move_in, self.page) = (true, Some(1));
            }
            self.choosing = None;
            return true;
        }
        // On the recipes and on what is worn each that shows has its letters, and they send the highlight there (user).
        if let Some((names, from, count)) = self.lettered().filter(|_| self.shows()) {
            if matches!(name, "Escape" | "Mouse1" | "Mouse2") {
                return false;
            }
            // A category: its recipes, from the first on.
            if let Some(n) = CATEGORY_HINTS.iter().position(|h| *h == name).filter(|_| self.slot >= RECIPES && self.choosing == Some(None)) {
                self.category = Some(n);
                self.go_to(RECIPES);
                self.choosing = None;
                return true;
            }
            let Some(key) = names.iter().position(|h| *h == name) else { return true };
            let all = names.len();
            let chosen = self.choosing.flatten();
            let typed = chosen.map_or((key, None), |first| (first, Some(key)));
            if let Some(n) = (0..count).find(|n| grid_hint(*n, count, all) == typed) {
                self.go_to(from + n);
                self.choosing = None;
            } else if chosen.is_none() && (0..count).any(|n| grid_hint(n, count, all).0 == key) {
                self.choosing = Some(Some(key));
            }
            return true;
        }
        let order = match self.chest {
            None if name == BAG_KEYS[0] => Some(Order::Stack),
            None if name == BAG_KEYS[1] => Some(Order::Sort),
            Some(_) if name == BAG_KEYS[1] && self.shift && !self.in_shop() => Some(Order::Sort),
            _ => None,
        };
        if let Some(order) = order {
            self.orders.push(order);
            self.choosing = None;
            return true;
        }
        if let Some(n) = OPTIONS.iter().position(|o| *o == name).filter(|n| *n < self.options()) {
            self.clicks.push_back(BUTTONS + n);
            self.choosing = None;
            return true;
        }
        let alone = self.choosing.is_none() || self.direct;
        if name == CHOOSE && alone {
            (self.choosing, self.direct) = (Some(None), false);
            return true;
        }
        if matches!(name, "Escape" | "Mouse1" | "Mouse2") {
            return false;
        }
        if let Some(row) = ROWS.iter().position(|r| *r == name).filter(|r| self.slot_at(*r, 0).is_some() && !(alone && ONLY_CHOSEN.contains(&name))) {
            (self.choosing, self.direct) = (Some(Some(row)), alone);
            self.until = Some(Instant::now() + WAITS);
            return true;
        }
        if alone && !matches!(name, "LeftShift" | "RightShift") {
            self.choosing = None;
        }
        self.choosing.is_some()
    }
    /// The other page of what is worn: the armor, or the equipment.
    fn other_page(&mut self) {
        self.page = Some(if self.armor() { 2 } else { 0 });
        self.go_to(GEAR);
    }
    /// Where each place has its own letters: these, the first place that shows, and how many do.
    fn lettered(&self) -> Option<(&'static [&'static str], usize, usize)> {
        const ALL: &[&str] = &RECIPE_HINTS;
        const GEAR_ALL: &[&str] = &GEAR_HINTS;
        if self.worn() {
            return Some((GEAR_ALL, GEAR, self.gear.len()));
        }
        if self.at_home() {
            return Some((GEAR_ALL, HOUSES, self.houses.len()));
        }
        let (from, count) = grid_cells(self.grid.as_ref().filter(|_| self.slot >= RECIPES)?);
        Some((ALL, RECIPES + from, count))
    }
    fn in_shop(&self) -> bool {
        self.chest.is_some_and(|c| c.0 == SHOP)
    }
    /// So many options the window has; a bank has no name to change, a shop has none.
    fn options(&self) -> usize {
        self.chest.map_or(0, |c| if c.0 == SHOP { 0 } else if c.0 < 0 { BUTTON_COUNT } else { OPTIONS.len() })
    }
    /// The slot in a row (`ROWS`) and a column, when there is one.
    fn slot_at(&self, row: usize, column: usize) -> Option<usize> {
        match row {
            ..CHEST_ROW => Some(row * WIDE + column),
            CHEST_ROW..COIN_ROW => {
                let n = (self.top + row - CHEST_ROW) * WIDE + column;
                self.chest.filter(|c| n < c.1).map(|_| CHEST + n)
            }
            COIN_ROW => Some(COINS + column).filter(|_| column < SMALL),
            AMMO_ROW => Some(AMMO + column).filter(|_| column < SMALL),
            _ => None,
        }
    }
    /// The highlight goes to a slot; the side it leaves keeps its place, as with `OTHER`.
    fn go_to(&mut self, slot: usize) {
        if self.slot >= RECIPES {
            self.in_grid = self.slot;
        } else if self.worn() {
            self.in_gear = self.slot;
        } else if self.at_home() {
            self.in_house = self.slot;
        } else if self.slot == FORGE {
            // It is one slot.
        } else if self.slot >= CHEST {
            self.in_chest = self.slot;
        } else {
            self.in_bag = self.slot;
        }
        self.jumped |= self.slot != slot;
        self.slot = slot;
    }
    /// A key in the world. True: it counts for nothing else here.
    fn hint(&mut self, name: &str) -> bool {
        if self.hints.is_empty() {
            if name == OPEN {
                (self.asked, self.on_buffs) = (true, self.shift);
            }
            return name == OPEN;
        }
        // Escape is taken by `no_choice`.
        if matches!(name, "Escape" | "Mouse1" | "Mouse2" | "LeftShift" | "RightShift") {
            return false;
        }
        let chosen = self.hints.iter().find(|h| h.0 == name).copied();
        self.hints.clear();
        if let Some((key, thing)) = chosen {
            (self.picked, self.hint_key) = (Some(thing), Some(key));
        }
        // Any other key ends it and does what it always does.
        chosen.is_some()
    }
    /// The letters in the world are asked for or show: `things` needs to know what is there.
    pub fn asks(&self) -> bool {
        self.asked || !self.hints.is_empty()
    }
    /// They are for the icons of the effects, not for the world: `buffs`.
    pub fn on_buffs(&self) -> bool {
        self.on_buffs
    }
    /// What can be used now, once a frame. `None`: a window is open, or the mode is off.
    pub fn things(&mut self, now: Option<Vec<Thing>>) {
        let asked = std::mem::take(&mut self.asked);
        let Some(mut now) = now else {
            self.hints.clear();
            return;
        };
        if asked {
            now.sort_by(|a, b| a.far.total_cmp(&b.far));
            self.hints = HINTS.into_iter().zip(now).collect();
        } else {
            self.hints = std::mem::take(&mut self.hints).into_iter().filter_map(|(key, old)| now.iter().find(|t| t.what == old.what).map(|t| (key, *t))).collect();
        }
    }
    pub fn hints(&self) -> &[(&'static str, Thing)] {
        &self.hints
    }
    /// What was chosen, once.
    pub fn picked(&mut self) -> Option<Thing> {
        self.picked.take()
    }
    /// The keys are letters for the world: they do nothing else, also the chosen one as long as it is down.
    pub fn picks(&self) -> bool {
        !self.hints.is_empty() || self.hint_key.is_some()
    }
    /// Escape while the letters show, in the bag or in the world: they go, and nothing else happens.
    pub fn no_choice(&mut self) -> bool {
        let shown = self.shows() || !self.hints.is_empty();
        self.hints.clear();
        self.choosing = None;
        shown
    }
    /// The letters show: only `CHOOSE` brings them.
    fn shows(&self) -> bool {
        self.choosing.is_some() && !self.direct
    }
    /// A row or a slot is being chosen: no other key counts.
    pub fn choosing(&self) -> bool {
        self.choosing.is_some()
    }
    /// The Journey menu's key is not for the menu.
    pub fn quiet(&self) -> bool {
        self.quiet
    }
    /// A number was just used here: the hotbar does not get it.
    pub fn takes_numbers(&self) -> bool {
        self.muted.is_some_and(|t| Instant::now() < t)
    }
    /// The window is no longer the one with the keys: none is down.
    pub fn let_go(&mut self) {
        self.aim.let_go();
        (self.hands, self.shift, self.alt, self.control, self.hint_key) = ([false; 2], false, false, false, None);
    }
    /// The slots whose item goes to the other side of the bag, for the game; coins and ammunition stay.
    pub fn moves(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.moves).into_iter().filter(|s| *s < COINS).map(|s| s as i32).collect()
    }
    /// The slots that change places, for the game.
    pub fn swaps(&mut self) -> Vec<[i32; 3]> {
        std::mem::take(&mut self.swaps)
    }
    /// The slots whose mark as a favourite changes, for the game.
    pub fn marks(&mut self) -> Vec<[i32; 2]> {
        std::mem::take(&mut self.marks)
    }
    /// The rows are to change places. `on`: the mode is on, and nothing but the world or the bag has the keys.
    pub fn turns(&mut self, on: bool) -> bool {
        std::mem::take(&mut self.turn) && on
    }
    /// What is used from where it lies, for the game.
    pub fn uses(&mut self) -> Vec<[i32; 2]> {
        std::mem::take(&mut self.uses)
    }
    /// What the keys of the bag's two buttons ask for, for the game.
    pub fn orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }
    /// The slots whose item goes into the trash, for the game.
    pub fn trash(&mut self) -> Vec<[i32; 2]> {
        std::mem::take(&mut self.trash)
    }
    /// What is bought and sold, for the game.
    pub fn deals(&mut self) -> Vec<[i32; 3]> {
        std::mem::take(&mut self.deals)
    }
    /// The two buttons of this frame, as the keys have them.
    pub fn buttons(&mut self) -> [bool; 2] {
        let mut tapped = std::mem::take(&mut self.tapped);
        // Without a chest `ACT` is no click (`moves`), for the same click could throw the item away; nor in a shop (`deals`). In the trash it always is one.
        let act = std::mem::take(&mut self.act) && (self.slot == TRASH || (GEAR..RECIPES).contains(&self.slot) || self.forge.is_some() && self.slot < SLOTS || self.chest.is_some() && !self.in_shop());
        let free = !self.was_down && !act && self.hands == [false; 2] && tapped == [false; 2];
        self.at = if free { self.clicks.pop_front() } else { None };
        tapped[0] |= act || self.at.is_some();
        self.acts = self.at.or(act.then_some(self.slot)).is_some_and(|s| s < BUTTONS || (GEAR..RECIPES).contains(&s));
        let down = [0, 1].map(|n| self.hands[n] || tapped[n]);
        self.was_down = down[0];
        down
    }
    /// The click of this frame sends the stack to the other side (as with Shift).
    pub fn acts(&self) -> bool {
        self.leads() && self.acts
    }
    /// The window of a chest as it was just drawn: which one, how many slots, the first row that shows. When it opens the highlight goes there, when it closes back into the bag. A shop leaves it in the bag (user).
    pub fn window(&mut self, chest: Option<(i32, usize)>, top: i32) {
        self.top = top.max(0) as usize;
        if self.chest.map(|c| c.0) != chest.map(|c| c.0) {
            self.from = self.from.filter(|s| *s < CHEST);
            self.clicks.clear();
            if self.slot < CHEST {
                self.in_bag = self.slot;
            }
            self.in_chest = CHEST;
            self.slot = if chest.is_some_and(|c| c.0 != SHOP) { CHEST } else { self.in_bag };
        }
        self.chest = chest;
        if let Some((_, slots)) = chest.filter(|_| (CHEST..BUTTONS).contains(&self.slot)) {
            self.slot = self.slot.min(CHEST + slots.max(1) - 1);
        }
    }
    /// The crafting window as it was just drawn, after `window`, for a chest does not show with it. When it opens the highlight goes to its recipe `chosen`, when it closes back into the bag.
    pub fn recipes(&mut self, grid: Option<GridPlace>, chosen: Option<usize>) {
        match grid {
            Some(g) => {
                if self.grid.is_none() {
                    if self.slot < CHEST {
                        self.in_bag = self.slot;
                    }
                    self.slot = RECIPES + chosen.unwrap_or(0);
                    self.choosing = None;
                }
                if self.slot >= RECIPES {
                    self.slot = self.slot.min(RECIPES + g.count.saturating_sub(1));
                }
            }
            None if self.slot >= RECIPES => (self.slot, self.choosing) = (self.in_bag, None),
            None => {}
        }
        self.grid = grid;
    }
    /// The recipe under the highlight, which is the chosen one, and how far the grid has to be scrolled for it.
    pub fn recipe(&self) -> Option<(usize, f32)> {
        let g = self.grid?;
        let n = self.slot.checked_sub(RECIPES).filter(|_| self.leads())?;
        let top = (n / g.wide.max(1)) as f32 * CELL;
        Some((n, g.view.max(top + CELL - (g.list[1] - g.list[0])).min(top).max(0.0)))
    }
    /// The crafting window is to open or to close.
    pub fn asks_crafting(&mut self) -> bool {
        std::mem::take(&mut self.craft)
    }
    /// Its search is to begin.
    pub fn finds(&mut self) -> bool {
        std::mem::take(&mut self.find)
    }
    /// What is made: the number in the grid, and how often.
    pub fn makes(&mut self) -> Vec<(usize, i32)> {
        std::mem::take(&mut self.makes)
    }
    /// The highlight is on something worn.
    fn worn(&self) -> bool {
        (GEAR..HOUSES).contains(&self.slot)
    }
    /// The highlight is on the houses.
    fn at_home(&self) -> bool {
        (HOUSES..FORGE).contains(&self.slot)
    }
    /// The heads of the page of the houses as they were just drawn, after `gear`. None: another page shows.
    pub fn houses(&mut self, all: &[HeadIcon]) {
        self.houses.clear();
        self.houses.extend_from_slice(all);
        let go = std::mem::take(&mut self.move_in);
        let last = HOUSES + all.len().saturating_sub(1);
        if self.at_home() {
            if all.is_empty() {
                (self.slot, self.choosing) = (self.in_bag, None);
            }
            self.slot = self.slot.min(last);
        } else if go && !all.is_empty() {
            self.go_to(self.in_house.clamp(HOUSES, last));
        }
    }
    /// The head under the highlight, which is yellow.
    pub fn house(&self) -> Option<usize> {
        self.slot.checked_sub(HOUSES).filter(|_| self.at_home() && self.leads())
    }
    /// The heads have their letters: the first of two, when it was chosen.
    pub fn house_letters(&self) -> Option<Option<usize>> {
        self.choosing.filter(|_| self.open && self.at_home() && self.shows())
    }
    /// Who moves into the room where the player stands (-1: is it good), or out (true).
    pub fn homes(&mut self) -> Vec<(i32, bool)> {
        std::mem::take(&mut self.homes)
    }
    /// The tinkerer's window, after `gear`: what lies in it, `None` when it is closed. What the key put in takes the highlight there; when it is out again the highlight goes back.
    pub fn forge(&mut self, item: Option<ItemRecord>, now: Instant) {
        let full = |i: &ItemRecord| i.type_ > 0 && i.stack > 0;
        let was = std::mem::replace(&mut self.forge, item);
        match item {
            None if self.slot == FORGE => (self.slot, self.choosing) = (self.in_bag, None),
            None => self.put = None,
            Some(i) if full(&i) && was != item && self.put.is_some_and(|t| now < t) => {
                self.put = None;
                self.go_to(FORGE);
            }
            Some(i) if !full(&i) && self.slot == FORGE && !self.hand && was.is_some_and(|w| full(&w)) => self.go_to(self.in_bag),
            _ => {}
        }
    }
    /// What lies in the tinkerer's window is to be reforged, once.
    pub fn reforges(&mut self) -> bool {
        std::mem::take(&mut self.reforge) && self.slot == FORGE && self.forge.is_some()
    }
    /// What is worn as it was just drawn, the last of the windows. Nothing of it: another page shows, and the highlight goes back into the bag.
    /// `hand`: an item is in the hand.
    pub fn gear(&mut self, slots: &[EquipSlotPos], hand: bool) {
        self.hand = hand;
        self.gear.clear();
        self.gear.extend_from_slice(slots);
        let wear = std::mem::take(&mut self.wear);
        let last = GEAR + slots.len().saturating_sub(1);
        if self.worn() {
            if slots.is_empty() {
                (self.slot, self.choosing) = (self.in_bag, None);
            }
            self.slot = self.slot.min(last);
        } else if wear && !slots.is_empty() {
            self.go_to(self.in_gear.clamp(GEAR, last));
        }
    }
    /// Whether the item in a slot of the bag can be put on, once a frame, for the one under the highlight.
    pub fn bag(&mut self, wearable: impl Fn(usize) -> bool) {
        self.wearable = self.slot < SLOTS && wearable(self.slot);
    }
    /// The page that is to show beside the bag (`EquipPage`: 0 the armor, 2 pets, mounts and the hook).
    pub fn page(&mut self) -> Option<i32> {
        self.page.take()
    }
    /// The recipes of the next category (true) or of the one before.
    pub fn tab(&mut self) -> Option<bool> {
        self.tab.take()
    }
    /// The category whose letter was pressed; that of the one that shows shows all recipes again, as a click on it.
    pub fn category(&mut self) -> Option<usize> {
        self.category.take()
    }
    /// A step on what is worn or on the houses: to the nearest slot in the same row or column. `over`: at the edge it goes to the other end.
    fn step_gear(&mut self, key: u32, over: bool) {
        let (from, all): (usize, Vec<[i32; 2]>) = match self.at_home() {
            true => (HOUSES, self.houses.iter().map(|h| h.at).collect()),
            false => (GEAR, self.gear.iter().map(|g| g.position).collect()),
        };
        let Some(here) = all.get(self.slot - from).copied() else { return };
        let along = usize::from(matches!(key, bits::IN_UP | bits::IN_DOWN));
        let sign = if matches!(key, bits::IN_DOWN | bits::IN_RIGHT) { 1 } else { -1 };
        // The rows of the houses do not lie quite side by side.
        let far = all.iter().enumerate().filter(|(_, p)| p[1 - along].abs_diff(here[1 - along]) < 20).map(|(n, p)| ((p[along] - here[along]) * sign, n));
        let next = far.clone().filter(|f| f.0 > 0).min();
        if let Some((_, n)) = next.or_else(|| far.min().filter(|_| over)) {
            self.slot = from + n;
        }
    }
    /// A step on the recipes. `over`: at the edge it goes to the other end.
    fn step_recipes(&mut self, g: GridPlace, key: u32, over: bool) {
        let (n, wide, last) = (self.slot - RECIPES, g.wide.max(1), g.count.saturating_sub(1));
        let x = n % wide;
        let to = match key {
            bits::IN_UP if n < wide => {
                self.go_to(SLOTS - WIDE + x.min(WIDE - 1));
                return;
            }
            bits::IN_UP => n - wide,
            bits::IN_DOWN if n / wide < last / wide => (n + wide).min(last),
            bits::IN_DOWN if over => {
                self.go_to(x.min(WIDE - 1));
                return;
            }
            bits::IN_LEFT if x > 0 => n - 1,
            bits::IN_LEFT if over => (n - x + wide - 1).min(last),
            bits::IN_RIGHT if x + 1 < wide && n < last => n + 1,
            bits::IN_RIGHT if over => n - x,
            _ => n,
        };
        self.slot = RECIPES + to;
    }
    /// The first row of the chest that has to show for the highlight.
    pub fn top(&self) -> Option<i32> {
        let row = (self.slot.checked_sub(CHEST).filter(|_| self.leads() && self.slot < BUTTONS)?) / WIDE;
        Some(self.top.clamp((row + 1).saturating_sub(CHEST_ROWS as usize), row) as i32)
    }
    /// The hotbar's slot with the highlight: closing the bag chooses it.
    pub fn hotbar(&self) -> Option<i32> {
        (self.open && self.slot < WIDE).then_some(self.slot as i32)
    }
    /// The slot chosen in the hotbar while the bag is closed: a highlight that was left in the hotbar goes with it, so that opening and closing alone changes nothing.
    pub fn chosen(&mut self, slot: i32) {
        if let Some(s) = usize::try_from(slot).ok().filter(|s| !self.open && *s < WIDE && self.slot < WIDE) {
            self.slot = s;
        }
    }
    fn other_side(&mut self) {
        if self.slot >= RECIPES {
            (self.in_grid, self.slot) = (self.slot, self.in_bag);
        } else if self.worn() {
            (self.in_gear, self.slot) = (self.slot, self.in_bag);
        } else if self.slot >= GEAR {
            self.go_to(self.in_bag);
        } else if let Some(g) = self.grid {
            (self.in_bag, self.slot) = (self.slot, self.in_grid.clamp(RECIPES, RECIPES + g.count.saturating_sub(1)));
        } else if self.slot >= CHEST {
            (self.in_chest, self.slot) = (self.slot, self.in_bag);
        } else if self.chest.is_some() {
            (self.in_bag, self.slot) = (self.slot, self.in_chest.max(CHEST));
        }
    }
    /// The page of the armor shows.
    fn armor(&self) -> bool {
        self.gear.first().is_some_and(|g| g.context == 8)
    }
    /// The next menu in the round of `OTHER`. A page that does not show yet is asked for, and the highlight goes there when it is drawn.
    fn next_menu(&mut self) {
        let in_window = self.slot >= FORGE || (CHEST..GEAR).contains(&self.slot);
        let window = match self.grid {
            Some(g) => Some(self.in_grid.clamp(RECIPES, RECIPES + g.count.saturating_sub(1))),
            None if self.forge.is_some() => Some(FORGE),
            None => self.chest.map(|_| self.in_chest.max(CHEST)),
        };
        if self.at_home() {
            self.go_to(self.in_bag);
        } else if self.worn() && self.armor() {
            self.other_page();
        } else if self.worn() {
            (self.move_in, self.page) = (true, Some(1));
        } else if let Some(window) = window.filter(|_| !in_window) {
            self.go_to(window);
        } else if self.armor() {
            self.go_to(self.in_gear.clamp(GEAR, GEAR + self.gear.len() - 1));
        } else {
            (self.wear, self.page) = (true, Some(0));
        }
    }
    /// `ItemSlot.Context` of a slot, and its number there.
    pub fn context(&self, slot: usize) -> (i32, i32) {
        match slot {
            ..COINS => (0, slot as i32),
            COINS..AMMO => (1, slot as i32),
            TRASH => (6, 0),
            AMMO..CHEST => (2, slot as i32),
            FORGE => (5, 0),
            _ if self.in_shop() => (15, (slot - CHEST) as i32),
            _ => (self.chest.and_then(|c| container_slot_context(c.0)).unwrap_or(3), (slot - CHEST) as i32),
        }
    }
    /// Where a slot or an option lies and how long its side is.
    fn lies(&self, slot: usize) -> ([f32; 2], f32) {
        match slot {
            TRASH if self.chest.is_some() => ([453.0, 426.0], 52.0 * CHEST_SCALE),
            TRASH => ([448.0, 258.0], 52.0 * 0.85),
            ..CHEST => place(slot),
            CHEST..BUTTONS => {
                let (n, row) = ((slot - CHEST) % WIDE, (slot - CHEST) / WIDE);
                let row = row.saturating_sub(self.top().map_or(self.top, |t| t as usize));
                (chest_slot_origin(n as i32, row as i32, CHEST_TOP).map(|v| v as f32), 52.0 * CHEST_SCALE)
            }
            RECIPES.. => {
                let g = self.grid.unwrap_or_default();
                let (n, view) = (slot - RECIPES, self.recipe().map_or(g.view, |r| r.1));
                ([g.first[0] + (n % g.wide.max(1)) as f32 * CELL, g.first[1] + g.view - view + (n / g.wide.max(1)) as f32 * CELL], CELL)
            }
            FORGE => (FORGE_AT, 52.0 * 0.85),
            HOUSES..FORGE => (self.houses.get(slot - HOUSES).map_or([0.0; 2], |h| h.at.map(|v| v as f32)), 52.0 * 0.85),
            GEAR..RECIPES => (self.gear.get(slot - GEAR).map_or([0.0; 2], |g| g.position.map(|v| v as f32)), 52.0 * 0.85),
            _ => ([BUTTON_AT[0], BUTTON_AT[1] + (slot - BUTTONS) as f32 * BUTTON_HIGH - BUTTON_HIGH / 2.0], BUTTON_HIGH),
        }
    }
    /// The keys that do something where the highlight is. The options of the chest have theirs beside them.
    fn line(&self, typing: bool, hand: bool) -> Line {
        let mut line: Line = Default::default();
        if !self.leads() {
            return line;
        }
        let (shop, in_bag) = (self.in_shop(), self.slot < COINS);
        let keys: &[(&'static str, &'static str)] = &match self.slot {
            RECIPES.. if typing => vec![("Enter", "To the recipes")],
            _ if typing => vec![("Enter", "Save"), ("Esc", "Cancel")],
            GEAR..FORGE | RECIPES.. if self.shows() => vec![("Letters", "Go there"), ("1-0", "Hotbar"), ("Esc", "Back")],
            _ if self.shows() && self.fixed(self.slot) => vec![("Letter", "Row"), ("1-0", "Go there"), ("Esc", "Back")],
            _ if self.shows() => vec![("Letter", "Row"), ("1-0", "Swap"), (WEAR, "Equipment"), (HOUSE, "Houses"), ("Esc", "Back")],
            RECIPES.. if hand => vec![("Esc", "Put back")],
            RECIPES.. => vec![("I", "Make"), ("Shift+I", "Make 10"), ("/", "Search"), ("Q E", "Category"), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")],
            FORGE if hand => vec![(HANDS[0], "Put in"), ("Esc", "Put back")],
            FORGE => vec![("I", "Reforge"), (HANDS[0], "Take out"), ("Tab", "Next menu"), ("Esc", "Close")],
            HOUSES..FORGE if hand => vec![("Esc", "Put back")],
            HOUSES..FORGE => {
                let someone = self.houses.get(self.slot - HOUSES).is_some_and(|h| h.slot >= 0);
                let mut keys = vec![("I", if someone { "Move in here" } else { "Check this room" }), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")];
                if someone {
                    keys.insert(1, (HANDS[1], "Move out"));
                }
                keys
            }
            GEAR..RECIPES if hand => vec![(HANDS[0], "Put on"), ("Esc", "Put back")],
            GEAR..RECIPES => {
                let mut keys = vec![(HANDS[0], "Take off"), ("Q E", "Page"), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")];
                // What only shows changes places with what protects.
                if self.gear.get(self.slot - GEAR).is_some_and(|g| matches!(g.context, 9 | 11)) {
                    keys.insert(1, ("O", "Swap"));
                }
                keys
            }
            BUTTONS.. => vec![("I", "Press"), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")],
            TRASH if hand => vec![(HANDS[0], "Throw away"), ("Esc", "Put back")],
            CHEST.. if hand && shop => vec![(HANDS[0], "Sell"), ("Esc", "Put back")],
            _ if hand => vec![("G O", "Put down"), ("Esc", "Put back")],
            TRASH => vec![("I", "Take back"), (HANDS[0], "Pick up"), ("Space", "Letters"), ("Esc", "Close")],
            CHEST.. if shop => vec![("I", "Buy"), ("Shift+I", "Buy 10"), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")],
            CHEST.. => vec![("I", "To bag"), (USE, "Equip"), ("G O", "Pick up"), ("Shift+O", "Take one"), ("Shift+T", "Sort bag"), ("Tab", "Next menu"), ("Space", "Letters"), ("Esc", "Close")],
            _ => {
                let mut keys = vec![("G O", "Pick up"), ("Shift+O", "Take one"), ("Alt+I", "Favorite")];
                let wearable = in_bag && self.wearable;
                if wearable {
                    (keys[0], keys[1]) = ((HANDS[0], "Equip"), ("O", "Pick up"));
                }
                match self.chest {
                    // Coins are not sold.
                    Some(_) if shop && !(COINS..AMMO).contains(&self.slot) => keys.insert(0, ("I", "Sell")),
                    Some(_) if !shop => keys.insert(0, ("I", "To chest")),
                    None if in_bag && self.forge.is_some() => keys.insert(0, ("I", "Put in")),
                    None if in_bag => keys.insert(0, ("I", if self.slot < WIDE { "To bag" } else { "To hotbar" })),
                    _ => {}
                }
                if in_bag && !wearable {
                    keys.insert(1, (USE, "Use"));
                }
                keys.extend((!shop).then_some(("Ctrl+I", "Trash")));
                match self.chest {
                    Some(_) if shop => {}
                    Some(_) => keys.push(("Shift+T", "Sort bag")),
                    None => keys.extend([(BAG_KEYS[0], "Stack nearby"), (BAG_KEYS[1], "Sort")]),
                }
                keys.extend((!shop).then_some((CRAFT, if self.grid.is_some() { "Close crafting" } else { "Craft" })));
                keys.extend([(WEAR, "Equipment"), ("Tab", "Next menu")]);
                keys.extend([("~", "Swap row"), ("Space", "Letters"), ("Esc", "Close")]);
                keys
            }
        };
        line.iter_mut().zip(keys).for_each(|(to, key)| *to = *key);
        line
    }
    /// On the recipes or on what is worn: the bag is darker.
    fn cells(&self) -> bool {
        self.slot >= GEAR && self.leads
    }
    /// `typing`: the chest gets a name, or a recipe is searched for, and every key is text. `hand`: an item is in the hand.
    pub fn highlight(&self, now: Instant, typing: bool, hand: bool) -> Option<Highlight> {
        let (at, side) = self.lies(self.slot);
        self.open.then(|| Highlight {
            at,
            side,
            slot: match self.gear.get(self.slot.wrapping_sub(GEAR)) {
                Some(g) => Some((g.context, g.slot as i32)),
                None => (self.slot < BUTTONS || self.slot == FORGE).then(|| self.context(self.slot)),
            },
            button: self.slot.checked_sub(BUTTONS).filter(|_| self.slot < GEAR),
            cell: self.slot >= RECIPES && self.leads,
            word: self.word(now),
            options: if typing { 0 } else { self.options() },
            bag_keys: self.chest.is_none(),
            line: self.line(typing, hand),
            darker: if self.cells() { Some(Darker::Bag) } else { self.chest.filter(|_| self.leads).map(|c| if self.slot >= CHEST { Darker::Bag } else { Darker::Chest(c.1.min(WIDE * CHEST_ROWS as usize)) }) },
            labels: self.choosing.filter(|_| self.shows()).map(|row| Labels { row, chest: self.chest.map_or(0, |c| c.1.saturating_sub(self.top * WIDE).min(WIDE * CHEST_ROWS as usize)), grid: self.grid.filter(|_| self.slot >= RECIPES), gear: self.worn(), houses: self.at_home() }),
        })
    }
    /// Where the pointer would be for the text about the item: at the right of the bag and of the chest's buttons; in a narrow window under them.
    pub fn beside(&self, width: i32) -> [i32; 2] {
        // 1280 by 720 at the largest scale is 1066 points wide. The text begins 14 further right; at the bag the numbers of the ammunition end at 585, at the chest the letters of its options at about 650.
        match (width >= 1000, self.chest.is_some()) {
            (true, false) => [580, 90],
            (true, true) => [650, 90],
            // The crafting window ends at 510.
            (false, false) if self.grid.is_some() => [510, 300],
            (false, false) => [20, 300],
            (false, true) => [20, 440],
        }
    }
    /// Where the pointer of the interface is while the keys lead: in the middle of the highlight, or for one frame on what else they click. `None`: where the mouse is. It leads again when it moves or is pressed.
    pub fn pointer(&mut self, mouse: [i32; 2], pressed: bool) -> Option<[i32; 2]> {
        let was = *self.mouse.get_or_insert(mouse);
        // Not in the frame of a click by the keys, which would then land under the mouse.
        if (pressed || (0..2).any(|i| was[i].abs_diff(mouse[i]) > MOVED as u32)) && self.at.is_none() && !self.acts {
            self.leads = false;
        }
        let (at, side) = self.lies(self.at.unwrap_or(self.slot));
        self.leads().then(|| at.map(|v| (v + side / 2.0) as i32))
    }
    pub fn leads(&self) -> bool {
        self.open && self.leads
    }
    /// The mouse is on this slot: the highlight goes with it.
    pub fn follow(&mut self, context: i32, slot: usize) {
        let worn = self.gear.iter().position(|g| (g.context, g.slot) == (context, slot)).map(|n| GEAR + n);
        if let Some(slot) = worn.or(Self::counted(context, slot)).filter(|_| !self.leads()) {
            if self.slot >= GEAR {
                self.choosing = None;
            }
            self.slot = slot;
        }
    }
    /// A slot was clicked while nothing was in the hand.
    pub fn taken_from(&mut self, context: i32, slot: usize) {
        // What came out of the trash goes into the bag.
        self.from = Self::counted(context, slot).filter(|s| *s != TRASH);
    }
    fn counted(context: i32, slot: usize) -> Option<usize> {
        match context {
            0..=2 => Some(slot).filter(|s| *s < AMMO + SMALL),
            5 => Some(FORGE),
            6 => Some(TRASH),
            3 | 4 | 15 | 32 => Some(CHEST + slot),
            _ => None,
        }
    }
    /// Escape with an item in the hand: the slot it goes to (`context`). The one it came from, also in the chest, else in the bag beside its own kind, else an empty one, the first row last. `None`: there is no room, and the bag says so.
    pub fn put_back(&mut self, item: &ItemRecord, bag: &[ItemRecord], chest: &[ItemRecord], now: Instant) -> Option<usize> {
        let of = |s: usize| if s < CHEST { bag.get(s) } else { chest.get(s - CHEST) };
        let empty = |s: usize| of(s).is_some_and(|b| b.type_ <= 0 || b.stack <= 0);
        let joins = |s: usize| of(s).is_some_and(|b| b.type_ == item.type_ && b.prefix == item.prefix && b.stack > 0 && b.stack < b.max_stack);
        let all = || (WIDE..SLOTS).chain(0..WIDE);
        let to = self.from.filter(|s| empty(*s) || joins(*s)).or_else(|| all().find(|s| joins(*s))).or_else(|| all().find(|s| empty(*s)));
        self.no_room = to.is_none().then(|| now + Duration::from_secs(2));
        to
    }
    /// What stands over the bag.
    pub fn word(&self, now: Instant) -> &'static str {
        match self.no_room.is_some_and(|t| now < t) {
            true => NO_ROOM,
            false if self.shows() => VISUAL,
            false => "",
        }
    }
    /// From an edge, where `step` stays, to the other end (user): along the whole row with what lies at its right, or up and down through the bag and the chest.
    fn roll(&mut self, key: u32) {
        if let Some(g) = self.grid.filter(|_| self.slot >= RECIPES) {
            return self.step_recipes(g, key, true);
        }
        if self.worn() || self.at_home() {
            return self.step_gear(key, true);
        }
        if self.slot == FORGE {
            return;
        }
        let slots = self.chest.map_or(0, |c| c.1);
        let options = self.options() > 0;
        self.slot = match self.slot {
            BUTTONS.. => match key {
                bits::IN_DOWN => COINS,
                bits::IN_RIGHT => CHEST + ((self.top + (self.slot - BUTTONS).min(CHEST_ROWS as usize - 1)) * WIDE).min(slots.max(1) - 1),
                _ => self.slot,
            },
            CHEST.. => {
                let n = self.slot - CHEST;
                match key {
                    bits::IN_DOWN if n % WIDE == WIDE - 1 => TRASH,
                    bits::IN_DOWN => n % WIDE,
                    bits::IN_LEFT if options => BUTTONS + (n / WIDE).saturating_sub(self.top).min(CHEST_ROWS as usize - 1),
                    bits::IN_LEFT => CHEST + (n + WIDE - 1).min(slots.max(1) - 1),
                    bits::IN_RIGHT => CHEST + n / WIDE * WIDE,
                    _ => self.slot,
                }
            }
            TRASH => if key == bits::IN_DOWN { WIDE - 1 } else { TRASH },
            COINS.. => {
                let n = (self.slot - COINS) % SMALL;
                match key {
                    bits::IN_UP if options => BUTTONS + BUTTON_COUNT - 1,
                    bits::IN_UP => self.slot + SMALL - 1,
                    bits::IN_DOWN => self.slot - n,
                    _ => (n + 1) * WIDE,
                }
            }
            _ => {
                let (x, y) = (self.slot % WIDE, self.slot / WIDE);
                match key {
                    bits::IN_UP if x == WIDE - 1 => TRASH,
                    bits::IN_UP if slots > 0 => CHEST + ((slots - 1) / WIDE * WIDE + x).min(slots - 1),
                    bits::IN_UP => SLOTS - WIDE + x,
                    bits::IN_DOWN => x,
                    // The hotbar has nothing at its right.
                    bits::IN_LEFT if y == 0 => WIDE - 1,
                    bits::IN_LEFT => AMMO + y - 1,
                    _ => y * WIDE,
                }
            }
        };
    }
    /// At the edge it stays (a new press then rolls over, `roll`). The columns of coins and ammunition begin beside the second row; the chest is under the bag, its buttons at its right.
    fn step(&mut self, key: u32) {
        if self.worn() || self.at_home() {
            return self.step_gear(key, false);
        }
        if self.slot == FORGE {
            // It lies under the bag.
            if key == bits::IN_UP {
                self.slot = SLOTS - WIDE;
            }
            return;
        }
        if self.forge.is_some() && key == bits::IN_DOWN && (SLOTS - WIDE..SLOTS - 1).contains(&self.slot) {
            self.go_to(FORGE);
            return;
        }
        let slots = self.chest.map_or(0, |c| c.1);
        if let Some(g) = self.grid {
            if self.slot >= RECIPES {
                return self.step_recipes(g, key, false);
            }
            // From the last row of the bag, or the trash under it, on to the recipes.
            if key == bits::IN_DOWN && (self.slot == TRASH || (SLOTS - WIDE..SLOTS - 1).contains(&self.slot)) {
                let x = if self.slot == TRASH { WIDE - 1 } else { self.slot % WIDE };
                let first = (g.view / CELL).ceil() as usize * g.wide;
                self.in_bag = self.slot;
                self.slot = RECIPES + (first + x.min(g.wide.max(1) - 1)).min(g.count.saturating_sub(1));
                return;
            }
        }
        if self.slot >= BUTTONS {
            let n = self.slot - BUTTONS;
            self.slot = match key {
                bits::IN_UP if n == 0 => COINS + SMALL - 1,
                bits::IN_UP => self.slot - 1,
                bits::IN_DOWN => BUTTONS + (n + 1).min(BUTTON_COUNT - 1),
                bits::IN_LEFT => CHEST + ((self.top + n.min(CHEST_ROWS as usize - 1)) * WIDE + WIDE - 1).min(slots.max(1) - 1),
                _ => self.slot,
            };
            return;
        }
        if self.slot >= CHEST {
            let n = self.slot - CHEST;
            self.slot = match key {
                bits::IN_UP if n < WIDE => SLOTS - WIDE + n,
                bits::IN_UP => self.slot - WIDE,
                bits::IN_DOWN if n + WIDE < slots => self.slot + WIDE,
                bits::IN_LEFT if n % WIDE > 0 => self.slot - 1,
                bits::IN_RIGHT if (n % WIDE == WIDE - 1 || n + 1 >= slots) && self.options() == 0 => self.slot,
                bits::IN_RIGHT if n % WIDE == WIDE - 1 || n + 1 >= slots => BUTTONS + (n / WIDE).saturating_sub(self.top).min(CHEST_ROWS as usize - 1),
                bits::IN_RIGHT => self.slot + 1,
                _ => self.slot,
            };
            return;
        }
        if key == bits::IN_DOWN && slots > 0 {
            if (SLOTS - WIDE..SLOTS).contains(&self.slot) {
                self.slot = CHEST + (self.slot - (SLOTS - WIDE)).min(slots - 1);
                return;
            } else if self.options() > 0 && self.slot >= COINS && (self.slot - COINS) % SMALL == SMALL - 1 {
                self.slot = BUTTONS;
                return;
            }
        }
        if self.slot == TRASH {
            // Only up, to the slot over it.
            if key == bits::IN_UP {
                self.slot = if slots > 0 { CHEST + slots - 1 } else { SLOTS - 1 };
            }
            return;
        }
        if key == bits::IN_DOWN && self.slot == SLOTS - 1 {
            self.slot = TRASH;
            return;
        }
        if self.slot >= COINS {
            let n = (self.slot - COINS) % SMALL;
            let column = self.slot - n;
            self.slot = match key {
                bits::IN_UP => column + n.saturating_sub(1),
                bits::IN_DOWN => column + (n + 1).min(SMALL - 1),
                bits::IN_LEFT if column == COINS => (n + 1) * WIDE + WIDE - 1,
                bits::IN_LEFT => COINS + n,
                _ => AMMO + n,
            };
            return;
        }
        let (x, y) = (self.slot % WIDE, self.slot / WIDE);
        let (x, y) = match key {
            bits::IN_UP => (x, y.saturating_sub(1)),
            bits::IN_DOWN => (x, (y + 1).min(SLOTS / WIDE - 1)),
            bits::IN_LEFT => (x.saturating_sub(1), y),
            _ if x == WIDE - 1 && y == 0 => (x, y),
            _ if x == WIDE - 1 => {
                self.slot = COINS + y - 1;
                return;
            }
            _ => (x + 1, y),
        };
        self.slot = y * WIDE + x;
    }
}

/// The words of the keys without what they do in the world. Left: the bag's own key, the Journey menu's, the mouse (it works beside), Shift and Ctrl for clicks, and the
/// facts that are no keys.
pub fn for_a_window((controls, requests): (u32, u32)) -> (u32, u32) {
    const KEPT: u32 = bits::IN_INV | bits::IN_CREATIVE_MENU | bits::IN_USE_ITEM | bits::IN_USE_TILE | bits::IN_DARK_KNOWN | bits::IN_DARK_SAFE | bits::IN_GAMEPAD_IDLE;
    const GONE: u32 = bits::REQ_QUICK_BUFF | bits::REQ_LOADOUT_1 | bits::REQ_LOADOUT_2 | bits::REQ_LOADOUT_3 | bits::REQ_NEXT_LOADOUT | bits::REQ_PREVIOUS_LOADOUT;
    (controls & KEPT, requests & !GONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highlight_walks() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        // Held as the bag opens: nothing, until it is pressed anew.
        assert_eq!(k.frame(false, bits::IN_RIGHT, at(0)), (None, false));
        assert_eq!(k.frame(true, bits::IN_RIGHT, at(900)), (Some(0), false));
        assert_eq!(k.frame(true, 0, at(910)), (Some(0), false));
        assert_eq!(k.frame(true, bits::IN_RIGHT, at(920)), (Some(1), true));
        assert_eq!(k.frame(true, bits::IN_RIGHT, at(1100)), (Some(1), false));
        assert_eq!(k.frame(true, bits::IN_RIGHT, at(1200)), (Some(2), true));
        assert_eq!(k.frame(true, bits::IN_RIGHT | bits::IN_DOWN, at(1210)), (Some(12), true), "the last one pressed leads");
        for (n, key) in [(7, bits::IN_RIGHT), (3, bits::IN_DOWN)] {
            for i in 0..n {
                k.frame(true, 0, at(2000 + i));
                k.frame(true, key, at(2000 + i));
            }
        }
        assert_eq!(k.frame(true, 0, at(3000)), (Some(49), false));
        // The coins, the ammunition, round to the first of the row, and back.
        let mut go = |key, want| {
            k.frame(true, 0, at(3001));
            assert_eq!(k.frame(true, key, at(3001)).0, Some(want));
        };
        [(bits::IN_RIGHT, 53), (bits::IN_RIGHT, 57), (bits::IN_RIGHT, 40), (bits::IN_LEFT, 57), (bits::IN_UP, 56), (bits::IN_LEFT, 52), (bits::IN_LEFT, 39), (bits::IN_DOWN, 49)].map(|(key, want)| go(key, want));
        // It is where it was when the bag opens again.
        k.frame(false, 0, at(3100));
        k.chosen(3);
        assert_eq!(k.frame(true, 0, at(3200)), (Some(49), false));
        assert_eq!(k.hotbar(), None);
        // Left in the hotbar, it follows what is chosen there.
        k.follow(0, 6);
        k.leads = false;
        k.follow(0, 6);
        assert_eq!(k.hotbar(), Some(6));
        k.chosen(3);
        assert_eq!(k.hotbar(), Some(6), "the bag is open");
        k.frame(false, 0, at(3300));
        k.chosen(3);
        k.frame(true, 0, at(3400));
        assert_eq!(k.hotbar(), Some(3));
    }

    #[test]
    fn the_highlight_rolls_over_at_the_edges() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        let (up, down, left, right) = (bits::IN_UP, bits::IN_DOWN, bits::IN_LEFT, bits::IN_RIGHT);
        k.frame(true, 0, t);
        // There and, with the other key, back again.
        let there = |k: &mut KeyboardMode, from: usize, key: u32, to: usize, back: u32| {
            k.slot = from;
            for (key, want) in [(key, to), (back, from)] {
                k.frame(true, 0, t);
                assert_eq!(k.frame(true, key, t).0, Some(want), "from {from}");
            }
        };
        for (from, key, to, back) in [(0, left, 9, right), (3, up, 43, down), (20, left, AMMO + 1, right), (COINS, up, COINS + 3, down)] {
            there(&mut k, from, key, to, back);
        }
        k.window(Some((7, 40)), 0);
        for (from, key, to, back) in [(3, up, CHEST + 33, down), (CHEST + 10, left, BUTTONS + 1, right), (COINS, up, BUTTONS + 4, down)] {
            there(&mut k, from, key, to, back);
        }
        k.window(Some((SHOP, 40)), 0);
        there(&mut k, CHEST + 10, left, CHEST + 19, right);
        // Held, it stops at the edge.
        k.slot = 2;
        k.frame(true, 0, t);
        for n in 0..20 {
            k.frame(true, left, t + FIRST * n);
        }
        assert_eq!(k.slot, 0);
    }

    #[test]
    fn o_takes_the_whole_stack_and_one_with_shift() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.frame(true, 0, t);
        k.follow(0, 12);
        // What can be worn is taken too, not put on.
        k.bag(|_| true);
        let tap = |k: &mut KeyboardMode| [true, false].map(|down| k.key("O", down, false, false));
        tap(&mut k);
        assert_eq!((k.uses(), k.buttons(), k.buttons()), (vec![], [true, false], [false; 2]));
        // Elsewhere the same key puts it down.
        k.gear(&[], true);
        k.follow(0, 15);
        tap(&mut k);
        assert_eq!((k.buttons(), k.buttons()), ([true, false], [false; 2]));
        k.key("LeftShift", true, false, false);
        k.key("O", true, false, false);
        assert_eq!((k.buttons(), k.buttons()), ([false, true], [false, true]), "held it takes more");
        k.key("LeftShift", false, false, false);
        k.key("O", false, false, false);
        assert_eq!(k.buttons(), [false; 2]);
        // In a shop it buys one, as before.
        k.window(Some((SHOP, 40)), 0);
        k.slot = CHEST;
        tap(&mut k);
        assert_eq!(k.buttons(), [false, true]);
    }

    #[test]
    fn the_mouse_and_the_keys_take_turns() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.key(HANDS[0], true, false, false);
        assert_eq!((k.buttons(), k.pointer([700, 500], false)), ([false; 2], None), "the bag is closed");
        k.frame(true, 0, t);
        assert_eq!(k.pointer([700, 500], false), Some([42, 42]));
        assert_eq!(k.pointer([702, 500], false), Some([42, 42]), "a table that shakes");
        assert_eq!(k.pointer([720, 500], false), None);
        k.follow(0, 12);
        // A press that is over within the frame counts once; what is typed does not.
        k.key(HANDS[0], true, false, false);
        k.key(HANDS[0], false, false, false);
        assert_eq!((k.pointer([720, 500], false), k.buttons(), k.buttons()), (Some([137, 89]), [true, false], [false; 2]));
        k.key("O", true, false, true);
        assert_eq!(k.buttons(), [false; 2]);
        k.follow(0, 3);
        assert_eq!(k.pointer([720, 500], false), Some([137, 89]), "the resting mouse does not take it away");
        assert_eq!(k.pointer([720, 500], true), None);
    }

    #[test]
    fn what_is_in_the_hand_finds_a_place() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        let of = |type_, stack| ItemRecord { type_, stack, max_stack: 99, ..ItemRecord::default() };
        let mut bag = vec![of(5, 1); 58];
        assert_eq!((k.put_back(&of(8, 3), &bag, &[], t), k.word(t)), (None, NO_ROOM));
        bag[2] = of(0, 0);
        assert_eq!((k.put_back(&of(8, 3), &bag, &[], t), k.word(t)), (Some(2), ""));
        bag[30] = of(8, 99);
        bag[31] = of(8, 98);
        assert_eq!(k.put_back(&of(8, 3), &bag, &[], t), Some(31), "beside its kind, not on a full stack");
        k.taken_from(0, 2);
        assert_eq!(k.put_back(&of(8, 3), &bag, &[], t), Some(2), "where it came from");
        k.taken_from(3, 2);
        assert_eq!(k.put_back(&of(8, 3), &bag, &[of(0, 0); 3], t), Some(CHEST + 2), "that was a chest");
        assert_eq!(k.put_back(&of(8, 3), &bag, &[], t), Some(31), "it is closed");
    }

    #[test]
    fn the_chest_is_under_the_bag_and_its_buttons_beside_it() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.frame(true, 0, t);
        k.follow(0, 0);
        let act = |k: &mut KeyboardMode, key: &str| {
            k.key(key, true, false, false);
            k.frame(true, 0, t);
            (k.buttons()[0], k.acts())
        };
        assert_eq!(act(&mut k, ACT), (false, false), "no chest, no other side");
        k.window(Some((7, 60)), 0);
        assert_eq!(k.slot, CHEST);
        let go = |k: &mut KeyboardMode, keys: &[u32]| keys.iter().for_each(|b| k.step(*b));
        go(&mut k, &[bits::IN_DOWN; 5]);
        assert_eq!((k.slot, k.top()), (CHEST + 50, Some(2)), "it scrolls");
        k.window(Some((7, 60)), 2);
        go(&mut k, &[bits::IN_DOWN, bits::IN_LEFT]);
        assert_eq!(k.slot, CHEST + 50);
        assert_eq!((act(&mut k, ACT), k.context(k.slot)), ((true, true), (3, 50)));
        go(&mut k, &[bits::IN_RIGHT; 10]);
        assert_eq!((k.slot, act(&mut k, ACT)), (BUTTONS + 3, (true, false)));
        go(&mut k, &[bits::IN_LEFT]);
        assert_eq!(k.slot, CHEST + 59);
        k.other_side();
        assert_eq!(k.slot, 0);
        act(&mut k, OTHER);
        assert_eq!(k.slot, CHEST + 59, "each side keeps its place");
        go(&mut k, &[bits::IN_UP; 6]);
        assert_eq!(k.slot, 49);
        go(&mut k, &[bits::IN_DOWN, bits::IN_UP, bits::IN_RIGHT, bits::IN_DOWN]);
        assert_eq!(k.slot, BUTTONS);
        // The chest is gone: the highlight is in the bag, and what came out of it stays there too.
        k.taken_from(3, 5);
        k.window(None, 0);
        assert!(k.slot < CHEST && k.from.is_none() && k.leads());
    }

    #[test]
    fn a_letter_and_a_number_change_places_with_a_slot() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.frame(true, 0, t);
        let press = |k: &mut KeyboardMode, keys: &[&str]| keys.iter().for_each(|n| k.key(n, true, false, false));
        k.slot = 13;
        press(&mut k, &["D4"]);
        assert_eq!((k.slot, k.takes_numbers(), k.swaps()), (3, true, vec![]), "a number alone goes to the hotbar");
        k.slot = 13;
        press(&mut k, &["LeftShift", "D1"]);
        assert_eq!((k.slot, k.swaps()), (13, vec![[0, 13, 0]]), "with Shift the items change places");
        press(&mut k, &["Space", "F", "D3"]);
        assert_eq!((k.slot, k.swaps(), k.choosing()), (13, vec![[0, 13, 42]], false), "after a row the same as without Shift");
        k.key("LeftShift", false, false, false);
        press(&mut k, &["Space", "D"]);
        assert_eq!(k.frame(true, bits::IN_RIGHT, t).0, Some(13), "D is a letter now");
        press(&mut k, &["D7"]);
        assert_eq!((k.slot, k.choosing(), k.swaps()), (13, false, vec![[0, 13, 36]]));
        press(&mut k, &["Space", "Z", "D1"]);
        assert_eq!((k.swaps(), k.choosing()), (vec![[0, 13, 0]], false), "no chest is open, the number is the hotbar's");
        press(&mut k, &["E", "D9", "D2"]);
        assert_eq!(k.swaps(), vec![[0, 13, 2 << 16 | 55]], "there are four of them");
        press(&mut k, &["Space", "F"]);
        assert_eq!((k.buttons(), k.no_choice(), k.no_choice()), ([false; 2], true, false));
        k.window(Some((7, 60)), 2);
        k.slot = 13;
        press(&mut k, &["Space", "V", "D0"]);
        assert_eq!(k.swaps(), vec![[0, 13, 3 << 16 | 59]], "the rows that show");
        // Where nothing can change places the highlight goes there: from an option, the trash, and to and from a shop.
        for from in [BUTTONS, TRASH] {
            k.slot = from;
            press(&mut k, &["D4"]);
            assert_eq!((k.slot, k.swaps()), (3, vec![]));
        }
        k.window(Some((SHOP, 40)), 0);
        press(&mut k, &["Z", "D5"]);
        assert_eq!((k.slot, k.swaps()), (CHEST + 4, vec![]));
        press(&mut k, &["D2"]);
        assert_eq!((k.slot, k.swaps()), (1, vec![]));
    }

    #[test]
    fn a_row_is_chosen_without_the_letters_too() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.frame(true, 0, t);
        let press = |k: &mut KeyboardMode, keys: &[&str]| keys.iter().for_each(|n| k.key(n, true, false, false));
        k.slot = 42;
        press(&mut k, &["Q", "D1"]);
        assert_eq!((k.slot, k.choosing(), k.takes_numbers(), k.swaps()), (42, false, true, vec![[0, 42, 1 << 16 | 50]]));
        press(&mut k, &["Q"]);
        assert_eq!((k.word(t), k.highlight(t, false, false).unwrap().labels), ("", None), "a row alone shows nothing");
        press(&mut k, &["D3"]);
        assert_eq!(k.swaps(), vec![[0, 42, 1 << 16 | 52]]);
        // The rows of the bag need Space, which shows the letters; alone they are none.
        for key in ["A", "S", "D", "F"] {
            press(&mut k, &[key]);
            assert_eq!((k.choosing(), k.word(t)), (false, ""));
        }
        press(&mut k, &[CHOOSE]);
        assert_eq!((k.word(t), k.highlight(t, false, false).unwrap().labels.unwrap().row), (VISUAL, None));
        press(&mut k, &["F", "D3"]);
        assert_eq!((k.swaps(), k.choosing()), (vec![], false), "not with itself");
        // A row alone does not wait for ever, and Escape is not for it.
        press(&mut k, &["Q"]);
        k.frame(true, 0, Instant::now() + WAITS * 2);
        assert!(!k.choosing());
        press(&mut k, &["Q"]);
        assert!(!k.no_choice() && !k.choosing());
        // A key of walking ends it and walks; the letters of a chest are none without one.
        press(&mut k, &["Q", "D"]);
        assert_eq!((k.choosing(), k.frame(true, bits::IN_RIGHT, t).0), (false, Some(43)));
        press(&mut k, &["Z"]);
        assert!(!k.choosing());
        // Shift does not end it, and a key with a job of its own does that.
        press(&mut k, &["Q", "LeftShift", "D2"]);
        assert_eq!((k.slot, k.swaps(), k.choosing()), (43, vec![[0, 43, 1 << 16 | 51]], false));
        k.key("LeftShift", false, false, false);
        press(&mut k, &["Q", ACT]);
        assert_eq!((k.moves(), k.choosing()), (vec![43], false));
        // From one row begun to all the letters.
        press(&mut k, &["Q", "Space", "S", "D5"]);
        assert_eq!((k.swaps(), k.choosing()), (vec![[0, 43, 24]], false));
        press(&mut k, &["Space", "D2"]);
        assert_eq!((k.swaps(), k.choosing()), (vec![[0, 43, 1]], false), "the numbers are the hotbar");
    }

    #[test]
    fn the_options_have_letters() {
        let (mut k, t) = (KeyboardMode::default(), Instant::now());
        k.frame(true, 0, t);
        let press = |k: &mut KeyboardMode, keys: &[&str]| keys.iter().for_each(|n| k.key(n, true, false, false));
        let click = |k: &mut KeyboardMode| (k.buttons()[0], k.acts(), k.at);
        press(&mut k, &["L", "Space", "S", "D7"]);
        assert_eq!((click(&mut k), k.slot, k.choosing(), k.swaps()), ((false, false, None), 0, false, vec![[0, 0, 26]]), "the highlight stays");
        press(&mut k, &["Q", "D2", "D1"]);
        assert_eq!(k.swaps(), vec![[0, 0, 1 << 16 | 51]], "and not with itself");
        k.window(Some((7, 40)), 0);
        press(&mut k, &["Space", "F", "D8", "Z", "D3"]);
        assert_eq!((k.slot, k.swaps()), (CHEST, vec![[3, 0, 47], [3, 0, 3 << 16 | 2]]), "from the chest and in it");
        k.slot = 27;
        // An option closes the letters and leaves the highlight where it is.
        press(&mut k, &["Space", "K"]);
        assert_eq!((click(&mut k), k.slot, k.choosing()), ((true, false, Some(BUTTONS + 2)), 27, false));
        assert_eq!(k.pointer([700, 500], false), Some(k.lies(BUTTONS + 2).0.map(|v| (v + BUTTON_HIGH / 2.0) as i32)));
        press(&mut k, &["R"]);
        assert_eq!((click(&mut k), click(&mut k)), ((false, false, None), (true, false, Some(BUTTONS + 3))), "the button is let go between two clicks");
        press(&mut k, &["Space", "D6"]);
        assert_eq!((k.slot, k.choosing(), k.swaps()), (27, false, vec![[0, 27, 5]]), "also with the letters, before a row is chosen");
        click(&mut k);
        k.key("L", true, false, true);
        assert_eq!(click(&mut k), (false, false, None), "it is a letter of the name");
        press(&mut k, &["N"]);
        assert_eq!(click(&mut k), (true, false, Some(BUTTONS + 5)));
        k.window(Some((-2, 40)), 0);
        press(&mut k, &["N"]);
        click(&mut k);
        assert_eq!(click(&mut k), (false, false, None), "a bank has no name");
    }

    #[test]
    fn one_key_buys_and_sells() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        k.window(Some((SHOP, 40)), 0);
        let press = |k: &mut KeyboardMode, name: &str| {
            k.key(name, true, false, false);
            k.frame(true, 0, now).0.unwrap()
        };
        // It stays in the bag, where the key sells; it is no click.
        assert!(press(&mut k, ACT) < CHEST);
        assert_eq!((k.deals(), k.buttons(), k.moves().is_empty()), (vec![[0, 0, 1]], [false; 2], true));
        assert_eq!(press(&mut k, OTHER), CHEST);
        press(&mut k, ACT);
        press(&mut k, "LeftShift");
        press(&mut k, ACT);
        assert_eq!(k.deals(), [[15, 0, 1], [15, 0, 10]]);
        // A shop has no options at its right.
        k.slot = CHEST + 9;
        k.step(bits::IN_RIGHT);
        assert_eq!((k.slot, k.options()), (CHEST + 9, 0));
        k.other_side();
        assert_eq!(k.slot, 0);
        k.window(None, 0);
        assert_eq!(k.slot, 0);
    }

    #[test]
    fn the_recipes_are_walked_on_and_made() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        let walk = |k: &mut KeyboardMode, key: u32| {
            k.frame(true, key, now);
            k.frame(true, 0, now);
        };
        // 25 recipes, ten in a row, two rows show.
        let grid = GridPlace { first: [30.0, 440.0], wide: 10, count: 25, list: [440.0, 528.0], view: 0.0 };
        press(&mut k, FIND);
        assert!(!k.finds(), "there is no window");
        press(&mut k, CRAFT);
        assert_eq!((k.asks_crafting(), k.asks_crafting()), (true, false));
        k.slot = 12;
        k.recipes(Some(grid), Some(3));
        assert_eq!((k.recipe(), k.lies(k.slot)), (Some((3, 0.0)), ([162.0, 440.0], 44.0)));
        // One, and ten; nothing else of the bag's.
        press(&mut k, ACT);
        k.key("LeftShift", true, false, false);
        press(&mut k, ACT);
        k.key("LeftShift", false, false, false);
        assert_eq!((k.makes(), k.moves(), k.buttons()), (vec![(3, 1), (3, 10)], vec![], [false; 2]));
        // Down past what shows: it scrolls, and the highlight stays inside the list.
        walk(&mut k, bits::IN_DOWN);
        walk(&mut k, bits::IN_DOWN);
        assert_eq!((k.recipe(), k.lies(k.slot).0), (Some((23, 44.0)), [162.0, 484.0]));
        // The next draw has scrolled.
        k.recipes(Some(GridPlace { first: [30.0, 396.0], view: 44.0, ..grid }), Some(23));
        assert_eq!((k.recipe(), k.lies(k.slot).0), (Some((23, 44.0)), [162.0, 484.0]));
        walk(&mut k, bits::IN_RIGHT);
        walk(&mut k, bits::IN_RIGHT);
        assert_eq!(k.recipe().unwrap().0, 20, "after the last one the first of the row");
        walk(&mut k, bits::IN_LEFT);
        assert_eq!(k.recipe().unwrap().0, 24);
        // Below the last row the bag begins anew.
        walk(&mut k, bits::IN_DOWN);
        assert_eq!(k.slot, 4);
        press(&mut k, OTHER);
        k.frame(true, 0, now);
        assert_eq!(k.recipe().unwrap().0, 24, "and back to where it was");
        press(&mut k, "D7");
        assert_eq!((k.slot, k.swaps()), (6, vec![]));
        // From the last row of the bag to the recipes and back.
        k.recipes(Some(grid), None);
        k.slot = 42;
        walk(&mut k, bits::IN_DOWN);
        assert_eq!(k.recipe().unwrap().0, 2);
        walk(&mut k, bits::IN_UP);
        assert_eq!(k.slot, 42);
        // A search begins at the first, and fewer are found.
        k.slot = RECIPES + 9;
        press(&mut k, FIND);
        assert_eq!((k.finds(), k.recipe()), (true, Some((0, 0.0))));
        k.key(ACT, true, false, true);
        assert!(k.makes().is_empty(), "a letter of the search");
        k.slot = RECIPES + 9;
        k.recipes(Some(GridPlace { count: 0, ..grid }), None);
        assert_eq!(k.recipe().unwrap().0, 0);
        k.recipes(None, None);
        assert!(k.slot < CHEST && k.recipe().is_none());
    }

    #[test]
    fn the_categories_and_the_letters_of_the_recipes() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        // 45 recipes, ten in a row; the rows 1 and 2 show whole.
        let grid = GridPlace { first: [30.0, 396.0], wide: 10, count: 45, list: [440.0, 528.0], view: 44.0 };
        assert_eq!(grid_shown(&grid), (1, 2));
        assert_eq!(grid_shown(&GridPlace { view: 50.0, ..grid }), (2, 1));
        k.recipes(Some(grid), Some(14));
        press(&mut k, CHOOSE);
        assert_eq!(k.highlight(now, false, false).unwrap().labels.unwrap().grid, Some(grid));
        // 20 show: more than there are letters for recipes, but the first ones have one each.
        assert_eq!(grid_cells(&grid), (10, 20));
        press(&mut k, RECIPE_HINTS[12]);
        assert_eq!((k.recipe(), k.makes(), k.choosing()), (Some((22, 44.0)), vec![], false), "it only goes there");
        // The categories have the other letters; without `CHOOSE` they are none.
        press(&mut k, CHOOSE);
        press(&mut k, CATEGORY_HINTS[10]);
        assert_eq!((k.category(), k.category(), k.choosing(), k.recipe().unwrap().0), (Some(10), None, false, 0));
        press(&mut k, CATEGORY_HINTS[8]);
        assert_eq!(k.category(), None);
        assert!(HINTS.iter().all(|h| RECIPE_HINTS.contains(h) != CATEGORY_HINTS.contains(h)));
        // Those of the bag's buttons do not press them.
        press(&mut k, CHOOSE);
        press(&mut k, BAG_KEYS[1]);
        assert_eq!((k.orders(), k.choosing(), k.recipe().unwrap().0), (vec![], false, 10 + RECIPE_HINTS.iter().position(|h| *h == BAG_KEYS[1]).unwrap()));
        // More than there are letters: the last ones have two, and all are different.
        let many = GridPlace { first: [30.0, 440.0], count: 100, list: [440.0, 660.0], view: 0.0, ..grid };
        assert_eq!(grid_cells(&many), (0, 50));
        let mut all: Vec<_> = (0..50).map(|n| grid_hint(n, 50, 26)).collect();
        assert_eq!((all[0], all[24], all[25], all[49]), ((0, None), (24, None), (25, Some(0)), (25, Some(24))));
        all.dedup();
        assert_eq!((all.len(), grid_hint(25, 26, 26), grid_hint(675, 676, 26)), (50, (25, None), (25, Some(25))));
        k.recipes(Some(many), None);
        // 12 have one letter. Between the two of the others no category is chosen.
        ["Space", RECIPE_HINTS[12], CATEGORY_HINTS[0], RECIPE_HINTS[3]].map(|n| press(&mut k, n));
        assert_eq!((k.recipe().unwrap().0, k.choosing(), k.category()), (15, false, None));
        // A number is the hotbar's, also after the first of two.
        ["Space", RECIPE_HINTS[12], "D1"].map(|n| press(&mut k, n));
        assert_eq!((k.slot, k.recipe(), k.swaps()), (0, None, vec![]));
        k.other_side();
        press(&mut k, "E");
        assert_eq!((k.tab(), k.tab(), k.recipe().unwrap().0), (Some(true), None, 0));
        press(&mut k, "Q");
        assert_eq!((k.tab(), k.choosing()), (Some(false), false));
        // In the bag they are rows.
        k.other_side();
        press(&mut k, "Q");
        assert_eq!((k.tab(), k.choosing()), (None, true));
    }

    #[test]
    fn what_is_worn_is_walked_on_and_taken_off() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        k.gear(&[], false);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        let walk = |k: &mut KeyboardMode, key: u32| {
            k.frame(true, key, now);
            k.frame(true, 0, now);
        };
        let of = |context: i32, slot: usize, position: [i32; 2]| EquipSlotPos { context, slot, position };
        // Two rows of the armor's page: what protects, what only shows, the dyes.
        let armor = [of(8, 0, [900, 174]), of(8, 1, [900, 221]), of(9, 10, [853, 174]), of(9, 11, [853, 221]), of(12, 0, [806, 174]), of(12, 1, [806, 221])];
        let others = [of(19, 0, [900, 174]), of(20, 1, [900, 221])];
        k.slot = 12;
        // The page of the houses showed.
        press(&mut k, WEAR);
        assert_eq!((k.page(), k.slot), (Some(0), 12));
        k.gear(&armor, false);
        assert_eq!((k.slot, k.lies(k.slot).0), (GEAR, [900.0, 174.0]));
        walk(&mut k, bits::IN_LEFT);
        walk(&mut k, bits::IN_DOWN);
        assert_eq!(k.slot, GEAR + 3);
        walk(&mut k, bits::IN_DOWN);
        assert_eq!(k.slot, GEAR + 2, "over the edge");
        walk(&mut k, bits::IN_RIGHT);
        walk(&mut k, bits::IN_RIGHT);
        assert_eq!(k.slot, GEAR + 4);
        // With an item in the hand G is a click, which puts it on; without one it takes off.
        k.gear(&armor, true);
        press(&mut k, HANDS[0]);
        assert_eq!((k.buttons(), k.acts()), ([true, false], false));
        k.key(HANDS[0], false, false, false);
        k.buttons();
        k.gear(&armor, false);
        press(&mut k, HANDS[0]);
        assert_eq!((k.buttons(), k.acts()), ([true, false], true));
        // Off it goes by a click with Shift, and by nothing else.
        k.buttons();
        press(&mut k, ACT);
        assert_eq!((k.buttons(), k.acts(), k.moves(), k.deals(), k.makes()), ([true, false], true, vec![], vec![], vec![]));
        k.buttons();
        k.key("LeftControl", true, false, false);
        press(&mut k, ACT);
        k.key("LeftControl", false, false, false);
        assert_eq!((k.buttons(), k.trash()), ([false; 2], vec![]));
        press(&mut k, "E");
        assert_eq!(k.page(), Some(2));
        k.gear(&others, false);
        assert_eq!(k.slot, GEAR);
        press(&mut k, "Q");
        assert_eq!(k.page(), Some(0));
        // Back where it was in the bag.
        press(&mut k, WEAR);
        k.frame(true, 0, now);
        assert_eq!((k.slot, k.page()), (12, None));
        press(&mut k, WEAR);
        k.gear(&armor, false);
        assert!(k.slot >= GEAR);
        k.frame(false, 0, now);
        k.frame(true, 0, now);
        assert_eq!(k.slot, 12, "the bag begins in the bag");
        // The same key puts on in the bag; with Shift, or on what cannot be worn, it is the hand.
        k.buttons();
        k.bag(|s| s == 12);
        press(&mut k, HANDS[0]);
        assert_eq!((k.uses(), k.buttons()), (vec![[0, 12]], [false; 2]));
        press(&mut k, "LeftShift");
        press(&mut k, HANDS[0]);
        k.key(HANDS[0], false, false, false);
        k.key("LeftShift", false, false, false);
        assert_eq!((k.uses(), k.buttons()), (vec![], [true, false]));
        k.buttons();
        k.bag(|_| false);
        press(&mut k, HANDS[0]);
        k.key(HANDS[0], false, false, false);
        assert_eq!((k.uses(), k.buttons()), (vec![], [true, false]));
        k.buttons();
        // After Space the tab of the equipment has a letter, there every slot has one, and the tab leads back to the armor.
        press(&mut k, CHOOSE);
        assert!(!k.highlight(now, false, false).unwrap().labels.unwrap().gear);
        press(&mut k, WEAR);
        assert_eq!((k.page(), k.choosing()), (Some(2), false));
        k.gear(&others, false);
        let h = k.highlight(now, false, false).unwrap();
        assert_eq!((k.slot, h.slot, h.cell), (GEAR, Some((19, 0)), false), "yellow as in the bag");
        ["Space", GEAR_HINTS[1]].map(|n| press(&mut k, n));
        assert_eq!((k.slot, k.choosing(), k.buttons()), (GEAR + 1, false, [false; 2]));
        press(&mut k, USE);
        assert_eq!((k.buttons(), k.acts(), k.uses()), ([true, false], true, vec![]));
        k.buttons();
        press(&mut k, CHOOSE);
        assert!(k.highlight(now, false, false).unwrap().labels.unwrap().gear);
        press(&mut k, WEAR);
        assert_eq!(k.page(), Some(0));
        k.gear(&armor, false);
        k.slot = 12;
        // Tab goes through all menus: the bag, the window that is open, the armor, the equipment, the houses, the bag.
        let heads = [HeadIcon { head: 0, slot: -1, at: [900, 174] }, HeadIcon { head: 1, slot: 7, at: [900, 221] }, HeadIcon { head: 2, slot: 9, at: [852, 175] }];
        let tab = |k: &mut KeyboardMode| {
            k.key(OTHER, true, false, false);
            k.frame(true, 0, now);
        };
        tab(&mut k);
        assert!(k.slot >= GEAR && k.page().is_none());
        tab(&mut k);
        assert_eq!(k.page(), Some(2));
        k.gear(&others, false);
        k.houses(&[]);
        assert_eq!(k.slot, GEAR);
        tab(&mut k);
        assert_eq!(k.page(), Some(1));
        k.gear(&[], false);
        k.houses(&heads);
        assert_eq!((k.slot, k.house(), k.in_bag), (HOUSES, Some(0), 12));
        // Whether the room is good; who moves in and out; no head sticks to the pointer.
        press(&mut k, ACT);
        press(&mut k, HANDS[1]);
        walk(&mut k, bits::IN_LEFT);
        assert_eq!(k.slot, HOUSES + 2, "nearly the same row");
        walk(&mut k, bits::IN_RIGHT);
        walk(&mut k, bits::IN_DOWN);
        press(&mut k, HANDS[0]);
        press(&mut k, HANDS[1]);
        assert_eq!((k.homes(), k.buttons()), (vec![(-1, false), (7, false), (7, true)], [false; 2]));
        ["Space", GEAR_HINTS[2]].map(|n| press(&mut k, n));
        assert_eq!((k.slot, k.homes()), (HOUSES + 2, vec![]));
        tab(&mut k);
        assert_eq!(k.slot, 12);
        ["Space", HOUSE].map(|n| press(&mut k, n));
        assert_eq!(k.page(), Some(1));
        k.houses(&heads);
        assert_eq!(k.slot, HOUSES + 2);
        // The other page is there again, with a chest that is open.
        k.houses(&[]);
        k.window(Some((7, 40)), 0);
        tab(&mut k);
        assert_eq!((k.slot, k.page()), (CHEST, Some(0)));
        k.gear(&armor, false);
        assert!(k.worn());
        k.other_side();
        assert_eq!(k.slot, 12);
        tab(&mut k);
        assert_eq!(k.slot, CHEST);
    }

    #[test]
    fn the_tinkerer_reforges_once_for_each_press() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        let of = |prefix: u8| Some(ItemRecord { type_: 4, stack: 1, prefix, ..ItemRecord::new_item() });
        let none = Some(ItemRecord::new_item());
        k.forge(none, now);
        k.slot = 12;
        // Into the window it goes by a click with Shift, never to the hotbar.
        press(&mut k, ACT);
        assert_eq!((k.buttons(), k.acts(), k.moves()), ([true, false], true, vec![]));
        assert_eq!(k.slot, 12, "not before it lies there");
        k.forge(of(1), Instant::now());
        assert_eq!((k.slot, k.context(k.slot), k.lies(k.slot).0), (FORGE, (5, 0), [50.0, 270.0]));
        assert_eq!((k.reforges(), k.buttons()), (false, [false; 2]), "nothing costs money yet");
        press(&mut k, ACT);
        k.key(ACT, true, true, false);
        assert_eq!((k.reforges(), k.reforges(), k.buttons()), (true, false, [false; 2]), "held it is once");
        k.forge(of(2), now);
        assert_eq!(k.slot, FORGE);
        k.key("LeftControl", true, false, false);
        press(&mut k, ACT);
        k.key("LeftControl", false, false, false);
        assert!(!k.reforges());
        // Out again, and back into the bag.
        press(&mut k, HANDS[0]);
        assert_eq!((k.buttons(), k.acts(), k.reforges()), ([true, false], true, false));
        k.forge(none, now);
        assert_eq!(k.slot, 12);
        // On foot, and the window closes.
        k.slot = 43;
        k.step(bits::IN_DOWN);
        assert_eq!(k.slot, FORGE);
        k.step(bits::IN_UP);
        k.step(bits::IN_DOWN);
        k.forge(None, now);
        assert_eq!(k.slot, 40);
    }

    #[test]
    fn what_can_be_put_on_is_known() {
        let of = |change: &dyn Fn(&mut ItemRecord)| {
            let mut i = ItemRecord::new_item();
            (i.type_, i.stack) = (1, 1);
            change(&mut i);
            wearable(&i)
        };
        assert!(!of(&|_| {}), "a tool");
        assert!(of(&|i| i.head_slot = 3) && of(&|i| i.accessory = 1) && of(&|i| i.dye = 1) && of(&|i| i.mount_type = 2));
        assert!(!of(&|i| (i.accessory, i.stack) = (1, 2)) && !of(&|i| (i.accessory, i.type_) = (1, 0)));
        assert!(GEAR_HINTS.iter().all(|h| HINTS.contains(h) && *h != WEAR));
    }

    #[test]
    fn a_key_turns_the_rows() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        let tap = |k: &mut KeyboardMode, name: &str| [true, false].map(|down| k.key(name, down, false, false));
        // In the world; Tab stays the map's, with Shift too.
        k.key("LeftShift", true, false, false);
        tap(&mut k, OTHER);
        k.key("LeftShift", false, false, false);
        assert!(!k.turns(true));
        tap(&mut k, SWAP);
        assert_eq!((k.turns(true), k.turns(true)), (true, false), "once");
        // With the mode off nothing, also not later.
        tap(&mut k, SWAP);
        assert_eq!((k.turns(false), k.turns(true)), (false, false));
        // With a chest open the highlight stays on its side.
        k.frame(true, 0, now);
        k.window(Some((7, 40)), 0);
        tap(&mut k, SWAP);
        k.frame(true, 0, now);
        assert_eq!((k.turns(true), k.slot), (true, CHEST));
        // Not while something is written.
        k.key(SWAP, true, false, true);
        assert!(!k.turns(true));
    }

    #[test]
    fn a_key_uses_what_is_under_the_highlight() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.key(USE, true, false, false);
        k.frame(true, 0, now);
        assert!(k.uses().is_empty(), "the bag was closed");
        k.slot = 23;
        k.key(USE, true, false, false);
        k.key(USE, true, true, false);
        k.key(USE, true, false, true);
        assert_eq!(k.uses(), [[0, 23]], "one press, once; not while something is written");
        for slot in [COINS, AMMO, TRASH, BUTTONS] {
            k.slot = slot;
            k.key(USE, true, false, false);
        }
        assert_eq!(k.uses(), [[1, COINS as i32], [2, AMMO as i32]]);
        k.window(Some((7, 40)), 0);
        k.slot = CHEST + 4;
        k.key(USE, true, false, false);
        assert_eq!(k.uses(), [[3, 4]]);
        k.window(Some((SHOP, 40)), 0);
        k.slot = CHEST + 4;
        k.key(USE, true, false, false);
        assert!(k.uses().is_empty(), "nothing of the shop");
    }

    #[test]
    fn alt_marks_a_favourite() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        k.slot = 12;
        press(&mut k, "LeftAlt");
        press(&mut k, ACT);
        assert_eq!((k.marks(), k.moves().is_empty(), k.buttons()), (vec![[0, 12]], true, [false; 2]), "and it does not move");
        // Nothing is sold with it, and a chest has none.
        k.window(Some((SHOP, 40)), 0);
        press(&mut k, ACT);
        assert_eq!((k.marks(), k.deals().is_empty()), (vec![[0, 12]], true));
        k.window(Some((7, 40)), 0);
        press(&mut k, ACT);
        assert_eq!((k.marks().is_empty(), k.buttons()), (true, [false; 2]));
        k.window(None, 0);
        k.key("LeftAlt", false, false, false);
        press(&mut k, ACT);
        assert_eq!((k.marks().is_empty(), k.moves()), (true, vec![12]));
    }

    #[test]
    fn control_puts_into_the_trash() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        k.slot = 12;
        press(&mut k, "LeftControl");
        press(&mut k, ACT);
        assert_eq!((k.trash(), k.moves().is_empty(), k.buttons()), (vec![[0, 12]], true, [false; 2]));
        // With a shop nothing, out of a chest nothing.
        k.window(Some((SHOP, 40)), 0);
        press(&mut k, ACT);
        assert!(k.trash().is_empty() && k.deals().is_empty());
        k.window(Some((7, 40)), 0);
        press(&mut k, ACT);
        assert_eq!((k.trash().is_empty(), k.buttons()), (true, [false; 2]));
        k.window(None, 0);
        // With both it is only marked. What was held when the window lost the keys is held no longer.
        press(&mut k, "LeftAlt");
        press(&mut k, ACT);
        assert_eq!((k.trash().is_empty(), k.marks()), (true, vec![[0, 12]]));
        k.let_go();
        press(&mut k, ACT);
        assert_eq!((k.trash().is_empty(), k.moves()), (true, vec![12]));
    }

    #[test]
    fn the_trash_is_under_the_last_column() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        let go = |k: &mut KeyboardMode, key: u32| {
            k.frame(true, 0, now);
            k.frame(true, key, now).0.unwrap()
        };
        k.frame(true, 0, now);
        // Without a chest, with one, and with a shop: from the last slot down, on to the hotbar, and the same way back.
        for (chest, last) in [(None, SLOTS - 1), (Some((7, 40)), CHEST + 39), (Some((SHOP, 40)), CHEST + 39)] {
            k.window(chest, 0);
            k.slot = last;
            let way = [bits::IN_DOWN, bits::IN_DOWN, bits::IN_UP, bits::IN_LEFT, bits::IN_UP].map(|key| go(&mut k, key));
            assert_eq!(way, [TRASH, WIDE - 1, TRASH, TRASH, last]);
            // The key takes it back: a click with Shift; it sells, moves and throws away nothing.
            k.slot = TRASH;
            k.key(ACT, true, false, false);
            assert_eq!((k.buttons(), k.acts(), k.context(TRASH)), ([true, false], true, (6, 0)));
            assert!(k.deals().is_empty() && k.moves().is_empty());
            k.key("LeftControl", true, false, false);
            k.key(ACT, true, false, false);
            k.key("LeftControl", false, false, false);
            assert_eq!((k.buttons(), k.trash().is_empty()), ([false; 2], true));
        }
        k.taken_from(6, 0);
        assert_eq!(k.from, None);
    }

    #[test]
    fn the_bag_has_keys_for_its_buttons_and_the_line_says_what_fits() {
        let now = Instant::now();
        let mut k = KeyboardMode::default();
        k.frame(true, 0, now);
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        let line = |k: &KeyboardMode, typing, hand| k.highlight(now, typing, hand).unwrap().line.into_iter().filter(|l| !l.0.is_empty()).collect::<Vec<_>>();
        ["K", "T", "Space", "T"].map(|n| press(&mut k, n));
        assert_eq!((k.orders(), k.choosing()), (vec![Order::Stack, Order::Sort, Order::Sort], false));
        k.slot = 3;
        let bag = line(&k, false, false);
        assert_eq!((bag.len(), bag[0], bag[1], bag[13]), (14, ("I", "To bag"), (USE, "Use"), ("Esc", "Close")), "all fit");
        k.slot = 13;
        assert_eq!((line(&k, false, false)[0], line(&k, false, true)[0]), (("I", "To hotbar"), ("G O", "Put down")));
        // With a chest K and T are its options, with Shift T is the bag's; the name takes all keys.
        k.window(Some((7, 40)), 0);
        press(&mut k, "T");
        assert!(k.orders().is_empty());
        press(&mut k, "LeftShift");
        press(&mut k, "T");
        assert_eq!((k.orders(), k.clicks.len()), (vec![Order::Sort], 1));
        k.key("LeftShift", false, false, false);
        assert_eq!((line(&k, false, false)[0], line(&k, true, false).len()), (("I", "To bag"), 2));
        k.slot = 13;
        assert_eq!((line(&k, false, false)[0], line(&k, false, false).last().copied()), (("I", "To chest"), Some(("Esc", "Close"))));
        // A shop: sold here, bought there; no order to the bag.
        k.window(Some((SHOP, 40)), 0);
        press(&mut k, "T");
        assert_eq!((k.orders().is_empty(), line(&k, false, false)[0]), (true, ("I", "Sell")));
        k.slot = COINS;
        assert!(line(&k, false, false).iter().all(|l| l.0 != "I"));
        k.slot = CHEST;
        assert_eq!(line(&k, false, false)[0], ("I", "Buy"));
        press(&mut k, CHOOSE);
        assert_eq!((line(&k, false, false)[0].0, line(&k, false, false)[1].1), ("Letter", "Go there"));
        // The mouse leads: no keys.
        k.leads = false;
        assert!(line(&k, false, false).is_empty());
    }

    #[test]
    fn what_can_be_used_is_found() {
        let mut w = trs_world::World::new(60, 40);
        let mut put = |x: i32, ty: u16, size: [i32; 2], style: i16| {
            for (i, j) in (0..size[0]).flat_map(|i| (0..size[1]).map(move |j| (i, j))) {
                let t = w.tile_mut(x + i, 20 + j);
                (t.tile_type, t.frame_x, t.frame_y) = (ty, style * 36 + i as i16 * 18, j as i16 * 18);
                t.set_active(true);
            }
        };
        // Two chests side by side whose pictures go on from one to the other, a campfire (its size is not in the list), and dirt.
        put(26, 21, [2, 2], 0);
        put(28, 21, [2, 2], 1);
        put(32, 215, [3, 2], 0);
        put(31, 0, [1, 2], 0);
        let mut got = furniture(&w, [29.0 * 16.0, 19.0 * 16.0], [20.0, 42.0]);
        got.sort_by(|a, b| a.corner[0].total_cmp(&b.corner[0]));
        assert_eq!(got.iter().map(|t| (t.what, t.size)).collect::<Vec<_>>(), [
            (What::Tile([26, 20]), [32.0, 32.0]),
            (What::Tile([28, 20]), [32.0, 32.0]),
            (What::Tile([32, 20]), [48.0, 32.0]),
        ]);
        assert_eq!(got[0].at, [27.0 * 16.0 + 8.0, 20.0 * 16.0 + 8.0], "its nearest tile");
        assert!(furniture(&w, [10.0 * 16.0, 19.0 * 16.0], [20.0, 42.0]).is_empty());
    }

    #[test]
    fn a_letter_uses_a_thing_in_the_world() {
        let mut k = KeyboardMode::default();
        let thing = |n: i32, far: f32| Thing { what: What::Npc(n, false), corner: [far, 0.0], size: [18.0, 40.0], at: [0.0; 2], far };
        let press = |k: &mut KeyboardMode, name: &str| k.key(name, true, false, false);
        let all = || Some(vec![thing(1, 50.0), thing(2, 10.0)]);
        k.things(all());
        assert!(!k.picks() && k.hints().is_empty());
        press(&mut k, OPEN);
        assert!(k.asks());
        k.things(all());
        assert_eq!(k.hints().iter().map(|h| (h.0, h.1.what)).collect::<Vec<_>>(), [("F", What::Npc(2, false)), ("D", What::Npc(1, false))], "the nearest first");
        // One walks past the other: the letters stay with them. Who leaves loses his.
        k.things(Some(vec![thing(1, 5.0), thing(2, 10.0)]));
        assert_eq!((k.hints()[1].0, k.hints()[1].1.far), ("D", 5.0));
        press(&mut k, "D");
        assert_eq!((k.picked().map(|t| t.what), k.picked(), k.hints().len(), k.picks()), (Some(What::Npc(1, false)), None, 0, true), "the key is still down");
        k.key("D", false, false, false);
        assert!(!k.picks());
        // Another key ends it, Escape too, and so does a window.
        for end in 0..3 {
            press(&mut k, OPEN);
            k.things(all());
            match end {
                0 => press(&mut k, "H"),
                1 => assert!({ press(&mut k, "Escape"); k.no_choice() }),
                _ => k.things(None),
            }
            assert!(!k.picks() && k.picked().is_none());
        }
        // With Shift it is for the icons of the effects.
        press(&mut k, "LeftShift");
        press(&mut k, OPEN);
        k.key("LeftShift", false, false, false);
        assert!(k.on_buffs());
        k.things(Some(buffs(&[5, 64, 0, 20])));
        assert_eq!(k.hints().iter().map(|h| (h.0, h.1.what, h.1.corner)).collect::<Vec<_>>(), [("F", What::Buff(5), [32.0, 76.0]), ("D", What::Buff(64), [70.0, 76.0]), ("S", What::Buff(20), [108.0, 76.0])]);
        press(&mut k, "D");
        assert_eq!(k.picked().map(|t| t.what), Some(What::Buff(64)));
        k.key("D", false, false, false);
        // The options of a talk, from left to right.
        press(&mut k, OPEN);
        assert!(!k.on_buffs());
        k.things(Some(talk(&[(7, [30, 100, 40, 22]), (3, [100, 100, 40, 22])])));
        press(&mut k, "D");
        assert_eq!(k.picked().map(|t| t.what), Some(What::Talk(3)));
        k.key("D", false, false, false);
        press(&mut k, OPEN);
        k.things(Some(vec![]));
        assert!(!k.picks(), "nothing is there");
    }

    #[test]
    fn the_worlds_keys_do_nothing_in_a_window() {
        let all = for_a_window((u32::MAX, u32::MAX));
        for key in WALK.into_iter().chain([bits::IN_JUMP, bits::IN_HOOK, bits::IN_MOUNT, bits::IN_QUICK_HEAL, bits::IN_THROW, bits::IN_MAP_STYLE]) {
            assert_eq!(all.0 & key, 0);
        }
        assert_eq!((all.0 & bits::IN_INV != 0, all.1 & bits::REQ_QUICK_BUFF, all.1 & bits::REQ_SHIFT_HELD != 0), (true, 0, true));
    }
}
