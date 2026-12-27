//! The effects of `ParticleOrchestrator.cs` (vanilla's `Spawn_*`), made from it by a converter (plan 80, V-6) and kept in vanilla's names.
//! What a tile gives (its dust) the game makes, which has the tiles' code: `trs_game/src/effects.rs`.
#![allow(unused_parens, unused_mut, unused_variables, unused_assignments, clippy::all)]

use super::*;

pub fn armlet_of_ruin_recharge<W: World>(cx: &mut Cx<W>, s: Settings) {
    let player = cx.player(i32::from(s.player));
    {
        let mut i: i32 = 0;
        while i < 10 {
            let mut num: usize = cx.dust(player.position, player.width, player.height, 15, 0.0, 0.0, 255, Color::TRANSPARENT, 1.0);
            cx.d(num).no_light = true;
            cx.d(num).no_gravity = true;
            cx.d(num).scale = 0.9;
            cx.d(num).fade_in = 1.1;
            cx.d(num).position.y = (player.position.y + ((player.height / 2) as f32));
            cx.d(num).velocity *= 0.5;
            cx.d(num).velocity.y *= 3.0;
            cx.d(num).alpha = 60;
            {
                let c = CustomData::Player(s.player as usize);
                cx.d(num).custom_data = c;
            }
            cx.d(num).no_light_emittance = true;
            i += 1;
        }
    }
}

pub fn pyroclastic_stone_recharge<W: World>(cx: &mut Cx<W>, s: Settings) {
    let player = cx.player(i32::from(s.player));
    {
        let mut i: i32 = 0;
        while i < 15 {
            let mut num: usize = cx.dust(player.position, player.width, player.height, 6, 0.0, 0.0, 255, Color::TRANSPARENT, 1.0);
            cx.d(num).no_light = true;
            cx.d(num).no_gravity = true;
            cx.d(num).scale = 1.5;
            cx.d(num).fade_in = 1.1;
            cx.d(num).position.y = (player.position.y + ((player.height / 2) as f32));
            {
                let r = cx.circular(2.0, 4.0);
                cx.d(num).velocity = r;
            }
            {
                let c = CustomData::Player(s.player as usize);
                cx.d(num).custom_data = c;
            }
            cx.d(num).no_light_emittance = true;
            i += 1;
        }
    }
}

pub fn snapping_stone_recharge<W: World>(cx: &mut Cx<W>, s: Settings) {
    let player = cx.player(i32::from(s.player));
    {
        let mut i: i32 = 0;
        while i < 10 {
            let mut num: usize = cx.dust(player.position, player.width, player.height, 226, 0.0, 0.0, 255, Color::TRANSPARENT, 1.0);
            cx.d(num).no_light = true;
            cx.d(num).no_gravity = true;
            cx.d(num).scale = 0.9;
            cx.d(num).fade_in = 1.1;
            cx.d(num).position.y = (player.position.y + ((player.height / 2) as f32));
            cx.d(num).velocity *= 0.5;
            cx.d(num).velocity.y *= 3.0;
            {
                let c = CustomData::Player(s.player as usize);
                cx.d(num).custom_data = c;
            }
            cx.d(num).no_light_emittance = true;
            i += 1;
        }
    }
}

pub fn harpy_charm<W: World>(cx: &mut Cx<W>, s: Settings, item_id: i32) {
    let mut flag: bool = (item_id == 6181);
    let mut flag2: bool = (item_id == 6180);
    let mut val = Tex::Item(320);
    let mut pitch_offset: f32 = 0.0;
    let mut volume_scale: f32 = 1.0;
    if flag {
        val = Tex::Extra(306);
    } else {
        if flag2 {
            val = Tex::Extra(309);
        }
    }
    let mut position_in_world: Vec2 = s.position;
    let mut movement_vector: Vec2 = s.movement;
    let mut num: i32 = 30;
    let mut num2: i32 = 4;
    let mut num3: i32 = 3;
    let mut num4: f32 = 1.0;
    if flag {
        num2 *= 2;
        num3 *= 2;
        num4 *= 2.0;
    }
    if flag2 {
        num2 *= 2;
        num3 *= 2;
        num4 *= 2.0;
    }
    let name = if flag { "Item20" } else { "Item39" };
    cx.sounds.push(Sound {
        name,
        at: position_in_world,
        pitch: pitch_offset,
        volume: volume_scale,
    });
    let mut color_tint: Color = Color::new(255, 220, 140, 100);
    {
        let mut i: i32 = 0;
        while i < num2 {
            let mut fading_particle = Particle::fading();
            fading_particle.color_tint = Color::new(255, 255, 255, 255);
            if flag2 {
                fading_particle.color_tint = color_tint;
            }
            {
                let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading((num as f32), (flag | flag2));
            fading_particle.fade_in_normalized_time = 0.1;
            fading_particle.fade_out_normalized_time = 0.1;
            fading_particle.scale = (Vec2::ONE * 0.75);
            fading_particle.scale_velocity = ((Vec2::new(1.0, 1.0) * -0.3) / (num as f32));
            fading_particle.local_position = position_in_world;
            fading_particle.velocity = (((cx.rotated_random(movement_vector, 6.2831854820251465) * cx.float()) * 0.25) * num4);
            fading_particle.acceleration_per_frame = (fading_particle.velocity / ((-num) as f32));
            fading_particle.rotation = ((PI * 2.0) * cx.float());
            fading_particle.rotation_velocity = ((cx.dir() * (PI * 2.0)) / (num as f32));
            fading_particle.rotation_acceleration = ((0.0 - fading_particle.rotation_velocity) / (num as f32));
            cx.over.push(fading_particle.clone());
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < num3 {
            let mut fading_particle2 = Particle::fading();
            fading_particle2.color_tint = Color::new(255, 255, 255, 255);
            if flag2 {
                fading_particle2.color_tint = color_tint;
            }
            {
                let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle2.set_basic(tex, frame, velocity, position);
            }
            fading_particle2.set_fading((num as f32), (flag | flag2));
            fading_particle2.fade_in_normalized_time = 0.1;
            fading_particle2.fade_out_normalized_time = 0.1;
            fading_particle2.scale = (Vec2::ONE * 0.75);
            fading_particle2.scale_velocity = ((Vec2::new(1.0, 1.0) * -0.3) / (num as f32));
            fading_particle2.local_position = position_in_world;
            fading_particle2.velocity = (((cx.rotated_random(movement_vector, 0.3141592741012573) * cx.float()) * 1.0) * num4);
            fading_particle2.acceleration_per_frame = (fading_particle2.velocity / ((-num) as f32));
            fading_particle2.rotation = ((PI * 2.0) * cx.float());
            fading_particle2.rotation_velocity = ((cx.dir() * (PI * 2.0)) / (num as f32));
            fading_particle2.rotation_acceleration = ((0.0 - fading_particle2.rotation_velocity) / (num as f32));
            cx.over.push(fading_particle2.clone());
            j += 1;
        }
    }
    {
        let mut k: i32 = 0;
        while k < 1 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut num5: i32 = cx.range(20, 40);
            if flag {
                pretty_sparkle_particle.color_tint = Color::new(242, 42, 0, 20);
            } else {
                if flag2 {
                    pretty_sparkle_particle.color_tint = Color::new(249, 225, 102, 255);
                } else {
                    pretty_sparkle_particle.color_tint = hsl(0.65, 1.0, 0.5, 0);
                }
            }
            pretty_sparkle_particle.local_position = position_in_world;
            pretty_sparkle_particle.rotation = (PI / 2.0);
            pretty_sparkle_particle.scale = Vec2::new(8.0, 0.4);
            pretty_sparkle_particle.fade_in_normalized_time = 0.1;
            pretty_sparkle_particle.fade_out_normalized_time = 0.5;
            pretty_sparkle_particle.time_to_live = (num5 as f32);
            pretty_sparkle_particle.fade_out_end = (num5 as f32);
            pretty_sparkle_particle.fade_in_end = ((num5 / 2) as f32);
            pretty_sparkle_particle.fade_out_start = ((num5 / 2) as f32);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.velocity = movement_vector;
            if (flag | flag2) {
                pretty_sparkle_particle.velocity *= 0.3;
            }
            cx.over.push(pretty_sparkle_particle.clone());
            k += 1;
        }
    }
}

pub fn snapping_stone<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut val = Tex::Projectile(1121);
    let mut position_in_world: Vec2 = s.position;
    let mut num: f32 = (s.movement.x / 256.0);
    let mut num2: i32 = (s.movement.y as i32);
    let mut num3: i32 = 20;
    cx.sounds.push(Sound {
        name: "Item72",
        at: position_in_world,
        pitch: 0.0,
        volume: 1.0,
    });
    if (num > 0.12) {
        num = 0.12;
    }
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut fading_particle = Particle::fading();
            fading_particle.color_tint = Color::new(30, 180, 255, 0);
            {
                let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading((num3 as f32), true);
            fading_particle.fade_in_normalized_time = 0.1;
            fading_particle.fade_out_normalized_time = 0.1;
            fading_particle.scale = Vec2::ZERO;
            fading_particle.scale_velocity = ((Vec2::new(6.0, 6.0) * num) / (num3 as f32));
            fading_particle.scale_acceleration = ((-fading_particle.scale_velocity) / (num3 as f32));
            fading_particle.local_position = position_in_world;
            fading_particle.delay = (num2 * 3);
            cx.over.push(fading_particle.clone());
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < 20 {
            let mut flag: bool = (cx.next(3) != 0);
            let mut kind: i32 = (if flag { 226 } else { 15 });
            let mut dust: usize = cx.dust(position_in_world, 0, 0, kind, 0.0, 0.0, 0, Color::TRANSPARENT, 1.0);
            cx.d(dust).velocity *= (64.0 * num);
            cx.d(dust).no_gravity = true;
            cx.d(dust).scale = 1.0;
            cx.d(dust).fade_in = 1.5;
            cx.d(dust).no_light = true;
            cx.d(dust).fade_in = 0.0;
            if flag {
                cx.d(dust).velocity *= 0.5;
                if (cx.next(6) == 0) {
                    cx.d(dust).no_gravity = false;
                    cx.d(dust).velocity *= 0.5;
                }
                cx.d(dust).no_light_emittance = true;
            }
            j += 1;
        }
    }
}

