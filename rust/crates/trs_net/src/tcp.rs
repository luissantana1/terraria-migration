//! A connection over TCP (plan 76, 13-4): two threads for each, one reads and one writes, so neither a slow line nor a long tick holds up the other
//! side. On the line are the game's messages as they are, their length (u16) in front; a length of 0 means one of ours, which one is the next byte.
//! If both sides can (the ability [`SQUEEZE`]), all of that is one deflate stream in each direction, flushed after every write.

use crate::hello::{answer, knock, Abilities, Me, Refusal};
use crate::{Connection, Message};
use std::collections::{HashMap, VecDeque};
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress};
use std::io::{BufReader, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The ability to read a deflate stream.
const SQUEEZE: &str = "deflate";
/// Half the bytes for some microseconds a tick; higher levels gain little (plan 76, 13-8).
const LEVEL: u32 = 3;

const PING: u8 = 0;
const END: u8 = 1;
/// After so long without anything else to say: "I am still here". The threads say it, so a long tick or a covered window ends nothing.
const PING_EVERY: Duration = Duration::from_secs(2);
const SILENCE: Duration = Duration::from_secs(30);
/// From this much waiting on, a newer state makes the older one of the same thing go away.
const BACKLOG: usize = 64 << 10;
/// Who has this much waiting does not keep up.
const MOST_QUEUED: usize = 16 << 20;
/// What has arrived and waits for the game; then the line is left alone until there is room.
const MOST_WAITING: usize = 4 << 20;
/// Written at once.
const BATCH: usize = 64 << 10;
/// What a player may send in a second, in messages and bytes; for a moment (joining) four times that.
const MOST_A_SECOND: (f64, f64) = (3000.0, (2 << 20) as f64);
/// So many may knock at the same time, together and from one address.
const MOST_KNOCKING: (usize, usize) = (64, 8);

/// Which thing a message tells the state of, if a newer one about the same thing makes it worthless.
pub type SlotOf = fn(&Message) -> Option<u64>;

#[derive(Default)]
struct Out {
    queue: VecDeque<Option<Message>>,
    /// The number of the message at the front, counted from the beginning.
    first: u64,
    newest: HashMap<u64, u64>,
    bytes: usize,
    closing: bool,
}

impl Out {
    fn push(&mut self, m: &Message, slot: Option<u64>) {
        let number = self.first + self.queue.len() as u64;
        let older = slot.and_then(|s| self.newest.insert(s, number));
        if let Some(o) = older.filter(|o| self.bytes > BACKLOG && *o >= self.first) {
            self.bytes -= self.queue[(o - self.first) as usize].take().map_or(0, |m| m.len());
        }
        self.bytes += m.len();
        self.queue.push_back(Some(m.clone()));
    }
    fn batch(&mut self) -> Vec<u8> {
        let mut b = vec![];
        while b.len() < BATCH {
            let Some(m) = self.queue.pop_front() else { break };
            self.first += 1;
            if let Some(m) = m {
                self.bytes -= m.len();
                b.extend_from_slice(&m);
            }
        }
        if self.queue.is_empty() {
            self.newest.clear();
        }
        b
    }
}

#[derive(Default)]
struct In {
    queue: VecDeque<Message>,
    bytes: usize,
    /// Nobody listens any more.
    deaf: bool,
}

/// What arrives, unsqueezed.
struct Inflow<'a> {
    from: Counted<'a>,
    z: Decompress,
    squeezed: Vec<u8>,
    at: usize,
}
impl Read for Inflow<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        if to.is_empty() {
            return Ok(0);
        }
        loop {
            // First what the stream still holds: waiting for more on the line could be waiting for ever.
            let (a, b) = (self.z.total_in(), self.z.total_out());
            self.z.decompress(&self.squeezed[self.at..], to, FlushDecompress::None).map_err(|e| std::io::Error::new(ErrorKind::InvalidData, e))?;
            self.at += (self.z.total_in() - a) as usize;
            let n = (self.z.total_out() - b) as usize;
            if n > 0 {
                return Ok(n);
            }
            if self.at < self.squeezed.len() {
                // Neither eaten nor given: the stream has ended, which ours never do.
                if self.z.total_in() == a {
                    return Err(std::io::Error::new(ErrorKind::InvalidData, "broken data"));
                }
                continue;
            }
            self.squeezed.resize(16 << 10, 0);
            self.at = 0;
            let n = self.from.read(&mut self.squeezed);
            self.squeezed.truncate(*n.as_ref().unwrap_or(&0));
            if n? == 0 {
                return Ok(0);
            }
        }
    }
}
struct Counted<'a>(&'a TcpStream, &'a AtomicU64);
impl Read for Counted<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(to)?;
        self.1.fetch_add(n as u64, SeqCst);
        Ok(n)
    }
}

