//! Buildings from files a mod brings, as the translator has packed them (`Houses.cs`): numbers of low bytes first.

use crate::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use trs_mod::numbers::{build as how, names, tile};

/// A kind of place: tile and wall (none: what stood there stays), liquid and its kind, frame, and the bits of tModLoader's `TileWallWireStateData`.
#[derive(Clone, Copy)]
struct Cell { tile: Option<i32>, wall: Option<i32>, much: i32, liquid: i32, frame: (i32, i32), bits: u32 }
pub struct HouseIn { kinds: Vec<Cell>, wide: i32, high: i32, at: Vec<u16> }
#[derive(Clone, Default)]
pub struct House(Option<Rc<HouseIn>>);
impl Nul for House { fn null() -> House { House(None) } fn is_null(&self) -> bool { self.0.is_none() } }
impl PartialEq for House { fn eq(&self, b: &House) -> bool { match (&self.0, &b.0) { (Some(a), Some(b)) => Rc::ptr_eq(a, b), (None, None) => true, _ => false } } }

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn some(&mut self, n: usize) -> &'a [u8] { let (a, b) = self.0.split_at(n); self.0 = b; a }
    fn u8(&mut self) -> u8 { self.some(1)[0] }
    fn u16(&mut self) -> u16 { u16::from_le_bytes(self.some(2).try_into().unwrap()) }
    fn u32(&mut self) -> u32 { u32::from_le_bytes(self.some(4).try_into().unwrap()) }
    /// C#'s texts: the length in groups of seven bits.
    fn text(&mut self) -> &'a str { let (mut n, mut by) = (0usize, 0); loop { let b = self.u8(); n |= ((b & 127) as usize) << by; by += 7; if b < 128 { break } } std::str::from_utf8(self.some(n)).unwrap_or("") }
}
thread_local! { static READ: RefCell<HashMap<String, House>> = RefCell::new(HashMap::new()); }
impl House {
    pub fn of(all: &'static [u8], name: &Str) -> House {
        let name = name.show(); if let Some(h) = READ.with_borrow(|r| r.get(&name).cloned()) { return h }
        let mut b = Bytes(all); let mut h = House(None); for _ in 0..b.u16() { let n = b.text(); let long = b.u32() as usize; let d = b.some(long); if n == name { h = House(Some(Rc::new(HouseIn::read(d)))); break } }
        READ.with_borrow_mut(|r| r.insert(name, h.clone())); h
    }
    /// 0: across, 1: down.
    pub fn size(&self, n: i32) -> i32 { let h = self.0.as_ref().expect("a building that is null"); if n == 0 { h.wide } else { h.high } }
    /// `anchor`: 7 8 9 above, 4 5 6 in the middle, 1 2 3 below, as the keys of a number pad lie (0: upper left). `fill`: a new chest, the number of its tile, and
    /// whether the mod's condition holds; after the first chest it does.
    pub fn place(&self, to: Pt, anchor: i32, so: &mut bool, fill: &dyn Fn(Chest, i32, bool)) {
        let Some(h) = &self.0 else { return }; let (w, t) = (h.wide, h.high); let (mut x, mut y) = (to.0, to.1);
        match anchor { 8 | 5 | 2 => x -= w / 2, 9 | 6 | 3 => x -= w, _ => {} } match anchor { 4..=6 => y -= t / 2, 1..=3 => y -= t, _ => {} }
        if !in_world(x, y, 0) || !in_world(x + w, y + t, 0) { return tell("a building did not fit into the world") }
        let every = |f: &mut dyn FnMut(i32, i32, Tile)| for i in 0..w { for j in 0..t { f(i, j, Tile::at(x + i, y + j)) } };
        every(&mut |i, j, t| if matches!(t.whole(tile::KIND), 5 | 170 | 80) { remove_tile(x + i, y + j, false) });
        const KEPT: [i32; 13] = [tile::HAS, tile::KIND, tile::SLOPE, tile::HALF, tile::FRAME_X, tile::FRAME_Y, tile::ACTUATED, tile::ACTUATOR, tile::COLOR, tile::LIQUID, tile::LIQUID_KIND, tile::RED_WIRE, tile::BLUE_WIRE];
        let mut old = HashMap::new(); every(&mut |i, j, t| if h.cell(i, j).tile.is_none() { old.insert((i, j), KEPT.map(|k| t.whole(k))); });
        every(&mut |i, j, t| if t.whole(tile::KIND) != 21 { remove_tile(x + i, y + j, false) });
        every(&mut |i, j, t| {
            let c = h.cell(i, j); let bit = |n: u32| (c.bits >> n & 1) as i32;
            if let Some(w) = c.wall { t.put(tile::WALL, w); let color = (c.bits >> 8 & 31) as i32; if w > 0 && color > 0 { build(how::PAINT_WALL, x + i, y + j, color, 0, 0); } }
            let Some(kind) = c.tile else { KEPT.iter().zip(old[&(i, j)]).for_each(|(k, v)| t.put(*k, v)); return };
            t.put(tile::KIND, kind.max(0)); t.put(tile::HAS, if kind < 0 { 0 } else { bit(0) }); t.put(tile::ACTUATED, bit(1)); t.put(tile::ACTUATOR, bit(2)); t.put(tile::COLOR, (c.bits >> 3 & 31) as i32); t.put(tile::HALF, bit(24)); t.put(tile::SLOPE, (c.bits >> 25 & 7) as i32);
            t.put(tile::RED_WIRE, bit(28)); t.put(tile::BLUE_WIRE, bit(29)); t.put(tile::GREEN_WIRE, bit(30)); t.put(tile::YELLOW_WIRE, bit(31)); t.put(tile::FRAME_X, c.frame.0); t.put(tile::FRAME_Y, c.frame.1); t.put(tile::LIQUID, c.much); t.put(tile::LIQUID_KIND, c.liquid);
            if kind >= 0 && (kind == 21 || is_so("TileID.Sets.BasicChest", kind)) && c.frame.0 % 36 == 0 && c.frame.1 == 0 && build(how::CHEST_AT, x + i, y + j, 0, 0, 0) < 0 {
                let n = build(how::CHEST_NEW, x + i, y + j, 0, 0, 0); if n >= 0 { fill(Chest(n), kind, *so); *so = true }
            }
        });
    }
}
impl HouseIn {
    fn cell(&self, x: i32, y: i32) -> &Cell { &self.kinds[self.at[(x * self.high + y) as usize] as usize] }
    fn read(d: &[u8]) -> HouseIn {
        let mut b = Bytes(d); let mut own = |what: i32| -> Vec<i32> { let n = b.u16(); (0..n).map(|_| { let t = b.text(); if t.is_empty() || t == "_" { -1 } else { number_of(what, t) } }).collect() }; let (tiles, walls) = (own(names::TILE), own(names::WALL));
        let kind = |n: u16, own: &[i32]| match n { 0xFFFF => None, n if n & 0x8000 != 0 => Some(own[(n & 0x7FFF) as usize]), n => Some(n as i32) };
        let kinds = (0..b.u16()).map(|_| { let (t, w) = (b.u16(), b.u16()); let (much, liquid) = (b.u8() as i32, b.u8() as i32); let frame = (b.u16() as i16 as i32, b.u16() as i16 as i32); Cell { tile: kind(t, &tiles), wall: kind(w, &walls).map(|w| w.max(0)), much, liquid, frame, bits: b.u32() } }).collect();
        let (wide, high) = (b.u16() as i32, b.u16() as i32); HouseIn { kinds, wide, high, at: (0..wide * high).map(|_| b.u16()).collect() }
    }
}
