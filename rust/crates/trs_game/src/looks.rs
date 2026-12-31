//! Kind 0x98 (plan 80, V-1 to V-5): what only the drawing needs and the snapshot does not carry. The client reads it in `trs_client/src/looks.rs`.
//! Nothing the player does depends on it.

use crate::game::Game;
use crate::state::{collision, dangerous_dungeon_curse as curse, flexible_tile_wand, framing, item, lantern_night, npc, player, sandstorm, smart_cursor_helper, tile, world_gen, world_item};
use trs_worldgen::rt::Ref;
use trs_worldgen::vals::Vector2;

pub const KIND: u8 = 0x98;
/// The projectiles others look for by their key (`ProjectileKey.TryGetActive` in the draws): the target of 460, the head of 644, the dragon's parts.
const KEYED: [i32; 7] = [461, 643, 625, 626, 627, 628, 1022];

fn bits(all: &[bool]) -> u8 {
    all.iter().enumerate().map(|(i, v)| (*v as u8) << i).sum()
}

/// An effect of `ParticleOrchestrator` (V-6). From 210 on, calls about the fish at a bobber: pinged, pushed away, drawn to it; `info` is the item.
pub struct Particles {
    pub kind: u8,
    pub at: [f32; 2],
    pub movement: [f32; 2],
    pub info: i32,
    pub who: u8,
}
/// The most of them in a tick.
const PARTICLES: usize = 2000;

/// The calls of `ParticleOrchestrator` that are no effects of their own. `RepelAt` is not among them: the client sees the players move.
pub fn called(g: &Game, what: &str, n: &[f64]) -> Option<Particles> {
    let fish = |kind| Some(Particles { kind, at: [0.0; 2], movement: [0.0; 2], info: n[0] as i32, who: 0 });
    match what.rsplit('.').next()? {
        "PingFakeFish" => fish(210),
        "PushAwayFakeFish" => fish(211),
        "MagnetFakeFish" => fish(212),
        "SpawnLightningExplosionDust" => {
            let color = crate::state::projectile::get_lightning_color(g, 1091).packed();
            Some(Particles { kind: 204, at: [n[0] as f32, n[1] as f32], movement: [0.0; 2], info: color as i32, who: 0 })
        }
        _ => None,
    }
}

/// V-9: the marks around the local player's pointer.
fn own(g: &Game, p: &Ref<player::Object>, b: &mut Vec<u8>) {
    let (m, at) = (&g.main, |x: i32, y: i32| framing::get_tile_safely_i32_i32(g, x, y));
    // The arrow of the smart cursor's held direction: only where a tile could go.
    let free = m.smart_cursor_showing.get() && smart_cursor_helper::get_locked_desired_direction2(g).is_some_and(|d| {
        let (x, y) = (m.smart_cursor_x.get() + d.x, m.smart_cursor_y.get() + d.y);
        let inside = x >= 0 && y >= 0 && x < m.max_tiles_x.get() && y < m.max_tiles_y.get();
        inside && (!tile::active(g, at(x, y)) || player::place_thing_is_replaceable_block(g, p, at(x, y)))
    });
    b.push(bits(&[p.ruler_line.get(), p.ruler_grid.get(), p.has_rainbow_cursor.get(), free, g.npc.downed_slime_king.get(), g.npc.downed_fishron.get(), p.headcovered.get()]));
    let old = p.shadow_pos.get().at(2).get();
    [old.x, old.y, p.music_dist.get()].iter().for_each(|v| b.extend(v.to_le_bytes()));
    // What the item in hand looks like at the pointer, and what it would use up.
    let held = player::get_held_item(g, p);
    let shown = player::biome_campfire_hold_style(g, p, player::biome_torch_hold_style(g, p, held.type_.get()));
    let wand = item::get_flexible_tile_wand(g, &held);
    let (mut option, mut used) = Default::default();
    let used = if !wand.is_null() && wand.shows_hover_ammo_icon.get()
        && flexible_tile_wand::try_get_placement_option(g, &wand, p.clone(), g.player.flexible_wand_random_seed.get(), g.player.flexible_wand_cycle_offset.get(), &mut option, &mut used)
    {
        used.type_.get()
    } else {
        0
    };
    [shown, used].iter().for_each(|v| b.extend(v.to_le_bytes()));
    let curse = if p.inside_unbreakable_walls.get() { curse::get_progress_player_needs_to_match(g, p.clone()) - curse::get_progress_player_can_safely_match(g) } else { 0 };
    b.push(curse.clamp(0, 255) as u8);
    b.extend((p.sun_scorch_counter.get() as u16).to_le_bytes());
    let m = &g.main;
    let others = [&m.drunk_world, &m.get_good_world, &m.tenth_anniversary_world, &m.not_the_bees_world, &m.remix_world, &m.no_traps_world, &m.zenith_world, &m.skyblock_world];
    let only_dont_starve = m.dont_starve_world.get() && !others.iter().any(|w| w.get());
    let carried = [p.vortex_monolith_shader.get(), p.nebula_monolith_shader.get(), p.stardust_monolith_shader.get(), p.solar_monolith_shader.get(), p.moon_lord_monolith_shader.get(), p.blood_moon_monolith_shader.get(), p.dont_starve_shader.get(), p.noir_shader.get()];
    b.extend([bits(&carried), bits(&[p.crt_monolith_shader.get(), p.retro_monolith_shader.get(), p.shimmer_monolith_shader.get(), g.main.dont_starve_world.get(), only_dont_starve])]);
    // How many tiles the aim of the keyboard may go away with the item in hand, as with a controller (`PlayerInput.GamePadInput`); a tool that shoots only as far as it digs.
    let (sets, kind) = (&g.item_id_sets, held.type_.get() as usize);
    let tool = held.pick.get() > 0 || held.axe.get() > 0 || held.hammer.get() > 0;
    let builds = held.create_tile.get() >= 0 || held.create_wall.get() > 0 || held.tile_wand.get() > 0;
    let mut more = held.tile_boost.get() + sets.gamepad_extra_range.get().at(kind).get();
    if builds {
        more += p.block_range.get();
    } else if held.shoot.get() > 0 && !tool {
        more += if p.yoyo_string.get() && sets.yoyo.get().at(kind).get() { 5 } else { 10 };
    }
    more += if sets.gamepad_whole_screen_use_range.get().at(kind).get() { 30 } else { 0 };
    b.extend([g.player.tile_range_x.get(), g.player.tile_range_y.get()].map(|v| (v + more).clamp(0, 255) as u8));
    // How long one of what he builds with takes (0: nothing to build with), and whether the item shoots.
    b.extend([if builds { held.use_time.get().clamp(0, 255) as u8 } else { 0 }, (held.shoot.get() > 0) as u8]);
}

