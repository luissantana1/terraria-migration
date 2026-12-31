//! Plan 82, 14a: the mods in the folder `Mods`, read once when a game with mods starts (`manage`: which games are that).
//!
//! ```text
//! Mods/<any folder>/mod.toml        name = "test", version = "1.0", needs = ["other"]; for the menu: title, author, description
//!                  /items.toml      [[item]] name = "blade", like = "CopperShortsword", title = "…", tooltip = "…", damage = 40, …
//!                  /….toml          what it changes in vanilla (14b): see `content`
//!                  /projectiles.toml, /buffs.toml, /npcs.toml     [[projectile]], [[buff]] and [[npc]]: see `read_projectile`, `read_buff`, `read_npc`
//!                  /equipment.toml, /mounts.toml     sets, kinds of damage, prefixes and mounts: see `gear`
//!                  /tiles.toml      [[tile]] and [[wall]]: see `read_tile`
//!                  /biomes.toml     [[biome]]: see `biomes`
//!                  /Images/blade.png                 the picture of its item, projectile or buff of that name
//!                  /Sounds/zap.wav                   a sound (16-bit PCM), for `use_sound` and its code
//!                  /Music/embers.wav                 a track, for a biome's `music` and its code (16-bit PCM; it begins anew at its end)
//!                  /Shaders/heat.screen.glsl, /Shaders/ash.sky.glsl       see `trs_shader`
//!                  /settings.toml, /talks.toml       what a player can set, keys, and buttons in talks: see `settings`
//!                  /world.toml      no_passes = ["Pots"]: passes of vanilla's generator a new world is made without
//!                  /Replace/Images/Item_1.png, /Replace/Sounds/Item_1.wav     in the place of vanilla's file of that name
//!                  /mod.wasm                         its code: see `wasm`
//! Mods/disabled.txt                 the names of mods that stay out, one a line
//! Mods/last-load.txt                written at each start: what was loaded, and why something was not
//! ```
//!
//! A mod with a mistake stays out whole, with the reason; the game goes on. The numbers of the items follow vanilla's, in the order of loading, so they
//! are no name: what is saved is called `mod:item`.

use super::content::{sets_of, npc_field, projectile_field, when_of, Content, Reader, Values, When};
use crate::state::{buff_id, buff_id_sets, npcid_sets, projectile_id_sets, item_id, npc, npcid, projectile, projectile_id, tile_id, wall_id};
use super::manage::{self, Seen, State};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT;
use terraria_rs::item_record::ItemRecord;
use terraria_rs::projectile::PROJECTILE_TYPES;
use toml::{Table, Value};

#[derive(Debug)]
pub struct Item {
    pub key: String,
    /// The item of vanilla whose values it starts with.
    pub like: i32,
    pub title: String,
    pub tooltip: String,
    /// Its own picture and its size.
    pub image: Option<(PathBuf, (i32, i32))>,
    /// `frames`, `frame_time` and `frames_back`: how many it has, how long each is shown (0: the first stays), and whether it goes back the same way.
    pub frames: [i32; 3],
    /// `hold = [-5, 0]`: where it is held when it is used like a gun, from where vanilla would hold it.
    pub hold: [i32; 2],
    changes: Vec<(String, Value)>,
    pub worn: Vec<super::gear::Worn>,
    /// How long its wings carry, if they have a picture of their own.
    pub wing_time: Option<i32>,
    /// `groups`, `sets` and `research`, `equip`, and the names of projectiles, buffs and sounds: read when it has a number.
    lists: Table,
}

/// A mod's projectile. It is made as `like` and behaves like it, but for its own values and code.
#[derive(Debug)]
pub struct Projectile {
    pub key: String,
    pub like: i32,
    pub title: String,
    pub image: Option<(PathBuf, (i32, i32))>,
    /// Its picture has so many, one below the other. `frame_time`: ticks for each; 0: they do not go by themselves.
    pub frames: i32,
    pub frame_time: i32,
    /// Drawn as bright as it is, also in the dark.
    pub glow: bool,
    /// `[mode, length]` of vanilla's `TrailingMode` and `TrailCacheLength`: which old places it remembers, and how many.
    pub trail: Option<(i32, i32)>,
    /// Where it stands in vanilla's lists of kinds, but for where its `like` does.
    pub sets: Values,
    pub changes: Values,
}

/// A mod's buff. What it does is its code's (`buff_NAME_player`, `buff_NAME_npc`).
#[derive(Debug)]
pub struct Buff {
    pub key: String,
    /// The one whose lists it stands in and whose picture it has without an own one.
    pub like: i32,
    pub title: String,
    pub tooltip: String,
    pub image: Option<(PathBuf, (i32, i32))>,
    /// A debuff cannot be clicked away.
    pub debuff: Option<bool>,
    /// Gone when the player leaves the world.
    pub no_save: Option<bool>,
    pub no_time: Option<bool>,
    pub sets: Values,
}

/// A mod's NPC (14c-2). It is made as `like` and does what that one does, but for its own values and code; what it drops is its own only.
#[derive(Debug)]
pub struct Npc {
    pub key: String,
    pub like: i32,
    pub title: String,
    pub image: Option<(PathBuf, (i32, i32))>,
    /// `Images/NAME_head.png`: for the map, the boss's bar and the housing window.
    pub head: Option<(PathBuf, (i32, i32))>,
    /// 0: its picture has the frames of `like` and moves like it. Else so many one below the other, `frame_time` ticks each.
    pub frames: i32,
    pub frame_time: i32,
    pub glow: bool,
    /// When it dies, the mark of its name is set in the world.
    pub boss: bool,
    pub spawn: Option<Spawn>,
    /// Of a townsperson: when it may move in (`arrives`; `None`: by its code only), what it can be called and what it says.
    pub arrives: Option<Arrives>,
    pub names: Vec<String>,
    pub chat: Vec<String>,
    /// The item that is its banner: one for each fifty of them, and with it near, players do better against them.
    banner: Option<String>,
    pub attack: Option<super::npcs::Attack>,
    /// `hit_sound` and `death_sound`: names as for the `use_sound` of an item.
    sounds: [Option<String>; 2],
    /// As a projectile has it.
    pub trail: Option<(i32, i32)>,
    /// Where it stands in vanilla's lists of kinds, but for where its `like` does.
    pub sets: Values,
    pub changes: Values,
}

#[derive(Debug, PartialEq)]
pub enum Arrives {
    Always,
    When(When),
}

/// In the place of what vanilla would let appear: `chance` out of each time, where all of `places` are so.
#[derive(Debug)]
pub struct Spawn {
    pub chance: (i32, i32),
    pub places: Vec<String>,
    pub when: Option<When>,
}

/// What `where` knows (`apply::is_so`).
pub const PLACES: [&str; 24] = [
    "forest", "surface", "sky", "underground", "cavern", "underworld", "corruption", "crimson", "hallow", "jungle", "snow", "desert", "beach", "dungeon",
    "glowing_mushroom", "graveyard", "meteor", "underground_desert", "water", "day", "night", "rain", "blood_moon", "eclipse",
];

/// A mod's tile (14c-3a): a block, or a piece of furniture when `like` is one. It has its own number in the world and stands in vanilla's lists where `like`
/// stands. In a world's file it is `like` (`saves`).
#[derive(Debug)]
pub struct Tile {
    /// It needs nothing under it.
    pub floating: bool,
    /// One can stand on it, as on a table.
    pub stand_on: bool,
    /// So many pictures side by side belong to one style; the styles lie below each other.
    pub style_frames: i32,
    pub key: String,
    pub like: i32,
    pub title: String,
    /// Its own number of tiles, where that is not the one of `like`: it stands on the ground.
    pub size: Option<(i32, i32)>,
    /// Laid out as the picture of `like`.
    pub image: Option<(PathBuf, (i32, i32))>,
    /// The pickaxe it needs, in the place of what `like` needs.
    pub min_pick: Option<i32>,
    /// So many times as long to dig.
    pub hardness: f32,
    pub light: Option<[f32; 3]>,
    pub light_below: i32,
    pub glow: Option<PathBuf>,
    /// It carries players to other pylons, and its crystal and its sign on the map.
    pub pylon: Option<super::pylons::Pylon>,
    pub crystal: Option<(PathBuf, (i32, i32))>,
    pub sign: Option<PathBuf>,
    /// What it leaves, by its name; `none`: nothing. Without the word: the item that places it.
    drop: Option<String>,
    /// Of a door that is shut: the tile it is when it is open.
    open: Option<String>,
    pub ore: Option<Ore>,
}

/// Veins in a new world.
#[derive(Debug)]
pub struct Ore {
    /// For each 100,000 tiles of the world (vanilla's copper: 6 near the surface, 8 and 20 below).
    pub veins: f64,
    /// Between which of `DEPTHS`.
    pub depth: (usize, usize),
    /// How wide and how long a vein is (`OreRunner`), each from and to.
    pub size: (i32, i32),
    pub length: (i32, i32),
    /// Also into worlds that are there already.
    pub old_worlds: bool,
}
pub const DEPTHS: [&str; 5] = ["sky", "surface", "rock", "underworld", "bottom"];

#[derive(Debug)]
pub struct Wall {
    pub key: String,
    pub like: i32,
    pub image: Option<(PathBuf, (i32, i32))>,
    drop: Option<String>,
}

