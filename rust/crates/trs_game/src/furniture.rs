//! The last part of kind 0x98 (plan 80, V-5): what stands on furniture near the player, and the critters and kites on their anchors.
//! Mannequins and hat racks go out as player rows, critters as NPC rows, kites and what a mannequin holds as projectile rows, each in the snapshot's own
//! form: the client draws them as it draws the living ones (`trs_client/src/furniture.rs`).

use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::{Arr, List, Rand, Ref};
use trs_worldgen::vals::Vector2;

/// Tiles around the player whose furniture goes out: a view of 1920 by 1200, and what a scope adds.
const REACH: [i32; 2] = [130, 90];
/// The slots nobody uses: the row writers read the game's own arrays.
const PLAYER: usize = 255;
const NPC: usize = 200;
const SHOT: usize = 1000;
/// `DisplayDollPoseID`.
const STANDING: i32 = 0;
const SITTING: i32 = 1;
const JUMPING: i32 = 2;
const WALKING: i32 = 3;
const TILE_PAINT: i32 = 3000;

#[derive(Default)]
struct Rows {
    entities: Vec<Vec<u8>>,
    players: Vec<Vec<u8>>,
    trails: Vec<Vec<u8>>,
    points: Vec<Vec<u8>>,
}

fn bytes(f: impl FnOnce(List<u8>)) -> Vec<u8> {
    let l = List::new();
    f(l.clone());
    l.to_vec()
}

impl Rows {
    fn person(&mut self, g: &Game, p: &Ref<player::Object>, index: i32) {
        let (all, was) = (g.main.player.get(), p.who_am_i.get());
        let slot = all.at(PLAYER).get();
        all.at(PLAYER).set(p.clone());
        let (e, s) = (host_write::player_row(g, PLAYER as i32), host_write::player_snap_of(g, PLAYER as i32));
        all.at(PLAYER).set(slot);
        p.who_am_i.set(was);
        e.index.set(index);
        s.index.set(index);
        (e.prev_x.set(e.x.get()), e.prev_y.set(e.y.get()));
        self.entities.push(bytes(|b| host_write_entity_snap::write(g, &e, b)));
        self.players.push(bytes(|b| host_write_player_snap::write(g, &s, b)));
    }

    fn shot(&mut self, g: &Game, p: &Ref<projectile::Object>, index: i32, owner: i32) -> Ref<host_write_entity_snap::Object> {
        let all = g.main.projectile.get();
        let slot = all.at(SHOT).get();
        all.at(SHOT).set(p.clone());
        let e = host_write::projectile_row(g, SHOT as i32);
        all.at(SHOT).set(slot);
        e.index.set(index);
        e.owner.set(owner as i16);
        (e.prev_x.set(e.x.get()), e.prev_y.set(e.y.get()));
        e
    }

    fn trail(&mut self, kind: u8, index: i32, type_: i32, points: impl ExactSizeIterator<Item = (Vector2, f32, i32)>) {
        let mut r = vec![kind];
        [index, type_, points.len() as i32].iter().for_each(|v| r.extend(v.to_le_bytes()));
        self.trails.push(r);
        for (at, turn, dir) in points {
            let mut r = [at.x, at.y, turn].map(f32::to_le_bytes).concat();
            r.push(dir as i8 as u8);
            self.points.push(r);
        }
    }
}

fn near(centre: [i32; 2], x: i32, y: i32) -> bool {
    (x - centre[0]).abs() <= REACH[0] && (y - centre[1]).abs() <= REACH[1]
}

/// What `TEDisplayDoll.Draw` and `TEHatRack.Draw` do first.
fn undress(g: &Game, p: &Ref<player::Object>) {
    player::reset_effects(g, p);
    player::reset_visible_accessories(g, p);
}

