//! Plan 82, 14b: what a mod changes without code. Read when the mod is let in, so every name is known or the whole mod stays out.
//!
//! ```text
//! items.toml        [[item]] and [[change]] item = "CopperShortsword": the values of `load::field`, title, tooltip, research = 5,
//!                   groups = ["Wood"] (`RecipeGroups`), sets = { Torches = true } (`ItemID.Sets`),
//!                   shoot = "test:bolt", buff = "test:glow" (with buff_time), use_sound = "test:zap" (or vanilla's names: `SoundID`)
//!                   places = "test:ore" (a tile or a wall, also of vanilla)
//! npcs.toml         [[npc]]: see `load::read_npc`
//!                   [[change]] npc = "BlueSlime", title, life_max = 40, damage = 9, …
//! projectiles.toml  [[change]] projectile = "WoodenArrowFriendly", title, penetrate = 3, …
//! recipes.toml      [[recipe]] result = "test:blade", stack = 1, ingredients = [["Wood", 10]], groups = ["Wood"], station = "WorkBench",
//!                   near = ["water"] (honey, lava, shimmer, snow, graveyard), worlds = ["remix"] (or not_remix, zenith, not_zenith, for_the_worthy),
//!                   decraft = false
//!                   [[group]] name = "test:meals", items = ["Apple"], well_fed = true (and all food; `chests = true`: all of vanilla's chests; `places = [18]`: all that puts tile 18 down): for the `groups` of the mod's own recipes
//!                   [[change]] result = "Zenith", steps = [["add", "Wood", 5], …] (see `Step`): vanilla's recipes of it are changed
//!                   [[shimmer]] item = "Wood", becomes = "test:blade" (or as = "Gel": what that one becomes)
//!                   [[remove]] result = "Torch", with = "Gel"
//! drops.toml        [[drop]] npc = "BlueSlime" (or "all"), item, chance = [1, 20], stack = [1, 3], when = "hardmode" (see `When`); each = true: as a boss's bag
//!                   one_of and least_one as in bags below; hidden = true: not told in the bestiary; [[drop]] npc, all_of = "Zombie": what that one leaves
//!                   [[remove]] npc, item (also out of a choice); or from, item: not in this bag of vanilla
//!                   [[drop]] from = "test:bag" (in the place of npc: an item, opened with a right click; of vanilla's only bags and crates, which keep
//!                   their own), one_of = "a" (of those with the same word only one is tried) or least_one = "a" (each is tried, and one comes if none does), coins_of = "test:boss" (in the place of item: its coins)
//!                   [[potion]] npc, item (what this boss leaves to heal with); [[start]] item, stack (what a new character has)
//! shops.toml        [[sell]] npc = "Merchant", item, price = 500, when;  [[remove]] npc, item
//! texts.toml        "Key.Of.The.Text" = "…"
//! ```
//!
//! Names are those of vanilla's code; a mod's item is `mod:name`.

use super::load::{flag, nothing_left, part, table, text, whole, What};
use crate::state::{armor_i_ds_body_sets_include_cape_front_and_back_info as cape, wing_stats};
use crate::state::{buff_id, i_item_drop_rule_condition as condition, item_id, item_id_sets, npc, npcid, projectile, projectile_id, recipe_group, recipe_groups, tile_id, wall_id};
use std::collections::HashMap;
use std::path::Path;
use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, modded::VANILLA_NPCS};
use terraria_rs::item_record::ItemRecord;
use toml::{Table, Value};
use trs_worldgen::rt::{Arr, Ref, Var};

pub type Values = Vec<(String, Value)>;

/// `Recipe.station`: the bits of the snapshot that are left for the tiles of mods.
pub const MOST_STATIONS: usize = 64 - terraria_rs::sim::snapshot::STATION_TILES.len();

