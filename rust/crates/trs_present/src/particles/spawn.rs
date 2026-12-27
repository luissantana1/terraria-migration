//! `ParticleOrchestrator.SpawnParticlesDirect`: which effect a number is, and the effects written by hand. The others are in `made`.

use super::made::*;
use super::storm::{arc_surge, Storm, ARC_ANIM, DEFAULT_ANIM, STORM, STRIKE};
use super::*;

/// `ParticleOrchestraType`, and from 200 on what the game found among the tiles for one of them.
pub fn spawn<W: World>(cx: &mut Cx<W>, kind: i32, s: Settings) {
    match kind {
        0 => keybrand(cx, s),
        1 => flame_waders(cx, s),
        2 => stellar_tune(cx, s),
        3 => wall_of_flesh_goat_mount_flames(cx, s),
        4 => black_lightning_hit(cx, s),
        5 => rainbow_rod_hit(cx, s),
        6 => black_lightning_small(cx, s),
        7 => stardust_punch(cx, s),
        8 => princess_weapon(cx, s),
        9 => paladins_hammer(cx, s),
        10 => nights_edge(cx, s),
        11 => silver_bullet_sparkle(cx, s),
        12 => true_nights_edge(cx, s),
        13 => excalibur(cx, s),
        14 => true_excalibur(cx, s),
        15 => terra_blade(cx, s),
        16 => leaf_crystal_passive(cx, s),
        17 => leaf_crystal_shot(cx, s),
        18 => best_reforge(cx, s),
        19 => pet_exchange(cx, s),
        20 => slap_hand(cx, s),
        21 => fly_meal(cx, s),
        22 => vampire_on_fire(cx, s),
        23 => gas_trap(cx, s),
        24 => item_transfer(cx, s),
        25 => shimmer_arrow(cx, s),
        26 => town_slime_transform(cx, s),
        27 => load_out_change(cx, s),
        28 => shimmer_block(cx, s),
        29 => digestion(cx, s),
        30 => waffle_iron(cx, s),
        31 => poo_fly(cx, s),
        32 => shimmer_town_npc(cx, s),
        33 => shimmer_town_npcsend(cx, s),
        34 => dead_cells_mushroom_boi_explosion(cx, s),
        35 => dead_cells_down_dash_explosion(cx, s),
        36 => dead_cells_barnacle_shot_firing(cx, s),
        37 => lightning_small(cx, s),
        38 => shadow_orb_explosion(cx, s),
        39 => ufolaser(cx, s),
        40 => dead_cells_head_effect(cx, s),
        41 => dead_cells_flint(cx, s),
        42 => dead_cells_barrel_explosion(cx, s),
        43 => dead_cells_mushroom_boi_target_found(cx, s),
        44 => moon_lord_whip(cx, s),
        45 => moon_lord_whip_eye(cx, s),
        46 => player_voice_override_sound(cx, s),
        47 => rainbow_boulder1(cx, s),
        48 => rainbow_boulder2(cx, s),
        49 => rainbow_boulder3(cx, s),
        50 => rainbow_boulder4(cx, s, false),
        51 => fake_fish(cx, s, false),
        52 => lake_sparkle(cx, s),
        53 => nature_fly(cx, s),
        54 => fake_fish(cx, s, true),
        55 => classy_cane(cx, s),
        56 => magnet_sphere_bolt(cx, s),
        57 => heat_ray(cx, s),
        58 => shadowbeam(cx, s, true),
        59 => shadowbeam(cx, s, false),
        60 => rainbow_boulder4(cx, s, true),
        61 => storm_lightning(cx, s),
        62 => storm_lightning_windup(cx, s),
        63 => paladins_shield_hit(cx, s),
        64 => heroicis_set_spawn_sound(cx, s),
        65 => blue_lightning_small_long(cx, s),
        66 => in_screen_dungeon_spawn(cx, s),
        67 => cattiva_hit(cx, s),
        68 => paladins_hammer_shockwave(cx, s),
        69 => snapping_stone(cx, s),
        70 => harpy_charm(cx, s, 6166),
        71 => arc_lightning(cx, s),
        72 => format_c(cx, s),
        73 => chlorophyte(cx, s),
        74 => snapping_stone_melee(cx, s),
        75 => snapping_stone_summon(cx, s),
        76 => harpy_charm(cx, s, 6181),
        77 => lightning_small(cx, s),
        78 => harpy_charm(cx, s, 6180),
        79 => snapping_stone_recharge(cx, s),
        80 => pyroclastic_stone_recharge(cx, s),
        81 => armlet_of_ruin_recharge(cx, s),
        200 => flint_tile(cx, s),
        201 => down_dash_tile(cx, s),
        202 => hammer_tile(cx, s),
        203 => flint_end(cx, s),
        204 => spawn_lightning_explosion_dust(cx, s.position, unpack(s.info)),
        _ => {}
    }
}

