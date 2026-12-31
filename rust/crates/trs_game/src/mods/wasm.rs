//! Plan 82, 14c-1: a mod's code, `mod.wasm`. It sees only what is linked here (`reach`), and the game finds its functions by their names (`FUNCTIONS`;
//! `rust/mods/api` is what they are written with).
//!
//! The game may call a module that is waiting for the game (its projectile hits an NPC, whose hook is the same mod's): `Shared::inside` is the way in
//! then, since the store itself is lent out. A module that fails or does not come back is switched off, the game goes on with vanilla's code.

use super::hooks::{Hooks, Item, Npc, Of, Player, Projectile, Shot};
use super::load::What;
use super::reach::{self, numbers::names};
use super::show::place;
use crate::game::Game;
use crate::state::{buff_id, item_id, npcid, projectile_id, tile_id, wall_id};
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use terraria_rs::item::modded::DrawnWhat;
use trs_worldgen::vals::Vector2;
use wasmtime::{AsContextMut, Caller, Config, Engine, ExternType, Instance, Linker, Memory, Store, StoreLimits, StoreLimitsBuilder, TypedFunc, ValType, WasmParams, WasmResults};

/// The clock that ends a call which does not come back: after a second.
const BEAT: Duration = Duration::from_millis(10);
const LONGEST_BEATS: u64 = 100;
/// `world_generate` may take a minute: nobody plays yet.
const LONGEST_GENERATE: u64 = 6000;
/// `player_draw`: a click in a mod's window may have it go through every recipe there is, which tModLoader lets it take its time for.
const LONGEST_DRAW: u64 = 1000;
/// `world_step`, each of them: a mod may try thousands of places for a building.
const LONGEST_STEP: u64 = 18_000;
/// A trial without a window has next to no world: a step that looks for a place would look until its time is up. Three seconds are enough there.
pub static TRIAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Of one mod. More is refused, as on a computer that has no more.
const MEMORY: usize = 256 << 20;

/// How often the clock has struck: asking the system for the time at every call costs more than many a call.
static BEATS: AtomicU64 = AtomicU64::new(0);
/// One for all mods, with its clock; both start with the first mod that has code.
fn engine() -> Result<&'static Engine, String> {
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    let e = ENGINE.get_or_init(|| {
        // A big mod's functions call the game, which calls the mod again (a boss makes an NPC, which every mod looks at): the half megabyte that is usual is too little.
        // The threads the game runs on have 256 MB and more.
        let mut how = Config::new();
        how.epoch_interruption(true).async_stack_size(32 << 20).max_wasm_stack(16 << 20);
        // For measuring: where each function of the mods lies (`/tmp/perf-PID.map`, which `perf` reads).
        if std::env::var_os("TRS_PERF_MAP").is_some() {
            how.profiler(wasmtime::ProfilingStrategy::PerfMap);
        }
        let engine = Engine::new(&how).map_err(said)?;
        let beat = engine.clone();
        std::thread::Builder::new().name("mods' clock".into()).spawn(move || loop {
            std::thread::sleep(BEAT);
            BEATS.fetch_add(1, Relaxed);
            beat.increment_epoch();
        }).map_err(|e| e.to_string())?;
        Ok(engine)
    });
    e.as_ref().map_err(String::clone)
}

/// The cause, without the list of the module's calls.
/// A function's own name out of the one the compiler gives it: `_ZN12calamity_mod9some_call17h0123456789abcdefE` or `_RNvCs1a2b_12calamity_mod9some_call`.
fn plain(name: &str) -> String {
    let (mut parts, mut rest) = (vec![], name);
    while name.starts_with("_ZN") || name.starts_with("_R") {
        let Some(at) = rest.find(|c: char| c.is_ascii_digit()) else { break };
        let digits = rest[at..].len() - rest[at..].trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let after = at + digits;
        let after = if name.starts_with("_R") && rest[after..].starts_with('_') { after + 1 } else { after };
        match rest[at..at + digits].parse::<usize>().ok().and_then(|n| Some((n, rest.get(after..after + n)?))) {
            Some((n, part)) if n > 2 && !part.starts_with(|c: char| c.is_ascii_digit()) => {
                parts.push(part.trim_start_matches('_'));
                rest = &rest[after + n..];
            }
            _ => rest = &rest[after..],
        }
    }
    parts.into_iter().filter(|p| !(p.len() == 17 && p.starts_with('h'))).next_back().unwrap_or(name).to_string()
}
/// What went wrong, and in which functions of the mod, the innermost first, when its code has their names.
fn said(e: wasmtime::Error) -> String {
    let own = |f: &wasmtime::FrameInfo| Some(plain(f.func_name()?));
    let of_rust = |n: &String| ["panic", "rust_", "unreachable", "expect", "unwrap", "call_once", "call"].iter().any(|r| n.contains(r)) || n.starts_with(['<', '{', '_', '$']);
    let mut places: Vec<String> = e.downcast_ref::<wasmtime::WasmBacktrace>().map_or(vec![], |b| b.frames().iter().filter_map(own).filter(|n| !of_rust(n)).collect());
    places.truncate(4);
    let what = e.root_cause().to_string();
    if places.is_empty() { what } else { format!("{what} (in {})", places.join(", called by ")) }
}

/// The module as it was read. Every game makes its own copy of it (`start`).
#[derive(Clone)]
pub struct Code(wasmtime::Module);

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Code")
    }
}

/// A function of the module: what it is called, and what it listens to (`None`: all of that kind).
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    name: String,
    of: Of,
    kind: Option<i32>,
    end: &'static str,
}

struct Shared {
    /// The module's call that waits for the game now.
    inside: Cell<*mut Caller<'static, Now>>,
    off: Cell<bool>,
    /// `awake`, until it has been called.
    awake: RefCell<Option<TypedFunc<(), ()>>>,
    /// How much of `MOST_FAILURES` is used up.
    failures: Cell<u32>,
    /// Where the module's own stack stands (`__stack_pointer`, if it shows it). A call that stops in its middle leaves it where it was, so it is put back.
    stack: Cell<Option<wasmtime::Global>>,
}
/// What the mod's own code throws (`throw`), in the words of a mistake.
const THROWN: &str = "thrown by the mod";
/// Whether the mod itself would stop there in the real game too: it throws, or it asks for one that no list has. Not a gap of the translation.
fn of_its_own(e: &wasmtime::Error) -> bool {
    let what = e.root_cause().to_string();
    what.starts_with(THROWN) || super::reach::is_nobody(&what)
}
/// A function that fails is left out from then on, as tModLoader gives up one creature and not the mod; with so many of them the mod is switched off.
const MOST_FAILURES: u32 = 100;
/// What one counts that takes too long: each costs a second.
const HANGS_COUNT: u32 = 34;

struct Now {
    /// Null while no hook runs.
    game: *const Game,
    /// When the call that runs now has to be done, in `BEATS`.
    until: Option<u64>,
    /// The mod's name.
    of: String,
    shared: Rc<Shared>,
    limits: StoreLimits,
    memory: Option<Memory>,
    /// Where the module wants it counted up when what it has read may be old (`block`); 0: nowhere yet.
    counts: usize,
}
/// What the module has read before may have changed.
fn old_now(c: &mut impl AsContextMut<Data = Now>) {
    let mut c = c.as_context_mut();
    let (Some(m), at) = (c.data().memory, c.data().counts) else { return };
    if at != 0 {
        let marks = c.data().game().map_or(0, |g| g.mods.marks_changed.get());
        if let Some((n, of_marks)) = m.data_mut(&mut c).get_mut(at..at + 8).and_then(|b| b.split_first_chunk_mut::<4>()) {
            // 0 stands for never.
            *n = u32::from_le_bytes(*n).checked_add(1).unwrap_or(1).to_le_bytes();
            of_marks.copy_from_slice(&marks.to_le_bytes());
        }
    }
}

impl Now {
    fn game(&self) -> Result<&Game, wasmtime::Error> {
        // SAFETY: set by `Module::call` from a reference that lives as long as the call; the module can only ask during it.
        unsafe { self.game.as_ref() }.ok_or_else(|| wasmtime::Error::msg("asked for the game before there is one"))
    }
}

