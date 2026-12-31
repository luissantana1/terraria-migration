//! C#'s texts and lists, and the parts of tModLoader that mods made of code only stand on: keys, packets, tiles by their place, the world's items.
//! What is a reference in C# is one here (several hold the same list), and it can be null; asking a null one ends the mod's code, as it ends C#'s.

use crate::*;
use trs_mod::numbers::tile;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

// ---- Null

pub trait Nul: Sized {
    fn null() -> Self;
    fn is_null(&self) -> bool;
}
macro_rules! never { ($($t:ty: $v:expr;)*) => { $(impl Nul for $t { fn null() -> $t { $v } fn is_null(&self) -> bool { false } })* }; }
never! { The: The; Tile: Tile(-1); Pt: Pt(0, 0); Key: Key(""); }
macro_rules! slots { ($($t:ident)*) => { $(impl Nul for $t { fn null() -> $t { $t(-1) } fn is_null(&self) -> bool { self.0 < 0 } })* }; }
slots! { Player Npc Projectile Dust Item }
impl<T> Nul for Option<T> { fn null() -> Self { None } fn is_null(&self) -> bool { self.is_none() } }

/// A class of which there is one: a mod, a system, its settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct The;

// ---- What sets and dictionaries tell apart

pub trait Hashed: Clone + PartialEq { fn print(&self) -> u64; }
macro_rules! whole { ($($t:ty)*) => { $(impl Hashed for $t { fn print(&self) -> u64 { *self as u64 } })* }; }
whole! { i8 u8 i16 u16 i32 u32 i64 u64 bool char }
macro_rules! part { ($($t:ty)*) => { $(impl Hashed for $t { fn print(&self) -> u64 { if *self == 0.0 { 0 } else { self.to_bits() as u64 } } })* }; }
part! { f32 f64 }
impl<T: Hashed> Hashed for Option<T> { fn print(&self) -> u64 { self.as_ref().map_or(0, |v| v.print()) } }
macro_rules! by_slot { ($($t:ident)*) => { $(impl Hashed for $t { fn print(&self) -> u64 { self.0 as u64 } })* }; }
by_slot! { Player Npc Projectile Dust Item Tile }
macro_rules! several { ($($t:ident $n:tt),*) => { impl<$($t: Hashed),*> Hashed for ($($t,)*) { fn print(&self) -> u64 { let mut h = 17u64; $(h = h.wrapping_mul(31) ^ self.$n.print();)* h } } }; }
several! { A 0, B 1 } several! { A 0, B 1, C 2 } several! { A 0, B 1, C 2, D 3 } several! { A 0, B 1, C 2, D 3, E 4 } several! { A 0, B 1, C 2, D 3, E 4, F 5 }
impl Hashed for The { fn print(&self) -> u64 { 0 } }
impl Hashed for V2 { fn print(&self) -> u64 { self.0.print().wrapping_mul(31) ^ self.1.print() } }
impl Hashed for Pt { fn print(&self) -> u64 { (self.0 as u32 as u64) << 32 | self.1 as u32 as u64 } }
impl Hashed for Str { fn print(&self) -> u64 { self.0.as_deref().unwrap_or("").bytes().fold(5381, |h, b| h.wrapping_mul(33) ^ b as u64) } }
impl Hashed for Definition { fn print(&self) -> u64 { self.0.map_or(0, |k| k as u64) } }
impl Hashed for Rgb { fn print(&self) -> u64 { u32::from_be_bytes([self.0, self.1, self.2, self.3]) as u64 } }

// ---- Small values

/// XNA's `Point`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt(pub i32, pub i32);
impl Add for Pt { type Output = Pt; fn add(self, b: Pt) -> Pt { Pt(self.0.wrapping_add(b.0), self.1.wrapping_add(b.1)) } }
impl Sub for Pt { type Output = Pt; fn sub(self, b: Pt) -> Pt { Pt(self.0.wrapping_sub(b.0), self.1.wrapping_sub(b.1)) } }
impl Pt { pub fn v2(self) -> V2 { V2(self.0 as f32, self.1 as f32) } }
impl V2 {
    pub fn pt(self) -> Pt { Pt(self.0 as i32, self.1 as i32) }
    pub fn tile_pt(self) -> Pt { Pt((self.0 / 16.0) as i32, (self.1 / 16.0) as i32) }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8, pub u8);
