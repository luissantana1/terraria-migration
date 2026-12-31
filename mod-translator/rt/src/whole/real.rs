//! The program as Rust: `src/Real.cs` writes a function for each method of a program (`real.rs` beside its `lib.rs`), which does the same steps with the same
//! objects, but keeps what the method works with in its own variables. This is what those functions ask for. What it cannot write is run step by step as before
//! (`go`), and both call each other. What was thrown waits in `waits`: whoever calls something looks there first.
use super::*;

/// What a function gives back when it did not come to its end.
pub trait Nothing { const NO: Self; }
impl Nothing for () { const NO: Self = (); }
impl Nothing for u64 { const NO: Self = 0; }
impl<const N: usize> Nothing for [u64; N] { const NO: Self = [0; N]; }

/// The kinds of a number: 0 of 32 bits, 1 of 64, 2 and 3 the same with parts.
#[inline(always)]
pub fn bin_of(a: usize, x: u64, y: u64) -> u64 {
    let (i, j) = (x as i32, y as i32); let (l, k) = (x as i64, y as i64);
    match a {
        0 => i.wrapping_add(j) as u32 as u64, 1 => l.wrapping_add(k) as u64, 2 => (f4(x) + f4(y)).to_bits() as u64, 3 => (f8(x) + f8(y)).to_bits(),
        4 => i.wrapping_sub(j) as u32 as u64, 5 => l.wrapping_sub(k) as u64, 6 => (f4(x) - f4(y)).to_bits() as u64, 7 => (f8(x) - f8(y)).to_bits(),
        8 => i.wrapping_mul(j) as u32 as u64, 9 => l.wrapping_mul(k) as u64, 10 => (f4(x) * f4(y)).to_bits() as u64, 11 => (f8(x) * f8(y)).to_bits(),
        12 => i.wrapping_div(j) as u32 as u64, 13 => l.wrapping_div(k) as u64, 14 => (f4(x) / f4(y)).to_bits() as u64, 15 => (f8(x) / f8(y)).to_bits(),
        16 => i.wrapping_rem(j) as u32 as u64, 17 => l.wrapping_rem(k) as u64, 18 => (f4(x) % f4(y)).to_bits() as u64, 19 => (f8(x) % f8(y)).to_bits(),
        _ => { let (long, i, j) = (a % 4 == 1, x as u32, y as u32); match a / 4 { 5 => x & y, 6 => x | y, 7 => x ^ y, 8 => if long { x.wrapping_shl(y as u32) } else { i.wrapping_shl(j) as u64 }, 9 => if long { (x as i64).wrapping_shr(y as u32) as u64 } else { (i as i32).wrapping_shr(j) as u32 as u64 }, 10 => if long { x / y } else { (i / j) as u64 }, 11 => if long { x % y } else { (i % j) as u64 }, _ => if long { x.wrapping_shr(y as u32) } else { i.wrapping_shr(j) as u64 } } }
    }
}
/// It would divide by nothing.
#[inline(always)]
pub fn none_to_divide(a: usize, y: u64) -> bool { (a / 4 == 3 || a / 4 == 4 || a / 4 == 10 || a / 4 == 11) && (a % 4 == 0 && y as i32 == 0 || a % 4 == 1 && y == 0) }
#[inline(always)]
pub fn cmp_of(a: usize, x: u64, y: u64) -> bool {
    use std::cmp::Ordering::*; let o = match a % 4 { 0 => Some((x as i32).cmp(&(y as i32))), 1 => Some((x as i64).cmp(&(y as i64))), 2 => f4(x).partial_cmp(&f4(y)), _ => f8(x).partial_cmp(&f8(y)) };
    match a / 4 { 0 => o == Some(Equal), 1 => o == Some(Greater), 2 => o == Some(Less), 3 => if a % 4 < 2 { if a % 4 == 0 { x as u32 > y as u32 } else { x > y } } else { o.is_none() || o == Some(Greater) }, _ => if a % 4 < 2 { if a % 4 == 0 { (x as u32) < y as u32 } else { x < y } } else { o.is_none() || o == Some(Less) } }
}
#[inline(always)]
pub fn neg_of(a: usize, x: u64) -> u64 { match a { 0 => (x as i32).wrapping_neg() as u32 as u64, 1 => (x as i64).wrapping_neg() as u64, 2 => (-f4(x)).to_bits() as u64, _ => (-f8(x)).to_bits() } }
#[inline(always)]
pub fn not_of(a: usize, x: u64) -> u64 { if a == 0 { !(x as u32) as u64 } else { !x } }
#[inline(always)]
pub fn conv_of(a: usize, x: u64) -> u64 {
    let to = a % 16;
    if a / 16 < 2 {
        let v = if a / 16 == 0 { if matches!(to, 7 | 10) { x as u32 as i64 } else { x as i32 as i64 } } else { x as i64 };
        match to { 0 => v as i8 as i32 as u32 as u64, 1 => v as u8 as u64, 2 => v as i16 as i32 as u32 as u64, 3 => v as u16 as u64, 4 | 5 => v as u32 as u64, 6 | 7 => v as u64, 8 => (v as f32).to_bits() as u64, 9 => (v as f64).to_bits(), _ => (if a / 16 == 0 { v as f64 } else { v as u64 as f64 }).to_bits() }
    } else {
        let v = if a / 16 == 2 { f4(x) as f64 } else { f8(x) };
        match to { 0 => v as i64 as i8 as i32 as u32 as u64, 1 => v as i64 as u8 as u64, 2 => v as i64 as i16 as i32 as u32 as u64, 3 => v as i64 as u16 as u64, 4 => v as i32 as u32 as u64, 5 => v as u32 as u64, 6 => v as i64 as u64, 7 => v as u64, 8 => (if a / 16 == 2 { f4(x) } else { v as f32 }).to_bits() as u64, _ => v.to_bits() }
    }
}
// The kind is known where these are written: each is made plain once, and then put where it is asked for.
#[inline(always)]
pub fn bin<const A: usize>(x: u64, y: u64) -> u64 { bin_of(A, x, y) }
#[inline(always)]
pub fn cmp<const A: usize>(x: u64, y: u64) -> u64 { cmp_of(A, x, y) as u64 }
#[inline(always)]
pub fn conv<const A: usize>(x: u64) -> u64 { conv_of(A, x) }