/// Runs a part of the game that may call the module again.
fn waiting<R>(mut c: Caller<'_, Now>, f: impl FnOnce(&Game) -> Result<R, String>) -> Result<R, wasmtime::Error> {
    waiting_in(&mut c, f)
}
fn waiting_in<R>(c: &mut Caller<'_, Now>, f: impl FnOnce(&Game) -> Result<R, String>) -> Result<R, wasmtime::Error> {
    struct Back(Rc<Shared>, *mut Caller<'static, Now>);
    impl Drop for Back {
        fn drop(&mut self) {
            self.0.inside.set(self.1);
        }
    }
    let (shared, game) = (c.data().shared.clone(), c.data().game()? as *const Game);
    let back = Back(shared.clone(), shared.inside.replace((&raw mut *c).cast()));
    // SAFETY: as in `Now::game`. `c` is not used here until `back` has put the old way in back.
    let r = f(unsafe { &*game }).map_err(wasmtime::Error::msg);
    drop(back);
    old_now(c);
    r
}

/// A text in the module's memory.
fn text(c: &mut Caller<'_, Now>, at: i32, len: i32) -> Result<String, wasmtime::Error> {
    let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
    let at = at as u32 as usize;
    let b = memory.data(&*c).get(at..at.saturating_add(len.clamp(0, 4096) as usize)).ok_or_else(|| wasmtime::Error::msg("a text outside the memory"))?;
    Ok(String::from_utf8_lossy(b).into_owned())
}

/// Any bytes of the module's memory; at most a message's worth.
fn bytes(c: &mut Caller<'_, Now>, at: i32, len: i32) -> Result<Vec<u8>, wasmtime::Error> {
    let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
    let (at, len) = (at as u32 as usize, len as u32 as usize);
    let b = memory.data(&*c).get(at..at.saturating_add(len)).filter(|_| len <= super::wire::LONGEST);
    b.map(<[u8]>::to_vec).ok_or_else(|| wasmtime::Error::msg("bytes outside the memory, or too many"))
}

fn into(c: &mut Caller<'_, Now>, at: i32, b: &[u8]) -> Result<(), wasmtime::Error> {
    let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
    memory.write(c, at as u32 as usize, b).map_err(|_| wasmtime::Error::msg("a text outside the memory"))
}
fn parts<const N: usize>(c: &mut Caller<'_, Now>, at: i32) -> Result<[f32; N], wasmtime::Error> {
    let b = bytes(c, at, 4 * N as i32)?;
    let v: [f32; N] = std::array::from_fn(|n| f32::from_le_bytes([b[4 * n], b[4 * n + 1], b[4 * n + 2], b[4 * n + 3]]));
    if v.iter().all(|v| v.is_finite()) { Ok(v) } else { Err(wasmtime::Error::msg("a place that is no number")) }
}

/// The number of a thing by its name, the mod's own first.
pub(super) fn number(g: &Game, of: &str, what: i32, name: &str) -> Result<i32, String> {
    let kind = match what {
        names::ITEM => What::Item,
        names::PROJECTILE => What::Projectile,
        names::BUFF => What::Buff,
        names::SOUND => What::Sound,
        names::NPC => What::Npc,
        names::TILE => What::Tile,
        names::WALL => What::Wall,
        names::CLASS => What::Class,
        names::PREFIX => What::Prefix,
        names::SET => What::Set,
        names::MOUNT => What::Mount,
        names::MUSIC => What::Music,
        _ => return Err(format!("no kind of names has the number {what}")),
    };
    let l = &g.mods.loaded;
    let own = l.number(kind, &format!("{of}:{name}")).or_else(|| l.number(kind, name));
    let vanilla = || match kind {
        What::Item => item_id::search_id(name),
        What::Projectile => projectile_id::search_id(name),
        What::Buff => buff_id::search_id(name),
        What::Npc => npcid::search_id(name),
        What::Tile => tile_id::search_id(name),
        What::Wall => wall_id::search_id(name),
        What::Sound => crate::given::sound_number(g, name),
        What::Music => name.parse().ok(),
        What::Class | What::Prefix | What::Set | What::Mount => None,
    };
    own.or_else(vanilla).ok_or(format!("nobody knows {name:?}"))
}

/// A mark without a mod's name is the mod's own.
fn own_mark(of: &str, name: &str) -> String {
    if name.contains(':') { name.to_string() } else { format!("{of}:{name}") }
}

/// Everything a module can ask for.
fn linker() -> Result<Linker<Now>, wasmtime::Error> {
    let mut l: Linker<Now> = Linker::new(engine().map_err(wasmtime::Error::msg)?);
    let no = wasmtime::Error::msg::<String>;
    macro_rules! links {
        ($($name:ident |$c:ident $(, $a:ident: $t:ty)*| $e:expr;)*) => { $(l.func_wrap("game", stringify!($name), move |#[allow(unused_mut)] mut $c: Caller<'_, Now>, $($a: $t),*| $e)?;)* };
    }
    links! {
        get |c, what: i32, slot: i32, field: i32| reach::value(c.data().game()?, what, slot, field, None).map_err(no);
        block |c, what: i32, first: i32, count: i32, to: i32, now: i32| {
            c.data_mut().counts = now as u32 as usize;
            let (g, memory) = (c.data().game()? as *const Game, c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?);
            let mut left = memory.data_mut(&mut c).get_mut(to as u32 as usize..).unwrap_or_default();
            // SAFETY: as in `Now::game`.
            reach::block(unsafe { &*g }, what, first, count, |v| {
                let (now, rest) = std::mem::take(&mut left).split_at_mut_checked(8 * v.len()).unwrap_or_default();
                now.chunks_exact_mut(8).zip(v).for_each(|(b, v)| b.copy_from_slice(&v.to_le_bytes()));
                left = rest;
            }).map_err(no)
        };
        search_npcs |c, all: i32, to: i32, now: i32| {
            c.data_mut().counts = now as u32 as usize;
            let (g, memory) = (c.data().game()? as *const Game, c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?);
            // SAFETY: as in `Now::game`.
            reach::search_npcs(unsafe { &*g }, all != 0, memory.data_mut(&mut c).get_mut(to as u32 as usize..).unwrap_or_default()).map_err(no)
        };
        set |c, what: i32, slot: i32, field: i32, v: f64| reach::value(c.data().game()?, what, slot, field, Some(v)).map(drop).map_err(no);
        part |c, what: i32, slot: i32, list: i32, i: i32| reach::part(c.data().game()?, what, slot, list, i, None).map_err(no);
        set_part |c, what: i32, slot: i32, list: i32, i: i32, v: f64| reach::part(c.data().game()?, what, slot, list, i, Some(v)).map(drop).map_err(no);
        act |c, how: i32, who: i32, a: f32, b: f32, d: f32, e: f32, f: f32, h: f32, i: f32| waiting(c, |g| reach::act(g, how, who, [a, b, d, e, f, h, i]));
        rising_text |c, x: i32, y: i32, width: i32, height: i32, color: i32, at: i32, len: i32, dramatic: i32| {
            let t = text(&mut c, at, len)?;
            wasmtime::Result::Ok(reach::rising_text(c.data().game()?, [x, y, width, height], color as u32, &t, dramatic != 0))
        };
        solid |c, x: i32, y: i32| wasmtime::Result::Ok(reach::solid(c.data().game()?, x, y) as i32);
        clear_line |c, x: f32, y: f32, to_x: f32, to_y: f32| wasmtime::Result::Ok(reach::clear_line(c.data().game()?, x, y, to_x, to_y) as i32);
        random |c, below: i32| wasmtime::Result::Ok(reach::random(c.data().game()?, below));
        shoot |c, owner: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32| waiting(c, |g| reach::shoot(g, owner, x, y, speed_x, speed_y, kind, damage, knock_back, ai0, ai1));
        kill |c, p: i32| waiting(c, |g| reach::kill(g, p));
        hurt_npc |c, player: i32, npc: i32, damage: i32, knock_back: f32, direction: i32, crit: i32| waiting(c, |g| reach::hurt_npc(g, player, npc, damage, knock_back, direction, crit != 0));
        heal |c, player: i32, life: i32| waiting(c, |g| reach::heal(g, player, life));
        add_buff |c, what: i32, slot: i32, buff: i32, ticks: i32| waiting(c, |g| reach::add_buff(g, what, slot, buff, ticks));
        new_dust |c, x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32| {
            wasmtime::Result::Ok(reach::dust(c.data().game()?, x, y, width, height, kind, speed_x, speed_y, alpha, scale, false))
        };
        dust |c, x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32, floats: i32| {
            reach::dust(c.data().game()?, x, y, width, height, kind, speed_x, speed_y, alpha, scale, floats != 0);
            wasmtime::Result::Ok(())
        };
        light |c, x: f32, y: f32, red: f32, green: f32, blue: f32| wasmtime::Result::Ok(reach::light(c.data().game()?, x, y, red, green, blue));
        sound |c, sound: i32, x: f32, y: f32, volume: f32, pitch: f32| reach::sound(c.data().game()?, sound, x, y, volume, pitch).map_err(no);
        drop_item |c, x: f32, y: f32, item: i32, stack: i32| waiting(c, |g| reach::drop_item(g, x, y, item, stack));
        spawn_npc |c, x: f32, y: f32, kind: i32, ai0: f32, ai1: f32, ai2: f32, ai3: f32| waiting(c, |g| reach::spawn_npc(g, x, y, kind, [ai0, ai1, ai2, ai3]));
        summon |c, player: i32, kind: i32| waiting(c, |g| reach::summon(g, player, kind));
        npc_shoot |c, npc: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32| waiting(c, |g| reach::npc_shoot(g, npc, x, y, speed_x, speed_y, kind, damage, knock_back, ai0, ai1));
        nearest_enemy |c, x: f32, y: f32, far: f32, seen: i32| wasmtime::Result::Ok(reach::nearest_enemy(c.data().game()?, x, y, far, seen != 0));
        count_npcs |c, kind: i32| wasmtime::Result::Ok(reach::count_npcs(c.data().game()?, kind));
        target |c, npc: i32, turn: i32| waiting(c, |g| reach::target(g, npc, turn != 0));
        mark |c, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            wasmtime::Result::Ok(super::mark(c.data().game()?, &name))
        };
        set_mark |c, at: i32, len: i32, v: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            wasmtime::Result::Ok(super::set_mark(c.data().game()?, &name, v))
        };
        tile |c, x: i32, y: i32| wasmtime::Result::Ok(reach::tile(c.data().game()?, x, y));
        wall |c, x: i32, y: i32| wasmtime::Result::Ok(reach::wall(c.data().game()?, x, y));
        place_tile |c, x: i32, y: i32, kind: i32| waiting(c, |g| reach::place_tile(g, x, y, kind));
        place_wall |c, x: i32, y: i32, kind: i32| waiting(c, |g| reach::place_wall(g, x, y, kind));
        build |c, how: i32, x: i32, y: i32, kind: i32, a: i32, b: i32| waiting(c, |g| reach::build(g, how, x, y, kind, a, b));
        chest |c, how: i32, chest: i32, slot: i32, v: i32| waiting(c, |g| reach::chest_part(g, how, chest, slot, v));
        break_tile |c, x: i32, y: i32, leave: i32| waiting(c, |g| reach::break_tile(g, x, y, leave != 0));
        add_class |c, player: i32, class: i32, damage: f32, crit: i32| {
            let g = c.data().game()?;
            reach::a_player(g, player).map(|p| super::gear::more_of_class(g, &p, class, damage, crit)).map_err(no)
        };
        player_value |c, player: i32, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).map(|p| super::gear::value(g, &p, &name)).map_err(no)
        };
        set_player_value |c, player: i32, at: i32, len: i32, v: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).map(|p| super::gear::set_value(g, &p, &name, v)).map_err(no)
        };
        message |c, at: i32, len: i32, red: i32, green: i32, blue: i32| {
            let t = text(&mut c, at, len)?;
            wasmtime::Result::Ok(reach::message(c.data().game()?, &t, red, green, blue))
        };
        talk |c, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            wasmtime::Result::Ok(drop(c.data().game()?.mods.npcs.talk.replace(Some(t))))
        };
        number |c, what: i32, at: i32, len: i32| {
            let name = text(&mut c, at, len)?;
            number(c.data().game()?, &c.data().of, what, &name).map_err(no)
        };
        setting |c, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            super::settings::setting(c.data().game()?, &name).map_err(no)
        };
        list_setting |c, at: i32, len: i32, to: i32, most: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let all = super::settings::list(c.data().game()?, &name).map_err(no)?;
            let b: Vec<u8> = all.iter().take(most.max(0) as usize).flat_map(|n| n.to_le_bytes()).collect();
            let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
            memory.write(&mut c, to as u32 as usize, &b).map_err(|_| wasmtime::Error::msg("a list outside the memory"))?;
            wasmtime::Result::Ok(all.len() as i32)
        };
        set_list_setting |c, at: i32, len: i32, from: i32, count: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let b = bytes(&mut c, from, count.saturating_mul(4))?;
            let all: Vec<i32> = b.chunks_exact(4).map(|n| i32::from_le_bytes([n[0], n[1], n[2], n[3]])).collect();
            super::settings::set_list(c.data().game()?, &name, &all).map_err(no)
        };
        key |c, player: i32, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).and_then(|p| super::settings::key(g, &p, &name)).map_err(no)
        };
        heard |c, at: i32, most: i32| {
            let b = c.data().game()?.mods.heard.borrow().clone();
            let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
            let n = b.len().min(most.max(0) as usize);
            memory.write(&mut c, at as u32 as usize, &b[..n]).map_err(|_| wasmtime::Error::msg("a text outside the memory"))?;
            wasmtime::Result::Ok(b.len() as i32)
        };
        send |c, to: i32, at: i32, len: i32| {
            let b = bytes(&mut c, at, len)?;
            let of = c.data().of.clone();
            waiting(c, |g| super::wire::send(g, &of, to, &b))
        };
        draw_text |c, place: i32, id: i32, x: f32, y: f32, scale: f32, color: i32, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            let t = super::show::own_keys(&c.data().of, &t);
            super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [scale, scale], color, DrawnWhat::Text(t)).map_err(no)
        };
        draw_box |c, place: i32, id: i32, x: f32, y: f32, width: f32, height: f32, color: i32| super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [width, height], color, DrawnWhat::Box).map_err(no);
        draw_picture |c, place: i32, id: i32, x: f32, y: f32, scale: f32, color: i32, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [scale, scale], color, DrawnWhat::Picture(t)).map_err(no)
        };
        // `with`: the place, the part of the picture, the turn, the origin and the scale.
        draw_sprite |c, place: i32, at: i32, len: i32, with: i32, color: i32, flip: i32| {
            let picture = text(&mut c, at, len)?;
            let v = parts::<11>(&mut c, with)?;
            let what = DrawnWhat::Sprite { picture, part: [v[2] as i32, v[3] as i32, v[4] as i32, v[5] as i32], turn: v[6], origin: [v[7], v[8]], flip: flip as u8 & 7 };
            super::show::draw(c.data().game()?, &c.data().of, place, 0, [v[0], v[1]], [v[9], v[10]], color, what).map_err(no)
        };
        // `with`: the place, the size, the four corners and the border.
        draw_shape |c, with: i32, color: i32, rim: i32| {
            let v = parts::<9>(&mut c, with)?;
            let what = DrawnWhat::Shape { round: [v[4], v[5], v[6], v[7]], border: v[8], rim: (rim as u32).to_be_bytes() };
            super::show::draw(c.data().game()?, &c.data().of, place::TOP_LEFT, 0, [v[0], v[1]], [v[2], v[3]], color, what).map_err(no)
        };
        // `with`: the place, the scale and the border.
        draw_letters |c, with: i32, font: i32, color: i32, rim: i32, at: i32, len: i32| {
            let (v, text) = (parts::<5>(&mut c, with)?, text(&mut c, at, len)?);
            let what = DrawnWhat::Letters { text, font: font.clamp(0, 2) as u8, border: v[4], rim: (rim as u32).to_be_bytes() };
            super::show::draw(c.data().game()?, &c.data().of, place::TOP_LEFT, 0, [v[0], v[1]], [v[2], v[3]], color, what).map_err(no)
        };
        draw_item |c, x: f32, y: f32, limit: f32, scale: f32, color: i32, kind: i32, stack: i32| {
            super::show::draw(c.data().game()?, &c.data().of, place::TOP_LEFT, 0, [x, y], [limit, scale], color, DrawnWhat::Item { kind, stack }).map_err(no)
        };
        // A width below 0: the last one ends.
        clip |c, x: f32, y: f32, width: f32, height: f32| {
            let what = if width < 0.0 { DrawnWhat::Unclip } else { DrawnWhat::Clip };
            super::show::draw(c.data().game()?, &c.data().of, place::TOP_LEFT, 0, [x, y], [width, height], 0, what).map_err(no)
        };
        hint |c, kind: i32, stack: i32, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            wasmtime::Result::Ok(super::show::hint(c.data().game()?, &t, kind, stack))
        };
        letters_size |c, font: i32, at: i32, len: i32| {
            let [w, h] = terraria_rs::item::modded::size_in_font(font.clamp(0, 2) as u8, &text(&mut c, at, len)?);
            wasmtime::Result::Ok(((w.to_bits() as u64) << 32 | h.to_bits() as u64) as i64)
        };
        picture_size |c, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            let (w, h) = super::show::size_of(c.data().game()?, &c.data().of, &t).map_err(no)?;
            wasmtime::Result::Ok((w as i64) << 32 | h as i64)
        };
        // What was typed since; from now to the next tick the keys are the mod's.
        typed |c, at: i32, most: i32| {
            let g = c.data().game()?;
            super::show::write_on(g);
            let t = super::show::typed(g);
            let b = &t.as_bytes()[..t.floor_char_boundary(most.max(0) as usize)];
            into(&mut c, at, b)?;
            wasmtime::Result::Ok(b.len() as i32)
        };
        kept_text |c, player: i32, at: i32, len: i32, to: i32, most: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            // -1: the world's.
            let t = if player == -1 { g.mods.gear.of_world.borrow().get(&name).cloned().unwrap_or_default() } else { reach::a_player(g, player).map(|p| super::gear::kept_text(g, &p, &name)).map_err(no)? };
            into(&mut c, to, &t.as_bytes()[..t.len().min(most.max(0) as usize)])?;
            wasmtime::Result::Ok(t.len() as i32)
        };
        keep_text |c, player: i32, at: i32, len: i32, from: i32, count: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let t = String::from_utf8_lossy(&bytes(&mut c, from, count)?).into_owned();
            let g = c.data().game()?;
            if player == -1 {
                let all = &mut g.mods.gear.of_world.borrow_mut();
                if t.is_empty() { drop(all.remove(&name)) } else { drop(all.insert(name, t)) }
                return Ok(());
            }
            reach::a_player(g, player).map(|p| super::gear::keep_text(g, &p, &name, t)).map_err(no)
        };
        about_kind |c, how: i32, kind: i32| wasmtime::Result::Ok(reach::about_kind(c.data().game()?, how, kind));
        facts |c, at: i32, len: i32, n: i32, to: i32, most: i32| {
            let name = text(&mut c, at, len)?;
            // The mod's own settings: `setting:NAME` with the bits of an `f32`, then `settings` to save them.
            let all = if let Some(of) = name.strip_prefix("setting:") {
                let key = own_mark(&c.data().of.clone(), of);
                super::settings::change(c.data().game()?, &key, f32::from_bits(n as u32) as f64).map_err(no)?;
                vec![1]
            } else if name == "settings" {
                let of = c.data().of.clone();
                super::settings::keep(c.data().game()?, &of);
                vec![1]
            } else {
                waiting_in(&mut c, |g| super::facts::facts(g, &name, n))?
            };
            let b: Vec<u8> = all.iter().take(most.max(0) as usize).flat_map(|n| n.to_le_bytes()).collect();
            into(&mut c, to, &b)?;
            wasmtime::Result::Ok(all.len() as i32)
        };
        // -1: there is no such text.
        text_of |c, at: i32, len: i32, to: i32, most: i32| {
            let key = text(&mut c, at, len)?;
            let Some(t) = super::facts::text(c.data().game()?, &key) else { return Ok(-1) };
            into(&mut c, to, &t.as_bytes()[..t.len().min(most.max(0) as usize)])?;
            wasmtime::Result::Ok(t.len() as i32)
        };
        light_at |_c, x: i32, y: i32| wasmtime::Result::Ok(u32::from_be_bytes(terraria_rs::item::modded::light_at(x, y)) as i32);
        text_size |c, at: i32, len: i32| {
            let [w, h] = terraria_rs::item::modded::size_of_text(&super::show::own_keys(&c.data().of.clone(), &text(&mut c, at, len)?));
            wasmtime::Result::Ok(((w.to_bits() as u64) << 32 | h.to_bits() as u64) as i64)
        };
        hide_layer |c, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            wasmtime::Result::Ok(super::show::hide(c.data().game()?, &t))
        };
        music |c, track: i32| wasmtime::Result::Ok(super::show::music(c.data().game()?, track));
        sky |c, red: f32, green: f32, blue: f32, much: f32| wasmtime::Result::Ok(super::show::sky(c.data().game()?, [red, green, blue], much));
        shader |c, at: i32, len: i32, strength: f32, a: f32, b: f32, d: f32| {
            let t = text(&mut c, at, len)?;
            super::show::shader(c.data().game()?, &c.data().of, &t, [strength, a, b, d]).map_err(no)
        };
        frame_tile |c, x: i32, y: i32| waiting(c, |g| reach::frame_tile(g, x, y));
        tell_tiles |c, x: i32, y: i32, size: i32, broken: i32| waiting(c, |g| reach::tell_tiles(g, x, y, size, broken != 0));
        dig_vein |c, x: i32, y: i32, strength: f64, steps: i32, kind: i32| waiting(c, |g| reach::dig_vein(g, x, y, strength, steps, kind));
        go_home |c, player: i32, how: i32| waiting(c, |g| reach::go_home(g, player, how));
        teleport |c, player: i32, x: f32, y: f32, style: i32| waiting(c, |g| reach::teleport(g, player, x, y, style));
        tell_all |c, at: i32, len: i32, color: i32| {
            let t = text(&mut c, at, len)?;
            waiting(c, |g| reach::tell_all(g, &t, color as u32))
        };
        kills |c, npc: i32| waiting(c, |g| reach::kills(g, npc));
        marked_so |c, kind: i32, at: i32, len: i32| {
            let name = text(&mut c, at, len)?;
            reach::marked_so(c.data().game()?, &name, kind).map_err(no)
        };
        called |c, what: i32, kind: i32, inner: i32, at: i32, most: i32| {
            let name = reach::called(c.data().game()?, what, kind, inner != 0).map_err(no)?;
            let memory = c.data().memory.ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
            memory.write(&mut c, at as u32 as usize, &name.as_bytes()[..name.len().min(most.max(0) as usize)]).map_err(|_| wasmtime::Error::msg("a text outside the memory"))?;
            wasmtime::Result::Ok(name.len() as i32)
        };
        in_biome |c, player: i32, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).map(|p| super::biomes::in_biome(g, &p, &name) as i32).map_err(no)
        };
        tiles_around |c, kind: i32| {
            let g = c.data().game()?;
            wasmtime::Result::Ok(super::biomes::tiles_around(g, kind))
        };
        set_biome |c, player: i32, at: i32, len: i32, on: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).and_then(|p| super::biomes::set_biome(g, &p, &name, on != 0)).map_err(no)
        };
        throw |c, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            Err::<(), _>(wasmtime::Error::msg(format!("{THROWN}: {t}")))
        };
        say |c, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            println!("[MODS] {}: {t}", c.data().of);
            wasmtime::Result::Ok(())
        };
    }
    Ok(l)
}