/// All mods' changes, in the order of loading: a later one wins.
#[derive(Debug, Default)]
pub struct Content {
    pub items: HashMap<i32, Values>,
    pub npcs: HashMap<i32, Values>,
    pub projectiles: HashMap<i32, Values>,
    pub titles: Vec<(Titled, String)>,
    pub sets: Vec<(i32, String, Value)>,
    pub groups: Vec<(i32, String)>,
    pub research: Vec<(i32, i32)>,
    /// The sound of an item's use.
    pub sounds: HashMap<i32, i32>,
    pub recipes: Vec<Recipe>,
    pub no_recipes: Vec<(i32, Option<i32>)>,
    pub drops: Vec<Drop>,
    /// What is in bags, by the item.
    pub bags: HashMap<i32, Vec<Inside>>,
    /// What is taken out of vanilla's bags: the bag, the item.
    pub no_bags: Vec<(i32, i32)>,
    /// What bosses leave to heal with.
    pub potions: HashMap<i32, i32>,
    /// What a new character has, and how many.
    pub starts: Vec<(i32, i32)>,
    /// Recipe groups of mods: the name, the items, whether all food is in it.
    pub own_groups: Vec<(String, Vec<i32>, [bool; 2], Vec<i32>)>,
    /// What is made, and what is done to vanilla's recipes of it.
    pub changes: Vec<(i32, Vec<Step>)>,
    /// An item, and what Shimmer makes of it: that, or (false) what it makes of that.
    pub shimmer: Vec<(i32, i32, bool)>,
    /// Who also leaves everything another one leaves.
    pub same_drops: Vec<(i32, i32)>,
    /// NPC (0: all), item.
    pub no_drops: Vec<(i32, i32)>,
    pub sales: Vec<Sale>,
    /// Shop, item.
    pub no_sales: Vec<(i32, i32)>,
    pub texts: Vec<(String, String)>,
    /// What the mods' tiles and walls leave: the item that places them, or what they say; -1: nothing.
    pub left: HashMap<(What, i32), i32>,
    /// 14c-3c: a door that is shut and the one that is open, each to the other; an NPC of a mod and the item that is its banner.
    pub turns: HashMap<i32, i32>,
    pub banners: HashMap<i32, i32>,
    /// What an NPC of a mod sounds like when it is hit and when it dies.
    pub npc_sounds: HashMap<i32, [Option<i32>; 2]>,
    pub biomes: Vec<super::biomes::Known>,
    /// How the townspeople of mods attack.
    pub attacks: HashMap<i32, super::npcs::Attack>,
    /// 14c-3b.
    pub gear: super::gear::All,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Titled {
    Item(i32),
    Tooltip(i32),
    Npc(i32),
    Projectile(i32),
}

#[derive(Debug)]
pub struct Recipe {
    pub result: (i32, i32),
    pub ingredients: Vec<(i32, i32)>,
    pub groups: Vec<String>,
    /// The tile, or -1.
    pub station: i32,
    pub near: Vec<Near>,
    /// Only in worlds that are so (true) or not so.
    pub worlds: Vec<(Seed, bool)>,
    pub decraft: bool,
}

/// The worlds of secret seeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seed {
    Remix,
    Zenith,
    Worthy,
}

/// One thing done to a recipe, in the order of the file.
#[derive(Debug, Clone)]
pub enum Step {
    /// `["makes", 50]`: at least so many.
    Makes(i32),
    /// `["stack", "Gel", 5]`: so many of what is in it already.
    Stack(i32, i32),
    /// `["add", "Gel", 5]`, `["remove", "Gel"]`.
    Add(i32, i32),
    Remove(i32),
    /// `["group", "Wood"]`.
    Group(String),
    /// `["station", "Anvil"]` where there is none, `["station", "Anvil", "MythrilAnvil"]` in the place of that one.
    Station(i32, Option<i32>),
    /// `["order", 2, 0, 1]`: the first ingredients, by where they were.
    Order(Vec<usize>),
    /// `["count", 2, 6]`: so many of the third.
    Count(usize, i32),
    /// `["shimmer", "Gel", 3]`: what it comes apart into.
    Shimmer(i32, i32),
}

#[derive(Debug, Clone, Copy)]
pub enum Near {
    Water,
    Honey,
    Lava,
    Shimmer,
    Snow,
    Graveyard,
}

#[derive(Debug)]
pub struct Drop {
    /// 0: all.
    pub npc: i32,
    pub item: i32,
    pub chance: (i32, i32),
    pub stack: (i32, i32),
    pub when: Option<When>,
    /// As a boss's bag: only in an expert world, one for everybody who fought, and the creature's coins do not fall.
    pub each: bool,
    /// Not told in the bestiary.
    pub hidden: bool,
    /// As in a bag (`Inside::group`).
    pub group: Option<(String, bool)>,
}

/// One thing in a bag.
#[derive(Debug)]
pub struct Inside {
    /// An item, or an NPC whose coins these are.
    pub item: Result<i32, i32>,
    pub chance: (i32, i32),
    pub stack: (i32, i32),
    pub when: Option<When>,
    /// `one_of`, or with true `least_one`.
    pub group: Option<(String, bool)>,
}

/// When something is there: `hardmode`, `before_hardmode`, `expert`, `not_expert`, `master`, `after_plantera`, or `after:MOD:NAME`, when that mark of a mod
/// is set in the world (a boss of a mod sets its own when it dies; code sets any).
#[derive(Debug, Clone, PartialEq)]
pub enum When {
    /// By its kind among the conditions of drops.
    Vanilla(u16),
    Mark(String),
}

#[derive(Debug)]
pub struct Sale {
    pub shop: i32,
    pub item: i32,
    pub price: Option<i32>,
    pub when: Option<When>,
    /// The mod whose code is asked, about whose shop, and with which number.
    pub asks: Option<(String, i32, i32)>,
}

/// `Recipe.maxRequirements`.
const MOST_INGREDIENTS: usize = 15;

/// `NPCInteractions`: who opens which shop.
const SHOPS: [(i32, i32); 24] = [
    (17, 1), (19, 2), (20, 3), (38, 4), (54, 5), (107, 6), (108, 7), (124, 8), (142, 9), (160, 10), (178, 11), (207, 12), (208, 13), (209, 14), (227, 15), (228, 16),
    (229, 17), (353, 18), (368, 19), (453, 20), (550, 21), (588, 22), (633, 23), (663, 24),
];

