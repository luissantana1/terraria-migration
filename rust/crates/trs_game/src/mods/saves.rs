//! Plan 82, 14a: the items of mods beside the saves. The `.plr` and the `.wld` stay files of vanilla: while one is written, the places with an item of a
//! mod are empty, and what lay there goes by name into `FILE.mods`. Read again, everything goes back to its place; what no loaded mod knows, or finds no
//! place, waits and is written again (the user, 2026-12-27: the save opens and nothing is lost).

use crate::files::beside;
use crate::game::Game;
use crate::given;
use super::load::What;
use crate::state::{creative_ui, item, npc, player, tile_entity, town_room_manager};
use std::path::{Path, PathBuf};
use trs_input::preferences::{read_json, write_json, Value};
use trs_input::triggers::OrderedMap;
use trs_worldgen::rt::{Arr, Ref, Str};
use trs_worldgen::vals::{Color, Vector2};

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// `inventory/5`, `chest/100,200/3`, `entity/100,200/frame/0`; `buff/2`, with its time as the stack. Of the world also (14c-2) townspeople
    /// (`npc/X,Y/HOME X,HOME Y/homeless,leaves,look/name`), their rooms (`room/X,Y`), `shimmered`, and marks (`mark`, with its value as the stack).
    /// 14c-3a: `tiles/X,Y,HEIGHT;…` and `walls/…` with the number of the one that stands there in the file as the stack, `ore`: its veins are in
    /// this world, `new`: the world was never played.
    /// 14c-3b: `word/PLACE`: the item there has the prefix `item` of a mod (in the file it has none); `word` says which item. Of a character `value`: what
    /// code keeps with him, with the value as the stack, and `text`: the same for a text, which is the `word`.
    at: String,
    /// `mod:item`, or `mod:buff`.
    item: String,
    stack: i32,
    prefix: u8,
    favorite: bool,
    /// Of an item its prefix, if that is a mod's: `mod:name`.
    word: String,
}

/// What found no place, by who holds it.
#[derive(Default)]
pub struct Waiting {
    players: Vec<(PathBuf, Ref<player::Object>, Vec<Kept>)>,
    world: Vec<Kept>,
}

type Item = Ref<item::Object>;

/// A place an item can lie in.
enum Place {
    Item(Item),
    /// A leashed entity: it only knows the number of the item it was made with.
    Leash(Ref<tile_entity::Object>),
    /// A buff of a character, by its slot. It goes back into the first free one.
    Buff(Ref<player::Object>, usize),
}

fn is_buff(k: &Kept) -> bool {
    k.at.starts_with("buff/")
}
/// Its number, if its mod is loaded.
fn known(g: &Game, k: &Kept) -> Option<i32> {
    let what = match k.at.split('/').next() {
        Some("buff") => What::Buff,
        Some("npc" | "room" | "shimmered") => What::Npc,
        Some("tiles") => What::Tile,
        Some("walls") => What::Wall,
        Some("word") => What::Prefix,
        _ => What::Item,
    };
    g.mods.loaded.number(what, &k.item)
}

fn all(at: &str, items: &Arr<Item>, f: &mut dyn FnMut(String, Place)) {
    if items.is_null() {
        return;
    }
    for i in 0..items.len() {
        one(format!("{at}/{i}"), items.at(i as usize).get(), f);
    }
}
fn one(at: String, i: Item, f: &mut dyn FnMut(String, Place)) {
    if !i.is_null() {
        f(at, Place::Item(i));
    }
}

