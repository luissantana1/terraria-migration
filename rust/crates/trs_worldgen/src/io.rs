//! `System.IO`'s streams in memory, with `BinaryReader` and `BinaryWriter`, and what files are made of: `Guid` and the stored form of `DateTime`.
//! Real files are read and written whole by the code around the translated one (trs_game's files.rs).

use crate::rt::{throw, Arr, Str};
use crate::vals::{DateTime, Point};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Default)]
struct Bytes {
    data: RefCell<Vec<u8>>,
    at: Cell<usize>,
    /// The bytes come from another computer.
    foreign: bool,
}

/// A `MemoryStream`, and the readers and writers on it: they have no state of their own.
#[derive(Clone, Default)]
pub struct Stream(Option<Rc<Bytes>>);

macro_rules! numbers {
    ($($read:ident $write:ident $t:ident;)*) => { $(
        pub fn $read(&self) -> $t {
            $t::from_le_bytes(self.take())
        }
        pub fn $write(&self, v: $t) {
            self.put(&v.to_le_bytes());
        }
    )* };
}

impl Stream {
    pub fn new() -> Self {
        Stream(Some(Default::default()))
    }
    pub fn from_vec(data: Vec<u8>) -> Self {
        Stream(Some(Rc::new(Bytes { data: RefCell::new(data), at: Cell::new(0), foreign: false })))
    }
    /// Bytes of another computer: a number that nothing in a game can have (infinite, or so large that adding 1 changes nothing) is refused. Loops
    /// such as `while (x > 1f) x -= 1f` would never end with it. What is no number is allowed: vanilla sends it for "no place".
    pub fn foreign(data: Vec<u8>) -> Self {
        Stream(Some(Rc::new(Bytes { data: RefCell::new(data), at: Cell::new(0), foreign: true })))
    }
    fn s(&self) -> &Bytes {
        self.0.as_deref().unwrap_or_else(|| throw("NullReferenceException"))
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn to_vec(&self) -> Vec<u8> {
        self.s().data.borrow().clone()
    }
    pub fn position(&self) -> i64 {
        self.s().at.get() as i64
    }
    pub fn set_position(&self, at: i64) {
        self.s().at.set(usize::try_from(at).unwrap_or_else(|_| throw("ArgumentOutOfRangeException")));
    }
    pub fn length(&self) -> i64 {
        self.s().data.borrow().len() as i64
    }

    fn take<const N: usize>(&self) -> [u8; N] {
        let (s, at) = (self.s(), self.s().at.get());
        let d = s.data.borrow();
        let Some(b) = d.get(at..at + N) else {
            drop(d);
            throw("EndOfStreamException")
        };
        s.at.set(at + N);
        b.try_into().unwrap()
    }
    /// Writes over what stands there; past the end the stream grows.
    fn put(&self, b: &[u8]) {
        let (s, at) = (self.s(), self.s().at.get());
        let mut d = s.data.borrow_mut();
        let end = at + b.len();
        if d.len() < end {
            d.resize(end, 0);
        }
        d[at..end].copy_from_slice(b);
        s.at.set(end);
    }

    numbers! {
        read_byte write_u8 u8;
        read_s_byte write_i8 i8;
        read_int16 write_i16 i16;
        read_u_int16 write_u16 u16;
        read_int32 write_i32 i32;
        read_u_int32 write_u32 u32;
        read_int64 write_i64 i64;
        read_u_int64 write_u64 u64;
        read_any_single write_f32 f32;
        read_double write_f64 f64;
    }
    pub fn read_single(&self) -> f32 {
        let v = self.read_any_single();
        if self.s().foreign && v.abs() >= 16_777_216.0 {
            throw("a number too large for the game");
        }
        v
    }
    pub fn read_boolean(&self) -> bool {
        self.read_byte() != 0
    }
    pub fn write_bool(&self, v: bool) {
        self.put(&[v as u8]);
    }
    /// As many bytes as there are, at most `n`.
    pub fn read_bytes(&self, n: i32) -> Arr<u8> {
        let n = usize::try_from(n).unwrap_or_else(|_| throw("ArgumentOutOfRangeException"));
        let s = self.s();
        let d = s.data.borrow();
        let from = s.at.get().min(d.len());
        let to = (from + n).min(d.len());
        s.at.set(to);
        Arr::from_vec(d[from..to].to_vec())
    }
    pub fn write_bytes(&self, b: &Arr<u8>) {
        self.write_part(b, 0, b.len());
    }
    /// `Write(buffer, index, count)`.
    pub fn write_part(&self, b: &Arr<u8>, from: i32, n: i32) {
        let (from, n) = (from as usize, n as usize);
        let mut part = [0u8; 64];
        for start in (0..n).step_by(64) {
            let k = (n - start).min(64);
            (0..k).for_each(|i| part[i] = b.at(from + start + i).get());
            self.put(&part[..k]);
        }
    }
    /// UTF-8 behind its length, seven bits a byte.
    pub fn read_string(&self) -> Str {
        let (mut n, mut shift) = (0u32, 0);
        loop {
            if shift == 35 {
                throw("FormatException");
            }
            let b = self.read_byte();
            n |= ((b & 127) as u32) << shift;
            shift += 7;
            if b & 128 == 0 {
                break;
            }
        }
        let n = usize::try_from(n as i32).unwrap_or_else(|_| throw("IOException"));
        let (s, at) = (self.s(), self.s().at.get());
        let d = s.data.borrow();
        let Some(b) = d.get(at..at + n) else {
            drop(d);
            throw("EndOfStreamException")
        };
        s.at.set(at + n);
        Str::new(&String::from_utf8_lossy(b))
    }
    pub fn write_str(&self, v: Str) {
        let v = v.0.unwrap_or_else(|| throw("ArgumentNullException"));
        let mut n = v.len();
        while n > 127 {
            self.write_u8(n as u8 | 128);
            n >>= 7;
        }
        self.write_u8(n as u8);
        self.put(v.as_bytes());
    }
}

/// `System.Guid`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Guid {
    pub a: i32,
    pub b: i16,
    pub c: i16,
    pub d: u8,
    pub e: u8,
    pub f: u8,
    pub g: u8,
    pub h: u8,
    pub i: u8,
    pub j: u8,
    pub k: u8,
}
crate::struct_val!(Guid { a = "_a", b = "_b", c = "_c", d = "_d", e = "_e", f = "_f", g = "_g", h = "_h", i = "_i", j = "_j", k = "_k" });

