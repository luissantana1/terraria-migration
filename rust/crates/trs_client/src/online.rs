//! A game with others (plan 76, 13-5): the host joins a server in place of opening a world (`trs_host -join`), "Host & Play" starts `trs_server` beside
//! it, and the player of this window is number 0 for the window, whatever the server has made them.

use crate::host_link::SnapshotFrame;
use crate::hud_inputs::HudScreen;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC, SNAP_PLAYER, SNAP_PROJECTILE};
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::{MpPlayer, NamesWorld, Screen};
use trs_ui::layer_driver::ui_matrix;
use trs_ui::menu_modes_h::RecentServer;
use trs_ui::textdraw::{FontId, TextFonts, TextInput};
use trs_world::wld::WorldInfo;

/// The status frame (kind 0x96, trs_game/src/link.rs): its stage and a text.
pub const STATUS_KIND: u8 = 0x96;
const JOINING: u8 = 0;
const PASSWORD: u8 = 1;
const JOINED: u8 = 2;
/// Kind 0x97: what the players say over their heads, the pings of others, and what crosses the sky.
pub const OTHERS_KIND: u8 = 0x97;
/// In front of the reason when a status frame ends a game that runs (the tick's error).
pub const ENDED: &str = "ended: ";

const SAVE_TIMEOUT: Duration = Duration::from_secs(60);
/// `Netplay.ListenPort` of Host & Play.
const PORT: u16 = 7777;

/// What the menu wants of the network.
#[derive(Clone, Debug, PartialEq)]
pub enum NetOrder {
    /// `Netplay.StartTcpClient`; the address with its port.
    Join { address: String, password: String },
    /// `HostAndPlay`: the picked world.
    Host { world: String, password: String },
    /// `Netplay.Disconnect`.
    Cancel,
}

pub fn address(ip: &str, port: i32) -> String {
    let ip = ip.trim();
    if ip.contains(':') && !ip.starts_with('[') { format!("[{ip}]:{port}") } else { format!("{ip}:{port}") }
}

/// Why joining came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum JoinEnd {
    Password,
    Because(String),
}

/// One stay on a server, from the order until the window is back in the menu. The thread that joins and the frames share it.
#[derive(Default)]
pub struct Online {
    pub canceled: AtomicBool,
    pub status: Mutex<Option<String>>,
    pub end: Mutex<Option<JoinEnd>>,
    server: Mutex<Option<LocalServer>>,
    /// The world that was joined, and the address with its port.
    pub world: Mutex<Option<WorldInfo>>,
    pub address: Mutex<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Online {
    pub fn host(&self, server: LocalServer) {
        *lock(&self.server) = Some(server);
    }
    /// Closes the own server, which saves the world; returns when it is written.
    pub fn close(&self) {
        let server = lock(&self.server).take();
        drop(server);
    }
    pub fn take_status(&self) -> Option<String> {
        lock(&self.status).take()
    }
    pub fn take_end(&self) -> Option<JoinEnd> {
        lock(&self.end).take()
    }
    /// A status frame while the host joins. `Ok(true)`: the world is there.
    pub fn heard(&self, frame: &[u8]) -> Result<bool, String> {
        if self.canceled.load(SeqCst) {
            return Err("canceled".into());
        }
        if lock(&self.server).as_mut().is_some_and(|s| s.exited()) {
            *lock(&self.end) = Some(JoinEnd::Because("Failed to start server".into()));
            return Err("the server has ended".into());
        }
        let (stage, text) = status(frame)?;
        match stage {
            JOINING if text.is_empty() => {}
            JOINING => *lock(&self.status) = Some(text),
            JOINED => {
                *lock(&self.world) = joined(&text);
                return Ok(true);
            }
            PASSWORD => {
                *lock(&self.end) = Some(JoinEnd::Password);
                return Err("the server wants a password".into());
            }
            _ => {
                *lock(&self.end) = Some(JoinEnd::Because(text.clone()));
                return Err(text);
            }
        }
        Ok(false)
    }
}

/// The text of `JOINED`: the world's number, unique id, generator and name.
fn joined(text: &str) -> Option<WorldInfo> {
    let mut words = text.splitn(4, ' ');
    let world_id = words.next()?.parse().ok()?;
    let id = words.next().filter(|id| id.len() == 32 && id.is_ascii())?;
    let mut unique_id = [0; 16];
    for (i, b) in unique_id.iter_mut().enumerate() {
        *b = u8::from_str_radix(&id[2 * i..2 * i + 2], 16).ok()?;
    }
    let generator_version = words.next()?.parse().ok()?;
    Some(WorldInfo { world_id, unique_id, generator_version, name: words.next()?.into(), ..WorldInfo::default() })
}

/// `Main.maxMP`.
const RECENT: usize = 10;

/// `Main.OpenRecent` (`servers.dat`): the servers of late, the last one first.
pub fn recent(file: &Path) -> Vec<RecentServer> {
    fn number(b: &mut &[u8]) -> Option<i32> {
        let (n, rest) = b.split_first_chunk::<4>()?;
        *b = rest;
        Some(i32::from_le_bytes(*n))
    }
    fn word(b: &mut &[u8]) -> Option<String> {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let (first, rest) = b.split_first()?;
            *b = rest;
            n |= (*first as usize & 127) << shift;
            shift += 7;
            if *first < 128 || shift > 28 {
                break;
            }
        }
        let (text, rest) = b.split_at_checked(n)?;
        *b = rest;
        Some(String::from_utf8_lossy(text).into_owned())
    }
    let bytes = std::fs::read(file).unwrap_or_default();
    let mut b = &bytes[..];
    if number(&mut b).is_none() {
        return vec![];
    }
    (0..RECENT).map_while(|_| Some(RecentServer { name: word(&mut b)?, ip: word(&mut b)?, port: number(&mut b)? })).filter(|r| !r.name.is_empty()).collect()
}