impl Vm {
    // ---- What went wrong

    #[inline(always)]
    pub fn bad(&self) -> bool { self.waits != 0 }
    /// It is said where it came from, from the inside outwards.
    #[cold]
    #[inline(never)]
    pub fn went(&mut self, m: usize) { if self.trace.len() < 600 { self.trace.push_str(if self.trace.is_empty() { "in " } else { " < " }); self.trace.push_str(&self.methods[m].name); } }
    #[cold]
    #[inline(never)]
    pub fn wrong(&mut self, m: usize, why: u32) {
        let w = match why { 0 => "divided by zero", 1 => "something that is null is read", 2 => "something that is null is changed", 3 => "something that is null is asked", 4 => "a place of a list", 5 => "a list that is null or has no such place", 6 => "it calls itself without end", _ => "something is something else than it is taken for" };
        let w = format!("{w} ({})", self.methods[m].name); self.fails(&w);
    }
    #[cold]
    #[inline(never)]
    pub fn not_known(&mut self, n: usize) { let w = format!("{} is not known", self.missing[n]); self.fails(&w); }
    #[cold]
    #[inline(never)]
    pub fn no_way(&mut self, o: u64) { let w = if o & HIGH == 0 { "something that is null is asked".into() } else { format!("{} does not do what is asked of it", self.types[self.type_of(o) as usize].name) }; self.fails(&w); }
    #[cold]
    #[inline(never)]
    pub fn thrown(&mut self, o: u64) { if o == 0 { self.fails("null is thrown"); } else { self.waits = o; } }
    /// What waits, taken: the way to a `finally`.
    pub fn taken(&mut self) -> u64 { std::mem::take(&mut self.waits) }
    /// It is caught here.
    pub fn catches(&mut self) -> u64 { self.caught = std::mem::take(&mut self.trace); self.taken() }
    pub fn thrown_is(&self, set: usize) -> bool { let t = self.type_of(self.waits) as usize; self.casts[set][t / 64] >> (t % 64) & 1 == 1 }

    // ---- The stack: only what a `ref` leads to, and what natives are given