impl Content {
    /// What a mod's files say. `id` knows the items of mods that are loaded, and the mod's own.
    pub fn read(own: &str, folder: &Path, id: &dyn Fn(What, &str) -> Option<i32>) -> Result<Content, String> {
        let (mut c, r) = (Content::default(), Reader { id });
        r.file(folder, "items.toml", &["change"], |_, t| {
            let i = r.item(t, "item")?;
            c.about_item(i, t, &r)?;
            let v = values(t, |n, v| super::load::written(&mut ItemRecord::new_item(), n, v))?;
            c.items.entry(i).or_default().extend(v);
            Ok(())
        })?;
        r.file(folder, "npcs.toml", &["change"], |_, t| {
            let (name, i) = r.npc(t)?;
            if i < -10 {
                return Err(format!("{name} is only another size of its kind: change that one"));
            }
            text(t, "title")?.into_iter().for_each(|s| c.titles.push((Titled::Npc(i), s)));
            let v = values(t, |n, v| npc_field(&npc::Object::default(), n, v))?;
            c.npcs.entry(i).or_default().extend(v);
            Ok(())
        })?;
        r.file(folder, "projectiles.toml", &["change"], |_, t| {
            let name = needed(t, "projectile")?;
            let i = projectile_id::search_id(&name).filter(|i| *i > 0).ok_or(format!("vanilla has no projectile {name:?}"))?;
            text(t, "title")?.into_iter().for_each(|s| c.titles.push((Titled::Projectile(i), s)));
            let v = values(t, |n, v| projectile_field(&projectile::Object::default(), n, v))?;
            c.projectiles.entry(i).or_default().extend(v);
            Ok(())
        })?;
        r.file(folder, "recipes.toml", &["group", "change", "shimmer", "recipe", "remove"], |kind, t| {
            if kind == "group" {
                let name = needed(t, "name")?;
                if !name.starts_with(&format!("{own}:")) {
                    return Err(format!("the group {name:?} is not called {own}:NAME"));
                }
                let items = names(t, "items")?.iter().map(|i| r.known(What::Item, i)).collect::<Result<_, _>>()?;
                let numbers = match t.remove("places") {
                    None => vec![],
                    Some(v) => v.as_array().into_iter().flatten().map(|v| v.as_integer().and_then(|n| i32::try_from(n).ok()).ok_or("places is a list of the numbers of tiles")).collect::<Result<_, _>>()?,
                };
                c.own_groups.push((name, items, ["well_fed", "chests"].map(|k| t.remove(k).is_some_and(|v| v.as_bool() == Some(true))), numbers));
                return Ok(());
            }
            if kind == "shimmer" {
                let (item, to) = (r.item(t, "item")?, t.contains_key("becomes"));
                c.shimmer.push((item, r.item(t, if to { "becomes" } else { "as" })?, to));
                return Ok(());
            }
            let result = r.item(t, "result")?;
            match kind {
                "remove" => c.no_recipes.push((result, if t.contains_key("with") { Some(r.item(t, "with")?) } else { None })),
                "change" => c.changes.push((result, r.steps(t)?)),
                _ => c.recipes.push(r.recipe(result, t, &c.own_groups)?),
            }
            Ok(())
        })?;
        r.file(folder, "drops.toml", &["drop", "remove", "potion", "start"], |kind, t| {
            if kind == "start" {
                let stack = t.remove("stack").map_or(Ok(1), |v| whole(&v, 1, 9999)).map_err(|e| format!("stack {e}"))?;
                c.starts.push((r.item(t, "item")?, stack));
                return Ok(());
            }
            if kind == "drop" && t.contains_key("from") {
                let from = r.item(t, "from")?;
                let item = if t.contains_key("coins_of") { Err(r.known(What::Npc, &needed(t, "coins_of")?)?) } else { Ok(r.item(t, "item")?) };
                let one = Inside { item, chance: pair(t, "chance", |n| (1, n))?, stack: pair(t, "stack", |n| (n, n))?, when: drop_when(t, own)?, group: grouped(t)? };
                c.bags.entry(from).or_default().push(one);
                return Ok(());
            }
            if kind == "remove" && t.contains_key("from") {
                c.no_bags.push((r.item(t, "from")?, r.item(t, "item")?));
                return Ok(());
            }
            let npc = if t.get("npc").and_then(Value::as_str) == Some("all") { t.remove("npc").map_or(0, |_| 0) } else { r.npc(t)?.1 };
            if kind == "drop" && t.contains_key("all_of") {
                c.same_drops.push((npc, r.known(What::Npc, &needed(t, "all_of")?)?));
                return Ok(());
            }
            let item = r.item(t, "item")?;
            match kind {
                "remove" => c.no_drops.push((npc, item)),
                "potion" => drop(c.potions.insert(npc, item)),
                _ => c.drops.push(Drop { npc, item, chance: pair(t, "chance", |n| (1, n))?, stack: pair(t, "stack", |n| (n, n))?, when: drop_when(t, own)?, each: t.remove("each").is_some_and(|v| v.as_bool() == Some(true)), hidden: t.remove("hidden").is_some_and(|v| v.as_bool() == Some(true)), group: grouped(t)? }),
            }
            Ok(())
        })?;
        r.file(folder, "shops.toml", &["sell", "remove"], |kind, t| {
            // The painter has a second shop.
            let whose = t.get("npc").and_then(Value::as_str).map_or(Ok(0), |n| if n == "PainterDecor" { Ok(227) } else { r.known(What::Npc, n) })?;
            let shop = if t.get("npc").and_then(Value::as_str) == Some("PainterDecor") {
                t.remove("npc");
                25
            } else {
                let (name, npc) = r.npc(t)?;
                // A mod's townsperson has the shop that is filled for it; it gets its number with the game (`apply::shop`).
                if npc >= VANILLA_NPCS { npc } else { SHOPS.iter().find(|s| s.0 == npc).ok_or(format!("{name} has no shop"))?.1 }
            };
            let item = r.item(t, "item")?;
            match kind {
                "remove" => c.no_sales.push((shop, item)),
                _ => c.sales.push(Sale { shop, item, asks: t.remove("asks").map(|v| whole(&v, 0, 1_000_000).map(|n| (own.to_string(), whose, n))).transpose().map_err(|e| format!("asks {e}"))?, price: t.remove("price").map(|v| whole(&v, 1, 1_000_000_000)).transpose().map_err(|e| format!("price {e}"))?, when: when(t)? }),
            }
            Ok(())
        })?;
        if folder.join("texts.toml").is_file() {
            for (k, v) in table(&folder.join("texts.toml"))? {
                c.texts.push((k.clone(), v.as_str().ok_or(format!("texts.toml: {k} is not a text (a key with dots stands in quotes)"))?.to_string()));
            }
        }
        Ok(c)
    }

