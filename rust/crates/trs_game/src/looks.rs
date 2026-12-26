//! Kind 0x98 (plan 80, V-1 to V-5): what only the drawing needs and the snapshot does not carry. The client reads it in `trs_client/src/looks.rs`.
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
        let flags = [p.tongued.get(), p.inferno.get() && !p.out_of_range.get(), covered, covers, player::get_is_locked_to_a_tile(g, &p), home.is_some() && used.is_some(), p.wings.get() == 38, p.wings.get() == 45];
        let mut r = vec![i as u8, bits(&flags), p.beard.get() as u8];
        // V-8: the buffs one sees on him, in the order of `trs_present::player_buffs`.
        let weapon = p.withered_weapon.get() && p.item_animation.get() > 0 && player::get_held_item(g, &p).damage.get() > 0;
        let buffs = [
            p.honey.get(), p.dryad_ward.get(), p.poisoned.get(), p.venom.get(), p.chlorophyte_spore.get(), p.on_fire.get(), p.on_fire2.get(), p.on_fire3.get(),
            p.dripping.get(), p.dripping_slime.get(), p.dripping_sparkle_slime.get(), p.ichor.get(), p.electrified.get(), p.burned.get(), p.on_frost_burn.get(), p.on_frost_burn2.get(),
            p.no_items.get(), p.blind.get(), p.bleed.get(), p.palladium_regen.get() && p.stat_life.get() < p.stat_life_max2.get(), p.love_struck.get(), p.stinky.get(), p.slow_ogre_spit.get(), p.withered_armor.get(),
            weapon, m.vampire_seed.get(),
        ];
        buffs.chunks(8).for_each(|c| r.push(bits(c)));
        r.push([p.nebula_level_life.get(), p.nebula_level_mana.get(), p.nebula_level_damage.get()].iter().rev().fold(0, |b, l| b << 2 | (*l).clamp(0, 3) as u8));
        if let (Some(Vector2 { x, y }), Some(u)) = (home, used) {
            [x, y, u.x, u.y].iter().for_each(|v| r.extend(v.to_le_bytes()));
        }
        // V-8: where he was, for the wings that leave a trail.
        if p.wings.get() == 38 {
            (0..3).map(|k| p.shadow_pos.get().at(k).get()).for_each(|v| [v.x, v.y].iter().for_each(|v| r.extend(v.to_le_bytes())));
        }
        if p.wings.get() == 45 {
            let last = p.available_advanced_shadows_count.get();
            r.extend((0..31).map(|k| if k < last { player::get_advanced_shadow(g, &p, k).body_frame_index as u8 } else { 0 }));
        }
        Some(r)
    });
    list(&mut b, players.collect());
    // V-4: what the local player's potions show in the tiles, and whether the dials can be used.
    b.push(bits(&[local.danger_sense.get(), local.find_treasure.get(), local.biome_sight.get(), local.ice_skate.get(), local.fire_walk.get(), m.get_good_world.get(), m.dont_starve_world.get()]));
    b.push(bits(&[m.sundial_cooldown.get() == 0, m.moondial_cooldown.get() == 0]));
    // V-7: how much of the lava he sees through.
    b.extend(local.lava_opacity.get().to_le_bytes());
    crate::furniture::write(g, &mut b);
    b
}
