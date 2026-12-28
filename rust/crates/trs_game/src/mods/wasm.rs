//! Plan 82, 14c-1: a mod's code, `mod.wasm`. It sees only what is linked here (`reach`), and the game finds its functions by their names (`FUNCTIONS`;
//! `rust/mods/api` is what they are written with).
//!
//! The game may call a module that is waiting for the game (its projectile hits an NPC, whose hook is the same mod's): `Shared::inside` is the way in
//! then, since the store itself is lent out. A module that fails or does not come back is switched off, the game goes on with vanilla's code.

use super::hooks::{Hooks, Item, Npc, Of, Player, Projectile, Shot};
use super::load::What;
use super::reach::{self, numbers::names};
use crate::game::Game;
use crate::state::{buff_id, item_id, npcid, projectile_id, tile_id, wall_id};
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;
use terraria_rs::item::modded::DrawnWhat;
use trs_worldgen::vals::Vector2;
use wasmtime::{AsContextMut, Caller, Config, Engine, ExternType, Instance, Linker, Store, StoreLimits, StoreLimitsBuilder, TypedFunc, ValType, WasmParams, WasmResults};

/// The clock that ends a call which does not come back: after a second.
const BEAT: Duration = Duration::from_millis(10);
const LONGEST_BEATS: u64 = 100;
/// `world_generate` may take a minute: nobody plays yet.
const LONGEST_GENERATE: u64 = 6000;
/// Of one mod. More is refused, as on a computer that has no more.
const MEMORY: usize = 256 << 20;

/// One for all mods, with its clock; both start with the first mod that has code.
fn engine() -> Result<&'static Engine, String> {
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    let e = ENGINE.get_or_init(|| {
        let engine = Engine::new(Config::new().epoch_interruption(true)).map_err(said)?;
        let beat = engine.clone();
        std::thread::Builder::new().name("mods' clock".into()).spawn(move || loop {
            std::thread::sleep(BEAT);
            beat.increment_epoch();
        }).map_err(|e| e.to_string())?;
        Ok(engine)
    });
    e.as_ref().map_err(String::clone)
}

/// The cause, without the list of the module's calls.
fn said(e: wasmtime::Error) -> String {
    e.root_cause().to_string()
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
}

struct Now {
    /// Null while no hook runs.
    game: *const Game,
    /// The mod's name.
    of: String,
    shared: Rc<Shared>,
    limits: StoreLimits,
}

impl Now {
    fn game(&self) -> Result<&Game, wasmtime::Error> {
        // SAFETY: set by `Module::call` from a reference that lives as long as the call; the module can only ask during it.
        unsafe { self.game.as_ref() }.ok_or_else(|| wasmtime::Error::msg("asked for the game before there is one"))
    }
}

