//! Plan 82, 14f: mods among several players. Everybody has the same mods in the same versions (`version`, asked with the first words of a connection), so the
//! numbers of their things are the same too. What travels besides vanilla's messages goes as a net module of its own: the mods' own messages, and the
//! containers of mods, whose places only the server may give.

use super::hooks::Of;
use super::load::Loaded;
use crate::game::Game;
use crate::net::{self, SERVER};
use crate::state::*;
use trs_worldgen::io::Stream;

/// After vanilla's fifteen modules.
pub const MODULE: i32 = 15;
const MESSAGE: u8 = 1;
const PLACE: u8 = 2;
const BREAK: u8 = 3;
const MADE: u8 = 4;
const GONE: u8 = 5;
const MARK: u8 = 6;
/// Of one message, in bytes; a packet has its length in 16 bits.
pub const LONGEST: usize = 60_000;

/// Who has been told the marks of the world.
#[derive(Default)]
pub struct Known(std::cell::RefCell<std::collections::HashSet<i32>>);

/// What both sides of a connection must have the same: the game, and the mods with their versions and files.
pub fn version(l: &Loaded) -> String {
    let mods: String = l.mods.iter().map(|m| format!("\n{} {} {:08x}", m.name, m.version, m.print)).collect();
    format!("{}{mods}", net::VERSION)
}
/// Why the other side's `version` does not fit, in words; `None`: another version of the game itself.
pub fn why_not(mine: &str, theirs: &str) -> Option<String> {
    let (mut mine, mut theirs) = (mine.lines(), theirs.lines());
    if mine.next() != theirs.next() {
        return None;
    }
    let split = |l: &str| l.rsplit_once(' ').map(|(n, h)| (n.to_string(), h.to_string())).unwrap_or_default();
    let (mine, theirs): (Vec<_>, Vec<_>) = (mine.map(split).collect(), theirs.map(split).collect());
    let only = |v: &[(String, String)]| v.iter().map(|m| m.0.clone()).collect::<Vec<_>>();
    let mut all = vec![];
    for d in differs(&only(&theirs), &only(&mine)) {
        all.push(d);
    }
    all.extend(theirs.iter().filter(|t| mine.iter().any(|m| m.0 == t.0 && m.1 != t.1)).map(|t| format!("{}: your files are not the server's", t.0)));
    Some(format!("The server has other mods.\n{}", all.join("\n")))
}
fn differs(server: &[String], mine: &[String]) -> Vec<String> {
    let name = |s: &String| s.split_once(' ').map_or(s.clone(), |n| n.0.to_string());
    let mut all: Vec<String> = vec![];
    for s in server.iter().filter(|s| !mine.contains(s)) {
        all.push(match mine.iter().find(|m| name(m) == name(s)) {
            Some(m) => format!("{s} is there, you have {m}"),
            None => format!("Missing: {s}"),
        });
    }
    all.extend(mine.iter().filter(|m| !server.iter().any(|s| name(s) == name(m))).map(|m| format!("Not there: {m}")));
    all
}

fn packet(kind: u8) -> Stream {
    let p = net::packet(MODULE);
    p.write_u8(kind);
    p
}

/// A mod says something to its own copies: a player's to the server's, the server's to one player (his slot) or to all (-1). Alone it hears itself.
pub fn send(g: &Game, of: &str, to: i32, what: &[u8]) -> Result<(), String> {
    if what.len() > LONGEST {
        return Err(format!("a message of {} bytes; the longest has {LONGEST}", what.len()));
    }
    let Some(n) = g.mods.loaded.mods.iter().position(|m| m.name == of) else { return Ok(()) };
    let pack = || {
        let p = packet(MESSAGE);
        p.write_u8(n as u8);
        p.write_u16(what.len() as u16);
        what.iter().for_each(|b| p.write_u8(*b));
        p
    };
    match g.main.net_mode.get() {
        1 => net::send_to_server(g, pack()),
        2 if to >= 0 => net::send_to_client(g, pack(), to),
        2 => net::broadcast(g, pack(), -1),
        _ => hears(g, n, g.main.my_player.get(), what),
    }
    Ok(())
}
fn hears(g: &Game, n: usize, from: i32, what: &[u8]) {
    let Some(m) = g.mods.loaded.mods.get(n) else { return };
    g.mods.who(Of::Player, 0).iter().filter(|h| h.name() == m.name).for_each(|h| h.message(g, from, what));
}

/// A packet of the module. `from`: a player's slot, or 256.
pub fn receive(g: &Game, r: &Stream, from: i32) {
    let server = g.main.net_mode.get() == 2;
    match r.read_byte() {
        MESSAGE => {
            let n = r.read_byte() as usize;
            let len = r.read_u_int16() as usize;
            let what: Vec<u8> = (0..len).map(|_| r.read_byte()).collect();
            // The server is -1 to a mod.
            hears(g, n, if from == SERVER { -1 } else { from }, &what);
        }
        PLACE if server => {
            let (x, y, kind, direction) = (r.read_int32(), r.read_int32(), r.read_int32(), r.read_int32());
            place(g, x, y, kind, direction, from);
        }
        BREAK if server => {
            let (x, y) = (r.read_int32(), r.read_int32());
            break_it(g, x, y);
        }
        MADE if !server => {
            let (n, x, y) = (r.read_int32(), r.read_int32(), r.read_int32());
            if n >= 0 && n < g.main.chest.get().len() {
                chest::create_world_chest(g, n, x, y);
            }
        }
        GONE if !server => {
            let (n, x, y) = (r.read_int32(), r.read_int32(), r.read_int32());
            if n >= 0 {
                chest::destroy_chest_direct(g, x, y, n);
            }
        }
        MARK if !server => {
            let name = r.read_string();
            super::set_mark(g, name.0.as_deref().unwrap_or(""), r.read_int32());
        }
        _ => {}
    }
}