pub fn snapping_stone_melee<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut position_in_world: Vec2 = s.position;
    let _ = (s.movement.x / 256.0);
    let mut num: i32 = 30;
    cx.sounds.push(Sound {
        name: "PyroclasticStone",
        at: position_in_world,
        pitch: 0.0,
        volume: 0.5,
    });
    let mut num2: f32 = 14.0;
    let mut num3: f32 = 0.15;
    let mut num4: f32 = (0.0 + ((cx.dir() * (PI * 2.0)) * 0.05));
    let mut vector: Vec2 = Vec2::new(-4.0, 0.0);
    let mut vector2: Vec2 = Vec2::new(8.0, 2.0);
    let mut color_tint: Color = rgba_f(1.0, 0.0, 0.0, 0.5);
    let mut color_tint2: Color = rgba_f(1.0, 0.95, 0.0, 1.0);
    {
        let mut num5: f32 = 1.0;
        while num5 < 2.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector3: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num5)) + num4)) * num2);
            pretty_sparkle_particle.color_tint = color_tint;
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector3);
            pretty_sparkle_particle.scale = (vector2 * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = (num as f32);
            pretty_sparkle_particle.fade_out_end = (num as f32);
            pretty_sparkle_particle.fade_in_end = ((num / 2) as f32);
            pretty_sparkle_particle.fade_out_start = ((num / 2) as f32);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.scale_acceleration = (vector / (num as f32));
            pretty_sparkle_particle.local_position -= ((vector3 * (num as f32)) * num3);
            pretty_sparkle_particle.velocity = vector3;
            pretty_sparkle_particle.acceleration_per_frame = ((-pretty_sparkle_particle.velocity) / (num as f32));
            pretty_sparkle_particle.draw_vertical_axis = false;
            pretty_sparkle_particle.acceleration_per_frame = ((-pretty_sparkle_particle.velocity) / (num as f32));
            if (num5 == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 1.5;
                pretty_sparkle_particle.local_position -= (pretty_sparkle_particle.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num5 += 1.0;
        }
    }
    {
        let mut num6: f32 = 1.0;
        while num6 < 2.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector4: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num6)) + num4)) * num2);
            pretty_sparkle_particle2.color_tint = color_tint2;
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector4);
            pretty_sparkle_particle2.scale = (vector2 * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = (num as f32);
            pretty_sparkle_particle2.fade_out_end = (num as f32);
            pretty_sparkle_particle2.fade_in_end = ((num / 2) as f32);
            pretty_sparkle_particle2.fade_out_start = ((num / 2) as f32);
            pretty_sparkle_particle2.scale_acceleration = (vector / (num as f32));
            pretty_sparkle_particle2.local_position -= ((vector4 * (num as f32)) * num3);
            pretty_sparkle_particle2.velocity = vector4;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            pretty_sparkle_particle2.acceleration_per_frame = ((-pretty_sparkle_particle2.velocity) / (num as f32));
            if (num6 == 1.0) {
                pretty_sparkle_particle2.scale *= 1.5;
                pretty_sparkle_particle2.velocity *= 1.5;
                pretty_sparkle_particle2.local_position -= (pretty_sparkle_particle2.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 2 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 6;
                        let a1_2 = Some((rotated(vector4, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.4;
                    let mut dust2: usize = {
                        let a2_0 = s.position;
                        let a2_1 = 6;
                        let a2_2 = Some(((-rotated(vector4, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust2).no_gravity = true;
                    cx.d(dust2).scale = 1.4;
                    i += 1;
                }
            }
            num6 += 2.0;
        }
    }
}

pub fn snapping_stone_summon<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut val = Tex::Projectile(1132);
    let mut position_in_world: Vec2 = s.position;
    let mut num: f32 = 1.0;
    let mut num2: i32 = (s.movement.y as i32);
    let mut num3: i32 = 20;
    cx.sounds.push(Sound {
        name: "ArmletOfRuin",
        at: position_in_world,
        pitch: 0.0,
        volume: 0.5,
    });
    if (num > 0.12) {
        num = 0.12;
    }
    let mut color_tint: Color = Color::new(90, 110, 255, 90);
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut fading_particle = Particle::fading();
            fading_particle.velocity = Vec2::ZERO;
            fading_particle.color_tint = Color::new(120, 120, 255, 64);
            fading_particle.color_tint = color_tint;
            {
                let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading((num3 as f32), true);
            fading_particle.fade_in_normalized_time = 0.1;
            fading_particle.fade_out_normalized_time = 0.3;
            fading_particle.scale = Vec2::ZERO;
            fading_particle.scale_velocity = ((Vec2::new(9.0, 9.0) * num) / (num3 as f32));
            fading_particle.scale_acceleration = ((-fading_particle.scale_velocity) / (num3 as f32));
            fading_particle.local_position = position_in_world;
            fading_particle.delay = (num2 * 3);
            cx.over.push(fading_particle.clone());
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < 1 {
            let mut fading_particle2 = Particle::fading();
            fading_particle2.velocity = Vec2::ZERO;
            fading_particle2.color_tint = Color::new(140, 100, 255, 60);
            fading_particle2.color_tint = color_tint;
            {
                let (tex, frame, velocity, position) = (Tex::Extra(34), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle2.set_basic(tex, frame, velocity, position);
            }
            fading_particle2.set_fading((num3 as f32), true);
            fading_particle2.fade_in_normalized_time = 0.1;
            fading_particle2.fade_out_normalized_time = 0.5;
            fading_particle2.scale = Vec2::ZERO;
            fading_particle2.scale_velocity = ((Vec2::new(9.0, 9.0) * num) / (num3 as f32));
            fading_particle2.scale_acceleration = ((-fading_particle2.scale_velocity) / (num3 as f32));
            fading_particle2.local_position = position_in_world;
            fading_particle2.delay = (num2 * 3);
            fading_particle2.rotation_velocity = (((cx.dir() * (PI * 2.0)) * 0.33) / 60.0);
            fading_particle2.rotation = (cx.float() * (PI * 2.0));
            cx.over.push(fading_particle2.clone());
            j += 1;
        }
    }
    {
        let mut k: i32 = 0;
        while k < 15 {
            let mut kind: i32 = 172;
            let mut num4: f32 = (10.0 * num);
            let mut dust: usize = {
                let a1_0 = position_in_world;
                let a1_1 = kind;
                let a1_2 = Some(cx.circular(10.0, 10.0));
                let a1_3 = 0;
                let a1_4 = Color::TRANSPARENT;
                let a1_5 = 1.0;
                cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
            };
            cx.d(dust).scale = 0.75f32.max((2.0 * num4));
            cx.d(dust).no_gravity = true;
            if (cx.next(6) == 0) {
                cx.d(dust).no_gravity = false;
                cx.d(dust).scale *= 0.25;
            }
            k += 1;
        }
    }
    {
        let mut l: i32 = 0;
        while l < 8 {
            let mut type2: i32 = 211;
            let mut num5: f32 = (10.0 * num);
            let mut dust2: usize = {
                let a2_0 = position_in_world;
                let a2_1 = type2;
                let a2_2 = Some(cx.circular(10.0, 10.0));
                let a2_3 = 0;
                let a2_4 = Color::TRANSPARENT;
                let a2_5 = 1.0;
                cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
            };
            cx.d(dust2).scale = 0.75f32.max((2.0 * num5));
            cx.d(dust2).no_gravity = true;
            if (cx.next(6) == 0) {
                cx.d(dust2).no_gravity = false;
                cx.d(dust2).scale *= 0.25;
            }
            l += 1;
        }
    }
}

pub fn paladins_hammer_shockwave<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut position_in_world: Vec2 = s.position;
    let mut num: i32 = (s.movement.x as i32);
    let mut num2: i32 = (s.movement.y as i32);
    let mut vector: Vec2 = (position_in_world + Vec2::new(((num as f32) * 0.5), ((num2 as f32) * 0.5)));
    cx.sounds.push(Sound {
        name: "Item180",
        at: vector,
        pitch: 0.0,
        volume: 1.0,
    });
    {
        let mut i: i32 = 0;
        while i < 50 {
            if (cx.next(2) == 0) {
                let mut num3: usize = cx.dust(position_in_world, num, num2, 57, 0.0, 0.0, 200, Color::TRANSPARENT, 1.8);
                {
                    let r = (cx.d(num3).position - vector);
                    cx.d(num3).velocity = r;
                }
                {
                    let r = safe_normalize(cx.d(num3).velocity, Vec2::ZERO);
                    cx.d(num3).velocity = r;
                }
                cx.d(num3).velocity *= 9.5;
                cx.d(num3).no_gravity = true;
                {
                    let r = cx.float();
                    cx.d(num3).velocity *= r;
                }
            }
            if (cx.next(3) == 0) {
                let mut num4: usize = cx.dust(position_in_world, num, num2, 43, 0.0, 0.0, 254, Color::TRANSPARENT, 1.3);
                {
                    let r = (cx.d(num4).position - vector);
                    cx.d(num4).velocity = r;
                }
                {
                    let r = safe_normalize(cx.d(num4).velocity, Vec2::ZERO);
                    cx.d(num4).velocity = r;
                }
                cx.d(num4).velocity *= 9.5;
                cx.d(num4).no_gravity = true;
                {
                    let r = cx.float();
                    cx.d(num4).velocity *= r;
                }
            }
            i += 1;
        }
    }
    let mut num5: i32 = 4;
    let mut point: (i32, i32) = to_tile(s.position);
    // The dust of the ground: the game makes it (`trs_game/src/effects.rs`).
}

pub fn in_screen_dungeon_spawn<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut movement_vector: Vec2 = s.movement;
    let mut position_in_world: Vec2 = s.position;
    let mut unique_info_piece: i32 = s.info;
    let mut vector: Vec2 = (position_in_world + (Vec2::new(-0.5, -1.0) * movement_vector));
    let mut num: i32 = cx.range(2, 5);
    {
        let mut i: i32 = 0;
        while i < num {
            let mut gore: usize = {
                let a1_0 = ((vector + Vec2::new(-16.0, -16.0)) + (movement_vector * Vec2::new(cx.float(), (0.5 + (cx.float() * 0.5)))));
                let a1_1 = cx.circular(2.0, 2.0);
                let a1_2 = cx.range(61, 64);
                let a1_3 = 1.0;
                cx.gore_perfect(a1_0, a1_1, a1_2, a1_3)
            };
            cx.g(gore).scale *= 1.0;
            {
                let r = (cx.g(gore).velocity * 5.0);
                cx.g(gore).position -= r;
            }
            i += 1;
        }
    }
    // The game plays it.
}

pub fn paladins_shield_hit<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut val = Tex::Item(938);
    let mut position_in_world: Vec2 = s.position;
    let mut num: i32 = (position_in_world.x as i32);
    let mut num2: i32 = (position_in_world.y as i32);
    let mut vector: Vec2 = Vec2::ZERO;
    if ((num >= 0) && (num < 256)) {
        let player = cx.player(num);
        vector = player.mounted_center;
        let mut fading_particle = Particle::fading();
        let mut num3: i32 = 30;
        fading_particle.follow_player_index = num;
        fading_particle.color_tint = (Color::new(255, 255, 255, 220) * 0.85);
        {
            let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
            fading_particle.set_basic(tex, frame, velocity, position);
        }
        fading_particle.set_fading((num3 as f32), true);
        fading_particle.fade_in_normalized_time = 0.1;
        fading_particle.fade_out_normalized_time = 0.1;
        fading_particle.scale = (Vec2::new(1.0, 1.0) * 0.65);
        fading_particle.scale_velocity = (Vec2::new(2.0, 2.0) / (num3 as f32));
        fading_particle.scale_acceleration = ((-fading_particle.scale_velocity) / (num3 as f32));
        cx.over.push(fading_particle.clone());
        {
            let mut i: i32 = 0;
            while i < 4 {
                let mut dust: usize = cx.dust(player.position, player.width, player.height, 57, 0.0, 0.0, 0, Color::TRANSPARENT, 1.0);
                cx.d(dust).velocity *= 3.0;
                cx.d(dust).no_gravity = true;
                cx.d(dust).scale = 1.0;
                cx.d(dust).fade_in = 1.5;
                cx.d(dust).no_light = true;
                i += 1;
            }
        }
    }
    if ((num2 >= 0) && (num2 < 256)) {
        let player2 = cx.player(num2);
        let mut fading_particle2 = Particle::fading();
        let mut num4: f32 = 15.0;
        fading_particle2.follow_player_index = num;
        fading_particle2.color_tint = (Color::new(255, 255, 255, 127) * 0.75);
        {
            let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
            fading_particle2.set_basic(tex, frame, velocity, position);
        }
        fading_particle2.set_fading(num4, true);
        fading_particle2.fade_in_normalized_time = 0.1;
        fading_particle2.fade_out_normalized_time = 0.1;
        fading_particle2.scale = (Vec2::new(1.0, 1.0) * 0.65);
        fading_particle2.scale_velocity = (Vec2::new(2.0, 2.0) / num4);
        fading_particle2.scale_acceleration = ((-fading_particle2.scale_velocity) / num4);
        let mut vector2: Vec2 = (vector - player2.mounted_center);
        fading_particle2.local_position = (-vector2);
        if (num == -1) {
            fading_particle2.local_position = player2.mounted_center;
        }
        fading_particle2.velocity = ((vector2 * 0.5) / num4);
        cx.over.push(fading_particle2.clone());
        {
            let mut j: i32 = 0;
            while j < 4 {
                let mut dust2: usize = cx.dust(player2.position, player2.width, player2.height, 57, 0.0, 0.0, 0, Color::TRANSPARENT, 1.0);
                cx.d(dust2).velocity *= 3.0;
                cx.d(dust2).no_gravity = true;
                cx.d(dust2).scale = 1.0;
                cx.d(dust2).fade_in = 1.5;
                cx.d(dust2).no_light = true;
                j += 1;
            }
        }
    }
}

pub fn storm_lightning_windup<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = (cx.range(1, 3) as f32);
    let mut num3: f32 = 0.7;
    let mut num4: i32 = 916;
    let mut white: Color = Color::new(255, 255, 255, 255);
    if (s.info != 0) {
        white = unpack(s.info);
    }
    white.a = 0;
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut num6: i32 = cx.range(7, 11);
            let mut f: f32 = ((((PI * 2.0) * num5) + num) + (cx.dir() * 0.25));
            let mut num7: f32 = ((cx.float() * 3.0) + 0.1);
            let mut vector: Vec2 = (cx.circular(6.0, 6.0) * num3);
            let mut color_tint: Color = white;
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num4), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num4), 2, (num6 as f32));
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = (((to_vec(f) * num7) * Vec2::new(1.0, 0.5)) + (s.movement * 0.5));
            randomized_frame_particle.color_tint = color_tint;
            randomized_frame_particle.local_position = (s.position + vector);
            randomized_frame_particle.rotation = to_rot(randomized_frame_particle.velocity);
            randomized_frame_particle.scale = (Vec2::new(1.5, 0.75) * 1.0);
            randomized_frame_particle.fade_in_normalized_time = 1.0;
            randomized_frame_particle.fade_out_normalized_time = 0.9;
            randomized_frame_particle.scale_velocity = splat(0.025);
            if (cx.next(3) == 0) {
                randomized_frame_particle.local_position += (randomized_frame_particle.velocity * ((num6 - 1) as f32));
                randomized_frame_particle.velocity *= -0.5;
            }
            cx.over.push(randomized_frame_particle.clone());
            let mut randomized_frame_particle2 = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num4), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle2.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num4), 2, (num6 as f32));
                randomized_frame_particle2.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle2.velocity = randomized_frame_particle.velocity;
            randomized_frame_particle2.color_tint = Color::new(255, 255, 255, 0);
            randomized_frame_particle2.local_position = randomized_frame_particle.local_position;
            randomized_frame_particle2.rotation = randomized_frame_particle.rotation;
            randomized_frame_particle2.scale = (randomized_frame_particle.scale * 0.5);
            randomized_frame_particle2.fade_in_normalized_time = randomized_frame_particle.fade_in_normalized_time;
            randomized_frame_particle2.fade_out_normalized_time = randomized_frame_particle.fade_out_normalized_time;
            randomized_frame_particle2.scale_velocity = (randomized_frame_particle.scale_velocity * 0.5);
            cx.over.push(randomized_frame_particle2.clone());
            num5 += (1.0 / num2);
        }
    }
}

pub fn spawn_lightning_explosion_dust<W: World>(cx: &mut Cx<W>, position: Vec2, custom_color: Color) {
    {
        let mut i: i32 = 0;
        while i < 12 {
            let mut dust: usize = cx.dust_perfect(position, 226, None, 0, Color::TRANSPARENT, 1.0);
            cx.hack_frame(dust, 278);
            cx.d(dust).color = custom_color;
            {
                let c = CustomData::Color(cx.d(dust).color);
                cx.d(dust).custom_data = c;
            }
            {
                let r = (1.0 + (cx.float() * 2.5));
                cx.d(dust).velocity *= r;
            }
            cx.d(dust).velocity += Vec2::new(0.0, -2.0);
            cx.d(dust).fade_in = 0.0;
            {
                let r = (0.4 + (cx.float() * 0.5));
                cx.d(dust).scale = r;
            }
            cx.d(dust).velocity.x *= 2.0;
            {
                let r = (cx.d(dust).velocity * 3.0);
                cx.d(dust).position -= r;
            }
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < 6 {
            let mut dust2: usize = cx.dust_perfect(position, 226, None, 0, Color::TRANSPARENT, 1.0);
            cx.hack_frame(dust2, 278);
            cx.d(dust2).color = custom_color;
            {
                let c = CustomData::Color(cx.d(dust2).color);
                cx.d(dust2).custom_data = c;
            }
            {
                let r = (1.0 + (cx.float() * 2.5));
                cx.d(dust2).velocity *= r;
            }
            cx.d(dust2).velocity += Vec2::new(0.0, -2.0);
            {
                let r = (1.7 + ((cx.any() as f32) * 1.0));
                cx.d(dust2).fade_in = r;
            }
            cx.d(dust2).no_gravity = true;
            {
                let r = (0.4 + (cx.float() * 0.5));
                cx.d(dust2).scale = r;
            }
            cx.d(dust2).velocity.x *= 2.0;
            cx.d(dust2).velocity *= 0.6;
            {
                let r = (cx.d(dust2).velocity * 3.0);
                cx.d(dust2).position -= r;
            }
            j += 1;
        }
    }
    {
        let mut k: i32 = 0;
        while k < 6 {
            let mut dust3: usize = {
                let a1_0 = (position + cx.circular(20.0, 20.0));
                let a1_1 = 226;
                let a1_2 = None;
                let a1_3 = 0;
                let a1_4 = Color::TRANSPARENT;
                let a1_5 = 1.0;
                cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
            };
            cx.hack_frame(dust3, 278);
            cx.d(dust3).color = custom_color;
            {
                let c = CustomData::Color(cx.d(dust3).color);
                cx.d(dust3).custom_data = c;
            }
            {
                let r = cx.rotated_random(Vec2::new(0.0, -1.0), 0.7853981852531433);
                cx.d(dust3).velocity = r;
            }
            {
                let r = (3.0 + (cx.float() * 6.5));
                cx.d(dust3).velocity *= r;
            }
            cx.d(dust3).fade_in = 0.0;
            {
                let r = (0.4 + (cx.float() * 0.5));
                cx.d(dust3).scale = r;
            }
            cx.d(dust3).no_gravity = true;
            {
                let r = (cx.d(dust3).velocity * 2.0);
                cx.d(dust3).position -= r;
            }
            k += 1;
        }
    }
    {
        let mut l: i32 = 0;
        while l < 6 {
            let mut dust4: usize = {
                let a2_0 = position;
                let a2_1 = 306;
                let a2_2 = Some(cx.rotated_random(Vec2::new(0.0, -4.0), 1.5707963705062866));
                let a2_3 = 0;
                let a2_4 = Color::TRANSPARENT;
                let a2_5 = 1.0;
                cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
            };
            cx.d(dust4).color = Color::new(custom_color.r, custom_color.g, custom_color.b, 0);
            cx.d(dust4).scale = 2.8;
            cx.d(dust4).fade_in = 0.0;
            {
                let r = (cx.next(3) != 0);
                cx.d(dust4).no_gravity = r;
            }
            let mut dust5: usize = cx.clone_dust(dust4);
            cx.d(dust5).color = Color::new(255, 255, 255, 0);
            cx.d(dust5).scale = 1.9;
            l += 1;
        }
    }
    {
        let mut m: i32 = 0;
        while m < 6 {
            let mut dust6: usize = {
                let a3_0 = position;
                let a3_1 = 306;
                let a3_2 = Some(cx.rotated_random(Vec2::new(0.0, -2.0), 1.5707963705062866));
                let a3_3 = 0;
                let a3_4 = Color::TRANSPARENT;
                let a3_5 = 1.0;
                cx.dust_perfect(a3_0, a3_1, a3_2, a3_3, a3_4, a3_5)
            };
            cx.d(dust6).color = Color::new(custom_color.r, custom_color.g, custom_color.b, 0);
            cx.d(dust6).scale = 2.8;
            cx.d(dust6).fade_in = 0.0;
            {
                let r = (cx.next(3) != 0);
                cx.d(dust6).no_gravity = r;
            }
            let mut dust7: usize = cx.clone_dust(dust6);
            cx.d(dust7).color = Color::new(255, 255, 255, 0);
            cx.d(dust7).scale = 1.9;
            m += 1;
        }
    }
    {
        let mut n: i32 = 0;
        while n < 3 {
            let mut dust8: usize = {
                let a4_0 = (position + cx.circular(20.0, 20.0));
                let a4_1 = 43;
                let a4_2 = Some((cx.circular(6.0, 6.0) * cx.float()));
                let a4_3 = 26;
                let a4_4 = lerp_c(custom_color, Color::new(255, 255, 255, 255), cx.float());
                let a4_5 = (1.0 + (cx.float() * 1.4));
                cx.dust_perfect(a4_0, a4_1, a4_2, a4_3, a4_4, a4_5)
            };
            cx.d(dust8).fade_in = 1.5;
            if ((cx.d(dust8).velocity.y > 0.0) && (cx.next(2) == 0)) {
                cx.d(dust8).velocity.y *= -1.0;
            }
            cx.d(dust8).no_gravity = true;
            n += 1;
        }
    }
}

pub fn lake_sparkle<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut fading_particle = Particle::fading();
    let mut vector: Vec2 = (Vec2::new(0.0, 1.0) * (-0.1 - (0.4 * cx.float())));
    vector = (s.movement / 60.0);
    {
        let (tex, frame, velocity, position) = (Tex::Star(0), Frame::Whole, Vec2::ZERO, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    let mut num: f32 = (50.0 + (90.0 * cx.float()));
    fading_particle.set_fading(num, true);
    fading_particle.acceleration_per_frame = (vector / num);
    fading_particle.color_tint = (Color::new(255, 255, 255, 0) * cx.float());
    fading_particle.fade_in_normalized_time = 0.45;
    fading_particle.fade_out_normalized_time = 0.45;
    fading_particle.rotation = (cx.float() * (PI * 2.0));
    fading_particle.rotation_velocity = ((cx.dir() * (PI * 2.0)) / 32.0);
    fading_particle.rotation_velocity *= ((s.movement).length() / 32.0).clamp(0.0, 1.0);
    fading_particle.scale = (Vec2::ONE * (0.5 + (0.5 * cx.float())));
    cx.behind.push(fading_particle.clone());
}

pub fn rainbow_boulder4<W: World>(cx: &mut Cx<W>, s: Settings, pet: bool) {
    if (!pet) {
        cx.sounds.push(Sound {
            name: "RainbowBoulder",
            at: s.position,
            pitch: 0.0,
            volume: 1.0,
        });
    }
    let mut num: i32 = 14;
    let mut num2: i32 = 20;
    if pet {
        num = 8;
        num2 = 10;
    }
    {
        let mut i: i32 = 0;
        while i < num {
            let mut num3: usize = {
                let a1_0 = s.position;
                let a1_1 = 0;
                let a1_2 = 0;
                let a1_3 = 66;
                let a1_4 = 0.0;
                let a1_5 = 0.0;
                let a1_6 = 100;
                let a1_7 = hsl(cx.float(), 1.0, 0.5, 255);
                let a1_8 = (if pet { 1.2 } else { 1.7 });
                cx.dust(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5, a1_6, a1_7, a1_8)
            };
            cx.d(num3).no_gravity = true;
            if pet {
                cx.d(num3).velocity *= 2.0;
                {
                    let r = (s.position + cx.circular(30.0, 30.0));
                    cx.d(num3).position = r;
                }
            } else {
                cx.d(num3).velocity *= 3.0;
                {
                    let r = (s.position + cx.circular(30.0, 30.0));
                    cx.d(num3).position = r;
                }
            }
            i += 1;
        }
    }
    let mut num4: i32 = 20;
    if pet {
        num4 = 12;
    }
    let mut rect: Rect = centered(s.position, Vec2::new((num4 as f32), (num4 as f32)));
    let mut num5: f32 = (to_rot(s.movement) + (PI / 2.0));
    {
        let mut num6: f32 = 0.0;
        while (num6 < (num2 as f32)) {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut num7: i32 = cx.range(20, 40);
            pretty_sparkle_particle.color_tint = hsl(cx.float(), 1.0, 0.5, 0);
            pretty_sparkle_particle.local_position = cx.in_rect(rect);
            pretty_sparkle_particle.rotation = ((PI / 2.0) + num5);
            pretty_sparkle_particle.scale = Vec2::new((1.0 + (cx.float() * 1.0)), (0.7 + (cx.float() * 0.7)));
            pretty_sparkle_particle.velocity = rotated(Vec2::new(0.0, -1.0), f64::from(num5));
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = (num7 as f32);
            pretty_sparkle_particle.fade_out_end = (num7 as f32);
            pretty_sparkle_particle.fade_in_end = ((num7 / 2) as f32);
            pretty_sparkle_particle.fade_out_start = ((num7 / 2) as f32);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            pretty_sparkle_particle2.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle2.local_position = cx.in_rect(rect);
            pretty_sparkle_particle2.rotation = ((PI / 2.0) + num5);
            pretty_sparkle_particle2.scale = (pretty_sparkle_particle.scale * 0.5);
            pretty_sparkle_particle2.velocity = rotated(Vec2::new(0.0, 1.0), f64::from(num5));
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = (num7 as f32);
            pretty_sparkle_particle2.fade_out_end = (num7 as f32);
            pretty_sparkle_particle2.fade_in_end = ((num7 / 2) as f32);
            pretty_sparkle_particle2.fade_out_start = ((num7 / 2) as f32);
            pretty_sparkle_particle2.additive_amount = 1.0;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            num6 += 1.0;
        }
    }
}

pub fn rainbow_boulder1<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = ((6 + cx.next(7)) as f32);
    let mut num3: f32 = cx.float();
    let _ = cx.next(2);
    {
        let mut num4: f32 = 0.0;
        while num4 < 1.0 {
            let mut zero: Vec2 = Vec2::ZERO;
            let mut vector: Vec2 = splat(((cx.float() * 0.3) + 1.0));
            let mut num5: f32 = (num + (cx.float() * (PI * 2.0)));
            num5 = (num + ((PI * 2.0) * num4));
            let mut rotation: f32 = (PI / 2.0);
            let mut vector2: Vec2 = (mul_f32(0.8, vector) * (0.9 + (0.1 * cx.float())));
            let mut num6: f32 = ((cx.next(20) + 180) as f32);
            let mut vector3: Vec2 = (cx.circular(16.0, 16.0) * vector);
            vector2 = cx.circular_edge(1.5, 1.5);
            vector2.x = 0.0;
            if (vector2.y > 0.0) {
                vector2.y *= -1.0;
            }
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = (vector2 + zero);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(num5) * (-(vector2 / num6))) - ((zero * 1.0) / num6));
            pretty_sparkle_particle.color_tint = hsl(((num3 + (cx.float() * 0.33)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            pretty_sparkle_particle.color_tint = hsl(((num4 + num3) % 1.0), 1.0, 0.5, 255);
            pretty_sparkle_particle.color_tint.a = 255;
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector;
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = (vector2 + zero);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(num5) * (-(vector2 / num6))) - ((zero * 1.0) / num6));
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector * 0.3);
            cx.over.push(pretty_sparkle_particle.clone());
            num4 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 21 {
            let mut dust: usize = {
                let a1_0 = s.position;
                let a1_1 = 16;
                let a1_2 = 16;
                let a1_3 = 66;
                let a1_4 = 0.0;
                let a1_5 = 0.0;
                let a1_6 = 100;
                let a1_7 = hsl(cx.float(), 1.0, 0.5, 255);
                let a1_8 = 1.7;
                cx.dust(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5, a1_6, a1_7, a1_8)
            };
            cx.d(dust).no_gravity = true;
            {
                let r = (cx.circular_edge(1.0, 1.0) * (8.0 + (2.0 * cx.float())));
                cx.d(dust).velocity = r;
            }
            {
                let r = (1.0 + cx.float());
                cx.d(dust).fade_in = r;
            }
            cx.d(dust).velocity.x = 0.0;
            if (cx.d(dust).velocity.y > 0.0) {
                cx.d(dust).velocity.y *= -1.0;
            }
            {
                let r = (cx.d(dust).velocity * 5.0);
                cx.d(dust).position -= r;
            }
            i += 1;
        }
    }
}