    /// Room for a method; false when there is none.
    #[inline(always)]
    pub fn room(&mut self, n: usize) -> bool { if self.sp + n + 64 > STACK { return false } self.sp += n; true }
    #[inline(always)]
    pub fn here(&self) -> usize { self.sp }
    #[inline(always)]
    pub fn back_to(&mut self, sp: usize) { self.sp = sp }
    // Safe: `room` has looked, and only the functions of the program ask, each for its own places.
    #[inline(always)]
    pub fn r(&self, n: usize) -> u64 { unsafe { *self.stack.as_ptr().add(n) } }
    #[inline(always)]
    pub fn w(&mut self, n: usize, v: u64) { unsafe { *self.stack.as_mut_ptr().add(n) = v } }
    #[inline(always)]
    pub fn rs<const N: usize>(&self, n: usize) -> [u64; N] { std::array::from_fn(|k| self.r(n + k)) }
    #[inline(always)]
    pub fn ws<const N: usize>(&mut self, n: usize, v: [u64; N]) { let mut k = 0; while k < N { self.w(n + k, v[k]); k += 1; } }
    #[inline(always)]
    fn given<const N: usize>(&mut self, v: [u64; N]) -> usize { let at = self.sp; if at + N + 64 > STACK { self.fails("it calls itself without end"); return at } self.ws(at, v); self.sp = at + N; at }

    // ---- Variables

    #[inline(always)]
    pub fn get(&self, at: u64, off: usize) -> Option<u64> { self.gets::<1>(at, off).map(|v| v[0]) }
    #[inline(always)]
    pub fn gets<const N: usize>(&self, at: u64, off: usize) -> Option<[u64; N]> {
        let from = at as u32 as usize + off;
        if at & HIGH != 0 { match self.objs.get(Self::number(at)) { Some(Obj { body: Body::Slots(s), .. }) if s.len() >= from + N => Some(std::array::from_fn(|k| unsafe { *s.get_unchecked(from + k) })), _ => None } }
        else if at == 0 || from + N > STACK { None } else { Some(self.rs(from)) }
    }
    #[inline(always)]
    pub fn set<const N: usize>(&mut self, at: u64, off: usize, v: [u64; N]) -> bool {
        let to = at as u32 as usize + off;
        if at & HIGH != 0 { let n = Self::number(at); self.changed(n); match self.objs.get_mut(n) { Some(Obj { body: Body::Slots(s), .. }) if s.len() >= to + N => { let mut k = 0; while k < N { unsafe { *s.get_unchecked_mut(to + k) = v[k] } k += 1; } true } _ => false } }
        else if at == 0 || to + N > STACK { false } else { self.ws(to, v); true }
    }
    /// The static ones.
    #[inline(always)]
    pub fn fixed<const N: usize>(&self, at: usize) -> [u64; N] { match &self.objs[1].body { Body::Slots(s) => { let s = &s[at..at + N]; std::array::from_fn(|k| s[k]) } _ => [0; N] } }
    #[inline(always)]
    pub fn fix<const N: usize>(&mut self, at: usize, v: [u64; N]) { if let Body::Slots(s) = &mut self.objs[1].body { let s = &mut s[at..at + N]; let mut k = 0; while k < N { s[k] = v[k]; k += 1; } } }
    #[inline(always)]
    pub fn word(&self, n: usize) -> u64 { self.texts[n] }
    #[inline(always)]
    pub fn begun(&self, t: usize) -> bool { self.begun[t] }
    #[cold]
    #[inline(never)]
    pub fn begins(&mut self, t: usize) { if let Err(t) = self.begin(t) { self.waits = t.0 } }

    // ---- Lists and objects

