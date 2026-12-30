//! The things mods add and what they change, as the client knows it (plan 82, 14a to 14c). The game sends them once (kind 0x9A, `frame`), before anything that names one; their numbers
//! follow vanilla's. Empty without mods.

use super::defaults_table::VANILLA_ITEM_COUNT;
use super::recipe::RecipeEntry;
use super::recipe_table::{RecipeGroupDef, RECIPE_GROUPS};
use crate::item_record::ItemRecord;
use crate::projectile::PROJECTILE_TYPES;
use std::sync::{Arc, RwLock};

pub const KIND: u8 = 0x9A;
/// `BuffID.Count`.
pub const VANILLA_BUFFS: i32 = 401;
/// The kinds of `SoundID` from here on are the mods' sounds.
pub const FIRST_SOUND: i32 = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct ModItem {
    /// `mod:name`.
    pub key: String,
    /// The item of vanilla it is made from; its picture is used when there is no own one.
    pub like: i32,
    pub record: ItemRecord,
    pub color: [u8; 4],
    pub title: String,
    pub tooltip: String,
    /// The file of its picture, or empty.
    pub image: String,
    /// Its own picture has so many frames, one below the other, shown so many ticks each (0: the first stays), and it goes back the same way (1) or starts again.
    pub frames: [i32; 3],
    /// Where it is held when it is used like a gun or bow, from where vanilla would hold it.
    pub hold: [i32; 2],
}

/// An item of vanilla (or of a mod) that a mod changed (14b).
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    pub id: i32,
    pub record: ItemRecord,
    pub color: [u8; 4],
    pub title: Option<String>,
    pub tooltip: Option<String>,
}

/// A mod's projectile (14c-1).
#[derive(Clone, Debug, PartialEq)]
pub struct ModProjectile {
    pub key: String,
    /// The projectile of vanilla it behaves like; without a picture it is drawn as that one.
    pub like: i32,
    pub title: String,
    pub image: String,
    /// So many in the picture, one below the other.
    pub frames: i32,
    /// Drawn as bright as it is.
    pub glow: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModBuff {
    pub key: String,
    /// The buff of vanilla whose picture it has without an own one.
    pub like: i32,
    pub title: String,
    pub tooltip: String,
    pub image: String,
}

/// `NPCID.Count`.
pub const VANILLA_NPCS: i32 = 697;
/// The banners of mods' NPCs follow vanilla's, in the order of the NPCs.
pub const VANILLA_BANNERS: i32 = 293;
/// The mods' own music: numbers from `MusicID.Count` on.
pub const FIRST_MUSIC: i32 = 105;
/// The heads of the mods' NPCs are `Images/NPC_Head_…` and, for bosses, `Images/NPC_Head_Boss_…` from here on, by the place of the NPC among the mods'.
pub const FIRST_HEAD: i32 = 1000;

/// A mod's NPC (14c-2). In the snapshot it goes as `like`, with its own number in `visual_index`.
#[derive(Clone, Debug, PartialEq)]
pub struct ModNpc {
    pub key: String,
    pub like: i32,
    pub title: String,
    pub image: String,
    pub head: String,
    pub boss: bool,
    /// 0: the picture has the frames of `like`.
    pub frames: i32,
    pub frame_time: i32,
    pub glow: bool,
}

/// `TileID.Count` and `WallID.Count`.
pub const VANILLA_TILES: i32 = 754;
pub const VANILLA_WALLS: i32 = 367;

/// A mod's tile (14c-3a). The window treats it as `like`, but for its picture (laid out as that one's), its light and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct ModTile {
    pub key: String,
    pub like: i32,
    pub title: String,
    pub image: String,
    pub light: Option<[f32; 3]>,
    /// It gives light only where its frame is left of this (lamps that are out); 0: everywhere.
    pub light_below: i32,
    /// What is drawn over it as bright as it is, or empty.
    pub glow: String,
    /// The kind of pylon it is, from [`VANILLA_PYLONS`] on, or 0; the pictures of its crystal and its sign on the map; the item it is.
    pub pylon: u8,
    pub crystal: String,
    /// Of one of its 8 pictures.
    pub crystal_size: [i32; 2],
    pub sign: String,
    pub item: i32,
}
/// `TeleportPylonType.Count`.
pub const VANILLA_PYLONS: u8 = 11;
#[derive(Clone, Debug, PartialEq)]
pub struct ModWall {
    pub key: String,
    pub like: i32,
    pub image: String,
}

/// 14c-3b: the places something worn is drawn at, and what vanilla calls the pictures there. A mod's piece with a picture of its own has a number of its own
/// from `count` on; the window draws it as `like` with the other picture.
pub struct WornAt {
    pub name: &'static str,
    /// `ArmorIDs.….Count`.
    pub count: i32,
    pub pictures: &'static [&'static str],
}
pub const WORN: [WornAt; 15] = [
    WornAt { name: "head", count: 293, pictures: &["Armor_Head"] },
    WornAt { name: "body", count: 262, pictures: &["Armor/Armor"] },
    WornAt { name: "legs", count: 254, pictures: &["Armor_Legs"] },
    WornAt { name: "hand_on", count: 33, pictures: &["Acc_HandsOn", "Accessories/Acc_HandsOn"] },
    WornAt { name: "hand_off", count: 19, pictures: &["Acc_HandsOff", "Accessories/Acc_HandsOff"] },
    WornAt { name: "back", count: 42, pictures: &["Acc_Back", "BackPack"] },
    WornAt { name: "front", count: 18, pictures: &["Acc_Front"] },
    WornAt { name: "shoes", count: 31, pictures: &["Acc_Shoes"] },
    WornAt { name: "waist", count: 18, pictures: &["Acc_Waist"] },
    WornAt { name: "wings", count: 52, pictures: &["Wings"] },
    WornAt { name: "shield", count: 13, pictures: &["Acc_Shield"] },
    WornAt { name: "neck", count: 15, pictures: &["Acc_Neck"] },
    WornAt { name: "face", count: 24, pictures: &["Acc_Face"] },
    WornAt { name: "balloon", count: 20, pictures: &["Acc_Balloon"] },
    WornAt { name: "beard", count: 5, pictures: &["Acc_Beard"] },
];
#[derive(Clone, Debug, PartialEq)]
pub struct ModWorn {
    /// Of `WORN`.
    pub at: i32,
    pub own: i32,
    pub like: i32,
    pub image: String,
}
/// What the own picture of a worn piece, or of a part of a mount, is called among the files.
pub fn worn_key(at: i32, own: i32) -> String {
    format!("Images/Mods/Worn_{at}_{own}")
}
pub fn mount_key(buff: i32, part: usize) -> String {
    format!("Images/Mods/Mount_{buff}_{part}")
}