/// What a character's file holds, without what he has in his hand and in windows.
fn of_player(p: &Ref<player::Object>, f: &mut dyn FnMut(String, Place)) {
    all("inventory", &p.inventory.get(), f);
    all("armor", &p.armor.get(), f);
    all("dye", &p.dye.get(), f);
    all("equipment", &p.misc_equips.get(), f);
    all("equipment dye", &p.misc_dyes.get(), f);
    for (n, b) in [&p.bank, &p.bank2, &p.bank3, &p.bank4].into_iter().enumerate() {
        all(&format!("bank {}", n + 1), &b.get().item.get(), f);
    }
    let loadouts = p.loadouts.get();
    for n in 0..loadouts.len() {
        let l = loadouts.at(n as usize).get();
        all(&format!("loadout {} armor", n + 1), &l.armor.get(), f);
        all(&format!("loadout {} dye", n + 1), &l.dye.get(), f);
    }
    (0..p.buff_type.get().len()).for_each(|n| f(format!("buff/{n}"), Place::Buff(p.clone(), n as usize)));
}
/// `Player.SaveTemporaryItemSlotContents`: the hand, the research window, the guide and the smith.
fn in_hand(g: &Game, f: &mut dyn FnMut(String, Place)) {
    let m = &g.main;
    let held = [m.mouse_item.get(), creative_ui::get_item_by_index(g, &m.creative_menu.get(), 0), m.guide_item.get(), m.reforge_item.get()];
    held.into_iter().enumerate().for_each(|(n, i)| one(format!("hand/{n}"), i, f));
}

fn of_world(g: &Game, f: &mut dyn FnMut(String, Place)) {
    let chests = g.main.chest.get();
    for n in 0..chests.len() {
        let c = chests.at(n as usize).get();
        if !c.is_null() {
            all(&format!("chest/{},{}", c.x.get(), c.y.get()), &c.item.get(), f);
        }
    }
    for e in g.tile_entity.by_position.get().to_list().to_vec() {
        let (p, e) = (e.key, e.value);
        let at = |what: &str| format!("entity/{},{}/{what}", p.x, p.y);
        for (what, i) in [("frame", &e.te_item_frame_item), ("rack", &e.te_weapons_rack_item), ("platter", &e.te_food_platter_item), ("jar", &e.te_dead_cells_display_jar_item)] {
            one(at(&format!("{what}/0")), i.get(), f);
        }
        for (what, i) in [("doll", &e.te_display_doll_equip), ("doll dye", &e.te_display_doll_dyes), ("doll hand", &e.te_display_doll_misc), ("hats", &e.te_hat_rack_items), ("hat dyes", &e.te_hat_rack_dyes)] {
            all(&at(what), &i.get(), f);
        }
        f(at("leash/0"), Place::Leash(e.clone()));
    }
}

/// Runs `write` while no place holds an item of a mod, and says what lay there.
fn without<R>(g: &Game, places: impl Fn(&mut dyn FnMut(String, Place)), write: impl FnOnce() -> R) -> (Vec<Kept>, R) {
    let mods = &g.mods.loaded;
    if mods.items().next().is_none() && mods.buffs().next().is_none() && mods.content.gear.prefixes.is_empty() {
        return (vec![], write());
    }
    let (mut kept, mut items, mut leashes, mut buffs, mut words) = (vec![], vec![], vec![], vec![], vec![]);
    let word_of = |n: u8| usize::try_from(n as i32 - super::gear::VANILLA_PREFIXES).ok().and_then(|n| mods.content.gear.prefixes.get(n)).map(|p| p.key.clone());
    places(&mut |at, place| match place {
        Place::Item(i) => {
            let word = word_of(i.prefix.get());
            let Some(m) = mods.item(i.type_.get()) else {
                if let Some(word) = word.filter(|_| i.stack.get() > 0) {
                    let name = super::item_key(g, i.type_.get()).0.as_deref().unwrap_or("").to_string();
                    kept.push(Kept { at: format!("word/{at}"), item: word, stack: 1, prefix: 0, favorite: false, word: name });
                    words.push((i.clone(), i.prefix.get()));
                }
                return;
            };
            let was = (i.type_.get(), i.stack.get(), i.prefix.get(), i.favorited.get());
            if was.1 > 0 {
                kept.push(Kept { at, item: m.key.clone(), stack: was.1, prefix: if word.is_some() { 0 } else { was.2 }, favorite: was.3, word: word.unwrap_or_default() });
            }
            items.push((i, was));
        }
        Place::Leash(e) => {
            let kind = e.te_leashed_entity_anchor_with_item_item_type.get();
            let Some(m) = mods.item(kind) else { return };
            kept.push(Kept { at, item: m.key.clone(), stack: 1, prefix: 0, favorite: false, word: String::new() });
            leashes.push((e, kind, m.like));
        }
        Place::Buff(p, n) => {
            let was = (p.buff_type.get().at(n).get(), p.buff_time.get().at(n).get());
            let Some(b) = mods.buff(was.0) else { return };
            if was.1 > 0 && !g.main.buff_no_save.get().at(was.0 as usize).get() {
                kept.push(Kept { at, item: b.key.clone(), stack: was.1, prefix: 0, favorite: false, word: String::new() });
            }
            buffs.push((p.clone(), n, was));
        }
    });
    let lay = |i: &Item, w: (i32, i32, u8, bool)| (i.type_.set(w.0), i.stack.set(w.1), i.prefix.set(w.2), i.favorited.set(w.3));
    items.iter().for_each(|(i, _)| drop(lay(i, (0, 0, 0, false))));
    words.iter().for_each(|(i, _)| i.prefix.set(0));
    leashes.iter().for_each(|(e, _, like)| e.te_leashed_entity_anchor_with_item_item_type.set(*like));
    let wear = |(p, n, _): &(Ref<player::Object>, usize, (i32, i32)), w: (i32, i32)| {
        p.buff_type.get().at(*n).set(w.0);
        p.buff_time.get().at(*n).set(w.1);
    };
    buffs.iter().for_each(|b| wear(b, (0, 0)));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(write));
    items.iter().for_each(|(i, was)| drop(lay(i, *was)));
    words.iter().for_each(|(i, was)| i.prefix.set(*was));
    leashes.iter().for_each(|(e, kind, _)| e.te_leashed_entity_anchor_with_item_item_type.set(*kind));
    buffs.iter().for_each(|b| wear(b, b.2));
    (kept, r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
}

