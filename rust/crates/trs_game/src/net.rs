//! The messages between a server and its players (plan 76, 13-2). What they hold and what they do is vanilla's, translated (`state/net_message.rs`,
//! `state/message_buffer.rs`, the net modules); here is what stands around that: the bytes, who they are for, and the packets of the net modules.
//! A message is packed once, at the call, and shared by everybody it goes to. Whoever holds the connections takes the packets (`Net::take`) and gives
//! what arrives to `receive`.

pub mod client;
pub mod compare;
pub mod server;
mod sky;
pub mod stage;

use crate::game::Game;
use crate::state::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use trs_net::Message;
use trs_worldgen::io::Stream;
use trs_worldgen::rt::{throw, Exception, Fun, NotPorted, Str};
use trs_worldgen::vals::{Color, Vector2};

/// The number of the server among those who are connected.
pub const SERVER: i32 = 256;
/// Vanilla's number for a message of a net module.
const MODULE: u8 = 82;
/// The module of chat lines, and the one of pings on the map.
const TEXT: i32 = 1;
/// No world section comes near this size unpacked; a longer one is not one.
const MOST_UNPACKED: u64 = 16 << 20;

/// Both sides must have the same (message 1 says it again).
pub const VERSION: &str = "Terraria326";

/// Which thing a message tells the state of: a newer one about the same thing makes it worthless (plan 76, rule 4). Everything else is an event.
pub fn slot_of(m: &Message) -> Option<u64> {
    let of = |n: u32| (m[2] as u64) << 32 | n as u64;
    match *m.get(2)? {
        // A player: its keys, place and speed.
        13 => Some(of(*m.get(3)? as u32)),
        // An NPC, by slot and generation: the news that one has died is not lost if another takes its slot. The one with the news that it has
        // just appeared (`spawnNeedsSyncing`) is an event.
        23 if m.get(24)? & 8 == 0 => Some(of(m[3] as u32 | (m[4] as u32) << 8)),
        // A projectile, by its key.
        27 => Some(of(u32::from_le_bytes(m.get(3..7)?.try_into().ok()?))),
        _ => None,
    }
}

/// Bytes on their way: a whole message, its length in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub to: i32,
    pub bytes: Message,
}

/// How a text was made: its kind for `NetworkText`, its key or pattern, its words.
type Made = (u8, Str, Vec<Str>);

pub struct Net {
    writer: RefCell<Stream>,
    /// The bytes of the message in `writer`, once somebody gets them.
    packed: RefCell<Option<Message>>,
    reader: RefCell<Stream>,
    out: RefCell<Vec<Packet>>,
    /// Who has a connection: the players by their slot, 256 the server.
    connected: [Cell<bool>; 257],
    /// Who sits at the server's own computer.
    local: [Cell<bool>; 257],
    /// The texts of late, so that one that is sent can be read in the other player's language.
    texts: RefCell<HashMap<Rc<str>, Made>>,
    /// Where the players are: by slot.
    from: RefCell<HashMap<i32, std::net::SocketAddr>>,
    /// What players have said to everybody, for the server's console (`SayChatCommand`).
    pub said: RefCell<Vec<String>>,
    /// What the menu says while the client connects, or why it was sent away.
    pub status: RefCell<Option<String>>,
}

impl Default for Net {
    fn default() -> Self {
        let none = || std::array::from_fn(|_| Cell::new(false));
        Net { writer: Default::default(), packed: Default::default(), reader: Default::default(), out: Default::default(), connected: none(), local: none(), texts: Default::default(), from: Default::default(), said: Default::default(), status: Default::default() }
    }
}

impl Net {
    pub fn connect(&self, who: i32, connected: bool, local: bool) {
        self.connected[who as usize].set(connected);
        self.local[who as usize].set(connected && local);
    }
    pub fn set_address(&self, who: i32, at: Option<std::net::SocketAddr>) {
        match at {
            Some(at) => self.from.borrow_mut().insert(who, at),
            None => self.from.borrow_mut().remove(&who),
        };
    }
    pub fn address(&self, who: i32) -> Option<std::net::SocketAddr> {
        self.from.borrow().get(&who).copied()
    }
    /// The packets since the last call, in their order.
    pub fn take(&self) -> Vec<Packet> {
        self.out.take()
    }
    fn push(&self, to: i32, bytes: &Message) {
        self.out.borrow_mut().push(Packet { to, bytes: bytes.clone() });
    }
}