pub fn rainbow_boulder2<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (Tex::Star(0), Frame::Whole, s.movement, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    let mut num: f32 = 25.0;
    fading_particle.set_fading(num, true);
    fading_particle.acceleration_per_frame = (s.movement / num);
    fading_particle.color_tint = hsl(cx.float(), 1.0, 0.5, 255);
    fading_particle.fade_in_normalized_time = 0.5;
    fading_particle.fade_out_normalized_time = 0.5;
    fading_particle.rotation = (cx.float() * (PI * 2.0));
    fading_particle.scale = (Vec2::ONE * (0.5 + (0.5 * cx.float())));
    cx.over.push(fading_particle.clone());
    let mut fading_particle2 = fading_particle.clone();
    fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (Tex::Star(0), Frame::Whole, s.movement, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    fading_particle.set_fading(num, true);
    fading_particle.acceleration_per_frame = (s.movement / num);
    fading_particle.color_tint = hsl(cx.float(), 1.0, 1.0, 255);
    fading_particle.color_tint.a = 30;
    fading_particle.fade_in_normalized_time = 0.5;
    fading_particle.fade_out_normalized_time = 0.5;
    fading_particle.rotation = fading_particle2.rotation;
    fading_particle.scale = (fading_particle2.scale * 0.5);
    cx.over.push(fading_particle.clone());
}

pub fn rainbow_boulder3<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = ((3 + cx.next(7)) as f32);
    let mut num3: f32 = cx.float();
    let mut num4: f32 = ((PI / 2.0) * (((cx.next(2) * 2) - 1) as f32));
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut vector: Vec2 = ((s.movement * cx.dir()) * 0.15);
            let mut vector2: Vec2 = splat(((cx.float() * 0.2) + 0.3));
            let mut num6: f32 = (num + (cx.float() * (PI * 2.0)));
            num6 = (num + ((PI * 2.0) * num5));
            let mut rotation: f32 = (PI / 2.0);
            let mut vector3: Vec2 = (mul_f32(0.8, vector2) * (0.3 + (1.5 * cx.float())));
            let mut num7: f32 = ((cx.next(20) + 70) as f32);
            let mut vector4: Vec2 = (to_vec((((PI * 2.0) * num5) + num)) * ((14.0 - num2) + (cx.float() * 3.0)));
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(num6) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(num6) * (-(vector3 / num7))) - ((vector * 1.0) / num7));
            pretty_sparkle_particle.color_tint = hsl(((num3 + (cx.float() * 0.33)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            pretty_sparkle_particle.color_tint = hsl(((num5 + num3) % 1.0), 1.0, 0.5, 255);
            pretty_sparkle_particle.color_tint.a = 255;
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector2;
            pretty_sparkle_particle.local_position += (pretty_sparkle_particle.velocity * 4.0);
            pretty_sparkle_particle.velocity = rotated(pretty_sparkle_particle.velocity, f64::from(num4));
            pretty_sparkle_particle.acceleration_per_frame = rotated(pretty_sparkle_particle.acceleration_per_frame, f64::from(num4));
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(num6) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(num6) * (-(vector3 / num7))) - ((vector * 1.0) / num7));
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector2 * 0.3);
            pretty_sparkle_particle.local_position += (pretty_sparkle_particle.velocity * 4.0);
            pretty_sparkle_particle.velocity = rotated(pretty_sparkle_particle.velocity, f64::from(num4));
            pretty_sparkle_particle.acceleration_per_frame = rotated(pretty_sparkle_particle.acceleration_per_frame, f64::from(num4));
            cx.over.push(pretty_sparkle_particle.clone());
            num5 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 4 {
            let mut new_color: Color = hsl(((num3 + (cx.float() * 0.12)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            let mut num8: usize = cx.dust(s.position, 0, 0, 267, 0.0, 0.0, 0, new_color, 1.0);
            {
                let r = cx.circular(1.0, 1.0);
                cx.d(num8).velocity = r;
            }
            {
                let r = ((s.movement * cx.dir()) * 0.5);
                cx.d(num8).velocity += r;
            }
            cx.d(num8).no_gravity = true;
            {
                let r = (0.6 + (cx.float() * 0.9));
                cx.d(num8).scale = r;
            }
            {
                let r = (0.7 + (cx.float() * 0.8));
                cx.d(num8).fade_in = r;
            }
            cx.d(num8).no_light = true;
            cx.d(num8).no_light_emittance = true;
            if (num8 != 6000) {
                let mut dust: usize = cx.clone_dust(num8);
                cx.d(dust).scale /= 2.0;
                cx.d(dust).fade_in *= 0.75;
                cx.d(dust).color = Color::new(255, 255, 255, 255);
                cx.d(dust).no_light = true;
                cx.d(dust).no_light_emittance = true;
            }
            i += 1;
        }
    }
}

pub fn moon_lord_whip<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 30.0;
    let mut num2: f32 = ((PI * 2.0) * cx.float());
    num2 = to_rot(safe_normalize(s.movement, Vec2::ZERO));
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec(num2) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.3, 0.6, 0.7, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = (Vec2::new(6.0, 0.75) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.local_position -= ((vector * num) * 0.25);
            pretty_sparkle_particle.velocity = vector;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 1.0;
        }
    }
    {
        let mut num4: f32 = 0.0;
        while num4 < 1.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec(num2) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f(0.2, 1.0, 0.4, 1.0);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = (Vec2::new(6.0, 0.75) * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.local_position -= ((vector2 * num) * 0.25);
            pretty_sparkle_particle2.velocity = vector2;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 2 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 229;
                        let a1_2 = Some((rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.2;
                    {
                        let r = (cx.d(dust).velocity * 4.0);
                        cx.d(dust).position += r;
                    }
                    dust = {
                        let a2_0 = s.position;
                        let a2_1 = 229;
                        let a2_2 = Some(((-rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.2;
                    {
                        let r = (cx.d(dust).velocity * 4.0);
                        cx.d(dust).position += r;
                    }
                    i += 1;
                }
            }
            num4 += 1.0;
        }
    }
}

pub fn dead_cells_barrel_explosion<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut texture_asset = Tex::Extra(269);
    let mut value: Rect = Rect { x: 0, y: 0, width: 100, height: 100 };
    let mut value2: Rect = Rect {
        x: 0,
        y: 101,
        width: 100,
        height: 100,
    };
    let mut value3: Rect = Rect {
        x: 0,
        y: 202,
        width: 100,
        height: 100,
    };
    let mut color_tint: Color = Color::new(52, 208, 254, 20);
    let mut color: Color = Color::new(52, 208, 254, 20);
    let mut num: f32 = 25.0;
    let mut fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value), Vec2::ZERO, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    fading_particle.set_fading(num, true);
    fading_particle.color_tint = color;
    fading_particle.rotation = (cx.float() * (PI * 2.0));
    fading_particle.rotation_velocity = ((((PI * 2.0) * (1.0 / num)) * 1.0) * cx.dir());
    fading_particle.rotation_acceleration = ((0.0 - fading_particle.rotation_velocity) * (1.0 / num));
    fading_particle.fade_in_normalized_time = 0.01;
    fading_particle.fade_out_normalized_time = 0.1;
    fading_particle.scale = (Vec2::ONE * 1.0);
    fading_particle.scale_velocity = (Vec2::ONE * (2.0 / num));
    fading_particle.scale_acceleration = (fading_particle.scale_velocity * (-1.0 / num));
    cx.over.push(fading_particle.clone());
    let mut fading_particle2 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value2), Vec2::ZERO, s.position);
        fading_particle2.set_basic(tex, frame, velocity, position);
    }
    fading_particle2.set_fading((num * 0.8), true);
    fading_particle2.color_tint = (color * 0.25);
    fading_particle2.fade_in_normalized_time = 0.1;
    fading_particle2.fade_out_normalized_time = 0.1;
    fading_particle2.scale = (Vec2::ONE * 0.5);
    fading_particle2.scale_velocity = ((Vec2::ONE * 8.5) * (1.0 / num));
    fading_particle2.scale_acceleration = (fading_particle2.scale_velocity * (-1.0 / num));
    cx.over.push(fading_particle2.clone());
    let mut fading_particle3 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value2), Vec2::ZERO, s.position);
        fading_particle3.set_basic(tex, frame, velocity, position);
    }
    fading_particle3.set_fading(num, true);
    fading_particle3.color_tint = (color * 0.3);
    fading_particle3.fade_in_normalized_time = 0.4;
    fading_particle3.fade_out_normalized_time = 0.5;
    fading_particle3.scale = fading_particle.scale;
    fading_particle3.scale_velocity = fading_particle.scale_velocity;
    fading_particle3.scale_acceleration = fading_particle.scale_acceleration;
    cx.over.push(fading_particle3.clone());
    let mut fading_particle4 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value3), Vec2::ZERO, s.position);
        fading_particle4.set_basic(tex, frame, velocity, position);
    }
    fading_particle4.set_fading(num, true);
    fading_particle4.color_tint = color;
    fading_particle4.fade_in_normalized_time = 0.01;
    fading_particle4.fade_out_normalized_time = 0.7;
    fading_particle4.scale = (fading_particle.scale * 0.9);
    fading_particle4.scale_velocity = (fading_particle.scale_velocity * 1.5);
    fading_particle4.scale_acceleration = (fading_particle.scale_acceleration * 1.5);
    cx.over.push(fading_particle4.clone());
    {
        let mut num2: f32 = 0.0;
        while num2 < 1.0 {
            let mut num3: f32 = 25.0;
            let mut num4: f32 = ((PI * 2.0) * num2);
            let mut fading_particle5 = Particle::fading();
            {
                let (tex, frame, velocity, position) = (
                    Tex::Extra(89),
                    Frame::Whole,
                    (to_vec(num4) * (4.0 + (7.0 * cx.float()))),
                    (s.position + (to_vec(num4) * (10.0 + (90.0 * cx.float())))),
                );
                fading_particle5.set_basic(tex, frame, velocity, position);
            }
            fading_particle5.set_fading(num3, true);
            fading_particle5.acceleration_per_frame = (fading_particle5.velocity * (-1.0 / num3));
            fading_particle5.local_position -= (fading_particle5.velocity * 4.0);
            fading_particle5.color_tint = color_tint;
            fading_particle5.rotation = (num4 + (PI / 2.0));
            fading_particle5.fade_in_normalized_time = 0.2;
            fading_particle5.fade_out_normalized_time = 0.3;
            fading_particle5.scale = (Vec2::new(0.4, 0.8) * (0.6 + (0.6 * cx.float())));
            cx.behind.push(fading_particle5.clone());
            num2 += 0.04;
        }
    }
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut dust: usize = cx.dust_perfect(s.position, 267, Some(Vec2::ZERO), 0, Color::new(100, 200, 255, 127), 2.0);
            cx.d(dust).no_gravity = true;
            {
                let r = (rotated(Vec2::new(0.0, 12.0), f64::from(((PI * 2.0) * num5))) * cx.float());
                cx.d(dust).velocity = r;
            }
            num5 += (1.0 / 7.0);
        }
    }
}

pub fn moon_lord_whip_eye<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut val = Tex::Extra(270);
    {
        let mut num: f32 = 1.0;
        let mut num2: f32 = 45.0;
        let mut f: f32 = ((PI * 2.0) * cx.float());
        let mut fading_particle = Particle::fading();
        {
            let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
            fading_particle.set_basic(tex, frame, velocity, position);
        }
        fading_particle.set_fading(num2, true);
        fading_particle.color_tint = Color::new(255, 255, 255, 0);
        fading_particle.local_position = (s.position + (((to_vec(f) * num) * num2) * 0.5));
        fading_particle.rotation = 0.0;
        fading_particle.fade_in_normalized_time = 0.01;
        fading_particle.fade_out_normalized_time = 0.1;
        fading_particle.velocity = (s.movement * 0.05);
        fading_particle.acceleration_per_frame = ((-(s.movement * 0.25)) / num2);
        fading_particle.scale = (Vec2::new(1.0, 1.0) * (0.7 + (0.45 * cx.float())));
        cx.behind.push(fading_particle.clone());
    }
}

pub fn dead_cells_head_effect<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut val = Tex::Extra(266);
    let player = cx.player(i32::from(s.player));
    if player.active {
        let mut movement_vector: Vec2 = s.movement;
        movement_vector += Vec2::new(0.0, 0.0);
        {
            let mut num: f32 = 0.0;
            while num < 1.0 {
                let mut num2: f32 = (0.5 * remap((s.movement).length(), 0.0, 10.0, 0.5, 1.0));
                let mut num3: f32 = 1.0;
                let mut num4: f32 = 15.0;
                let mut f: f32 = ((PI * 2.0) * cx.float());
                let mut vector: Vec2 = (cx.circular(4.0, 4.0) * num2);
                let mut fading_player_shader_particle = Particle::fading_player();
                {
                    let (tex, frame, velocity, position) = (val, Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                    fading_player_shader_particle.set_basic(tex, frame, velocity, position);
                }
                fading_player_shader_particle.set_fading(num4, false);
                fading_player_shader_particle.shader = player.c_head;
                fading_player_shader_particle.velocity = (movement_vector * 0.5);
                fading_player_shader_particle.acceleration_per_frame = ((fading_player_shader_particle.velocity * (0.0 - (-1.0 / num4))) * 0.25);
                fading_player_shader_particle.local_position = (((s.position + ((((to_vec(f) * num3) * num2) * num4) * 0.5)) + vector) + (movement_vector * num));
                fading_player_shader_particle.local_position += (fading_player_shader_particle.velocity * -0.5);
                fading_player_shader_particle.rotation = (to_rot(movement_vector) + (PI / 2.0));
                fading_player_shader_particle.fade_in_normalized_time = 0.01;
                fading_player_shader_particle.fade_out_normalized_time = 0.1;
                fading_player_shader_particle.scale = (Vec2::new(0.6, 1.2) * num2);
                fading_player_shader_particle.scale_velocity = (fading_player_shader_particle.scale * (-1.0 / num4));
                cx.behind.push(fading_player_shader_particle.clone());
                num += 0.5;
            }
        }
    }
}