/// Runs `write` while the mods' NPCs are not there, and says what there was of them.
fn without_npcs<R>(g: &Game, write: impl FnOnce() -> R) -> (Vec<Kept>, R) {
    let l = &g.mods.loaded;
    let keep = |at: String, item: &str, stack: i32| Kept { at, item: item.to_string(), stack, prefix: 0, favorite: false, word: String::new() };
    let mut kept: Vec<Kept> = g.mods.marks.borrow().iter().map(|(k, v)| keep("mark".into(), k, *v)).collect();
    if l.npcs().next().is_none() {
        return (kept, write());
    }
    let gone: Vec<_> = g.main.npc.get().to_list().to_vec().into_iter().filter(|n| !n.is_null() && n.active.get() && l.npc(super::npc_kind(g, n)).is_some()).collect();
    for n in gone.iter().filter(|n| n.town_npc.get()) {
        let p = n.position.get();
        let at = format!("npc/{},{}/{},{}/{},{},{}/{}", p.x as i32, p.y as i32, n.home_tile_x.get(), n.home_tile_y.get(), n.homeless.get() as i32, n.homeless_despawn.get() as i32, n.town_npc_variation_index.get(), npc::get_given_name2(g, n).0.as_deref().unwrap_or(""));
        kept.push(keep(at, &l.npc(super::npc_kind(g, n)).expect("one of a mod").key, 1));
    }
    let rooms = g.world_gen.town_manager.get();
    let all = if rooms.is_null() { vec![] } else { rooms.room_location_pairs.get().to_vec() };
    let shimmered = g.npc.shimmered_town_np_cs.get();
    let mut changed = vec![];
    for (id, m) in l.npcs() {
        kept.extend(all.iter().filter(|r| r.item1.get() == id).map(|r| keep(format!("room/{},{}", r.item2.get().x, r.item2.get().y), &m.key, 1)));
        if shimmered.at(id as usize).get() {
            kept.push(keep("shimmered".into(), &m.key, 1));
            changed.push(id as usize);
        }
    }
    let there = |yes: bool| {
        gone.iter().for_each(|n| n.active.set(yes));
        changed.iter().for_each(|i| shimmered.at(*i).set(yes));
        if !all.is_empty() {
            let now = rooms.room_location_pairs.get();
            now.clear();
            all.iter().filter(|r| yes || l.npc(r.item1.get()).is_none()).for_each(|r| now.add(r.clone()));
        }
    };
    there(false);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(write));
    there(true);
    (kept, r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
}