/// `Netplay.AddCurrentServerToRecentList` and `Main.SaveRecent`.
pub fn add_recent(list: &mut Vec<RecentServer>, new: RecentServer, file: &Path) {
    list.retain(|r| r.port != new.port || r.ip.to_lowercase() != new.ip.to_lowercase());
    list.insert(0, new);
    list.truncate(RECENT);
    let mut b = 326i32.to_le_bytes().to_vec();
    let mut word = |b: &mut Vec<u8>, t: &str| {
        let mut n = t.len();
        while n > 127 {
            b.push(n as u8 | 128);
            n >>= 7;
        }
        b.push(n as u8);
        b.extend(t.as_bytes());
    };
    let none = RecentServer::default();
    for i in 0..RECENT {
        let r = list.get(i).unwrap_or(&none);
        word(&mut b, &r.name);
        word(&mut b, &r.ip);
        b.extend(r.port.to_le_bytes());
    }
    if let Err(e) = trs_saveguard::write(file, b) {
        eprintln!("[client] the list of servers was not saved: {e}");
    }
}

/// The address and the port of [`address`].
pub fn place(address: &str) -> (String, i32) {
    let (ip, port) = address.rsplit_once(':').unwrap_or((address, ""));
    (ip.trim_matches(['[', ']']).into(), port.parse().unwrap_or(PORT as i32))
}

/// What stands over a player's head (`Player.chatOverhead`).
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub player: u8,
    pub color: [u8; 3],
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Others {
    pub said: Vec<Said>,
    /// In tiles.
    pub pings: Vec<[f32; 2]>,
    pub sky: Vec<InSky>,
}

/// A bird, a balloon and the like (`NetAmbienceModule`): it comes by where this player is; the seed says how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InSky {
    pub player: u8,
    pub what: u8,
    pub seed: i32,
}

/// A frame of kind 0x97.
pub fn others(b: &[u8]) -> Result<Others, String> {
    let short = || "a frame of kind 0x97 that ends early".to_string();
    let [OTHERS_KIND, said, pings, sky, rest @ ..] = b else { return Err(short()) };
    let (mut o, mut rest) = (Others::default(), rest);
    for _ in 0..*said {
        let [player, r, g, b, low, high, more @ ..] = rest else { return Err(short()) };
        let (text, more) = more.split_at_checked(u16::from_le_bytes([*low, *high]) as usize).ok_or_else(short)?;
        o.said.push(Said { player: *player, color: [*r, *g, *b], text: String::from_utf8_lossy(text).into_owned() });
        rest = more;
    }
    let (pings, birds) = rest.split_at_checked(*pings as usize * 8).ok_or_else(short)?;
    if birds.len() != *sky as usize * 6 {
        return Err(short());
    }
    o.sky = birds.chunks_exact(6).map(|b| InSky { player: b[0], what: b[1], seed: i32::from_le_bytes(b[2..6].try_into().unwrap()) }).collect();
    o.pings = pings.chunks_exact(8).map(|p| [0, 4].map(|i| f32::from_le_bytes(p[i..i + 4].try_into().unwrap()))).collect();
    Ok(o)
}