/// What a name is the name of: an item and a projectile may have the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Item,
    Projectile,
    Buff,
    Sound,
    Npc,
    Tile,
    Wall,
    Class,
    Prefix,
    Set,
    Mount,
    Music,
}

/// The mods' sounds are kinds of `SoundID` of their own, from this number on.
use terraria_rs::item::modded::ModShader;
pub use terraria_rs::item::modded::{FIRST_MUSIC, FIRST_SOUND, VANILLA_BUFFS, VANILLA_NPCS, VANILLA_TILES, VANILLA_WALLS};

impl Item {
    /// Makes the values of `like` its own.
    pub fn change(&self, r: &mut ItemRecord) {
        for (name, v) in &self.changes {
            field(r, name, v).expect("checked when it was read");
        }
    }
}

#[derive(Debug)]
pub struct Mod {
    pub name: String,
    pub version: String,
    needs: Vec<String>,
    items: Vec<Item>,
    projectiles: Vec<Projectile>,
    buffs: Vec<Buff>,
    npcs: Vec<Npc>,
    tiles: Vec<Tile>,
    walls: Vec<Wall>,
    biomes: Vec<super::biomes::Biome>,
    settings: Vec<super::settings::Setting>,
    keys: Vec<super::settings::Key>,
    talks: Vec<super::settings::Talk>,
    /// `mod:name` and the file.
    music: Vec<(String, PathBuf)>,
    pictures: Vec<(String, PathBuf)>,
    shaders: Vec<ModShader>,
    no_passes: Vec<String>,
    /// Of what its files say and of its code: two computers that play together must have the same (`wire::version`).
    pub print: u32,
    gear: super::gear::Gear,
    /// `mod:name` and the file.
    sounds: Vec<(String, PathBuf)>,
    /// The name of a file of vanilla, and what stands in its place.
    replaced: Vec<(String, PathBuf)>,
    #[cfg(feature = "wasm")]
    pub code: Option<(super::wasm::Code, Vec<super::wasm::Export>)>,
    folder: PathBuf,
}

/// Everything that was loaded; empty without mods.
#[derive(Debug, Default)]
pub struct Loaded {
    pub mods: Vec<Mod>,
    /// Item `VANILLA_ITEM_COUNT + n` is item `.1` of mod `.0`.
    items: Vec<(usize, usize)>,
    /// The same from `PROJECTILE_TYPES` and from `VANILLA_BUFFS` on.
    pub(super) projectiles: Vec<(usize, usize)>,
    buffs: Vec<(usize, usize)>,
    pub(super) npcs: Vec<(usize, usize)>,
    pub(super) tiles: Vec<(usize, usize)>,
    pub(super) walls: Vec<(usize, usize)>,
    /// From `FIRST_SOUND` on.
    pub sounds: Vec<PathBuf>,
    /// From `FIRST_MUSIC` on.
    pub music: Vec<PathBuf>,
    ids: HashMap<(What, String), i32>,
    /// What they change (14b).
    pub content: Content,
    /// The lines of `last-load.txt`.
    pub report: Vec<String>,
    /// Every mod of the folder, for the menu.
    pub seen: Vec<Seen>,
    /// The tiles of mods something is made at.
    pub stations: Vec<i32>,
    /// The tiles that are counted around each player (`biomes`).
    pub looked_for: Vec<i32>,
}

/// The numbers of items are 16 bits wide.
const MOST: usize = i16::MAX as usize - VANILLA_ITEM_COUNT as usize;

impl Loaded {
    /// What players know a mod by.
    pub fn title_of<'a>(&'a self, name: &'a str) -> &'a str {
        self.seen.iter().find(|s| s.name == name && !s.title.is_empty()).map_or(name, |s| &s.title)
    }
    pub fn item(&self, id: i32) -> Option<&Item> {
        let n = usize::try_from(id.checked_sub(VANILLA_ITEM_COUNT)?).ok()?;
        self.items.get(n).map(|&(m, i)| &self.mods[m].items[i])
    }
    pub fn projectile(&self, id: i32) -> Option<&Projectile> {
        let n = usize::try_from(id.checked_sub(PROJECTILE_TYPES as i32)?).ok()?;
        self.projectiles.get(n).map(|&(m, i)| &self.mods[m].projectiles[i])
    }
    pub fn buff(&self, id: i32) -> Option<&Buff> {
        let n = usize::try_from(id.checked_sub(VANILLA_BUFFS)?).ok()?;
        self.buffs.get(n).map(|&(m, i)| &self.mods[m].buffs[i])
    }
    pub fn npc(&self, id: i32) -> Option<&Npc> {
        let n = usize::try_from(id.checked_sub(VANILLA_NPCS)?).ok()?;
        self.npcs.get(n).map(|&(m, i)| &self.mods[m].npcs[i])
    }
    #[inline]
    pub fn tile(&self, id: i32) -> Option<&Tile> {
        let n = usize::try_from(id.checked_sub(VANILLA_TILES)?).ok()?;
        self.tiles.get(n).map(|&(m, i)| &self.mods[m].tiles[i])
    }
    #[inline]
    pub fn wall(&self, id: i32) -> Option<&Wall> {
        let n = usize::try_from(id.checked_sub(VANILLA_WALLS)?).ok()?;
        self.walls.get(n).map(|&(m, i)| &self.mods[m].walls[i])
    }
    pub fn tiles(&self) -> impl Iterator<Item = (i32, &Tile)> {
        (VANILLA_TILES..).zip(self.tiles.iter().map(|&(m, i)| &self.mods[m].tiles[i]))
    }
    pub fn walls(&self) -> impl Iterator<Item = (i32, &Wall)> {
        (VANILLA_WALLS..).zip(self.walls.iter().map(|&(m, i)| &self.mods[m].walls[i]))
    }
    pub fn npcs(&self) -> impl Iterator<Item = (i32, &Npc)> {
        (VANILLA_NPCS..).zip(self.npcs.iter().map(|&(m, i)| &self.mods[m].npcs[i]))
    }
    /// The number of an item.
    pub fn id(&self, key: &str) -> Option<i32> {
        self.number(What::Item, key)
    }
    pub fn number(&self, what: What, key: &str) -> Option<i32> {
        self.ids.get(&(what, key.to_string())).copied()
    }
    pub fn projectiles(&self) -> impl Iterator<Item = (i32, &Projectile)> {
        (PROJECTILE_TYPES as i32..).zip(self.projectiles.iter().map(|&(m, i)| &self.mods[m].projectiles[i]))
    }
    pub fn buffs(&self) -> impl Iterator<Item = (i32, &Buff)> {
        (VANILLA_BUFFS..).zip(self.buffs.iter().map(|&(m, i)| &self.mods[m].buffs[i]))
    }
    /// The mods', and after them the port's own.
    pub fn settings(&self) -> impl Iterator<Item = &super::settings::Setting> {
        self.mods.iter().flat_map(|m| &m.settings).chain(&crate::quality::all().0)
    }
    pub fn keys(&self) -> impl Iterator<Item = &super::settings::Key> {
        self.mods.iter().flat_map(|m| &m.keys).chain(&crate::quality::all().1)
    }
    pub fn talks(&self) -> impl Iterator<Item = &super::settings::Talk> {
        self.mods.iter().flat_map(|m| &m.talks)
    }
    pub fn pictures(&self) -> impl Iterator<Item = &(String, PathBuf)> {
        self.mods.iter().flat_map(|m| &m.pictures)
    }
    pub fn shaders(&self) -> impl Iterator<Item = &ModShader> {
        self.mods.iter().flat_map(|m| &m.shaders)
    }
    /// Passes of vanilla's generator that a new world is made without.
    pub fn no_passes(&self) -> Vec<String> {
        self.mods.iter().flat_map(|m| m.no_passes.iter().cloned()).collect()
    }
    /// What stands in the place of vanilla's files, by their names (`Images/Item_1`, `Sounds/Item_1`); a later mod wins.
    pub fn replaced(&self) -> impl Iterator<Item = &(String, PathBuf)> {
        self.mods.iter().flat_map(|m| &m.replaced)
    }
    /// The mods' items by their numbers.
    pub fn items(&self) -> impl Iterator<Item = (i32, &Item)> {
        (VANILLA_ITEM_COUNT..).zip(self.items.iter().map(|&(m, i)| &self.mods[m].items[i]))
    }
    pub fn name(&self, texts: &mut trs_lang::data::Localization) {
        for (id, i) in self.items() {
            texts.lang.add_item(&mut texts.manager, id, &i.key, &i.title, &i.tooltip);
        }
        self.projectiles().for_each(|(id, p)| texts.lang.add_projectile(&mut texts.manager, id, &p.key, &p.title));
        self.buffs().for_each(|(id, b)| texts.lang.add_buff(&mut texts.manager, id, &b.key, &b.title, &b.tooltip));
        for (id, p) in (super::gear::VANILLA_PREFIXES..).zip(&self.content.gear.prefixes) {
            texts.lang.add_prefix(&mut texts.manager, id, &p.key, &p.title);
        }
        self.npcs().for_each(|(id, n)| texts.lang.add_npc(&mut texts.manager, id, &n.key, &n.title));
        for (what, s) in &self.content.titles {
            use super::content::Titled::*;
            match *what {
                Item(i) => texts.lang.rename_item(&mut texts.manager, i, Some(s), None),
                Tooltip(i) => texts.lang.rename_item(&mut texts.manager, i, None, Some(s)),
                Npc(i) => {
                    let key = texts.lang.npc_name(&texts.manager, i).key().to_string();
                    texts.manager.set_text(&key, s);
                }
                Projectile(i) => {
                    let key = texts.lang.projectile_name(&texts.manager, i).key().to_string();
                    texts.manager.set_text(&key, s);
                }
            }
        }
        self.content.texts.iter().for_each(|(k, s)| texts.manager.set_text(k, s));
    }
    fn say(&mut self, m: &Mod, state: State) {
        if let Some(s) = self.seen.iter_mut().find(|s| s.folder == m.folder) {
            s.state = state;
        }
    }
    fn out(&mut self, m: &Mod, why: String) {
        self.report.push(format!("{} {}: NOT LOADED: {why}", m.name, m.version));
        self.say(m, State::Broken(why));
    }
    /// For the player: on the console and in the file. Nothing when there is no folder.
    pub fn tell(&self, saves: &str) {
        self.report.iter().for_each(|l| println!("[MODS] {l}"));
        self.write(saves, &[]);
    }
    /// What was only seen when the changes were made.
    pub fn tell_with(&self, saves: &str, notes: &[String]) {
        notes.iter().for_each(|l| println!("[MODS] {l}"));
        self.write(saves, notes);
    }
    fn write(&self, saves: &str, notes: &[String]) {
        if !self.report.is_empty() && !saves.is_empty() {
            let Some(file) = manage::mods_of(Path::new(saves)).map(|m| m.join("last-load.txt")) else { return };
            if let Err(e) = trs_saveguard::write(&file, [&self.report, notes].concat().join("\n") + "\n") {
                println!("[MODS] {} not written: {e}", file.display());
            }
        }
    }
}