    /// What `[[item]]` and `[[change]]` have in common.
    fn about_item(&mut self, i: i32, t: &mut Table, r: &Reader) -> Result<(), String> {
        text(t, "title")?.into_iter().for_each(|s| self.titles.push((Titled::Item(i), s)));
        text(t, "tooltip")?.into_iter().for_each(|s| self.titles.push((Titled::Tooltip(i), s)));
        self.lists(i, t, r)
    }

    /// The lists an item is in, and the things it names.
    pub(super) fn lists(&mut self, i: i32, t: &mut Table, r: &Reader) -> Result<(), String> {
        let mut named = vec![];
        if t.get("shoot").is_some_and(Value::is_str) {
            named.push(("shoot", r.known(What::Projectile, &needed(t, "shoot")?)?));
        }
        if let Some(name) = text(t, "buff")? {
            named.push(("buff_type", r.known(What::Buff, &name)?));
        }
        if let Some(name) = text(t, "places")? {
            let (what, n) = r.known(What::Tile, &name).map(|n| (What::Tile, n)).or_else(|_| r.known(What::Wall, &name).map(|n| (What::Wall, n))).map_err(|_| format!("places: there is no tile or wall {name:?}"))?;
            let (tile, wall) = if what == What::Tile { (n, -1) } else { (-1, n) };
            named.extend([("create_tile", tile), ("create_wall", wall), ("place_style", 0)]);
            if name.contains(':') {
                self.left.entry((what, n)).or_insert(i);
            }
        }
        let mut more = vec![];
        self.gear.item(i, t, r, &mut more)?;
        self.items.entry(i).or_default().extend(more);
        for (field, n) in named {
            self.items.entry(i).or_default().push((field.to_string(), Value::Integer(n as i64)));
        }
        if let Some(name) = text(t, "use_sound")? {
            self.sounds.insert(i, r.known(What::Sound, &name)?);
        }
        for name in names(t, "groups")? {
            group(&recipe_groups::Statics::default(), &name, |_| ()).ok_or(format!("vanilla has no recipe group {name:?}"))?;
            self.groups.push((i, name));
        }
        if let Some(v) = t.remove("sets") {
            for (name, v) in v.try_into::<Table>().map_err(|_| "sets is not { Name = value }")? {
                let v = if let Some(other) = v.as_str() { Value::Integer(r.known(What::Item, other)?.into()) } else { v };
                put_in_set(&item_id_sets::Statics::default(), &name, &v, None).map_err(|e| format!("sets: {name} {e}"))?;
                self.sets.push((i, name, v));
            }
        }
        if let Some(v) = t.remove("research") {
            self.research.push((i, whole(&v, 0, 9999).map_err(|e| format!("research {e}"))?));
        }
        Ok(())
    }

    pub fn add(&mut self, o: Content) {
        let all = |a: &mut HashMap<i32, Values>, b: HashMap<i32, Values>| b.into_iter().for_each(|(k, v)| a.entry(k).or_default().extend(v));
        all(&mut self.items, o.items);
        self.sounds.extend(o.sounds);
        self.gear.add(o.gear);
        self.turns.extend(o.turns);
        self.banners.extend(o.banners);
        self.npc_sounds.extend(o.npc_sounds);
        self.biomes.extend(o.biomes);
        self.potions.extend(o.potions);
        o.bags.into_iter().for_each(|(k, v)| self.bags.entry(k).or_default().extend(v));
        // What a tile leaves stays when another mod's item places it too.
        o.left.into_iter().for_each(|(k, v)| drop(self.left.entry(k).or_insert(v)));
        all(&mut self.npcs, o.npcs);
        all(&mut self.projectiles, o.projectiles);
        macro_rules! lists { ($($f:ident)*) => { $(self.$f.extend(o.$f);)* } }
        lists!(own_groups changes shimmer same_drops attacks titles sets groups research recipes no_recipes drops starts no_bags no_drops sales no_sales texts);
    }

    /// The tile an item puts down, if a mod says it.
    pub fn tile_of(&self, item: i32) -> Option<i32> {
        self.items.get(&item)?.iter().rev().find(|v| v.0 == "create_tile").and_then(|v| v.1.as_integer()).map(|n| n as i32).filter(|n| *n >= 0)
    }