/// `MountID.Count`.
pub const VANILLA_MOUNTS: i32 = 66;
/// A mod's mount. The snapshot has the kind it is like and its own buff, which says whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct ModMount {
    pub buff: i32,
    /// Behind the rider, before him, what vanilla has besides at both, and what of the four shines; all empty: as the one it is like.
    pub images: [String; 8],
    /// It is laid out in its own way.
    pub look: Option<MountLook>,
}
/// How the pictures of a mod's mount lie, as vanilla's `MountData` has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MountLook {
    pub frames: i32,
    pub size: (i32, i32),
    pub offset: (i32, i32),
    pub rider_offsets: Vec<i32>,
    pub minecart: bool,
}
/// A mod's prefix, from `prefix::VANILLA_PREFIXES` on.
#[derive(Clone, Debug, PartialEq)]
pub struct ModPrefix {
    pub key: String,
    pub title: String,
    /// The lines it adds to an item's.
    pub tooltip: String,
}

/// What the bestiary says of an NPC that is a mod's or changed by one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub npc: i32,
    pub life_max: i32,
    pub defense: i32,
    pub damage: i32,
    pub knock_back: f32,
    pub value: f32,
    pub drops: Vec<PageDrop>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PageDrop {
    pub item: i32,
    pub stack: (i32, i32),
    pub rate: f32,
    pub notes: Vec<String>,
}

/// All the window has to know of the mods.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mods {
    /// The new items, from `VANILLA_ITEM_COUNT` on.
    pub items: Vec<ModItem>,
    /// From `PROJECTILE_TYPES` and `VANILLA_BUFFS` on.
    pub projectiles: Vec<ModProjectile>,
    pub buffs: Vec<ModBuff>,
    /// The files of the sounds from `FIRST_SOUND` on.
    pub sounds: Vec<String>,
    pub changed: Vec<Changed>,
    pub npcs: Vec<ModNpc>,
    pub pages: Vec<Page>,
    /// From `VANILLA_TILES` and `VANILLA_WALLS` on.
    pub tiles: Vec<ModTile>,
    pub walls: Vec<ModWall>,
    pub worn: Vec<ModWorn>,
    pub mounts: Vec<ModMount>,
    pub prefixes: Vec<ModPrefix>,
    /// The kinds of damage: what stands behind the number ("ember damage").
    pub classes: Vec<String>,
    /// Which items (sorted) do which kind.
    pub classed: Vec<(i32, i32)>,
    /// The mods' tiles something is made at; they follow `STATION_TILES` in the snapshot.
    pub stations: Vec<i32>,
    /// `Main.recipe` whole, and the items of each recipe group; empty when they are vanilla's.
    pub recipes: Vec<RecipeEntry>,
    pub groups: Vec<Vec<i32>>,
    /// Other texts by their keys.
    pub texts: Vec<(String, String)>,
    /// 14d: the files of the music from `FIRST_MUSIC` on, and the pictures code draws, by `mod:name`.
    pub music: Vec<String>,
    pub pictures: Vec<(String, String)>,
    /// 14e.
    pub shaders: Vec<ModShader>,
    /// What each key does, by `mod:name`, and the name of the key.
    pub keys: Vec<(String, String)>,
}

/// A shader of a mod: `Shaders/NAME.sky.glsl` (behind the world) or `Shaders/NAME.screen.glsl` (over the finished picture).
#[derive(Clone, Debug, PartialEq)]
pub struct ModShader {
    pub key: String,
    pub sky: bool,
    pub file: String,
}

