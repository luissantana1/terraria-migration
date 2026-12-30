//! What the capture scripts (tools/capture-port.sh) ask of the host with `TRS_LINKED_*`: a place, a target to hit, noon, and the events of the script.
//! Without them nothing of this runs. The events themselves are tools/worldgen-translate/HostWrite.cs, `HostScene.Run`.

use crate::state::{host_scene, item, player, point16, te_leashed_entity_anchor_with_item, tile_entity, world_gen};
use crate::{chat, commands, game::Game, given};
use trs_worldgen::rt::{Arr, Ref};
use trs_worldgen::vals::Vector2;

/// The events by the number `HostScene.Run` knows them by.
const EVENTS: [&str; 26] = [
    "arena", "pocket", "place", "wire", "drop", "killtile", "chestput", "travel", "house", "townnpc", "pylon", "placeobj", "time", "tele", "equip", "buffs", "kill", "respawntimer", "give", "stats", "target",
    "npc", "clear", "mount", "hook", "killhook",
];
const TELE: i32 = 13;
const KILL: i32 = 16;
/// The achievement of a new neighbour.
const NEIGHBOUR: i32 = 26;

#[derive(Default)]
pub struct Scene {
    noon: bool,
    /// First tick, interval, pull, count, kind.
    strike: Option<[i32; 5]>,
    struck: i32,
    ticks: i32,
    events: Vec<(i32, Vec<String>)>,
    next: usize,
    /// Ticks since the first button.
    since: i32,
    kill: i32,
    neighbour: i32,
}

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}
fn numbers(s: &str) -> Vec<i32> {
    s.split(',').filter_map(|w| w.trim().parse().ok()).collect()
}
fn run(g: &Game, p: &Ref<player::Object>, kind: i32, mut a: Vec<i32>) {
    a.resize(a.len().max(6), 0);
    host_scene::run(g, p.clone(), kind, Arr::from_vec(a));
}

/// `put X Y SLOT TYPE`: an item on the furniture whose corner is there. A mannequin's slots: 0 to 8 what it wears, 10 to 18 the dyes, 20 what it holds, 30 the
/// pose; a hat rack's: 0 and 1, 10 and 11.
fn put(g: &Game, x: i32, y: i32, slot: usize, kind: i32) {
    use crate::given::entity_id as id;
    let entity = match g.grid.at(x, y).type_.get() {
        395 => id::TE_ITEM_FRAME,
        471 => id::TE_WEAPONS_RACK,
        520 => id::TE_FOOD_PLATTER,
        698 => id::TE_DEAD_CELLS_DISPLAY_JAR,
        470 => id::TE_DISPLAY_DOLL,
        475 => id::TE_HAT_RACK,
        other => return println!("[HOST] put: no furniture at {x},{y} (tile {other})"),
    };
    let at = point16::new_i32_i32(g, x, y);
    if !g.tile_entity.by_position.get().contains_key(&at) {
        tile_entity::place(g, x, y, entity);
    }
    let t = g.tile_entity.by_position.get().get(&at);
    let it = item::new(g);
    if kind > 0 {
        given::item_set_defaults(g, &it, kind, Default::default());
    }
    match entity {
        id::TE_ITEM_FRAME => t.te_item_frame_item.set(it),
        id::TE_WEAPONS_RACK => t.te_weapons_rack_item.set(it),
        id::TE_FOOD_PLATTER => t.te_food_platter_item.set(it),
        id::TE_DEAD_CELLS_DISPLAY_JAR => t.te_dead_cells_display_jar_item.set(it),
        id::TE_HAT_RACK if slot < 10 => t.te_hat_rack_items.get().at(slot).set(it),
        id::TE_HAT_RACK => t.te_hat_rack_dyes.get().at(slot - 10).set(it),
        _ if slot == 30 => t.te_display_doll_pose.set(kind as u8),
        _ if slot == 20 => t.te_display_doll_misc.get().at(0).set(it),
        _ if slot < 10 => t.te_display_doll_equip.get().at(slot).set(it),
        _ => t.te_display_doll_dyes.get().at(slot - 10).set(it),
    }
}

/// `anchor X Y TILE ITEM`: a kite's anchor (723) or a critter's (724) with it.
fn anchor(g: &Game, x: i32, y: i32, tile: i32, kind: i32) {
    world_gen::place_tile(g, x, y, tile, true, true, -1, 0);
    let entity = if tile == 723 { g.te_kite_anchor.my_entity_id.get() } else { g.te_critter_anchor.my_entity_id.get() };
    tile_entity::place(g, x, y, entity as i32);
    te_leashed_entity_anchor_with_item::insert_item(g, &g.tile_entity.by_position.get().get(&point16::new_i32_i32(g, x, y)), kind);
}

