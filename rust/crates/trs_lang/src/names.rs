//! The `Lang` name caches (vanilla's `Terraria/Lang.cs`: `FillNameCacheArray`, `InitializeLegacyLocalization`,
//! `GetItemName`, `GetNPCName`, `GetProjectileName`, `GetBuffName`, `GetEmojiName`, `GetPrefixedItemName`, `Item.AffixName`).
//!
//! The caches are filled by reflection over the ID classes in vanilla. The port reads the same fields, as a table that the
//! probe dumped (`csharp/spike/headless/LangProbe.cs`, `idfields.tsv`): class, field, field type and value, in the order of
//! `GetFields`. `ItemID.FromNetId` and `NPCID.FromNetId` are read from the dumped mappings (`netids.tsv`).
//!
//! Each cache holds the key of its text, not the text: the value is read from the table when it is asked for, as vanilla's
//! cache entries are the table's own `LocalizedText` objects.

use std::collections::HashMap;

use crate::format::Arg;
use crate::manager::{LanguageManager, LocalizedText, ObjectLookup};

/// One static field of an ID class.
#[derive(Debug, Clone, PartialEq)]
pub struct IdField {
    pub class: String,
    pub name: String,
    pub ty: String,
    /// The value of an integral field (`None` for other types).
    pub value: Option<i64>,
}

/// The data the name caches are built from.
#[derive(Debug, Clone, Default)]
pub struct IdData {
    pub fields: Vec<IdField>,
    /// `ItemID.FromNetId` for the ids that change (the rest are themselves).
    pub item_net: HashMap<i32, i32>,
    /// `NPCID.NetIdMap` (index `-id - 1`), for `NPCID.FromNetId` of the negative ids.
    pub npc_net_map: Vec<i32>,
}

impl IdData {
    /// Reads the `idfields.tsv` lines (class, field, type, value) and the `netids.tsv` lines of the probe.
    pub fn from_probe_lines(idfields: &str, netids: &str) -> Result<IdData, String> {
        let mut d = IdData::default();
        for line in idfields.lines() {
            if line.is_empty() {
                continue;
            }
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() != 4 {
                return Err(format!("idfields line: {line}"));
            }
            let value = if p[3].is_empty() { None } else { Some(p[3].parse::<i64>().map_err(|_| format!("value: {line}"))?) };
            d.fields.push(IdField { class: p[0].into(), name: p[1].into(), ty: p[2].into(), value });
        }
        for line in netids.lines() {
            if line.is_empty() {
                continue;
            }
            let p: Vec<&str> = line.split('\t').collect();
            match p.first().copied() {
                Some("itemnet") => {
                    let id: i32 = p[1].parse().map_err(|_| format!("netid: {line}"))?;
                    let res: i32 = p[2].parse().map_err(|_| format!("netid: {line}"))?;
                    if res != id {
                        d.item_net.insert(id, res);
                    }
                }
                Some("npcnet") => {
                    let id: i32 = p[1].parse().map_err(|_| format!("netid: {line}"))?;
                    let res: i32 = p[2].parse().map_err(|_| format!("netid: {line}"))?;
                    let idx = (-id - 1) as usize;
                    if d.npc_net_map.len() <= idx {
                        d.npc_net_map.resize(idx + 1, 0);
                    }
                    d.npc_net_map[idx] = res;
                }
                _ => return Err(format!("netid line: {line}")),
            }
        }
        Ok(d)
    }

    fn class_fields(&self, class: &str) -> impl Iterator<Item = &IdField> {
        let class = class.to_string();
        self.fields.iter().filter(move |f| f.class == class)
    }

    /// The `Count` of an ID class (`ItemID.Count` and the rest).
    pub fn count(&self, class: &str) -> Result<usize, String> {
        let f = self.class_fields(class).find(|f| f.name == "Count").ok_or_else(|| format!("{class}.Count"))?;
        let v = f.value.ok_or_else(|| format!("{class}.Count value"))?;
        Ok(v as usize)
    }

    /// `ItemID.FromNetId`.
    pub fn item_from_net_id(&self, id: i32) -> i32 {
        *self.item_net.get(&id).unwrap_or(&id)
    }

    /// `NPCID.FromNetId`.
    pub fn npc_from_net_id(&self, id: i32) -> i32 {
        if id < 0 {
            self.npc_net_map.get((-id - 1) as usize).copied().unwrap_or(0)
        } else {
            id
        }
    }
}

