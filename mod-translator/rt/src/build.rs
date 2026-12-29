//! What mods make worlds with: tModLoader's `WorldUtils.Gen` with its shapes, conditions and steps, the list of protected places, chests, veins and tunnels.
//! A step passes each place on to the next one; one that refuses a place answers false (true after `IgnoreFailures`).

use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use trs_mod::numbers::{build as how, tile, world};

fn at(x: i32, y: i32) -> Tile { Tile::at(x, y) }
fn has(x: i32, y: i32) -> bool { at(x, y).is(tile::HAS) }
fn kind(x: i32, y: i32) -> i32 { at(x, y).whole(tile::KIND) }
/// Up, right, left, down, and the four corners.
const AROUND: [(i32, i32); 8] = [(0, -1), (1, 0), (-1, 0), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

macro_rules! shared { ($($t:ident $of:ident;)*) => { $(
    #[derive(Clone, Default)]
    pub struct $t(Option<Rc<$of>>);
    impl Nul for $t { fn null() -> Self { $t(None) } fn is_null(&self) -> bool { self.0.is_none() } }
    impl PartialEq for $t { fn eq(&self, b: &Self) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }
    impl $t { fn it(&self) -> &$of { self.0.as_ref().expect("a part of the making of worlds that is null") } }
)* }; }
shared! { Points PointsIn; Step StepIn; When WhenIn; Shape ShapeIn; Search SearchIn; }

// ---- Points

/// `ShapeData`: places by their distance from the origin, in the order they came.
#[derive(Default)]
pub struct PointsIn { all: RefCell<Vec<Option<(i32, i32)>>>, place: RefCell<HashMap<(i32, i32), usize>> }
impl Points {
    pub fn new() -> Points { Points(Some(Rc::default())) }
    pub fn copy(&self) -> Points { let p = Points::new(); p.join(self, Pt(0, 0), Pt(0, 0)); p }
    pub fn add(&self, x: i32, y: i32) { let p = self.it(); let mut all = p.all.borrow_mut(); p.place.borrow_mut().entry((x, y)).or_insert_with(|| { all.push(Some((x, y))); all.len() - 1 }); }
    pub fn remove(&self, x: i32, y: i32) { let p = self.it(); if let Some(i) = p.place.borrow_mut().remove(&(x, y)) { p.all.borrow_mut()[i] = None } }
    pub fn holds(&self, x: i32, y: i32) -> bool { self.it().place.borrow().contains_key(&(x, y)) }
    pub fn clear(&self) { let p = self.it(); p.all.borrow_mut().clear(); p.place.borrow_mut().clear(); }
    pub fn count(&self) -> i32 { self.it().place.borrow().len() as i32 }
    pub fn all(&self) -> Vec<(i32, i32)> { self.it().all.borrow().iter().flatten().copied().collect() }
    pub fn join(&self, b: &Points, own: Pt, other: Pt) { b.all().into_iter().for_each(|(x, y)| self.add(other.0 - own.0 + x, other.1 - own.1 + y)) }
    pub fn less(&self, b: &Points, own: Pt, other: Pt) { b.all().into_iter().for_each(|(x, y)| self.remove(other.0 - own.0 + x, other.1 - own.1 + y)) }
    pub fn bounds(of: Pt, all: &[Points]) -> Rect {
        let p: Vec<_> = all.iter().flat_map(|p| p.all()).collect(); let (x, y) = (p.iter().map(|p| p.0), p.iter().map(|p| p.1));
        let (l, r, t, b) = (x.clone().min().unwrap_or(0), x.max().unwrap_or(0), y.clone().min().unwrap_or(0), y.max().unwrap_or(0)); Rect(l + of.0, t + of.1, r - l, b - t)
    }
}

// ---- Steps

type Does = Box<dyn Fn(&Step, Pt, i32, i32) -> bool>;
pub struct StepIn { does: Does, next: RefCell<Step>, out: RefCell<Points>, lenient: Cell<bool> }
thread_local! { static NOW: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) }; static OF: RefCell<Vec<Shape>> = const { RefCell::new(Vec::new()) }; }
/// `UnitApply` and `Fail` in a step a mod wrote itself.
pub fn passed_on(of: Pt, x: i32, y: i32) -> bool { let s = NOW.with_borrow(|n| n.last().cloned()).unwrap_or_default(); s.on(of, x, y) }
pub fn failed() -> bool { NOW.with_borrow(|n| n.last().is_some_and(|s| s.it().lenient.get())) }
fn all(does: impl Fn(i32, i32) + 'static) -> Step { Step::new(move |s, of, x, y| { does(x, y); s.on(of, x, y) }) }
fn only(which: impl Fn(Pt, i32, i32) -> bool + 'static) -> Step { Step::new(move |s, of, x, y| if which(of, x, y) { s.on(of, x, y) } else { s.fail() }) }
impl Step {
    fn new(does: impl Fn(&Step, Pt, i32, i32) -> bool + 'static) -> Step { Step(Some(Rc::new(StepIn { does: Box::new(does), next: Default::default(), out: Default::default(), lenient: Cell::new(false) }))) }
    pub fn own(does: impl Fn(Pt, i32, i32) -> bool + 'static) -> Step { Step::new(move |s, of, x, y| { NOW.with_borrow_mut(|n| n.push(s.clone())); let r = does(of, x, y); NOW.with_borrow_mut(|n| n.pop()); r }) }
    pub fn apply(&self, of: Pt, x: i32, y: i32) -> bool { (self.it().does)(self, of, x, y) }
    fn on(&self, of: Pt, x: i32, y: i32) -> bool {
        let s = self.it(); let (out, next) = (s.out.borrow().clone(), s.next.borrow().clone());
        if !out.is_null() { out.add(x - of.0, y - of.1) } next.is_null() || next.apply(of, x, y)
    }
    fn fail(&self) -> bool { self.it().lenient.get() }
    pub fn output(&self, to: Points) -> Step { *self.it().out.borrow_mut() = to; self.clone() }
    pub fn lenient(&self) -> Step { self.it().lenient.set(true); self.clone() }
    pub fn chain(all: List<Step>) -> Step { let all = all.all(); all.windows(2).for_each(|w| *w[0].it().next.borrow_mut() = w[1].clone()); all.first().cloned().unwrap_or_default() }
    pub fn going_on(of: Step) -> Step { Step::new(move |s, o, x, y| { of.apply(o, x, y); s.on(o, x, y) }) }

    pub fn blank() -> Step { all(|_, _| ()) }
    pub fn counts(n: Held<i32>) -> Step { all(move |_, _| n.set(n.get() + 1)) }
    pub fn clear() -> Step { all(|x, y| { empty(x, y); at(x, y).put(tile::WALL, 0); at(x, y).put(tile::LIQUID, 0) }) }
    pub fn clear_tile(near: bool) -> Step { all(move |x, y| clear_tile(x, y, near)) }
    pub fn clear_wall(near: bool) -> Step { all(move |x, y| clear_wall(x, y, near)) }
    pub fn half(on: bool) -> Step { all(move |x, y| at(x, y).put(tile::HALF, on)) }
    pub fn set_tile(kind: i32, frame: bool, near: bool, clear: bool) -> Step { all(move |x, y| { let t = at(x, y); if clear { wipe(x, y) } t.put(tile::HAS, true); t.put(tile::KIND, kind); if frame { framed(x, y, near) } }) }
    pub fn set_wall(kind: i32, frame: bool, clear: bool) -> Step { all(move |x, y| { if clear { wipe(x, y) } at(x, y).put(tile::WALL, kind); if frame { build(how::FRAME_WALL, x, y, 0, 0, 0); } }) }
    pub fn set_keeping_wall(kind: i32, frame: bool, near: bool) -> Step { all(move |x, y| { let t = at(x, y); let w = t.whole(tile::WALL); wipe(x, y); t.put(tile::HAS, true); t.put(tile::KIND, kind); t.put(tile::WALL, w); if frame { framed(x, y, near) } }) }
    pub fn slope(n: i32) -> Step { all(move |x, y| { build(how::SLOPE, x, y, n, 0, 0); }) }
    pub fn paint(color: i32) -> Step { all(move |x, y| if color != 0 { at(x, y).put(tile::COLOR, color) }) }
    pub fn place_tile(kind: i32, style: i32) -> Step { all(move |x, y| { build(how::PUT, x, y, kind, style, 0); }) }
    pub fn place_wall(kind: i32) -> Step { all(move |x, y| { at(x, y).put(tile::WALL, kind); build(how::FRAME_WALL, x, y, 0, 0, 0); }) }
    pub fn liquid(kind: i32, much: i32) -> Step { all(move |x, y| { at(x, y).put(tile::LIQUID_KIND, kind); at(x, y).put(tile::LIQUID, much) }) }
    pub fn swap_solid(kind: i32) -> Step { only(move |_, x, y| { let yes = is_solid(x, y); if yes { let t = at(x, y); t.put(tile::HAS, true); t.put(tile::KIND, kind); t.put(tile::SLOPE, 0); t.put(tile::HALF, false) } yes }) }
    pub fn frames(near: bool) -> Step { all(move |x, y| framed(x, y, near)) }
    pub fn smooth(near: bool) -> Step { all(move |x, y| { build(how::SMOOTH, x, y, near as i32, 0, 0); }) }

    pub fn expand(a: i32, b: i32) -> Step { Step::new(move |s, of, x, y| spread(s, of, x, y, (-a, a), (-b, b))) }
    pub fn blotches(left: i32, up: i32, right: i32, down: i32, chance: f64) -> Step {
        Step::new(move |s, of, x, y| { next_double(); if next_double() >= chance { return s.on(of, x, y) } let (a, b) = (between(1 - left, 1), random_below(right)); let (c, d) = (between(1 - up, 1), random_below(down)); spread(s, of, x, y, (a, b), (c, d)) })
    }
    pub fn dither_out(inner: f64, outer: f64) -> Step { only(move |of, x, y| { let (a, b) = ((x - of.0) as f64, (y - of.1) as f64); next_double() > (((a * a + b * b).sqrt() - inner) / (outer - inner)).clamp(0.0, 1.0) }) }
    pub fn dither(fails: f64) -> Step { only(move |_, _, _| next_double() >= fails) }
    pub fn in_shape(p: Points, yes: bool) -> Step { only(move |of, x, y| p.holds(x - of.0, y - of.1) == yes) }
    pub fn when(all: List<When>) -> Step { only(move |_, x, y| all.all().iter().fold(true, |a, w| w.valid(x, y) && a)) }
    pub fn only_walls(l: List<i32>) -> Step { only(move |_, x, y| l.all().contains(&at(x, y).whole(tile::WALL))) }
    pub fn skip_walls(l: List<i32>) -> Step { only(move |_, x, y| !l.all().contains(&at(x, y).whole(tile::WALL))) }
    pub fn only_tiles(l: List<i32>) -> Step { only(move |_, x, y| has(x, y) && l.all().contains(&kind(x, y))) }
    pub fn skip_tiles(l: List<i32>) -> Step { only(move |_, x, y| !(has(x, y) && l.all().contains(&kind(x, y)))) }
    pub fn touching(corners: bool, l: List<i32>, yes: bool) -> Step { only(move |_, x, y| AROUND[..if corners { 8 } else { 4 }].iter().any(|(a, b)| has(x + a, y + b) && l.all().contains(&kind(x + a, y + b))) == yes) }
    pub fn touching_air(corners: bool) -> Step { only(move |_, x, y| AROUND[..if corners { 8 } else { 4 }].iter().any(|(a, b)| !has(x + a, y + b))) }
    pub fn has_liquid(much: i32, kind: i32) -> Step { only(move |_, x, y| { let (l, k) = (at(x, y).whole(tile::LIQUID), at(x, y).whole(tile::LIQUID_KIND)); (kind == -1 || kind == k) && (much == -1 && l != 0 || much == l) }) }
    pub fn no_liquid(kind: i32) -> Step { only(move |_, x, y| !(at(x, y).whole(tile::LIQUID) > 0 && (kind == -1 || kind == at(x, y).whole(tile::LIQUID_KIND)))) }
    pub fn above(h: i32, with: bool) -> Step { only(move |_, _, y| if with { y <= h } else { y < h }) }
    pub fn below(h: i32, with: bool) -> Step { only(move |_, _, y| if with { y >= h } else { y > h }) }
    pub fn is_empty() -> Step { only(|_, x, y| !has(x, y)) }
    pub fn solid(yes: bool) -> Step { only(move |_, x, y| solid_or_sloped(at(x, y)) == yes) }
    pub fn within(l: i32, r: i32, t: i32, b: i32) -> Step { only(move |of, x, y| x >= l + of.0 && x <= r + of.0 && y >= t + of.1 && y <= b + of.1) }
    pub fn offset(a: i32, b: i32) -> Step { Step::new(move |s, of, x, y| s.on(of, x + a, y + b)) }
    pub fn flip(a: bool, b: bool) -> Step { Step::new(move |s, of, x, y| s.on(of, if a { of.0 * 2 - x } else { x }, if b { of.1 * 2 - y } else { y })) }
    pub fn scale(n: i32) -> Step { Step::new(move |s, of, x, y| { let mut good = true; for i in 0..n { for j in 0..n { good &= s.on(of, (x - of.0) * 2 + i + of.0, (y - of.1) * 2 + j + of.1) } } good }) }
}
fn spread(s: &Step, of: Pt, x: i32, y: i32, a: (i32, i32), b: (i32, i32)) -> bool { let mut good = true; for i in a.0..=a.1 { for j in b.0..=b.1 { good &= s.on(of, x + i, y + j) } } good }
fn empty(x: i32, y: i32) { let t = at(x, y); t.put(tile::HAS, false); t.put(tile::KIND, 0); t.put(tile::FRAME_X, 0); t.put(tile::FRAME_Y, 0); t.put(tile::SLOPE, 0); t.put(tile::HALF, false); t.put(tile::COLOR, 0); }
fn wipe(x: i32, y: i32) { empty(x, y); at(x, y).put(tile::WALL, 0); at(x, y).put(tile::LIQUID, 0); }
pub fn framed(x: i32, y: i32, near: bool) { build(how::FRAME, x, y, 0, 0, 0); if near { AROUND[..4].iter().for_each(|(a, b)| { build(how::FRAME, x + a, y + b, 0, 0, 0); }) } }
pub fn clear_tile(x: i32, y: i32, near: bool) { empty(x, y); if near { AROUND[..4].iter().for_each(|(a, b)| { build(how::FRAME, x + a, y + b, 0, 0, 0); }) } }
pub fn clear_wall(x: i32, y: i32, near: bool) { at(x, y).put(tile::WALL, 0); if near { AROUND[..4].iter().for_each(|(a, b)| { build(how::FRAME_WALL, x + a, y + b, 0, 0, 0); }) } }

// ---- Conditions

pub struct WhenIn { is: Box<dyn Fn(i32, i32) -> bool>, not: Cell<bool>, area: Cell<(i32, i32, bool)> }
impl When {
    pub fn own(is: impl Fn(i32, i32) -> bool + 'static) -> When { When(Some(Rc::new(WhenIn { is: Box::new(is), not: Cell::new(false), area: Cell::new((0, 0, false)) }))) }
    pub fn valid(&self, x: i32, y: i32) -> bool {
        let w = self.it(); let (a, b, every) = w.area.get(); if (a, b) == (0, 0) { return (w.is)(x, y) != w.not.get() }
        let mut each = (x..x + a).flat_map(|i| (y..y + b).map(move |j| (i, j))); (if every { each.all(|(i, j)| (w.is)(i, j)) } else { each.any(|(i, j)| (w.is)(i, j)) }) != w.not.get()
    }
    pub fn not(&self) -> When { let w = self.it(); w.not.set(!w.not.get()); self.clone() }
    pub fn area(&self, a: i32, b: i32, every: bool) -> When { self.it().area.set((a, b, every)); self.clone() }
    pub fn is_tile(l: List<i32>) -> When { When::own(move |x, y| has(x, y) && l.all().contains(&kind(x, y))) }
    pub fn solid() -> When { When::own(|x, y| in_world(x, y, 10) && has(x, y) && is_so("Main.tileSolid", kind(x, y))) }
    pub fn lava() -> When { When::own(|x, y| at(x, y).whole(tile::LIQUID) > 0 && at(x, y).whole(tile::LIQUID_KIND) == 1) }
    pub fn plain(v: bool) -> When { When::own(move |_, _| v) }
    pub fn inside(edge: i32) -> When { When::own(move |x, y| in_world(x, y, edge)) }
}

// ---- Shapes

pub struct ShapeIn { goes: Box<dyn Fn(Pt, &mut dyn FnMut(i32, i32) -> bool) -> bool>, of_steps: Option<Box<dyn Fn(Pt, &Step) -> bool>>, out: RefCell<Points>, quits: Cell<bool> }
/// `UnitApply` in a shape a mod wrote itself.
pub fn shaped(step: &Step, of: Pt, x: i32, y: i32) -> bool { if let Some(s) = OF.with_borrow(|o| o.last().cloned()) { let out = s.it().out.borrow().clone(); if !out.is_null() { out.add(x - of.0, y - of.1) } } step.apply(of, x, y) }
fn half(r: i32, dy: f64) -> i32 { r.min((((r + 1) * (r + 1)) as f64 - dy * dy).sqrt() as i32) }
impl Shape {
    /// `goes` hands each place on, and stops when it is told so.
    fn new(goes: impl Fn(Pt, &mut dyn FnMut(i32, i32) -> bool) -> bool + 'static) -> Shape { Shape(Some(Rc::new(ShapeIn { goes: Box::new(goes), of_steps: None, out: Default::default(), quits: Cell::new(false) }))) }
    pub fn own(does: impl Fn(Pt, &Step) -> bool + 'static) -> Shape { Shape(Some(Rc::new(ShapeIn { goes: Box::new(|_, _| true), of_steps: Some(Box::new(does)), out: Default::default(), quits: Cell::new(false) }))) }
    pub fn output(&self, to: Points) -> Shape { *self.it().out.borrow_mut() = to; self.clone() }
    pub fn quits(&self, on: bool) -> Shape { self.it().quits.set(on); self.clone() }
    pub fn perform(&self, of: Pt, step: &Step) -> bool {
        let s = self.it(); if let Some(f) = &s.of_steps { OF.with_borrow_mut(|o| o.push(self.clone())); let r = f(of, step); OF.with_borrow_mut(|o| o.pop()); return r }
        let out = s.out.borrow().clone(); (s.goes)(of, &mut |x, y| { if !out.is_null() { out.add(x - of.0, y - of.1) } step.apply(of, x, y) || !s.quits.get() })
    }
    pub fn circle(across: i32, down: i32) -> Shape { Shape::new(move |of, to| { for y in -down..=down { let n = half(across, across as f64 / down as f64 * y as f64); for x in -n..=n { if !to(of.0 + x, of.1 + y) { return false } } } true }) }
    pub fn half_circle(r: i32, bottom: bool) -> Shape { Shape::new(move |of, to| { let (a, b, less) = if bottom { (0, r, -r) } else { (-r, 0, 0) }; for y in a..=b { let n = half(r, y as f64); for x in -n..=n { if !to(of.0 + x, of.1 + y + less) { return false } } } true }) }
    pub fn rectangle(r: Rect) -> Shape { Shape::new(move |of, to| { for x in r.0..r.0 + r.2 { for y in r.1..r.1 + r.3 { if !to(of.0 + x, of.1 + y) { return false } } } true }) }
    pub fn mound(wide: i32, high: i32) -> Shape { Shape::new(move |of, to| { let w = wide as f64; for x in -wide..=wide { let n = high.min((-((high + 1) as f64) / (w * w) * (x as f64 + w) * (x as f64 - w)) as i32); for y in 0..n { if !to(of.0 + x, of.1 - y) { return false } } } true }) }
    /// `ShapeRoot`.
    pub fn root(turn: f64, far: f64, first: f64, last: f64) -> Shape {
        Shape::new(move |of, to| {
            let (mut x, mut y, mut a, mut n) = (of.0 as f64, of.1 as f64, turn, 0.0); const DOWN: f64 = 1.5707963705062866; let between = |a: f64, b: f64, t: f64| a + (b - a) * t;
            while n < far * 0.85 {
                let t = n / far; let size = between(first, last, t) as i32; x += a.cos(); y += a.sin();
                a += next_float() as f64 - 0.5 + next_float() as f64 * (turn - DOWN) * 0.1 * (1.0 - t); let most = 2.0 * (1.0 - 0.5 * t); a = a * 0.4 + 0.45 * a.max(turn - most).min(turn + most) + between(turn, DOWN, t) * 0.15;
                for i in 0..size { for j in 0..size { if !to(x as i32 + i, y as i32 + j) { return false } } } n += 1.0;
            } true
        })
    }
    pub fn slime(r: i32, a: f64, b: f64) -> Shape {
        Shape::new(move |of, to| {
            let wide = |d: f64| (r as f64 * a).min(a * (((r + 1) * (r + 1)) as f64 - d * d).sqrt()) as i32;
            for y in -((r as f64 * b) as i32)..=0 { let n = wide(y as f64 / b); for x in -n..=n { if !to(of.0 + x, of.1 + y) { return false } } }
            for y in 1..=(r as f64 * b * 0.5) as i32 - 1 { let n = wide(y as f64 * (2.0 / b)); for x in -n..=n { if !to(of.0 + x, of.1 + y) { return false } } } true
        })
    }
    pub fn of_points(p: Points) -> Shape { Shape::new(move |of, to| p.all().into_iter().all(|(x, y)| to(of.0 + x, of.1 + y))) }
    pub fn outer(p: Points, corners: bool, with: bool) -> Shape {
        Shape::new(move |of, to| { for (x, y) in p.all() { if with && !to(of.0 + x, of.1 + y) { return false } for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)][..if corners { 8 } else { 4 }].iter() { if !p.holds(x + a, y + b) && !to(of.0 + x + a, of.1 + y + b) { return false } } } true })
    }
    pub fn inner(p: Points, corners: bool) -> Shape { Shape::new(move |of, to| p.all().into_iter().all(|(x, y)| AROUND[..if corners { 8 } else { 4 }].iter().all(|(a, b)| p.holds(x + a, y + b)) || to(of.0 + x, of.1 + y))) }
}

// ---- Searches

pub struct SearchIn { places: Box<dyn Fn(Pt) -> Vec<Pt>>, when: RefCell<List<When>>, every: Cell<bool> }
pub const NOWHERE: Pt = Pt(i32::MAX, i32::MAX);
impl Search {
    fn new(places: impl Fn(Pt) -> Vec<Pt> + 'static) -> Search { Search(Some(Rc::new(SearchIn { places: Box::new(places), when: RefCell::new(List::new()), every: Cell::new(true) }))) }
    pub fn line(x: i32, y: i32, far: i32) -> Search { Search::new(move |of| (0..far).map(|i| Pt(of.0 + x * i, of.1 + y * i)).filter(|p| y <= 0 || p.1 < of_world(world::HEIGHT) as i32).collect()) }
    pub fn rectangle(w: i32, h: i32) -> Search { Search::new(move |of| (0..w).flat_map(|i| (0..h).map(move |j| Pt(of.0 + i, of.1 + j))).collect()) }
    pub fn when(&self, all: List<When>) -> Search { *self.it().when.borrow_mut() = all; self.clone() }
    pub fn every(&self, on: bool) -> Search { self.it().every.set(on); self.clone() }
    pub fn find(&self, of: Pt) -> Pt { let s = self.it(); let when = s.when.borrow().all(); (s.places)(of).into_iter().find(|p| if s.every.get() { when.iter().all(|w| w.valid(p.0, p.1)) } else { when.iter().any(|w| w.valid(p.0, p.1)) }).unwrap_or(NOWHERE) }
}

// ---- Protected places

thread_local! { static KEPT: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) }; }
/// `GenVars.structures`. What vanilla's own generator had protected is not known any more: its bricks still are (`GeneralPlacementTiles`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Land;
impl Nul for Land { fn null() -> Land { Land } fn is_null(&self) -> bool { false } }
impl Land {
    pub fn free(self, r: Rect, good: Option<List<bool>>, more: i32) -> bool {
        if r.0 < 0 || r.1 < 0 || r.0 + r.2 > of_world(world::WIDTH) as i32 - 1 || r.1 + r.3 > of_world(world::HEIGHT) as i32 - 1 { return false }
        let (l, t, w, h) = (r.0 - more, r.1 - more, r.2 + more * 2, r.3 + more * 2); if KEPT.with_borrow(|k| k.iter().any(|k| k.0 < l + w && l < k.0 + k.2 && k.1 < t + h && t < k.1 + k.3)) { return false }
        (l..l + w).all(|x| (t..t + h).all(|y| !has(x, y) || match &good { Some(g) => g.at(kind(x, y)), None => is_so("TileID.Sets.GeneralPlacementTiles", kind(x, y)) }))
    }
    pub fn keep(self, r: Rect, more: i32) { KEPT.with_borrow_mut(|k| k.push(Rect(r.0 - more, r.1 - more, r.2 + more * 2, r.3 + more * 2))) }
}

/// Where something of the world is, found by what it is made of; looked for once in each world.
fn found(which: usize, of: fn(Tile) -> bool, least: i32) -> Rect {
    thread_local! { static FOUND: RefCell<HashMap<(usize, i32, i32, i32), Rect>> = RefCell::new(HashMap::new()); }
    let (w, h) = (of_world(world::WIDTH) as i32, of_world(world::HEIGHT) as i32); let key = (which, w, of_world(world::DUNGEON_X) as i32, of_world(world::SPAWN_TILE_Y) as i32);
    if let Some(r) = FOUND.with_borrow(|f| f.get(&key).copied()) { return r }
    // Every fourth place is enough; a column or line counts when it has several of them.
    let (mut across, mut down) = (HashMap::<i32, i32>::new(), HashMap::<i32, i32>::new()); for x in (0..w).step_by(4) { for y in (0..h).step_by(4) { if of(at(x, y)) { *across.entry(x).or_default() += 1; *down.entry(y).or_default() += 1; } } }
    let ends = |m: HashMap<i32, i32>| { let l: Vec<i32> = m.into_iter().filter(|(_, n)| *n >= least).map(|(k, _)| k).collect(); (l.iter().copied().min().unwrap_or(0), l.iter().copied().max().unwrap_or(0)) };
    let ((l, r), (t, b)) = (ends(across), ends(down)); let r = Rect(l, t, r - l, b - t); FOUND.with_borrow_mut(|f| f.insert(key, r)); r
}
fn is_one(t: Tile, l: &[i32]) -> bool { t.is(tile::HAS) && l.contains(&t.whole(tile::KIND)) }
/// The bricks of the dungeon.
pub fn dungeon_place() -> Rect { found(0, |t| is_one(t, &[41, 43, 44]), 3) }
/// Its walls of sandstone and hardened sand.
pub fn desert_place() -> Rect { found(1, |t| [187, 216].contains(&t.whole(tile::WALL)), 6) }
pub fn snow_place() -> Rect { found(2, |t| is_one(t, &[147, 161]), 10) }
pub fn shimmer_place() -> V2 { let r = found(3, |t| t.whole(tile::LIQUID) > 0 && t.whole(tile::LIQUID_KIND) == 3, 1); V2((r.0 + r.2 / 2) as f32, (r.1 + r.3 / 2) as f32) }
pub fn temple_place() -> Rect { found(4, |t| is_one(t, &[226]) || t.whole(tile::WALL) == 87, 3) }
pub fn wire_runs() -> bool { act(act::WIRE_RUNS, 0, [0.0; 7]) != 0 }
pub fn skip_wire(x: i32, y: i32) { act(act::SKIP_WIRE, 0, [x as f32, y as f32, 0.0, 0.0, 0.0, 0.0, 0.0]); }

// ---- Veins and tunnels, as `WorldGen.TileRunner` and `digTunnel` make them

/// `kind` -1 digs, -2 digs and leaves water or lava as it is deep. Without `adds` only what is there is changed.
#[allow(clippy::too_many_arguments)]
pub fn vein(x: i32, y: i32, strength: f64, steps: i32, kind: i32, adds: bool, sx: f64, sy: f64, no_y: bool, over: bool) {
    let (mut size, mut left) = (strength, steps as f64); let (w, h) = (of_world(world::WIDTH) as i32, of_world(world::HEIGHT) as i32); let (mut px, mut py) = (x as f64, y as f64);
    let ten = || between(-10, 11) as f64 * 0.1; let (mut vx, mut vy) = (ten(), ten()); if sx != 0.0 || sy != 0.0 { (vx, vy) = (sx, sy) }
    while size > 0.0 && left > 0.0 {
        if py < 0.0 && left > 0.0 && kind == 59 { left = 0.0 }
        size = strength * (left / steps as f64); left -= 1.0; let r = size * 0.5;
        for i in ((px - r) as i32).max(1)..((px + r) as i32).min(w - 1) { for j in ((py - r) as i32).max(1)..((py + r) as i32).min(h - 1) {
            if (i as f64 - px).abs() + (j as f64 - py).abs() >= strength * 0.5 * (1.0 + between(-10, 11) as f64 * 0.015) { continue }
            let t = at(i, j); let (now, there) = (t.whole(tile::KIND), t.is(tile::HAS)); if there && (is_so("TileID.Sets.CanBeClearedDuringGeneration", now) as i32 == 0 || is_so("Main.tileFrameImportant", now)) { continue }
            if kind < 0 { if kind == -2 && there && j as f64 > of_world(world::ROCK) as f64 + 200.0 { t.put(tile::LIQUID, 255); t.put(tile::LIQUID_KIND, 1) } t.put(tile::HAS, false); continue }
            if (over || !there) && (adds || there) && !(there && is_so("Main.tileFrameImportant", now)) { t.put(tile::KIND, kind) } if adds { t.put(tile::HAS, true); t.put(tile::LIQUID, 0) }
        } }
        px += vx; py += vy; if size > 50.0 { let mut more = size; while more > 50.0 { px += vx; py += vy; left -= 1.0; vy += between(-10, 11) as f64 * 0.05; vx += between(-10, 11) as f64 * 0.05; more -= 50.0 } }
        vx = (vx + between(-10, 11) as f64 * 0.05).clamp(-1.0, 1.0); if !no_y { vy = (vy + between(-10, 11) as f64 * 0.05).clamp(-1.0, 1.0) }
    }
}
pub fn tunnel(x: f64, y: f64, dx: f64, dy: f64, steps: i32, size: i32, wet: bool) -> V2 {
    let (mut px, mut py, r) = (x, y, size as f64); let (w, h) = (of_world(world::WIDTH) as i32, of_world(world::HEIGHT) as i32); let (px0, py0) = (w as f64 - r - 1.0, h as f64 - r - 1.0); let (mut vx, mut vy) = (0.0, 0.0); let mut r = r;
    for _ in 0..steps {
        for i in ((px - r) as i32).max(1)..=((px + r) as i32).min(w - 2) { for j in ((py - r) as i32).max(1)..=((py + r) as i32).min(h - 2) {
            if (i as f64 - px).abs() + (j as f64 - py).abs() < r * (1.0 + between(-10, 11) as f64 * 0.005) { at(i, j).put(tile::HAS, false); if wet { at(i, j).put(tile::LIQUID, 255) } }
        } }
        r = (r + between(-50, 51) as f64 * 0.03).clamp(size as f64 * 0.6, (size * 2) as f64); vx = (vx + between(-20, 21) as f64 * 0.01).clamp(-1.0, 1.0); vy = (vy + between(-20, 21) as f64 * 0.01).clamp(-1.0, 1.0);
        px = (px + (dx + vx) * 0.6).clamp(1.0, px0); py = (py + (dy + vy) * 0.6).clamp(1.0, py0);
    }
    V2(px as f32, py as f32)
}

// ---- A value that several hold: `Ref<T>`

pub struct Held<T>(Rc<RefCell<T>>);
impl<T: Default> Default for Held<T> { fn default() -> Self { Held(Rc::default()) } }
impl<T> Clone for Held<T> { fn clone(&self) -> Self { Held(self.0.clone()) } }
impl<T> PartialEq for Held<T> { fn eq(&self, b: &Self) -> bool { Rc::ptr_eq(&self.0, &b.0) } }
impl<T: Default> Nul for Held<T> { fn null() -> Self { Self::default() } fn is_null(&self) -> bool { false } }
impl<T: Clone> Held<T> { pub fn of(v: T) -> Self { Held(Rc::new(RefCell::new(v))) } pub fn get(&self) -> T { self.0.borrow().clone() } pub fn set(&self, v: T) { *self.0.borrow_mut() = v } }

// ---- Chests

impl Nul for Chest { fn null() -> Chest { Chest(-1) } fn is_null(&self) -> bool { self.place().is_none() } }
/// A slot of a chest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InChest(pub i32, pub i32);
impl InChest {
    pub fn kind(self) -> i32 { Chest(self.0).item(self.1).0 }
    pub fn stack(self) -> i32 { Chest(self.0).item(self.1).1 }
    pub fn prefix(self) -> i32 { Chest(self.0).item(self.1).2 }
    pub fn set_kind(self, k: i32) { Chest(self.0).put(self.1, k, 1) }
    pub fn set_stack(self, n: i32) { Chest(self.0).stack(self.1, n) }
    pub fn set_prefix(self, p: i32) -> bool { Chest(self.0).prefix(self.1, p); true }
}

// ---- Tables of two dimensions, and tiles

pub fn wipe_all(t: Tile) { for f in [tile::HAS, tile::KIND, tile::WALL, tile::FRAME_X, tile::FRAME_Y, tile::SLOPE, tile::HALF, tile::ACTUATED, tile::ACTUATOR, tile::COLOR, tile::LIQUID, tile::LIQUID_KIND, tile::RED_WIRE, tile::BLUE_WIRE, tile::GREEN_WIRE, tile::YELLOW_WIRE] { t.put(f, 0) } }
/// `WorldGen.AddBuriedChest`: on the first firm ground below, with the thing named in it.
pub fn buried_chest(x: i32, y: i32, thing: i32, style: i32) -> bool {
    let most = of_world(world::HEIGHT) as i32 - 10; let Some(down) = (y..most).find(|j| solid_or_sloped(at(x, *j))) else { return false };
    for j in down - 2..down { for i in x - 1..=x { if solid_or_sloped(at(i, j)) { return false } empty(i, j) } } let n = build(how::CHEST, x - 1, down - 1, 21, style.max(0), 0); if n < 0 { return false } if thing > 0 { InChest(n, 0).set_kind(thing) } true
}
/// `Tile.ResetToType`: only the tile of this kind, without water, slope or wires; the wall stays.
pub fn only_kind(t: Tile, kind: i32) { let w = t.whole(tile::WALL); wipe_all(t); t.put(tile::WALL, w); t.put(tile::HAS, true); t.put(tile::KIND, kind); }

/// `T[,]`.
pub struct Grid<T>(Option<Rc<(i32, i32, RefCell<Vec<T>>)>>);
impl<T> Clone for Grid<T> { fn clone(&self) -> Grid<T> { Grid(self.0.clone()) } }
impl<T> Default for Grid<T> { fn default() -> Grid<T> { Grid(None) } }
impl<T> PartialEq for Grid<T> { fn eq(&self, b: &Grid<T>) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }
impl<T> Nul for Grid<T> { fn null() -> Grid<T> { Grid(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl<T: Clone> Grid<T> {
    pub fn of(w: i32, h: i32, v: Vec<T>) -> Grid<T> { assert_eq!(v.len(), (w * h) as usize); Grid(Some(Rc::new((w, h, RefCell::new(v))))) }
    pub fn sized(w: i32, h: i32) -> Grid<T> where T: Default { Grid::of(w, h, vec![T::default(); (w * h) as usize]) }
    #[track_caller]
    fn holds(&self) -> &(i32, i32, RefCell<Vec<T>>) { self.0.as_ref().expect("a table that is null") }
    #[track_caller]
    fn slot(&self, x: i32, y: i32) -> usize { let g = self.holds(); assert!(x >= 0 && y >= 0 && x < g.0 && y < g.1, "place {x}, {y} of a table of {}, {}", g.0, g.1); (x * g.1 + y) as usize }
    #[track_caller]
    pub fn size(&self, n: i32) -> i32 { let g = self.holds(); if n == 0 { g.0 } else { g.1 } }
    #[track_caller]
    pub fn at(&self, x: i32, y: i32) -> T { self.holds().2.borrow()[self.slot(x, y)].clone() }
    #[track_caller]
    pub fn put(&self, x: i32, y: i32, v: T) { let n = self.slot(x, y); self.holds().2.borrow_mut()[n] = v }
    #[track_caller]
    pub fn copy(&self) -> Grid<T> { let g = self.holds(); Grid::of(g.0, g.1, g.2.borrow().clone()) }
}

/// All water, lava and honey of the world falls until nothing moves (`Liquid.QuickWater` and what goes round it).
pub fn settle_water() { act(act::SETTLE_WATER, 0, [0.0; 7]); }

/// `WorldGen.EmptyTileCheck`: no tile in it but this kind and what may grow over (saplings and mushrooms, of which vanilla asks).
pub fn no_tile(x0: i32, x1: i32, y0: i32, y1: i32, but: i32) -> bool {
    if x0 < 0 || y0 < 0 || x1 >= of_world(world::WIDTH) as i32 || y1 >= of_world(world::HEIGHT) as i32 { return false } let sapling = |k: i32| is_so("TileID.Sets.CommonSapling", k); let grows = but != -1 && sapling(but);
    (x0..=x1).all(|x| (y0..=y1).all(|y| { let t = at(x, y); let k = t.whole(tile::KIND); !t.is(tile::HAS) || match but { -1 => false, 11 | 71 => k == but, _ => !grows || sapling(k) || [3, 24, 32, 61, 62, 69, 71, 73, 74, 82, 83, 84, 110, 113, 184, 201, 233, 352, 485, 529, 530, 637, 655].contains(&k) } }))
}

// ---- `NoiseHelper`: 1024 numbers that are always the same, those of `new UnifiedRandom(1)`

fn noise_table() -> Vec<f32> {
    let mut all = [0i32; 56]; let (mut b, mut c) = (161803398 - 1, 1); all[55] = b;
    for j in 1..55 { let at = 21 * j % 55; all[at] = c; c = b - c; if c < 0 { c += i32::MAX } b = all[at]; }
    for _ in 1..5 { for l in 1..56 { all[l] = all[l].wrapping_sub(all[1 + (l + 30) % 55]); if all[l] < 0 { all[l] += i32::MAX } } }
    let mut at = 0;
    (0..1024).map(|_| {
        at = if at + 1 > 55 { 1 } else { at + 1 }; let far = if at + 21 > 55 { at + 21 - 55 } else { at + 21 };
        let mut n = all[at].wrapping_sub(all[far]); if n == i32::MAX { n -= 1 } n = n.wrapping_add((n >> 31) & i32::MAX); all[at] = n; (n as f64 * 4.656612875245797E-10) as f32
    }).collect()
}
thread_local! { static NOISE: Vec<f32> = noise_table(); }
pub fn noise_at(n: i32) -> f32 { NOISE.with(|t| t[(n & 1023) as usize]) }
pub fn noise_of(x: i32, y: i32) -> f32 { noise_at((y & 31) * 32 + (x & 31)) }
fn noise_between(p: V2, f: impl Fn(i32, i32) -> f32) -> f32 {
    let p = V2(p.0 * 10.0, p.1 * 10.0); let (l, t) = (p.0.floor(), p.1.floor()); let (x, y, a, b) = (l as i32, t as i32, p.0 - l, p.1 - t); let mix = |m: f32, n: f32, by: f32| m + (n - m) * by;
    mix(mix(f(x, y), f(x, y + 1), b), mix(f(x + 1, y), f(x + 1, y + 1), b), a)
}
pub fn noise(p: V2) -> f32 { noise_between(p, noise_of) }
fn moving(n: f32, time: f32) -> f32 { (((n - time % 1.0).abs()) - 0.5).abs() * 2.0 }
pub fn moving_noise_at(n: i32, time: f32) -> f32 { moving(noise_at(n), time) }
pub fn moving_noise_of(x: i32, y: i32, time: f32) -> f32 { moving(noise_of(x, y), time) }
pub fn moving_noise(p: V2, time: f32) -> f32 { noise_between(p, |x, y| moving(noise_of(x, y), time)) }
