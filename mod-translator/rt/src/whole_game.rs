//! What a mod's program that runs as a whole (`whole.rs`) asks of the world: the functions `N` (`kit/Core.cs`, numbers and texts) and `G` (`kit/Game.cs`, the
//! game). And what the written `lib.rs` of such a mod calls.
pub fn seen(w: &str) { tell(w) }
use crate::whole::*;
use std::cell::RefCell;
use trs_mod::{numbers::*, *};

// What a window works out from nothing (0 / 0) is no place: the picture is not drawn, as on a real screen; the port would refuse it.
fn real(all: &[f32]) -> bool { all.iter().all(|x| x.is_finite()) }
fn sprite(at: (i32, f32, f32), name: &str, part: [f32; 4], color: [u8; 4], turn: f32, origin: (f32, f32), scale: (f32, f32), flip: i32) { if real(&part) && real(&[at.1, at.2, turn, origin.0, origin.1, scale.0, scale.1]) { trs_mod::sprite(at, name, part, color, turn, origin, scale, flip) } }
fn text(at: (i32, f32, f32), id: i32, scale: f32, color: u32, s: &str) { if real(&[at.1, at.2, scale]) { trs_mod::text(at, id, scale, color, s) } }
fn item_icon(middle: (f32, f32), limit: f32, scale: f32, color: [u8; 4], kind: i32, stack: i32) { if real(&[middle.0, middle.1, limit, scale]) { trs_mod::item_icon(middle, limit, scale, color, kind, stack) } }