impl Rgb {
    /// `BlendState.NonPremultiplied`: its own alpha counts for the rest too.
    pub fn multiplied(self) -> Rgb { let c = |v: u8| (v as u32 * self.3 as u32 / 255) as u8; Rgb(c(self.0), c(self.1), c(self.2), self.3) }
    pub fn of(r: i32, g: i32, b: i32, a: i32) -> Rgb { let c = |v: i32| v.clamp(0, 255) as u8; Rgb(c(r), c(g), c(b), c(a)) }
    pub fn part(r: f32, g: f32, b: f32, a: f32) -> Rgb { let c = |v: f32| (v * 255.0) as i32; Rgb::of(c(r), c(g), c(b), c(a)) }
    pub fn whole(self) -> u32 { u32::from_be_bytes([self.0, self.1, self.2, self.3]) }
    pub fn lerp(self, b: Rgb, t: f32) -> Rgb { let c = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)) as u8; Rgb(c(self.0, b.0), c(self.1, b.1), c(self.2, b.2), c(self.3, b.3)) }
}
impl Mul<f32> for Rgb { type Output = Rgb; fn mul(self, t: f32) -> Rgb { let c = |v: u8| (v as f32 * t).clamp(0.0, 255.0) as u8; Rgb(c(self.0), c(self.1), c(self.2), c(self.3)) } }
/// `ItemDefinition`, `TileDefinition` and the like: a kind in a mod's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Definition(pub Option<i32>);
/// What C# throws there. The game takes it as the mod's own (`trs_mod::throw`); nothing may be borrowed while it is thrown, as nothing runs behind it.
pub(crate) const NULL: &str = "NullReferenceException"; const EMPTY: &str = "InvalidOperationException: nothing in it";
#[inline(always)]
pub(crate) fn or_throw<T>(v: Option<T>, what: &str) -> T { match v { Some(v) => v, None => trs_mod::throw(what) } }
#[cold]
pub(crate) fn outside(i: i32, n: i32) -> ! { trs_mod::throw(&format!("ArgumentOutOfRangeException: {i} of {n}")) }
impl Definition { pub fn kind(self) -> i32 { or_throw(self.0, NULL) } }
impl Nul for Definition { fn null() -> Self { Definition(None) } fn is_null(&self) -> bool { self.0.is_none() } }

// ---- Texts

