//! Runs a mod's program as a whole: what `src/Whole.cs` makes of its library and of our own `kit/`. For mods that keep functions, build windows out of
//! objects that know each other, and the like, which plain Rust cannot say.
//!
//! Everything is counted in slots of 64 bits; a structure takes as many as it has parts. An object is said by a number with the highest bit set, which is also
//! the place of its first variable; a place on the stack is a small number. Objects nobody knows any more go away between two calls from the game.

use std::collections::HashMap;

pub mod op {
    macro_rules! ops { ($($n:ident)*) => { ops!(@ 0; $($n)*); }; (@ $v:expr; $n:ident $($r:ident)*) => { pub const $n: u8 = $v; ops!(@ $v + 1; $($r)*); }; (@ $v:expr;) => {}; }
    // The same order as in `src/Whole.cs`.
    ops! { NOP LD LDN ST STN LDA C32 C64 STR DUP POP BIN CMP NEG NOT CONV BR BRT BRF SWITCH CALL RET VCALL NATIVE NEWOBJ NEWVAL LDF STF ADDA PICK LDS STS LDSA INIT NEWARR LDLEN
        LDELEM STELEM LDELEMA ISINST CAST BOX BOXN UNBOXN ZERO LDVF NEWDEL DELINV THROW RETHROW LEAVE ENDFIN MISS ARRDATA CATCH DEREF BOXAT FILTER
        GETF LDTF GETL LDLD CMPB INC }
    // `GETF` and those after it are not in a program: `quicken` puts them there.
}
const HIGH: u64 = 1 << 63;
const STACK: usize = 1 << 18;
pub mod flag { pub const VALUE: u32 = 1; pub const ARRAY: u32 = 2; pub const DELEGATE: u32 = 4; pub const WEAK: u32 = 8; }

pub struct Type { pub name: String, pub size: usize, pub flags: u32, refs: Vec<u32>, init: u32, names: Vec<(i64, String)> }
struct Catch { kind: u32, from: u32, to: u32, at: u32, set: u32 }
pub struct Method { pub name: String, args: usize, locals: usize, back: usize, most: usize, alone: bool, code: Vec<u32>, eh: Vec<Catch> }
pub enum Body { Slots(Box<[u64]>), Text(Vec<u16>), Gone }
struct Obj { ty: u32, mark: u8, body: Body }
/// What a round of tidying up knows of an object: nothing yet, somebody knows it, and what it knows was looked at too.
const NEW: u8 = 0; const WAITS: u8 = 1; const SEEN: u8 = 2;
#[derive(Clone, Copy, PartialEq)]
enum Phase { Rests, Looks, Sweeps }
const ROUND: usize = 20_000;
pub type Native = fn(&mut Vm, usize) -> u64;
/// A mod class the game makes one of: what it is, and how.
pub struct Make { pub ty: u32, ctor: u32, pub kind: String }
pub struct Setting { pub ty: u32, pub slot: usize, pub kind: u32, pub name: String }

/// A type that is read from a file. `kind`: 0 a class, 1 a text, 2 a whole number, 3 and 4 one with parts, 5 yes or no, 6 a list, 7 a list by names, 8 an array, 9 a longer number.
pub struct Shape { pub kind: i32, pub of: [i32; 2], pub ctor: u32, /// Its name, what it is of, and where it stands; below 0 a method: -2 and less.
    pub fields: Vec<(String, i32, isize)> }

// A few slots are moved one by one: what the compiler makes of `copy_from_slice` and `fill` leaves the module for each of them, which takes longer than ten steps.
// `read_volatile` and `write_volatile` keep it from seeing a copy in these too.
#[inline(always)]
fn put(to: &mut [u64], from: &[u64]) { for (t, f) in to.iter_mut().zip(from) { unsafe { std::ptr::write_volatile(t, std::ptr::read_volatile(f)) } } }
#[inline(always)]
fn none(all: &mut [u64]) { for t in all { unsafe { std::ptr::write_volatile(t, 0) } } }
/// `from..end` to `to`, which may lie over it.
#[inline(always)]
fn few(all: &mut [u64], from: usize, end: usize, to: usize) {
    let n = end - from; assert!(end <= all.len() && to + n <= all.len()); let p = all.as_mut_ptr();
    unsafe { if to <= from { for i in 0..n { p.add(to + i).write_volatile(p.add(from + i).read_volatile()) } } else { for i in (0..n).rev() { p.add(to + i).write_volatile(p.add(from + i).read_volatile()) } } }
}

/// Two things that nearly all code does are made one step each: a method that only gives back a variable of its object is not called but read (`GETF`), and the
/// variable of an object that lies in the method's own place comes at once (`LDTF`; the words of the second step stay for who jumps there). So do two of the method's
/// own places (`LDLD`), a comparison and the jump because of it (`CMPB`), and one more in a place of its own (`INC`). A method that gives back a variable of its object
/// and only makes it when there is none (`x ??= …`) is called only then (`GETL`; `lazy` has the variable of each such method).
fn quicken(mut all: Vec<Method>) -> (Vec<Method>, Vec<u32>) {
    // `LD 0, LDF n, DUP, BRT end …`, and at the end nothing but `RET`.
    let lazy: Vec<u32> = all.iter().map(|m| match m.code[..] { [a, b, 1, d, t, ..] if a == op::LD as u32 && b as u8 == op::LDF && d == op::DUP as u32 | 1 << 8 && t as u8 == op::BRT && m.args == 1 && m.back == 1 && m.code.get((t >> 8) as usize).is_some_and(|r| *r as u8 == op::RET) => b >> 8, _ => u32::MAX }).collect();
    let plain: Vec<Option<u32>> = all.iter().map(|m| match m.code[..] { [a, b, n, c] if a == op::LD as u32 && b as u8 == op::LDF && c as u8 == op::RET && m.args == 1 && n as usize == m.back && n < 4096 && b >> 8 < 4096 => Some(b >> 8 | n << 12), _ => None }).collect();
    for m in &mut all {
        let mut pc = 0; while let Some(&w) = m.code.get(pc) {
            let (o, a) = (w as u8, w >> 8); let long = match o { op::LDN | op::STN | op::C32 | op::VCALL | op::NATIVE | op::LDF | op::STF | op::LDS | op::STS | op::BOXAT => 1, op::C64 | op::NEWOBJ | op::NEWVAL | op::PICK => 2, op::SWITCH => a as usize, op::ARRDATA => break, _ => 0 };
            if o == op::CALL { if let Some(f) = plain[a as usize] { m.code[pc] = op::GETF as u32 | f << 8; } else if lazy[a as usize] != u32::MAX { m.code[pc] = op::GETL as u32 | a << 8; } }
            if o == op::LD && a < 4096 { if let [l, 1, ..] = m.code[pc + 1..] { if l as u8 == op::LDF && l >> 8 < 4096 { m.code[pc] = op::LDTF as u32 | (a | (l >> 8) << 12) << 8; } } }
            if o == op::LD && a < 4096 && m.code[pc] as u8 == op::LD {
                match m.code[pc + 1..] {
                    [b, f, ..] if b as u8 == op::LD && b >> 8 < 4096 && f as u8 != op::LDF => m.code[pc] = op::LDLD as u32 | (a | (b >> 8) << 12) << 8,
                    [c, 1, plus, to, ..] if c == op::C32 as u32 && plus == op::BIN as u32 && to == op::ST as u32 | a << 8 => m.code[pc] = op::INC as u32 | a << 8, _ => {}
                }
            }
            if o == op::CMP { if let Some(b) = m.code.get(pc + 1) { if matches!(*b as u8, op::BRT | op::BRF) { m.code[pc] = op::CMPB as u32 | a << 8; } } }
            pc += 1 + long;
        }
    }
    (all, lazy)
}