/// A townsperson, a room, a shimmered one or a mark goes back. What it cannot be put back is returned.
fn put_npc(g: &Game, k: Kept) -> Option<Kept> {
    match k.at.as_str() {
        "mark" => {
            super::set_mark(g, &k.item, k.stack);
            return None;
        }
        "ore" => {
            g.mods.tiles.ores.borrow_mut().insert(k.item);
            return None;
        }
        "text" => {
            g.mods.gear.of_world.borrow_mut().insert(k.item, k.word);
            return None;
        }
        "new" => {
            g.mods.tiles.fresh.set(true);
            return None;
        }
        _ => {}
    }
    let (what, rest) = k.at.split_once('/').unwrap_or((&k.at, ""));
    if !matches!(what, "npc" | "room" | "shimmered" | "tiles" | "walls") {
        return Some(k);
    }
    let Some(id) = known(g, &k) else { return Some(k) };
    let numbers = |t: &str| t.split(',').map(|n| n.parse::<i32>().ok()).collect::<Option<Vec<_>>>();
    let done = match what {
        "tiles" | "walls" => super::tiles::put_back(g, what == "walls", rest, k.stack, id),
        "shimmered" => {
            g.npc.shimmered_town_np_cs.get().at(id as usize).set(true);
            true
        }
        "room" => match numbers(rest).as_deref() {
            Some(&[x, y]) => {
                town_room_manager::set_room_i32_i32_i32(g, &g.world_gen.town_manager.get(), id, x, y);
                true
            }
            _ => false,
        },
        _ => {
            let mut parts = rest.splitn(4, '/');
            let mut next = || parts.next().and_then(numbers).unwrap_or_default();
            let (at, home, more) = (next(), next(), next());
            let name = parts.next().unwrap_or("");
            let free = (0..200).map(|n| g.main.npc.get().at(n).get()).find(|n| !n.active.get());
            match (&at[..], &home[..], &more[..], free) {
                (&[x, y], &[home_x, home_y], &[homeless, leaves, look], Some(n)) => {
                    npc::set_defaults(g, &n, id, Default::default());
                    npc::set_given_name2(g, &n, Str::new(name));
                    n.position.set(Vector2::new_f32_f32(x as f32, y as f32));
                    n.home_tile_x.set(home_x);
                    n.home_tile_y.set(home_y);
                    n.homeless.set(homeless != 0);
                    n.homeless_despawn.set(leaves != 0);
                    n.town_npc_variation_index.set(look);
                    true
                }
                _ => false,
            }
        }
    };
    (!done).then_some(k)
}

/// Runs `write`, which makes the bytes of a character's file; the text for beside it, if there is any.
pub fn player_without<R>(g: &Game, file: &Path, p: &Ref<player::Object>, write: impl FnOnce() -> R) -> (Option<String>, R) {
    // The code of mods says what it keeps, if he plays.
    if g.mods.entered.borrow().same(p) {
        g.mods.who(super::hooks::Of::Player, 0).iter().for_each(|m| m.player_save(g, p));
    }
    let places = |f: &mut dyn FnMut(String, Place)| {
        of_player(p, f);
        in_hand(g, f);
    };
    let (mut kept, r) = without(g, places, write);
    let waiting = g.mods.waiting.borrow();
    kept.extend(waiting.players.iter().filter(|w| w.0 == file && w.1.same(p)).flat_map(|w| w.2.clone()));
    let values = g.mods.gear.values.borrow();
    let values = values.iter().filter(|v| v.1.same(p)).flat_map(|v| &v.2);
    let texts = g.mods.gear.texts.borrow();
    let texts = texts.iter().filter(|v| v.1.same(p)).flat_map(|v| &v.2);
    kept.extend(texts.map(|(k, v)| Kept { at: "text".into(), item: k.clone(), stack: 1, prefix: 0, favorite: false, word: v.clone() }));
    kept.extend(values.map(|(k, v)| Kept { at: "value".into(), item: k.clone(), stack: *v, prefix: 0, favorite: false, word: String::new() }));
    (to_text(kept), r)
}
/// The same for the world.
pub fn world_without<R>(g: &Game, write: impl FnOnce() -> R) -> (Option<String>, R) {
    // The code of mods says what it keeps, if somebody plays here.
    if !g.mods.entered.borrow().is_null() {
        g.mods.each_world(|m| m.world_save(g));
    }
    let (mut kept, (npcs, (tiles, r))) = without(g, |f| of_world(g, f), || without_npcs(g, || super::tiles::without_tiles(g, write)));
    kept.extend(npcs);
    let ores = g.mods.tiles.ores.borrow().iter().map(|k| ("ore".to_string(), k.clone(), 1)).collect::<Vec<_>>();
    kept.extend(tiles.into_iter().chain(ores).map(|(at, item, stack)| Kept { at, item, stack, prefix: 0, favorite: false, word: String::new() }));
    kept.extend(g.mods.gear.of_world.borrow().iter().map(|(k, v)| Kept { at: "text".into(), item: k.clone(), stack: 1, prefix: 0, favorite: false, word: v.clone() }));
    kept.extend(g.mods.waiting.borrow().world.clone());
    (to_text(kept), r)
}