/// Everything in, and all of it can be read at the other end.
fn squeeze(z: &mut Compress, b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len() / 2 + 64);
    let begin = z.total_in();
    loop {
        let eaten = (z.total_in() - begin) as usize;
        // Cannot fail: the stream is never finished.
        let _ = z.compress_vec(&b[eaten..], &mut out, FlushCompress::Sync);
        if (z.total_in() - begin) as usize == b.len() && out.len() < out.capacity() {
            return out;
        }
        out.reserve(b.len() / 2 + 64);
    }
}

struct Shared {
    stream: TcpStream,
    /// Bytes on the line, out and in.
    line: (AtomicU64, AtomicU64),
    out: Mutex<Out>,
    work: Condvar,
    inward: Mutex<In>,
    room: Condvar,
    ended: AtomicBool,
    why: Mutex<Option<String>>,
}

/// A thread that broke down must not take the others with it.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    /// It is over, now. The first reason counts.
    fn end(&self, why: &str) {
        lock(&self.why).get_or_insert_with(|| why.into());
        self.ended.store(true, SeqCst);
        let _ = self.stream.shutdown(Shutdown::Both);
        // With the locks, or a thread that is just going to sleep would miss it.
        drop(lock(&self.out));
        self.work.notify_all();
        drop(lock(&self.inward));
        self.room.notify_all();
    }

    fn write(&self, squeezes: bool) -> std::io::Result<()> {
        let mut z = squeezes.then(|| Compress::new(Compression::new(LEVEL), false));
        let mut put = |b: &[u8]| {
            let small = z.as_mut().map(|z| squeeze(z, b));
            let b = small.as_deref().unwrap_or(b);
            self.line.0.fetch_add(b.len() as u64, SeqCst);
            (&self.stream).write_all(b)
        };
        loop {
            let (batch, closing) = {
                let mut o = lock(&self.out);
                if o.queue.is_empty() && !o.closing && !self.ended.load(SeqCst) {
                    o = self.work.wait_timeout(o, PING_EVERY).unwrap_or_else(|e| e.into_inner()).0;
                }
                (o.batch(), o.closing && o.queue.is_empty())
            };
            if self.ended.load(SeqCst) {
                return Ok(());
            }
            put(if batch.is_empty() && !closing { &[0, 0, PING] } else { &batch })?;
            if closing {
                put(&[0, 0, END])?;
                self.stream.shutdown(Shutdown::Write)?;
                // The other side reads to the end and goes; who does not is left.
                let o = lock(&self.out);
                drop(self.work.wait_timeout_while(o, Duration::from_secs(2), |_| !self.ended.load(SeqCst)));
                self.end("closed");
                return Ok(());
            }
        }
    }

    fn read(&self, limited: bool, squeezed: bool) -> Result<(), String> {
        let line = Counted(&self.stream, &self.line.1);
        let mut from: BufReader<Box<dyn Read + '_>> = BufReader::new(if squeezed {
            Box::new(Inflow { from: line, z: Decompress::new(false), squeezed: vec![], at: 0 })
        } else {
            Box::new(line)
        });
        let (mut left, mut last) = ((MOST_A_SECOND.0 * 4.0, MOST_A_SECOND.1 * 4.0), Instant::now());
        let line = |e: std::io::Error| match e.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => "no answer".to_string(),
            ErrorKind::UnexpectedEof => "the line broke".to_string(),
            ErrorKind::InvalidData => "broken data".to_string(),
            _ => e.to_string(),
        };
        loop {
            let mut n = [0; 2];
            from.read_exact(&mut n).map_err(line)?;
            let len = u16::from_le_bytes(n) as usize;
            if limited {
                let now = Instant::now();
                let t = (now - last).as_secs_f64();
                last = now;
                left.0 = (left.0 + t * MOST_A_SECOND.0).min(MOST_A_SECOND.0 * 4.0) - 1.0;
                left.1 = (left.1 + t * MOST_A_SECOND.1).min(MOST_A_SECOND.1 * 4.0) - len as f64;
                if left.0 < 0.0 || left.1 < 0.0 {
                    return Err("too many messages".into());
                }
            }
            if len == 0 {
                let mut kind = [0; 1];
                from.read_exact(&mut kind).map_err(line)?;
                match kind[0] {
                    PING => continue,
                    END => return Err("the other side ended it".into()),
                    _ => return Err("broken data".into()),
                }
            }
            if len < 3 {
                return Err("broken data".into());
            }
            let mut m = vec![0; len];
            m[..2].copy_from_slice(&n);
            from.read_exact(&mut m[2..]).map_err(line)?;
            let mut i = lock(&self.inward);
            while i.bytes > MOST_WAITING && !i.deaf && !self.ended.load(SeqCst) {
                i = self.room.wait(i).unwrap_or_else(|e| e.into_inner());
            }
            if !i.deaf {
                i.bytes += len;
                i.queue.push_back(m.into());
            }
        }
    }
}