pub fn shadow_orb_explosion<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (20.0 + (10.0 * cx.float()));
    let mut num2: f32 = ((-PI) / 4.0);
    let mut num3: f32 = (0.2 + (0.4 * cx.float()));
    let mut color_tint: Color = hsl(((cx.float() * 0.05) + 0.75), 1.0, 0.5, 255);
    color_tint.a /= 2;
    color_tint = color_tint * ((cx.float() * 0.3) + 0.7);
    {
        let mut num4: f32 = 0.0;
        while num4 < 2.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 4.0) + (PI * num4)) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = color_tint;
            pretty_sparkle_particle.local_position = (s.position + cx.circular(16.0, 16.0));
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = ((Vec2::new(4.0, 1.0) * 1.1) * num3);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.local_position -= ((vector * num) * 0.25);
            pretty_sparkle_particle.velocity = (vector * 0.05);
            pretty_sparkle_particle.draw_vertical_axis = false;
            if (num4 == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 1.5;
                pretty_sparkle_particle.local_position -= (pretty_sparkle_particle.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num4 += 1.0;
        }
    }
    {
        let mut num5: f32 = 0.0;
        while num5 < 2.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec((((PI / 4.0) + (PI * num5)) + num2)) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f((91.0 / 120.0), 0.4, 0.2, 1.0);
            pretty_sparkle_particle2.local_position = (s.position + cx.circular(16.0, 16.0));
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = ((Vec2::new(4.0, 1.0) * 0.7) * num3);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.local_position -= ((vector2 * num) * 0.25);
            pretty_sparkle_particle2.velocity = (vector2 * 0.05);
            pretty_sparkle_particle2.draw_vertical_axis = false;
            if (num5 == 1.0) {
                pretty_sparkle_particle2.scale *= 1.5;
                pretty_sparkle_particle2.velocity *= 1.5;
                pretty_sparkle_particle2.local_position -= (pretty_sparkle_particle2.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 1 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 6;
                        let a1_2 = Some((rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.4;
                    let mut dust2: usize = {
                        let a2_0 = s.position;
                        let a2_1 = 6;
                        let a2_2 = Some(((-rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust2).no_gravity = true;
                    cx.d(dust2).scale = 1.4;
                    i += 1;
                }
            }
            num5 += 1.0;
        }
    }
    let mut position: Vec2 = (s.position + Vec2::new(-18.0, -16.0));
    let mut circle_half_width: f32 = 4.0;
    let mut circle_half_height: f32 = 4.0;
    {
        let mut j: i32 = 0;
        while j < 0 {
            let _ = (j % 2);
            let mut gore: usize = {
                let a3_0 = position;
                let a3_1 = Vec2::ZERO;
                let a3_2 = 99;
                let a3_3 = (1.0 + (cx.float() * 0.3));
                cx.gore(a3_0, a3_1, a3_2, a3_3)
            };
            {
                let r = cx.circular(circle_half_width, circle_half_height);
                cx.g(gore).velocity = r;
            }
            cx.g(gore).alpha = 127;
            {
                let r = ((PI * 2.0) * cx.float());
                cx.g(gore).rotation = r;
            }
            {
                let r = (cx.g(gore).velocity * 4.0);
                cx.g(gore).position += r;
            }
            gore = {
                let a4_0 = position;
                let a4_1 = Vec2::ZERO;
                let a4_2 = 99;
                let a4_3 = (0.8 + (cx.float() * 0.3));
                cx.gore(a4_0, a4_1, a4_2, a4_3)
            };
            {
                let r = cx.circular(circle_half_width, circle_half_height);
                cx.g(gore).velocity = r;
            }
            cx.g(gore).alpha = 127;
            {
                let r = ((PI * 2.0) * cx.float());
                cx.g(gore).rotation = r;
            }
            {
                let r = (cx.g(gore).velocity * 4.0);
                cx.g(gore).position += r;
            }
            gore = {
                let a5_0 = position;
                let a5_1 = Vec2::ZERO;
                let a5_2 = 99;
                let a5_3 = (1.2 + (cx.float() * 0.3));
                cx.gore(a5_0, a5_1, a5_2, a5_3)
            };
            {
                let r = cx.circular(circle_half_width, circle_half_height);
                cx.g(gore).velocity = r;
            }
            cx.g(gore).alpha = 127;
            {
                let r = ((PI * 2.0) * cx.float());
                cx.g(gore).rotation = r;
            }
            {
                let r = (cx.g(gore).velocity * 4.0);
                cx.g(gore).position += r;
            }
            j += 1;
        }
    }
}

pub fn shimmer_town_npcsend<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut rect: Rect = centered(s.position, Vec2::new(30.0, 60.0));
    {
        let mut num: f32 = 0.0;
        while num < 20.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut num2: i32 = cx.range(20, 40);
            pretty_sparkle_particle.color_tint = hsl(cx.float(), 1.0, 0.5, 0);
            pretty_sparkle_particle.local_position = cx.in_rect(rect);
            pretty_sparkle_particle.rotation = (PI / 2.0);
            pretty_sparkle_particle.scale = Vec2::new((1.0 + (cx.float() * 2.0)), (0.7 + (cx.float() * 0.7)));
            pretty_sparkle_particle.velocity = Vec2::new(0.0, -1.0);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = (num2 as f32);
            pretty_sparkle_particle.fade_out_end = (num2 as f32);
            pretty_sparkle_particle.fade_in_end = ((num2 / 2) as f32);
            pretty_sparkle_particle.fade_out_start = ((num2 / 2) as f32);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            pretty_sparkle_particle2.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle2.local_position = cx.in_rect(rect);
            pretty_sparkle_particle2.rotation = (PI / 2.0);
            pretty_sparkle_particle2.scale = (pretty_sparkle_particle.scale * 0.5);
            pretty_sparkle_particle2.velocity = Vec2::new(0.0, -1.0);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = (num2 as f32);
            pretty_sparkle_particle2.fade_out_end = (num2 as f32);
            pretty_sparkle_particle2.fade_in_end = ((num2 / 2) as f32);
            pretty_sparkle_particle2.fade_out_start = ((num2 / 2) as f32);
            pretty_sparkle_particle2.additive_amount = 1.0;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            num += 1.0;
        }
    }
}

pub fn shimmer_town_npc<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut rectangle: Rect = centered(s.position, Vec2::new(30.0, 60.0));
    {
        let mut num: f32 = 0.0;
        while num < 20.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut num2: i32 = cx.range(20, 40);
            pretty_sparkle_particle.color_tint = hsl(cx.float(), 1.0, 0.5, 0);
            pretty_sparkle_particle.local_position = cx.in_rect(rectangle);
            pretty_sparkle_particle.rotation = (PI / 2.0);
            pretty_sparkle_particle.scale = Vec2::new((1.0 + (cx.float() * 2.0)), (0.7 + (cx.float() * 0.7)));
            pretty_sparkle_particle.velocity = Vec2::new(0.0, -1.0);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = (num2 as f32);
            pretty_sparkle_particle.fade_out_end = (num2 as f32);
            pretty_sparkle_particle.fade_in_end = ((num2 / 2) as f32);
            pretty_sparkle_particle.fade_out_start = ((num2 / 2) as f32);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            pretty_sparkle_particle2.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle2.local_position = cx.in_rect(rectangle);
            pretty_sparkle_particle2.rotation = (PI / 2.0);
            pretty_sparkle_particle2.scale = (pretty_sparkle_particle.scale * 0.5);
            pretty_sparkle_particle2.velocity = Vec2::new(0.0, -1.0);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = (num2 as f32);
            pretty_sparkle_particle2.fade_out_end = (num2 as f32);
            pretty_sparkle_particle2.fade_in_end = ((num2 / 2) as f32);
            pretty_sparkle_particle2.fade_out_start = ((num2 / 2) as f32);
            pretty_sparkle_particle2.additive_amount = 1.0;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            num += 1.0;
        }
    }
    {
        let mut i: i32 = 0;
        while i < 20 {
            let mut num3: usize = cx.dust(
                Vec2::new((rectangle.x as f32), (rectangle.y as f32)),
                rectangle.width,
                rectangle.height,
                308,
                0.0,
                0.0,
                0,
                Color::TRANSPARENT,
                1.0,
            );
            cx.d(num3).velocity.y -= 8.0;
            cx.d(num3).velocity.x *= 0.5;
            cx.d(num3).scale = 0.8;
            cx.d(num3).no_gravity = true;
            match cx.next(6) {
                0 => {
                    cx.d(num3).color = Color::new(255, 255, 210, 255);
                }
                1 => {
                    cx.d(num3).color = Color::new(190, 245, 255, 255);
                }
                2 => {
                    cx.d(num3).color = Color::new(255, 150, 255, 255);
                }
                _ => {
                    cx.d(num3).color = Color::new(190, 175, 255, 255);
                }
            }
            i += 1;
        }
    }
    cx.sounds.push(Sound {
        name: "Item29",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn digestion<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut position_in_world: Vec2 = s.position;
    let mut num: i32 = (if (s.movement.x < 0.0) { 1 } else { -1 });
    let mut num2: i32 = cx.next(4);
    {
        let mut i: i32 = 0;
        while (i < (3 + num2)) {
            let mut num3: usize = cx.dust(
                (((position_in_world + ((Vec2::new(1.0, 0.0) * ((-num) as f32)) * 8.0)) - (Vec2::ONE * 5.0)) + (Vec2::new(0.0, 1.0) * 8.0)),
                3,
                6,
                216,
                ((-num) as f32),
                1.0,
                0,
                Color::TRANSPARENT,
                1.0,
            );
            cx.d(num3).velocity /= 2.0;
            cx.d(num3).scale = 0.8;
            i += 1;
        }
    }
    if (cx.next(30) == 0) {
        let mut num4: usize = {
            let a1_0 = (position_in_world + ((Vec2::new(1.0, 0.0) * ((-num) as f32)) * 8.0));
            let a1_1 = Vec2::ZERO;
            let a1_2 = cx.range(580, 583);
            let a1_3 = 1.0;
            cx.gore(a1_0, a1_1, a1_2, a1_3)
        };
        cx.g(num4).velocity /= 2.0;
        {
            let r = (cx.g(num4).velocity.y).abs();
            cx.g(num4).velocity.y = r;
        }
        {
            let r = ((0.0 - (cx.g(num4).velocity.x).abs()) * (num as f32));
            cx.g(num4).velocity.x = r;
        }
    }
    cx.sounds.push(Sound {
        name: "Item16",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn shimmer_block<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = ((s.info as f32) / 1000.0);
    if (num <= 0.0) {
        num = 1.0;
    }
    let mut fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (Tex::Star(0), Frame::Whole, s.movement, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    let mut num2: f32 = 45.0;
    fading_particle.set_fading(num2, true);
    fading_particle.acceleration_per_frame = (s.movement / num2);
    fading_particle.color_tint = hsl(cx.float(), 0.75, 0.8, 255);
    fading_particle.color_tint.a = 30;
    fading_particle.fade_in_normalized_time = 0.5;
    fading_particle.fade_out_normalized_time = 0.5;
    fading_particle.rotation = (cx.float() * (PI * 2.0));
    fading_particle.scale = ((Vec2::ONE * (0.5 + (0.5 * cx.float()))) * num);
    cx.over.push(fading_particle.clone());
}

pub fn load_out_change<W: World>(cx: &mut Cx<W>, s: Settings) {
    let player = cx.player(i32::from(s.player));
    if player.active {
        let mut hitbox: Rect = player.hitbox();
        let mut num: i32 = 6;
        hitbox.height -= num;
        if (player.grav_dir == 1.0) {
            hitbox.y += num;
        }
        {
            let mut i: i32 = 0;
            while i < 40 {
                let mut dust: usize = {
                    let a1_0 = cx.in_rect(hitbox);
                    let a1_1 = 16;
                    let a1_2 = None;
                    let a1_3 = 120;
                    let a1_4 = Color::TRANSPARENT;
                    let a1_5 = ((cx.float() * 0.8) + 0.8);
                    cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                };
                {
                    let r = rotated(Vec2::new(0.0, ((((-hitbox.height) as f32) * cx.float()) * 0.04)), f64::from(((cx.dir() * (PI * 2.0)) * 0.1)));
                    cx.d(dust).velocity = r;
                }
                {
                    let r = ((player.velocity * 2.0) * cx.float());
                    cx.d(dust).velocity += r;
                }
                cx.d(dust).no_gravity = true;
                cx.d(dust).no_light_emittance = true;
                cx.d(dust).no_light = true;
                i += 1;
            }
        }
        {
            let mut j: i32 = 0;
            while j < 5 {
                let mut dust2: usize = {
                    let a2_0 = cx.in_rect(hitbox);
                    let a2_1 = 43;
                    let a2_2 = None;
                    let a2_3 = 254;
                    let a2_4 = hsl(cx.float(), 0.3, 0.8, 255);
                    let a2_5 = ((cx.float() * 0.8) + 0.8);
                    cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                };
                {
                    let r = rotated(Vec2::new(0.0, ((((-hitbox.height) as f32) * cx.float()) * 0.04)), f64::from(((cx.dir() * (PI * 2.0)) * 0.1)));
                    cx.d(dust2).velocity = r;
                }
                {
                    let r = ((player.velocity * 2.0) * cx.float());
                    cx.d(dust2).velocity += r;
                }
                cx.d(dust2).no_gravity = true;
                cx.d(dust2).no_light_emittance = true;
                cx.d(dust2).no_light = true;
                j += 1;
            }
        }
    }
}

pub fn town_slime_transform<W: World>(cx: &mut Cx<W>, s: Settings) {
    match s.info {
        0 => {
            nerdy_slime_effect(cx, s);
        }
        1 => {
            copper_slime_effect(cx, s);
        }
        2 => {
            elder_slime_effect(cx, s);
        }
        _ => {}
    }
}

pub fn dead_cells_mushroom_boi_explosion<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut bloody_explosion_particle = Particle::bloody();
    let mut light_color_tint: Color = (Color::new(255, 10, 10, 50) * 0.35);
    bloody_explosion_particle.light_color_tint = light_color_tint;
    bloody_explosion_particle.color_tint = light_color_tint;
    bloody_explosion_particle.local_position = s.position;
    bloody_explosion_particle.time_to_live = 10.0;
    bloody_explosion_particle.fade_in_normalized_time = 0.3;
    bloody_explosion_particle.fade_out_normalized_time = 0.6;
    bloody_explosion_particle.velocity = Vec2::ZERO;
    bloody_explosion_particle.initial_scale = 1.0;
    cx.behind.push(bloody_explosion_particle.clone());
    let mut texture_asset = Tex::Extra(269);
    let mut value: Rect = Rect { x: 0, y: 0, width: 100, height: 100 };
    let mut value2: Rect = Rect {
        x: 0,
        y: 101,
        width: 100,
        height: 100,
    };
    let mut value3: Rect = Rect {
        x: 0,
        y: 202,
        width: 100,
        height: 100,
    };
    let mut color_tint: Color = (Color::new(255, 10, 10, 127) * 0.45);
    let mut color: Color = (Color::new(255, 10, 10, 127) * 0.45);
    let mut num2: f32 = 15.0;
    let mut fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value), Vec2::ZERO, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    fading_particle.set_fading(num2, true);
    fading_particle.color_tint = color;
    fading_particle.rotation = (cx.float() * (PI * 2.0));
    fading_particle.rotation_velocity = ((((PI * 2.0) * (1.0 / num2)) * 1.0) * cx.dir());
    fading_particle.rotation_acceleration = ((0.0 - fading_particle.rotation_velocity) * (1.0 / num2));
    fading_particle.fade_in_normalized_time = 0.01;
    fading_particle.fade_out_normalized_time = 0.1;
    fading_particle.scale = (Vec2::ONE * 0.6);
    fading_particle.scale_velocity = (Vec2::ONE * (1.2 / num2));
    fading_particle.scale_acceleration = (fading_particle.scale_velocity * (-1.0 / num2));
    cx.over.push(fading_particle.clone());
    let mut fading_particle2 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value2), Vec2::ZERO, s.position);
        fading_particle2.set_basic(tex, frame, velocity, position);
    }
    fading_particle2.set_fading((num2 * 0.8), true);
    fading_particle2.color_tint = (color * 0.25);
    fading_particle2.fade_in_normalized_time = 0.1;
    fading_particle2.fade_out_normalized_time = 0.1;
    fading_particle2.scale = (Vec2::ONE * 0.3);
    fading_particle2.scale_velocity = ((Vec2::ONE * 6.5) * (1.0 / num2));
    fading_particle2.scale_acceleration = (fading_particle2.scale_velocity * (-1.0 / num2));
    cx.over.push(fading_particle2.clone());
    let mut fading_particle3 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value2), Vec2::ZERO, s.position);
        fading_particle3.set_basic(tex, frame, velocity, position);
    }
    fading_particle3.set_fading(num2, true);
    fading_particle3.color_tint = (color * 0.3);
    fading_particle3.fade_in_normalized_time = 0.4;
    fading_particle3.fade_out_normalized_time = 0.5;
    fading_particle3.scale = fading_particle.scale;
    fading_particle3.scale_velocity = fading_particle.scale_velocity;
    fading_particle3.scale_acceleration = fading_particle.scale_acceleration;
    cx.over.push(fading_particle3.clone());
    let mut fading_particle4 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (texture_asset, Frame::Part(value3), Vec2::ZERO, s.position);
        fading_particle4.set_basic(tex, frame, velocity, position);
    }
    fading_particle4.set_fading(num2, true);
    fading_particle4.color_tint = color;
    fading_particle4.fade_in_normalized_time = 0.01;
    fading_particle4.fade_out_normalized_time = 0.7;
    fading_particle4.scale = (fading_particle.scale * 0.9);
    fading_particle4.scale_velocity = (fading_particle.scale_velocity * 1.5);
    fading_particle4.scale_acceleration = (fading_particle.scale_acceleration * 1.5);
    cx.over.push(fading_particle4.clone());
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = 15.0;
            let mut num5: f32 = ((PI * 2.0) * num3);
            let mut fading_particle5 = Particle::fading();
            {
                let (tex, frame, velocity, position) = (
                    Tex::Extra(89),
                    Frame::Whole,
                    (to_vec(num5) * (4.0 + (7.0 * cx.float()))),
                    (s.position + (to_vec(num5) * (10.0 + (90.0 * cx.float())))),
                );
                fading_particle5.set_basic(tex, frame, velocity, position);
            }
            fading_particle5.set_fading(num4, true);
            fading_particle5.acceleration_per_frame = (fading_particle5.velocity * (-1.0 / num4));
            fading_particle5.local_position -= (fading_particle5.velocity * 4.0);
            fading_particle5.color_tint = color_tint;
            fading_particle5.rotation = (num5 + (PI / 2.0));
            fading_particle5.fade_in_normalized_time = 0.2;
            fading_particle5.fade_out_normalized_time = 0.3;
            fading_particle5.scale = (Vec2::new(0.4, 0.8) * (0.6 + (0.6 * cx.float())));
            cx.behind.push(fading_particle5.clone());
            num3 += (1.0 / 6.0);
        }
    }
}

