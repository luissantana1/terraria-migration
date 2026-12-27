//! 14-0: what can go wrong with a mod in WASM. The module is the test mod's (tools/mod-trial.sh builds it).
#![cfg(feature = "wasm")]

use std::rc::Rc;
use trs_game::game::Game;
use trs_game::mods::{pre_ai, wasm::Module, Table};
use trs_game::state::npc;
use trs_worldgen::rt::{Arr, Ref};

/// Two NPCs, the first of the kind 1 with `first` as its AI, the second of the kind 2 with `second`.
fn game(first: (&str, bool), second: (&str, bool)) -> Game {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/mods/wasm32-unknown-unknown/release/walker.wasm");
    let m = Module::load(&std::fs::read(file).expect("tools/mod-trial.sh builds the module")).unwrap();
    let g = Game::new(100, 100);
    g.main.npc.set(Arr::from_vec((0..200).map(|_| Ref::new(npc::Object::default())).collect()));
    g.main.player.set(Arr::from_vec((0..256).map(|_| Ref::new(Default::default())).collect()));
    (0..2).for_each(|i| {
        let n = g.main.npc.get().at(i).get();
        n.type_.set(i as i32 + 1);
        n.ai.set(Arr::new(4));
    });
    g.mods.freeze(Table { npcs: vec![vec![], vec![Rc::new(m.ai(first.0, first.1).unwrap())], vec![Rc::new(m.ai(second.0, second.1).unwrap())]] });
    g
}

fn at(g: &Game, i: usize) -> Ref<npc::Object> {
    g.main.npc.get().at(i).get()
}

fn timer(g: &Game, i: usize) -> f32 {
    at(g, i).ai.get().at(0).get()
}

#[test]
fn a_module_that_fails_or_hangs_is_switched_off() {
    for f in ["broken", "stuck"] {
        let g = game((f, false), ("nested", false));
        assert!(pre_ai(&g, at(&g, 0)), "{f}: vanilla's AI runs in its place");
        let t = std::time::Instant::now();
        assert!(pre_ai(&g, at(&g, 1)) && t.elapsed().as_millis() < 100, "{f}: the module is not asked again");
        assert_eq!(timer(&g, 1), 0.0);
    }
}

#[test]
fn the_game_calls_a_module_that_waits_for_it() {
    for copied in [false, true] {
        // The first asks for the second's AI in its middle, and goes on with its own numbers.
        let g = game(("nested", false), (if copied { "ai_copied" } else { "ai_asked" }, copied));
        assert!(!pre_ai(&g, at(&g, 0)));
        assert_eq!((timer(&g, 0), timer(&g, 1)), (1100.0, 1.0), "copied: {copied}");
        assert!(!pre_ai(&g, at(&g, 0)));
        assert_eq!((timer(&g, 0), timer(&g, 1)), (2200.0, 2.0), "copied: {copied}");
    }
}