pub struct Tcp {
    shared: Arc<Shared>,
    slot_of: SlotOf,
    local: bool,
    from: Option<SocketAddr>,
}

impl Tcp {
    /// A connection whose first words are over.
    fn start(stream: TcpStream, slot_of: SlotOf, limited: bool, theirs: &Abilities) -> std::io::Result<Tcp> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(SILENCE))?;
        stream.set_write_timeout(Some(SILENCE))?;
        let from = stream.peer_addr()?;
        let from = SocketAddr::new(from.ip().to_canonical(), from.port());
        let local = from.ip().is_loopback();
        let shared = Arc::new(Shared { stream, line: Default::default(), out: Default::default(), work: Condvar::new(), inward: Default::default(), room: Condvar::new(), ended: AtomicBool::new(false), why: Mutex::new(None) });
        let (r, w) = (shared.clone(), shared.clone());
        // Both always say what they can, so either both do it or neither.
        let squeezes = theirs.contains_key(SQUEEZE);
        std::thread::Builder::new().name("net read".into()).spawn(move || {
            let e = r.read(limited, squeezes).err().unwrap_or_default();
            r.end(&e);
        })?;
        std::thread::Builder::new().name("net write".into()).spawn(move || {
            if let Err(e) = w.write(squeezes) {
                w.end(&format!("sending: {e}"));
            }
        })?;
        Ok(Tcp { shared, slot_of, local, from: Some(from) })
    }
    /// For tests: a hand on the plug.
    pub fn cutter(&self) -> impl Fn() + use<> {
        let s = self.shared.clone();
        move || s.end("cut")
    }
}