/// The functions a module may have: its place in `Calls`, of what, how the name ends, what it is called with and whether it answers (`i`: a whole number,
/// `f`: a part one, after `>` the answer).
macro_rules! functions {
    ($($field:ident $of:ident $end:literal $form:literal ($($p:ty),*) $r:ty;)*) => {
        #[derive(Default)]
        struct Calls {
            $($field: Option<TypedFunc<($($p,)*), $r>>,)*
            /// `command_NAME` and `talk_NAME`.
            commands: Vec<Option<TypedFunc<(i32,), ()>>>,
            names: Vec<String>,
            /// The functions by where they lie in here.
            known: Vec<(usize, String)>,
            talks: Vec<(String, Option<TypedFunc<(i32, i32), ()>>)>,
        }
        const FUNCTIONS: &[(Of, &str, &str)] = &[$((Of::$of, $end, $form)),*];
        impl Calls {
            fn put(&mut self, i: &Instance, s: &mut Store<Now>, e: &Export) -> Result<(), wasmtime::Error> {
                $(if e.of == Of::$of && e.end == $end {
                    self.known.push((&raw const self.$field as usize - &raw const *self as usize, e.name.clone()));
                    self.$field = Some(i.get_typed_func(s, &e.name)?);
                    return Ok(());
                })*
                if let Some(n) = e.name.strip_prefix("command_") {
                    self.commands.push(Some(i.get_typed_func(s, &e.name)?));
                    self.names.push(n.to_string());
                } else if let Some(n) = e.name.strip_prefix("talk_") {
                    self.talks.push((n.to_string(), Some(i.get_typed_func(s, &e.name)?)));
                }
                Ok(())
            }
        }
    };
}
functions! {
    can_use Item "can_use" "i>i" (i32) i32;
    use_item Item "use" "i>" (i32) ();
    hold Item "hold" "i>" (i32) ();
    shoot Item "shoot" "iffffiif>i" (i32, f32, f32, f32, f32, i32, i32, f32) i32;
    item_hit_npc Item "hit_npc" "iiifi>" (i32, i32, i32, f32, i32) ();
    projectile_pre_ai Projectile "pre_ai" "i>i" (i32) i32;
    projectile_ai Projectile "ai" "i>" (i32) ();
    projectile_post_ai Projectile "post_ai" "i>" (i32) ();
    projectile_moves Projectile "moves" "i>i" (i32) i32;
    may_leave Npc "may_leave" "i>i" (i32) i32;
    may_die Npc "may_die" "i>i" (i32) i32;
    npc_frame Npc "frame" "i>" (i32) ();
    npc_regen Npc "regen" "ii>i" (i32, i32) i32;
    player_bad_regen Player "bad_regen" "i>" (i32) ();
    player_regen Player "regen" "i>" (i32) ();
    player_natural_regen Player "natural_regen" "if>f" (i32, f32) f32;
    can_damage Projectile "can_damage" "i>i" (i32) i32;
    contact Projectile "contact" "i>i" (i32) i32;
    can_hit_npc Projectile "can_hit_npc" "ii>i" (i32, i32) i32;
    can_hit_player Projectile "can_hit_player" "ii>i" (i32, i32) i32;
    meets Projectile "meets" "iiiiiiiii>i" (i32, i32, i32, i32, i32, i32, i32, i32, i32) i32;
    damages Projectile "damages" "iiifii>i" (i32, i32, i32, f32, i32, i32) i32;
    npc_can_hit Npc "can_hit_player" "ii>i" (i32, i32) i32;
    alt_use Item "alt_use" "i>i" (i32) i32;
    kill Projectile "kill" "i>i" (i32) i32;
    collide Projectile "collide" "iff>i" (i32, f32, f32) i32;
    projectile_hit_npc Projectile "hit_npc" "iiifi>" (i32, i32, i32, f32, i32) ();
    projectile_hit_player Projectile "hit_player" "ii>" (i32, i32) ();
    player_buff Buff "player" "ii>" (i32, i32) ();
    npc_buff Buff "npc" "ii>" (i32, i32) ();
    pre_ai Npc "pre_ai" "i>i" (i32) i32;
    ai Npc "ai" "i>" (i32) ();
    post_ai Npc "post_ai" "i>" (i32) ();
    spawn_chance Npc "spawn_chance" "iii>f" (i32, i32, i32) f32;
    npc_hit Npc "hit" "iii>" (i32, i32, i32) ();
    npc_hit_player Npc "hit_player" "ii>" (i32, i32) ();
    npc_kill Npc "kill" "i>i" (i32) i32;
    arrives Npc "can_arrive" ">i" () i32;
    chat Npc "chat" "i>" (i32) ();
    world_tick World "tick" ">" () ();
    world_generate World "generate" ">" () ();
    world_step World "step" "i>i" (i32) i32;
    world_spawn World "spawn" ">i" () i32;
    spawn_rate Player "spawn_rate" "i>f" (i32) f32;
    spawn_most Player "spawn_most" "i>f" (i32) f32;
    draw Player "draw" "i>" (i32) ();
    click Player "click" "iii>" (i32, i32, i32) ();
    player_around Player "around" "i>" (i32) ();
    sells Npc "sells" "ii>i" (i32, i32) i32;
    world_holds World "holds" "i>i" (i32) i32;
    world_drops World "drops" "iii>i" (i32, i32, i32) i32;
    prefix_equip Prefix "equip" "i>" (i32) ();
    mount_tick Mount "tick" "i>" (i32) ();
    mount_frame Mount "frame" "iiff>i" (i32, i32, f32, f32) i32;
    mount_ability Mount "ability" "iffi>" (i32, f32, f32, i32) ();
    mount_on Mount "on" "i>i" (i32) i32;
    mount_off Mount "off" "i>i" (i32) i32;
    message Player "message" "ii>" (i32, i32) ();
    tile_tick Tile "tick" "ii>" (i32, i32) ();
    tile_use Tile "use" "iii>i" (i32, i32, i32) i32;
    tile_may Tile "may_place" "iiiiii>i" (i32, i32, i32, i32, i32, i32) i32;
    tile_placed Tile "placed" "iiiiii>" (i32, i32, i32, i32, i32, i32) ();
    tile_laid Tile "laid" "ii>i" (i32, i32) i32;
    shift_click Player "shift_click" "iii>i" (i32, i32, i32) i32;
    world_save World "save" ">" () ();
    tile_break Tile "break" "ii>" (i32, i32) ();
    tile_hit Tile "struck" "iii>i" (i32, i32, i32) i32;
    tile_near Tile "near" "iii>" (i32, i32, i32) ();
    item_tick Item "tick" "i>" (i32) ();
    item_range Item "range" "iii>i" (i32, i32, i32) i32;
    item_pull Item "pull" "ii>i" (i32, i32) i32;
    item_pickup Item "pickup" "ii>i" (i32, i32) i32;
    item_equip Item "equip" "i>" (i32) ();
    set_equip Set "equip" "i>" (i32) ();
    player_tick Player "tick" "i>" (i32) ();
    player_start Player "start" "i>" (i32) ();
    player_enter Player "enter" "i>" (i32) ();
    player_save Player "save" "i>" (i32) ();
    player_hurt Player "hurt" "iii>i" (i32, i32, i32) i32;
    player_dies Player "die" "i>i" (i32) i32;
    uses_ammo Item "uses_ammo" "i>i" (i32) i32;
    use_speed Item "use_speed" "i>f" (i32) f32;
    use_style Item "style" "ii>" (i32, i32) ();
    blade Item "blade" "iiiii>" (i32, i32, i32, i32, i32) ();
    may_strike Item "may_strike" "ii>i" (i32, i32) i32;
    uses_up Item "uses_up" "ii>i" (i32, i32) i32;
    can_open Item "can_open" "ii>i" (i32, i32) i32;
    open Item "open" "ii>i" (i32, i32) i32;
    tile_wire Tile "wire" "ii>" (i32, i32) ();
    tile_explodes Tile "explodes" "ii>i" (i32, i32) i32;
    npc_born Npc "born" "i>" (i32) ();
    npc_scaled Npc "scaled" "iiff>" (i32, i32, f32, f32) ();
    struck Player "struck" "iiiifii>i" (i32, i32, i32, i32, f32, i32, i32) i32;
    hurts Player "hurts" "iiiiiii>i" (i32, i32, i32, i32, i32, i32, i32) i32;
    dodges Player "dodges" "iii>i" (i32, i32, i32) i32;
    was_hurt Player "was_hurt" "iiiii>" (i32, i32, i32, i32, i32) ();
    player_died Player "died" "i>" (i32) ();
    weapon_damage Player "weapon_damage" "iif>f" (i32, i32, f32) f32;
    weapon_crit Player "weapon_crit" "iif>f" (i32, i32, f32) f32;
}

