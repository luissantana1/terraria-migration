//! Plan 82, 14c-3b: what mods add to what is worn and to the one who wears it: looks, values, sets, kinds of damage, words (prefixes) and mounts.
//!
//! ```text
//! items.toml       worn = "ember_helmet_worn" (Images/….png, laid out as the picture `like` has on the body), or worn = { hand_on = "…", hand_off = "…" }
//!                  wing_time = 150       of wings with a picture of their own
//!                  equip = { defense = 2, melee_damage = 0.1, crit = 4, works_like = ["HermesBoots"], classes = { "test:ember" = { damage = 0.1, crit = 4 } } }
//!                  class = "test:ember", mount = "test:strider"
//! equipment.toml   [[class]] name, title = "ember damage", like = "magic" (or melee, ranged, summon)
//!                  [[prefix]] name, title, tooltip, for = ["sword", "accessory"], damage = 1.1, …, crit = 3, equip = { … }
//!                  `for` also takes "weapon" and a kind of damage of a mod; seldom = true: as vanilla's weak ones; never = true: not by itself
//!                  [[set]] name, bonus = "…", head = ["test:helmet"], body = […], legs = […], equip = { … }
//! mounts.toml      [[mount]] name, like = "SlimySaddle" (the item that calls it; without it, all that is not written is nothing, as in a new mount of tModLoader), buff = "test:strider", run_speed = 8, …
//!                  frames = 6, x_offset, y_offset, rider_offsets = [30, 28, …] (one for each picture), standing = [first, how many, ticks each], running, flying, …
//!                  Images/NAME_mount_back.png, _mount_front, _mount_back_extra, _mount_front_extra, and each with _glow
//! ```

use super::content::{names, needed, Content, Reader};
use super::hooks::{ask, Item, Of, Player, Projectile};
use super::load::{flag, nothing_left, part, text, whole, What};
use crate::game::Game;
use crate::state::{armor_set_bonus, armor_set_bonus_builder, mount, mount_mount_data, mount_mount_delegates_data, player, wing_stats};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
pub use terraria_rs::item::modded::{ModWorn, VANILLA_MOUNTS, WORN};
use terraria_rs::item::prefix::{self, Own, OwnPrefix};
pub use terraria_rs::item::prefix::VANILLA_PREFIXES;
use terraria_rs::item::prefix::PrefixMult;
use terraria_rs::item_record::ItemRecord;
use toml::{Table, Value};
use trs_worldgen::check::Fields;
use trs_worldgen::rt::{Arr, Fun, Ref, Str, Var};
use trs_worldgen::vals::Vector3;

// ---- What a thing gives to the one who wears it

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Whole,
    Part,
    Flag,
}
trait Add: Copy {
    fn add(self, v: f32) -> Self;
}
impl Add for i32 {
    fn add(self, v: f32) -> i32 {
        self + v as i32
    }
}
impl Add for f32 {
    fn add(self, v: f32) -> f32 {
        self + v
    }
}
impl Add for bool {
    fn add(self, v: f32) -> bool {
        self || v != 0.0
    }
}
macro_rules! stats {
    ($($name:ident $kind:ident $($field:ident)*;)*) => {
        /// What can be given. `Part` values are what is added: `melee_damage = 0.1` is a tenth more; `mana_cost` and `mining_time` below 0 help.
        const STATS: &[(&str, Kind, fn(&player::Object, f32))] = &[$((stringify!($name), Kind::$kind, |p, v| { $(p.$field.set(p.$field.get().add(v));)* })),*];
    };
}
stats! {
        defense Whole stat_defense;
        life Whole stat_life_max2;
        mana Whole stat_mana_max2;
        life_regen Whole life_regen;
        mana_regen Whole mana_regen_bonus;
        damage Part melee_damage ranged_damage magic_damage minion_damage;
        melee_damage Part melee_damage;
        ranged_damage Part ranged_damage;
        magic_damage Part magic_damage;
        summon_damage Part minion_damage;
        crit Whole melee_crit ranged_crit magic_crit;
        melee_crit Whole melee_crit;
        ranged_crit Whole ranged_crit;
        magic_crit Whole magic_crit;
        melee_speed Part melee_speed;
        whip_speed Part summoner_weapon_speed_bonus;
        move_speed Part move_speed;
        jump_speed Part jump_speed_boost;
        mana_cost Part mana_cost;
        minions Whole max_minions;
        sentries Whole max_turrets;
        armor_penetration Whole armor_penetration;
        thorns Part thorns;
        endurance Part endurance;
        mining_time Part pick_speed;
        aggro Whole aggro;
        fishing Whole fishing_skill;
        minion_knock_back Part minion_kb;
        no_fall_damage Flag no_fall_dmg;
        no_knock_back Flag no_knockback;
        fire_walk Flag fire_walk;
        lava_immune Flag lava_immune;
}

/// `equip = { … }`.
#[derive(Clone, Debug, Default)]
pub struct Benefits {
    /// Of `STATS`, and how much.
    stats: Vec<(usize, f32)>,
    /// The kind of damage, how much more of it, and of its critical hits.
    classes: Vec<(i32, f32, i32)>,
    /// Items of vanilla whose effect it has too.
    works_like: Vec<i32>,
}