// ---- Straight lines of dust.

fn line<W: World>(cx: &mut Cx<W>, s: Settings, step: &mut dyn FnMut(&mut Cx<W>, Vec2, Vec2)) {
    let way = safe_normalize(s.position - s.movement, Vec2::ZERO) * (s.info as f32 / 1000.0);
    let far = (s.position - s.movement).length();
    let by = way.length().max(4.0);
    let mut at = 0f32;
    while at < far {
        step(cx, lerp_v(s.movement, s.position, at / far), way);
        at += by;
    }
}
fn line_dust<W: World>(cx: &mut Cx<W>, kind: i32, at: Vec2, color: Color) {
    let i = cx.dust(at, 1, 1, kind, 0.0, 0.0, 0, Color::TRANSPARENT, 1.0);
    let scale = cx.range(70, 110) as f32 * 0.013;
    let d = cx.d(i);
    (d.position, d.scale) = (at, scale);
    d.velocity *= 0.2;
    if color != Color::TRANSPARENT {
        d.color = color;
    }
}
fn ufolaser<W: World>(cx: &mut Cx<W>, s: Settings) {
    line(cx, s, &mut |cx, at, v| {
        for back in [0.0, 0.25] {
            let c = if cx.next(2) == 0 { Color::new(50, 205, 50, 255) } else { Color::new(100, 149, 237, 255) };
            line_dust(cx, 160, at - v * back, c);
        }
    });
}
fn magnet_sphere_bolt<W: World>(cx: &mut Cx<W>, s: Settings) {
    line(cx, s, &mut |cx, at, v| [0.0, 0.25, 0.5, 0.75].iter().for_each(|b| line_dust(cx, 160, at - v * *b, Color::TRANSPARENT)));
}
fn heat_ray<W: World>(cx: &mut Cx<W>, s: Settings) {
    line(cx, s, &mut |cx, at, v| [0.0, 0.25, 0.5, 0.75].iter().for_each(|b| line_dust(cx, 162, at - v * *b, Color::TRANSPARENT)));
}
fn shadowbeam<W: World>(cx: &mut Cx<W>, s: Settings, hostile: bool) {
    let by = if hostile { 0.03334 } else { 0.25 };
    line(cx, s, &mut |cx, at, v| [0.0, by, by * 2.0].iter().for_each(|b| line_dust(cx, 173, at - v * *b, Color::TRANSPARENT)));
}

// ---- Items, sparks, signs, critters.