/// How far the reading of the mods is, for a page that shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The mod it is at, from 0, of how many.
    pub at: usize,
    pub of: usize,
    pub title: String,
    pub doing: String,
    /// Of all the mods, and of this one: 0 to 1, and where each will be when this piece is done.
    pub part: [f32; 2],
    pub until: [f32; 2],
    /// Where this mod begins and ends in the whole.
    span: [f32; 2],
}
static READING: Mutex<Option<Reading>> = Mutex::new(None);
pub fn reading() -> Option<Reading> {
    READING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
fn tell_reading(r: Option<Reading>) {
    *READING.lock().unwrap_or_else(|e| e.into_inner()) = r;
}
/// The mod that is read now comes to `from` (0 to 1), and to `to` when this is done.
fn comes_to(from: f32, to: f32, doing: String) {
    if let Some(r) = &mut *READING.lock().unwrap_or_else(|e| e.into_inner()) {
        let whole = |p: f32| r.span[0] + (r.span[1] - r.span[0]) * p;
        (r.part, r.until, r.doing) = ([whole(from), from], [whole(to), to], doing);
    }
}

static KNOWN: Mutex<BTreeMap<String, Arc<Loaded>>> = Mutex::new(BTreeMap::new());

/// The mods of this save folder. What changes in the folder counts from the next start of the program on: the numbers must stay what they are.
pub fn of(saves: &str) -> Arc<Loaded> {
    let Some(folder) = manage::mods_of(Path::new(saves)) else { return Default::default() };
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.entry(saves.to_string()).or_insert_with(|| kept(&folder, false)).clone()
}
/// The next `of` looks at the folders anew. Only for a program that has no game running with them (the window: its games are other programs).
pub fn forget() {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// What was read last, of which folder, without which mods, and what the files were then. Two: the enabled ones, and all for their settings.
type Kept = (PathBuf, std::collections::BTreeSet<String>, u64, Arc<Loaded>);
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// Every file of the mods by its place, size and time: when it is the same, reading them again gives the same.
fn files_now(folder: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    fn look(d: &Path, h: &mut std::hash::DefaultHasher) {
        let mut all: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        all.sort_by_key(|e| e.file_name());
        for e in all {
            let Ok(m) = std::fs::metadata(e.path()) else { continue };
            e.file_name().hash(h);
            if m.is_dir() {
                look(&e.path(), h);
                "/".hash(h);
            } else {
                (m.len(), m.modified().ok()).hash(h);
            }
        }
    }
    let mut h = std::hash::DefaultHasher::new();
    let mut mods: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("mod.toml").is_file()).collect();
    mods.sort();
    for m in mods {
        m.hash(&mut h);
        look(&m, &mut h);
    }
    h.finish()
}
fn off_now(folder: &Path, all: bool) -> std::collections::BTreeSet<String> {
    let off = if all { String::new() } else { std::fs::read_to_string(folder.join("disabled.txt")).unwrap_or_default() };
    off.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// As [`read`] (or, with `all`, [`read_all`]), but what was read before is taken when no file changed since. Who comes while it is being read waits.
pub fn kept(folder: &Path, all: bool) -> Arc<Loaded> {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    // Before reading: a file that changes meanwhile makes the next one read again.
    let (off, now) = (off_now(folder, all), files_now(folder));
    if let Some(k) = kept.iter().find(|k| k.0 == folder && k.1 == off && k.2 == now) {
        return k.3.clone();
    }
    // What is old goes first: a big mod is not held twice.
    kept.retain(|k| k.0 == folder && k.2 == now);
    if kept.len() > 1 {
        kept.remove(0);
    }
    let l = Arc::new(read_but(folder, &off.iter().map(String::as_str).collect()));
    kept.push((folder.to_path_buf(), off, now, l.clone()));
    l
}
/// Whether [`kept`] would answer at once. It never waits.
pub fn is_kept(folder: &Path, all: bool) -> bool {
    let Ok(kept) = KEPT.try_lock() else { return false };
    let (off, mut now) = (off_now(folder, all), None);
    kept.iter().any(|k| k.0 == folder && k.1 == off && k.2 == *now.get_or_insert_with(|| files_now(folder)))
}

pub fn read(folder: &Path) -> Loaded {
    let off = std::fs::read_to_string(folder.join("disabled.txt")).unwrap_or_default();
    read_but(folder, &off.lines().map(str::trim).collect())
}
/// The disabled ones too, as if they were enabled: for the page of their settings, no game plays with it.
pub fn read_all(folder: &Path) -> Loaded {
    read_but(folder, &HashSet::new())
}
fn read_but(folder: &Path, off: &HashSet<&str>) -> Loaded {
    let l = read_these(folder, off);
    tell_reading(None);
    l
}
fn read_these(folder: &Path, off: &HashSet<&str>) -> Loaded {
    let mut l = Loaded::default();
    let Ok(entries) = std::fs::read_dir(folder) else { return l };
    let mut folders: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.join("mod.toml").is_file()).collect();
    folders.sort();
    let mut found: BTreeMap<String, Mod> = BTreeMap::new();
    // A mod's part of the whole goes by its code, which takes longest.
    let weight = |f: &PathBuf| 300_000 + std::fs::metadata(f.join("mod.wasm")).map_or(0, |m| m.len());
    let is_off = |f: &PathBuf| read_card(f).is_ok_and(|c| off.contains(c.name.as_str()));
    let weights: Vec<u64> = folders.iter().map(|f| if is_off(f) { 0 } else { weight(f) }).collect();
    let (all, of) = (weights.iter().sum::<u64>().max(1) as f32, weights.iter().filter(|w| **w > 0).count());
    let (mut before, mut at) = (0, 0);
    for (f, w) in folders.iter().zip(&weights) {
        let place = f.file_name().unwrap_or_default().to_string_lossy();
        let card = read_card(f);
        let mut seen = card.as_ref().map_or_else(
            |_| Seen { folder: f.clone(), name: place.to_string(), known: false, title: place.to_string(), version: String::new(), author: String::new(), description: String::new(), needs: vec![], settings: false, state: State::Off },
            Seen::clone,
        );
        // One that is off may have mistakes.
        if seen.known && off.contains(seen.name.as_str()) {
            l.report.push(format!("{} {}: disabled", seen.name, seen.version));
            l.seen.push(seen);
            continue;
        }
        let span = [before as f32 / all, (before + w) as f32 / all];
        tell_reading(Some(Reading { at, of, title: seen.title.clone(), span, ..Reading::default() }));
        (before, at) = (before + w, at + 1);
        let why = match card.and_then(|c| read_mod(f, &c)) {
            Ok(m) if found.contains_key(&m.name) => format!("there is another mod called {}", m.name),
            Ok(m) => {
                found.insert(m.name.clone(), m);
                l.seen.push(seen);
                continue;
            }
            Err(e) => e,
        };
        l.report.push(format!("folder {place}: NOT LOADED: {why}"));
        seen.state = State::Broken(why);
        l.seen.push(seen);
    }
    comes_to(1.0, 1.0, "putting the mods together".into());
    // First what the others need, else by name.
    loop {
        let loaded: HashSet<&str> = l.mods.iter().map(|m| m.name.as_str()).collect();
        let Some(next) = found.values().find(|m| m.needs.iter().all(|n| loaded.contains(n.as_str()))).map(|m| m.name.clone()) else { break };
        #[allow(unused_mut)]
        let mut m = found.remove(&next).unwrap();
        let most = MOST - (PROJECTILE_TYPES - 1);
        if l.items.len() + m.items.len() > MOST || l.projectiles.len() + m.projectiles.len() > most || l.npcs.len() + m.npcs.len() > most {
            l.out(&m, format!("more than {MOST} new items, {most} projectiles or {most} NPCs in all"));
            continue;
        }
        let first = VANILLA_ITEM_COUNT + l.items.len() as i32;
        let mut own: HashMap<(What, String), i32> = HashMap::new();
        own.extend((first..).zip(&m.items).map(|(n, i)| ((What::Item, i.key.clone()), n)));
        own.extend((PROJECTILE_TYPES as i32 + l.projectiles.len() as i32..).zip(&m.projectiles).map(|(n, i)| ((What::Projectile, i.key.clone()), n)));
        own.extend((VANILLA_BUFFS + l.buffs.len() as i32..).zip(&m.buffs).map(|(n, i)| ((What::Buff, i.key.clone()), n)));
        own.extend((VANILLA_NPCS + l.npcs.len() as i32..).zip(&m.npcs).map(|(n, i)| ((What::Npc, i.key.clone()), n)));
        own.extend((FIRST_SOUND + l.sounds.len() as i32..).zip(&m.sounds).map(|(n, i)| ((What::Sound, i.0.clone()), n)));
        own.extend((FIRST_MUSIC + l.music.len() as i32..).zip(&m.music).map(|(n, i)| ((What::Music, i.0.clone()), n)));
        let (first_tile, first_wall) = (VANILLA_TILES + l.tiles.len() as i32, VANILLA_WALLS + l.walls.len() as i32);
        own.extend((first_tile..).zip(&m.tiles).map(|(n, i)| ((What::Tile, i.key.clone()), n)));
        own.extend((first_wall..).zip(&m.walls).map(|(n, i)| ((What::Wall, i.key.clone()), n)));
        own.extend(m.gear.numbers(&l.content.gear));
        let first_npc = VANILLA_NPCS + l.npcs.len() as i32;
        let id = |what: What, key: &str| l.number(what, key).or_else(|| own.get(&(what, key.to_string())).copied());
        let content = Content::read(&m.name, &m.folder, &id).and_then(|mut c| {
            // Before what the new items name is added to it.
            let counts = c.counts();
            for (id_, i) in (first..).zip(&m.items) {
                c.lists(id_, &mut i.lists.clone(), &Reader { id: &id }).map_err(|e| format!("items.toml, {}: {e}", i.key))?;
            }
            m.gear.known(&l.content.gear, &mut (first..).zip(&m.items), &Reader { id: &id }, &mut c)?;
            c.gear.kinds(&l.content.gear, &mut c.items);
            let tiles = (first_tile..).zip(&m.tiles).map(|(n, t)| (What::Tile, n, &t.key, &t.drop));
            for (what, n, key, drop) in tiles.chain((first_wall..).zip(&m.walls).map(|(n, w)| (What::Wall, n, &w.key, &w.drop))) {
                if let Some(d) = drop {
                    let item = if d == "none" { -1 } else { Reader { id: &id }.known(What::Item, d).map_err(|e| format!("tiles.toml, {key}: drop: {e}"))? };
                    c.left.insert((what, n), item);
                }
            }
            for (n, t) in (first_tile..).zip(&m.tiles) {
                let Some(o) = &t.open else { continue };
                let other = own.get(&(What::Tile, o.clone())).copied().filter(|o| TURNS.contains(&(t.like, m.tiles[(o - first_tile) as usize].like)));
                let other = other.ok_or(format!("tiles.toml, {}: open: {o:?} is no tile of this mod that is like the open one", t.key))?;
                c.turns.extend([(n, other), (other, n)]);
                if let Some(item) = c.left.get(&(What::Tile, n)).copied() {
                    c.left.entry((What::Tile, other)).or_insert(item);
                }
            }
            if let Some(t) = (first_tile..).zip(&m.tiles).find(|(n, t)| TURNS.iter().any(|k| k.1 == t.like) && !c.turns.contains_key(n)) {
                return Err(format!("tiles.toml, {}: no tile names it as its `open`", t.1.key));
            }
            for (n, i) in (first_npc..).zip(&m.npcs) {
                for p in i.spawn.iter().flat_map(|s| &s.places).filter(|p| p.contains(':')) {
                    if !m.biomes.iter().any(|b| b.key == *p) && !l.content.biomes.iter().any(|b| b.key == *p) {
                        return Err(format!("npcs.toml, {}: spawn: where: there is no biome {p:?}", i.key));
                    }
                }
                let mut heard = [None; 2];
                for (at, s) in heard.iter_mut().zip(&i.sounds) {
                    *at = s.as_ref().map(|s| Reader { id: &id }.known(What::Sound, s)).transpose().map_err(|e| format!("npcs.toml, {}: {e}", i.key))?;
                }
                if heard.iter().any(Option::is_some) {
                    c.npc_sounds.insert(n, heard);
                }
                if let Some(a) = &i.attack {
                    let mut a = a.clone();
                    a.whole[3] = a.shoot.as_ref().map(|s| Reader { id: &id }.known(What::Projectile, s)).transpose().map_err(|e| format!("npcs.toml, {}: attack: {e}", i.key))?;
                    c.attacks.insert(n, a);
                }
                if let Some(b) = &i.banner {
                    let item = Reader { id: &id }.known(What::Item, b).map_err(|e| format!("npcs.toml, {}: banner: {e}", i.key))?;
                    if c.tile_of(item).or(l.content.tile_of(item)).is_none() {
                        return Err(format!("npcs.toml, {}: banner: {b:?} is no item of a mod that places a tile", i.key));
                    }
                    c.banners.insert(n, item);
                }
            }
            m.talks.iter().try_for_each(|t| super::settings::known(t, &Reader { id: &id }))?;
            m.settings.iter().try_for_each(|s| super::settings::known_list(s, &Reader { id: &id }))?;
            c.biomes = m.biomes.iter().map(|b| super::biomes::known(b, &Reader { id: &id })).collect::<Result<_, _>>()?;
            Ok((c, counts))
        });
        #[cfg(feature = "wasm")]
        let content = content.and_then(|c| {
            if let Some((code, exports)) = &mut m.code {
                *exports = code.exports(&|what, name| own.get(&(what, format!("{next}:{name}"))).copied()).map_err(|e| format!("mod.wasm: {e}"))?;
            }
            Ok(c)
        });
        match content {
            Ok((c, counts)) => {
                #[cfg(feature = "wasm")]
                let functions = m.code.as_ref().map_or(0, |c| c.1.len());
                #[cfg(not(feature = "wasm"))]
                let functions = 0;
                let more = [(m.projectiles.len(), "new projectiles"), (m.buffs.len(), "buffs"), (m.npcs.len(), "new NPCs"), (m.tiles.len(), "tiles"), (m.walls.len(), "walls"), (m.biomes.len(), "biomes"), (m.gear.sets.len(), "sets"), (m.gear.classes.len(), "kinds of damage"), (m.gear.prefixes.len(), "prefixes"), (m.gear.mounts.len(), "mounts"), (m.sounds.len(), "sounds"), (m.music.len(), "tracks of music"), (m.shaders.len(), "shaders"), (m.settings.len(), "settings"), (m.keys.len(), "keys"), (m.talks.len(), "buttons in talks"), (m.replaced.len(), "files replaced"), (functions, "functions of code")];
                let more: String = more.iter().filter(|a| a.0 > 0).map(|a| format!(", {} {}", a.0, a.1)).collect();
                let what = format!("{} items{more}{counts}", m.items.len());
                l.report.push(format!("{next} {}: loaded, {what}", m.version));
                l.say(&m, State::On(what));
                l.content.add(c);
            }
            Err(e) => {
                l.out(&m, e);
                continue;
            }
        }
        let me = l.mods.len();
        l.ids.extend(own);
        l.items.extend((0..m.items.len()).map(|n| (me, n)));
        l.projectiles.extend((0..m.projectiles.len()).map(|n| (me, n)));
        l.buffs.extend((0..m.buffs.len()).map(|n| (me, n)));
        l.npcs.extend((0..m.npcs.len()).map(|n| (me, n)));
        l.tiles.extend((0..m.tiles.len()).map(|n| (me, n)));
        l.walls.extend((0..m.walls.len()).map(|n| (me, n)));
        l.sounds.extend(m.sounds.iter().map(|s| s.1.clone()));
        l.music.extend(m.music.iter().map(|s| s.1.clone()));
        l.mods.push(m);
    }
    l.stations = l.content.recipes.iter().map(|r| r.station).filter(|s| *s >= VANILLA_TILES).collect();
    l.looked_for = super::biomes::looked_for(&l);
    // Their bits are one number.
    if l.keys().count() > 64 {
        l.report.push("more than 64 keys: those after them do nothing".into());
    }
    l.stations.sort_unstable();
    l.stations.dedup();
    if l.stations.len() > super::content::MOST_STATIONS {
        l.report.push(format!("more than {} tiles of mods to make things at: the window does not show what is made at the others", super::content::MOST_STATIONS));
        l.stations.truncate(super::content::MOST_STATIONS);
    }
    for m in found.values() {
        let missing: Vec<&str> = m.needs.iter().map(String::as_str).filter(|n| !l.mods.iter().any(|m| m.name == *n)).collect();
        let circle = if missing.iter().all(|n| found.contains_key(*n)) { " (they wait for each other, or for one that is not there)" } else { "" };
        l.out(m, format!("it needs {}{circle}", missing.join(", ")));
    }
    l
}

pub(super) fn table(file: &Path) -> Result<Table, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
    let text = std::fs::read_to_string(file).map_err(|e| format!("{name}: {e}"))?;
    text.parse().map_err(|e: toml::de::Error| format!("{name}: {}", e.to_string().trim_end()))
}