/// `TEDisplayDoll.Draw` (TEDisplayDoll.cs 339) up to the renderer.
fn mannequin(g: &Game, t: &Ref<tile_entity::Object>, x: i32, y: i32, index: i32, rows: &mut Rows) {
    let p = t.te_display_doll_doll_player.get();
    let (equip, dyes) = (t.te_display_doll_equip.get(), t.te_display_doll_dyes.get());
    for i in 0..8 {
        p.armor.get().at(i).set(equip.at(i).get());
        p.dye.get().at(i).set(dyes.at(i).get());
    }
    let item = t.te_display_doll_misc.get().at(0).get();
    p.inventory.get().at(0).set(item.clone());
    let tile = framing::get_tile_safely_i32_i32(g, x, y);
    let frame_x = tile.frame_x.get() as i32;
    p.direction.set(if frame_x % 72 == 36 { 1 } else { -1 });
    player::set_male(g, &p, frame_x / 72 != 1);
    p.is_display_doll_or_inanimate.set(true);
    undress(g, &p);
    player::update_dyes(g, &p);
    player::display_doll_update(g, &p);
    player::update_social_shadow(g, &p);
    p.body_frame_counter.set(0.0);
    p.head_frame_counter.set(0.0);
    p.leg_frame_counter.set(0.0);
    p.wing_frame_counter.set(0);
    let sit = |on: bool| {
        let mut s = p.sitting.get();
        s.is_sitting = on;
        p.sitting.set(s);
    };
    sit(false);
    p.item_animation_max.set(0);
    p.item_animation.set(0);
    let saddle = equip.at(8).get();
    let kind = if item::get_is_air(g, &saddle) { -1 } else { saddle.mount_type.get() };
    let mount = p.mount.get();
    if crate::mods::mount_number(g, mount.clone()) != kind {
        if kind == -1 {
            mount::dismount(g, &mount, p.clone(), false);
        } else {
            mount::set_mount(g, &mount, kind, p.clone());
        }
    }
    p.misc_dyes.get().at(3).set(dyes.at(8).get());
    p.misc_dyes.get().at(2).set(dyes.at(8).get());
    let own = t.te_display_doll_pose.get() as i32;
    let mut pose = if te_display_doll::is_valid_pose(g, t, own) { own } else { STANDING };
    if kind != -1 {
        mount.frame_counter.set(0.0);
        if pose == SITTING || pose == JUMPING {
            pose = STANDING;
        }
    }
    let poses = |style: i32| {
        let mut l = List::default();
        g.te_display_doll.supported_use_style_poses.get().try_get_value(&style, &mut l);
        if l.is_null() { None } else { l.to_vec().into_iter().find(|p: &te_display_doll_display_doll_pose::Struct| p.pose == own) }
    };
    let mut lower = 0;
    p.velocity.set(Vector2 { x: 0.0, y: 0.0 });
    match pose {
        STANDING => {}
        WALKING => {
            p.velocity.set(Vector2 { x: p.direction.get() as f32, y: 0.0 });
            let mut f = p.leg_frame.get();
            f.y = f.height * 9;
            p.leg_frame.set(f);
            let mut b = p.body_frame.get();
            b.y = f.y;
            p.body_frame.set(b);
        }
        SITTING => {
            sit(true);
            lower = 14;
        }
        JUMPING => p.velocity.set(Vector2 { x: 0.0, y: 1.0 }),
        _ => {
            if let Some(use_) = poses(item.use_style.get()) {
                p.item_animation_max.set(1000);
                p.item_animation.set((1000.0 * use_.item_animation_percent) as i32);
                p.item_rotation.set(use_.item_aim_radians.map_or(0.0, |r| if p.direction.get() == -1 { r * -1.0 } else { r }));
            }
        }
    }
    player::player_frame(g, &p);
    p.position.set(Vector2 { x: ((x + 1) * 16 - p.width.get() / 2) as f32, y: ((y + 3) * 16 - p.height.get() - 6 + lower) as f32 });
    p.last_visualized_selected_item.set(item.clone());
    player::item_check_emit_held_item_light(g, &p, item.clone());
    player::animate_player_and_get_item_frame(g, &p, 0.0, item.clone());
    p.held_proj.set(-1);
    let mut held = None;
    if !item.is_null() && !item::get_is_air(g, &item) && item.shoot.get() > 0 {
        let shot = g.te_display_doll.projectile_dummy.get();
        projectile::set_defaults(g, &shot, item.shoot.get());
        shot.is_a_preview_display_doll.set(true);
        let other = if shot.type_.get() >= 0 { g.projectile_id_sets.display_doll_draw_use_style.get().at(shot.type_.get() as usize).get() } else { -1 };
        let mut drawn = false;
        if let Some(use_) = poses(if other > -1 { other } else { item.use_style.get() }) {
            projectile::ai_display_doll(g, &shot, p.clone(), item.clone(), use_, &mut drawn);
        }
        held = drawn.then_some(shot);
    }
    p.is_fullbright.set(tile::fullbright_block(g, tile));
    p.skin_dye_packed.set(tile::color(g, tile) as i32 + TILE_PAINT);
    if let Some(shot) = &held {
        let e = rows.shot(g, shot, index, index);
        rows.entities.push(bytes(|b| host_write_entity_snap::write(g, &e, b)));
        // The renderer's override: the player's row says which layer holds it.
        let all = g.main.projectile.get();
        let slot = all.at(SHOT).get();
        all.at(SHOT).set(shot.clone());
        p.held_proj.set(SHOT as i32);
        rows.person(g, &p, index);
        p.held_proj.set(-1);
        all.at(SHOT).set(slot);
    } else {
        rows.person(g, &p, index);
    }
}