/// What the mod brings beside its program.
pub struct About {
    pub name: &'static str, pub version: &'static str, pub title: &'static str,
    /// The way in the mod, and the name here.
    pub pictures: &'static [(&'static str, &'static str)], pub files: &'static [(&'static str, &'static [u8])], pub texts: &'static [(&'static str, &'static str)],
}
struct Mod { vm: Vm, configs: Vec<(u64, u32, Vec<f32>)>, said: Vec<String> }
thread_local! { static MOD: RefCell<Option<Mod>> = const { RefCell::new(None) }; static ABOUT: std::cell::Cell<Option<&'static About>> = const { std::cell::Cell::new(None) }; }
fn about() -> &'static About { ABOUT.get().expect("the mod has begun") }

fn b(v: bool) -> u64 { v as u64 }
fn d(v: f64) -> u64 { v.to_bits() }
fn f(v: f32) -> u64 { v.to_bits() as u64 }
fn i(v: i32) -> u64 { v as u32 as u64 }
fn t(v: &mut Vm, s: &str) -> u64 { v.text_of(s) }
fn text_or_none(v: &mut Vm, s: Option<&str>) -> u64 { s.map_or(0, |s| v.text_of(s)) }

/// The parts of the mod's settings the player does not set on a page of ours: the mod keeps them itself.
fn own_places(v: &Vm, ty: u32) -> Vec<usize> { v.numbers_in(ty).into_iter().filter(|n| !v.settings.iter().any(|s| s.kind < 4 && s.ty == ty && s.slot == *n)).collect() }
/// They come back when the character does.
pub fn player_enter(p: i32) {
    if p == of_world(world::ME) as i32 { MOD.with_borrow_mut(|m| if let Some(m) = m { for n in 0..m.configs.len() {
        let (o, ty) = (m.configs[n].0, m.configs[n].1); let t = kept_text(Player(p), &format!("config_{}", snake(&m.vm.types[ty as usize].name))); if t.is_empty() { continue } let own = own_places(&m.vm, ty);
        for x in t.split(' ') {
            // What the mod has changed itself counts until the player sets it on our page again.
            let mut p = x.split(':'); let (Some(n), Some(x), then) = (p.next().and_then(|n| n.parse::<usize>().ok()), p.next().and_then(|x| x.parse::<u64>().ok()), p.next().unwrap_or("")) else { continue };
            if own.contains(&n) || m.vm.settings.iter().any(|s| s.kind < 4 && s.ty == ty && s.slot == n && Ok(set_to(&s.name)) == then.parse()) { m.vm.slots_mut(o)[n] = x; }
        } call(m, "Changed", &[o]);
    } }); }
    enter("Enter", &[p]);
}

/// As .NET writes it: the shortest that is read back as the same; large and small ones with an `E`.
fn number(x: f64, single: bool) -> String {
    if x.is_nan() { return "NaN".into() } if x.is_infinite() { return if x > 0.0 { "∞" } else { "-∞" }.into() } if x == 0.0 { return "0".into() }
    let e = if single { format!("{:e}", x as f32) } else { format!("{x:e}") }; let (m, p) = e.split_once('e').unwrap_or((&e, "0")); let p: i32 = p.parse().unwrap_or(0);
    if p >= if single { 9 } else { 15 } || p < -5 { format!("{m}E{}{:02}", if p < 0 { '-' } else { '+' }, p.abs()) } else if single { format!("{}", x as f32) } else { format!("{x}") }
}
/// Half a one goes away from zero.
fn places(x: f64, least: usize, most: usize, groups: bool) -> String {
    let p = 10f64.powi(most as i32); let r = (x.abs() * p).round() / p; let mut s = format!("{r:.most$}"); if most > least { while s.ends_with('0') && s.len() - s.find('.').unwrap_or(0) - 1 > least { s.pop(); } if s.ends_with('.') { s.pop(); } }
    if groups { let whole = s.find('.').unwrap_or(s.len()); let mut n = whole; while n > 3 { n -= 3; s.insert(n, ','); } } if x < 0.0 && r != 0.0 { s.insert(0, '-'); } s
}
fn index(s: &[u16], w: &[u16], from: usize) -> i32 { if w.is_empty() { return from as i32 } if from >= s.len() { return -1 } s[from..].windows(w.len()).position(|x| x == w).map_or(-1, |n| (n + from) as i32) }
fn slots_into(v: &mut Vm, on: u64, at: usize, of: i32, value: u64) {
    if value == 0 { return } let kind = v.shapes.get(&(of as u32)).map_or(0, |s| s.kind); let x = if matches!(kind, 2 | 3 | 4 | 5 | 9) { v.slots(value).first().copied().unwrap_or(0) } else { value }; if let Some(c) = v.slots_mut(on).get_mut(at) { *c = x }
}
fn as_object(v: &mut Vm, of: i32, x: u64) -> u64 { if of < 0 || !v.shapes.get(&(of as u32)).is_some_and(|s| matches!(s.kind, 2 | 3 | 4 | 5 | 9)) { return x } let o = v.new_of(of as u32); v.slots_mut(o)[0] = x; o }
fn made_again(v: &mut Vm, ty: u32) -> u64 { let Some(n) = v.makes.iter().position(|m| m.ty == ty) else { return v.fails("this kind cannot be made again") }; match v.make_loose(n) { Ok(o) => o, Err(e) => v.fails_with(e) } }

fn value_at(what: i32, slot: i32, n: i32) -> f32 { match what { what::NPC => Npc(slot).get(n), what::PLAYER => Player(slot).get(n), what::PROJECTILE => Projectile(slot).get(n), what::DUST => Dust(slot).get(n), what::ITEM => Item(slot).get(n), _ => of_world(n) } }
thread_local! { static NAMED: RefCell<Vec<[i32; 6]>> = const { RefCell::new(Vec::new()) }; }
/// The number of a value the kit says by its name. A text that stands in the program is looked for once.
fn named(v: &mut Vm, what: i32, name: u64) -> Option<i32> {
    let at = Vm::number(name); let once = v.stands(name) && (0..6).contains(&what); if once { let n = NAMED.with_borrow(|a| a.get(at).map_or(-1, |x| x[what as usize])); if n >= 0 { return Some(n) } }
    let n = v.text(name); let Some(x) = field(what, &n) else { v.fails(&format!("the port has no value {n}")); return None };
    if once { NAMED.with_borrow_mut(|a| { if a.len() <= at { a.resize(at + 1, [-1; 6]) } a[at][what as usize] = x; }) } Some(x)
}
/// Of the mod itself first; a name nobody knows is a mistake its code can catch, and not the end of what runs.
fn number_if(of: i32, n: &str) -> Option<i32> { let ask = |n: &str| facts(&format!("number:{n}"), of).first().copied(); if n.contains(':') { ask(n) } else { ask(&format!("{}:{n}", snake(about().name))).or_else(|| ask(n)) } }
fn field(what: i32, name: &str) -> Option<i32> { let all = match what { what::NPC => NPC, what::PLAYER => PLAYER, what::WORLD => WORLD, what::ITEM => ITEM, what::PROJECTILE => PROJECTILE, what::DUST => DUST, _ => return None }; all.iter().find(|x| x.0 == name).map(|x| x.1) }
macro_rules! named { ($n:ident $m:ident: $($f:ident)*) => { const $n: &[(&str, i32)] = &[$((stringify!($f), $m::$f)),*]; }; }
named! { PROJECTILE projectile: X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION OWNER AI_STYLE DAMAGE FRIENDLY HOSTILE }
named! { DUST dust: X Y SPEED_X SPEED_Y ACTIVE KIND SCALE NO_GRAVITY COLOR }
named! { NPC npc: X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DAMAGE DEF_DAMAGE DEF_DEFENSE DIRECTION LIFE LIFE_MAX NET_ID KNOCK_BACK_RESIST }
named! { LISTS player_list: BUFF_TYPE BUFF_TIME GRAPPLING }
named! { ACTS act: SOLID_BOX LAVA_BOX WET_BOX TILE_STOP STRIKE_NPC CHECK_DEAD SET_KIND }
named! { ITEM item: X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND STACK }
named! { PLAYER player: CHEST TALK_NPC SIGN DIFFICULTY LAST_TILE_RANGE_X LAST_TILE_RANGE_Y COIN_LUCK STEALTH SHROOMITE_STEALTH X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE LUCK SELECTED_ITEM ITEM_ANIMATION ITEM_TIME TEAM LIFE LIFE_MAX MANA MANA_MAX WING_TIME WING_TIME_MAX IMMUNE IMMUNE_TIME GRAP_COUNT MINIONS_MAX DIRECTION DEAD ZONE_BEACH ZONE_CORRUPT ZONE_CRIMSON ZONE_DESERT ZONE_DUNGEON ZONE_GLOWSHROOM ZONE_GRAVEYARD ZONE_HALLOW ZONE_JUNGLE ZONE_LIHZHARD_TEMPLE ZONE_METEOR ZONE_OVERWORLD_HEIGHT ZONE_SHIMMER ZONE_SKY_HEIGHT ZONE_SNOW ZONE_TOWER_NEBULA ZONE_TOWER_SOLAR ZONE_TOWER_STARDUST ZONE_TOWER_VORTEX ZONE_UNDERWORLD_HEIGHT }
named! { WORLD world: MOON_PHASE DUNGEON_X DUNGEON_Y SPAWN_TILE_X SPAWN_TILE_Y EQUIP_PAGE MAP_ENABLED MAP_STYLE TIME DAY_TIME HARD_MODE WIDTH HEIGHT SCREEN_X SCREEN_Y CRIMSON SHIFT ALT CONTROL POINTER_MIDDLE ESS_SCALE DISCO_R DISCO_G DISCO_B GAME_MODE MOUSE_TEXT_COLOR NPC_SHOP SURFACE ROCK SIDE ME VIEW_WIDTH VIEW_HEIGHT VIEW_SCALE POINTER_X POINTER_Y POINTER_LEFT POINTER_RIGHT WHEEL PLAYER_INVENTORY SHOW_ITEM_TEXT DOWNED_SLIME_KING DOWNED_BOSS1 DOWNED_BOSS2 DOWNED_BOSS3 DOWNED_QUEEN_BEE DOWNED_MECH_BOSS_ANY DOWNED_PLANT_BOSS DOWNED_GOLEM_BOSS DOWNED_ANCIENT_CULTIST DOWNED_MOONLORD }

/// XNA's colors are multiplied with their alpha; the port's boxes and letters want them as they are.
fn plain(c: u64) -> [u8; 4] { let [a, r, g, b] = [c >> 24, c, c >> 8, c >> 16].map(|x| x as u8 as u32); let up = |x: u32| if a == 0 { 0 } else { ((x * 255 + a / 2) / a).min(255) as u8 }; [up(r), up(g), up(b), a as u8] }
fn multiplied(c: u64) -> [u8; 4] { [c, c >> 8, c >> 16, c >> 24].map(|x| x as u8) }
/// `SomeKey` as the translator names it: `some_key`.
fn snake(s: &str) -> String {
    let all: Vec<char> = s.chars().collect(); let mut o = String::new();
    for (n, c) in all.iter().enumerate() { if n > 0 && c.is_ascii_uppercase() && (all[n - 1].is_ascii_lowercase() || all[n - 1].is_ascii_digit() || all[n - 1].is_ascii_uppercase() && all.get(n + 1).is_some_and(|x| x.is_ascii_lowercase())) { o.push('_'); } o.push(if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }); }
    if o.starts_with(|c: char| c.is_ascii_alphabetic()) { o } else { format!("m{o}") }
}
fn within<'a, T>(all: &'a [(&'static str, T)], path: &str) -> Option<&'a T> { let own = path.strip_prefix(about().name).and_then(|p| p.strip_prefix('/')); all.iter().find(|x| x.0 == path || Some(x.0) == own).or_else(|| all.iter().find(|x| x.0.ends_with(path) && x.0[..x.0.len() - path.len()].ends_with('/') && !x.0[..x.0.len() - path.len() - 1].contains('/'))).map(|x| &x.1) }

fn hash_of(k: &[u16]) -> u32 { k.iter().fold(5381u32, |h, c| h.wrapping_mul(33) ^ *c as u32) }
/// Where a key stands in the kit's `Dict` (its `first`, `next`, `hashes` and `keys`), -1 when it is not there: a whole number is its own hash.
fn find_in(v: &mut Vm, s: usize, text: Option<Vec<u16>>) -> u64 {
    let whole = text.as_ref().map_or(v.i(s + 4) as u32, |k| hash_of(k)); let h = whole & 0x7fff_ffff; let [first, next, hashes, keys] = [0, 1, 2, 3].map(|n| v.slots(v.a(s + n))); if first.is_empty() { return i(-1) }
    let mut at = first[h as usize & (first.len() - 1)] as i32 - 1;
    while at >= 0 { let n = at as usize; if hashes[n] as u32 == h && match &text { None => keys[n] as u32 == whole, Some(k) => keys[n] != 0 && v.letters(keys[n]) == &k[..] } { break } at = next[n] as i32; } i(at)
}
/// `UIElement.Recalculate` for one part: from its sizes in the order `kit/Vanilla.cs` has them, the box with its margin, the box, and what is inside.
fn lay(r: &[u64], [x, y, wide, high]: [f32; 4]) -> [f32; 12] {
    let f = |n: usize| f32::from_bits(r[n] as u32); let of = |n: usize, all: f32| f(2 * n) + f(2 * n + 1) * all; let within = |v: f32, least: f32, most: f32| { let v = if v > most { most } else { v }; if v < least { least } else { v } };
    let (w, h) = (within(of(2, wide), of(6, wide), of(4, wide)) + f(21) + f(22), within(of(3, high), of(7, high), of(5, high)) + f(20) + f(23)); let (ha, va) = (f(24), f(25));
    let o = [x + of(1, wide) + wide * ha - w * ha, y + of(0, high) + high * va - h * va, w, h]; let less = |s: [f32; 4], n: usize| [s[0] + f(n + 1), s[1] + f(n), s[2] - f(n + 1) - f(n + 2), s[3] - f(n) - f(n + 3)];
    let own = less(o, 20); let inner = less(own, 16); let mut l = [0.0; 12]; l[..4].copy_from_slice(&o); l[4..8].copy_from_slice(&own); l[8..].copy_from_slice(&inner); l
}
/// The function of this name, given its arguments from the slot `s` on.
fn find(name: &str) -> Option<Native> {
    macro_rules! all { ($($n:literal |$v:ident, $s:ident| $e:expr;)*) => { match name { $($n => { fn it($v: &mut Vm, $s: usize) -> u64 { let _ = &$v; let _ = $s; $e } Some(it as Native) })* _ => None } }; }
    all! {
        "N.Sqrt" |v, s| d(v.d(s).sqrt()); "N.Sin" |v, s| d(v.d(s).sin()); "N.Cos" |v, s| d(v.d(s).cos()); "N.Tan" |v, s| d(v.d(s).tan()); "N.Atan2" |v, s| d(v.d(s).atan2(v.d(s + 1))); "N.Asin" |v, s| d(v.d(s).asin()); "N.Acos" |v, s| d(v.d(s).acos()); "N.Pow" |v, s| d(v.d(s).powf(v.d(s + 1))); "N.Exp" |v, s| d(v.d(s).exp()); "N.Log" |v, s| d(v.d(s).ln());
        "N.Floor" |v, s| d(v.d(s).floor()); "N.Ceil" |v, s| d(v.d(s).ceil()); "N.Even" |v, s| d(v.d(s).round_ties_even());
        "N.Number" |v, s| { let x = number(v.d(s), v.a(s + 1) != 0); t(v, &x) }; "N.Places" |v, s| { let x = places(v.d(s), v.i(s + 1) as usize, v.i(s + 2) as usize, v.a(s + 3) != 0); t(v, &x) }; "N.Whole" |v, s| { let x = (v.a(s) as i64).to_string(); t(v, &x) };
        "N.Parse" |v, s| { let x = v.t(s).trim().replace(',', "").parse::<f64>().ok(); let to = v.a(s + 1); v.store(to, 0, x.unwrap_or(0.0).to_bits()); b(x.is_some()) };
        "N.TypeName" |v, s| { let x = v.types.get(v.a(s) as usize).map(|t| t.name.clone()).unwrap_or_default(); t(v, &x) }; "N.TypeObject" |v, s| { let of = v.a(s) as u32; let Some(c) = v.types.iter().position(|t| t.name == "Core.Kind") else { return 0 }; v.kind_object(c as u32, of) }; "Kind.Number" |v, s| v.a(s); "N.TypeOf" |v, s| if v.a(s) == 0 { i(-1) } else { v.type_of(v.a(s)) as u64 };
        "N.EnumText" |v, s| { let n = v.a(s + 1) as i64; let x = v.enum_name(v.a(s) as u32, n as i32 as i64).map(str::to_string).unwrap_or_else(|| n.to_string()); t(v, &x) };
        "N.SameBits" |v, s| { let (x, y) = (v.a(s), v.a(s + 1)); b(v.type_of(x) == v.type_of(y) && v.slots(x) == v.slots(y)) };
        "N.Hash" |v, s| { let o = v.a(s); let of = &v.types[v.type_of(o) as usize]; if of.flags & flag::VALUE != 0 { v.slots(o).iter().fold(17u32, |h, x| h.wrapping_mul(31).wrapping_add(*x as u32 ^ (*x >> 32) as u32)) as u64 } else { (o >> 32) & 0x7fff_ffff } }; "N.Is" |v, s| b(v.a(s) != 0 && v.type_of(v.a(s)) as u64 == v.a(s + 1));

        "N.Length" |v, s| if v.a(s) == 0 { v.fails("a text that is null") } else { v.letters(v.a(s)).len() as u64 }; "N.At" |v, s| v.letters(v.a(s)).get(v.i(s + 1) as usize).copied().unwrap_or(0) as u64;
        "N.Of" |v, s| { let (from, n) = (v.i(s + 1) as usize, v.i(s + 2) as usize); let x = v.slots(v.a(s))[from..from + n].iter().map(|c| *c as u16).collect(); v.units(x) }; "N.Join" |v, s| { let mut x = v.letters(v.a(s)).to_vec(); x.extend_from_slice(v.letters(v.a(s + 1))); v.units(x) }; "N.Part" |v, s| { let (from, n) = (v.i(s + 1) as usize, v.i(s + 2) as usize); let x = v.letters(v.a(s))[from..from + n].to_vec(); v.units(x) };
        "N.Same" |v, s| { let (x, y) = (v.a(s), v.a(s + 1)); b(x == y || x != 0 && y != 0 && v.letters(x) == v.letters(y)) }; "N.Compare" |v, s| { let k = |o| { let t = v.t(o); (t.to_lowercase(), std::cmp::Reverse(t)) }; i(k(s).cmp(&k(s + 1)) as i32) };
        "N.Index" |v, s| i(index(v.letters(v.a(s)), v.letters(v.a(s + 1)), v.i(s + 2) as usize)); "N.LastIndex" |v, s| { let (x, w) = (v.letters(v.a(s)), v.letters(v.a(s + 1))); i(if w.is_empty() { x.len() as i32 } else { x.windows(w.len()).rposition(|x| x == w).map_or(-1, |n| n as i32) }) };
        "N.Lower" |v, s| { let x = v.t(s).to_lowercase(); t(v, &x) }; "N.Upper" |v, s| { let x = v.t(s).to_uppercase(); t(v, &x) }; "N.Utf8" |v, s| { let x: Vec<u8> = v.slots(v.a(s)).iter().map(|c| *c as u8).collect(); t(v, &String::from_utf8_lossy(&x)) }; "N.HashText" |v, s| v.letters(v.a(s)).iter().fold(5381u32, |h, c| h.wrapping_mul(33) ^ *c as u32) as u64;

        "N.Into" |v, s| { let (x, to, at) = (v.letters(v.a(s)).to_vec(), v.a(s + 1), v.i(s + 2) as usize); v.slots_mut(to)[at..at + x.len()].iter_mut().zip(x).for_each(|(t, c)| *t = c as u64); 0 };
        "N.Copy" |v, s| { let (from, a, to, at, n) = (v.a(s), v.i(s + 1), v.a(s + 2), v.i(s + 3), v.i(s + 4)); if from == 0 || to == 0 || a < 0 || at < 0 || n < 0 { return v.fails("a list that is copied wrongly") } let k = v.types[v.type_of(from) as usize].size.max(1); let (a, at, n) = (a as usize * k, at as usize * k, n as usize * k); if a + n > v.slots(from).len() || at + n > v.slots(to).len() { return v.fails("a list that is copied is too short") } if from == to { v.slots_mut(to).copy_within(a..a + n, at) } else { let x = v.slots(from)[a..a + n].to_vec(); v.slots_mut(to)[at..at + n].copy_from_slice(&x) } 0 };
        "N.Wipe" |v, s| { let (o, at, n) = (v.a(s), v.i(s + 1), v.i(s + 2)); if o == 0 { return v.fails("a list that is null") } let k = v.types[v.type_of(o) as usize].size.max(1); if at < 0 || n < 0 || (at as usize + n as usize) * k > v.slots(o).len() { return v.fails("a place outside of a list") } v.slots_mut(o)[at as usize * k..(at + n) as usize * k].fill(0); 0 };
        "N.Count" |v, s| { let o = v.a(s); if o == 0 { return v.fails("a list that is null") } (v.slots(o).len() / v.types[v.type_of(o) as usize].size.max(1)) as u64 };
        "N.Both" |v, s| { let mut x = v.slots(v.a(s)).to_vec(); x.extend_from_slice(v.slots(v.a(s + 1))); let ty = v.type_of(v.a(s)); v.array(ty, x) }; "N.Without" |v, s| { let (x, y) = (v.slots(v.a(s)).to_vec(), v.slots(v.a(s + 1)).to_vec()); let Some(at) = (0..x.len()).step_by(2).rev().find(|n| x[*n..].starts_with(&y)) else { return v.a(s) }; let mut l = x[..at].to_vec(); l.extend_from_slice(&x[at + y.len()..]); if l.is_empty() { return 0 } let ty = v.type_of(v.a(s)); v.array(ty, l) }; "N.Equal" |v, s| b(v.slots(v.a(s)) == v.slots(v.a(s + 1)));

        "N.ShapeKind" |v, s| i(v.shapes.get(&(v.a(s) as u32)).map_or(-1, |x| x.kind)); "N.ShapeOf" |v, s| i(v.shapes[&(v.a(s) as u32)].of[v.i(s + 1) as usize]); "N.FieldCount" |v, s| match v.shapes.get(&(v.a(s) as u32)) { Some(x) => x.fields.len() as u64, None => { let n = v.types[v.a(s) as usize].name.clone(); v.fails(&format!("the fields of {n} are not known")) } }; "N.FieldName" |v, s| { let x = v.shapes[&(v.a(s) as u32)].fields[v.i(s + 1) as usize].0.clone(); t(v, &x) }; "N.FieldType" |v, s| i(v.shapes[&(v.a(s) as u32)].fields[v.i(s + 1) as usize].1);
        "N.SetField" |v, s| { let (on, n, x) = (v.a(s), v.i(s + 1) as usize, v.a(s + 2)); let ty = v.type_of(on); let (of, at) = { let y = &v.shapes[&ty].fields[n]; (y.1, y.2) }; if at >= 0 { slots_into(v, on, at as usize, of, x) } else { let plain = if x != 0 && v.shapes.get(&(of as u32)).is_some_and(|s| matches!(s.kind, 2 | 3 | 4 | 5 | 9)) { v.slots(x)[0] } else { x }; if let Err(e) = v.call((-2 - at) as u32, &[on, plain]) { return v.fails_with(e) } } 0 };
        "N.GetField" |v, s| { let (on, n) = (v.a(s), v.i(s + 1) as usize); let ty = v.type_of(on); let (of, at) = { let y = &v.shapes[&ty].fields[n]; (y.1, y.2) }; let x = if at >= 0 { v.slots(on)[at as usize] } else { match v.call((-2 - at) as u32, &[on]) { Ok(x) => x, Err(e) => return v.fails_with(e) } }; as_object(v, of, x) };
        "N.GetAt" |v, s| { let (on, n) = (v.a(s), v.i(s + 1) as usize); let ty = v.type_of(on); let Some(of) = v.shapes.get(&ty).map(|x| x.of[0]) else { let n = v.types[ty as usize].name.clone(); return v.fails(&format!("what is in a {n} is not known")) }; let x = v.slots(on)[n]; as_object(v, of, x) }; "N.ToBits" |v, s| i(v.f(s).to_bits() as i32); "N.SetAt" |v, s| { let (on, n, x) = (v.a(s), v.i(s + 1) as usize, v.a(s + 2)); let ty = v.type_of(on); let Some(of) = v.shapes.get(&ty).map(|x| x.of[0]) else { let n = v.types[ty as usize].name.clone(); return v.fails(&format!("what is in a {n} is not known")) }; slots_into(v, on, n, of, x); 0 };
        "N.New" |v, s| { let ty = v.a(s) as u32; let Some((kind, c)) = v.shapes.get(&ty).map(|x| (x.kind, x.ctor)) else { let n = v.types[ty as usize].name.clone(); return v.fails(&format!("how one makes a {n} is not known")) }; if kind == 8 { let n = v.i(s + 1) as usize * v.types[ty as usize].size.max(1); return v.array(ty, vec![0; n]) } let o = v.new_of(ty); if c > 0 { if let Err(e) = v.call(c - 1, &[o]) { return v.fails_with(e) } } o };

        "N.Find" |v, s| find_in(v, s, None); "N.FindText" |v, s| { let k: Vec<u16> = v.letters(v.a(s + 4)).to_vec(); find_in(v, s, Some(k)) };
        "G.Meet" |v, s| { let f = |n: usize| v.f(s + n); b(f(0) < f(4) + f(6) && f(1) < f(5) + f(7) && f(0) + f(2) > f(4) && f(1) + f(3) > f(5)) };
        "G.Lay" |v, s| { let room = [v.f(s + 2), v.f(s + 3), v.f(s + 4), v.f(s + 5)]; let Some(l) = v.row(v.a(s), 26).map(|r| lay(r, room)) else { return v.fails("a part of a window that is null") }; if let Some(to) = v.row_mut(v.a(s + 1), 12) { to.iter_mut().zip(l).for_each(|(to, x)| *to = x.to_bits() as u64) } 0 };
        "N.Trace" |v, _s| { let x = v.caught.clone(); t(v, &x) }; "N.Again" |v, s| { let o = v.a(s); v.again(o) }; "N.FromBits" |v, s| d(f32::from_bits(v.a(s) as u32) as f64);
        "N.Create" |v, s| { let ty = v.a(s) as u32; let with = v.slots(v.a(s + 1)).to_vec(); let Some(c) = v.ctors.iter().find(|c| c.0 == ty && c.1 as usize == with.len()).map(|c| c.2) else { return v.fails("this class cannot be made by its name") }; let o = v.new_of(ty); let mut all = vec![o]; all.extend(with); match v.call(c, &all) { Ok(_) => o, Err(e) => v.fails_with(e) } };

        "G.Act" |v, s| { let n = v.t(s); let Some(how) = ACTS.iter().find(|a| a.0 == n).map(|a| a.1) else { return v.fails("the port does nothing of that name") }; let (who, with) = (v.i(s + 1), std::array::from_fn(|k| v.f(s + 2 + k))); inside(v, || if how == act::TILE_STOP { let p = acted_at(how, who, with); (p.0.to_bits() as u64) << 32 | p.1.to_bits() as u64 } else { act(how, who, with) as i64 as u64 }) };
        "G.Spawn" |v, s| { let (k, x, y) = (v.i(s), v.f(s + 1), v.f(s + 2)); inside(v, || i(Npc::new((x, y), k, [0.0; 4]).0)) }; "G.End" |v, s| { let p = Projectile(v.i(s)); inside(v, || { p.kill(); 0 }) }; "G.Go" |v, s| { let (p, to, how) = (Player(v.i(s)), (v.f(s + 1), v.f(s + 2)), v.i(s + 3)); inside(v, || { p.teleport(to, how); 0 }) }; "G.GoAnywhere" |v, s| { let p = Player(v.i(s)); inside(v, || { p.go_home(3); 0 }) };
        "G.Puff" |v, s| i(Dust::new((v.f(s), v.f(s + 1)), (v.i(s + 2), v.i(s + 3)), v.i(s + 4), (v.f(s + 5), v.f(s + 6)), v.i(s + 7), v.f(s + 8)).0); "G.WallAt" |v, s| i(wall_at(v.i(s), v.i(s + 1))); "G.LiquidAt" |v, s| i(Tile::at(v.i(s), v.i(s + 1)).whole(tile::LIQUID));
        "G.In" |v, s| { let n = v.t(s); let l = LISTS.iter().find(|l| l.0 == n).map_or(-1, |l| l.1); i(Player(v.i(s + 1)).in_list(l, v.i(s + 2)) as i32) }; "G.PutIn" |v, s| { let n = v.t(s); let l = LISTS.iter().find(|l| l.0 == n).map_or(-1, |l| l.1); Player(v.i(s + 1)).set_in_list(l, v.i(s + 2), v.i(s + 3) as f64); 0 };
        "G.Facts" |v, s| { let (n, of) = (v.t(s), v.i(s + 1)); let x = inside(v, || facts(&n, of)); let Some(ty) = v.types.iter().position(|t| t.name == "System.Int32[]") else { return v.fails("no lists of numbers") }; v.array(ty as u32, x.into_iter().map(i).collect()) }; "G.Snake" |v, s| { let x = snake(&v.t(s)); t(v, &x) }; "G.GameText" |v, s| { let k = v.t(s); let k = match k.strip_prefix("key:").and_then(|k| k.split_once(':')) { Some((m, n)) => format!("key:{}:{}", snake(m), snake(n)), None => k }; let x = game_text(&k); text_or_none(v, x.as_deref()) }; "G.Key" |v, s| { let x = name_of(v.i(s), v.i(s + 1), true); t(v, &x) }; "G.Tile" |v, s| i(tile_at(v.i(s), v.i(s + 1)));
        "G.Note" |v, s| { hint_of_item_with(v.i(s), v.i(s + 1), &v.t(s + 2)); 0 }; "G.IconOf" |v, s| { item_icon((v.f(s), v.f(s + 1)), v.f(s + 2), v.f(s + 3), multiplied(v.a(s + 4)), v.i(s + 5), v.i(s + 6)); 0 };
        "G.Part" |v, s| { let n = v.t(s); let p = |k: usize| v.f(s + k); sprite((place::TOP_LEFT, p(1), p(2)), &n, [p(3), p(4), p(5), p(6)], multiplied(v.a(s + 9)), p(10), (p(11), p(12)), (p(7), p(8)), v.i(s + 13)); 0 };
        "G.KeepSettings" |v, s| { let o = v.a(s); if o == 0 { return 0 } let ty = v.type_of(o); let mut x: Vec<String> = own_places(v, ty).into_iter().map(|n| format!("{n}:{}:", v.slots(o)[n])).collect(); x.extend(v.settings.iter().filter(|s| s.kind < 4 && s.ty == ty).map(|s| format!("{}:{}:{}", s.slot, v.slots(o)[s.slot], set_to(&s.name)))); keep_text(Player(of_world(world::ME) as i32), &format!("config_{}", snake(&v.types[ty as usize].name)), &x.join(" ")); 0 };
        "G.Field" |v, s| { let n = v.t(s + 1); match field(v.i(s), &n) { Some(x) => i(x), None => v.fails(&format!("the port has no value {n}")) } }; "G.Get" |v, s| f(value_at(v.i(s), v.i(s + 1), v.i(s + 2))); "G.Named" |v, s| match named(v, v.i(s), v.a(s + 2)) { Some(n) => f(value_at(v.i(s), v.i(s + 1), n)), None => 0 };
        "N.Empty" |v, s| { let a = v.a(s); if a != 0 { v.slots_mut(a).fill(0) } 0 };
        "G.Set" |v, s| { let (n, x) = (v.i(s + 2), v.d(s + 3) as f32); match v.i(s) { what::NPC => Npc(v.i(s + 1)).set(n, x), what::PLAYER => Player(v.i(s + 1)).set(n, x), what::ITEM => Item(v.i(s + 1)).set(n, x), what::PROJECTILE => Projectile(v.i(s + 1)).set(n, x), what::DUST => Dust(v.i(s + 1)).set(n, x), what::WORLD => set_of_world(n, x as f64), _ => {} } 0 }; "G.Below" |v, s| i(random_below(v.i(s).max(1)));
        "G.Number" |v, s| { let (of, n) = (v.i(s), v.t(s + 1)); match number_if(of, &n) { Some(x) => i(x), None => v.fails(&format!("nobody knows {n:?}")) } }; "G.Name" |v, s| { let x = name_of(v.i(s), v.i(s + 1), false); t(v, &x) }; "G.Stars" |v, s| i(stars_of(v.i(s)).unwrap_or(0)); "G.Rarity" |v, s| i(rarity_of(v.i(s)).unwrap_or(0)); "G.Value" |v, s| i(value_of(v.i(s))); "G.Most" |v, s| i(most_of(v.i(s))); "G.IsSo" |v, s| b(is_so(&v.t(s), v.i(s + 1)));
        "G.Text" |v, s| { let k = v.t(s); let x = about().texts.iter().find(|x| x.0 == k).map(|x| x.1); text_or_none(v, x) }; "G.Picture" |v, s| { let k = v.t(s); let x = within(about().pictures, &k).copied(); text_or_none(v, x) }; "G.PictureWidth" |v, s| i(size_of_picture(&v.t(s)).0); "G.PictureHeight" |v, s| i(size_of_picture(&v.t(s)).1); "G.Mod" |v, s| { let a = about(); t(v, [a.name, a.version, a.title][v.i(s) as usize]) };
        "G.File" |v, s| { let k = v.t(s); let Some(x) = within(about().files, &k) else { return 0 }; let Some(ty) = v.types.iter().position(|t| t.name == "System.Byte[]") else { return 0 }; v.array(ty as u32, x.iter().map(|b| *b as u64).collect()) };
        "G.Drop" |v, s| { drop((v.f(s), v.f(s + 1)), v.i(s + 2), v.i(s + 3)); 0 }; "G.Sound" |v, s| { let n = v.t(s); let p = Player(of_world(world::ME) as i32); play(number_of(names::SOUND, &n), (p.get(player::X), p.get(player::Y)), 1.0, 0.0); 0 }; "G.Say" |v, s| { announce(&v.t(s), [v.i(s + 1), v.i(s + 2), v.i(s + 3)]); 0 }; "G.Light" |v, s| { add_light((v.f(s), v.f(s + 1)), [v.f(s + 2), v.f(s + 3), v.f(s + 4)]); 0 };
        "G.Pressed" |v, s| b(key_pressed(Player(of_world(world::ME) as i32), &snake(&v.t(s)))); "G.Held" |v, s| b(key_down(Player(of_world(world::ME) as i32), &snake(&v.t(s)))); "G.Kept" |v, s| { let x = kept_text(Player(v.i(s)), &v.t(s + 1)); t(v, &x) }; "G.Keep" |v, s| { keep_text(Player(v.i(s)), &v.t(s + 1), &v.t(s + 2)); 0 }; "G.MakeAgain" |v, s| { let ty = v.a(s) as u32; made_again(v, ty) }; "G.Warn" |v, s| { tell(&v.t(s)); 0 };

        "G.Shape" |v, s| { shape((v.f(s), v.f(s + 1)), (v.f(s + 2), v.f(s + 3)), [v.f(s + 4), v.f(s + 5), v.f(s + 7), v.f(s + 6)], plain(v.a(s + 8)), v.f(s + 9), plain(v.a(s + 10))); 0 };
        "G.Letters" |v, s| { letters_in(v.i(s), (v.f(s + 1), v.f(s + 2)), (v.f(s + 3), v.f(s + 4)), &v.t(s + 5), plain(v.a(s + 6)), v.f(s + 7), plain(v.a(s + 8))); 0 }; "G.TextWidth" |v, s| f(size_in_font(v.i(s), &v.t(s + 1)).0); "G.TextHeight" |v, s| f(size_in_font(v.i(s), &v.t(s + 1)).1);
        "G.Icon" |v, s| { item_icon((v.f(s), v.f(s + 1)), v.f(s + 2), v.f(s + 3), multiplied(v.a(s + 4)), v.i(s + 5), 1); 0 }; "G.Sprite" |v, s| { let n = v.t(s); let (w, h) = size_of_picture(&n); sprite((place::TOP_LEFT, v.f(s + 1), v.f(s + 2)), &n, [0.0, 0.0, w as f32, h as f32], multiplied(v.a(s + 5)), v.f(s + 6), (v.f(s + 7), v.f(s + 8)), (v.f(s + 3), v.f(s + 4)), 0); 0 };
        "G.Clip" |v, s| { clip_to((v.f(s), v.f(s + 1)), (v.f(s + 2), v.f(s + 3))); 0 }; "G.ClipEnds" |_v, _s| { clip_ends(); 0 }; "G.Claim" |v, s| { panel((place::TOP_LEFT, v.f(s), v.f(s + 1)), 0, (v.f(s + 2), v.f(s + 3)), 0); 0 }; "G.Hint" |v, s| { hint(&v.t(s)); 0 }; "G.HintItem" |v, s| { hint_of_item(v.i(s), v.i(s + 1)); 0 }; "G.Typed" |v, _s| { let x = typed(); t(v, &x) };
        "G.InWorld" |v, s| { let [r, g, b, a] = plain(v.a(s + 3)); text((place::OVER_PROJECTILES, v.f(s), v.f(s + 1)), 0, v.f(s + 2), u32::from_be_bytes([r, g, b, a]), &v.t(s + 4)); 0 };
        // Two bars that cross, first in the color of the border and then within it.
        "G.Cross" |v, s| { let (x, y, size, round, border) = (v.f(s), v.f(s + 1), v.f(s + 2), v.f(s + 3), v.f(s + 5)); let long = (size - 2.0 * round) * std::f32::consts::SQRT_2 + 2.0 * round; for (c, less) in [(v.a(s + 6), 0.0), (v.a(s + 4), border)] { for turn in [0.785_398_2f32, -0.785_398_2] { sprite((place::TOP_LEFT, x + size / 2.0, y + size / 2.0), "Images/MagicPixel", [0.0, 0.0, 1.0, 1.0], multiplied(c), turn, (0.5, 0.5), (long - 2.0 * less, 2.0 * (round - less)), 0); } } 0 };
    }
}

// ---- What the mod's `lib.rs` calls

/// A call of a method of `Host`. What was thrown is said, each only once, and ends this one call; the program goes on.
/// Every 100 ticks what the mod was busy with.
#[cfg(feature = "profile")]
fn busy(m: &mut Mod, name: &str) { if let Some((all, lost, there, tries)) = m.vm.proved.take() { tell(&format!("TIDY {all} known, {lost} lost, {there} there, {tries} tries")); } thread_local!(static ENTERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }); if ENTERED.replace(name == "Enter") { for l in m.vm.most() { tell(&format!("BUSY entering {l}")); } } thread_local!(static N: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }); if name == "Draw" { N.set(N.get() + 1); if N.get() % 100 == 0 { for l in m.vm.most() { tell(&format!("BUSY {l}")); } } } m.vm.rest(); }
#[cfg(not(feature = "profile"))]
fn busy(_: &mut Mod, _: &str) {}
fn call(m: &mut Mod, name: &str, args: &[u64]) -> u64 { busy(m, name); match m.vm.enter(name, args) { Ok(v) => v, Err(e) => { let w = format!("MISTAKE: {name}: {} ({})", m.vm.said(&e), m.vm.trace); if m.said.len() < 40 && !m.said.contains(&w) { tell(&w); m.said.push(w); } 0 } } }
pub fn enter(name: &str, args: &[i32]) -> i32 {
    let a: Vec<u64> = args.iter().map(|x| i(*x)).collect();
    MOD.with(|m| match m.try_borrow_mut() {
        Ok(mut m) => m.as_mut().map_or(0, |m| call(m, name, &a) as i32),
        // The program itself asked the game for something, and the game asks the program because of it (it kills an NPC: does that one leave what it leaves?).
        // Safety: `inside` holds the only way to the program for as long as this is set, and uses it again when the game has answered.
        Err(_) => { let v = INSIDE.get(); if v.is_null() { return 0 } let v = unsafe { &mut *v }; match v.enter(name, &a) { Ok(x) => x as i32, Err(e) => { tell(&format!("MISTAKE: {name}: {}", v.said(&e))); 0 } } }
    })
}
thread_local! { static INSIDE: std::cell::Cell<*mut Vm> = const { std::cell::Cell::new(std::ptr::null_mut()) }; }
/// Something of the game that may come back to the program before it is done.
fn inside<T>(v: &mut Vm, f: impl FnOnce() -> T) -> T { let was = INSIDE.replace(v as *mut Vm); let r = f(); INSIDE.set(was); r }
pub fn start(program: &[u8], about: &'static About, real: &'static [Option<Real>]) {
    if MOD.with_borrow(|m| m.is_some()) { return } ABOUT.set(Some(about)); let mut m = Mod { vm: Vm::read(program, find, real), configs: vec![], said: vec![] };
    for n in 0..m.vm.makes.len() {
        let kind = m.vm.makes[n].kind.clone(); let (of, name) = kind.split_once(':').unwrap_or((&kind, "")); let o = match m.vm.make(n) { Ok(o) => o, Err(e) if of == "Mod" => panic!("{kind}: {} ({})", m.vm.said(&e), m.vm.trace), Err(e) => { tell(&format!("{kind} is left out: {} ({})", m.vm.said(&e), m.vm.trace)); continue } }; if of == "ModConfig" { m.configs.push((o, m.vm.makes[n].ty, vec![])); }
        let (of, name) = (m.vm.text_of(of), m.vm.text_of(name)); call(&mut m, "Add", &[o, of, name]);
    }
    for n in 0..m.configs.len() { let (o, ty) = (m.configs[n].0, m.configs[n].1); let all: Vec<_> = m.vm.settings.iter().filter(|s| s.ty == ty && s.kind == 4).map(|s| (s.slot, s.name.parse::<i64>().unwrap_or(0) as u64)).collect(); for (at, x) in all { m.vm.slots_mut(o)[at] = x; } }
    for n in 0..m.configs.len() { let (o, ty) = (m.configs[n].0, m.configs[n].1); if let Some(at) = m.vm.settings.iter().find(|s| s.ty == ty && s.kind == 5).map(|s| s.slot) { m.vm.set_static(at, o); } }
    set(&mut m); call(&mut m, "Start", &[]); MOD.with_borrow_mut(|to| *to = Some(m));
}
/// What the player has set; the mod is told when something has changed.
fn set(m: &mut Mod) {
    for n in 0..m.configs.len() {
        let (o, ty) = (m.configs[n].0, m.configs[n].1); let mut now = vec![]; let mut all = vec![]; for s in m.vm.settings.iter().filter(|s| s.ty == ty && s.kind < 4) { let v = set_to(&s.name); now.push(v); all.push((s.slot, match s.kind { 0 => f(v), 3 => d(v as f64), 2 => b(v != 0.0), _ => i(v as i32) })); }
        if now == m.configs[n].2 && !now.is_empty() { continue } let first = m.configs[n].2.is_empty(); if now.is_empty() && !first { continue } for (at, v) in all { m.vm.slots_mut(o)[at] = v; } m.configs[n].2 = if now.is_empty() { vec![0.0] } else { now }; call(m, "Changed", &[o]);
    }
}
pub fn player_start(p: i32) { if p == of_world(world::ME) as i32 { MOD.with_borrow_mut(|m| if let Some(m) = m { set(m); }); enter("Tick", &[]); } enter("PlayerStart", &[p]); }
