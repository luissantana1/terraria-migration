//! The first words on a TCP connection (plan 76, rule 8): is it this game, the same version, does the other side know the password. What the two can do
//! besides are abilities by name; one that is not known is passed over, so a later version needs no other beginning.
//!
//! ```text
//! player: magic, protocol, game version, a random number, abilities
//! server: magic, protocol, 0, whether it wants a password, a random number, abilities      or  magic, protocol, 1, why not
//! player: HMAC(password, both numbers), or zeros
//! server: 0                                                                                 or  1, why not
//! ```
//! Every part has its length in front (u32). The password itself never travels.

use crate::sha::{hmac, same};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub const PROTOCOL: u16 = 1;
const MAGIC: &[u8; 4] = b"TRSN";
/// All of it must be over by then.
const LONGEST: Duration = Duration::from_secs(10);
/// The most bytes one part may have: to a server anybody may speak, a player has chosen the server.
const MOST_FROM_PLAYER: u32 = 64 << 10;
const MOST_FROM_SERVER: u32 = 4 << 20;

/// What a side can do besides, by name.
pub type Abilities = BTreeMap<String, Vec<u8>>;

/// Why it came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Nobody there, or the line broke.
    Unreachable(String),
    /// It answers, but it is something else.
    NotThisGame,
    /// Our own way of talking differs.
    Protocol(u16),
    /// The other side has another version of the game.
    Version(String),
    PasswordNeeded,
    WrongPassword,
    /// The server's own words.
    Other(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Refusal::Unreachable(e) => write!(f, "no connection: {e}"),
            Refusal::NotThisGame => write!(f, "not a server of this game"),
            Refusal::Protocol(p) => write!(f, "the other side speaks protocol {p}, this one {PROTOCOL}"),
            Refusal::Version(v) => write!(f, "the other side has version {v}"),
            Refusal::PasswordNeeded => write!(f, "a password is needed"),
            Refusal::WrongPassword => write!(f, "wrong password"),
            Refusal::Other(t) => write!(f, "{t}"),
        }
    }
}

impl From<std::io::Error> for Refusal {
    fn from(e: std::io::Error) -> Refusal {
        Refusal::Unreachable(e.to_string())
    }
}

/// Who speaks: the game's version, the password (empty: none) and the abilities.
#[derive(Clone, Default)]
pub struct Me {
    pub version: String,
    pub password: String,
    pub abilities: Abilities,
}

/// The player's part, on a fresh connection. The server's abilities.
pub fn knock(s: &mut TcpStream, me: &Me) -> Result<Abilities, Refusal> {
    let until = Instant::now() + LONGEST;
    let mine = random();
    let mut w = begin();
    text(&mut w, &me.version);
    w.extend(mine);
    put(&mut w, &me.abilities);
    send(s, &w)?;
    let b = part(s, MOST_FROM_SERVER, until)?;
    let mut r = Reader(&b);
    if r.take(4)? != MAGIC {
        return Err(Refusal::NotThisGame);
    }
    let protocol = r.u16()?;
    if r.u8()? != 0 {
        return Err(r.refusal(protocol));
    }
    let wanted = r.u8()? != 0;
    let theirs = r.take(32)?.to_vec();
    let abilities = r.abilities()?;
    if wanted && me.password.is_empty() {
        return Err(Refusal::PasswordNeeded);
    }
    send(s, &if wanted { proof(&me.password, &mine, &theirs) } else { [0; 32] })?;
    let b = part(s, MOST_FROM_PLAYER, until)?;
    let mut r = Reader(&b);
    if r.u8()? == 0 { Ok(abilities) } else { Err(r.refusal(protocol)) }
}

/// The server's part. An error has already been told to the other side.
pub fn answer(s: &mut TcpStream, me: &Me) -> Result<Abilities, Refusal> {
    let until = Instant::now() + LONGEST;
    let b = part(s, MOST_FROM_PLAYER, until)?;
    let mut r = Reader(&b);
    // Who is not of this game learns nothing.
    if r.take(4)? != MAGIC {
        return Err(Refusal::NotThisGame);
    }
    let protocol = r.u16()?;
    if protocol != PROTOCOL {
        return refuse(s, begin(), 0, "", Refusal::Protocol(protocol));
    }
    let version = r.text()?;
    if version != me.version {
        return refuse(s, begin(), 1, &me.version, Refusal::Version(version));
    }
    let theirs = r.take(32)?.to_vec();
    let abilities = r.abilities()?;
    let mine = random();
    let mut w = begin();
    w.extend([0, !me.password.is_empty() as u8]);
    w.extend(mine);
    put(&mut w, &me.abilities);
    send(s, &w)?;
    let b = part(s, MOST_FROM_PLAYER, until)?;
    let told: [u8; 32] = b[..].try_into().map_err(|_| broken())?;
    if !me.password.is_empty() && !same(&told, &proof(&me.password, &theirs, &mine)) {
        // Trying words one after the other takes its time.
        std::thread::sleep(Duration::from_secs(1));
        return refuse(s, vec![], 2, "", Refusal::WrongPassword);
    }
    send(s, &[0])?;
    Ok(abilities)
}

