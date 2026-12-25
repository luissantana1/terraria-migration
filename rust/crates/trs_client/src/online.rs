//! A game with others (plan 76, 13-5): the host joins a server in place of opening a world (`trs_host -join`), "Host & Play" starts `trs_server` beside
//! it, and the player of this window is number 0 for the window, whatever the server has made them.

use crate::host_link::SnapshotFrame;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use terraria_rs::sim::snapshot::{SNAP_NPC, SNAP_PLAYER, SNAP_PROJECTILE};

/// The status frame (kind 0x96, trs_game/src/link.rs): its stage and a text.
pub const STATUS_KIND: u8 = 0x96;
const JOINING: u8 = 0;
const PASSWORD: u8 = 1;
const JOINED: u8 = 2;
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
            JOINED => return Ok(true),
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
        let child = Command::new(&program)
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
    s.players.iter_mut().for_each(|p| p.index = other(p.index));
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
    fn a_status_says_how_joining_goes() {
        let o = Online::default();
        let frame = |stage: u8, t: &str| [&[STATUS_KIND, stage, 0, 0], t.as_bytes()].concat();
        assert_eq!(o.heard(&frame(JOINING, "Found server")), Ok(false));
        assert_eq!(o.take_status().as_deref(), Some("Found server"));
        assert_eq!((o.heard(&frame(JOINING, "")), o.take_status()), (Ok(false), None));
        assert_eq!(o.heard(&frame(JOINED, "")), Ok(true));
        assert!(o.heard(&frame(PASSWORD, "")).is_err());
        assert_eq!(o.take_end(), Some(JoinEnd::Password));
        assert!(o.heard(&frame(3, "Kicked")).is_err());
        assert_eq!(o.take_end(), Some(JoinEnd::Because("Kicked".into())));
        assert!(o.heard(&[0x80, 0, 0, 0]).is_err());
    }
}