/// `TEHatRack.Draw` (TEHatRack.cs 165): the same player twice.
fn hat_rack(g: &Game, t: &Ref<tile_entity::Object>, x: i32, y: i32, index: i32, rows: &mut Rows) {
    let p = t.te_hat_rack_doll_player.get();
    p.direction.set(if framing::get_tile_safely_i32_i32(g, x, y).frame_x.get() % 216 == 54 { 1 } else { -1 });
    player::set_male(g, &p, true);
    p.is_display_doll_or_inanimate.set(true);
    p.is_hat_rack_doll.set(true);
    let base = [(x as f32 + 1.5) * 16.0, ((y + 4) * 16) as f32];
    for (k, by) in [[14.0, -2.0], [12.0, 16.0]].into_iter().enumerate() {
        p.armor.get().at(0).set(t.te_hat_rack_items.get().at(k).get());
        p.dye.get().at(0).set(t.te_hat_rack_dyes.get().at(k).get());
        undress(g, &p);
        p.invis.set(true);
        player::update_dyes(g, &p);
        player::display_doll_update(g, &p);
        p.skip_animating_values_in_player_frame.set(k == 1);
        player::player_frame(g, &p);
        p.skip_animating_values_in_player_frame.set(false);
        p.direction.set(-p.direction.get());
        p.position.set(Vector2 { x: base[0] + (-p.width.get() / 2) as f32 + p.direction.get() as f32 * by[0], y: base[1] + (-p.height.get() - 6) as f32 + by[1] });
        rows.person(g, &p, index + k as i32);
    }
}

/// `LeashedCritter.Draw`: the critter's row; whether it swims in a bubble.
fn critter(g: &Game, l: &Ref<leashed_entity::Object>, index: i32, rows: &mut Rows) -> bool {
    leashed_critter::v_copy_to_dummy(g, l);
    let n = g.leashed_critter.dummy.get();
    let (by, at, net) = (leashed_critter::v_get_draw_offset(g, l), n.position.get(), l.leashed_critter_net_offset.get());
    n.position.set(Vector2 { x: at.x + net.x + by.x, y: at.y + net.y + by.y });
    let all = g.main.npc.get();
    let slot = all.at(NPC).get();
    all.at(NPC).set(n.clone());
    let e = host_write::npc_row(g, NPC as i32, false, Arr::new(4), Arr::new(4));
    all.at(NPC).set(slot);
    let kind = l.leashed_critter_npc_type.get();
    e.index.set(index);
    e.type_.set(kind);
    let v = l.velocity.get();
    (e.prev_x.set(e.x.get() - v.x), e.prev_y.set(e.y.get() - v.y));
    rows.entities.push(bytes(|b| host_write_entity_snap::write(g, &e, b)));
    let old = l.shimmer_fly_leashed_critter_old_positions.get();
    if !old.is_null() && old.len() > 0 {
        rows.trail(1, index, kind, (0..old.len() as usize).map(|i| (old.at(i).get(), 0.0, 0)));
    }
    leashed_critter::should_draw_bubble(g, l)
}

