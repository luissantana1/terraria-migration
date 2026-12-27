//! 14-0: a mod's module in WASM. It sees only what is linked here.
//!
//! The game may call a module that is waiting for the game (a mod's AI hits an NPC, whose hook is the same mod's): `Shared::inside` is the way in then,
//! since the store itself is lent out. A module that fails or does not come back is switched off, the game goes on with vanilla's code.

use super::trial::{ai, Direct, Tiles};
use super::NpcHooks;
use crate::game::Game;
use crate::state::npc;
use ai::{Npc, World};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use trs_worldgen::rt::Ref;
use wasmtime::{AsContext as _, AsContextMut, Caller, Config, Engine, Instance, Linker, Memory, Store, TypedFunc};

/// The clock that ends a call which does not come back.
const BEAT: Duration = Duration::from_millis(10);
const LONGEST_BEATS: u64 = 100;

struct Shared {
    /// The module's call that waits for the game now.
    inside: Cell<*mut Caller<'static, Now>>,
    off: Cell<bool>,
}

/// What the module's calls are about.
struct Now {
    game: *const Game,
    npc: Ref<npc::Object>,
    shared: Rc<Shared>,
}

impl Now {
    fn game(&self) -> &Game {
        // Set by `Ai::call` from a reference that lives as long as the call; the module can only ask during it.
        unsafe { &*self.game }
    }
}

pub struct Module {
    store: Rc<RefCell<Store<Now>>>,
    instance: Instance,
    shared: Rc<Shared>,
}

/// The cause, without the list of the module's calls.
fn said(e: wasmtime::Error) -> String {
    e.root_cause().to_string()
}