fn item_transfer<W: World>(cx: &mut Cx<W>, s: Settings) {
    let (item, bits) = (s.info & 0xFF_FFFF, s.info >> 24);
    if item <= 0 {
        return;
    }
    let (from, to) = (s.position, s.position + s.movement);
    let live = cx.range(60, 80);
    let off = cx.square(-1.0, 1.0);
    let far = (to - from).length();
    let a = Vec2::new(0.0, -far) + cx.circular(32.0, 32.0);
    let b = Vec2::new(0.0, far) + cx.circular(32.0, 32.0);
    let m = ItemMove {
        item,
        from,
        to,
        from_offset: if bits & 1 != 0 { off * 24.0 } else { Vec2::ZERO },
        to_offset: if bits & 2 != 0 { off * 8.0 } else { Vec2::ZERO },
        bend: [a, b],
        transition_in: bits & 4 != 0,
        fullbright: bits & 8 != 0,
    };
    cx.over.push(Particle { what: What::Item(Box::new(m)), time_to_live: live as f32, ..Particle::default() });
}
fn best_reforge<W: World>(cx: &mut Cx<W>, s: Settings) {
    for _ in 0..8 {
        let mut v = cx.circular(3.0, 4.0);
        v.y = -v.y.abs() - 2.0;
        cx.over.push(Particle {
            what: What::Spark { shrink: -1.0 / 60.0 },
            tex: Tex::Spark,
            velocity: s.movement + v,
            local_position: s.position,
            acceleration_per_frame: Vec2::new(0.0, 0.163_500_01),
            scale: splat(0.6),
            ..Particle::default()
        });
    }
}
fn dead_cells_mushroom_boi_target_found<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.behind.push(Particle {
        what: What::Shock { key: s.info as u32, offset: Vec2::new(0.0, -40.0), start: s.position },
        color_tint: Color::new(255, 255, 10, 150),
        local_position: s.position,
        time_to_live: 15.0,
        fade_in_normalized_time: 0.2,
        fade_out_normalized_time: 0.7,
        ..Particle::default()
    });
}
fn fly<W: World>(cx: &mut Cx<W>, s: Settings, nature: bool) {
    if cx.flies > 50 && cx.float() >= remap(cx.flies as f32, 50.0, 400.0, 0.5, 0.0) {
        return;
    }
    let colour = if nature {
        let (h, sat) = (cx.float() * 0.14, 0.1 + 0.6 * cx.float());
        let l = 0.3 + 0.3 * cx.float();
        hsl(h, sat, l, 170)
    } else {
        Color::TRANSPARENT
    };
    let c = critters::Critter::new(false, s.position, colour, nature as i32, cx.rng);
    cx.over.push(Particle { what: What::Critter(c), ..Particle::default() });
}
fn poo_fly<W: World>(cx: &mut Cx<W>, s: Settings) {
    fly(cx, s, false);
}
fn nature_fly<W: World>(cx: &mut Cx<W>, s: Settings) {
    fly(cx, s, true);
}
fn fake_fish<W: World>(cx: &mut Cx<W>, s: Settings, jumping: bool) {
    let live = cx.range(240, 421);
    let f = critters::Fish::new(s.position, s.info, live, s.movement, jumping, cx.rng);
    cx.behind.push(Particle { what: What::Fish(Box::new(f)), ..Particle::default() });
}
fn heroicis_set_spawn_sound<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound { name: "RainbowBoulder", at: s.position, pitch: 0.0, volume: 1.0 });
}
/// The game plays the voice.
fn player_voice_override_sound<W: World>(_: &mut Cx<W>, _: Settings) {}

// ---- Lightning.

fn blue_lightning_small_long<W: World>(cx: &mut Cx<W>, s: Settings) {
    let way = safe_normalize(s.movement, Vec2::ZERO);
    let far = s.movement.length();
    let (mut at, mut gone) = (s.position, 0f32);
    while far >= 40.0 && gone < far {
        lightning_small(cx, Settings { position: at, movement: way * 2.0, info: s.info, player: 0 });
        gone += 25.0;
        at += way * 25.0;
    }
}
fn lit<W: World>(cx: &mut Cx<W>, at: Vec2, c: Color) {
    cx.light(at, [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0));
}
fn storm_lightning<W: World>(cx: &mut Cx<W>, mut s: Settings) {
    let c = if s.info != 0 { unpack(s.info) } else { WHITE };
    let weapon = s.player != 255;
    let seed = s.movement.x as i32 as u32;
    let (from, width) = if weapon { (STRIKE, 12.0) } else { (STORM, 16.0) };
    let storm = Storm::new(cx, &from, seed, s.position, Vec2::new(0.0, 1.0), 45, c, width, 1.0, DEFAULT_ANIM, -1);
    s.position = storm.end();
    cx.over.push(Particle { what: What::Storm(Box::new(storm)), ..Particle::default() });
    let volume = 0.4 + 0.6 * cx.outside;
    if !weapon {
        let v = to_vec(cx.float() * (PI * 2.0)) * Vec2::new(0.5, 1.0);
        cx.strikes.push((s.position, v, 2.0 + 8.0 * cx.outside));
    }
    cx.sounds.push(Sound { name: if weapon { "LightningStrikeHit" } else { "InstantThunder" }, at: s.position, pitch: 0.0, volume });
    lit(cx, s.position, c);
    storm_tail(cx, s, c, weapon, 45);
}
fn arc_lightning<W: World>(cx: &mut Cx<W>, mut s: Settings) {
    let c = if s.info != 0 { unpack(s.info) } else { WHITE };
    let live = if s.movement.y == 1.0 { 48 } else { 16 };
    let who = i32::from(s.player);
    let (hand, target) = (cx.player(who).hand, s.position);
    let storm = Storm::new(cx, &arc_surge((target - hand).length()), s.movement.x as i32 as u32, target, target - hand, live, c, 12.0, 0.75, ARC_ANIM, who);
    s.position = storm.end();
    cx.over.push(Particle { what: What::Storm(Box::new(storm)), ..Particle::default() });
    lit(cx, s.position, c);
    let pitch = cx.dir() * 0.2 - 0.05;
    cx.sounds.push(Sound { name: "Item15", at: hand, pitch: 0.0, volume: 1.0 });
    cx.sounds.push(Sound { name: "ArcSurge", at: hand, pitch, volume: 0.6 });
    arc_tail(cx, s, c, live, hand, target);
}