impl Benefits {
    pub(super) fn read(v: Value, r: &Reader) -> Result<Benefits, String> {
        let mut t: Table = v.try_into().map_err(|_| "it is not { defense = 2, … }")?;
        let mut b = Benefits::default();
        for n in names(&mut t, "works_like")? {
            b.works_like.push(r.known(What::Item, &n).ok().filter(|_| !n.contains(':')).ok_or(format!("works_like: vanilla has no item {n:?}"))?);
        }
        if let Some(v) = t.remove("classes") {
            for (n, v) in v.try_into::<Table>().map_err(|_| "classes is not { \"mod:name\" = { damage = 0.1, crit = 4 } }")? {
                let c = r.known(What::Class, &n)?;
                let mut t: Table = v.try_into().map_err(|_| format!("classes: {n} is not {{ damage = 0.1, crit = 4 }}"))?;
                let damage = t.remove("damage").map_or(Ok(0.0), |v| part(&v)).map_err(|e| format!("classes: {n}: damage {e}"))?;
                let crit = t.remove("crit").map_or(Ok(0), |v| whole(&v, -1000, 1000)).map_err(|e| format!("classes: {n}: crit {e}"))?;
                nothing_left(&t).map_err(|e| format!("classes: {n}: {e}"))?;
                b.classes.push((c, damage, crit));
            }
        }
        for (n, v) in t {
            let at = STATS.iter().position(|s| s.0 == n).ok_or(format!("{n} is not known"))?;
            let much = match STATS[at].1 {
                Kind::Whole => whole(&v, -1_000_000, 1_000_000).map(|n| n as f32),
                Kind::Part => part(&v),
                Kind::Flag => flag(&v).map(|b| b as f32),
            };
            b.stats.push((at, much.map_err(|e| format!("{n} {e}"))?));
        }
        Ok(b)
    }

    fn give(&self, g: &Game, p: &Player) {
        self.stats.iter().for_each(|(at, much)| STATS[*at].2(p, *much));
        self.classes.iter().for_each(|&(c, damage, crit)| more_of_class(g, p, c, damage, crit));
    }
}

// ---- What the files say

/// A piece with a picture of its own on the body: which picture at which place of `WORN`.
#[derive(Debug, Clone, PartialEq)]
pub struct Worn {
    pub at: usize,
    pub image: PathBuf,
    /// The number of `like` there.
    pub like: i32,
}