#[derive(Clone, Debug, Default, PartialEq, PartialOrd)]
pub struct Str(pub Option<Rc<str>>);
impl Nul for Str { fn null() -> Str { Str(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl Str {
    pub fn of(s: &str) -> Str { Str(Some(s.into())) }
    /// Of one that is null nothing can be asked.
    pub fn text(&self) -> &str { or_throw(self.0.as_deref(), NULL) }
    pub fn or_empty(&self) -> &str { self.0.as_deref().unwrap_or("") }
    pub fn is_empty(&self) -> bool { self.or_empty().is_empty() }
    pub fn is_blank(&self) -> bool { self.or_empty().trim().is_empty() }
    /// C# counts in UTF-16.
    fn units(&self) -> Vec<u16> { self.text().encode_utf16().collect() }
    pub fn len(&self) -> i32 { self.units().len() as i32 }
    pub fn cut(&self, from: i32, len: i32) -> Str { Str::of(&String::from_utf16_lossy(&self.units()[from as usize..][..len as usize])) }
    pub fn rest(&self, from: i32) -> Str { self.cut(from, self.len() - from) }
    pub fn starts(&self, s: Str) -> bool { self.text().starts_with(s.text()) }
    pub fn ends(&self, s: Str) -> bool { self.text().ends_with(s.text()) }
    pub fn has(&self, s: Str) -> bool { self.text().contains(s.text()) }
    pub fn find(&self, s: Str) -> i32 { self.text().find(s.text()).map_or(-1, |n| self.text()[..n].encode_utf16().count() as i32) }
    pub fn lower(&self) -> Str { Str::of(&self.text().to_lowercase()) }
    pub fn upper(&self) -> Str { Str::of(&self.text().to_uppercase()) }
    pub fn trim(&self) -> Str { Str::of(self.text().trim()) }
    pub fn replace(&self, a: Str, b: Str) -> Str { Str::of(&self.text().replace(a.text(), b.or_empty())) }
    pub fn split(&self, by: Str) -> List<Str> { List::of(self.text().split(by.text()).map(Str::of).collect()) }
    pub fn same_word(&self, b: &Str) -> bool { self.is_null() == b.is_null() && self.or_empty().to_lowercase() == b.or_empty().to_lowercase() }
    pub fn join(by: Str, all: List<Str>) -> Str { Str::of(&all.all().iter().map(|s| s.or_empty()).collect::<Vec<_>>().join(by.or_empty())) }
    pub fn whole(&self) -> Option<i32> { self.or_empty().trim().parse().ok() }
    pub fn part(&self) -> Option<f32> { self.or_empty().trim().parse().ok() }
}
/// How C# writes a value.
pub trait Show { fn show(&self) -> String; }
macro_rules! plainly { ($($t:ty)*) => { $(impl Show for $t { fn show(&self) -> String { self.to_string() } })* }; }
plainly! { i8 u8 i16 u16 i32 u32 i64 u64 char }
macro_rules! number { ($($t:ty: $least:expr, $most:expr;)*) => { $(impl Show for $t {
    fn show(&self) -> String {
        let a = self.abs();
        if self.is_nan() { "NaN".into() } else if self.is_infinite() { if *self > 0.0 { "∞".into() } else { "-∞".into() } }
        else if a != 0.0 && (a < $least || a >= $most) {
            let s = format!("{self:E}"); let (m, e) = s.split_once('E').unwrap(); let e: i32 = e.parse().unwrap();
            format!("{m}E{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
        } else { self.to_string() }
    }
})* }; }
number! { f32: 1e-5, 1e9; f64: 1e-5, 1e15; }
impl Show for bool { fn show(&self) -> String { if *self { "True".into() } else { "False".into() } } }
impl Show for String { fn show(&self) -> String { self.clone() } }
impl Show for Str { fn show(&self) -> String { self.or_empty().to_string() } }
impl<T: Show> Show for Option<T> { fn show(&self) -> String { self.as_ref().map_or(String::new(), T::show) } }
pub fn cat(parts: &[&dyn Show]) -> Str { Str::of(&parts.iter().map(|p| p.show()).collect::<String>()) }
/// A number with so many places behind the point (`F2`, `0.00`); C# rounds halves away from zero.
pub fn places(v: f64, n: usize) -> Str { let p = 10f64.powi(n as i32); let r = (v.abs() * p + 0.5 + 1e-9).floor() / p; Str::of(&format!("{:.n$}", if v < 0.0 && r != 0.0 { -r } else { r })) }

// ---- Lists

macro_rules! shared {
    ($($name:ident<$($t:ident),*> $inner:ty;)*) => { $(
        pub struct $name<$($t),*>(Option<Rc<RefCell<$inner>>>);
        impl<$($t),*> Clone for $name<$($t),*> { fn clone(&self) -> Self { $name(self.0.clone()) } }
        impl<$($t),*> Default for $name<$($t),*> { fn default() -> Self { $name(None) } }
        impl<$($t),*> Nul for $name<$($t),*> { fn null() -> Self { $name(None) } fn is_null(&self) -> bool { self.0.is_none() } }
        impl<$($t),*> PartialEq for $name<$($t),*> { fn eq(&self, b: &Self) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }
        impl<$($t),*> $name<$($t),*> {
            #[track_caller]
            fn holds(&self) -> &RefCell<$inner> { or_throw(self.0.as_deref(), concat!("NullReferenceException: a ", stringify!($name))) }
            fn from(v: $inner) -> Self { $name(Some(Rc::new(RefCell::new(v)))) }
        }
        impl<$($t: Clone + PartialEq),*> Hashed for $name<$($t),*> { fn print(&self) -> u64 { self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const () as u64) } }
    )* };
}
shared! { List<T> Vec<T>; Queue<T> std::collections::VecDeque<T>; Set<T> Slots<T, ()>; Dict<K, V> Slots<K, V>; }

impl<T: Clone + Default> List<T> {
    /// `CollectionsMarshal.SetCount`.
    pub fn sized_to(&self, n: i32) { self.holds().borrow_mut().resize(n.max(0) as usize, T::default()) }
}

/// `List<T>` and `T[]`. What C# works out only when it is asked for (`Where`, `Select`) is worked out at once.
impl<T: Clone> List<T> {
    pub fn new() -> List<T> { List::from(vec![]) }
    pub fn of(v: Vec<T>) -> List<T> { List::from(v) }
    pub fn sized(n: i32, v: T) -> List<T> { List::from(vec![v; n as usize]) }
    #[track_caller]
    pub fn all(&self) -> Vec<T> { self.holds().borrow().clone() }
    #[track_caller]
    pub fn count(&self) -> i32 { self.holds().borrow().len() as i32 }
    #[track_caller]
    pub fn at(&self, i: i32) -> T { self.within(i); self.holds().borrow()[i as usize].clone() }
    #[track_caller]
    pub fn put(&self, i: i32, v: T) { self.within(i); self.holds().borrow_mut()[i as usize] = v }
    /// Asked before it is taken in hand: what stops there would never put it back.
    #[track_caller]
    fn within(&self, i: i32) { if !(0..self.count()).contains(&i) { outside(i, self.count()) } }
    #[track_caller]
    pub fn add(&self, v: T) { self.holds().borrow_mut().push(v) }
    #[track_caller]
    pub fn add_all(&self, v: List<T>) { let v = v.all(); self.holds().borrow_mut().extend(v) }
    #[track_caller]
    pub fn insert(&self, i: i32, v: T) { if i != self.count() { self.within(i) } self.holds().borrow_mut().insert(i as usize, v) }
    #[track_caller]
    pub fn remove_at(&self, i: i32) { self.within(i); self.holds().borrow_mut().remove(i as usize); }
    #[track_caller]
    pub fn clear(&self) { self.holds().borrow_mut().clear() }
    #[track_caller]
    pub fn reverse(&self) { self.holds().borrow_mut().reverse() }
    #[track_caller]
    pub fn first(&self) -> T { self.at(0) }
    #[track_caller]
    pub fn last(&self) -> T { self.at(self.count() - 1) }
    #[track_caller]
    pub fn any(&self, mut f: impl FnMut(T) -> bool) -> bool { self.all().into_iter().any(|v| f(v)) }
    #[track_caller]
    pub fn every(&self, mut f: impl FnMut(T) -> bool) -> bool { self.all().into_iter().all(|v| f(v)) }
    #[track_caller]
    pub fn find_index(&self, mut f: impl FnMut(T) -> bool) -> i32 { self.all().into_iter().position(|v| f(v)).map_or(-1, |n| n as i32) }
    #[track_caller]
    pub fn find(&self, mut f: impl FnMut(T) -> bool, none: T) -> T { self.all().into_iter().find(|v| f(v.clone())).unwrap_or(none) }
    #[track_caller]
    pub fn find_last(&self, mut f: impl FnMut(T) -> bool, none: T) -> T { self.all().into_iter().rev().find(|v| f(v.clone())).unwrap_or(none) }
    #[track_caller]
    pub fn count_of(&self, mut f: impl FnMut(T) -> bool) -> i32 { self.all().into_iter().filter(|v| f(v.clone())).count() as i32 }
    #[track_caller]
    pub fn only(&self, mut f: impl FnMut(T) -> bool) -> List<T> { List::of(self.all().into_iter().filter(|v| f(v.clone())).collect()) }
    #[track_caller]
    pub fn remove_where(&self, mut f: impl FnMut(T) -> bool) -> i32 { let was = self.count(); let left = self.all().into_iter().filter(|v| !f(v.clone())).collect(); *self.holds().borrow_mut() = left; was - self.count() }
    #[track_caller]
    pub fn made<R: Clone>(&self, f: impl FnMut(T) -> R) -> List<R> { List::of(self.all().into_iter().map(f).collect()) }
    #[track_caller]
    pub fn copy(&self) -> List<T> { List::of(self.all()) }
    #[track_caller]
    pub fn skip(&self, n: i32) -> List<T> { List::of(self.all().into_iter().skip(n.max(0) as usize).collect()) }
    #[track_caller]
    pub fn take(&self, n: i32) -> List<T> { List::of(self.all().into_iter().take(n.max(0) as usize).collect()) }
    /// Those that are alike keep their order.
    #[track_caller]
    pub fn by<K: PartialOrd>(&self, f: impl FnMut(T) -> K, down: bool) -> List<T> {
        let mut f = f; let mut v: Vec<(K, T)> = self.all().into_iter().map(|v| (f(v.clone()), v)).collect();
        v.sort_by(|a, b| { let o = a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal); if down { o.reverse() } else { o } }); List::of(v.into_iter().map(|v| v.1).collect())
    }
    #[track_caller]
    pub fn each(&self, f: impl FnMut(T)) { self.all().into_iter().for_each(f) }
}
impl<T: Clone + PartialEq> List<T> {
    #[track_caller]
    pub fn has(&self, v: T) -> bool { self.holds().borrow().contains(&v) }
    #[track_caller]
    pub fn index_of(&self, v: T) -> i32 { self.holds().borrow().iter().position(|a| *a == v).map_or(-1, |n| n as i32) }
    #[track_caller]
    pub fn remove(&self, v: T) -> bool { let i = self.index_of(v); if i >= 0 { self.remove_at(i) } i >= 0 }
}
impl<T: Clone + PartialOrd> List<T> {
    #[track_caller]
    pub fn sort(&self) { self.holds().borrow_mut().sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)) }
    #[track_caller]
    pub fn most(&self) -> T { self.all().into_iter().reduce(|a, b| if b > a { b } else { a }).unwrap_or_else(|| trs_mod::throw(EMPTY)) }
    #[track_caller]
    pub fn least(&self) -> T { self.all().into_iter().reduce(|a, b| if b < a { b } else { a }).unwrap_or_else(|| trs_mod::throw(EMPTY)) }
}
impl<T: Clone + Default + Add<Output = T>> List<T> { pub fn sum(&self) -> T { self.all().into_iter().fold(T::default(), |a, b| a + b) } }

