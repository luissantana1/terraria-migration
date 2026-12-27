//! The player body's draw from the snapshot rows (plan 69, 7e3 part 3; the client's `TRS_PLAYERS=1` body draw). It runs the
//! same path as `examples/player_drawset_check.rs` (which checks it per quad against the probe's record), with the inputs
//! that the snapshot carries: the front section (`input_from_snapshot`, `boring_setup_front`), the colours (`colours`), the
//! raw body fields (`BodyRaw`, version 14), then the body calls in vanilla's order (`body_call_order`).
//!
//! Stand-ins (plan 69, "7e3 status"): the light samples are white (unlit, as the 7e2 hair colour is);
//! them); the shadow is 0 (a normal draw); the draw position is the player's world position and the camera is the screen.

use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, PLAYER_SNAP_DRAW_FULLBRIGHT, PLAYER_SNAP_DRAW_HAT_RACK_DOLL};

use crate::player_body::{body_call_order, body_fn, packed, BodyDraw, BodyEnv, BodyRaw};
use crate::player_colour::{colours, ColourArgs, ColourInput, Rgba};
use crate::player_drawset::boring_setup_front;
use crate::player_feed::{input_from_snapshot, DrawArgs};
use crate::player_quad::DrawData;

fn rgba(c: [u8; 4]) -> Rgba {
    Rgba { r: c[0], g: c[1], b: c[2], a: c[3] }
}

/// The body's quads of one player row, in vanilla's order, where among them the projectile in his hands goes (`projectileDrawPosition`, -1: none), and the reasons of the paths it does not port (the quads of
/// those paths are missing, so a non-empty list means the draw is partial). `Err` when the front section or the colours
/// are unported: the player gets no body draw.
pub fn body_quads(e: &EntitySnap, p: &PlayerSnap, env: &mut BodyEnv) -> Result<(Vec<DrawData>, i32, Vec<&'static str>), &'static str> {
    let mut beard = env.extra.beard;
    if let Some((q, instead)) = crate::mod_worn::like(p, &mut beard) {
        let of_vanilla = |env: &mut BodyEnv| {
            env.extra.beard = beard;
            vanilla_body_quads(e, &q, env)
        };
        let mut done = instead.sized(env, of_vanilla)?;
        done.0.iter_mut().for_each(|d| instead.put(d));
        return Ok(done);
    }
    vanilla_body_quads(e, p, env)
}
fn vanilla_body_quads(e: &EntitySnap, p: &PlayerSnap, env: &mut BodyEnv) -> Result<(Vec<DrawData>, i32, Vec<&'static str>), &'static str> {
    let mut b = body_set(e, p, env)?;
    run_body_layers(&mut b, env);
    let unported = b.unported.clone();
    Ok((b.cache, b.projectile_draw_position, unported))
}

/// `PlayerDrawHeadSet` for the map heads (`PlayerHeadDrawRenderTargetContent.DrawTheContent`): the head-only layers 00-08 of one
/// player row drawn at (`x`, `y`) of the head's own target (vanilla passes `width / 2, height / 2` of the 84 by 84 target). The
/// colours are the body's (`BodyDraw::from_setup`); the skin and eye colours are the snapshot's raw ones; the hair colour is
/// `GetHairColor(false)` (`GameShaders.Hair.GetColor(hairDye, player, Color.White)`): the caller's colour for a wired legacy hair dye,
/// else the raw `Player.hairColor` of the snapshot (`hair_color_raw`, v35), which is what the base shader returns with no dye.
pub fn head_quads(e: &EntitySnap, p: &PlayerSnap, env: &mut BodyEnv, x: f32, y: f32, hair_unlit: Option<Rgba>) -> Result<crate::player_head_only::HeadOnlyOut, &'static str> {
    let mut beard = env.extra.beard;
    if let Some((q, instead)) = crate::mod_worn::like(p, &mut beard) {
        let of_vanilla = |env: &mut BodyEnv| {
            env.extra.beard = beard;
            vanilla_head_quads(e, &q, env, x, y, hair_unlit)
        };
        let mut done = instead.sized(env, of_vanilla)?;
        done.quads.iter_mut().for_each(|d| instead.put(&mut d.draw));
        return Ok(done);
    }
    vanilla_head_quads(e, p, env, x, y, hair_unlit)
}
fn vanilla_head_quads(e: &EntitySnap, p: &PlayerSnap, env: &mut BodyEnv, x: f32, y: f32, hair_unlit: Option<Rgba>) -> Result<crate::player_head_only::HeadOnlyOut, &'static str> {
    use crate::player_colour::Rgba;
    let b = body_set(e, p, env)?;
    let c = |v: [u8; 4]| Rgba { r: v[0], g: v[1], b: v[2], a: v[3] };
    let inp = crate::player_head_only::HeadOnlyInputs { x, y, height_map_offset: 0.0, skin: c(p.skin_color), eye: c(p.eye_color), hair_unlit: Some(hair_unlit.unwrap_or_else(|| c(p.hair_color_raw))) };
    Ok(crate::player_head_only::head_only(&b, env, &inp))
}