/// What the mods want to have shown now (kind 0x9C), sent when it changes.
pub const SHOW_KIND: u8 = 0x9C;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    /// 0: what vanilla would play.
    pub music: i32,
    /// The color of the sky and how much of it, 0 to 1.
    pub sky: Option<([f32; 3], f32)>,
    /// Layers of vanilla's interface that are not drawn.
    pub hidden: Vec<String>,
    /// Shaders that run: strength and three numbers of their own.
    pub shaders: Vec<(String, [f32; 4])>,
    pub drawn: Vec<Drawn>,
    /// A field of a mod is written into: what is typed goes there, and the keys do nothing else.
    pub writing: bool,
    /// At the pointer: a text, or what vanilla says about an item (its kind and how many).
    pub hint: Option<(String, i32, i32)>,
    /// Light the mods add on every tile, as tModLoader's `GlobalWall.ModifyLight` does; 0 to 1.
    pub light: [f32; 3],
}
/// Where the numbers of `Drawn.at` count from: `BEHIND` (the tiles) and `WORLD` are places in the world, the others corners of the window.
pub mod place {
    pub const BEHIND: i32 = 0;
    pub const WORLD: i32 = 1;
    pub const TOP_LEFT: i32 = 2;
    pub const TOP_RIGHT: i32 = 3;
    pub const BOTTOM_LEFT: i32 = 4;
    pub const BOTTOM_RIGHT: i32 = 5;
    pub const CENTRE: i32 = 6;
    /// In the world too, right before and after vanilla draws its creatures and projectiles.
    pub const UNDER_NPCS: i32 = 7;
    pub const OVER_NPCS: i32 = 8;
    pub const UNDER_PROJECTILES: i32 = 9;
    pub const OVER_PROJECTILES: i32 = 10;
    pub fn in_world(place: i32) -> bool {
        !(TOP_LEFT..=CENTRE).contains(&place)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub place: i32,
    /// Above 0: a click on it goes to the mod with this number. `of`: which mod.
    pub id: i32,
    pub of: i32,
    pub at: [f32; 2],
    /// Of a box its size; of a text and a picture the first is the scale.
    pub size: [f32; 2],
    pub color: [u8; 4],
    pub what: DrawnWhat,
}
#[derive(Clone, Debug, PartialEq)]
pub enum DrawnWhat {
    Text(String),
    Box,
    /// By `mod:name`, or one of vanilla by its file (`Images/Item_1`).
    Picture(String),
    /// A part of a picture as `SpriteBatch.Draw` has it: turned about `origin`, `size` is its scale in both directions, and `color` is multiplied with its
    /// alpha already (with an alpha of 0 it adds up).
    Sprite { picture: String, part: [i32; 4], turn: f32, origin: [f32; 2], flip: u8 },
    /// A box with round corners (upper left, upper right, lower right, lower left), a border inside of it, and no picture.
    Shape { round: [f32; 4], border: f32, rim: [u8; 4] },
    /// A text without marks in one of vanilla's fonts (0 stacks, 1 the usual one, 2 the large one), with a border of this width.
    Letters { text: String, font: u8, border: f32, rim: [u8; 4] },
    /// An item as in a slot, `at` its middle; `size`: how large it may be, and the scale.
    Item { kind: i32, stack: i32 },
    /// What follows shows only inside of this (and of those around it), until as many `Unclip`.
    Clip,
    Unclip,
}
/// The light at a tile, as `Lighting.GetColor`: the window says it; white where there is none.
type LightAt = Box<dyn Fn(i32, i32) -> [u8; 4] + Send + Sync>;
static LIGHT: std::sync::RwLock<Option<LightAt>> = std::sync::RwLock::new(None);
pub fn set_light(l: LightAt) {
    *LIGHT.write().unwrap_or_else(|e| e.into_inner()) = Some(l);
}
pub fn light_at(x: i32, y: i32) -> [u8; 4] {
    LIGHT.read().unwrap_or_else(|e| e.into_inner()).as_ref().map_or([255; 4], |l| l(x, y))
}
/// How large a text is in the letters of the window (marks for colors and the like are not counted). The window says how; at a server nobody asks.
type Measure = Box<dyn Fn(&str) -> [f32; 2] + Send + Sync>;
static LETTERS: std::sync::OnceLock<Measure> = std::sync::OnceLock::new();
pub fn set_letters(m: Measure) {
    let _ = LETTERS.set(m);
}
pub fn size_of_text(t: &str) -> [f32; 2] {
    let t = with_keys(t, |k| all().1.keys.iter().find(|a| a.0 == k).map(|a| a.1.clone()));
    LETTERS.get().map_or_else(|| [t.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 10.0, t.lines().count() as f32 * 28.0], |m| m(&t))
}
/// The same for one of vanilla's fonts by its number, without marks.
type MeasureIn = Box<dyn Fn(u8, &str) -> [f32; 2] + Send + Sync>;
static FONTS: std::sync::OnceLock<MeasureIn> = std::sync::OnceLock::new();
pub fn set_fonts(m: MeasureIn) {
    let _ = FONTS.set(m);
}
/// How large one of vanilla's pictures is, by its key; the window has them.
type SizeOf = Box<dyn Fn(&str) -> Option<[i32; 2]> + Send + Sync>;
static SIZES: std::sync::OnceLock<SizeOf> = std::sync::OnceLock::new();
pub fn set_sizes(m: SizeOf) {
    let _ = SIZES.set(m);
}
pub fn size_of_picture(key: &str) -> Option<[i32; 2]> {
    SIZES.get()?(key)
}
pub fn size_in_font(font: u8, t: &str) -> [f32; 2] {
    FONTS.get().map_or([t.chars().count() as f32 * 10.0, 28.0], |m| m(font, t))
}
/// `{key:mod:name}` in a text is what the player has bound to it.
pub fn with_keys(t: &str, bound: impl Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), t);
    while let Some((before, after)) = rest.split_once("{key:") {
        let Some((key, end)) = after.split_once('}') else { break };
        out.push_str(before);
        out.push_str(bound(key).as_deref().filter(|k| !k.is_empty()).unwrap_or("NONE"));
        rest = end;
    }
    out + rest
}
static SHOW: RwLock<Option<Arc<Show>>> = RwLock::new(None);
pub fn show() -> Arc<Show> {
    SHOW.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}
