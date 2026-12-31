//! What `src/Things.cs` writes for: classes as values, clocks, what a mod writes down (`TagCompound`), items that lie nowhere, and what windows ask of vanilla's.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use trs_mod::numbers::{item, player, player_list, world};

/// `System.Type`: the translator gives each class it is asked of a number; 0 is none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kin(pub i32);
impl Nul for Kin { fn null() -> Kin { Kin(0) } fn is_null(&self) -> bool { self.0 == 0 } }
impl Hashed for Kin { fn print(&self) -> u64 { self.0 as u64 } }

/// `Dictionary.Enumerator` and its like: what was there when it began.
#[derive(Clone)]
pub struct Turn<T>(Rc<(Vec<T>, Cell<usize>)>);
impl<T: Clone> Turn<T> {
    pub fn of(v: Vec<T>) -> Turn<T> { Turn(Rc::new((v, Cell::new(0)))) }
    pub fn move_next(&self) -> bool { let n = self.0 .1.get(); self.0 .1.set(n + 1); n < self.0 .0.len() }
    #[track_caller]
    pub fn current(&self) -> T { self.0 .0[self.0 .1.get() - 1].clone() }
}
impl<T: Clone> Default for Turn<T> { fn default() -> Turn<T> { Turn::of(vec![]) } }
impl<T: Clone + Default> List<T> {
    /// `Array.Resize`: another one, with as much of this as fits.
    pub fn resized(&self, n: i32) -> List<T> { let mut v = if self.is_null() { vec![] } else { self.all() }; v.resize(n.max(0) as usize, T::default()); List::of(v) }
}

// ---- Clocks