    /// For the report.
    pub fn counts(&self) -> String {
        let all = [
            (self.items.len(), "items changed"), (self.npcs.len(), "NPCs"), (self.projectiles.len(), "projectiles"), (self.recipes.len(), "recipes"),
            (self.drops.len(), "drops"), (self.bags.len(), "bags"), (self.sales.len(), "in shops"), (self.no_recipes.len() + self.no_drops.len() + self.no_sales.len(), "removals"), (self.texts.len(), "texts"),
        ];
        all.iter().filter(|a| a.0 > 0).map(|a| format!(", {} {}", a.0, a.1)).collect()
    }
}

/// `id` knows the things of mods that are loaded, and the mod's own.
pub(super) struct Reader<'a> {
    pub id: &'a dyn Fn(What, &str) -> Option<i32>,
}

impl Reader<'_> {
    /// Goes over the rows of a file, one kind after the other. A word that is left over is an error.
    fn file(&self, folder: &Path, name: &str, kinds: &[&str], mut row: impl FnMut(&str, &mut Table) -> Result<(), String>) -> Result<(), String> {
        if !folder.join(name).is_file() {
            return Ok(());
        }
        let mut t = table(&folder.join(name))?;
        // The new things are read before (`load::rows`).
        match name {
            "items.toml" => drop(t.remove("item")),
            "projectiles.toml" => drop(t.remove("projectile")),
            "npcs.toml" => drop(t.remove("npc")),
            _ => {}
        }
        for kind in kinds {
            let rows: Vec<Table> = t.remove(*kind).map_or(Ok(vec![]), |v| v.try_into().map_err(|_| format!("{name}: {kind} is not [[{kind}]]")))?;
            for (n, mut r) in rows.into_iter().enumerate() {
                row(kind, &mut r).and_then(|_| nothing_left(&r)).map_err(|e| format!("{name}, {kind} {}: {e}", n + 1))?;
            }
        }
        nothing_left(&t).map_err(|e| format!("{name}: {e}"))
    }

    pub(super) fn known(&self, what: What, name: &str) -> Result<i32, String> {
        let kind = if what == What::Npc { "NPC".to_string() } else { format!("{what:?}").to_lowercase() };
        if name.contains(':') {
            return (self.id)(what, name).ok_or(format!("there is no {kind} {name:?} (another mod's needs that mod in `needs`)"));
        }
        let n = match what {
            What::Item => item_id::search_id(name).filter(|i| (1..VANILLA_ITEM_COUNT).contains(i)),
            What::Projectile => projectile_id::search_id(name).filter(|i| *i > 0),
            What::Buff => buff_id::search_id(name).filter(|i| *i > 0),
            What::Npc => npcid::search_id(name).filter(|i| *i != 0 && *i > -66),
            What::Tile => tile_id::search_id(name),
            What::Wall => wall_id::search_id(name).filter(|i| *i > 0),
            What::Sound => crate::given::sound_number(&crate::game::Game::new(0, 0), name),
            What::Music => name.parse().ok().filter(|n| (1..terraria_rs::item::modded::FIRST_MUSIC).contains(n)),
            What::Class | What::Prefix | What::Set | What::Mount => None,
        };
        n.ok_or(format!("vanilla has no {kind} {name:?}"))
    }
    fn item(&self, t: &mut Table, key: &str) -> Result<i32, String> {
        self.known(What::Item, &needed(t, key)?)
    }
    fn npc(&self, t: &mut Table) -> Result<(String, i32), String> {
        let name = needed(t, "npc")?;
        let i = self.known(What::Npc, &name)?;
        Ok((name, i))
    }

    fn recipe(&self, result: i32, t: &mut Table, own: &[(String, Vec<i32>, [bool; 2], Vec<i32>)]) -> Result<Recipe, String> {
        let stack = t.remove("stack").map_or(Ok(1), |v| whole(&v, 1, 9999)).map_err(|e| format!("stack {e}"))?;
        const FORM: &str = "ingredients is not [[\"Item\", number], …]";
        let rows: Vec<Value> = t.remove("ingredients").ok_or(FORM)?.try_into().map_err(|_| FORM)?;
        let ingredients: Vec<(i32, i32)> = rows.iter().map(|r| match r.as_array().map(Vec::as_slice) {
            Some([Value::String(name), n]) => Ok((self.known(What::Item, name)?, whole(n, 1, 9999).map_err(|e| format!("{name}: the number {e}"))?)),
            _ => Err(FORM.to_string()),
        }).collect::<Result<_, _>>()?;
        if !(1..MOST_INGREDIENTS).contains(&ingredients.len()) {
            return Err(format!("a recipe has 1 to {} ingredients", MOST_INGREDIENTS - 1));
        }
        let groups = names(t, "groups")?;
        for g in groups.iter().filter(|g| !own.iter().any(|o| o.0 == **g)) {
            group(&recipe_groups::Statics::default(), g, |_| ()).ok_or(format!("vanilla has no recipe group {g:?}"))?;
        }
        if groups.len() > MOST_INGREDIENTS {
            return Err("too many groups".into());
        }
        let station = text(t, "station")?.map_or(Ok(-1), |s| self.station(&s))?;
        let near = names(t, "near")?.iter().map(|n| Ok(match n.as_str() {
            "water" => Near::Water,
            "honey" => Near::Honey,
            "lava" => Near::Lava,
            "shimmer" => Near::Shimmer,
            "snow" => Near::Snow,
            "graveyard" => Near::Graveyard,
            _ => return Err(format!("near: {n:?} is not water, honey, lava, shimmer, snow or graveyard")),
        })).collect::<Result<_, String>>()?;
        let worlds = names(t, "worlds")?.iter().map(|n| Ok((match n.trim_start_matches("not_") {
            "remix" => Seed::Remix,
            "zenith" => Seed::Zenith,
            "for_the_worthy" => Seed::Worthy,
            _ => return Err(format!("worlds: {n:?} is not remix, zenith or for_the_worthy, or one of them after not_")),
        }, !n.starts_with("not_")))).collect::<Result<_, String>>()?;
        let decraft = t.remove("decraft").is_none_or(|v| v.as_bool() != Some(false));
        Ok(Recipe { result: (result, stack), ingredients, groups, station, near, worlds, decraft })
    }
    /// The tile things are made at, by the item that puts it up or by the name of a mod's own.
    fn station(&self, s: &str) -> Result<i32, String> {
        // No item puts it up.
        if s == "DemonAltar" {
            return Ok(26);
        }
        if let Some(t) = (self.id)(What::Tile, s).filter(|_| s.contains(':')) {
            return Ok(t);
        }
        let tile = crate::given::tile_of_item(self.known(What::Item, s)?);
        // The window is told of these only.
        tile.filter(|t| terraria_rs::sim::snapshot::STATION_TILES.contains(t)).ok_or(format!("nothing is made at {s}"))
    }
    fn steps(&self, t: &mut Table) -> Result<Vec<Step>, String> {
        let all: Vec<Vec<Value>> = t.remove("steps").ok_or("there are no steps")?.try_into().map_err(|_| "steps is not [[\"add\", \"Item\", number], …]")?;
        all.iter().map(|s| {
            let wrong = || format!("steps: {s:?} is none");
            let word = |n: usize| s.get(n).and_then(Value::as_str).ok_or_else(wrong);
            let number = |n: usize, least: i64| s.get(n).ok_or_else(wrong).and_then(|v| whole(v, least, 9999).map_err(|e| format!("steps: {e}")));
            let item = |n: usize| self.known(What::Item, word(n)?);
            let (step, long) = match word(0)? {
                "makes" => (Step::Makes(number(1, 1)?), 2),
                "stack" => (Step::Stack(item(1)?, number(2, 1)?), 3),
                "add" => (Step::Add(item(1)?, number(2, 1)?), 3),
                "remove" => (Step::Remove(item(1)?), 2),
                "group" => {
                    let g = word(1)?;
                    group(&recipe_groups::Statics::default(), g, |_| ()).ok_or(format!("vanilla has no recipe group {g:?}"))?;
                    (Step::Group(g.to_string()), 2)
                }
                "station" => (Step::Station(self.station(word(1)?)?, s.get(2).map(|_| word(2).and_then(|w| self.station(w))).transpose()?), s.len().clamp(2, 3)),
                "order" => {
                    let to: Vec<usize> = (1..s.len()).map(|n| number(n, 0).map(|n| n as usize)).collect::<Result<_, _>>()?;
                    if (0..to.len()).any(|n| !to.contains(&n)) {
                        return Err(wrong());
                    }
                    (Step::Order(to), s.len())
                }
                "count" => (Step::Count(number(1, 0)? as usize, number(2, 1)?), 3),
                "shimmer" => (Step::Shimmer(item(1)?, number(2, 1)?), 3),
                _ => return Err(wrong()),
            };
            if s.len() == long { Ok(step) } else { Err(wrong()) }
        }).collect()
    }
}