/// The client action (kind 0x93) that turns PvP on or off, joins a team, or pings a tile of the map.
pub fn hostile_action() -> Vec<u8> {
    action(3, 0, [0.0; 2])
}
pub fn team_action(team: i32) -> Vec<u8> {
    action(4, team as u8, [0.0; 2])
}
pub fn ping_action(at: [f32; 2]) -> Vec<u8> {
    action(5, 0, at)
}
fn action(what: u8, n: u8, at: [f32; 2]) -> Vec<u8> {
    let mut b = vec![crate::town_client::ACTION_KIND, what, n, 0];
    at.iter().for_each(|v| b.extend(v.to_le_bytes()));
    b.resize(crate::town_client::ACTION_BYTES, 0);
    b
}

/// The players as the names and the bubbles read them, by slot; `emoting`: who has an emote over the head.
fn players(snap: &Snapshot, said: &[Said], emoting: &[u8]) -> Vec<MpPlayer> {
    let none = MpPlayer { active: false, dead: false, ghost: false, spectating: -1, team: 0, name: vec![], position: [0.0; 2], width: 20, height: 42, gfx_off_y: 0.0, net_offset: [0.0; 2], chat_time_left: 0, emote_time: 0, stat_life: 0, stat_life_max2: 0 };
    let mut all = vec![none; 255];
    for e in snap.entities.iter().filter(|e| e.kind == SNAP_PLAYER) {
        let (Some(p), Some(to)) = (terraria_rs::sim::snapshot::player_of(&snap.players, e.index), all.get_mut(e.index as usize)) else { continue };
        let (p, name) = (*p, p.name);
        let slot = e.index as u8;
        *to = MpPlayer {
            active: true,
            dead: p.dead != 0,
            ghost: p.ghost != 0,
            spectating: p.spectating,
            team: p.team.clamp(0, 5),
            name: name[..(p.name_len as usize).min(name.len())].to_vec(),
            position: [e.x, e.y],
            width: e.width,
            height: e.height,
            gfx_off_y: p.gfx_off_y,
            // The host has put the player there already.
            net_offset: [0.0; 2],
            chat_time_left: said.iter().any(|s| s.player == slot) as i32,
            emote_time: emoting.contains(&slot) as i32,
            stat_life: p.stat_life,
            stat_life_max2: p.stat_life_max,
        };
    }
    all
}

/// The layer "Vanilla: MP Player Names". What comes back are the heads to draw over the names of those out of view: who, and where; the batch is open for them.
#[allow(clippy::too_many_arguments)]
pub fn draw_names(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, snap: &Snapshot, said: &[Said], emoting: &[u8], screen: &HudScreen, grav_dir: f32, plate_distance: i32, distance: &dyn Fn(i32) -> String) -> Result<Vec<trs_ui::inworld::HeadPlace>, UiError> {
    let s = Screen { width: screen.width, height: screen.height, position: screen.camera, mouse: screen.mouse, grav_dir };
    let w = NamesWorld {
        net_mode: 1,
        zoom: screen.zoom,
        plate_distance,
        mouse_text_color: input.pulse,
        team_colors: crate::map_heads::TEAM_COLOURS.map(|c| [c[0], c[1], c[2]]),
        my: 0,
        ui_scale: screen.ui_scale,
        screen_size: [screen.width as f32, screen.height as f32],
    };
    trs_ui::inworld::mp_player_names(batch, assets, fonts, input, &s, &players(snap, said, emoting), &w, distance)
}

/// `DrawAnimationScryingOrb`: the picture of the orb turns, stops, or shows its middle.
#[derive(Default)]
pub struct Orb {
    count: u32,
    frame: i32,
    until_next: i32,
    turning: bool,
    middle: bool,
    back: bool,
    random: Option<trs_world::rng::UnifiedRandom>,
}
impl Orb {
    const TICKS: u32 = 7;
    const FRAMES: i32 = 9;
    pub fn tick(&mut self) {
        self.count += 1;
        if self.count < Self::TICKS {
            return;
        }
        self.count = 0;
        self.until_next -= 1;
        let r = self.random.get_or_insert_with(|| trs_world::rng::UnifiedRandom::new(5644));
        if self.until_next <= 0 {
            self.turning = !self.turning;
            if self.turning {
                self.until_next = r.next_range(3, 9);
                self.back ^= r.next_max(4) == 0;
            } else {
                self.middle = r.next_max(4) == 0;
                self.until_next = r.next_range(7, 10);
            }
        } else if self.turning {
            self.frame += if self.back { -1 } else { 1 };
            if self.frame >= Self::FRAMES {
                self.frame = 1;
            } else if self.frame <= 0 {
                self.frame = Self::FRAMES - 1;
            }
        }
    }
    /// Beside the head of somebody who watches through theirs (`PlayerOffScreenCache.DrawPlayerHead`).
    pub fn draw(&self, batch: &mut UiBatch, assets: &Assets, head: [f32; 2]) -> Result<(), UiError> {
        let t = assets.get("Images/Item_5644");
        if t.size[0] == 0 {
            return Ok(());
        }
        let high = t.size[1] as i32 / Self::FRAMES;
        let row = if self.middle && !self.turning { 0 } else { self.frame };
        let part = [0, high * row, t.size[0] as i32, high - 2];
        batch.draw_at(t.id, t.size, Some(part), [head[0] - 26.0, head[1] + 4.0], [255; 4], 0.0, [part[2] as f32 / 2.0, part[3] as f32 / 2.0], [1.0, 1.0], 0, 0.0)
    }
}