// ---- What the translated code asks (tools/worldgen-translate/NetWire.cs).

pub fn writer(g: &Game) -> Stream {
    g.net.packed.take();
    let w = Stream::new();
    *g.net.writer.borrow_mut() = w.clone();
    w
}
pub fn send(g: &Game, to: i32) {
    let bytes = g.net.packed.borrow_mut().get_or_insert_with(|| g.net.writer.borrow().to_vec().into()).clone();
    g.net.push(to, &bytes);
}
pub fn reader(g: &Game) -> Stream {
    g.net.reader.borrow().clone()
}
pub fn is_connected(g: &Game, who: i32) -> bool {
    g.net.connected[who as usize].get()
}
pub fn is_local(g: &Game, who: i32) -> bool {
    g.net.local[who as usize].get()
}
/// `Netplay.IsBanned`: whether a line of the ban list is the player's address. The list may be changed by hand while the server runs.
pub fn is_banned(g: &Game, who: i32) -> bool {
    let Some(at) = g.net.address(who) else { return false };
    let list = std::fs::read(ban_list(g)).unwrap_or_default();
    String::from_utf8_lossy(&list).lines().any(|l| l == at.ip().to_string())
}
fn ban_list(g: &Game) -> std::path::PathBuf {
    g.netplay.ban_file_path.get().0.as_deref().unwrap_or("banlist.txt").into()
}
/// `Netplay.AddBan`: the name as a remark, then the address.
pub fn add_ban(g: &Game, who: i32) -> std::io::Result<()> {
    use std::io::Write;
    let at = g.net.address(who).ok_or_else(|| std::io::Error::other("no address"))?;
    let name = g.main.player.get().at(who as usize).get().name.get();
    let list = ban_list(g);
    trs_saveguard::check_write(&list).map_err(std::io::Error::other)?;
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(list)?;
    // A name has no line of its own that could be an address.
    let name = name.0.as_deref().unwrap_or("").replace(['\r', '\n'], " ");
    f.write_all(format!("//{name}\n{}\n", at.ip()).as_bytes())
}
pub fn status(g: &Game, text: Str) {
    *g.net.status.borrow_mut() = text.0.as_deref().map(str::to_string);
}
pub fn trimmed(_: &Game, text: Str) -> Str {
    Str::new(text.0.as_deref().unwrap_or("").trim())
}

/// From here on a part of the world might not fit in one message as it is.
const MOST_UNSQUEEZED: usize = 60_000;

/// `NetMessage.CompressTileBlock`: a raw deflate, as .NET's `DeflateStream`; unpacked the bytes are vanilla's. Only in form: the connection squeezes all
/// it sends, on its own thread, and the tick goes on (plan 76, rule 5).
pub fn tile_block(g: &Game, w: Stream, x: i32, y: i32, width: i16, height: i16) {
    use std::io::Write;
    let s = Stream::new();
    s.write_i32(x);
    s.write_i32(y);
    s.write_i16(width);
    s.write_i16(height);
    net_message::compress_tile_block_inner(g, s.clone(), x, y, width as i32, height as i32);
    let s = s.to_vec();
    let level = if s.len() > MOST_UNSQUEEZED { flate2::Compression::default() } else { flate2::Compression::none() };
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), level);
    let packed = z.write_all(&s).and_then(|()| z.finish()).unwrap_or_else(|_| throw("IOException"));
    w.write_bytes(&trs_worldgen::rt::Arr::from_vec(packed));
}
/// `NetMessage.DecompressTileBlock`.
pub fn read_tile_block(g: &Game, r: Stream) {
    use std::io::Read;
    let packed = &r.to_vec()[r.position() as usize..];
    let mut all = Vec::new();
    if flate2::read::DeflateDecoder::new(packed).take(MOST_UNPACKED).read_to_end(&mut all).is_err() {
        throw("InvalidDataException");
    }
    let s = Stream::from_vec(all);
    let (x, y, width, height) = (s.read_int32(), s.read_int32(), s.read_int16() as i32, s.read_int16() as i32);
    if x < 0 || y < 0 || width < 0 || height < 0 || x.saturating_add(width) > g.main.max_tiles_x.get() || y.saturating_add(height) > g.main.max_tiles_y.get() {
        throw("a part of the world that is not in it");
    }
    net_message::decompress_tile_block_inner(g, s, x, y, width, height);
}