pub fn dead_cells_barnacle_shot_firing<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut position_in_world: Vec2 = s.position;
    let mut movement_vector: Vec2 = s.movement;
    cx.sounds.push(Sound {
        name: "Item95",
        at: position_in_world,
        pitch: 0.0,
        volume: 1.0,
    });
    {
        let mut i: i32 = 0;
        while i < 15 {
            let mut position: Vec2 = (position_in_world + Vec2::new((cx.range(-4, 4) as f32), (cx.range(-4, 4) as f32)));
            let mut vector: Vec2 =
                (cx.rotated_random(safe_normalize(movement_vector, Vec2::ZERO), 0.19634954631328583) * (if (i >= 8) { (3.0 + (cx.float() * 2.0)) } else { (7.0 + (cx.float() * 2.0)) }));
            let mut dust: usize = cx.dust_perfect(position, 2, Some(vector), 0, Color::TRANSPARENT, 1.0);
            cx.d(dust).alpha = 50;
            {
                let r = (1.2 + ((cx.range(-5, 5) as f32) * 0.01));
                cx.d(dust).scale = r;
            }
            cx.d(dust).fade_in = 0.5;
            cx.d(dust).no_gravity = true;
            cx.d(dust).velocity = vector;
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < 5 {
            let mut position2: Vec2 = (position_in_world + Vec2::new((cx.range(-4, 4) as f32), (cx.range(-4, 4) as f32)));
            let mut vector2: Vec2 = (cx.rotated_random(safe_normalize(movement_vector, Vec2::ZERO), 0.09817477315664291) * (0.0 + (cx.float() * 8.0)));
            let mut dust2: usize = cx.dust_perfect(position2, 267, Some(vector2), 0, Color::TRANSPARENT, 1.0);
            cx.d(dust2).alpha = 127;
            {
                let r = lerp_c(Color::new(85, 107, 47, 255), Color::new(255, 255, 255, 255), (cx.float() * 0.25));
                cx.d(dust2).color = r;
            }
            {
                let r = (0.6 + (cx.float() * 0.6));
                cx.d(dust2).fade_in = r;
            }
            cx.d(dust2).scale = 0.5;
            cx.d(dust2).no_gravity = true;
            cx.d(dust2).velocity = vector2;
            j += 1;
        }
    }
}

pub fn elder_slime_effect<W: World>(cx: &mut Cx<W>, s: Settings) {
    {
        let mut i: i32 = 0;
        while i < 30 {
            let mut dust: usize = {
                let a1_0 = (s.position + cx.circular(20.0, 20.0));
                let a1_1 = 43;
                let a1_2 = Some((((s.movement * 0.75) + cx.circular(6.0, 6.0)) * cx.float()));
                let a1_3 = 26;
                let a1_4 = lerp_c(Color::new(255, 231, 69, 255), Color::new(255, 255, 255, 255), cx.float());
                let a1_5 = (1.0 + (cx.float() * 1.4));
                cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
            };
            cx.d(dust).fade_in = 1.5;
            if ((cx.d(dust).velocity.y > 0.0) && (cx.next(2) == 0)) {
                cx.d(dust).velocity.y *= -1.0;
            }
            cx.d(dust).no_gravity = true;
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < 8 {
            let mut gq: usize = {
                let a2_0 = (s.position + (cx.vector(-30.0, 30.0) * Vec2::new(0.5, 1.0)));
                let a2_1 = Vec2::ZERO;
                let a2_2 = (61 + cx.next(3));
                let a2_3 = 1.0;
                cx.gore(a2_0, a2_1, a2_2, a2_3)
            };
            cx.g(gq).velocity *= 0.5;
            j += 1;
        }
    }
}

pub fn nerdy_slime_effect<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut new_color: Color = Color::new(0, 80, 255, 100);
    {
        let mut i: i32 = 0;
        while i < 60 {
            let _ = {
                let a1_0 = s.position;
                let a1_1 = 4;
                let a1_2 = Some((((s.movement * 0.75) + cx.circular(6.0, 6.0)) * cx.float()));
                let a1_3 = 175;
                let a1_4 = new_color;
                let a1_5 = (0.6 + (cx.float() * 1.4));
                cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
            };
            i += 1;
        }
    }
}

pub fn copper_slime_effect<W: World>(cx: &mut Cx<W>, s: Settings) {
    {
        let mut i: i32 = 0;
        while i < 40 {
            let mut dust: usize = {
                let a1_0 = (s.position + cx.circular(20.0, 20.0));
                let a1_1 = 43;
                let a1_2 = Some((((s.movement * 0.75) + cx.circular(6.0, 6.0)) * cx.float()));
                let a1_3 = 26;
                let a1_4 = lerp_c(Color::new(183, 88, 25, 255), Color::new(255, 255, 255, 255), (cx.float() * 0.5));
                let a1_5 = (1.0 + (cx.float() * 1.4));
                cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
            };
            cx.d(dust).fade_in = 1.5;
            if ((cx.d(dust).velocity.y > 0.0) && (cx.next(2) == 0)) {
                cx.d(dust).velocity.y *= -1.0;
            }
            cx.d(dust).no_gravity = true;
            i += 1;
        }
    }
}

