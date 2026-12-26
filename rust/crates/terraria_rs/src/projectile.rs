//! The default record of every projectile type, for the client.

pub mod fishing;


#[cfg(test)]
static PROJECTILE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) const PLAYER_SLOTS: usize = 255;
pub(crate) const NPC_SLOTS: usize = 200;
pub(crate) const TRAIL_SLOTS: usize = 120;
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
    /// Extension slot (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 5): an index into per-mod side storage; 0 is
    /// none. Native only: the host's Pack and Apply leave it alone.
    pub ext: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProjectileAux {
    pub local_npc_immunity: [i32; NPC_SLOTS],
    pub player_immune: [i32; PLAYER_SLOTS],
    pub net_sync_skipped: [u8; PLAYER_SLOTS],
    pub old_pos_x: [f32; TRAIL_SLOTS],
    pub old_pos_y: [f32; TRAIL_SLOTS],
    pub old_rot: [f32; TRAIL_SLOTS],
    pub old_sprite_direction: [i32; TRAIL_SLOTS],
}

// ---- projectile AI style registry (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3) --------------------------------
//
// One dispatch point for projectile AI: a style's route (which native pump runs it: 0 managed AI, 1 context pump, 2 simple
// pump, 3 detached pure AI, 4 / 5 the style 145 / 192 pumps; was the C# `SchedulerAiRoute`) and its step for that pump.
// Vanilla's rows are registered first (`VANILLA_PROJECTILE_AI_STYLES`); `register_projectile_ai_style` adds or replaces a
// style (the mod loader, step 14).

// Style 26, the walking and flying pets and minions (pristine AI_026, lines 59104-66072 of the decompiled Projectile.cs).
// Port first, validate later. The method is split into segments, each a phase range of this one state machine:
//   0-99      entry (59104-60029): owner check, `num`, the Pal sounds, the summon flags and lifetimes, the side flags
//   100-199   segment A (60030-61272, projectile/ai26_a.rs): the flag8 Pal block, then the self-contained flying pets
//             175, 197, 198/380/774/..., 211, 199, 885/889 (each ends the tick)
//   300-349   the leash (61273-61363): flag23, the distance checks, the switch to ai[0] 1
//   400-599   segment B (61364-62582, ai26_b.rs): the 209/956/1027 rejoin and the fly-back mode; when neither branch
//             applies it continues at 600
//   600-799   segment C (62583-63352, ai26_c.rs): the walking mode up to (not including) `bool flag33`
//   800-899   segment D1 (63353-64678, ai26_d1.rs): flag33, the first frame chain (956 ... 816), 860, and the second
//             chain from 859 through 821; a type that chain doesn't reach there continues at 900
//   900-999   segment D2 (64679-66063, ai26_d2.rs): the rest of the second chain (flag6 ... 398)
//   1000-1009 the tail (66064-66072): 891's light
// A segment that runs past the end of its range sets the next segment's first phase and returns Err(AI26_NEXT); the
// dispatcher then continues without yielding. A pristine `return` is Ok(KillCommand::default()).
// Shared locals: scratch_2 bits (AI26_*) hold flag..flag5, flag9, flag11-13, flag23, flag29, flag30, and bits 16-31
// `num`; flag6/7/8/10 come from the type (Ai26::of). scratch_0/1 and extra[0..6] are free for the running segment (not
// kept across segments); extra[6]/extra[7] carry vector15 (f32 bits) from C to D2.
// Host commands (C# returns the projectile for all): entry/tail 122-129, A 130-139, B 140-149, C 150-159, D1 160-169,
// D2 170-179. Presentations: A 710-739, B 740-769, C 770-799, D1 800-839, D2 840-879, entry/tail 880-899 (and 698,
// style 67's Pal appear trail).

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

pub fn random_scale_max(projectile_type: i32) -> i32 {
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

/// `Projectile.SetDefaults(type)`'s record from the native defaults table (generated from vanilla, `tools/projectile-defaults.sh`):
/// what the presentation reads per type (plan 69 7d1: `aiStyle`, `glowMask`, the `bobber`, `usesOwnerLight` and `ownerHitCheck`
/// bits of `flags_0`). `None` outside the table.
pub fn default_record(projectile_type: i32) -> Option<ProjectileRecord> {
    default_template(projectile_type)
}

/// `Projectile.SetDefaults(type).aiStyle` from the native defaults table (`Main.projHook` is `aiStyle == 7`, set at load
/// for every type). `None` outside the table.
pub(crate) fn default_ai_style(projectile_type: i32) -> Option<i32> {
    default_template(projectile_type).map(|r| r.ai_style)
}

#[cfg(test)]
mod tests {

    use super::*;
    use super::PROJECTILE_TEST_LOCK as TEST_LOCK;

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

}