pub fn set_show(s: Show) {
    *SHOW.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(s));
}
pub fn show_frame(s: &Show) -> Vec<u8> {
    let mut b = Out(vec![SHOW_KIND]);
    b.number(s.music);
    let (c, much) = s.sky.unwrap_or_default();
    b.number(s.sky.is_some() as i32);
    c.into_iter().chain([much]).for_each(|v| b.number(v.to_bits() as i32));
    b.number(s.hidden.len() as i32);
    s.hidden.iter().for_each(|h| b.text(h));
    b.number(s.shaders.len() as i32);
    for (k, v) in &s.shaders {
        b.text(k);
        v.iter().for_each(|v| b.number(v.to_bits() as i32));
    }
    b.number(s.drawn.len() as i32);
    for d in &s.drawn {
        let (what, text) = match &d.what {
            DrawnWhat::Text(t) => (0, t.as_str()),
            DrawnWhat::Box => (1, ""),
            DrawnWhat::Picture(p) => (2, p.as_str()),
            DrawnWhat::Sprite { picture, .. } => (3, picture.as_str()),
            DrawnWhat::Shape { .. } => (4, ""),
            DrawnWhat::Letters { text, .. } => (5, text.as_str()),
            DrawnWhat::Item { .. } => (6, ""),
            DrawnWhat::Clip => (7, ""),
            DrawnWhat::Unclip => (8, ""),
        };
        [d.place, d.id, d.of, i32::from_le_bytes(d.color), what].into_iter().chain(d.at.iter().chain(&d.size).map(|v| v.to_bits() as i32)).for_each(|n| b.number(n));
        b.text(text);
        if let DrawnWhat::Sprite { part, turn, origin, flip, .. } = &d.what {
            part.iter().for_each(|n| b.number(*n));
            [*turn, origin[0], origin[1]].iter().for_each(|v| b.number(v.to_bits() as i32));
            b.number(*flip as i32);
        }
        match &d.what {
            DrawnWhat::Shape { round, border, rim } => {
                round.iter().chain([border]).for_each(|v| b.number(v.to_bits() as i32));
                b.number(i32::from_le_bytes(*rim));
            }
            DrawnWhat::Letters { font, border, rim, .. } => [*font as i32, border.to_bits() as i32, i32::from_le_bytes(*rim)].into_iter().for_each(|n| b.number(n)),
            DrawnWhat::Item { kind, stack } => [*kind, *stack].into_iter().for_each(|n| b.number(n)),
            _ => {}
        }
    }
    b.number(s.writing as i32);
    b.number(s.hint.is_some() as i32);
    if let Some((t, kind, stack)) = &s.hint {
        b.text(t);
        b.number(*kind);
        b.number(*stack);
    }
    s.light.iter().for_each(|v| b.number(v.to_bits() as i32));
    b.0
}
pub fn take_show(b: &[u8]) -> Result<Show, String> {
    let mut r = Rest(b);
    if r.take(1)? != [SHOW_KIND] {
        return Err("not a frame of kind 0x9C".into());
    }
    let music = r.number()?;
    let sky = r.number()? != 0;
    let color = ([r.part()?, r.part()?, r.part()?], r.part()?);
    let s = Show {
        music,
        sky: sky.then_some(color),
        hidden: r.list(Rest::text)?,
        shaders: r.list(|r| Ok((r.text()?, [r.part()?, r.part()?, r.part()?, r.part()?])))?,
        drawn: r.list(|r| {
            let (place, id, of, color, what) = (r.number()?, r.number()?, r.number()?, r.number()?.to_le_bytes(), r.number()?);
            let (at, size) = ([r.part()?, r.part()?], [r.part()?, r.part()?]);
            let text = r.text()?;
            let what = match what {
                0 => DrawnWhat::Text(text),
                1 => DrawnWhat::Box,
                2 => DrawnWhat::Picture(text),
                3 => DrawnWhat::Sprite { picture: text, part: [r.number()?, r.number()?, r.number()?, r.number()?], turn: r.part()?, origin: [r.part()?, r.part()?], flip: r.number()? as u8 },
                4 => DrawnWhat::Shape { round: [r.part()?, r.part()?, r.part()?, r.part()?], border: r.part()?, rim: r.number()?.to_le_bytes() },
                5 => DrawnWhat::Letters { text, font: r.number()? as u8, border: r.part()?, rim: r.number()?.to_le_bytes() },
                6 => DrawnWhat::Item { kind: r.number()?, stack: r.number()? },
                7 => DrawnWhat::Clip,
                8 => DrawnWhat::Unclip,
                n => return Err(format!("something to draw of kind {n}")),
            };
            Ok(Drawn { place, id, of, at, size, color, what })
        })?,
        writing: r.number()? != 0,
        hint: if r.number()? != 0 { Some((r.text()?, r.number()?, r.number()?)) } else { None },
        light: [r.part()?, r.part()?, r.part()?],
    };
    if r.0.is_empty() { Ok(s) } else { Err("a frame of kind 0x9C with more than it says".into()) }
}

/// How often they were set, and what they are.
static ALL: RwLock<(u64, Option<Arc<Mods>>)> = RwLock::new((0, None));
/// The groups as the recipe code wants them. Kept for good; they change with the mods only.
static GROUPS: RwLock<&'static [RecipeGroupDef]> = RwLock::new(RECIPE_GROUPS);

pub fn set(all: Mods) {
    let mut now = ALL.write().unwrap_or_else(|e| e.into_inner());
    // Every new connection says them; mostly nothing has changed.
    if now.1.as_deref() != Some(&all) {
        let groups: &'static [RecipeGroupDef] = match all.groups.is_empty() {
            true => RECIPE_GROUPS,
            false => all.groups.iter().map(|g| RecipeGroupDef { name: "", items: g.clone().leak() }).collect::<Vec<_>>().leak(),
        };
        *GROUPS.write().unwrap_or_else(|e| e.into_inner()) = groups;
        *now = (now.0 + 1, Some(Arc::new(all)));
    }
}

/// How often they changed, and what they are.
pub fn all() -> (u64, Arc<Mods>) {
    let now = ALL.read().unwrap_or_else(|e| e.into_inner());
    (now.0, now.1.clone().unwrap_or_default())
}

/// `RecipeGroups`, with the items of mods.
pub fn groups() -> &'static [RecipeGroupDef] {
    *GROUPS.read().unwrap_or_else(|e| e.into_inner())
}

pub fn get(id: i32) -> Option<ModItem> {
    if id < VANILLA_ITEM_COUNT {
        return None;
    }
    all().1.items.get((id - VANILLA_ITEM_COUNT) as usize).cloned()
}