fn proof(password: &str, player: &[u8], server: &[u8]) -> [u8; 32] {
    hmac(password.as_bytes(), &[b"trs join", player, server].concat())
}
fn refuse(s: &mut TcpStream, mut w: Vec<u8>, kind: u8, word: &str, why: Refusal) -> Result<Abilities, Refusal> {
    w.extend([1, kind]);
    text(&mut w, word);
    let _ = send(s, &w);
    Err(why)
}

/// Numbers nobody can know before: the system's, or what the standard library seeds its tables with.
fn random() -> [u8; 32] {
    let mut b = [0; 32];
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, length: u32, flags: u32) -> i32;
        }
        // SAFETY: the buffer is `b`; flag 2 asks for the system's own generator.
        if unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, 2) } == 0 {
            return b;
        }
    }
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        use std::hash::{BuildHasher, Hasher};
        b.chunks_exact_mut(8).for_each(|c| c.copy_from_slice(&std::collections::hash_map::RandomState::new().build_hasher().finish().to_le_bytes()));
    }
    b
}

fn broken() -> Refusal {
    Refusal::Unreachable("broken data".into())
}
fn begin() -> Vec<u8> {
    [&MAGIC[..], &PROTOCOL.to_le_bytes()].concat()
}
fn text(w: &mut Vec<u8>, t: &str) {
    w.extend((t.len() as u16).to_le_bytes());
    w.extend(t.as_bytes());
}
fn put(w: &mut Vec<u8>, a: &Abilities) {
    w.extend((a.len() as u16).to_le_bytes());
    for (name, data) in a {
        text(w, name);
        w.extend((data.len() as u32).to_le_bytes());
        w.extend(data);
    }
}
fn send(s: &mut TcpStream, b: &[u8]) -> std::io::Result<()> {
    s.set_write_timeout(Some(LONGEST))?;
    s.write_all(&[&(b.len() as u32).to_le_bytes()[..], b].concat())
}
fn part(s: &mut TcpStream, most: u32, until: Instant) -> Result<Vec<u8>, Refusal> {
    let mut n = [0; 4];
    fill(s, &mut n, until)?;
    let n = u32::from_le_bytes(n);
    if n > most {
        return Err(Refusal::NotThisGame);
    }
    let mut b = vec![0; n as usize];
    fill(s, &mut b, until)?;
    Ok(b)
}
/// `read_exact` with an end, however slowly the bytes drip.
fn fill(s: &mut TcpStream, mut b: &mut [u8], until: Instant) -> Result<(), Refusal> {
    while !b.is_empty() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Refusal::Unreachable("no answer".into()));
        }
        s.set_read_timeout(Some(left))?;
        match s.read(b) {
            Ok(0) => return Err(Refusal::Unreachable("the other side ended it".into())),
            Ok(n) => b = &mut b[n..],
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Refusal> {
        let (a, b) = self.0.split_at_checked(n).ok_or_else(broken)?;
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, Refusal> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Refusal> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn text(&mut self) -> Result<String, Refusal> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| broken())
    }
    fn abilities(&mut self) -> Result<Abilities, Refusal> {
        (0..self.u16()?)
            .map(|_| {
                let name = self.text()?;
                let n = self.take(4)?;
                Ok((name, self.take(u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize)?.to_vec()))
            })
            .collect()
    }
    fn refusal(&mut self, protocol: u16) -> Refusal {
        match (self.u8(), self.text()) {
            (Ok(0), _) => Refusal::Protocol(protocol),
            (Ok(1), Ok(v)) => Refusal::Version(v),
            (Ok(2), _) => Refusal::WrongPassword,
            (Ok(_), Ok(t)) => Refusal::Other(t),
            _ => broken(),
        }
    }
}
