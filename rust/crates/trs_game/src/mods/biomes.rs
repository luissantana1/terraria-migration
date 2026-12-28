//! Plan 82, 14c-3c: what is around each player, counted about once a second as vanilla counts for its own biomes: the biomes of mods
//! (`biomes.toml`: `[[biome]] name = "ember_fields", tiles = ["sample:ember_ore"], count = 60, where = ["cavern"], music = "embers"`) and their banners.

use super::hooks::Player;
use super::load::{Loaded, What};
use crate::game::Game;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use toml::{Table, Value};
use trs_worldgen::rt::Str;

/// A biome as its file says it. `tiles`: names of tiles, `count`: so many of them in all; `places`: also so (`load::PLACES`).
#[derive(Debug)]
pub struct Biome {
    pub key: String,
    pub tiles: Vec<String>,
    pub count: i32,
    pub places: Vec<String>,
    pub music: Option<String>,
}
/// The same, with numbers.
#[derive(Debug, Clone)]
pub struct Known {
    pub key: String,
    pub tiles: Vec<i32>,
    pub count: i32,
    pub places: Vec<String>,
    pub music: Option<i32>,
}

#[derive(Default)]
pub struct Around {
    /// By the player's slot: the biomes he is in, and which tiles of `Loaded.looked_for` are near him.
    all: RefCell<HashMap<i32, (BTreeSet<String>, BTreeSet<i32>)>>,
}

pub(super) fn read(owner: &str, mut t: Table) -> Result<Biome, String> {
    use super::load::{good_name, nothing_left, text, whole, PLACES};
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let tiles = super::content::names(&mut t, "tiles").map_err(said)?;
    let count = t.remove("count").map_or(Ok(if tiles.is_empty() { 0 } else { 100 }), |v: Value| whole(&v, 0, 20_000)).map_err(|e| format!("{name}: count {e}"))?;
    let places = super::content::names(&mut t, "where").map_err(said)?;
    if let Some(p) = places.iter().find(|p| !PLACES.contains(&p.as_str())) {
        return Err(format!("{name}: where: {p:?} is none of {}", PLACES.join(", ")));
    }
    if tiles.is_empty() && places.is_empty() {
        return Err(format!("{name}: neither tiles nor where"));
    }
    let music = text(&mut t, "music").map_err(said)?;
    nothing_left(&t).map_err(said)?;
    Ok(Biome { key: format!("{owner}:{name}"), tiles, count, places, music })
}

/// How far vanilla looks (`SceneMetrics`), in tiles to each side.
const WIDE: i32 = 85;
const HIGH: i32 = 62;

fn look(g: &Game, l: &Loaded, p: &Player) -> (BTreeSet<String>, BTreeSet<i32>) {
    let at = {
        let (at, w, h) = (p.position.get(), p.width.get(), p.height.get());
        trs_worldgen::vals::Vector2::new_f32_f32(at.x + w as f32 * 0.5, at.y + h as f32 * 0.5)
    };
    let (x, y) = ((at.x / 16.0) as i32, (at.y / 16.0) as i32);
    let mut count: HashMap<i32, i32> = l.looked_for.iter().map(|t| (*t, 0)).collect();
    if !count.is_empty() {
        for i in (x - WIDE).max(0)..(x + WIDE).min(g.main.max_tiles_x.get()) {
            for j in (y - HIGH).max(0)..(y + HIGH).min(g.main.max_tiles_y.get()) {
                let t = g.grid.at(i, j);
                if super::tiles::active(t) {
                    if let Some(n) = count.get_mut(&(t.type_.get() as i32)) {
                        *n += 1;
                    }
                }
            }
        }
    }
    let here = |b: &&Known| b.tiles.iter().map(|t| count.get(t).copied().unwrap_or(0)).sum::<i32>() >= b.count && b.places.iter().all(|w| super::npcs::is_so(g, p, x, y, false, w));
    let biomes = l.content.biomes.iter().filter(here).map(|b| b.key.clone()).collect();
    (biomes, count.into_iter().filter(|c| c.1 > 0).map(|c| c.0).collect())
}