pub(super) fn text(t: &mut Table, key: &str) -> Result<Option<String>, String> {
    match t.remove(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("{key} is not a text")),
    }
}

/// The names of mods and of what is in them: they are in saves and in paths.
pub(super) fn good_name(t: &mut Table) -> Result<String, String> {
    let n = text(t, "name")?.ok_or("no name")?;
    if n.is_empty() || n.len() > 64 || !n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
        return Err(format!("the name {n:?}: only a to z, 0 to 9 and _ (at most 64)"));
    }
    Ok(n)
}

/// A word nobody knows is mostly a mistyped one.
pub(super) fn nothing_left(t: &Table) -> Result<(), String> {
    t.keys().next().map_or(Ok(()), |k| Err(format!("{k} is not known")))
}

/// `mod.toml`: what a mod says of itself.
fn read_card(folder: &Path) -> Result<Seen, String> {
    let mut t = table(&folder.join("mod.toml"))?;
    let in_file = |e: String| format!("mod.toml: {e}");
    let name = good_name(&mut t).map_err(in_file)?;
    let version = text(&mut t, "version").map_err(in_file)?.unwrap_or_else(|| "0".into());
    let needs = match t.remove("needs") {
        None => vec![],
        Some(v) => v.try_into().map_err(|_| "mod.toml: needs is not a list of names")?,
    };
    let mut word = |k: &str| text(&mut t, k).map_err(in_file).map(Option::unwrap_or_default);
    let (title, author, description) = (word("title")?, word("author")?, word("description")?);
    nothing_left(&t).map_err(in_file)?;
    let title = if title.is_empty() { name.clone() } else { title };
    // Also of one that is off, so only looked for, not read.
    let settings = std::fs::read_to_string(folder.join("settings.toml")).is_ok_and(|t| t.lines().any(|l| ["[[setting]]", "[[key]]"].iter().any(|k| l.trim().starts_with(k))));
    Ok(Seen { folder: folder.to_path_buf(), name, known: true, title, version, author, description, needs, settings, state: State::Off })
}

