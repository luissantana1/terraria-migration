//! Plan 75, 15b-5 on: repeats what vanilla played with a controlled character (reference/recorder/StatePlay.cs) and compares every tick.
//!   game_play_check DIR [--all] [--mistake] [--time] [--trace]
//! After every tick the random streams, the player, the NPCs, the projectiles and the items must be vanilla's; after every group the whole state.
//! `--broken=N` lets N damaged messages arrive, `--more-bytes` puts bytes behind every message that arrives (scenes of PARTS=receive).
//! `--mistake` puts the character one pixel to the side: the check must find it. `--time` only measures the ticks. `--trace` shows where each exception was thrown. Exit 0: everything is equal.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use trs_game::entity::Body;
use trs_game::game::Game;
use trs_game::state::{birthday_party, credits_roll_event, cultist_ritual, dd2_event, lantern_night, leashed_kite, sandstorm, world_gen, entity_source_wiring, item, main as vanilla, mount, net_message, npc, player, player_selected_item_state, projectile};
use trs_game::{achievements, commands, effects, given, input, net};
use trs_worldgen::dump::State;
use trs_worldgen::rt::{Arr, Cut, Exception, NotPorted, Rand, Str};
use trs_worldgen::vals::Vector2;

fn main() {
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or_else(|e| {
        println!("outside a tick: {:?} {:?}", e.downcast_ref::<NotPorted>().map(|n| n.0), e.downcast_ref::<Exception>().map(|x| &x.0));
        101
    });
    std::process::exit(code);
}

fn all<T: Clone>(a: &Arr<T>) -> Vec<T> {
    (0..a.len() as usize).map(|i| a.at(i).get()).collect()
}

struct Hash(u64);
impl Hash {
    fn new() -> Self {
        Hash(14695981039346656037)
    }
    fn i(&mut self, v: i32) {
        self.0 = (self.0 ^ v as u32 as u64).wrapping_mul(1099511628211);
    }
    fn f(&mut self, v: f32) {
        self.i(if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() as i32 });
    }
    fn body(&mut self, who: i32, e: &impl Body, direction: i32, wet: bool) {
        self.i(who);
        let (p, v) = (e.position().get(), e.velocity().get());
        [p.x, p.y, v.x, v.y].map(|v| self.f(v));
        [direction, e.width().get(), e.height().get(), wet as i32].map(|v| self.i(v));
    }
    fn done(self) -> String {
        format!("{:x}", self.0 as u32)
    }
}

fn stream(r: &Rand) -> String {
    let (inext, seeds) = r.state();
    let mut h = Hash::new();
    h.i(inext as i32);
    seeds.iter().for_each(|s| h.i(*s));
    h.done()
}