fn slots(r: &ItemRecord) -> [i32; 15] {
    let small = [r.hand_on_slot, r.hand_off_slot, r.back_slot, r.front_slot, r.shoe_slot, r.waist_slot, r.wing_slot, r.shield_slot, r.neck_slot, r.face_slot, r.balloon_slot, r.beard_slot];
    let mut all = [r.head_slot, r.body_slot, r.leg_slot, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    all[3..].iter_mut().zip(small).for_each(|(a, s)| *a = s.into());
    all
}
/// The value of an item that says its number at a place.
const SLOT_FIELDS: [&str; 15] = [
    "head_slot", "body_slot", "leg_slot", "hand_on_slot", "hand_off_slot", "back_slot", "front_slot", "shoe_slot", "waist_slot", "wing_slot", "shield_slot", "neck_slot",
    "face_slot", "balloon_slot", "beard_slot",
];

/// `worn` of an item that is like `like`.
pub(super) fn read_worn(folder: &Path, like: i32, v: Value) -> Result<Vec<Worn>, String> {
    let there = slots(&crate::given::plain_item(like).ok_or("the item it is like has no values")?);
    let places = || {
        let all: Vec<&str> = (0..15).filter(|n| there[*n] > 0).map(|n| WORN[n].name).collect();
        if all.is_empty() { "the item it is like is not seen when it is worn".to_string() } else { format!("the item it is like is worn at: {}", all.join(", ")) }
    };
    let rows: Vec<(usize, String)> = match v {
        Value::String(s) => {
            let mut at = (0..15).filter(|n| there[*n] > 0);
            let (Some(one), None) = (at.next(), at.next()) else { return Err(format!("say the place, as in {{ head = \"{s}\" }} ({})", places())) };
            vec![(one, s)]
        }
        Value::Table(t) => t.into_iter().map(|(k, v)| {
            let at = (0..15).find(|n| WORN[*n].name == k && there[*n] > 0).ok_or(format!("{k}: {}", places()))?;
            Ok((at, v.as_str().ok_or(format!("{k} is not the name of a picture"))?.to_string()))
        }).collect::<Result<_, String>>()?,
        _ => return Err("it is not the name of a picture".into()),
    };
    rows.into_iter().map(|(at, name)| {
        let image = super::load::sheet(folder, &name, 4096)?.ok_or(format!("there is no picture Images/{name}.png"))?;
        Ok(Worn { at, image: image.0, like: there[at] })
    }).collect()
}

/// A kind of damage. Its weapons are also of vanilla's kind `like`, whose bonuses count for them.
#[derive(Debug, Clone)]
pub struct Class {
    pub key: String,
    pub title: String,
    like: usize,
}
const LIKES: [&str; 4] = ["melee", "ranged", "magic", "summon"];

#[derive(Debug, Clone)]
pub struct Prefix {
    pub key: String,
    pub title: String,
    pub tooltip: String,
    /// The kinds of damage of mods whose weapons get it.
    classes: Vec<String>,
    equip: Option<Value>,
}
/// Which of the lists of `terraria_rs::item::prefix` a word goes into.
const PREFIX_FOR: [(&str, &[usize]); 8] = [("weapon", &[0, 1, 2, 3, 4, 5, 6]), ("sword", &[0]), ("spear", &[1]), ("gun", &[2]), ("magic", &[3]), ("summon", &[4]), ("boomerang", &[5, 6]), ("accessory", &[7])];

#[derive(Debug, Clone)]
pub struct Set {
    pub key: String,
    bonus: String,
    /// The names of its heads, bodies and legs.
    parts: [Vec<String>; 3],
    equip: Option<Value>,
}
#[derive(Debug, Clone)]
pub struct Mount {
    pub key: String,
    /// `None`: like none of vanilla; what is not said is as in a new mount of tModLoader.
    pub like: Option<i32>,
    buff: String,
    /// `MOUNT_PARTS`.
    pub images: [Option<PathBuf>; 8],
    /// Of the picture, when the file does not say it.
    size: (i32, i32),
    /// It is laid out in its own way.
    pub own_look: bool,
    changes: Vec<(String, Value)>,
}

/// What a mod adds here, as its files say it.
#[derive(Debug, Default)]
pub struct Gear {
    pub classes: Vec<Class>,
    pub prefixes: Vec<(Prefix, OwnPrefix)>,
    pub sets: Vec<Set>,
    pub mounts: Vec<Mount>,
}

/// The same of all mods, with the numbers known.
#[derive(Debug, Default)]
pub struct All {
    pub classes: Vec<Class>,
    pub prefixes: Vec<Prefix>,
    /// Beside `prefixes`.
    pub rolls: Vec<OwnPrefix>,
    prefix_gives: Vec<Benefits>,
    /// The name, the items of vanilla's three places, and what it gives.
    sets: Vec<(Set, [Vec<i32>; 3], Benefits)>,
    /// With their buffs.
    pub mounts: Vec<(Mount, i32)>,
    /// By items.
    pub equips: HashMap<i32, Benefits>,
    pub classed: BTreeMap<i32, i32>,
    pub worn: Vec<ModWorn>,
    pub wing_times: Vec<(i32, i32)>,
}

impl Gear {
    pub fn read(folder: &Path, owner: &str) -> Result<Gear, String> {
        use super::load::rows;
        let name = |t: &mut Table| super::load::good_name(t);
        let classes = rows(folder, "equipment.toml", "class", |mut t| {
            let n = name(&mut t)?;
            let like = needed(&mut t, "like")?;
            let like = LIKES.iter().position(|l| *l == like).ok_or(format!("{n}: like is not melee, ranged, magic or summon"))?;
            let title = text(&mut t, "title")?.unwrap_or_else(|| format!("{n} damage"));
            nothing_left(&t).map_err(|e| format!("{n}: {e}"))?;
            Ok(Class { key: format!("{owner}:{n}"), title, like })
        }, |c| &c.key)?;
        let prefixes = rows(folder, "equipment.toml", "prefix", |t| read_prefix(owner, t), |p| &p.0.key)?;
        let sets = rows(folder, "equipment.toml", "set", |mut t| {
            let n = name(&mut t)?;
            let parts = [names(&mut t, "head")?, names(&mut t, "body")?, names(&mut t, "legs")?];
            if parts.iter().filter(|p| !p.is_empty()).count() < 2 {
                return Err(format!("{n}: a set has at least two of head, body and legs"));
            }
            let s = Set { key: format!("{owner}:{n}"), bonus: text(&mut t, "bonus")?.unwrap_or_default(), parts, equip: t.remove("equip") };
            nothing_left(&t).map_err(|e| format!("{n}: {e}"))?;
            Ok(s)
        }, |s| &s.key)?;
        let mounts = rows(folder, "mounts.toml", "mount", |t| read_mount(folder, owner, t), |m| &m.key)?;
        for (file, kinds) in [("equipment.toml", &["class", "prefix", "set"][..]), ("mounts.toml", &["mount"])] {
            if folder.join(file).is_file() {
                let mut t = super::load::table(&folder.join(file))?;
                kinds.iter().for_each(|k| drop(t.remove(*k)));
                nothing_left(&t).map_err(|e| format!("{file}: {e}"))?;
            }
        }
        Ok(Gear { classes, prefixes, sets, mounts })
    }

    /// `all`: what is there already, for the numbers.
    pub fn numbers(&self, all: &All) -> impl Iterator<Item = ((What, String), i32)> + '_ {
        let from = |what: What, first: i32, keys: Vec<&String>| (first..).zip(keys).map(|(n, k)| ((what, k.clone()), n)).collect::<Vec<_>>();
        let mut l = from(What::Class, all.classes.len() as i32, self.classes.iter().map(|c| &c.key).collect());
        l.extend(from(What::Prefix, VANILLA_PREFIXES + all.prefixes.len() as i32, self.prefixes.iter().map(|c| &c.0.key).collect()));
        l.extend(from(What::Set, all.sets.len() as i32, self.sets.iter().map(|c| &c.key).collect()));
        l.extend(from(What::Mount, VANILLA_MOUNTS + all.mounts.len() as i32, self.mounts.iter().map(|c| &c.key).collect()));
        l.into_iter()
    }

    /// Finds what is named. `first`: the number of its first item.
    pub(super) fn known(&self, before: &All, items: &mut dyn Iterator<Item = (i32, &super::load::Item)>, r: &Reader, c: &mut Content) -> Result<(), String> {
        c.gear.classes = self.classes.clone();
        for (p, roll) in &self.prefixes {
            let gives = p.equip.clone().map_or(Ok(Benefits::default()), |v| Benefits::read(v, r)).map_err(|e| format!("equipment.toml, {}: equip: {e}", p.key))?;
            c.gear.prefixes.push(p.clone());
            let mut roll = roll.clone();
            roll.classes = p.classes.iter().map(|n| r.known(What::Class, n)).collect::<Result<_, _>>().map_err(|e| format!("equipment.toml, {}: for: {e}", p.key))?;
            c.gear.rolls.push(roll);
            c.gear.prefix_gives.push(gives);
        }
        if before.prefixes.len() + self.prefixes.len() > 255 - VANILLA_PREFIXES as usize {
            return Err(format!("more than {} new words (prefixes) in all", 255 - VANILLA_PREFIXES));
        }
        for s in &self.sets {
            let at = |e: String| format!("equipment.toml, {}: {e}", s.key);
            let mut parts = [vec![], vec![], vec![]];
            for (ids, names) in parts.iter_mut().zip(&s.parts) {
                *ids = names.iter().map(|n| r.known(What::Item, n)).collect::<Result<_, _>>().map_err(at)?;
            }
            let gives = s.equip.clone().map_or(Ok(Benefits::default()), |v| Benefits::read(v, r)).map_err(|e| at(format!("equip: {e}")))?;
            c.texts.push((text_key(&s.key), s.bonus.clone()));
            c.gear.sets.push((s.clone(), parts, gives));
        }
        for m in &self.mounts {
            let buff = r.known(What::Buff, &m.buff).ok().filter(|_| m.buff.contains(':'));
            c.gear.mounts.push((m.clone(), buff.ok_or(format!("mounts.toml, {}: there is no buff of a mod {:?}", m.key, m.buff))?));
        }
        for (id, i) in items {
            for w in &i.worn {
                let own = WORN[w.at].count + [&before.worn, &c.gear.worn].into_iter().flatten().filter(|o| o.at == w.at as i32).count() as i32;
                if w.at > 2 && own > i8::MAX as i32 {
                    return Err(format!("more than {} new pictures worn at {} in all", i8::MAX as i32 + 1 - WORN[w.at].count, WORN[w.at].name));
                }
                c.gear.worn.push(ModWorn { at: w.at as i32, own, like: w.like, image: w.image.to_string_lossy().into_owned() });
                c.items.entry(id).or_default().push((SLOT_FIELDS[w.at].to_string(), Value::Integer(own as i64)));
                if WORN[w.at].name == "wings" {
                    c.gear.wing_times.extend(i.wing_time.map(|t| (own, t)));
                }
            }
        }
        Ok(())
    }
}

