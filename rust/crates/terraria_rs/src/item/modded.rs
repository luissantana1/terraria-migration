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
    /// `Main.recipe` whole, and the items of each recipe group; empty when they are vanilla's.
    pub recipes: Vec<RecipeEntry>,
    pub groups: Vec<Vec<i32>>,
    /// Other texts by their keys.
    pub texts: Vec<(String, String)>,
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

const RECORD: usize = std::mem::size_of::<ItemRecord>();

/// Kind 0x9A.
pub fn frame(all: &Mods) -> Vec<u8> {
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
    let mut b = Out(vec![KIND]);
    b.number(all.items.len() as i32);
    for i in &all.items {
        b.number(i.like);
        b.record(&i.record, i.color);
        [&i.key, &i.title, &i.tooltip, &i.image].into_iter().for_each(|s| b.text(s));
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
    all.texts.iter().for_each(|(k, t)| {
        b.text(k);
        b.text(t);
    });
    b.0
}

pub fn decode(b: &[u8]) -> Result<Mods, String> {
    struct Rest<'a>(&'a [u8]);
    impl<'a> Rest<'a> {
        fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
            let (a, rest) = self.0.split_at_checked(n).ok_or("a frame of kind 0x9A that ends early")?;
            self.0 = rest;
            Ok(a)
        }
        fn number(&mut self) -> Result<i32, String> {
            Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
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
    let mut r = Rest(b);
    if r.take(1)? != [KIND] {
        return Err("not a frame of kind 0x9A".into());
    }
    let all = Mods {
        items: r.list(|r| {
            let like = r.number()?;
            let (record, color) = r.record()?;
            Ok(ModItem { like, record, color, key: r.text()?, title: r.text()?, tooltip: r.text()?, image: r.text()? })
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
        recipes: r.list(|r| {
            let (result, station, flags) = ((r.number()?, r.number()?), r.number()?, r.number()? as u16);
            Ok(RecipeEntry { result, station, flags, ingredients: r.pairs()?, groups: r.list(Rest::number)?, shimmer: r.pairs()? })
        })?,
        groups: r.list(|r| r.list(Rest::number))?,
        texts: r.list(|r| Ok((r.text()?, r.text()?)))?,
    };
    if all.recipes.iter().flat_map(|r| &r.groups).any(|g| *g < 0 || *g as usize >= all.groups.len()) {
        return Err("a recipe with a group nobody knows".into());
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
        let item = ModItem { key: "test:blade".into(), like: 4, record, color: [1, 2, 3, 4], title: "Klinge ü".into(), tooltip: "a\nb".into(), image: String::new() };
        let changed = Changed { id: 7, record, color: [9; 4], title: None, tooltip: Some(String::new()) };
        let recipe = RecipeEntry { result: (4, 2), ingredients: vec![(9, 10), (6196, 1)], groups: vec![1], station: 18, flags: 5, shimmer: vec![(3, 3)] };
        let shot = ModProjectile { key: "test:bolt".into(), like: 1, title: "Bolt".into(), image: "/a.png".into(), frames: 3, glow: true };
        let buff = ModBuff { key: "test:glow".into(), like: 9, title: "G".into(), tooltip: String::new(), image: String::new() };
        let all = Mods { items: vec![item.clone(), item], projectiles: vec![shot], buffs: vec![buff], sounds: vec!["/a.wav".into()], changed: vec![changed], recipes: vec![recipe], groups: vec![vec![], vec![9, 6196]], texts: vec![("A.b".into(), "c".into())] };
        let b = frame(&all);
        assert_eq!(decode(&b), Ok(all));
        assert!((0..b.len()).all(|n| decode(&b[..n]).is_err()));
        assert!(decode(&[b.as_slice(), &[0]].concat()).is_err());
    }
}