/// Whether a projectile is a mod's; `projectile` is the way to its values.
pub fn is_projectile(id: i32) -> bool {
    id >= PROJECTILE_TYPES as i32
}
pub fn projectile(id: i32) -> Option<ModProjectile> {
    let n = usize::try_from(id - PROJECTILE_TYPES as i32).ok()?;
    all().1.projectiles.get(n).cloned()
}

/// The number of an NPC of the snapshot: a mod's own, or `type_`.
pub fn npc_of(e: &crate::sim::snapshot::EntitySnap) -> i32 {
    if i32::from(e.visual_index) >= VANILLA_NPCS { i32::from(e.visual_index) } else { e.type_ }
}
pub fn npc(id: i32) -> Option<ModNpc> {
    let n = usize::try_from(id.checked_sub(VANILLA_NPCS)?).ok()?;
    all().1.npcs.get(n).cloned()
}
/// The place of a mod's NPC among the mods', when it has a head of its own for the boss's bar.
pub fn boss_head(id: i32) -> Option<i32> {
    npc(id).filter(|n| n.boss && !n.head.is_empty()).map(|_| id - VANILLA_NPCS)
}
/// The number whose picture an NPC has: its own, or that of the one it is like.
pub fn npc_look(e: &crate::sim::snapshot::EntitySnap) -> i32 {
    let own = npc_of(e);
    if npc(own).is_some_and(|n| !n.image.is_empty()) { own } else { e.type_ }
}

pub fn prefix(id: i32) -> Option<ModPrefix> {
    let n = usize::try_from(id.checked_sub(super::prefix::VANILLA_PREFIXES)?).ok()?;
    all().1.prefixes.get(n).cloned()
}
/// The kind of damage of an item, when it is a mod's.
pub fn class(item: i32) -> Option<i32> {
    let all = all().1;
    all.classed.binary_search_by_key(&item, |c| c.0).ok().map(|n| all.classed[n].1)
}
pub fn class_title(item: i32) -> Option<String> {
    let c = class(item)?;
    all().1.classes.get(c as usize).cloned()
}

/// What the local player has of each kind of damage of the mods besides vanilla's (kind 0x9B): so much more damage and chance of a critical hit.
pub const BONUS_KIND: u8 = 0x9B;
static BONUS: RwLock<Vec<(f32, i32)>> = RwLock::new(Vec::new());
pub fn bonus(item: i32) -> (f32, i32) {
    let now = BONUS.read().unwrap_or_else(|e| e.into_inner());
    class(item).and_then(|c| now.get(c as usize).copied()).unwrap_or_default()
}
pub fn bonus_frame(all: &[(f32, i32)]) -> Vec<u8> {
    let rows = all.iter().flat_map(|(d, c)| [d.to_le_bytes(), c.to_le_bytes()]).flatten();
    [BONUS_KIND].into_iter().chain(rows).collect()
}
pub fn take_bonus(b: &[u8]) -> Result<(), String> {
    let rows = b.strip_prefix(&[BONUS_KIND]).filter(|r| r.len() % 8 == 0).ok_or("not a whole frame of kind 0x9B")?;
    let all = rows.chunks_exact(8).map(|r| (f32::from_le_bytes(r[..4].try_into().unwrap()), i32::from_le_bytes(r[4..].try_into().unwrap()))).collect();
    *BONUS.write().unwrap_or_else(|e| e.into_inner()) = all;
    Ok(())
}

pub fn tile(id: i32) -> Option<ModTile> {
    let n = usize::try_from(id.checked_sub(VANILLA_TILES)?).ok()?;
    all().1.tiles.get(n).cloned()
}
/// Everything something can be made at, by the bits of the snapshot.
pub fn stations() -> Vec<i32> {
    crate::sim::snapshot::STATION_TILES.into_iter().chain(all().1.stations.iter().copied()).collect()
}

/// `Main.projFrames` of a mod's projectile.
pub fn projectile_frames(id: i32) -> i32 {
    let n = usize::try_from(id - PROJECTILE_TYPES as i32).ok();
    n.and_then(|n| all().1.projectiles.get(n).map(|p| p.frames.max(1))).unwrap_or(1)
}

/// The values of an item that is a mod's or changed by one.
pub fn record(id: i32) -> Option<(ItemRecord, [u8; 4])> {
    let all = all().1;
    let new = usize::try_from(id - VANILLA_ITEM_COUNT).ok().and_then(|n| all.items.get(n)).map(|i| (i.record, i.color));
    new.or_else(|| all.changed.binary_search_by_key(&id, |c| c.id).ok().map(|n| (all.changed[n].record, all.changed[n].color)))
}

/// `ItemID.Count` with the mods' items.
pub fn count() -> i32 {
    VANILLA_ITEM_COUNT + all().1.items.len() as i32
}

/// The item of vanilla a mod's item is made from; one of vanilla itself.
pub fn like(id: i32) -> i32 {
    get(id).map_or(id, |i| i.like)
}

/// The item whose picture is shown for this one: a mod's without a picture of its own has that of the one it is like.
pub fn look(id: i32) -> i32 {
    match get(id) {
        Some(i) if i.image.is_empty() => i.like,
        _ => id,
    }
}

/// The frames of the picture of a mod's item: (ticks for each, how many, back the same way); none: it is shown whole.
pub fn item_frames(id: i32) -> Option<(i32, i32, bool)> {
    get(id).filter(|i| i.frames[0] > 1 && !i.image.is_empty()).map(|i| (if i.frames[1] == 0 { i32::MAX } else { i.frames[1] }, i.frames[0], i.frames[2] != 0))
}

const RECORD: usize = std::mem::size_of::<ItemRecord>();