/// The caches of `Lang`: each is a key per id (`""` is the empty text).
#[derive(Debug, Clone, Default)]
pub struct Lang {
    pub prefix: Vec<String>,
    item: Vec<String>,
    npc: Vec<String>,
    projectile: Vec<String>,
    buff: Vec<String>,
    buff_description: Vec<String>,
    emoji: Vec<String>,
    negative_npc: Vec<String>,
    /// Keys of the legacy arrays (`gen`, `menu`, `inter`, `misc`, `mp`, `tip`, `chestType`, `chestType2`, `dresserType`).
    pub legacy: HashMap<&'static str, Vec<String>>,
    pub item_tooltip_keys: Vec<String>,
    data: IdData,
}

/// The legacy arrays and their lengths (vanilla's `Lang` fields).
const LEGACY: [(&str, &str, usize); 9] = [
    ("gen", "LegacyWorldGen.", 94),
    ("menu", "LegacyMenu.", 254),
    ("inter", "LegacyInterface.", 129),
    ("misc", "LegacyMisc.", 201),
    ("mp", "LegacyMultiplayer.", 27),
    ("tip", "LegacyTooltip.", 62),
    ("chestType", "LegacyChestType.", 54),
    ("chestType2", "LegacyChestType2.", 38),
    ("dresserType", "LegacyDresserType.", 65),
];

impl Lang {
    /// `Lang.InitializeLegacyLocalization`: the same calls in the same order, so the missing keys are inserted in vanilla's
    /// order. The global substitutions are not registered here (they are the caller's, see `LanguageManager::globals`).
    pub fn initialize(mgr: &mut LanguageManager, data: IdData) -> Result<Lang, String> {
        let mut lang = Lang { data: data.clone(), ..Default::default() };
        let prefix_len = data.count("PrefixID")?;
        lang.prefix = fill(mgr, &data, "PrefixID", "Int32", "Prefix", prefix_len, false);
        for (name, prefix, len) in LEGACY {
            let mut keys = Vec::with_capacity(len);
            // vanilla: `chestType[num2] = chestType[0]` for the entries from 52 on
            let direct = if name == "chestType" { 52 } else { len };
            for i in 0..direct {
                keys.push(mgr.get_text(&format!("{prefix}{i}")).key().to_string());
            }
            for _ in direct..len {
                let first = keys[0].clone();
                keys.push(first);
            }
            lang.legacy.insert(name, keys);
        }
        let item_len = data.count("ItemID")?;
        lang.item = fill(mgr, &data, "ItemID", "Int16", "ItemName", item_len, false);
        let proj_len = data.count("ProjectileID")?;
        lang.projectile = fill(mgr, &data, "ProjectileID", "Int16", "ProjectileName", proj_len, false);
        let npc_len = data.count("NPCID")?;
        lang.npc = fill(mgr, &data, "NPCID", "Int16", "NPCName", npc_len, false);
        let buff_len = data.count("BuffID")?;
        lang.buff = fill(mgr, &data, "BuffID", "Int32", "BuffName", buff_len, false);
        lang.buff_description = fill(mgr, &data, "BuffID", "Int32", "BuffDescription", buff_len, false);
        let emoji_len = data.count("EmoteID")?;
        lang.emoji = fill(mgr, &data, "EmoteID", "Int32", "EmojiName", emoji_len, true);

        let mut negative = vec![String::new(); 65];
        for num5 in -65i32..0 {
            let idx = (-num5 - 1) as usize;
            let id = data.npc_from_net_id(num5);
            negative[idx] = lang.npc.get(id as usize).cloned().unwrap_or_default();
        }
        for (i, name) in [
            (0, "NPCName.Slimeling"),
            (1, "NPCName.Slimer2"),
            (2, "NPCName.GreenSlime"),
            (3, "NPCName.Pinky"),
            (4, "NPCName.BabySlime"),
            (5, "NPCName.BlackSlime"),
            (6, "NPCName.PurpleSlime"),
            (7, "NPCName.RedSlime"),
            (8, "NPCName.YellowSlime"),
            (9, "NPCName.JungleSlime"),
            (53, "NPCName.SmallRainZombie"),
            (54, "NPCName.BigRainZombie"),
        ] {
            negative[i] = mgr.get_text(name).key().to_string();
        }
        lang.negative_npc = negative;

        // `_itemTooltipCache`: `ItemTooltip.FromLanguageKey` for each short ItemID field in range; its constructor calls
        // `Language.GetText`, which inserts a missing key.
        let mut tooltips = vec![String::new(); item_len];
        for f in data.class_fields("ItemID") {
            if f.ty != "Int16" {
                continue;
            }
            let num = f.value.unwrap_or(-1);
            if num > 0 && (num as usize) < item_len {
                let key = format!("ItemTooltip.{}", f.name);
                mgr.get_text(&key);
                tooltips[num as usize] = key;
            }
        }
        lang.item_tooltip_keys = tooltips;
        Ok(lang)
    }