impl Guid {
    pub fn from_bytes(x: [u8; 16]) -> Self {
        let [d, e, f, g, h, i, j, k] = x[8..].try_into().unwrap();
        Guid { a: i32::from_le_bytes(x[..4].try_into().unwrap()), b: i16::from_le_bytes([x[4], x[5]]), c: i16::from_le_bytes([x[6], x[7]]), d, e, f, g, h, i, j, k }
    }
    /// `new Guid(byte[])`.
    pub fn new(b: Arr<u8>) -> Self {
        if b.len() != 16 {
            throw("ArgumentException");
        }
        Self::from_bytes(std::array::from_fn(|i| b.at(i).get()))
    }
    pub fn bytes(self) -> [u8; 16] {
        let ((a, b), c) = ((self.a.to_le_bytes(), self.b.to_le_bytes()), self.c.to_le_bytes());
        [a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], self.d, self.e, self.f, self.g, self.h, self.i, self.j, self.k]
    }
    pub fn to_byte_array(self) -> Arr<u8> {
        Arr::from_vec(self.bytes().to_vec())
    }
    /// `Guid.NewGuid()`: random, version 4.
    pub fn random() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let n = || std::collections::hash_map::RandomState::new().build_hasher().finish().to_le_bytes();
        let (p, q) = (n(), n());
        let mut b: [u8; 16] = std::array::from_fn(|i| if i < 8 { p[i] } else { q[i - 8] });
        (b[7], b[8]) = (b[7] & 15 | 64, b[8] & 63 | 128);
        Self::from_bytes(b)
    }
}
impl std::fmt::Display for Guid {
    fn fmt(&self, w: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(w, "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-", self.a, self.b, self.c, self.d, self.e)?;
        [self.f, self.g, self.h, self.i, self.j, self.k].iter().try_for_each(|b| write!(w, "{b:02x}"))
    }
}

macro_rules! not_compared {
    ($($t:ty),*) => { $(
        /// Scratch paper: every use clears it first, so its contents are nobody's state.
        impl crate::check::Val for $t {
            fn load(_: &crate::dump::Value, _: &mut crate::check::Loader) -> Self {
                Self::new()
            }
            fn check(&self, _: &crate::dump::Value, _: &mut crate::check::Checker, _: &str) {}
        }
    )* };
}
not_compared!(Stack<Point>, BitSet2D);