/// `HalfVector2`: two half floats in one number.
pub fn write_packed(w: &Stream, v: Vector2) {
    w.write_u32(half(v.x) as u32 | (half(v.y) as u32) << 16);
}
pub fn read_packed(r: &Stream) -> Vector2 {
    let v = r.read_u_int32();
    Vector2 { x: whole(v as u16), y: whole((v >> 16) as u16) }
}

/// FNA's `HalfTypeHelper.Convert(float)`: half to even, and what is too large is infinite.
fn half(v: f32) -> u16 {
    let i = v.to_bits() as i32;
    let (s, e, m) = ((i >> 16) & 0x8000, ((i >> 23) & 0xff) - 112, i & 0x7f_ffff);
    let r = if e <= 0 {
        if e < -10 {
            s
        } else {
            let (m, t) = (m | 0x80_0000, 14 - e);
            s | ((m + ((1 << (t - 1)) - 1) + ((m >> t) & 1)) >> t)
        }
    } else if e == 0xff - 112 {
        if m == 0 { s | 0x7c00 } else { s | 0x7c00 | (m >> 13) | ((m >> 13) == 0) as i32 }
    } else {
        let (mut e, mut m) = (e, m + 0xfff + ((m >> 13) & 1));
        if m & 0x80_0000 != 0 {
            m = 0;
            e += 1;
        }
        if e > 30 { s | 0x7c00 } else { s | (e << 10) | (m >> 13) }
    };
    r as u16
}
fn whole(v: u16) -> f32 {
    let (sign, e, m) = ((v as u32 & 0x8000) << 16, (v as u32 >> 10) & 31, v as u32 & 0x3ff);
    match e {
        // FNA has no infinite and no wrong numbers here: the exponent just goes on.
        1.. => f32::from_bits(sign | ((e + 112) << 23) | (m << 13)),
        0 => f32::from_bits(sign | (m as f32 * 2f32.powi(-24)).to_bits()),
    }
}

// ---- Texts. The game holds what is read (`given::text`); on the way a text is its key and its words, and the other computer puts them in its language.

/// `given::text` and `given::format` say here how the text they give was made.
pub fn made(g: &Game, text: &Str, kind: u8, key: &Str, words: Vec<Str>) {
    if g.main.net_mode.get() == 0 {
        return;
    }
    let Some(t) = &text.0 else { return };
    // Names that were given (`NurseNames.Katelyn`) are plain strings in vanilla: they stay as the server chose them.
    if t.is_empty() || kind == 2 && key.0.as_deref().is_some_and(|k| k.split('.').next().is_some_and(|c| c.contains("Names"))) {
        return;
    }
    let mut all = g.net.texts.borrow_mut();
    // Texts are sent soon after they are made.
    if all.len() > 2000 {
        all.clear();
    }
    all.insert(t.clone(), (kind, key.clone(), words));
}

pub fn write_text(g: &Game, text: &Str, w: &Stream) {
    write_text_at(g, text, w, 0);
}
fn write_text_at(g: &Game, text: &Str, w: &Stream, depth: i32) {
    let how = text.0.as_ref().and_then(|t| g.net.texts.borrow().get(t).cloned()).filter(|m| depth < 8 && m.2.len() < 256);
    let Some((kind, key, words)) = how else {
        w.write_u8(0);
        return w.write_str(Str::new(text.0.as_deref().unwrap_or("")));
    };
    w.write_u8(kind);
    w.write_str(key.clone());
    w.write_u8(words.len() as u8);
    // A word that is the text itself is only a word.
    for (i, t) in words.iter().enumerate() {
        if i == 1 && t.0.as_deref() == Some("") && key.0.as_deref() == Some("DeathSource.NPC") {
            // Killed by an NPC that is gone: its name is a key without letters (`Lang.GetNPCName(0)`).
            w.write_u8(2);
            w.write_str(Str::new(""));
            w.write_u8(0);
        } else {
            write_text_at(g, t, w, if t == text { 8 } else { depth + 1 });
        }
    }
}
pub fn read_text(g: &Game, r: &Stream) -> Str {
    read_text_at(g, r, 0)
}
fn read_text_at(g: &Game, r: &Stream, depth: i32) -> Str {
    if depth > 16 {
        throw("a text within too many texts");
    }
    let kind = r.read_byte();
    let key = r.read_string();
    if kind == 0 {
        return key;
    }
    let words: Vec<(&str, Str)> = (0..r.read_byte()).map(|_| ("", read_text_at(g, r, depth + 1))).collect();
    match kind {
        1 => crate::given::format(g, &key, &words),
        2 => crate::given::text(g, &key, &words),
        _ => key,
    }
}