fn mark(name: &str, v: i32) -> Stream {
    let p = packet(MARK);
    p.write_str(trs_worldgen::rt::Str::new(name));
    p.write_i32(v);
    p
}
/// A mark of the world has changed: those who have joined know it too.
pub fn tell_mark(g: &Game, name: &str, v: i32) {
    if g.main.net_mode.get() == 2 && super::mark(g, name) != v {
        net::broadcast(g, mark(name, v), -1);
    }
}
/// Before each tick: who has just come hears all marks.
pub fn tick(g: &Game) {
    if g.main.net_mode.get() != 2 || g.mods.loaded.mods.is_empty() {
        return;
    }
    let mut known = g.mods.wire.0.borrow_mut();
    for i in 0..255 {
        let here = net::is_connected(g, i) && g.netplay.clients.get().at(i as usize).get().state.get() == 10;
        if here && known.insert(i) {
            g.mods.marks.borrow().iter().for_each(|(n, v)| net::send_to_client(g, mark(n, *v), i));
        } else if !here {
            known.remove(&i);
        }
    }
}

fn is_container(g: &Game, kind: i32) -> bool {
    g.mods.loaded.tile(kind).is_some() && g.main.tile_container.get().at(kind as usize).get()
}
/// `Chest.AfterPlacement_Hook` at the computer of one who has joined. True: the server is asked, not in vanilla's way.
pub fn send_container(g: &Game, x: i32, y: i32, kind: i32) -> bool {
    if g.main.net_mode.get() != 1 || !is_container(g, kind) {
        return false;
    }
    let p = packet(PLACE);
    let direction = g.main.player.get().at(g.main.my_player.get() as usize).get().direction.get();
    [x, y, kind, direction].into_iter().for_each(|n| p.write_i32(n));
    net::send_to_server(g, p);
    true
}
pub fn send_break(g: &Game, x: i32, y: i32) -> bool {
    let kind = g.grid.at(x, y).type_.get() as i32;
    if g.main.net_mode.get() != 1 || !is_container(g, kind) {
        return false;
    }
    let p = packet(BREAK);
    [x, y].into_iter().for_each(|n| p.write_i32(n));
    net::send_to_server(g, p);
    true
}
fn near(g: &Game, x: i32, y: i32) -> bool {
    x >= 10 && y >= 10 && x < g.main.max_tiles_x.get() - 10 && y < g.main.max_tiles_y.get() - 10
}
fn square(g: &Game, x: i32, y: i32) {
    net_message::send_tile_square_i32_i32_i32_i32_i32_tile_change_type(g, -1, x - 3, y - 3, 7, 7, 0);
}
fn place(g: &Game, x: i32, y: i32, kind: i32, direction: i32, _from: i32) {
    if !near(g, x, y) || !is_container(g, kind) {
        return;
    }
    let mut o = tile_object::Struct::default();
    let chests = [21, 88, 467].contains(&super::tile_like(g, kind));
    let at = (tile_object::can_place(g, x, y, kind, 0, direction, &mut o, false, None) && tile_object::place(g, o)).then(|| super::objects::whole_of(g, x, y, kind)).flatten();
    let n = match at {
        Some(((left, top), _)) if chests => {
            let n = chest::create_chest(g, left, top, -1);
            if n >= 0 {
                let p = packet(MADE);
                [n, left, top].into_iter().for_each(|n| p.write_i32(n));
                net::broadcast(g, p, -1);
            }
            n
        }
        Some(_) => 0,
        None => -1,
    };
    if n < 0 {
        // It could not stand there: the player has it back.
        let item = super::tiles::left(g, super::load::What::Tile, kind);
        if item > 0 {
            let _ = super::reach::drop_item(g, x as f32 * 16.0, y as f32 * 16.0, item, 1);
        }
    }
    square(g, x, y);
}
fn break_it(g: &Game, x: i32, y: i32) {
    if !near(g, x, y) {
        return;
    }
    let kind = g.grid.at(x, y).type_.get() as i32;
    if !is_container(g, kind) {
        return square(g, x, y);
    }
    let at = super::objects::whole_of(g, x, y, kind).map_or((x, y), |w| w.0);
    let n = chest::find_chest(g, at.0, at.1);
    world_gen::kill_tile(g, x, y, false, false, false);
    if n >= 0 && chest::find_chest(g, at.0, at.1) < 0 {
        let p = packet(GONE);
        [n, at.0, at.1].into_iter().for_each(|n| p.write_i32(n));
        net::broadcast(g, p, -1);
    }
    square(g, x, y);
}