pub(super) fn needed(t: &mut Table, key: &str) -> Result<String, String> {
    text(t, key)?.ok_or(format!("no {key}"))
}

pub(super) fn names(t: &mut Table, key: &str) -> Result<Vec<String>, String> {
    t.remove(key).map_or(Ok(vec![]), |v| v.try_into().map_err(|_| format!("{key} is not a list of names")))
}

/// Two numbers, or one that stands for two; without the word 1 and 1.
fn grouped(t: &mut Table) -> Result<Option<(String, bool)>, String> {
    Ok(text(t, "one_of")?.map(|w| (w, false)).or(text(t, "least_one")?.map(|w| (w, true))))
}
fn pair(t: &mut Table, key: &str, one: impl Fn(i32) -> (i32, i32)) -> Result<(i32, i32), String> {
    let number = |v: &Value| whole(v, 1, 1_000_000).map_err(|e| format!("{key} {e}"));
    let (a, b) = match t.remove(key) {
        None => (1, 1),
        Some(Value::Array(v)) if v.len() == 2 => (number(&v[0])?, number(&v[1])?),
        Some(v) => one(number(&v)?),
    };
    if a > b { Err(format!("{key}: {a} is more than {b}")) } else { Ok((a, b)) }
}

fn when(t: &mut Table) -> Result<Option<When>, String> {
    text(t, "when")?.map(|w| when_of(&w).map_err(|e| format!("when: {e}"))).transpose()
}
/// Of a drop: `asks:n` too, which the mod's own code answers (`world_holds`).
fn drop_when(t: &mut Table, own: &str) -> Result<Option<When>, String> {
    match t.get("when").and_then(Value::as_str).and_then(|w| w.strip_prefix("asks:")).map(|n| n.parse::<u16>()) {
        Some(n) => {
            let n = n.map_err(|_| "when: asks: is followed by a number".to_string())?;
            t.remove("when");
            Ok(Some(When::Mark(format!("?{own}:{n}"))))
        }
        None => when(t),
    }
}
pub(super) fn when_of(w: &str) -> Result<When, String> {
    if let Some(mark) = w.strip_prefix("after:") {
        return if mark.contains(':') { Ok(When::Mark(mark.to_string())) } else { Err(format!("{w:?}: a mark is called MOD:NAME")) };
    }
    Ok(When::Vanilla(match w {
        "hardmode" => condition::KIND_CONDITIONS_IS_HARDMODE,
        "before_hardmode" => condition::KIND_CONDITIONS_EASYMODE,
        "expert" => condition::KIND_CONDITIONS_IS_EXPERT,
        "not_expert" => condition::KIND_CONDITIONS_NOT_EXPERT,
        "master" => condition::KIND_CONDITIONS_IS_MASTER_MODE,
        "after_plantera" => condition::KIND_CONDITIONS_DOWNED_PLANTERA,
        _ => return Err(format!("{w:?} is not hardmode, before_hardmode, expert, not_expert, master, after_plantera or after:MOD:NAME")),
    }))
}

