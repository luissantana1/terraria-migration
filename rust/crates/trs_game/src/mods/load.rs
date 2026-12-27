//! Plan 82, 14a: the mods in the folder `Mods` of the saves, read once when the program starts.
//!
//! ```text
//! Mods/<any folder>/mod.toml        name = "test", version = "1.0", needs = ["other"]
//!                  /items.toml      [[item]] name = "blade", like = "CopperShortsword", title = "…", tooltip = "…", damage = 40, …
//!                  /….toml          what it changes in vanilla (14b): see `content`
//!                  /Images/blade.png
//! Mods/disabled.txt                 the names of mods that stay out, one a line
//! Mods/last-load.txt                written at each start: what was loaded, and why something was not
//! ```
//!
//! A mod with a mistake stays out whole, with the reason; the game goes on. The numbers of the items follow vanilla's, in the order of loading, so they
//! are no name: what is saved is called `mod:item`.

use super::content::Content;
use crate::state::item_id;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT;
use terraria_rs::item_record::ItemRecord;
use toml::{Table, Value};

#[derive(Debug)]
pub struct Item {
    pub key: String,
    /// The item of vanilla whose values it starts with.
    pub like: i32,
    pub title: String,
    pub tooltip: String,
    /// Its own picture, one still frame, and its size.
    pub image: Option<(PathBuf, (i32, i32))>,
    changes: Vec<(String, Value)>,
    /// `groups`, `sets` and `research`: read when it has a number.
    lists: Table,
}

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
    folder: PathBuf,
}

/// Everything that was loaded; empty without mods.
#[derive(Debug, Default)]
pub struct Loaded {
    pub mods: Vec<Mod>,
    /// Item `VANILLA_ITEM_COUNT + n` is item `.1` of mod `.0`.
    items: Vec<(usize, usize)>,
    ids: HashMap<String, i32>,
    /// What they change (14b).
    pub content: Content,
    /// The lines of `last-load.txt`.
    pub report: Vec<String>,
}

/// The numbers of items are 16 bits wide.
const MOST: usize = i16::MAX as usize - VANILLA_ITEM_COUNT as usize;

impl Loaded {
    pub fn item(&self, id: i32) -> Option<&Item> {
        let n = usize::try_from(id.checked_sub(VANILLA_ITEM_COUNT)?).ok()?;
        self.items.get(n).map(|&(m, i)| &self.mods[m].items[i])
    }
    pub fn id(&self, key: &str) -> Option<i32> {
        self.ids.get(key).copied()
    }
    /// The mods' items by their numbers.
    pub fn items(&self) -> impl Iterator<Item = (i32, &Item)> {
        (VANILLA_ITEM_COUNT..).zip(self.items.iter().map(|&(m, i)| &self.mods[m].items[i]))
    }
    pub fn name(&self, texts: &mut trs_lang::data::Localization) {
        for (id, i) in self.items() {
            texts.lang.add_item(&mut texts.manager, id, &i.key, &i.title, &i.tooltip);
        }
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
            let file = folder(saves).join("last-load.txt");
            if let Err(e) = trs_saveguard::write(&file, [&self.report, notes].concat().join("\n") + "\n") {
                println!("[MODS] {} not written: {e}", file.display());
            }
        }
    }
}

fn folder(saves: &str) -> PathBuf {
    Path::new(saves).join("Mods")
}