impl Code {
    /// Compiles a module; whether it asks for something the game has not is said here.
    /// `ready`: the file where the compiled one is kept for the next start. A larger mod takes seconds to compile; `anew` hears of it before.
    pub fn read(bytes: &[u8], ready: &Path, anew: &dyn Fn()) -> Result<Code, String> {
        let mut h = std::hash::DefaultHasher::new();
        bytes.hash(&mut h);
        let print = h.finish().to_le_bytes();
        let kept = std::fs::read(ready).ok().filter(|b| b.starts_with(&print));
        // SAFETY: `ready` lies in the game's own folder, not in the mod's, and was written below from what this program has compiled; one of another
        // version of the game or of another computer is refused by its head.
        let m = match kept.and_then(|b| unsafe { wasmtime::Module::deserialize(engine().ok()?, &b[8..]) }.ok()) {
            Some(m) => m,
            None => {
                anew();
                let m = wasmtime::Module::new(engine()?, bytes).map_err(said)?;
                // Two games may start at once: each writes its own and puts it there whole. Without it the next start compiles again.
                let new = ready.with_extension(format!("{}.new", std::process::id()));
                if let (Ok(b), Some(d)) = (m.serialize(), ready.parent()) {
                    let done = std::fs::create_dir_all(d).and_then(|_| std::fs::write(&new, [&print, b.as_slice()].concat())).and_then(|_| std::fs::rename(&new, ready));
                    if done.is_err() {
                        let _ = std::fs::remove_file(&new);
                    }
                }
                m
            }
        };
        linker().and_then(|l| l.instantiate_pre(&m)).map_err(said)?;
        Ok(Code(m))
    }