/// The hashes of `StatePlay.Hashes`, by name.
fn hashes(g: &Game) -> BTreeMap<String, String> {
    let mut r = BTreeMap::new();
    r.insert("main".into(), stream(&g.rand()));
    for (k, s) in g.main.rngs.get().to_vec() {
        r.insert(k.0.as_deref().unwrap_or("").replace(' ', "_"), stream(&s));
    }
    let p = g.main.player.get().at(0).get();
    let mut h = Hash::new();
    h.body(p.who_am_i.get(), &p, p.direction.get(), p.wet.get());
    let held = p.inventory.get().at(player::get_selected_item(g, &p) as usize).get();
    let m = p.mount.get();
    [p.stat_life.get(), p.stat_mana.get(), p.item_animation.get(), p.item_time.get(), player::get_selected_item(g, &p), p.life_regen.get(), p.stat_defense.get(), p.immune_time.get(), p.fall_start.get(), m.type_.get(), m.frame.get(), held.type_.get(), held.stack.get(), p.dead.get() as i32, p.breath.get(), p.jump.get()].map(|v| h.i(v));
    let at = p.item_location.get();
    [p.item_rotation.get(), at.x, at.y, p.wing_time.get(), p.gravity.get(), p.max_run_speed.get(), p.run_acceleration.get()].map(|v| h.f(v));
    all(&p.buff_type.get()).iter().zip(all(&p.buff_time.get())).for_each(|(a, b)| {
        h.i(*a);
        h.i(b);
    });
    r.insert("players".into(), h.done());
    let mut h = Hash::new();
    for n in all(&g.main.npc.get()).iter().filter(|n| n.active.get()) {
        h.body(n.who_am_i.get(), n, n.direction.get(), n.wet.get());
        [n.type_.get(), n.life.get(), n.target.get()].map(|v| h.i(v));
        all(&n.ai.get()).iter().chain(&all(&n.local_ai.get())).for_each(|a| h.f(*a));
        h.i(n.frame.get().y);
        h.f(n.rotation.get());
        h.f(n.frame_counter.get() as f32);
    }
    r.insert("npcs".into(), h.done());
    let mut h = Hash::new();
    for n in all(&g.main.projectile.get()).iter().filter(|n| n.active.get()) {
        h.body(n.who_am_i.get(), n, n.direction.get(), n.wet.get());
        [n.type_.get(), n.time_left.get(), n.damage.get()].map(|v| h.i(v));
        h.f(n.knock_back.get());
        all(&n.ai.get()).iter().chain(&all(&n.local_ai.get())).for_each(|a| h.f(*a));
        h.f(n.rotation.get());
        h.i(n.frame.get());
    }
    r.insert("projectiles".into(), h.done());
    let (mut h, m, item) = (Hash::new(), &g.main, g.main.mouse_item.get());
    [m.player_inventory.get() as i32, p.chest.get(), p.sign.get(), p.talk_npc.get(), m.npc_shop.get(), m.edit_sign.get() as i32, m.edit_chest.get() as i32, m.map_fullscreen.get() as i32, item.type_.get(), item.stack.get()].map(|v| h.i(v));
    r.insert("screen".into(), h.done());
    let mut h = Hash::new();
    for n in all(&g.main.item.get()).iter().filter(|n| n.inner.get().type_.get() != 0) {
        h.body(n.who_am_i.get(), n, n.direction.get(), n.wet.get());
        let i = n.inner.get();
        [i.type_.get(), i.stack.get(), i.prefix.get() as i32].map(|v| h.i(v));
    }
    r.insert("items".into(), h.done());
    let mut h = Hash::new();
    for e in g.leashed_entity.by_who_am_i.get().to_vec().iter().filter(|e| !e.is_null()) {
        h.i(e.who_am_i.get());
        let (p, v) = (e.position.get(), e.velocity.get());
        [p.x, p.y, v.x, v.y].map(|v| h.f(v));
        if leashed_kite::is(e) {
            h.f(e.leashed_kite_rotation.get());
            h.i(e.leashed_kite_sprite_direction.get());
            h.f(e.leashed_kite_wind_current.get());
            let old = e.leashed_kite_old_rot.get();
            h.f(if old.is_null() { 0.0 } else { old.at(0).get() });
        }
    }
    r.insert("leashed".into(), h.done());
    r
}

/// `StatePlay.Holding`: after a click.
fn holding(g: &Game) -> BTreeMap<String, String> {
    let (m, p) = (&g.main, g.main.player.get().at(0).get());
    let mut h = Hash::new();
    let mut lists = vec![p.inventory.get(), p.armor.get(), p.dye.get(), p.misc_equips.get(), p.misc_dyes.get(), p.bank.get().item.get(), p.bank2.get().item.get(), p.bank3.get().item.get(), p.bank4.get().item.get()];
    lists.push(Arr::from_vec(vec![p.trash_item.get(), m.mouse_item.get(), m.guide_item.get(), m.reforge_item.get()]));
    if p.chest.get() >= 0 {
        lists.push(m.chest.get().at(p.chest.get() as usize).get().item.get());
    }
    for i in lists.iter().flat_map(all) {
        [i.type_.get(), i.stack.get(), i.prefix.get() as i32, i.favorited.get() as i32, i.new_and_shiny.get() as i32].map(|v| h.i(v));
    }
    let mut r = hashes(g);
    r.insert("held".into(), h.done());
    let mut h = Hash::new();
    m.npc_chat_text.get().0.as_deref().unwrap_or("").encode_utf16().for_each(|c| h.i(c as i32));
    r.insert("said".into(), h.done());
    r
}

/// NPCs and events are the server's: at a player's computer they arrive, here they are made as a server would (`StatePlay.Call`).
struct Arriving<'a>(&'a Game, i32);
impl Drop for Arriving<'_> {
    fn drop(&mut self) {
        self.0.main.net_mode.set(self.1);
    }
}