// ---- What the ground gives: the game went through the tiles and tells each place.

/// A puff that rises, and its sparkle. `power` is vanilla's 3, `aside` how far from the middle.
fn tile_puff<W: World>(cx: &mut Cx<W>, at: Vec2, aside: f32, power: f32, by: f32) {
    let kind = 61 + cx.next(3);
    let i = cx.gore(at, Vec2::ZERO, kind, 1.0 - power * 0.15 + aside * 0.5);
    let rise = cx.float();
    let g = cx.g(i);
    g.velocity.y = (g.velocity.y - (0.1 + power * 0.5 + aside * power)) * rise * by;
    g.position = at;
}
fn tile_sparkle<W: World>(cx: &mut Cx<W>, at: Vec2, hue: f32, wide: (f32, f32), up: f32) {
    let live = cx.range(20, 40);
    let mut p = Particle::sparkle();
    p.color_tint = hsl(hue, 1.0, 0.5, 0);
    p.local_position = at;
    p.rotation = PI / 2.0;
    let x = wide.0 + cx.float() * wide.1;
    p.scale = Vec2::new(x, 0.7 + cx.float() * 0.7);
    p.velocity = Vec2::new(0.0, -2.0 * up);
    (p.fade_in_normalized_time, p.fade_out_normalized_time) = (0.1, 0.95);
    (p.time_to_live, p.fade_out_end) = (live as f32, live as f32);
    (p.fade_in_end, p.fade_out_start) = ((live / 2) as f32, (live / 2) as f32);
    (p.additive_amount, p.draw_vertical_axis) = (0.35, false);
    cx.over.push(p);
}
fn flint_tile<W: World>(cx: &mut Cx<W>, s: Settings) {
    tile_puff(cx, s.position, s.movement.x, 3.0, s.movement.y);
    tile_sparkle(cx, s.position, 0.12, (2.0, 3.0), s.movement.y);
}
fn down_dash_tile<W: World>(cx: &mut Cx<W>, s: Settings) {
    let big = s.movement.y == 1.0;
    tile_puff(cx, s.position, s.movement.x, 3.0, 1.0);
    let hue = if big { 0.01 } else { 0.55 } + 0.1 * cx.float();
    tile_sparkle(cx, s.position, hue, if big { (2.0, 3.0) } else { (1.0, 2.0) }, 1.0);
}
fn hammer_tile<W: World>(cx: &mut Cx<W>, s: Settings) {
    tile_puff(cx, s.position, s.movement.x, 4.0, 1.0);
}
/// The flint does all it does only among the tiles.
fn dead_cells_flint<W: World>(_: &mut Cx<W>, _: Settings) {}
fn flint_end<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound { name: "DeadCellsFlintRelease", at: s.position, pitch: 0.0, volume: 1.0 });
    for _ in 0..30 {
        let mut v = cx.circular(5.0, 3.0);
        v.y = -v.y.abs();
        let at = s.position + cx.circular(7.0, 0.0);
        let scale = 0.7 + 0.8 * cx.float();
        cx.dust_perfect(at, 228, Some(v), 0, Color::TRANSPARENT, scale);
    }
    cx.sounds.push(Sound { name: "DD2_MonkStaffGroundImpact", at: s.position, pitch: 0.0, volume: 1.0 });
}
fn dead_cells_down_dash_explosion<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound { name: "DD2_MonkStaffGroundImpact", at: s.position, pitch: 0.0, volume: 1.0 });
    let big = s.info == 1;
    for _ in 0..40 {
        let mut v = cx.circular(5.0, 3.0);
        v.y = -v.y.abs();
        if big {
            v *= 1.5;
        }
        let at = s.position + cx.circular(10.0, 0.0);
        let scale = 1.9 + 0.8 * cx.float();
        let i = cx.dust_perfect(at, 306, Some(v), 0, hsl(if big { 0.01 } else { 0.55 }, 1.0, 0.5, 255), scale);
        let i = cx.clone_dust(i);
        let d = cx.d(i);
        d.scale -= 0.6;
        d.color = WHITE;
    }
}