/// Runs a part of the game that may call the module again.
fn waiting<R>(mut c: Caller<'_, Now>, f: impl FnOnce(&Game) -> R) -> R {
    struct Back(Rc<Shared>, *mut Caller<'static, Now>);
    impl Drop for Back {
        fn drop(&mut self) {
            self.0.inside.set(self.1);
        }
    }
    let (shared, game) = (c.data().shared.clone(), c.data().game);
    let _back = Back(shared.clone(), shared.inside.replace((&raw mut c).cast()));
    // As in `Now::game`. `c` is not used here until `_back` has put the old way in back.
    f(unsafe { &*game })
}

impl Module {
    pub fn load(bytes: &[u8]) -> Result<Module, String> {
        let engine = Engine::new(Config::new().epoch_interruption(true)).map_err(said)?;
        let beat = engine.weak();
        std::thread::spawn(move || {
            while let Some(e) = beat.upgrade() {
                e.increment_epoch();
                drop(e);
                std::thread::sleep(BEAT);
            }
        });
        let module = wasmtime::Module::new(&engine, bytes).map_err(said)?;
        let mut l: Linker<Now> = Linker::new(&engine);
        let field = |f: i32| if (0..ai::FIELDS as i32).contains(&f) { Ok(f as usize) } else { Err(wasmtime::Error::msg(format!("an NPC has no field {f}"))) };
        l.func_wrap("game", "get", move |c: Caller<'_, Now>, f: i32| Ok(Direct(c.data().game(), &c.data().npc).get(field(f)?))).map_err(said)?;
        l.func_wrap("game", "set", move |c: Caller<'_, Now>, f: i32, v: f32| Ok(Direct(c.data().game(), &c.data().npc).set(field(f)?, v))).map_err(said)?;
        l.func_wrap("game", "solid", |c: Caller<'_, Now>, x: i32, y: i32| Tiles(c.data().game()).solid(x, y) as i32).map_err(said)?;
        l.func_wrap("game", "random", |c: Caller<'_, Now>, below: i32| Tiles(c.data().game()).random(below.max(0))).map_err(said)?;
        l.func_wrap("game", "shoot", |c: Caller<'_, Now>, x: f32, y: f32, speed_x: f32, speed_y: f32| waiting(c, |g| Tiles(g).shoot(x, y, speed_x, speed_y))).map_err(said)?;
        l.func_wrap("game", "run_ai", |c: Caller<'_, Now>, i: i32| {
            waiting(c, |g| super::pre_ai(g, g.main.npc.get().at(i.clamp(0, 199) as usize).get()) as i32)
        })
        .map_err(said)?;
        let shared = Rc::new(Shared { inside: Cell::new(std::ptr::null_mut()), off: Cell::new(false) });
        let mut store = Store::new(&engine, Now { game: std::ptr::null(), npc: Ref::default(), shared: shared.clone() });
        store.set_epoch_deadline(LONGEST_BEATS);
        let instance = l.instantiate(&mut store, &module).map_err(said)?;
        Ok(Module { store: Rc::new(RefCell::new(store)), instance, shared })
    }

    /// The AI in one of the module's functions. `copied`: the NPC's numbers lie in the module's memory during the call.
    pub fn ai(&self, function: &str, copied: bool) -> Result<Ai, String> {
        let mut s = self.store.borrow_mut();
        let run = self.instance.get_typed_func::<(), ()>(&mut *s, function).map_err(said)?;
        let copy = if copied {
            let memory = self.instance.get_memory(&mut *s, "memory").ok_or("the module has no memory")?;
            let at = self.instance.get_typed_func::<(), i32>(&mut *s, "copy_at").and_then(|f| f.call(&mut *s, ())).map_err(said)?;
            Some((memory, at as u32 as usize))
        } else {
            None
        };
        Ok(Ai { store: self.store.clone(), shared: self.shared.clone(), run, copy, name: function.to_string() })
    }
}

pub struct Ai {
    store: Rc<RefCell<Store<Now>>>,
    shared: Rc<Shared>,
    run: TypedFunc<(), ()>,
    copy: Option<(Memory, usize)>,
    name: String,
}

type Copy = [u8; ai::FIELDS * 4];

impl Ai {
    fn call(&self, mut c: impl AsContextMut<Data = Now>, g: &Game, n: &Ref<npc::Object>) -> Result<(), wasmtime::Error> {
        c.as_context_mut().set_epoch_deadline(LONGEST_BEATS);
        let (game, npc) = {
            let mut s = c.as_context_mut();
            let now = s.data_mut();
            (std::mem::replace(&mut now.game, g), std::mem::replace(&mut now.npc, n.clone()))
        };
        let mut direct = Direct(g, n);
        let mut held: Copy = [0; ai::FIELDS * 4];
        let mut went = Ok(());
        if let Some((m, at)) = &self.copy {
            // A call around this one has its own copy at the same place.
            went = went.and(m.read(c.as_context(), *at, &mut held).map_err(Into::into));
            let mut b: Copy = [0; ai::FIELDS * 4];
            (0..ai::FIELDS).for_each(|f| b[f * 4..f * 4 + 4].copy_from_slice(&direct.get(f).to_le_bytes()));
            went = went.and(m.write(c.as_context_mut(), *at, &b).map_err(Into::into));
        }
        went = went.and_then(|_| self.run.call(c.as_context_mut(), ()));
        if let Some((m, at)) = &self.copy {
            let mut b: Copy = [0; ai::FIELDS * 4];
            if went.is_ok() {
                went = m.read(c.as_context(), *at, &mut b).map_err(Into::into);
                ai::CHANGED.iter().for_each(|f| direct.set(*f, f32::from_le_bytes(b[f * 4..f * 4 + 4].try_into().unwrap())));
            }
            let _ = m.write(c.as_context_mut(), *at, &held);
        }
        let mut s = c.as_context_mut();
        let now = s.data_mut();
        (now.game, now.npc) = (game, npc);
        went
    }
}

impl NpcHooks for Ai {
    fn pre_ai(&self, g: &Game, n: &Ref<npc::Object>) -> bool {
        if self.shared.off.get() {
            return true;
        }
        let inside = self.shared.inside.get();
        let went = if inside.is_null() {
            self.call(&mut *self.store.borrow_mut(), g, n)
        } else {
            // Set by `waiting`, which holds the caller for as long as this is set and does not touch it meanwhile.
            self.call(unsafe { &mut *inside }, g, n)
        };
        if let Err(e) = went {
            eprintln!("[MODS] {} failed and is switched off: {}", self.name, said(e));
            self.shared.off.set(true);
            return true;
        }
        false
    }
}