/// The enemies the keyboard can lock on to, while it asks for them (`Game::lock_on`): vanilla's lock-on of the controller (`LockOnHelper.RefreshTargets`, `ValidTarget`,
/// `PredictedPosition`). The client chooses among them, and leaves out those in the dark.
fn targets(g: &Game, p: &Ref<player::Object>) -> Vec<Vec<u8>> {
    if !g.lock_on.get() || p.dead.get() {
        return vec![];
    }
    let (sets, kind) = (&g.item_id_sets, player::get_held_item(g, p).type_.get() as usize);
    let (never, through) = (sets.never_locks_on.get().at(kind).get(), sets.lock_on_ignores_collision.get().at(kind).get());
    let from = [p.position.get().x + p.width.get() as f32 / 2.0, p.position.get().y + p.height.get() as f32 / 2.0];
    let free = |to: [f32; 2]| {
        let [a, b] = [from, to].map(|v| Vector2::new_f32_f32(v[0], v[1]));
        collision::can_hit_vector2_i32_i32_vector2_i32_i32(g, a, 0, 0, b, 0, 0) || collision::can_hit_line(g, a, 0, 0, b, 0, 0)
    };
    let all = g.main.npc.get();
    let rows = (0..all.len().min(200) as usize).filter_map(|i| {
        let n = all.at(i).get();
        if n.is_null() || !n.active.get() || n.dont_take_damage.get() || n.friendly.get() || n.life.get() < 1 || n.immortal.get() || npc::get_is_like_a_town_npc(g, &n) {
            return None;
        }
        // A mimic that has not woken up yet.
        if n.ai_style.get() == 25 && n.ai.get().at(0).get() == 0.0 {
            return None;
        }
        let (corner, size) = ([n.position.get().x, n.position.get().y], [n.width.get() as f32, n.height.get() as f32]);
        let middle = [corner[0] + size[0] / 2.0, corner[1] + size[1] / 2.0];
        // What the screen can show (`Main.MaxWorldViewSize`).
        if (middle[0] - from[0]).abs() > 960.0 + size[0] / 2.0 || (middle[1] - from[1]).abs() > 600.0 + size[1] / 2.0 {
            return None;
        }
        let ahead = (middle[0] - from[0]).hypot(middle[1] - from[1]) / 2000.0 * 45.0;
        let mut aim = [middle[0] + n.velocity.get().x * ahead, middle[1] + n.velocity.get().y * ahead];
        for _ in 0..sets.lock_on_aim_above.get().at(kind).get() {
            let (x, y) = ((aim[0] as i32) >> 4, ((aim[1] as i32) >> 4) - 4);
            if aim[1] <= 100.0 || !world_gen::in_world_i32_i32_i32(g, x, y, 10) || world_gen::solid_tile_i32_i32_bool(g, x, y, false) {
                break;
            }
            aim[1] -= 16.0;
        }
        if let Some(falls) = sets.lock_on_aim_compensation.get().at(kind).get() {
            aim[1] -= (n.height.get() / 2) as f32;
            let way = [aim[0] - from[0], aim[1] - from[1]];
            let long = way[0].hypot(way[1]);
            let [x, y] = if long > 0.0 { way.map(|v| v / long) } else { [0.0; 2] };
            let by = (long / 700.0).powi(2) * 700.0 * falls;
            aim = [aim[0] - x * by, aim[1] + (y - 1.0) * by];
        }
        let mut r = (i as u16).to_le_bytes().to_vec();
        [corner[0], corner[1], size[0], size[1], aim[0], aim[1]].iter().for_each(|v| r.extend(v.to_le_bytes()));
        r.push((!never && (through || free(aim) || free(middle))) as u8);
        Some(r)
    });
    rows.collect()
}

pub fn frame(g: &Game, particles: &[Particles]) -> Vec<u8> {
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
            weapon, m.vampire_seed.get(), p.blue_lightning.get(), p.red_lightning.get(),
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
    // The number on the shield beside the armour.
    b.extend((local.stat_defense.get() as i16).to_le_bytes());
    own(g, &local, &mut b);
    crate::furniture::write(g, &mut b);
    // V-6: the effects that began.
    let rows = particles.iter().take(PARTICLES).map(|p| {
        let mut r = vec![p.kind, p.who];
        [p.at[0], p.at[1], p.movement[0], p.movement[1]].iter().for_each(|v| r.extend(v.to_le_bytes()));
        r.extend(p.info.to_le_bytes());
        r
    });
    list(&mut b, rows.collect());
    list(&mut b, targets(g, &local));
    b
}
