//! Native projectile slot storage and lifecycle (ABI 23).
//!
//! The host transfers complete slot records in bulk at the scheduler boundary. Gameplay code never
//! performs a native call for an individual projectile field. Reference-valued presentation state
//! stays in the managed compatibility object and is represented here only by stable presence flags.

use std::sync::Mutex;

pub const SLOTS: usize = 1001;
pub const ACTIVE_SLOTS: usize = 1000;
pub const PLAYER_SLOTS: usize = 255;
pub const NPC_SLOTS: usize = 200;
pub const TRAIL_SLOTS: usize = 120;
pub const PROJECTILE_TYPES: usize = 1136;

const DEFAULT_BYTES: &[u8] = include_bytes!("projectile_defaults.bin");
const DEFAULT_HEADER: usize = 12;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjectileRecord {
    pub present: u8,
    pub active: u8,
    pub who_am_i: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub old_position_x: f32,
    pub old_position_y: f32,
    pub old_velocity_x: f32,
    pub old_velocity_y: f32,
    pub old_direction: i32,
    pub direction: i32,
    pub width: i32,
    pub height: i32,
    pub wet: u8,
    pub shimmer_wet: u8,
    pub honey_wet: u8,
    pub wet_count: u8,
    pub lava_wet: u8,
    pub projectile_type: i32,
    pub owner: i32,
    pub key: u32,
    pub ai_style: i32,
    pub time_left: i32,
    pub extra_updates: i32,
    pub num_updates: i32,
    pub damage: i32,
    pub original_damage: i32,
    pub penetrate: i32,
    pub max_penetrate: i32,
    pub knock_back: f32,
    pub scale: f32,
    pub rotation: f32,
    pub gfx_off_y: f32,
    pub step_speed: f32,
    pub alpha: i32,
    pub frame: i32,
    pub frame_counter: i32,
    pub sprite_direction: i32,
    pub sound_delay: i32,
    pub net_spam: i32,
    pub immunity_identity: i32,
    pub local_npc_hit_cooldown: i32,
    pub id_static_npc_hit_cooldown: i32,
    pub num_hits: i32,
    pub minion_pos: i32,
    pub restrike_delay: i32,
    pub draw_layer: i32,
    pub banner_id: i32,
    pub tag_effect_type: i32,
    pub bonus_tag_damage: i32,
    pub armor_penetration: i32,
    pub bonus_crit_chance: i32,
    pub minion_slots: f32,
    pub light: f32,
    pub glow_mask: i16,
    pub flags_0: u32,
    pub flags_1: u32,
    pub flags_2: u32,
    pub ai: [f32; 3],
    pub local_ai: [f32; 3],
    pub lightning_x: f32,
    pub lightning_y: f32,
    pub lightning_present: u8,
    pub minion_spawn_info_present: u8,
    pub custom_hitbox_present: u8,
    pub difficulty_curve_kind: u8,
    pub owner_hit_check_distance: f32,
    pub misc_text_hash: u64,
    pub misc_text_length: i32,
    pub trail_length: i32,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileAux {
    pub local_npc_immunity: [i32; NPC_SLOTS],
    pub player_immune: [i32; PLAYER_SLOTS],
    pub net_sync_skipped: [u8; PLAYER_SLOTS],
    pub old_pos_x: [f32; TRAIL_SLOTS],
    pub old_pos_y: [f32; TRAIL_SLOTS],
    pub old_rot: [f32; TRAIL_SLOTS],
    pub old_sprite_direction: [i32; TRAIL_SLOTS],
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SpawnInputs {
    pub x: f32,
    pub y: f32,
    pub speed_x: f32,
    pub speed_y: f32,
    pub projectile_type: i32,
    pub damage: i32,
    pub knock_back: f32,
    pub owner: i32,
    pub my_player: i32,
    pub ai: [f32; 3],
    pub wet: u8,
    pub honey_wet: u8,
    pub shimmer_wet: u8,
    pub source_minion_info: u8,
    pub source_tag_effect_type: i32,
    pub source_bonus_tag_damage: i32,
    pub source_armor_penetration: i32,
    pub source_bonus_crit_chance: i32,
    pub banner_id: i32,
    pub copy_owner_cooldowns: u8,
    pub owner_set_squire_t2: u8,
    pub random_0: i32,
    pub random_1: i32,
    pub frame_random: i32,
}

pub const KILL_COMMAND_DONE: u16 = 0;
pub const KILL_COMMAND_CANCEL_CHANNEL: u16 = 1;
pub const KILL_COMMAND_NETWORK_KILL: u16 = 2;
pub const KILL_COMMAND_VISUAL_RECIPE: u16 = 3;
pub const KILL_COMMAND_SPAWN_PROJECTILE: u16 = 4;
pub const KILL_COMMAND_DAMAGE: u16 = 5;
pub const KILL_COMMAND_PLAYER_BUFF: u16 = 6;
pub const KILL_COMMAND_SELF_HURT: u16 = 7;
pub const KILL_COMMAND_STOP_TRACKED_SOUND: u16 = 8;
pub const KILL_COMMAND_EXPLODE_TILES: u16 = 9;
pub const KILL_COMMAND_ACHIEVEMENT: u16 = 10;
pub const KILL_COMMAND_WORLD_SPREAD: u16 = 11;
pub const KILL_COMMAND_SPAWN_LIQUID_RING: u16 = 12;
pub const KILL_COMMAND_SCARAB_DIG: u16 = 13;
pub const KILL_COMMAND_ACORN_PROBE: u16 = 14;
pub const KILL_COMMAND_ACORN_APPLY: u16 = 15;
pub const KILL_COMMAND_SPAWN_SPIDER: u16 = 16;
pub const KILL_COMMAND_BEAM_PARTICLE: u16 = 17;
pub const KILL_COMMAND_BROKEN_MIRROR: u16 = 18;
pub const KILL_COMMAND_RNG_DISCARD: u16 = 19;
pub const KILL_COMMAND_WIRING: u16 = 20;
pub const KILL_COMMAND_KILL_CHILDREN: u16 = 21;
pub const KILL_COMMAND_RANDOM_FROSTBURN_SPAWN: u16 = 22;
pub const KILL_COMMAND_RANDOM_CLOUD_SPAWNS: u16 = 23;
pub const KILL_COMMAND_KILL_KEYED_CHILDREN: u16 = 24;
pub const KILL_COMMAND_RANDOM_NEBULA_SPAWNS: u16 = 25;
pub const KILL_COMMAND_RAINBOW_SLIME_DEATH: u16 = 26;
pub const KILL_COMMAND_AI147_EXPLOSION: u16 = 27;
pub const KILL_COMMAND_TYPE510_BURST: u16 = 28;
pub const KILL_COMMAND_WORLD_RANDOMIZATION: u16 = 29;
pub const KILL_COMMAND_TYPE385_SPAWN: u16 = 30;
pub const KILL_COMMAND_PROJECTILE_NET_UPDATE: u16 = 31;
pub const KILL_COMMAND_LEGACY_CHILD_GROUP: u16 = 32;
pub const KILL_COMMAND_TYPE99_ITEM_DROP: u16 = 33;
pub const KILL_COMMAND_TYPE1053_PLACE_LAVA: u16 = 34;
pub const KILL_COMMAND_GEODE_DROP: u16 = 35;
pub const KILL_COMMAND_TYPE1078_RANDOM_ITEM: u16 = 36;
pub const KILL_COMMAND_TYPE655_SPAWNS: u16 = 37;
pub const KILL_COMMAND_TYPE723_ITEM_DROP: u16 = 38;
pub const KILL_COMMAND_LEGACY_MAGIC_91_SPAWN: u16 = 39;
pub const KILL_COMMAND_TYPE80_KILL_TILE: u16 = 40;
pub const KILL_COMMAND_RESET_STATIC_IMMUNITY: u16 = 41;
pub const KILL_COMMAND_RETURN_ITEM: u16 = 42;
pub const KILL_COMMAND_COMPLEX_LEGACY_SPAWN: u16 = 43;
pub const KILL_COMMAND_AREA_BUFF: u16 = 44;
pub const KILL_COMMAND_WORLD_CONVERT: u16 = 45;
pub const KILL_COMMAND_SPAWN_WEBS: u16 = 46;
pub const KILL_COMMAND_LIGHTNING_PREPARE: u16 = 47;
pub const KILL_COMMAND_LIGHTNING_CLEAR: u16 = 48;
pub const KILL_COMMAND_LIGHTNING_TREE_CHILDREN: u16 = 49;
pub const KILL_COMMAND_K23_SERVICE: u16 = 50;
pub const KILL_COMMAND_SERAPH_DEATH: u16 = 51;
pub const KILL_COMMAND_BOBBER_REWARD: u16 = 52;
pub const KILL_COMMAND_CRACKED_PRESENTATION: u16 = 53;
pub const KILL_COMMAND_CRACKED_PROBE: u16 = 54;
pub const KILL_COMMAND_CRACKED_KILL_TILE: u16 = 55;
pub const KILL_COMMAND_FALLING_PROBE: u16 = 56;
pub const KILL_COMMAND_FALLING_PLACE: u16 = 57;
pub const KILL_COMMAND_FALLING_SLOPE: u16 = 58;
pub const KILL_COMMAND_FALLING_NETWORK: u16 = 59;
pub const KILL_COMMAND_FALLING_DROP: u16 = 60;
pub const KILL_COMMAND_HELPER_ITEM_RETURN: u16 = 61;
pub const KILL_COMMAND_RAINBOW_NPC_COLOR: u16 = 62;
pub const KILL_COMMAND_RAINBOW_DUST: u16 = 63;
pub const KILL_COMMAND_K23_RNG_RANGE: u16 = 64;
pub const KILL_COMMAND_K23_EXACT_SPAWN: u16 = 65;
/// P23-FINAL-C3: write `ai[1]`, `velocity` and `netUpdate` on one cross-projectile target chosen by Rust.
pub const KILL_COMMAND_K23_PROJECTILE_MUTATION: u16 = 66;
/// P23-FINAL-C3: set `timeLeft` on a projectile this Kill spawned.
pub const KILL_COMMAND_K23_SPAWN_TIME_LEFT: u16 = 67;
/// P23-FINAL-C3: start the managed tracked sound at a position; the `SlotId` float returns as its bit pattern.
pub const KILL_COMMAND_K23_TRACKED_SOUND: u16 = 68;
/// P23-FINAL-C3: write `localAI[0]` (a float given as its bit pattern) on a projectile this Kill spawned.
pub const KILL_COMMAND_K23_SPAWN_LOCAL_AI: u16 = 69;
/// P23-FINAL-C3: exact spawn, as command 65, that also returns the new projectile's slot index.
pub const KILL_COMMAND_K23_INDEXED_SPAWN: u16 = 70;
/// P23-FINAL-C4: pillar shield decision for service 1 (type 629): the pillar's `ai[3]` flag, the static it decrements,
/// the new static value. Managed applies them and then performs the unconditional netUpdate and network send.
pub const KILL_COMMAND_K23_PILLAR_SHIELD: u16 = 77;
/// P23-FINAL-C4: mount ability toggled off on the owner's mount, service 6 (type 453). Managed makes the call.
pub const KILL_COMMAND_MOUNT_ABILITY: u16 = 78;
/// P23-FINAL-C4: stop the owner's mount ability charge, service 7 (type 441). Managed makes the call.
pub const KILL_COMMAND_MOUNT_STOP_CHARGE: u16 = 79;
/// P23-FINAL-C4: a town NPC receives the area buff, service 11 (type 669), in slot order.
pub const KILL_COMMAND_K23_NPC_BUFF: u16 = 80;
/// Projectile slots the packed cross-projectile snapshot covers. The pristine service loops are bounded by 1000.
pub const K23_PROJECTILE_SLOTS: i32 = 1000;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RainbowNpcRecord {
    pub active: u8,
    pub npc_type: i32,
    pub rect_x: i32,
    pub rect_y: i32,
    pub rect_width: i32,
    pub rect_height: i32,
    pub color: [u8; 4],
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct K23TargetNpcRecord {
    pub active: u8,
    pub chaseable: u8,
    pub friendly: u8,
    pub immortal: u8,
    pub life_max: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub width: i32,
    pub height: i32,
}

/// One projectile slot as the K23 selections read it: `getRect()` truncated as the game does, and `Center`.
/// P23-FINAL-C4: the pillar NPC at `ai[0]` and the four shield statics it can decrement.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct K23ShieldRecord {
    pub valid: u8,
    pub npc_index: i32,
    pub npc_type: i32,
    pub solar: i32,
    pub vortex: i32,
    pub nebula: i32,
    pub stardust: i32,
    pub max: i32,
}

/// P23-FINAL-C4: `Main.player[Main.myPlayer]` as the area buff sees it.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct K23LocalPlayerRecord {
    pub valid: u8,
    pub active: u8,
    pub dead: u8,
    pub rect_x: i32,
    pub rect_y: i32,
    pub rect_width: i32,
    pub rect_height: i32,
}

/// P23-FINAL-C4: one NPC slot as the area buff's town-NPC scan reads it.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct K23TownNpcRecord {
    pub active: u8,
    pub town_npc: u8,
    pub rect_x: i32,
    pub rect_y: i32,
    pub rect_width: i32,
    pub rect_height: i32,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct K23TargetProjectileRecord {
    pub active: u8,
    pub owner: i32,
    pub projectile_type: i32,
    pub rect_x: i32,
    pub rect_y: i32,
    pub rect_width: i32,
    pub rect_height: i32,
    pub center_x: f32,
    pub center_y: f32,
}

fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 { c += 1.0; }
    if c > 1.0 { c -= 1.0; }
    if 6.0 * c < 1.0 { t1 + (t2 - t1) * 6.0 * c }
    else if 2.0 * c < 1.0 { t2 }
    else if 3.0 * c < 2.0 { t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0 }
    else { t1 }
}

fn rainbow_target_rgb(hue: f32) -> [u8; 3] {
    let h = hue as f64;
    let t2 = 1.0f64;
    let t1 = 0.0f64;
    [
        (hue2rgb(h + 1.0 / 3.0, t1, t2) * 255.0).round_ties_even() as u8,
        (hue2rgb(h, t1, t2) * 255.0).round_ties_even() as u8,
        (hue2rgb(h - 1.0 / 3.0, t1, t2) * 255.0).round_ties_even() as u8,
    ]
}

fn rainbow_lerp_color(source: [u8; 4], hue: f32) -> [u8; 4] {
    let target = rainbow_target_rgb(hue);
    let channel = |from: u8, to: u8| (from as f32 + (to as f32 - from as f32) * 0.9) as u8;
    [channel(source[0], target[0]), channel(source[1], target[1]), channel(source[2], target[2]), 100]
}

fn rectangles_intersect_strict(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[0].wrapping_add(b[2]) && a[0].wrapping_add(a[2]) > b[0]
        && a[1] < b[1].wrapping_add(b[3]) && a[1].wrapping_add(a[3]) > b[1]
}

fn falling_tile_payload(projectile_type: i32, ai_0: f32) -> Option<(i32, i32)> {
    Some(match projectile_type {
        17 => (0, 2),
        31 => (53, if ai_0 == 2.0 { 0 } else { 169 }),
        42 => (53, 0),
        56 => (112, 370),
        65 => (112, 0),
        67 => (116, 408),
        68 => (116, 0),
        71 => (123, 424),
        39 => (59, 0),
        1081 => (59, 176),
        40 => (57, 0),
        109 => (147, 0),
        179 => (224, 1103),
        241 => (234, 1246),
        354 => (234, 0),
        411 => (330, 71),
        412 => (331, 72),
        413 => (332, 73),
        414 => (333, 74),
        812 => (495, 4090),
        _ => return None,
    })
}

fn helper_item_payload(record: &ProjectileRecord, remix_world: bool) -> Option<(i32, i32, i32, f32)> {
    let reserve = 1;
    let none = 0;
    Some(match record.projectile_type {
        171 => {
            if record.ai[1] == 0.0 { (985, 1, reserve, 0.0) }
            else if record.ai[1] < 10.0 { (965, (10.0 - record.ai[1]) as i32, reserve, 0.0) }
            else { return None; }
        }
        475 => {
            if record.ai[1] == 0.0 { (3005, 1, reserve, 0.0) }
            else if record.ai[1] < 10.0 { (2996, (10.0 - record.ai[1]) as i32, reserve, 0.0) }
            else { return None; }
        }
        505 => {
            if record.ai[1] == 0.0 { (3079, 1, reserve, 0.0) }
            else if record.ai[1] < 10.0 { (3077, (10.0 - record.ai[1]) as i32, reserve, 0.0) }
            else { return None; }
        }
        506 => {
            if record.ai[1] == 0.0 { (3080, 1, reserve, 0.0) }
            else if record.ai[1] < 10.0 { (3078, (10.0 - record.ai[1]) as i32, reserve, 0.0) }
            else { return None; }
        }
        12 if record.damage > 500 && !remix_world => (75, 1, none, 0.0),
        155 => (859, 1, none, 0.0),
        861 => (4743, record.ai[2].max(1.0) as i32, none, -2.0),
        _ => return None,
    })
}

fn k23_visual_recipe(projectile_type: i32) -> Option<i32> {
    match projectile_type {
        711 => Some(199), 669 => Some(200), 405 => Some(201), 501 => Some(202),
        410 => Some(203), 452 => Some(204), 454 => Some(205), 467 => Some(206),
        468 => Some(207), 485 => Some(208), 484 => Some(209), 483 => Some(210),
        523 => Some(211), 522 => Some(212), 521 => Some(213), 520 => Some(214),
        459 | 709 => Some(215), 444 => Some(216), 472 => Some(217),
        639 | 640 => Some(218), 684 => Some(219), 435 => Some(220), 732 => Some(221),
        682 => Some(222), 436 => Some(223), 462 => Some(224), 442 => Some(225),
        440 => Some(226), 606 => Some(227), 449 => Some(228), 495 => Some(229),
        497 => Some(230), 448 => Some(231),
        _ => None,
    }
}

fn k23_command(kind: u16, first: i32, second: i32) -> KillCommand {
    let mut command = KillCommand::default();
    command.kind = kind;
    command.ints[0] = first;
    command.ints[1] = second;
    command
}

fn k23_rng_range_command(state: &mut KillPumpState, min: i32, max: i32, slot: i32) -> KillCommand {
    state.tile_ints[0] = min;
    state.tile_ints[1] = max;
    state.tile_ints[2] = slot;
    state.waiting_command = KILL_COMMAND_K23_RNG_RANGE;
    k23_command(KILL_COMMAND_K23_RNG_RANGE, min, max)
}

fn k23_exact_spawn_command(
    record: &ProjectileRecord,
    projectile_type: i32,
    damage: i32,
    velocity_x: f32,
    velocity_y: f32,
    knock_back: f32,
    x: f32,
    y: f32,
) -> KillCommand {
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_K23_EXACT_SPAWN;
    command.ints[0] = projectile_type;
    command.ints[1] = damage;
    command.ints[2] = record.owner;
    command.floats[0] = x;
    command.floats[1] = y;
    command.floats[2] = velocity_x;
    command.floats[3] = velocity_y;
    command.floats[4] = knock_back;
    command
}

fn xna_normalized_scaled(x: i32, y: i32, scale: f32) -> (f32, f32) {
    let (x, y) = xna_normalize_f32(x as f32, y as f32);
    (x * scale, y * scale)
}

fn xna_normalize_f32(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (x * x + y * y).sqrt();
    (x * inverse, y * inverse)
}

fn k23_service3_select_targets(
    record: &ProjectileRecord,
    context: &KillContext,
    limit: i32,
) -> Result<([i32; 7], i32), i32> {
    if !(4..=7).contains(&limit)
        || context.max_tiles_x <= 2
        || context.max_tiles_y <= 41
        || context.k23_target_npc_count < 0
        || context.k23_target_npc_count > 200
        || (context.k23_target_npc_count != 0 && context.k23_target_npcs.is_null())
    {
        return Err(-2);
    }
    let npcs: &[K23TargetNpcRecord] = if context.k23_target_npc_count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(context.k23_target_npcs, context.k23_target_npc_count as usize) }
    };
    let center_x = record.position_x + record.width as f32 * 0.5;
    let center_y = record.position_y + record.height as f32 * 0.5;
    let mut targets = [0; 7];
    let mut count = 0;
    for (index, npc) in npcs.iter().enumerate() {
        let chaseable = npc.active == 1
            && npc.chaseable == 1
            && npc.life_max > 5
            && npc.friendly == 0
            && (context.let_projectiles_aim_at_target_dummies == 1 || npc.immortal == 0);
        if !chaseable {
            continue;
        }
        let npc_center_x = npc.position_x + npc.width as f32 * 0.5;
        let npc_center_y = npc.position_y + npc.height as f32 * 0.5;
        let dx = center_x - npc_center_x;
        let dy = center_y - npc_center_y;
        if (dx * dx + dy * dy).sqrt() > 2000.0 {
            continue;
        }
        if crate::tile_grid::projectile_can_hit_line(
            record.position_x,
            record.position_y,
            record.width,
            record.height,
            npc.position_x,
            npc.position_y,
            npc.width,
            npc.height,
            context.max_tiles_x,
            context.max_tiles_y,
        )? {
            targets[count as usize] = index as i32;
            count += 1;
            if count == limit {
                break;
            }
        }
    }
    Ok((targets, count))
}

fn k23_service3_average_direction(state: &mut KillPumpState, context: &KillContext) -> Result<(), i32> {
    let npcs: &[K23TargetNpcRecord] = if context.k23_target_npc_count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(context.k23_target_npcs, context.k23_target_npc_count as usize) }
    };
    let center_x = state.record.position_x + state.record.width as f32 * 0.5;
    let center_y = state.record.position_y + state.record.height as f32 * 0.5;
    let mut x = -1.0f32;
    let mut y = -1.0f32;
    for cursor in 0..state.k23_target_count {
        let index = state.k23_targets[cursor as usize];
        let Some(npc) = npcs.get(index as usize) else { return Err(-2); };
        let direction = xna_normalize_f32(
            npc.position_x + npc.width as f32 * 0.5 - center_x,
            npc.position_y + npc.height as f32 * 0.5 - center_y,
        );
        x += direction.0;
        y += direction.1;
    }
    (x, y) = xna_normalize_f32(x, y);
    state.k23_vector_x = x;
    state.k23_vector_y = y;
    Ok(())
}

/// `Rectangle.Intersects` with `this` = (x, y, width, height) and `value` = (other_x, other_y, ...): strict on every edge.
fn xna_rectangle_intersects(x: i32, y: i32, width: i32, height: i32, other_x: i32, other_y: i32, other_width: i32, other_height: i32) -> bool {
    other_x < x + width && x < other_x + other_width && other_y < y + height && y < other_y + other_height
}

/// Next owner-local projectile of `target_type` that service 5 or 10 moves toward the source, in slot order from the
/// cursor. `getRect()` is compared with an 80x80 box at `(int)Center - 40`, and the velocity is `(Center - other.Center) / 5`.
fn k23_projectile_mutation_next(state: &mut KillPumpState, context: &KillContext, target_type: i32) -> Result<Option<(i32, f32, f32)>, i32> {
    if context.k23_target_projectile_count != K23_PROJECTILE_SLOTS || context.k23_target_projectiles.is_null() {
        return Err(-2);
    }
    let slots: &[K23TargetProjectileRecord] = unsafe { std::slice::from_raw_parts(context.k23_target_projectiles, K23_PROJECTILE_SLOTS as usize) };
    let center_x = state.record.position_x + state.record.width as f32 * 0.5;
    let center_y = state.record.position_y + state.record.height as f32 * 0.5;
    let area_x = center_x as i32 - 40;
    let area_y = center_y as i32 - 40;
    while state.k23_loop_index < K23_PROJECTILE_SLOTS {
        let index = state.k23_loop_index;
        state.k23_loop_index += 1;
        let other = slots[index as usize];
        if index == state.record.who_am_i
            || other.active != 1
            || other.owner != state.record.owner
            || other.projectile_type != target_type
            || !xna_rectangle_intersects(other.rect_x, other.rect_y, other.rect_width, other.rect_height, area_x, area_y, 80, 80)
        {
            continue;
        }
        let velocity_x = (center_x - other.center_x) / 5.0;
        let velocity_y = (center_y - other.center_y) / 5.0;
        return Ok(Some((index, velocity_x, velocity_y)));
    }
    Ok(None)
}

fn k23_projectile_mutation_command(index: i32, velocity_x: f32, velocity_y: f32) -> KillCommand {
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_K23_PROJECTILE_MUTATION;
    command.ints[0] = index;
    command.floats[0] = velocity_x;
    command.floats[1] = velocity_y;
    command
}

/// The owner-local group step shared by services 5 and 10. While selections remain it returns a mutation and stays on
/// `scan_step`; once they run out it returns the exact spawn of `target_type` at the source center, zero velocity and
/// knockback 0, and moves to `spawn_done_step`.
fn k23_group_next(
    state: &mut KillPumpState,
    context: &KillContext,
    target_type: i32,
    scan_step: u16,
    spawn_done_step: u16,
    spawn_kind: u16,
) -> Result<KillCommand, i32> {
    if let Some((index, velocity_x, velocity_y)) = k23_projectile_mutation_next(state, context, target_type)? {
        state.effect_step = scan_step;
        state.waiting_command = KILL_COMMAND_K23_PROJECTILE_MUTATION;
        return Ok(k23_projectile_mutation_command(index, velocity_x, velocity_y));
    }
    let center_x = state.record.position_x + state.record.width as f32 * 0.5;
    let center_y = state.record.position_y + state.record.height as f32 * 0.5;
    let mut command = k23_exact_spawn_command(&state.record, target_type, state.record.damage, 0.0, 0.0, 0.0, center_x, center_y);
    command.kind = spawn_kind;
    state.effect_step = spawn_done_step;
    state.waiting_command = spawn_kind;
    Ok(command)
}

/// P23-FINAL-C4, service 1. The pillar NPC's type picks one shield static (solar 517, vortex 422, nebula 507,
/// stardust 493). The `ai[3]` flag is set when that static is non-zero before this decrement; the static is then
/// `MathHelper.Clamp(value - 1, 0, max)`. Returns (slot or -1 for a non-pillar, new value, flag).
fn k23_pillar_decision(context: &KillContext, index: i32) -> Result<(i32, i32, i32), i32> {
    let shield = context.k23_shield;
    if shield.valid != 1 || shield.npc_index != index {
        return Err(-2);
    }
    let slot = match shield.npc_type {
        517 => 0,
        422 => 1,
        507 => 2,
        493 => 3,
        _ => return Ok((-1, 0, 0)),
    };
    let statics = [shield.solar, shield.vortex, shield.nebula, shield.stardust];
    let before = statics[slot as usize];
    let value = ((before - 1) as f32).clamp(0.0, shield.max as f32) as i32;
    Ok((slot, value, if before != 0 { 1 } else { 0 }))
}

/// P23-FINAL-C4, service 11, player half: `player.active && !player.dead && player.getRect().Intersects(projectile.getRect())`.
fn k23_local_player_overlaps(record: &ProjectileRecord, context: &KillContext) -> bool {
    let player = context.k23_local_player;
    if player.valid != 1 || player.active != 1 || player.dead != 0 {
        return false;
    }
    xna_rectangle_intersects(
        player.rect_x,
        player.rect_y,
        player.rect_width,
        player.rect_height,
        record.position_x as i32,
        record.position_y as i32,
        record.width,
        record.height,
    )
}