/// `Main.DrawPlayerChatBubbles`.
pub fn draw_bubbles(batch: &mut UiBatch, fonts: &TextFonts, input: &TextInput, snap: &Snapshot, said: &[Said], screen: &HudScreen, grav_dir: f32) -> Result<(), UiError> {
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale)))?;
    let all = players(snap, said, &[]);
    for t in said {
        let Some(p) = all.get(t.player as usize).filter(|p| p.active) else { continue };
        let text: Vec<u16> = t.text.encode_utf16().collect();
        let Ok(size) = trs_ui::chat::string_size_of_text(fonts.font(FontId::MouseText), &text, [1.0, 1.0], -1.0, false) else { continue };
        let foot = if grav_dir == 1.0 { 0.0 } else { p.height as f32 };
        let z = screen.zoom / screen.ui_scale;
        let at = [(p.position[0] + (p.width / 2) as f32 - screen.camera[0]) * z, (p.position[1] + foot + p.gfx_off_y - screen.camera[1]) * z - 2.0];
        let at = [(at[0] - size[0] / 2.0).floor(), (at[1] - size[1]).floor()];
        let color = [t.color[0], t.color[1], t.color[2], 255];
        let _ = trs_ui::textdraw::draw_with_shadow(batch, fonts, FontId::MouseText, &text, at, color, 0.0, [0.0; 2], [1.0; 2], -1.0, 2.0, input)?;
    }
    batch.end()
}

/// A status frame's stage and text.
pub fn status(b: &[u8]) -> Result<(u8, String), String> {
    match b {
        [STATUS_KIND, stage, 0, 0, text @ ..] => Ok((*stage, String::from_utf8_lossy(text).into_owned())),
        _ => Err(format!("a frame of kind {:#x} while joining", b.first().copied().unwrap_or(0))),
    }
}

/// The server of Host & Play. It ends when its input closes, so also when this program breaks down.
pub struct LocalServer(Child);