// ---- `NetManager`: a packet is a stream with the head in front; its length is written when it goes.

/// `NetModule.CreatePacket`: `module` is its place in `NetworkInitializer.Load`.
pub fn packet(module: i32) -> Stream {
    let w = Stream::new();
    w.write_u16(0);
    w.write_u8(MODULE);
    w.write_u16(module as u16);
    w
}
fn finished(p: &Stream) -> Message {
    let mut all = p.to_vec();
    let n = u16::try_from(all.len()).unwrap_or_else(|_| throw("IndexOutOfRangeException"));
    all[..2].copy_from_slice(&n.to_le_bytes());
    all.into()
}
pub fn broadcast(g: &Game, p: Stream, except: i32) {
    to_all(g, &p, except, |_| true);
}
pub fn broadcast_if(g: &Game, p: Stream, who: Fun<dyn Fn(&Game, i32) -> bool>, except: i32) {
    to_all(g, &p, except, |i| who.f()(g, i));
}
fn to_all(g: &Game, p: &Stream, except: i32, who: impl Fn(i32) -> bool) {
    let bytes = finished(p);
    (0..SERVER).filter(|i| *i != except && is_connected(g, *i) && who(*i)).for_each(|i| g.net.push(i, &bytes));
}
pub fn send_to_server(g: &Game, p: Stream) {
    if g.main.net_mode.get() == 1 && is_connected(g, SERVER) {
        g.net.push(SERVER, &finished(&p));
    }
}
pub fn send_to_client(g: &Game, p: Stream, to: i32) {
    if g.main.net_mode.get() != 0 && is_connected(g, to) {
        g.net.push(to, &finished(&p));
    }
}
/// `SendToSelf`: alone the player answers themself.
fn to_self(g: &Game, p: Stream) {
    p.set_position(3);
    module(g, p, g.main.my_player.get());
}
pub fn broadcast_or_loopback(g: &Game, p: Stream) {
    match g.main.net_mode.get() {
        2 => broadcast(g, p, -1),
        0 => to_self(g, p),
        _ => {}
    }
}
pub fn send_to_server_or_loopback(g: &Game, p: Stream) {
    match g.main.net_mode.get() {
        1 => send_to_server(g, p),
        0 => to_self(g, p),
        _ => {}
    }
}
pub fn send_to_server_or_broadcast(g: &Game, p: Stream) {
    match g.main.net_mode.get() {
        1 => send_to_server(g, p),
        2 => broadcast(g, p, -1),
        _ => {}
    }
}
pub fn send_to_client_or_loopback(g: &Game, p: Stream, to: i32) {
    if g.main.net_mode.get() == 0 && to == g.main.my_player.get() { to_self(g, p) } else { send_to_client(g, p, to) }
}

pub fn read_module(g: &Game, from: i32) {
    module(g, reader(g), from);
}
/// `NetManager.Read`: the modules in the order of `NetworkInitializer.Load`.
fn module(g: &Game, r: Stream, from: i32) {
    let this = Default::default();
    match r.read_u_int16() {
        0 => drop(net_liquid_module::deserialize(g, &this, r, from)),
        1 => text(g, &r, from),
        2 => {
            let at = utils::read_vector2(g, r.clone());
            if g.main.net_mode.get() == 2 { broadcast(g, net_ping_module::serialize(g, at), from) } else { crate::given::note(g, "ping", &[at.x as f64, at.y as f64]) }
        }
        // Birds and clouds that cross the sky: only drawn.
        3 if g.main.net_mode.get() != 2 => crate::given::note(g, "sky", &[r.read_byte() as f64, r.read_int32() as f64, r.read_byte() as f64]),
        4 => drop(net_bestiary_module::deserialize(g, &this, r, from)),
        5 => drop(net_creative_unlocks_module::deserialize(g, &this, r, from)),
        6 => drop(net_creative_powers_module::deserialize(g, &this, r, from)),
        7 => drop(net_creative_unlocks_player_report_module::deserialize(g, &this, r, from)),
        8 => {
            // `UseRequest`: one from or to a mod's pylon is ours.
            let start = r.position();
            if r.read_byte() == 2 {
                let position_in_tiles = point16::Struct { x: r.read_int16(), y: r.read_int16() };
                if crate::mods::pylons::travel(g, teleport_pylon_info::Struct { position_in_tiles, type_of_pylon: r.read_byte() }, from) {
                    return;
                }
            }
            r.set_position(start);
            drop(net_teleport_pylon_module::deserialize(g, &this, r, from))
        }
        9 => drop(net_particles_module::deserialize(g, &this, r, from)),
        10 => drop(net_creative_power_permissions_module::deserialize(g, &this, r, from)),
        11 => drop(banner_system_net_banners_module::deserialize(g, &this, r, from)),
        12 => drop(crafting_requests_net_crafting_requests_module::deserialize(g, &this, r, from)),
        13 => drop(leashed_entity_net_module::deserialize(g, &this, r, from)),
        14 => drop(unbreakable_wall_scan_net_module::deserialize(g, &this, r, from)),
        n if n as i32 == crate::mods::wire::MODULE => crate::mods::wire::receive(g, &r, from),
        _ => {}
    }
}