pub struct Vm {
    #[cfg(feature = "profile")]
    seen: Vec<u64>,
    #[cfg(feature = "profile")]
    all: u64,
    #[cfg(feature = "profile")]
    asked: HashMap<String, u64>,
    /// What a class said by its `Type` is made with: the class, how many objects it takes, the method.
    pub ctors: Vec<(u32, u32, u32)>,
    pub shapes: HashMap<u32, Shape>,
    pub types: Vec<Type>, pub methods: Vec<Method>, lazy: Vec<u32>, texts: Vec<u64>, natives: Vec<(String, Option<Native>)>, sends: Vec<HashMap<u32, u32>>, casts: Vec<Vec<u64>>, missing: Vec<String>,
    pub makes: Vec<Make>, pub settings: Vec<Setting>, enters: HashMap<String, u32>, known: Vec<((usize, usize), Option<u32>)>, begun: Vec<bool>, stack: Vec<u64>, sp: usize, objs: Vec<Obj>, free: Vec<u32>, kept: Vec<u32>, fresh: usize, deep: usize,
    phase: Phase, open: Vec<u32>, weak: Vec<u32>, came: usize, tries: usize, at: usize,
    /// How many are known, how many of them were missed, how many there are, how often the end was tried.
    #[cfg(feature = "profile")]
    pub proved: Option<(usize, usize, usize, usize)>,
    /// The numbers of the types for texts and mistakes, which natives make.
    text_type: u32, mistake: u32, static_refs: Vec<u32>, of_types: HashMap<u32, u64>, pub trace: String, /// Where the one that was caught last came from.
    pub caught: String, waits: u64,
}
/// What was thrown.
pub struct Thrown(pub u64);
type Went<T> = Result<T, Thrown>;

struct Read<'a>(&'a [u8]);
impl Read<'_> {
    fn n(&mut self) -> u32 { let (a, b) = self.0.split_at(4); self.0 = b; u32::from_le_bytes([a[0], a[1], a[2], a[3]]) }
    fn text(&mut self) -> String { let n = self.n() as usize; let (a, b) = self.0.split_at(n); self.0 = b; String::from_utf8_lossy(a).into_owned() }
    fn all<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> { (0..self.n()).map(|_| f(self)).collect() }
}
fn f4(v: u64) -> f32 { f32::from_bits(v as u32) }
fn f8(v: u64) -> f64 { f64::from_bits(v) }

impl Vm {
    pub fn read(all: &[u8], find: fn(&str) -> Option<Native>) -> Vm {
        let mut r = Read(all); assert_eq!(r.n(), 0x57535254, "this is no program");
        let natives = r.all(|r| { let n = r.text(); let f = find(&n); (n, f) }); let texts = r.all(|r| r.text());
        let types = r.all(|r| Type { name: r.text(), size: r.n() as usize, flags: r.n(), init: r.n(), refs: r.all(|r| r.n()), names: r.all(|r| { let v = r.n() as i32 as i64; (v, r.text()) }) });
        let statics = r.n() as usize; let static_refs = r.all(|r| r.n());
        let methods = r.all(|r| Method { name: r.text(), args: r.n() as usize, locals: r.n() as usize, back: r.n() as usize, most: r.n() as usize, alone: r.n() != 0, code: r.all(|r| r.n()), eh: r.all(|r| Catch { kind: r.n(), from: r.n(), to: r.n(), at: r.n(), set: r.n() }) });
        let (methods, lazy) = quicken(methods); let sends = r.all(|r| r.all(|r| (r.n(), r.n())).into_iter().collect());
        let casts = r.all(|r| { let mut b = vec![0u64; types.len() / 64 + 1]; for t in r.all(|r| r.n()) { b[t as usize / 64] |= 1 << (t % 64); } b });
        let missing = r.all(|r| r.text()); let makes = r.all(|r| Make { ty: r.n(), ctor: r.n(), kind: r.text() }); let settings = r.all(|r| Setting { ty: r.n(), slot: r.n() as usize, kind: r.n(), name: r.text() });
        let enters = r.all(|r| (r.text(), r.n())).into_iter().collect(); let ctors = r.all(|r| (r.n(), r.n(), r.n())); let (text_type, mistake) = (r.n(), r.n());
        let shapes = r.all(|r| (r.n(), Shape { kind: r.n() as i32, of: [r.n() as i32, r.n() as i32], ctor: r.n(), fields: r.all(|r| (r.text(), r.n() as i32, r.n() as i32 as isize)) })).into_iter().collect();
        let begun = vec![false; types.len()];
        let mut v = Vm {
            #[cfg(feature = "profile")]
            seen: vec![],
            #[cfg(feature = "profile")]
            all: 0,
            #[cfg(feature = "profile")]
            asked: HashMap::new(),
            ctors, shapes, types, methods, lazy, texts: vec![], natives, sends, casts, missing, makes, settings, enters, known: vec![], begun, stack: vec![0; STACK], sp: 1, objs: vec![], free: vec![], kept: vec![], fresh: 0, deep: 0, phase: Phase::Rests, open: vec![], weak: vec![], came: 0, tries: 0, at: 0,
            #[cfg(feature = "profile")]
            proved: None,
            text_type, mistake, static_refs, of_types: HashMap::new(), trace: String::new(), caught: String::new(), waits: 0 };
        // Number 0 is nothing; number 1 holds all static variables.
        v.objs.push(Obj { ty: 0, mark: NEW, body: Body::Gone }); v.objs.push(Obj { ty: u32::MAX, mark: NEW, body: Body::Slots(vec![0; statics].into()) });
        for t in texts { let o = v.text_of(&t); v.keep(o); v.texts.push(o); } v
    }