fn to_text(kept: Vec<Kept>) -> Option<String> {
    if kept.is_empty() {
        return None;
    }
    let rows = kept.into_iter().map(|k| {
        let mut o = OrderedMap::new();
        o.set("at", Value::Str(k.at));
        o.set("item", Value::Str(k.item));
        o.set("stack", Value::Int(k.stack as i64));
        o.set("prefix", Value::Int(k.prefix as i64));
        o.set("favorite", Value::Bool(k.favorite));
        if !k.word.is_empty() {
            o.set("word", Value::Str(k.word));
        }
        Value::Object(o)
    });
    let mut o = OrderedMap::new();
    o.set("version", Value::Int(1));
    o.set("items", Value::Array(rows.collect()));
    Some(write_json(&Value::Object(o)))
}

fn from_text(text: &str) -> Result<Vec<Kept>, String> {
    let Value::Object(o) = read_json(text).map_err(|e| e.to_string())? else { return Err("no object".into()) };
    if !matches!(o.get("version"), Some(Value::Int(1))) {
        return Err("a version this game does not know".into());
    }
    let Some(Value::Array(rows)) = o.get("items") else { return Err("no items".into()) };
    let row = |v: &Value| {
        let Value::Object(o) = v else { return None };
        let text = |k: &str| if let Some(Value::Str(s)) = o.get(k) { Some(s.clone()) } else { None };
        let number = |k: &str| if let Some(Value::Int(n)) = o.get(k) { Some(*n) } else { None };
        Some(Kept { at: text("at")?, item: text("item")?, stack: number("stack")?.try_into().ok()?, prefix: number("prefix")?.try_into().ok()?, favorite: matches!(o.get("favorite"), Some(Value::Bool(true))), word: text("word").unwrap_or_default() })
    };
    rows.iter().map(row).collect::<Option<_>>().ok_or("an item that is not whole".into())
}

pub fn beside_of(save: &Path) -> PathBuf {
    beside(save, ".mods")
}

/// What lies beside a save. A file that cannot be read is put aside: the next save would write over it.
fn read(save: &Path) -> Vec<Kept> {
    let file = beside_of(save);
    let Ok(bytes) = std::fs::read(&file) else { return vec![] };
    String::from_utf8(bytes).map_err(|e| e.to_string()).and_then(|t| from_text(&t)).unwrap_or_else(|e| {
        let aside = (1..).map(|n| beside(&file, &format!(".bad{n}"))).find(|f| !f.exists()).unwrap();
        println!("[MODS] {} cannot be read ({e}): it is now {}", file.display(), aside.display());
        if let Err(e) = trs_saveguard::rename(&file, &aside) {
            println!("[MODS] {e}");
        }
        vec![]
    })
}

