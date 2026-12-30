//! Pylons of mods: a tile `like = "TeleportationPylon"` with `pylon = { npcs = 2 }`. Each is a kind of its own (from 11 on, vanilla's end at 10), of which
//! one may stand. Vanilla's list has them too, so the map shows them; vanilla makes that list anew whenever one of its own comes or goes, so ours are put
//! back after each tick (`tick`). They are found by looking around the players, which also finds what others have placed.

use super::load::Loaded;
use super::objects::whole_of;
use super::tiles::{active, inside};
use crate::game::Game;
use crate::state::*;
use std::cell::{Cell, RefCell};
use terraria_rs::item::modded::VANILLA_PYLONS;
use std::rc::Rc;
use trs_worldgen::rt::{Fun, Ref, Str};

/// `pylon = { npcs = 2 }`: how many townspeople must live near it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pylon {
    pub npcs: i32,
}

#[derive(Default)]
pub struct State {
    at: RefCell<Vec<teleport_pylon_info::Struct>>,
    ticks: Cell<u32>,
    /// Whether one that stands is asked if it can stay: then it is no second one.
    pub stays: Cell<bool>,
}

/// The tile `like` of a pylon.
pub const LIKE: i32 = 597;
/// Every so many ticks it is looked for new ones, so many tiles around each player: farther than one can place.
const EVERY: u32 = 20;
const AROUND: (i32, i32) = (60, 50);

/// The kinds, with the number of their tile.
pub fn kinds(l: &Loaded) -> impl Iterator<Item = (u8, i32, Pylon)> + '_ {
    l.tiles().filter_map(|(id, t)| Some((id, t.pylon?))).zip(VANILLA_PYLONS..=u8::MAX).map(|((id, p), kind)| (kind, id, p))
}
fn kind_of(g: &Game, tile: i32) -> Option<u8> {
    kinds(&g.mods.loaded).find(|k| k.1 == tile).map(|k| k.0)
}

/// The plan of vanilla's pylon asks for vanilla's kind and makes a tile entity: ours does neither.
pub fn plan(g: &Game, like: Ref<tile_object_data::Object>) -> Ref<tile_object_data::Object> {
    let was = g.tile_object_data.read_only_data.get();
    g.tile_object_data.read_only_data.set(false);
    let o = tile_object_data::new(g, Ref::default());
    tile_object_data::full_copy_from_tile_object_data(g, &o, like);
    let one = |g: &Game, _: i32, _: i32, tile: i32, _: i32, _: i32, _: i32| {
        let there = !g.mods.pylons.stays.get() && kind_of(g, tile).is_some_and(|k| teleport_pylons_system::has_pylon_of_type(g, &g.main.pylon_system.get(), k));
        there as i32
    };
    tile_object_data::set_hook_check_if_can_place(g, &o, placement_hook::new(g, Fun::Known(Rc::new(one)), 1, 0, true));
    tile_object_data::set_hook_post_place_my_player(g, &o, Default::default());
    g.tile_object_data.read_only_data.set(was);
    o
}

fn look(g: &Game, x: std::ops::Range<i32>, y: std::ops::Range<i32>) {
    let mine: Vec<(u8, i32)> = kinds(&g.mods.loaded).map(|k| (k.0, k.1)).collect();
    let mut all = g.mods.pylons.at.borrow_mut();
    for x in x.start.max(0)..x.end.min(g.main.max_tiles_x.get()) {
        for y in y.start.max(0)..y.end.min(g.main.max_tiles_y.get()) {
            let t = g.grid.at(x, y);
            if !active(t) {
                continue;
            }
            let own = t.type_.get() as i32;
            let Some(&(kind, _)) = mine.iter().find(|m| m.1 == own) else { continue };
            if whole_of(g, x, y, own).is_some_and(|w| w.0 == (x, y)) {
                let one = teleport_pylon_info::Struct { position_in_tiles: point16::Struct { x: x as i16, y: y as i16 }, type_of_pylon: kind };
                if !all.contains(&one) {
                    all.push(one);
                }
            }
        }
    }
}

/// A world is loaded.
pub fn find(g: &Game) {
    g.mods.pylons.at.borrow_mut().clear();
    if kinds(&g.mods.loaded).next().is_some() {
        look(g, 0..g.main.max_tiles_x.get(), 0..g.main.max_tiles_y.get());
    }
}