fn call(g: &Game, kind: &str, [a, b, c, d]: [i32; 4]) {
    let m = &g.main;
    let _mode = Arriving(g, m.net_mode.get());
    if m.net_mode.get() == 1 && matches!(kind, "n" | "e") {
        m.net_mode.set(0);
    }
    let p = m.player.get().at(0).get();
    match kind {
        "I" => {
            input::hold(g, &p, a as u32, b, c);
            vanilla::do_update_in_world(g, &Cut);
            effects::sweep(g);
            // The mist of a graveyard (`StatePlay.Mist`).
            if player::get_zone_graveyard(g, &p) {
                for (k, s) in m.rngs.get().to_vec() {
                    if k == trs_worldgen::rt::Str::new("DoUpdateInWorld") {
                        s.set_seed(m.game_update_count.get() as i32);
                    }
                }
            }
        }
        "g" => {
            let i = p.inventory.get().at(a as usize).get();
            given::item_set_defaults(g, &i, b, Default::default());
            if d > 0 {
                given::item_prefix_i32(g, &i, d);
            }
            i.stack.set(c.min(i.max_stack.get()));
        }
        "a" => given::item_set_defaults(g, &p.armor.get().at(a as usize).get(), b, Default::default()),
        "q" => given::item_set_defaults(g, &p.misc_equips.get().at(a as usize).get(), b, Default::default()),
        "s" => {
            let mut s = p.selected_item_state.get();
            player_selected_item_state::select(g, &mut s, a);
            p.selected_item_state.set(s);
        }
        "b" => player::add_buff(g, &p, a, b, false),
        "n" => {
            let at = player::entity_get_center(g, &p);
            drop(npc::new_npc(g, entity_source_wiring::new(g, 0, 0), at.x as i32 + b, at.y as i32 + c, a, 0, 0.0, 0.0, 0.0, 0.0, 255))
        }
        "p" => {
            let at = player::entity_get_center(g, &p);
            drop(projectile::new_projectile_i_entity_source_f32_f32_f32_f32_i32_i32_f32_i32_f32_f32_f32_new_projectile_modifier(
                g,
                entity_source_wiring::new(g, 0, 0),
                at.x,
                at.y - 30.0,
                b as f32 / 10.0,
                c as f32 / 10.0,
                a,
                d,
                2.0,
                0,
                0.0,
                0.0,
                0.0,
                Default::default(),
            ))
        }
        "e" => event(g, &p, a, b),
        "m" => message(g, &p, a, b, c, d),
        "u" if a >= 98 => commands::scene(g, &p, a, b, c),
        "u" => drop(commands::run(g, &p, a, [b, c, d])),
        "c" => {
            all(&m.npc.get()).iter().for_each(|n| n.active.set(false));
            all(&m.projectile.get()).iter().for_each(|n| n.active.set(false));
        }
        "t" => {
            p.position.set(Vector2 { x: (a * 16 + 8 - p.width.get() / 2) as f32, y: (b * 16 - p.height.get()) as f32 });
            p.velocity.set(Vector2::zero());
            p.fall_start.set(b - 2);
            p.old_position.set(p.position.get());
        }
        "z" => {
            effects::sweep(g);
            all(&m.npc.get()).iter().for_each(|n| n.active.set(false));
            all(&m.projectile.get()).iter().for_each(|n| n.active.set(false));
            all(&m.item.get()).iter().for_each(|n| item::turn_to_air(g, &n.inner.get()));
            for k in 0..p.buff_type.get().len() as usize {
                p.buff_type.get().at(k).set(0);
                p.buff_time.get().at(k).set(0);
            }
            for l in [p.armor.get(), p.misc_equips.get(), p.inventory.get()] {
                all(&l).iter().for_each(|i| item::turn_to_air(g, i));
            }
            p.stat_life_max.set(100);
            p.stat_life.set(100);
            p.dead.set(false);
            p.respawn_timer.set(0);
            p.grap_count.set(0);
            mount::dismount(g, &p.mount.get(), p.clone(), false);
        }
        "v" => match a {
            0 => m.day_time.set(b != 0),
            1 => m.time.set(b as f64),
            2 => m.hard_mode.set(b != 0),
            3 => m.blood_moon.set(b != 0),
            4 => {
                p.stat_life_max.set(b);
                p.stat_life.set(b);
                p.stat_mana_max.set(200);
                p.stat_mana.set(200);
            }
            _ => p.stat_life.set(b),
        },
        _ => panic!("a line of kind {kind}"),
    }
}

