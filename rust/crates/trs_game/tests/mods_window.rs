//! What the mod translator makes of its own `test/WindowTest`, a mod whose whole program is run: `TRS_WINDOW` is its translated folder. `TRS_SHOP`, that of
//! Point Shop, for whoever has it; `TRS_PARTS`, that of `test/PartsTest`, whose windows are made of Terraria's own parts. Without them there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::mods::{self, gear, settings, show};
use trs_game::state::player;
use trs_worldgen::rt::{Rand, Ref, Str};

fn play(var: &str, f: impl FnOnce(&Game, &dyn Fn(usize)) + Send + 'static) {
    let Some(from) = std::env::var_os(var) else { return println!("{var} is not set") };
    let from = std::path::PathBuf::from(from).canonicalize().unwrap();
    let d = std::env::temp_dir().join(format!("trs-{var}-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Mods")).unwrap();
    std::os::unix::fs::symlink(&from, d.join("Mods").join(from.file_name().unwrap())).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        println!("{}", g.mods.loaded.report.join("\n"));
        assert_eq!(g.mods.loaded.mods.len(), 1);
        g.main.my_player.set(0);
        g.main.net_mode.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        me(&g).active.set(true);
        me(&g).name.set(Str::new("Bea"));
        look(&g, 0, 0, 0);
        let g = &g;
        let ticks = |n: usize| (0..n).for_each(|_| {
            mods::tick(g);
            mods::player_start(g, me(g));
            mods::player_tick(g, me(g));
            mods::after(g)
        });
        f(g, &ticks);
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
fn me(g: &Game) -> Ref<player::Object> {
    g.main.player.get().at(0).get()
}
/// A window of 1920 x 1080, the pointer, and the buttons that are down.
fn look(g: &Game, x: i32, y: i32, held: u8) {
    let mut f = vec![0, 0, held, 0];
    // The last three: the item under the pointer.
    [1920, 1080, 1f32.to_bits() as i32, x, y, 0, 0, 0].iter().for_each(|n| f.extend(n.to_le_bytes()));
    show::look(g, &f).unwrap();
}
fn press_key(g: &Game, ticks: &dyn Fn(usize)) {
    settings::pressed(g, 1);
    ticks(1);
    settings::pressed(g, 0);
    ticks(30);
}
fn says(g: &Game, what: &str) -> bool {
    show::now(g).drawn.iter().any(|d| matches!(&d.what, show::DrawnWhat::Letters { text, .. } if text == what))
}
/// Saves the character and has the one of the file come into the world instead.
fn again(g: &Game) {
    let f = trs_game::files::create_player(g, &me(g)).unwrap();
    let q = trs_game::files::get_player_file(g, &f.path.get()).player_file_data_player.get();
    q.active.set(true);
    g.main.player.get().at(0).set(q);
}

#[test]
fn a_window_opens_and_what_it_counts_is_kept() {
    play("TRS_WINDOW", |g, ticks| {
        ticks(5);
        assert_eq!(show::now(g).drawn.len(), 0);
        press_key(g, ticks);
        assert!(says(g, "Pressed 0 times"), "{:?}", show::now(g).drawn);
        for (x, y) in [(150, 200), (150, 200), (600, 600)] {
            look(g, x, y, 0);
            ticks(2);
            look(g, x, y, 1);
            ticks(2);
            look(g, x, y, 0);
            ticks(2);
        }
        assert!(says(g, "Pressed 2 times"));
        again(g);
        ticks(5);
        let kept = || gear::kept_text(g, &me(g), "window_test:Counter");
        assert_eq!(kept(), "{ all\ni pressed 2\ns word two%swords\n}\n");
        assert!(!says(g, "Pressed 0 times"));
        // What he has now is what was read, and not only the text beside it.
        gear::keep_text(g, &me(g), "window_test:Counter", String::new());
        again(g);
        assert_eq!(kept(), "{ all\ni pressed 2\ns word two%swords\n}\n");
    });
}

/// Windows of Terraria's own parts: a list that scrolls under a click that counts, work that waits, the game's recipes, a list that is kept.
#[test]
fn vanillas_parts_open_scroll_and_count() {
    play("TRS_PARTS", |g, ticks| {
        ticks(30);
        assert_eq!(show::now(g).drawn.len(), 0);
        press_key(g, ticks);
        let words = || show::now(g).drawn.iter().filter_map(|d| match &d.what { show::DrawnWhat::Letters { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        assert!(says(g, "Pressed 0 times, 1 with gel, began waited stopped"), "{:?}", words());
        assert!(says(g, "line 0") && !says(g, "line 39"), "{:?}", words());
        for (x, y) in [(150, 56), (150, 56), (600, 600)] {
            for held in [0, 1, 0] {
                look(g, x, y, held);
                ticks(2);
            }
        }
        assert!(words().iter().any(|w| w.starts_with("Pressed 2 times")), "{:?}", words());
        // The bar at its lower end: the list goes to its last lines.
        for held in [0, 1, 0] {
            look(g, 378, 235, held);
            ticks(2);
        }
        assert!(says(g, "line 39") && !says(g, "line 0"), "{:?}", words());
        again(g);
        ticks(5);
        assert_eq!(gear::kept_text(g, &me(g), "parts_test:Keeps"), "[ names\ns - click%s0\ns - click%s1\n]\n");
    });
}

#[test]
fn point_shop_keeps_its_points() {
    play("TRS_SHOP", |g, ticks| {
        let points = || gear::kept_text(g, &me(g), "point_shop:PointShopPlayer");
        gear::keep_text(g, &me(g), "point_shop:PointShopPlayer", "{ PointData\nd Forest 4321\n}\n".into());
        ticks(5);
        gear::keep_text(g, &me(g), "point_shop:PointShopPlayer", String::new());
        again(g);
        assert!(points().contains("Forest 4321"), "{}", points());
        let memory = || std::fs::read_to_string("/proc/self/statm").unwrap().split(' ').nth(1).unwrap().parse::<usize>().unwrap() * 4 / 1024;
        let timed = |what: &str| {
            ticks(300);
            let (from, t) = (memory(), std::time::Instant::now());
            ticks(1500);
            println!("{what}: {:?} a tick, memory {from} then {} MB, {} drawn", t.elapsed() / 1500, memory(), show::now(g).drawn.len());
        };
        timed("closed");
        press_key(g, ticks);
        assert!(says(g, "Point Shop"));
        timed("open");
        timed("open, later");
        press_key(g, ticks);
        timed("closed again");
    });
}

/// The same mod twice, once with its program as Rust and once step by step (`tmod_rt`'s `interpreted`): `TRS_PAIR_A` and `TRS_PAIR_B`. Keys, clicks, the
/// wheel and letters come at places that only look random; what is drawn, kept and changed in the world must be the same after each tick.
#[test]
fn both_ways_of_a_program_do_the_same() {
    if std::env::var_os("TRS_PAIR_A").is_none() { return println!("TRS_PAIR_A is not set") }
    let steps: usize = std::env::var("TRS_PAIR_STEPS").map_or(4000, |s| s.parse().unwrap());
    let run = |var: &'static str| {
        let (to, from) = std::sync::mpsc::channel();
        play(var, move |g, ticks| {
            let mut n = std::env::var("TRS_PAIR_SEED").map_or(12345u64, |s| s.parse().unwrap());
            let mut some = move |most: u64| {
                n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (n >> 33) % most
            };
            let t = std::time::Instant::now();
            ticks(5);
            let mut at = (960, 540);
            for step in 0..steps {
                match some(24) {
                    0 if step % 40 < 8 => {
                        settings::pressed(g, 1 << some(3));
                        ticks(1);
                        settings::pressed(g, 0);
                    }
                    1 => {
                        let word = ["wood", "a", "\u{8}", "sword"][some(4) as usize];
                        let mut f = vec![0; 4];
                        f.extend((some(5) as i32 * 120 - 240).to_le_bytes());
                        f.extend((word.len() as u16).to_le_bytes());
                        f.extend(word.bytes());
                        show::turned(g, &f).unwrap();
                    }
                    2..=9 => {
                        // Mostly on something that is drawn.
                        let now = show::now(g);
                        if !now.drawn.is_empty() && some(5) > 0 {
                            let d = &now.drawn[some(now.drawn.len() as u64) as usize];
                            at = (d.at[0] as i32 + some(20) as i32, d.at[1] as i32 + some(20) as i32);
                        } else {
                            at = (some(1920) as i32, some(1080) as i32);
                        }
                    }
                    10..=17 => {
                        look(g, at.0, at.1, if some(6) == 0 { 2 } else { 1 });
                        ticks(1 + some(2) as usize);
                    }
                    _ => {}
                }
                look(g, at.0, at.1, 0);
                if std::env::var_os("TRS_PAIR_SAY").is_some() { println!("STEP {step} {at:?} {:?}", show::now(g).drawn.iter().filter(|d| (d.at[0] - at.0 as f32).abs() < 40.0 && (d.at[1] - at.1 as f32).abs() < 40.0).map(|d| format!("{:?}", d.what).chars().take(80).collect::<String>()).collect::<Vec<_>>()); }
                ticks(1);
                let p = me(g);
                let items: Vec<_> = (0..58).map(|i| p.inventory.get().at(i).get()).map(|i| (i.type_.get(), i.stack.get())).collect();
                to.send(format!("{at:?} {:?} {items:?} {:?}", show::now(g).drawn, (p.position.get().x, p.position.get().y))).unwrap();
            }
            println!("{var}: {:?}, {} drawn at the end", t.elapsed(), show::now(g).drawn.len());
        });
        from.into_iter().collect::<Vec<String>>()
    };
    let (a, b) = (run("TRS_PAIR_A"), run("TRS_PAIR_B"));
    assert_eq!(a.len(), b.len());
    let most = a.iter().map(|s| s.len()).max();
    let kinds = a.iter().collect::<std::collections::HashSet<_>>().len();
    println!("{} ticks compared, {kinds} of them different from each other, at most {most:?} letters", a.len());
    for (n, (x, y)) in a.iter().zip(&b).enumerate() {
        if x != y {
            let k = x.bytes().zip(y.bytes()).position(|(x, y)| x != y).unwrap_or(x.len().min(y.len()));
            let near = |s: &str| String::from_utf8_lossy(&s.as_bytes()[k.saturating_sub(200)..(k + 200).min(s.len())]).into_owned();
            panic!("step {n} is different:\n{}\n{}", near(x), near(y));
        }
    }
}