/// P23-FINAL-C4, service 11, town half: the next slot at or after the cursor that is an active town NPC overlapping the
/// projectile's rect. The scan is in slot order, and the cursor is the state's loop index.
fn k23_town_next(state: &mut KillPumpState, context: &KillContext) -> Result<Option<i32>, i32> {
    if context.k23_town_npc_count < 0
        || context.k23_town_npc_count > 200
        || (context.k23_town_npc_count != 0 && context.k23_town_npcs.is_null())
    {
        return Err(-2);
    }
    let npcs: &[K23TownNpcRecord] = if context.k23_town_npc_count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(context.k23_town_npcs, context.k23_town_npc_count as usize) }
    };
    while (state.k23_loop_index as usize) < npcs.len() {
        let index = state.k23_loop_index;
        state.k23_loop_index += 1;
        let npc = npcs[index as usize];
        if npc.active == 1
            && npc.town_npc == 1
            && xna_rectangle_intersects(
                npc.rect_x,
                npc.rect_y,
                npc.rect_width,
                npc.rect_height,
                state.record.position_x as i32,
                state.record.position_y as i32,
                state.record.width,
                state.record.height,
            )
        {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn k23_pillar_command(index: i32, slot: i32, value: i32, flag: i32) -> KillCommand {
    k23_command_with(KILL_COMMAND_K23_PILLAR_SHIELD, [index, slot, value, flag])
}

fn k23_npc_buff_command(index: i32) -> KillCommand {
    k23_command_with(KILL_COMMAND_K23_NPC_BUFF, [index, 25, 3659, 0])
}

fn k23_command_with(kind: u16, ints: [i32; 4]) -> KillCommand {
    let mut command = KillCommand::default();
    command.kind = kind;
    command.ints[0] = ints[0];
    command.ints[1] = ints[1];
    command.ints[2] = ints[2];
    command.ints[3] = ints[3];
    command
}

fn k23_mount_ability_command(owner: i32, x: f32, y: f32) -> KillCommand {
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_MOUNT_ABILITY;
    command.ints[0] = owner;
    command.floats[0] = x;
    command.floats[1] = y;
    command
}

fn k23_mount_stop_command(owner: i32) -> KillCommand {
    k23_command_with(KILL_COMMAND_MOUNT_STOP_CHARGE, [owner, 0, 0, 0])
}

fn world_spread_bomb(projectile_type: i32) -> Option<(i32, i32, f32)> {
    match projectile_type {
        910 | 911 => Some((41, 2, 4.2)),
        784 | 785 | 786 | 805 | 903 => Some((42, 3, 3.0)),
        787 | 788 | 789 | 806 | 904 => Some((43, 4, 3.0)),
        790 | 791 | 792 | 807 | 905 => Some((44, 5, 3.0)),
        799 | 800 | 801 | 810 | 906 => Some((45, 6, 3.5)),
        _ => None,
    }
}

fn scarab_dig_direction(record: &ProjectileRecord, context: &KillContext) -> Result<(i32, i32), i32> {
    if context.owner_player_valid == 0 {
        return Err(-11);
    }
    let center_x = record.position_x + record.width as f32 * 0.5;
    let center_y = record.position_y + record.height as f32 * 0.5;
    let dx = context.owner_player_center_x - center_x;
    let dy = context.owner_player_center_y - center_y;
    let mut x = if dx > 0.0 { -1 } else { 1 };
    let mut y = if dy > 0.0 { -1 } else { 1 };
    if dx.abs() > dy.abs() * 2.0 {
        y = 0;
    } else if dy.abs() > dx.abs() * 2.0 {
        x = 0;
    }
    Ok((x, y))
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KillContext {
    pub my_player: i32,
    pub net_mode: i32,
    pub dont_cancel_channel: u8,
    pub local_player_active: u8,
    pub local_player_dead: u8,
    pub local_player_creative_god_mode: u8,
    pub get_good_world: u8,
    pub rockets_skip_damage_for_players: u8,
    pub local_player_center_x: f32,
    pub local_player_center_y: f32,
    pub owner_player_center_x: f32,
    pub owner_player_center_y: f32,
    pub owner_player_valid: u8,
    pub owner_set_apprentice_t3: u8,
    pub local_player_rect_valid: u8,
    pub local_player_rect_x: i32,
    pub local_player_rect_y: i32,
    pub local_player_rect_width: i32,
    pub local_player_rect_height: i32,
    pub wire_tool_mode: i32,
    pub expert_mode: u8,
    pub projectile_is_pet: u8,
    pub game_update_count: u32,
    pub type80_tile_x: i32,
    pub type80_tile_y: i32,
    pub type80_tile_present: u8,
    pub type80_tile_active: u8,
    pub type80_tile_is_127: u8,
    pub owner_mount_ability_active: u8,
    pub item_id_count: i32,
    pub remix_world: u8,
    pub rainbow_npcs: *const RainbowNpcRecord,
    pub rainbow_npc_count: i32,
    pub k23_target_npcs: *const K23TargetNpcRecord,
    pub k23_target_npc_count: i32,
    pub k23_target_projectiles: *const K23TargetProjectileRecord,
    pub k23_target_projectile_count: i32,
    pub k23_shield: K23ShieldRecord,
    pub k23_local_player: K23LocalPlayerRecord,
    pub k23_town_npcs: *const K23TownNpcRecord,
    pub k23_town_npc_count: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub let_projectiles_aim_at_target_dummies: u8,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KillHostResult {
    pub status: i32,
    pub has_projectile_delta: u8,
    pub ints: [i32; 4],
    pub record: ProjectileRecord,
    pub aux: ProjectileAux,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KillPumpState {
    pub version: u32,
    pub phase: u16,
    pub waiting_command: u16,
    pub effect_step: u16,
    pub generic_steps: u8,
    pub tile_effect_step: u8,
    pub tile_flags: u8,
    pub tile_reserved: u8,
    pub original_position_x: f32,
    pub original_position_y: f32,
    pub original_time_left: i32,
    pub host_ints: [i32; 4],
    pub tile_ints: [i32; 4],
    pub k23_targets: [i32; 7],
    pub k23_target_count: i32,
    pub k23_spawn_count: i32,
    pub k23_loop_index: i32,
    pub k23_vector_x: f32,
    pub k23_vector_y: f32,
    pub record: ProjectileRecord,
    pub aux: ProjectileAux,
}

impl Default for KillPumpState {
    fn default() -> Self {
        Self {
            version: 1,
            phase: 0,
            waiting_command: KILL_COMMAND_DONE,
            effect_step: 0,
            generic_steps: 0,
            tile_effect_step: 0,
            tile_flags: 0,
            tile_reserved: 0,
            original_position_x: 0.0,
            original_position_y: 0.0,
            original_time_left: 0,
            host_ints: [0; 4],
            tile_ints: [0; 4],
            k23_targets: [0; 7],
            k23_target_count: 0,
            k23_spawn_count: 0,
            k23_loop_index: 0,
            k23_vector_x: 0.0,
            k23_vector_y: 0.0,
            record: ProjectileRecord::default(),
            aux: ProjectileAux::default(),
        }
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KillCommand {
    pub kind: u16,
    pub reserved: u16,
    pub ints: [i32; 8],
    pub floats: [f32; 16],
}

impl Default for ProjectileAux {
    fn default() -> Self {
        Self {
            local_npc_immunity: [0; NPC_SLOTS],
            player_immune: [0; PLAYER_SLOTS],
            net_sync_skipped: [0; PLAYER_SLOTS],
            old_pos_x: [0.0; TRAIL_SLOTS],
            old_pos_y: [0.0; TRAIL_SLOTS],
            old_rot: [0.0; TRAIL_SLOTS],
            old_sprite_direction: [0; TRAIL_SLOTS],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Slot {
    record: ProjectileRecord,
    aux: ProjectileAux,
}

#[derive(Clone)]
struct Store {
    slots: Vec<Slot>,
    generations: [i32; SLOTS],
    key_to_index: Vec<i32>,
    static_immunity: Vec<u32>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            slots: vec![Slot::default(); SLOTS],
            generations: [0; SLOTS],
            key_to_index: vec![0; 256 * SLOTS],
            static_immunity: Vec::new(),
        }
    }
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut guard = STORE.lock().unwrap();
    f(guard.get_or_insert_with(Store::default))
}

fn valid_count(count: i32) -> bool {
    count == SLOTS as i32
}

fn unpack_key(key: u32) -> (usize, usize) {
    ((key & 0xff) as usize, ((key >> 8) & 0x3ff) as usize)
}

fn pack_key(spawner: i32, index: usize, generation: i32) -> u32 {
    ((spawner as u32) & 0xff)
        | (((index as u32) & 0x3ff) << 8)
        | (((generation as u32) & 0x3fff) << 18)
}

fn random_scale_max(projectile_type: i32) -> i32 {
    match projectile_type {
        221 | 729 | 976 | 977 | 1045 => 30,
        1001 => 51,
        _ => 0,
    }
}

fn default_template(projectile_type: i32) -> Option<ProjectileRecord> {
    if !(0..PROJECTILE_TYPES as i32).contains(&projectile_type) {
        return None;
    }
    let size = std::mem::size_of::<ProjectileRecord>();
    if DEFAULT_BYTES.len()
        != DEFAULT_HEADER + (PROJECTILE_TYPES + 1) * size + std::mem::size_of::<ProjectileAux>()
        || DEFAULT_BYTES[0..4] != 0x3252_4450u32.to_le_bytes()
        || DEFAULT_BYTES[4..8] != (PROJECTILE_TYPES as u32).to_le_bytes()
        || DEFAULT_BYTES[8..12] != (size as u32).to_le_bytes()
    {
        return None;
    }
    let at = DEFAULT_HEADER + projectile_type as usize * size;
    Some(unsafe {
        std::ptr::read_unaligned(DEFAULT_BYTES.as_ptr().add(at) as *const ProjectileRecord)
    })
}

fn blank_projectile() -> Option<Slot> {
    // Header validation is shared with the first valid defaults record.
    default_template(0)?;
    let record_size = std::mem::size_of::<ProjectileRecord>();
    let record_at = DEFAULT_HEADER + PROJECTILE_TYPES * record_size;
    let aux_at = record_at + record_size;
    Some(unsafe {
        Slot {
            record: std::ptr::read_unaligned(
                DEFAULT_BYTES.as_ptr().add(record_at) as *const ProjectileRecord,
            ),
            aux: std::ptr::read_unaligned(
                DEFAULT_BYTES.as_ptr().add(aux_at) as *const ProjectileAux,
            ),
        }
    })
}

fn apply_defaults(
    current: Slot,
    projectile_type: i32,
    random_draw: i32,
    correct_slope_collision: u8,
) -> Result<Slot, i32> {
    let mut record = default_template(projectile_type).ok_or(-2)?;
    let random_max = random_scale_max(projectile_type);
    if correct_slope_collision > 1
        || (random_max == 0 && random_draw != -1)
        || (random_max != 0 && !(0..random_max).contains(&random_draw))
    {
        return Err(-3);
    }
    if random_max != 0 {
        let scale = 1.0 + random_draw as f32 * 0.01;
        record.scale = scale;
        record.width = (record.width as f32 * scale) as i32;
        record.height = (record.height as f32 * scale) as i32;
    }
    // These three defaults force the flag after the initial Main.projPet assignment.
    if !matches!(projectile_type, 1098 | 1105 | 1123) {
        record.flags_1 =
            (record.flags_1 & !(1 << 2)) | ((correct_slope_collision as u32) << 2);
    }

    // SetDefaults does not touch identity or these inherited/reference-valued fields.
    record.present = current.record.present;
    record.who_am_i = current.record.who_am_i;
    record.key = current.record.key;
    record.old_position_x = current.record.old_position_x;
    record.old_position_y = current.record.old_position_y;
    record.old_velocity_x = current.record.old_velocity_x;
    record.old_velocity_y = current.record.old_velocity_y;
    record.old_direction = current.record.old_direction;
    record.direction = current.record.direction;
    record.shimmer_wet = current.record.shimmer_wet;
    record.honey_wet = current.record.honey_wet;
    record.lightning_x = current.record.lightning_x;
    record.lightning_y = current.record.lightning_y;
    record.lightning_present = current.record.lightning_present;
    record.custom_hitbox_present = current.record.custom_hitbox_present;

    Ok(Slot {
        record,
        aux: ProjectileAux::default(),
    })
}

fn finalize_record(mut record: ProjectileRecord) -> ProjectileRecord {
    if record.ai_style == 93 {
        record.rotation = (record.velocity_y as f64).atan2(record.velocity_x as f64) as f32 + 1.57;
    } else if record.ai_style == 113 {
        record.rotation = (record.velocity_y as f64).atan2(record.velocity_x as f64) as f32
            + std::f32::consts::PI / 2.0;
        if record.projectile_type == 1024 {
            record.rotation -= std::f32::consts::PI / 2.0;
        }
    } else if matches!(record.projectile_type, 121 | 122 | 123 | 124 | 125 | 126 | 597) {
        let bits = record.ai[0].to_bits();
        let fast_then_slow = bits & (1 << 1) != 0;
        let can_bounce = bits & (1 << 2) != 0;
        let ar_pen_spread = bits & (1 << 5) != 0;
        let bigger_hitbox = bits & (1 << 6) != 0;
        let all_gems = bits & (1 << 7) != 0;
        let all_gems_2 = bits & (1 << 9) != 0;
        let mut penetration = 0i32;
        let mut armor_penetration = 0i32;
        let mut time_multiplier = 1i32;
        if fast_then_slow {
            penetration = penetration.max(1);
            time_multiplier = time_multiplier.wrapping_mul(2);
        }
        if can_bounce {
            penetration = penetration.max(2);
        }
        if bigger_hitbox {
            penetration = penetration.max(1);
        }
        if ar_pen_spread {
            armor_penetration = armor_penetration.wrapping_add(4);
        }
        if all_gems || all_gems_2 {
            penetration = 2;
            armor_penetration = 4;
            record.time_left = 90;
        } else {
            record.time_left = record.time_left.wrapping_mul(time_multiplier);
        }
        record.max_penetrate = record.max_penetrate.wrapping_add(penetration);
        record.penetrate = record.penetrate.wrapping_add(penetration);
        record.armor_penetration = record.armor_penetration.wrapping_add(armor_penetration);
    }
    record
}

fn spawn_initialize(
    current: Slot,
    input: SpawnInputs,
    owner_cooldowns: Option<&[i32]>,
) -> Result<Slot, i32> {
    let projectile_type = input.projectile_type;
    let owner = input.owner;
    let my_player = input.my_player;
    let random_0 = input.random_0;
    let random_1 = input.random_1;
    let frame_random = input.frame_random;
    if projectile_type < 0 || projectile_type >= PROJECTILE_TYPES as i32
        || owner < 0 || owner > 255
        || my_player < 0 || my_player > 255
        || input.wet > 1
        || input.honey_wet > 1
        || input.shimmer_wet > 1
        || input.source_minion_info > 1
        || input.copy_owner_cooldowns > 1
        || input.owner_set_squire_t2 > 1
        || (input.copy_owner_cooldowns != 0
            && owner_cooldowns.map_or(true, |values| values.len() != NPC_SLOTS))
    {
        return Err(-2);
    }
    let authoritative = owner == my_player;
    let random_bounds = match projectile_type {
        206 => Some((-100, 101, -100, 101)),
        335 => Some((0, 4, 0, 0)),
        358 => Some((10, 31, 0, 0)),
        406 => Some((10, 21, 0, 0)),
        _ => None,
    };
    if authoritative {
        match random_bounds {
            Some((min0, max0, min1, max1)) => {
                if random_0 < min0 || random_0 >= max0
                    || (projectile_type == 206
                        && (random_1 < min1 || random_1 >= max1))
                {
                    return Err(-3);
                }
            }
            None if random_0 != -1 || random_1 != -1 => return Err(-3),
            None => {}
        }
    }
    if projectile_type == 249 {
        if frame_random < 0 || frame_random >= 5 {
            return Err(-3);
        }
    } else if frame_random != -1 {
        return Err(-3);
    }

    let mut next = current;
    let mut p = next.record;
    p.position_x = input.x - p.width as f32 * 0.5;
    p.position_y = input.y - p.height as f32 * 0.5;
    p.owner = input.owner;
    p.velocity_x = input.speed_x;
    p.velocity_y = input.speed_y;
    p.damage = input.damage;
    p.knock_back = input.knock_back;
    p.gfx_off_y = 0.0;
    p.step_speed = 1.0;
    p.wet = if p.flags_0 & (1 << 17) != 0 { 0 } else { input.wet };
    p.honey_wet = input.honey_wet;
    p.shimmer_wet = input.shimmer_wet;
    if input.source_tag_effect_type >= 0 {
        p.tag_effect_type = input.source_tag_effect_type;
    }
    p.bonus_tag_damage = p
        .bonus_tag_damage
        .wrapping_add(input.source_bonus_tag_damage);
    p.armor_penetration = p
        .armor_penetration
        .wrapping_add(input.source_armor_penetration);
    p.bonus_crit_chance = p
        .bonus_crit_chance
        .wrapping_add(input.source_bonus_crit_chance);
    p.banner_id = input.banner_id;
    p.minion_spawn_info_present = input.source_minion_info;

    if p.ai_style == 1 {
        while p.velocity_x >= 16.0
            || p.velocity_x <= -16.0
            || p.velocity_y >= 16.0
            || p.velocity_y < -16.0
        {
            p.velocity_x *= 0.97;
            p.velocity_y *= 0.97;
        }
    }
    if authoritative {
        match projectile_type {
            206 => {
                p.ai[0] = random_0 as f32 * 0.0005;
                p.ai[1] = random_1 as f32 * 0.0005;
            }
            335 => p.ai[1] = random_0 as f32,
            358 | 406 => p.ai[1] = random_0 as f32 * 0.1,
            _ => p.ai = input.ai,
        }
    }
    if projectile_type == 434 {
        p.ai[0] = p.position_x;
        p.ai[1] = p.position_y;
    }
    if authoritative {
        if input.copy_owner_cooldowns != 0 {
            let mut immunity = next.aux.local_npc_immunity;
            for (target, &source) in immunity.iter_mut().zip(owner_cooldowns.unwrap()) {
                if source > 0 {
                    *target = source;
                }
            }
            next.aux.local_npc_immunity = immunity;
        }
        p.time_left = match projectile_type {
            779 | 783 | 862 | 863 | 684 => 60,
            706 => 120,
            28 | 1077 | 516 | 519 | 30 | 517 | 37 | 773 | 75 | 133 | 136 | 139
            | 142 | 397 | 588 | 777 | 781 | 794 | 797 | 800 | 785 | 788 | 791 | 903
            | 904 | 905 | 906 | 910 | 911 => 180,
            1086 | 1087 | 29 | 470 | 637 | 443 | 1110 => 300,
            419 | 420 | 421 | 422 | 681 => 600,
            _ => p.time_left,
        };
        if projectile_type == 680 && input.owner_set_squire_t2 != 0 {
            p.penetrate = 7;
        }
    }
    if projectile_type == 249 {
        p.frame = frame_random;
    }
    next.record = finalize_record(p);
    Ok(next)
}

#[no_mangle]
pub extern "C" fn trs_projectile_layout(record_size: *mut i32, aux_size: *mut i32) -> i32 {
    if record_size.is_null() || aux_size.is_null() {
        return -1;
    }
    unsafe {
        *record_size = std::mem::size_of::<ProjectileRecord>() as i32;
        *aux_size = std::mem::size_of::<ProjectileAux>() as i32;
    }
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_import_all(
    records: *const ProjectileRecord,
    aux: *const ProjectileAux,
    generations: *const i32,
    key_to_index: *const i32,
    count: i32,
) -> i32 {
    if !valid_count(count)
        || records.is_null()
        || aux.is_null()
        || generations.is_null()
        || key_to_index.is_null()
    {
        return -1;
    }
    let records = unsafe { std::slice::from_raw_parts(records, SLOTS) };
    let aux = unsafe { std::slice::from_raw_parts(aux, SLOTS) };
    let generations = unsafe { std::slice::from_raw_parts(generations, SLOTS) };
    let keys = unsafe { std::slice::from_raw_parts(key_to_index, 256 * SLOTS) };
    if records.iter().any(|record| {
        let trail_length = record.trail_length;
        trail_length < 0 || trail_length > TRAIL_SLOTS as i32
    }) {
        return -2;
    }
    let mut next = Store::default();
    for i in 0..SLOTS {
        next.slots[i] = Slot {
            record: records[i],
            aux: aux[i],
        };
        next.generations[i] = generations[i];
    }
    next.key_to_index.copy_from_slice(keys);
    with_store(|store| {
        next.static_immunity = std::mem::take(&mut store.static_immunity);
        *store = next;
    });
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_export_all(
    records: *mut ProjectileRecord,
    aux: *mut ProjectileAux,
    generations: *mut i32,
    key_to_index: *mut i32,
    count: i32,
) -> i32 {
    if !valid_count(count)
        || records.is_null()
        || aux.is_null()
        || generations.is_null()
        || key_to_index.is_null()
    {
        return -1;
    }
    with_store(|store| unsafe {
        for i in 0..SLOTS {
            *records.add(i) = store.slots[i].record;
            *aux.add(i) = store.slots[i].aux;
            *generations.add(i) = store.generations[i];
        }
        std::ptr::copy_nonoverlapping(store.key_to_index.as_ptr(), key_to_index, 256 * SLOTS);
    });
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_import_static_immunity(values: *const u32, count: i32) -> i32 {
    if count < 0 || (count > 0 && values.is_null()) {
        return -1;
    }
    let values = unsafe { std::slice::from_raw_parts(values, count as usize) };
    with_store(|store| store.static_immunity = values.to_vec());
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_export_static_immunity(
    values: *mut u32,
    capacity: i32,
    required: *mut i32,
) -> i32 {
    if capacity < 0 || required.is_null() || (capacity > 0 && values.is_null()) {
        return -1;
    }
    with_store(|store| {
        unsafe { *required = store.static_immunity.len() as i32 };
        if capacity < store.static_immunity.len() as i32 {
            return 1;
        }
        if !store.static_immunity.is_empty() {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    store.static_immunity.as_ptr(),
                    values,
                    store.static_immunity.len(),
                )
            };
        }
        0
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_clear_all() -> i32 {
    with_store(|store| {
        let Some(blank) = blank_projectile() else {
            return -1;
        };
        let sentinel = store.slots[ACTIVE_SLOTS];
        let static_immunity = std::mem::take(&mut store.static_immunity);
        *store = Store::default();
        for i in 0..ACTIVE_SLOTS {
            store.slots[i] = blank;
            store.slots[i].record.who_am_i = i as i32;
        }
        // ClearAll deliberately does not replace Main.projectile[1000].
        store.slots[ACTIVE_SLOTS] = sentinel;
        store.static_immunity = static_immunity;
        0
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_find_oldest() -> i32 {
    with_store(|store| {
        let mut result = ACTIVE_SLOTS;
        let mut oldest = 9_999_999i32;
        for i in 0..ACTIVE_SLOTS {
            let p = store.slots[i].record;
            let net_important = p.flags_0 & 1 != 0;
            if !net_important && p.time_left < oldest {
                result = i;
                oldest = p.time_left;
            }
        }
        result as i32
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_allocate(spawner: i32, key: u32, output_index: *mut i32) -> i32 {
    if !(0..=255).contains(&spawner) || output_index.is_null() {
        return -1;
    }
    with_store(|store| {
        let mut index = (0..ACTIVE_SLOTS)
            .find(|&i| store.slots[i].record.active == 0)
            .unwrap_or_else(|| {
                let mut result = ACTIVE_SLOTS;
                let mut oldest = 9_999_999i32;
                for i in 0..ACTIVE_SLOTS {
                    let p = store.slots[i].record;
                    if p.flags_0 & 1 == 0 && p.time_left < oldest {
                        result = i;
                        oldest = p.time_left;
                    }
                }
                result
            });
        if index >= ACTIVE_SLOTS {
            index = ACTIVE_SLOTS;
        }
        let actual_key = if key == 0 {
            store.generations[index] = store.generations[index].wrapping_add(1);
            pack_key(spawner, index, store.generations[index])
        } else {
            key
        };
        let (owner, key_index) = unpack_key(actual_key);
        if owner >= 256 || key_index >= SLOTS {
            return -2;
        }
        store.slots[index] = Slot::default();
        store.slots[index].record.present = 1;
        store.slots[index].record.who_am_i = index as i32;
        store.slots[index].record.key = actual_key;
        store.key_to_index[owner * SLOTS + key_index] = index as i32;
        unsafe { *output_index = index as i32 };
        0
    })
}

/// Transactional implementation of NewProjectileSetup. `draws` contains the already-recorded
/// `Next(candidate_count)` results used only when randomized slot selection is enabled.
#[no_mangle]
pub extern "C" fn trs_projectile_setup(
    spawner: i32,
    key: u32,
    no_pooling: u8,
    randomize_slots: u8,
    draws: *const i32,
    draw_count: i32,
    output_index: *mut i32,
    output_draws_used: *mut i32,
) -> i32 {
    if !(0..=255).contains(&spawner)
        || no_pooling > 1
        || randomize_slots > 1
        || draw_count < 0
        || (draw_count > 0 && draws.is_null())
        || output_index.is_null()
        || output_draws_used.is_null()
    {
        return -1;
    }
    let draws = unsafe { std::slice::from_raw_parts(draws, draw_count as usize) };
    with_store(|store| {
        let mut next = store.clone();
        let mut index = ACTIVE_SLOTS;
        let mut candidates = 0i32;
        let mut used = 0usize;
        for i in 0..ACTIVE_SLOTS {
            if next.slots[i].record.active != 0 {
                continue;
            }
            if randomize_slots == 0 {
                index = i;
                break;
            }
            candidates += 1;
            if used >= draws.len() || !(0..candidates).contains(&draws[used]) {
                return -2;
            }
            if draws[used] == 0 {
                index = i;
            }
            used += 1;
        }
        if index == ACTIVE_SLOTS {
            let mut oldest = 9_999_999i32;
            for i in 0..ACTIVE_SLOTS {
                let p = next.slots[i].record;
                if p.flags_0 & 1 == 0 && p.time_left < oldest {
                    index = i;
                    oldest = p.time_left;
                }
            }
        }
        if index >= ACTIVE_SLOTS {
            index = ACTIVE_SLOTS;
        }
        if no_pooling != 0 {
            let Some(blank) = blank_projectile() else {
                return -3;
            };
            next.slots[index] = blank;
            next.slots[index].record.present = 1;
        }
        let actual_key = if key == 0 {
            next.generations[index] = next.generations[index].wrapping_add(1);
            pack_key(spawner, index, next.generations[index])
        } else {
            key
        };
        let (owner, key_index) = unpack_key(actual_key);
        next.slots[index].record.key = actual_key;
        next.slots[index].record.who_am_i = index as i32;
        next.key_to_index[owner * SLOTS + key_index] = index as i32;
        *store = next;
        unsafe {
            *output_index = index as i32;
            *output_draws_used = used as i32;
        }
        0
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_lookup(key: u32, output_index: *mut i32) -> i32 {
    if output_index.is_null() {
        return -1;
    }
    let (spawner, index) = unpack_key(key);
    if index >= SLOTS {
        return -1;
    }
    with_store(|store| {
        let slot = store.key_to_index[spawner * SLOTS + index];
        if slot < 0 || slot as usize >= SLOTS || store.slots[slot as usize].record.key != key {
            return 0;
        }
        unsafe { *output_index = slot };
        1
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_set_defaults_detached(
    current_record: *const ProjectileRecord,
    current_aux: *const ProjectileAux,
    projectile_type: i32,
    random_draw: i32,
    correct_slope_collision: u8,
    output_record: *mut ProjectileRecord,
    output_aux: *mut ProjectileAux,
) -> i32 {
    if current_record.is_null()
        || current_aux.is_null()
        || output_record.is_null()
        || output_aux.is_null()
    {
        return -1;
    }
    let current = unsafe {
        Slot {
            record: std::ptr::read_unaligned(current_record),
            aux: std::ptr::read_unaligned(current_aux),
        }
    };
    match apply_defaults(current, projectile_type, random_draw, correct_slope_collision) {
        Ok(next) => {
            unsafe {
                std::ptr::write_unaligned(output_record, next.record);
                std::ptr::write_unaligned(output_aux, next.aux);
            }
            0
        }
        Err(status) => status,
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_set_defaults_slot(
    slot: i32,
    projectile_type: i32,
    random_draw: i32,
    correct_slope_collision: u8,
) -> i32 {
    if !(0..SLOTS as i32).contains(&slot) {
        return -1;
    }
    with_store(|store| {
        let current = store.slots[slot as usize];
        match apply_defaults(current, projectile_type, random_draw, correct_slope_collision) {
            Ok(next) => {
                store.slots[slot as usize] = next;
                0
            }
            Err(status) => status,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_projectile_transform_slot(slot: i32, projectile_type: i32) -> i32 {
    if !(0..SLOTS as i32).contains(&slot) || !(0..PROJECTILE_TYPES as i32).contains(&projectile_type) {
        return -1;
    }
    with_store(|store| store.slots[slot as usize].record.projectile_type = projectile_type);
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_transform_detached(
    current: *const ProjectileRecord,
    projectile_type: i32,
    output: *mut ProjectileRecord,
) -> i32 {
    if current.is_null()
        || output.is_null()
        || !(0..PROJECTILE_TYPES as i32).contains(&projectile_type)
    {
        return -1;
    }
    let mut record = unsafe { std::ptr::read_unaligned(current) };
    record.projectile_type = projectile_type;
    unsafe { std::ptr::write_unaligned(output, record) };
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_finalize_detached(
    current: *const ProjectileRecord,
    output: *mut ProjectileRecord,
) -> i32 {
    if current.is_null() || output.is_null() {
        return -1;
    }
    let record = unsafe { std::ptr::read_unaligned(current) };
    unsafe { std::ptr::write_unaligned(output, finalize_record(record)) };
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_finalize_slot(slot: i32) -> i32 {
    if !(0..SLOTS as i32).contains(&slot) {
        return -1;
    }
    with_store(|store| {
        store.slots[slot as usize].record = finalize_record(store.slots[slot as usize].record)
    });
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_spawn_initialize_detached(
    current_record: *const ProjectileRecord,
    current_aux: *const ProjectileAux,
    input: *const SpawnInputs,
    owner_cooldowns: *const i32,
    owner_cooldown_count: i32,
    output_record: *mut ProjectileRecord,
    output_aux: *mut ProjectileAux,
) -> i32 {
    if current_record.is_null()
        || current_aux.is_null()
        || input.is_null()
        || output_record.is_null()
        || output_aux.is_null()
        || owner_cooldown_count < 0
        || (owner_cooldown_count > 0 && owner_cooldowns.is_null())
    {
        return -1;
    }
    let current = unsafe {
        Slot {
            record: std::ptr::read_unaligned(current_record),
            aux: std::ptr::read_unaligned(current_aux),
        }
    };
    let input = unsafe { std::ptr::read_unaligned(input) };
    let cooldowns = if owner_cooldown_count == 0 {
        None
    } else {
        Some(unsafe {
            std::slice::from_raw_parts(owner_cooldowns, owner_cooldown_count as usize)
        })
    };
    match spawn_initialize(current, input, cooldowns) {
        Ok(next) => {
            unsafe {
                std::ptr::write_unaligned(output_record, next.record);
                std::ptr::write_unaligned(output_aux, next.aux);
            }
            0
        }
        Err(status) => status,
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_spawn_initialize_slot(
    slot: i32,
    input: *const SpawnInputs,
    owner_cooldowns: *const i32,
    owner_cooldown_count: i32,
) -> i32 {
    if !(0..SLOTS as i32).contains(&slot)
        || input.is_null()
        || owner_cooldown_count < 0
        || (owner_cooldown_count > 0 && owner_cooldowns.is_null())
    {
        return -1;
    }
    let input = unsafe { std::ptr::read_unaligned(input) };
    let cooldowns = if owner_cooldown_count == 0 {
        None
    } else {
        Some(unsafe {
            std::slice::from_raw_parts(owner_cooldowns, owner_cooldown_count as usize)
        })
    };
    with_store(|store| match spawn_initialize(store.slots[slot as usize], input, cooldowns) {
        Ok(next) => {
            store.slots[slot as usize] = next;
            0
        }
        Err(status) => status,
    })
}

fn resize_projectile_record(record: &mut ProjectileRecord, width: i32, height: i32) {
    let center_x = record.position_x + record.width as f32 * 0.5;
    let center_y = record.position_y + record.height as f32 * 0.5;
    record.width = width;
    record.height = height;
    record.position_x = center_x - width as f32 * 0.5;
    record.position_y = center_y - height as f32 * 0.5;
}

/// Pure state half of Projectile.PrepareBombToBlow. Presentation, damage and WorldGen work is
/// deliberately not performed here; the Kill pump orders those host services after this mutation.
fn prepare_bomb_to_blow(record: &mut ProjectileRecord) {
    record.flags_0 &= !(1 << 15); // tileCollide = false
    record.ai[1] = 0.0;
    record.alpha = 255;
    let projectile_type = record.projectile_type;
    if matches!(projectile_type, 28 | 37 | 516 | 519) {
        resize_projectile_record(record, 128, 128);
        record.damage = 100;
        record.knock_back = 8.0;
    } else if projectile_type == 773 {
        resize_projectile_record(record, 48, 96);
        record.damage = 100;
        record.knock_back = 8.0;
    } else if matches!(projectile_type, 29 | 470 | 637) {
        resize_projectile_record(record, 250, 250);
        record.damage = 250;
        record.knock_back = 10.0;
    } else if matches!(projectile_type, 1086 | 1087) {
        resize_projectile_record(record, 280, 280);
        record.damage = 200;
        record.knock_back = 9.0;
    } else if matches!(projectile_type, 30 | 397 | 517 | 588) {
        resize_projectile_record(record, 128, 128);
        record.knock_back = 8.0;
    } else if projectile_type == 681 {
        resize_projectile_record(record, 80, 80);
        record.knock_back = 8.0;
    } else if projectile_type == 102 {
        resize_projectile_record(record, 128, 128);
        record.damage = 40;
        record.knock_back = 8.0;
    } else if matches!(projectile_type, 779 | 783 | 862 | 863) {
        resize_projectile_record(record, 48, 48);
        record.knock_back = 8.0;
    } else if matches!(projectile_type, 133 | 134 | 135 | 136 | 137 | 138 | 338 | 339 | 930) {
        resize_projectile_record(record, 128, 128);
        record.knock_back = 8.0;
    } else if matches!(projectile_type, 793 | 794 | 795 | 796 | 797 | 798 | 808) {
        resize_projectile_record(record, 250, 250);
        record.knock_back = 12.0;
    } else if matches!(projectile_type, 776 | 777 | 778 | 780 | 781 | 782 | 803 | 804) {
        resize_projectile_record(record, 128, 128);
        record.knock_back = 12.0;
    } else if matches!(projectile_type, 784 | 785 | 786 | 787 | 788 | 789 | 790 | 791 | 792 | 799 | 800 | 801 | 805 | 806 | 807 | 810 | 903 | 904 | 905 | 906 | 910 | 911) {
        if matches!(projectile_type, 903 | 904 | 905 | 906 | 910 | 911) {
            record.damage = 100;
        }
        resize_projectile_record(record, 48, 48);
        record.knock_back = 12.0;
    } else if matches!(projectile_type, 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341) {
        resize_projectile_record(record, 200, 200);
        record.knock_back = 10.0;
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_prepare_bomb_detached(
    input: *const ProjectileRecord,
    output: *mut ProjectileRecord,
) -> i32 {
    if input.is_null() || output.is_null() {
        return -1;
    }
    let mut record = unsafe { std::ptr::read_unaligned(input) };
    prepare_bomb_to_blow(&mut record);
    unsafe { std::ptr::write_unaligned(output, record) };
    0
}

/// Stages only the state transition and ordered Damage request shared by Kill types 715-718.
/// The production Kill pump deliberately does not call this until the following slices add the
/// independently taped AI_147_Explosion service and the type-716/718 tile effects.
fn stage_ai147_explosion_damage(record: &mut ProjectileRecord) -> Result<KillCommand, i32> {
    let size = match record.projectile_type {
        715 | 716 => 128,
        717 | 718 => 240,
        _ => return Err(-10),
    };
    resize_projectile_record(record, size, size);
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_DAMAGE;
    Ok(command)
}

fn stage_ai147_explosion_service(record: &ProjectileRecord) -> Result<KillCommand, i32> {
    if !matches!(record.projectile_type, 715 | 716 | 717 | 718) {
        return Err(-10);
    }
    let expected_size = if matches!(record.projectile_type, 715 | 716) { 128 } else { 240 };
    if record.width != expected_size || record.height != expected_size {
        return Err(-11);
    }
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_AI147_EXPLOSION;
    command.ints[0] = record.projectile_type;
    command.ints[1] = record.width;
    command.ints[2] = record.height;
    command.floats[0] = record.position_x;
    command.floats[1] = record.position_y;
    command.floats[2] = record.ai[0];
    Ok(command)
}

fn stage_ai147_tile_effect(record: &ProjectileRecord, my_player: i32) -> Option<KillCommand> {
    let radius = match record.projectile_type {
        716 => 3,
        718 => 5,
        _ => return None,
    };
    if record.owner != my_player {
        return None;
    }
    let mut command = KillCommand::default();
    command.kind = KILL_COMMAND_EXPLODE_TILES;
    command.ints[0] = radius;
    command.ints[1] = record.projectile_type;
    command.floats[0] = record.position_x + record.width as f32 * 0.5;
    command.floats[1] = record.position_y + record.height as f32 * 0.5;
    Some(command)
}

fn type589_color_variant(ai: f32) -> i32 {
    if ai == 1.0 { 1 } else if ai == 2.0 { 2 } else if ai == 3.0 { 3 } else if ai == 4.0 { 4 } else { 0 }
}

/// Non-production ABI probe for bounded slice P23-001. It exposes the staged native decision for
/// differential harnesses without admitting these types to the live Kill allow-list. Invalid
/// pointers and unsupported types leave both outputs untouched.
#[no_mangle]
pub extern "C" fn trs_projectile_ai147_damage_probe(
    input: *const ProjectileRecord,
    output: *mut ProjectileRecord,
    command: *mut KillCommand,
) -> i32 {
    if input.is_null() || output.is_null() || command.is_null() {
        return -1;
    }
    let mut staged = unsafe { std::ptr::read_unaligned(input) };
    let staged_command = match stage_ai147_explosion_damage(&mut staged) {
        Ok(value) => value,
        Err(status) => return status,
    };
    unsafe {
        std::ptr::write_unaligned(output, staged);
        std::ptr::write_unaligned(command, staged_command);
    }
    0
}

/// Non-production continuation probe for P23-002. The input must be the staged record returned by
/// `trs_projectile_ai147_damage_probe`; successful output is the independently taped host-service
/// request that follows Damage. The production Kill allow-list remains unchanged.
#[no_mangle]
pub extern "C" fn trs_projectile_ai147_explosion_probe(
    input: *const ProjectileRecord,
    command: *mut KillCommand,
) -> i32 {
    if input.is_null() || command.is_null() {
        return -1;
    }
    let staged = unsafe { std::ptr::read_unaligned(input) };
    let staged_command = match stage_ai147_explosion_service(&staged) {
        Ok(value) => value,
        Err(status) => return status,
    };
    unsafe { std::ptr::write_unaligned(command, staged_command); }
    0
}

fn kill_step(
    mut state: KillPumpState,
    context: KillContext,
    host_result: Option<KillHostResult>,
) -> Result<(KillPumpState, KillCommand), i32> {
    let my_player = context.my_player;
    let net_mode = context.net_mode;
    let rainbow_npcs = context.rainbow_npcs;
    let rainbow_npc_count = context.rainbow_npc_count;
    let k23_target_npcs = context.k23_target_npcs;
    let k23_target_npc_count = context.k23_target_npc_count;
    if state.version != 1
        || my_player < 0 || my_player > 255
        || net_mode < 0 || net_mode > 2
        || context.dont_cancel_channel > 1
        || context.local_player_active > 1
        || context.local_player_dead > 1
        || context.local_player_creative_god_mode > 1
        || context.get_good_world > 1
        || context.rockets_skip_damage_for_players > 1
        || context.owner_player_valid > 1
        || context.owner_set_apprentice_t3 > 1
        || context.local_player_rect_valid > 1
        || context.expert_mode > 1
        || context.projectile_is_pet > 1
        || context.owner_mount_ability_active > 1
        || context.remix_world > 1
        || context.item_id_count < 0
        || !(0..=200).contains(&rainbow_npc_count)
        || (rainbow_npc_count != 0 && rainbow_npcs.is_null())
        || !(0..=200).contains(&k23_target_npc_count)
        || (k23_target_npc_count != 0 && k23_target_npcs.is_null())
        || context.k23_target_projectile_count < 0
        || context.k23_target_projectile_count > K23_PROJECTILE_SLOTS
        || (context.k23_target_projectile_count != 0 && context.k23_target_projectiles.is_null())
        || context.let_projectiles_aim_at_target_dummies > 1
    {
        return Err(-2);
    }
    let waiting = state.waiting_command;
    if waiting != KILL_COMMAND_DONE {
        let result = host_result.ok_or(-3)?;
        if result.status != 0 {
            return Err(-4);
        }
        if waiting == KILL_COMMAND_DAMAGE || waiting == KILL_COMMAND_SELF_HURT || waiting == KILL_COMMAND_LIGHTNING_PREPARE {
            if result.has_projectile_delta != 1 {
                return Err(-5);
            }
            state.record = result.record;
            state.aux = result.aux;
            if waiting == KILL_COMMAND_LIGHTNING_PREPARE {
                state.host_ints[0] = result.ints[0];
            }
        } else if waiting == KILL_COMMAND_ACORN_PROBE {
            if result.has_projectile_delta != 0 || !matches!(result.ints[0], 0 | 1) {
                return Err(-5);
            }
            state.host_ints = result.ints;
        } else if waiting == KILL_COMMAND_CRACKED_PROBE {
            if result.has_projectile_delta != 0
                || !matches!(result.ints[0], 0 | 1)
                || !matches!(result.ints[1], -1 | 0 | 1)
                || !matches!(result.ints[2], 0 | 1)
                || result.ints[2] > result.ints[0]
            {
                return Err(-5);
            }
            state.host_ints = result.ints;
        } else if waiting == KILL_COMMAND_FALLING_PROBE {
            let flags = result.ints[2];
            if result.has_projectile_delta != 0 || !(0..=15).contains(&flags) {
                return Err(-5);
            }
            let Some((mut tile, mut item)) = falling_tile_payload(state.record.projectile_type, state.record.ai[0]) else {
                return Err(-5);
            };
            if state.record.projectile_type == 31 && result.ints[2] & 4 != 0 {
                item = 169;
            }
            if state.record.projectile_type == 109 && result.ints[2] & 8 != 0 {
                tile = -1;
                item = 593;
            }
            state.tile_ints = [result.ints[0], result.ints[1], tile, item];
            state.tile_flags = flags as u8;
        } else if waiting == KILL_COMMAND_K23_RNG_RANGE {
            let min = state.tile_ints[0];
            let max = state.tile_ints[1];
            let slot = state.tile_ints[2];
            if result.has_projectile_delta != 0
                || min >= max
                || !(0..=3).contains(&slot)
                || result.ints[0] < min
                || result.ints[0] >= max
            {
                return Err(-5);
            }
            state.host_ints[slot as usize] = result.ints[0];
        } else if waiting == KILL_COMMAND_K23_INDEXED_SPAWN {
            if result.has_projectile_delta != 0 || result.ints[0] < 0 || result.ints[0] >= K23_PROJECTILE_SLOTS {
                return Err(-5);
            }
            state.host_ints[0] = result.ints[0];
        } else if waiting == KILL_COMMAND_K23_TRACKED_SOUND {
            if result.has_projectile_delta != 0 {
                return Err(-5);
            }
            state.host_ints[1] = result.ints[0];
        } else if waiting == KILL_COMMAND_FALLING_PLACE {
            if result.has_projectile_delta != 0
                || !matches!(result.ints[0], 0 | 1)
                || !matches!(result.ints[1], 0 | 1)
                || result.ints[2] < 0
                || !matches!(result.ints[3], 0 | 1)
            {
                return Err(-5);
            }
            state.host_ints = result.ints;
        } else if result.has_projectile_delta != 0 {
            return Err(-5);
        }
        if waiting == KILL_COMMAND_BOBBER_REWARD {
            state.record.ai[1] = 0.0;
        }
        state.waiting_command = KILL_COMMAND_DONE;
    } else if host_result.is_some() {
        return Err(-3);
    }

    loop {
        match state.phase {
            0 => {
                if state.record.active == 0 {
                    state.phase = 4;
                    return Ok((state, KillCommand::default()));
                }
                // Reject before any command or staged mutation can escape.
                if !matches!(state.record.projectile_type, 2 | 3 | 4 | 5 | 9 | 12 | 14 | 15 | 16 | 17 | 20 | 21 | 24 | 27 | 31 | 34 | 36 | 38 | 39 | 40 | 41 | 42 | 44 | 45 | 48 | 51 | 54 | 55 | 56 | 65 | 67 | 68 | 69 | 70 | 71 | 76 | 77 | 78 | 79 | 80 | 82 | 83 | 84 | 88 | 95 | 96 | 100 | 102 | 103 | 104 | 109 | 110 | 114 | 115 | 116 | 121 | 122 | 123 | 124 | 125 | 126 | 132 | 155 | 156 | 157 | 162 | 167 | 168 | 169 | 170 | 172 | 173 | 174 | 176 | 179 | 180 | 183 | 207 | 240 | 241 | 242 | 246 | 248 | 253 | 257 | 259 | 267 | 278 | 279 | 281 | 282 | 283 | 284 | 285 | 286 | 287 | 299 | 302 | 306 | 312 | 321 | 325 | 330 | 348 | 350 | 354 | 357 | 360 | 361 | 362 | 363 | 364 | 365 | 366 | 370 | 371 | 374 | 376 | 381 | 382 | 389 | 405 | 410 | 411 | 412 | 413 | 414 | 415 | 416 | 417 | 418 | 435 | 436 | 437 | 438 | 440 | 441 | 442 | 444 | 448 | 449 | 452 | 453 | 454 | 459 | 462 | 467 | 468 | 469 | 471 | 472 | 474 | 477 | 478 | 479 | 483 | 484 | 485 | 495 | 497 | 498 | 501 | 503 | 514 | 520 | 521 | 522 | 523 | 532 | 567 | 568 | 576 | 577 | 583 | 584 | 592 | 593 | 594 | 597 | 599 | 605 | 606 | 621 | 622 | 629 | 638 | 639 | 640 | 660 | 669 | 682 | 684 | 709 | 711 | 712 | 719 | 732 | 736 | 737 | 738 | 760 | 761 | 762 | 775 | 812 | 861 | 876 | 909 | 931 | 932 | 936 | 955 | 968 | 981 | 985 | 986 | 987 | 988 | 989 | 990 | 991 | 992 | 993 | 1006 | 1023 | 1039 | 1047 | 1080 | 1081 | 1091 | 1099 | 1111 | 1117 | 1122) {
                if !matches!(state.record.projectile_type, -1 | 1 | 6 | 7 | 8 | 10 | 28 | 29 | 30 | 37 | 75 | 81 | 89 | 91 | 92 | 93 | 98 | 99 | 102 | 108 | 117 | 118 | 119 | 120 | 128 | 133 | 134 | 135 | 136 | 137 | 138 | 139 | 140 | 141 | 142 | 143 | 144 | 158 | 159 | 160 | 161 | 164 | 166 | 171 | 177 | 178 | 181 | 184 | 189 | 191 | 192 | 193 | 194 | 195 | 206 | 225 | 227 | 229 | 237 | 239 | 243 | 245 | 249 | 255 | 260 | 261 | 263 | 264 | 265 | 270 | 275 | 276 | 289 | 290 | 291 | 294 | 295 | 303 | 304 | 308 | 309 | 311 | 316 | 318 | 323 | 335 | 336 | 337 | 338 | 339 | 340 | 341 | 343 | 344 | 345 | 346 | 349 | 355 | 358 | 359 | 377 | 378 | 379 | 384 | 385 | 386 | 397 | 399 | 406 | 408 | 424 | 425 | 426 | 433 | 470 | 475 | 478 | 502 | 505 | 506 | 507 | 508 | 510 | 516 | 517 | 519 | 539 | 566 | 572 | 581 | 585 | 587 | 588 | 589 | 590 | 596 | 598 | 601 | 608 | 614 | 616 | 617 | 618 | 619 | 620 | 625 | 626 | 627 | 628 | 631 | 634 | 635 | 636 | 637 | 641 | 643 | 644 | 645 | 651 | 655 | 658 | 659 | 661 | 662 | 664 | 666 | 668 | 671 | 675 | 676 | 680 | 681 | 685 | 686 | 704 | 706 | 710 | 715 | 716 | 717 | 718 | 723 | 724 | 725 | 726 | 727 | 728 | 729 | 731 | 756 | 763 | 772 | 773 | 776 | 777 | 778 | 779 | 780 | 781 | 782 | 783 | 784 | 785 | 786 | 787 | 788 | 789 | 790 | 791 | 792 | 793 | 794 | 795 | 796 | 797 | 798 | 799 | 800 | 801 | 803 | 804 | 805 | 806 | 807 | 808 | 809 | 810 | 811 | 814 | 818 | 819 | 836 | 837 | 856 | 862 | 863 | 868 | 869 | 873 | 903 | 904 | 905 | 906 | 907 | 910 | 911 | 920 | 921 | 926 | 928 | 930 | 937 | 949 | 961 | 962 | 967 | 969 | 971 | 980 | 996 | 1002 | 1005 | 1012 | 1013 | 1014 | 1020 | 1021 | 1024 | 1026 | 1036 | 1037 | 1038 | 1042 | 1048 | 1049 | 1053 | 1054 | 1055 | 1057 | 1073 | 1077 | 1078 | 1084 | 1085 | 1086 | 1087 | 1088 | 1092 | 1097 | 1098 | 1105 | 1115 | 1116 | 1120 | 1123 | 1124 | 1133 | 1134) {
                    return Err(-10);
                }
                }
                state.original_position_x = state.record.position_x;
                state.original_position_y = state.record.position_y;
                state.original_time_left = state.record.time_left;
                state.record.time_left = 0;
                state.phase = 1;
                if state.record.owner == my_player && context.dont_cancel_channel == 0 {
                    state.waiting_command = KILL_COMMAND_CANCEL_CHANNEL;
                    let mut command = KillCommand::default();
                    command.kind = KILL_COMMAND_CANCEL_CHANNEL;
                    command.ints[0] = state.record.owner;
                    command.ints[1] = state.record.who_am_i;
                    return Ok((state, command));
                }
            }
            1 => {
                // Generic arrow equipment state precedes every type-specific Kill branch.
                if state.generic_steps & 1 == 0 {
                    state.generic_steps |= 1;
                    let seraph = state.record.ai_style == 1
                        && state.record.ai[2].to_bits() & (1 << 3) != 0;
                    if seraph {
                        state.waiting_command = KILL_COMMAND_SERAPH_DEATH;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_SERAPH_DEATH;
                        command.ints[0] = state.record.owner;
                        command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                        command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                        return Ok((state, command));
                    }
                }
                if state.record.projectile_type == 472 {
                    if state.effect_step == 0 && net_mode != 1 && context.get_good_world == 1 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_SPAWN_WEBS;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_SPAWN_WEBS;
                        command.ints[0] = 472;
                        command.ints[1] = state.record.owner;
                        command.floats[0] = state.record.position_x;
                        command.floats[1] = state.record.position_y;
                        return Ok((state, command));
                    }
                    if state.effect_step <= 1 {
                        state.effect_step = 2;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        return Ok((state, k23_command(KILL_COMMAND_VISUAL_RECIPE, 217, 472)));
                    }
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 1091 | 1117 | 1122) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_LIGHTNING_PREPARE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LIGHTNING_PREPARE;
                            command.ints[0] = state.record.projectile_type;
                            command.ints[1] = state.record.owner;
                            command.floats[0] = state.record.ai[2];
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 if state.record.projectile_type == 1117 && state.record.local_ai[0] == 3.0 && state.record.owner == my_player => {
                            state.effect_step = 3;
                            state.waiting_command = KILL_COMMAND_SELF_HURT;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_SELF_HURT;
                            return Ok((state, command));
                        }
                        2 | 3 => {
                            state.record.custom_hitbox_present = 0;
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_LIGHTNING_CLEAR;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LIGHTNING_CLEAR;
                            command.ints[0] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        4 if state.record.projectile_type == 1091 && state.record.owner == my_player && state.host_ints[0] == 1 => {
                            state.effect_step = 5;
                            state.waiting_command = KILL_COMMAND_LIGHTNING_TREE_CHILDREN;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LIGHTNING_TREE_CHILDREN;
                            command.ints[0] = state.record.damage;
                            command.ints[1] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            return Ok((state, command));
                        }
                        4 | 5 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 1080 {
                    match state.effect_step {
                        0 => {
                            let x = state.record.position_x as i32;
                            let y = state.record.position_y as i32;
                            let right = x.wrapping_add(state.record.width);
                            let bottom = y.wrapping_add(state.record.height);
                            let player_right = context.local_player_rect_x.wrapping_add(context.local_player_rect_width);
                            let player_bottom = context.local_player_rect_y.wrapping_add(context.local_player_rect_height);
                            let intersects = x < player_right && right > context.local_player_rect_x && y < player_bottom && bottom > context.local_player_rect_y;
                            state.effect_step = 1;
                            if net_mode != 2 && context.local_player_dead == 0 && context.local_player_rect_valid == 1 && intersects {
                                state.waiting_command = KILL_COMMAND_PLAYER_BUFF;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_PLAYER_BUFF;
                                command.ints[0] = my_player;
                                command.ints[1] = 120;
                                command.ints[2] = 600;
                                return Ok((state, command));
                            }
                            continue;
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 191;
                            command.ints[1] = 1080;
                            return Ok((state, command));
                        }
                        2 => {
                            state.record.active = 0;
                            state.phase = 4;
                            return Ok((state, KillCommand::default()));
                        }
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 79 | 16 | 34) {
                    match state.effect_step {
                        0 => {
                            state.host_ints[1] = state.record.width;
                            state.host_ints[2] = state.record.height;
                            let size = if state.record.projectile_type == 34 { 96 } else { 128 };
                            resize_projectile_record(&mut state.record, size, size);
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            let width = state.host_ints[1];
                            let height = state.host_ints[2];
                            resize_projectile_record(&mut state.record, width, height);
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = match state.record.projectile_type { 79 => 192, 16 => 193, _ => 194 };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 985 | 932 | 931 | 1039 | 1047) {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = match state.record.projectile_type { 985 => 195, 932 => 196, 931 | 1039 => 197, _ => 198 };
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                // P23-033: the remaining K02/K03 roots. Presentation is replayed by the host from
                // the preserved C# bodies, while every source-projectile mutation and every decision
                // about which managed entity service runs remains in this native state machine.
                let k23_type = state.record.projectile_type;
                if k23_type != 472 && (k23_visual_recipe(k23_type).is_some()
                    || matches!(k23_type, 629 | 567 | 568 | 453 | 441)) {
                    match k23_type {
                        567 | 568 => match state.effect_step {
                            0 if state.record.owner == my_player && state.record.ai[1] == 0.0 => {
                                state.effect_step = 10;
                                let command = k23_rng_range_command(&mut state, -100, 101, 0);
                                return Ok((state, command));
                            }
                            0 => state.phase = 2,
                            10 => {
                                state.effect_step = 11;
                                let command = k23_rng_range_command(&mut state, -100, 101, 1);
                                return Ok((state, command));
                            }
                            11 => {
                                state.effect_step = 12;
                                let command = k23_rng_range_command(&mut state, 569, 572, 2);
                                return Ok((state, command));
                            }
                            12 => {
                                let (velocity_x, velocity_y) = xna_normalized_scaled(state.host_ints[0], state.host_ints[1], 0.3);
                                state.effect_step = 13;
                                state.waiting_command = KILL_COMMAND_K23_EXACT_SPAWN;
                                let command = k23_exact_spawn_command(
                                    &state.record,
                                    state.host_ints[2],
                                    state.record.damage,
                                    velocity_x,
                                    velocity_y,
                                    0.0,
                                    state.record.position_x + state.record.width as f32 * 0.5,
                                    state.record.position_y + state.record.height as f32 * 0.5,
                                );
                                return Ok((state, command));
                            }
                            13 => state.phase = 2,
                            _ => return Err(-2),
                        },
                        // P23-FINAL-C4, service 1: the pillar shield decision (type 629).
                        629 => match state.effect_step {
                            0 => {
                                state.effect_step = 1;
                                if net_mode == 1 {
                                    state.phase = 2;
                                    continue;
                                }
                                let index = state.record.ai[0] as i32;
                                let (slot, value, flag) = k23_pillar_decision(&context, index)?;
                                state.waiting_command = KILL_COMMAND_K23_PILLAR_SHIELD;
                                return Ok((state, k23_pillar_command(index, slot, value, flag)));
                            }
                            _ => state.phase = 2,
                        },
                        // P23-FINAL-C4, service 6: the owner's mount ability is toggled off (type 453).
                        453 => match state.effect_step {
                            0 => {
                                state.effect_step = 1;
                                let eligible = state.record.owner != my_player && context.owner_mount_ability_active == 1;
                                if !eligible {
                                    state.phase = 2;
                                    continue;
                                }
                                state.waiting_command = KILL_COMMAND_MOUNT_ABILITY;
                                let (x, y) = (state.record.position_x, state.record.position_y);
                                return Ok((state, k23_mount_ability_command(state.record.owner, x, y)));
                            }
                            _ => state.phase = 2,
                        },
                        // P23-FINAL-C4, service 7: the owner's mount stops its ability charge (type 441).
                        441 => match state.effect_step {
                            0 => {
                                state.effect_step = 1;
                                state.waiting_command = KILL_COMMAND_MOUNT_STOP_CHARGE;
                                return Ok((state, k23_mount_stop_command(state.record.owner)));
                            }
                            _ => state.phase = 2,
                        },
                        711 => match state.effect_step {
                            0 => { state.effect_step=1; state.waiting_command=KILL_COMMAND_VISUAL_RECIPE; return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,199,k23_type))); }
                            1 if state.record.owner==my_player => { resize_projectile_record(&mut state.record,140,140); state.record.penetrate=-1; state.record.flags_0|=1<<8; state.record.local_npc_hit_cooldown=-1; state.effect_step=2; state.waiting_command=KILL_COMMAND_DAMAGE; return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0))); }
                            1 | 2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        // P23-FINAL-C4, service 11: the local player's buff on overlap, then the town NPCs in slot
                        // order, then the damage, as the source orders them (type 669).
                        669 => match state.effect_step {
                            0 => { state.effect_step=1; state.waiting_command=KILL_COMMAND_VISUAL_RECIPE; return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,200,k23_type))); }
                            1 => {
                                resize_projectile_record(&mut state.record,144,144);
                                state.effect_step=2;
                                state.k23_loop_index=0;
                                if k23_local_player_overlaps(&state.record, &context) {
                                    state.waiting_command=KILL_COMMAND_PLAYER_BUFF;
                                    return Ok((state,k23_command_with(KILL_COMMAND_PLAYER_BUFF,[my_player,25,3659,0])));
                                }
                                continue;
                            }
                            2 => {
                                if net_mode != 1 {
                                    if let Some(index) = k23_town_next(&mut state, &context)? {
                                        state.waiting_command=KILL_COMMAND_K23_NPC_BUFF;
                                        return Ok((state,k23_npc_buff_command(index)));
                                    }
                                }
                                state.effect_step=3;
                                state.waiting_command=KILL_COMMAND_DAMAGE;
                                return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));
                            }
                            _ => state.phase=2,
                        },
                        501 => match state.effect_step {
                            0 => { state.effect_step=1; state.waiting_command=KILL_COMMAND_VISUAL_RECIPE; return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,202,k23_type))); }
                            1 => { state.record.position_x-=60.0;state.record.position_y-=60.0;state.record.width=state.record.width.wrapping_add(120);state.record.height=state.record.height.wrapping_add(120);state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0))); }
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        452 => match state.effect_step {
                            0 => {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,204,k23_type)));}
                            1 => {resize_projectile_record(&mut state.record,30,30);state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        454 => match state.effect_step {
                            0 => {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,205,k23_type)));}
                            1 => {resize_projectile_record(&mut state.record,208,208);state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        467 | 468 => match state.effect_step {
                            0 => {resize_projectile_record(&mut state.record,176,176);state.effect_step=1;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            1 => {state.effect_step=2;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,if k23_type==467{206}else{207},k23_type)));}
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        483 => match state.effect_step {
                            0 if state.record.owner==my_player => {
                                state.effect_step=10;
                                let command=k23_rng_range_command(&mut state,4,8,0);
                                return Ok((state,command));
                            }
                            0 => {state.effect_step=1;continue;}
                            10 => {
                                state.k23_spawn_count=state.host_ints[0];
                                let (targets,count)=k23_service3_select_targets(&state.record,&context,state.k23_spawn_count)?;
                                state.k23_targets=targets;
                                state.k23_target_count=count;
                                state.k23_loop_index=0;
                                if count>1 {
                                    state.effect_step=11;
                                    let command=k23_rng_range_command(&mut state,0,count,1);
                                    return Ok((state,command));
                                }
                                k23_service3_average_direction(&mut state,&context)?;
                                state.effect_step=20;
                                let command=k23_rng_range_command(&mut state,8,15,1);
                                return Ok((state,command));
                            }
                            11 => {
                                state.effect_step=12;
                                let target_count=state.k23_target_count;
                                let command=k23_rng_range_command(&mut state,0,target_count,2);
                                return Ok((state,command));
                            }
                            12 if state.host_ints[1]==state.host_ints[2] => {
                                let target_count=state.k23_target_count;
                                let command=k23_rng_range_command(&mut state,0,target_count,2);
                                return Ok((state,command));
                            }
                            12 => {
                                let first=state.host_ints[1] as usize;
                                let second=state.host_ints[2] as usize;
                                let mut targets=state.k23_targets;
                                targets.swap(first,second);
                                state.k23_targets=targets;
                                state.k23_loop_index+=1;
                                if state.k23_loop_index<100 {
                                    state.effect_step=11;
                                    let target_count=state.k23_target_count;
                                    let command=k23_rng_range_command(&mut state,0,target_count,1);
                                    return Ok((state,command));
                                }
                                k23_service3_average_direction(&mut state,&context)?;
                                state.k23_loop_index=0;
                                state.effect_step=20;
                                let command=k23_rng_range_command(&mut state,8,15,1);
                                return Ok((state,command));
                            }
                            20 => {
                                state.effect_step=21;
                                let command=k23_rng_range_command(&mut state,-100,101,2);
                                return Ok((state,command));
                            }
                            21 => {
                                state.effect_step=22;
                                let command=k23_rng_range_command(&mut state,-100,101,3);
                                return Ok((state,command));
                            }
                            22 => {
                                let speed=state.host_ints[1] as f32;
                                let mut velocity=xna_normalize_f32(state.host_ints[2] as f32,state.host_ints[3] as f32);
                                if state.k23_target_count>0 {
                                    velocity=xna_normalize_f32(velocity.0+state.k23_vector_x,velocity.1+state.k23_vector_y);
                                    state.k23_target_count-=1;
                                    let index=state.k23_targets[state.k23_target_count as usize];
                                    let npcs=unsafe{std::slice::from_raw_parts(context.k23_target_npcs,context.k23_target_npc_count as usize)};
                                    let npc=npcs.get(index as usize).ok_or(-2)?;
                                    let center_x=state.record.position_x+state.record.width as f32*0.5;
                                    let center_y=state.record.position_y+state.record.height as f32*0.5;
                                    velocity=xna_normalize_f32(npc.position_x+npc.width as f32*0.5-center_x,npc.position_y+npc.height as f32*0.5-center_y);
                                }
                                velocity.0*=speed;velocity.1*=speed;
                                state.effect_step=23;
                                state.waiting_command=KILL_COMMAND_K23_EXACT_SPAWN;
                                let command=k23_exact_spawn_command(&state.record,484,(state.record.damage as f64*0.7) as i32,velocity.0,velocity.1,state.record.knock_back*0.7,state.record.position_x+state.record.width as f32*0.5,state.record.position_y+state.record.height as f32*0.5);
                                return Ok((state,command));
                            }
                            23 => {
                                state.k23_loop_index+=1;
                                if state.k23_loop_index<state.k23_spawn_count {
                                    state.effect_step=20;
                                    let command=k23_rng_range_command(&mut state,8,15,1);
                                    return Ok((state,command));
                                }
                                state.effect_step=1;continue;
                            }
                            1 => {state.effect_step=2;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,210,k23_type)));}
                            2 if state.record.owner==my_player => {state.record.position_x-=50.0;state.record.position_y-=50.0;state.record.width=state.record.width.wrapping_add(100);state.record.height=state.record.height.wrapping_add(1);state.record.penetrate=-1;state.effect_step=3;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            2 | 3 => state.phase=2,
                            _ => return Err(-2),
                        },
                        521 => match state.effect_step {
                            0 => {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,213,k23_type)));}
                            1 if state.record.owner==my_player => {
                                state.effect_step=10;
                                state.tile_ints[3]=0;
                                let command=k23_rng_range_command(&mut state,3,6,0);
                                return Ok((state,command));
                            }
                            1 => state.phase=2,
                            10 => {
                                if state.tile_ints[3]>=state.host_ints[0] {state.phase=2;continue;}
                                state.effect_step=11;
                                let command=k23_rng_range_command(&mut state,-100,101,1);
                                return Ok((state,command));
                            }
                            11 => {
                                state.effect_step=12;
                                let command=k23_rng_range_command(&mut state,-100,101,2);
                                return Ok((state,command));
                            }
                            12 if state.host_ints[1]==0&&state.host_ints[2]==0 => {
                                state.effect_step=11;
                                let command=k23_rng_range_command(&mut state,-100,101,1);
                                return Ok((state,command));
                            }
                            12 => {
                                state.effect_step=13;
                                let command=k23_rng_range_command(&mut state,70,101,3);
                                return Ok((state,command));
                            }
                            13 => {
                                let scale=state.host_ints[3] as f32*0.1;
                                let (velocity_x,velocity_y)=xna_normalized_scaled(state.host_ints[1],state.host_ints[2],scale);
                                state.effect_step=14;
                                state.waiting_command=KILL_COMMAND_K23_EXACT_SPAWN;
                                let command=k23_exact_spawn_command(
                                    &state.record,
                                    522,
                                    (state.record.damage as f64*0.8) as i32,
                                    velocity_x,
                                    velocity_y,
                                    state.record.knock_back*0.8,
                                    state.record.old_position_x+(state.record.width/2) as f32,
                                    state.record.old_position_y+(state.record.height/2) as f32,
                                );
                                return Ok((state,command));
                            }
                            14 => {state.tile_ints[3]+=1;state.effect_step=10;continue;}
                            _ => return Err(-2),
                        },
                        459 | 709 => match state.effect_step {
                            0 if state.record.scale>=1.0 => {resize_projectile_record(&mut state.record,144,144);state.effect_step=1;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            0 | 1 => {state.effect_step=2;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,215,k23_type)));}
                            // P23-FINAL-C3, service 5: owner-local 1110 selections, one 1110 spawn, then the
                            // timeLeft draw, the tracked sound and localAI[0], in the source's order.
                            2 if k23_type==709&&state.record.owner==my_player => {state.k23_loop_index=0;state.effect_step=3;continue;}
                            3 if k23_type==709 => {let command=k23_group_next(&mut state,&context,1110,3,4,KILL_COMMAND_K23_INDEXED_SPAWN)?;return Ok((state,command));}
                            4 if k23_type==709 => {state.effect_step=5;let command=k23_rng_range_command(&mut state,2,6,3);return Ok((state,command));}
                            5 if k23_type==709 => {state.effect_step=6;state.waiting_command=KILL_COMMAND_K23_SPAWN_TIME_LEFT;return Ok((state,k23_command(KILL_COMMAND_K23_SPAWN_TIME_LEFT,state.host_ints[0],30*state.host_ints[3])));}
                            6 if k23_type==709 => {let center_x=state.record.position_x+state.record.width as f32*0.5;let center_y=state.record.position_y+state.record.height as f32*0.5;state.effect_step=7;state.waiting_command=KILL_COMMAND_K23_TRACKED_SOUND;let mut command=KillCommand::default();command.kind=KILL_COMMAND_K23_TRACKED_SOUND;command.floats[0]=center_x;command.floats[1]=center_y;return Ok((state,command));}
                            7 if k23_type==709 => {state.effect_step=8;state.waiting_command=KILL_COMMAND_K23_SPAWN_LOCAL_AI;return Ok((state,k23_command(KILL_COMMAND_K23_SPAWN_LOCAL_AI,state.host_ints[0],state.host_ints[1])));}
                            8 if k23_type==709 => state.phase=2,
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        // P23-FINAL-C3, service 10: owner-local 443 selections, then one 443 spawn at the source center.
                        442 => match state.effect_step {
                            0 => {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,225,k23_type)));}
                            1 if state.record.owner==my_player => {state.k23_loop_index=0;state.effect_step=2;continue;}
                            1 | 3 => state.phase=2,
                            2 => {let command=k23_group_next(&mut state,&context,443,2,3,KILL_COMMAND_K23_EXACT_SPAWN)?;return Ok((state,command));}
                            _ => return Err(-2),
                        },
                        444 | 639 => {
                            let (recipe,service,eligible) = match k23_type {444=>(216,8,state.record.owner==my_player),_=>(218,9,state.record.owner==my_player)};
                            match state.effect_step {
                                0 => {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,recipe,k23_type)));}
                                1 if eligible => {state.effect_step=2;state.waiting_command=KILL_COMMAND_K23_SERVICE;return Ok((state,k23_command(KILL_COMMAND_K23_SERVICE,service,state.original_time_left)));}
                                1 | 2 => state.phase=2,
                                _ => return Err(-2),
                            }
                        }
                        448 => match state.effect_step {
                            0 => {resize_projectile_record(&mut state.record,112,112);state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,231,k23_type)));}
                            1 => {state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;return Ok((state,k23_command(KILL_COMMAND_DAMAGE,0,0)));}
                            2 => state.phase=2,
                            _ => return Err(-2),
                        },
                        _ => {
                            if state.effect_step==0 {
                                state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;
                                return Ok((state,k23_command(KILL_COMMAND_VISUAL_RECIPE,k23_visual_recipe(k23_type).ok_or(-2)?,k23_type)));
                            }
                            state.phase=2;
                        }
                    }
                }
                // Fishing cleanup occurs after the early special-death roots and before the later
                // type dispatch. The host only performs the selected external player/item service.
                if state.generic_steps & 2 == 0 {
                    state.generic_steps |= 2;
                    let bobber = state.record.flags_0 & (1 << 2) != 0;
                    if state.record.owner == my_player && bobber {
                        let value = state.record.ai[1];
                        let item_id_count = if context.item_id_count == 0 { 6196 } else { context.item_id_count };
                        let item = if value > 0.0 && value < item_id_count as f32 {
                            value as i32
                        } else {
                            -1
                        };
                        state.waiting_command = KILL_COMMAND_BOBBER_REWARD;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_BOBBER_REWARD;
                        command.ints[0] = state.record.owner;
                        command.ints[1] = item;
                        return Ok((state, command));
                    }
                }
                if matches!(state.record.projectile_type, 715 | 716 | 717 | 718) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 71;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            let command = stage_ai147_explosion_damage(&mut state.record)?;
                            state.waiting_command = command.kind;
                            return Ok((state, command));
                        }
                        2 => {
                            state.effect_step = 3;
                            let command = stage_ai147_explosion_service(&state.record)?;
                            state.waiting_command = command.kind;
                            return Ok((state, command));
                        }
                        3 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 424 | 425 | 426) {
                    match state.effect_step {
                        0 => {
                            let center_x = state.record.position_x + (state.record.width / 2) as f32;
                            let center_y = state.record.position_y + (state.record.height / 2) as f32;
                            let size = (128.0 * state.record.scale) as i32;
                            state.record.width = size;
                            state.record.height = size;
                            state.record.position_x = center_x - (size / 2) as f32;
                            state.record.position_y = center_y - (size / 2) as f32;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 80;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.record.local_ai[1] = -1.0;
                            state.record.max_penetrate = 0;
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 | 2 => {
                            state.effect_step = 3;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 81;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        3 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 1037 | 1049) {
                    match state.effect_step {
                        0 if state.record.owner == my_player && net_mode != 0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_PROJECTILE_NET_UPDATE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_PROJECTILE_NET_UPDATE;
                            command.ints[0] = state.record.who_am_i;
                            return Ok((state, command));
                        }
                        0 => {
                            state.effect_step = 1;
                            continue;
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 82;
                            command.ints[1] = state.record.projectile_type;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            return Ok((state, command));
                        }
                        2 => {
                            let center_x = state.record.position_x + (state.record.width / 2) as f32;
                            let center_y = state.record.position_y + (state.record.height / 2) as f32;
                            let size = (192.0 * state.record.scale) as i32;
                            state.record.width = size;
                            state.record.height = size;
                            state.record.position_x = center_x - (size / 2) as f32;
                            state.record.position_y = center_y - (size / 2) as f32;
                            let final_size = if state.record.projectile_type == 1049 { 112 } else { 64 };
                            resize_projectile_record(&mut state.record, final_size, final_size);
                            if state.record.owner == my_player {
                                state.record.local_ai[1] = -1.0;
                                state.record.max_penetrate = 0;
                                state.effect_step = 3;
                                state.waiting_command = KILL_COMMAND_DAMAGE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_DAMAGE;
                                return Ok((state, command));
                            }
                            state.effect_step = 3;
                            continue;
                        }
                        3 => {
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 83;
                            command.ints[1] = state.record.projectile_type;
                            command.ints[2] = state.record.wet as i32;
                            return Ok((state, command));
                        }
                        4 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 323 | 378 | 399 | 1097) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = match state.record.projectile_type { 399 => 84, 323 => 85, 378 => 86, 1097 => 87, _ => unreachable!() };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 if (state.record.projectile_type == 399 && state.record.owner == my_player)
                            || (state.record.projectile_type == 1097 && state.record.owner == my_player && state.record.ai[1] == 1.0) => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            command.ints[0] = state.record.projectile_type;
                            command.ints[1] = state.record.damage;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = state.record.velocity_x;
                            command.floats[3] = state.record.velocity_y;
                            command.floats[4] = state.record.knock_back;
                            command.floats[5] = state.record.ai[1];
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 270 | 837 | 265 | 355 | 304 | 263 | 261 | 928) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = match state.record.projectile_type {
                                270 | 837 => 88,
                                265 => 89,
                                355 => 90,
                                304 => 91,
                                263 => 92,
                                261 => 93,
                                928 => 94,
                                _ => unreachable!(),
                            };
                            command.ints[1] = state.record.projectile_type;
                            command.ints[2] = (state.record.projectile_type == 270 || state.record.penetrate != state.record.max_penetrate) as i32;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 229 | 239 | 245 | 264 | 206 | 225 | 227 | 120) {
                    match state.effect_step {
                        0 => {
                            let recipe = match state.record.projectile_type {
                                229 => Some(95),
                                239 | 245 | 264 if state.record.velocity_y > 0.0 => Some(96),
                                206 if state.record.alpha < 255 => Some(97),
                                225 => Some(97),
                                227 => Some(98),
                                120 => Some(99),
                                _ => None,
                            };
                            state.effect_step = 1;
                            if let Some(recipe) = recipe {
                                state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_VISUAL_RECIPE;
                                command.ints[0] = recipe;
                                command.ints[1] = state.record.projectile_type;
                                command.ints[2] = match state.record.projectile_type { 239 => 154, 245 => 114, 264 => 54, _ => 0 };
                                return Ok((state, command));
                            }
                            continue;
                        }
                        1 if state.record.projectile_type == 229 && state.record.owner == my_player => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            command.ints[0] = 229;
                            command.ints[1] = state.record.damage;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = state.record.velocity_x;
                            command.floats[3] = state.record.velocity_y;
                            command.floats[4] = state.record.knock_back;
                            command.floats[5] = state.record.ai[1];
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 181 | 189 | 566 | 178 | 289) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if matches!(state.record.projectile_type, 181 | 189 | 566) { 100 } else if state.record.projectile_type == 178 { 101 } else { 102 };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 475 | 505 | 506 | 171 | 1124 | 166 | 158 | 159 | 160 | 161) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if matches!(state.record.projectile_type, 475 | 505 | 506 | 171) {
                                103
                            } else if state.record.projectile_type == 1124 {
                                104
                            } else if state.record.projectile_type == 166 {
                                105
                            } else {
                                106
                            };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 117 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 107;
                            command.ints[1] = 117;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_LEGACY_CHILD_GROUP;
                            command.ints[0] = 117;
                            command.ints[1] = state.record.damage;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = state.record.velocity_x;
                            command.floats[3] = state.record.velocity_y;
                            command.floats[4] = state.record.knock_back;
                            command.floats[5] = state.record.ai[1];
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 191 | 192 | 193 | 194 | 1024 | 93) {
                    match state.effect_step {
                        0 if matches!(state.record.projectile_type, 1024 | 93) && context.projectile_is_pet != 0 => {
                            state.phase = 2;
                        }
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if matches!(state.record.projectile_type, 191 | 192 | 193 | 194) {
                                108
                            } else if state.record.projectile_type == 1024 {
                                109
                            } else {
                                110
                            };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 589 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 72;
                            command.ints[1] = 589;
                            command.ints[2] = type589_color_variant(state.record.ai[1]);
                            command.ints[3] = state.record.width;
                            command.ints[4] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 502 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 73;
                            command.ints[1] = 502;
                            command.ints[2] = state.record.width;
                            command.ints[3] = state.record.height;
                            command.ints[4] = state.record.trail_length;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 836 | 1092) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if state.record.projectile_type == 836 { 74 } else { 75 };
                            command.ints[1] = state.record.projectile_type;
                            command.ints[2] = state.record.width;
                            command.ints[3] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 510 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 76;
                            command.ints[1] = 510;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_TYPE510_BURST;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_TYPE510_BURST;
                            command.ints[0] = state.record.damage;
                            command.ints[1] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = state.record.old_velocity_x;
                            command.floats[3] = state.record.old_velocity_y;
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 868 | 869 | 996) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 77;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 if context.net_mode != 1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_WORLD_RANDOMIZATION;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_WORLD_RANDOMIZATION;
                            command.ints[0] = state.record.projectile_type;
                            command.ints[1] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 408 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 78;
                            command.ints[1] = 408;
                            command.ints[2] = state.record.width;
                            command.ints[3] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            command.floats[2] = state.record.velocity_x;
                            command.floats[3] = state.record.velocity_y;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 385 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 79;
                            command.ints[1] = 385;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_TYPE385_SPAWN;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_TYPE385_SPAWN;
                            if state.record.ai[1] < 1.0 {
                                command.ints[0] = 384;
                                command.ints[1] = if context.expert_mode != 0 { 25 } else { 40 };
                                command.ints[2] = state.record.owner;
                                command.floats[0] = center_x - state.record.direction as f32 * 30.0;
                                command.floats[1] = center_y - 4.0;
                                command.floats[2] = -(state.record.direction as f32) * 0.01;
                                command.floats[3] = 0.0;
                                command.floats[4] = 4.0;
                                command.floats[5] = 16.0;
                                command.floats[6] = 15.0;
                            } else {
                                let (tile_x, tile_y) = crate::tile_grid::projectile_type385_spawn_tile(center_x, center_y).map_err(|_| -11)?;
                                command.ints[0] = 386;
                                command.ints[1] = if context.expert_mode != 0 { 50 } else { 80 };
                                command.ints[2] = my_player;
                                command.floats[0] = (tile_x * 16 + 8) as f32;
                                command.floats[1] = (tile_y * 16 - 24) as f32;
                                command.floats[4] = 4.0;
                                command.floats[5] = 16.0;
                                command.floats[6] = 24.0;
                            }
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 1054 {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_SPAWN_SPIDER;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_SPAWN_SPIDER;
                        return Ok((state, command));
                    }
                }
                if matches!(state.record.projectile_type, 99 | 1013 | 727 | 1014 | 1021 | 1048 | 1053 | 1054 | 1055 | 1057) {
                    let base_step = if state.record.projectile_type == 1054 { 1 } else { 0 };
                    if state.effect_step == base_step {
                        if context.projectile_is_pet != 0 {
                            state.phase = 2;
                            continue;
                        }
                        state.effect_step = base_step + 1;
                        if state.record.owner == my_player && net_mode != 0 {
                            state.waiting_command = KILL_COMMAND_PROJECTILE_NET_UPDATE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_PROJECTILE_NET_UPDATE;
                            command.ints[0] = state.record.who_am_i;
                            return Ok((state, command));
                        }
                        continue;
                    }
                    if state.effect_step == base_step + 1 {
                        if matches!(state.record.projectile_type, 99 | 1013 | 727 | 1014 | 1021 | 1048) {
                            for _ in 0..30 {
                                state.record.velocity_x *= 1.9;
                                state.record.velocity_y *= 1.9;
                            }
                        }
                        if state.record.projectile_type == 1053 {
                            state.record.position_x += (state.record.width / 2) as f32;
                            state.record.position_y += (state.record.height / 2) as f32;
                            state.record.width = 64;
                            state.record.height = 64;
                            state.record.position_x -= (state.record.width / 2) as f32;
                            state.record.position_y -= (state.record.height / 2) as f32;
                        }
                        state.effect_step = base_step + 2;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 111;
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    if state.effect_step == base_step + 2 {
                        if state.record.projectile_type == 1053 {
                            state.record.position_x += (state.record.width / 2) as f32;
                            state.record.position_y += (state.record.height / 2) as f32;
                            state.record.width = 31;
                            state.record.height = 31;
                            state.record.position_x -= (state.record.width / 2) as f32;
                            state.record.position_y -= (state.record.height / 2) as f32;
                            state.host_ints[0] = 0;
                            state.effect_step = base_step + 3;
                            continue;
                        }
                        if matches!(state.record.projectile_type, 1014 | 1057) && state.record.owner == my_player {
                            state.effect_step = base_step + 3;
                            state.waiting_command = KILL_COMMAND_TYPE99_ITEM_DROP;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_TYPE99_ITEM_DROP;
                            command.ints[0] = if state.record.projectile_type == 1014 { 29 } else { 5523 };
                            command.ints[1] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            return Ok((state, command));
                        }
                        if state.record.projectile_type == 1048 && net_mode != 1 {
                            state.effect_step = base_step + 3;
                            state.waiting_command = KILL_COMMAND_WORLD_SPREAD;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_WORLD_SPREAD;
                            command.ints[0] = 7;
                            command.ints[1] = ((state.record.position_x + state.record.width as f32 * 0.5) / 16.0) as i32;
                            command.ints[2] = ((state.record.position_y + state.record.height as f32 * 0.5) / 16.0) as i32;
                            command.floats[0] = 2.0;
                            return Ok((state, command));
                        }
                        state.phase = 2;
                    } else if state.effect_step == base_step + 3 {
                        if state.record.projectile_type == 1053 {
                            let center_x = (state.record.position_x + state.record.width as f32 * 0.5) as i32 / 16;
                            let center_y = (state.record.position_y + state.record.height as f32 * 0.5) as i32 / 16;
                            let mut cursor = state.host_ints[0];
                            while cursor < 81 {
                                let tile_x = center_x - 4 + cursor / 9;
                                let tile_y = center_y - 4 + cursor % 9;
                                cursor += 1;
                                let dx = (center_x - tile_x) as f32;
                                let dy = (center_y - tile_y) as f32;
                                if (dx * dx + dy * dy).sqrt() < 4.0
                                    && crate::tile_grid::projectile_can_hit(
                                        state.record.position_x as i32,
                                        state.record.position_y as i32,
                                        state.record.width,
                                        state.record.height,
                                        tile_x.wrapping_mul(16),
                                        tile_y.wrapping_mul(16),
                                        16,
                                        16,
                                    )?
                                {
                                    state.host_ints[0] = cursor;
                                    state.waiting_command = KILL_COMMAND_TYPE1053_PLACE_LAVA;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_TYPE1053_PLACE_LAVA;
                                    command.ints[0] = tile_x;
                                    command.ints[1] = tile_y;
                                    command.ints[2] = 1;
                                    command.ints[3] = 255;
                                    return Ok((state, command));
                                }
                            }
                        }
                        state.phase = 2;
                    } else {
                        return Err(-2);
                    }
                }
                if matches!(state.record.projectile_type, 1005 | 763) {
                    if state.effect_step == 0 {
                        let (count, scale, recipe) = if state.record.projectile_type == 1005 {
                            (10, 1.6f32, 112)
                        } else {
                            (4, 1.9f32, 113)
                        };
                        for _ in 0..count {
                            state.record.velocity_x *= scale;
                            state.record.velocity_y *= scale;
                        }
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = recipe;
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 772 {
                    if state.effect_step == 0 {
                        for _ in 0..6 {
                            state.record.velocity_x *= 1.9;
                            state.record.velocity_y *= 1.9;
                        }
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 114;
                        command.ints[1] = 772;
                        return Ok((state, command));
                    }
                    if state.effect_step == 1 && state.record.owner == my_player {
                        state.effect_step = 2;
                        state.waiting_command = KILL_COMMAND_GEODE_DROP;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_GEODE_DROP;
                        command.ints[0] = state.record.owner;
                        command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                        command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 1078 {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        if net_mode != 1 {
                            state.waiting_command = KILL_COMMAND_TYPE1078_RANDOM_ITEM;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_TYPE1078_RANDOM_ITEM;
                            command.ints[0] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            return Ok((state, command));
                        }
                    }
                    if state.effect_step == 1 {
                        state.effect_step = 2;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 115;
                        command.ints[1] = 1078;
                        return Ok((state, command));
                    }
                    if state.effect_step == 2 {
                        state.record.position_x += (state.record.width / 2) as f32;
                        state.record.position_y += (state.record.height / 2) as f32;
                        state.record.width = (192.0f32 * state.record.scale) as i32;
                        state.record.height = (192.0f32 * state.record.scale) as i32;
                        state.record.position_x -= (state.record.width / 2) as f32;
                        state.record.position_y -= (state.record.height / 2) as f32;
                        resize_projectile_record(&mut state.record, 64, 64);
                        state.effect_step = 3;
                        if state.record.owner == my_player {
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                    }
                    if state.effect_step == 3 {
                        state.effect_step = 4;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 116;
                        command.ints[1] = 1078;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 655 {
                    if state.effect_step == 0 {
                        for _ in 0..30 {
                            state.record.velocity_x *= 1.9;
                            state.record.velocity_y *= 1.9;
                        }
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 117;
                        command.ints[1] = 655;
                        return Ok((state, command));
                    }
                    if state.effect_step == 1 && net_mode != 1 {
                        state.effect_step = 2;
                        state.waiting_command = KILL_COMMAND_TYPE655_SPAWNS;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_TYPE655_SPAWNS;
                        command.ints[0] = state.record.owner;
                        command.ints[1] = state.record.wet as i32;
                        command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                        command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 728 | 729) {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = if state.record.projectile_type == 728 { 118 } else { 119 };
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 724 | 725 | 726 | 907 | 1133) {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 120;
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 723 {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = 121;
                        command.ints[1] = 723;
                        return Ok((state, command));
                    }
                    if state.effect_step == 1 && state.record.owner == my_player && state.record.ai[2] == 1.0 {
                        state.effect_step = 2;
                        state.waiting_command = KILL_COMMAND_TYPE723_ITEM_DROP;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_TYPE723_ITEM_DROP;
                        command.ints[0] = 4143;
                        command.ints[1] = state.record.owner;
                        command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                        command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 967 | 1026 | 177) {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0] = match state.record.projectile_type { 967 => 122, 1026 => 123, _ => 124 };
                        command.ints[1] = state.record.projectile_type;
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 969 {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                        command.floats[0] = state.record.local_ai[1];
                        return Ok((state, command));
                    }
                    state.phase = 2;
                }
                if state.record.projectile_type == 1134 {
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 91 | 92) {
                    if state.effect_step == 0 {
                        state.effect_step = 1;
                        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                        let mut command = KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=125;command.ints[1]=state.record.projectile_type;return Ok((state,command));
                    }
                    if state.effect_step == 1 && state.record.owner == my_player && (state.record.projectile_type == 91 || state.record.ai[0] > 0.0) {
                        state.effect_step = 2;state.waiting_command=KILL_COMMAND_LEGACY_MAGIC_91_SPAWN;let mut command=KillCommand::default();command.kind=KILL_COMMAND_LEGACY_MAGIC_91_SPAWN;
                        command.ints[0]=state.record.projectile_type;command.ints[1]=state.record.damage;command.ints[2]=state.record.owner;
                        command.floats[0]=state.record.position_x;command.floats[1]=state.record.position_y;command.floats[2]=state.record.knock_back;command.floats[3]=state.record.ai[0];command.floats[4]=state.record.velocity_x;command.floats[5]=state.record.velocity_y;
                        return Ok((state,command));
                    }
                    state.phase=2;
                }
                if state.record.projectile_type == 89 {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=126;command.ints[1]=89;return Ok((state,command));}
                    if state.effect_step==1&&state.record.owner==my_player {state.effect_step=2;state.waiting_command=KILL_COMMAND_LEGACY_MAGIC_91_SPAWN;let mut command=KillCommand::default();command.kind=KILL_COMMAND_LEGACY_MAGIC_91_SPAWN;command.ints[0]=89;command.ints[1]=state.record.damage;command.ints[2]=state.record.owner;command.floats[0]=state.record.position_x;command.floats[1]=state.record.position_y;command.floats[2]=state.record.knock_back;command.floats[3]=state.record.ai[0];command.floats[4]=state.record.velocity_x;command.floats[5]=state.record.velocity_y;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 118 | 119 | 128 | 359 | 309 | 308) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=if matches!(state.record.projectile_type,118|119|128|359){127}else if state.record.projectile_type==309{128}else{129};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if state.record.projectile_type==1120 {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=130;command.ints[1]=1120;return Ok((state,command));}
                    if state.effect_step==1 {resize_projectile_record(&mut state.record,112,112);state.record.max_penetrate=-1;state.record.penetrate=-1;let cooldown=state.record.local_npc_hit_cooldown;let mut immunity=state.aux.local_npc_immunity;for value in immunity.iter_mut(){if *value!=cooldown{*value=0;}}state.aux.local_npc_immunity=immunity;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if state.effect_step==2 {resize_projectile_record(&mut state.record,22,22);state.phase=2;}
                }
                if matches!(state.record.projectile_type, 121 | 122 | 123 | 124 | 125 | 126 | 597) {
                    let bits=state.record.ai[0].to_bits();let aoe=(bits&(1<<3))!=0;
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=135;command.ints[1]=state.record.projectile_type;command.ints[2]=if aoe{1}else{0};command.floats[0]=state.record.ai[0];return Ok((state,command));}
                    if state.effect_step==1&&aoe {resize_projectile_record(&mut state.record,160,160);let multiplier=if (bits&((1<<7)|(1<<9)))!=0{1.0}else{let mut value=1.0f32;if (bits&(1<<4))!=0{value=value.min(0.6);}if (bits&(1<<2))!=0{value=value.min(0.8);}if (bits&(1<<5))!=0{value=value.min(0.5);}value};state.record.damage=(state.record.damage as f32*(0.35f32/multiplier)) as i32;state.record.max_penetrate=-1;state.record.penetrate=-1;state.record.knock_back*=0.35;let cooldown=state.record.local_npc_hit_cooldown;let mut immunity=state.aux.local_npc_immunity;for value in immunity.iter_mut(){if *value!=cooldown{*value=0;}}state.aux.local_npc_immunity=immunity;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if state.effect_step==1 {state.phase=2;}
                    if state.effect_step==2 {resize_projectile_record(&mut state.record,22,22);state.phase=2;}
                }
                if state.record.projectile_type==80 {
                    if state.effect_step==0&&state.record.ai[0]>=0.0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=136;command.ints[1]=80;return Ok((state,command));}
                    if state.effect_step<=1&&context.type80_tile_present!=0&&context.type80_tile_active!=0&&context.type80_tile_is_127!=0 {state.effect_step=2;state.waiting_command=KILL_COMMAND_TYPE80_KILL_TILE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_TYPE80_KILL_TILE;command.ints[0]=context.type80_tile_x;command.ints[1]=context.type80_tile_y;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 76 | 77 | 78 | 55 | 719 | 51 | 267 | 2 | 82) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=if matches!(state.record.projectile_type,76|77|78){137}else if matches!(state.record.projectile_type,55|719){138}else if matches!(state.record.projectile_type,51|267){139}else{140};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 477 | 479) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=141;command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 474 | 172 | 103 | 278 | 3 | 48 | 54 | 599 | 909 | 330 | 4 | 5) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{474=>142,172=>143,103=>144,278=>145,3|48|54|599|909=>146,330=>147,4=>148,_=>149};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 9 | 12 | 503 | 955) {
                    if state.effect_step==0 {if state.record.projectile_type==503{state.record.velocity_x/=2.0;state.record.velocity_y/=2.0;}state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=150;command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if state.record.projectile_type==281 {
                    if state.record.ai[0]==-3.0 {state.phase=2;}
                    else if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=151;command.ints[1]=281;return Ok((state,command));}
                    else if state.effect_step==1&&state.record.damage>0 {resize_projectile_record(&mut state.record,128,128);if state.record.ai[0]==-2.0{state.record.flags_0|=1<<6;}state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    else {state.phase=2;}
                }
                if matches!(state.record.projectile_type, 162 | 240) {
                    if state.record.projectile_type==162&&state.effect_step==0 {resize_projectile_record(&mut state.record,64,64);state.effect_step=1;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if (state.record.projectile_type==162&&state.effect_step==1)||(state.record.projectile_type==240&&state.effect_step==0) {state.effect_step=2;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=if state.record.projectile_type==162{152}else{153};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    if state.effect_step==2 {let size=if state.record.projectile_type==162{144}else{96};resize_projectile_record(&mut state.record,size,size);state.effect_step=3;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 14 | 20 | 36 | 83 | 84 | 88 | 100 | 104 | 110 | 180 | 207 | 242 | 257 | 259 | 279 | 282 | 284 | 285 | 287 | 302 | 357 | 389 | 576 | 577 | 876 | 968) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{282=>154,284=>155,_=>156};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 638 | 660 | 712 | 981 | 1006) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{981=>159,1006=>160,660=>161,712=>162,_=>163};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 761 | 762) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=164;command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    if state.effect_step==1&&state.record.owner==my_player&&(state.record.flags_0&(1<<3))==0 {state.effect_step=2;state.waiting_command=KILL_COMMAND_RETURN_ITEM;let mut command=KillCommand::default();command.kind=KILL_COMMAND_RETURN_ITEM;command.ints[0]=if state.record.projectile_type==761{4343}else{4344};command.ints[1]=state.record.owner;command.floats[0]=state.record.position_x+state.record.width as f32*0.5;command.floats[1]=state.record.position_y+state.record.height as f32*0.5;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 15 | 17 | 31 | 42 | 95 | 96 | 253 | 321 | 411 | 412 | 413 | 414) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{15|321=>165,253=>166,95|96=>167,17=>168,31|42=>169,_=>170};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 21 | 39 | 40 | 71 | 109 | 179 | 471 | 532 | 583 | 584 | 1111) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{109=>171,39|71|179|40=>172,21|471|532|1111=>173,583=>174,_=>175};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 24 | 27 | 38 | 41 | 44 | 45) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{24=>176,27=>177,38=>178,44|45=>179,_=>180};command.ints[1]=state.record.projectile_type;return Ok((state,command));}
                    if state.record.projectile_type==41&&state.effect_step==1&&state.record.owner==my_player {state.record.penetrate=-1;state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=64;state.record.height=64;state.record.position_x-=32.0;state.record.position_y-=32.0;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 183 | 306 | 469 | 514) {
                    let projectile_type=state.record.projectile_type;
                    if state.effect_step==0&&projectile_type!=469 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match projectile_type{514=>181,306=>182,_=>183};command.ints[1]=projectile_type;return Ok((state,command));}
                    if projectile_type==514&&state.effect_step==1&&state.record.owner==my_player {state.record.penetrate=-1;state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=112;state.record.height=112;state.record.position_x-=56.0;state.record.position_y-=56.0;state.record.ai[0]=2.0;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    let spawn_step=if projectile_type==469{0}else{1};
                    if projectile_type!=514&&state.effect_step==spawn_step&&state.record.owner==my_player {state.effect_step=spawn_step+1;state.waiting_command=KILL_COMMAND_COMPLEX_LEGACY_SPAWN;let mut command=KillCommand::default();command.kind=KILL_COMMAND_COMPLEX_LEGACY_SPAWN;command.ints[0]=projectile_type;command.ints[1]=state.record.damage;command.ints[2]=state.record.owner;command.floats[0]=state.record.position_x;command.floats[1]=state.record.position_y;command.floats[2]=state.record.old_velocity_x;command.floats[3]=state.record.old_velocity_y;command.floats[4]=state.record.knock_back;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 167 | 168 | 169 | 170 | 415 | 416 | 417 | 418) {
                    if state.record.ai_style != 34 { state.phase=2; continue; }
                    if state.effect_step==0 {
                        if state.record.owner!=my_player { state.record.time_left=60; }
                        state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;
                        let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=184;command.ints[1]=state.record.projectile_type;return Ok((state,command));
                    }
                    if state.effect_step==1 {
                        state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;
                        state.record.width=192;state.record.height=192;state.record.position_x-=96.0;state.record.position_y-=96.0;state.record.penetrate=-1;
                        state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));
                    }
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 69 | 70 | 114 | 115 | 116 | 132 | 156 | 157 | 173 | 246 | 312 | 370 | 371 | 621 | 936 | 1023) {
                    let projectile_type=state.record.projectile_type;
                    if state.effect_step==0 {
                        if projectile_type==1023 {state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=192;state.record.height=192;state.record.position_x-=96.0;state.record.position_y-=96.0;}
                        if projectile_type==312 {state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=22;state.record.height=22;state.record.position_x-=11.0;state.record.position_y-=11.0;}
                        state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;
                        command.ints[0]=match projectile_type{1023=>185,312=>186,246=>187,69|70|621=>188,370|371|936=>190,_=>189};command.ints[1]=projectile_type;return Ok((state,command));
                    }
                    if projectile_type==1023&&state.effect_step==1 {state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if projectile_type==312&&state.effect_step==1 {state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=128;state.record.height=128;state.record.position_x-=64.0;state.record.position_y-=64.0;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if projectile_type==246&&state.effect_step==1 {state.record.position_x+=(state.record.width/2) as f32;state.record.position_y+=(state.record.height/2) as f32;state.record.width=150;state.record.height=150;state.record.position_x-=75.0;state.record.position_y-=75.0;state.record.penetrate=-1;state.record.max_penetrate=0;state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));}
                    if projectile_type==246&&state.effect_step==2&&state.record.owner==my_player {state.effect_step=3;state.waiting_command=KILL_COMMAND_LEGACY_CHILD_GROUP;let mut command=KillCommand::default();command.kind=KILL_COMMAND_LEGACY_CHILD_GROUP;command.ints[0]=246;command.ints[1]=state.record.damage;command.ints[2]=state.record.owner;command.floats[0]=state.record.position_x+state.record.width as f32*0.5;command.floats[1]=state.record.position_y+state.record.height as f32*0.5;command.floats[2]=state.record.old_velocity_x;command.floats[3]=state.record.old_velocity_y;command.floats[4]=state.record.knock_back;command.floats[5]=state.record.ai[1];return Ok((state,command));}
                    if matches!(projectile_type,370|371|936)&&state.effect_step==1&&state.record.owner==my_player {state.effect_step=2;state.waiting_command=KILL_COMMAND_AREA_BUFF;let mut command=KillCommand::default();command.kind=KILL_COMMAND_AREA_BUFF;command.ints[0]=match projectile_type{370=>119,371=>120,_=>320};command.ints[1]=1800;command.ints[2]=state.record.owner;command.floats[0]=state.record.position_x+state.record.width as f32*0.5;command.floats[1]=state.record.position_y+state.record.height as f32*0.5;command.floats[2]=80.0;return Ok((state,command));}
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 283 | 286) {
                    let projectile_type=state.record.projectile_type;
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=if projectile_type==283{157}else{158};command.ints[1]=projectile_type;return Ok((state,command));}
                    if state.effect_step==1 {
                        if state.record.owner!=my_player {state.phase=2;continue;}
                        state.record.local_ai[1]=-1.0;state.record.penetrate=1;resize_projectile_record(&mut state.record,80,80);
                        let expected=(context.game_update_count as i64).wrapping_add(state.record.id_static_npc_hit_cooldown as i64);state.host_ints[0]=expected as i32;state.host_ints[1]=(expected>>32) as i32;state.record.id_static_npc_hit_cooldown=5;
                        if projectile_type==283 {state.host_ints[2]=state.record.active as i32;state.record.active=0;}
                        state.effect_step=2;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));
                    }
                    if projectile_type==283&&matches!(state.effect_step,2|3) {
                        let angle=state.record.old_velocity_y.atan2(state.record.old_velocity_x);state.record.position_x+=angle.cos()*state.record.width as f32*0.75;state.record.position_y+=angle.sin()*state.record.width as f32*0.75;state.effect_step+=1;state.waiting_command=KILL_COMMAND_DAMAGE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_DAMAGE;return Ok((state,command));
                    }
                    if (projectile_type==283&&state.effect_step==4)||(projectile_type==286&&state.effect_step==2) {
                        if projectile_type==283 {state.record.active=state.host_ints[2] as u8;}
                        state.effect_step=5;state.waiting_command=KILL_COMMAND_RESET_STATIC_IMMUNITY;let mut command=KillCommand::default();command.kind=KILL_COMMAND_RESET_STATIC_IMMUNITY;command.ints[0]=state.host_ints[0];command.ints[1]=state.host_ints[1];return Ok((state,command));
                    }
                    state.phase=2;
                }
                if matches!(state.record.projectile_type, 731 | 1115 | 337 | 377 | 379) {
                    if state.effect_step==0 {state.effect_step=1;state.waiting_command=KILL_COMMAND_VISUAL_RECIPE;let mut command=KillCommand::default();command.kind=KILL_COMMAND_VISUAL_RECIPE;command.ints[0]=match state.record.projectile_type{731=>131,1115=>132,337=>133,_=>134};command.ints[1]=state.record.projectile_type;command.floats[0]=state.record.ai[0];return Ok((state,command));}
                    state.phase=2;
                }
                if state.record.projectile_type == 1088 && state.record.ai_style == 16 {
                    match state.effect_step {
                        0 => {
                            let tracked_sound = state.record.local_ai[2];
                            state.record.local_ai[2] = 0.0;
                            state.effect_step = if state.record.ai[0] == 1000.0 { 24 } else { 20 };
                            if net_mode != 2 {
                                state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                                command.floats[0] = tracked_sound;
                                return Ok((state, command));
                            }
                            continue;
                        }
                        20 => {
                            state.effect_step = 21;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 49;
                            command.ints[1] = 1088;
                            return Ok((state, command));
                        }
                        21 => {
                            if state.record.owner == my_player {
                                state.effect_step = 22;
                                state.waiting_command = KILL_COMMAND_ACORN_PROBE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_ACORN_PROBE;
                                command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                                command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                                return Ok((state, command));
                            }
                            state.phase = 2;
                        }
                        22 => {
                            state.effect_step = 23;
                            state.waiting_command = KILL_COMMAND_ACORN_APPLY;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_ACORN_APPLY;
                            command.ints[0] = state.host_ints[0];
                            command.ints[1] = state.host_ints[1];
                            command.ints[2] = state.host_ints[2];
                            command.ints[3] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            return Ok((state, command));
                        }
                        23 | 24 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.ai_style == 48 && matches!(state.record.projectile_type, 255 | 260 | 290 | 294 | 433) {
                    match state.effect_step {
                        0 => {
                            let owner_gate = if state.record.projectile_type == 290 {
                                net_mode != 1
                            } else {
                                state.record.owner == my_player
                            };
                            let delay = match state.record.projectile_type {
                                260 | 290 => 3.0,
                                255 => 4.0,
                                294 => 9.0,
                                _ => 0.0,
                            };
                            if owner_gate && state.record.local_ai[0] >= delay && state.record.local_ai[1] > 0.0 && state.record.local_ai[2] > 0.0 {
                                state.effect_step = 1;
                                state.waiting_command = KILL_COMMAND_BEAM_PARTICLE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_BEAM_PARTICLE;
                                command.ints[0] = state.record.projectile_type;
                                command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                                command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                                command.floats[2] = state.record.local_ai[1];
                                command.floats[3] = state.record.local_ai[2];
                                command.ints[1] = ((state.record.velocity_x * state.record.velocity_x + state.record.velocity_y * state.record.velocity_y).sqrt() * 1000.0) as i32;
                                return Ok((state, command));
                            }
                            state.phase = 2;
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 1085 {
                    match state.effect_step {
                        0 => {
                            state.record.old_velocity_x *= 0.2;
                            state.record.old_velocity_y *= 0.2;
                            state.record.position_x -= state.record.old_velocity_x;
                            state.record.position_y -= state.record.old_velocity_y;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 53;
                            command.ints[1] = 1085;
                            return Ok((state, command));
                        }
                        1 => {
                            let x = (state.record.position_x as i32).wrapping_sub(150);
                            let y = (state.record.position_y as i32).wrapping_sub(150);
                            let width = state.record.width.wrapping_add(300);
                            let height = state.record.height.wrapping_add(300);
                            let player_right = context.local_player_rect_x.wrapping_add(context.local_player_rect_width);
                            let player_bottom = context.local_player_rect_y.wrapping_add(context.local_player_rect_height);
                            let right = x.wrapping_add(width);
                            let bottom = y.wrapping_add(height);
                            let intersects = x < player_right && right > context.local_player_rect_x && y < player_bottom && bottom > context.local_player_rect_y;
                            if net_mode != 2 && context.local_player_rect_valid == 1 && intersects {
                                state.effect_step = 2;
                                state.waiting_command = KILL_COMMAND_BROKEN_MIRROR;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_BROKEN_MIRROR;
                                command.ints[0] = my_player;
                                command.ints[1] = 25200;
                                return Ok((state, command));
                            }
                            state.phase = 2;
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 662 | 680 | 685 | 686 | 704) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = match state.record.projectile_type {
                                686 => 54,
                                704 => 55,
                                680 => 57,
                                _ => 56,
                            };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 614 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 59;
                            command.ints[1] = 614;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 587 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_RAINBOW_SLIME_DEATH;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RAINBOW_SLIME_DEATH;
                            command.ints[0] = state.record.width;
                            command.ints[1] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            command.floats[2] = state.record.old_velocity_x;
                            command.floats[3] = state.record.old_velocity_y;
                            command.floats[4] = state.record.ai[1];
                            return Ok((state, command));
                        }
                        1 => {
                            let projectile_rect = [
                                (state.record.position_x as i32).wrapping_sub(10),
                                (state.record.position_y as i32).wrapping_sub(10),
                                state.record.width.wrapping_add(20),
                                state.record.height.wrapping_add(20),
                            ];
                            let npcs: &[RainbowNpcRecord] = if rainbow_npc_count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(rainbow_npcs, rainbow_npc_count as usize) } };
                            let mut index = state.tile_ints[0].max(0) as usize;
                            while index < npcs.len() {
                                let npc = npcs[index];
                                state.tile_ints[0] = index as i32 + 1;
                                if npc.active != 0
                                    && matches!(npc.npc_type, 1 | 16)
                                    && rectangles_intersect_strict(projectile_rect, [npc.rect_x, npc.rect_y, npc.rect_width, npc.rect_height])
                                {
                                    let color = rainbow_lerp_color(npc.color, state.record.ai[1]);
                                    state.waiting_command = KILL_COMMAND_RAINBOW_NPC_COLOR;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_RAINBOW_NPC_COLOR;
                                    command.ints[0] = index as i32;
                                    command.ints[1] = color[0] as i32;
                                    command.ints[2] = color[1] as i32;
                                    command.ints[3] = color[2] as i32;
                                    command.ints[4] = color[3] as i32;
                                    return Ok((state, command));
                                }
                                index += 1;
                            }
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_RAINBOW_DUST;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RAINBOW_DUST;
                            command.ints[0] = state.record.width;
                            command.ints[1] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            command.floats[2] = state.record.old_velocity_x;
                            command.floats[3] = state.record.old_velocity_y;
                            command.floats[4] = state.record.ai[1];
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 634 | 635) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_RNG_DISCARD;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RNG_DISCARD;
                            command.ints[0] = 5;
                            return Ok((state, command));
                        }
                        1 if state.record.projectile_type == 635 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_RNG_DISCARD;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RNG_DISCARD;
                            command.ints[0] = 3;
                            return Ok((state, command));
                        }
                        1 | 2 => {
                            resize_projectile_record(&mut state.record, 50, 50);
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 3;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        3 => {
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 60;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        4 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 644 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 61;
                            command.ints[1] = 644;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.host_ints[0] = state.record.width;
                            state.host_ints[1] = state.record.height;
                            state.host_ints[2] = state.record.penetrate;
                            state.record.flags_0 |= 1 << 8;
                            resize_projectile_record(&mut state.record, 60, 60);
                            state.record.penetrate = -1;
                            state.record.max_penetrate = -1;
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        2 => {
                            let width = state.host_ints[0];
                            let height = state.host_ints[1];
                            resize_projectile_record(&mut state.record, width, height);
                            state.record.penetrate = state.host_ints[2];
                            state.phase = 2;
                        }
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 645 {
                    match state.effect_step {
                        0 => {
                            let tile_x = (state.record.position_x as i32) / 16;
                            let tile_y = (state.record.position_y as i32) / 16;
                            let solid = crate::tile_grid::projectile_full_solid_at(tile_x, tile_y)?;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 62;
                            command.ints[1] = 645;
                            command.ints[2] = solid as i32;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 651 {
                    match state.effect_step {
                        0 if state.record.local_ai[0] == 1.0 && state.record.owner == my_player => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_WIRING;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_WIRING;
                            command.ints[0] = state.record.ai[0] as i32;
                            command.ints[1] = state.record.ai[1] as i32;
                            command.ints[2] = (center_x as i32) / 16;
                            command.ints[3] = (center_y as i32) / 16;
                            command.ints[4] = state.record.owner;
                            command.ints[5] = context.wire_tool_mode;
                            command.ints[6] = (net_mode == 1) as i32;
                            return Ok((state, command));
                        }
                        0 => state.phase = 2,
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 641 | 643) {
                    match state.effect_step {
                        0 if state.record.owner == my_player => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_KILL_CHILDREN;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_KILL_CHILDREN;
                            command.ints[0] = state.record.owner;
                            command.ints[1] = if state.record.projectile_type == 641 { 642 } else { 644 };
                            return Ok((state, command));
                        }
                        0 | 1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 636 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 66;
                            command.ints[1] = 636;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_RANDOM_FROSTBURN_SPAWN;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RANDOM_FROSTBURN_SPAWN;
                            command.ints[0] = 953;
                            command.ints[1] = state.record.damage;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = 10.0;
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 619 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 67;
                            command.ints[1] = 619;
                            return Ok((state, command));
                        }
                        1 if state.record.owner == my_player => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_RANDOM_CLOUD_SPAWNS;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RANDOM_CLOUD_SPAWNS;
                            command.ints[0] = 620;
                            command.ints[1] = ((state.record.damage as f64) * 0.8) as i32;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.old_position_x + (state.record.width / 2) as f32;
                            command.floats[1] = state.record.old_position_y + (state.record.height / 2) as f32;
                            command.floats[2] = state.record.knock_back * 0.8;
                            command.floats[3] = state.record.ai[0];
                            return Ok((state, command));
                        }
                        1 | 2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 617 {
                    match state.effect_step {
                        0 => {
                            resize_projectile_record(&mut state.record, 176, 176);
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 68;
                            command.ints[1] = 617;
                            return Ok((state, command));
                        }
                        2 if state.record.owner == my_player => {
                            state.effect_step = 3;
                            state.waiting_command = KILL_COMMAND_KILL_KEYED_CHILDREN;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_KILL_KEYED_CHILDREN;
                            command.ints[0] = 618;
                            command.ints[1] = state.record.key as i32;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        3 => {
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_RANDOM_NEBULA_SPAWNS;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_RANDOM_NEBULA_SPAWNS;
                            command.ints[0] = 620;
                            command.ints[1] = ((state.record.damage as f64) * 0.65) as i32;
                            command.ints[2] = state.record.owner;
                            command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                            command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                            command.floats[2] = state.record.knock_back * 0.8;
                            return Ok((state, command));
                        }
                        4 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 616 {
                    match state.effect_step {
                        0 => {
                            resize_projectile_record(&mut state.record, 80, 80);
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 70;
                            command.ints[1] = 616;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 661 {
                    match state.effect_step {
                        0 => {
                            resize_projectile_record(&mut state.record, 160, 160);
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 63;
                            command.ints[1] = 661;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 596 {
                    match state.effect_step {
                        0 => {
                            resize_projectile_record(&mut state.record, 60, 60);
                            state.record.damage = if context.expert_mode == 1 { 22 } else { 30 };
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 64;
                            command.ints[1] = 596;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 659 {
                    match state.effect_step {
                        0 if state.record.ai[0] >= 0.0 => {
                            resize_projectile_record(&mut state.record, 80, 80);
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        0 => state.phase = 2,
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 65;
                            command.ints[1] = 659;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 664 | 666 | 668 | 706) {
                    match state.effect_step {
                        0 => {
                            let size = if context.owner_set_apprentice_t3 == 1 { 208 } else { 96 };
                            resize_projectile_record(&mut state.record, size, size);
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 58;
                            command.ints[1] = state.record.projectile_type;
                            command.ints[2] = context.owner_set_apprentice_t3 as i32;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.ai_style == 16 && (matches!(state.record.projectile_type, 28 | 29 | 30 | 37 | 75 | 102 | 108 | 133 | 134 | 135 | 136 | 137 | 138 | 139 | 140 | 141 | 142 | 143 | 144 | 164 | 303 | 338 | 339 | 340 | 341 | 397 | 470 | 516 | 517 | 519 | 588 | 637 | 681 | 773 | 776 | 777 | 778 | 779 | 780 | 781 | 782 | 783 | 793 | 794 | 795 | 796 | 797 | 798 | 803 | 804 | 808 | 809 | 862 | 863 | 930 | 1002 | 1077 | 1086 | 1087) || world_spread_bomb(state.record.projectile_type).is_some()) {
                    match state.effect_step {
                        0 => {
                            if state.record.ai[0] == 1000.0 {
                                let tracked_sound = state.record.local_ai[2];
                                state.record.local_ai[2] = 0.0;
                                state.effect_step = 11;
                                if net_mode != 2 {
                                    state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                                    command.floats[0] = tracked_sound;
                                    return Ok((state, command));
                                }
                                state.phase = 2;
                            } else {
                                prepare_bomb_to_blow(&mut state.record);
                                state.effect_step = 1;
                                let friendly = state.record.flags_0 & (1 << 8) != 0;
                                let npc_projectile = state.record.flags_0 & (1 << 31) != 0;
                                let can_self_hurt = friendly
                                    && !npc_projectile
                                    && context.rockets_skip_damage_for_players == 0
                                    && (state.record.owner == my_player || state.record.owner == 255 || context.get_good_world == 1);
                                if can_self_hurt {
                                    state.waiting_command = KILL_COMMAND_SELF_HURT;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_SELF_HURT;
                                    return Ok((state, command));
                                }
                                state.effect_step = 2;
                                state.waiting_command = KILL_COMMAND_DAMAGE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_DAMAGE;
                                return Ok((state, command));
                            }
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 => {
                            let tracked_sound = state.record.local_ai[2];
                            state.record.local_ai[2] = 0.0;
                            state.effect_step = 3;
                            if net_mode != 2 {
                                state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                                command.floats[0] = tracked_sound;
                                return Ok((state, command));
                            }
                            if state.record.projectile_type == 681 {
                                resize_projectile_record(&mut state.record, 22, 22);
                                state.effect_step = 12;
                                state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_VISUAL_RECIPE;
                                command.ints[0] = 50;
                                command.ints[1] = 681;
                                return Ok((state, command));
                            }
                            let large = matches!(state.record.projectile_type, 29 | 108 | 470 | 637 | 1002 | 1086 | 1087);
                            if state.record.projectile_type == 29 {
                                resize_projectile_record(&mut state.record, 200, 200);
                            } else if matches!(state.record.projectile_type, 1086 | 1087) {
                                resize_projectile_record(&mut state.record, 240, 240);
                            } else if state.record.projectile_type == 773 {
                                resize_projectile_record(&mut state.record, 80, 80);
                                if state.record.velocity_x.abs() > 0.25 {
                                    state.record.velocity_x = state.record.velocity_x.signum() * 0.25;
                                }
                            } else if matches!(state.record.projectile_type, 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341) {
                                resize_projectile_record(&mut state.record, 80, 80);
                            } else if matches!(state.record.projectile_type, 793 | 794 | 795 | 796 | 797 | 798 | 808 | 809) {
                                resize_projectile_record(&mut state.record, 50, 50);
                            } else if !large {
                                resize_projectile_record(&mut state.record, 22, 22);
                            }
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if large { 34 } else if state.record.projectile_type == 773 { 48 } else if state.record.projectile_type == 1077 { 40 } else if let Some((recipe, _, _)) = world_spread_bomb(state.record.projectile_type) { recipe } else if matches!(state.record.projectile_type, 776 | 777 | 778 | 780 | 781 | 782 | 803 | 804) { 47 } else if matches!(state.record.projectile_type, 793 | 794 | 795 | 796 | 797 | 798 | 808 | 809) { 46 } else if matches!(state.record.projectile_type, 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341) { 37 } else if matches!(state.record.projectile_type, 133 | 134 | 135 | 136 | 137 | 138 | 303 | 338 | 339 | 930) { 36 } else if matches!(state.record.projectile_type, 779 | 783 | 862 | 863) { 35 } else if state.record.projectile_type == 588 { 33 } else { 32 };
                            command.ints[1] = state.record.projectile_type;
                            if state.record.projectile_type == 773 { let (x, y) = scarab_dig_direction(&state.record, &context)?; command.ints[2] = x; command.ints[3] = y; }
                            return Ok((state, command));
                        }
                        3 => {
                            if state.record.projectile_type == 681 {
                                resize_projectile_record(&mut state.record, 22, 22);
                                state.effect_step = 12;
                                state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_VISUAL_RECIPE;
                                command.ints[0] = 50;
                                command.ints[1] = 681;
                                return Ok((state, command));
                            }
                            let large = matches!(state.record.projectile_type, 29 | 108 | 470 | 637 | 1002 | 1086 | 1087);
                            if state.record.projectile_type == 29 {
                                resize_projectile_record(&mut state.record, 200, 200);
                            } else if matches!(state.record.projectile_type, 1086 | 1087) {
                                resize_projectile_record(&mut state.record, 240, 240);
                            } else if state.record.projectile_type == 773 {
                                resize_projectile_record(&mut state.record, 80, 80);
                                if state.record.velocity_x.abs() > 0.25 {
                                    state.record.velocity_x = state.record.velocity_x.signum() * 0.25;
                                }
                            } else if matches!(state.record.projectile_type, 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341) {
                                resize_projectile_record(&mut state.record, 80, 80);
                            } else if matches!(state.record.projectile_type, 793 | 794 | 795 | 796 | 797 | 798 | 808 | 809) {
                                resize_projectile_record(&mut state.record, 50, 50);
                            } else if !large {
                                resize_projectile_record(&mut state.record, 22, 22);
                            }
                            state.effect_step = 4;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if large { 34 } else if state.record.projectile_type == 773 { 48 } else if state.record.projectile_type == 1077 { 40 } else if let Some((recipe, _, _)) = world_spread_bomb(state.record.projectile_type) { recipe } else if matches!(state.record.projectile_type, 776 | 777 | 778 | 780 | 781 | 782 | 803 | 804) { 47 } else if matches!(state.record.projectile_type, 793 | 794 | 795 | 796 | 797 | 798 | 808 | 809) { 46 } else if matches!(state.record.projectile_type, 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341) { 37 } else if matches!(state.record.projectile_type, 133 | 134 | 135 | 136 | 137 | 138 | 303 | 338 | 339 | 930) { 36 } else if matches!(state.record.projectile_type, 779 | 783 | 862 | 863) { 35 } else if state.record.projectile_type == 588 { 33 } else { 32 };
                            command.ints[1] = state.record.projectile_type;
                            if state.record.projectile_type == 773 { let (x, y) = scarab_dig_direction(&state.record, &context)?; command.ints[2] = x; command.ints[3] = y; }
                            return Ok((state, command));
                        }
                        4 => {
                            if state.record.projectile_type == 773 {
                                resize_projectile_record(&mut state.record, 10, 10);
                                if state.record.owner == my_player {
                                    let (x, y) = scarab_dig_direction(&state.record, &context)?;
                                    state.effect_step = 9;
                                    state.waiting_command = KILL_COMMAND_SCARAB_DIG;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_SCARAB_DIG;
                                    command.ints[0] = x;
                                    command.ints[1] = y;
                                    return Ok((state, command));
                                }
                            } else if matches!(state.record.projectile_type, 29 | 108 | 139 | 140 | 141 | 142 | 143 | 144 | 340 | 341 | 470 | 637 | 793 | 794 | 795 | 796 | 797 | 798 | 808 | 809 | 1002) {
                                resize_projectile_record(&mut state.record, 10, 10);
                            } else if matches!(state.record.projectile_type, 1086 | 1087) {
                                resize_projectile_record(&mut state.record, 22, 22);
                            } else if matches!(state.record.projectile_type, 75 | 102) {
                                resize_projectile_record(&mut state.record, 128, 128);
                                state.record.damage = if state.record.projectile_type == 75 { 60 } else { 40 };
                                if state.record.projectile_type == 75 {
                                    state.record.knock_back = 8.0;
                                }
                                state.effect_step = 5;
                                state.waiting_command = KILL_COMMAND_DAMAGE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_DAMAGE;
                                return Ok((state, command));
                            } else if (state.record.projectile_type == 1077 || world_spread_bomb(state.record.projectile_type).is_some()) && net_mode != 1 {
                                let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                                let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                                state.effect_step = 7;
                                state.waiting_command = KILL_COMMAND_WORLD_SPREAD;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_WORLD_SPREAD;
                                let (_, variant, radius) = world_spread_bomb(state.record.projectile_type).unwrap_or((40, 1, 4.2));
                                command.ints[0] = variant;
                                command.ints[1] = (center_x / 16.0) as i32;
                                command.ints[2] = (center_y / 16.0) as i32;
                                command.floats[0] = radius;
                                return Ok((state, command));
                            } else if matches!(state.record.projectile_type, 776 | 777 | 778 | 780 | 781 | 782 | 803 | 804) && state.record.owner == my_player {
                                state.effect_step = 8;
                                state.waiting_command = KILL_COMMAND_SPAWN_LIQUID_RING;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_SPAWN_LIQUID_RING;
                                command.ints[0] = if matches!(state.record.projectile_type, 780 | 781 | 782) { 783 } else if state.record.projectile_type == 803 { 862 } else if state.record.projectile_type == 804 { 863 } else { 779 };
                                command.ints[1] = state.record.damage / 2;
                                command.ints[2] = state.record.owner;
                                command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                                command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                                return Ok((state, command));
                            }
                            state.phase = 2;
                        }
                        5 => {
                            resize_projectile_record(&mut state.record, 22, 22);
                            state.phase = 2;
                        }
                        7 => state.phase = 2,
                        8 => state.phase = 2,
                        9 => state.phase = 2,
                        11 => state.phase = 2,
                        12 => {
                            resize_projectile_record(&mut state.record, 80, 80);
                            state.effect_step = 13;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        13 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 920 | 921 | 926 | 937) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 31;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 873 | 1012) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = if state.record.projectile_type == 873 { 51 } else { 52 };
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 949 | 1084 | 1098 | 1123) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 30;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 1105 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 35;
                            command.ints[1] = 1105;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 1020 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            if state.record.position_y - state.record.height as f32 <= 640.0
                                && state.record.owner == my_player
                            {
                                state.waiting_command = KILL_COMMAND_ACHIEVEMENT;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_ACHIEVEMENT;
                                command.ints[0] = 1;
                                return Ok((state, command));
                            }
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                            command.floats[0] = state.record.local_ai[2];
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_STOP_TRACKED_SOUND;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_STOP_TRACKED_SOUND;
                            command.floats[0] = state.record.local_ai[2];
                            return Ok((state, command));
                        }
                        2 => {
                            state.effect_step = 3;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 35;
                            command.ints[1] = 1020;
                            return Ok((state, command));
                        }
                        3 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 756 | 961 | 962 | 1036 | 1038 | 1116) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 29;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 676 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 28;
                            command.ints[1] = 676;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            let dx = context.local_player_center_x - center_x;
                            let dy = context.local_player_center_y - center_y;
                            if net_mode != 2
                                && context.local_player_active == 1
                                && context.local_player_dead == 0
                                && context.local_player_creative_god_mode == 0
                                && (dx * dx + dy * dy).sqrt() < 300.0
                            {
                                state.waiting_command = KILL_COMMAND_PLAYER_BUFF;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_PLAYER_BUFF;
                                command.ints[0] = my_player;
                                command.ints[1] = 197;
                                command.ints[2] = 900;
                                return Ok((state, command));
                            }
                            state.phase = 2;
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 572 | 581 | 585 | 590 | 671 | 675 | 811 | 814 | 819) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 27;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 539 {
                    match state.effect_step {
                        0 => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.record.width = 80;
                            state.record.height = 80;
                            state.record.position_x = center_x - 40.0;
                            state.record.position_y = center_y - 40.0;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 26;
                            command.ints[1] = 539;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 601 | 625 | 626 | 627 | 628 | 631) {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 25;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if matches!(state.record.projectile_type, 618 | 620 | 658) {
                    match state.effect_step {
                        0 => {
                            if state.record.projectile_type == 618 {
                                state.record.ai[0] = 86.0;
                            }
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 24;
                            command.ints[1] = state.record.projectile_type;
                            return Ok((state, command));
                        }
                        1 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 608 {
                    match state.effect_step {
                        0 => {
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 23;
                            command.ints[1] = 608;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 710 {
                    match state.effect_step {
                        0 => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.record.ai[1] = -1.0;
                            state.record.width = 40;
                            state.record.height = 40;
                            state.record.position_x = center_x - 20.0;
                            state.record.position_y = center_y - 20.0;
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 21;
                            command.ints[1] = 710;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 818 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 20;
                            command.ints[1] = 818;
                            return Ok((state, command));
                        }
                        1 => {
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 856 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 22;
                            command.ints[1] = 856;
                            return Ok((state, command));
                        }
                        1 => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.record.width = 128;
                            state.record.height = 128;
                            state.record.position_x = center_x - 64.0;
                            state.record.position_y = center_y - 64.0;
                            state.record.max_penetrate = -1;
                            state.record.penetrate = -1;
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                }
                if state.record.projectile_type == 249 {
                    match state.effect_step {
                        0 => {
                            state.effect_step = 1;
                            state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_VISUAL_RECIPE;
                            command.ints[0] = 19;
                            command.ints[1] = 249;
                            command.ints[2] = state.record.width;
                            command.ints[3] = state.record.height;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            return Ok((state, command));
                        }
                        1 => {
                            let center_x = state.record.position_x + state.record.width as f32 * 0.5;
                            let center_y = state.record.position_y + state.record.height as f32 * 0.5;
                            state.record.width = 100;
                            state.record.height = 100;
                            state.record.position_x = center_x - 50.0;
                            state.record.position_y = center_y - 50.0;
                            state.record.penetrate = -1;
                            state.effect_step = 2;
                            state.waiting_command = KILL_COMMAND_DAMAGE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_DAMAGE;
                            return Ok((state, command));
                        }
                        2 => state.phase = 2,
                        _ => return Err(-2),
                    }
                } else {
                    state.phase = 2;
                }
                if matches!(state.record.projectile_type, 237 | 243 | 291 | 295 | 478)
                    && state.record.owner == my_player
                {
                    state.waiting_command = KILL_COMMAND_SPAWN_PROJECTILE;
                    let mut command = KillCommand::default();
                    command.kind = KILL_COMMAND_SPAWN_PROJECTILE;
                    command.ints[0] = match state.record.projectile_type {
                        237 => 238,
                        243 => 244,
                        291 => 292,
                        295 => 296,
                        478 => 480,
                        _ => unreachable!(),
                    };
                    command.ints[1] = match state.record.projectile_type {
                        295 => (state.record.damage as f64 * 0.75) as i32,
                        478 => (state.record.damage as f64 * 0.8) as i32,
                        _ => state.record.damage,
                    };
                    command.ints[2] = state.record.owner;
                    command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                    command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5;
                    command.floats[2] = if state.record.projectile_type == 478 {
                        state.record.knock_back * 0.5
                    } else {
                        state.record.knock_back
                    };
                    return Ok((state, command));
                }
                let visual_recipe = match state.record.projectile_type {
                    1 | 81 | 98 | 980 | 1073 => 1,
                    336 | 345 => 2,
                    384 | 386 => 3,
                    507 | 508 => 4,
                    598 => 5,
                    971 => 6,
                    344 => 7,
                    343 => 8,
                    349 => 9,
                    346 => 10,
                    335 => 11,
                    318 => 12,
                    311 => 13,
                    316 => 14,
                    184 | 195 | 275 | 276 => 15,
                    358 => 16,
                    406 => 17,
                    1042 => 18,
                    _ => 0,
                };
                if visual_recipe != 0 {
                    if matches!(state.record.projectile_type, 358 | 406 | 1042) {
                        state.record.velocity_x = state.record.old_velocity_x * 0.2;
                        state.record.velocity_y = state.record.old_velocity_y * 0.2;
                    }
                    state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
                    let mut command = KillCommand::default();
                    command.kind = KILL_COMMAND_VISUAL_RECIPE;
                    command.ints[0] = visual_recipe;
                    command.ints[1] = state.record.projectile_type;
                    command.ints[2] = state.record.width;
                    command.ints[3] = state.record.height;
                    command.ints[4] = state.record.direction;
                    command.floats[0] = state.record.position_x;
                    command.floats[1] = state.record.position_y;
                    command.floats[2] = state.record.scale;
                    command.floats[3] = state.record.old_velocity_x;
                    command.floats[4] = state.record.old_velocity_y;
                    command.floats[5] = state.record.rotation;
                    command.floats[6] = state.record.velocity_x;
                    command.floats[7] = state.record.velocity_y;
                    command.floats[8] = state.record.old_position_x;
                    command.floats[9] = state.record.old_position_y;
                    command.floats[10] = state.record.ai[1];
                    return Ok((state, command));
                }
            }
            2 => {
                state.phase = 3;
                if state.record.owner == my_player && net_mode != 0 {
                    state.waiting_command = KILL_COMMAND_NETWORK_KILL;
                    let mut command = KillCommand::default();
                    command.kind = KILL_COMMAND_NETWORK_KILL;
                    command.ints[0] = state.record.key as i32;
                    command.floats[0] = state.original_position_x;
                    command.floats[1] = state.original_position_y;
                    return Ok((state, command));
                }
            }
            3 => {
                if state.effect_step == 3 {
                    if let Some(command) = stage_ai147_tile_effect(&state.record, my_player) {
                        state.effect_step = 4;
                        state.waiting_command = command.kind;
                        return Ok((state, command));
                    }
                }
                let no_drop_item = state.record.flags_0 & (1 << 3) != 0;
                if state.record.owner == my_player
                    && !no_drop_item
                    && matches!(state.record.projectile_type, 736 | 737 | 738)
                    && state.tile_effect_step != u8::MAX
                {
                    match state.tile_effect_step {
                        0 => {
                            state.tile_effect_step = 1;
                            state.waiting_command = KILL_COMMAND_CRACKED_PRESENTATION;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_CRACKED_PRESENTATION;
                            command.ints[0] = state.record.projectile_type;
                            command.ints[1] = state.record.projectile_type - 736 + 275;
                            command.floats[0] = state.record.position_x;
                            command.floats[1] = state.record.position_y;
                            return Ok((state, command));
                        }
                        1 => {
                            state.tile_effect_step = 2;
                            state.waiting_command = KILL_COMMAND_CRACKED_PROBE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_CRACKED_PROBE;
                            command.ints[0] = ((state.record.position_x + state.record.width as f32 * 0.5) / 16.0) as i32;
                            command.ints[1] = ((state.record.position_y + state.record.height as f32 * 0.5) / 16.0) as i32 + 1;
                            command.ints[2] = state.record.owner;
                            return Ok((state, command));
                        }
                        2 if state.host_ints[2] == 1 => {
                            state.tile_effect_step = 3;
                            state.waiting_command = KILL_COMMAND_CRACKED_KILL_TILE;
                            let mut command = KillCommand::default();
                            command.kind = KILL_COMMAND_CRACKED_KILL_TILE;
                            command.ints[0] = ((state.record.position_x + state.record.width as f32 * 0.5) / 16.0) as i32;
                            command.ints[1] = ((state.record.position_y + state.record.height as f32 * 0.5) / 16.0) as i32 + 1;
                            command.ints[2] = if net_mode != 0 { 1 } else { 0 };
                            return Ok((state, command));
                        }
                        2 | 3 => state.tile_effect_step = u8::MAX,
                        _ => return Err(-2),
                    }
                }
                if state.record.owner == my_player
                    && !no_drop_item
                    && state.record.ai_style == 10
                    && !matches!(state.record.projectile_type, 736 | 737 | 738)
                    && state.tile_effect_step != u8::MAX
                {
                    let Some(_) = falling_tile_payload(state.record.projectile_type, state.record.ai[0]) else {
                        return Err(-10);
                    };
                    loop {
                        match state.tile_effect_step {
                            0 => {
                                state.tile_effect_step = 1;
                                state.waiting_command = KILL_COMMAND_FALLING_PROBE;
                                let mut command = KillCommand::default();
                                command.kind = KILL_COMMAND_FALLING_PROBE;
                                command.ints[0] = ((state.record.position_x + (state.record.width / 2) as f32) as i32) / 16;
                                command.ints[1] = ((state.record.position_y + (state.record.height / 2) as f32) as i32) / 16;
                                command.ints[2] = state.record.projectile_type;
                                command.floats[0] = state.record.velocity_x;
                                command.floats[1] = state.record.velocity_y;
                                return Ok((state, command));
                            }
                            1 => {
                                let [x, y, tile, item] = state.tile_ints;
                                let active = state.tile_flags & 1 != 0;
                                let blocked = state.tile_flags & 2 != 0;
                                if !active && tile >= 0 && !blocked {
                                    state.tile_effect_step = 2;
                                    state.waiting_command = KILL_COMMAND_FALLING_PLACE;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_FALLING_PLACE;
                                    command.ints[0] = x;
                                    command.ints[1] = y;
                                    command.ints[2] = tile;
                                    return Ok((state, command));
                                }
                                if item > 0 {
                                    state.tile_effect_step = 5;
                                    state.waiting_command = KILL_COMMAND_FALLING_DROP;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_FALLING_DROP;
                                    command.ints[0] = item;
                                    command.ints[1] = state.record.owner;
                                    command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                                    command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5
                                        + if !active && tile >= 0 { -2.0 } else { 0.0 };
                                    return Ok((state, command));
                                }
                                state.tile_effect_step = u8::MAX;
                            }
                            2 => {
                                let [x, y, tile, item] = state.tile_ints;
                                let placed = state.host_ints[0] != 0;
                                let exact_tile = state.host_ints[1] != 0 && state.host_ints[2] == tile;
                                if exact_tile {
                                    if state.host_ints[3] != 0 {
                                        state.tile_effect_step = 3;
                                        state.waiting_command = KILL_COMMAND_FALLING_SLOPE;
                                        let mut command = KillCommand::default();
                                        command.kind = KILL_COMMAND_FALLING_SLOPE;
                                        command.ints[0] = x;
                                        command.ints[1] = y + 1;
                                        command.ints[2] = if net_mode != 0 { 1 } else { 0 };
                                        return Ok((state, command));
                                    }
                                    state.tile_effect_step = 3;
                                    continue;
                                }
                                if !placed && item > 0 {
                                    state.tile_effect_step = 5;
                                    state.waiting_command = KILL_COMMAND_FALLING_DROP;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_FALLING_DROP;
                                    command.ints[0] = item;
                                    command.ints[1] = state.record.owner;
                                    command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                                    command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5 - 2.0;
                                    return Ok((state, command));
                                }
                                state.tile_effect_step = u8::MAX;
                            }
                            3 => {
                                if net_mode != 0 {
                                    state.tile_effect_step = 4;
                                    state.waiting_command = KILL_COMMAND_FALLING_NETWORK;
                                    let mut command = KillCommand::default();
                                    command.kind = KILL_COMMAND_FALLING_NETWORK;
                                    command.ints[0] = state.tile_ints[0];
                                    command.ints[1] = state.tile_ints[1];
                                    command.ints[2] = state.tile_ints[2];
                                    return Ok((state, command));
                                }
                                state.tile_effect_step = u8::MAX;
                            }
                            4 | 5 => state.tile_effect_step = u8::MAX,
                            _ => return Err(-2),
                        }
                        if state.tile_effect_step == u8::MAX {
                            break;
                        }
                    }
                }
                if state.record.owner == my_player
                    && !no_drop_item
                    && matches!(state.record.projectile_type, 12 | 155 | 171 | 475 | 505 | 506 | 861)
                    && state.tile_reserved == 0
                {
                    state.tile_reserved = 1;
                    if let Some((item, stack, ownership, y_offset)) =
                        helper_item_payload(&state.record, context.remix_world != 0)
                    {
                        state.waiting_command = KILL_COMMAND_HELPER_ITEM_RETURN;
                        let mut command = KillCommand::default();
                        command.kind = KILL_COMMAND_HELPER_ITEM_RETURN;
                        command.ints[0] = item;
                        command.ints[1] = stack;
                        command.ints[2] = ownership;
                        command.ints[3] = state.record.owner;
                        command.floats[0] = state.record.position_x + state.record.width as f32 * 0.5;
                        command.floats[1] = state.record.position_y + state.record.height as f32 * 0.5 + y_offset;
                        return Ok((state, command));
                    }
                }
                if state.record.ai_style == 16
                    && (matches!(state.record.projectile_type, 28 | 29 | 30 | 37 | 75 | 102 | 108 | 133 | 134 | 135 | 136 | 137 | 138 | 139 | 140 | 141 | 142 | 143 | 144 | 164 | 303 | 338 | 339 | 340 | 341 | 397 | 470 | 516 | 517 | 519 | 588 | 637 | 776 | 777 | 778 | 779 | 780 | 781 | 782 | 783 | 793 | 794 | 795 | 796 | 797 | 798 | 803 | 804 | 808 | 809 | 862 | 863 | 930 | 1002 | 1077 | 1086 | 1087)
                        || world_spread_bomb(state.record.projectile_type).is_some())
                    && (state.effect_step == 4
                        || (state.effect_step == 5 && matches!(state.record.projectile_type, 75 | 102))
                        || (state.effect_step == 7 && (state.record.projectile_type == 1077 || world_spread_bomb(state.record.projectile_type).is_some()))
                        || (state.effect_step == 8 && matches!(state.record.projectile_type, 776 | 777 | 778 | 780 | 781 | 782 | 803 | 804)))
                {
                    state.effect_step += 1;
                    state.waiting_command = KILL_COMMAND_EXPLODE_TILES;
                    let mut command = KillCommand::default();
                    command.kind = KILL_COMMAND_EXPLODE_TILES;
                    return Ok((state, command));
                }
                if matches!(state.record.projectile_type,69|70|621)&&state.record.owner==my_player&&state.effect_step==1 {
                    let x=((state.record.position_x+(state.record.width/2) as f32) as i32)/16;let y=((state.record.position_y+(state.record.height/2) as f32) as i32)/16;state.effect_step=2;state.waiting_command=KILL_COMMAND_WORLD_CONVERT;let mut command=KillCommand::default();command.kind=KILL_COMMAND_WORLD_CONVERT;command.ints[0]=x;command.ints[1]=y;command.ints[2]=match state.record.projectile_type{69=>2,70=>1,_=>4};command.ints[3]=4;return Ok((state,command));
                }
                state.record.active = 0;
                state.phase = 4;
                return Ok((state, KillCommand::default()));
            }
            4 => return Ok((state, KillCommand::default())),
            _ => return Err(-2),
        }
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_kill_layout(
    context_size: *mut i32,
    state_size: *mut i32,
    command_size: *mut i32,
    result_size: *mut i32,
) -> i32 {
    if context_size.is_null() || state_size.is_null() || command_size.is_null() || result_size.is_null() {
        return -1;
    }
    unsafe {
        *context_size = std::mem::size_of::<KillContext>() as i32;
        *state_size = std::mem::size_of::<KillPumpState>() as i32;
        *command_size = std::mem::size_of::<KillCommand>() as i32;
        *result_size = std::mem::size_of::<KillHostResult>() as i32;
    }
    0
}

#[no_mangle]
pub extern "C" fn trs_projectile_kill_begin(
    record: *const ProjectileRecord,
    aux: *const ProjectileAux,
    context: *const KillContext,
    output_state: *mut KillPumpState,
    output_command: *mut KillCommand,
) -> i32 {
    if record.is_null() || aux.is_null() || context.is_null() || output_state.is_null() || output_command.is_null() {
        return -1;
    }
    let record = unsafe { std::ptr::read_unaligned(record) };
    let aux = unsafe { std::ptr::read_unaligned(aux) };
    let context = unsafe { std::ptr::read_unaligned(context) };
    let state = KillPumpState {
        record,
        aux,
        ..KillPumpState::default()
    };
    match kill_step(state, context, None) {
        Ok((state, command)) => {
            unsafe {
                std::ptr::write_unaligned(output_state, state);
                std::ptr::write_unaligned(output_command, command);
            }
            0
        }
        Err(status) => status,
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_kill_resume(
    state: *mut KillPumpState,
    context: *const KillContext,
    result: *const KillHostResult,
    output_command: *mut KillCommand,
) -> i32 {
    if state.is_null() || context.is_null() || result.is_null() || output_command.is_null() {
        return -1;
    }
    let current = unsafe { std::ptr::read_unaligned(state) };
    let context = unsafe { std::ptr::read_unaligned(context) };
    let result = unsafe { std::ptr::read_unaligned(result) };
    match kill_step(current, context, Some(result)) {
        Ok((next, command)) => {
            unsafe {
                std::ptr::write_unaligned(state, next);
                std::ptr::write_unaligned(output_command, command);
            }
            0
        }
        Err(status) => status,
    }
}

#[no_mangle]
pub extern "C" fn trs_projectile_kill_commit(
    state: *const KillPumpState,
    output_record: *mut ProjectileRecord,
    output_aux: *mut ProjectileAux,
) -> i32 {
    if state.is_null() || output_record.is_null() || output_aux.is_null() {
        return -1;
    }
    let state = unsafe { std::ptr::read_unaligned(state) };
    if state.version != 1 || state.phase != 4 || state.waiting_command != KILL_COMMAND_DONE {
        return -2;
    }
    unsafe {
        std::ptr::write_unaligned(output_record, state.record);
        std::ptr::write_unaligned(output_aux, state.aux);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    /// P23-LAB-001: a panic while holding the shared lock must not fail every later test that takes it.
    #[test]
    fn test_lock_recovers_after_a_panic_while_holding_it() {
        let _ = std::thread::spawn(|| {
            let _guard = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            panic!("deliberate poison for test_lock_recovers_after_a_panic_while_holding_it");
        })
        .join();
        assert!(TEST_LOCK.is_poisoned());
        let _guard = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    }

    #[test]
    fn packed_layouts_are_stable_and_nonzero() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(std::mem::size_of::<ProjectileRecord>(), 273);
        assert_eq!(std::mem::size_of::<ProjectileAux>(), 3995);
    }

    #[test]
    fn generated_defaults_have_the_expected_header_and_known_types() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let arrow = default_template(1).unwrap();
        let arrow_width = arrow.width;
        let arrow_height = arrow.height;
        let arrow_time = arrow.time_left;
        let arrow_flags = arrow.flags_0;
        assert_eq!((arrow_width, arrow_height, arrow_time), (10, 10, 1200));
        assert_ne!(arrow_flags & (1 << 1), 0);
        assert!(default_template(-1).is_none());
        assert!(default_template(PROJECTILE_TYPES as i32).is_none());
    }

    #[test]
    fn defaults_preserve_identity_and_patch_random_scale() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut current = Slot::default();
        current.record.present = 1;
        current.record.who_am_i = 17;
        current.record.key = 0x1234_5678;
        current.record.old_position_x = 9.0;
        current.record.shimmer_wet = 1;
        current.record.custom_hitbox_present = 1;
        let next = apply_defaults(current, 221, 29, 1).unwrap();
        let who = next.record.who_am_i;
        let key = next.record.key;
        let width = next.record.width;
        let scale = next.record.scale;
        let old_position_x = next.record.old_position_x;
        let shimmer_wet = next.record.shimmer_wet;
        let custom_hitbox_present = next.record.custom_hitbox_present;
        assert_eq!((who, key), (17, 0x1234_5678));
        assert_eq!(old_position_x, 9.0);
        assert_eq!(shimmer_wet, 1);
        assert_eq!(custom_hitbox_present, 1);
        let flags_1 = next.record.flags_1;
        assert_ne!(flags_1 & (1 << 2), 0);
        assert_eq!(scale, 1.29);
        assert_eq!(width, (20.0f32 * 1.29) as i32);
        let old_pos_x = next.aux.old_pos_x;
        assert!(old_pos_x.iter().all(|&value| value == 0.0));
        assert_eq!(apply_defaults(current, 221, 30, 1), Err(-3));
        assert_eq!(apply_defaults(current, 1, 0, 0), Err(-3));
        assert_eq!(apply_defaults(current, 1, -1, 2), Err(-3));
        let forced = apply_defaults(current, 1098, -1, 0).unwrap();
        let forced_flags = forced.record.flags_1;
        assert_ne!(forced_flags & (1 << 2), 0);
    }

    #[test]
    fn import_export_round_trips_every_slot() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut records = vec![ProjectileRecord::default(); SLOTS];
        let mut aux = vec![ProjectileAux::default(); SLOTS];
        let mut generations = vec![0; SLOTS];
        let mut keys = vec![0; 256 * SLOTS];
        records[7].present = 1;
        records[7].active = 1;
        records[7].projectile_type = 123;
        records[7].ai = [1.0, 2.0, 3.0];
        records[7].trail_length = TRAIL_SLOTS as i32;
        aux[7].local_npc_immunity[9] = 42;
        aux[7].old_pos_x[TRAIL_SLOTS - 1] = 12.5;
        generations[7] = 8;
        keys[3 * SLOTS + 7] = 7;
        let static_immunity = [7u32, 11, 13];
        assert_eq!(
            trs_projectile_import_static_immunity(static_immunity.as_ptr(), 3),
            0
        );
        assert_eq!(
            trs_projectile_import_all(
                records.as_ptr(),
                aux.as_ptr(),
                generations.as_ptr(),
                keys.as_ptr(),
                SLOTS as i32,
            ),
            0
        );
        let mut ro = vec![ProjectileRecord::default(); SLOTS];
        let mut ao = vec![ProjectileAux::default(); SLOTS];
        let mut go = vec![0; SLOTS];
        let mut ko = vec![0; 256 * SLOTS];
        assert_eq!(
            trs_projectile_export_all(
                ro.as_mut_ptr(),
                ao.as_mut_ptr(),
                go.as_mut_ptr(),
                ko.as_mut_ptr(),
                SLOTS as i32,
            ),
            0
        );
        assert_eq!(ro, records);
        assert_eq!(ao, aux);
        assert_eq!(go, generations);
        assert_eq!(ko, keys);
        let mut static_output = [0u32; 3];
        let mut required = 0;
        assert_eq!(
            trs_projectile_export_static_immunity(
                static_output.as_mut_ptr(),
                static_output.len() as i32,
                &mut required,
            ),
            0
        );
        assert_eq!(static_output, static_immunity);
    }

    #[test]
    fn allocation_and_lookup_preserve_key_generation() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        trs_projectile_clear_all();
        let mut slot = -1;
        assert_eq!(trs_projectile_allocate(4, 0, &mut slot), 0);
        assert_eq!(slot, 0);
        let key = with_store(|s| s.slots[0].record.key);
        let mut found = -1;
        assert_eq!(trs_projectile_lookup(key, &mut found), 1);
        assert_eq!(found, 0);
        assert_eq!(
            trs_projectile_lookup(key.wrapping_add(1 << 18), &mut found),
            0
        );
    }

    #[test]
    fn setup_preserves_pooled_state_and_supports_randomized_selection() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with_store(|store| {
            *store = Store::default();
            for i in 0..ACTIVE_SLOTS {
                store.slots[i].record.present = 1;
                store.slots[i].record.active = 1;
            }
            for i in [2usize, 7, 11] {
                store.slots[i].record.active = 0;
                store.slots[i].record.damage = 1234 + i as i32;
            }
        });
        // Reservoir choices select 2, replace it with 7, and retain 7 at the third candidate.
        let draws = [0, 0, 2];
        let mut slot = -1;
        let mut used = -1;
        assert_eq!(
            trs_projectile_setup(4, 0, 0, 1, draws.as_ptr(), 3, &mut slot, &mut used),
            0
        );
        assert_eq!((slot, used), (7, 3));
        with_store(|store| {
            let damage = store.slots[7].record.damage;
            let who_am_i = store.slots[7].record.who_am_i;
            assert_eq!(damage, 1241);
            assert_eq!(who_am_i, 7);
            assert_eq!(store.generations[7], 1);
        });
    }

    #[test]
    fn setup_no_pooling_resets_and_bad_draws_roll_back() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with_store(|store| {
            *store = Store::default();
            store.slots[0].record.present = 1;
            store.slots[0].record.damage = 99;
            store.generations[0] = i32::MAX;
        });
        let before = with_store(|store| store.clone());
        let bad = [1];
        let mut slot = 55;
        let mut used = 66;
        assert_eq!(
            trs_projectile_setup(1, 0, 1, 1, bad.as_ptr(), 1, &mut slot, &mut used),
            -2
        );
        assert_eq!((slot, used), (55, 66));
        with_store(|store| {
            assert_eq!(store.slots, before.slots);
            assert_eq!(store.generations, before.generations);
            assert_eq!(store.key_to_index, before.key_to_index);
        });
        assert_eq!(
            trs_projectile_setup(1, 0, 1, 0, std::ptr::null(), 0, &mut slot, &mut used),
            0
        );
        assert_eq!((slot, used), (0, 0));
        with_store(|store| {
            let damage = store.slots[0].record.damage;
            let owner = store.slots[0].record.owner;
            let trail_length = store.slots[0].record.trail_length;
            assert_eq!(damage, 0);
            assert_eq!(owner, 255);
            assert_eq!(trail_length, 10);
            assert_eq!(store.generations[0], i32::MIN);
        });
    }

    #[test]
    fn setup_uses_oldest_nonimportant_slot_when_full_and_transform_validates() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with_store(|store| {
            *store = Store::default();
            for i in 0..ACTIVE_SLOTS {
                store.slots[i].record.active = 1;
                store.slots[i].record.time_left = 100 + i as i32;
            }
            store.slots[8].record.time_left = 2;
            store.slots[9].record.time_left = 1;
            store.slots[9].record.flags_0 = 1; // netImportant is never evicted.
        });
        let mut slot = -1;
        let mut used = -1;
        assert_eq!(
            trs_projectile_setup(2, 0, 0, 0, std::ptr::null(), 0, &mut slot, &mut used),
            0
        );
        assert_eq!(slot, 8);
        assert_eq!(trs_projectile_transform_slot(8, 1135), 0);
        assert_eq!(trs_projectile_transform_slot(8, 1136), -1);
        with_store(|store| {
            let projectile_type = store.slots[8].record.projectile_type;
            assert_eq!(projectile_type, 1135);
        });
    }

    #[test]
    fn finalization_covers_rotations_and_gem_staff_feature_bits() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut rotation = ProjectileRecord::default();
        rotation.ai_style = 93;
        rotation.velocity_x = 3.0;
        rotation.velocity_y = 4.0;
        let rotation = finalize_record(rotation);
        let actual_rotation = rotation.rotation;
        assert_eq!(actual_rotation, (4.0f64.atan2(3.0) as f32) + 1.57);

        let mut special = ProjectileRecord::default();
        special.ai_style = 113;
        special.projectile_type = 1024;
        special.velocity_x = -2.0;
        special.velocity_y = 5.0;
        let special = finalize_record(special);
        let special_rotation = special.rotation;
        assert_eq!(special_rotation, 5.0f64.atan2(-2.0) as f32);

        let mut gem = ProjectileRecord::default();
        gem.projectile_type = 121;
        gem.time_left = 30;
        gem.penetrate = 1;
        gem.max_penetrate = 2;
        gem.armor_penetration = 3;
        gem.ai[0] = f32::from_bits((1 << 1) | (1 << 2) | (1 << 5));
        let gem = finalize_record(gem);
        let values = (gem.time_left, gem.penetrate, gem.max_penetrate, gem.armor_penetration);
        assert_eq!(values, (60, 3, 4, 7));

        let mut all = ProjectileRecord::default();
        all.projectile_type = 597;
        all.time_left = 30;
        all.ai[0] = f32::from_bits(1 << 9);
        let all = finalize_record(all);
        let values = (all.time_left, all.penetrate, all.max_penetrate, all.armor_penetration);
        assert_eq!(values, (90, 2, 2, 4));
    }

    fn basic_spawn(projectile_type: i32) -> SpawnInputs {
        SpawnInputs {
            projectile_type,
            owner: 3,
            my_player: 3,
            source_tag_effect_type: -1,
            random_0: -1,
            random_1: -1,
            frame_random: -1,
            ..SpawnInputs::default()
        }
    }

    #[test]
    fn spawn_initialization_applies_geometry_source_wet_ai_and_cooldowns() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut current = Slot::default();
        current.record.present = 1;
        current.record.projectile_type = 1;
        current.record.width = 10;
        current.record.height = 14;
        current.record.ai_style = 1;
        current.record.time_left = 999;
        let mut input = basic_spawn(28);
        input.x = 100.0;
        input.y = 200.0;
        input.speed_x = 20.0;
        input.speed_y = -17.0;
        input.damage = 44;
        input.knock_back = 2.5;
        input.ai = [1.0, 2.0, 3.0];
        input.wet = 1;
        input.honey_wet = 1;
        input.source_tag_effect_type = 55;
        input.source_bonus_tag_damage = 6;
        input.source_armor_penetration = 7;
        input.source_bonus_crit_chance = 8;
        input.banner_id = 9;
        input.source_minion_info = 1;
        input.copy_owner_cooldowns = 1;
        let mut cooldowns = [0; NPC_SLOTS];
        cooldowns[4] = 12;
        cooldowns[5] = -3;
        let next = spawn_initialize(current, input, Some(&cooldowns)).unwrap();
        let p = next.record;
        let values = (
            p.position_x,
            p.position_y,
            p.damage,
            p.knock_back,
            p.time_left,
            p.tag_effect_type,
            p.banner_id,
        );
        assert_eq!(values, (95.0, 193.0, 44, 2.5, 180, 55, 9));
        let ai = p.ai;
        assert_eq!(ai, [1.0, 2.0, 3.0]);
        assert!(p.velocity_x.abs() < 16.0 && p.velocity_y.abs() < 16.0);
        assert_eq!((p.wet, p.honey_wet, p.minion_spawn_info_present), (1, 1, 1));
        let immunity = next.aux.local_npc_immunity;
        assert_eq!(immunity[4], 12);
        assert_eq!(immunity[5], 0);
    }

    #[test]
    fn spawn_initialization_validates_random_patches_without_partial_output() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut current = Slot::default();
        current.record.width = 20;
        current.record.height = 20;
        let mut input = basic_spawn(206);
        input.random_0 = -100;
        input.random_1 = 100;
        let next = spawn_initialize(current, input, None).unwrap();
        let ai = next.record.ai;
        assert_eq!(ai[0], -0.05);
        assert_eq!(ai[1], 0.05);
        input.random_1 = 101;
        assert_eq!(spawn_initialize(current, input, None), Err(-3));

        let mut ignored = basic_spawn(1);
        ignored.owner = 4;
        ignored.ai = [8.0, 9.0, 10.0];
        let next = spawn_initialize(current, ignored, None).unwrap();
        let ai = next.record.ai;
        assert_eq!(ai, [0.0; 3]);
    }

    #[test]
    fn spawn_initialization_handles_special_ai_frame_and_squire_rules() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut current = Slot::default();
        current.record.width = 8;
        current.record.height = 8;
        let mut input = basic_spawn(434);
        input.x = 32.0;
        input.y = 48.0;
        input.ai = [9.0, 10.0, 11.0];
        let next = spawn_initialize(current, input, None).unwrap();
        let ai = next.record.ai;
        assert_eq!(ai[0], 28.0);
        assert_eq!(ai[1], 44.0);

        let mut frame = basic_spawn(249);
        frame.frame_random = 4;
        let next = spawn_initialize(current, frame, None).unwrap();
        let actual_frame = next.record.frame;
        assert_eq!(actual_frame, 4);

        let mut squire = basic_spawn(680);
        squire.owner_set_squire_t2 = 1;
        let next = spawn_initialize(current, squire, None).unwrap();
        let penetrate = next.record.penetrate;
        assert_eq!(penetrate, 7);
    }

    #[test]
    fn kill_pump_common_path_orders_commands_and_commits_once() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = -1;
        record.owner = 7;
        record.who_am_i = 12;
        record.key = 0x1234_5678;
        record.position_x = 40.0;
        record.position_y = 50.0;
        record.time_left = 90;
        let aux = ProjectileAux::default();
        let context = KillContext {
            my_player: 7,
            net_mode: 2,
            dont_cancel_channel: 0,
            ..KillContext::default()
        };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(
            trs_projectile_kill_begin(&record, &aux, &context, &mut state, &mut command),
            0
        );
        let kind = command.kind;
        let owner = command.ints[0];
        let who = command.ints[1];
        assert_eq!((kind, owner, who), (KILL_COMMAND_CANCEL_CHANNEL, 7, 12));
        assert_eq!(trs_projectile_kill_commit(&state, &mut record, &mut ProjectileAux::default()), -2);

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let kind = command.kind;
        let key = command.ints[0];
        let position = (command.floats[0], command.floats[1]);
        assert_eq!(kind, KILL_COMMAND_NETWORK_KILL);
        assert_eq!(key as u32, 0x1234_5678);
        assert_eq!(position, (40.0, 50.0));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let kind = command.kind;
        assert_eq!(kind, KILL_COMMAND_DONE);
        let mut output_record = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output_record, &mut output_aux), 0);
        let values = (output_record.active, output_record.time_left, output_record.position_x, output_record.position_y);
        assert_eq!(values, (0, 0, 40.0, 50.0));
        assert_eq!(output_aux, aux);
    }

    #[test]
    fn kill_pump_rejects_unported_types_and_host_failure_transactionally() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 9_999;
        record.owner = 2;
        let aux = ProjectileAux::default();
        let context = KillContext { my_player: 2, net_mode: 1, dont_cancel_channel: 0, ..KillContext::default() };
        let sentinel_state = KillPumpState { version: 99, ..KillPumpState::default() };
        let sentinel_command = KillCommand { kind: 99, ..KillCommand::default() };
        let mut state = sentinel_state;
        let mut command = sentinel_command;
        assert_eq!(trs_projectile_kill_begin(&record, &aux, &context, &mut state, &mut command), -10);
        assert_eq!(state, sentinel_state);
        assert_eq!(command, sentinel_command);

        record.projectile_type = -1;
        assert_eq!(trs_projectile_kill_begin(&record, &aux, &context, &mut state, &mut command), 0);
        let before = state;
        let failed = KillHostResult { status: -7, ..KillHostResult::default() };
        let mut output_command = sentinel_command;
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &failed, &mut output_command), -4);
        assert_eq!(state, before);
        assert_eq!(output_command, sentinel_command);
    }

    #[test]
    fn kill_pump_inactive_path_and_layout_are_stable() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let record = ProjectileRecord::default();
        let aux = ProjectileAux::default();
        let context = KillContext { my_player: 255, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &aux, &context, &mut state, &mut command), 0);
        let phase = state.phase;
        let kind = command.kind;
        assert_eq!((phase, kind), (4, KILL_COMMAND_DONE));
        let mut cs=0;let mut ss=0;let mut cms=0;let mut rs=0;
        assert_eq!(trs_projectile_kill_layout(&mut cs,&mut ss,&mut cms,&mut rs),0);
        assert_eq!(cs,std::mem::size_of::<KillContext>() as i32);
        assert_eq!(ss,std::mem::size_of::<KillPumpState>() as i32);
        assert_eq!(cms,std::mem::size_of::<KillCommand>() as i32);
        assert_eq!(rs,std::mem::size_of::<KillHostResult>() as i32);
    }

    #[test]
    fn kill_pump_selects_arrow_visual_recipe_before_network_and_destruction() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1;
        record.owner = 4;
        record.width = 10;
        record.height = 10;
        record.position_x = 12.0;
        record.position_y = 14.0;
        let aux = ProjectileAux::default();
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 0, ..KillContext::default() };
        let mut state=KillPumpState::default();let mut command=KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record,&aux,&context,&mut state,&mut command),0);
        let kind=command.kind;let recipe=command.ints[0];let kind_type=command.ints[1];
        assert_eq!((kind,recipe,kind_type),(KILL_COMMAND_VISUAL_RECIPE,1,1));
        let ok=KillHostResult{status:0,..KillHostResult::default()};
        assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
        let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
        let mut output=ProjectileRecord::default();let mut output_aux=ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state,&mut output,&mut output_aux),0);
        let values=(output.active,output.time_left);assert_eq!(values,(0,0));
    }

    #[test]
    fn kill_pump_selects_scaled_dust_recipe_for_types_336_and_345() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [336, 345] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.width = 14;
            record.height = 18;
            record.position_x = 21.0;
            record.position_y = 34.0;
            record.scale = 1.25;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 0, ..KillContext::default() };
            let mut state=KillPumpState::default();let mut command=KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);
            let values=(command.kind,command.ints[0],command.ints[1],command.floats[2]);
            assert_eq!(values,(KILL_COMMAND_VISUAL_RECIPE,2,projectile_type,1.25));
        }
    }

    #[test]
    fn kill_pump_spawns_owned_children_with_exact_damage_and_knockback() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, child_type, child_damage, child_knock_back) in [
            (237, 238, 101, 2.5),
            (243, 244, 101, 2.5),
            (291, 292, 101, 2.5),
            (295, 296, 75, 2.5),
            (478, 480, 80, 1.25),
        ] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 3;
            record.damage = 101;
            record.knock_back = 2.5;
            record.position_x = 10.0;
            record.position_y = 20.0;
            record.width = 8;
            record.height = 12;
            let context = KillContext { my_player: 3, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state=KillPumpState::default();let mut command=KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);
            let values=(command.kind,command.ints[0],command.ints[1],command.ints[2],command.floats[0],command.floats[1],command.floats[2]);
            assert_eq!(values,(KILL_COMMAND_SPAWN_PROJECTILE,child_type,child_damage,3,14.0,26.0,child_knock_back));
            let ok=KillHostResult{status:0,..KillHostResult::default()};
            assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
            let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);

            let other_context=KillContext { my_player: 4, ..context };
            assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&other_context,&mut state,&mut command),0);
            let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn kill_pump_imports_damage_host_delta_before_resuming() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut state=KillPumpState::default();state.phase=3;state.waiting_command=KILL_COMMAND_DAMAGE;state.record.active=1;state.record.projectile_type=1;state.record.damage=10;
        let mut host_record=state.record;host_record.damage=27;host_record.num_hits=4;
        let result=KillHostResult{status:0,has_projectile_delta:1, ints: [0; 4],record:host_record,aux:ProjectileAux::default()};
        let context=KillContext{my_player:255,net_mode:0,dont_cancel_channel:1,..KillContext::default()};
        let (next,command)=kill_step(state,context,Some(result)).unwrap();
        let values=(next.phase,next.record.active,next.record.damage,next.record.num_hits,command.kind);
        assert_eq!(values,(4,0,27,4,KILL_COMMAND_DONE));

        let missing=KillHostResult{status:0,..KillHostResult::default()};
        assert_eq!(kill_step(state,context,Some(missing)).unwrap_err(),-5);
    }

    #[test]
    fn kill_pump_type_249_orders_visual_resize_and_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=249;record.owner=2;record.position_x=10.0;record.position_y=20.0;record.width=20;record.height=40;record.penetrate=3;
        let context=KillContext{my_player:7,net_mode:0,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let kind=command.kind;let recipe=command.ints[0];assert_eq!((kind,recipe),(KILL_COMMAND_VISUAL_RECIPE,19));
        let ok=KillHostResult{status:0,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DAMAGE);
        let mut damaged=state.record;damaged.num_hits=2;let damage_result=KillHostResult{status:0,has_projectile_delta:1, ints: [0; 4],record:damaged,aux:ProjectileAux::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage_result,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
        let mut output=ProjectileRecord::default();let mut aux=ProjectileAux::default();assert_eq!(trs_projectile_kill_commit(&state,&mut output,&mut aux),0);let values=(output.position_x,output.position_y,output.width,output.height,output.penetrate,output.num_hits,output.active);assert_eq!(values,(-30.0,-10.0,100,100,-1,2,0));
    }

    #[test]
    fn kill_pump_type_818_orders_visual_and_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 818;
        record.owner = 2;
        record.position_x = 10.0;
        record.position_y = 20.0;
        record.width = 132;
        record.height = 132;
        record.damage = 40;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 20, 818));

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let damage_kind = command.kind;
        assert_eq!(damage_kind, KILL_COMMAND_DAMAGE);

        let mut damaged = state.record;
        damaged.damage = 75;
        damaged.num_hits = 3;
        let damage_result = KillHostResult {
            status: 0,
            has_projectile_delta: 1, ints: [0; 4],
            record: damaged,
            aux: ProjectileAux::default(),
        };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage_result, &mut command), 0);
        let done_kind = command.kind;
        assert_eq!(done_kind, KILL_COMMAND_DONE);

        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.time_left, output.damage, output.num_hits);
        assert_eq!(final_values, (0, 0, 75, 3));
    }

    #[test]
    fn kill_pump_type_710_resizes_then_damages_before_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 710;
        record.owner = 2;
        record.position_x = 10.0;
        record.position_y = 20.0;
        record.width = 12;
        record.height = 18;
        record.ai[1] = 4.0;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first_kind = command.kind;
        assert_eq!(first_kind, KILL_COMMAND_DAMAGE);
        let staged = (state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.ai[1]);
        assert_eq!(staged, (-4.0, 9.0, 40, 40, -1.0));

        let mut damaged = state.record;
        damaged.num_hits = 2;
        let damage_result = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: ProjectileAux::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage_result, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 21, 710));

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.position_x, output.position_y, output.width, output.height, output.ai[1], output.num_hits);
        assert_eq!(final_values, (0, -4.0, 9.0, 40, 40, -1.0, 2));
    }

    #[test]
    fn kill_pump_type_856_visualizes_then_resizes_and_damages() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 856;
        record.owner = 2;
        record.position_x = 10.0;
        record.position_y = 20.0;
        record.width = 20;
        record.height = 40;
        record.penetrate = 3;
        record.max_penetrate = 4;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 22, 856));

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let damage_kind = command.kind;
        assert_eq!(damage_kind, KILL_COMMAND_DAMAGE);
        let staged = (state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.penetrate, state.record.max_penetrate);
        assert_eq!(staged, (-44.0, -24.0, 128, 128, -1, -1));

        let mut damaged = state.record;
        damaged.num_hits = 5;
        let result = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: ProjectileAux::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &result, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height, output.penetrate, output.max_penetrate, output.num_hits);
        assert_eq!(final_values, (0, 128, 128, -1, -1, 5));
    }

    #[test]
    fn kill_pump_type_608_sets_penetration_then_damages_before_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 608;
        record.owner = 2;
        record.penetrate = 3;
        record.max_penetrate = 4;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first = (command.kind, state.record.penetrate, state.record.max_penetrate);
        assert_eq!(first, (KILL_COMMAND_DAMAGE, -1, -1));
        let mut damaged = state.record;
        damaged.num_hits = 6;
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: ProjectileAux::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 23, 608));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.penetrate, output.max_penetrate, output.num_hits);
        assert_eq!(final_values, (0, -1, -1, 6));
    }

    #[test]
    fn kill_pump_cloud_fragments_share_visuals_and_type_618_sets_dust_ai() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [658, 618, 620] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.ai[0] = 90.0;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1], state.record.ai[0]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 24, projectile_type, if projectile_type == 618 { 86.0 } else { 90.0 }));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.ai[0]);
            assert_eq!(final_values, (0, if projectile_type == 618 { 86.0 } else { 90.0 }));
        }
    }

    #[test]
    fn kill_pump_small_presentation_families_share_a_host_recipe_without_state_mutation() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [601, 625, 626, 627, 628, 631] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.ai[0] = 1.0;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 25, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.projectile_type, output.ai[0]);
            assert_eq!(final_values, (0, projectile_type, 1.0));
        }
    }

    #[test]
    fn kill_pump_type_539_recenters_damage_hitbox_before_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 539;
        record.owner = 2;
        record.position_x = 10.0;
        record.position_y = 20.0;
        record.width = 20;
        record.height = 40;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height);
        assert_eq!(first, (KILL_COMMAND_DAMAGE, -20.0, 0.0, 80, 80));
        let mut damaged = state.record;
        damaged.num_hits = 7;
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: ProjectileAux::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 26, 539));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height, output.num_hits);
        assert_eq!(final_values, (0, 80, 80, 7));
    }

    #[test]
    fn kill_pump_adjacent_visual_only_branches_share_recipe_27() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [572, 581, 585, 590, 671, 675, 811, 814, 819] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.ai[2] = 1.0;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 27, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.projectile_type, output.ai[2]);
            assert_eq!(final_values, (0, projectile_type, 1.0));
        }
    }

    #[test]
    fn kill_pump_type_676_decides_player_buff_from_packed_player_facts() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 676;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 40;
        let context = KillContext {
            my_player: 3,
            net_mode: 0,
            dont_cancel_channel: 1,
            local_player_active: 1,
            local_player_dead: 0,
            local_player_creative_god_mode: 0,
            local_player_center_x: 110.0,
            local_player_center_y: 220.0,
            ..KillContext::default()
        };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 28, 676));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let buff = (command.kind, command.ints[0], command.ints[1], command.ints[2]);
        assert_eq!(buff, (KILL_COMMAND_PLAYER_BUFF, 3, 197, 900));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);

        let far_context = KillContext { local_player_center_x: 410.0, ..context };
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &far_context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &far_context, &ok, &mut command), 0);
        let far_done = command.kind;
        assert_eq!(far_done, KILL_COMMAND_DONE);
    }

    #[test]
    fn kill_pump_particle_only_branches_share_recipe_29() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [756, 961, 962, 1036, 1038, 1116] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.alpha = 75;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 29, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.projectile_type, output.alpha);
            assert_eq!(final_values, (0, projectile_type, 75));
        }
    }

    #[test]
    fn kill_pump_torch_and_arc_particles_share_recipe_30() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [949, 1084, 1098, 1123] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.ai[0] = 6.0;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 30, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            assert_eq!((output.active, output.projectile_type), (0, projectile_type));
        }
    }

    #[test]
    fn kill_pump_radial_particle_branches_share_recipe_31() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [920, 921, 926, 937] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(first, (KILL_COMMAND_VISUAL_RECIPE, 31, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            assert_eq!((output.active, output.projectile_type), (0, projectile_type));
        }
    }

    #[test]
    fn prepare_bomb_to_blow_matches_every_resize_profile() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let groups: &[(&[i32], i32, i32, Option<i32>, f32)] = &[
            (&[28, 37, 516, 519], 128, 128, Some(100), 8.0),
            (&[773], 48, 96, Some(100), 8.0),
            (&[29, 470, 637], 250, 250, Some(250), 10.0),
            (&[1086, 1087], 280, 280, Some(200), 9.0),
            (&[30, 397, 517, 588], 128, 128, None, 8.0),
            (&[681], 80, 80, None, 8.0),
            (&[102], 128, 128, Some(40), 8.0),
            (&[779, 783, 862, 863], 48, 48, None, 8.0),
            (&[133, 134, 135, 136, 137, 138, 338, 339, 930], 128, 128, None, 8.0),
            (&[793, 794, 795, 796, 797, 798, 808], 250, 250, None, 12.0),
            (&[776, 777, 778, 780, 781, 782, 803, 804], 128, 128, None, 12.0),
            (&[784, 785, 786, 787, 788, 789, 790, 791, 792, 799, 800, 801, 805, 806, 807, 810], 48, 48, None, 12.0),
            (&[903, 904, 905, 906, 910, 911], 48, 48, Some(100), 12.0),
            (&[139, 140, 141, 142, 143, 144, 340, 341], 200, 200, None, 10.0),
        ];
        for (types, width, height, damage, knock_back) in groups {
            for &projectile_type in *types {
                let mut record = ProjectileRecord::default();
                record.projectile_type = projectile_type;
                record.position_x = 101.25;
                record.position_y = 202.5;
                record.width = 13;
                record.height = 17;
                record.damage = 17;
                record.knock_back = 1.25;
                record.alpha = 7;
                record.ai[1] = 9.0;
                record.flags_0 = u32::MAX;
                prepare_bomb_to_blow(&mut record);
                let values = (record.width, record.height, record.damage, record.knock_back, record.alpha, record.ai[1], record.flags_0 & (1 << 15));
                assert_eq!(values, (*width, *height, damage.unwrap_or(17), *knock_back, 255, 0.0, 0), "type {projectile_type}");
                let center = (record.position_x + record.width as f32 * 0.5, record.position_y + record.height as f32 * 0.5);
                assert_eq!(center, (107.75, 211.0), "type {projectile_type}");
            }
        }

        let mut unchanged = ProjectileRecord::default();
        unchanged.projectile_type = 999;
        unchanged.position_x = 3.0;
        unchanged.position_y = 4.0;
        unchanged.width = 11;
        unchanged.height = 12;
        unchanged.damage = 13;
        unchanged.knock_back = 1.5;
        unchanged.ai[1] = 2.0;
        unchanged.flags_0 = 1 << 15;
        prepare_bomb_to_blow(&mut unchanged);
        let values = (unchanged.position_x, unchanged.position_y, unchanged.width, unchanged.height, unchanged.damage, unchanged.knock_back, unchanged.alpha, unchanged.ai[1], unchanged.flags_0);
        assert_eq!(values, (3.0, 4.0, 11, 12, 13, 1.5, 255, 0.0, 0));
    }

    #[test]
    fn prepare_bomb_export_is_transactional_and_rejects_nulls() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut input = ProjectileRecord::default();
        input.projectile_type = 29;
        input.position_x = 20.0;
        input.position_y = 30.0;
        input.width = 10;
        input.height = 20;
        input.damage = 1;
        input.flags_0 = 1 << 15;
        let mut output = ProjectileRecord::default();
        output.projectile_type = 777;
        assert_eq!(trs_projectile_prepare_bomb_detached(&input, &mut output), 0);
        let values = (output.projectile_type, output.position_x, output.position_y, output.width, output.height, output.damage, output.knock_back, output.alpha, output.flags_0 & (1 << 15));
        assert_eq!(values, (29, -100.0, -85.0, 250, 250, 250, 10.0, 255, 0));

        output.projectile_type = 888;
        assert_eq!(trs_projectile_prepare_bomb_detached(std::ptr::null(), &mut output), -1);
        let unchanged = output.projectile_type;
        assert_eq!(unchanged, 888);
        assert_eq!(trs_projectile_prepare_bomb_detached(&input, std::ptr::null_mut()), -1);
    }

    #[test]
    fn kill_pump_bomb_orders_prepare_self_hurt_damage_visuals_and_tiles() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 28;
        record.ai_style = 16;
        record.owner = 3;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 12;
        record.height = 20;
        record.damage = 12;
        record.knock_back = 1.0;
        record.flags_0 = (1 << 8) | (1 << 15);
        record.local_ai[2] = 42.5;
        let context = KillContext { my_player: 3, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let self_hurt = (command.kind, state.record.width, state.record.height, state.record.damage, state.record.knock_back, state.record.alpha, state.record.flags_0 & (1 << 15));
        assert_eq!(self_hurt, (KILL_COMMAND_SELF_HURT, 128, 128, 100, 8.0, 255, 0));

        let mut hurt_record = state.record;
        hurt_record.direction = -1;
        let hurt = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: hurt_record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &hurt, &mut command), 0);
        let damage_kind = command.kind;
        assert_eq!(damage_kind, KILL_COMMAND_DAMAGE);

        let mut damaged = state.record;
        damaged.num_hits = 4;
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let stop = (command.kind, command.floats[0], state.record.local_ai[2]);
        assert_eq!(stop, (KILL_COMMAND_STOP_TRACKED_SOUND, 42.5, 0.0));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 32, 22, 22));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let explode_kind = command.kind;
        assert_eq!(explode_kind, KILL_COMMAND_EXPLODE_TILES);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height, output.damage, output.direction, output.num_hits);
        assert_eq!(final_values, (0, 22, 22, 100, -1, 4));
    }

    #[test]
    fn kill_pump_bomb_ai_1000_skips_damage_effects_and_tile_explosion() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 37;
        record.ai_style = 16;
        record.owner = 2;
        record.ai[0] = 1000.0;
        record.local_ai[2] = 7.25;
        record.width = 14;
        record.height = 18;
        let context = KillContext { my_player: 3, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let stop = (command.kind, command.floats[0]);
        assert_eq!(stop, (KILL_COMMAND_STOP_TRACKED_SOUND, 7.25));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height, output.alpha, output.local_ai[2]);
        assert_eq!(final_values, (0, 14, 18, 0, 0.0));
    }

    #[test]
    fn kill_pump_bomb_type_588_selects_its_distinct_visual_recipe() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 588;
        record.ai_style = 16;
        record.owner = 2;
        record.width = 12;
        record.height = 20;
        record.flags_0 = 1 << 15;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first = command.kind;
        assert_eq!(first, KILL_COMMAND_DAMAGE);
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 33, 22, 22));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let explode = command.kind;
        assert_eq!(explode, KILL_COMMAND_EXPLODE_TILES);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn kill_pump_large_bombs_use_visual_geometry_then_restore_final_hitbox() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, visual_size, final_size, damage_value) in [
            (29, 200, 10, 250),
            (470, 250, 10, 250),
            (637, 250, 10, 250),
            (1086, 240, 22, 200),
            (1087, 240, 22, 200),
        ] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 12;
            record.height = 20;
            record.damage = 1;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = command.kind;
            assert_eq!(first, KILL_COMMAND_DAMAGE);
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            let visual = (command.kind, command.ints[0], state.record.width, state.record.height, state.record.damage);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 34, visual_size, visual_size, damage_value), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let explode = (command.kind, state.record.width, state.record.height);
            assert_eq!(explode, (KILL_COMMAND_EXPLODE_TILES, final_size, final_size), "type {projectile_type}");
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.width, output.height, output.damage);
            assert_eq!(final_values, (0, final_size, final_size, damage_value), "type {projectile_type}");
        }
    }

    #[test]
    fn kill_pump_small_liquid_bombs_share_recipe_35() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [779, 783, 862, 863] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.width = 12;
            record.height = 20;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = command.kind;
            assert_eq!(first, KILL_COMMAND_DAMAGE);
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 35, 22, 22), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let explode = command.kind;
            assert_eq!(explode, KILL_COMMAND_EXPLODE_TILES);
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            assert_eq!((output.active, output.width, output.height), (0, 22, 22));
        }
    }

    #[test]
    fn kill_pump_type_164_keeps_prepare_hitbox_until_standard_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 164;
        record.ai_style = 16;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 12;
        record.height = 20;
        record.damage = 31;
        record.knock_back = 2.5;
        record.flags_0 = 1 << 15;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let prepared = (command.kind, state.record.width, state.record.height, state.record.position_x, state.record.position_y, state.record.damage, state.record.knock_back);
        assert_eq!(prepared, (KILL_COMMAND_DAMAGE, 12, 20, 100.0, 200.0, 31, 2.5));
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.width, state.record.height, state.record.position_x, state.record.position_y);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 32, 22, 22, 95.0, 199.0));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let explode = command.kind;
        assert_eq!(explode, KILL_COMMAND_EXPLODE_TILES);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height, output.position_x, output.position_y);
        assert_eq!(final_values, (0, 22, 22, 95.0, 199.0));
    }

    #[test]
    fn kill_pump_types_75_and_102_order_two_damage_hitboxes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, first_size, first_damage, second_damage) in
            [(75, 12, 31, 60), (102, 128, 40, 40)]
        {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 12;
            record.height = 12;
            record.damage = 31;
            record.knock_back = 2.5;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, state.record.width, state.record.height, state.record.damage);
            assert_eq!(first, (KILL_COMMAND_DAMAGE, first_size, first_size, first_damage), "type {projectile_type}");
            let first_damage_result = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &first_damage_result, &mut command), 0);
            let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 32, 22, 22), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let second = (command.kind, state.record.width, state.record.height, state.record.damage, state.record.knock_back);
            assert_eq!(second, (KILL_COMMAND_DAMAGE, 128, 128, second_damage, 8.0), "type {projectile_type}");
            let second_damage_result = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &second_damage_result, &mut command), 0);
            let explode = (command.kind, state.record.width, state.record.height);
            assert_eq!(explode, (KILL_COMMAND_EXPLODE_TILES, 22, 22), "type {projectile_type}");
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.width, output.height, output.damage, output.knock_back);
            assert_eq!(final_values, (0, 22, 22, second_damage, 8.0), "type {projectile_type}");
        }
    }

    #[test]
    fn kill_pump_types_108_and_1002_use_original_visual_size_then_ten_pixel_final() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [108, 1002] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 12;
            record.height = 20;
            record.damage = 31;
            record.knock_back = 2.5;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, state.record.width, state.record.height, state.record.damage, state.record.knock_back);
            assert_eq!(first, (KILL_COMMAND_DAMAGE, 12, 20, 31, 2.5), "type {projectile_type}");
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            let visual = (command.kind, command.ints[0], state.record.width, state.record.height, state.record.position_x, state.record.position_y);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 34, 12, 20, 100.0, 200.0), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let explode = (command.kind, state.record.width, state.record.height, state.record.position_x, state.record.position_y);
            assert_eq!(explode, (KILL_COMMAND_EXPLODE_TILES, 10, 10, 101.0, 205.0), "type {projectile_type}");
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.width, output.height, output.position_x, output.position_y);
            assert_eq!(final_values, (0, 10, 10, 101.0, 205.0), "type {projectile_type}");
        }
    }

    #[test]
    fn kill_pump_medium_explosive_family_uses_recipe_36_and_twenty_two_pixel_final() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [133, 134, 135, 136, 137, 138, 303, 338, 339, 930] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 12;
            record.height = 20;
            record.damage = 31;
            record.knock_back = 2.5;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let expected_prepared_size = if projectile_type == 303 { (12, 20) } else { (128, 128) };
            let prepared = (command.kind, state.record.width, state.record.height);
            assert_eq!(prepared, (KILL_COMMAND_DAMAGE, expected_prepared_size.0, expected_prepared_size.1), "type {projectile_type}");
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1], state.record.width, state.record.height);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 36, projectile_type, 22, 22), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let explode = (command.kind, state.record.width, state.record.height);
            assert_eq!(explode, (KILL_COMMAND_EXPLODE_TILES, 22, 22), "type {projectile_type}");
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.width, output.height);
            assert_eq!(final_values, (0, 22, 22), "type {projectile_type}");
        }
    }

    #[test]
    fn kill_pump_large_explosive_family_uses_eighty_pixel_visual_then_ten_pixel_final() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [139, 140, 141, 142, 143, 144, 340, 341] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 12;
            record.height = 20;
            record.damage = 31;
            record.knock_back = 2.5;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let prepared = (command.kind, state.record.width, state.record.height, state.record.knock_back);
            assert_eq!(prepared, (KILL_COMMAND_DAMAGE, 200, 200, 10.0), "type {projectile_type}");
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1], state.record.width, state.record.height);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 37, projectile_type, 80, 80), "type {projectile_type}");
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let explode = (command.kind, state.record.width, state.record.height);
            assert_eq!(explode, (KILL_COMMAND_EXPLODE_TILES, 10, 10), "type {projectile_type}");
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.width, output.height);
            assert_eq!(final_values, (0, 10, 10), "type {projectile_type}");
        }
    }

    #[test]
    fn kill_pump_type_1077_orders_ice_spread_before_tile_explosion() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1077;
        record.ai_style = 16;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 12;
        record.height = 20;
        record.damage = 31;
        record.knock_back = 2.5;
        record.flags_0 = 1 << 15;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 40, 22, 22));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let spread = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0]);
        assert_eq!(spread, (KILL_COMMAND_WORLD_SPREAD, 1, 6, 13, 4.2));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let explode = command.kind;
        assert_eq!(explode, KILL_COMMAND_EXPLODE_TILES);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (output.active, output.width, output.height);
        assert_eq!(final_values, (0, 22, 22));
    }

    #[test]
    fn world_spread_bomb_families_select_exact_recipes_variants_and_radii() {
        for projectile_type in [910, 911] {
            assert_eq!(world_spread_bomb(projectile_type), Some((41, 2, 4.2)));
        }
        for projectile_type in [784, 785, 786, 805, 903] {
            assert_eq!(world_spread_bomb(projectile_type), Some((42, 3, 3.0)));
        }
        for projectile_type in [787, 788, 789, 806, 904] {
            assert_eq!(world_spread_bomb(projectile_type), Some((43, 4, 3.0)));
        }
        for projectile_type in [790, 791, 792, 807, 905] {
            assert_eq!(world_spread_bomb(projectile_type), Some((44, 5, 3.0)));
        }
        for projectile_type in [799, 800, 801, 810, 906] {
            assert_eq!(world_spread_bomb(projectile_type), Some((45, 6, 3.5)));
        }
        assert_eq!(world_spread_bomb(1077), None);
    }

    #[test]
    fn visual_fifty_bombs_use_recipe_46_and_finish_with_ten_pixel_hitbox() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [793, 794, 795, 796, 797, 798, 808, 809] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 2;
            record.width = 12;
            record.height = 20;
            record.damage = 31;
            record.flags_0 = 1 << 15;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], state.record.width, state.record.height), (KILL_COMMAND_VISUAL_RECIPE, 46, 50, 50));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, state.record.width, state.record.height), (KILL_COMMAND_EXPLODE_TILES, 10, 10));
        }
    }

    #[test]
    fn owner_local_liquid_bombs_order_six_child_ring_before_tile_explosion() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, child_type) in [(776, 779), (777, 779), (778, 779), (780, 783), (781, 783), (782, 783), (803, 862), (804, 863)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 16;
            record.owner = 7;
            record.width = 12;
            record.height = 20;
            record.damage = 31;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 47));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_SPAWN_LIQUID_RING, child_type, 15, 7));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let network_command = command.kind;
            assert_eq!(network_command, KILL_COMMAND_NETWORK_KILL);
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let final_command = command.kind;
            assert_eq!(final_command, KILL_COMMAND_EXPLODE_TILES);
        }
    }

    #[test]
    fn scarab_bomb_owns_direction_velocity_visual_and_dig_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 773;
        record.ai_style = 16;
        record.owner = 7;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 12;
        record.height = 20;
        record.velocity_x = 2.0;
        record.velocity_y = -1.0;
        record.damage = 31;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, owner_player_center_x: 200.0, owner_player_center_y: 210.0, owner_player_valid: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[2], command.ints[3], state.record.width, state.record.height, state.record.velocity_x), (KILL_COMMAND_VISUAL_RECIPE, 48, -1, 0, 80, 80, 0.25));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1], state.record.width, state.record.height), (KILL_COMMAND_SCARAB_DIG, -1, 0, 10, 10));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let network = command.kind;
        assert_eq!(network, KILL_COMMAND_NETWORK_KILL);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn acorn_bomb_uses_probe_result_to_choose_plant_or_drop_service() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (can_plant, x, y) in [(1, 20, 30), (0, 0, 0)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 1088;
            record.ai_style = 16;
            record.owner = 7;
            record.width = 10;
            record.height = 10;
            record.position_x = 100.0;
            record.position_y = 200.0;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 49));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let probe = command.kind;
            assert_eq!(probe, KILL_COMMAND_ACORN_PROBE);
            let mut probe_result = KillHostResult { status: 0, ..KillHostResult::default() };
            probe_result.ints = [can_plant, x, y, 0];
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &probe_result, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2], command.ints[3]), (KILL_COMMAND_ACORN_APPLY, can_plant, x, y, 7));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let network_kill = command.kind;
            assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn spider_boulder_requests_spawn_before_common_destruction() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1054;
        record.owner = 7;
        record.who_am_i = 42;
        record.time_left = 90;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first_command = command.kind;
        assert_eq!(first_command, KILL_COMMAND_SPAWN_SPIDER);
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 42));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 111, 1054));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let network_command = command.kind;
        assert_eq!(network_command, KILL_COMMAND_NETWORK_KILL);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done_command = command.kind;
        assert_eq!(done_command, KILL_COMMAND_DONE);
        let final_state = (state.record.active, state.record.time_left);
        assert_eq!(final_state, (0, 0));
    }

    #[test]
    fn goblin_bomb_orders_prepare_visual_and_second_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 681;
        record.ai_style = 16;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 18;
        record.height = 20;
        record.damage = 40;
        record.knock_back = 3.0;
        let original_center = (record.position_x + 9.0, record.position_y + 10.0);
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let first_damage = command.kind;
        assert_eq!(first_damage, KILL_COMMAND_DAMAGE);
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let visual = (command.kind, command.ints[0], state.record.width, state.record.height);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 50, 22, 22));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let second_damage = (command.kind, state.record.width, state.record.height);
        assert_eq!(second_damage, (KILL_COMMAND_DAMAGE, 80, 80));
        let center = (state.record.position_x + 40.0, state.record.position_y + 40.0);
        assert_eq!(center, original_center);
    }

    #[test]
    fn kill_pump_ring_and_flame_visuals_use_distinct_recipes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, recipe) in [(873, 51), (1012, 52)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn beam_kill_particle_preserves_delay_owner_and_payload() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, delay) in [(255, 4.0), (260, 3.0), (290, 3.0), (294, 9.0), (433, 0.0)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.ai_style = 48;
            record.owner = 7;
            record.position_x = 10.0;
            record.position_y = 20.0;
            record.width = 8;
            record.height = 10;
            record.velocity_x = 3.0;
            record.velocity_y = 4.0;
            record.local_ai = [delay, 2.0, 3.0];
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let payload = (command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1], command.floats[2], command.floats[3]);
            assert_eq!(payload, (KILL_COMMAND_BEAM_PARTICLE, projectile_type, 5000, 14.0, 25.0, 2.0, 3.0));
        }
    }

    #[test]
    fn broken_mirror_death_owns_motion_and_strict_player_intersection() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1085;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.old_velocity_x = 10.0;
        record.old_velocity_y = -5.0;
        record.width = 20;
        record.height = 30;
        let context = KillContext { my_player: 7, net_mode: 1, dont_cancel_channel: 1, local_player_rect_valid: 1, local_player_rect_x: 250, local_player_rect_y: 200, local_player_rect_width: 20, local_player_rect_height: 40, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.position_x, state.record.position_y, state.record.old_velocity_x, state.record.old_velocity_y);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 53, 98.0, 201.0, 2.0, -1.0));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let penalty = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(penalty, (KILL_COMMAND_BROKEN_MIRROR, 7, 25200));

        let edge_context = KillContext { local_player_rect_x: 268, ..context };
        let mut edge_state = KillPumpState::default();
        let mut edge_command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &edge_context, &mut edge_state, &mut edge_command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut edge_state, &edge_context, &ok, &mut edge_command), 0);
        let strict_edge_result = edge_command.kind;
        assert_eq!(strict_edge_result, KILL_COMMAND_DONE);
    }

    #[test]
    fn adjacent_sound_and_dust_deaths_select_exact_host_recipes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, recipe) in [(614, 59), (662, 56), (680, 57), (685, 56), (686, 54), (704, 55)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let selected = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(selected, (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
        }
    }

    #[test]
    fn crimson_explosions_preserve_rng_draws_before_damage_and_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [634, 635] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 20;
            record.height = 30;
            record.penetrate = 3;
            record.max_penetrate = 4;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first_draw = (command.kind, command.ints[0]);
            assert_eq!(first_draw, (KILL_COMMAND_RNG_DISCARD, 5));

            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if projectile_type == 635 {
                let second_draw = (command.kind, command.ints[0]);
                assert_eq!(second_draw, (KILL_COMMAND_RNG_DISCARD, 3));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let damage = (
                command.kind,
                state.record.position_x,
                state.record.position_y,
                state.record.width,
                state.record.height,
                state.record.penetrate,
                state.record.max_penetrate,
            );
            assert_eq!(damage, (KILL_COMMAND_DAMAGE, 85.0, 190.0, 50, 50, -1, -1));

            let mut damaged = state.record;
            damaged.num_hits = 9;
            let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 60, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn rainbow_crystal_explosion_restores_geometry_after_owner_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 644;
        record.owner = 7;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        record.penetrate = 4;
        record.max_penetrate = 5;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 61, 644));

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let staged = (
            command.kind,
            state.record.position_x,
            state.record.position_y,
            state.record.width,
            state.record.height,
            state.record.penetrate,
            state.record.max_penetrate,
            state.record.flags_0 & (1 << 8),
        );
        assert_eq!(staged, (KILL_COMMAND_DAMAGE, 80.0, 185.0, 60, 60, -1, -1, 1 << 8));

        let mut damaged = state.record;
        damaged.position_x = 82.0;
        damaged.position_y = 188.0;
        damaged.num_hits = 6;
        let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
        let restored = (
            command.kind,
            state.record.position_x,
            state.record.position_y,
            state.record.width,
            state.record.height,
            state.record.penetrate,
            state.record.max_penetrate,
            state.record.num_hits,
        );
        assert_eq!(restored, (KILL_COMMAND_NETWORK_KILL, 102.0, 203.0, 20, 30, 4, -1, 6));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn wiring_tool_death_packs_authority_endpoints_and_tool_mode() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 651;
        record.owner = 7;
        record.position_x = 40.0;
        record.position_y = 72.0;
        record.width = 16;
        record.height = 16;
        record.ai[0] = 12.9;
        record.ai[1] = -3.9;
        record.local_ai[0] = 1.0;
        let context = KillContext { my_player: 7, net_mode: 1, dont_cancel_channel: 1, wire_tool_mode: 3, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let wiring = (
            command.kind,
            command.ints[0],
            command.ints[1],
            command.ints[2],
            command.ints[3],
            command.ints[4],
            command.ints[5],
            command.ints[6],
        );
        assert_eq!(wiring, (KILL_COMMAND_WIRING, 12, -3, 3, 5, 7, 3, 1));

        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let network = command.kind;
        assert_eq!(network, KILL_COMMAND_NETWORK_KILL);

        let other_context = KillContext { my_player: 6, net_mode: 2, dont_cancel_channel: 1, ..context };
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &other_context, &mut state, &mut command), 0);
        let skipped = command.kind;
        assert_eq!(skipped, KILL_COMMAND_DONE);
    }

    #[test]
    fn large_crimson_blast_resizes_and_damages_before_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 661;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        record.penetrate = 3;
        record.max_penetrate = 4;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let damage = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.penetrate, state.record.max_penetrate);
        assert_eq!(damage, (KILL_COMMAND_DAMAGE, 30.0, 135.0, 160, 160, -1, -1));
        let mut damaged = state.record;
        damaged.num_hits = 8;
        let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: damaged, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1], state.record.num_hits);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 63, 661, 8));
    }

    #[test]
    fn expert_sensitive_blast_selects_damage_before_host_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for expert_mode in [0, 1] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 596;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 20;
            record.height = 30;
            record.damage = 99;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, expert_mode, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let staged = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.damage);
            assert_eq!(staged, (KILL_COMMAND_DAMAGE, 80.0, 185.0, 60, 60, if expert_mode == 1 { 22 } else { 30 }));
            let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 64, 596));
        }
    }

    #[test]
    fn ai_gated_blast_skips_or_orders_eighty_pixel_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 659;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();

        record.ai[0] = -1.0;
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let skipped = command.kind;
        assert_eq!(skipped, KILL_COMMAND_DONE);

        record.ai[0] = 0.0;
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let staged = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height);
        assert_eq!(staged, (KILL_COMMAND_DAMAGE, 70.0, 175.0, 80, 80));
        let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 65, 659));
    }

    #[test]
    fn parent_orbs_request_the_exact_owner_child_cleanup() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, child_type) in [(641, 642), (643, 644)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let cleanup = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(cleanup, (KILL_COMMAND_KILL_CHILDREN, 7, child_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);

            record.owner = 6;
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let skipped = command.kind;
            assert_eq!(skipped, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn frostburn_trail_death_orders_visuals_then_one_randomized_child_request() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 636;
        record.owner = 7;
        record.damage = 42;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 66, 636));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let spawn = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2]);
        assert_eq!(spawn, (KILL_COMMAND_RANDOM_FROSTBURN_SPAWN, 953, 42, 7, 110.0, 215.0, 10.0));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);

        record.owner = 6;
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let remote_done = command.kind;
        assert_eq!(remote_done, KILL_COMMAND_DONE);
    }

    #[test]
    fn cloud_burst_orders_visuals_then_a_packed_random_child_group() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 619;
        record.owner = 7;
        record.damage = 43;
        record.knock_back = 2.5;
        record.old_position_x = 100.0;
        record.old_position_y = 200.0;
        record.width = 21;
        record.height = 31;
        record.ai[0] = 86.0;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 67, 619));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let group = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2], command.floats[3]);
        assert_eq!(group, (KILL_COMMAND_RANDOM_CLOUD_SPAWNS, 620, 34, 7, 110.0, 215.0, 2.0, 86.0));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn nebula_blast_orders_damage_visual_keyed_cleanup_and_random_groups() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 617;
        record.owner = 7;
        record.key = 0xf123_4567;
        record.damage = 43;
        record.knock_back = 2.5;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        record.penetrate = 3;
        record.max_penetrate = 4;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let damage = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.penetrate, state.record.max_penetrate);
        assert_eq!(damage, (KILL_COMMAND_DAMAGE, 22.0, 127.0, 176, 176, -1, -1));
        let damage_result = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage_result, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 68, 617));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let cleanup = (command.kind, command.ints[0], command.ints[1] as u32);
        assert_eq!(cleanup, (KILL_COMMAND_KILL_KEYED_CHILDREN, 618, 0xf123_4567));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let groups = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2]);
        assert_eq!(groups, (KILL_COMMAND_RANDOM_NEBULA_SPAWNS, 620, 27, 7, 110.0, 215.0, 2.0));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn apprentice_explosions_pack_equipment_dependent_damage_hitbox() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for upgraded in [0, 1] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 664;
            record.owner = 2;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 20;
            record.height = 30;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, owner_set_apprentice_t3: upgraded, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let size = if upgraded == 1 { 208 } else { 96 };
            let damage = (command.kind, state.record.width, state.record.height, state.record.position_x + size as f32 * 0.5, state.record.position_y + size as f32 * 0.5);
            assert_eq!(damage, (KILL_COMMAND_DAMAGE, size, size, 110.0, 215.0));
            let host = KillHostResult { status: 0, has_projectile_delta: 1, ints: [0; 4], record: state.record, aux: state.aux };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &host, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1], command.ints[2]);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 58, 664, upgraded as i32));
        }
    }

    #[test]
    fn kill_pump_type_1105_reuses_liquid_explosion_visuals_without_bomb_mutation() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1105;
        record.owner = 2;
        record.position_x = 14.25;
        record.position_y = 29.5;
        record.width = 48;
        record.height = 48;
        record.damage = 73;
        record.knock_back = 4.5;
        let before = record;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], command.ints[1]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 35, 1105));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_values = (
            output.active,
            output.position_x,
            output.position_y,
            output.width,
            output.height,
            output.damage,
            output.knock_back,
        );
        assert_eq!(
            final_values,
            (0, before.position_x, before.position_y, before.width, before.height, before.damage, before.knock_back)
        );
    }

    #[test]
    fn kill_pump_type_1020_orders_achievement_sound_and_shared_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (owner, y, expect_achievement) in [(7, 600.0, true), (2, 600.0, false), (7, 700.0, false)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 1020;
            record.owner = owner;
            record.position_y = y;
            record.width = 48;
            record.height = 48;
            record.local_ai[2] = 19.25;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let first = (command.kind, command.ints[0], command.floats[0]);
            if expect_achievement {
                assert_eq!(first, (KILL_COMMAND_ACHIEVEMENT, 1, 0.0));
                let ok = KillHostResult { status: 0, ..KillHostResult::default() };
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let sound = (command.kind, command.floats[0]);
            assert_eq!(sound, (KILL_COMMAND_STOP_TRACKED_SOUND, 19.25));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 35, 1020));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if owner == 7 {
                let network = command.kind;
                assert_eq!(network, KILL_COMMAND_NETWORK_KILL);
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_values = (output.active, output.local_ai[2], output.width, output.height);
            assert_eq!(final_values, (0, 19.25, 48, 48));
        }
    }

    #[test]
    fn clear_all_recreates_active_slots_and_preserves_sentinel() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with_store(|store| {
            *store = Store::default();
            store.slots[3].record.active = 1;
            store.slots[ACTIVE_SLOTS].record.present = 1;
            store.slots[ACTIVE_SLOTS].record.projectile_type = 77;
            store.generations[3] = 9;
            store.key_to_index[4] = 8;
        });
        assert_eq!(trs_projectile_clear_all(), 0);
        with_store(|store| {
            for i in 0..ACTIVE_SLOTS {
                assert_eq!(store.slots[i].record.present, 1);
                assert_eq!(store.slots[i].record.active, 0);
                let who_am_i = store.slots[i].record.who_am_i;
                assert_eq!(who_am_i, i as i32);
            }
            let sentinel_type = store.slots[ACTIVE_SLOTS].record.projectile_type;
            assert_eq!(sentinel_type, 77);
            assert!(store.generations.iter().all(|&v| v == 0));
            assert!(store.key_to_index.iter().all(|&v| v == 0));
        });
    }

    #[test]
    fn static_immunity_capacity_retry_does_not_partially_write() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let source = [4u32, 8, 15, 16, 23, 42];
        assert_eq!(trs_projectile_import_static_immunity(source.as_ptr(), 6), 0);
        let mut output = [99u32; 6];
        let mut required = 0;
        assert_eq!(
            trs_projectile_export_static_immunity(output.as_mut_ptr(), 2, &mut required),
            1
        );
        assert_eq!(required, 6);
        assert_eq!(output, [99; 6]);
        assert_eq!(
            trs_projectile_export_static_immunity(output.as_mut_ptr(), 6, &mut required),
            0
        );
        assert_eq!(output, source);
    }

    #[test]
    fn invalid_bulk_inputs_are_transactional() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        trs_projectile_clear_all();
        assert_eq!(
            trs_projectile_import_all(
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                SLOTS as i32,
            ),
            -1
        );
        assert_eq!(trs_projectile_find_oldest(), 0);
    }

    #[test]
    fn rainbow_slime_death_packs_exact_host_effect_geometry_and_color_input() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 587;
        record.owner = 2;
        record.position_x = 12.5;
        record.position_y = -7.25;
        record.old_velocity_x = 3.75;
        record.old_velocity_y = -4.5;
        record.width = 18;
        record.height = 22;
        record.ai[1] = 0.625;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let payload = (command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1], command.floats[2], command.floats[3], command.floats[4]);
        assert_eq!(payload, (KILL_COMMAND_RAINBOW_SLIME_DEATH, 18, 22, 12.5, -7.25, 3.75, -4.5, 0.625));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let dust = command.kind;
        assert_eq!(dust, KILL_COMMAND_RAINBOW_DUST);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_038_rainbow_slime_filters_npcs_and_owns_ordered_colors() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        let npcs=[
            RainbowNpcRecord{active:1,npc_type:1,rect_x:5,rect_y:5,rect_width:8,rect_height:8,color:[10,20,30,40]},
            RainbowNpcRecord{active:1,npc_type:16,rect_x:30,rect_y:5,rect_width:8,rect_height:8,color:[1,2,3,4]},
            RainbowNpcRecord{active:0,npc_type:1,rect_x:5,rect_y:5,rect_width:8,rect_height:8,color:[1,2,3,4]},
            RainbowNpcRecord{active:1,npc_type:2,rect_x:5,rect_y:5,rect_width:8,rect_height:8,color:[1,2,3,4]},
            RainbowNpcRecord{active:1,npc_type:16,rect_x:20,rect_y:20,rect_width:8,rect_height:8,color:[255,255,255,255]},
        ];
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=587;record.position_x=10.0;record.position_y=10.0;record.width=10;record.height=10;record.ai[1]=0.0;
        let context=KillContext{my_player:7,dont_cancel_channel:1,rainbow_npcs:npcs.as_ptr(),rainbow_npc_count:npcs.len() as i32,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_RAINBOW_SLIME_DEATH);
        assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let first=(command.kind,command.ints[0],command.ints[1],command.ints[2],command.ints[3],command.ints[4]);assert_eq!(first,(KILL_COMMAND_RAINBOW_NPC_COLOR,0,230,2,3,100));
        assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let second=(command.kind,command.ints[0],command.ints[1],command.ints[2],command.ints[3],command.ints[4]);assert_eq!(second,(KILL_COMMAND_RAINBOW_NPC_COLOR,4,255,25,25,100));
        assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_RAINBOW_DUST);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
        let invalid=KillContext{rainbow_npc_count:201,..KillContext::default()};let mut sentinel=KillCommand{kind:777,..KillCommand::default()};assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&invalid,&mut state,&mut sentinel),-2);let kind=sentinel.kind;assert_eq!(kind,777);
    }

    #[test]
    fn type_616_centers_visual_geometry_before_damage() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 616;
        record.owner = 2;
        record.position_x = 100.0;
        record.position_y = 200.0;
        record.width = 20;
        record.height = 30;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let visual = (command.kind, command.ints[0], state.record.position_x, state.record.position_y, state.record.width, state.record.height);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 70, 70.0, 175.0, 80, 80));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let damage = command.kind;
        assert_eq!(damage, KILL_COMMAND_DAMAGE);
    }

    #[test]
    fn ai147_probe_stages_exact_geometry_and_damage_order_for_types_715_to_718() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, expected_size, expected_x, expected_y) in [
            (715, 128, 43.25, -69.5),
            (716, 128, 43.25, -69.5),
            (717, 240, -12.75, -125.5),
            (718, 240, -12.75, -125.5),
        ] {
            let mut input = ProjectileRecord::default();
            input.projectile_type = projectile_type;
            input.position_x = 100.25;
            input.position_y = -20.5;
            input.width = 14;
            input.height = 30;
            input.damage = 77;
            input.knock_back = 4.25;
            input.time_left = 91;
            let mut output = ProjectileRecord::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_ai147_damage_probe(&input, &mut output, &mut command), 0);
            let geometry = (output.position_x, output.position_y, output.width, output.height);
            let preserved = (output.damage, output.knock_back, output.time_left);
            let command_kind = command.kind;
            assert_eq!(geometry, (expected_x, expected_y, expected_size, expected_size));
            assert_eq!(preserved, (77, 4.25, 91));
            assert_eq!(command_kind, KILL_COMMAND_DAMAGE);
        }
    }

    #[test]
    fn ai147_probe_rejects_unsupported_types_and_bad_pointers_transactionally() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut input = ProjectileRecord::default();
        input.projectile_type = 714;
        let mut output = ProjectileRecord::default();
        output.projectile_type = 999;
        output.position_x = 123.5;
        let mut command = KillCommand::default();
        command.kind = 321;
        assert_eq!(trs_projectile_ai147_damage_probe(&input, &mut output, &mut command), -10);
        let untouched = (output.projectile_type, output.position_x, command.kind);
        assert_eq!(untouched, (999, 123.5, 321));
        assert_eq!(trs_projectile_ai147_damage_probe(std::ptr::null(), &mut output, &mut command), -1);
        let still_untouched = (output.projectile_type, output.position_x, command.kind);
        assert_eq!(still_untouched, (999, 123.5, 321));
    }

    #[test]
    fn ai147_explosion_probe_follows_damage_with_exact_host_payload() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, ai, expected_size) in [(715, 0.0, 128), (716, 1.0, 128), (717, 5.0, 240), (718, 6.0, 240)] {
            let mut input = ProjectileRecord::default();
            input.projectile_type = projectile_type;
            input.position_x = 100.25;
            input.position_y = -20.5;
            input.width = 14;
            input.height = 30;
            input.ai[0] = ai;
            let mut staged = ProjectileRecord::default();
            let mut damage = KillCommand::default();
            assert_eq!(trs_projectile_ai147_damage_probe(&input, &mut staged, &mut damage), 0);
            let damage_kind = damage.kind;
            assert_eq!(damage_kind, KILL_COMMAND_DAMAGE);
            let mut explosion = KillCommand::default();
            assert_eq!(trs_projectile_ai147_explosion_probe(&staged, &mut explosion), 0);
            let payload = (explosion.kind, explosion.ints[0], explosion.ints[1], explosion.ints[2], explosion.floats[0], explosion.floats[1], explosion.floats[2]);
            let expected_position = if expected_size == 128 { (43.25, -69.5) } else { (-12.75, -125.5) };
            assert_eq!(payload, (KILL_COMMAND_AI147_EXPLOSION, projectile_type, expected_size, expected_size, expected_position.0, expected_position.1, ai));
        }
    }

    #[test]
    fn ai147_explosion_probe_rejects_unstaged_and_invalid_inputs_transactionally() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut input = ProjectileRecord::default();
        input.projectile_type = 715;
        input.width = 127;
        input.height = 128;
        let mut command = KillCommand::default();
        command.kind = 444;
        assert_eq!(trs_projectile_ai147_explosion_probe(&input, &mut command), -11);
        let after_unstaged = command.kind;
        assert_eq!(after_unstaged, 444);
        input.projectile_type = 714;
        assert_eq!(trs_projectile_ai147_explosion_probe(&input, &mut command), -10);
        let after_unsupported = command.kind;
        assert_eq!(after_unsupported, 444);
        assert_eq!(trs_projectile_ai147_explosion_probe(std::ptr::null(), &mut command), -1);
        let after_null = command.kind;
        assert_eq!(after_null, 444);
    }

    #[test]
    fn ai147_kill_pump_orders_sound_damage_service_and_native_tile_rules() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, expected_size, expected_radius) in [(715, 128, 0), (716, 128, 3), (717, 240, 0), (718, 240, 5)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.who_am_i = 41;
            record.position_x = 100.25;
            record.position_y = -20.5;
            record.width = 14;
            record.height = 30;
            record.damage = 77;
            record.ai[0] = (projectile_type - 715) as f32;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let sound = (command.kind, command.ints[0], command.ints[1]);
            assert_eq!(sound, (KILL_COMMAND_VISUAL_RECIPE, 71, projectile_type));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let damage = (command.kind, state.record.width, state.record.height);
            assert_eq!(damage, (KILL_COMMAND_DAMAGE, expected_size, expected_size));
            let damaged = KillHostResult { status: 0, has_projectile_delta: 1, record: state.record, aux: state.aux, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damaged, &mut command), 0);
            let service = (command.kind, command.ints[0], command.ints[1], command.ints[2]);
            assert_eq!(service, (KILL_COMMAND_AI147_EXPLOSION, projectile_type, expected_size, expected_size));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if expected_radius == 0 {
                let done = command.kind;
                assert_eq!(done, KILL_COMMAND_DONE);
            } else {
                let tile = (command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1]);
                assert_eq!(tile, (KILL_COMMAND_EXPLODE_TILES, expected_radius, projectile_type, 107.25, -5.5));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
                let done = command.kind;
                assert_eq!(done, KILL_COMMAND_DONE);
            }
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_state = (output.active, output.width, output.height);
            assert_eq!(final_state, (0, expected_size, expected_size));
        }
    }

    #[test]
    fn ai147_tile_effect_requires_local_owner_and_destructive_types() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.owner = 7;
        record.width = 128;
        record.height = 128;
        for projectile_type in [715, 717] {
            record.projectile_type = projectile_type;
            assert!(stage_ai147_tile_effect(&record, 7).is_none());
        }
        record.projectile_type = 716;
        assert!(stage_ai147_tile_effect(&record, 8).is_none());
        record.projectile_type = 718;
        assert!(stage_ai147_tile_effect(&record, 8).is_none());
    }

    #[test]
    fn type589_kill_selects_color_and_exact_visual_recipe_payload() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (ai, expected_color) in [(-1.0, 0), (0.0, 0), (1.0, 1), (2.0, 2), (3.0, 3), (4.0, 4), (5.0, 0), (f32::NAN, 0)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 589;
            record.owner = 8;
            record.position_x = 12.25;
            record.position_y = -7.5;
            record.width = 10;
            record.height = 10;
            record.ai[1] = ai;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.ints[3], command.ints[4], command.floats[0], command.floats[1]);
            assert_eq!(payload, (KILL_COMMAND_VISUAL_RECIPE, 72, 589, expected_color, 10, 10, 12.25, -7.5));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_state = (output.active, output.projectile_type, output.ai[1].to_bits());
            assert_eq!(final_state, (0, 589, ai.to_bits()));
        }
    }

    #[test]
    fn type502_kill_preserves_trail_and_requests_rainbow_dust_recipe() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 502;
        record.owner = 8;
        record.width = 16;
        record.height = 16;
        record.trail_length = 6;
        let mut aux = ProjectileAux::default();
        for index in 0..record.trail_length as usize {
            aux.old_pos_x[index] = if index == 2 { 0.0 } else { 20.0 + index as f32 * 3.0 };
            aux.old_pos_y[index] = if index == 2 { 0.0 } else { 30.0 + index as f32 * 2.0 };
        }
        let original_aux = aux;
        let context = KillContext { my_player: 7, net_mode: 0, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &aux, &context, &mut state, &mut command), 0);
        let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.ints[3], command.ints[4]);
        assert_eq!(payload, (KILL_COMMAND_VISUAL_RECIPE, 73, 502, 16, 16, 6));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_state = (output.active, output.projectile_type, output.trail_length);
        assert_eq!(final_state, (0, 502, 6));
        assert_eq!(output_aux, original_aux);
    }

    #[test]
    fn pure_dust_deaths_select_exact_type836_and_type1092_recipes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, recipe, width, height) in [(836, 74, 22, 18), (1092, 75, 14, 28)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.position_x = -12.5;
            record.position_y = 41.25;
            record.width = width;
            record.height = height;
            let context = KillContext { my_player: 7, net_mode: 0, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.ints[3], command.floats[0], command.floats[1]);
            assert_eq!(payload, (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type, width, height, -12.5, 41.25));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            let final_state = (output.active, output.projectile_type, output.width, output.height);
            assert_eq!(final_state, (0, projectile_type, width, height));
        }
    }

    #[test]
    fn type510_orders_visuals_then_local_owner_spawn_burst() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for owner in [7, 8] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 510;
            record.owner = owner;
            record.damage = 63;
            record.position_x = 10.5;
            record.position_y = 20.25;
            record.width = 14;
            record.height = 18;
            record.old_velocity_x = -3.5;
            record.old_velocity_y = 4.25;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 76, 510));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if owner == context.my_player {
                let payload = (command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1], command.floats[2], command.floats[3]);
                assert_eq!(payload, (KILL_COMMAND_TYPE510_BURST, 63, 7, 17.5, 29.25, -3.5, 4.25));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
            let mut output = ProjectileRecord::default();
            let mut output_aux = ProjectileAux::default();
            assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
            assert_eq!((output.active, output.projectile_type), (0, 510));
        }
    }

    #[test]
    fn world_randomization_deaths_gate_service_by_network_mode() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [868, 869, 996] {
            for net_mode in [0, 1, 2] {
                let mut record = ProjectileRecord::default();
                record.active = 1;
                record.projectile_type = projectile_type;
                record.owner = 6;
                record.position_x = 31.25;
                record.position_y = -8.5;
                record.width = 18;
                record.height = 22;
                let context = KillContext { my_player: 7, net_mode, dont_cancel_channel: 1, ..KillContext::default() };
                let mut state = KillPumpState::default();
                let mut command = KillCommand::default();
                assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
                assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 77, projectile_type));
                let ok = KillHostResult { status: 0, ..KillHostResult::default() };
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
                if net_mode != 1 {
                    let payload = (command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1]);
                    assert_eq!(payload, (KILL_COMMAND_WORLD_RANDOMIZATION, projectile_type, 6, 40.25, 2.5));
                    assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
                }
                let done = command.kind;
                assert_eq!(done, KILL_COMMAND_DONE);
            }
        }
    }

    #[test]
    fn type408_selects_exact_dust_and_gore_recipe_without_state_mutation() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 408;
        record.owner = 8;
        record.position_x = 12.5;
        record.position_y = 19.25;
        record.width = 20;
        record.height = 24;
        record.velocity_x = -3.0;
        record.velocity_y = 4.5;
        let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.ints[3], command.floats[0], command.floats[1], command.floats[2], command.floats[3]);
        assert_eq!(payload, (KILL_COMMAND_VISUAL_RECIPE, 78, 408, 20, 24, 12.5, 19.25, -3.0, 4.5));
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
        let mut output = ProjectileRecord::default();
        let mut output_aux = ProjectileAux::default();
        assert_eq!(trs_projectile_kill_commit(&state, &mut output, &mut output_aux), 0);
        let final_state = (output.active, output.position_x, output.position_y, output.width, output.height, output.velocity_x, output.velocity_y);
        assert_eq!(final_state, (0, 12.5, 19.25, 20, 24, -3.0, 4.5));
    }

    #[test]
    fn type385_orders_visuals_then_exact_close_spawn_for_both_difficulties() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (expert_mode, direction, expected_damage, expected_x, expected_velocity_x) in
            [(0, 1, 40, 90.0, -0.01), (1, -1, 25, 150.0, 0.01)]
        {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 385;
            record.owner = 7;
            record.position_x = 100.0;
            record.position_y = 200.0;
            record.width = 40;
            record.height = 20;
            record.direction = direction;
            record.ai[1] = 0.0;
            let context = KillContext { my_player: 7, expert_mode, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 79, 385));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2], command.floats[3], command.floats[4], command.floats[5], command.floats[6]);
            assert_eq!(payload, (KILL_COMMAND_TYPE385_SPAWN, 384, expected_damage, 7, expected_x, 206.0, expected_velocity_x, 0.0, 4.0, 16.0, 15.0));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn types424_to_426_center_scaled_geometry_and_order_visual_damage_tail() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [424, 425, 426] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.position_x = 10.25;
            record.position_y = 20.5;
            record.width = 31;
            record.height = 22;
            record.scale = 1.25;
            record.local_ai[1] = 4.0;
            record.max_penetrate = 9;
            let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let visual = (command.kind, command.ints[0], command.ints[1], state.record.position_x, state.record.position_y, state.record.width, state.record.height);
            assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 80, projectile_type, -54.75, -48.5, 160, 160));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let damage = (command.kind, state.record.local_ai[1], state.record.max_penetrate);
            assert_eq!(damage, (KILL_COMMAND_DAMAGE, -1.0, 0));
            let damage_result = KillHostResult { status: 0, has_projectile_delta: 1, record: state.record, aux: state.aux, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage_result, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 81, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn types1037_and_1049_order_network_sound_resize_damage_and_wet_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type, final_size, expected_x, expected_y, wet) in
            [(1037, 64, -6.75, -0.5, 0), (1049, 112, -30.75, -24.5, 1)]
        {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.who_am_i = 44;
            record.key = 123;
            record.position_x = 10.25;
            record.position_y = 20.5;
            record.width = 31;
            record.height = 22;
            record.scale = 1.25;
            record.wet = wet;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 44));
            let ok = KillHostResult { status: 0, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.floats[0], command.floats[1]), (KILL_COMMAND_VISUAL_RECIPE, 82, 10.25, 20.5));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let damage_state = (command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.local_ai[1], state.record.max_penetrate);
            assert_eq!(damage_state, (KILL_COMMAND_DAMAGE, expected_x, expected_y, final_size, final_size, -1.0, 0));
            let damage_result = KillHostResult { status: 0, has_projectile_delta: 1, record: state.record, aux: state.aux, ..KillHostResult::default() };
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage_result, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_VISUAL_RECIPE, 83, projectile_type, wet as i32));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let network_kill = command.kind;
            assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
        }
    }

    #[test]
    fn legacy_visual_family_selects_exact_recipes_and_gates_child_groups() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe, expects_group) in [(399, 84, true), (323, 85, false), (378, 86, false), (1097, 87, true)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.position_x = 10.0;
            record.position_y = 20.0;
            record.width = 30;
            record.height = 40;
            record.velocity_x = -3.5;
            record.velocity_y = 4.25;
            record.damage = 61;
            record.knock_back = 5.5;
            record.ai[1] = if projectile_type == 1097 { 1.0 } else { 0.0 };
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if expects_group {
                let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2], command.floats[3], command.floats[4], command.floats[5]);
                assert_eq!(payload, (KILL_COMMAND_LEGACY_CHILD_GROUP, projectile_type, 61, 7, 25.0, 40.0, -3.5, 4.25, 5.5, record.ai[1]));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }

        let mut gated = ProjectileRecord::default();
        gated.active = 1;
        gated.projectile_type = 1097;
        gated.owner = 7;
        gated.ai[1] = 2.0;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&gated, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn weapon_death_family_selects_exact_recipes_and_type837_sound_gate() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(270, 88), (837, 88), (265, 89), (355, 90), (304, 91), (263, 92), (261, 93), (928, 94)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.penetrate = 3;
            record.max_penetrate = if projectile_type == 837 { 3 } else { 9 };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2]);
            let sound = if projectile_type == 837 { 0 } else if projectile_type == 270 { 1 } else { (record.penetrate != record.max_penetrate) as i32 };
            assert_eq!(payload, (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type, sound));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }

        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 837;
        record.owner = 8;
        record.penetrate = 2;
        record.max_penetrate = 3;
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let sound = command.ints[2];
        assert_eq!(sound, 1);
    }

    #[test]
    fn legacy_child_effect_family_preserves_visual_gates_and_type229_group_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe, dust_type) in [(229, 95, 0), (239, 96, 154), (245, 96, 114), (264, 96, 54), (206, 97, 0), (225, 97, 0), (227, 98, 0), (120, 99, 0)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = if projectile_type == 229 { 7 } else { 8 };
            record.position_x = 10.0;
            record.position_y = 20.0;
            record.width = 30;
            record.height = 40;
            record.velocity_x = -2.0;
            record.velocity_y = 3.0;
            record.damage = 77;
            record.knock_back = 4.5;
            record.alpha = 200;
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type, dust_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if projectile_type == 229 {
                let payload = (command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0], command.floats[1], command.floats[2], command.floats[3]);
                assert_eq!(payload, (KILL_COMMAND_LEGACY_CHILD_GROUP, 229, 77, 7, 25.0, 40.0, -2.0, 3.0));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }

        for (projectile_type, alpha) in [(239, 0), (245, 0), (264, 0), (206, 255)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.velocity_y = 0.0;
            record.alpha = alpha;
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn dense_random_visual_family_selects_exact_host_recipes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(181, 100), (189, 100), (566, 100), (178, 101), (289, 102)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.position_x = 10.25;
            record.position_y = 20.5;
            record.width = 30;
            record.height = 40;
            record.velocity_x = -2.5;
            record.velocity_y = 3.75;
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn chain_visual_family_selects_exact_host_recipes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(475, 103), (505, 103), (506, 103), (171, 103), (1124, 104), (166, 105), (158, 106), (159, 106), (160, 106), (161, 106)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.ai[0] = 17.0;
            record.ai[1] = 0.0;
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn type117_orders_visual_before_owner_local_child_pair() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 117;
        record.owner = 7;
        record.damage = 81;
        record.position_x = 10.0;
        record.position_y = 20.0;
        record.width = 30;
        record.height = 40;
        record.velocity_x = -2.5;
        record.velocity_y = 3.75;
        let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 107));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_LEGACY_CHILD_GROUP, 117, 81, 7));
        assert_eq!((command.floats[0], command.floats[1], command.floats[2], command.floats[3]), (25.0, 40.0, -2.5, 3.75));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);

        record.owner = 8;
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn non_pet_visual_roots_preserve_dynamic_pet_gate() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(191, 108), (192, 108), (193, 108), (194, 108), (1024, 109), (93, 110)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            let context = KillContext { my_player: 7, dont_cancel_channel: 1, projectile_is_pet: 0, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, recipe));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }

        for projectile_type in [1024, 93] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            let context = KillContext { my_player: 7, dont_cancel_channel: 1, projectile_is_pet: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }

        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 191;
        record.owner = 8;
        let context = KillContext { my_player: 7, dont_cancel_channel: 1, projectile_is_pet: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 108));
    }

    #[test]
    fn type99_visual_state_group_orders_network_spider_and_velocity_mutation() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for projectile_type in [99, 1013, 727, 1021, 1054, 1055] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.who_am_i = 42;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, projectile_is_pet: 0, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            if projectile_type == 1054 {
                let spider = command.kind;
                assert_eq!(spider, KILL_COMMAND_SPAWN_SPIDER);
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 42));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 111, projectile_type));
            let mut expected_x = 0.25f32;
            let mut expected_y = -0.5f32;
            if matches!(projectile_type, 99 | 1013 | 727 | 1021) {
                for _ in 0..30 { expected_x *= 1.9; expected_y *= 1.9; }
            }
            assert_eq!((state.record.velocity_x, state.record.velocity_y), (expected_x, expected_y));
        }

        for projectile_type in [99, 1054] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, projectile_is_pet: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            if projectile_type == 1054 {
                let spider = command.kind;
                assert_eq!(spider, KILL_COMMAND_SPAWN_SPIDER);
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn types_1005_and_763_preserve_per_iteration_velocity_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, count, scale, recipe) in
            [(1005, 10, 1.6f32, 112), (763, 4, 1.9f32, 113)]
        {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(
                trs_projectile_kill_begin(
                    &record,
                    &ProjectileAux::default(),
                    &context,
                    &mut state,
                    &mut command,
                ),
                0
            );
            assert_eq!(
                (command.kind, command.ints[0], command.ints[1]),
                (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type)
            );
            let mut expected_x = 0.25f32;
            let mut expected_y = -0.5f32;
            for _ in 0..count {
                expected_x *= scale;
                expected_y *= scale;
            }
            assert_eq!((state.record.velocity_x, state.record.velocity_y), (expected_x, expected_y));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn type_772_orders_visual_velocity_and_owner_geode_drop() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 772;
        record.owner = 7;
        record.position_x = 20.25;
        record.position_y = 30.5;
        record.width = 18;
        record.height = 22;
        record.velocity_x = 0.25;
        record.velocity_y = -0.5;
        let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 114, 772));
        let mut expected_x = 0.25f32;
        let mut expected_y = -0.5f32;
        for _ in 0..6 { expected_x *= 1.9; expected_y *= 1.9; }
        assert_eq!((state.record.velocity_x, state.record.velocity_y), (expected_x, expected_y));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.floats[0], command.floats[1]), (KILL_COMMAND_GEODE_DROP, 7, 29.25, 41.5));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);

        record.owner = 8;
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn type_1078_orders_random_item_sound_resize_damage_and_visuals() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1078;
        record.owner = 7;
        record.position_x = 100.25;
        record.position_y = 200.5;
        record.width = 21;
        record.height = 23;
        record.scale = 1.25;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.floats[0], command.floats[1]), (KILL_COMMAND_TYPE1078_RANDOM_ITEM, 7, 110.75, 212.0));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 115));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height), (KILL_COMMAND_DAMAGE, 78.25, 179.5, 64, 64));
        let damage = KillHostResult { status: 0, has_projectile_delta: 1, record: state.record, aux: state.aux, ..KillHostResult::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 116));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let network_kill = command.kind;
        assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let done = command.kind;
        assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn type_655_orders_visual_velocity_and_wet_or_dry_spawn_service() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for wet in [0u8, 1u8] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 655;
            record.owner = 7;
            record.wet = wet;
            record.position_x = 20.25;
            record.position_y = 30.5;
            record.width = 18;
            record.height = 22;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 117));
            let mut expected_x = 0.25f32;
            let mut expected_y = -0.5f32;
            for _ in 0..30 { expected_x *= 1.9; expected_y *= 1.9; }
            assert_eq!((state.record.velocity_x, state.record.velocity_y), (expected_x, expected_y));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1]), (KILL_COMMAND_TYPE655_SPAWNS, 7, wet as i32, 29.25, 41.5));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let network_kill = command.kind;
            assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
        }

        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 655;
        let context = KillContext { net_mode: 1, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        let network_kill = command.kind;
        assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
    }

    #[test]
    fn types_728_and_729_select_their_visual_recipes_without_state_changes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(728, 118), (729, 119)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.position_x = 20.25;
            record.position_y = 30.5;
            record.width = 18;
            record.height = 22;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, recipe, projectile_type));
            assert_eq!(state.record, record);
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn types_724_725_726_907_and_1133_share_visual_recipe_without_state_changes() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for projectile_type in [724, 725, 726, 907, 1133] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 8;
            record.position_x = 20.25;
            record.position_y = 30.5;
            record.width = 18;
            record.height = 22;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { my_player: 7, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 120, projectile_type));
            assert_eq!(state.record, record);
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn type_723_orders_visual_then_owner_ai_gated_item_request() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (owner, my_player, ai2, expect_drop) in [(7, 7, 1.0, true), (8, 7, 1.0, false), (7, 7, 0.0, false)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = 723;
            record.owner = owner;
            record.ai[2] = ai2;
            record.position_x = 20.25;
            record.position_y = 30.5;
            record.width = 18;
            record.height = 22;
            let context = KillContext { my_player, net_mode: 0, dont_cancel_channel: 1, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_VISUAL_RECIPE, 121));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            if expect_drop {
                assert_eq!((command.kind, command.ints[0], command.ints[1], command.floats[0], command.floats[1]), (KILL_COMMAND_TYPE723_ITEM_DROP, 4143, 7, 29.25, 41.5));
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            }
            let done = command.kind;
            assert_eq!(done, KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn legacy_magic_visual_and_tracked_sound_roots_keep_state_and_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(967, 122), (1026, 123), (177, 124)] {
            let mut record = ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;
            let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);
            assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,recipe));assert_eq!(state.record,record);
            assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        }
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=969;record.owner=8;record.local_ai[1]=19.25;
        let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.floats[0]),(KILL_COMMAND_STOP_TRACKED_SOUND,19.25));
        assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        record.projectile_type=1134;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
    }

    #[test]
    fn types_91_and_92_order_visual_then_exact_owner_ai_spawn_gate() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (projectile_type,owner,my_player,ai0,expect_spawn) in [(91,7,7,0.0,true),(92,7,7,1.0,true),(92,7,7,0.0,false),(91,8,7,0.0,false)] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=owner;record.damage=90;record.knock_back=2.5;record.position_x=20.25;record.position_y=30.5;record.ai[0]=ai0;
            let context=KillContext{my_player,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,125));
            assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
            if expect_spawn { assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_LEGACY_MAGIC_91_SPAWN,projectile_type,90,owner));assert_eq!((command.floats[0],command.floats[1],command.floats[2],command.floats[3]),(20.25,30.5,2.5,ai0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0); }
            let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn type_89_orders_visual_then_owner_gated_two_child_service() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (owner,my_player,expect_spawn) in [(7,7,true),(8,7,false)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=89;record.owner=owner;record.damage=91;record.knock_back=2.5;record.position_x=20.25;record.position_y=30.5;record.velocity_x=3.25;record.velocity_y=-4.5;let context=KillContext{my_player,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,126));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);if expect_spawn{assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_LEGACY_MAGIC_91_SPAWN,89,91,owner));assert_eq!((command.floats[0],command.floats[1],command.floats[4],command.floats[5]),(20.25,30.5,3.25,-4.5));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn legacy_state_visual_roots_select_exact_recipes_without_mutation() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (projectile_type,recipe) in [(118,127),(119,127),(128,127),(359,127),(309,128),(308,129)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;record.position_x=20.25;record.position_y=30.5;record.width=18;record.height=22;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));assert_eq!(state.record,record);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn type_1120_resizes_rewrites_immunity_damages_and_restores_size() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=1120;record.owner=8;record.position_x=100.0;record.position_y=200.0;record.width=22;record.height=22;record.penetrate=3;record.max_penetrate=4;record.local_npc_hit_cooldown=9;let mut aux=ProjectileAux::default();aux.local_npc_immunity[0]=9;aux.local_npc_immunity[1]=8;aux.local_npc_immunity[2]=-1;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&aux,&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,130));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,state.record.position_x,state.record.position_y,state.record.width,state.record.height,state.record.penetrate,state.record.max_penetrate),(KILL_COMMAND_DAMAGE,55.0,155.0,112,112,-1,-1));let immunity=state.aux.local_npc_immunity;assert_eq!((immunity[0],immunity[1],immunity[2]),(9,0,0));let damage=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage,&mut command),0);assert_eq!((state.record.position_x,state.record.position_y,state.record.width,state.record.height),(100.0,200.0,22,22));let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_019_presentation_roots_select_recipes_without_state_mutation() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (projectile_type,recipe) in [(731,131),(1115,132),(337,133),(377,134),(379,134)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;record.ai[0]=37.5;record.position_x=20.25;record.position_y=30.5;record.width=18;record.height=22;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type,37.5));assert_eq!(state.record,record);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn gem_staff_aoe_uses_feature_bits_and_restores_hitbox_after_damage() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (bits,expected_damage) in [(8u32,35),(8|16,58),(8|4,43),(8|32,70),(8|16|32,70),(8|32|128,35)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=121;record.owner=8;record.ai[0]=f32::from_bits(bits);record.position_x=100.0;record.position_y=200.0;record.width=22;record.height=22;record.damage=100;record.knock_back=4.0;record.penetrate=3;record.max_penetrate=4;record.local_npc_hit_cooldown=9;let mut aux=ProjectileAux::default();aux.local_npc_immunity[0]=9;aux.local_npc_immunity[1]=8;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&aux,&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[2]),(KILL_COMMAND_VISUAL_RECIPE,135,1));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,state.record.width,state.record.height,state.record.damage,state.record.knock_back,state.record.penetrate,state.record.max_penetrate),(KILL_COMMAND_DAMAGE,160,160,expected_damage,1.4,-1,-1));let immunity=state.aux.local_npc_immunity;assert_eq!((immunity[0],immunity[1]),(9,0));let damage=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage,&mut command),0);assert_eq!((state.record.position_x,state.record.position_y,state.record.width,state.record.height),(100.0,200.0,22,22));let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn type80_orders_optional_visual_before_prestate_tile_kill() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (ai0,first_kind) in [(0.0,KILL_COMMAND_VISUAL_RECIPE),(-1.0,KILL_COMMAND_TYPE80_KILL_TILE)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=80;record.ai[0]=ai0;record.position_x=160.0;record.position_y=320.0;let context=KillContext{my_player:7,dont_cancel_channel:1,type80_tile_x:10,type80_tile_y:20,type80_tile_present:1,type80_tile_active:1,type80_tile_is_127:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let first=command.kind;assert_eq!(first,first_kind);if first_kind==KILL_COMMAND_VISUAL_RECIPE{let recipe=command.ints[0];assert_eq!(recipe,136);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_TYPE80_KILL_TILE,10,20));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=80;record.ai[0]=-1.0;let context=KillContext{my_player:7,dont_cancel_channel:1,type80_tile_present:1,type80_tile_active:0,type80_tile_is_127:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_020_elemental_visual_roots_select_exact_shared_recipes() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,recipe) in [(76,137),(77,137),(78,137),(55,138),(719,138),(51,139),(267,139),(2,140),(82,140)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));assert_eq!(state.record,record);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn types477_and479_emit_one_ordered_hit_tiles_recipe() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for projectile_type in [477,479] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.position_x=20.0;record.position_y=30.0;record.velocity_x=2.5;record.velocity_y=-1.5;record.width=18;record.height=22;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,141,projectile_type));assert_eq!(state.record,record);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn p23_021_legacy_roots_select_exact_visual_recipes() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,recipe) in [(474,142),(172,143),(103,144),(278,145),(3,146),(48,146),(54,146),(599,146),(909,146),(330,147),(4,148),(5,149)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));assert_eq!(state.record,record);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn falling_star_roots_select_recipe_and_type503_halves_velocity_once() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for projectile_type in [9,12,503,955] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.velocity_x=6.0;record.velocity_y=-10.0;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,150,projectile_type));let expected=if projectile_type==503{(3.0,-5.0)}else{(6.0,-10.0)};assert_eq!((state.record.velocity_x,state.record.velocity_y),expected);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn type281_orders_visual_then_conditional_damage_and_hostile_flag() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (ai0,damage,visual,damages,hostile) in [(-3.0,50,false,false,false),(-2.0,50,true,true,true),(0.0,50,true,true,false),(0.0,0,true,false,false)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=281;record.ai[0]=ai0;record.damage=damage;record.position_x=100.0;record.position_y=200.0;record.width=18;record.height=22;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);if visual{assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,151));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}if damages{assert_eq!((command.kind,state.record.position_x,state.record.position_y,state.record.width,state.record.height),(KILL_COMMAND_DAMAGE,45.0,147.0,128,128));assert_eq!((state.record.flags_0&(1<<6)!=0),hostile);let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn types162_and240_order_visual_before_persistent_damage_hitbox() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,recipe,size,x,y) in [(162,152,144,37.0,139.0),(240,153,96,61.0,163.0)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.position_x=100.0;record.position_y=200.0;record.width=18;record.height=22;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);if projectile_type==162{assert_eq!((command.kind,state.record.position_x,state.record.position_y,state.record.width,state.record.height),(KILL_COMMAND_DAMAGE,77.0,179.0,64,64));let first=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&first,&mut command),0);}assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,recipe));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,state.record.position_x,state.record.position_y,state.record.width,state.record.height),(KILL_COMMAND_DAMAGE,x,y,size,size));let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn p23_023v_selects_presentation_and_hit_tiles_recipes() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,recipe) in [(282,154),(284,155),(285,156),(287,156)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn p23_023d2_orders_damage_motion_and_static_immunity_reset() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());for projectile_type in [283,286] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=7;record.position_x=100.0;record.position_y=200.0;record.width=20;record.height=30;record.old_velocity_x=3.0;record.old_velocity_y=4.0;record.id_static_npc_hit_cooldown=17;let context=KillContext{my_player:7,dont_cancel_channel:1,game_update_count:1000,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();let ok=KillHostResult{status:0,..KillHostResult::default()};assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,if projectile_type==283{157}else{158}));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,state.record.width,state.record.height,state.record.id_static_npc_hit_cooldown),(KILL_COMMAND_DAMAGE,80,80,5));let local_ai_1=state.record.local_ai[1];assert_eq!(local_ai_1,-1.0);let damage_count=if projectile_type==283{3}else{1};for damage_index in 0..damage_count {let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);if damage_index+1<damage_count{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DAMAGE);}}assert_eq!((command.kind,command.ints[0] as u32,command.ints[1]),(KILL_COMMAND_RESET_STATIC_IMMUNITY,1017,0));if projectile_type==283{assert_eq!((state.record.active,state.record.position_x,state.record.position_y),(1,142.0,271.0));}assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
    }

    #[test]
    fn p23_024_shared_hit_tiles_family_selects_recipe_156() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};for projectile_type in [14,20,36,83,84,88,100,104,110,180,207,242,257,259,279,302,357,389,576,577,876,968] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,156,projectile_type));}
    }

    #[test]
    fn p23_025v_special_visual_tails_select_exact_recipes() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};for (projectile_type,recipe) in [(981,159),(1006,160),(660,161),(712,162),(638,163)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));}
    }

    #[test]
    fn p23_025i_return_items_obey_owner_and_no_drop_gate() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,item) in [(761,4343),(762,4344)] {for (owner,no_drop,returns) in [(7,false,true),(8,false,false),(7,true,false)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=owner;record.position_x=10.0;record.position_y=20.0;record.width=8;record.height=12;if no_drop{record.flags_0|=1<<3;}let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,164));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);if returns{assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0],command.floats[1]),(KILL_COMMAND_RETURN_ITEM,item,owner,14.0,26.0));}else{let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}}}
    }

    #[test]
    fn p23_026_compact_legacy_visuals_select_exact_variants() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};for (projectile_type,recipe) in [(15,165),(321,165),(253,166),(95,167),(96,167),(17,168),(31,169),(42,169),(411,170),(412,170),(413,170),(414,170)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));}
    }

    #[test]
    fn p23_027_compact_legacy_visuals_select_exact_variants() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};for (projectile_type,recipe) in [(109,171),(39,172),(71,172),(179,172),(40,172),(21,173),(471,173),(532,173),(1111,173),(583,174),(584,175)] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));}
    }

    #[test]
    fn p23_028_legacy_visuals_and_type41_damage_preserve_order() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for (projectile_type,recipe) in [(24,176),(27,177),(38,178),(44,179),(45,179),(41,180)] {for owner in if projectile_type==41{[7,8].as_slice()}else{[8].as_slice()} {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=*owner;record.position_x=100.0;record.position_y=200.0;record.width=15;record.height=17;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);if projectile_type==41&&*owner==7{assert_eq!((command.kind,state.record.penetrate,state.record.position_x,state.record.position_y,state.record.width,state.record.height),(KILL_COMMAND_DAMAGE,-1,75.0,176.0,64,64));let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}}
    }

    #[test]
    fn p23_029_complex_legacy_effects_preserve_state_and_command_order() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};for projectile_type in [514,306,469,183] {for owner in [7,8] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=owner;record.damage=80;record.knock_back=6.0;record.position_x=100.0;record.position_y=200.0;record.width=15;record.height=17;record.old_velocity_x=3.0;record.old_velocity_y=4.0;let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);if projectile_type!=469{assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,match projectile_type{514=>181,306=>182,_=>183}));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}if owner==7&&projectile_type==514{assert_eq!((command.kind,state.record.penetrate,state.record.position_x,state.record.position_y,state.record.width,state.record.height,state.record.ai[0]),(KILL_COMMAND_DAMAGE,-1,51.0,152.0,112,112,2.0));let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}else if owner==7{assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_COMPLEX_LEGACY_SPAWN,projectile_type,80,7));assert_eq!((command.floats[0],command.floats[1],command.floats[2],command.floats[3],command.floats[4]),(100.0,200.0,3.0,4.0,6.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}}
    }


    #[test]
    fn type99_item_pair_orders_visual_and_exact_owner_drop() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, item) in [(1014, 29), (1057, 5523)] {
            let mut record = ProjectileRecord::default();
            record.active = 1;
            record.projectile_type = projectile_type;
            record.owner = 7;
            record.who_am_i = 42;
            record.position_x = 10.0;
            record.position_y = 20.0;
            record.width = 30;
            record.height = 40;
            record.velocity_x = 0.25;
            record.velocity_y = -0.5;
            let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, projectile_is_pet: 0, ..KillContext::default() };
            let mut state = KillPumpState::default();
            let mut command = KillCommand::default();
            assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
            assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 42));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 111, projectile_type));
            assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
            assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_TYPE99_ITEM_DROP, item, 7));
            assert_eq!((command.floats[0], command.floats[1]), (25.0, 40.0));
            if projectile_type == 1014 {
                let mut x = 0.25f32;
                let mut y = -0.5f32;
                for _ in 0..30 { x *= 1.9; y *= 1.9; }
                assert_eq!((state.record.velocity_x, state.record.velocity_y), (x, y));
            } else {
                assert_eq!((state.record.velocity_x, state.record.velocity_y), (0.25, -0.5));
            }
        }
    }

    #[test]
    fn type1048_orders_visual_velocity_and_poop_spread() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1048;
        record.owner = 7;
        record.who_am_i = 42;
        record.position_x = 160.0;
        record.position_y = 320.0;
        record.width = 32;
        record.height = 16;
        record.velocity_x = 0.25;
        record.velocity_y = -0.5;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, projectile_is_pet: 0, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 42));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 111, 1048));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1], command.ints[2], command.floats[0]), (KILL_COMMAND_WORLD_SPREAD, 7, 11, 20, 2.0));
        let mut x = 0.25f32;
        let mut y = -0.5f32;
        for _ in 0..30 { x *= 1.9; y *= 1.9; }
        assert_eq!((state.record.velocity_x, state.record.velocity_y), (x, y));

        let client_context = KillContext { net_mode: 1, ..context };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &client_context, &mut state, &mut command), 0);
        assert_eq!(trs_projectile_kill_resume(&mut state, &client_context, &ok, &mut command), 0);
        let visual = (command.kind, command.ints[0]);
        assert_eq!(visual, (KILL_COMMAND_VISUAL_RECIPE, 111));
        assert_eq!(trs_projectile_kill_resume(&mut state, &client_context, &ok, &mut command), 0);
        let network_kill = command.kind;
        assert_eq!(network_kill, KILL_COMMAND_NETWORK_KILL);
    }

    #[test]
    fn type1053_stages_exact_sixty_four_pixel_visual_geometry() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = 1053;
        record.owner = 7;
        record.who_am_i = 42;
        record.position_x = 100.25;
        record.position_y = 200.5;
        record.width = 31;
        record.height = 33;
        let context = KillContext { my_player: 7, net_mode: 2, dont_cancel_channel: 1, projectile_is_pet: 0, ..KillContext::default() };
        let mut state = KillPumpState::default();
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        assert_eq!((command.kind, command.ints[0]), (KILL_COMMAND_PROJECTILE_NET_UPDATE, 42));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
        assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 111, 1053));
        assert_eq!((state.record.position_x, state.record.position_y, state.record.width, state.record.height), (83.25, 184.5, 64, 64));
    }

    #[test]
    fn p23_030_ai_style_34_variants_preserve_lifetime_integer_center_and_damage_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for projectile_type in [167, 168, 169, 170, 415, 416, 417, 418] {
            for owner in [7, 8] {
                let mut record = ProjectileRecord::default();
                record.active = 1; record.projectile_type = projectile_type; record.ai_style = 34;
                record.owner = owner; record.position_x = 100.0; record.position_y = 200.0;
                record.width = 15; record.height = 17; record.time_left = 92; record.penetrate = 3;
                let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
                let mut state = KillPumpState::default(); let mut command = KillCommand::default();
                assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
                assert_eq!((command.kind, command.ints[0], command.ints[1]), (KILL_COMMAND_VISUAL_RECIPE, 184, projectile_type));
                let staged_time_left = state.record.time_left;
                assert_eq!(staged_time_left, if owner == 7 { 0 } else { 60 });
                let ok = KillHostResult { status: 0, ..KillHostResult::default() };
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &ok, &mut command), 0);
                assert_eq!((command.kind, state.record.position_x, state.record.position_y, state.record.width, state.record.height, state.record.penetrate), (KILL_COMMAND_DAMAGE, 11.0, 112.0, 192, 192, -1));
                let damage = KillHostResult { status: 0, has_projectile_delta: 1, record: state.record, aux: state.aux, ..KillHostResult::default() };
                assert_eq!(trs_projectile_kill_resume(&mut state, &context, &damage, &mut command), 0);
                let done = command.kind; assert_eq!(done, KILL_COMMAND_DONE);
            }
        }

        let mut record = ProjectileRecord::default(); record.active = 1; record.projectile_type = 167;
        record.ai_style = 0; record.owner = 8; record.time_left = 92;
        let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
        let mut state = KillPumpState::default(); let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record, &ProjectileAux::default(), &context, &mut state, &mut command), 0);
        let done = command.kind; assert_eq!(done, KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_031_final_legacy_roots_preserve_geometry_services_and_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = KillContext { my_player: 7, dont_cancel_channel: 1, ..KillContext::default() };
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };
        for (projectile_type, recipe) in [(1023,185),(312,186),(246,187),(69,188),(70,188),(621,188),(114,189),(115,189),(116,189),(132,189),(156,189),(157,189),(173,189),(370,190),(371,190),(936,190)] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=7;record.position_x=100.0;record.position_y=200.0;record.width=15;record.height=17;record.damage=80;record.knock_back=6.0;record.old_velocity_x=3.0;record.old_velocity_y=4.0;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_VISUAL_RECIPE,recipe,projectile_type));
            if projectile_type==1023 {assert_eq!((state.record.position_x,state.record.position_y,state.record.width,state.record.height),(11.0,112.0,192,192));}
            if projectile_type==312 {assert_eq!((state.record.position_x,state.record.position_y,state.record.width,state.record.height),(96.0,197.0,22,22));}
            assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
            if matches!(projectile_type,1023|312|246) {
                let damage_kind=command.kind;assert_eq!(damage_kind,KILL_COMMAND_DAMAGE);
                let expected=match projectile_type{1023=>(11.0,112.0,192,192,0),312=>(43.0,144.0,128,128,0),_=>(32.0,133.0,150,150,-1)};assert_eq!((state.record.position_x,state.record.position_y,state.record.width,state.record.height,state.record.penetrate),expected);
                let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);
            }
            if projectile_type==246 {assert_eq!((command.kind,command.ints[0],command.floats[0],command.floats[1],command.floats[2],command.floats[3]),(KILL_COMMAND_LEGACY_CHILD_GROUP,246,107.0,208.0,3.0,4.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
            if matches!(projectile_type,69|70|621) {assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2],command.ints[3]),(KILL_COMMAND_WORLD_CONVERT,6,13,match projectile_type{69=>2,70=>1,_=>4},4));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
            if matches!(projectile_type,370|371|936) {assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0],command.floats[1],command.floats[2]),(KILL_COMMAND_AREA_BUFF,match projectile_type{370=>119,371=>120,_=>320},1800,107.5,208.5,80.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
            let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        }

        for projectile_type in [69,70,621,370,371,936,246] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=8;record.width=14;record.height=14;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
            if projectile_type==246 {let damage_kind=command.kind;assert_eq!(damage_kind,KILL_COMMAND_DAMAGE);let result=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}
            let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        }
    }

    #[test]
    fn p23_032_k01_roots_preserve_web_lightning_buff_and_damage_order() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let ok = KillHostResult { status: 0, ..KillHostResult::default() };

        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=472;record.owner=7;record.position_x=12.0;record.position_y=34.0;
        let context=KillContext{my_player:7,net_mode:0,dont_cancel_channel:1,get_good_world:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0],command.floats[1]),(KILL_COMMAND_SPAWN_WEBS,472,7,12.0,34.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,217));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);}

        for projectile_type in [1122,1091,1117] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=7;record.ai[2]=123.0;record.damage=44;record.width=10;record.height=12;record.position_x=20.0;record.position_y=30.0;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0]),(KILL_COMMAND_LIGHTNING_PREPARE,projectile_type,7,123.0));
            let mut prepared=state.record;prepared.local_ai[0]=if projectile_type==1117{3.0}else{2.0};prepared.penetrate=-1;prepared.max_penetrate=-1;let prepare=KillHostResult{status:0,has_projectile_delta:1,ints:[if projectile_type==1091{1}else{0},0,0,0],record:prepared,aux:state.aux};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&prepare,&mut command),0);{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DAMAGE);}
            let damage=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage,&mut command),0);
            if projectile_type==1117 {{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_SELF_HURT);}let hurt=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&hurt,&mut command),0);}
            {let kind=command.kind;assert_eq!(kind,KILL_COMMAND_LIGHTNING_CLEAR);}assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
            if projectile_type==1091 {assert_eq!((command.kind,command.ints[0],command.ints[1],command.floats[0],command.floats[1]),(KILL_COMMAND_LIGHTNING_TREE_CHILDREN,44,7,25.0,36.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
            {let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);}
        }

        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=1080;record.owner=7;record.position_x=10.0;record.position_y=20.0;record.width=20;record.height=20;
        let context=KillContext{my_player:7,net_mode:0,dont_cancel_channel:1,local_player_rect_valid:1,local_player_rect_x:15,local_player_rect_y:25,local_player_rect_width:10,local_player_rect_height:10,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_PLAYER_BUFF,7,120,600));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,191));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);}assert_eq!(state.record.active,0);

        for (projectile_type,size,recipe) in [(79,128,192),(16,128,193),(34,96,194)] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=7;record.position_x=100.0;record.position_y=200.0;record.width=10;record.height=12;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DAMAGE);}assert_eq!((state.record.width,state.record.height,state.record.penetrate,state.record.max_penetrate),(size,size,-1,-1));let damage=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage,&mut command),0);assert_eq!((state.record.width,state.record.height,command.kind,command.ints[0]),(10,12,KILL_COMMAND_VISUAL_RECIPE,recipe));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);{let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);}
        }
    }

    #[test]
    fn p23_033_k02_k03_roots_are_admitted_and_terminate_transactionally() {
        let _test = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let roots=[711,669,405,501,410,629,567,568,452,454,467,468,485,484,483,523,522,521,520,459,709,453,441,444,639,640,684,435,732,682,436,462,442,440,606,449,495,497,448];
        // Types 709 and 442 read the packed projectile snapshot (P23-FINAL-C3); an empty one selects nothing.
        let empty_projectiles=vec![K23TargetProjectileRecord::default();K23_PROJECTILE_SLOTS as usize];
        for projectile_type in roots {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=if matches!(projectile_type,453|483){8}else{7};record.position_x=100.0;record.position_y=200.0;record.width=20;record.height=30;record.damage=50;record.penetrate=2;record.time_left=94;record.scale=1.0;record.ai[1]=0.0;
            let context=KillContext{my_player:7,net_mode:0,dont_cancel_channel:1,owner_mount_ability_active:1,k23_target_projectiles:empty_projectiles.as_ptr(),k23_target_projectile_count:K23_PROJECTILE_SLOTS,k23_shield:K23ShieldRecord{valid:1,npc_index:0,npc_type:999,solar:0,vortex:0,nebula:0,stardust:0,max:100},..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0,"type {projectile_type}");
            let mut commands=0;let mut saw_recipe=false;let mut saw_service=false;let mut saw_damage=false;
            while command.kind!=KILL_COMMAND_DONE {
                commands+=1;assert!(commands<32,"type {projectile_type} did not terminate");saw_recipe|=command.kind==KILL_COMMAND_VISUAL_RECIPE;saw_service|=matches!(command.kind,KILL_COMMAND_K23_SERVICE|KILL_COMMAND_K23_RNG_RANGE|KILL_COMMAND_K23_EXACT_SPAWN|KILL_COMMAND_K23_PILLAR_SHIELD|KILL_COMMAND_MOUNT_ABILITY|KILL_COMMAND_MOUNT_STOP_CHARGE);saw_damage|=command.kind==KILL_COMMAND_DAMAGE;
                let result=if command.kind==KILL_COMMAND_DAMAGE{KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()}}else if command.kind==KILL_COMMAND_K23_RNG_RANGE{KillHostResult{status:0,ints:[if command.ints[0]<0{1}else{command.ints[0]},0,0,0],..KillHostResult::default()}}else{KillHostResult{status:0,..KillHostResult::default()}};
                assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0,"type {projectile_type}");
            }
            let final_phase=state.phase;assert_eq!(final_phase,4,"type {projectile_type}");
            assert_eq!(saw_recipe,k23_visual_recipe(projectile_type).is_some(),"type {projectile_type}");
            if matches!(projectile_type,629|567|568|453|441|521|709|444|639|442){assert!(saw_service,"type {projectile_type}");}
            if matches!(projectile_type,711|669|501|452|454|467|468|459|709|448){assert!(saw_damage,"type {projectile_type}");}
        }
    }

    #[test]
    fn p23_033_k02_k03_geometry_and_service_gates_match_reference_order() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=501;record.owner=8;record.position_x=100.0;record.position_y=200.0;record.width=20;record.height=30;record.time_left=94;
        let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,202));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,state.record.position_x,state.record.position_y,state.record.width,state.record.height),(KILL_COMMAND_DAMAGE,40.0,140.0,140,150));

        for (projectile_type,owner,context,expected) in [
            (629,7,KillContext{my_player:7,net_mode:1,dont_cancel_channel:1,..KillContext::default()},false),
            (567,8,KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()},false),
            (453,8,KillContext{my_player:7,dont_cancel_channel:1,owner_mount_ability_active:0,..KillContext::default()},false),
            (453,8,KillContext{my_player:7,dont_cancel_channel:1,owner_mount_ability_active:1,..KillContext::default()},true),
        ] {let mut r=ProjectileRecord::default();r.active=1;r.projectile_type=projectile_type;r.owner=owner;r.ai[1]=0.0;let mut s=KillPumpState::default();let mut c=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&r,&ProjectileAux::default(),&context,&mut s,&mut c),0);assert_eq!(matches!(c.kind,KILL_COMMAND_K23_SERVICE|KILL_COMMAND_K23_RNG_RANGE|KILL_COMMAND_K23_PILLAR_SHIELD|KILL_COMMAND_MOUNT_ABILITY|KILL_COMMAND_MOUNT_STOP_CHARGE),expected,"type {projectile_type}");}
    }

    #[test]
    fn p23_final_c1_services_two_and_four_own_rng_and_exact_spawn_payloads() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};
        let ok=KillHostResult{status:0,..KillHostResult::default()};

        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=567;record.owner=7;record.position_x=10.0;record.position_y=20.0;record.width=10;record.height=20;record.damage=50;record.ai[1]=0.0;
        let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_K23_RNG_RANGE,-100,101));
        for value in [3,4,571] {let result=KillHostResult{status:0,ints:[value,0,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}
        let expected_velocity=xna_normalized_scaled(3,4,0.3);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_K23_EXACT_SPAWN,571,50,7));assert_eq!((command.floats[0],command.floats[1],command.floats[2],command.floats[3],command.floats[4]),(15.0,30.0,expected_velocity.0,expected_velocity.1,0.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);

        record.projectile_type=521;record.old_position_x=100.0;record.old_position_y=200.0;record.width=11;record.height=13;record.damage=51;record.knock_back=2.5;
        let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,213));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_K23_RNG_RANGE,3,6));
        let count=KillHostResult{status:0,ints:[3,0,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&count,&mut command),0);
        let expected_velocity=xna_normalized_scaled(3,4,7.0);for _ in 0..3 {for value in [3,4,70] {let result=KillHostResult{status:0,ints:[value,0,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_K23_EXACT_SPAWN,522,40,7));assert_eq!((command.floats[0],command.floats[1],command.floats[2],command.floats[3],command.floats[4]),(105.0,206.0,expected_velocity.0,expected_velocity.1,2.0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
        let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_final_c2_service_three_owns_zero_target_rng_and_exact_spawns() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context=KillContext{my_player:7,dont_cancel_channel:1,max_tiles_x:100,max_tiles_y:100,..KillContext::default()};
        let ok=KillHostResult{status:0,..KillHostResult::default()};
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=483;record.owner=7;record.position_x=10.0;record.position_y=20.0;record.width=10;record.height=20;record.damage=51;record.knock_back=2.5;
        let mut state=KillPumpState::default();let mut command=KillCommand::default();
        assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);
        assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_K23_RNG_RANGE,4,8));
        let count=KillHostResult{status:0,ints:[4,0,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&count,&mut command),0);
        for _ in 0..4 {
            for value in [8,3,4] {let result=KillHostResult{status:0,ints:[value,0,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}
            let velocity=xna_normalized_scaled(3,4,8.0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_K23_EXACT_SPAWN,484,35,7));assert_eq!((command.floats[0],command.floats[1],command.floats[2],command.floats[3],command.floats[4]),(15.0,30.0,velocity.0,velocity.1,1.75));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
        }
        assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_VISUAL_RECIPE,210));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);
        let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DAMAGE);let damage=KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&damage,&mut command),0);let kind=command.kind;assert_eq!(kind,KILL_COMMAND_DONE);
    }

    #[test]
    fn p23_035_seraph_state_is_native_for_every_default_ai_style_one_type() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        let context=KillContext{my_player:7,dont_cancel_channel:1,item_id_count:6196,..KillContext::default()};
        let mut count=0;
        for projectile_type in 0..PROJECTILE_TYPES as i32 {
            let mut record=default_template(projectile_type).unwrap();
            if record.ai_style!=1 {continue;}count+=1;record.active=1;record.owner=7;record.position_x=10.0;record.position_y=20.0;record.width=8;record.height=12;record.ai[2]=f32::from_bits(record.ai[2].to_bits()|(1<<3));
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0,"type {projectile_type}");
            assert_eq!((command.kind,command.ints[0],command.floats[0],command.floats[1]),(KILL_COMMAND_SERAPH_DEATH,7,14.0,26.0),"type {projectile_type}");
            assert_eq!(state.generic_steps&1,1,"type {projectile_type}");
        }
        assert_eq!(count,160);
        let mut record=default_template(174).unwrap();record.active=1;record.owner=7;record.ai[2]=f32::from_bits(1<<3);let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let first_kind=command.kind;assert_eq!(first_kind,KILL_COMMAND_SERAPH_DEATH);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let next_kind=command.kind;assert_ne!(next_kind,KILL_COMMAND_SERAPH_DEATH);
    }

    #[test]
    fn p23_035_bobber_owner_item_range_and_reset_are_exact() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        let context=KillContext{my_player:7,dont_cancel_channel:1,item_id_count:6196,..KillContext::default()};
        for (value,item) in [(-1.0,-1),(0.0,-1),(0.5,0),(1.0,1),(6195.0,6195),(6196.0,-1),(f32::NAN,-1),(f32::INFINITY,-1)] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=360;record.owner=7;record.flags_0|=1<<2;record.ai[1]=value;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_BOBBER_REWARD,7,item));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!(state.record.ai[1].to_bits(),0.0f32.to_bits());
        }
        for projectile_type in [360,361,362,363,364,365,366,381,382,760,775,986,987,988,989,990,991,992,993] {
            let mut record=default_template(projectile_type).unwrap();record.active=1;record.owner=7;record.ai[1]=1.0;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0,"type {projectile_type}");let kind=command.kind;assert_eq!(kind,KILL_COMMAND_BOBBER_REWARD,"type {projectile_type}");
        }
        let mut remote=default_template(360).unwrap();remote.active=1;remote.owner=8;remote.ai[1]=1.0;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&remote,&ProjectileAux::default(),&context,&mut state,&mut command),0);let remote_kind=command.kind;assert_ne!(remote_kind,KILL_COMMAND_BOBBER_REWARD);
        let invalid=KillContext{item_id_count:-1,..context};let mut sentinel=KillCommand{kind:777,..KillCommand::default()};assert_eq!(trs_projectile_kill_begin(&remote,&ProjectileAux::default(),&invalid,&mut state,&mut sentinel),-2);let sentinel_kind=sentinel.kind;assert_eq!(sentinel_kind,777);
    }

    #[test]
    fn p23_036_all_falling_tile_payloads_and_service_order_are_native() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};let context=KillContext{my_player:7,net_mode:0,dont_cancel_channel:1,..KillContext::default()};
        let cases=[(17,0,2),(31,53,169),(42,53,0),(56,112,370),(65,112,0),(67,116,408),(68,116,0),(71,123,424),(39,59,0),(1081,59,176),(40,57,0),(109,147,0),(179,224,1103),(241,234,1246),(354,234,0),(411,330,71),(412,331,72),(413,332,73),(414,333,74),(812,495,4090)];
        for (projectile_type,tile,item) in cases {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.ai_style=10;record.owner=7;record.position_x=32.0;record.position_y=48.0;record.width=16;record.height=16;record.velocity_y=2.0;
            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0,"type {projectile_type}");let mut guard=0;while command.kind!=KILL_COMMAND_FALLING_PROBE {guard+=1;let kind=command.kind;assert!(guard<8,"type {projectile_type} command {kind}");assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}
            assert_eq!((command.ints[0],command.ints[1],command.ints[2]),(2,3,projectile_type));let probe=KillHostResult{status:0,ints:[2,3,0,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&probe,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_FALLING_PLACE,2,3,tile));let placed=KillHostResult{status:0,ints:[1,1,tile,1],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&placed,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_FALLING_SLOPE,2,4,0));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE,"type {projectile_type}");

            let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);while command.kind!=KILL_COMMAND_FALLING_PROBE {assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}let blocked_flags=2|if projectile_type==31{4}else{0};let blocked=KillHostResult{status:0,ints:[2,3,blocked_flags,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&blocked,&mut command),0);let expected_item=if projectile_type==31{169}else{item};if expected_item>0{assert_eq!((command.kind,command.ints[0],command.floats[0],command.floats[1]),(KILL_COMMAND_FALLING_DROP,expected_item,40.0,54.0),"type {projectile_type}");}else{let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE,"type {projectile_type}");}
        }
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=109;record.ai_style=10;record.owner=7;record.width=16;record.height=16;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);while command.kind!=KILL_COMMAND_FALLING_PROBE{assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}let far=KillHostResult{status:0,ints:[0,0,8,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&far,&mut command),0);assert_eq!((command.kind,command.ints[0]),(KILL_COMMAND_FALLING_DROP,593));
    }

    #[test]
    fn p23_036_cracked_brick_rng_and_tile_kill_are_resumable() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};let context=KillContext{my_player:7,net_mode:1,dont_cancel_channel:1,..KillContext::default()};
        for projectile_type in [736,737,738] {let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.ai_style=10;record.owner=7;record.position_x=32.0;record.position_y=48.0;record.width=16;record.height=16;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);while command.kind!=KILL_COMMAND_CRACKED_PRESENTATION{assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);}assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_CRACKED_PRESENTATION,projectile_type,projectile_type-736+275));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1]),(KILL_COMMAND_CRACKED_PROBE,2,4));let hit=KillHostResult{status:0,ints:[1,0,1,0],..KillHostResult::default()};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&hit,&mut command),0);assert_eq!((command.kind,command.ints[0],command.ints[1],command.ints[2]),(KILL_COMMAND_CRACKED_KILL_TILE,2,4,1));assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);}
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=736;record.ai_style=10;record.owner=7;record.flags_0|=1<<3;let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_NETWORK_KILL);assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
        let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=736;record.ai_style=10;record.owner=7;let mut state=KillPumpState::default();let mut command=KillCommand::default();let local=KillContext{net_mode:0,..context};assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&local,&mut state,&mut command),0);assert_eq!(trs_projectile_kill_resume(&mut state,&local,&ok,&mut command),0);let invalid=KillHostResult{status:0,ints:[1,2,1,0],..KillHostResult::default()};let phase=state.phase;let step=state.tile_effect_step;assert_eq!(trs_projectile_kill_resume(&mut state,&local,&invalid,&mut command),-5);assert_eq!((state.phase,state.tile_effect_step),(phase,step));
    }

    #[test]
    fn p23_037_helper_item_payloads_match_all_source_branches() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for (projectile_type,ai1,ai2,damage,remix,expected) in [
            (171,0.0,0.0,0,false,Some((985,1,1,0.0))),(171,4.25,0.0,0,false,Some((965,5,1,0.0))),(171,10.0,0.0,0,false,None),
            (475,0.0,0.0,0,false,Some((3005,1,1,0.0))),(475,9.0,0.0,0,false,Some((2996,1,1,0.0))),
            (505,0.0,0.0,0,false,Some((3079,1,1,0.0))),(505,8.0,0.0,0,false,Some((3077,2,1,0.0))),
            (506,0.0,0.0,0,false,Some((3080,1,1,0.0))),(506,7.0,0.0,0,false,Some((3078,3,1,0.0))),
            (12,0.0,0.0,501,false,Some((75,1,0,0.0))),(12,0.0,0.0,500,false,None),(12,0.0,0.0,501,true,None),
            (155,0.0,0.0,0,false,Some((859,1,0,0.0))),(861,0.0,0.0,0,false,Some((4743,1,0,-2.0))),(861,0.0,4.9,0,false,Some((4743,4,0,-2.0))),
        ] {let mut record=ProjectileRecord::default();record.projectile_type=projectile_type;record.ai[1]=ai1;record.ai[2]=ai2;record.damage=damage;assert_eq!(helper_item_payload(&record,remix),expected,"type {projectile_type} ai1 {ai1}");}
    }

    #[test]
    fn p23_037_helper_item_command_is_native_and_owner_gated() {
        let _test=TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());let ok=KillHostResult{status:0,..KillHostResult::default()};
        for (projectile_type,ai1,ai2,damage,item,stack,ownership,y) in [(171,0.0,0.0,0,985,1,1,26.0),(475,5.0,0.0,0,2996,5,1,26.0),(505,0.0,0.0,0,3079,1,1,26.0),(506,9.0,0.0,0,3078,1,1,26.0),(12,0.0,0.0,501,75,1,0,26.0),(155,0.0,0.0,0,859,1,0,26.0),(861,0.0,3.0,0,4743,3,0,24.0)] {
            let mut record=ProjectileRecord::default();record.active=1;record.projectile_type=projectile_type;record.owner=7;record.position_x=10.0;record.position_y=20.0;record.width=8;record.height=12;record.ai[1]=ai1;record.ai[2]=ai2;record.damage=damage;
            let context=KillContext{my_player:7,dont_cancel_channel:1,..KillContext::default()};let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0,"type {projectile_type}");let mut guard=0;while command.kind!=KILL_COMMAND_HELPER_ITEM_RETURN {guard+=1;let kind=command.kind;assert!(guard<16,"type {projectile_type} ended at {kind}");let result=if kind==KILL_COMMAND_DAMAGE{KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()}}else{ok};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}
            assert_eq!((command.ints[0],command.ints[1],command.ints[2],command.ints[3],command.floats[0],command.floats[1]),(item,stack,ownership,7,14.0,y),"type {projectile_type}");assert_eq!(trs_projectile_kill_resume(&mut state,&context,&ok,&mut command),0);let done=command.kind;assert_eq!(done,KILL_COMMAND_DONE);
            for (owner,no_drop) in [(8,false),(7,true)] {record.owner=owner;if no_drop{record.flags_0|=1<<3;}else{record.flags_0&=!(1<<3);}let mut state=KillPumpState::default();let mut command=KillCommand::default();assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&context,&mut state,&mut command),0);let mut saw=false;for _ in 0..16 {if command.kind==KILL_COMMAND_DONE{break;}saw|=command.kind==KILL_COMMAND_HELPER_ITEM_RETURN;let result=if command.kind==KILL_COMMAND_DAMAGE{KillHostResult{status:0,has_projectile_delta:1,record:state.record,aux:state.aux,..KillHostResult::default()}}else{ok};assert_eq!(trs_projectile_kill_resume(&mut state,&context,&result,&mut command),0);}assert!(!saw,"type {projectile_type}");}
        }
        let invalid=KillContext{remix_world:2,..KillContext::default()};let record=ProjectileRecord::default();let mut state=KillPumpState::default();let mut command=KillCommand{kind:777,..KillCommand::default()};assert_eq!(trs_projectile_kill_begin(&record,&ProjectileAux::default(),&invalid,&mut state,&mut command),-2);let kind=command.kind;assert_eq!(kind,777);
    }
}