/// `Queue<T>`, and `Stack<T>` by its other end.
impl<T: Clone> Queue<T> {
    pub fn new() -> Queue<T> { Queue::from(Default::default()) }
    pub fn of(v: Vec<T>) -> Queue<T> { Queue::from(v.into()) }
    #[track_caller]
    pub fn all(&self) -> Vec<T> { self.holds().borrow().iter().cloned().collect() }
    #[track_caller]
    pub fn count(&self) -> i32 { self.holds().borrow().len() as i32 }
    #[track_caller]
    pub fn add(&self, v: T) { self.holds().borrow_mut().push_back(v) }
    #[track_caller]
    pub fn next(&self) -> T { let v = self.holds().borrow_mut().pop_front(); or_throw(v, EMPTY) }
    #[track_caller]
    pub fn try_next(&self) -> Option<T> { self.holds().borrow_mut().pop_front() }
    #[track_caller]
    pub fn peek(&self) -> T { let v = self.holds().borrow().front().cloned(); or_throw(v, EMPTY) }
    #[track_caller]
    pub fn push(&self, v: T) { self.holds().borrow_mut().push_front(v) }
    #[track_caller]
    pub fn clear(&self) { self.holds().borrow_mut().clear() }
}
impl<T: Clone + PartialEq> Queue<T> { pub fn has(&self, v: T) -> bool { self.holds().borrow().contains(&v) } }