/// `TimeSpan`, in ten millionths of a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Time(pub i64);
impl Hashed for Time { fn print(&self) -> u64 { self.0 as u64 } }
impl Nul for Time { fn null() -> Time { Time(0) } fn is_null(&self) -> bool { false } }
impl Time {
    pub fn of(d: i32, h: i32, m: i32, s: i32, ms: i32) -> Time { Time(((((d as i64 * 24 + h as i64) * 60 + m as i64) * 60 + s as i64) * 1000 + ms as i64) * 10_000) }
    pub fn seconds(self) -> f64 { self.0 as f64 / 1e7 }
    /// Days, hours, minutes, seconds, thousandths.
    pub fn parts(self) -> (i32, i32, i32, i32, i32) { let s = self.0 / 10_000_000; ((s / 86400) as i32, (s / 3600 % 24) as i32, (s / 60 % 60) as i32, (s % 60) as i32, (self.0 / 10_000 % 1000) as i32) }
    /// `hh\:mm\:ss\.ff`.
    pub fn told(self, how: &Str) -> Str {
        let (p, all) = (self.parts(), how.or_empty().chars().collect::<Vec<_>>()); let (mut r, mut i) = (String::new(), 0);
        while i < all.len() {
            let c = all[i]; if c == '\\' { r.extend(all.get(i + 1)); i += 2; continue }
            let n = all[i..].iter().take_while(|x| **x == c).count(); let v = match c { 'd' => p.0, 'h' => p.1, 'm' => p.2, 's' => p.3, _ => 0 }.abs();
            match c { 'd' | 'h' | 'm' | 's' => r += &format!("{v:0n$}"), 'f' => r += &format!("{:07}", (self.0 % 10_000_000).abs())[..n.min(7)], _ => r.extend(&all[i..i + n]) }
            i += n;
        }
        Str::of(&r)
    }
}
/// `Stopwatch`: it goes by the steps of the game, of which there are sixty a second.
#[derive(Clone, Default)]
pub struct Watch(Option<Rc<Cell<(f64, Option<f64>)>>>);
impl Nul for Watch { fn null() -> Watch { Watch(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl PartialEq for Watch { fn eq(&self, b: &Watch) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }
impl Watch {
    pub fn new() -> Watch { Watch(Some(Rc::default())) }
    fn it(&self) -> &Cell<(f64, Option<f64>)> { self.0.as_ref().expect("a clock that is null") }
    fn now() -> f64 { of_world(world::TICKS) as f64 }
    fn went(&self) -> f64 { let (had, since) = self.it().get(); had + since.map_or(0.0, |s| (Watch::now() - s).max(0.0)) }
    pub fn elapsed(&self) -> Time { Time((self.went() / 60.0 * 1e7) as i64) }
    pub fn runs(&self) -> bool { self.it().get().1.is_some() }
    pub fn start(&self) { if !self.runs() { self.it().set((self.it().get().0, Some(Watch::now()))) } }
    pub fn stop(&self) { self.it().set((self.went(), None)) }
    pub fn reset(&self) { self.it().set((0.0, None)) }
    pub fn restart(&self) { self.it().set((0.0, Some(Watch::now()))) }
}

// ---- What is written down

#[derive(Clone)]
pub enum Said { Whole(i64), Part(f64), Text(String), List(Vec<Said>), Tag(Tag) }
/// `TagCompound`: names with what stands under them.
#[derive(Clone, Default)]
pub struct Tag(Option<Rc<RefCell<Vec<(String, Said)>>>>);
impl Nul for Tag { fn null() -> Tag { Tag(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl PartialEq for Tag { fn eq(&self, b: &Tag) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }
pub trait Kept1: Sized { fn said(&self) -> Said; fn heard(s: &Said) -> Option<Self>; }
macro_rules! kept { ($($t:ty)*) => { $(impl Kept1 for $t { fn said(&self) -> Said { Said::Whole(*self as i64) } fn heard(s: &Said) -> Option<$t> { match s { Said::Whole(n) => Some(*n as $t), Said::Part(n) => Some(*n as $t), _ => None } } })* }; }
kept! { i8 u8 i16 u16 i32 u32 i64 u64 }
macro_rules! kept_part { ($($t:ty)*) => { $(impl Kept1 for $t { fn said(&self) -> Said { Said::Part(*self as f64) } fn heard(s: &Said) -> Option<$t> { match s { Said::Whole(n) => Some(*n as $t), Said::Part(n) => Some(*n as $t), _ => None } } })* }; }
kept_part! { f32 f64 }
impl Kept1 for bool { fn said(&self) -> Said { Said::Whole(*self as i64) } fn heard(s: &Said) -> Option<bool> { i64::heard(s).map(|n| n != 0) } }
impl Kept1 for Str { fn said(&self) -> Said { Said::Text(self.or_empty().to_string()) } fn heard(s: &Said) -> Option<Str> { if let Said::Text(t) = s { Some(Str::of(t)) } else { None } } }
impl Kept1 for Tag { fn said(&self) -> Said { Said::Tag(self.clone()) } fn heard(s: &Said) -> Option<Tag> { if let Said::Tag(t) = s { Some(t.clone()) } else { None } } }
impl Kept1 for Time { fn said(&self) -> Said { Said::Whole(self.0) } fn heard(s: &Said) -> Option<Time> { i64::heard(s).map(Time) } }
impl<T: Kept1 + Clone> Kept1 for List<T> { fn said(&self) -> Said { Said::List(if self.is_null() { vec![] } else { self.all().iter().map(T::said).collect() }) } fn heard(s: &Said) -> Option<List<T>> { if let Said::List(l) = s { Some(List::of(l.iter().filter_map(T::heard).collect())) } else { None } } }
impl Kept1 for V2 { fn said(&self) -> Said { Said::List(vec![self.0.said(), self.1.said()]) } fn heard(s: &Said) -> Option<V2> { List::<f32>::heard(s).filter(|l| l.count() == 2).map(|l| V2(l.at(0), l.at(1))) } }
impl Kept1 for Pt { fn said(&self) -> Said { Said::List(vec![self.0.said(), self.1.said()]) } fn heard(s: &Said) -> Option<Pt> { List::<i32>::heard(s).filter(|l| l.count() == 2).map(|l| Pt(l.at(0), l.at(1))) } }
/// By its name: the numbers of what mods bring are not the same every time.
impl Kept1 for Item {
    fn said(&self) -> Said { let t = Tag::new(); if !self.is_null() && !is_air(*self) { t.put("item", Str::of(&name_of(names::ITEM, self.kind(), true))); t.put("stack", self.whole(item::STACK)); t.put("prefix", self.whole(item::PREFIX)); } t.said() }
    fn heard(s: &Said) -> Option<Item> {
        let (t, i) = (Tag::heard(s)?, loose_item()); let name = t.get::<Str>("item"); if name.is_empty() { return Some(i) }
        let kind = facts(&format!("number:{}", name.or_empty()), names::ITEM).first().copied().unwrap_or(0); if kind > 0 { facts(&format!("becomes:{kind}:{}:{}", t.get::<i32>("stack"), t.get::<i32>("prefix")), i.0); } Some(i)
    }
}
impl Tag {
    pub fn new() -> Tag { Tag(Some(Rc::default())) }
    fn it(&self) -> &RefCell<Vec<(String, Said)>> { self.0.as_ref().expect("a TagCompound that is null") }
    pub fn put(&self, name: &str, v: impl Kept1) { let v = v.said(); let mut all = self.it().borrow_mut(); match all.iter_mut().find(|x| x.0 == name) { Some(x) => x.1 = v, None => all.push((name.to_string(), v)) } }
    pub fn has(&self, name: &str) -> bool { self.it().borrow().iter().any(|x| x.0 == name) }
    pub fn remove(&self, name: &str) -> bool { let mut all = self.it().borrow_mut(); let n = all.len(); all.retain(|x| x.0 != name); all.len() < n }
    /// As tModLoader: what is not there is nothing, 0 or an empty list.
    pub fn get<T: Kept1 + Default + Empty1>(&self, name: &str) -> T { self.it().borrow().iter().find(|x| x.0 == name).and_then(|x| T::heard(&x.1)).unwrap_or_else(T::empty) }
    pub fn told(&self) -> String { let mut b = String::new(); tell_tag(self, &mut b); b }
    pub fn read(text: &str) -> Tag { let mut t = text; read_said(&mut t).as_ref().and_then(Tag::heard).unwrap_or_else(Tag::new) }
}
/// What stands for a thing that is not there.
pub trait Empty1 { fn empty() -> Self; }
macro_rules! empty { ($($t:ty)*) => { $(impl Empty1 for $t { fn empty() -> $t { Default::default() } })* }; }
empty! { i8 u8 i16 u16 i32 u32 i64 u64 f32 f64 bool Str V2 Pt Time }
impl Empty1 for Tag { fn empty() -> Tag { Tag::new() } }
impl Empty1 for Item { fn empty() -> Item { loose_item() } }
impl<T: Clone> Empty1 for List<T> { fn empty() -> List<T> { List::new() } }
// `i12;` `f<bits>;` `t<bytes>:text` `l<count>:` and `g<count>:`, with each name as a text.
fn tell_text(t: &str, b: &mut String) { *b += &format!("t{}:{t}", t.len()) }
fn tell_tag(t: &Tag, b: &mut String) { let all = t.it().borrow(); *b += &format!("g{}:", all.len()); for (n, v) in all.iter() { tell_text(n, b); tell_said(v, b); } }
fn tell_said(s: &Said, b: &mut String) {
    match s { Said::Whole(n) => *b += &format!("i{n};"), Said::Part(n) => *b += &format!("f{};", n.to_bits()), Said::Text(t) => tell_text(t, b), Said::List(l) => { *b += &format!("l{}:", l.len()); l.iter().for_each(|v| tell_said(v, b)) } Said::Tag(t) if t.is_null() => *b += "g0:", Said::Tag(t) => tell_tag(t, b) }
}
fn read_said(t: &mut &str) -> Option<Said> {
    let kind = t.chars().next()?; let end = t.find([';', ':'])?; let n = t.get(1..end)?; *t = &t[end + 1..];
    Some(match kind {
        'i' => Said::Whole(n.parse().ok()?), 'f' => Said::Part(f64::from_bits(n.parse().ok()?)), 't' => { let n: usize = n.parse().ok()?; let v = t.get(..n)?.to_string(); *t = &t[n..]; Said::Text(v) }
        'l' => { let mut l = vec![]; for _ in 0..n.parse::<usize>().ok()? { l.push(read_said(t)?) } Said::List(l) }
        'g' => { let mut l = vec![]; for _ in 0..n.parse::<usize>().ok()? { let Said::Text(name) = read_said(t)? else { return None }; l.push((name, read_said(t)?)) } Said::Tag(Tag(Some(Rc::new(RefCell::new(l))))) }
        _ => return None,
    })
}

// ---- Items

/// `Main.mouseItem`.
pub fn pointer_item() -> Item { Item(1_999_999) }
/// `new Item()` that is kept.
pub fn loose_item() -> Item { Item(facts("loose", 0).first().copied().unwrap_or(-1)) }
thread_local! { static ROUND: RefCell<(Vec<Item>, usize)> = const { RefCell::new((Vec::new(), 0)) }; }
/// One that is only for now: of these there is a round of so many, and the oldest is taken again.
pub fn passing_item() -> Item {
    const MOST: usize = 2048;
    ROUND.with(|r| { let mut r = r.borrow_mut(); if r.0.len() < MOST { let i = loose_item(); r.0.push(i); return i } let i = r.0[r.1]; r.1 = (r.1 + 1) % MOST; becomes(i, 0); i })
}
/// `SetDefaults` and, with 0, `TurnToAir`. One that lies in the world only goes.
pub fn becomes(i: Item, kind: i32) { if (0..1000).contains(&i.0) { if kind <= 0 { i.put(item::STACK, 0) } } else { facts(&format!("becomes:{kind}:1:0"), i.0); } }
pub fn like_item(i: Item) -> Item { let n = passing_item(); facts(&format!("like:{}", i.0), n.0); n }
/// `Main.mouseItem = x`, `player.inventory[n] = x`.
pub fn lay_item(to: Item, i: Item) { if to != i { if i.is_null() { becomes(to, 0) } else { facts(&format!("like:{}", i.0), to.0); } } }
pub fn swap_items(a: Item, b: Item) { if a != b { facts(&format!("swap:{}", b.0), a.0); } }
pub fn room_for(p: Player, i: Item) -> bool { facts(&format!("room:{}", i.0), p.0).first() == Some(&1) }
/// `Main.HoverItem = x`.
pub fn hover_item(i: Item) { if !i.is_null() && !is_air(i) { hint_of_item(i.kind(), i.whole(item::STACK)) } }

// ---- What windows ask

pub fn of_mount(kind: i32, at: usize) -> i32 { facts("mount", kind).get(at).copied().unwrap_or(0) }
pub fn count_buffs(p: Player) -> i32 { (0..44).take_while(|b| p.in_list(player_list::BUFF_TYPE, *b) > 0.0).count() as i32 }
/// `Main.CloseNPCChatOrSign`.
pub fn close_talk() { let p = Player(me()); if p.whole(player::TALK_NPC) >= 0 { facts("talk:-1", p.0); } if p.whole(player::SIGN) >= 0 { facts("sign:-1", p.0); } }
/// A setting the code changes: it counts at once, and stays with `save_settings`.
pub fn change_setting(name: &str, v: f32) { facts(&format!("setting:{name}"), v.to_bits() as i32); }
pub fn save_settings() { facts("settings", 0); }
/// `Utils.WordwrapString`: at most `most` lines, null where there is none, and the number of the last one.
pub fn wrapped(f: Font, t: &Str, wide: f32, most: i32) -> (List<Str>, i32) {
    let mut lines: Vec<String> = vec![]; let width = |s: &str| size_with(f, &Str::of(s)).0;
    for part in t.or_empty().split('\n') {
        let mut line = String::new();
        for word in part.split(' ') { let with = if line.is_empty() { word.to_string() } else { format!("{line} {word}") }; if line.is_empty() || width(&with) <= wide { line = with } else { lines.push(std::mem::replace(&mut line, word.to_string())) } }
        lines.push(line);
    }
    lines.truncate(most.max(1) as usize); let last = lines.len() as i32 - 1; let mut all: Vec<Str> = lines.iter().map(|l| Str::of(l)).collect(); all.resize(most.max(1) as usize, Str::null()); (List::of(all), last)
}
/// `N0`: with a comma between thousands.
pub fn grouped(v: f64, n: usize) -> Str {
    let t = places(v, n).show(); let (sign, t) = t.strip_prefix('-').map_or(("", t.as_str()), |t| ("-", t)); let whole = t.find('.').unwrap_or(t.len());
    let mut r = String::from(sign); for (i, c) in t.chars().enumerate() { if i > 0 && i < whole && (whole - i) % 3 == 0 { r.push(',') } r.push(c) } Str::of(&r)
}

// ---- What windows draw

/// Which of vanilla's letters (`letters_in`), and how large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font(pub i32, pub f32);
impl Default for Font { fn default() -> Font { Font(1, 1.0) } }
impl Nul for Font { fn null() -> Font { Font(-1, 1.0) } fn is_null(&self) -> bool { self.0 < 0 } }
impl Font { pub fn line(&self) -> i32 { (size_in_font(self.0.max(0), "Hg").1 * self.1).round() as i32 } }
pub fn own_font(all: &[(&str, f32)], name: &Str) -> Font { let high = all.iter().find(|f| name.or_empty().ends_with(f.0)).map_or(28.0, |f| f.1); Font(1, high / size_in_font(1, "Hg").1.max(1.0)) }
pub fn size_with(f: Font, t: &Str) -> V2 { let s = if f.0 == 1 { size_of_text(t.or_empty()) } else { size_in_font(f.0.max(0), t.or_empty()) }; V2(s.0 * f.1, s.1 * f.1) }
/// A picture by its name, of those that may be meant.
pub fn by_name(all: &[(&str, Pic)], name: &Str) -> Pic { all.iter().find(|p| p.0 == name.or_empty()).map_or(Pic("", 0, 0), |p| p.1) }
/// One of vanilla's: how large it is the game says.
pub fn vanilla_pic(name: &str) -> Pic {
    thread_local! { static ALL: RefCell<std::collections::HashMap<String, Pic>> = RefCell::default(); }
    ALL.with(|a| *a.borrow_mut().entry(name.to_string()).or_insert_with(|| { let (w, h) = size_of_picture(name); Pic(Box::leak(name.to_string().into_boxed_str()), w as i32, h as i32) }))
}
pub fn item_text(all: Rc<Vec<(i32, &'static str, &'static str)>>, kind: i32, what: &Str) -> Str { all.iter().find(|t| t.0 == kind && t.1 == what.or_empty()).map_or(Str::of(""), |t| Str::of(t.2)) }
impl Str { pub fn bytes(&self) -> List<u8> { List::of(self.text().bytes().collect()) }
    /// The letter at a place.
    #[track_caller]
    pub fn unit(&self, n: i32) -> char { self.text().chars().nth(n as usize).expect("IndexOutOfRangeException: a letter behind the end") } }
/// `TileObjectData`: how wide and high; vanilla's own are not known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan(pub i32, pub i32);
impl Nul for Plan { fn null() -> Plan { Plan(0, 0) } fn is_null(&self) -> bool { self.0 == 0 } }
pub fn plan(all: Rc<Vec<(i32, Plan)>>, kind: i32) -> Plan { all.iter().find(|p| p.0 == kind).map_or(Plan(0, 0), |p| p.1) }
pub fn item_said(i: Item) -> Tag { Tag::heard(&i.said()).unwrap_or_else(Tag::new) }
pub fn item_told(t: Tag) -> Item { Item::heard(&t.said()).unwrap_or_else(loose_item) }

/// One of the round that is kept after all: another takes its place there.
pub fn kept_item(i: Item) -> Item { if i.0 >= 2_000_000 { ROUND.with(|r| { let mut r = r.borrow_mut(); if let Some(n) = r.0.iter().position(|x| *x == i) { r.0[n] = loose_item() } }) } i }