    // ---- Objects

    fn put(&mut self, ty: u32, body: Body) -> u64 {
        self.came += 1; let mut o = Obj { ty, mark: NEW, body };
        // Where the sweep has not been yet, it must find it known.
        let n = match self.free.pop() { Some(n) => { if self.phase == Phase::Sweeps && n as usize >= self.at { o.mark = SEEN } self.objs[n as usize] = o; n } None if self.phase == Phase::Sweeps => { o.mark = SEEN; self.objs.push(o); self.objs.len() as u32 - 1 } None => { self.objs.push(o); self.objs.len() as u32 - 1 } }; HIGH | (n as u64) << 32
    }
    pub fn number(o: u64) -> usize { ((o >> 32) & 0x7fff_ffff) as usize }
    /// It stays although nobody knows it.
    pub fn keep(&mut self, o: u64) { self.kept.push(Self::number(o) as u32) }
    pub fn text_of(&mut self, s: &str) -> u64 { self.units(s.encode_utf16().collect()) }
    pub fn units(&mut self, s: Vec<u16>) -> u64 { let t = self.text_type; self.put(t, Body::Text(s)) }
    pub fn new_of(&mut self, ty: u32) -> u64 { let n = self.types[ty as usize].size; self.put(ty, Body::Slots(vec![0; n].into())) }
    pub fn set_static(&mut self, at: usize, v: u64) { self.slots_mut(HIGH | 1 << 32)[at] = v; }
    /// Another with the same in it.
    pub fn again(&mut self, o: u64) -> u64 { let ty = self.type_of(o); let b = match self.body(o) { Body::Slots(s) => Body::Slots(s.clone()), Body::Text(t) => Body::Text(t.clone()), Body::Gone => Body::Gone }; self.put(ty, b) }
    /// The places in one of this type that are plain numbers.
    pub fn numbers_in(&self, ty: u32) -> Vec<usize> { let t = &self.types[ty as usize]; (0..t.size).filter(|n| !t.refs.contains(&(*n as u32))).collect() }
    pub fn array(&mut self, ty: u32, slots: Vec<u64>) -> u64 { self.put(ty, Body::Slots(slots.into())) }
    pub fn type_of(&self, o: u64) -> u32 { self.objs[Self::number(o)].ty }
    pub fn body(&self, o: u64) -> &Body { &self.objs[Self::number(o)].body }
    pub fn letters(&self, o: u64) -> &[u16] { if o == 0 { return &[] } match self.body(o) { Body::Text(t) => t, _ => &[] } }
    pub fn text(&self, o: u64) -> String { String::from_utf16_lossy(self.letters(o)) }
    pub fn slots(&self, o: u64) -> &[u64] { match self.body(o) { Body::Slots(s) => s, _ => &[] } }
    pub fn slots_mut(&mut self, o: u64) -> &mut [u64] { self.changed(Self::number(o)); match &mut self.objs[Self::number(o)].body { Body::Slots(s) => s, _ => &mut [] } }
    /// The one `System.Type` there is for a type.
    pub fn kind_object(&mut self, class: u32, of: u32) -> u64 { if let Some(o) = self.of_types.get(&of) { return *o } let o = self.new_of(class); self.slots_mut(o)[0] = of as u64; self.keep(o); self.of_types.insert(of, o); o }
    pub fn enum_name(&self, ty: u32, v: i64) -> Option<&str> { self.types[ty as usize].names.iter().find(|n| n.0 == v).map(|n| n.1.as_str()) }
    pub fn count(&self) -> usize { self.objs.len() - self.free.len() }

    fn throw(&mut self, why: &str) -> Thrown { let t = self.text_of(why); let m = self.mistake; let o = self.new_of(m); if let Some(s) = self.slots_mut(o).first_mut() { *s = t } Thrown(o) }
    /// What a mistake says of itself.
    pub fn said(&self, t: &Thrown) -> String { let o = t.0; if o == 0 { return "nothing was thrown".into() } let m = self.slots(o).first().map(|m| self.text(*m)).unwrap_or_default(); format!("{}: {m}", self.types[self.type_of(o) as usize].name) }

    fn cells(&self, at: u64, off: usize, n: usize) -> Option<&[u64]> {
        if at & HIGH != 0 { match &self.objs[Self::number(at)].body { Body::Slots(s) => s.get(at as u32 as usize + off..at as u32 as usize + off + n), _ => None } } else if at == 0 { None } else { self.stack.get(at as usize + off..at as usize + off + n) }
    }
    fn cells_mut(&mut self, at: u64, off: usize, n: usize) -> Option<&mut [u64]> {
        if at & HIGH != 0 { self.changed(Self::number(at)); match &mut self.objs[Self::number(at)].body { Body::Slots(s) => s.get_mut(at as u32 as usize + off..at as u32 as usize + off + n), _ => None } } else if at == 0 { None } else { self.stack.get_mut(at as usize + off..at as usize + off + n) }
    }
    /// `n` places from one on that a `ref` leads to.
    pub fn row(&self, at: u64, n: usize) -> Option<&[u64]> { self.cells(at, 0, n) }
    pub fn row_mut(&mut self, at: u64, n: usize) -> Option<&mut [u64]> { self.cells_mut(at, 0, n) }
    pub fn load(&self, at: u64) -> u64 { self.cells(at, 0, 1).map_or(0, |c| c[0]) }
    pub fn store(&mut self, at: u64, off: usize, v: u64) { if let Some(c) = self.cells_mut(at, off, 1) { c[0] = v } }

    // ---- What a native is given, counted from its first slot

    pub fn a(&self, n: usize) -> u64 { self.stack[n] }
    pub fn i(&self, n: usize) -> i32 { self.stack[n] as i32 }
    pub fn f(&self, n: usize) -> f32 { f4(self.stack[n]) }
    pub fn d(&self, n: usize) -> f64 { f8(self.stack[n]) }
    pub fn t(&self, n: usize) -> String { self.text(self.stack[n]) }