/// Whether a kind is one of hundreds, asked once for each kind: the numbers of the kinds stay the same for as long as the mod runs.
pub struct Known([std::sync::atomic::AtomicU8; 8192]);
impl Known {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Known { Known([const { std::sync::atomic::AtomicU8::new(0) }; 8192]) }
    pub fn of(&self, k: i32, ask: impl Fn() -> bool) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let Some(known) = self.0.get(k as u32 as usize) else { return ask() };
        match known.load(Relaxed) {
            0 => { let v = ask(); known.store(1 + v as u8, Relaxed); v }
            n => { debug_assert_eq!(ask(), n == 2); n == 2 }
        }
    }
}

/// Where a number is looked for. Nobody chooses the numbers to do harm, and a mod asks a set of tiles about each tile of the world: the usual way is ten times as slow.
#[derive(Clone, Copy, Default)]
pub struct Mixed(u64);
impl std::hash::Hasher for Mixed {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) { bytes.iter().for_each(|b| self.write_u64(*b as u64)) }
    fn write_i32(&mut self, n: i32) { self.write_u64(n as u32 as u64) }
    fn write_u64(&mut self, n: u64) { let n = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15); self.0 = n ^ n >> 32 }
}
type Mix = std::hash::BuildHasherDefault<Mixed>;