pub fn shimmer_arrow<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 20.0;
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut num2: f32 = (((PI * 2.0) * cx.dir()) * 0.05);
            let mut color: Color = hsl(cx.float(), 1.0, 0.5, 255);
            color.a /= 2;
            let mut value: Color = color;
            value.a = 255;
            value = lerp_c(value, Color::new(255, 255, 255, 255), 0.5);
            {
                let mut num3: f32 = 0.0;
                while num3 < 4.0 {
                    let mut pretty_sparkle_particle = Particle::sparkle();
                    let mut vector: Vec2 = (to_vec((((PI / 2.0) * num3) + num2)) * 4.0);
                    pretty_sparkle_particle.color_tint = color;
                    pretty_sparkle_particle.local_position = s.position;
                    pretty_sparkle_particle.rotation = to_rot(vector);
                    pretty_sparkle_particle.scale = (Vec2::new((if ((num3 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 1.1);
                    pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
                    pretty_sparkle_particle.fade_out_normalized_time = 0.95;
                    pretty_sparkle_particle.time_to_live = num;
                    pretty_sparkle_particle.fade_out_end = num;
                    pretty_sparkle_particle.fade_in_end = (num / 2.0);
                    pretty_sparkle_particle.fade_out_start = (num / 2.0);
                    pretty_sparkle_particle.additive_amount = 0.35;
                    pretty_sparkle_particle.velocity = ((-vector) * 0.2);
                    pretty_sparkle_particle.draw_vertical_axis = false;
                    if ((num3 % 2.0) == 1.0) {
                        pretty_sparkle_particle.scale *= 0.9;
                        pretty_sparkle_particle.velocity *= 0.9;
                    }
                    cx.over.push(pretty_sparkle_particle.clone());
                    num3 += 1.0;
                }
            }
            {
                let mut num4: f32 = 0.0;
                while num4 < 4.0 {
                    let mut pretty_sparkle_particle2 = Particle::sparkle();
                    let mut vector2: Vec2 = (to_vec((((PI / 2.0) * num4) + num2)) * 4.0);
                    pretty_sparkle_particle2.color_tint = value;
                    pretty_sparkle_particle2.local_position = s.position;
                    pretty_sparkle_particle2.rotation = to_rot(vector2);
                    pretty_sparkle_particle2.scale = (Vec2::new((if ((num4 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 0.7);
                    pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
                    pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
                    pretty_sparkle_particle2.time_to_live = num;
                    pretty_sparkle_particle2.fade_out_end = num;
                    pretty_sparkle_particle2.fade_in_end = (num / 2.0);
                    pretty_sparkle_particle2.fade_out_start = (num / 2.0);
                    pretty_sparkle_particle2.velocity = (vector2 * 0.2);
                    pretty_sparkle_particle2.draw_vertical_axis = false;
                    if ((num4 % 2.0) == 1.0) {
                        pretty_sparkle_particle2.scale *= 1.2;
                        pretty_sparkle_particle2.velocity *= 1.2;
                    }
                    cx.over.push(pretty_sparkle_particle2.clone());
                    if (i == 0) {
                        {
                            let mut j: i32 = 0;
                            while j < 1 {
                                let mut dust: usize = {
                                    let a1_0 = s.position;
                                    let a1_1 = 306;
                                    let a1_2 = Some((rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                                    let a1_3 = 0;
                                    let a1_4 = Color::TRANSPARENT;
                                    let a1_5 = 1.0;
                                    cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                                };
                                cx.d(dust).no_gravity = true;
                                cx.d(dust).scale = 1.4;
                                cx.d(dust).fade_in = 1.2;
                                cx.d(dust).color = color;
                                let mut dust2: usize = {
                                    let a2_0 = s.position;
                                    let a2_1 = 306;
                                    let a2_2 = Some(((-rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                                    let a2_3 = 0;
                                    let a2_4 = Color::TRANSPARENT;
                                    let a2_5 = 1.0;
                                    cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                                };
                                cx.d(dust2).no_gravity = true;
                                cx.d(dust2).scale = 1.4;
                                cx.d(dust2).fade_in = 1.2;
                                cx.d(dust2).color = color;
                                j += 1;
                            }
                        }
                    }
                    num4 += 1.0;
                }
            }
            i += 1;
        }
    }
}

pub fn pet_exchange<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut position_in_world: Vec2 = s.position;
    {
        let mut i: i32 = 0;
        while i < 13 {
            let mut gore: usize = {
                let a1_0 = ((position_in_world + Vec2::new(-20.0, -20.0)) + cx.circular(20.0, 20.0));
                let a1_1 = Vec2::ZERO;
                let a1_2 = cx.range(61, 64);
                let a1_3 = (1.0 + (cx.float() * 0.3));
                cx.gore(a1_0, a1_1, a1_2, a1_3)
            };
            cx.g(gore).alpha = 100;
            {
                let r = ((to_vec(((PI * 2.0) * (cx.any() as f32))) * cx.float()) + (s.movement * 0.5));
                cx.g(gore).velocity = r;
            }
            i += 1;
        }
    }
}

pub fn terra_blade<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 30.0;
    let mut num2: f32 = (to_rot(s.movement) + (PI / 2.0));
    let mut x: f32 = 3.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 4.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 2.0) * num3) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.2, 0.85, 0.4, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = (Vec2::new(x, 0.5) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.velocity = ((-vector) * 0.2);
            pretty_sparkle_particle.draw_vertical_axis = false;
            if ((num3 % 2.0) == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 2.0;
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 1.0;
        }
    }
    {
        let mut num4: f32 = -1.0;
        while num4 <= 1.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let _ = (to_vec(num2) * 4.0);
            let mut vector2: Vec2 = (to_vec((((PI / 2.0) * num4) + num2)) * 2.0);
            pretty_sparkle_particle2.color_tint = rgba_f(0.4, 1.0, 0.4, 0.5);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = (Vec2::new(x, 0.5) * 1.1);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.additive_amount = 0.35;
            pretty_sparkle_particle2.velocity = (rotated(vector2, 1.5707963705062866) * 0.5);
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            num4 += 2.0;
        }
    }
    {
        let mut num5: f32 = 0.0;
        while num5 < 4.0 {
            let mut pretty_sparkle_particle3 = Particle::sparkle();
            let mut vector3: Vec2 = (to_vec((((PI / 2.0) * num5) + num2)) * 4.0);
            pretty_sparkle_particle3.color_tint = rgba_f(0.2, 1.0, 0.2, 1.0);
            pretty_sparkle_particle3.local_position = s.position;
            pretty_sparkle_particle3.rotation = to_rot(vector3);
            pretty_sparkle_particle3.scale = (Vec2::new(x, 0.5) * 0.7);
            pretty_sparkle_particle3.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle3.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle3.time_to_live = num;
            pretty_sparkle_particle3.fade_out_end = num;
            pretty_sparkle_particle3.fade_in_end = (num / 2.0);
            pretty_sparkle_particle3.fade_out_start = (num / 2.0);
            pretty_sparkle_particle3.velocity = (vector3 * 0.2);
            pretty_sparkle_particle3.draw_vertical_axis = false;
            if ((num5 % 2.0) == 1.0) {
                pretty_sparkle_particle3.scale *= 1.5;
                pretty_sparkle_particle3.velocity *= 2.0;
            }
            cx.over.push(pretty_sparkle_particle3.clone());
            {
                let mut i: i32 = 0;
                while i < 1 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 107;
                        let a1_2 = Some((rotated(vector3, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 0.8;
                    let mut dust2: usize = {
                        let a2_0 = s.position;
                        let a2_1 = 107;
                        let a2_2 = Some(((-rotated(vector3, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust2).no_gravity = true;
                    cx.d(dust2).scale = 1.4;
                    i += 1;
                }
            }
            num5 += 1.0;
        }
    }
}

pub fn excalibur<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 30.0;
    let mut num2: f32 = 0.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 4.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 2.0) * num3) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.9, 0.85, 0.4, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = (Vec2::new((if ((num3 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.velocity = ((-vector) * 0.2);
            pretty_sparkle_particle.draw_vertical_axis = false;
            if ((num3 % 2.0) == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 1.5;
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 1.0;
        }
    }
    {
        let mut num4: f32 = 0.0;
        while num4 < 4.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec((((PI / 2.0) * num4) + num2)) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f(1.0, 1.0, 0.2, 1.0);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = (Vec2::new((if ((num4 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.velocity = (vector2 * 0.2);
            pretty_sparkle_particle2.draw_vertical_axis = false;
            if ((num4 % 2.0) == 1.0) {
                pretty_sparkle_particle2.scale *= 1.5;
                pretty_sparkle_particle2.velocity *= 1.5;
            }
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 1 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 169;
                        let a1_2 = Some((rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.4;
                    let mut dust2: usize = {
                        let a2_0 = s.position;
                        let a2_1 = 169;
                        let a2_2 = Some(((-rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust2).no_gravity = true;
                    cx.d(dust2).scale = 1.4;
                    i += 1;
                }
            }
            num4 += 1.0;
        }
    }
}

pub fn slap_hand<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound {
        name: "Item175",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn waffle_iron<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound {
        name: "Item178",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn classy_cane<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: i32 = 7;
    let mut scale: f32 = 1.1;
    let mut kind: i32 = 10;
    let mut new_color: Color = Color::TRANSPARENT;
    let mut position_in_world: Vec2 = s.position;
    let mut num2: i32 = 20;
    let mut num3: i32 = 20;
    position_in_world.x -= ((num2 / 2) as f32);
    position_in_world.y -= ((num3 / 2) as f32);
    let mut num4: i32 = cx.range(0, 2);
    {
        let mut i: i32 = 0;
        while i < num4 {
            let mut num5: usize = {
                let a1_0 = Vec2::new((position_in_world.x + (cx.next(num2) as f32)), (position_in_world.y + (cx.next(num3) as f32)));
                let a1_1 = Vec2::ZERO;
                let a1_2 = 1218;
                let a1_3 = 1.0;
                cx.gore(a1_0, a1_1, a1_2, a1_3)
            };
            {
                let r = Vec2::new(((cx.range(-10, 11) as f32) * 0.4), (0.0 - (3.0 + ((cx.next(6) as f32) * 0.3))));
                cx.g(num5).velocity = r;
            }
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < num {
            let mut num6: usize = cx.dust(position_in_world, num2, num3, kind, 0.0, -1.0, 80, new_color, scale);
            if (cx.next(3) != 0) {
                cx.d(num6).no_gravity = true;
            }
            j += 1;
        }
    }
}

pub fn fly_meal<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound {
        name: "Item16",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn vampire_on_fire<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound {
        name: "Item20",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
}

pub fn gas_trap<W: World>(cx: &mut Cx<W>, s: Settings) {
    cx.sounds.push(Sound {
        name: "Item16",
        at: s.position,
        pitch: 0.0,
        volume: 1.0,
    });
    let mut movement_vector: Vec2 = s.movement;
    let mut num: i32 = 12;
    let mut num2: i32 = 10;
    let mut num3: f32 = 5.0;
    let mut num4: f32 = 2.5;
    let mut light_color_tint: Color = rgba_f(0.2, 0.4, 0.15, 1.0);
    let mut position_in_world: Vec2 = s.position;
    let mut num5: f32 = (PI / 20.0);
    let mut num6: f32 = (PI / 15.0);
    {
        let mut i: i32 = 0;
        while i < num {
            let mut spinninpoint: Vec2 = (movement_vector + rotated(Vec2::new((num3 + (cx.float() * 1.0)), 0.0), f64::from((((i as f32) / (num as f32)) * (PI * 2.0)))));
            spinninpoint = cx.rotated_random(spinninpoint, f64::from(num5));
            let mut gas_particle = Particle::gas(cx.next(255));
            gas_particle.acceleration_per_frame = Vec2::ZERO;
            gas_particle.velocity = spinninpoint;
            gas_particle.color_tint = Color::new(255, 255, 255, 255);
            gas_particle.light_color_tint = light_color_tint;
            gas_particle.local_position = (position_in_world + spinninpoint);
            gas_particle.time_to_live = ((50 + cx.next(20)) as f32);
            gas_particle.initial_scale = (1.0 + (cx.float() * 0.35));
            cx.behind.push(gas_particle.clone());
            i += 1;
        }
    }
    {
        let mut j: i32 = 0;
        while j < num2 {
            let mut spinninpoint2: Vec2 = rotated(Vec2::new((num4 + (cx.float() * 1.45)), 0.0), f64::from((((j as f32) / (num2 as f32)) * (PI * 2.0))));
            spinninpoint2 = cx.rotated_random(spinninpoint2, f64::from(num6));
            if ((j % 2) == 0) {
                spinninpoint2 *= 0.5;
            }
            let mut gas_particle2 = Particle::gas(cx.next(255));
            gas_particle2.acceleration_per_frame = Vec2::ZERO;
            gas_particle2.velocity = spinninpoint2;
            gas_particle2.color_tint = Color::new(255, 255, 255, 255);
            gas_particle2.light_color_tint = light_color_tint;
            gas_particle2.local_position = position_in_world;
            gas_particle2.time_to_live = ((80 + cx.next(30)) as f32);
            gas_particle2.initial_scale = (1.0 + (cx.float() * 0.5));
            cx.behind.push(gas_particle2.clone());
            j += 1;
        }
    }
}

pub fn true_excalibur<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 36.0;
    let mut num2: f32 = (PI / 4.0);
    {
        let mut num3: f32 = 0.0;
        while num3 < 2.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut v: Vec2 = (to_vec((((PI / 2.0) * num3) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(1.0, 0.0, 0.3, 1.0);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(v);
            pretty_sparkle_particle.scale = (Vec2::new(5.0, 0.5) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 1.0;
        }
    }
    {
        let mut num4: f32 = 0.0;
        while num4 < 2.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 2.0) * num4) + num2)) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f(1.0, 0.5, 0.8, 1.0);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector);
            pretty_sparkle_particle2.scale = (Vec2::new(3.0, 0.5) * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 1 {
                    if (cx.next(2) != 0) {
                        let mut dust: usize = {
                            let a1_0 = s.position;
                            let a1_1 = 242;
                            let a1_2 = Some((rotated(vector, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                            let a1_3 = 0;
                            let a1_4 = Color::TRANSPARENT;
                            let a1_5 = 1.0;
                            cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                        };
                        cx.d(dust).no_gravity = true;
                        cx.d(dust).scale = 1.4;
                        let mut dust2: usize = {
                            let a2_0 = s.position;
                            let a2_1 = 242;
                            let a2_2 = Some(((-rotated(vector, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                            let a2_3 = 0;
                            let a2_4 = Color::TRANSPARENT;
                            let a2_5 = 1.0;
                            cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                        };
                        cx.d(dust2).no_gravity = true;
                        cx.d(dust2).scale = 1.4;
                    }
                    i += 1;
                }
            }
            num4 += 1.0;
        }
    }
    num = 30.0;
    num2 = 0.0;
    {
        let mut num5: f32 = 0.0;
        while num5 < 4.0 {
            let mut pretty_sparkle_particle3 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec((((PI / 2.0) * num5) + num2)) * 4.0);
            pretty_sparkle_particle3.color_tint = rgba_f(0.9, 0.85, 0.4, 0.5);
            pretty_sparkle_particle3.local_position = s.position;
            pretty_sparkle_particle3.rotation = to_rot(vector2);
            pretty_sparkle_particle3.scale = (Vec2::new((if ((num5 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 1.1);
            pretty_sparkle_particle3.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle3.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle3.time_to_live = num;
            pretty_sparkle_particle3.fade_out_end = num;
            pretty_sparkle_particle3.fade_in_end = (num / 2.0);
            pretty_sparkle_particle3.fade_out_start = (num / 2.0);
            pretty_sparkle_particle3.additive_amount = 0.35;
            pretty_sparkle_particle3.velocity = ((-vector2) * 0.2);
            pretty_sparkle_particle3.draw_vertical_axis = false;
            if ((num5 % 2.0) == 1.0) {
                pretty_sparkle_particle3.scale *= 1.5;
                pretty_sparkle_particle3.velocity *= 1.5;
            }
            cx.over.push(pretty_sparkle_particle3.clone());
            num5 += 1.0;
        }
    }
    {
        let mut num6: f32 = 0.0;
        while num6 < 4.0 {
            let mut pretty_sparkle_particle4 = Particle::sparkle();
            let mut vector3: Vec2 = (to_vec((((PI / 2.0) * num6) + num2)) * 4.0);
            pretty_sparkle_particle4.color_tint = rgba_f(1.0, 1.0, 0.2, 1.0);
            pretty_sparkle_particle4.local_position = s.position;
            pretty_sparkle_particle4.rotation = to_rot(vector3);
            pretty_sparkle_particle4.scale = (Vec2::new((if ((num6 % 2.0) == 0.0) { 2.0 } else { 4.0 }), 0.5) * 0.7);
            pretty_sparkle_particle4.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle4.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle4.time_to_live = num;
            pretty_sparkle_particle4.fade_out_end = num;
            pretty_sparkle_particle4.fade_in_end = (num / 2.0);
            pretty_sparkle_particle4.fade_out_start = (num / 2.0);
            pretty_sparkle_particle4.velocity = (vector3 * 0.2);
            pretty_sparkle_particle4.draw_vertical_axis = false;
            if ((num6 % 2.0) == 1.0) {
                pretty_sparkle_particle4.scale *= 1.5;
                pretty_sparkle_particle4.velocity *= 1.5;
            }
            cx.over.push(pretty_sparkle_particle4.clone());
            {
                let mut j: i32 = 0;
                while j < 1 {
                    if (cx.next(2) != 0) {
                        let mut dust3: usize = {
                            let a3_0 = s.position;
                            let a3_1 = 169;
                            let a3_2 = Some((rotated(vector3, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                            let a3_3 = 0;
                            let a3_4 = Color::TRANSPARENT;
                            let a3_5 = 1.0;
                            cx.dust_perfect(a3_0, a3_1, a3_2, a3_3, a3_4, a3_5)
                        };
                        cx.d(dust3).no_gravity = true;
                        cx.d(dust3).scale = 1.4;
                        let mut dust4: usize = {
                            let a4_0 = s.position;
                            let a4_1 = 169;
                            let a4_2 = Some(((-rotated(vector3, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                            let a4_3 = 0;
                            let a4_4 = Color::TRANSPARENT;
                            let a4_5 = 1.0;
                            cx.dust_perfect(a4_0, a4_1, a4_2, a4_3, a4_4, a4_5)
                        };
                        cx.d(dust4).no_gravity = true;
                        cx.d(dust4).scale = 1.4;
                    }
                    j += 1;
                }
            }
            num6 += 1.0;
        }
    }
}

pub fn leaf_crystal_passive<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 90.0;
    let mut num2: f32 = ((PI * 2.0) * cx.float());
    let mut num3: f32 = 3.0;
    {
        let mut num4: f32 = 0.0;
        while num4 < num3 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut v: Vec2 = (to_vec(((((PI * 2.0) / num3) * num4) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.3, 0.6, 0.3, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(v);
            pretty_sparkle_particle.scale = (Vec2::new(4.0, 1.0) * 0.4);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = 10.0;
            pretty_sparkle_particle.fade_out_start = 10.0;
            pretty_sparkle_particle.additive_amount = 0.5;
            pretty_sparkle_particle.velocity = Vec2::ZERO;
            pretty_sparkle_particle.draw_vertical_axis = false;
            cx.over.push(pretty_sparkle_particle.clone());
            num4 += 1.0;
        }
    }
}

pub fn leaf_crystal_shot<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: i32 = 30;
    let mut pretty_sparkle_particle = Particle::sparkle();
    let mut movement_vector: Vec2 = s.movement;
    let mut value: Color = hsl(((s.info as f32) / 255.0), 1.0, 0.5, 255);
    value = lerp_c(value, Color::new(255, 215, 0, 255), (((i32::from(value.r) as f32) / 255.0) * 0.5));
    pretty_sparkle_particle.color_tint = value;
    pretty_sparkle_particle.local_position = s.position;
    pretty_sparkle_particle.rotation = to_rot(movement_vector);
    pretty_sparkle_particle.scale = (Vec2::new(4.0, 1.0) * 1.0);
    pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
    pretty_sparkle_particle.fade_out_normalized_time = 1.0;
    pretty_sparkle_particle.time_to_live = (num as f32);
    pretty_sparkle_particle.fade_out_end = (num as f32);
    pretty_sparkle_particle.fade_in_end = ((num / 2) as f32);
    pretty_sparkle_particle.fade_out_start = ((num / 2) as f32);
    pretty_sparkle_particle.additive_amount = 0.5;
    pretty_sparkle_particle.velocity = s.movement;
    pretty_sparkle_particle.local_position -= (pretty_sparkle_particle.velocity * 4.0);
    pretty_sparkle_particle.draw_vertical_axis = false;
    cx.light(s.position, [(0.05 * 1.5), (0.2 * 1.5), (0.1 * 1.5)]);
    cx.over.push(pretty_sparkle_particle.clone());
}

pub fn true_nights_edge<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 30.0;
    let mut num2: f32 = 0.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 3.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num3)) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.3, 0.6, 0.3, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = (Vec2::new(4.0, 1.0) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.local_position -= ((vector * num) * 0.25);
            pretty_sparkle_particle.velocity = vector;
            pretty_sparkle_particle.draw_vertical_axis = false;
            if (num3 == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 1.5;
                pretty_sparkle_particle.local_position -= (pretty_sparkle_particle.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 2.0;
        }
    }
    {
        let mut num4: f32 = 0.0;
        while num4 < 3.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num4)) + num2)) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f(0.6, 1.0, 0.2, 1.0);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = (Vec2::new(4.0, 1.0) * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.local_position -= ((vector2 * num) * 0.25);
            pretty_sparkle_particle2.velocity = vector2;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            if (num4 == 1.0) {
                pretty_sparkle_particle2.scale *= 1.5;
                pretty_sparkle_particle2.velocity *= 1.5;
                pretty_sparkle_particle2.local_position -= (pretty_sparkle_particle2.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle2.clone());
            {
                let mut i: i32 = 0;
                while i < 2 {
                    let mut dust: usize = {
                        let a1_0 = s.position;
                        let a1_1 = 75;
                        let a1_2 = Some((rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025))) * cx.float()));
                        let a1_3 = 0;
                        let a1_4 = Color::TRANSPARENT;
                        let a1_5 = 1.0;
                        cx.dust_perfect(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5)
                    };
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).scale = 1.4;
                    let mut dust2: usize = {
                        let a2_0 = s.position;
                        let a2_1 = 75;
                        let a2_2 = Some(((-rotated(vector2, f64::from(((cx.dir() * (PI * 2.0)) * 0.025)))) * cx.float()));
                        let a2_3 = 0;
                        let a2_4 = Color::TRANSPARENT;
                        let a2_5 = 1.0;
                        cx.dust_perfect(a2_0, a2_1, a2_2, a2_3, a2_4, a2_5)
                    };
                    cx.d(dust2).no_gravity = true;
                    cx.d(dust2).scale = 1.4;
                    i += 1;
                }
            }
            num4 += 2.0;
        }
    }
}

pub fn nights_edge<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 30.0;
    let mut num2: f32 = 0.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 3.0 {
            let mut pretty_sparkle_particle = Particle::sparkle();
            let mut vector: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num3)) + num2)) * 4.0);
            pretty_sparkle_particle.color_tint = rgba_f(0.25, 0.1, 0.5, 0.5);
            pretty_sparkle_particle.local_position = s.position;
            pretty_sparkle_particle.rotation = to_rot(vector);
            pretty_sparkle_particle.scale = (Vec2::new(2.0, 1.0) * 1.1);
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = num;
            pretty_sparkle_particle.fade_out_end = num;
            pretty_sparkle_particle.fade_in_end = (num / 2.0);
            pretty_sparkle_particle.fade_out_start = (num / 2.0);
            pretty_sparkle_particle.additive_amount = 0.35;
            pretty_sparkle_particle.local_position -= ((vector * num) * 0.25);
            pretty_sparkle_particle.velocity = vector;
            pretty_sparkle_particle.draw_vertical_axis = false;
            if (num3 == 1.0) {
                pretty_sparkle_particle.scale *= 1.5;
                pretty_sparkle_particle.velocity *= 1.5;
                pretty_sparkle_particle.local_position -= (pretty_sparkle_particle.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += 1.0;
        }
    }
    {
        let mut num4: f32 = 0.0;
        while num4 < 3.0 {
            let mut pretty_sparkle_particle2 = Particle::sparkle();
            let mut vector2: Vec2 = (to_vec((((PI / 4.0) + ((PI / 4.0) * num4)) + num2)) * 4.0);
            pretty_sparkle_particle2.color_tint = rgba_f(0.5, 0.25, 1.0, 1.0);
            pretty_sparkle_particle2.local_position = s.position;
            pretty_sparkle_particle2.rotation = to_rot(vector2);
            pretty_sparkle_particle2.scale = (Vec2::new(2.0, 1.0) * 0.7);
            pretty_sparkle_particle2.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle2.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle2.time_to_live = num;
            pretty_sparkle_particle2.fade_out_end = num;
            pretty_sparkle_particle2.fade_in_end = (num / 2.0);
            pretty_sparkle_particle2.fade_out_start = (num / 2.0);
            pretty_sparkle_particle2.local_position -= ((vector2 * num) * 0.25);
            pretty_sparkle_particle2.velocity = vector2;
            pretty_sparkle_particle2.draw_vertical_axis = false;
            if (num4 == 1.0) {
                pretty_sparkle_particle2.scale *= 1.5;
                pretty_sparkle_particle2.velocity *= 1.5;
                pretty_sparkle_particle2.local_position -= (pretty_sparkle_particle2.velocity * 4.0);
            }
            cx.over.push(pretty_sparkle_particle2.clone());
            num4 += 1.0;
        }
    }
}

pub fn silver_bullet_sparkle<W: World>(cx: &mut Cx<W>, s: Settings) {
    let _ = (cx.float() * (PI * 2.0));
    let mut movement_vector: Vec2 = s.movement;
    let mut vector: Vec2 = splat(((cx.float() * 0.2) + 0.4));
    let _ = cx.float();
    let mut rotation: f32 = (PI / 2.0);
    let mut vector2: Vec2 = (cx.circular(4.0, 4.0) * vector);
    let mut pretty_sparkle_particle = Particle::sparkle();
    pretty_sparkle_particle.acceleration_per_frame = (((-movement_vector) * 1.0) / 30.0);
    pretty_sparkle_particle.velocity = movement_vector;
    pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 255);
    pretty_sparkle_particle.local_position = (s.position + vector2);
    pretty_sparkle_particle.rotation = rotation;
    pretty_sparkle_particle.scale = vector;
    pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
    pretty_sparkle_particle.fade_out_normalized_time = 0.95;
    pretty_sparkle_particle.fade_in_end = 10.0;
    pretty_sparkle_particle.fade_out_start = 20.0;
    pretty_sparkle_particle.fade_out_end = 30.0;
    pretty_sparkle_particle.time_to_live = 30.0;
    cx.over.push(pretty_sparkle_particle.clone());
}

pub fn paladins_hammer<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 1.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = (0.6 + (cx.float() * 0.35));
            let mut vector: Vec2 = (s.movement * num4);
            let mut vector2: Vec2 = splat(((cx.float() * 0.4) + 0.2));
            let mut f: f32 = (num + (cx.float() * (PI * 2.0)));
            let mut rotation: f32 = (PI / 2.0);
            let _ = mul_f32(0.1, vector2);
            let mut vector3: Vec2 = (cx.circular(12.0, 12.0) * vector2);
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.acceleration_per_frame = (((-vector) * 1.0) / 30.0);
            pretty_sparkle_particle.velocity = (vector + ((to_vec(f) * 2.0) * num4));
            pretty_sparkle_particle.color_tint = rgba_f(1.0, 0.8, 0.4, 0.0);
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector2;
            pretty_sparkle_particle.fade_in_normalized_time = 5e-06;
            pretty_sparkle_particle.fade_out_normalized_time = 0.95;
            pretty_sparkle_particle.time_to_live = 40.0;
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.acceleration_per_frame = (((-vector) * 1.0) / 30.0);
            pretty_sparkle_particle.velocity = ((vector * 0.8) + (to_vec(f) * 2.0));
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector2 * 0.6);
            pretty_sparkle_particle.fade_in_normalized_time = 0.1;
            pretty_sparkle_particle.fade_out_normalized_time = 0.9;
            pretty_sparkle_particle.time_to_live = 60.0;
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut num5: usize = cx.dust(s.position, 0, 0, 267, 0.0, 0.0, 0, rgba_f(1.0, 0.7, 0.3, 0.0), 1.0);
            {
                let r = cx.circular(2.0, 2.0);
                cx.d(num5).velocity = r;
            }
            {
                let r = ((s.movement * (0.5 + (0.5 * cx.float()))) * 1.4);
                cx.d(num5).velocity += r;
            }
            cx.d(num5).no_gravity = true;
            cx.d(num5).scale = 0.1;
            {
                let r = cx.circular(16.0, 16.0);
                cx.d(num5).position += r;
            }
            cx.d(num5).velocity = s.movement;
            if (num5 != 6000) {
                let mut dust: usize = cx.clone_dust(num5);
                cx.d(dust).scale /= 2.0;
                cx.d(dust).fade_in *= 0.75;
                cx.d(dust).color = Color::new(255, 255, 255, 255);
            }
            i += 1;
        }
    }
}

pub fn princess_weapon<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 1.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut vector: Vec2 = (s.movement * (0.6 + (cx.float() * 0.35)));
            let mut vector2: Vec2 = splat(((cx.float() * 0.4) + 0.2));
            let mut f: f32 = (num + (cx.float() * (PI * 2.0)));
            let mut rotation: f32 = (PI / 2.0);
            let mut vector3: Vec2 = mul_f32(0.1, vector2);
            let mut num4: f32 = 60.0;
            let mut vector4: Vec2 = (cx.circular(8.0, 8.0) * vector2);
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num4))) - ((vector * 1.0) / 30.0));
            pretty_sparkle_particle.acceleration_per_frame = (((-vector) * 1.0) / 60.0);
            pretty_sparkle_particle.velocity = (vector * 0.66);
            pretty_sparkle_particle.color_tint = hsl(((0.92 + (cx.float() * 0.02)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            pretty_sparkle_particle.color_tint.a = 0;
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector2;
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num4))) - ((vector * 1.0) / 15.0));
            pretty_sparkle_particle.acceleration_per_frame = (((-vector) * 1.0) / 60.0);
            pretty_sparkle_particle.velocity = (vector * 0.66);
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector2 * 0.6);
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut new_color: Color = hsl(((0.92 + (cx.float() * 0.02)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            let mut num5: usize = cx.dust(s.position, 0, 0, 267, 0.0, 0.0, 0, new_color, 1.0);
            {
                let r = cx.circular(2.0, 2.0);
                cx.d(num5).velocity = r;
            }
            {
                let r = ((s.movement * (0.5 + (0.5 * cx.float()))) * 1.4);
                cx.d(num5).velocity += r;
            }
            cx.d(num5).no_gravity = true;
            cx.d(num5).scale = 0.1;
            {
                let r = cx.circular(16.0, 16.0);
                cx.d(num5).position += r;
            }
            cx.d(num5).velocity = s.movement;
            if (num5 != 6000) {
                let mut dust: usize = cx.clone_dust(num5);
                cx.d(dust).scale /= 2.0;
                cx.d(dust).fade_in *= 0.75;
                cx.d(dust).color = Color::new(255, 255, 255, 255);
            }
            i += 1;
        }
    }
}

pub fn stardust_punch<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 1.0;
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut vector: Vec2 = (s.movement * (0.3 + (cx.float() * 0.35)));
            let mut vector2: Vec2 = splat(((cx.float() * 0.4) + 0.4));
            let mut f: f32 = (num + (cx.float() * (PI * 2.0)));
            let mut rotation: f32 = (PI / 2.0);
            let mut vector3: Vec2 = mul_f32(0.1, vector2);
            let mut num4: f32 = 60.0;
            let mut vector4: Vec2 = (cx.circular(8.0, 8.0) * vector2);
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num4))) - ((vector * 1.0) / 60.0));
            pretty_sparkle_particle.color_tint = hsl(((0.6 + (cx.float() * 0.05)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            pretty_sparkle_particle.color_tint.a = 0;
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector2;
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num4))) - ((vector * 1.0) / 30.0));
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector2 * 0.6);
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 2 {
            let mut new_color: Color = hsl(((0.59 + (cx.float() * 0.05)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            let mut num5: usize = cx.dust(s.position, 0, 0, 267, 0.0, 0.0, 0, new_color, 1.0);
            {
                let r = cx.circular(2.0, 2.0);
                cx.d(num5).velocity = r;
            }
            {
                let r = ((s.movement * (0.5 + (0.5 * cx.float()))) * 1.4);
                cx.d(num5).velocity += r;
            }
            cx.d(num5).no_gravity = true;
            {
                let r = (0.6 + (cx.float() * 2.0));
                cx.d(num5).scale = r;
            }
            {
                let r = cx.circular(16.0, 16.0);
                cx.d(num5).position += r;
            }
            if (num5 != 6000) {
                let mut dust: usize = cx.clone_dust(num5);
                cx.d(dust).scale /= 2.0;
                cx.d(dust).fade_in *= 0.75;
                cx.d(dust).color = Color::new(255, 255, 255, 255);
            }
            i += 1;
        }
    }
}

pub fn rainbow_rod_hit<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 6.0;
    let mut num3: f32 = cx.float();
    {
        let mut num4: f32 = 0.0;
        while num4 < 1.0 {
            let mut vector: Vec2 = ((s.movement * cx.dir()) * 0.15);
            let mut vector2: Vec2 = splat(((cx.float() * 0.4) + 0.4));
            let mut f: f32 = (num + (cx.float() * (PI * 2.0)));
            let mut rotation: f32 = (PI / 2.0);
            let mut vector3: Vec2 = mul_f32(1.5, vector2);
            let mut num5: f32 = 60.0;
            let mut vector4: Vec2 = (cx.circular(8.0, 8.0) * vector2);
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num5))) - ((vector * 1.0) / 60.0));
            pretty_sparkle_particle.color_tint = hsl(((num3 + (cx.float() * 0.33)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            pretty_sparkle_particle.color_tint.a = 0;
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = vector2;
            cx.over.push(pretty_sparkle_particle.clone());
            pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = ((to_vec(f) * vector3) + vector);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(f) * (-(vector3 / num5))) - ((vector * 1.0) / 60.0));
            pretty_sparkle_particle.color_tint = Color::new(255, 255, 255, 0);
            pretty_sparkle_particle.local_position = (s.position + vector4);
            pretty_sparkle_particle.rotation = rotation;
            pretty_sparkle_particle.scale = (vector2 * 0.6);
            cx.over.push(pretty_sparkle_particle.clone());
            num4 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 12 {
            let mut new_color: Color = hsl(((num3 + (cx.float() * 0.12)) % 1.0), 1.0, (0.4 + (cx.float() * 0.25)), 255);
            let mut num6: usize = cx.dust(s.position, 0, 0, 267, 0.0, 0.0, 0, new_color, 1.0);
            {
                let r = cx.circular(1.0, 1.0);
                cx.d(num6).velocity = r;
            }
            {
                let r = ((s.movement * cx.dir()) * 0.5);
                cx.d(num6).velocity += r;
            }
            cx.d(num6).no_gravity = true;
            {
                let r = (0.6 + (cx.float() * 0.9));
                cx.d(num6).scale = r;
            }
            {
                let r = (0.7 + (cx.float() * 0.8));
                cx.d(num6).fade_in = r;
            }
            if (num6 != 6000) {
                let mut dust: usize = cx.clone_dust(num6);
                cx.d(dust).scale /= 2.0;
                cx.d(dust).fade_in *= 0.75;
                cx.d(dust).color = Color::new(255, 255, 255, 255);
            }
            i += 1;
        }
    }
}

pub fn black_lightning_small<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = (cx.range(1, 3) as f32);
    let mut num3: f32 = 0.7;
    let mut num4: i32 = 916;
    let mut value: Color = Color::new(255, 255, 255, 255);
    let mut indigo: Color = Color::new(75, 0, 130, 255);
    indigo.a = 0;
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut f: f32 = ((((PI * 2.0) * num5) + num) + (cx.dir() * 0.25));
            let mut num6: f32 = ((cx.float() * 4.0) + 0.1);
            let mut vector: Vec2 = (cx.circular(12.0, 12.0) * num3);
            let _ = lerp_c(lerp_c(Color::new(0, 0, 0, 255), indigo, (cx.float() * 0.5)), value, (cx.float() * 0.6));
            let mut color_tint: Color = Color::new(0, 0, 0, 255);
            let mut num7: i32 = cx.next(4);
            if (num7 == 1) {
                color_tint = lerp_c(Color::new(106, 90, 205, 127), Color::new(0, 0, 0, 255), (0.1 + (0.7 * cx.float())));
            }
            if (num7 == 2) {
                color_tint = lerp_c(Color::new(106, 90, 205, 60), Color::new(0, 0, 0, 255), (0.1 + (0.8 * cx.float())));
            }
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num4), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num4), 2, 24.0);
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = ((((to_vec(f) * num6) * Vec2::new(1.0, 0.5)) * 0.2) + s.movement);
            randomized_frame_particle.color_tint = color_tint;
            randomized_frame_particle.local_position = (s.position + vector);
            randomized_frame_particle.rotation = to_rot(randomized_frame_particle.velocity);
            randomized_frame_particle.scale = (Vec2::ONE * 0.5);
            randomized_frame_particle.fade_in_normalized_time = 0.01;
            randomized_frame_particle.fade_out_normalized_time = 0.5;
            randomized_frame_particle.scale_velocity = splat(0.025);
            cx.over.push(randomized_frame_particle.clone());
            num5 += (1.0 / num2);
        }
    }
}