/// `Stack<T>`.
#[derive(Clone, Default)]
pub struct Stack<T>(Option<Rc<RefCell<Vec<T>>>>);

impl<T> Stack<T> {
    pub fn new() -> Self {
        Stack(Some(Default::default()))
    }
    fn s(&self) -> &RefCell<Vec<T>> {
        self.0.as_deref().unwrap_or_else(|| throw("NullReferenceException"))
    }
    pub fn clear(&self) {
        self.s().borrow_mut().clear();
    }
    pub fn push(&self, x: T) {
        self.s().borrow_mut().push(x);
    }
    pub fn pop(&self) -> T {
        self.s().borrow_mut().pop().unwrap_or_else(|| throw("InvalidOperationException"))
    }
    pub fn count(&self) -> i32 {
        self.s().borrow().len() as i32
    }
}

/// `Terraria.Utilities.BitSet2D`: marks in a square around a point.
#[derive(Clone, Default)]
pub struct BitSet2D(Option<Rc<RefCell<Marks>>>);

#[derive(Default)]
struct Marks {
    offset: Point,
    size: i32,
    marks: Vec<bool>,
}

impl BitSet2D {
    pub fn new() -> Self {
        BitSet2D(Some(Default::default()))
    }
    fn s(&self) -> std::cell::RefMut<'_, Marks> {
        self.0.as_deref().unwrap_or_else(|| throw("NullReferenceException")).borrow_mut()
    }
    pub fn reset(&self, center: Point, max: i32) {
        let mut m = self.s();
        m.size = max * 2 + 1;
        m.offset = Point { x: center.x - max, y: center.y - max };
        m.marks.clear();
        let n = m.size as usize * m.size as usize;
        m.marks.resize(n, false);
    }
    pub fn in_bounds(&self, p: Point) -> bool {
        let m = self.s();
        (0..m.size).contains(&(p.x - m.offset.x)) && (0..m.size).contains(&(p.y - m.offset.y))
    }
    /// Sets the mark; whether it was the other way before.
    fn put(&self, p: Point, on: bool) -> bool {
        let mut m = self.s();
        let i = (p.y - m.offset.y) * m.size + p.x - m.offset.x;
        match m.marks.get_mut(i as usize) {
            Some(b) => std::mem::replace(b, on) != on,
            None => {
                drop(m);
                throw("IndexOutOfRangeException")
            }
        }
    }
    pub fn has(&self, p: Point) -> bool {
        let m = self.s();
        let i = (p.y - m.offset.y) * m.size + p.x - m.offset.x;
        m.marks.get(i as usize).copied().unwrap_or(false)
    }
    pub fn add(&self, p: Point) -> bool {
        self.put(p, true)
    }
    pub fn remove(&self, p: Point) -> bool {
        self.put(p, false)
    }
}

const TICKS: u64 = 0x3FFF_FFFF_FFFF_FFFF;
const UTC: u64 = 0x4000_0000_0000_0000;
const LOCAL: u64 = 0x8000_0000_0000_0000;
/// The ticks of 1970-01-01.
const EPOCH: i64 = 621355968000000000;
const SECOND: i64 = 10_000_000;

/// How far the clocks here are ahead of UTC at a time given in ticks of UTC.
#[cfg(windows)]
fn offset(utc: i64) -> i64 {
    /// `struct tm` of the Windows C library.
    type Tm = [i32; 9];
    extern "C" {
        fn _localtime64_s(out: *mut Tm, t: *const i64) -> i32;
        fn _mkgmtime64(tm: *mut Tm) -> i64;
    }
    let (mut tm, t) = (Tm::default(), (utc - EPOCH).div_euclid(SECOND));
    // SAFETY: both pointers are to live values of the types the C library expects. The local time, read as if it were UTC.
    if unsafe { _localtime64_s(&mut tm, &t) } != 0 { 0 } else { (unsafe { _mkgmtime64(&mut tm) } - t) * SECOND }
}