fn read_mod(folder: &Path, card: &Seen) -> Result<Mod, String> {
    let (name, version, needs) = (card.name.clone(), card.version.clone(), card.needs.clone());
    comes_to(0.0, 0.1, "its items".into());
    let items = rows(folder, "items.toml", "item", |t| read_item(folder, &name, t), |i| &i.key)?;
    comes_to(0.1, 0.2, "its projectiles and creatures".into());
    let projectiles = rows(folder, "projectiles.toml", "projectile", |t| read_projectile(folder, &name, t), |i| &i.key)?;
    let buffs = rows(folder, "buffs.toml", "buff", |t| read_buff(folder, &name, t), |i| &i.key)?;
    let npcs = rows(folder, "npcs.toml", "npc", |t| read_npc(folder, &name, t), |i| &i.key)?;
    comes_to(0.2, 0.25, "its tiles and walls".into());
    let tiles = rows(folder, "tiles.toml", "tile", |t| read_tile(folder, &name, t), |i| &i.key)?;
    let walls = rows(folder, "tiles.toml", "wall", |t| read_wall(folder, &name, t), |i| &i.key)?;
    let biomes = rows(folder, "biomes.toml", "biome", |t| super::biomes::read(&name, t), |b| &b.key)?;
    let gear = super::gear::Gear::read(folder, &name)?;
    let mut sounds = vec![];
    let heard = files(&folder.join("Sounds"), "wav")?;
    let count = heard.len();
    for (i, (n, file)) in heard.into_iter().enumerate() {
        let part = |i: usize| 0.25 + 0.15 * i as f32 / count as f32;
        comes_to(part(i), part(i + 1), format!("its sounds ({} of {count})", i + 1));
        let mut t = Table::from_iter([("name".to_string(), Value::String(n))]);
        sounds.push((format!("{name}:{}", good_name(&mut t).map_err(|e| format!("Sounds: {e}"))?), sound_file(&file)?));
    }
    let named = |of: &str, n: String| good_name(&mut Table::from_iter([("name".to_string(), Value::String(n))])).map(|n| format!("{name}:{n}")).map_err(|e| format!("{of}: {e}"));
    let mut music = vec![];
    let heard = files(&folder.join("Music"), "wav")?;
    let count = heard.len();
    for (i, (n, file)) in heard.into_iter().enumerate() {
        let part = |i: usize| 0.4 + 0.1 * i as f32 / count as f32;
        comes_to(part(i), part(i + 1), format!("its music ({} of {count})", i + 1));
        music.push((named("Music", n)?, sound_file(&file)?));
    }
    comes_to(0.5, 0.55, "its pictures".into());
    // Those whose names no code could write are of no concern here.
    let pictures = files(&folder.join("Images"), "png")?.into_iter().filter_map(|(n, f)| Some((named("", n).ok()?, f))).collect();
    let mut shaders = vec![];
    for (n, file) in files(&folder.join("Shaders"), "glsl")? {
        let place = format!("Shaders/{n}.glsl");
        let (n, sky) = n.strip_suffix(".sky").map(|n| (n, true)).or(n.strip_suffix(".screen").map(|n| (n, false))).ok_or(format!("{place}: it is called NAME.sky.glsl or NAME.screen.glsl"))?;
        let source = std::fs::read_to_string(&file).map_err(|e| format!("{place}: {e}"))?;
        trs_shader::compile(&source, sky).map_err(|e| format!("{place}: {e}"))?;
        shaders.push(ModShader { key: named("Shaders", n.to_string())?, sky, file: file.to_string_lossy().into_owned() });
    }
    let settings = rows(folder, "settings.toml", "setting", |t| super::settings::read_setting(&name, t), |s| &s.key)?;
    let keys = rows(folder, "settings.toml", "key", |t| super::settings::read_key(&name, t), |s| &s.key)?;
    let talks = rows(folder, "talks.toml", "talk", |t| super::settings::read_talk(&name, t), |s| &s.key)?;
    let mut no_passes = vec![];
    if folder.join("world.toml").is_file() {
        let mut t = table(&folder.join("world.toml"))?;
        no_passes = super::content::names(&mut t, "no_passes").and_then(|n| nothing_left(&t).map(|()| n)).map_err(|e| format!("world.toml: {e}"))?;
        if let Some(n) = no_passes.iter().find(|n| !trs_worldgen::run::pass_names().any(|p| p == n.as_str())) {
            return Err(format!("world.toml: vanilla's generator has no pass {n:?}"));
        }
    }
    let mut replaced = vec![];
    for (n, file) in files(&folder.join("Replace/Images"), "png")? {
        picture_size(&file, 4096).map_err(|e| format!("Replace/Images/{n}.png: {e}"))?;
        replaced.push((format!("Images/{n}"), file));
    }
    for (n, file) in files(&folder.join("Replace/Sounds"), "wav")? {
        replaced.push((format!("Sounds/{n}"), sound_file(&file)?));
    }
    comes_to(0.55, 0.6, "its code".into());
    let code = std::fs::read(folder.join("mod.wasm")).ok();
    #[cfg(not(feature = "wasm"))]
    if code.is_some() {
        return Err("it has code (mod.wasm), and this program is built without `wasm`".into());
    }
    #[cfg(feature = "wasm")]
    let code = code.map(|b| super::wasm::Code::read(&b, &ready(folder, &name), &|| comes_to(0.6, 0.98, "preparing its code for this computer (only the first time)".into())).map(|c| (c, vec![]))).transpose().map_err(|e| format!("mod.wasm: {e}"))?;
    Ok(Mod {
        name,
        version,
        needs,
        items,
        projectiles,
        buffs,
        npcs,
        tiles,
        walls,
        biomes,
        settings,
        keys,
        talks,
        music,
        pictures,
        shaders,
        no_passes,
        print: print(folder),
        gear,
        sounds,
        replaced,
        #[cfg(feature = "wasm")]
        code,
        folder: folder.to_path_buf(),
    })
}

/// The new things of a file. Its other rows are read by `Content::read`.
pub(super) fn rows<T>(folder: &Path, file: &str, kind: &str, read: impl Fn(Table) -> Result<T, String>, key: impl Fn(&T) -> &String) -> Result<Vec<T>, String> {
    let mut all: Vec<T> = vec![];
    if folder.join(file).is_file() {
        let mut t = table(&folder.join(file))?;
        let rows: Vec<Table> = t.remove(kind).map_or(Ok(vec![]), |v| v.try_into().map_err(|_| format!("{file}: {kind} is not [[{kind}]]")))?;
        for (n, row) in rows.into_iter().enumerate() {
            let i = read(row).map_err(|e| format!("{file}, {kind} {}: {e}", n + 1))?;
            if all.iter().any(|o| key(o) == key(&i)) {
                return Err(format!("{file}: {} is there twice", key(&i)));
            }
            all.push(i);
        }
    }
    Ok(all)
}

