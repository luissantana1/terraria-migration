//! `AmbienceServer.Update`: which bird, balloon or bat crosses the sky next, and for whom. The server decides it and tells everybody
//! (`NetAmbienceModule`), so all see the same; where it flies follows from the number that comes with it. The translator leaves this class out but for
//! its fields: its conditions are functions in a dictionary.

use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::Ref;

/// The module's place in `NetworkInitializer.Load`.
const MODULE: i32 = 3;
const HELLBATS: u8 = 18;
/// `SkyEntityType` in the order the conditions were put into vanilla's dictionary: birds, wyvern, airship, balloon, eyeball, butterflies, kite, vulture,
/// bats, pixies, seagulls, slime balloons, gastropods, pegasus, eater of souls, crimera, hellbats.
const ORDER: [u8; 17] = [0, 1, 2, 3, 4, 8, 9, 10, 7, 11, 12, 13, 14, 15, 16, 17, HELLBATS];

/// `_spawnConditions`.
fn may_come(g: &Game, kind: u8) -> bool {
    let m = &g.main;
    let (day, windy, dry) = (m.day_time.get(), main::get_is_it_a_happy_windy_day(g), !main::get_is_it_raining(g));
    let sunny = dry && day && !m.eclipse.get();
    let calm_night = dry && !day && !m.blood_moon.get() && !m.pumpkin_moon.get() && !m.snow_moon.get();
    match kind {
        0 | 10 | 12 | 15 => sunny,
        1 => sunny && m.hard_mode.get(),
        2 | 13 => sunny && windy,
        3 => sunny && !windy,
        4 => !day,
        7 => sunny && m.time.get() > 40500.0 || calm_night,
        8 => sunny && !windy && !npc::get_too_windy_for_butterflies(g) && g.npc.butterfly_chance.get() < 6,
        9 => day && !m.eclipse.get() && windy,
        11 | 16 | 17 => sunny || calm_night,
        14 => calm_night,
        _ => kind == HELLBATS,
    }
}
/// `_secondarySpawnConditionsPerPlayer`: some belong to a biome.
fn at_home(g: &Game, kind: u8, p: &Ref<player::Object>) -> Option<bool> {
    Some(match kind {
        10 => player::get_zone_desert(g, p),
        11 | 14 | 15 => player::get_zone_hallow(g, p),
        12 => player::get_zone_beach(g, p),
        16 => player::get_zone_corrupt(g, p),
        17 => player::get_zone_crimson(g, p),
        7 => player::get_zone_jungle(g, p),
        _ => return None,
    })
}
fn sees_sky(g: &Game, p: &Ref<player::Object>) -> bool {
    p.position.get().y as f64 <= g.main.world_surface.get() * 16.0 + 1600.0
}
fn sees_hell(g: &Game, p: &Ref<player::Object>) -> bool {
    p.position.get().y >= ((main::get_underworld_layer(g) - 100) * 16) as f32
}
fn right_height(g: &Game, kind: u8, p: &Ref<player::Object>) -> bool {
    if kind == HELLBATS { sees_hell(g, p) } else { sees_sky(g, p) }
}
/// `FindPlayerThatCanSeeBackgroundAmbience`.
fn somebody(g: &Game) -> Option<Ref<player::Object>> {
    let all = g.main.player.get();
    let see: Vec<_> = (0..all.len() as usize).map(|i| all.at(i).get()).filter(|p| p.active.get() && (sees_sky(g, p) || sees_hell(g, p))).collect();
    (!see.is_empty()).then(|| see[g.rand().next_i32(see.len() as i32) as usize].clone())
}
/// `NetAmbienceModule.SerializeSkyEntitySpawn`, to everybody.
fn tell(g: &Game, p: &Ref<player::Object>, kind: u8) {
    let seed = g.rand().next();
    let w = super::packet(MODULE);
    w.write_u8(p.who_am_i.get() as u8);
    w.write_i32(seed);
    w.write_u8(kind);
    super::broadcast_or_loopback(g, w);
}

pub fn update(g: &Game) {
    let s = g.main.ambience_server.get();
    if s.is_null() {
        return;
    }
    let forced = s.forced_spawns.get();
    for f in forced.to_vec().into_iter().rev() {
        let p = if f.target_player == -1 { somebody(g) } else { Some(g.main.player.get().at(f.target_player as usize).get()) };
        if let Some(p) = p.filter(|p| right_height(g, f.sky_entity_type, p)) {
            tell(g, &p, f.sky_entity_type);
        }
    }
    forced.clear();
    if s.updates_until_next_attempt.get() > 0 {
        return s.updates_until_next_attempt.set(s.updates_until_next_attempt.get() - g.main.day_rate.get());
    }
    ambience_server::reset_spawn_time(g, &s);
    let may: Vec<u8> = ORDER.into_iter().filter(|k| may_come(g, *k)).collect();
    let Some(p) = somebody(g) else { return };
    let mut some: Vec<u8> = may.iter().copied().filter(|k| right_height(g, *k, &p) && at_home(g, *k, &p) == Some(true)).collect();
    if some.is_empty() || g.rand().next_i32(5) < 3 {
        some = may.into_iter().filter(|k| right_height(g, *k, &p) && at_home(g, *k, &p) != Some(false)).collect();
    }
    if !some.is_empty() {
        tell(g, &p, some[g.rand().next_i32(some.len() as i32) as usize]);
    }
}