impl Connection for Tcp {
    fn on_line(&self) -> (u64, u64) {
        (self.shared.line.0.load(SeqCst), self.shared.line.1.load(SeqCst))
    }
    fn send(&mut self, m: &Message) {
        self.send_all(std::slice::from_ref(m));
    }
    fn send_all(&mut self, all: &[Message]) {
        let mut o = lock(&self.shared.out);
        if o.closing || self.shared.ended.load(SeqCst) {
            return;
        }
        all.iter().for_each(|m| o.push(m, (self.slot_of)(m)));
        let much = o.bytes > MOST_QUEUED;
        drop(o);
        if much {
            return self.shared.end("the line is too slow");
        }
        self.shared.work.notify_all();
    }
    fn receive(&mut self) -> Option<Message> {
        let mut i = lock(&self.shared.inward);
        let m = i.queue.pop_front()?;
        i.bytes -= m.len();
        self.shared.room.notify_all();
        Some(m)
    }
    fn is_open(&self) -> bool {
        // In this order: what came last is in the queue before the end is told.
        let ended = self.shared.ended.load(SeqCst);
        let i = lock(&self.shared.inward);
        !i.deaf && (!ended || !i.queue.is_empty())
    }
    fn close(&mut self) {
        let mut i = lock(&self.shared.inward);
        i.deaf = true;
        i.queue.clear();
        i.bytes = 0;
        drop(i);
        self.shared.room.notify_all();
        lock(&self.shared.out).closing = true;
        self.shared.work.notify_all();
    }
    fn is_local(&self) -> bool {
        self.local
    }
    fn is_guarded(&self) -> bool {
        true
    }
    fn address(&self) -> Option<SocketAddr> {
        self.from
    }
    fn why(&self) -> Option<String> {
        lock(&self.shared.why).clone()
    }
}

impl Drop for Tcp {
    fn drop(&mut self) {
        self.close();
    }
}

/// Somebody who has come in.
pub struct Arrived {
    pub wire: Tcp,
    pub from: SocketAddr,
    pub abilities: Abilities,
}

/// Where the server listens.
pub struct Door {
    pub address: SocketAddr,
    me: Arc<Mutex<Me>>,
    arrived: Receiver<Result<Arrived, String>>,
    shut: Arc<AtomicBool>,
}

impl Door {
    pub fn open(address: impl ToSocketAddrs, mut me: Me, slot_of: SlotOf) -> std::io::Result<Door> {
        me.abilities.insert(SQUEEZE.into(), vec![]);
        let listener = TcpListener::bind(address)?;
        let (address, shut) = (listener.local_addr()?, Arc::new(AtomicBool::new(false)));
        let (to, arrived) = channel();
        let (s, me) = (shut.clone(), Arc::new(Mutex::new(me)));
        let m = me.clone();
        std::thread::Builder::new().name("net door".into()).spawn(move || watch(listener, m, slot_of, to, s))?;
        Ok(Door { address, me, arrived, shut })
    }
    /// For whoever knocks from now on; empty: none.
    pub fn set_password(&self, password: &str) {
        lock(&self.me).password = password.into();
    }
    /// The next one, or why somebody was not let in.
    pub fn next(&self) -> Option<Result<Arrived, String>> {
        self.arrived.try_recv().ok()
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.shut.store(true, SeqCst);
        // Wakes the thread that waits for the next one.
        let ip = match self.address.ip() {
            IpAddr::V4(i) if i.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
            IpAddr::V6(i) if i.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
            i => i,
        };
        let _ = TcpStream::connect_timeout(&SocketAddr::new(ip, self.address.port()), Duration::from_secs(1));
    }
}

/// How many are at the door from each address; one goes when this is dropped.
struct Knocking(Arc<Mutex<HashMap<IpAddr, usize>>>, IpAddr);

impl Drop for Knocking {
    fn drop(&mut self) {
        let mut all = lock(&self.0);
        if let Some(n) = all.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.1);
            }
        }
    }
}