impl All {
    pub fn add(&mut self, o: All) {
        macro_rules! lists { ($($f:ident)*) => { $(self.$f.extend(o.$f);)* } }
        lists!(classes prefixes rolls prefix_gives sets mounts equips classed worn wing_times);
    }
    /// How many new numbers there are at a place of `WORN`.
    pub fn worn_at(&self, at: usize) -> i32 {
        self.worn.iter().filter(|w| w.at == at as i32).count() as i32
    }
    pub fn set_count(&self) -> i32 {
        self.sets.len() as i32
    }
    fn mount(&self, id: i32) -> Option<&(Mount, i32)> {
        self.mounts.get(usize::try_from(id.checked_sub(VANILLA_MOUNTS)?).ok()?)
    }
    /// What an item's row says here.
    pub(super) fn item(&mut self, id: i32, t: &mut Table, r: &Reader, values: &mut Vec<(String, Value)>) -> Result<(), String> {
        if let Some(v) = t.remove("equip") {
            self.equips.insert(id, Benefits::read(v, r).map_err(|e| format!("equip: {e}"))?);
        }
        if let Some(n) = text(t, "mount")? {
            values.push(("mount_type".into(), Value::Integer(r.known(What::Mount, &n)? as i64)));
        }
        if let Some(n) = text(t, "class")? {
            self.classed.insert(id, r.known(What::Class, &n)?);
        }
        Ok(())
    }
    /// The weapons of a class are also of the kind of vanilla it is like. `known`: the classes of the mods before.
    pub(super) fn kinds(&self, before: &All, items: &mut HashMap<i32, Vec<(String, Value)>>) {
        for (id, c) in &self.classed {
            let like = before.classes.iter().chain(&self.classes).nth(*c as usize).map_or(0, |c| c.like);
            items.entry(*id).or_default().extend(LIKES.iter().enumerate().map(|(n, l)| (l.to_string(), Value::Boolean(n == like))));
        }
    }
}

fn text_key(set: &str) -> String {
    format!("ArmorSetBonus.{set}")
}

fn read_prefix(owner: &str, mut t: Table) -> Result<(Prefix, OwnPrefix), String> {
    let n = super::load::good_name(&mut t)?;
    let said = |e: String| format!("{n}: {e}");
    let title = text(&mut t, "title")?.unwrap_or_else(|| n.clone());
    let tooltip = text(&mut t, "tooltip")?.unwrap_or_default();
    let (mut lists, mut classes) = (vec![], vec![]);
    for k in names(&mut t, "for").map_err(said)? {
        // Weapons of a kind of damage of a mod.
        if k.contains(':') {
            classes.push(k);
            continue;
        }
        let all: Vec<&str> = PREFIX_FOR.iter().map(|p| p.0).collect();
        lists.extend(PREFIX_FOR.iter().find(|p| p.0 == k).ok_or(format!("{n}: for: {k:?} is none of {}", all.join(", ")))?.1);
    }
    if lists.is_empty() && classes.is_empty() {
        return Err(format!("{n}: no for, the kinds of things it comes on"));
    }
    let mut times = |key: &str| {
        let v = t.remove(key).map_or(Ok(1.0), |v| part(&v)).map_err(|e| format!("{n}: {key} {e}"))?;
        if (0.05..=20.0).contains(&v) { Ok(v) } else { Err(format!("{n}: {key} is not between 0.05 and 20 (1.1 is a tenth more)")) }
    };
    let (dmg, kb, spd, size, shtspd, mcst, value) = (times("damage")?, times("knock_back")?, times("use_time")?, times("size")?, times("shoot_speed")?, times("mana")?, times("value")?);
    let mut more = |key: &str| t.remove(key).map_or(Ok(0), |v| whole(&v, -1000, 1000)).map_err(|e| format!("{n}: {key} {e}"));
    let (crt, tagdmg, arpen) = (more("crit")?, more("tag_damage")?, more("armor_penetration")?);
    let seldom = super::load::maybe(&mut t, "seldom")?.unwrap_or(false);
    let never = super::load::maybe(&mut t, "never")?.unwrap_or(false);
    let equip = t.remove("equip");
    if equip.is_some() && lists != [7] {
        return Err(format!("{n}: equip is for words of accessories only"));
    }
    nothing_left(&t).map_err(said)?;
    let mult = PrefixMult { dmg, kb, spd, size, shtspd, mcst, crt, tagdmg, arpen };
    Ok((Prefix { key: format!("{owner}:{n}"), title, tooltip, classes, equip }, OwnPrefix { mult, value, lists, classes: vec![], seldom, never }))
}

fn read_mount(folder: &Path, owner: &str, mut t: Table) -> Result<Mount, String> {
    let n = super::load::good_name(&mut t)?;
    let like = text(&mut t, "like")?.map(|like| crate::state::item_id::search_id(&like).and_then(crate::given::plain_item).map(|r| r.mount_type).filter(|m| *m >= 0).ok_or(format!("{n}: {like:?} is no item of vanilla that calls a mount"))).transpose()?;
    let buff = needed(&mut t, "buff").map_err(|e| format!("{n}: {e} (a buff of a mod, like that of the mount)"))?;
    let (mut images, mut size) = ([const { None }; 8], (0, 0));
    for (i, part) in images.iter_mut().zip(MOUNT_PARTS) {
        // A sheet with many pictures of a large mount is high.
        if let Some((file, s)) = super::load::sheet(folder, &format!("{n}_mount_{part}"), 16_384)? {
            *i = Some(file);
            size = if size == (0, 0) { s } else { size };
        }
    }
    let own_look = like.is_none() || t.keys().any(|k| LAID_OUT.contains(&k.as_str()));
    let changes: Vec<(String, Value)> = t.into_iter().collect();
    changes.iter().try_for_each(|(k, v)| mount_field(&mount_mount_data::Object::default(), k, v).map_err(|e| format!("{n}: {k} {e}")))?;
    Ok(Mount { key: format!("{owner}:{n}"), like, buff, images, size, own_look, changes })
}