/// `StateWire.Message`.
fn message(g: &Game, p: &trs_worldgen::rt::Ref<player::Object>, kind: i32, seed: i32, shape: i32, text: i32) {
    match kind {
        1000 => return net_message::sync_connected_player(g, 1),
        1001 => return net_message::greet_player(g, 1),
        1002 => return net_message::sync_disconnected_player(g, 1),
        _ => {}
    }
    let mut r = seed as u32;
    let mut next = |n: u32| {
        r = r.wrapping_mul(1664525).wrapping_add(1013904223);
        ((r >> 8) % n) as i32
    };
    let at = player::entity_get_center(g, p);
    let x = at.x as i32 / 16 + next(21) - 10;
    let y = at.y as i32 / 16 + next(15) - 7;
    let (key, name) = (|k: &str| Str::new(k), p.name.get());
    let t = match text {
        0 => Str::default(),
        1 => key("hello"),
        2 => given::text(g, &key("LegacyMultiplayer.19"), &[("", name)]),
        _ => given::format(g, &key("{0} at {1}"), &[("", name), ("", given::text(g, &key("LegacyMultiplayer.9"), &[]))]),
    };
    let to = if g.main.net_mode.get() == 2 { next(3) - 1 } else { -1 };
    let but = next(3) - 1;
    let [mut a, mut b, mut c, mut d] = match shape {
        0 => [0, next(3), next(3), next(3)],
        1 => [next(6), next(60), next(200), next(20)],
        2 => [x, y, 1 + next(4), 1 + next(4)],
        3 => [next(8), x, y, next(12)],
        _ => [next(100000) - 50000, next(100000) - 50000, next(1000) - 500, next(1000) - 500],
    };
    let (e, f, h) = (next(5), next(4), next(3));
    if kind == 10 {
        [a, b, c, d] = [0.max(x - 100), 0.max(y - 75), 200, 150];
    }
    net_message::send_data(g, kind, to, but, t, a, b as f32, c as f32, d as f32, e, f, h)
}

/// `StatePlay.Event`.
fn event(g: &Game, p: &trs_worldgen::rt::Ref<player::Object>, kind: i32, with: i32) {
    let m = &g.main;
    let at = player::entity_get_center(g, p);
    match kind {
        0 => {
            vanilla::start_invasion(g, with);
            m.invasion_x.set(m.spawn_tile_x.get() as f64)
        }
        1 => vanilla::start_pumpkin_moon(g),
        2 => vanilla::start_snow_moon(g),
        4 => m.blood_moon.set(true),
        5 => m.eclipse.set(true),
        6 => vanilla::start_slime_rain(g, true),
        7 => vanilla::start_rain(g, false, None, false),
        8 => sandstorm::start_sandstorm(g),
        9 => birthday_party::toggle_manual_party(g),
        10 => lantern_night::toggle_manual_lanterns(g),
        11 => {
            npc::new_npc(g, entity_source_wiring::new(g, 0, 0), at.x as i32, at.y as i32, 548, 0, 0.0, 0.0, 0.0, 0.0, 255);
            dd2_event::start_invasion(g, with)
        }
        12 => drop(world_gen::drop_meteor(g, false)),
        13 => world_gen::trigger_lunar_apocalypse(g),
        14 => drop(cultist_ritual::try_spawning(g, (at.x / 16.0) as i32, (at.y / 16.0) as i32, true)),
        15 => world_gen::spawn_travel_npc(g),
        16 => credits_roll_event::set_remaining_time_direct(g, 700),
        18 => m.halloween.set(with != 0),
        19 => m.x_mas.set(with != 0),
        _ if m.day_time.get() => m.fast_forward_time_to_dusk.set(true),
        _ => m.fast_forward_time_to_dawn.set(true),
    }
}

/// The recorded game, with the English texts as vanilla has them.
fn load(s: &State) -> Game {
    let g = Game::load(s);
    // The connections of StateWire.cs.
    match g.main.net_mode.get() {
        2 => (0..2).for_each(|i| g.net.connect(i, true, false)),
        1 => g.net.connect(net::SERVER, true, false),
        _ => {}
    }
    let home = std::env::var("HOME").expect("HOME");
    *g.language.borrow_mut() = Some(trs_lang::data::load_english(&Path::new(&home).join(".local/share/terraria-rs/lang/en-US")).expect("the English texts"));
    g
}