struct Out(Vec<u8>);
impl Out {
    fn number(&mut self, n: i32) {
        self.0.extend(n.to_le_bytes());
    }
    fn text(&mut self, s: &str) {
        self.number(s.len() as i32);
        self.0.extend(s.as_bytes());
    }
    fn record(&mut self, r: &ItemRecord, color: [u8; 4]) {
        // SAFETY: `ItemRecord` is packed plain numbers.
        self.0.extend(unsafe { std::slice::from_raw_parts((&raw const *r).cast::<u8>(), RECORD) });
        self.0.extend(color);
    }
    fn pairs(&mut self, v: &[(i32, i32)]) {
        self.number(v.len() as i32);
        v.iter().for_each(|p| [p.0, p.1].into_iter().for_each(|n| self.number(n)));
    }
    fn numbers(&mut self, v: &[i32]) {
        self.number(v.len() as i32);
        v.iter().for_each(|n| self.number(*n));
    }
}
struct Rest<'a>(&'a [u8]);
impl<'a> Rest<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, rest) = self.0.split_at_checked(n).ok_or("a frame of the mods that ends early")?;
        self.0 = rest;
        Ok(a)
    }
    fn number(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn part(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.number()? as u32))
    }
    fn text(&mut self) -> Result<String, String> {
        let n = self.number()? as u32 as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|e| e.to_string())
    }
    fn record(&mut self) -> Result<(ItemRecord, [u8; 4]), String> {
        // SAFETY: as in `frame`; any bytes are valid numbers.
        let r = unsafe { std::ptr::read_unaligned(self.take(RECORD)?.as_ptr().cast::<ItemRecord>()) };
        Ok((r, self.take(4)?.try_into().unwrap()))
    }
    fn list<T>(&mut self, one: impl Fn(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
        let n = self.number()?;
        (0..n).map(|_| one(self)).collect()
    }
    fn pairs(&mut self) -> Result<Vec<(i32, i32)>, String> {
        self.list(|r| Ok((r.number()?, r.number()?)))
    }
}

/// Kind 0x9A.
pub fn frame(all: &Mods) -> Vec<u8> {
    let mut b = Out(vec![KIND]);
    b.number(all.items.len() as i32);
    for i in &all.items {
        b.number(i.like);
        b.record(&i.record, i.color);
        [&i.key, &i.title, &i.tooltip, &i.image].into_iter().for_each(|s| b.text(s));
        i.frames.into_iter().chain(i.hold).for_each(|n| b.number(n));
    }
    b.number(all.projectiles.len() as i32);
    for p in &all.projectiles {
        [p.like, p.frames, p.glow as i32].into_iter().for_each(|n| b.number(n));
        [&p.key, &p.title, &p.image].into_iter().for_each(|s| b.text(s));
    }
    b.number(all.buffs.len() as i32);
    for p in &all.buffs {
        b.number(p.like);
        [&p.key, &p.title, &p.tooltip, &p.image].into_iter().for_each(|s| b.text(s));
    }
    b.number(all.sounds.len() as i32);
    all.sounds.iter().for_each(|s| b.text(s));
    b.number(all.changed.len() as i32);
    for c in &all.changed {
        b.number(c.id);
        b.record(&c.record, c.color);
        for t in [&c.title, &c.tooltip] {
            b.number(t.is_some() as i32);
            b.text(t.as_deref().unwrap_or_default());
        }
    }
    b.number(all.npcs.len() as i32);
    for n in &all.npcs {
        [n.like, n.boss as i32, n.frames, n.frame_time, n.glow as i32].into_iter().for_each(|n| b.number(n));
        [&n.key, &n.title, &n.image, &n.head].into_iter().for_each(|s| b.text(s));
    }
    b.number(all.pages.len() as i32);
    for p in &all.pages {
        [p.npc, p.life_max, p.defense, p.damage, p.knock_back.to_bits() as i32, p.value.to_bits() as i32, p.drops.len() as i32].into_iter().for_each(|n| b.number(n));
        for d in &p.drops {
            [d.item, d.stack.0, d.stack.1, d.rate.to_bits() as i32, d.notes.len() as i32].into_iter().for_each(|n| b.number(n));
            d.notes.iter().for_each(|s| b.text(s));
        }
    }
    b.number(all.tiles.len() as i32);
    for t in &all.tiles {
        [t.like, t.light.is_some() as i32].into_iter().chain(t.light.unwrap_or_default().map(|l| l.to_bits() as i32)).for_each(|n| b.number(n));
        [&t.key, &t.title, &t.image, &t.glow, &t.crystal, &t.sign].into_iter().for_each(|s| b.text(s));
        [t.light_below, i32::from(t.pylon), t.crystal_size[0], t.crystal_size[1], t.item].into_iter().for_each(|n| b.number(n));
    }
    b.number(all.walls.len() as i32);
    for w in &all.walls {
        b.number(w.like);
        [&w.key, &w.image].into_iter().for_each(|s| b.text(s));
    }
    b.number(all.worn.len() as i32);
    for w in &all.worn {
        [w.at, w.own, w.like].into_iter().for_each(|n| b.number(n));
        b.text(&w.image);
    }
    b.number(all.mounts.len() as i32);
    for m in &all.mounts {
        b.number(m.buff);
        m.images.iter().for_each(|s| b.text(s));
        b.number(m.look.is_some() as i32);
        if let Some(l) = &m.look {
            [l.frames, l.size.0, l.size.1, l.offset.0, l.offset.1, l.minecart as i32].into_iter().for_each(|n| b.number(n));
            b.numbers(&l.rider_offsets);
        }
    }
    b.number(all.prefixes.len() as i32);
    all.prefixes.iter().flat_map(|p| [&p.key, &p.title, &p.tooltip]).for_each(|s| b.text(s));
    b.number(all.classes.len() as i32);
    all.classes.iter().for_each(|s| b.text(s));
    b.pairs(&all.classed);
    b.numbers(&all.stations);
    b.number(all.recipes.len() as i32);
    for r in &all.recipes {
        [r.result.0, r.result.1, r.station, r.flags as i32].into_iter().for_each(|n| b.number(n));
        b.pairs(&r.ingredients);
        b.numbers(&r.groups);
        b.pairs(&r.shimmer);
    }
    b.number(all.groups.len() as i32);
    all.groups.iter().for_each(|g| b.numbers(g));
    b.number(all.texts.len() as i32);
    let pairs = |b: &mut Out, v: &[(String, String)]| {
        v.iter().for_each(|(k, t)| {
            b.text(k);
            b.text(t);
        })
    };
    pairs(&mut b, &all.texts);
    b.number(all.music.len() as i32);
    all.music.iter().for_each(|m| b.text(m));
    b.number(all.pictures.len() as i32);
    pairs(&mut b, &all.pictures);
    b.number(all.shaders.len() as i32);
    for s in &all.shaders {
        b.number(s.sky as i32);
        b.text(&s.key);
        b.text(&s.file);
    }
    b.number(all.keys.len() as i32);
    pairs(&mut b, &all.keys);
    b.0
}