fn watch(listener: TcpListener, me: Arc<Mutex<Me>>, slot_of: SlotOf, to: Sender<Result<Arrived, String>>, shut: Arc<AtomicBool>) {
    let knocking = Arc::new(Mutex::new(HashMap::<IpAddr, usize>::new()));
    loop {
        let next = listener.accept();
        if shut.load(SeqCst) {
            return;
        }
        let Ok((mut stream, from)) = next else {
            // Too many open files, say: not again at once.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        let mut all = lock(&knocking);
        let of_one = all.get(&from.ip()).copied().unwrap_or(0);
        if all.values().sum::<usize>() >= MOST_KNOCKING.0 || of_one >= MOST_KNOCKING.1 {
            continue;
        }
        *all.entry(from.ip()).or_default() += 1;
        drop(all);
        let (me, to, here) = (lock(&me).clone(), to.clone(), Knocking(knocking.clone(), from.ip()));
        // If there is no thread to be had, the closure is dropped and the connection with it.
        let _ = std::thread::Builder::new().name("net hello".into()).spawn(move || {
            let _here = here;
            let r = answer(&mut stream, &me).map_err(|e| e.to_string());
            let r = r.and_then(|abilities| Ok(Arrived { wire: Tcp::start(stream, slot_of, true, &abilities).map_err(|e| e.to_string())?, from, abilities }));
            let _ = to.send(r.map_err(|e| format!("{from}: {e}")));
        });
    }
}

/// On the way to a server; the caller asks now and then.
pub struct Joining(Receiver<Result<(Tcp, Abilities), Refusal>>);

impl Joining {
    /// `address` is "name:port".
    pub fn start(address: &str, mut me: Me, slot_of: SlotOf) -> Joining {
        me.abilities.insert(SQUEEZE.into(), vec![]);
        let (to, from) = channel();
        let address = address.to_string();
        let lost = to.clone();
        let r = std::thread::Builder::new().name("net join".into()).spawn(move || drop(to.send(join(&address, &me, slot_of))));
        if let Err(e) = r {
            let _ = lost.send(Err(e.into()));
        }
        Joining(from)
    }
    pub fn poll(&self) -> Option<Result<(Tcp, Abilities), Refusal>> {
        self.0.try_recv().ok()
    }
}

fn join(address: &str, me: &Me, slot_of: SlotOf) -> Result<(Tcp, Abilities), Refusal> {
    let mut last = Refusal::Unreachable("no such address".into());
    for a in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, Duration::from_secs(10)) {
            Ok(mut s) => {
                let abilities = knock(&mut s, me)?;
                return Ok((Tcp::start(s, slot_of, false, &abilities)?, abilities));
            }
            Err(e) => last = e.into(),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(version: &str, password: &str) -> Me {
        Me { version: version.into(), password: password.into(), abilities: [("new".to_string(), vec![1, 2])].into() }
    }
    /// Kind 1 tells a state, of the thing in the next byte.
    fn slot(m: &Message) -> Option<u64> {
        (m[2] == 1).then_some(m[3] as u64)
    }
    fn m(kind: u8, thing: u8, n: u32, len: usize) -> Message {
        // Noise: what can be squeezed to nothing never fills a line.
        let mut x = n | 1;
        let mut b: Vec<u8> = (0..len).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }).collect();
        b[..2].copy_from_slice(&(len as u16).to_le_bytes());
        b[2] = kind;
        b[3] = thing;
        b[4..8].copy_from_slice(&n.to_le_bytes());
        b.into()
    }
    fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(t) = f() {
                return t;
            }
            assert!(Instant::now() < until, "{what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn both(door: &Door) -> (Tcp, Tcp) {
        let j = Joining::start(&door.address.to_string(), me("v", "key"), slot);
        let (a, abilities) = wait("joined", || j.poll()).unwrap();
        assert_eq!(abilities["new"], [1, 2]);
        (a, wait("arrived", || door.next()).unwrap().wire)
    }
    fn door() -> Door {
        Door::open("127.0.0.1:0", me("v", "key"), slot).unwrap()
    }

    #[test]
    fn only_who_belongs_comes_in() {
        let d = door();
        let of = |v: &str, p: &str| wait("an answer", { let j = Joining::start(&d.address.to_string(), me(v, p), slot); move || j.poll() }).err();
        assert_eq!(of("v", "lock"), Some(Refusal::WrongPassword));
        assert_eq!(of("v", ""), Some(Refusal::PasswordNeeded));
        assert_eq!(of("w", "key"), Some(Refusal::Version("v".into())));
        let mut s = TcpStream::connect(d.address).unwrap();
        s.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(s.read(&mut [0; 9]).unwrap_or(0), 0);
        assert_eq!(of("v", "key"), None);
    }

    #[test]
    fn everything_arrives_before_the_end() {
        let d = door();
        let (mut a, mut b) = both(&d);
        assert!(a.is_local() && b.is_local());
        (0..5000).for_each(|n| a.send(&m(2, 0, n, 8 + n as usize % 300)));
        b.send(&m(2, 0, 7, 8));
        a.close();
        assert!(!a.is_open());
        let mut n = 0;
        while b.is_open() {
            if let Some(got) = b.receive() {
                assert_eq!(got, m(2, 0, n, 8 + n as usize % 300));
                n += 1;
            }
        }
        assert_eq!(n, 5000);
        assert_eq!((a.on_line().0, a.on_line().1), (b.on_line().1, b.on_line().0));
        assert_eq!(b.why().as_deref(), Some("the other side ended it"));
    }

    #[test]
    fn a_slow_reader_gets_the_newest_states_and_every_event() {
        let d = door();
        let (mut a, mut b) = both(&d);
        // Nobody reads at `a`: first its own room fills, then the line, then the queue here.
        let mut sent = 0;
        while lock(&b.shared.out).bytes < 4 * BACKLOG {
            b.send(&m(2, 0, sent, 8000));
            sent += 1;
            std::thread::sleep(Duration::from_micros(20));
        }
        for n in 0..50_000 {
            b.send(&m(1, n as u8 % 4, n, 1000));
            if n % 1000 == 0 {
                b.send(&m(2, 0, sent, 100));
                sent += 1;
            }
        }
        assert!(b.is_open());
        let (mut events, mut states, mut newest) = (0, 0, [0; 4]);
        wait("the newest of all", || {
            while let Some(got) = a.receive() {
                let n = u32::from_le_bytes(got[4..8].try_into().unwrap());
                if got[2] == 2 {
                    assert_eq!(n, events);
                    events += 1;
                } else {
                    assert!(n >= newest[got[3] as usize]);
                    newest[got[3] as usize] = n;
                    states += 1;
                }
            }
            (newest == [49_996, 49_997, 49_998, 49_999] && events == sent).then_some(())
        });
        assert!(states < 25_000, "{states}");
    }

    #[test]
    fn who_never_reads_or_sends_too_much_or_nonsense_is_let_go() {
        let d = door();
        let (_a, mut b) = both(&d);
        wait("too slow", || {
            b.send(&m(2, 0, 0, 60_000));
            (!b.is_open()).then_some(())
        });
        assert_eq!(b.why().as_deref(), Some("the line is too slow"));
        let (mut a, mut b) = both(&d);
        wait("too much", || {
            (0..50).for_each(|_| a.send(&m(2, 0, 0, 8)));
            while b.receive().is_some() {}
            (!b.is_open()).then_some(())
        });
        assert_eq!(b.why().as_deref(), Some("too many messages"));
        for nonsense in [&[1, 0, 5][..], &[0, 0, 9]] {
            let mut s = TcpStream::connect(d.address).unwrap();
            knock(&mut s, &me("v", "key")).unwrap();
            s.write_all(nonsense).unwrap();
            let b = wait("arrived", || d.next()).unwrap().wire;
            wait("nonsense", || (!b.is_open()).then_some(()));
            assert_eq!(b.why().as_deref(), Some("broken data"));
        }
        // The same where the stream is squeezed: no stream at all, one that ends, one with rubbish in it.
        let mut can = me("v", "key");
        can.abilities.insert(SQUEEZE.into(), vec![]);
        let mut z = Compress::new(Compression::fast(), false);
        for nonsense in [vec![0xff; 40], vec![3, 0, 1, 2, 3, 4, 5], squeeze(&mut z, &[0, 0, 9])] {
            let mut s = TcpStream::connect(d.address).unwrap();
            knock(&mut s, &can).unwrap();
            s.write_all(&nonsense).unwrap();
            let b = wait("arrived", || d.next()).unwrap().wire;
            wait("squeezed nonsense", || (!b.is_open()).then_some(()));
            assert_eq!(b.why().as_deref(), Some("broken data"));
        }
        let (a, b) = both(&d);
        a.cutter()();
        wait("a cut", || (!b.is_open()).then_some(()));
    }
}