/// The body set of one player row (`BoringSetup`'s inputs and colours), before any layer runs.
fn body_set(e: &EntitySnap, p: &PlayerSnap, env: &mut BodyEnv) -> Result<BodyDraw, &'static str> {
    // Packed rows: copy them before reading fields (as `input_from_snapshot` does).
    let e = *e;
    let mut p = *p;
    // The held item's `itemColor` is `Lighting.GetColor` at the player's centre tile (PlayerDrawLayers.cs 3188); the host has no light, so
    // the live draw takes it from the client's light as the body colours are.
    if let (true, Some(sample)) = (env.lit_colours, env.light) {
        let t = crate::player_colour::sample_tiles(p.position, i32::from(e.width), i32::from(e.height));
        let c = crate::player_colour::lighting_get_color(sample(t.x, t.armor_body_y));
        p.item_color = [c.r, c.g, c.b, c.a];
    }
    // `DrawPlayerFull`: the body stands `gfxOffY` off its place, as the camera does, so a step in the ground lets it glide.
    let at = [p.position[0], p.position[1] + p.gfx_off_y];
    let input = input_from_snapshot(&e, &p, DrawArgs { draw_position: at, shadow: 0f32 });
    let mut front = boring_setup_front(&input).map_err(|_| "front section unported")?;
    let df = p.draw_flags;
    let ci = ColourInput {
        hair_color_in: packed(rgba(p.hair_color)),
        eye_color: packed(rgba(p.eye_color)),
        skin_color: packed(rgba(p.skin_color)),
        shirt_color: packed(rgba(p.shirt_color)),
        under_shirt_color: packed(rgba(p.under_shirt_color)),
        pants_color: packed(rgba(p.pants_color)),
        shoe_color: packed(rgba(p.shoe_color)),
        immune_alpha: p.immune_alpha,
        shimmer_transparency: p.shimmer_transparency,
        mouse_text_color: env.mouse_text_color,
        ghost_fade: p.ghost_fade,
        is_hat_rack_doll: df & PLAYER_SNAP_DRAW_HAT_RACK_DOLL != 0,
        is_display_doll: p.display_doll != 0,
        is_fullbright: df & PLAYER_SNAP_DRAW_FULLBRIGHT != 0,
        light_eye: [1f32; 3],
        light_body: [1f32; 3],
        light_legs: [1f32; 3],
        light_armor_head: [1f32; 3],
        light_armor_body: [1f32; 3],
        light_armor_legs: [1f32; 3],
        social_ghost: false,
        social_ignore_light: env.extra.on_stage.is_some(),
        opacity_for_animation: env.extra.on_stage.unwrap_or(1f32),
        shroomite_stealth: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_SHROOMITE != 0,
        set_vortex: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_VORTEX != 0,
        stealth: p.stealth,
        g_fade: p.held_g_fade,
        buff_tint: env.extra.tint,
        hair_color_unlit: packed(rgba(p.hair_color)),
        held_type: p.visual_type,
    };
    let args = ColourArgs {
        position: front.position,
        width: i32::from(e.width),
        height: i32::from(e.height),
        shadow: front.shadow,
        head: p.head,
        body: p.body,
        legs: p.legs,
        hide_entire_player: front.hide_entire_player,
        hide_except_helmets: front.hide_except_helmets,
    };
    // Plan 72, visual follow-up item 14: the live draw lights the colours by the tile light at the player's tiles
    // (`Lighting.GetColorClamped`, PlayerDrawSet.cs 442-455); `GetColor` of a tile outside the lit area is black, as vanilla's.
    let mut ci = ci;
    if let (true, Some(sample)) = (env.lit_colours, env.light) {
        let t = crate::player_colour::sample_tiles(front.position, i32::from(e.width), i32::from(e.height));
        ci.light_eye = sample(t.x, t.eye_y);
        ci.light_body = sample(t.x, t.body_y);
        ci.light_legs = sample(t.x, t.legs_y);
        ci.light_armor_head = sample(t.x, t.armor_head_y);
        ci.light_armor_body = sample(t.x, t.armor_body_y);
        ci.light_armor_legs = sample(t.x, t.armor_legs_y);
        // `GetHairColor()` lights the dye's colour by `Lighting.GetColor` at the head tile (Player.cs 56679-56683), unless the delegate
        // set `lighting` off (2863, which averages the tile light into the colour itself and is lit by the caller's wired path).
        let item2863 = crate::dye_table::hair_dye(u16::try_from(p.hair_dye).unwrap_or(0)).is_some_and(|d| d.item == 2863);
        if !item2863 {
            let ht = crate::player_colour::sample_tiles(p.position, i32::from(e.width), i32::from(e.height));
            let lc = crate::player_colour::lighting_get_color(sample(ht.x, ht.eye_y));
            let h = rgba(p.hair_color);
            let v = |a: u8, b: u8| ((f32::from(a) / 255f32) * (f32::from(b) / 255f32) * 255f32) as u8;
            ci.hair_color_in = packed(Rgba { r: v(h.r, lc.r), g: v(h.g, lc.g), b: v(h.b, lc.b), a: v(h.a, lc.a) });
        }
    }
    let colours = colours(&ci, &args).map_err(|_| "colours unported")?;
    if let Some(seen) = env.extra.on_stage.filter(|s| *s != 1f32) {
        front.shadow = 1f32 - seen;
    }
    let mut under = rgba(p.under_shirt_color);
    under.a = 180;
    let raw = BodyRaw {
        leg_frame: p.leg_frame.map(i32::from),
        body_position: p.body_position,
        leg_position: p.leg_position,
        body_rotation: p.body_rotation,
        leg_rotation: p.leg_rotation,
        shoe: p.shoe,
        balloon_front: p.balloon_front,
        invis: p.invis != 0,
        dead: p.dead != 0,
        has_floating_tube: p.has_floating_tube != 0,
        drawing_football: p.drawing_football != 0,
        misc_counter: p.misc_counter,
        wings: p.wings,
        wing_frame: p.wing_frame,
        wings_always_animated: p.wings_always_animated != 0,
        grappling0: p.grappling0,
        velocity_x: e.velocity_x,
        velocity_y: e.velocity_y,
        owned_902: p.owned_902,
        mount_active: p.mount_active != 0,
        turtle_armor: p.turtle_armor != 0,
        back_id: p.back,
        backpack_id: p.backpack,
        tail_id: p.tail,
        front_id: p.front,
        held_type: e.held_type,
        balloon_id: p.balloon,
        balloon_frame: 0,
        shield_id: p.shield,
        shield_raised: p.shield_raised != 0,
        shield_parry: p.shield_parry_time_left,
        solar_shields: p.solar_shields,
        solar_pos0: p.solar_shield_pos0,
        mount_cart: p.mount_cart != 0,
        mouse_text_color: env.mouse_text_color,
        arkhalis_color: under,
        immune_alpha: p.immune_alpha,
        shimmer_transparency: p.shimmer_transparency,
        head_position: p.head_position,
        head_rotation: p.head_rotation,
        eye_frame: p.eye_frame,
        yoraiz0r_darkness: p.yoraiz0r_darkness != 0,
        eff_head_type: p.eff_head_type,
        eff_head_stack: p.eff_head_stack,
        baby_bird: p.baby_bird != 0,
        rabbit_order_frame: p.rabbit_order_frame,
        mount_frame: p.mount_frame,
        display_doll: p.display_doll != 0,
        stealth: p.stealth,
        tv: crate::player_body::TvInputs {
            stat_life: p.stat_life,
            stat_life_max: p.stat_life_max,
            wet: p.wet != 0,
            zone_corrupt: p.zone_corrupt != 0,
            zone_crimson: p.zone_crimson != 0,
            zone_graveyard: p.zone_graveyard != 0,
            town_npcs: p.town_npcs,
            any_danger: p.any_danger != 0,
            lantern_up: p.lantern_up != 0,
            party_up: p.party_up != 0,
        },
        item_flame_pos: p.item_flame_pos,
        face_mask: p.face_mask,
        face_flower: p.face_flower,
        neck: p.neck,
        has_unicorn_horn: p.has_unicorn_horn != 0,
        has_angel_halo: p.has_angel_halo != 0,
        player_position: p.position,
        adv_shadow_count: p.adv_shadow_count,
        adv_shadow_pos: p.adv_shadow_pos,
        c_head: p.c_head,
        c_face: p.c_face,
        c_face_head: p.c_face_head,
        c_face_mask: p.c_face_mask,
        c_face_flower: p.c_face_flower,
        c_neck: p.c_neck,
        c_unicorn_horn: p.c_unicorn_horn,
        c_angel_halo: p.c_angel_halo,
        hair_dye_packed: if p.head == 0 && p.hair_dye == 0 { 1 + 1000 } else { p.hair_dye + 1000 },
    };
    let mut b = BodyDraw::from_setup(&input, &front, &colours, &raw);
    b.hide(crate::player_colour::stealth_of(&ci, front.shadow));
    Ok(b)
}

/// The body calls of `DrawPlayer_UseNormalLayers` in vanilla's order, for the layers that are ported (`body_fn`).
pub fn run_body_layers(b: &mut BodyDraw, env: &mut BodyEnv) {
    for name in body_call_order(b.wears_robe, b.body) {
        if let Some(f) = body_fn(name) {
            f(b, env);
        }
    }
}