/// How C# keeps sets and dictionaries: in the order things came, and a new one takes the place that was left last.
pub struct Slots<K, V> { all: Vec<Option<(K, V)>>, free: Vec<usize>, by: HashMap<u64, Vec<usize>, Mix> }
impl<K, V> Default for Slots<K, V> { fn default() -> Self { Slots { all: vec![], free: vec![], by: HashMap::default() } } }
impl<K: Hashed, V> Slots<K, V> {
    fn place(&self, k: &K) -> Option<usize> { self.by.get(&k.print())?.iter().copied().find(|i| self.all[*i].as_ref().is_some_and(|e| e.0 == *k)) }
    /// False: it was there; the value is the new one.
    fn put(&mut self, k: K, v: V) -> bool {
        if let Some(i) = self.place(&k) { self.all[i] = Some((k, v)); return false; }
        let h = k.print();
        let i = match self.free.pop() { Some(i) => { self.all[i] = Some((k, v)); i } None => { self.all.push(Some((k, v))); self.all.len() - 1 } };
        self.by.entry(h).or_default().push(i);
        true
    }
    fn remove(&mut self, k: &K) -> bool {
        let Some(i) = self.place(k) else { return false };
        self.by.get_mut(&k.print()).unwrap().retain(|n| *n != i);
        self.all[i] = None; self.free.push(i);
        if self.free.len() == self.all.len() { *self = Slots::default() }
        true
    }
    fn count(&self) -> i32 { (self.all.len() - self.free.len()) as i32 }
}
impl<T: Hashed> Set<T> {
    pub fn new() -> Set<T> { Set::from(Slots::default()) }
    pub fn of(v: Vec<T>) -> Set<T> { let s = Set::new(); v.into_iter().for_each(|v| { s.add(v); }); s }
    #[track_caller]
    pub fn all(&self) -> Vec<T> { self.holds().borrow().all.iter().flatten().map(|e| e.0.clone()).collect() }
    #[track_caller]
    pub fn count(&self) -> i32 { self.holds().borrow().count() }
    #[track_caller]
    pub fn add(&self, v: T) -> bool { let mut s = self.holds().borrow_mut(); s.place(&v).is_none() && s.put(v, ()) }
    #[track_caller]
    pub fn has(&self, v: T) -> bool { self.holds().borrow().place(&v).is_some() }
    #[track_caller]
    pub fn remove(&self, v: T) -> bool { self.holds().borrow_mut().remove(&v) }
    #[track_caller]
    pub fn clear(&self) { *self.holds().borrow_mut() = Slots::default() }
    #[track_caller]
    pub fn add_all(&self, v: Vec<T>) { v.into_iter().for_each(|v| { self.add(v); }) }
}
impl<K: Hashed, V: Clone> Dict<K, V> {
    pub fn new() -> Dict<K, V> { Dict::from(Slots::default()) }
    pub fn of(v: Vec<(K, V)>) -> Dict<K, V> { let d = Dict::new(); v.into_iter().for_each(|(k, v)| d.put(k, v)); d }
    #[track_caller]
    pub fn all(&self) -> Vec<(K, V)> { self.holds().borrow().all.iter().flatten().cloned().collect() }
    #[track_caller]
    pub fn keys(&self) -> List<K> { List::of(self.all().into_iter().map(|e| e.0).collect()) }
    #[track_caller]
    pub fn values(&self) -> List<V> { List::of(self.all().into_iter().map(|e| e.1).collect()) }
    #[track_caller]
    pub fn count(&self) -> i32 { self.holds().borrow().count() }
    #[track_caller]
    pub fn get(&self, k: K) -> Option<V> { let s = self.holds().borrow(); s.place(&k).map(|i| s.all[i].as_ref().unwrap().1.clone()) }
    #[track_caller]
    pub fn at(&self, k: K) -> V { or_throw(self.get(k), "KeyNotFoundException") }
    #[track_caller]
    pub fn put(&self, k: K, v: V) { self.holds().borrow_mut().put(k, v); }
    #[track_caller]
    pub fn add(&self, k: K, v: V) { if !self.try_add(k, v) { trs_mod::throw("ArgumentException: a dictionary has this key already") } }
    #[track_caller]
    pub fn try_add(&self, k: K, v: V) -> bool { let mut s = self.holds().borrow_mut(); s.place(&k).is_none() && s.put(k, v) }
    #[track_caller]
    pub fn has(&self, k: K) -> bool { self.holds().borrow().place(&k).is_some() }
    #[track_caller]
    pub fn remove(&self, k: K) -> bool { self.holds().borrow_mut().remove(&k) }
    #[track_caller]
    pub fn clear(&self) { *self.holds().borrow_mut() = Slots::default() }
}