pub fn black_lightning_hit<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 7.0;
    let mut num3: f32 = 0.7;
    let mut num4: i32 = 916;
    let mut value: Color = Color::new(255, 255, 255, 255);
    let mut indigo: Color = Color::new(75, 0, 130, 255);
    indigo.a = 0;
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut num6: f32 = ((((PI * 2.0) * num5) + num) + (cx.dir() * 0.25));
            let mut num7: f32 = ((cx.float() * 4.0) + 0.1);
            let mut vector: Vec2 = (cx.circular(12.0, 12.0) * num3);
            let _ = lerp_c(lerp_c(Color::new(0, 0, 0, 255), indigo, (cx.float() * 0.5)), value, (cx.float() * 0.6));
            let mut color_tint: Color = Color::new(0, 0, 0, 255);
            let mut num8: i32 = cx.next(4);
            if (num8 == 1) {
                color_tint = lerp_c(Color::new(106, 90, 205, 127), Color::new(0, 0, 0, 255), (0.1 + (0.7 * cx.float())));
            }
            if (num8 == 2) {
                color_tint = lerp_c(Color::new(106, 90, 205, 60), Color::new(0, 0, 0, 255), (0.1 + (0.8 * cx.float())));
            }
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num4), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num4), 2, 24.0);
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = ((to_vec(num6) * num7) * Vec2::new(1.0, 0.5));
            randomized_frame_particle.color_tint = color_tint;
            randomized_frame_particle.local_position = (s.position + vector);
            randomized_frame_particle.rotation = num6;
            randomized_frame_particle.scale = Vec2::ONE;
            randomized_frame_particle.fade_in_normalized_time = 0.01;
            randomized_frame_particle.fade_out_normalized_time = 0.5;
            randomized_frame_particle.scale_velocity = splat(0.05);
            cx.over.push(randomized_frame_particle.clone());
            num5 += (1.0 / num2);
        }
    }
}

pub fn lightning_small<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = (cx.range(1, 3) as f32);
    let _ = cx.range(1, 3);
    let mut num3: f32 = 0.7;
    let mut num4: i32 = 916;
    let mut color: Color = Color::new(133, 255, 255, 0);
    let mut value: Color = Color::new(15, 100, 155, 0);
    if (s.info != 0) {
        color = unpack(s.info);
        color.a = 0;
        value = (color * 0.75);
    }
    cx.light(s.position, [(0.4 * 0.7), (0.8 * 0.7), (1.0 * 0.7)]);
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut f: f32 = ((((PI * 2.0) * num5) + num) + (cx.dir() * 0.25));
            let mut num6: f32 = ((cx.float() * 4.0) + 0.1);
            let mut vector: Vec2 = (cx.circular(6.0, 6.0) * num3);
            let mut color2: Color = lerp_c(color, value, cx.float());
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num4), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num4), 2, 10.0);
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = ((((to_vec(f) * num6) * Vec2::new(1.0, 0.5)) * 0.2) + s.movement);
            randomized_frame_particle.color_tint = color2;
            randomized_frame_particle.local_position = (s.position + vector);
            randomized_frame_particle.rotation = to_rot(randomized_frame_particle.velocity);
            randomized_frame_particle.scale = (Vec2::ONE * 1.0);
            randomized_frame_particle.fade_in_normalized_time = 0.01;
            randomized_frame_particle.fade_out_normalized_time = 0.5;
            randomized_frame_particle.scale_velocity = splat(0.025);
            cx.over.push(randomized_frame_particle.clone());
            if (cx.next(2) == 0) {
                let mut kind: i32 = 226;
                if (s.info != 0) {
                    kind = 331;
                }
                let mut dust: usize = cx.dust_perfect(randomized_frame_particle.local_position, kind, Some(randomized_frame_particle.velocity), 0, Color::TRANSPARENT, 1.0);
                cx.d(dust).scale = 0.8;
                cx.d(dust).no_gravity = true;
                {
                    let r = cx.circular(4.0, 4.0);
                    cx.d(dust).velocity = r;
                }
                cx.d(dust).scale *= 1.25;
                cx.d(dust).no_light = true;
                if (s.info != 0) {
                    cx.d(dust).color = color2;
                }
            }
            num5 += (1.0 / num2);
        }
    }
}

pub fn stellar_tune<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 5.0;
    let mut vector: Vec2 = splat(0.7);
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = ((((PI * 2.0) * num3) + num) + (cx.dir() * 0.25));
            let mut vector2: Vec2 = mul_f32(1.5, vector);
            let mut num5: f32 = 60.0;
            let mut vector3: Vec2 = (cx.circular(12.0, 12.0) * vector);
            let mut color_tint: Color = lerp_c(Color::new(255, 215, 0, 255), Color::new(255, 105, 180, 255), cx.float());
            if (cx.next(2) == 0) {
                color_tint = lerp_c(Color::new(238, 130, 238, 255), Color::new(255, 105, 180, 255), cx.float());
            }
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = (to_vec(num4) * vector2);
            pretty_sparkle_particle.acceleration_per_frame = (to_vec(num4) * (-(vector2 / num5)));
            pretty_sparkle_particle.color_tint = color_tint;
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = num4;
            pretty_sparkle_particle.scale = (vector * ((cx.float() * 0.8) + 0.2));
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    num2 = 1.0;
}