/// What a picture of it is called after `NAME_mount_`: behind the rider, before him, more behind, more before, and what of them shines.
pub const MOUNT_PARTS: [&str; 8] = ["back", "front", "back_extra", "front_extra", "back_glow", "front_glow", "back_extra_glow", "front_extra_glow"];
/// Values that say how its pictures lie.
const LAID_OUT: [&str; 5] = ["frames", "x_offset", "y_offset", "rider_offsets", "body_frame"];

/// Sets a value of a mount by its name.
fn mount_field(o: &mount_mount_data::Object, name: &str, v: &Value) -> Result<(), String> {
    let speed = || part(v).and_then(|n| if (0.0..=100.0).contains(&n) { Ok(n) } else { Err("is not between 0 and 100".to_string()) });
    let yes = || flag(v).map(|b| b != 0);
    match name {
        "run_speed" => o.run_speed.set(speed()?),
        "dash_speed" => o.dash_speed.set(speed()?),
        "swim_speed" => o.swim_speed.set(speed()?),
        "acceleration" => o.acceleration.set(speed()?),
        "jump_speed" => o.jump_speed.set(speed()?),
        "jump_height" => o.jump_height.set(whole(v, 0, 1000)?),
        "fall_damage" => o.fall_damage.set(speed()?),
        "extra_fall" => o.extra_fall.set(whole(v, 0, 10_000)?),
        "flight_time" => o.flight_time_max.set(whole(v, 0, 1_000_000)?),
        "constant_jump" => o.constant_jump.set(yes()?),
        "hovers" => o.uses_hover.set(yes()?),
        "no_extra_jumps" => o.block_extra_jumps.set(yes()?),
        "can_use_wings" => o.can_use_wings.set(yes()?),
        "frames" => o.total_frames.set(whole(v, 1, 1000)?),
        "x_offset" => o.x_offset.set(whole(v, -1000, 1000)?),
        "y_offset" => o.y_offset.set(whole(v, -1000, 1000)?),
        "rider_x_offset" => o.player_x_offset.set(whole(v, -1000, 1000)?),
        "head_offset" => o.player_head_offset.set(whole(v, -1000, 1000)?),
        "height" => o.height_boost.set(whole(v, 0, 1000)?),
        "body_frame" => o.body_frame.set(whole(v, 0, 19)?),
        // One for each picture.
        "rider_offsets" => {
            let all = v.as_array().ok_or("is not a list of whole numbers")?;
            o.player_y_offsets.set(Arr::from_vec(all.iter().map(|n| whole(n, -1000, 1000)).collect::<Result<_, _>>()?));
        }
        "idle_loop" => o.idle_frame_loop.set(yes()?),
        "dust" => o.spawn_dust.set(whole(v, 0, 10_000)?),
        "dust_floats" => o.spawn_dust_no_gravity.set(yes()?),
        "shines" => o.emits_light.set(yes()?),
        "fatigue" => o.fatigue_max.set(whole(v, 0, 1_000_000)?),
        "ability_cooldown" => o.ability_cooldown.set(whole(v, 0, 1_000_000)?),
        "ability_charge" => o.ability_charge_max.set(whole(v, 0, 1_000_000)?),
        "ability_duration" => o.ability_duration.set(whole(v, 0, 1_000_000)?),
        "standing" | "running" | "in_air" | "flying" | "idle" | "swimming" | "dashing" => {
            let all = v.as_array().filter(|a| a.len() == 3).ok_or("is not [first picture, how many, ticks each]")?;
            let n = [whole(&all[0], 0, 1000)?, whole(&all[1], 0, 1000)?, whole(&all[2], 0, 100_000)?];
            let to = match name {
                "standing" => [&o.standing_frame_start, &o.standing_frame_count, &o.standing_frame_delay],
                "running" => [&o.running_frame_start, &o.running_frame_count, &o.running_frame_delay],
                "in_air" => [&o.in_air_frame_start, &o.in_air_frame_count, &o.in_air_frame_delay],
                "flying" => [&o.flying_frame_start, &o.flying_frame_count, &o.flying_frame_delay],
                "idle" => [&o.idle_frame_start, &o.idle_frame_count, &o.idle_frame_delay],
                "swimming" => [&o.swim_frame_start, &o.swim_frame_count, &o.swim_frame_delay],
                _ => [&o.dashing_frame_start, &o.dashing_frame_count, &o.dashing_frame_delay],
            };
            to.iter().zip(n).for_each(|(to, n)| to.set(n));
        }
        _ => return Err("is not known".into()),
    }
    Ok(())
}

// ---- Put into the game

/// `ArmorSetBonuses.BuildLookup`, before it: the mods' sets are there with vanilla's.
pub fn sets(g: &Game) {
    let all = &g.mods.loaded.content.gear.sets;
    for (n, (s, [heads, bodies, legs], _)) in all.iter().enumerate() {
        let effect = Rc::new(move |g: &Game, p: Player| set_works(g, &p, n));
        let b = armor_set_bonus::create(g, Fun::Known(effect), Str::new(&text_key(&s.key)), 0);
        // A place that does not count is 0, as in vanilla.
        let or_none = |v: &Vec<i32>| if v.is_empty() { vec![0] } else { v.clone() };
        for head in or_none(heads) {
            for body in or_none(bodies) {
                or_none(legs).into_iter().for_each(|l| drop(armor_set_bonus_builder::set_i32_i32_i32(g, &b, head, body, l)));
            }
        }
        armor_set_bonus_builder::add(g, &b);
    }
}
fn set_works(g: &Game, p: &Player, n: usize) {
    g.mods.loaded.content.gear.sets[n].2.give(g, p);
    g.mods.who(Of::Set, n as i32).iter().for_each(|m| m.set_equip(g, p));
}