    #[inline(always)]
    pub fn length(&self, o: u64, a: usize) -> Option<u64> { if o == 0 { return None } Some((self.slots(o).len() / a.max(1)) as u64) }
    #[inline(always)]
    pub fn of_list<const N: usize>(&self, o: u64, i: u64) -> Option<[u64; N]> { let i = i as i32; if o == 0 || i < 0 { return None } match &self.objs[Self::number(o)].body { Body::Slots(s) => s.get(i as usize * N..(i as usize + 1) * N).map(|s| std::array::from_fn(|k| s[k])), _ => None } }
    #[inline(always)]
    pub fn to_list<const N: usize>(&mut self, o: u64, i: u64, v: [u64; N]) -> bool { let i = i as i32; if o == 0 || i < 0 { return false } let n = Self::number(o); self.changed(n); match &mut self.objs[n].body { Body::Slots(s) => match s.get_mut(i as usize * N..(i as usize + 1) * N) { Some(s) => { let mut k = 0; while k < N { s[k] = v[k]; k += 1; } true } None => false }, _ => false } }
    #[inline(always)]
    pub fn place_in(&self, o: u64, i: u64, a: usize) -> Option<u64> { let i = i as i32; if o == 0 || i < 0 || self.slots(o).len() < (i as usize + 1) * a { None } else { Some(o + (i as usize * a) as u64) } }
    #[inline(never)]
    pub fn new_list(&mut self, ty: usize, n: u64) -> Option<u64> { let n = n as i32; if n < 0 { return None } let s = self.types[ty].size * n as usize; Some(self.put(ty as u32, Body::Slots(vec![0; s].into()))) }
    pub fn filled(&mut self, o: u64, with: &[u64]) { for (s, v) in self.slots_mut(o).iter_mut().zip(with) { *s = *v } }
    #[inline(never)]
    pub fn made(&mut self, ty: usize) -> u64 { self.new_of(ty as u32) }
    #[inline(never)]
    pub fn boxed(&mut self, ty: usize, v: &[u64]) -> u64 { self.put(ty as u32, Body::Slots(v.into())) }
    pub fn unboxed<const N: usize>(&self, o: u64) -> Option<[u64; N]> { if o == 0 { None } else { let s = self.slots(o); Some(std::array::from_fn(|k| s[k])) } }
    #[inline(always)]
    pub fn fits(&self, o: u64, set: usize) -> bool { let t = self.type_of(o) as usize; self.casts[set][t / 64] >> (t % 64) & 1 == 1 }
    pub fn emptied(&mut self, at: u64, n: usize) -> bool { match self.cells_mut(at, 0, n) { Some(c) => { c.fill(0); true } None => false } }
    pub fn box_at(&mut self, at: u64, ty: usize) -> Option<u64> { let v: Box<[u64]> = self.cells(at, 0, self.types[ty].size)?.into(); Some(self.put(ty as u32, Body::Slots(v))) }

    // ---- Calls

    #[inline(always)]
    pub fn kind_of(&self, o: u64) -> u32 { if o & HIGH == 0 { u32::MAX } else { self.type_of(o) } }
    #[inline(always)]
    pub fn native<const N: usize>(&mut self, n: usize, with: [u64; N]) -> u64 {
        let at = self.given(with); if self.waits != 0 { return 0 } let Some(f) = self.natives[n].1 else { let w = format!("the port has no {}", self.natives[n].0); return self.fails(&w) };
        #[cfg(feature = "profile")]
        { *self.asked.entry(self.natives[n].0.clone()).or_default() += 1; }
        let v = f(self, at); self.sp = at; v
    }
    /// A method that is run step by step; what it gives back lies at the place that comes back.
    #[inline(never)]
    pub fn old(&mut self, m: usize, with: &[u64]) -> usize { let at = self.sp; if at + with.len() + 64 > STACK { self.fails("it calls itself without end"); return at } for (k, v) in with.iter().enumerate() { self.stack[at + k] = *v } self.sp = at + with.len(); self.run_at(m, at); at }
    fn run_at(&mut self, m: usize, at: usize) { let r = self.run(m); self.sp = at; if let Err(t) = r { self.waits = t.0 } }
    #[inline(never)]
    pub fn way(&self, set: usize, o: u64) -> Option<u64> { if o == 0 { return None } self.sends[set].get(&self.type_of(o)).map(|m| *m as u64) }
    /// A function that is kept: all it stands for, the last one's answer.
    #[inline(never)]
    pub fn invoke(&mut self, o: u64, with: &[u64]) -> usize {
        let at = self.sp; if o == 0 { self.fails("a function that is null is called"); return at } let n = self.slots(o).len() / 2;
        for k in 0..n {
            let s = self.slots(o); let (on, f) = (s[k * 2], s[k * 2 + 1] as usize); let own = !self.methods[f].alone as usize; if at + with.len() + 65 > STACK { self.fails("it calls itself without end"); return at }
            if own == 1 { self.stack[at] = on } for (k, v) in with.iter().enumerate() { self.stack[at + own + k] = *v } self.sp = at + own + with.len(); self.run_at(f, at); if self.waits != 0 { return at }
        }
        at
    }
}