impl Scene {
    /// Reads the switches; the kit without prefixes, and the place where he stands.
    pub fn start(g: &Game, p: &Ref<player::Object>) -> Scene {
        if var("TRS_LINKED_KIT") == "capture" {
            for (slot, kind, n) in [(0, 3507, 1), (1, 3509, 1), (2, 3506, 1), (3, 8, 99)] {
                run(g, p, 18, vec![slot, kind, n]);
            }
        }
        if let [x, y] = numbers(&var("TRS_LINKED_TELEPORT"))[..] {
            p.position.set(Vector2 { x: (x * 16 + 8 - p.width.get() / 2) as f32, y: (y * 16 - p.height.get()) as f32 });
            p.fall_start.set((p.position.get().y / 16.0) as i32);
        }
        let strike = numbers(&var("TRS_LINKED_STRIKE"));
        let or = |i: usize, other: i32| strike.get(i).copied().filter(|v| *v > 0).unwrap_or(other);
        let mut events: Vec<(i32, Vec<String>)> = std::fs::read_to_string(var("TRS_LINKED_EVENTS")).unwrap_or_default().lines().filter_map(|l| {
            let mut w = l.split('#').next()?.split_whitespace();
            let tick = w.next()?.parse().ok()?;
            let w: Vec<String> = w.map(String::from).collect();
            let known = |w: &String| EVENTS.contains(&w.as_str()) || matches!(w.as_str(), "cmd" | "say" | "craft" | "reforge" | "prefix" | "put" | "anchor");
            w.first().is_some_and(known).then_some((tick, w))
        }).collect();
        events.sort_by_key(|e| e.0);
        if events.iter().any(|e| e.1[0] == "arena") {
            run(g, p, 0, vec![]);
        }
        let tick = |name: &str| var(name).parse().unwrap_or(-1);
        Scene {
            noon: var("TRS_LINKED_NOON") == "1",
            strike: (strike.len() >= 2 && strike[0] >= 0 && strike[1] > 0).then(|| [strike[0], strike[1], (or(2, 0) == 1) as i32, or(3, i32::MAX), or(4, -1)]),
            events,
            kill: tick("TRS_LINKED_KILL_TICK"),
            neighbour: tick("TRS_LINKED_ACH_TICK"),
            ..Default::default()
        }
    }

    /// Before the tick.
    pub fn before(&mut self, g: &Game, p: &Ref<player::Object>) {
        if let Some([first, every, pull, count, kind]) = self.strike {
            let t = self.ticks - first;
            if t >= 0 && t % every == 0 && self.struck < count && host_scene::strike(g, p.clone(), kind, pull != 0, self.struck == 0, t / every % 2 == 1) {
                self.struck += 1;
            }
        }
        self.ticks += 1;
        if self.noon {
            g.main.day_time.set(true);
            g.main.time.set(27000.0);
        }
    }

    /// After the tick: what the script wants now. `pressed`: a button is held.
    pub fn after(&mut self, g: &Game, p: &Ref<player::Object>, pressed: bool) {
        if self.since == 0 && !pressed {
            return;
        }
        self.since += 1;
        if self.since == self.neighbour {
            run(g, p, NEIGHBOUR, vec![]);
        }
        // An event comes before the buttons of its tick, as in the probe in vanilla.
        while let Some((_, w)) = self.events.get(self.next).filter(|e| e.0 <= self.since + 31) {
            self.next += 1;
            println!("[HOST] event @{} {} (life {} dead {} pos {:?})", self.since + 31, w.join(" "), p.stat_life.get(), p.dead.get(), p.position.get());
            let a: Vec<i32> = w[1..].iter().flat_map(|w| w.split([',', ':'])).map(|w| w.parse::<f32>().unwrap_or(0.0) as i32).collect();
            match w[0].as_str() {
                "arena" => {}
                "put" if a.len() > 3 => put(g, a[0], a[1], a[2] as usize, a[3]),
                "anchor" if a.len() > 3 => anchor(g, a[0], a[1], a[2], a[3]),
                "say" => chat::say(g, &w[1..].join(" ")),
                "cmd" if a.len() > 3 && a[0] >= 98 => commands::scene(g, p, a[0], a[1], a[2]),
                "cmd" if a.len() > 3 => {
                    commands::click(g, p, a[0], [a[1], a[2], a[3]]);
                }
                // The first recipe that makes it, and the click on it.
                "craft" if a.len() > 1 => {
                    let recipe = (0..g.main.recipe.get().len()).position(|i| { let r = g.main.recipe.get().at(i as usize).get(); !r.is_null() && r.create_item.get().type_.get() == a[0] });
                    commands::click(g, p, 11, [recipe.map_or(-1, |r| r as i32), 0, a[1]]);
                }
                // The item lies in the reforge slot, and the click on the hammer.
                // `prefix SLOT PREFIX`
                "prefix" if a.len() > 1 => {
                    given::item_prefix_i32(g, &p.inventory.get().at(a[0] as usize).get(), a[1]);
                }
                "reforge" if a.len() > 1 => {
                    let item = item::new(g);
                    given::item_set_defaults(g, &item, a[0], Default::default());
                    g.main.in_reforge_menu.set(true);
                    g.main.reforge_item.set(item);
                    commands::click(g, p, 12, [a[1], 0, 3]);
                    println!("[CAP] reforge {} prefix {}", a[0], g.main.reforge_item.get().prefix.get());
                    g.main.reforge_item.set(item::new(g));
                    g.main.in_reforge_menu.set(false);
                }
                name => {
                    let kind = EVENTS.iter().position(|e| *e == name).map_or(-1, |k| k as i32);
                    run(g, p, kind, a);
                    if let (TELE, [_, x, y, ..]) = (kind, &w[..]) {
                        p.position.set(Vector2 { x: x.parse().unwrap_or(0.0), y: y.parse().unwrap_or(0.0) });
                    }
                }
            }
        }
        if self.since == self.kill {
            run(g, p, KILL, vec![]);
            let v = |x: f32, y: f32| Vector2 { x, y };
            p.head_velocity.set(v(1.5, -3.0));
            p.body_velocity.set(v(-1.5, -2.0));
            p.leg_velocity.set(v(0.5, -3.5));
        }
    }
}