/// A variable of a class that does not fit into `Kept`: one for each slot, made when it is first asked for. Slots of the game lie side by side: a mod asks
/// for the list of a creature once for each player there can be.
pub struct Store<T: 'static>(RefCell<Vec<Option<T>>>, RefCell<HashMap<i32, T, Mix>>, fn() -> T);
const SIDE_BY_SIDE: usize = 1024;
impl<T: Clone> Store<T> {
    pub fn new(first: fn() -> T) -> Store<T> { Store(RefCell::default(), RefCell::default(), first) }
    // What was there goes only when nothing is held any more: its end may ask for this again.
    pub fn begin(&self, slot: i32) {
        let was = if slot as u32 as usize >= SIDE_BY_SIDE { self.1.borrow_mut().remove(&slot) } else { self.0.borrow_mut().get_mut(slot as usize).and_then(Option::take) };
        std::mem::drop(was);
    }
    #[inline]
    pub fn get(&self, slot: i32) -> T {
        if let Some(Some(v)) = self.0.borrow().get(slot as u32 as usize) { return v.clone(); }
        self.made(slot)
    }
    #[inline(never)]
    fn made(&self, slot: i32) -> T {
        if let Some(v) = self.1.borrow().get(&slot) { return v.clone(); }
        let v = (self.2)();
        // Making it may have made it.
        if slot as u32 as usize >= SIDE_BY_SIDE { return self.1.borrow_mut().entry(slot).or_insert(v).clone(); }
        self.place(slot as usize, |to| to.get_or_insert(v).clone())
    }
    fn place<R>(&self, slot: usize, f: impl FnOnce(&mut Option<T>) -> R) -> R {
        let mut all = self.0.borrow_mut();
        if all.len() <= slot { all.resize_with(slot + 1, || None); }
        f(&mut all[slot])
    }
    pub fn set(&self, slot: i32, v: T) {
        let was = if slot as u32 as usize >= SIDE_BY_SIDE { self.1.borrow_mut().insert(slot, v) } else { self.place(slot as usize, |to| to.replace(v)) };
        std::mem::drop(was);
    }
}

// ---- tModLoader's

/// A key of the mod.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Key(pub &'static str);
impl Key {
    pub fn down(self) -> bool { of_world(world::SIDE) != 2.0 && key_down(Player(me()), self.0) }
    pub fn fresh(self) -> bool { of_world(world::SIDE) != 2.0 && key_pressed(Player(me()), self.0) }
}