/// The classes have started: what goes by the numbers of worn pieces has the own ones where those they are like are.
pub fn lists(g: &Game) {
    use super::content::same_sets;
    let all = &g.mods.loaded.content.gear;
    for w in &all.worn {
        macro_rules! visit {
            ($($n:literal $sets:ident;)*) => { match w.at { $($n => same_sets(|f| g.$sets.visit(f), w.own, w.like),)* _ => {} } };
        }
        visit! {
            0 armor_i_ds_head_sets; 1 armor_i_ds_body_sets; 2 armor_i_ds_legs_sets; 3 armor_i_ds_hand_on_sets; 4 armor_i_ds_hand_off_sets; 5 armor_i_ds_back_sets;
            6 armor_i_ds_front_sets; 7 armor_i_ds_shoe_sets; 8 armor_i_ds_waist_sets; 9 armor_i_ds_wing_sets; 11 armor_i_ds_neck_sets; 12 armor_i_ds_face_sets;
            13 armor_i_ds_balloon_sets; 14 armor_i_ds_beard_sets;
        }
    }
    for (id, (m, buff)) in (VANILLA_MOUNTS..).zip(&all.mounts) {
        m.like.into_iter().for_each(|like| same_sets(|f| g.mount_id_sets.visit(f), id, like));
        g.buff_id_sets.mount_type.get().at(*buff as usize).set(id);
    }
}

/// How the mount with this buff is drawn.
pub(super) fn look(g: &Game, buff: i32) -> terraria_rs::item::modded::MountLook {
    let all = &g.mods.loaded.content.gear.mounts;
    let made = g.mount.mounts.get();
    let Some(n) = all.iter().position(|m| m.1 == buff).filter(|_| !made.is_null()) else { return Default::default() };
    let d = made.at(VANILLA_MOUNTS as usize + n).get();
    let offsets = d.player_y_offsets.get();
    terraria_rs::item::modded::MountLook {
        frames: d.total_frames.get(),
        size: (d.texture_width.get(), d.texture_height.get()),
        offset: (d.x_offset.get(), d.y_offset.get()),
        rider_offsets: (0..offsets.len() as usize).map(|n| offsets.at(n).get()).collect(),
        minecart: d.minecart.get(),
    }
}

/// `Mount.Initialize` and `WingStatsInitializer.Load` have made vanilla's.
pub fn mounts(g: &Game) {
    let (all, wings) = (&g.mods.loaded.content.gear, g.armor_i_ds_wing_sets.stats.get());
    for w in all.worn.iter().filter(|w| w.at == 9) {
        let like: wing_stats::Struct = wings.at(w.like as usize).get();
        let time = all.wing_times.iter().find(|t| t.0 == w.own).map_or(like.fly_time, |t| t.1);
        wings.at(w.own as usize).set(wing_stats::Struct { fly_time: time, ..like });
    }
    let made = g.mount.mounts.get();
    for (id, (m, buff)) in (VANILLA_MOUNTS..).zip(&g.mods.loaded.content.gear.mounts) {
        let to = Ref::new(mount_mount_data::Object::default());
        // As `new MountData()` has it.
        to.delegations.set(mount_mount_delegates_data::new(g));
        let mut others = 0;
        let from = m.like.map(|l| made.at(l as usize).get());
        if let Some(from) = from { to.visit(&mut |name, new| {
            from.visit(&mut |n, old| {
                let (true, Some(new), Some(old)) = (n == name, new.any(), old.any()) else { return };
                macro_rules! kinds {
                    ($($t:ty)*) => { $(if let (Some(new), Some(old)) = (new.downcast_ref::<Var<$t>>(), old.downcast_ref::<Var<$t>>()) {
                        new.set(old.get());
                        return;
                    })* };
                }
                kinds!(i32 f32 bool Vector3 Arr<i32> Ref<mount_mount_delegates_data::Object>);
                others += 1;
            });
        }); }
        assert_eq!(others, 0, "a value of mounts of a kind that is not copied");
        m.changes.iter().for_each(|(k, v)| mount_field(&to, k, v).expect("checked when it was read"));
        to.buff.set(*buff);
        if m.own_look {
            // Vanilla has the size of the picture here; one without a list of offsets has none.
            to.texture_width.set(m.size.0);
            to.texture_height.set(m.size.1);
            let frames = to.total_frames.get().max(1);
            to.total_frames.set(frames);
            let offsets = to.player_y_offsets.get();
            if offsets.is_null() || offsets.len() < frames {
                let had = |n: usize| if !offsets.is_null() && (n as i32) < offsets.len() { offsets.at(n).get() } else { 0 };
                to.player_y_offsets.set(Arr::from_vec((0..frames as usize).map(had).collect()));
            }
        }
        made.at(id as usize).set(to);
    }
}

// ---- Called by the translated code (ModSource.cs)

/// What is known of players here.
#[derive(Default)]
pub struct State {
    /// By their slots, for each kind of damage of the mods: how much more, and of its critical hits. New each tick.
    more: RefCell<Vec<Vec<(f32, i32)>>>,
    /// What code keeps with a character, by `mod:name`; it is written beside his file (`saves`).
    pub values: RefCell<Vec<(PathBuf, Player, BTreeMap<String, i32>)>>,
    /// Texts the code keeps with him.
    pub texts: RefCell<Vec<(PathBuf, Player, BTreeMap<String, String>)>>,
    /// What mods keep with the world.
    pub of_world: std::cell::RefCell<BTreeMap<String, String>>,
}