pub fn decode(b: &[u8]) -> Result<Mods, String> {
    let mut r = Rest(b);
    if r.take(1)? != [KIND] {
        return Err("not a frame of kind 0x9A".into());
    }
    let all = Mods {
        items: r.list(|r| {
            let like = r.number()?;
            let (record, color) = r.record()?;
            Ok(ModItem { like, record, color, key: r.text()?, title: r.text()?, tooltip: r.text()?, image: r.text()?, frames: [r.number()?, r.number()?.max(0), r.number()?], hold: [r.number()?, r.number()?] })
        })?,
        projectiles: r.list(|r| {
            let (like, frames, glow) = (r.number()?, r.number()?, r.number()? != 0);
            Ok(ModProjectile { like, frames, glow, key: r.text()?, title: r.text()?, image: r.text()? })
        })?,
        buffs: r.list(|r| Ok(ModBuff { like: r.number()?, key: r.text()?, title: r.text()?, tooltip: r.text()?, image: r.text()? }))?,
        sounds: r.list(Rest::text)?,
        changed: r.list(|r| {
            let id = r.number()?;
            let (record, color) = r.record()?;
            let maybe = |r: &mut Rest| -> Result<Option<String>, String> {
                let there = r.number()? != 0;
                Ok(Some(r.text()?).filter(|_| there))
            };
            Ok(Changed { id, record, color, title: maybe(r)?, tooltip: maybe(r)? })
        })?,
        npcs: r.list(|r| {
            let (like, boss, frames, frame_time, glow) = (r.number()?, r.number()? != 0, r.number()?, r.number()?, r.number()? != 0);
            Ok(ModNpc { like, boss, frames, frame_time, glow, key: r.text()?, title: r.text()?, image: r.text()?, head: r.text()? })
        })?,
        pages: r.list(|r| {
            let drop = |r: &mut Rest| Ok(PageDrop { item: r.number()?, stack: (r.number()?, r.number()?), rate: r.part()?, notes: r.list(Rest::text)? });
            Ok(Page { npc: r.number()?, life_max: r.number()?, defense: r.number()?, damage: r.number()?, knock_back: r.part()?, value: r.part()?, drops: r.list(drop)? })
        })?,
        tiles: r.list(|r| {
            let (like, lit, light) = (r.number()?, r.number()? != 0, [r.part()?, r.part()?, r.part()?]);
            Ok(ModTile { like, light: Some(light).filter(|_| lit), key: r.text()?, title: r.text()?, image: r.text()?, glow: r.text()?, crystal: r.text()?, sign: r.text()?, light_below: r.number()?, pylon: u8::try_from(r.number()?).map_err(|e| e.to_string())?, crystal_size: [r.number()?, r.number()?], item: r.number()? })
        })?,
        walls: r.list(|r| Ok(ModWall { like: r.number()?, key: r.text()?, image: r.text()? }))?,
        worn: r.list(|r| Ok(ModWorn { at: r.number()?, own: r.number()?, like: r.number()?, image: r.text()? }))?,
        mounts: r.list(|r| Ok(ModMount {
            buff: r.number()?,
            images: [r.text()?, r.text()?, r.text()?, r.text()?, r.text()?, r.text()?, r.text()?, r.text()?],
            look: match r.number()? {
                0 => None,
                _ => {
                    let mut n = || r.number();
                    let (frames, size, offset, minecart) = (n()?, (n()?, n()?), (n()?, n()?), n()? != 0);
                    Some(MountLook { frames, size, offset, minecart, rider_offsets: r.list(Rest::number)? })
                }
            },
        }))?,
        prefixes: r.list(|r| Ok(ModPrefix { key: r.text()?, title: r.text()?, tooltip: r.text()? }))?,
        classes: r.list(Rest::text)?,
        classed: r.pairs()?,
        stations: r.list(Rest::number)?,
        recipes: r.list(|r| {
            let (result, station, flags) = ((r.number()?, r.number()?), r.number()?, r.number()? as u16);
            Ok(RecipeEntry { result, station, flags, ingredients: r.pairs()?, groups: r.list(Rest::number)?, shimmer: r.pairs()? })
        })?,
        groups: r.list(|r| r.list(Rest::number))?,
        texts: r.list(|r| Ok((r.text()?, r.text()?)))?,
        music: r.list(Rest::text)?,
        pictures: r.list(|r| Ok((r.text()?, r.text()?)))?,
        shaders: r.list(|r| Ok(ModShader { sky: r.number()? != 0, key: r.text()?, file: r.text()? }))?,
        keys: r.list(|r| Ok((r.text()?, r.text()?)))?,
    };
    if all.recipes.iter().flat_map(|r| &r.groups).any(|g| *g < 0 || *g as usize >= all.groups.len()) {
        return Err("a recipe with a group nobody knows".into());
    }
    if all.worn.iter().any(|w| WORN.get(w.at as usize).is_none()) {
        return Err("something worn at a place nobody knows".into());
    }
    if r.0.is_empty() { Ok(all) } else { Err("a frame of kind 0x9A with more than it says".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_read_back_and_a_cut_one_is_refused() {
        let mut record = ItemRecord::new_item();
        record.damage = 41;
        let item = ModItem { key: "test:blade".into(), like: 4, record, color: [1, 2, 3, 4], title: "Klinge ü".into(), tooltip: "a\nb".into(), image: String::new(), frames: [3, 5, 1], hold: [-5, 2] };
        let changed = Changed { id: 7, record, color: [9; 4], title: None, tooltip: Some(String::new()) };
        let recipe = RecipeEntry { result: (4, 2), ingredients: vec![(9, 10), (6196, 1)], groups: vec![1], station: 18, flags: 5, shimmer: vec![(3, 3)] };
        let shot = ModProjectile { key: "test:bolt".into(), like: 1, title: "Bolt".into(), image: "/a.png".into(), frames: 3, glow: true };
        let buff = ModBuff { key: "test:glow".into(), like: 9, title: "G".into(), tooltip: String::new(), image: String::new() };
        let npc = ModNpc { key: "test:beast".into(), like: 1, title: "B".into(), image: "/a.png".into(), head: String::new(), boss: true, frames: 2, frame_time: 9, glow: false };
        let page = Page { npc: 697, life_max: 5, defense: 1, damage: 2, knock_back: 0.5, value: 60.0, drops: vec![PageDrop { item: 9, stack: (1, 3), rate: 0.25, notes: vec!["n".into()] }] };
        let tile = ModTile { key: "test:ore".into(), like: 107, title: "O".into(), image: String::new(), light: Some([0.5, 0.0, 1.0]), light_below: 18, glow: "g".into(), pylon: 11, crystal: "c".into(), crystal_size: [30, 64], sign: "s".into(), item: 6196 };
        let wall = ModWall { key: "test:wall".into(), like: 4, image: "/w.png".into() };
        let worn = ModWorn { at: 9, own: 52, like: 3, image: "/wings.png".into() };
        let look = MountLook { frames: 2, size: (40, 80), offset: (-3, 4), rider_offsets: vec![7, 9], minecart: true };
        let mut mount = ModMount { buff: 402, images: Default::default(), look: Some(look) };
        mount.images[0] = "/m.png".into();
        let prefix = ModPrefix { key: "test:hot".into(), title: "Hot".into(), tooltip: "+1\n+2".into() };
        let all = Mods { worn: vec![worn], mounts: vec![mount.clone(), ModMount { look: None, ..mount }], prefixes: vec![prefix], classes: vec!["ember damage".into()], classed: vec![(4, 0), (6196, 0)], tiles: vec![tile.clone(), ModTile { light: None, ..tile }], walls: vec![wall], stations: vec![755], npcs: vec![npc], pages: vec![page], items: vec![item.clone(), item], projectiles: vec![shot], buffs: vec![buff], sounds: vec!["/a.wav".into()], changed: vec![changed], recipes: vec![recipe], groups: vec![vec![], vec![9, 6196]], texts: vec![("A.b".into(), "c".into())], music: vec!["/m.wav".into()], pictures: vec![("a:b".into(), "/b.png".into())], shaders: vec![ModShader { key: "a:s".into(), sky: true, file: "/s.sky.glsl".into() }], keys: vec![("a:k".into(), "G".into())] };
        let b = frame(&all);
        assert_eq!(decode(&b), Ok(all));
        assert!((0..b.len()).all(|n| decode(&b[..n]).is_err()));
        assert!(decode(&[b.as_slice(), &[0]].concat()).is_err());
    }

    #[test]
    fn what_mods_show_is_read_back_and_a_cut_one_is_refused() {
        let one = |what| Drawn { place: place::WORLD, id: 3, of: 1, at: [1.5, -2.0], size: [0.5, 9.0], color: [1, 2, 3, 4], what };
        let s = Show {
            music: 105,
            light: [0.25, 0.5, 1.0],
            sky: Some(([0.1, 0.2, 0.3], 0.5)),
            hidden: vec!["Vanilla: Resource Bars".into()],
            shaders: vec![("a:b".into(), [1.0, 2.0, 3.0, 4.0])],
            drawn: vec![one(DrawnWhat::Text("Ünd".into())), one(DrawnWhat::Box), one(DrawnWhat::Picture("a:b".into())), one(DrawnWhat::Sprite { picture: "a:c".into(), part: [1, 2, 3, 4], turn: 0.5, origin: [6.0, 7.0], flip: 1 }),
                one(DrawnWhat::Shape { round: [1.0, 2.0, 3.0, 4.0], border: 2.0, rim: [5, 6, 7, 8] }), one(DrawnWhat::Letters { text: "é".into(), font: 2, border: 1.5, rim: [9, 8, 7, 6] }), one(DrawnWhat::Item { kind: 29, stack: 3 }), one(DrawnWhat::Clip), one(DrawnWhat::Unclip)],
            writing: true,
            hint: Some(("x".into(), 3, 4)),
        };
        for s in [s, Show::default()] {
            let b = show_frame(&s);
            assert_eq!(take_show(&b), Ok(s));
            assert!((0..b.len()).all(|n| take_show(&b[..n]).is_err()));
        }
    }

    #[test]
    fn a_text_names_the_bound_key() {
        let bound = |k: &str| (k == "a:k").then(|| "G".to_string());
        assert_eq!(with_keys("Press {key:a:k} or {key:a:x}.", bound), "Press G or NONE.");
        assert_eq!(with_keys("{key:open", bound), "{key:open");
    }
}