/// A file of StateWire.cs: line, who it is for, the bytes.
fn packets(file: &Path) -> Vec<(usize, i32, Vec<u8>)> {
    let f = std::fs::read(file).unwrap_or_default();
    let (mut all, mut k) = (vec![], 0);
    let int = |k: usize| i32::from_le_bytes(f[k..k + 4].try_into().unwrap());
    while k < f.len() {
        let n = int(k + 8) as usize;
        all.push((int(k) as usize, int(k + 4), f[k + 12..k + 12 + n].to_vec()));
        k += 12 + n;
    }
    all
}
/// What `StateWire.Begin` lets arrive.
fn arriving(dir: &Path, mode: i32) -> Vec<Vec<u8>> {
    let from = if mode == 2 { 256 } else { 0 };
    packets(&dir.join("received.bin")).into_iter().filter(|p| p.1 == from).map(|p| p.2).collect()
}
/// A part of the world is packed by another compressor: it is compared unpacked. The sign of what is no number has no meaning.
fn unpacked(m: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut all = m.to_vec();
    if m[2] == 10 {
        all = vec![10];
        flate2::read::DeflateDecoder::new(&m[3..]).read_to_end(&mut all).expect("a part of the world");
    }
    for k in 2..all.len().max(3) - 1 {
        if all[k] == 0xc0 && all[k + 1] == 0xff && all[k - 2..k] == [0, 0] {
            all[k + 1] = 0x7f;
        }
    }
    all
}
fn kind(m: &[u8]) -> String {
    if m[2] == 82 { format!("82/{}", m[3] as u16 | (m[4] as u16) << 8) } else { m[2].to_string() }
}

/// Damaged and invented messages (`--broken=N`): the game goes on, whatever arrives. A message that ends in anything but an exception of the game is
/// a mistake in the port.
/// After every message there is a tick; if it throws, the message left something behind, and the game starts again from the recorded state.
fn broken(dir: &Path, many: usize) -> i32 {
    // What is under way: a message that never ends is shown before the program stops.
    static NOW: std::sync::Mutex<(Option<std::time::Instant>, String)> = std::sync::Mutex::new((None, String::new()));
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let now = NOW.lock().unwrap();
        if now.0.is_some_and(|t| t.elapsed().as_secs() >= 4) {
            println!("this does not end: {}", now.1);
            // Under gdb this shows where it is.
            if std::env::var_os("BROKEN_STACK").is_some() {
                std::process::abort();
            }
            std::process::exit(1);
        }
    });
    let game = || {
        let g = load(&State::open(dir).expect("state_000.bin"));
        // As in play: what throws in a tick is taken out of the world, and the game goes on.
        g.main.ignore_errors.set(true);
        g
    };
    let mut g = game();
    let all = arriving(dir, g.main.net_mode.get());
    let (mut again, begin) = (0, std::time::Instant::now());
    let mut r = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: usize| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (r >> 16) as usize % n.max(1)
    };
    let (mut taken, mut refused, mut wrong, mut slowest) = (0, 0, BTreeMap::<String, usize>::new(), (std::time::Duration::ZERO, 0u8));
    let mut ticks = 0;
    for k in 0..many {
        let mut m = if all.is_empty() || k % 3 == 0 { (0..1 + next(60)).map(|_| next(256) as u8).collect() } else { all[next(all.len())][2..].to_vec() };
        if k % 3 == 0 {
            m[0] = next(170) as u8;
        }
        for _ in 0..next(4) {
            let at = next(m.len());
            m[at] = if next(2) == 0 { next(256) as u8 } else { [0, 1, 127, 128, 255][next(5)] };
        }
        if next(4) == 0 {
            m.truncate(1 + next(m.len()));
        }
        let start = std::time::Instant::now();
        *NOW.lock().unwrap() = (Some(start), format!("message {k}: {}", m.iter().take(80).map(|b| format!("{b:02x}")).collect::<String>()));
        let end = catch_unwind(AssertUnwindSafe(|| net::receive(&g, if g.main.net_mode.get() == 2 { 0 } else { net::SERVER }, &m)));
        slowest = slowest.max((start.elapsed(), m[0]));
        match end {
            Ok(Ok(())) => taken += 1,
            Ok(Err(e)) if !e.ends_with(": broken") => refused += 1,
            Ok(Err(e)) => *wrong.entry(e).or_default() += 1,
            Err(e) => *wrong.entry(format!("message {}: stopped {:?}", m[0], e.downcast_ref::<NotPorted>().map(|n| n.0))).or_default() += 1,
        }
        {
            let r = catch_unwind(AssertUnwindSafe(|| call(&g, "I", [0, 40, 0, 0])));
            ticks += 1;
            if let Err(e) = r {
                *wrong.entry(format!("a tick after message {}: {:?} {:?}", m[0], e.downcast_ref::<NotPorted>().map(|n| n.0), e.downcast_ref::<Exception>().map(|x| &x.0))).or_default() += 1;
                again += 1;
                println!("message {k} after {:.0} s: a tick threw", begin.elapsed().as_secs_f64());
                if again == 12 {
                    println!("stopped after {k} messages");
                    break;
                }
                g = game();
            }
            g.sync.take();
            g.effects.take();
            g.net.take();
        }
    }
    NOW.lock().unwrap().0 = None;
    println!("{many} broken messages: {taken} taken, {refused} refused, {ticks} ticks; the slowest {:.1} ms (message {})", slowest.0.as_secs_f64() * 1000.0, slowest.1);
    wrong.iter().for_each(|(k, n)| println!("  {n} x {k:.420}"));
    !wrong.is_empty() as i32
}