/// `NetTextModule`: a line of a player at the server, a line to show at a player's.
fn text(g: &Game, r: &Stream, from: i32) {
    if g.main.net_mode.get() == 2 {
        let command = r.read_string();
        return crate::chat::incoming(g, from, command.0.as_deref().unwrap_or(""), r.read_string().0.as_deref().unwrap_or(""));
    }
    let author = r.read_byte();
    let line = read_text(g, r);
    let c = [r.read_byte(), r.read_byte(), r.read_byte()].map(|v| v as i32);
    crate::sync::display_message(g, line, Color::new_i32_i32_i32(c[0], c[1], c[2]), author);
}
/// `NetTextModule.SerializeServerMessage`, to one player or (-1) to all who have joined.
pub fn send_line(g: &Game, line: &Str, c: Color, author: u8, to: i32, except: i32) {
    let p = packet(TEXT);
    p.write_u8(author);
    write_text(g, line, &p);
    [c.r(), c.g(), c.b()].map(|v| p.write_u8(v));
    if to >= 0 {
        return send_to_client(g, p, to);
    }
    to_all(g, &p, except, |i| g.netplay.clients.get().at(i as usize).get().state.get() == 10);
}
/// `ChatHelper.SendChatMessageFromClient`.
pub fn send_line_from_client(g: &Game, command: &str, line: &str) {
    let p = packet(TEXT);
    p.write_str(Str::new(command));
    p.write_str(Str::new(line));
    send_to_server(g, p);
}

// ---- What arrives.

/// One message without its length, from a player (at the server) or from the server (256). An error is what vanilla's code threw at it: the message is
/// dropped where it stopped, as in vanilla, and the caller decides about the sender.
pub fn receive(g: &Game, from: i32, message: &[u8]) -> Result<(), String> {
    if message.is_empty() {
        return Err("an empty message".into());
    }
    *g.net.reader.borrow_mut() = Stream::foreign(message.to_vec());
    let buffer = g.net_message.buffer.get().at(from as usize).get();
    let mut kind = 0;
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| message_buffer::get_data(g, &buffer, 0, message.len() as i32, &mut kind)));
    r.map_err(|e| match e.downcast::<Exception>() {
        Ok(e) => format!("message {}: {}", message[0], e.0),
        // A gap in the port is no exception of the game.
        Err(e) if e.is::<NotPorted>() => std::panic::resume_unwind(e),
        Err(_) => format!("message {}: broken", message[0]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves() {
        for (v, bits) in [(0.0, 0), (1.0, 0x3c00), (-2.0, 0xc000), (65504.0, 0x7bff), (0.1, 0x2e66), (1e9, 0x7c00), (5.960_464_5e-8, 1)] {
            assert_eq!(half(v), bits, "{v}");
        }
        for bits in (0..0x7c00).chain(0x8000..0xfc00) {
            assert_eq!(half(whole(bits)), bits);
        }
    }

    #[test]
    fn a_number_that_never_ends_is_refused() {
        let read = |v: f32| std::panic::catch_unwind(|| Stream::foreign(v.to_le_bytes().to_vec()).read_single()).is_ok();
        assert!(read(134_400.5) && read(-16_000_000.0) && read(f32::NAN));
        assert!(!read(1e30) && !read(f32::INFINITY) && !read(-16_777_216.0));
    }

    #[test]
    fn a_packet_knows_its_length() {
        let p = packet(7);
        p.write_u8(9);
        assert_eq!(&*finished(&p), &[6, 0, 82, 7, 0, 9]);
    }
}