    /// The name and the tooltip of a mod's item, `key` being `mod:name`.
    pub fn add_item(&mut self, mgr: &mut LanguageManager, id: i32, key: &str, title: &str, tooltip: &str) {
        let (name, tip) = (format!("ItemName.{key}"), format!("ItemTooltip.{key}"));
        mgr.set_text(&name, title);
        if !tooltip.is_empty() {
            mgr.set_text(&tip, tooltip);
        }
        let id = id as usize;
        self.item.resize(self.item.len().max(id + 1), String::new());
        self.item_tooltip_keys.resize(self.item_tooltip_keys.len().max(id + 1), String::new());
        self.item[id] = name;
        self.item_tooltip_keys[id] = if tooltip.is_empty() { String::new() } else { tip };
    }

    pub fn add_projectile(&mut self, mgr: &mut LanguageManager, id: i32, key: &str, title: &str) {
        let name = format!("ProjectileName.{key}");
        mgr.set_text(&name, title);
        self.projectile.resize(self.projectile.len().max(id as usize + 1), String::new());
        self.projectile[id as usize] = name;
    }
    pub fn add_prefix(&mut self, mgr: &mut LanguageManager, id: i32, key: &str, title: &str) {
        let name = format!("Prefix.{key}");
        mgr.set_text(&name, title);
        self.prefix.resize(self.prefix.len().max(id as usize + 1), String::new());
        self.prefix[id as usize] = name;
    }
    pub fn add_npc(&mut self, mgr: &mut LanguageManager, id: i32, key: &str, title: &str) {
        let name = format!("NPCName.{key}");
        mgr.set_text(&name, title);
        self.npc.resize(self.npc.len().max(id as usize + 1), String::new());
        self.npc[id as usize] = name;
    }
    pub fn add_buff(&mut self, mgr: &mut LanguageManager, id: i32, key: &str, title: &str, tooltip: &str) {
        for (list, kind, text) in [(&mut self.buff, "BuffName", title), (&mut self.buff_description, "BuffDescription", tooltip)] {
            let name = format!("{kind}.{key}");
            mgr.set_text(&name, text);
            list.resize(list.len().max(id as usize + 1), String::new());
            list[id as usize] = name;
        }
    }

    /// Another name or tooltip for an item that is there.
    pub fn rename_item(&mut self, mgr: &mut LanguageManager, id: i32, title: Option<&str>, tooltip: Option<&str>) {
        let Some(key) = self.item.get(id as usize).cloned() else { return };
        if let Some(t) = title {
            mgr.set_text(&key, t);
        }
        if let Some(t) = tooltip {
            let own = &mut self.item_tooltip_keys[id as usize];
            if own.is_empty() {
                *own = format!("ItemTooltip.{}", key.trim_start_matches("ItemName."));
            }
            mgr.set_text(own, t);
        }
    }