    /// Whether it is a text that stands in the program: its number stays as long as the mod does.
    pub fn stands(&self, o: u64) -> bool { let n = Self::number(o); n >= 2 && n < 2 + self.texts.len() }

    /// Something is written into an object that was looked at already: it is looked at again before the round ends.
    #[inline(always)]
    fn changed(&mut self, n: usize) { if self.phase == Phase::Looks { self.again_at(n) } }
    #[cold]
    fn again_at(&mut self, n: usize) { if let Some(o) = self.objs.get_mut(n) { if o.mark == SEEN && n > 1 { o.mark = WAITS; self.open.push(n as u32); } } }
    fn found(&mut self, v: u64) { if v & HIGH != 0 { let n = Self::number(v); if n > 1 && self.objs[n].mark == NEW { self.objs[n].mark = WAITS; self.open.push(n as u32); } } }
    /// Looks at objects somebody knows, and what they know, until none is left or `work` is done.
    fn look(&mut self, work: &mut usize) -> bool {
        while let Some(n) = self.open.pop() {
            let o = &mut self.objs[n as usize]; if o.mark == SEEN { continue } o.mark = SEEN; let ty = o.ty as usize;
            // Taken out for a moment, as nothing else is done with it meanwhile.
            let s = match &mut o.body { Body::Slots(s) => std::mem::take(s), _ => { *work = work.saturating_sub(1); continue } };
            let t = &self.types[ty]; let (flags, size) = (t.flags, t.size.max(1)); let refs = std::mem::take(&mut self.types[ty].refs); if flags & flag::WEAK != 0 { self.weak.push(n); }
            if flags & flag::DELEGATE != 0 { for p in s.chunks(2) { self.found(p[0]); } }
            else if flags & flag::ARRAY != 0 { if !refs.is_empty() { for e in s.chunks(size) { for r in &refs { self.found(e[*r as usize]); } } } }
            else { for r in &refs { self.found(s[*r as usize]); } }
            *work = work.saturating_sub(1 + if refs.is_empty() { 0 } else { s.len() / 8 }); self.types[ty].refs = refs; self.objs[n as usize].body = Body::Slots(s); if *work == 0 { return self.open.is_empty() }
        }
        true
    }
    /// What is known without an object that knows it.
    fn look_at_roots(&mut self) {
        for k in 0..self.kept.len() { let n = self.kept[k]; self.found(HIGH | (n as u64) << 32); }
        for k in 0..self.static_refs.len() { let v = match &self.objs[1].body { Body::Slots(s) => s[self.static_refs[k] as usize], _ => 0 }; self.found(v); }
    }
    /// Throws away what nobody knows any more, a little after each call, so that no tick waits for all of it. Only between calls: nothing on the stack is looked at.
    /// A round begins after 20,000 new objects and is done before as many have come again: what is written meanwhile is looked at again (`changed`), and what is
    /// new meanwhile is looked for like the rest.
    pub fn tidy(&mut self) {
        if self.deep > 0 { return } let came = std::mem::take(&mut self.came); self.fresh += came;
        if self.phase == Phase::Rests { if self.fresh < ROUND { return } self.fresh = 0; self.phase = Phase::Looks; self.tries = 0; self.open.clear(); self.weak.clear(); self.look_at_roots(); }
        // A program that makes very much at once gets as much done at once: else it would never end.
        let share = came * (3 * self.objs.len() / ROUND + 2) + 50; let mut work = if self.fresh > 10 * ROUND { usize::MAX } else { share.min(20_000) };
        if self.phase == Phase::Looks {
            if !self.look(&mut work) { return }
            // The end of it is one piece: from the roots once more until nothing is open. Usually next to nothing is.
            self.look_at_roots(); self.tries += 1; if self.tries > 50 { work = usize::MAX } work = work.max(500); if !self.look(&mut work) { return }
            for n in std::mem::take(&mut self.weak) { let to = self.slots(HIGH | (n as u64) << 32)[0]; if to & HIGH != 0 && self.objs[Self::number(to)].mark == NEW { self.slots_mut(HIGH | (n as u64) << 32)[0] = 0; } }
            #[cfg(feature = "profile")]
            self.prove();
            self.phase = Phase::Sweeps; self.at = 2; return;
        }
        while self.at < self.objs.len() && work > 0 {
            let n = self.at; self.at += 1; work -= 1; let o = &mut self.objs[n]; if matches!(o.body, Body::Gone) { continue } if o.mark == NEW { o.body = Body::Gone; self.free.push(n as u32); } else { o.mark = NEW; }
        }
        if self.at >= self.objs.len() { self.phase = Phase::Rests; self.at = 0; }
    }
    /// Looks at everything once more in one go: whatever somebody knows must be marked now.
    #[cfg(feature = "profile")]
    fn prove(&mut self) {
        let mut seen = vec![false; self.objs.len()]; let mut open: Vec<usize> = self.kept.iter().map(|n| *n as usize).collect(); let to = |v: u64, open: &mut Vec<usize>| if v & HIGH != 0 { open.push(Self::number(v)) };
        if let Body::Slots(s) = &self.objs[1].body { for r in &self.static_refs { to(s[*r as usize], &mut open); } } let (mut all, mut lost) = (0, 0);
        while let Some(n) = open.pop() {
            if n < 2 || seen[n] { continue } seen[n] = true; all += 1; let o = &self.objs[n]; if o.mark == NEW { lost += 1; } let Body::Slots(s) = &o.body else { continue }; let t = &self.types[o.ty as usize];
            if t.flags & flag::DELEGATE != 0 { for p in s.chunks(2) { to(p[0], &mut open); } } else if t.flags & flag::ARRAY != 0 { if !t.refs.is_empty() { for e in s.chunks(t.size.max(1)) { for r in &t.refs { to(e[*r as usize], &mut open); } } } } else { for r in &t.refs { to(s[*r as usize], &mut open); } }
        }
        self.proved = Some((all, lost, self.objs.len() - self.free.len(), self.tries));
    }

    // ---- Running