/// A short number of its `.toml` files and its code (FNV-1a). Pictures and sounds may differ.
/// Where the compiled code of a mod is kept: beside the mods' folder, not in it.
#[cfg(feature = "wasm")]
fn ready(folder: &Path, name: &str) -> PathBuf {
    folder.parent().and_then(Path::parent).unwrap_or(Path::new("")).join("ModCache").join(format!("{name}.bin"))
}
fn print(folder: &Path) -> u32 {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml" || e == "wasm")).collect();
    all.sort();
    let mut n = 0x811c_9dc5_u32;
    for f in all {
        let text = f.extension().is_some_and(|e| e == "toml");
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // The ends of lines are the editor's.
        let b = std::fs::read(&f).unwrap_or_default().into_iter().filter(|b| !text || *b != b'\r');
        name.into_bytes().into_iter().chain(b).for_each(|b| n = (n ^ b as u32).wrapping_mul(0x0100_0193));
    }
    n
}

/// The files of a folder and of those in it with this ending, by their names without it.
fn files(folder: &Path, end: &str) -> Result<Vec<(String, PathBuf)>, String> {
    let mut all = vec![];
    let Ok(entries) = std::fs::read_dir(folder) else { return Ok(all) };
    for e in entries.flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if path.is_dir() {
            all.extend(files(&path, end)?.into_iter().map(|(n, f)| (format!("{name}/{n}"), f)));
        } else if let Some(n) = name.strip_suffix(end).and_then(|n| n.strip_suffix('.')) {
            all.push((n.to_string(), std::fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?));
        }
    }
    all.sort();
    Ok(all)
}

/// Reads a sound whole, so that a broken one is said here.
fn sound_file(file: &Path) -> Result<PathBuf, String> {
    let name = || file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let b = std::fs::read(file).map_err(|e| format!("{}: {e}", name()))?;
    trs_assets::sound::Sound::from_wav(&b).map_err(|e| format!("{}: {e}", name()))?;
    Ok(file.to_path_buf())
}