pub fn value(g: &Game, p: &Player, name: &str) -> i32 {
    g.mods.gear.values.borrow().iter().find(|v| v.1.same(p)).and_then(|v| v.2.get(name).copied()).unwrap_or(0)
}
/// 0 takes it away.
pub fn set_value(g: &Game, p: &Player, name: &str, v: i32) {
    let mut all = g.mods.gear.values.borrow_mut();
    let at = all.iter().position(|v| v.1.same(p)).unwrap_or_else(|| {
        all.push((PathBuf::new(), p.clone(), BTreeMap::new()));
        all.len() - 1
    });
    if v == 0 { drop(all[at].2.remove(name)) } else { drop(all[at].2.insert(name.to_string(), v)) }
}

pub fn kept_text(g: &Game, p: &Player, name: &str) -> String {
    g.mods.gear.texts.borrow().iter().find(|v| v.1.same(p)).and_then(|v| v.2.get(name).cloned()).unwrap_or_default()
}
/// An empty one takes it away.
pub fn keep_text(g: &Game, p: &Player, name: &str, t: String) {
    let mut all = g.mods.gear.texts.borrow_mut();
    let at = all.iter().position(|v| v.1.same(p)).unwrap_or_else(|| {
        all.push((PathBuf::new(), p.clone(), BTreeMap::new()));
        all.len() - 1
    });
    if t.is_empty() { drop(all[at].2.remove(name)) } else { drop(all[at].2.insert(name.to_string(), t)) }
}

/// At the start of `Player.ResetEffects`.
#[inline]
pub fn reset_player(g: &Game, p: Player) {
    let n = g.mods.loaded.content.gear.classes.len();
    if n > 0 {
        let mut all = g.mods.gear.more.borrow_mut();
        let at = p.who_am_i.get().max(0) as usize;
        if all.len() <= at {
            all.resize(at + 1, vec![]);
        }
        all[at].clear();
        all[at].resize(n, (0.0, 0));
    }
}
pub fn more_of_class(g: &Game, p: &Player, class: i32, damage: f32, crit: i32) {
    if let Some(m) = g.mods.gear.more.borrow_mut().get_mut(p.who_am_i.get() as usize).and_then(|m| m.get_mut(class as usize)) {
        *m = (m.0 + damage, m.1 + crit);
    }
}
fn class_of(g: &Game, p: &Player, item: i32) -> (f32, i32) {
    let c = &g.mods.loaded.content.gear.classed;
    if c.is_empty() {
        return (0.0, 0);
    }
    c.get(&item).and_then(|c| g.mods.gear.more.borrow().get(p.who_am_i.get() as usize)?.get(*c as usize).copied()).unwrap_or_default()
}
/// For the window: what the local player has of each.
pub fn bonuses(g: &Game) -> Vec<(f32, i32)> {
    g.mods.gear.more.borrow().get(g.main.my_player.get() as usize).cloned().unwrap_or_default()
}
#[inline]
pub fn class_crit(g: &Game, p: Player, i: Item, crit: i32) -> i32 {
    super::blows::weapon_crit(g, &p, &i, crit + class_of(g, &p, i.type_.get()).1)
}
#[inline]
pub fn class_damage(g: &Game, p: Player, i: Item, damage: f32) -> f32 {
    super::blows::weapon_damage(g, &p, &i, damage + class_of(g, &p, i.type_.get()).0)
}
/// As vanilla's shots have the chance of what is in the hand when they hit.
pub fn projectile_crit(g: &Game, s: Projectile) -> i32 {
    if g.mods.loaded.content.gear.classed.is_empty() {
        return 0;
    }
    let p = g.main.player.get().at(s.owner.get() as usize).get();
    let i = player::get_held_item(g, &p);
    let same = (s.melee.get() && i.melee.get()) || (s.ranged.get() && i.ranged.get()) || (s.magic.get() && i.magic.get());
    if same { class_of(g, &p, i.type_.get()).1 } else { 0 }
}

/// At the start of `Player.GrantArmorBenefits`: what is worn and works.
pub fn equip(g: &Game, p: Player, i: Item) {
    let kind = i.type_.get();
    if let Some(b) = g.mods.loaded.content.gear.equips.get(&kind) {
        b.give(g, &p);
        for like in &b.works_like {
            let mut sample = Ref::default();
            if g.content_samples.items_by_type.get().try_get_value(like, &mut sample) {
                let at = (0..10).find(|n| player::get_effective_armor_i32(g, &p, *n).same(&i)).unwrap_or(3);
                player::grant_armor_benefits(g, &p, sample.clone());
                player::apply_equip_functional(g, &p, at, sample);
            }
        }
    }
    g.mods.who(Of::Item, kind).iter().for_each(|m| m.item_equip(g, &p));
}
#[inline]
pub fn equip_prefix(g: &Game, p: Player, i: Item) {
    if let Some(b) = usize::try_from(i.prefix.get() as i32 - VANILLA_PREFIXES).ok().and_then(|n| g.mods.loaded.content.gear.prefix_gives.get(n)) {
        b.give(g, &p);
        g.mods.who(Of::Prefix, i.prefix.get() as i32).iter().for_each(|m| m.prefix_equip(g, &p));
    }
}

/// The words of mods, for an item of this kind.
pub fn words(g: &Game, kind: i32) -> Own<'_> {
    let all = &g.mods.loaded.content.gear;
    Own { all: &all.rolls, class: all.classed.get(&kind).copied() }
}
/// `Item.GetRollablePrefixes`: with those of mods.
pub fn rolls(g: &Game, i: Item, vanilla: Arr<i32>) -> Arr<i32> {
    let (own, kind) = (words(g, i.type_.get()), i.type_.get());
    if own.all.is_empty() || vanilla.is_null() {
        return vanilla;
    }
    let like = g.mods.loaded.item(kind).map_or(kind, |m| m.like);
    prefix::rolls(like, i.accessory.get(), i.vanity.get(), own).map_or(vanilla, Arr::from_vec)
}