    /// Finds what each function listens to. `own`: the numbers of the mod's things by their names.
    pub fn exports(&self, own: &dyn Fn(What, &str) -> Option<i32>) -> Result<Vec<Export>, String> {
        let mut all = vec![];
        let letter = |t: ValType| match t {
            ValType::I32 => 'i',
            ValType::F32 => 'f',
            _ => '?',
        };
        for e in self.0.exports() {
            let ExternType::Func(f) = e.ty() else { continue };
            let found = f.params().map(letter).chain(['>']).chain(f.results().map(letter)).collect::<String>();
            // What the module does once, before anything else of it.
            if e.name() == "awake" {
                if found != ">" {
                    return Err(format!("the function awake: it is {found} and must be > (nothing goes in and nothing comes out)"));
                }
                continue;
            }
            if let Some(form) = [("command_", "i>"), ("talk_", "ii>")].iter().find(|s| e.name().starts_with(s.0)).map(|s| s.1) {
                if found != form {
                    return Err(format!("the function {}: it is {found} and must be {form} (i: i32, f: f32, after > the answer)", e.name()));
                }
                all.push(Export { name: e.name().to_string(), of: Of::Player, kind: None, end: "" });
                continue;
            }
            let starts = [("item_", Of::Item), ("projectile_", Of::Projectile), ("buff_", Of::Buff), ("npc_", Of::Npc), ("world_", Of::World), ("tile_", Of::Tile), ("set_", Of::Set), ("player_", Of::Player), ("prefix_", Of::Prefix), ("mount_", Of::Mount)];
            let Some((rest, of)) = starts.iter().find_map(|(s, of)| Some((e.name().strip_prefix(s)?, *of))) else { continue };
            let rest = if matches!(of, Of::World | Of::Player) { format!("all_{rest}") } else { rest.to_string() };
            // The longest end that fits: `x_post_ai` is no `ai` of `x_post`.
            let fits = FUNCTIONS.iter().filter(|f| f.0 == of).filter_map(|f| Some((rest.strip_suffix(f.1)?.strip_suffix('_')?, f)));
            let (thing, &(_, end, form)) = fits.max_by_key(|f| f.1 .1.len()).ok_or(format!("the function {}: nothing ends so (see rust/mods/api)", e.name()))?;
            if found != form {
                return Err(format!("the function {}: it is {found} and must be {form} (i: i32, f: f32, after > the answer)", e.name()));
            }
            let kind = match (thing, of) {
                ("all", _) => None,
                (n, Of::Item) => own(What::Item, n).or_else(|| item_id::search_id(n)),
                (n, Of::Projectile) => own(What::Projectile, n).or_else(|| projectile_id::search_id(n)),
                (n, Of::Buff) => own(What::Buff, n).or_else(|| buff_id::search_id(n)),
                (n, Of::Npc) => own(What::Npc, n).or_else(|| npcid::search_id(n)),
                (n, Of::Tile) => own(What::Tile, n).or_else(|| tile_id::search_id(n)),
                (n, Of::Set) => own(What::Set, n),
                (n, Of::Prefix) => own(What::Prefix, n),
                (n, Of::Mount) => own(What::Mount, n),
                (_, Of::World | Of::Player) => None,
            };
            if thing != "all" && kind.is_none_or(|k| k < !matches!(of, Of::Tile | Of::Set) as i32) {
                return Err(format!("the function {}: nothing is called {thing}", e.name()));
            }
            all.push(Export { name: e.name().to_string(), of, kind, end });
        }
        Ok(all)
    }

    /// The module for one game, and who listens to what in it.
    pub fn start(&self, of: &str, exports: &[Export]) -> Result<Vec<(Of, Option<i32>, Rc<dyn Hooks>)>, String> {
        let shared = Rc::new(Shared { inside: Cell::new(std::ptr::null_mut()), off: Cell::new(false), awake: RefCell::default(), failures: Cell::new(0), stack: Cell::new(None) });
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).build();
        let mut store = Store::new(engine()?, Now { game: std::ptr::null(), until: None, of: of.to_string(), shared: shared.clone(), limits, memory: None, counts: 0 });
        store.limiter(|n| &mut n.limits);
        store.set_epoch_deadline(LONGEST_BEATS);
        let instance = linker().and_then(|l| l.instantiate(&mut store, &self.0)).map_err(said)?;
        let memory = instance.get_memory(&mut store, "memory");
        store.data_mut().memory = memory;
        shared.stack.set(instance.get_global(&mut store, "__stack_pointer"));
        // What a library of Rust has to do first, if anything.
        if let Ok(f) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
            f.call(&mut store, ()).map_err(said)?;
        }
        *shared.awake.borrow_mut() = instance.get_typed_func::<(), ()>(&mut store, "awake").ok();
        let mut things: Vec<(Of, Option<i32>, Calls)> = vec![];
        for e in exports {
            let n = things.iter().position(|t| (t.0, t.1) == (e.of, e.kind)).unwrap_or_else(|| {
                things.push((e.of, e.kind, Calls::default()));
                things.len() - 1
            });
            things[n].2.put(&instance, &mut store, e).map_err(said)?;
        }
        let store = Rc::new(RefCell::new(store));
        Ok(things.into_iter().map(|(of_, kind, calls)| (of_, kind, Rc::new(Module { store: store.clone(), shared: shared.clone(), of: of.to_string(), calls, lame: RefCell::default(), threw: RefCell::default() }) as Rc<dyn Hooks>)).collect())
    }
}