/// Takes the rest of a row as values, each tried once.
fn values(t: &mut Table, mut set: impl FnMut(&str, &Value) -> Result<(), String>) -> Result<Values, String> {
    let all: Values = std::mem::take(t).into_iter().collect();
    all.iter().try_for_each(|(n, v)| set(n, v).map_err(|e| format!("{n} {e}")))?;
    Ok(all)
}

/// Finds one of `RecipeGroups` by its name.
pub fn group<T>(all: &recipe_groups::Statics, name: &str, f: impl FnOnce(Ref<recipe_group::Object>) -> T) -> Option<T> {
    let mut found = None;
    all.visit(&mut |n, v| {
        if n.strip_prefix("Terraria.ID.RecipeGroups.") == Some(name) {
            found = v.any().and_then(|v| v.downcast_ref::<Var<Ref<recipe_group::Object>>>()).map(|v| v.get());
        }
    });
    found.map(f)
}

/// Lists that are made from other things, or that belong to one item.
const NOT_FOR_MODS: [&str; 5] = ["IsAMaterial", "IsCrafted", "IsCraftedCrimson", "IsCraftedCorruption", "TextureCopyLoad"];

/// The lists of kinds that `Main` has instead.
pub(super) const OF_MAIN: [&str; 8] = ["projPet", "projHook", "npcCatchable", "pvpBuff", "persistentBuff", "vanityPet", "lightPet", "meleeBuff"];

/// `sets = { MinionShot = true, projPet = true }` of a new projectile, creature or buff.
pub(super) fn sets_of(t: &mut Table, visit: impl Fn(&mut dyn FnMut(&str, &dyn trs_worldgen::check::Field))) -> Result<Values, String> {
    let Some(v) = t.remove("sets") else { return Ok(vec![]) };
    let all: Values = v.try_into::<Table>().map_err(|_| "sets is not { Name = value }")?.into_iter().collect();
    for (name, v) in &all {
        if OF_MAIN.contains(&name.as_str()) { flag(v).map(drop) } else { put_in_list(&visit, name, v, None) }.map_err(|e| format!("sets: {name} {e}"))?;
    }
    Ok(all)
}

/// Puts an item into one of `ItemID.Sets`; without an item only says whether it could.
pub fn put_in_set(all: &item_id_sets::Statics, name: &str, v: &Value, item: Option<i32>) -> Result<(), String> {
    put_in_list(|f| all.visit(f), name, v, item)
}
/// The same for any class with such lists: `XID.Sets` by their name, those of `Main` by theirs.
pub fn put_in_list(visit: impl Fn(&mut dyn FnMut(&str, &dyn trs_worldgen::check::Field)), name: &str, v: &Value, item: Option<i32>) -> Result<(), String> {
    let mut done = Err("is not known".to_string());
    visit(&mut |n, f| {
        if n.split_once("+Sets.").map(|n| n.1).or(n.strip_prefix("Terraria.Main.").filter(|n| OF_MAIN.contains(n))) != Some(name) || NOT_FOR_MODS.contains(&name) {
            return;
        }
        let Some(f) = f.any() else { return };
        macro_rules! kinds {
            ($($t:ty: $e:expr;)*) => { $(if let Some(a) = f.downcast_ref::<Var<Arr<$t>>>() {
                done = $e.map(|x: $t| if let Some(i) = item { a.get().at(i as usize).set(x) });
                return;
            })* };
        }
        kinds! {
            bool: flag(v).map(|b| b != 0);
            Option<bool>: flag(v).map(|b| Some(b != 0));
            i32: whole(v, -1_000_000_000, 1_000_000_000);
            i16: whole(v, i16::MIN.into(), i16::MAX.into()).map(|n| n as i16);
            f32: part(v);
            Option<f32>: part(v).map(Some);
        }
    });
    done
}