pub fn format_c<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = ((to_rot(s.movement) + (PI / 2.0)) + (0.9424779 * cx.dir()));
    let mut num2: f32 = 1.0;
    let mut vector: Vec2 = splat(0.7);
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = ((((PI * 2.0) * num3) + num) + (cx.dir() * 0.1));
            let mut vector2: Vec2 = (mul_f32(3.0, vector) * cx.dir());
            let mut num5: f32 = 15.0;
            let mut gold: Color = Color::new(255, 215, 0, 255);
            gold.a = 127;
            let mut vector3: Vec2 = (cx.circular(8.0, 8.0) * vector);
            let mut fading_particle = Particle::fading();
            {
                let (tex, frame, velocity, position) = (Tex::Extra(98), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading(num5, true);
            fading_particle.velocity = (to_vec(num4) * vector2);
            fading_particle.acceleration_per_frame = (to_vec(num4) * (-(vector2 / num5)));
            fading_particle.color_tint = gold;
            fading_particle.local_position = ((s.position + ((((to_vec(num4) * (-vector2)) * vector) * num5) * 0.2)) + vector3);
            fading_particle.rotation = (num4 + (PI / 2.0));
            fading_particle.fade_in_normalized_time = 0.3;
            fading_particle.fade_out_normalized_time = 0.4;
            fading_particle.scale = ((Vec2::new(0.5, 1.2) * 0.8) * vector);
            cx.over.push(fading_particle.clone());
            fading_particle = Particle::fading();
            {
                let (tex, frame, velocity, position) = (Tex::Extra(98), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading(num5, true);
            fading_particle.velocity = (to_vec(num4) * vector2);
            fading_particle.acceleration_per_frame = (to_vec(num4) * (-(vector2 / num5)));
            fading_particle.color_tint = Color::new(255, 255, 255, 0);
            fading_particle.local_position = ((s.position + ((((to_vec(num4) * (-vector2)) * vector) * num5) * 0.2)) + vector3);
            fading_particle.rotation = (num4 + (PI / 2.0));
            fading_particle.fade_in_normalized_time = 0.3;
            fading_particle.fade_out_normalized_time = 0.4;
            fading_particle.scale = ((Vec2::new(0.5, 1.2) * 0.48) * vector);
            cx.over.push(fading_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    {
        let mut i: i32 = 0;
        while i < 12 {
            let mut num6: usize = {
                let a1_0 = s.position;
                let a1_1 = 1;
                let a1_2 = 1;
                let a1_3 = 213;
                let a1_4 = (cx.range(-2, 3) as f32);
                let a1_5 = (cx.range(-2, 3) as f32);
                let a1_6 = 0;
                let a1_7 = Color::TRANSPARENT;
                let a1_8 = 1.0;
                cx.dust(a1_0, a1_1, a1_2, a1_3, a1_4, a1_5, a1_6, a1_7, a1_8)
            };
            cx.d(num6).no_gravity = true;
            {
                let r = ((cx.d(num6).scale + 1.0) + (0.01 * (cx.range(0, 51) as f32)));
                cx.d(num6).fade_in = r;
            }
            cx.d(num6).no_gravity = true;
            {
                let r = ((cx.range(15, 51) as f32) * 0.01);
                cx.d(num6).velocity *= r;
            }
            {
                let r = ((cx.range(25, 101) as f32) * 0.01);
                cx.d(num6).velocity.x *= r;
            }
            {
                let r = ((cx.range(15, 31) as f32) * 0.1);
                cx.d(num6).velocity.y -= r;
            }
            cx.d(num6).position.y -= 4.0;
            {
                let r = rotated(cx.d(num6).velocity, f64::from((num + (if (cx.d(num6).velocity.x > 0.0) { (PI / 2.0) } else { ((-PI) / 2.0) }))));
                cx.d(num6).velocity = r;
            }
            {
                let r = (cx.d(num6).velocity * 5.0);
                cx.d(num6).position -= r;
            }
            if (cx.next(3) != 0) {
                cx.d(num6).no_gravity = false;
            } else {
                cx.d(num6).scale *= 0.6;
            }
            i += 1;
        }
    }
    num2 = 1.0;
}

pub fn cattiva_hit<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 6.0;
    let mut vector: Vec2 = splat(0.7);
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = ((((PI * 2.0) * num3) + num) + (cx.dir() * 0.25));
            let mut vector2: Vec2 = mul_f32(4.5, vector);
            let mut num5: f32 = 16.0;
            let mut vector3: Vec2 = (cx.circular(6.0, 6.0) * vector);
            let mut color_tint: Color = lerp_c(Color::new(255, 215, 0, 255), Color::new(255, 165, 0, 255), cx.float());
            if (cx.next(2) == 0) {
                color_tint = lerp_c(Color::new(255, 255, 255, 255), Color::new(255, 165, 0, 255), cx.float());
            }
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = (to_vec(num4) * vector2);
            pretty_sparkle_particle.acceleration_per_frame = ((to_vec(num4) * (-(vector2 / num5))) * 0.5);
            pretty_sparkle_particle.color_tint = color_tint;
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = num4;
            pretty_sparkle_particle.scale = (vector * ((cx.float() * 0.7) + 0.1));
            pretty_sparkle_particle.draw_vertical_axis = false;
            pretty_sparkle_particle.fade_in_end = 0.1;
            pretty_sparkle_particle.fade_out_normalized_time = 0.5;
            pretty_sparkle_particle.time_to_live = num5;
            pretty_sparkle_particle.scale.x *= 4.0;
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    num2 = 1.0;
}

pub fn chlorophyte<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut randomized_frame_particle = Particle::randomized();
    {
        let (tex, frame, velocity, position) = (Tex::Projectile(228), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
        randomized_frame_particle.set_basic(tex, frame, velocity, position);
    }
    {
        let (frames, each, live) = (proj_frames(228), 6, 100.0);
        randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
    }
    randomized_frame_particle.velocity = s.movement;
    let mut vector: Vec2 = ((-randomized_frame_particle.velocity) / 100.0);
    randomized_frame_particle.acceleration_per_frame = (vector + Vec2::new(0.0, -0.01));
    randomized_frame_particle.color_tint = (Color::new(255, 255, 255, 255) * 0.75);
    randomized_frame_particle.local_position = s.position;
    randomized_frame_particle.rotation = 0.0;
    randomized_frame_particle.fade_in_normalized_time = 0.3;
    randomized_frame_particle.fade_out_normalized_time = 0.4;
    randomized_frame_particle.scale = Vec2::new(1.1, 1.1);
    cx.over.push(randomized_frame_particle.clone());
}

pub fn keybrand<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = (cx.float() * (PI * 2.0));
    let mut num2: f32 = 3.0;
    let mut vector: Vec2 = splat(0.7);
    {
        let mut num3: f32 = 0.0;
        while num3 < 1.0 {
            let mut num4: f32 = ((((PI * 2.0) * num3) + num) + (cx.dir() * 0.1));
            let mut vector2: Vec2 = mul_f32(1.5, vector);
            let mut num5: f32 = 60.0;
            let mut vector3: Vec2 = (cx.circular(4.0, 4.0) * vector);
            let mut pretty_sparkle_particle = Particle::sparkle();
            pretty_sparkle_particle.velocity = (to_vec(num4) * vector2);
            pretty_sparkle_particle.acceleration_per_frame = (to_vec(num4) * (-(vector2 / num5)));
            pretty_sparkle_particle.color_tint = lerp_c(Color::new(255, 215, 0, 255), Color::new(255, 69, 0, 255), cx.float());
            pretty_sparkle_particle.local_position = (s.position + vector3);
            pretty_sparkle_particle.rotation = num4;
            pretty_sparkle_particle.scale = (vector * 0.8);
            cx.over.push(pretty_sparkle_particle.clone());
            num3 += (1.0 / num2);
        }
    }
    num += (((1.0 / num2) / 2.0) * (PI * 2.0));
    num = (cx.float() * (PI * 2.0));
    {
        let mut num6: f32 = 0.0;
        while num6 < 1.0 {
            let mut num7: f32 = ((((PI * 2.0) * num6) + num) + (cx.dir() * 0.1));
            let mut vector4: Vec2 = mul_f32(1.0, vector);
            let mut num8: f32 = 30.0;
            let mut value: Color = lerp_c(Color::new(255, 215, 0, 255), Color::new(255, 69, 0, 255), cx.float());
            value = lerp_c(Color::new(255, 255, 255, 255), value, 0.5);
            value.a = 0;
            let mut vector5: Vec2 = (cx.circular(4.0, 4.0) * vector);
            let mut fading_particle = Particle::fading();
            {
                let (tex, frame, velocity, position) = (Tex::Extra(98), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading(num8, true);
            fading_particle.velocity = (to_vec(num7) * vector4);
            fading_particle.acceleration_per_frame = (to_vec(num7) * (-(vector4 / num8)));
            fading_particle.color_tint = value;
            fading_particle.local_position = ((s.position + ((((to_vec(num7) * vector4) * vector) * num8) * 0.2)) + vector5);
            fading_particle.rotation = (num7 + (PI / 2.0));
            fading_particle.fade_in_normalized_time = 0.3;
            fading_particle.fade_out_normalized_time = 0.4;
            fading_particle.scale = ((Vec2::new(0.5, 1.2) * 0.8) * vector);
            cx.over.push(fading_particle.clone());
            num6 += (1.0 / num2);
        }
    }
    num2 = 1.0;
    num = (cx.float() * (PI * 2.0));
    {
        let mut num9: f32 = 0.0;
        while num9 < 1.0 {
            let mut num10: f32 = (((PI * 2.0) * num9) + num);
            let mut time_to_live: f32 = 30.0;
            let mut color_tint: Color = lerp_c(Color::new(100, 149, 237, 255), Color::new(255, 255, 255, 255), cx.float());
            color_tint.a = 127;
            let mut vector6: Vec2 = (cx.circular(4.0, 4.0) * vector);
            let mut vector7: Vec2 = cx.square(0.7, 1.3);
            let mut fading_particle2 = Particle::fading();
            {
                let (tex, frame, velocity, position) = (Tex::Extra(174), Frame::Whole, Vec2::ZERO, Vec2::ZERO);
                fading_particle2.set_basic(tex, frame, velocity, position);
            }
            fading_particle2.set_fading(time_to_live, true);
            fading_particle2.color_tint = color_tint;
            fading_particle2.local_position = (s.position + vector6);
            fading_particle2.rotation = (num10 + (PI / 2.0));
            fading_particle2.fade_in_normalized_time = 0.1;
            fading_particle2.fade_out_normalized_time = 0.4;
            fading_particle2.scale = (Vec2::new(0.1, 0.1) * vector);
            fading_particle2.scale_velocity = ((vector7 * 1.0) / 60.0);
            fading_particle2.scale_acceleration = ((vector7 * (-1.0 / 60.0)) / 60.0);
            cx.over.push(fading_particle2.clone());
            num9 += (1.0 / num2);
        }
    }
}

pub fn flame_waders<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 60.0;
    {
        let mut i: i32 = -1;
        while i <= 1 {
            let mut num2: i32 = (326 + cx.next(3));
            let player = cx.player(i32::from(s.player));
            let mut num3: f32 = ((cx.float() * 0.9) + 0.1);
            let mut vector: Vec2 = (s.position + Vec2::new(((i as f32) * 5.3333335), 0.0));
            let mut flame_particle = Particle::flame();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num2), Frame::Whole, Vec2::ZERO, vector);
                flame_particle.set_basic(tex, frame, velocity, position);
            }
            flame_particle.set_flame(num, i32::from(s.player), player.c_flame_waker);
            flame_particle.fade_out_normalized_time = 0.4;
            flame_particle.scale_acceleration = (((Vec2::ONE * num3) * (-1.0 / 60.0)) / num);
            flame_particle.scale = (Vec2::ONE * num3);
            cx.behind.push(flame_particle.clone());
            if (cx.next(16) == 0) {
                let mut dust: usize = cx.dust(vector, 4, 4, 6, 0.0, 0.0, 100, Color::TRANSPARENT, 1.0);
                if (cx.next(2) == 0) {
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).fade_in = 1.15;
                } else {
                    cx.d(dust).scale = 0.6;
                }
                cx.d(dust).velocity *= 0.6;
                cx.d(dust).velocity.y -= 1.2;
                cx.d(dust).no_light = true;
                cx.d(dust).position.y -= 4.0;
                {
                    let r = (player.c_flame_waker != 0).then_some(player.c_flame_waker as u32);
                    cx.d(dust).shader = r;
                }
            }
            i += 1;
        }
    }
}

pub fn wall_of_flesh_goat_mount_flames<W: World>(cx: &mut Cx<W>, s: Settings) {
    let mut num: f32 = 50.0;
    {
        let mut i: i32 = -1;
        while i <= 1 {
            let mut num2: i32 = (326 + cx.next(3));
            let player = cx.player(i32::from(s.player));
            let mut num3: f32 = ((cx.float() * 0.9) + 0.1);
            let mut vector: Vec2 = (s.position + Vec2::new(((i as f32) * 5.3333335), 0.0));
            let mut flame_particle = Particle::flame();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num2), Frame::Whole, Vec2::ZERO, vector);
                flame_particle.set_basic(tex, frame, velocity, position);
            }
            flame_particle.set_flame(num, i32::from(s.player), player.c_mount);
            flame_particle.fade_out_normalized_time = 0.3;
            flame_particle.scale_acceleration = (((Vec2::ONE * num3) * (-1.0 / 60.0)) / num);
            flame_particle.scale = (Vec2::ONE * num3);
            cx.behind.push(flame_particle.clone());
            if (cx.next(8) == 0) {
                let mut dust: usize = cx.dust(vector, 4, 4, 6, 0.0, 0.0, 100, Color::TRANSPARENT, 1.0);
                if (cx.next(2) == 0) {
                    cx.d(dust).no_gravity = true;
                    cx.d(dust).fade_in = 1.15;
                } else {
                    cx.d(dust).scale = 0.6;
                }
                cx.d(dust).velocity *= 0.6;
                cx.d(dust).velocity.y -= 1.2;
                cx.d(dust).no_light = true;
                cx.d(dust).position.y -= 4.0;
                {
                    let r = (player.c_mount != 0).then_some(player.c_mount as u32);
                    cx.d(dust).shader = r;
                }
            }
            i += 1;
        }
    }
}

pub fn storm_tail<W: World>(cx: &mut Cx<W>, s: Settings, white: Color, flag: bool, num: i32) {
    spawn_lightning_explosion_dust(cx, s.position, white);
    {
        let mut num5: i32 = 0;
        while num5 < 4 {
            let mut gq: usize = {
                let a1_0 = ((s.position + (cx.vector(-15.0, 15.0) * Vec2::new(0.5, 1.0))) + Vec2::new(-20.0, 0.0));
                let a1_1 = Vec2::ZERO;
                let a1_2 = (61 + cx.next(3));
                let a1_3 = 1.0;
                cx.gore(a1_0, a1_1, a1_2, a1_3)
            };
            cx.g(gq).velocity *= (if flag { 1.0 } else { 0.5 });
            num5 += 1;
        }
    }
    let mut vector: Vec2 = splat((if flag { 1.6 } else { 1.1 }));
    let mut vector2: Vec2 = splat(-0.9);
    let mut num6: i32 = 1091;
    let mut fading_particle = Particle::fading();
    {
        let (tex, frame, velocity, position) = (Tex::Projectile(num6), Frame::Whole, Vec2::ZERO, s.position);
        fading_particle.set_basic(tex, frame, velocity, position);
    }
    fading_particle.set_fading((num as f32), true);
    fading_particle.color_tint = white;
    fading_particle.color_tint.a = 0;
    fading_particle.fade_in_normalized_time = 0.01;
    fading_particle.fade_out_normalized_time = 0.6;
    fading_particle.scale = vector;
    fading_particle.scale_velocity = (vector2 / (num as f32));
    fading_particle.scale_acceleration = (fading_particle.scale_velocity * (-1.0 / (num as f32)));
    cx.over.push(fading_particle.clone());
    let mut fading_particle2 = Particle::fading();
    {
        let (tex, frame, velocity, position) = (Tex::Projectile(num6), Frame::Whole, Vec2::ZERO, s.position);
        fading_particle2.set_basic(tex, frame, velocity, position);
    }
    fading_particle2.set_fading((num as f32), true);
    fading_particle2.color_tint = Color::new(255, 255, 255, 255);
    fading_particle2.fade_in_normalized_time = 0.01;
    fading_particle2.fade_out_normalized_time = 0.6;
    fading_particle2.scale = (vector * 0.7);
    fading_particle2.scale_velocity = ((vector2 * 0.7) / (num as f32));
    fading_particle2.scale_acceleration = (fading_particle2.scale_velocity * (-1.0 / (num as f32)));
    cx.over.push(fading_particle2.clone());
    let mut num7: f32 = (if flag { 24.0 } else { 12.0 });
    num6 = 916;
    {
        let mut num8: f32 = 0.0;
        while num8 < 1.0 {
            let mut num9: i32 = cx.range(14, 22);
            let mut vector3: Vec2 = (cx.circular(6.0, 6.0) * 0.7);
            let mut color_tint: Color = white;
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num6), Frame::Whole, Vec2::ZERO, vector3);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num6), 3, (num9 as f32));
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = cx.circular(6.0, 3.0);
            randomized_frame_particle.color_tint = color_tint;
            randomized_frame_particle.local_position = (s.position + vector3);
            randomized_frame_particle.rotation = to_rot(randomized_frame_particle.velocity);
            randomized_frame_particle.scale = (Vec2::new(1.5, 0.75) * 0.85);
            randomized_frame_particle.fade_in_normalized_time = 0.01;
            randomized_frame_particle.fade_out_normalized_time = 0.0;
            randomized_frame_particle.scale_velocity = splat(0.025);
            cx.over.push(randomized_frame_particle.clone());
            let mut randomized_frame_particle2 = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num6), Frame::Whole, Vec2::ZERO, vector3);
                randomized_frame_particle2.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num6), 3, (num9 as f32));
                randomized_frame_particle2.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle2.velocity = randomized_frame_particle.velocity;
            randomized_frame_particle2.color_tint = Color::new(255, 255, 255, 0);
            randomized_frame_particle2.local_position = randomized_frame_particle.local_position;
            randomized_frame_particle2.rotation = randomized_frame_particle.rotation;
            randomized_frame_particle2.scale = (randomized_frame_particle.scale * 0.5);
            randomized_frame_particle2.fade_in_normalized_time = randomized_frame_particle.fade_in_normalized_time;
            randomized_frame_particle2.fade_out_normalized_time = randomized_frame_particle.fade_out_normalized_time;
            randomized_frame_particle2.scale_velocity = (randomized_frame_particle.scale_velocity * 0.5);
            cx.over.push(randomized_frame_particle2.clone());
            num8 += (1.0 / num7);
        }
    }
}

pub fn arc_tail<W: World>(cx: &mut Cx<W>, s: Settings, white: Color, num: i32, player_anchor_pos: Vec2, position_in_world: Vec2) {
    let mut num2: i32 = 1;
    let mut num3: i32 = 916;
    {
        let mut num4: f32 = 0.0;
        while num4 < 1.0 {
            let _ = cx.range(4, 9);
            let mut initial_local_position: Vec2 = (cx.circular(6.0, 6.0) * 0.7);
            let mut color_tint: Color = white;
            let mut fading_particle = Particle::fading();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num3), Frame::Grid(Grid(1, 6, 0, cx.next(6))), Vec2::ZERO, initial_local_position);
                fading_particle.set_basic(tex, frame, velocity, position);
            }
            fading_particle.set_fading((num as f32), true);
            fading_particle.velocity = Vec2::ZERO;
            fading_particle.color_tint = color_tint;
            fading_particle.local_position = (player_anchor_pos - cx.player(i32::from(s.player)).mounted_center);
            fading_particle.follow_player_index = i32::from(s.player);
            fading_particle.rotation = (to_rot((position_in_world - player_anchor_pos)) + (PI / 2.0));
            fading_particle.scale = (Vec2::new(1.0, 2.0) * 1.0);
            fading_particle.fade_in_normalized_time = 0.1;
            fading_particle.fade_out_normalized_time = 0.1;
            fading_particle.scale_velocity = splat(0.025);
            cx.over.push(fading_particle.clone());
            num4 += ((1 / num2) as f32);
        }
    }
    {
        let mut num5: f32 = 0.0;
        while num5 < 1.0 {
            let mut num6: i32 = (num + cx.range(4, 9));
            let mut vector: Vec2 = (cx.circular(6.0, 6.0) * 0.7);
            let mut color_tint2: Color = white;
            let mut randomized_frame_particle = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num3), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num3), 3, (num6 as f32));
                randomized_frame_particle.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle.velocity = Vec2::ZERO;
            randomized_frame_particle.color_tint = color_tint2;
            randomized_frame_particle.local_position = (s.position + vector);
            randomized_frame_particle.rotation = to_rot((position_in_world - player_anchor_pos));
            randomized_frame_particle.scale = (Vec2::new(1.5, 0.75) * 0.85);
            randomized_frame_particle.fade_in_normalized_time = 0.5;
            randomized_frame_particle.fade_out_normalized_time = 0.0;
            randomized_frame_particle.scale_velocity = splat(0.025);
            cx.over.push(randomized_frame_particle.clone());
            let mut randomized_frame_particle2 = Particle::randomized();
            {
                let (tex, frame, velocity, position) = (Tex::Projectile(num3), Frame::Whole, Vec2::ZERO, vector);
                randomized_frame_particle2.set_basic(tex, frame, velocity, position);
            }
            {
                let (frames, each, live) = (proj_frames(num3), 3, (num6 as f32));
                randomized_frame_particle2.set_randomized(frames, each, live, cx.rng);
            }
            randomized_frame_particle2.velocity = randomized_frame_particle.velocity;
            randomized_frame_particle2.color_tint = Color::new(255, 255, 255, 0);
            randomized_frame_particle2.local_position = randomized_frame_particle.local_position;
            randomized_frame_particle2.rotation = randomized_frame_particle.rotation;
            randomized_frame_particle2.scale = (randomized_frame_particle.scale * 0.5);
            randomized_frame_particle2.fade_in_normalized_time = randomized_frame_particle.fade_in_normalized_time;
            randomized_frame_particle2.fade_out_normalized_time = randomized_frame_particle.fade_out_normalized_time;
            randomized_frame_particle2.scale_velocity = (randomized_frame_particle.scale_velocity * 0.5);
            cx.over.push(randomized_frame_particle2.clone());
            num5 += ((1 / num2) as f32);
        }
    }
}
