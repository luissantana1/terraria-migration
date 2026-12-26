//! Kind 0x98 (plan 80, V-1 to V-4): what only the drawing needs and the snapshot does not carry. The client reads it in `trs_client/src/looks.rs`.
//! Nothing the player does depends on it.

use crate::game::Game;
use crate::state::{lantern_night, player, sandstorm, world_item};
use trs_worldgen::vals::Vector2;

pub const KIND: u8 = 0x98;
/// The projectiles others look for by their key (`ProjectileKey.TryGetActive` in the draws): the target of 460, the head of 644, the dragon's parts.
const KEYED: [i32; 6] = [461, 643, 625, 626, 627, 628];

fn bits(all: &[bool]) -> u8 {
    all.iter().enumerate().map(|(i, v)| (*v as u8) << i).sum()
}

pub fn frame(g: &Game) -> Vec<u8> {
    let m = &g.main;
    let mut b = vec![KIND];
    b.extend((m.wof_npc_index.get() as i16).to_le_bytes());
    b.extend(m.wof_draw_area_top.get().to_le_bytes());
    b.extend(m.wof_draw_area_bottom.get().to_le_bytes());
    b.push(m.invasion_type.get() as u8);
    b.push(bits(&[m.slime_rain.get(), lantern_night::get_lanterns_up(g), sandstorm::show_sandstorm_visuals(g)]));
    b.extend(g.sandstorm.severity.get().to_le_bytes());

    let list = |b: &mut Vec<u8>, rows: Vec<Vec<u8>>| {
        b.extend((rows.len() as u16).to_le_bytes());
        b.extend(rows.concat());
    };
    let items = m.item.get();
    let items = (0..items.len().min(400) as usize).filter_map(|i| {
        let t = items.at(i).get();
        if t.is_null() || !world_item::get_active(g, &t) {
            return None;
        }
        let mut r = (i as u16).to_le_bytes().to_vec();
        r.push(bits(&[t.shimmered.get(), t.on_conveyor.get()]));
        r.extend(t.shimmer_time.get().to_le_bytes());
        r.extend(t.time_since_item_spawned.get().to_le_bytes());
        Some(r)
    });
    list(&mut b, items.collect());
    let projs = m.projectile.get();
    let projs = (0..projs.len().min(1000) as usize).filter_map(|i| {
        let p = projs.at(i).get();
        if p.is_null() || !p.active.get() || (p.draw_layer.get() == 0 && !KEYED.contains(&p.type_.get())) {
            return None;
        }
        let mut r = (i as u16).to_le_bytes().to_vec();
        r.push(p.draw_layer.get() as u8);
        r.extend(p.key.get().bits.to_le_bytes());
        Some(r)
    });
    list(&mut b, projs.collect());
    let npcs = m.npc.get();
    let npcs = (0..npcs.len().min(200) as usize).filter(|i| {
        let n = npcs.at(*i).get();
        !n.is_null() && n.active.get() && n.behind_tiles.get()
    });
    list(&mut b, npcs.map(|i| (i as u16).to_le_bytes().to_vec()).collect());
    let mine = m.my_player.get();
    let local = m.player.get().at(mine as usize).get();
    let players = m.player.get();
    let players = (0..255usize).filter_map(|i| {
        let p = players.at(i).get();
        if p.is_null() || !p.active.get() {
            return None;
        }
        // Whom the local player's shield covers, and whose shield covers the local player (`DrawPaladinsShield`).
        let other = i as i32 != mine && !local.dead.get();
        let covered = other && local.has_paladin_shield.get() && !p.dead.get() && player::can_defend_with_paladins_shield(g, &local, p.team.get());
        let covers = other && local.defended_by_paladin.get() && player::can_defend_with_paladins_shield(g, &p, local.team.get());
        let (home, used) = (p.potion_of_return_home_position.get(), p.potion_of_return_original_use_position.get());
        let flags = [p.tongued.get(), p.inferno.get() && !p.out_of_range.get(), covered, covers, player::get_is_locked_to_a_tile(g, &p), home.is_some() && used.is_some()];
        let mut r = vec![i as u8, bits(&flags)];
        if let (Some(Vector2 { x, y }), Some(u)) = (home, used) {
            [x, y, u.x, u.y].iter().for_each(|v| r.extend(v.to_le_bytes()));
        }
        Some(r)
    });
    list(&mut b, players.collect());
    // V-4: what the local player's potions show in the tiles, and whether the dials can be used.
    b.push(bits(&[local.danger_sense.get(), local.find_treasure.get(), local.biome_sight.get(), local.ice_skate.get(), local.fire_walk.get(), m.get_good_world.get(), m.dont_starve_world.get()]));
    b.push(bits(&[m.sundial_cooldown.get() == 0, m.moondial_cooldown.get() == 0]));
    b
}