/// What a module does with one kind of thing.
struct Module {
    store: Rc<RefCell<Store<Now>>>,
    shared: Rc<Shared>,
    of: String,
    calls: Calls,
    /// Functions that have failed, by where they lie, and for what is asked for every creature or shot the kind it failed with: one boss does not cost all the others.
    lame: RefCell<Vec<(usize, Option<(bool, i32)>)>>,
    /// Functions of which it was said that the mod itself threw in them.
    threw: RefCell<Vec<usize>>,
}

/// The kind of the creature or the shot that is just looked at.
fn at_hand(g: &Game, npc: bool) -> Option<(bool, i32)> {
    Some((npc, if npc { super::npcs::at_hand(g)? } else { super::hooks::shot_at_hand(g)? }))
}

impl Module {
    fn is_lame(&self, g: &Game, place: usize) -> bool {
        self.lame.borrow().iter().any(|l| l.0 == place && l.1.is_none_or(|of| at_hand(g, of.0) == Some(of)))
    }
    fn call<P: WasmParams, R: WasmResults>(&self, g: &Game, f: &Option<TypedFunc<P, R>>, with: P) -> Option<R> {
        self.call_for(LONGEST_BEATS, g, f, with)
    }
    fn call_for<P: WasmParams, R: WasmResults>(&self, beats: u64, g: &Game, f: &Option<TypedFunc<P, R>>, with: P) -> Option<R> {
        let place = &raw const *f as usize;
        let f = f.as_ref()?;
        if self.shared.off.get() || self.is_lame(g, place) {
            return None;
        }
        fn run<P: WasmParams, R: WasmResults>(mut c: impl AsContextMut<Data = Now>, beats: u64, g: &Game, f: &TypedFunc<P, R>, with: P) -> Result<R, wasmtime::Error> {
            let until = BEATS.load(Relaxed) + beats;
            c.as_context_mut().set_epoch_deadline(beats);
            let before = std::mem::replace(&mut c.as_context_mut().data_mut().game, g);
            let outer = std::mem::replace(&mut c.as_context_mut().data_mut().until, Some(until));
            old_now(&mut c);
            let stack = c.as_context().data().shared.stack.get().map(|s| (s, s.get(c.as_context_mut())));
            let r = f.call(c.as_context_mut(), with);
            if let (Err(_), Some((s, was))) = (&r, stack) {
                let _ = s.set(c.as_context_mut(), was);
            }
            c.as_context_mut().data_mut().game = before;
            c.as_context_mut().data_mut().until = outer;
            // The call this one was made in has the time that is left of its own, not of this one's.
            if let Some(outer) = outer {
                c.as_context_mut().set_epoch_deadline(outer.saturating_sub(BEATS.load(Relaxed)).max(1));
            }
            r
        }
        // Each call goes on where the last one stopped, so a mistake in one of its steps costs only that step.
        let awake = self.shared.awake.borrow_mut().take();
        if let (Some(awake), true) = (awake, self.shared.inside.get().is_null()) {
            for _ in 0..MOST_FAILURES {
                let Err(e) = run(&mut *self.store.borrow_mut(), LONGEST_BEATS, g, &awake, ()) else { break };
                let text = format!("The mod {} failed in a step of awake, which is left out: {}", self.of, said(e));
                println!("[MODS] {text}");
                g.mods.lame.borrow_mut().push((self.of.clone(), text));
            }
        }
        let began = g.mods.share.begin();
        let inside = self.shared.inside.get();
        let went = if inside.is_null() {
            run(&mut *self.store.borrow_mut(), beats, g, f, with)
        } else {
            // SAFETY: set by `waiting`, which holds the caller for as long as this is set and does not touch it meanwhile.
            run(unsafe { &mut *inside }, beats, g, f, with)
        };
        g.mods.share.end(place, || {
            let known = self.calls.known.iter().find(|k| Some(k.0) == place.checked_sub(&raw const self.calls as usize));
            (self.of.clone(), known.map_or("a command", |k| k.1.as_str()).to_string())
        }, began);
        // As in the real game, where vanilla catches it and takes that one creature or shot away; the function goes on for the others.
        if went.as_ref().is_err_and(of_its_own) && self.shared.stack.get().is_some() {
            if !self.threw.borrow().contains(&place) {
                self.threw.borrow_mut().push(place);
                let known = self.calls.known.iter().find(|k| Some(k.0) == place.checked_sub(&raw const self.calls as usize)).map_or("a command", |k| k.1.as_str());
                let text = format!("The mod {} threw in {known}, which costs only that one: {}", self.of, went.err().map_or(String::new(), said));
                println!("[MODS] {text}");
                g.mods.lame.borrow_mut().push((self.of.clone(), text));
            }
            let c = &self.calls;
            let moving = [&raw const c.pre_ai as usize, &raw const c.ai as usize, &raw const c.post_ai as usize, &raw const c.projectile_pre_ai as usize, &raw const c.projectile_ai as usize, &raw const c.projectile_post_ai as usize];
            if inside.is_null() && moving.contains(&place) {
                trs_worldgen::rt::throw("a mod's own exception");
            }
            return None;
        }
        went.map_err(|e| {
            // Itself, called by itself, may have failed first.
            if self.shared.off.get() || self.is_lame(g, place) {
                return;
            }
            let known = self.calls.known.iter().find(|k| Some(k.0) == place.checked_sub(&raw const self.calls as usize)).map_or("a command", |k| k.1.as_str());
            let of = if known.starts_with("npc_all") { at_hand(g, true) } else if known.starts_with("projectile_all") { at_hand(g, false) } else { None };
            self.lame.borrow_mut().push((place, of));
            let known = of.map_or(known.to_string(), |of| format!("{known} for the {} {}", if of.0 { "NPC" } else { "projectile" }, of.1));
            let hangs = e.downcast_ref::<wasmtime::Trap>() == Some(&wasmtime::Trap::Interrupt);
            let much = self.shared.failures.get() + if hangs { HANGS_COUNT } else { 1 };
            self.shared.failures.set(much);
            if much >= MOST_FAILURES {
                self.shared.off.set(true);
                g.mods.failed.borrow_mut().push(self.of.clone());
                super::tell(g, format!("The mod {} failed and is switched off until the next start: {known}: {}", self.of, said(e)));
            } else {
                let text = format!("The mod {} failed in {known}, which is left out until the next start: {}", self.of, said(e));
                let mut lame = g.mods.lame.borrow_mut();
                // The chat hears of the first one of each mod.
                if lame.iter().any(|l| l.0 == self.of && l.1.contains("left out")) { println!("[MODS] {text}") } else { super::tell(g, text.clone()) }
                lame.push((self.of.clone(), text));
            }
        })
        .ok()
    }
    /// A question whose answer 0 is no; without an answer vanilla goes on.
    fn asks<P: WasmParams>(&self, g: &Game, f: &Option<TypedFunc<P, i32>>, with: P) -> bool {
        self.call(g, f, with) != Some(0)
    }
    /// With something to read by `heard`.
    fn hears<P: WasmParams>(&self, g: &Game, f: &Option<TypedFunc<P, ()>>, with: P, what: &[u8]) {
        let before = g.mods.heard.replace(what.to_vec());
        self.call(g, f, with);
        g.mods.heard.replace(before);
    }
    /// `pre_ai` and, in vanilla's place, `ai`.
    fn moves_by(&self, g: &Game, pre: &Option<TypedFunc<(i32,), i32>>, ai: &Option<TypedFunc<(i32,), ()>>, who: i32) -> bool {
        self.asks(g, pre, (who,)) && self.call(g, ai, (who,)).is_none()
    }
}