/// `LeashedKite.Draw`: the kite's row and trail.
fn kite(g: &Game, l: &Ref<leashed_entity::Object>, index: i32, rows: &mut Rows) {
    leashed_kite::copy_to_dummy(g, l);
    let p = g.leashed_kite.dummy.get();
    let (at, net) = (p.position.get(), l.leashed_kite_net_offset.get());
    p.position.set(Vector2 { x: at.x + net.x, y: at.y + net.y });
    let e = rows.shot(g, &p, index, PLAYER as i32);
    e.ai_style.set(160);
    e.glow_mask.set(-1);
    rows.entities.push(bytes(|b| host_write_entity_snap::write(g, &e, b)));
    let (pos, rot, dir) = (l.leashed_kite_old_pos.get(), l.leashed_kite_old_rot.get(), l.leashed_kite_old_sprite_direction.get());
    if !pos.is_null() {
        let all: Vec<_> = (0..pos.len() as usize).map(|i| (pos.at(i).get(), rot.at(i).get(), dir.at(i).get())).collect();
        rows.trail(2, index, p.type_.get(), all.into_iter());
    }
}

/// Writes the part. Its random numbers are its own: the game's must not depend on what somebody looks at.
pub fn write(g: &Game, b: &mut Vec<u8>) {
    let rand = g.main.rand.get();
    g.main.rand.set(Ref::new(Rand::new(g.main.game_update_count.get() as i32)));
    let me = g.main.player.get().at(g.main.my_player.get() as usize).get();
    let centre = [(me.position.get().x / 16.0) as i32, (me.position.get().y / 16.0) as i32];
    let (mut items, mut rows, mut next) = (Vec::new(), Rows::default(), 1000);
    let mut dolls = Vec::new();
    for t in g.tile_entity.by_id.get().to_vec().into_iter().map(|e| e.1) {
        let (x, y) = (t.position.get().x as i32, t.position.get().y as i32);
        if !near(centre, x, y) {
            continue;
        }
        let item = match t.kind.get() {
            tile_entity::KIND_TE_ITEM_FRAME => t.te_item_frame_item.get(),
            tile_entity::KIND_TE_FOOD_PLATTER => t.te_food_platter_item.get(),
            tile_entity::KIND_TE_WEAPONS_RACK => t.te_weapons_rack_item.get(),
            tile_entity::KIND_TE_DEAD_CELLS_DISPLAY_JAR => t.te_dead_cells_display_jar_item.get(),
            // The hat racks are drawn first.
            tile_entity::KIND_TE_HAT_RACK => {
                hat_rack(g, &t, x, y, next, &mut rows);
                next += 2;
                continue;
            }
            tile_entity::KIND_TE_DISPLAY_DOLL => {
                dolls.push((t, x, y));
                continue;
            }
            _ => continue,
        };
        if item.is_null() || item::get_is_air(g, &item) {
            continue;
        }
        let mut r = [x as i16, y as i16, item.type_.get() as i16].map(i16::to_le_bytes).concat();
        r.extend(item.scale.get().to_le_bytes());
        r.push(if item.expert.get() { -12 } else { item.rare.get() } as i8 as u8);
        let c = item.color.get();
        r.extend([c.r(), c.g_(), c.b(), c.a(), item.alpha.get() as u8]);
        r.extend((item.glow_mask.get() as i16).to_le_bytes());
        items.push(r);
    }
    for (t, x, y) in dolls {
        mannequin(g, &t, x, y, next, &mut rows);
        next += 1;
    }
    let (mut bubbles, mut kites) = (Vec::new(), Vec::new());
    for section in g.leashed_entity.active_section_list.get().to_vec() {
        let list = section.list.get();
        for i in 0..section.count.get() as usize {
            let l = list.at(i).get();
            if l.is_null() {
                continue;
            }
            let c = leashed_entity::get_center(g, &l);
            if !near(centre, (c.x / 16.0) as i32, (c.y / 16.0) as i32) {
                continue;
            }
            if leashed_kite::is(&l) {
                kite(g, &l, next, &mut rows);
                let at = leashed_kite::get_anchor_world_position(g, &l);
                let mut r = next.to_le_bytes().to_vec();
                [at.x, at.y, l.leashed_kite_wind_current.get()].iter().for_each(|v| r.extend(v.to_le_bytes()));
                kites.push(r);
            } else if critter(g, &l, next, &mut rows) {
                bubbles.push(next.to_le_bytes().to_vec());
            }
            next += 1;
        }
    }
    g.main.rand.set(rand);
    for list in [items, rows.entities, rows.players, rows.trails, rows.points, kites, bubbles] {
        b.extend((list.len() as u16).to_le_bytes());
        b.extend(list.concat());
    }
}