/// What is active in the world.
fn list(g: &Game, when: &str) {
    println!("{when} line:");
    for (i, p) in all(&g.main.projectile.get()).iter().enumerate().filter(|(_, p)| p.active.get()) {
        println!("  projectile {i}: type {} style {} at {:?} speed {:?} ai {:?} left {} damage {}", p.type_.get(), p.ai_style.get(), p.position.get(), p.velocity.get(), all(&p.ai.get()), p.time_left.get(), p.damage.get());
    }
    for (i, n) in all(&g.main.npc.get()).iter().enumerate().filter(|(_, n)| n.active.get()) {
        println!("  npc {i}: type {} style {} at {:?} speed {:?} ai {:?} life {}", n.type_.get(), n.ai_style.get(), n.position.get(), n.velocity.get(), all(&n.ai.get()), n.life.get());
    }
    for (i, n) in all(&g.main.item.get()).iter().enumerate().filter(|(_, n)| !item::get_is_air(g, &n.inner.get())) {
        println!("  item {i}: type {} x{} at {:?} speed {:?}", n.inner.get().type_.get(), n.inner.get().stack.get(), n.position.get(), n.velocity.get());
    }
}

fn check() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |n: &str| args.iter().any(|a| a == n);
    let dir = Path::new(args.iter().find(|a| !a.starts_with("--")).expect("usage: game_play_check DIR [--all] [--mistake] [--time]"));
    let show = if has("--all") { usize::MAX } else { 12 };
    let calls = std::fs::read_to_string(dir.join("calls.txt")).expect("calls.txt");
    let first = calls.lines().position(|l| l.starts_with('W')).expect("a state");
    let mut s = State::open(dir).expect("state_000.bin");
    let mut g = load(&s);
    if !g.main.ded_serv.get() {
        println!("the state is not a server's");
        return 1;
    }
    if has("--mistake") {
        let p = g.main.player.get().at(0).get();
        let at = p.position.get();
        p.position.set(Vector2 { x: at.x + 1.0, y: at.y });
        g.rand().next_i32(2);
    }
    let trace = has("--trace");
    let mut sent = packets(&dir.join("sent.bin")).into_iter().peekable();
    let mut arrive = arriving(dir, g.main.net_mode.get());
    // The place of a mod's own data: what stands behind a message changes nothing.
    if has("--more-bytes") {
        arrive.iter_mut().for_each(|m| m.extend([7, 0, 255, 1, 200]));
    }
    let (mut same_packets, mut bytes, mut wrong_packets, mut kinds, mut heard) = (0, 0, BTreeMap::<String, (usize, String)>::new(), BTreeMap::<String, usize>::new(), 0);
    std::panic::set_hook(Box::new(move |i| {
        let known = i.payload().downcast_ref::<NotPorted>().map(|n| n.0.to_string()).or(i.payload().downcast_ref::<Exception>().map(|x| x.0.to_string()));
        if known.is_none() || trace {
            eprintln!("{i} {known:?}\n{}", std::backtrace::Backtrace::force_capture().to_string().lines().filter(|l| l.contains("trs_")).take(12).collect::<Vec<_>>().join("\n"));
        }
    }));
    if let Some(n) = args.iter().find_map(|a| a.strip_prefix("--broken=")) {
        return broken(dir, n.parse().unwrap());
    }
    let (mut good, mut bad, mut group, mut lost, mut ticks, mut took, mut slowest) = (0, 0, 0, false, 0u32, std::time::Duration::ZERO, std::time::Duration::ZERO);
    let mut stops: BTreeMap<String, usize> = BTreeMap::new();
    let mut lines = String::new();
    for (number, line) in calls.lines().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "N" => continue,
            // The first state is the one the check starts from.
            "W" if number == first => continue,
            _ if number < first => continue,
            "W" => {
                group += 1;
                if has("--time") {
                    continue;
                }
                if s.advance().is_err() {
                    println!("group {group}: no state file");
                    return 1;
                }
                // How dust and gore move on is the client's.
                let (mut d, missing) = g.compare_without(&s, &["Terraria.Main.gore", "Terraria.Main.dust", "Terraria.Main.clientPlayer"]);
                d.retain(|d| !["Terraria.Main.statusText", "Terraria.Main.recent", "UpdateGores", "UpdateDust", "Terraria.Audio.SoundStyle._random", "Terraria.Audio.LegacySoundStyle.Random", "Terraria.HitTile.rand", "Terraria.HitTile.lastCrack", ".crackStyle", "Time._dateData", "dpsEnd._dateData", "dpsStart._dateData", "dpsLastHit._dateData"].iter().any(|n| d.contains(n)));
                d.retain(|d| !(d.to_lowercase().contains("givenname") && d.contains("Names")));
                println!("group {group}: {}{}", if d.is_empty() && missing.is_empty() { "the whole state is the same".into() } else { format!("{} DIFFERENCES", d.len() + missing.len()) }, std::mem::take(&mut lines));
                if !lost || show > 12 {
                    d.iter().chain(&missing).take(show).for_each(|d| println!("  {d:.240}"));
                }
                bad += (!d.is_empty() || !missing.is_empty()) as usize;
                g = load(&s);
                lost = false;
                continue;
            }
            _ => {}
        }
        if lost && !has("--all") {
            bad += (f[0] == "I") as usize;
            continue;
        }
        let a = [1, 2, 3, 4].map(|k| f[k].parse::<i32>().unwrap());
        let start = std::time::Instant::now();
        if has("--list") {
            list(&g, "before");
        }
        let mut dropped = String::new();
        let r = catch_unwind(AssertUnwindSafe(|| {
            if f[0] != "r" {
                return call(&g, f[0], a);
            }
            for k in 0..a[1] {
                let m = &arrive[(a[0] + k) as usize];
                heard += 1;
                if let Err(e) = net::receive(&g, if g.main.net_mode.get() == 2 { 0 } else { net::SERVER }, &m[2..]) {
                    dropped += &format!(",{k}");
                    if trace {
                        println!("line {number}, {k}: {e}");
                    }
                }
            }
        }));
        if has("--list") {
            list(&g, "after");
        }
        let time = start.elapsed();
        if f[0] == "I" {
            ticks += 1;
            took += time;
            slowest = slowest.max(time);
        }
        let threw = r.err().map(|e| match (e.downcast_ref::<NotPorted>(), e.downcast_ref::<Exception>()) {
            (Some(n), _) => {
                *stops.entry(n.0.to_string()).or_default() += 1;
                format!("stopped: {}", n.0)
            }
            (_, Some(x)) => format!("threw {}", x.0),
            _ => "panicked".into(),
        });
        g.sync.take();
        g.effects.take();
        let ours = g.net.take();
        while sent.next_if(|p| p.0 < number).is_some() {}
        let mut theirs = vec![];
        while let Some(p) = sent.next_if(|p| p.0 == number) {
            theirs.push(p);
        }
        let mut wire = true;
        for k in 0..ours.len().max(theirs.len()) {
            let (o, t) = (ours.get(k), theirs.get(k));
            if let (Some(o), Some(t)) = (o, t) {
                // Message 23 says "no direction" in two bits the original leaves empty (plan 76, D6).
                let mut plain = o.bytes.to_vec();
                if plain[2] == 23 && plain.len() > 24 {
                    plain[24] &= !0x60;
                }
                if o.to == t.1 && (plain == t.2 || o.bytes[2] == t.2[2] && unpacked(&o.bytes) == unpacked(&t.2)) {
                    same_packets += 1;
                    bytes += t.2.len();
                    *kinds.entry(kind(&t.2)).or_default() += 1;
                    continue;
                }
            }
            wire = false;
            let name = t.map_or_else(|| format!("only here {}", kind(&o.unwrap().bytes)), |t| kind(&t.2));
            let short = |b: &[u8]| b.iter().take(60).map(|b| format!("{b:02x}")).collect::<String>();
            let e = wrong_packets.entry(name).or_insert_with(|| (0, format!("line {number}, packet {k} of {}/{}: here {:?}\n      vanilla {:?}", ours.len(), theirs.len(), o.map(|o| (o.to, short(&o.bytes))), t.map(|t| (t.1, short(&t.2))))));
            e.0 += 1;
            break;
        }
        if has("--time") {
            continue;
        }
        let vanilla: Vec<(&str, &str)> = f[5..].iter().filter_map(|x| x.split_once('=')).filter(|(k, _)| !matches!(*k, "dropped" | "UpdateGores" | "UpdateDust")).collect();
        let now = match f[0] {
            "I" | "r" => hashes(&g),
            "u" => {
                if trace {
                    println!("said {number}: {}", g.main.npc_chat_text.get().0.as_deref().unwrap_or(""));
                }
                holding(&g)
            }
            _ => BTreeMap::new(),
        };
        let wrong: Vec<&str> = vanilla.iter().filter(|(k, v)| now.get(*k).map(|n| n != v).unwrap_or(true)).map(|(k, _)| *k).collect();
        let same_end = threw.as_ref().is_some_and(|t| t.starts_with("threw")) == line.contains(" throws ") && !threw.as_ref().is_some_and(|t| !t.starts_with("threw"));
        let vanilla_dropped = f.iter().find_map(|x| x.strip_prefix("dropped=")).unwrap_or("");
        let same_end = same_end && dropped.trim_start_matches(',') == vanilla_dropped;
        if !same_end && f[0] == "r" {
            println!("line {number}: dropped {dropped}, vanilla {vanilla_dropped}");
        }
        bad += (!wire && !lost) as usize;
        if wrong.is_empty() && same_end {
            good += (f[0] == "I") as usize;
        } else {
            bad += 1;
            let p = g.main.player.get().at(0).get();
            let held = p.inventory.get().at(player::get_selected_item(&g, &p) as usize).get().type_.get();
            lines += &format!("\n  line {number}: {} {a:?}: different {wrong:?}; {}; item in hand {held}", f[0], threw.as_deref().unwrap_or("ended"));
            lost = true;
        }
    }
    if let Ok(file) = std::fs::read(dir.join("achievements.dat")) {
        // The last state holds what the file was written from: the same bytes, and what is read from them writes them again.
        let done = |g: &Game| g.achievements.get().achievements.get().to_vec().iter().map(|(_, a)| a.completed_count.get()).sum::<i32>();
        let same = achievements::to_bytes(&g) == file;
        let fresh = Game::start("");
        achievements::load(&fresh);
        let again = achievements::from_bytes(&fresh, &file) && achievements::to_bytes(&fresh) == file && done(&fresh) == done(&g);
        println!("achievements.dat, {} conditions met: {}, read again {}", done(&g), if same { "the same bytes" } else { "DIFFERENT" }, if again { "the same" } else { "DIFFERENT" });
        bad += (!same || !again) as usize;
    }
    stops.iter().for_each(|(n, k)| println!("{k} x {n:.200}"));
    println!("{same_packets} packets the same, {bytes} bytes; {heard} arrived; kinds {kinds:?}");
    wrong_packets.iter().for_each(|(k, (n, first))| println!("  packet {k} DIFFERENT in {n} calls; {first}"));
    println!("{good} ticks the same, {bad} different or not reached; {ticks} ticks made, {:.2} ms each, the slowest {:.1} ms", took.as_secs_f64() * 1000.0 / ticks.max(1) as f64, slowest.as_secs_f64() * 1000.0);
    (bad > 0) as i32
}