thread_local! { static LISTS: RefCell<HashMap<&'static str, (List<Definition>, Vec<i32>)>> = RefCell::default(); }
/// A setting that is a list. The code has one that stays the same one: what it did to it goes to the port, and else what the player did comes to it.
pub fn listed(name: &'static str) -> List<Definition> {
    LISTS.with(|l| {
        let mut l = l.borrow_mut();
        let (mine, last) = l.entry(name).or_insert_with(|| { let all = set_list(name); (List::of(all.iter().map(|k| Definition(Some(*k))).collect()), all) });
        if !save_list(name, mine, last) {
            let now = set_list(name);
            if now != *last { *mine.holds().borrow_mut() = now.iter().map(|k| Definition(Some(*k))).collect(); *last = now; }
        }
        mine.clone()
    })
}
fn save_list(name: &str, mine: &List<Definition>, last: &mut Vec<i32>) -> bool {
    if mine.holds().borrow().iter().filter_map(|d| d.0).eq(last.iter().copied()) { return false; }
    *last = mine.all().iter().filter_map(|d| d.0).collect(); change_list(name, last); true
}
/// Once a tick.
pub fn save_lists() { LISTS.with(|l| l.borrow_mut().iter_mut().for_each(|(name, (mine, last))| { save_list(name, mine, last); })) }

/// `ModPacket`. Alone nobody is there to get it.
#[derive(Clone, Default)]
pub struct Packet(Rc<RefCell<Vec<u8>>>);
impl Packet {
    pub fn new() -> Packet { Packet::default() }
    pub fn write(&self, v: impl Wire) { v.put(&mut self.0.borrow_mut()) }
    pub fn send(&self, to: i32, except: i32) {
        let b = self.0.borrow();
        match of_world(world::SIDE) as i32 {
            world::JOINED => send_to(-1, &b),
            world::SERVER if to >= 0 => send_to(to, &b),
            world::SERVER => players().filter(|p| p.0 != except && p.active()).for_each(|p| send_to(p.0, &b)),
            _ => {}
        }
    }
}
/// `BinaryReader` of what a packet brought.
#[derive(Clone, Default)]
pub struct Reader(Rc<(Vec<u8>, Cell<usize>)>);
impl Reader {
    pub fn heard() -> Reader { Reader(Rc::new((heard(), Cell::new(0)))) }
    /// What follows a command.
    pub fn heard_text() -> Str { Str::of(&String::from_utf8_lossy(&heard())) }
    pub fn read<T: Wire>(&self) -> T { T::take(self) }
    fn bytes(&self, n: usize) -> &[u8] { let at = self.0 .1.get(); self.0 .1.set(at + n); self.0 .0.get(at..at + n).expect("a packet that is too short") }
}
/// As `BinaryWriter` writes it.
pub trait Wire { fn put(&self, to: &mut Vec<u8>); fn take(r: &Reader) -> Self; }
macro_rules! wire { ($($t:ty)*) => { $(impl Wire for $t { fn put(&self, to: &mut Vec<u8>) { to.extend(self.to_le_bytes()) } fn take(r: &Reader) -> $t { <$t>::from_le_bytes(r.bytes(std::mem::size_of::<$t>()).try_into().unwrap()) } })* }; }
wire! { i8 u8 i16 u16 i32 u32 i64 u64 f32 f64 }
impl Wire for bool { fn put(&self, to: &mut Vec<u8>) { to.push(*self as u8) } fn take(r: &Reader) -> bool { u8::take(r) != 0 } }
impl Wire for V2 { fn put(&self, to: &mut Vec<u8>) { self.0.put(to); self.1.put(to) } fn take(r: &Reader) -> V2 { let x = r.read(); V2(x, r.read()) } }
impl Wire for Pt { fn put(&self, to: &mut Vec<u8>) { self.0.put(to); self.1.put(to) } fn take(r: &Reader) -> Pt { let x = r.read(); Pt(x, r.read()) } }
impl Wire for Str {
    fn put(&self, to: &mut Vec<u8>) { let b = self.text().as_bytes(); let mut n = b.len(); while n > 127 { to.push(n as u8 | 128); n >>= 7; } to.push(n as u8); to.extend(b) }
    fn take(r: &Reader) -> Str { let (mut n, mut by) = (0usize, 0); loop { let b: u8 = r.read(); n |= ((b & 127) as usize) << by; by += 7; if b < 128 { break } } Str::of(&String::from_utf8_lossy(r.bytes(n))) }
}

/// A line in the chat of the one who plays here.
pub fn say(t: impl Show, c: Rgb) { if of_world(world::SIDE) != 2.0 { announce(&t.show(), [c.0 as i32, c.1 as i32, c.2 as i32]) } }
/// What stands in the place of a tile that is struck: 1 it only cracks, 2 only dust and sound, 4 it leaves nothing.
pub fn how(fail: bool, effect_only: bool, no_item: bool) -> i32 { fail as i32 | (effect_only as i32) << 1 | (no_item as i32) << 2 }
/// `Player.inventory` and `Player.armor`.
pub fn carried(p: Player) -> List<Item> { List::of((0..=58).map(|i| Item::of(p, i)).collect()) }
pub fn worn(p: Player) -> List<Item> { List::of((60..80).map(|i| Item::of(p, i)).collect()) }
/// `Player.bank` to `bank4`, 40 places each.
pub fn in_bank(p: Player, which: i32, place: i32) -> Item { Item(100_000 + p.0 * 4000 + which * 1000 + place) }
pub fn banked(p: Player, which: i32) -> List<Item> { List::of((0..40).map(|i| in_bank(p, which, i)).collect()) }
pub fn world_items() -> impl Iterator<Item = Item> { (0..400).map(Item) }
pub fn is_air(i: Item) -> bool { i.whole(item::KIND) <= 0 || i.whole(item::STACK) <= 0 }
pub fn in_world(x: i32, y: i32, edge: i32) -> bool { x >= edge && y >= edge && (x as f32) < of_world(world::WIDTH) - edge as f32 && (y as f32) < of_world(world::HEIGHT) - edge as f32 }
/// `WorldGen.SolidTile` counts neither what is actuated nor what is only solid from above; with a slope it is `SolidOrSlopedTile`.
pub fn solid_or_sloped(t: Tile) -> bool { t.is(tile::HAS) && !t.is(tile::ACTUATED) && is_so("Main.tileSolid", t.whole(tile::KIND)) && !is_so("Main.tileSolidTop", t.whole(tile::KIND)) }
/// 0 whole, 1 half, 2 to 5 the slopes.
pub fn shape(t: Tile) -> i32 { if t.is(tile::HALF) { 1 } else { match t.whole(tile::SLOPE) { 0 => 0, n => n + 1 } } }