/// After each tick.
pub fn tick(g: &Game) {
    if g.main.net_mode.get() == 1 || kinds(&g.mods.loaded).next().is_none() {
        return;
    }
    let s = &g.mods.pylons;
    s.ticks.set(s.ticks.get().wrapping_add(1));
    if s.ticks.get() % EVERY == 0 {
        for p in (0..255).map(|n| g.main.player.get().at(n as usize).get()).filter(|p| !p.is_null() && p.active.get()) {
            let at = p.position.get();
            let (x, y) = ((at.x / 16.0) as i32, (at.y / 16.0) as i32);
            look(g, x - AROUND.0..x + AROUND.0, y - AROUND.1..y + AROUND.1);
        }
    }
    let list = g.main.pylon_system.get().pylons.get();
    let tell = |one, gone| {
        if g.main.net_mode.get() == 2 {
            crate::net::broadcast_or_loopback(g, net_teleport_pylon_module::serialize_pylon_was_added_or_removed(g, one, gone));
        }
    };
    s.at.borrow_mut().retain(|one| {
        let (x, y) = (one.position_in_tiles.x as i32, one.position_in_tiles.y as i32);
        let there = inside(g, x, y) && active(g.grid.at(x, y)) && kind_of(g, g.grid.at(x, y).type_.get() as i32) == Some(one.type_of_pylon);
        if there && !list.contains(one) {
            list.add(*one);
            tell(*one, 0);
        } else if !there {
            list.remove_all(|o| o == *one);
            tell(*one, 1);
        }
        there
    });
}

/// `TeleportPylonsSystem.HandleTeleportRequest` where one of ours is the goal or the one he stands at. `false`: vanilla does it.
pub fn travel(g: &Game, to: teleport_pylon_info::Struct, who: i32) -> bool {
    let p = g.main.player.get().at(who as usize).get();
    let system = g.main.pylon_system.get();
    let reach = |o: &teleport_pylon_info::Struct| player::in_tile_entity_interaction_range(g, &p, o.position_in_tiles.x as i32, o.position_in_tiles.y as i32, 3, 4, g.tile_reach_check_settings.pylons.get());
    let near: Vec<_> = (0..system.pylons.get().count()).map(|n| system.pylons.get().get(n)).filter(reach).collect();
    if to.type_of_pylon < VANILLA_PYLONS && near.iter().all(|o| o.type_of_pylon < VANILLA_PYLONS) {
        return false;
    }
    let people = |o: &teleport_pylon_info::Struct| {
        let need = match kinds(&g.mods.loaded).find(|k| k.0 == o.type_of_pylon) {
            Some((_, _, p)) => p.npcs,
            None => teleport_pylons_system::how_many_np_cs_does_pylon_need(g, &system, *o, p.clone()),
        };
        teleport_pylons_system::does_pylon_have_enough_np_cs_around_it(g, &system, *o, need)
    };
    let biome = |o: &teleport_pylon_info::Struct| {
        if o.type_of_pylon >= VANILLA_PYLONS {
            return true;
        }
        let of = scene_metrics_scan_settings::Struct { biome_scan_center_position_in_world: utils::to_world_coordinates_point16_f32_f32(g, o.position_in_tiles, 8.0, 8.0), ..Default::default() };
        scene_metrics::scan(g, &system.scene_metrics.get(), of);
        teleport_pylons_system::does_pylon_accept_teleportation(g, &system, *o, p.clone())
    };
    let (x, y) = (to.position_in_tiles.x as i32, to.position_in_tiles.y as i32);
    let temple = !g.npc.downed_plant_boss.get() && y as f64 > g.main.world_surface.get() && inside(g, x, y) && g.grid.at(x, y).wall.get() == 87;
    let no = if near.is_empty() {
        "PlayerIsNotNearAPylon"
    } else if !system.pylons.get().contains(&to) || !people(&to) {
        "NotEnoughNPCs"
    } else if temple {
        "AccessingLihzahrdTempleEarly"
    } else if !biome(&to) {
        "NotMeetingBiomeRequirements"
    } else if !near.iter().any(people) {
        "NotEnoughNPCsAtCurrentPylon"
    } else if !near.iter().any(|o| people(o) && biome(o)) {
        "NotMeetingBiomeRequirements"
    } else {
        ""
    };
    if !no.is_empty() {
        let key = Str::new(&format!("Net.CannotTeleportToPylonBecause{no}"));
        crate::sync::send_chat_message_to_client(g, crate::given::text(g, &key, &[]), g.chat_colors.server_message.get(), who);
        return true;
    }
    let mut at = utils::to_world_coordinates_point16_f32_f32(g, to.position_in_tiles, 8.0, 8.0);
    at.y -= player::get_height_offset_boost(g, &p) as f32;
    let kind = to.type_of_pylon as i32;
    player::teleport(g, &p, at, 9, kind);
    p.velocity.set(Default::default());
    if g.main.net_mode.get() == 2 {
        remote_client::check_section(g, p.who_am_i.get(), p.position.get(), 1);
        net_message::send_data(g, 65, -1, -1, Default::default(), 0, p.who_am_i.get() as f32, at.x, at.y, 9, 0, kind);
    }
    true
}