/// Runs a part of the game that may call the module again.
fn waiting<R>(mut c: Caller<'_, Now>, f: impl FnOnce(&Game) -> Result<R, String>) -> Result<R, wasmtime::Error> {
    struct Back(Rc<Shared>, *mut Caller<'static, Now>);
    impl Drop for Back {
        fn drop(&mut self) {
            self.0.inside.set(self.1);
        }
    }
    let (shared, game) = (c.data().shared.clone(), c.data().game()? as *const Game);
    let _back = Back(shared.clone(), shared.inside.replace((&raw mut c).cast()));
    // SAFETY: as in `Now::game`. `c` is not used here until `_back` has put the old way in back.
    f(unsafe { &*game }).map_err(wasmtime::Error::msg)
}

/// A text in the module's memory.
fn text(c: &mut Caller<'_, Now>, at: i32, len: i32) -> Result<String, wasmtime::Error> {
    let memory = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
    let at = at as u32 as usize;
    let b = memory.data(&*c).get(at..at.saturating_add(len.clamp(0, 4096) as usize)).ok_or_else(|| wasmtime::Error::msg("a text outside the memory"))?;
    Ok(String::from_utf8_lossy(b).into_owned())
}

/// Any bytes of the module's memory; at most a message's worth.
fn bytes(c: &mut Caller<'_, Now>, at: i32, len: i32) -> Result<Vec<u8>, wasmtime::Error> {
    let memory = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
    let (at, len) = (at as u32 as usize, len as u32 as usize);
    let b = memory.data(&*c).get(at..at.saturating_add(len)).filter(|_| len <= super::wire::LONGEST);
    b.map(<[u8]>::to_vec).ok_or_else(|| wasmtime::Error::msg("bytes outside the memory, or too many"))
}

/// The number of a thing by its name, the mod's own first.
fn number(g: &Game, of: &str, what: i32, name: &str) -> Result<i32, String> {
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
        set |c, what: i32, slot: i32, field: i32, v: f64| reach::value(c.data().game()?, what, slot, field, Some(v)).map(drop).map_err(no);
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
            let memory = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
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
            let memory = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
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
            super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [scale, scale], color, DrawnWhat::Text(t)).map_err(no)
        };
        draw_box |c, place: i32, id: i32, x: f32, y: f32, width: f32, height: f32, color: i32| super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [width, height], color, DrawnWhat::Box).map_err(no);
        draw_picture |c, place: i32, id: i32, x: f32, y: f32, scale: f32, color: i32, at: i32, len: i32| {
            let t = text(&mut c, at, len)?;
            super::show::draw(c.data().game()?, &c.data().of, place, id, [x, y], [scale, scale], color, DrawnWhat::Picture(t)).map_err(no)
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
            let memory = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmtime::Error::msg("the module has no memory"))?;
            memory.write(&mut c, at as u32 as usize, &name.as_bytes()[..name.len().min(most.max(0) as usize)]).map_err(|_| wasmtime::Error::msg("a text outside the memory"))?;
            wasmtime::Result::Ok(name.len() as i32)
        };
        in_biome |c, player: i32, at: i32, len: i32| {
            let name = own_mark(&c.data().of.clone(), &text(&mut c, at, len)?);
            let g = c.data().game()?;
            reach::a_player(g, player).map(|p| super::biomes::in_biome(g, &p, &name) as i32).map_err(no)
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
            commands: Vec<TypedFunc<(i32,), ()>>,
            names: Vec<String>,
            talks: Vec<(String, TypedFunc<(i32, i32), ()>)>,
        }
        const FUNCTIONS: &[(Of, &str, &str)] = &[$((Of::$of, $end, $form)),*];
        impl Calls {
            fn put(&mut self, i: &Instance, s: &mut Store<Now>, e: &Export) -> Result<(), wasmtime::Error> {
                $(if e.of == Of::$of && e.end == $end {
                    self.$field = Some(i.get_typed_func(s, &e.name)?);
                    return Ok(());
                })*
                if let Some(n) = e.name.strip_prefix("command_") {
                    self.commands.push(i.get_typed_func(s, &e.name)?);
                    self.names.push(n.to_string());
                } else if let Some(n) = e.name.strip_prefix("talk_") {
                    self.talks.push((n.to_string(), i.get_typed_func(s, &e.name)?));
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
    world_spawn World "spawn" ">i" () i32;
    spawn_rate Player "spawn_rate" "i>f" (i32) f32;
    spawn_most Player "spawn_most" "i>f" (i32) f32;
    draw Player "draw" "i>" (i32) ();
    click Player "click" "iii>" (i32, i32, i32) ();
    message Player "message" "ii>" (i32, i32) ();
    tile_tick Tile "tick" "ii>" (i32, i32) ();
    tile_use Tile "use" "iii>i" (i32, i32, i32) i32;
    tile_break Tile "break" "ii>" (i32, i32) ();
    tile_hit Tile "struck" "iii>i" (i32, i32, i32) i32;
    tile_near Tile "near" "iii>" (i32, i32, i32) ();
    item_tick Item "tick" "i>" (i32) ();
    item_equip Item "equip" "i>" (i32) ();
    set_equip Set "equip" "i>" (i32) ();
    player_tick Player "tick" "i>" (i32) ();
    player_start Player "start" "i>" (i32) ();
    player_enter Player "enter" "i>" (i32) ();
    player_hurt Player "hurt" "iii>i" (i32, i32, i32) i32;
    player_dies Player "die" "i>i" (i32) i32;
}

impl Code {
    /// Compiles a module; whether it asks for something the game has not is said here.
    /// `ready`: the file where the compiled one is kept for the next start. A larger mod takes seconds to compile.
    pub fn read(bytes: &[u8], ready: &Path) -> Result<Code, String> {
        let mut h = std::hash::DefaultHasher::new();
        bytes.hash(&mut h);
        let print = h.finish().to_le_bytes();
        let kept = std::fs::read(ready).ok().filter(|b| b.starts_with(&print));
        // SAFETY: `ready` lies in the game's own folder, not in the mod's, and was written below from what this program has compiled; one of another
        // version of the game or of another computer is refused by its head.
        let m = match kept.and_then(|b| unsafe { wasmtime::Module::deserialize(engine().ok()?, &b[8..]) }.ok()) {
            Some(m) => m,
            None => {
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
            if let Some(form) = [("command_", "i>"), ("talk_", "ii>")].iter().find(|s| e.name().starts_with(s.0)).map(|s| s.1) {
                if found != form {
                    return Err(format!("the function {}: it is {found} and must be {form} (i: i32, f: f32, after > the answer)", e.name()));
                }
                all.push(Export { name: e.name().to_string(), of: Of::Player, kind: None, end: "" });
                continue;
            }
            let starts = [("item_", Of::Item), ("projectile_", Of::Projectile), ("buff_", Of::Buff), ("npc_", Of::Npc), ("world_", Of::World), ("tile_", Of::Tile), ("set_", Of::Set), ("player_", Of::Player)];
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
        let shared = Rc::new(Shared { inside: Cell::new(std::ptr::null_mut()), off: Cell::new(false) });
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).build();
        let mut store = Store::new(engine()?, Now { game: std::ptr::null(), of: of.to_string(), shared: shared.clone(), limits });
        store.limiter(|n| &mut n.limits);
        store.set_epoch_deadline(LONGEST_BEATS);
        let instance = linker().and_then(|l| l.instantiate(&mut store, &self.0)).map_err(said)?;
        // What a library of Rust has to do first, if anything.
        if let Ok(f) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
            f.call(&mut store, ()).map_err(said)?;
        }
        let mut things: Vec<(Of, Option<i32>, Calls)> = vec![];
        for e in exports {
            let n = things.iter().position(|t| (t.0, t.1) == (e.of, e.kind)).unwrap_or_else(|| {
                things.push((e.of, e.kind, Calls::default()));
                things.len() - 1
            });
            things[n].2.put(&instance, &mut store, e).map_err(said)?;
        }
        let store = Rc::new(RefCell::new(store));
        Ok(things.into_iter().map(|(of_, kind, calls)| (of_, kind, Rc::new(Module { store: store.clone(), shared: shared.clone(), of: of.to_string(), calls }) as Rc<dyn Hooks>)).collect())
    }
}

/// What a module does with one kind of thing.
struct Module {
    store: Rc<RefCell<Store<Now>>>,
    shared: Rc<Shared>,
    of: String,
    calls: Calls,
}

impl Module {
    fn call<P: WasmParams, R: WasmResults>(&self, g: &Game, f: &Option<TypedFunc<P, R>>, with: P) -> Option<R> {
        self.call_for(LONGEST_BEATS, g, f, with)
    }
    fn call_for<P: WasmParams, R: WasmResults>(&self, beats: u64, g: &Game, f: &Option<TypedFunc<P, R>>, with: P) -> Option<R> {
        let f = f.as_ref()?;
        if self.shared.off.get() {
            return None;
        }
        fn run<P: WasmParams, R: WasmResults>(mut c: impl AsContextMut<Data = Now>, beats: u64, g: &Game, f: &TypedFunc<P, R>, with: P) -> Result<R, wasmtime::Error> {
            c.as_context_mut().set_epoch_deadline(beats);
            let before = std::mem::replace(&mut c.as_context_mut().data_mut().game, g);
            let r = f.call(c.as_context_mut(), with);
            c.as_context_mut().data_mut().game = before;
            r
        }
        let began = g.mods.share.begin();
        let inside = self.shared.inside.get();
        let went = if inside.is_null() {
            run(&mut *self.store.borrow_mut(), beats, g, f, with)
        } else {
            // SAFETY: set by `waiting`, which holds the caller for as long as this is set and does not touch it meanwhile.
            run(unsafe { &mut *inside }, beats, g, f, with)
        };
        g.mods.share.end(&self.of, began);
        went.map_err(|e| {
            // A call inside another one of the same mod may have failed first.
            if !self.shared.off.replace(true) {
                g.mods.failed.borrow_mut().push(self.of.clone());
                super::tell(g, format!("The mod {} failed and is switched off until the next start: {}", self.of, said(e)));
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
    fn moves(&self, g: &Game, pre: &Option<TypedFunc<(i32,), i32>>, ai: &Option<TypedFunc<(i32,), ()>>, who: i32) -> bool {
        self.asks(g, pre, (who,)) && self.call(g, ai, (who,)).is_none()
    }
}

impl Hooks for Module {
    fn name(&self) -> &str {
        &self.of
    }
    fn world_generate(&self, g: &Game) {
        self.call_for(LONGEST_GENERATE, g, &self.calls.world_generate, ());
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
        self.call(g, &self.calls.draw, (p.who_am_i.get(),));
    }
    fn click(&self, g: &Game, p: &Player, id: i32, button: i32) {
        self.call(g, &self.calls.click, (p.who_am_i.get(), id, button));
    }
    fn message(&self, g: &Game, from: i32, what: &[u8]) {
        self.hears(g, &self.calls.message, (from, what.len() as i32), what);
    }
    fn commands(&self) -> &[String] {
        &self.calls.names
    }
    fn command(&self, g: &Game, p: &Player, name: &str, rest: &str) {
        if let Some(n) = self.calls.names.iter().position(|c| c == name) {
            self.hears(g, &Some(self.calls.commands[n].clone()), (p.who_am_i.get(),), rest.as_bytes());
        }
    }
    fn talk(&self, g: &Game, p: &Player, n: &Npc, name: &str) {
        if let Some((_, f)) = self.calls.talks.iter().find(|t| t.0 == name) {
            self.call(g, &Some(f.clone()), (p.who_am_i.get(), n.who_am_i.get()));
        }
    }
    fn pre_ai(&self, g: &Game, n: &Npc) -> bool {
        self.moves(g, &self.calls.pre_ai, &self.calls.ai, n.who_am_i.get())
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
    fn item_tick(&self, g: &Game, slot: i32) {
        self.call(g, &self.calls.item_tick, (slot,));
    }
    fn player_start(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_start, (p.who_am_i.get(),));
    }
    fn player_enter(&self, g: &Game, p: &Player) {
        self.call(g, &self.calls.player_enter, (p.who_am_i.get(),));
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
        self.moves(g, &self.calls.projectile_pre_ai, &self.calls.projectile_ai, p.who_am_i.get())
    }
    fn projectile_post_ai(&self, g: &Game, p: &Projectile) {
        self.call(g, &self.calls.projectile_post_ai, (p.who_am_i.get(),));
    }
    fn kill(&self, g: &Game, p: &Projectile) -> bool {
        self.asks(g, &self.calls.kill, (p.who_am_i.get(),))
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