/// `Images/NAME.png`, if it is there.
pub(super) fn picture(folder: &Path, name: &str) -> Result<Option<(PathBuf, (i32, i32))>, String> {
    sheet(folder, name, 8192)
}
/// The picture of an NPC, a projectile or a buff: `Images/NAME_npc.png` and so on where an item or another kind has the same name, else `Images/NAME.png`.
fn sheet_of(folder: &Path, name: &str, kind: &str, most: u32) -> Result<Option<(PathBuf, (i32, i32))>, String> {
    Ok(match sheet(folder, &format!("{name}_{kind}"), most)? {
        Some(own) => Some(own),
        None => sheet(folder, name, most)?,
    })
}
/// One that may be larger: what is worn has twenty frames.
pub(super) fn sheet(folder: &Path, name: &str, most: u32) -> Result<Option<(PathBuf, (i32, i32))>, String> {
    let file = folder.join("Images").join(format!("{name}.png"));
    if !file.is_file() {
        return Ok(None);
    }
    let file = std::fs::canonicalize(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let size = picture_size(&file, most).map_err(|e| format!("Images/{name}.png: {e}"))?;
    Ok(Some((file, size)))
}

pub(super) fn maybe(t: &mut Table, key: &str) -> Result<Option<bool>, String> {
    t.remove(key).map(|v| flag(&v)).transpose().map(|v| v.map(|b| b != 0)).map_err(|e| format!("{key} {e}"))
}

/// `trail = [mode, length]`.
fn trail_of(t: &mut Table) -> Result<Option<(i32, i32)>, String> {
    let Some(v) = t.remove("trail") else { return Ok(None) };
    let v = v.as_array().filter(|a| a.len() == 2).ok_or("trail is not [mode, length]")?;
    let part = |i: usize, low: i64, high: i64| whole(&v[i], low, high).map_err(|e| format!("trail {e}"));
    Ok(Some((part(0, -1, 7)?, part(1, 1, 1000)?)))
}

/// `[[projectile]] name = "bolt", like = "WoodenArrowFriendly", title = "…", frames = 4, frame_time = 5, glow = true, trail = [0, 10], penetrate = 3, …`: the values of
/// `content::projectile_field`.
fn read_projectile(folder: &Path, owner: &str, mut t: Table) -> Result<Projectile, String> {
    let name = good_name(&mut t)?;
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the projectile of vanilla it behaves like"))?;
    let like = projectile_id::search_id(&like).filter(|id| *id > 0).ok_or(format!("{name}: vanilla has no projectile {like:?}"))?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let number = |t: &mut Table, key: &str, low: i64, none: i32| t.remove(key).map_or(Ok(none), |v| whole(&v, low, 1000)).map_err(|e| format!("{name}: {key} {e}"));
    let (frames, frame_time) = (number(&mut t, "frames", 1, 1)?, number(&mut t, "frame_time", 0, 0)?);
    let glow = maybe(&mut t, "glow")?.unwrap_or(false);
    // As vanilla does it: what is left over below the last frame is not shown.
    let image = sheet_of(folder, &name, "projectile", 4096)?;
    match &image {
        None if frames > 1 || frame_time > 0 => return Err(format!("{name}: frames without a picture Images/{name}.png")),
        Some((_, (_, high))) if *high < frames => return Err(format!("{name}: its picture is {high} high, which is not enough for {frames} frames")),
        _ => {}
    }
    let trail = trail_of(&mut t).map_err(|e| format!("{name}: {e}"))?;
    let sets = sets_of(&mut t, |f| projectile_id_sets::Statics::default().visit(f)).map_err(|e| format!("{name}: {e}"))?;
    let changes: Values = t.into_iter().collect();
    changes.iter().try_for_each(|(n, v)| projectile_field(&projectile::Object::default(), n, v).map_err(|e| format!("{name}: {n} {e}")))?;
    Ok(Projectile { key: format!("{owner}:{name}"), like, title, image, frames, frame_time, glow, trail, sets, changes })
}

/// `[[buff]] name = "burning", like = "OnFire", title = "…", tooltip = "…", debuff = true, no_save = true, no_time = true`; the last three as `like` has them.
fn read_buff(folder: &Path, owner: &str, mut t: Table) -> Result<Buff, String> {
    let name = good_name(&mut t)?;
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the buff of vanilla whose lists and picture it has"))?;
    let like = buff_id::search_id(&like).filter(|id| *id > 0).ok_or(format!("{name}: vanilla has no buff {like:?}"))?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let tooltip = text(&mut t, "tooltip")?.unwrap_or_default();
    let b = Buff { key: format!("{owner}:{name}"), like, title, tooltip, image: sheet_of(folder, &name, "buff", 8192)?, debuff: maybe(&mut t, "debuff")?, no_save: maybe(&mut t, "no_save")?, no_time: maybe(&mut t, "no_time")?, sets: sets_of(&mut t, |f| buff_id_sets::Statics::default().visit(f)).map_err(|e| format!("{name}: {e}"))? };
    nothing_left(&t).map_err(|e| format!("{name}: {e}"))?;
    Ok(b)
}

/// `[[npc]] name = "ember_slime", like = "BlueSlime", title = "…", frames = 4, frame_time = 8, glow = true, boss = true,
/// spawn = { chance = [1, 8], where = ["forest", "night"], when = "hardmode" }`, for a townsperson `arrives = "always"` (or as `when`), `names`, `chat`;
/// and the values of `content::npc_field`.
fn read_npc(folder: &Path, owner: &str, mut t: Table) -> Result<Npc, String> {
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the NPC of vanilla it behaves like"))?;
    let like = npcid::search_id(&like).filter(|id| *id > 0).ok_or(format!("{name}: vanilla has no NPC {like:?} (those that are only another size of one cannot be used)"))?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let number = |t: &mut Table, key: &str| t.remove(key).map_or(Ok(0), |v| whole(&v, 0, 1000)).map_err(|e| format!("{name}: {key} {e}"));
    let (frames, frame_time) = (number(&mut t, "frames")?, number(&mut t, "frame_time")?);
    let glow = maybe(&mut t, "glow").map_err(said)?.unwrap_or(false);
    // Vanilla's own have up to 26 pictures under each other.
    let image = sheet_of(folder, &name, "npc", 4096)?;
    match &image {
        None if frames > 0 || frame_time > 0 => return Err(format!("{name}: frames without a picture Images/{name}.png")),
        Some((_, (_, high))) if *high < frames => return Err(format!("{name}: its picture is {high} high, which is not enough for {frames} frames")),
        _ if frame_time > 0 && frames == 0 => return Err(format!("{name}: frame_time without frames")),
        _ => {}
    }
    let lines = |t: &mut Table, key: &str| -> Result<Vec<String>, String> { t.remove(key).map_or(Ok(vec![]), |v| v.try_into().map_err(|_| format!("{name}: {key} is not a list of texts"))) };
    let (names, chat) = (lines(&mut t, "names")?, lines(&mut t, "chat")?);
    let arrives = text(&mut t, "arrives").map_err(said)?.map(|w| if w == "always" { Ok(Arrives::Always) } else { when_of(&w).map(Arrives::When) });
    let arrives = arrives.transpose().map_err(|e| format!("{name}: arrives: {e}"))?;
    let spawn = t.remove("spawn").map(|v| {
        let mut t = v.try_into::<Table>().map_err(|_| "it is not { chance = [1, 8], where = [\"forest\"] }")?;
        let pair: Vec<i32> = t.remove("chance").and_then(|v| v.try_into().ok()).unwrap_or_default();
        let &[a, b] = pair.as_slice() else { return Err("chance is not [1, 8]".to_string()) };
        if a < 1 || a > b {
            return Err(format!("chance: {a} in {b}"));
        }
        let places = lines(&mut t, "where")?;
        if let Some(p) = places.iter().find(|p| !p.contains(':') && !PLACES.contains(&p.as_str())) {
            return Err(format!("where: {p:?} is no biome of a mod (mod:name) and none of {}", PLACES.join(", ")));
        }
        let when = text(&mut t, "when")?.map(|w| when_of(&w)).transpose()?;
        nothing_left(&t)?;
        Ok(Spawn { chance: (a, b), places, when })
    });
    let spawn = spawn.transpose().map_err(|e| format!("{name}: spawn: {e}"))?;
    let banner = text(&mut t, "banner").map_err(said)?;
    let sounds = [text(&mut t, "hit_sound").map_err(said)?, text(&mut t, "death_sound").map_err(said)?];
    let boss = t.get("boss").is_some_and(|v| v.as_bool() == Some(true));
    let attack = t.remove("attack").map(|v| v.try_into::<Table>().map_err(|_| "it is not { damage = 20 }".to_string()).and_then(super::npcs::read_attack)).transpose().map_err(|e| format!("{name}: attack: {e}"))?;
    let trail = trail_of(&mut t).map_err(|e| format!("{name}: {e}"))?;
    let sets = sets_of(&mut t, |f| npcid_sets::Statics::default().visit(f)).map_err(|e| format!("{name}: {e}"))?;
    let changes: Values = t.into_iter().collect();
    changes.iter().try_for_each(|(n, v)| npc_field(&npc::Object::default(), n, v).map_err(|e| format!("{name}: {n} {e}")))?;
    let head = picture(folder, &format!("{name}_head"))?;
    Ok(Npc { key: format!("{owner}:{name}"), like, title, image, head, frames, frame_time, glow, boss, spawn, arrives, names, chat, banner, sounds, attack, trail, sets, changes })
}

/// Old mannequins and racks that are changed when a world is read, chests with a trap, sensors: their frames say what they are.
const NOT_LIKE: [i32; 6] = [128, 269, 334, 423, 441, 468];
/// Shut and open: doors, gates, trapdoors.
const TURNS: [(i32, i32); 3] = [(10, 11), (388, 389), (387, 386)];

/// With `size = [5, 3]` it is as `like` but of so many tiles, standing on the ground.
/// A pylon is `like = "TeleportationPylon", pylon = { npcs = 2 }`, with `NAME_tile_crystal.png` (8 pictures, one below the other) and `NAME_tile_map.png`.
/// `[[tile]] name = "ember_ore", like = "Cobalt", title = "…", min_pick = 65, hardness = 1.5, light = [0.4, 0.1, 0.0], drop = "ember_ore" (or "none"),
/// ore = { veins = 4.0, depth = ["rock", "bottom"], size = [3, 6], length = [3, 7], old_worlds = true }`. The item that places it says `places`.
fn read_tile(folder: &Path, owner: &str, mut t: Table) -> Result<Tile, String> {
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the tile of vanilla it behaves like"))?;
    // Or its number.
    let like = tile_id::search_id(&like).or_else(|| like.parse().ok().filter(|n| (0..VANILLA_TILES).contains(n))).ok_or(format!("{name}: vanilla has no tile {like:?}"))?;
    if NOT_LIKE.contains(&like) {
        return Err(format!("{name}: a mod's tile cannot be like this one"));
    }
    let open = text(&mut t, "open")?;
    if open.is_some() != TURNS.iter().any(|t| t.0 == like) {
        return Err(format!("{name}: `open` names the tile a shut door, gate or trapdoor becomes, and only that one has it"));
    }
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let min_pick = t.remove("min_pick").map(|v| whole(&v, 0, 100_000)).transpose().map_err(|e| format!("{name}: min_pick {e}"))?;
    let hardness = t.remove("hardness").map_or(Ok(1.0), |v| part(&v)).map_err(|e| format!("{name}: hardness {e}"))?;
    if !(0.01..=1000.0).contains(&hardness) {
        return Err(format!("{name}: hardness is not between 0.01 and 1000"));
    }
    let size = t.remove("size").map(|v| match v.as_array().map(|a| a.iter().map(|n| whole(n, 1, 32)).collect::<Result<Vec<_>, _>>()) {
        Some(Ok(n)) if n.len() == 2 => Ok((n[0], n[1])),
        _ => Err(format!("{name}: size is not [wide, high], each from 1 to 32")),
    });
    let light = t.remove("light").map(|v| match v.as_array().map(|a| a.iter().map(part).collect::<Result<Vec<_>, _>>()) {
        Some(Ok(l)) if l.len() == 3 && l.iter().all(|c| (0.0..=2.0).contains(c)) => Ok([l[0], l[1], l[2]]),
        _ => Err(format!("{name}: light is not [red, green, blue], each from 0 to 2")),
    });
    let light_below = t.remove("light_below").map_or(Ok(0), |v| whole(&v, 0, 32_000)).map_err(|e| format!("{name}: light_below {e}"))?;
    let ore = t.remove("ore").map(|v| {
        let mut t = v.try_into::<Table>().map_err(|_| "it is not { veins = 4.0, depth = [\"rock\", \"bottom\"] }")?;
        let veins = part(&t.remove("veins").ok_or("no veins")?).map_err(|e| format!("veins {e}"))? as f64;
        if !(0.0..=1000.0).contains(&veins) {
            return Err("veins is not between 0 and 1000".to_string());
        }
        let depth: Vec<String> = t.remove("depth").and_then(|v| v.try_into().ok()).unwrap_or_default();
        let depth: Vec<usize> = depth.iter().filter_map(|d| DEPTHS.iter().position(|p| p == d)).collect();
        let &[from, to] = depth.as_slice() else { return Err(format!("depth is not two of {}", DEPTHS.join(", "))) };
        if from >= to {
            return Err("depth: the first is not above the second".to_string());
        }
        let mut two = |key: &str, none| match t.remove(key) {
            None => Ok(none),
            Some(v) => match v.as_array().map(|a| a.iter().map(|n| whole(n, 1, 100)).collect::<Result<Vec<_>, _>>()) {
                Some(Ok(n)) if n.len() == 2 && n[0] <= n[1] => Ok((n[0], n[1])),
                _ => Err(format!("{key} is not [3, 6], from 1 to 100")),
            },
        };
        let (size, length) = (two("size", (3, 6))?, two("length", (3, 7))?);
        let old_worlds = maybe(&mut t, "old_worlds")?.unwrap_or(false);
        nothing_left(&t)?;
        Ok(Ore { veins, depth: (from, to), size, length, old_worlds })
    });
    let ore = ore.transpose().map_err(|e| format!("{name}: ore: {e}"))?;
    let pylon = t.remove("pylon").map(|v| {
        let mut t = v.try_into::<Table>().map_err(|_| "it is not { npcs = 2 }")?;
        let npcs = t.remove("npcs").map_or(Ok(2), |v| whole(&v, 0, 100)).map_err(|e| format!("npcs {e}"))?;
        nothing_left(&t)?;
        Ok::<_, String>(super::pylons::Pylon { npcs })
    });
    let pylon = pylon.transpose().map_err(|e| format!("{name}: pylon: {e}"))?;
    if pylon.is_some() != (like == super::pylons::LIKE) {
        return Err(format!("{name}: a tile like TeleportationPylon says `pylon = {{ npcs = 2 }}`, and no other does"));
    }
    let (crystal, sign) = (picture(folder, &format!("{name}_tile_crystal"))?, picture(folder, &format!("{name}_tile_map"))?.map(|p| p.0));
    let drop = text(&mut t, "drop")?;
    let yes = |t: &mut Table, key: &str| maybe(t, key).map(|v| v.unwrap_or(false)).map_err(|e| format!("{name}: {e}"));
    let (floating, stand_on) = (yes(&mut t, "floating")?, yes(&mut t, "stand_on")?);
    let style_frames = t.remove("style_frames").map_or(Ok(1), |v| whole(&v, 1, 100)).map_err(|e| format!("{name}: style_frames {e}"))?;
    nothing_left(&t).map_err(said)?;
    Ok(Tile { floating, stand_on, style_frames, key: format!("{owner}:{name}"), like, title, size: size.transpose()?, image: picture(folder, &format!("{name}_tile"))?, min_pick, hardness, light: light.transpose()?, light_below, glow: picture(folder, &format!("{name}_tile_glow"))?.map(|p| p.0), pylon, crystal, sign, drop, open, ore })
}

/// `[[wall]] name = "ember_wall", like = "Stone", drop = "none"`.
fn read_wall(folder: &Path, owner: &str, mut t: Table) -> Result<Wall, String> {
    let name = good_name(&mut t)?;
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the wall of vanilla it behaves like"))?;
    let like = wall_id::search_id(&like).filter(|id| *id > 0).ok_or(format!("{name}: vanilla has no wall {like:?}"))?;
    let drop = text(&mut t, "drop")?;
    nothing_left(&t).map_err(|e| format!("{name}: {e}"))?;
    Ok(Wall { key: format!("{owner}:{name}"), like, image: picture(folder, &format!("{name}_wall"))?, drop })
}

fn read_item(folder: &Path, owner: &str, mut t: Table) -> Result<Item, String> {
    let name = good_name(&mut t)?;
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the item of vanilla it starts from"))?;
    let like = item_id::search_id(&like).filter(|id| (1..VANILLA_ITEM_COUNT).contains(id)).ok_or(format!("{name}: vanilla has no item {like:?}"))?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let tooltip = text(&mut t, "tooltip")?.unwrap_or_default();
    let mut lists: Table = ["groups", "sets", "research", "buff", "use_sound", "places", "equip", "mount", "class"].iter().filter_map(|k| Some((k.to_string(), t.remove(*k)?))).collect();
    if t.get("shoot").is_some_and(Value::is_str) {
        lists.extend(t.remove("shoot").map(|v| ("shoot".to_string(), v)));
    }
    let worn = t.remove("worn").map_or(Ok(vec![]), |v| super::gear::read_worn(folder, like, v)).map_err(|e| format!("{name}: worn: {e}"))?;
    let wing_time = t.remove("wing_time").map(|v| whole(&v, 0, 1_000_000)).transpose().map_err(|e| format!("{name}: wing_time {e}"))?;
    if wing_time.is_some() && !worn.iter().any(|w| super::gear::WORN[w.at].name == "wings") {
        return Err(format!("{name}: wing_time is for wings with a picture of their own (worn)"));
    }
    let mut number = |key: &str, low: i64, none: i32| t.remove(key).map_or(Ok(none), |v| whole(&v, low, 1000)).map_err(|e| format!("{name}: {key} {e}"));
    let (frames, frame_time) = (number("frames", 1, 1)?, number("frame_time", 0, 0)?);
    let frames = [frames, frame_time, maybe(&mut t, "frames_back")?.unwrap_or(false).into()];
    let hold = t.remove("hold").map(|v| match v.as_array().map(|a| a.iter().map(|n| whole(n, -1000, 1000)).collect::<Result<Vec<_>, _>>()) {
        Some(Ok(n)) if n.len() == 2 => Ok([n[0], n[1]]),
        _ => Err(format!("{name}: hold is not [right, down]")),
    });
    let hold = hold.transpose()?.unwrap_or_default();
    let changes: Vec<(String, Value)> = t.into_iter().collect();
    let mut r = ItemRecord::new_item();
    for (n, v) in &changes {
        written(&mut r, n, v).map_err(|e| format!("{name}: {n} {e}"))?;
    }
    let image = sheet(folder, &name, 4096)?;
    if frames[0] > 1 && image.as_ref().is_none_or(|(_, (_, high))| high / frames[0] < 3) {
        return Err(format!("{name}: {} frames without a picture Images/{name}.png that is high enough", frames[0]));
    }
    Ok(Item { key: format!("{owner}:{name}"), like, title, tooltip, image, frames, hold, changes, worn, wing_time, lists })
}

/// Reads the whole picture, so that a broken one is said here and not only by the window.
fn picture_size(file: &Path, most: u32) -> Result<(i32, i32), String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|e| e.to_string())?;
    let (w, h) = (r.info().width, r.info().height);
    if w > most || h > most {
        return Err(format!("{w} x {h}: larger than {most}"));
    }
    let mut all = vec![0; r.output_buffer_size().ok_or("too large")?];
    r.next_frame(&mut all).map_err(|e| e.to_string())?;
    Ok((w as i32, h as i32))
}