    /// A method of the kit's `Host`, by its name; numbers as they are.
    pub fn enter(&mut self, name: &str, args: &[u64]) -> Went<u64> { // Few names come, each from its own place in the mod: that place is looked for first.
        let at = (name.as_ptr() as usize, name.len()); let m = match self.known.iter().find(|k| k.0 == at) { Some(k) => k.1, None => { let m = self.enters.get(name).copied(); if self.known.len() < 40 { self.known.push((at, m)); } m } };
        let Some(m) = m else { return Ok(0) }; self.trace.clear(); let r = self.call(m, args); if self.deep == 0 { self.sp = 1; /* What went wrong is read first. */ if r.is_ok() { self.tidy(); } } r }
    pub fn call(&mut self, m: u32, args: &[u64]) -> Went<u64> {
        let from = self.sp; for a in args { self.stack[self.sp] = *a; self.sp += 1; } let back = self.methods[m as usize].back;
        let r = self.run(m as usize); let v = if back > 0 && r.is_ok() { self.stack[from] } else { 0 }; self.sp = from; r.map(|_| v)
    }
    /// One of the mod's classes, made with its constructor without arguments.
    pub fn make(&mut self, n: usize) -> Went<u64> { let o = self.make_loose(n)?; self.keep(o); Ok(o) }
    /// One more of it, which goes when nobody knows it any more.
    pub fn make_loose(&mut self, n: usize) -> Went<u64> { let (t, c) = (self.makes[n].ty, self.makes[n].ctor); let o = self.new_of(t); self.call(c, &[o])?; Ok(o) }
    fn begin(&mut self, t: usize) -> Went<()> { if self.begun[t] { return Ok(()) } self.begun[t] = true; let c = self.types[t].init; if c > 0 { self.call(c - 1, &[])?; } Ok(()) }