fn lay(g: &Game, i: &Item, id: i32, k: &Kept) {
    given::item_set_defaults(g, i, id, Default::default());
    i.stack.set(k.stack);
    given::item_prefix_i32(g, i, g.mods.loaded.number(What::Prefix, &k.word).unwrap_or(k.prefix as i32));
    i.favorited.set(k.favorite);
}
/// The prefix of a mod that is not there, while the item is: it waits by itself.
fn left_word(g: &Game, k: &Kept) -> Option<Kept> {
    let gone = !k.word.is_empty() && g.mods.loaded.number(What::Prefix, &k.word).is_none();
    gone.then(|| Kept { at: format!("word/{}", k.at), item: k.word.clone(), stack: 1, prefix: 0, favorite: false, word: k.item.clone() })
}
/// Gives an item the prefix that was kept for it. False: it is another one, or has one by now.
fn put_word(g: &Game, i: &Item, k: &Kept) -> bool {
    let fits = i.stack.get() > 0 && i.prefix.get() == 0 && super::item_key(g, i.type_.get()).0.as_deref() == Some(&k.word);
    let word = known(g, k).filter(|_| fits);
    if let Some(word) = word {
        given::item_prefix_i32(g, i, word);
    }
    word.is_some()
}
/// The prefixes in `kept` go to their items, wherever these are by now; those of mods that are not there are returned with the rest. Without its item a
/// prefix is gone.
fn put_words(g: &Game, kept: Vec<Kept>, places: impl Fn(&mut dyn FnMut(String, Place))) -> Vec<Kept> {
    let (mut words, mut rest): (Vec<_>, Vec<_>) = kept.into_iter().partition(|k| k.at.starts_with("word/") && known(g, k).is_some());
    for anywhere in [false, true] {
        if !words.is_empty() {
            places(&mut |at, place| {
                if let Place::Item(i) = place {
                    let n = words.iter().position(|k| (anywhere || k.at.strip_prefix("word/") == Some(&at)) && put_word(g, &i, k));
                    n.into_iter().for_each(|n| drop(words.remove(n)));
                }
            });
        }
    }
    rest.shrink_to_fit();
    rest
}

/// Puts the items back; what remains is returned.
fn put(g: &Game, mut kept: Vec<Kept>, places: impl Fn(&mut dyn FnMut(String, Place))) -> Vec<Kept> {
    if kept.is_empty() {
        return kept;
    }
    places(&mut |at, place| {
        let Some(n) = kept.iter().position(|k| k.at == at) else { return };
        let Some(id) = known(g, &kept[n]) else { return };
        match place {
            Place::Item(i) if i.type_.get() <= 0 || i.stack.get() <= 0 => {
                let k = kept.remove(n);
                lay(g, &i, id, &k);
                kept.extend(left_word(g, &k));
            }
            Place::Leash(e) if g.mods.loaded.item(id).is_some_and(|m| m.like == e.te_leashed_entity_anchor_with_item_item_type.get()) => {
                kept.remove(n);
                e.te_leashed_entity_anchor_with_item_item_type.set(id);
            }
            _ => {}
        }
    });
    put_words(g, kept, places)
}