#[cfg(test)]
mod k23_group_tests {
    fn kind(command: &KillCommand) -> u16 {
        command.kind
    }

    use super::*;

    fn empty_slots() -> Vec<K23TargetProjectileRecord> {
        vec![K23TargetProjectileRecord::default(); K23_PROJECTILE_SLOTS as usize]
    }

    fn put(slots: &mut [K23TargetProjectileRecord], index: usize, active: u8, owner: i32, projectile_type: i32, x: i32, y: i32) {
        slots[index] = K23TargetProjectileRecord {
            active,
            owner,
            projectile_type,
            rect_x: x,
            rect_y: y,
            rect_width: 20,
            rect_height: 20,
            center_x: x as f32 + 10.0,
            center_y: y as f32 + 10.0,
        };
    }

    /// Slots for the selection: 3 and 10 match type `group`; the rest are the decoys each named below.
    fn selection_slots(group: i32) -> Vec<K23TargetProjectileRecord> {
        let mut slots = empty_slots();
        put(&mut slots, 3, 1, 7, group, 60, 160);
        put(&mut slots, 4, 1, 8, group, 60, 160);
        put(&mut slots, 5, 1, 7, group + 1, 60, 160);
        put(&mut slots, 6, 0, 7, group, 60, 160);
        put(&mut slots, 7, 1, 7, group, 300, 300);
        put(&mut slots, 9, 1, 7, group, 50, 170);
        put(&mut slots, 10, 1, 7, group, 140, 240);
        put(&mut slots, 12, 1, 7, group, 60, 160);
        slots
    }