impl Hooks for Module {
    fn name(&self) -> &str {
        &self.of
    }
    fn world_generate(&self, g: &Game) {
        self.call_for(LONGEST_GENERATE, g, &self.calls.world_generate, ());
        // Steps by number until one says there is no such: one that fails or never ends costs only itself.
        let step = &self.calls.world_step;
        let mut n = 0;
        while step.is_some() && !self.shared.off.get() {
            if super::tiles::TELL_STEPS.load(std::sync::atomic::Ordering::Relaxed) {
                println!("[STEP] {}\t{}", g.mods.loaded.title_of(&self.of), n + 1);
            }
            let failures = self.shared.failures.get();
            let trial = TRIAL.load(std::sync::atomic::Ordering::Relaxed);
            match self.call_for(if trial { LONGEST_STEP / 60 } else { LONGEST_STEP }, g, step, (n,)) {
                Some(0) => break,
                Some(_) => {}
                None => {
                    println!("[MODS] {}: that was step {n} of the world's making", self.of);
                    self.lame.borrow_mut().retain(|l| l.0 != &raw const *step as usize);
                    if !self.shared.off.get() {
                        self.shared.failures.set(failures);
                    }
                }
            }
            n += 1;
        }
    }
    fn world_spawn(&self, g: &Game) -> bool {
        self.asks(g, &self.calls.world_spawn, ())
    }
    fn spawn_rate(&self, g: &Game, p: &Player) -> Option<f32> {
        self.call(g, &self.calls.spawn_rate, (p.who_am_i.get(),))
    }
    fn spawn_most(&self, g: &Game, p: &Player) -> Option<f32> {
        self.call(g, &self.calls.spawn_most, (p.who_am_i.get(),))
    }
    fn draw(&self, g: &Game, p: &Player) {
        self.call_for(LONGEST_DRAW, g, &self.calls.draw, (p.who_am_i.get(),));
    }
    fn click(&self, g: &Game, p: &Player, id: i32, button: i32) {
        self.call(g, &self.calls.click, (p.who_am_i.get(), id, button));
    }
    fn looks_around(&self) -> bool {
        self.calls.player_around.is_some()
    }
    fn player_around(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_around, (p.who_am_i.get(),));
    }
    fn world_holds(&self, g: &Game, n: i32) -> bool {
        self.asks(g, &self.calls.world_holds, (n,))
    }
    fn world_drops(&self, g: &Game, n: i32, npc: i32, player: i32) -> bool {
        if self.calls.world_drops.is_none() { self.world_holds(g, n) } else { self.asks(g, &self.calls.world_drops, (n, npc, player)) }
    }
    fn sells(&self, g: &Game, npc: i32, n: i32) -> bool {
        self.asks(g, &self.calls.sells, (npc, n))
    }
    fn prefix_equip(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.prefix_equip, (p.who_am_i.get(),));
    }
    fn mount_tick(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.mount_tick, (p.who_am_i.get(),));
    }
    fn mount_frame(&self, g: &Game, p: &Player, state: i32, speed: Vector2) -> bool {
        self.asks(g, &self.calls.mount_frame, (p.who_am_i.get(), state, speed.x, speed.y))
    }
    fn mount_ability(&self, g: &Game, p: &Player, at: Vector2, on: bool) {
        self.call(g, &self.calls.mount_ability, (p.who_am_i.get(), at.x, at.y, on as i32));
    }
    fn mount_on(&self, g: &Game, p: &Player) -> bool {
        self.asks(g, &self.calls.mount_on, (p.who_am_i.get(),))
    }
    fn mount_off(&self, g: &Game, p: &Player) -> bool {
        self.asks(g, &self.calls.mount_off, (p.who_am_i.get(),))
    }
    fn message(&self, g: &Game, from: i32, what: &[u8]) {
        self.hears(g, &self.calls.message, (from, what.len() as i32), what);
    }
    fn commands(&self) -> &[String] {
        &self.calls.names
    }
    fn command(&self, g: &Game, p: &Player, name: &str, rest: &str) {
        if let Some(n) = self.calls.names.iter().position(|c| c == name) {
            self.hears(g, &self.calls.commands[n], (p.who_am_i.get(),), rest.as_bytes());
        }
    }
    fn talk(&self, g: &Game, p: &Player, n: &Npc, name: &str) {
        if let Some((_, f)) = self.calls.talks.iter().find(|t| t.0 == name) {
            self.call(g, f, (p.who_am_i.get(), n.who_am_i.get()));
        }
    }
    fn pre_ai(&self, g: &Game, n: &Npc) -> bool {
        self.moves_by(g, &self.calls.pre_ai, &self.calls.ai, n.who_am_i.get())
    }
    fn post_ai(&self, g: &Game, n: &Npc) {
        self.call(g, &self.calls.post_ai, (n.who_am_i.get(),));
    }
    fn spawn_chance(&self, g: &Game, p: &Player, x: i32, y: i32) -> Option<f32> {
        self.call(g, &self.calls.spawn_chance, (p.who_am_i.get(), x, y))
    }
    fn npc_hit(&self, g: &Game, n: &Npc, direction: i32, damage: i32) {
        self.call(g, &self.calls.npc_hit, (n.who_am_i.get(), direction, damage));
    }
    fn npc_hit_player(&self, g: &Game, n: &Npc, p: &Player) {
        self.call(g, &self.calls.npc_hit_player, (n.who_am_i.get(), p.who_am_i.get()));
    }
    fn npc_kill(&self, g: &Game, n: &Npc) -> bool {
        self.asks(g, &self.calls.npc_kill, (n.who_am_i.get(),))
    }
    fn arrives(&self, g: &Game) -> Option<bool> {
        self.call(g, &self.calls.arrives, ()).map(|v| v != 0)
    }
    fn chat(&self, g: &Game, n: &Npc) -> Option<String> {
        g.mods.npcs.talk.take();
        self.call(g, &self.calls.chat, (n.who_am_i.get(),))?;
        g.mods.npcs.talk.take()
    }
    fn world_tick(&self, g: &Game) {
        self.call(g, &self.calls.world_tick, ());
    }
    fn tile_tick(&self, g: &Game, x: i32, y: i32) {
        self.call(g, &self.calls.tile_tick, (x, y));
    }
    fn tile_may(&self, g: &Game, x: i32, y: i32, [kind, style, way, other]: [i32; 4]) -> bool {
        self.asks(g, &self.calls.tile_may, (x, y, kind, style, way, other))
    }
    fn tile_placed(&self, g: &Game, x: i32, y: i32, [kind, style, way, other]: [i32; 4]) {
        self.call(g, &self.calls.tile_placed, (x, y, kind, style, way, other));
    }
    fn tile_laid(&self, g: &Game, x: i32, y: i32) -> bool {
        self.call(g, &self.calls.tile_laid, (x, y)).is_some_and(|v| v != 0)
    }
    fn shift_click(&self, g: &Game, p: &Player, context: i32, slot: i32) -> bool {
        self.call(g, &self.calls.shift_click, (p.who_am_i.get(), context, slot)).is_some_and(|v| v != 0)
    }
    fn world_save(&self, g: &Game) {
        self.call(g, &self.calls.world_save, ());
    }
    fn tile_use(&self, g: &Game, p: &Player, x: i32, y: i32) -> bool {
        self.call(g, &self.calls.tile_use, (p.who_am_i.get(), x, y)).is_some_and(|v| v != 0)
    }
    fn tile_break(&self, g: &Game, x: i32, y: i32) {
        self.call(g, &self.calls.tile_break, (x, y));
    }
    fn tile_hit(&self, g: &Game, x: i32, y: i32, how: i32) -> i32 {
        self.call(g, &self.calls.tile_hit, (x, y, how)).unwrap_or(how)
    }
    fn sees_tiles(&self) -> bool {
        self.calls.tile_near.is_some()
    }
    fn tile_near(&self, g: &Game, x: i32, y: i32, seen: bool) {
        self.call(g, &self.calls.tile_near, (x, y, seen as i32));
    }
    fn item_range(&self, g: &Game, p: &Player, slot: i32, range: i32) -> i32 {
        self.call(g, &self.calls.item_range, (p.who_am_i.get(), slot, range)).unwrap_or(range)
    }
    fn item_pull(&self, g: &Game, p: &Player, slot: i32) -> bool {
        self.asks(g, &self.calls.item_pull, (p.who_am_i.get(), slot))
    }
    fn item_pickup(&self, g: &Game, p: &Player, slot: i32) -> bool {
        self.asks(g, &self.calls.item_pickup, (p.who_am_i.get(), slot))
    }
    fn item_tick(&self, g: &Game, slot: i32) {
        self.call(g, &self.calls.item_tick, (slot,));
    }
    fn player_start(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_start, (p.who_am_i.get(),));
    }
    fn player_save(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_save, (p.who_am_i.get(),));
    }
    fn player_enter(&self, g: &Game, p: &Player) {
        // A mod goes through the whole world here, and nobody plays yet.
        self.call_for(LONGEST_GENERATE, g, &self.calls.player_enter, (p.who_am_i.get(),));
    }
    fn item_equip(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.item_equip, (p.who_am_i.get(),));
    }
    fn set_equip(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.set_equip, (p.who_am_i.get(),));
    }
    fn player_tick(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_tick, (p.who_am_i.get(),));
    }
    fn player_hurt(&self, g: &Game, p: &Player, damage: i32, direction: i32) -> i32 {
        self.call(g, &self.calls.player_hurt, (p.who_am_i.get(), damage, direction)).unwrap_or(damage)
    }
    fn player_dies(&self, g: &Game, p: &Player) -> bool {
        self.asks(g, &self.calls.player_dies, (p.who_am_i.get(),))
    }
    fn uses_ammo(&self, g: &Game, p: &Player) -> bool {
        self.asks(g, &self.calls.uses_ammo, (p.who_am_i.get(),))
    }
    fn uses_up(&self, g: &Game, p: &Player, at: i32) -> bool {
        self.asks(g, &self.calls.uses_up, (p.who_am_i.get(), at))
    }
    fn use_speed(&self, g: &Game, p: &Player) -> f32 {
        self.call(g, &self.calls.use_speed, (p.who_am_i.get(),)).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0)
    }
    fn use_style(&self, g: &Game, p: &Player, hold: bool) {
        self.call(g, &self.calls.use_style, (p.who_am_i.get(), hold as i32));
    }
    fn blade(&self, g: &Game, p: &Player, [x, y, w, h]: [i32; 4]) {
        self.call(g, &self.calls.blade, (p.who_am_i.get(), x, y, w, h));
    }
    fn may_strike(&self, g: &Game, p: &Player, n: &Npc) -> bool {
        self.asks(g, &self.calls.may_strike, (p.who_am_i.get(), n.who_am_i.get()))
    }
    fn can_open(&self, g: &Game, p: &Player, at: i32) -> bool {
        self.call(g, &self.calls.can_open, (p.who_am_i.get(), at)).is_some_and(|v| v != 0)
    }
    fn open(&self, g: &Game, p: &Player, at: i32) -> bool {
        self.asks(g, &self.calls.open, (p.who_am_i.get(), at))
    }
    fn tile_wire(&self, g: &Game, x: i32, y: i32) -> Option<()> {
        self.call(g, &self.calls.tile_wire, (x, y))
    }
    fn tile_explodes(&self, g: &Game, x: i32, y: i32) -> bool {
        self.asks(g, &self.calls.tile_explodes, (x, y))
    }
    fn npc_born(&self, g: &Game, n: &Npc) {
        self.call(g, &self.calls.npc_born, (n.who_am_i.get(),));
    }
    fn npc_scaled(&self, g: &Game, n: &Npc, players: i32, balance: f32, boss: f32) {
        self.call(g, &self.calls.npc_scaled, (n.who_am_i.get(), players, balance, boss));
    }
    fn struck(&self, g: &Game, n: &Npc, projectile: i32, player: i32, damage: i32) -> i32 {
        let h = g.mods.hit.get();
        self.call(g, &self.calls.struck, (n.who_am_i.get(), projectile, player, damage, h.knock_back, h.direction, h.crit as i32)).unwrap_or(damage)
    }
    fn hurts(&self, g: &Game, p: &Player, npc: i32, projectile: i32, damage: i32, direction: i32, cooldown: i32, dodgeable: bool) -> Option<i32> {
        let d = self.call(g, &self.calls.hurts, (p.who_am_i.get(), npc, projectile, damage, direction, cooldown, dodgeable as i32)).unwrap_or(damage);
        (d != i32::MIN).then_some(d)
    }
    fn dodges(&self, g: &Game, p: &Player, damage: i32, direction: i32) -> bool {
        self.call(g, &self.calls.dodges, (p.who_am_i.get(), damage, direction)).is_some_and(|v| v != 0)
    }
    fn was_hurt(&self, g: &Game, p: &Player, damage: i32, direction: i32, cooldown: i32, after: bool) {
        self.call(g, &self.calls.was_hurt, (p.who_am_i.get(), damage, direction, cooldown, after as i32));
    }
    fn player_died(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_died, (p.who_am_i.get(),));
    }
    fn weapon_damage(&self, g: &Game, p: &Player, at: i32, damage: f32) -> f32 {
        self.call(g, &self.calls.weapon_damage, (p.who_am_i.get(), at, damage)).filter(|v| v.is_finite()).unwrap_or(damage)
    }
    fn weapon_crit(&self, g: &Game, p: &Player, at: i32, crit: f32) -> f32 {
        self.call(g, &self.calls.weapon_crit, (p.who_am_i.get(), at, crit)).filter(|v| v.is_finite()).unwrap_or(crit)
    }
    fn can_use(&self, g: &Game, p: &Player, _: &Item) -> bool {
        self.asks(g, &self.calls.can_use, (p.who_am_i.get(),))
    }
    fn use_item(&self, g: &Game, p: &Player, _: &Item) {
        self.call(g, &self.calls.use_item, (p.who_am_i.get(),));
    }
    fn hold(&self, g: &Game, p: &Player, _: &Item) {
        self.call(g, &self.calls.hold, (p.who_am_i.get(),));
    }
    fn shoot(&self, g: &Game, p: &Player, _: &Item, s: Shot) -> bool {
        self.asks(g, &self.calls.shoot, (p.who_am_i.get(), s.at.x, s.at.y, s.speed.x, s.speed.y, s.kind, s.damage, s.knock_back))
    }
    fn item_hit_npc(&self, g: &Game, p: &Player, _: &Item, n: &Npc, damage: i32, knock_back: f32, crit: bool) {
        self.call(g, &self.calls.item_hit_npc, (p.who_am_i.get(), n.who_am_i.get(), damage, knock_back, crit as i32));
    }
    fn projectile_pre_ai(&self, g: &Game, p: &Projectile) -> bool {
        self.moves_by(g, &self.calls.projectile_pre_ai, &self.calls.projectile_ai, p.who_am_i.get())
    }
    fn projectile_post_ai(&self, g: &Game, p: &Projectile) {
        self.call(g, &self.calls.projectile_post_ai, (p.who_am_i.get(),));
    }
    fn kill(&self, g: &Game, p: &Projectile) -> bool {
        self.asks(g, &self.calls.kill, (p.who_am_i.get(),))
    }
    fn moves(&self, g: &Game, p: &Projectile) -> bool {
        self.asks(g, &self.calls.projectile_moves, (p.who_am_i.get(),))
    }
    fn may_leave(&self, g: &Game, n: &Npc) -> bool {
        self.asks(g, &self.calls.may_leave, (n.who_am_i.get(),))
    }
    fn may_die(&self, g: &Game, n: &Npc) -> bool {
        self.asks(g, &self.calls.may_die, (n.who_am_i.get(),))
    }
    fn npc_frame(&self, g: &Game, n: &Npc) -> bool {
        self.call(g, &self.calls.npc_frame, (n.who_am_i.get(),)).is_some()
    }
    fn npc_regen(&self, g: &Game, n: &Npc, damage: i32) -> i32 {
        self.call(g, &self.calls.npc_regen, (n.who_am_i.get(), damage)).unwrap_or(damage)
    }
    fn player_bad_regen(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_bad_regen, (p.who_am_i.get(),));
    }
    fn player_regen(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_regen, (p.who_am_i.get(),));
    }
    fn player_natural_regen(&self, g: &Game, p: &Player, regen: f32) -> f32 {
        self.call(g, &self.calls.player_natural_regen, (p.who_am_i.get(), regen)).filter(|r| r.is_finite()).unwrap_or(regen)
    }
    fn contact(&self, g: &Game, p: &Projectile) -> bool {
        self.calls.contact.is_some() && self.asks(g, &self.calls.contact, (p.who_am_i.get(),))
    }
    fn can_damage(&self, g: &Game, p: &Projectile) -> bool {
        self.asks(g, &self.calls.can_damage, (p.who_am_i.get(),))
    }
    fn can_hit_npc(&self, g: &Game, p: &Projectile, n: i32) -> bool {
        self.asks(g, &self.calls.can_hit_npc, (p.who_am_i.get(), n))
    }
    fn can_hit_player(&self, g: &Game, p: &Projectile, who: i32) -> bool {
        self.asks(g, &self.calls.can_hit_player, (p.who_am_i.get(), who))
    }
    fn meets(&self, g: &Game, p: &Projectile, [a, b, c, d]: [i32; 4], [e, f, h, i]: [i32; 4]) -> Option<bool> {
        self.call(g, &self.calls.meets, (p.who_am_i.get(), a, b, c, d, e, f, h, i)).filter(|v| *v >= 0).map(|v| v != 0)
    }
    fn damages(&self, g: &Game, p: &Projectile, n: &Npc, damage: i32) -> i32 {
        let h = g.mods.hit.get();
        self.call(g, &self.calls.damages, (p.who_am_i.get(), n.who_am_i.get(), damage, h.knock_back, h.direction, h.crit as i32)).unwrap_or(damage)
    }
    fn npc_can_hit(&self, g: &Game, n: &Npc, p: &Player) -> bool {
        self.asks(g, &self.calls.npc_can_hit, (n.who_am_i.get(), p.who_am_i.get()))
    }
    fn alt_use(&self, g: &Game, p: &Player, _: &Item) -> bool {
        self.call(g, &self.calls.alt_use, (p.who_am_i.get(),)).is_some_and(|v| v != 0)
    }
    fn collide(&self, g: &Game, p: &Projectile, before: Vector2) -> bool {
        self.asks(g, &self.calls.collide, (p.who_am_i.get(), before.x, before.y))
    }
    fn projectile_hit_npc(&self, g: &Game, p: &Projectile, n: &Npc, damage: i32, knock_back: f32, crit: bool) {
        self.call(g, &self.calls.projectile_hit_npc, (p.who_am_i.get(), n.who_am_i.get(), damage, knock_back, crit as i32));
    }
    fn projectile_hit_player(&self, g: &Game, p: &Projectile, who: &Player) {
        self.call(g, &self.calls.projectile_hit_player, (p.who_am_i.get(), who.who_am_i.get()));
    }
    fn player_buff(&self, g: &Game, p: &Player, slot: i32) {
        self.call(g, &self.calls.player_buff, (p.who_am_i.get(), slot));
    }
    fn npc_buff(&self, g: &Game, n: &Npc, slot: i32) {
        self.call(g, &self.calls.npc_buff, (n.who_am_i.get(), slot));
    }
}

#[test]
fn names_are_plain() {
    assert_eq!(plain("_ZN12calamity_mod9some_call17h0123456789abcdefE"), "some_call");
    assert_eq!(plain("_RNvCs1a2b3c_12calamity_mod9some_call"), "some_call");
    assert_eq!(plain("_RNvCs1a2b3c_7___rustc12___rust_abort"), "rust_abort");
    assert_eq!(plain("world_step"), "world_step");
}