/// A character was read from `file`.
pub fn player_loaded(g: &Game, file: &Path, p: &Ref<player::Object>) {
    let (values, kept): (Vec<_>, Vec<_>) = read(file).into_iter().partition(|k| k.at == "value");
    let (texts, kept): (Vec<_>, Vec<_>) = kept.into_iter().partition(|k| k.at == "text");
    // What he had in his hand is in slots of its own.
    let kept = put(g, kept, |f| {
        of_player(p, f);
        all("hand", &p.temporary_item_slots.get(), f);
    });
    let mut waiting = vec![];
    for k in kept {
        let Some(id) = known(g, &k) else {
            waiting.push(k);
            continue;
        };
        if is_buff(&k) {
            let kinds = p.buff_type.get();
            // Without a free slot it would only have run out later.
            if let Some(n) = (0..kinds.len() as usize).find(|n| kinds.at(*n).get() == 0) {
                kinds.at(n).set(id);
                p.buff_time.get().at(n).set(k.stack);
            }
            continue;
        }
        // From the hand it goes back into the hand. A place that is taken by now: any free one of the first fifty.
        let hand = k.at.strip_prefix("hand/").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 4).map(|n| (p.temporary_item_slots.get(), n));
        let hand = hand.filter(|(a, n)| a.at(*n).get().is_null() || item::get_is_air(g, &a.at(*n).get()));
        if let Some((a, n)) = hand {
            a.at(n).set(item::new(g));
            lay(g, &a.at(n).get(), id, &k);
            waiting.extend(left_word(g, &k));
            continue;
        }
        match (0..50).map(|n| p.inventory.get().at(n).get()).find(|i| item::get_is_air(g, i)) {
            Some(i) => {
                lay(g, &i, id, &k);
                waiting.extend(left_word(g, &k));
            }
            None => waiting.push(k),
        }
    }
    // The list of characters is read again during play: what the one who plays has waiting stays.
    let playing = g.main.active_player_file_data.get();
    let now = &mut g.mods.waiting.borrow_mut().players;
    let stays = |f: &Path, who: &Ref<player::Object>| f != file || (!playing.is_null() && playing.player_file_data_player.get().same(who));
    now.retain(|w| stays(&w.0, &w.1));
    let all = &mut g.mods.gear.values.borrow_mut();
    all.retain(|v| stays(&v.0, &v.1));
    if !values.is_empty() {
        all.push((file.to_path_buf(), p.clone(), values.into_iter().map(|k| (k.item, k.stack)).collect()));
    }
    let all = &mut g.mods.gear.texts.borrow_mut();
    all.retain(|v| stays(&v.0, &v.1));
    if !texts.is_empty() {
        all.push((file.to_path_buf(), p.clone(), texts.into_iter().map(|k| (k.item, k.word)).collect()));
    }
    if !waiting.is_empty() {
        now.push((file.to_path_buf(), p.clone(), waiting));
    }
}
/// The world was read from `file`.
pub fn world_loaded(g: &Game, file: &Path) {
    g.mods.marks_changed.update(|n| n.wrapping_add(1));
    g.mods.marks.borrow_mut().clear();
    g.mods.tiles.ores.borrow_mut().clear();
    g.mods.gear.of_world.borrow_mut().clear();
    g.mods.tiles.fresh.set(false);
    let rest = put(g, read(file), |f| of_world(g, f)).into_iter().filter_map(|k| put_npc(g, k)).collect();
    g.mods.waiting.borrow_mut().world = rest;
}

/// A world was made: written beside it, so that the mods' ores come into it when it is played.
pub fn new_world(file: &Path) {
    let now = Kept { at: "new".into(), item: String::new(), stack: 1, prefix: 0, favorite: false, word: String::new() };
    if let Err(e) = trs_saveguard::write(&beside_of(file), to_text(vec![now]).unwrap_or_default()) {
        println!("[MODS] {}: {e}", beside_of(file).display());
    }
}

/// Tells the player who comes into the world what is kept and not there.
pub fn tell(g: &Game) {
    let w = g.mods.waiting.borrow();
    let me = g.main.active_player_file_data.get();
    let mine = w.players.iter().filter(|p| !me.is_null() && p.1.same(&me.player_file_data_player.get())).flat_map(|p| &p.2);
    for (whose, kept) in [("Your character", mine.collect::<Vec<_>>()), ("This world", w.world.iter().collect())] {
        let (gone, full): (Vec<_>, Vec<_>) = kept.into_iter().partition(|k| known(g, k).is_none());
        let mut say = |t: String| {
            println!("[MODS] {t}");
            crate::sync::new_text_in(g, Str::new(&t), Color::new_i32_i32_i32(255, 240, 20));
        };
        if !gone.is_empty() {
            let mut names: Vec<&str> = gone.iter().map(|k| k.item.split(':').next().unwrap_or("")).collect();
            names.sort();
            names.dedup();
            say(format!("{whose} has {} thing(s) of mods that are not loaded: {}. They are kept and come back with the mod.", gone.len(), names.join(", ")));
        }
        if !full.is_empty() {
            say(format!("{whose} has {} item(s) of mods without a free place. They are kept.", full.len()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_back() {
        let k = Kept { at: "chest/10,20/3".into(), item: "test:blade".into(), stack: 7, prefix: 81, favorite: true, word: String::new() };
        let k = Kept { word: "test:hot".into(), ..k };
        assert_eq!(from_text(&to_text(vec![k.clone(), k.clone()]).unwrap()), Ok(vec![k.clone(), k]));
        assert_eq!(to_text(vec![]), None);
        assert!(from_text("{}").is_err() && from_text("x").is_err() && from_text(r#"{"version":1,"items":[{"at":"a"}]}"#).is_err());
    }
}