/// How far the clocks here are ahead of UTC at a time given in ticks of UTC.
#[cfg(not(windows))]
fn offset(utc: i64) -> i64 {
    /// `struct tm` of glibc.
    #[repr(C)]
    struct Tm {
        fields: [i32; 9],
        gmtoff: i64,
        zone: *const u8,
    }
    extern "C" {
        fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm { fields: [0; 9], gmtoff: 0, zone: std::ptr::null() };
    let t = (utc - EPOCH).div_euclid(SECOND);
    // SAFETY: both pointers are to live values of the types the C library expects on 64-bit Linux.
    if unsafe { localtime_r(&t, &mut tm) }.is_null() { 0 } else { tm.gmtoff * SECOND }
}

impl DateTime {
    pub fn utc_now() -> Self {
        let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64 / 100);
        DateTime { data: (d + EPOCH) as u64 | UTC }
    }
    pub fn now() -> Self {
        Self::utc_now().to_local()
    }
    pub fn ticks(self) -> i64 {
        (self.data & TICKS) as i64
    }
    /// The day of the month and the month, from 1.
    fn date(self) -> (i32, i32) {
        // Days since 0000-03-01, in the calendar's cycles of 400, 100, 4 years (Hinnant's `civil_from_days`).
        let z = self.ticks() / (86400 * SECOND) + 306;
        let of_era = z.rem_euclid(146097);
        let year = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146096) / 365;
        let day = of_era - (365 * year + year / 4 - year / 100);
        let m = (5 * day + 2) / 153;
        ((day - (153 * m + 2) / 5 + 1) as i32, (if m < 10 { m + 3 } else { m - 9 }) as i32)
    }
    pub fn day(self) -> i32 {
        self.date().0
    }
    pub fn month(self) -> i32 {
        self.date().1
    }
    /// What .NET says of a file that is not there: the first of January 1601 (UTC).
    pub fn missing_file() -> Self {
        DateTime { data: 504_911_232_000_000_000 | UTC }
    }
    pub fn local(self) -> Self {
        self.to_local()
    }
    fn to_local(self) -> Self {
        DateTime { data: (self.ticks() + offset(self.ticks())) as u64 | LOCAL }
    }
    pub fn of_file(t: std::time::SystemTime) -> Self {
        let d = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64 / 100);
        DateTime { data: (d + EPOCH) as u64 | UTC }
    }
    /// A local time is stored as the time in UTC, with the mark of a local one.
    pub fn to_binary(self) -> i64 {
        if self.data & LOCAL == 0 {
            return self.data as i64;
        }
        let here = self.ticks();
        // The offset belongs to the time in UTC, which is what is looked for: the second guess is right but for the hour that a change of the clocks skips.
        let guess = here - offset(here);
        ((here - offset(guess)) as u64 & TICKS | LOCAL) as i64
    }
    pub fn from_binary(v: i64) -> Self {
        if v as u64 & LOCAL == 0 { DateTime { data: v as u64 } } else { DateTime { data: v as u64 & TICKS }.to_local() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let s = Stream::new();
        s.write_i32(-5);
        s.write_str(Str::new(&"ä".repeat(100)));
        s.write_bool(true);
        s.write_f64(1.5);
        s.write_part(&Arr::from_vec((0..100u8).collect()), 10, 80);
        let end = s.position();
        s.set_position(0);
        s.write_i32(7);
        s.set_position(0);
        assert_eq!((s.read_int32(), s.read_string().0.unwrap().len(), s.read_boolean(), s.read_double()), (7, 200, true, 1.5));
        let b = s.read_bytes(1000);
        assert_eq!((b.len(), b.at(0).get(), b.at(79).get(), s.position(), s.length()), (80, 10, 89, end, end));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.read_byte())).is_err());
    }

    #[test]
    fn a_guid_and_a_date_survive() {
        let b: [u8; 16] = std::array::from_fn(|i| i as u8 * 16 + 1);
        assert_eq!(Guid::from_bytes(b).bytes(), b);
        assert_eq!(Guid::from_bytes(b).to_string(), "31211101-5141-7161-8191-a1b1c1d1e1f1");
        let now = DateTime::now();
        assert_eq!(DateTime::from_binary(now.to_binary()), now);
        assert!((now.to_binary() as u64 & TICKS).abs_diff(DateTime::utc_now().data & TICKS) < 10 * SECOND as u64);
        for (days, date) in [(0, (1, 1)), (58, (28, 2)), (59, (1, 3)), (719162, (1, 1)), (730119 + 365, (31, 12)), (730119 + 366, (1, 1)), (730119 + 59, (29, 2))] {
            let d = DateTime { data: days * 86400 * SECOND as u64 | LOCAL };
            assert_eq!((d.day(), d.month()), date, "{days}");
        }
        let utc = DateTime::utc_now();
        assert_eq!(DateTime::from_binary(utc.to_binary()), utc);
    }
}