/// Before each tick; every player has his turn once a second.
pub fn tick(g: &Game) {
    let l = &g.mods.loaded;
    if l.content.biomes.is_empty() && l.looked_for.is_empty() {
        return;
    }
    let now = g.main.game_update_count.get() as i32;
    for i in 0..255 {
        let p = g.main.player.get().at(i as usize).get();
        if !p.active.get() {
            g.mods.around.all.borrow_mut().remove(&i);
        } else if (now + i) % 60 == 0 || !g.mods.around.all.borrow().contains_key(&i) {
            let seen = look(g, l, &p);
            g.mods.around.all.borrow_mut().insert(i, seen);
        }
    }
}
pub fn in_biome(g: &Game, p: &Player, key: &str) -> bool {
    g.mods.around.all.borrow().get(&p.who_am_i.get()).is_some_and(|a| a.0.contains(key))
}
/// The music of the biome he is in, the last mod's first.
pub fn music(g: &Game, p: &Player) -> Option<i32> {
    let all = g.mods.around.all.borrow();
    let here = &all.get(&p.who_am_i.get())?.0;
    g.mods.loaded.content.biomes.iter().rev().filter(|b| here.contains(&b.key)).find_map(|b| b.music)
}

// ---- Banners: `banner = "item"` of an `[[npc]]`. Vanilla's lists have 293; those of mods follow.

pub use terraria_rs::item::modded::VANILLA_BANNERS;
use terraria_rs::item::modded::VANILLA_NPCS;

/// 0: none.
pub fn npc_banner(g: &Game, npc: i32) -> i32 {
    if npc >= VANILLA_NPCS && g.mods.loaded.content.banners.contains_key(&npc) { VANILLA_BANNERS + npc - VANILLA_NPCS } else { 0 }
}
pub fn banner_npc(_: &Game, banner: i32) -> i32 {
    banner - VANILLA_BANNERS + VANILLA_NPCS
}
pub fn banner_item(g: &Game, banner: i32) -> i32 {
    g.mods.loaded.content.banners.get(&banner_npc(g, banner)).copied().unwrap_or(0)
}
/// Its tile hangs near him.
pub fn banner_near(g: &Game, p: Player, banner: i32) -> bool {
    let tile = g.mods.loaded.content.tile_of(banner_item(g, banner));
    tile.is_some_and(|t| g.mods.around.all.borrow().get(&p.who_am_i.get()).is_some_and(|a| a.1.contains(&t)))
}
fn kills_mark(g: &Game, banner: i32) -> String {
    format!("{}/kills", g.mods.loaded.npc(banner_npc(g, banner)).map_or("", |n| &n.key))
}
pub fn banner_kills(g: &Game, banner: i32) -> i32 {
    super::mark(g, &kills_mark(g, banner))
}
/// One more was killed. Every fiftieth leaves its banner where the player is (vanilla's lie ready in the bestiary, whose list knows only its own).
pub fn banner_kill(g: &Game, banner: i32, player: i32) {
    let n = banner_kills(g, banner) + 1;
    super::set_mark(g, &kills_mark(g, banner), n);
    let item = banner_item(g, banner);
    let every = g.item_id_sets.kills_to_banner.get().at(item as usize).get().max(1);
    if n % every != 0 {
        return;
    }
    let name = g.mods.loaded.npc(banner_npc(g, banner)).map_or(Str::default(), |m| Str::new(&m.title));
    let said = |key: &str, words: Vec<Str>| crate::given::text(g, &Str::new(key), &words.into_iter().map(|w| ("", w)).collect::<Vec<_>>());
    let who = (0..255).contains(&player).then(|| g.main.player.get().at(player as usize).get()).filter(|p| p.active.get());
    let text = match &who {
        Some(p) => {
            let at = p.position.get();
            let _ = super::reach::drop_item(g, at.x + 10.0, at.y + 20.0, item, 1);
            said("Game.EnemiesDefeatedByAnnouncement", vec![p.name.get(), Str::new(&n.to_string()), name])
        }
        None => said("Game.EnemiesDefeatedAnnouncement", vec![Str::new(&n.to_string()), name]),
    };
    crate::sync::broadcast_chat_message(g, text, trs_worldgen::vals::Color::new_i32_i32_i32(250, 250, 0), -1);
}

/// The tiles to be counted: of biomes and of banners.
pub(super) fn looked_for(l: &Loaded) -> Vec<i32> {
    let of_biomes = l.content.biomes.iter().flat_map(|b| b.tiles.iter().copied());
    let mut all: Vec<i32> = of_biomes.chain(l.content.banners.values().filter_map(|i| l.content.tile_of(*i))).collect();
    all.sort_unstable();
    all.dedup();
    all
}

pub(super) fn known(b: &Biome, id: &super::content::Reader) -> Result<Known, String> {
    let said = |e: String| format!("biomes.toml, {}: {e}", b.key);
    let tiles = b.tiles.iter().map(|t| id.known(What::Tile, t)).collect::<Result<_, _>>().map_err(said)?;
    let music = b.music.as_ref().map(|m| id.known(What::Music, m)).transpose().map_err(said)?;
    Ok(Known { key: b.key.clone(), tiles, count: b.count, places: b.places.clone(), music })
}