/// A new item (projectile, buff) stands in vanilla's lists where the one it is like stands, but for what belongs to that one alone. `visit` goes over the
/// lists.
pub fn same_sets(visit: impl Fn(&mut dyn FnMut(&str, &dyn trs_worldgen::check::Field)), item: i32, like: i32) {
    const ALONE: [&str; 6] = ["ShimmerTransformToItem", "ShimmerCountsAsItem", "ShimmerCountsAsItemForDecraft", "KillsToBanner", "Deprecated", "IsQuestFish"];
    visit(&mut |n, f| {
        let name = n.split_once("+Sets.").map_or(n, |n| n.1);
        let Some(f) = f.any().filter(|_| !ALONE.contains(&name) && !NOT_FOR_MODS.contains(&name)) else { return };
        macro_rules! kinds {
            ($($t:ty)*) => { $(if let Some(a) = f.downcast_ref::<Var<Arr<$t>>>().map(|a| a.get()) {
                if !a.is_null() && a.len() > item {
                    a.at(item as usize).set(a.at(like as usize).get());
                }
            })* };
        }
        kinds!(bool Option<bool> i32 i16 u16 u8 f32 Option<f32> crate::state::item_id_banner_effect::Struct wing_stats::Struct cape::Struct);
    });
}

macro_rules! fields {
    ($o:ident, $name:ident, $v:ident, $($f:ident = $e:expr;)*) => {
        match $name {
            $(stringify!($f) => $o.$f.set($e?),)*
            _ => return Err("is not known".into()),
        }
    };
}

/// Sets a value of an NPC by its name, before vanilla fits it to the world's difficulty.
pub fn npc_field(o: &npc::Object, name: &str, v: &Value) -> Result<(), String> {
    fields! { o, name, v,
        width = whole(v, 1, 2000);
        height = whole(v, 1, 2000);
        boss = flag(v).map(|b| b != 0);
        life_max = whole(v, 1, 1_000_000_000);
        damage = whole(v, 0, 1_000_000);
        defense = whole(v, -1000, 1_000_000_000);
        knock_back_resist = part(v);
        value = whole(v, 0, 2_000_000_000).map(|n| n as f32).or_else(|_| part(v));
        npc_slots = part(v);
        rarity = whole(v, 0, 5);
        lava_immune = flag(v).map(|b| b != 0);
        no_gravity = flag(v).map(|b| b != 0);
        no_tile_collide = flag(v).map(|b| b != 0);
        dont_take_damage = flag(v).map(|b| b != 0);
    }
    Ok(())
}

/// Seconds it stays out (-1: for ever), how far it goes, and how fast: vanilla's lists for its yoyos.
pub const YOYO: [&str; 3] = ["yoyo_seconds", "yoyo_range", "yoyo_speed"];

/// Sets a value of a projectile by its name. Its damage and speed are the weapon's (`damage`, `shoot_speed`).
pub fn projectile_field(o: &projectile::Object, name: &str, v: &Value) -> Result<(), String> {
    // `{ add = 5 }`, `{ times = 0.9 }`: from what it is.
    if let Some(t) = v.as_table() {
        let get = |k: &str, none: f32| t.get(k).map_or(Ok(none), part);
        let (add, times) = (get("add", 0.0)?, get("times", 1.0)?);
        if t.is_empty() || t.keys().any(|k| k != "add" && k != "times") {
            return Err("is not { add = … } or { times = … }".into());
        }
        let new = |now: f32, least: f32| (now * times + add).max(least);
        match name {
            "penetrate" => o.penetrate.set(new(o.penetrate.get() as f32, 1.0) as i32),
            "time_left" => o.time_left.set(new(o.time_left.get() as f32, 1.0) as i32),
            "extra_updates" => o.extra_updates.set(new(o.extra_updates.get() as f32, 0.0) as i32),
            "armor_penetration" => o.armor_penetration.set(new(o.armor_penetration.get() as f32, 0.0) as i32),
            "scale" => o.scale.set(new(o.scale.get(), 0.0)),
            _ => return Err("can only be set, not changed by so much".into()),
        }
        if name == "penetrate" {
            o.max_penetrate.set(o.penetrate.get());
        }
        return Ok(());
    }
    // What a yoyo is, by its kind (`apply::yoyos`); no thing of its own.
    if YOYO.contains(&name) {
        return part(v).map(drop);
    }
    if name == "penetrate" {
        o.max_penetrate.set(whole(v, -1, 1_000_000)?);
    }
    fields! { o, name, v,
        scale = part(v).map(|n| n.max(0.0));
        uses_id_static_npc_immunity = flag(v).map(|b| b != 0);
        id_static_npc_hit_cooldown = whole(v, -2, 100_000);
        penetrate = whole(v, -1, 1_000_000).and_then(|n| if n == 0 { Err("is 0: -1 is for no end".to_string()) } else { Ok(n) });
        time_left = whole(v, 1, 1_000_000);
        extra_updates = whole(v, 0, 1000);
        armor_penetration = whole(v, 0, 1_000_000);
        width = whole(v, 1, 10_000);
        height = whole(v, 1, 10_000);
        light = part(v);
        tile_collide = flag(v).map(|b| b != 0);
        ignore_water = flag(v).map(|b| b != 0);
        friendly = flag(v).map(|b| b != 0);
        hostile = flag(v).map(|b| b != 0);
        uses_local_npc_immunity = flag(v).map(|b| b != 0);
        local_npc_hit_cooldown = whole(v, -2, 100_000);
    }
    Ok(())
}