impl LocalServer {
    /// `host`: the host's program, the server's lies beside it (`TRS_SERVER_BIN` names another, `TRS_SERVER_PORT` another port).
    pub fn start(host: &str, world: &str, password: &str, saves: &str) -> Result<(LocalServer, String), String> {
        crate::host_link::guard_scratch(world)?;
        let program = std::env::var_os("TRS_SERVER_BIN").map_or_else(|| std::path::Path::new(host).with_file_name("trs_server"), Into::into);
        let port = std::env::var("TRS_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
        let child = crate::host_link::quiet(&program)
            .args(["-world", world, "-port", &port.to_string(), "-players", "255", "-savedirectory", saves, "-autoshutdown"])
            .env("TRS_JOIN_PASSWORD", password)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("starting {}: {e}", program.display()))?;
        Ok((LocalServer(child), address("127.0.0.1", port as i32)))
    }
    fn exited(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let until = Instant::now() + SAVE_TIMEOUT;
        while !self.exited() {
            if Instant::now() > until {
                eprintln!("[client] the server did not end within {SAVE_TIMEOUT:?}: stopped");
                let _ = self.0.kill();
                let _ = self.0.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The window's own player is number 0 everywhere in it; the server may have given another number. The two change places in the frame. And others
/// glide to where news put them: an NPC is drawn beside its place (`NPC.netOffset`, `Main.DrawNPCs`); the host has done it for players.
pub fn seat(f: &mut SnapshotFrame) {
    let Some(c) = &mut f.creative else { return };
    let me = std::mem::take(&mut c.local_player);
    let s = &mut f.snapshot;
    for e in s.entities.iter_mut().filter(|e| e.kind == SNAP_NPC) {
        let o = e.net_offset;
        e.net_offset = [0.0; 2];
        e.x += o[0];
        e.y += o[1];
    }
    if me == 0 {
        return;
    }
    let other = |i: i32| if i == me as i32 { 0 } else if i == 0 { me as i32 } else { i };
    let slot = |i: u8| other(i as i32) as u8;
    for e in &mut s.entities {
        match e.kind {
            SNAP_PLAYER => e.index = other(e.index),
            SNAP_PROJECTILE => e.owner = other(e.owner as i32) as i16,
            _ => {}
        }
    }
    let players = s.entities.iter().take_while(|e| e.kind == SNAP_PLAYER).count();
    s.entities[..players].sort_by_key(|e| e.index);
    s.players.iter_mut().for_each(|p| {
        p.index = other(p.index);
        p.spectating = other(p.spectating);
    });
    if let Some(o) = &mut f.others {
        o.said.iter_mut().for_each(|t| t.player = slot(t.player));
        o.sky.iter_mut().for_each(|t| t.player = slot(t.player));
    }
    s.players.sort_by_key(|p| p.index);
    for owner in [&mut s.item_owner, &mut s.container.owner, &mut s.stations.owner, &mut s.ui.local_slot] {
        *owner = slot(*owner);
    }
    if s.ui.players.len() > me as usize {
        s.ui.players.swap(0, me as usize);
    }
    if s.ui.map_players.len() > me as usize {
        s.ui.map_players.swap(0, me as usize);
    }
    if let Some(p) = &mut f.progress {
        p.bubbles.iter_mut().for_each(|b| b.player = slot(b.player));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_its_port() {
        assert_eq!(address(" 10.0.0.2 ", 7777), "10.0.0.2:7777");
        assert_eq!(address("::1", 5), "[::1]:5");
    }

    #[test]
    fn the_last_server_is_the_first_of_the_list() {
        let file = std::env::temp_dir().join(format!("trs-servers-{}.dat", std::process::id()));
        let r = |name: &str, ip: &str, port| RecentServer { name: name.into(), ip: ip.into(), port };
        let mut list = recent(&file);
        assert!(list.is_empty());
        add_recent(&mut list, r("A", "Home.net", 7777), &file);
        add_recent(&mut list, r(&"B".repeat(200), "::1", 7778), &file);
        add_recent(&mut list, r("A2", "home.NET", 7777), &file);
        assert_eq!(list, [r("A2", "home.NET", 7777), r(&"B".repeat(200), "::1", 7778)]);
        assert_eq!(recent(&file), list);
        (0..20).for_each(|i| add_recent(&mut list, r("C", "c", i), &file));
        assert_eq!((list.len(), recent(&file)), (10, list.clone()));
        let _ = std::fs::remove_file(&file);
        assert_eq!((place("[::1]:5"), place("10.0.0.2:7777")), (("::1".into(), 5), ("10.0.0.2".into(), 7777)));
    }

    #[test]
    fn what_others_say_and_ping_is_read_whole_or_not_at_all() {
        let mut b = vec![OTHERS_KIND, 1, 1, 1, 3, 10, 20, 30, 2, 0, b'h', b'i'];
        b.extend([1.5f32, 2.0].iter().flat_map(|v| v.to_le_bytes()));
        b.extend([2, 8, 0xfe, 0xff, 0xff, 0xff]);
        let sky = vec![InSky { player: 2, what: 8, seed: -2 }];
        assert_eq!(others(&b), Ok(Others { sky, said: vec![Said { player: 3, color: [10, 20, 30], text: "hi".into() }], pings: vec![[1.5, 2.0]] }));
        (0..b.len()).for_each(|n| assert!(others(&b[..n]).is_err()));
    }

    #[test]
    fn a_status_says_how_joining_goes() {
        let o = Online::default();
        let frame = |stage: u8, t: &str| [&[STATUS_KIND, stage, 0, 0], t.as_bytes()].concat();
        assert_eq!(o.heard(&frame(JOINING, "Found server")), Ok(false));
        assert_eq!(o.take_status().as_deref(), Some("Found server"));
        assert_eq!((o.heard(&frame(JOINING, "")), o.take_status()), (Ok(false), None));
        assert_eq!(o.heard(&frame(JOINED, "77 000102030405060708090a0b0c0d0e0f 1000 The  Old World")), Ok(true));
        let w = o.world.lock().unwrap().take().unwrap();
        assert_eq!((w.world_id, w.unique_id[15], w.generator_version, w.name.as_str()), (77, 15, 1000, "The  Old World"));
        assert!(o.heard(&frame(PASSWORD, "")).is_err());
        assert_eq!(o.take_end(), Some(JoinEnd::Password));
        assert!(o.heard(&frame(3, "Kicked")).is_err());
        assert_eq!(o.take_end(), Some(JoinEnd::Because("Kicked".into())));
        assert!(o.heard(&[0x80, 0, 0, 0]).is_err());
    }
}