/// The mods of this save folder. What changes in the folder counts from the next start of the program on: the numbers must stay what they are.
pub fn of(saves: &str) -> Arc<Loaded> {
    static KNOWN: Mutex<BTreeMap<String, Arc<Loaded>>> = Mutex::new(BTreeMap::new());
    if saves.is_empty() {
        return Default::default();
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.entry(saves.to_string()).or_insert_with(|| Arc::new(read(&folder(saves)))).clone()
}

pub fn read(folder: &Path) -> Loaded {
    let mut l = Loaded::default();
    let Ok(entries) = std::fs::read_dir(folder) else { return l };
    let mut folders: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.join("mod.toml").is_file()).collect();
    folders.sort();
    let off = std::fs::read_to_string(folder.join("disabled.txt")).unwrap_or_default();
    let off: HashSet<&str> = off.lines().map(str::trim).collect();
    let mut found: BTreeMap<String, Mod> = BTreeMap::new();
    for f in &folders {
        let place = f.file_name().unwrap_or_default().to_string_lossy();
        match read_mod(f) {
            Ok(m) if off.contains(m.name.as_str()) => l.report.push(format!("{} {}: switched off", m.name, m.version)),
            Ok(m) if found.contains_key(&m.name) => l.report.push(format!("folder {place}: NOT LOADED: there is another mod called {}", m.name)),
            Ok(m) => drop(found.insert(m.name.clone(), m)),
            Err(e) => l.report.push(format!("folder {place}: NOT LOADED: {e}")),
        }
    }
    // First what the others need, else by name.
    loop {
        let loaded: HashSet<&str> = l.mods.iter().map(|m| m.name.as_str()).collect();
        let Some(next) = found.values().find(|m| m.needs.iter().all(|n| loaded.contains(n.as_str()))).map(|m| m.name.clone()) else { break };
        let m = found.remove(&next).unwrap();
        if l.items.len() + m.items.len() > MOST {
            l.report.push(format!("{next} {}: NOT LOADED: more than {MOST} new items in all", m.version));
            continue;
        }
        let first = VANILLA_ITEM_COUNT + l.items.len() as i32;
        let id = |key: &str| l.id(key).or_else(|| (first..).zip(&m.items).find(|(_, i)| i.key == key).map(|(id, _)| id));
        let content = Content::read(&m.folder, &id).and_then(|mut c| {
            for (id, i) in (first..).zip(&m.items) {
                c.lists(id, &mut i.lists.clone()).map_err(|e| format!("items.toml, {}: {e}", i.key))?;
            }
            Ok(c)
        });
        match content {
            Ok(c) => {
                l.report.push(format!("{next} {}: loaded, {} items{}", m.version, m.items.len(), c.counts()));
                l.content.add(c);
            }
            Err(e) => {
                l.report.push(format!("{next} {}: NOT LOADED: {e}", m.version));
                continue;
            }
        }
        for (n, i) in m.items.iter().enumerate() {
            l.ids.insert(i.key.clone(), VANILLA_ITEM_COUNT + l.items.len() as i32);
            l.items.push((l.mods.len(), n));
        }
        l.mods.push(m);
    }
    for m in found.values() {
        let missing: Vec<&str> = m.needs.iter().map(String::as_str).filter(|n| !l.mods.iter().any(|m| m.name == *n)).collect();
        let circle = if missing.iter().all(|n| found.contains_key(*n)) { " (they wait for each other, or for one that is not there)" } else { "" };
        l.report.push(format!("{} {}: NOT LOADED: it needs {}{circle}", m.name, m.version, missing.join(", ")));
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
fn good_name(t: &mut Table) -> Result<String, String> {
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

fn read_mod(folder: &Path) -> Result<Mod, String> {
    let mut t = table(&folder.join("mod.toml"))?;
    let in_file = |e: String| format!("mod.toml: {e}");
    let name = good_name(&mut t).map_err(in_file)?;
    let version = text(&mut t, "version").map_err(in_file)?.unwrap_or_else(|| "0".into());
    let needs = match t.remove("needs") {
        None => vec![],
        Some(v) => v.try_into().map_err(|_| "mod.toml: needs is not a list of names")?,
    };
    nothing_left(&t).map_err(in_file)?;
    let mut items: Vec<Item> = vec![];
    if folder.join("items.toml").is_file() {
        let mut t = table(&folder.join("items.toml"))?;
        // The rest of the file is read by `Content::read`.
        let rows: Vec<Table> = t.remove("item").map_or(Ok(vec![]), |v| v.try_into().map_err(|_| "items.toml: the items are not [[item]]"))?;
        for (n, row) in rows.into_iter().enumerate() {
            let i = read_item(folder, &name, row).map_err(|e| format!("items.toml, item {}: {e}", n + 1))?;
            if items.iter().any(|o| o.key == i.key) {
                return Err(format!("items.toml: {} is there twice", i.key));
            }
            items.push(i);
        }
    }
    Ok(Mod { name, version, needs, items, folder: folder.to_path_buf() })
}

fn read_item(folder: &Path, owner: &str, mut t: Table) -> Result<Item, String> {
    let name = good_name(&mut t)?;
    let like = text(&mut t, "like")?.ok_or(format!("{name}: no like, the item of vanilla it starts from"))?;
    let like = item_id::search_id(&like).filter(|id| (1..VANILLA_ITEM_COUNT).contains(id)).ok_or(format!("{name}: vanilla has no item {like:?}"))?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let tooltip = text(&mut t, "tooltip")?.unwrap_or_default();
    let lists: Table = ["groups", "sets", "research"].iter().filter_map(|k| Some((k.to_string(), t.remove(*k)?))).collect();
    let changes: Vec<(String, Value)> = t.into_iter().collect();
    let mut r = ItemRecord::new_item();
    for (n, v) in &changes {
        field(&mut r, n, v).map_err(|e| format!("{name}: {n} {e}"))?;
    }
    let file = folder.join("Images").join(format!("{name}.png"));
    let image = match file.is_file() {
        false => None,
        true => {
            let file = std::fs::canonicalize(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let size = picture_size(&file).map_err(|e| format!("Images/{name}.png: {e}"))?;
            Some((file, size))
        }
    };
    Ok(Item { key: format!("{owner}:{name}"), like, title, tooltip, image, changes, lists })
}

/// Reads the whole picture, so that a broken one is said here and not only by the window.
fn picture_size(file: &Path) -> Result<(i32, i32), String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|e| e.to_string())?;
    let (w, h) = (r.info().width, r.info().height);
    if w > 1024 || h > 1024 {
        return Err(format!("{w} x {h}: larger than 1024"));
    }
    let mut all = vec![0; r.output_buffer_size().ok_or("too large")?];
    r.next_frame(&mut all).map_err(|e| e.to_string())?;
    Ok((w as i32, h as i32))
}

pub(super) fn whole(v: &Value, low: i64, high: i64) -> Result<i32, String> {
    let n = v.as_integer().ok_or("is not a whole number")?;
    if (low..=high).contains(&n) { Ok(n as i32) } else { Err(format!("is not between {low} and {high}")) }
}
pub(super) fn part(v: &Value) -> Result<f32, String> {
    let n = v.as_float().or(v.as_integer().map(|n| n as f64)).ok_or("is not a number")?;
    if n.abs() <= 1e6 { Ok(n as f32) } else { Err("is too large".to_string()) }
}
pub(super) fn flag(v: &Value) -> Result<u8, String> {
    v.as_bool().map(u8::from).ok_or("is not true or false".to_string())
}

/// Sets a value of an item by its name.
pub(crate) fn field(r: &mut ItemRecord, name: &str, v: &Value) -> Result<(), String> {
    let within = |low: i64, high: i64| whole(v, low, high);
    let any = || within(-1_000_000_000, 1_000_000_000);
    let count = || within(0, 1_000_000_000);
    let (part, flag) = (|| part(v), || flag(v));
    macro_rules! one_of {
        ($($get:ident: $($f:ident)*;)*) => {
            match name {
                $($(stringify!($f) => r.$f = $get()?,)*)*
                "max_stack" => r.max_stack = within(1, 9999)?,
                "use_time" => r.use_time = within(1, 100_000)?,
                "use_animation" => r.use_animation = within(1, 100_000)?,
                "shoot" => r.shoot = within(0, terraria_rs::projectile::PROJECTILE_TYPES as i64 - 1)?,
                "rare" => r.rare = within(-13, 11)?,
                _ => return Err("is not known".into()),
            }
        };
    }
    one_of! {
        any: life_regen mana_increase tile_boost armor_penetration crit;
        count: width height damage defense value mana heal_life heal_mana pick axe hammer fishing_pole bait reuse_delay buff_time alpha;
        part: knock_back shoot_speed scale;
        flag: auto_reuse use_turn consumable channel no_melee no_use_graphic potion accessory vanity melee magic ranged summon;
    }
    Ok(())
}