pub(super) fn whole(v: &Value, low: i64, high: i64) -> Result<i32, String> {
    // tModLoader keeps some of these as fractions (`StaffMinionSlotsRequired`): 10.0 is 10.
    let n = v.as_integer().or(v.as_float().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map(|f| f as i64)).ok_or("is not a whole number")?;
    if (low..=high).contains(&n) { Ok(n as i32) } else { Err(format!("is not between {low} and {high}")) }
}
pub(super) fn part(v: &Value) -> Result<f32, String> {
    let n = v.as_float().or(v.as_integer().map(|n| n as f64)).ok_or("is not a number")?;
    if n.abs() <= 1e6 { Ok(n as f32) } else { Err("is too large".to_string()) }
}
pub(super) fn flag(v: &Value) -> Result<u8, String> {
    v.as_bool().map(u8::from).ok_or("is not true or false".to_string())
}

/// Sets a value as it is written in a file: numbers there are those of vanilla's kinds.
pub(super) fn written(r: &mut ItemRecord, name: &str, v: &Value) -> Result<(), String> {
    match name {
        "shoot" => whole(v, 0, PROJECTILE_TYPES as i64 - 1).map(drop)?,
        "buff_type" => whole(v, 0, VANILLA_BUFFS as i64 - 1).map(drop)?,
        "place_style" => whole(v, 0, 10_000).map(drop)?,
        "create_tile" | "create_wall" => return Err("is not known: what it puts down is `places`".into()),
        "mount_type" => return Err("is not known: what it calls is `mount`".into()),
        n if n.ends_with("_slot") => return Err("is not known: how it looks when worn is `worn`".into()),
        _ => {}
    }
    field(r, name, v)
}

/// Sets a value of an item by its name.
pub(crate) fn field(r: &mut ItemRecord, name: &str, v: &Value) -> Result<(), String> {
    // `{ add = 5 }`, `{ times = 0.9 }`: from what it is.
    if let Some(t) = v.as_table() {
        let (add, times) = (t.get("add").map_or(Ok(0.0), part)?, t.get("times").map_or(Ok(1.0), part)?);
        if t.is_empty() || t.keys().any(|k| k != "add" && k != "times") {
            return Err("is not { add = … } or { times = … }".into());
        }
        let (now, least, broken) = match name {
            "damage" => (r.damage as f32, 0.0, false),
            "defense" => (r.defense as f32, 0.0, false),
            "crit" => (r.crit as f32, 0.0, false),
            "mana" => (r.mana as f32, 0.0, false),
            "use_time" => (r.use_time as f32, 1.0, false),
            "use_animation" => (r.use_animation as f32, 1.0, false),
            "reuse_delay" => (r.reuse_delay as f32, 0.0, false),
            "pick" => (r.pick as f32, 0.0, false),
            "axe" => (r.axe as f32, 0.0, false),
            "hammer" => (r.hammer as f32, 0.0, false),
            "value" => (r.value as f32, 0.0, false),
            "tile_boost" => (r.tile_boost as f32, -100.0, false),
            "knock_back" => (r.knock_back, 0.0, true),
            "shoot_speed" => (r.shoot_speed, 0.0, true),
            "scale" => (r.scale, 0.0, true),
            _ => return Err("can only be set, not changed by so much".into()),
        };
        let new = (now * times + add).max(least);
        return field(r, name, &if broken { Value::Float(new as f64) } else { Value::Integer(new as i64) });
    }
    let within = |low: i64, high: i64| whole(v, low, high);
    let any = || within(-1_000_000_000, 1_000_000_000);
    let count = || within(0, 1_000_000_000);
    let slot = || within(-1, i8::MAX.into()).map(|n| n as i8);
    let (part, flag) = (|| part(v), || flag(v));
    macro_rules! one_of {
        ($($get:ident: $($f:ident)*;)*) => {
            match name {
                $($(stringify!($f) => r.$f = $get()?,)*)*
                "max_stack" => r.max_stack = within(1, 9999)?,
                "use_time" => r.use_time = within(1, 100_000)?,
                "use_animation" => r.use_animation = within(1, 100_000)?,
                "shoot" => r.shoot = within(0, i16::MAX.into())?,
                "buff_type" => r.buff_type = within(0, i16::MAX.into())?,
                "rare" => r.rare = within(-13, 11)?,
                "place_style" => r.place_style = within(0, 10_000)?,
                "create_tile" => r.create_tile = within(-1, u16::MAX.into())?,
                "create_wall" => r.create_wall = within(-1, u16::MAX.into())?,
                "mount_type" => r.mount_type = within(-1, i16::MAX.into())?,
                "head_slot" => r.head_slot = within(-1, i16::MAX.into())?,
                "body_slot" => r.body_slot = within(-1, i16::MAX.into())?,
                "leg_slot" => r.leg_slot = within(-1, i16::MAX.into())?,
                "place_style" => r.place_style = within(0, i16::MAX.into())?,
                _ => return Err("is not known".into()),
            }
        };
    }
    one_of! {
        any: life_regen mana_increase tile_boost armor_penetration crit;
        count: width height damage defense value mana heal_life heal_mana pick axe hammer fishing_pole bait reuse_delay buff_time alpha;
        part: knock_back shoot_speed scale;
        flag: auto_reuse use_turn consumable channel no_melee no_use_graphic potion accessory vanity melee magic ranged summon expert sentry not_ammo;
        slot: hand_on_slot hand_off_slot back_slot front_slot shoe_slot waist_slot wing_slot shield_slot neck_slot face_slot balloon_slot beard_slot;
    }
    Ok(())
}