    fn group_context(slots: &[K23TargetProjectileRecord]) -> KillContext {
        KillContext {
            my_player: 7,
            net_mode: 0,
            dont_cancel_channel: 1,
            k23_target_projectiles: slots.as_ptr(),
            k23_target_projectile_count: slots.len() as i32,
            ..KillContext::default()
        }
    }

    fn source(projectile_type: i32, owner: i32, who_am_i: i32) -> ProjectileRecord {
        let mut record = ProjectileRecord::default();
        record.active = 1;
        record.projectile_type = projectile_type;
        record.owner = owner;
        record.who_am_i = who_am_i;
        record.position_x = 100.7;
        record.position_y = 200.2;
        record.width = 20;
        record.height = 20;
        record.damage = 33;
        record.time_left = 94;
        record
    }

    fn resume(state: &mut KillPumpState, context: &KillContext, host: KillHostResult) -> KillCommand {
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(state, context, &host, &mut command), 0);
        command
    }

    #[test]
    fn k23_rectangle_test_is_strict_on_every_edge() {
        assert!(xna_rectangle_intersects(0, 0, 10, 10, 9, 9, 80, 80));
        assert!(!xna_rectangle_intersects(0, 0, 10, 10, 10, 0, 80, 80));
        assert!(!xna_rectangle_intersects(0, 0, 10, 10, 0, 10, 80, 80));
    }

    #[test]
    fn k23_mutation_selects_owner_type_overlap_and_truncated_center() {
        let slots = selection_slots(1110);
        let context = group_context(&slots);
        let mut state = KillPumpState::default();
        state.record = source(709, 7, 12);
        let mut found = Vec::new();
        while let Some(item) = k23_projectile_mutation_next(&mut state, &context, 1110).unwrap() {
            found.push(item);
        }
        // Centre (110.7, 210.2) truncates to (110, 210), so the box is [70, 150) x [170, 250).
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], (3, (110.7f32 - 70.0) / 5.0, (210.2f32 - 170.0) / 5.0));
        assert_eq!(found[1], (10, (110.7f32 - 150.0) / 5.0, (210.2f32 - 250.0) / 5.0));
    }

    #[test]
    fn k23_mutation_rejects_a_snapshot_that_is_not_the_full_slot_count() {
        let slots = selection_slots(1110);
        let mut context = group_context(&slots);
        context.k23_target_projectile_count = 999;
        let mut state = KillPumpState::default();
        state.record = source(709, 7, 12);
        assert!(k23_projectile_mutation_next(&mut state, &context, 1110).is_err());
    }

    #[test]
    fn k23_service5_orders_mutations_spawn_draw_timer_sound_and_local_ai() {
        let slots = selection_slots(1110);
        let context = group_context(&slots);
        let mut state = KillPumpState::default();
        state.record = source(709, 7, 12);
        state.phase = 1;
        state.effect_step = 2;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;

        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!((kind(&command), command.ints[0]), (KILL_COMMAND_K23_PROJECTILE_MUTATION, 3));
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!((kind(&command), command.ints[0]), (KILL_COMMAND_K23_PROJECTILE_MUTATION, 10));
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!(kind(&command), KILL_COMMAND_K23_INDEXED_SPAWN);
        assert_eq!((command.ints[0], command.ints[1], command.ints[2]), (1110, 33, 7));
        assert_eq!(
            (command.floats[0], command.floats[1], command.floats[2], command.floats[3], command.floats[4]),
            (110.7, 210.2, 0.0, 0.0, 0.0)
        );

        let spawned = KillHostResult { ints: [55, 0, 0, 0], ..KillHostResult::default() };
        let command = resume(&mut state, &context, spawned);
        assert_eq!((kind(&command), command.ints[0], command.ints[1]), (KILL_COMMAND_K23_RNG_RANGE, 2, 6));
        let draw = KillHostResult { ints: [4, 0, 0, 0], ..KillHostResult::default() };
        let command = resume(&mut state, &context, draw);
        assert_eq!((kind(&command), command.ints[0], command.ints[1]), (KILL_COMMAND_K23_SPAWN_TIME_LEFT, 55, 120));
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!(kind(&command), KILL_COMMAND_K23_TRACKED_SOUND);
        assert_eq!((command.floats[0], command.floats[1]), (110.7, 210.2));
        let slot_bits = 0.75f32.to_bits() as i32;
        let sound = KillHostResult { ints: [slot_bits, 0, 0, 0], ..KillHostResult::default() };
        let command = resume(&mut state, &context, sound);
        assert_eq!((kind(&command), command.ints[0], command.ints[1]), (KILL_COMMAND_K23_SPAWN_LOCAL_AI, 55, slot_bits));
    }

    #[test]
    fn k23_service10_orders_mutation_then_plain_spawn_only_for_the_owner() {
        let slots = selection_slots(443);
        let context = group_context(&slots);
        let mut state = KillPumpState::default();
        state.record = source(442, 7, 12);
        state.phase = 1;
        state.effect_step = 1;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!((kind(&command), command.ints[0]), (KILL_COMMAND_K23_PROJECTILE_MUTATION, 3));
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!((kind(&command), command.ints[0]), (KILL_COMMAND_K23_PROJECTILE_MUTATION, 10));
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_eq!(kind(&command), KILL_COMMAND_K23_EXACT_SPAWN);
        assert_eq!((command.ints[0], command.ints[1], command.ints[2]), (443, 33, 7));
        assert_eq!((command.floats[0], command.floats[1], command.floats[4]), (110.7, 210.2, 0.0));
    }

    #[test]
    fn k23_service6_toggles_the_owner_mount_only_when_its_ability_is_active() {
        let mut record = source(453, 0, 12);
        let mut state = KillPumpState::default();
        state.record = record;
        state.phase = 1;
        state.effect_step = 0;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let eligible = KillContext { my_player: 255, owner_mount_ability_active: 1, ..KillContext::default() };
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(&mut state, &eligible, &KillHostResult::default(), &mut command), 0);
        assert_eq!(kind(&command), KILL_COMMAND_MOUNT_ABILITY);
        let owner = command.ints[0];
        assert_eq!(owner, 0);

        record.owner = 0;
        let mut state = KillPumpState::default();
        state.record = record;
        state.phase = 1;
        state.effect_step = 0;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let inactive = KillContext { my_player: 255, owner_mount_ability_active: 0, ..KillContext::default() };
        assert_eq!(trs_projectile_kill_resume(&mut state, &inactive, &KillHostResult::default(), &mut command), 0);
        assert_ne!(kind(&command), KILL_COMMAND_MOUNT_ABILITY);
    }

    fn pillar_context(npc_type: i32, solar: i32, vortex: i32) -> KillContext {
        KillContext {
            my_player: 255,
            k23_shield: K23ShieldRecord { valid: 1, npc_index: 3, npc_type, solar, vortex, nebula: 0, stardust: 0, max: 100 },
            ..KillContext::default()
        }
    }

    #[test]
    fn k23_service1_decrements_the_pillar_static_and_gates_ai3_on_the_pre_decrement_value() {
        // Solar pillar with a non-zero shield: the static steps down, and the pillar's ai[3] flag is set.
        assert_eq!(k23_pillar_decision(&pillar_context(517, 5, 0), 3).unwrap(), (0, 4, 1));
        // Vortex pillar with a zero shield: the clamp keeps the static at zero and the flag stays clear.
        assert_eq!(k23_pillar_decision(&pillar_context(422, 0, 0), 3).unwrap(), (1, 0, 0));
        // The clamp to the maximum: 500 steps to 499, then to the maximum of 100, and the flag is still set.
        assert_eq!(k23_pillar_decision(&pillar_context(517, 500, 0), 3).unwrap(), (0, 100, 1));
        // A non-pillar NPC changes no static; a snapshot of a different NPC is refused.
        assert_eq!(k23_pillar_decision(&pillar_context(999, 5, 0), 3).unwrap(), (-1, 0, 0));
        assert!(k23_pillar_decision(&pillar_context(517, 5, 0), 4).is_err());
    }

    #[test]
    fn k23_service1_pump_emits_one_pillar_command_with_its_decision() {
        let context = pillar_context(517, 5, 0);
        let mut state = KillPumpState::default();
        state.record = source(629, 7, 12);
        state.record.ai[0] = 3.0;
        state.phase = 1;
        state.effect_step = 0;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!(kind(&command), KILL_COMMAND_K23_PILLAR_SHIELD);
        assert_eq!((command.ints[0], command.ints[1], command.ints[2], command.ints[3]), (3, 0, 4, 1));
    }

    #[test]
    fn k23_service7_stops_the_owner_mount_charge_without_a_gate() {
        let context = KillContext { my_player: 255, ..KillContext::default() };
        let mut state = KillPumpState::default();
        state.record = source(441, 0, 12);
        state.phase = 1;
        state.effect_step = 0;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!(kind(&command), KILL_COMMAND_MOUNT_STOP_CHARGE);
        let owner = command.ints[0];
        assert_eq!(owner, 0);
    }

    #[test]
    fn k23_service11_buffs_the_local_player_then_each_overlapping_town_npc_in_slot_order() {
        let towns = [
            K23TownNpcRecord { active: 1, town_npc: 1, rect_x: -20000, rect_y: -20000, rect_width: 18, rect_height: 40 },
            K23TownNpcRecord { active: 1, town_npc: 0, rect_x: -20000, rect_y: -20000, rect_width: 18, rect_height: 40 },
            K23TownNpcRecord { active: 0, town_npc: 1, rect_x: -20000, rect_y: -20000, rect_width: 18, rect_height: 40 },
            K23TownNpcRecord { active: 1, town_npc: 1, rect_x: -20000, rect_y: -20000, rect_width: 18, rect_height: 40 },
        ];
        let player = K23LocalPlayerRecord { valid: 1, active: 1, dead: 0, rect_x: -20000, rect_y: -20000, rect_width: 20, rect_height: 42 };
        let context = KillContext {
            my_player: 0,
            net_mode: 0,
            k23_local_player: player,
            k23_town_npcs: towns.as_ptr(),
            k23_town_npc_count: towns.len() as i32,
            ..KillContext::default()
        };
        let mut state = KillPumpState::default();
        state.record = source(669, 1, 12);
        state.record.position_x = -20000.0;
        state.record.position_y = -20000.0;
        state.phase = 1;
        state.effect_step = 1;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!((kind(&command), command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_PLAYER_BUFF, 0, 25, 3659));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!((kind(&command), command.ints[0], command.ints[1], command.ints[2]), (KILL_COMMAND_K23_NPC_BUFF, 0, 25, 3659));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!((kind(&command), command.ints[0]), (KILL_COMMAND_K23_NPC_BUFF, 3));
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!(kind(&command), KILL_COMMAND_DAMAGE);
    }

    #[test]
    fn k23_service11_skips_the_town_half_in_the_client_net_mode() {
        let towns = [K23TownNpcRecord { active: 1, town_npc: 1, rect_x: -20000, rect_y: -20000, rect_width: 18, rect_height: 40 }];
        let context = KillContext {
            my_player: 0,
            net_mode: 1,
            k23_town_npcs: towns.as_ptr(),
            k23_town_npc_count: 1,
            ..KillContext::default()
        };
        let mut state = KillPumpState::default();
        state.record = source(669, 1, 12);
        state.record.position_x = -20000.0;
        state.record.position_y = -20000.0;
        state.phase = 1;
        state.effect_step = 1;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let mut command = KillCommand::default();
        assert_eq!(trs_projectile_kill_resume(&mut state, &context, &KillHostResult::default(), &mut command), 0);
        assert_eq!(kind(&command), KILL_COMMAND_DAMAGE);
    }

    #[test]
    fn k23_service10_does_nothing_for_a_non_owner() {
        let slots = selection_slots(443);
        let context = group_context(&slots);
        let mut state = KillPumpState::default();
        state.record = source(442, 9, 12);
        state.phase = 1;
        state.effect_step = 1;
        state.waiting_command = KILL_COMMAND_VISUAL_RECIPE;
        let command = resume(&mut state, &context, KillHostResult::default());
        assert_ne!(kind(&command), KILL_COMMAND_K23_PROJECTILE_MUTATION);
        assert_ne!(kind(&command), KILL_COMMAND_K23_EXACT_SPAWN);
    }
}