    fn cache_text<'m>(&self, mgr: &'m LanguageManager, key: &str) -> Option<&'m LocalizedText> {
        mgr.find(key)
    }

    /// `Lang.GetItemName(id)`: the entry of the id (a negative id is a net id), or the empty text.
    pub fn item_name<'m>(&self, mgr: &'m LanguageManager, id: i32) -> &'m LocalizedText {
        let id = if id < 0 { self.data.item_from_net_id(id) } else { id };
        let key = if id > 0 && (id as usize) < self.item.len() { self.item[id as usize].as_str() } else { "" };
        self.cache_text(mgr, key).unwrap_or(empty_ref())
    }

    /// `Lang.GetNPCName(netID)`.
    pub fn npc_name<'m>(&self, mgr: &'m LanguageManager, net_id: i32) -> &'m LocalizedText {
        let key = if net_id > 0 && (net_id as usize) < self.npc.len() {
            self.npc[net_id as usize].as_str()
        } else if net_id < 0 && ((-net_id - 1) as usize) < self.negative_npc.len() {
            self.negative_npc[(-net_id - 1) as usize].as_str()
        } else {
            ""
        };
        self.cache_text(mgr, key).unwrap_or(empty_ref())
    }

    /// `Lang.GetProjectileName(type)`.
    pub fn projectile_name<'m>(&self, mgr: &'m LanguageManager, ty: i32) -> &'m LocalizedText {
        let key = if ty >= 0 && (ty as usize) < self.projectile.len() { self.projectile[ty as usize].as_str() } else { "" };
        self.cache_text(mgr, key).unwrap_or(empty_ref())
    }

    /// `Lang.GetBuffName(id)` (a value, not an entry: the caller gets the text).
    pub fn buff_name(&self, mgr: &LanguageManager, id: i32) -> Result<String, String> {
        let key = self.buff.get(id as usize).ok_or("buff id")?;
        mgr.find(key).ok_or("buff key")?.value(&mgr.globals).map_err(|e| e.0)
    }

    /// `Lang.GetBuffDescription(id)`.
    pub fn buff_description(&self, mgr: &LanguageManager, id: i32) -> Result<String, String> {
        let key = self.buff_description.get(id as usize).ok_or("buff id")?;
        mgr.find(key).ok_or("buff key")?.value(&mgr.globals).map_err(|e| e.0)
    }

    /// `Lang.GetEmojiName(id)`.
    pub fn emoji_name<'m>(&self, mgr: &'m LanguageManager, id: i32) -> &'m LocalizedText {
        let key = if id >= 0 && (id as usize) < self.emoji.len() { self.emoji[id as usize].as_str() } else { "" };
        self.cache_text(mgr, key).unwrap_or(empty_ref())
    }

    /// `Lang.prefix[index]`.
    pub fn prefix_name<'m>(&self, mgr: &'m LanguageManager, index: usize) -> &'m LocalizedText {
        let key = self.prefix.get(index).map(|s| s.as_str()).unwrap_or("");
        self.cache_text(mgr, key).unwrap_or(empty_ref())
    }

    /// `Lang.GetPrefixedItemName(id, prefixType)`: the `CombineFormat.Prefix` text with the prefix and the item name. A gender
    /// variation of the prefix is used when the item has one.
    pub fn prefixed_item_name(&self, mgr: &LanguageManager, id: i32, prefix_type: usize) -> Result<String, String> {
        let item = self.item_name(mgr, id);
        let prefix = self.prefix_name(mgr, prefix_type);
        let mut prefix_text = prefix.value(&mgr.globals).map_err(|e| e.0)?;
        if let Some(gender) = mgr.try_get_variation(item.key(), "Gender") {
            if let Some(v) = mgr.try_get_variation(prefix.key(), gender) {
                prefix_text = v.to_string();
            }
        }
        let item_value = item.value(&mgr.globals).map_err(|e| e.0)?;
        let combine = mgr.find("CombineFormat.Prefix").ok_or("CombineFormat.Prefix")?;
        let props = |name: &str| -> Option<Arg> {
            match name {
                "PrefixName" => Some(Arg::Str(prefix_text.clone())),
                "ItemName" => Some(Arg::Str(item_value.clone())),
                _ => None,
            }
        };
        let lookup = ObjectLookup { props: &props, globals: &mgr.globals };
        combine.format_with(&lookup, &mgr.globals).map_err(|e| e.0)
    }

    /// `Item.AffixName()`: the name, with the prefix when the item has one. `name_override` is `Item._nameOverride`.
    pub fn affix_name(&self, mgr: &LanguageManager, ty: i32, prefix: i32, name_override: Option<&str>) -> Result<String, String> {
        let name = match name_override {
            Some(n) => n.to_string(),
            None => self.item_name(mgr, ty).value(&mgr.globals).map_err(|e| e.0)?,
        };
        if prefix <= 0 || prefix as usize >= self.prefix.len() {
            return Ok(name);
        }
        self.prefixed_item_name(mgr, ty, prefix as usize)
    }
}

fn empty_ref() -> &'static LocalizedText {
    use std::sync::OnceLock;
    static EMPTY: OnceLock<LocalizedText> = OnceLock::new();
    EMPTY.get_or_init(LocalizedText::empty)
}

/// `FillNameCacheArray<IdClass, IdType>`: every cache entry is empty, then each field of the id type with a value in range
/// takes the text `category.FieldName` (inserted when missing, unless `leave_missing` and the key does not exist).
fn fill(mgr: &mut LanguageManager, data: &IdData, class: &str, ty: &str, category: &str, len: usize, leave_missing: bool) -> Vec<String> {
    let mut cache = vec![String::new(); len];
    for f in data.fields.iter().filter(|f| f.class == class && f.ty == ty) {
        let num = f.value.unwrap_or(-1);
        if num >= 0 && (num as usize) < len {
            let key = format!("{category}.{}", f.name);
            cache[num as usize] = if !leave_missing || mgr.exists(&key) {
                mgr.get_text(&key).key().to_string()
            } else {
                String::new()
            };
        }
    }
    cache
}
