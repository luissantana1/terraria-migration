//! What `src/Drawn.cs` writes for: what a mod draws into the interface, its classes of which there is one of each kind, and texts put together.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// One of the classes of which there is one each, by its number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole(pub i32);
impl Default for Sole { fn default() -> Sole { Sole(-1) } }
impl Nul for Sole { fn null() -> Sole { Sole(-1) } fn is_null(&self) -> bool { self.0 < 0 } }
impl Hashed for Sole { fn print(&self) -> u64 { self.0 as u64 } }

/// A function as a value.
pub struct Call<F: ?Sized>(pub Option<Rc<F>>);
impl<F: ?Sized> Clone for Call<F> { fn clone(&self) -> Call<F> { Call(self.0.clone()) } }
impl<F: ?Sized> Default for Call<F> { fn default() -> Call<F> { Call(None) } }
impl<F: ?Sized> PartialEq for Call<F> { fn eq(&self, b: &Call<F>) -> bool { self.who() == b.who() } }
impl<F: ?Sized> Nul for Call<F> { fn null() -> Call<F> { Call(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl<F: ?Sized> Hashed for Call<F> { fn print(&self) -> u64 { self.who() as u64 } }
impl<F: ?Sized> Call<F> { pub fn it(&self) -> Rc<F> { crate::more::or_throw(self.0.clone(), crate::more::NULL) } fn who(&self) -> usize { self.0.as_ref().map_or(0, |f| Rc::as_ptr(f) as *const () as usize) } }

/// `StringBuilder`.
#[derive(Clone, Debug, Default)]
pub struct Build(Rc<RefCell<String>>);
impl PartialEq for Build { fn eq(&self, b: &Build) -> bool { Rc::ptr_eq(&self.0, &b.0) } }
impl Build {
    pub fn new() -> Build { Build::default() }
    pub fn add(self, v: &dyn Show) -> Build { self.0.borrow_mut().push_str(&v.show()); self }
    pub fn text(self) -> Str { Str::of(&self.0.borrow()) }
}
pub fn filled(t: &Str, with: List<Str>) -> Str {
    let s = with.all().iter().enumerate().fold(t.or_empty().to_string(), |s, (n, v)| s.replace(&format!("{{{n}}}"), v.or_empty())); Str::of(&s)
}
pub fn count_in(t: &Str, what: &str) -> i32 { t.or_empty().matches(what).count() as i32 }
impl Key { /// The window writes the name of the key in its place.
    pub fn assigned(self) -> List<Str> { List::of(vec![Str::of(&format!("{{key:{}}}", self.0))]) } }
impl Rgb {
    pub fn hex(self) -> Str { Str::of(&format!("{:02X}{:02X}{:02X}", self.0, self.1, self.2)) }
    /// XNA's colors are multiplied with their alpha, those of the port's `text` and `panel` are not.
    fn apart(self) -> u32 { let c = |v: u8| if self.3 == 0 { v } else { (v as u32 * 255 / self.3 as u32).min(255) as u8 }; u32::from_be_bytes([c(self.0), c(self.1), c(self.2), self.3]) }
}
/// Where Journey's slider for the difficulty stands (0 to 1), from how hard it makes the world (0.5 to 3).
pub fn journey_slider() -> f32 { let d = of_world(world::DIFFICULTY); if d <= 1.0 { lerp(0.0, 0.33, (d - 0.5) / 0.5) } else if d <= 2.0 { lerp(0.33, 0.66, d - 1.0) } else { lerp(0.66, 1.0, d - 2.0).min(1.0) } }

// ---- A layer of the interface

/// A picture of the mod, and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pic(pub &'static str, pub i32, pub i32);
impl Nul for Pic { fn null() -> Pic { Pic("", 0, 0) } fn is_null(&self) -> bool { self.0.is_empty() } }
impl Hashed for Pic { fn print(&self) -> u64 { Str::of(self.0).print() } }
impl Pic {
    pub fn size(self) -> V2 { V2(self.1 as f32, self.2 as f32) }
    pub fn frame(self, across: i32, down: i32, x: i32, y: i32, less_x: i32, less_y: i32) -> Rect { let (w, h) = (self.1 / across, self.2 / down); Rect(w * x, h * y, w + less_x, h + less_y) }
}
thread_local! {
    /// 0: none is drawn. 1: in the points of the interface, 2: in those of the window.
    static LAYER: Cell<i32> = const { Cell::new(0) };
    /// Where in the world, for the layer 3.
    static PLACE: Cell<i32> = const { Cell::new(0) };
    static DRAWN: Cell<u32> = const { Cell::new(0) };
    static ADDS: Cell<bool> = const { Cell::new(false) };
    /// The two colors of a shader that makes a round shield of what is drawn, and whether it runs.
    static SHIELD: Cell<([Rgb; 2], bool)> = const { Cell::new(([Rgb(255, 255, 255, 255); 2], false)) };
    /// What was down when the layers were drawn last.
    static TAKEN: Cell<[Option<bool>; 2]> = const { Cell::new([None; 2]) };
    static ROLLED: Cell<i32> = const { Cell::new(0) };
    static CUT: Cell<bool> = const { Cell::new(false) };
    /// Opacity, how far around, from which color to which; and whether it is on.
    static RING: Cell<([f32; 2], [Rgb; 2], bool)> = const { Cell::new(([1.0; 2], [Rgb(255, 255, 255, 255); 2], false)) };
    static DOWN: Cell<[bool; 2]> = const { Cell::new([false; 2]) };
}
/// `scale`: 0 the world's, 1 the interface's, 2 none (`InterfaceScaleType`).
pub fn in_layer(scale: i32, draws: fn() -> bool) { LAYER.set(if scale == 1 { 1 } else { 2 }); ADDS.set(false); draws(); scissor(Rect(-1, -1, 0, 0)); ring(false); LAYER.set(0); }
/// Something of the world: in its points, from the upper left corner of the window.
pub fn in_place(place: i32, draws: impl FnOnce()) { LAYER.set(3); PLACE.set(place); ADDS.set(false); shield(false); draws(); LAYER.set(0); }
pub fn drawn_so_far() -> u32 { DRAWN.get() }
/// The window as the world sees it.
fn of_the_world() -> bool { LAYER.get() == 0 || LAYER.get() == 3 }
pub fn after_layers() { DOWN.set([false, true].map(button)); TAKEN.set([None; 2]); ROLLED.set(ROLLED.get() + wheel()); }
pub fn wheel() -> i32 { of_world(world::WHEEL) as i32 }
/// `MouseState.ScrollWheelValue`: all of it since the start.
pub fn wheel_in_all() -> i32 { ROLLED.get() + wheel() }
/// `Main.mouseLeft = …`: for this tick.
pub fn take_button(right: bool, on: bool) { let mut t = TAKEN.get(); t[right as usize] = Some(on); TAKEN.set(t); }
fn button(right: bool) -> bool { of_world(if right { world::POINTER_RIGHT } else { world::POINTER_LEFT }) != 0.0 }
pub fn held_button(right: bool) -> bool { if of_the_world() { Player(me()).is(if right { player::MOUSE_RIGHT } else { player::MOUSE_LEFT }) } else { TAKEN.get()[right as usize].unwrap_or_else(|| button(right)) } }
/// `Main.mouseLeftRelease`: together with the button being down it is a click.
pub fn fresh_button(right: bool) -> bool { if of_the_world() { Player(me()).is(if right { player::MOUSE_RIGHT_FRESH } else { player::MOUSE_LEFT_FRESH }) } else { !DOWN.get()[right as usize] && TAKEN.get()[right as usize] != Some(false) } }
fn zoom() -> f32 { let z = of_world(world::VIEW_SCALE); if z > 0.0 { z } else { 1.0 } }
/// How large a point of the layer is in those of the interface.
fn point() -> f32 { if LAYER.get() == 2 { 1.0 / zoom() } else { 1.0 } }
pub fn screen() -> Pt {
    if of_the_world() { return Pt(of_world(world::SCREEN_WIDTH) as i32, of_world(world::SCREEN_HEIGHT) as i32); }
    let z = if LAYER.get() == 1 { zoom() } else { 1.0 }; Pt((of_world(world::VIEW_WIDTH) / z) as i32, (of_world(world::VIEW_HEIGHT) / z) as i32)
}
pub fn pointer() -> Pt {
    let z = if LAYER.get() == 1 { zoom() } else { 1.0 }; if of_the_world() { let c = Player(me()).cursor(); return Pt((c.0 - of_world(world::SCREEN_X)) as i32, (c.1 - of_world(world::SCREEN_Y)) as i32); }
    Pt((of_world(world::POINTER_X) / z) as i32, (of_world(world::POINTER_Y) / z) as i32)
}
fn at(p: V2) -> (i32, f32, f32) { if LAYER.get() == 3 { let c = corner(); return (PLACE.get(), p.0 + c.0, p.1 + c.1) } (place::TOP_LEFT, p.0 * point(), p.1 * point()) }
pub fn add_up(on: bool) { ADDS.set(on); shield(false) }
pub fn ring(on: bool) { let mut r = RING.get(); r.2 = on; RING.set(r); }
pub fn ring_with(n: usize, v: f32) { let mut r = RING.get(); r.0[n] = v; RING.set(r); }
pub fn ring_color(n: usize, c: Rgb) { let mut r = RING.get(); r.1[n] = c; RING.set(r); }
/// `ScissorRectangle`: beginning left of the window it is none.
pub fn scissor(r: Rect) { if r.0 < 0 { if CUT.replace(false) { clip_ends() } } else if LAYER.get() != 0 { if CUT.replace(true) { clip_ends() } let a = at(V2(r.0 as f32, r.1 as f32)); clip_to((a.1, a.2), (r.2 as f32 * point(), r.3 as f32 * point())) } }
/// Letters of vanilla's other fonts, with a rim so wide.
pub fn write_with(f: Font, t: &Str, to: V2, c: Rgb, rim: Rgb, wide: f32, origin: V2, scale: V2) {
    if LAYER.get() == 0 || t.is_empty() || f.is_null() { return } let (s, k) = (V2(scale.0 * f.1, scale.1 * f.1), point()); let a = at(to - origin * scale); let rim = rim.apart().to_be_bytes(); let mut rim = rim; if rim[3] > c.3 { rim[3] = c.3 }
    letters_in(f.0, (a.1, a.2), (s.0 * k, s.1 * k), t.or_empty(), c.apart().to_be_bytes(), wide * scale.0 * k, rim)
}
pub fn shield(on: bool) { if !on { ring(false) } let s = SHIELD.get(); SHIELD.set((s.0, on)) }
/// `UseColor` (0) and `UseSecondaryColor` (1).
pub fn shield_color(n: usize, c: Rgb) { let mut s = SHIELD.get(); s.0[n] = c; SHIELD.set(s) }
pub fn sprite_at(p: Pic, to: V2, part: Option<Rect>, c: Rgb, turn: f32, origin: V2, scale: V2, flip: i32) {
    // What was worked out from nothing (0 / 0) is no place: a real screen shows nothing of it.
    if LAYER.get() == 0 || p.is_null() || ![to.0, to.1, turn, origin.0, origin.1, scale.0, scale.1].iter().all(|v| v.is_finite()) { return }
    DRAWN.set(DRAWN.get() + 1); let r = part.unwrap_or(Rect(0, 0, p.1, p.2)); let k = point();
    // Adding up: its light only, and nothing of what is behind it is covered.
    let c = if ADDS.get() { let v = |v: u8| (v as u32 * c.3 as u32 / 255) as u8; [v(c.0), v(c.1), v(c.2), 0] } else { [c.0, c.1, c.2, c.3] };
    if c == [0; 4] { return }
    // As far around as it has come, from the top and with the clock: small dots along the middle of the ring that the picture is.
    if let (v, two, true) = RING.get() {
        let (far, wide) = (p.1 as f32 * scale.0 * 0.5 * 0.86, (p.1 as f32 * scale.0 * 0.11).max(2.0)); let many = 64; let middle = V2(to.0 + (p.1 as f32 * 0.5 - origin.0) * scale.0, to.1 + (p.2 as f32 * 0.5 - origin.1) * scale.1);
        for n in 0..(v[1].clamp(0.0, 1.0) * many as f32).round() as i32 { let t = n as f32 / many as f32; let (s, z) = (t * std::f32::consts::TAU).sin_cos(); let o = two[0].lerp(two[1], t) * (v[0] * c[3] as f32 / 255.0); let a = at(V2(middle.0 + s * far - wide * 0.5, middle.1 - z * far - wide * 0.5)); trs_mod::shape((a.1, a.2), (wide * k, wide * k), [wide * k * 0.5; 4], [o.0, o.1, o.2, o.3], 0.0, [0; 4]); }
        return
    }
    // The inner color goes over into that of the rim: here it is one between them.
    let (c, flip) = match SHIELD.get() {
        (s, true) if LAYER.get() == 3 => { let t = s[0].lerp(s[1], 0.6); let v = |a: u8, b: u8| (a as u32 * b as u32 / 255) as u8; ([v(c[0], t.0), v(c[1], t.1), v(c[2], t.2), c[3]], 4) }
        _ => (c, flip),
    };
    sprite(at(to), p.0, [r.0, r.1, r.2, r.3].map(|v| v as f32), c, turn, (origin.0, origin.1), (scale.0 * k, scale.1 * k), flip);
}
pub fn sprite_in(p: Pic, to: Rect, part: Option<Rect>, c: Rgb, turn: f32, origin: V2, flip: i32) {
    let r = part.unwrap_or(Rect(0, 0, p.1, p.2)); if r.2 == 0 || r.3 == 0 { return } sprite_at(p, V2(to.0 as f32, to.1 as f32), part, c, turn, origin, V2(to.2 as f32 / r.2 as f32, to.3 as f32 / r.3 as f32), flip)
}
pub fn box_at(r: Rect, c: Rgb) { if LAYER.get() != 0 { panel(at(V2(r.0 as f32, r.1 as f32)), 0, (r.2 as f32 * point(), r.3 as f32 * point()), c.apart()) } }
pub fn text_at(t: &Str, to: V2, c: Rgb, origin: V2, scale: f32) { if LAYER.get() != 0 && !t.is_empty() { text(at(to - origin * scale), 0, scale * point(), c.apart(), t.or_empty()) } }
pub fn text_size(t: &Str) -> V2 { let s = size_of_text(t.or_empty()); V2(s.0, s.1) }
/// `Main.MouseText`: beside the pointer, and within the window.
pub fn mouse_text(t: &Str) {
    let (p, s, all) = (pointer(), text_size(t), screen()); let k = |p: i32, s: f32, all: i32| (p as f32 + 14.0).min(all as f32 - s - 4.0);
    // `Main.mouseTextColor` goes from 255 to 190 and back.
    let n = of_world(world::TICKS) as i64 % 130; let v = (255 - n.min(130 - n)) as u8; text_at(t, V2(k(p.0, s.0, all.0), k(p.1, s.1, all.1)), Rgb(v, v, v, v), V2(0.0, 0.0), 1.0);
}
/// `player.mouseInterface = true`: what is pressed there is not for the world.
pub fn over_interface(p: Player, on: bool) {
    p.put(player::MOUSE_INTERFACE, on); if on && LAYER.get() != 0 { let c = pointer(); panel(at(V2(c.0 as f32 - 12.0, c.1 as f32 - 12.0)), 0, (24.0, 24.0), 0) }
}

/// `DrawData`: a picture that is to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sketch { pub pic: Pic, pub at: V2, pub part: Option<Rect>, pub color: Rgb, pub turn: f32, pub from: V2, pub scale: V2, pub flip: i32, pub within: Option<Rect> }
impl Default for Sketch { fn default() -> Sketch { Sketch { pic: Pic::default(), at: V2(0.0, 0.0), part: None, color: Rgb(0, 0, 0, 0), turn: 0.0, from: V2(0.0, 0.0), scale: V2(1.0, 1.0), flip: 0, within: None } } }
impl Hashed for Sketch { fn print(&self) -> u64 { self.pic.print() } }
impl Sketch {
    pub fn within(pic: Pic, to: Rect, part: Option<Rect>, color: Rgb, turn: f32, from: V2, flip: i32) -> Sketch { Sketch { pic, part, color, turn, from, flip, within: Some(to), ..Sketch::default() } }
    pub fn draw(self) { match self.within { Some(to) => sprite_in(self.pic, to, self.part, self.color, self.turn, self.from, self.flip), None => sprite_at(self.pic, self.at, self.part, self.color, self.turn, self.from, self.scale, self.flip) } }
}