/// When what is worn has counted.
#[inline]
pub fn player_tick(g: &Game, p: Player) {
    g.mods.who(Of::Player, 0).iter().for_each(|m| m.player_tick(g, &p));
    crate::quality::player_tick(g, &p);
}
/// The start of his tick, also when he is dead.
#[inline]
pub fn player_start(g: &Game, p: Player) {
    let all = g.mods.who(Of::Player, 0);
    let me = p.who_am_i.get() == g.main.my_player.get() && g.main.net_mode.get() != 2;
    if me && g.mods.hooks.get().is_some() {
        // A character that comes into a world is made anew.
        if !g.mods.entered.borrow().same(&p) {
            g.mods.entered.replace(p.clone());
            all.iter().for_each(|m| m.player_enter(g, &p));
        }
        super::tiles::near(g, &p);
    }
    all.iter().for_each(|m| m.player_start(g, &p));
    crate::quality::player_start(g, &p);
}
#[inline]
pub fn item_tick(g: &Game, i: Ref<crate::state::world_item::Object>) {
    if g.mods.hooks.get().is_some() {
        g.mods.who(Of::Item, i.inner.get().type_.get()).iter().for_each(|m| m.item_tick(g, i.who_am_i.get()));
    }
}
type WorldItem = Ref<crate::state::world_item::Object>;
fn about<'a>(g: &'a Game, i: &WorldItem) -> &'a [Rc<dyn super::hooks::Hooks>] {
    g.mods.who(Of::Item, i.inner.get().type_.get())
}
pub fn grab_range(g: &Game, p: Player, i: WorldItem, range: i32) -> i32 {
    about(g, &i).iter().fold(range, |r, m| m.item_range(g, &p, i.who_am_i.get(), r))
}
/// True: it is pulled by the mod alone.
pub fn grab_style(g: &Game, p: Player, i: WorldItem) -> bool {
    !ask(about(g, &i), |m| m.item_pull(g, &p, i.who_am_i.get()))
}
pub fn pickup(g: &Game, p: Player, i: WorldItem) -> bool {
    let stays = ask(about(g, &i), |m| m.item_pickup(g, &p, i.who_am_i.get()));
    if !stays {
        crate::state::world_item::turn_to_air(g, &i);
        if g.main.net_mode.get() == 1 {
            crate::state::net_message::send_data(g, 21, -1, -1, Default::default(), i.who_am_i.get(), 0.0, 0.0, 0.0, 0, 0, 0);
        }
    }
    stays
}
/// Only the game of the one who is hurt asks; the others are told what came of it.
pub fn player_hurt(g: &Game, p: Player, damage: i32, direction: i32, quiet: bool) -> i32 {
    let all = g.mods.who(Of::Player, 0);
    if all.is_empty() || quiet || p.who_am_i.get() != g.main.my_player.get() {
        return damage;
    }
    let left = all.iter().fold(damage, |d, m| if d > 0 { m.player_hurt(g, &p, d, direction) } else { d });
    if left > 0 { left } else { i32::MIN }
}
pub fn player_dies(g: &Game, p: Player) -> bool {
    let all = g.mods.who(Of::Player, 0);
    if all.is_empty() || p.who_am_i.get() != g.main.my_player.get() || ask(all, |m| m.player_dies(g, &p)) {
        return true;
    }
    p.stat_life.set(p.stat_life.get().max(1));
    false
}

fn roll(g: &Game, prefix: i32) -> Option<&OwnPrefix> {
    g.mods.loaded.content.gear.rolls.get(usize::try_from(prefix - VANILLA_PREFIXES).ok()?)
}
pub fn prefix_part(g: &Game, prefix: i32, what: i32) -> f32 {
    roll(g, prefix).map_or(1.0, |o| [o.mult.dmg, o.mult.kb, o.mult.spd, o.mult.size, o.mult.shtspd, o.mult.mcst, o.value][what as usize])
}
pub fn prefix_count(g: &Game, prefix: i32, what: i32) -> i32 {
    roll(g, prefix).map_or(0, |o| [o.mult.crt, o.mult.tagdmg, o.mult.arpen][what as usize])
}

/// A mod's mount is known by its buff.
pub fn mount_number(g: &Game, m: Ref<mount::Object>) -> i32 {
    let (kind, all) = (m.type_.get(), &g.mods.loaded.content.gear.mounts);
    if kind < 0 || all.is_empty() || m.data.get().is_null() {
        return kind;
    }
    let buff = m.data.get().buff.get();
    all.iter().position(|(_, b)| *b == buff).map_or(kind, |n| VANILLA_MOUNTS + n as i32)
}
#[inline]
pub fn mount_like(g: &Game, kind: i32) -> i32 {
    // One that is like none has its own number: nothing of vanilla's that goes by kinds is meant for it.
    g.mods.loaded.content.gear.mount(kind).map_or(kind, |m| m.0.like.unwrap_or(kind))
}

/// The mods that listen to the mount somebody rides.
fn riding(g: &Game, m: Ref<mount::Object>) -> &[std::rc::Rc<dyn super::hooks::Hooks>] {
    if g.mods.loaded.content.gear.mounts.is_empty() {
        return &[];
    }
    let kind = mount_number(g, m);
    if kind < VANILLA_MOUNTS { &[] } else { g.mods.who(Of::Mount, kind) }
}
pub fn mount_tick(g: &Game, m: Ref<mount::Object>, p: Player) {
    riding(g, m).iter().for_each(|h| h.mount_tick(g, &p));
}
pub fn mount_frame(g: &Game, m: Ref<mount::Object>, p: Player, state: i32, speed: trs_worldgen::vals::Vector2) -> bool {
    ask(riding(g, m), |h| h.mount_frame(g, &p, state, speed))
}
pub fn mount_ability(g: &Game, m: Ref<mount::Object>, p: Player, at: trs_worldgen::vals::Vector2, on: bool) {
    riding(g, m).iter().for_each(|h| h.mount_ability(g, &p, at, on));
}
pub fn mount_on(g: &Game, m: Ref<mount::Object>, p: Player) -> bool {
    ask(riding(g, m), |h| h.mount_on(g, &p))
}
pub fn mount_off(g: &Game, m: Ref<mount::Object>, p: Player) -> bool {
    ask(riding(g, m), |h| h.mount_off(g, &p))
}