    fn run(&mut self, m: usize) -> Went<()> {
        if self.deep > 60 { return Err(self.throw("it calls itself without end")) }
        self.deep += 1; let r = self.go(m); self.deep -= 1; r
    }
    /// The arguments are on the stack; what comes back takes their place.
    fn go(&mut self, first: usize) -> Went<()> {
        struct Frame { m: usize, pc: usize, base: usize, floor: usize, open: Vec<Open> }
        /// What goes on after a `finally`: at a place, or what was thrown goes on.
        enum Open { To(u32), Thrown(u64) }
        let mut frames: Vec<Frame> = Vec::with_capacity(16); let mut m = first; let mut pc = 0usize; let mut code: *const u32; let mut base; let mut floor; let mut open: Vec<Open> = Vec::new(); let mut caught = 0u64; let mut past: Option<(u32, usize)> = None;
        let mut sp = self.sp;
        macro_rules! enter { ($m:expr) => {{ m = $m; let t = &self.methods[m]; code = t.code.as_ptr(); base = sp - t.args; floor = base + t.args + t.locals; let most = floor + t.most + 8; if most > STACK || frames.len() > 4000 { return Err(self.throw("it calls itself without end")) } none(&mut self.stack[base + t.args..floor]); sp = floor; pc = 0; }}; }
        // The top of the stack is `sp` here; `self.sp` is told before anything else runs.
        let st = self.stack.as_mut_ptr(); enter!(m);
        loop {
            // One step; a mistake in it is looked for a `catch` below.
            #[cfg(feature = "profile")]
            if self.steps(m) { let mut w = self.methods[m].name.clone(); for f in frames.iter().rev() { w.push_str(" < "); w.push_str(&self.methods[f.m].name); } return Err(self.throw(&format!("it takes too long: {w}"))) }
            let went: Went<()> = 'step: {
                macro_rules! fail { ($($t:tt)*) => {{ let w = format!($($t)*); break 'step Err(self.throw(&w)) }}; }
                // The stack never moves, and `enter!` has looked whether the method has room on it.
                macro_rules! pop { () => {{ sp -= 1; unsafe { *st.add(sp) } }}; }
                macro_rules! push { ($v:expr) => {{ let v_ = $v; unsafe { *st.add(sp) = v_ }; sp += 1; }}; }
                // Safe: jumps lead within the method, and each ends with a `RET`, a jump or a `THROW` (`Whole.cs`); the methods never change.
                macro_rules! word { () => {{ let w = unsafe { *code.add(pc) }; pc += 1; w }}; }
                macro_rules! call { ($n:expr) => {{ let n_ = $n; frames.push(Frame { m, pc, base, floor, open: std::mem::take(&mut open) }); enter!(n_); }}; }
                let w = word!(); let a = (w >> 8) as usize;
                match w as u8 {
                    op::NOP => {}
                    op::LD => push!(unsafe { *st.add(base + a) }),
                    op::LDN => { let n = word!() as usize; few(&mut self.stack, base + a, base + a + n, sp); sp += n; }
                    op::ST => { let v = pop!(); unsafe { *st.add(base + a) = v } }
                    op::STN => { let n = word!() as usize; sp -= n; few(&mut self.stack, sp, sp + n, base + a); }
                    op::LDA => push!((base + a) as u64),
                    op::C32 => push!(word!() as u64),
                    op::C64 => { let l = word!() as u64; push!(l | (word!() as u64) << 32) }
                    op::STR => push!(self.texts[a]),
                    op::DUP => { few(&mut self.stack, sp - a, sp, sp); sp += a; }
                    op::POP => sp -= a,
                    op::BIN => {
                        let (y, x) = (pop!(), pop!()); let (i, j) = (x as i32, y as i32); let (l, k) = (x as i64, y as i64); if (a / 4 == 3 || a / 4 == 4 || a / 4 == 10 || a / 4 == 11) && (a % 4 == 0 && j == 0 || a % 4 == 1 && k == 0) { fail!("divided by zero") }
                        const T: usize = 4;
                        push!(match a {
                            0 => i.wrapping_add(j) as u32 as u64, 1 => l.wrapping_add(k) as u64, 2 => (f4(x) + f4(y)).to_bits() as u64, 3 => (f8(x) + f8(y)).to_bits(),
                            4 => i.wrapping_sub(j) as u32 as u64, 5 => l.wrapping_sub(k) as u64, 6 => (f4(x) - f4(y)).to_bits() as u64, 7 => (f8(x) - f8(y)).to_bits(),
                            8 => i.wrapping_mul(j) as u32 as u64, 9 => l.wrapping_mul(k) as u64, 10 => (f4(x) * f4(y)).to_bits() as u64, 11 => (f8(x) * f8(y)).to_bits(),
                            12 => i.wrapping_div(j) as u32 as u64, 13 => l.wrapping_div(k) as u64, 14 => (f4(x) / f4(y)).to_bits() as u64, 15 => (f8(x) / f8(y)).to_bits(),
                            16 => i.wrapping_rem(j) as u32 as u64, 17 => l.wrapping_rem(k) as u64, 18 => (f4(x) % f4(y)).to_bits() as u64, 19 => (f8(x) % f8(y)).to_bits(),
                            _ => { let (long, i, j) = (a % T == 1, x as u32, y as u32); match a / T { 5 => x & y, 6 => x | y, 7 => x ^ y, 8 => if long { x.wrapping_shl(y as u32) } else { i.wrapping_shl(j) as u64 }, 9 => if long { (x as i64).wrapping_shr(y as u32) as u64 } else { (i as i32).wrapping_shr(j) as u32 as u64 }, 10 => if long { x / y } else { (i / j) as u64 }, 11 => if long { x % y } else { (i % j) as u64 }, _ => if long { x.wrapping_shr(y as u32) } else { i.wrapping_shr(j) as u64 } } }
                        })
                    }
                    op::CMP | op::CMPB => {
                        let (y, x) = (pop!(), pop!()); let o = match a % 4 { 0 => Some((x as i32).cmp(&(y as i32))), 1 => Some((x as i64).cmp(&(y as i64))), 2 => f4(x).partial_cmp(&f4(y)), _ => f8(x).partial_cmp(&f8(y)) }; use std::cmp::Ordering::*;
                        let so = match a / 4 { 0 => o == Some(Equal), 1 => o == Some(Greater), 2 => o == Some(Less), 3 => if a % 4 < 2 { if a % 4 == 0 { x as u32 > y as u32 } else { x > y } } else { o.is_none() || o == Some(Greater) }, _ => if a % 4 < 2 { if a % 4 == 0 { (x as u32) < y as u32 } else { x < y } } else { o.is_none() || o == Some(Less) } };
                        if w as u8 == op::CMP { push!(so as u64) } else { let j = word!(); if so == (j as u8 == op::BRT) { pc = (j >> 8) as usize } }
                    }
                    op::NEG => { let x = pop!(); push!(match a { 0 => (x as i32).wrapping_neg() as u32 as u64, 1 => (x as i64).wrapping_neg() as u64, 2 => (-f4(x)).to_bits() as u64, _ => (-f8(x)).to_bits() }) }
                    op::NOT => { let x = pop!(); push!(if a == 0 { !(x as u32) as u64 } else { !x }) }
                    op::CONV => {
                        let x = pop!(); let to = a % 16;
                        push!(if a / 16 < 2 {
                            let v = if a / 16 == 0 { if matches!(to, 7 | 10) { x as u32 as i64 } else { x as i32 as i64 } } else { x as i64 };
                            match to { 0 => v as i8 as i32 as u32 as u64, 1 => v as u8 as u64, 2 => v as i16 as i32 as u32 as u64, 3 => v as u16 as u64, 4 | 5 => v as u32 as u64, 6 | 7 => v as u64, 8 => (v as f32).to_bits() as u64, 9 => (v as f64).to_bits(), _ => (if a / 16 == 0 { v as f64 } else { v as u64 as f64 }).to_bits() }
                        } else {
                            let v = if a / 16 == 2 { f4(x) as f64 } else { f8(x) };
                            match to { 0 => v as i64 as i8 as i32 as u32 as u64, 1 => v as i64 as u8 as u64, 2 => v as i64 as i16 as i32 as u32 as u64, 3 => v as i64 as u16 as u64, 4 => v as i32 as u32 as u64, 5 => v as u32 as u64, 6 => v as i64 as u64, 7 => v as u64, 8 => (if a / 16 == 2 { f4(x) } else { v as f32 }).to_bits() as u64, _ => v.to_bits() }
                        })
                    }
                    op::GETF => {
                        let (off, n) = (a & 0xfff, a >> 12); let at = pop!();
                        if at & HIGH == 0 && at != 0 { few(&mut self.stack, at as usize + off, at as usize + off + n, sp); }
                        else { let (stack, objs) = (&mut self.stack, &self.objs); let from = at as u32 as usize + off; match objs.get(Self::number(at)).map(|o| &o.body) { Some(Body::Slots(s)) if at != 0 && s.len() >= from + n => put(&mut stack[sp..sp + n], &s[from..from + n]), _ => fail!("something that is null is asked ({})", self.methods[m].name) } }
                        sp += n;
                    }
                    op::LDTF => { let at = unsafe { *st.add(base + (a & 0xfff)) }; let Some(v) = self.cells(at, a >> 12, 1).map(|c| c[0]) else { fail!("something that is null is read ({})", self.methods[m].name) }; push!(v); pc += 2; }
                    op::LDLD => { unsafe { *st.add(sp) = *st.add(base + (a & 0xfff)); *st.add(sp + 1) = *st.add(base + (a >> 12)); } sp += 2; pc += 1; }
                    op::INC => { unsafe { let at = st.add(base + a); *at = (*at as i32).wrapping_add(*code.add(pc + 1) as i32) as u32 as u64; } pc += 4; }
                    op::GETL => {
                        let at = self.stack[sp - 1]; let v = if at & HIGH != 0 { self.cells(at, self.lazy[a] as usize, 1).map_or(0, |c| c[0]) } else { 0 };
                        if v != 0 { self.stack[sp - 1] = v } else { call!(a) }
                    }
                    op::BR => pc = a,
                    op::BRT => if pop!() != 0 { pc = a },
                    op::BRF => if pop!() == 0 { pc = a },
                    op::SWITCH => { let v = pop!() as u32 as usize; pc = if v < a { self.methods[m].code[pc + v] as usize } else { pc + a } }
                    op::CALL => call!(a),
                    op::RET => {
                        let n = self.methods[m].back; few(&mut self.stack, sp - n, sp, base); sp = base + n;
                        let Some(f) = frames.pop() else { return Ok(()) }; m = f.m; code = self.methods[m].code.as_ptr(); pc = f.pc; base = f.base; floor = f.floor; open = f.open;
                    }
                    op::VCALL => {
                        let n = word!() as usize; let on = self.stack[sp - n - 1]; if on & HIGH == 0 { fail!("something that is null is asked ({})", self.methods[m].name) }
                        let t = self.type_of(on); let Some(to) = self.sends[a].get(&t) else { fail!("{} does not do what is asked of it in {}", self.types[t as usize].name, self.methods[m].name) }; call!(*to as usize)
                    }
                    op::NATIVE => {
                        let n = word!() as usize; let back = n >> 16; let n = n & 0xffff; let Some(f) = self.natives[a].1 else { fail!("the port has no {}", self.natives[a].0) }; let at = sp - n;
                        #[cfg(feature = "profile")]
                        { *self.asked.entry(self.natives[a].0.clone()).or_default() += 1; }
                        // Something in it may have been thrown by what it called.
                        self.sp = sp; let v = f(self, at); sp = at; if back > 0 { push!(v) } if let Some(t) = self.pending() { break 'step Err(t) }
                    }
                    op::NEWOBJ => { let (c, n) = (word!() as usize, word!() as usize); let o = self.new_of(a as u32); few(&mut self.stack, sp - n, sp, sp - n + 2); self.stack[sp - n] = o; self.stack[sp - n + 1] = o; sp += 2; call!(c) }
                    op::NEWVAL => { let (c, n) = (word!() as usize, word!() as usize); let at = sp - n; few(&mut self.stack, at, sp, at + a + 1); self.stack[at..at + a].fill(0); self.stack[at + a] = at as u64; sp += a + 1; call!(c) }
                    op::LDF => {
                        let n = word!() as usize; let at = pop!();
                        if n == 1 { let Some(v) = self.cells(at, a, 1).map(|c| c[0]) else { fail!("something that is null is read ({})", self.methods[m].name) }; push!(v) }
                        else if at & HIGH == 0 && at != 0 { few(&mut self.stack, at as usize + a, at as usize + a + n, sp); sp += n; }
                        else { let (stack, objs) = (&mut self.stack, &self.objs); let from = at as u32 as usize + a; match objs.get(Self::number(at)).map(|o| &o.body) { Some(Body::Slots(s)) if s.len() >= from + n => put(&mut stack[sp..sp + n], &s[from..from + n]), _ => fail!("something that is null is read ({})", self.methods[m].name) } sp += n; }
                    }
                    op::STF => {
                        let n = word!() as usize; sp -= n + 1; let at = self.stack[sp]; let from = sp + 1;
                        if at & HIGH == 0 && at != 0 { few(&mut self.stack, from, from + n, at as usize + a); }
                        else { self.changed(Self::number(at)); let (stack, objs) = (&self.stack, &mut self.objs); let to = at as u32 as usize + a; match objs.get_mut(Self::number(at)).map(|o| &mut o.body) { Some(Body::Slots(s)) if s.len() >= to + n => put(&mut s[to..to + n], &stack[from..from + n]), _ => fail!("something that is null is changed ({})", self.methods[m].name) } }
                    }
                    op::ADDA => { let at = pop!(); if at == 0 { fail!("something that is null is read ({})", self.methods[m].name) } push!(at + a as u64) }
                    op::PICK => { let (off, n) = (word!() as usize, word!() as usize); let at = sp - a; few(&mut self.stack, at + off, at + off + n, at); sp = at + n; }
                    op::LDS => { let n = word!() as usize; let (stack, objs) = (&mut self.stack, &self.objs); if let Body::Slots(s) = &objs[1].body { put(&mut stack[sp..sp + n], &s[a..a + n]) } sp += n; }
                    op::STS => { let n = word!() as usize; sp -= n; let (stack, objs) = (&self.stack, &mut self.objs); if let Body::Slots(s) = &mut objs[1].body { put(&mut s[a..a + n], &stack[sp..sp + n]) } }
                    op::LDSA => push!(HIGH | 1 << 32 | a as u64),
                    op::INIT => if !self.begun[a] { self.sp = sp; if let Err(t) = self.begin(a) { break 'step Err(t) } },
                    op::NEWARR => { let n = pop!() as i32; if n < 0 { fail!("a list with fewer than no places") } let s = self.types[a].size * n as usize; let o = self.put(a as u32, Body::Slots(vec![0; s].into())); push!(o) }
                    op::LDLEN => { let o = pop!(); if o == 0 { fail!("a list that is null is counted ({})", self.methods[m].name) } let n = self.slots(o).len() / a.max(1); push!(n as u64) }
                    op::LDELEM => { let (i, o) = (pop!() as i32, pop!()); if o == 0 { fail!("a list that is null is read ({})", self.methods[m].name) } if i < 0 { fail!("place {i} of a list ({})", self.methods[m].name) } let (stack, objs) = (&mut self.stack, &self.objs); match &objs[Self::number(o)].body { Body::Slots(s) if s.len() >= (i as usize + 1) * a => put(&mut stack[sp..sp + a], &s[i as usize * a..(i as usize + 1) * a]), _ => fail!("place {i} of a list ({})", self.methods[m].name) } sp += a; }
                    op::STELEM => { sp -= a + 2; let (o, i, from) = (self.stack[sp], self.stack[sp + 1] as i32, sp + 2); if o == 0 || i < 0 { fail!("place {i} of a list ({})", self.methods[m].name) } self.changed(Self::number(o)); let (stack, objs) = (&self.stack, &mut self.objs); match &mut objs[Self::number(o)].body { Body::Slots(s) if s.len() >= (i as usize + 1) * a => put(&mut s[i as usize * a..(i as usize + 1) * a], &stack[from..from + a]), _ => fail!("place {i} of a list ({})", self.methods[m].name) } }
                    op::LDELEMA => { let (i, o) = (pop!() as i32, pop!()); if o == 0 || i < 0 || self.slots(o).len() < (i as usize + 1) * a { fail!("place {i} of a list ({})", self.methods[m].name) } push!(o + (i as usize * a) as u64) }
                    op::ISINST | op::CAST => { let o = self.stack[sp - 1]; if o != 0 { let t = self.type_of(o) as usize; if self.casts[a][t / 64] >> (t % 64) & 1 == 0 { if w as u8 == op::CAST { fail!("{} is something else than {} takes it for", self.types[t].name, self.methods[m].name) } self.stack[sp - 1] = 0; } } }
                    op::BOX => { let n = self.types[a].size; sp -= n; let s = self.stack[sp..sp + n].to_vec(); let o = self.put(a as u32, Body::Slots(s.into())); push!(o) }
                    // `T?`: whether there is one stands in its first place.
                    op::BOXN => { let n = self.types[a].size; sp -= n + 1; let o = if self.stack[sp] == 0 { 0 } else { let s = self.stack[sp + 1..sp + 1 + n].to_vec(); self.put(a as u32, Body::Slots(s.into())) }; push!(o) }
                    op::UNBOXN => { let o = pop!(); if o == 0 { self.stack[sp..sp + a + 1].fill(0) } else { let s = self.slots(o)[..a].to_vec(); self.stack[sp] = 1; self.stack[sp + 1..sp + 1 + a].copy_from_slice(&s) } sp += a + 1; }
                    op::ZERO => { let at = pop!(); let Some(c) = self.cells_mut(at, 0, a) else { fail!("something that is null is emptied") }; c.fill(0) }
                    op::LDVF => { let on = pop!(); if on == 0 { fail!("something that is null is asked") } let t = self.type_of(on); let Some(to) = self.sends[a].get(&t) else { fail!("{} does not do that", self.types[t as usize].name) }; push!(*to as u64) }
                    op::NEWDEL => { let (f, on) = (pop!(), pop!()); let o = self.put(a as u32, Body::Slots(vec![on, f].into())); push!(o) }
                    op::DELINV => {
                        let at = sp - a - 1; let o = self.stack[at]; if o == 0 { fail!("a function that is null is called ({})", self.methods[m].name) } let all = self.slots(o); let last = all.len() - 2; let (on, f) = (all[last], all[last + 1] as usize);
                        if last > 0 { let all = all[..last].to_vec(); let args = self.stack[at + 1..sp].to_vec(); self.sp = sp; for p in all.chunks(2) { let mut with = if self.methods[p[1] as usize].alone { vec![] } else { vec![p[0]] }; with.extend(&args); if let Err(t) = self.call(p[1] as u32, &with) { break 'step Err(t) } } }
                        if self.methods[f].alone { few(&mut self.stack, at + 1, sp, at); sp -= 1; } else { self.stack[at] = on; } call!(f)
                    }
                    op::THROW => { let o = pop!(); break 'step Err(if o == 0 { self.throw("null is thrown") } else { Thrown(o) }) }
                    op::RETHROW => break 'step Err(Thrown(caught)),
                    op::LEAVE => { sp = floor; let at = pc as u32 - 1; open.push(Open::To(a as u32)); pc = Self::next_finally(&self.methods[m], at, a as u32).map_or_else(|| { open.pop(); a }, |f| f as usize); }
                    op::ENDFIN => { let at = pc as u32 - 1; match open.pop() { Some(Open::To(to)) => match Self::next_finally(&self.methods[m], at, to) { Some(f) => { open.push(Open::To(to)); pc = f as usize } None => pc = to as usize }, Some(Open::Thrown(t)) => break 'step Err(Thrown(t)), None => fail!("an end without a beginning") } }
                    op::CATCH => { caught = self.stack[sp - 1]; }
                    // `catch … when`: it is this one, or the next that fits.
                    op::FILTER => { let v = pop!(); let (from, to) = { let c = &self.methods[m].eh[a]; (c.from, c.set) }; if v as u32 == 0 { past = Some((from, a + 1)); break 'step Err(Thrown(caught)) } sp = floor; self.stack[sp] = caught; sp += 1; pc = to as usize; }
                    op::MISS => fail!("{} is not known", self.missing[a]),
                    op::ARRDATA => { let o = pop!(); let n = self.slots(o).len(); for i in 0..n { let mut v = self.methods[m].code[pc + i * a] as u64; if a == 2 { v |= (self.methods[m].code[pc + i * 2 + 1] as u64) << 32 } self.slots_mut(o)[i] = v; } pc += n * a; }
                    // What lies under the arguments: what it leads to, or as an object.
                    op::DEREF => { let n = sp - 1 - a; let Some(v) = self.cells(self.stack[n], 0, 1).map(|c| c[0]) else { fail!("something that is null is read") }; self.stack[n] = v; }
                    op::BOXAT => { let t = word!(); let n = sp - 1 - a; let size = self.types[t as usize].size; let Some(v) = self.cells(self.stack[n], 0, size).map(|c| c.to_vec()) else { fail!("something that is null is read") }; let o = self.put(t, Body::Slots(v.into())); self.stack[n] = o; }
                    n => fail!("step {n} is not known"),
                }
                Ok(())
            };
            let Err(Thrown(t)) = went else { continue };
            // Outwards: the innermost `try` around the place first.
            loop {
                let (at, after) = past.take().unwrap_or((pc as u32 - 1, 0)); if self.trace.len() < 600 { let n = self.methods[m].name.clone(); self.trace.push_str(if self.trace.is_empty() { "in " } else { " < " }); self.trace.push_str(&n); }
                let ty = self.type_of(t) as usize; let found = self.methods[m].eh.iter().skip(after).find(|c| at >= c.from && at < c.to && (c.kind != 0 || self.casts[c.set as usize][ty / 64] >> (ty % 64) & 1 == 1)).map(|c| (c.kind, c.at));
                if let Some((kind, to)) = found { sp = floor; pc = to as usize; if kind == 0 || kind == 3 { self.stack[sp] = t; sp += 1; self.caught = std::mem::take(&mut self.trace); } else { open.push(Open::Thrown(t)); } break }
                let Some(f) = frames.pop() else { return Err(Thrown(t)) }; m = f.m; code = self.methods[m].code.as_ptr(); pc = f.pc; base = f.base; floor = f.floor; open = f.open;
            }
        }
    }
    /// One more step in this method; true when the call has had far too many.
    #[cfg(feature = "profile")]
    #[inline]
    fn steps(&mut self, m: usize) -> bool { if self.seen.is_empty() { self.seen = vec![0; self.methods.len()]; } self.seen[m] += 1; self.all += 1; if self.all > 400_000_000 { self.all = 0; true } else { false } }
    #[cfg(feature = "profile")]
    pub fn rest(&mut self) { self.all = 0 }
    /// What took the most steps, and what was asked of the port most often, since the last time.
    #[cfg(feature = "profile")]
    pub fn most(&mut self) -> Vec<String> {
        let mut a: Vec<_> = self.seen.iter().zip(&self.methods).map(|(n, m)| (*n, m.name.clone())).collect(); a.sort(); a.reverse(); a.truncate(30); self.seen.fill(0);
        let mut b: Vec<_> = self.asked.drain().map(|(k, n)| (n, k)).collect(); b.sort(); b.reverse(); b.truncate(15); a.into_iter().chain(b).map(|(n, k)| format!("{n:>12} {k}")).collect()
    }
    /// The innermost `finally` that lies around `at` and not around `to`.
    fn next_finally(m: &Method, at: u32, to: u32) -> Option<u32> { m.eh.iter().find(|c| c.kind == 1 && at >= c.from && at < c.to && !(to >= c.from && to < c.to)).map(|c| c.at) }
    fn pending(&mut self) -> Option<Thrown> { if self.waits == 0 { None } else { Some(Thrown(std::mem::take(&mut self.waits))) } }
    /// From within a native.
    pub fn fails(&mut self, why: &str) -> u64 { let t = self.throw(why); self.waits = t.0; 0 }
    pub fn fails_with(&mut self, t: Thrown) -> u64 { self.waits = t.0; 0 }
}
