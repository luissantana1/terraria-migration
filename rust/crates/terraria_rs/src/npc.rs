//! NPC module (plans/56-npc-module-roadmap.md), ABI 28 foundation: rows N28-001..003.
//!
//! * [`NpcRecord`]: every simulation field `NPC.AI()` and `UpdateNPC` touch, packed by `NpcBridge.Pack` and written back
//!   by `NpcBridge.Apply` (csharp/common/PortDiag/NpcBridge.cs). One record, no auxiliary record.
//! * The resumable pump `trs_npc_ai_start` / `trs_npc_ai_resume` over [`NpcAiState`]: the AI runs natively until it
//!   needs the host, yields one [`NpcCommand`], and is resumed with an [`NpcHostResult`].
//! * Native RNG: the host passes `Main.rand`'s state ([`NpcRng`]) at start and with every resume; the pump draws from a
//!   native [`UnifiedRandom`] in that state and returns the advanced state in `NpcAiState::rng` on every yield and at
//!   the end, which the host writes back into `Main.rand` before it runs the command. Host services therefore draw from
//!   the same stream, and no draw costs a boundary crossing. The RNG host commands remain as a fallback.
//! * Shared helpers (N28-003): the per-tick context tables ([`NpcPlayer`], [`NpcPeer`]), `TargetClosest`,
//!   `TargetClosest_WOF`, `FaceTarget`, `HasValidTarget`, `Center`, and wrappers for the native collision.
//!
//! No AI style is admitted yet (N28-004 admits the first ones): [`trs_npc_ai_route`] answers 0 for every style, and the
//! dispatcher returns [`NPC_ERR_NOT_ADMITTED`]. The only runnable path is the pump self-test style
//! [`NPC_AI_SELFTEST_STYLE`], which the host's startup self-check drives once.

use crate::collision_remaining::TrsEntityState;
use crate::unified_random::UnifiedRandom;

pub const NPC_SLOTS: usize = 200; // Main.maxNPCs; Main.npc[200] is a dummy and is not in the table.
pub const PLAYER_SLOTS: usize = 255; // Main.player[255] is the server's dummy and is not in the table.
pub const NPC_AI_SLOTS: usize = 4; // NPC.maxAI
pub const NPC_BUFF_SLOTS: usize = 20; // NPC.maxBuffs
/// `NPC.oldPos` / `oldRot` capacity: `NPCID.Sets.TrailCacheLength` is at most 60 (type 677); `trail_length` holds the
/// NPC's actual length (ABI 30; it was 10 before, which truncated the long trails).
pub const NPC_TRAIL_SLOTS: usize = 64;
pub const NPC_IMMUNE_SLOTS: usize = 256; // NPC.immune / playerInteraction length
pub const NPC_BUFF_IMMUNE_WORDS: usize = 16; // NPC.buffImmune as a bit set (BuffID.Count = 401 <= 512)
pub const NPC_AI_STATE_VERSION: u32 = 2; // 2: platform step 0b, the NpcRecord extension slot
/// The step limit of the C# command loop; a style that yields more often per call is a bug.
pub const NPC_AI_MAX_STEPS: i32 = 4096;

/// A style value no NPC has: routes the pump self-test (one native draw, one service echo, done). Never routed by
/// `trs_npc_ai_route`.
pub const NPC_AI_SELFTEST_STYLE: i32 = -1;

// Status codes of the pump entry points (0 = ok).
pub const NPC_ERR_BAD_ARGUMENT: i32 = -1;
pub const NPC_ERR_NOT_ADMITTED: i32 = -2;
pub const NPC_ERR_BAD_STATE: i32 = -3;
pub const NPC_ERR_BAD_HOST: i32 = -4;
pub const NPC_ERR_RNG: i32 = -5;
pub const NPC_ERR_TABLE: i32 = -6;
pub const NPC_ERR_PANIC: i32 = -7;

// ---------------------------------------------------------------------------------------------------------------------
// Command kinds. Numbered once here; the C# loop (NpcBridge.Execute) mirrors them as NpcCommandKind.
//
//   kind                 ints / floats                                                 host result
//   0  DONE              -                                                             -
//   1  RNG_NEXT_MAX      i0 = max                                    (RNG fallback)    int_value = Main.rand.Next(max)
//   2  RNG_NEXT_RANGE    i0 = min, i1 = max                          (RNG fallback)    int_value = Main.rand.Next(min,max)
//   3  RNG_NEXT_FLOAT    -                                           (RNG fallback)    float_value = Main.rand.NextFloat()
//   10 KILL              i0 = 1: also NetMessage.SendData(23) on a server           -
//                        (`active = false`; a plain field write needs no command, this is for the synced form)
//   11 PRESENTATION      i0 = presentation id (table below), i1..i7 / f0..f7 args    -
//   12 SPAWN_NPC         i0 = x, i1 = y, i2 = type, i3 = start, i4 = target,         int_value = new index
//                        i5 = source (0 NPCFromNPCAI, 1 ProjectileNPC, 2 NaturalSpawn, 3 BossSpawn(player i6),
//                        4 TownSpawn; ABI 31: a spawn entry has no NPC, so only 2..=4), f0..f3 = ai0..ai3
//   13 SPAWN_PROJECTILE  f0 = x, f1 = y, f2 = vx, f3 = vy, f4 = knockBack, f5..f7 = ai0..ai2,
//                        i0 = type, i1 = damage, i2 = owner, i3 = source (0 ForProjectile)   int_value = new index
//   14 SOUND             i0 = legacy type, i1 = x, i2 = y, i3 = style, f0 = volume, f1 = pitch  -
//                        (SoundStyle sounds are presentation ids)
//   15 NET_SEND          NetMessage.SendData(i0 msgType, i1 remoteClient, i2 ignoreClient, null, i3 number,
//                        f0 number2, f1 number3, f2 number4, i4 number5, i5 number6, i6 number7)   -
//   16 STRIKE_NPC        i0 = npc index, i1 = damage, i2 = hitDirection, i3 = 1 no interaction, i4 = crit,
//                        f0 = knockBack (NPC.StrikeNPC / StrikeNPCNoInteraction)    float_value = damage dealt
//   17 HIT_PLAYER        i0 = player, i1 = damage, i2 = hitDirection, i3 = pvp, i4 = quiet, i5 = crit,
//                        i6 = cooldownCounter (Player.Hurt with PlayerDeathReason.ByNPC(whoAmI))   float_value = result
//   18 TILE_OP           i0 = op: 0 KillTile(i1, i2, fail i3, effectOnly i4, noItem i5),
//                        1 SquareTileFrame(i1, i2, resetFrame i3), 2 NetMessage.SendTileSquare(-1, i1, i2, size i3)  -
//   19 SERVICE           i0 = service id (table below), args in i1..i7 / f0..f7       int/float/bool_value
//   20 CALL              (ABI 30) i0 = managed NPC method (NPC_CALL_* in npc/update.rs), args i1.. / f0..   int/bool_value
//                        The host calls the method by its managed name, so a method the rewriter hooked runs native
//                        when its unit is admitted. Used by the update units for the parts that stay managed or live
//                        in another unit.
//
//   21 WALK_SNAPSHOT     (ABI 31, trs_npc_update_all only) i0 = slot: pack that NPC's record (host.record,
//                        record_changed = 1), Main.rand (host.rng) and its input (the `input` argument), then resume
//   22 WALK_COMMIT       i0 = slot: entry 16 finished; apply `state.inner.record` and `state.inner.rng`, refresh
//                        the active flags of the later slots, resume
//   23 WALK_FALLBACK     i0 = slot, i1 = native status: restore the slot's NPC and Main.rand as they were at the
//                        snapshot, run the managed UpdateNPC for it, refresh the later active flags, resume
//   (kinds 21..=23 never reach a unit; the walk answers kinds 0..=20 of the slot's pump as in the per-NPC loop)

// DONE of the update pump (npc/update.rs) carries the entry's return value: ints[0] (int / bool) and floats[0].
// After every command the host repacks the NPC (record_changed = 1) and `Main.rand` into the NpcHostResult.
pub const NPC_CMD_DONE: u16 = 0;
pub const NPC_CMD_RNG_NEXT_MAX: u16 = 1;
pub const NPC_CMD_RNG_NEXT_RANGE: u16 = 2;
pub const NPC_CMD_RNG_NEXT_FLOAT: u16 = 3;
pub const NPC_CMD_KILL: u16 = 10;
pub const NPC_CMD_PRESENTATION: u16 = 11;
pub const NPC_CMD_SPAWN_NPC: u16 = 12;
pub const NPC_CMD_SPAWN_PROJECTILE: u16 = 13;
pub const NPC_CMD_SOUND: u16 = 14;
pub const NPC_CMD_NET_SEND: u16 = 15;
pub const NPC_CMD_STRIKE_NPC: u16 = 16;
pub const NPC_CMD_HIT_PLAYER: u16 = 17;
pub const NPC_CMD_TILE_OP: u16 = 18;
pub const NPC_CMD_SERVICE: u16 = 19;
pub const NPC_CMD_CALL: u16 = 20;
pub const NPC_CMD_WALK_SNAPSHOT: u16 = 21;
pub const NPC_CMD_WALK_COMMIT: u16 = 22;
pub const NPC_CMD_WALK_FALLBACK: u16 = 23;

// Presentation and service ids, allocated per style family (one id space each for PRESENTATION and SERVICE; the C#
// side has one partial method per family, NpcBridge.Presentation<Family>/Service<Family>, which returns true when it
// handled the id):
//
//   0..=49            shared (foundation helpers; 0 = pump self-test echo service)
//   style * 100 + n   n in 0..=99, the default block of every style 0..=127 (so 100..=12799)
//                     e.g. 100..=199 style 1 slimes, 200..=299 style 2 demon eye, 500..=599 style 5 eater of souls
//   20000 + style * 1000 + n   n in 0..=999, overflow blocks for the large families only:
//                     23000..=23999 style 3 fighters, 27000..=27999 style 7 town, 21000..=21999 style 1 slimes,
//                     26000..=26999 style 6 worms, 127000.. style 107 is 20000 + 107 * 1000 = 127000..=127999
//   A style never uses another family's ids; a segment port that needs more asks for an overflow block here first.
//   150000 + unit * 1000 + n   n in 0..=999, ABI 30 update units 1..=8 (npc/update.rs): 151000.. body,
//                     152000.. buffs, 153000.. collision, 154000.. water, 155000.. despawn, 156000.. strike,
//                     157000.. death events, 158000.. contact; ABI 31 spawn units 9..=14: 159000.. spawn flow,
//                     160000.. spawn tile and bosses, 161000.. select A, 162000.. select B, 163000.. select C,
//                     164000.. select D; 165000..=165999 the spawn kit (npc/update/spawn_kit.rs).
//
// Shared services (0..=49): 0 pump self-test echo; 1 set `NPC.gravity` = f0 (private static); 2 get `NPC.gravity`
// (float_value).
pub const NPC_SERVICE_SELFTEST_ECHO: i32 = 0;
pub const NPC_SERVICE_SET_GRAVITY: i32 = 1;
pub const NPC_SERVICE_GET_GRAVITY: i32 = 2;

pub const fn npc_family_id(style: i32, n: i32) -> i32 {
    style * 100 + n
}
pub const fn npc_family_overflow_id(style: i32, n: i32) -> i32 {
    20000 + style * 1000 + n
}
/// The id block of an ABI 30 update unit (npc/update.rs); ABI 31 spawn units 9..=14 use the same formula
/// (159000..=164999).
pub const fn npc_unit_id(unit: i32, n: i32) -> i32 {
    150000 + unit * 1000 + n
}

// ---------------------------------------------------------------------------------------------------------------------
// N28-001: the record.

/// The simulation fields of one `NPC`. Field order is the ABI; `NativeNpcRecord` in NpcBridge.cs mirrors it.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcRecord {
    // Entity
    pub active: u8,
    pub wet: u8,
    pub lava_wet: u8,
    pub honey_wet: u8,
    pub shimmer_wet: u8,
    pub wet_count: u8,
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
    // identity and AI state
    pub npc_type: i32,
    pub net_id: i32,
    pub ai_style: i32,
    pub ai_action: i32,
    pub ai: [f32; NPC_AI_SLOTS],
    pub local_ai: [f32; NPC_AI_SLOTS],
    // targeting
    pub target: i32,
    pub old_target: i32,
    pub direction_y: i32,
    pub old_direction_y: i32,
    pub sprite_direction: i32,
    pub target_rect_x: i32,
    pub target_rect_y: i32,
    pub target_rect_width: i32,
    pub target_rect_height: i32,
    pub target_set_frame: u64,
    // stats
    pub life: i32,
    pub life_max: i32,
    pub damage: i32,
    pub defense: i32,
    pub def_damage: i32,
    pub def_defense: i32,
    pub def_life_max: i32,
    pub real_life: i32,
    pub knock_back_resist: f32,
    pub scale: f32,
    pub rotation: f32,
    pub value: f32,
    pub npc_slots: f32,
    pub taken_damage_multiplier: f32,
    pub shimmer_transparency: f32,
    pub gfx_off_y: f32,
    pub step_speed: f32,
    pub teleport_time: f32,
    pub net_offset_x: f32,
    pub net_offset_y: f32,
    pub time_left: i32,
    pub alpha: i32,
    pub sound_delay: i32,
    pub extra_value: i32,
    pub home_tile_x: i32,
    pub home_tile_y: i32,
    pub door_x: i32,
    pub door_y: i32,
    pub breath: i32,
    pub alt_texture: i32,
    pub town_npc_variation_index: i32,
    pub last_interaction: i32,
    pub teleport_style: i32,
    pub catch_item: i16,
    pub release_owner: i16,
    /// `Color.PackedValue` of `NPC.color`.
    pub color: u32,
    pub frame_counter: f64,
    pub frame_x: i32,
    pub frame_y: i32,
    pub frame_width: i32,
    pub frame_height: i32,
    // flags, one byte each (0/1)
    pub just_hit: u8,
    pub no_gravity: u8,
    pub no_tile_collide: u8,
    pub collide_x: u8,
    pub collide_y: u8,
    pub boss: u8,
    pub friendly: u8,
    pub town_npc: u8,
    pub homeless: u8,
    pub dont_take_damage: u8,
    pub immortal: u8,
    pub lava_immune: u8,
    pub behind_tiles: u8,
    pub hide: u8,
    pub net_update: u8,
    pub net_always: u8,
    pub close_door: u8,
    pub confused: u8,
    pub spawned_from_statue: u8,
    pub can_be_replaced_by_other_npcs: u8,
    pub chaseable: u8,
    pub dont_take_damage_from_hostiles: u8,
    pub reflects_projectiles: u8,
    pub shimmering: u8,
    pub stinky: u8,
    pub dryad_ward: u8,
    pub midas: u8,
    pub ichor: u8,
    pub on_fire2: u8,
    pub daybreak: u8,
    pub betsys_curse: u8,
    pub set_frame_size: u8,
    pub spawn_needs_syncing: u8,
    pub despawn_encouraged: u8,
    pub dont_take_damage_still_show_life: u8,
    pub dont_count_me: u8,
    // arrays
    pub buff_type: [i32; NPC_BUFF_SLOTS],
    pub buff_time: [i32; NPC_BUFF_SLOTS],
    pub old_pos_x: [f32; NPC_TRAIL_SLOTS],
    pub old_pos_y: [f32; NPC_TRAIL_SLOTS],
    pub old_rot: [f32; NPC_TRAIL_SLOTS],
    // ABI 30 (update, strike, death): appended so the AI fields above keep their order.
    /// `oldPos.Length` (= `NPCID.Sets.TrailCacheLength[type]` after SetDefaults); entries past it are 0 and not applied.
    pub trail_length: i32,
    pub life_regen: i32,
    pub life_regen_count: i32,
    pub friendly_regen: i32,
    pub breath_counter: i32,
    pub electric_eel_counter: i32,
    pub look_for_home_timeout: i32,
    pub net_spam: i32,
    pub stats_are_scaled_for_this_many_players: i32,
    pub water_movement_speed: f32,
    pub lava_movement_speed: f32,
    pub honey_movement_speed: f32,
    pub shimmer_movement_speed: f32,
    pub difficulty: f32,
    // buff flags (UpdateNPC_BuffFlagsReset clears them, UpdateNPC_BuffSetFlags sets them), one byte each
    pub soul_drain: u8,
    pub poisoned: u8,
    pub accelerate_poisons: u8,
    pub venom: u8,
    pub chlorophyte_spore: u8,
    pub potent_acid: u8,
    pub tipsy: u8,
    pub bleeding: u8,
    pub hemorrhage: u8,
    pub shadow_flame: u8,
    pub on_fire: u8,
    pub broken_armor: u8,
    pub on_frost_burn: u8,
    pub on_frost_burn2: u8,
    pub on_fire3: u8,
    pub love_struck: u8,
    pub dripping: u8,
    pub dripping_slime: u8,
    pub dripping_sparkle_slime: u8,
    pub javelined: u8,
    pub tentacle_spiked: u8,
    pub blood_butchered: u8,
    pub celled: u8,
    pub dryad_bane: u8,
    pub oiled: u8,
    pub marked_by_scythe_whip: u8,
    pub marked_by_eel_whip: u8,
    pub blue_lightning: u8,
    pub red_lightning: u8,
    // other flags
    pub cold_damage: u8,
    pub stair_fall: u8,
    pub net_update_pending_full_spam_cooldown: u8,
    /// `NPC.immune[256]`: per-player hit cooldowns (index 255 = other NPCs / the world).
    pub immune: [i32; NPC_IMMUNE_SLOTS],
    /// `NPC.buffImmune[BuffID.Count]` as bits: bit `b % 32` of word `b / 32`.
    pub buff_immune: [u32; NPC_BUFF_IMMUNE_WORDS],
    /// `NPC.playerInteraction[256]` as bits.
    pub player_interaction: [u32; NPC_IMMUNE_SLOTS / 32],
    /// Extension slot (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 5): an index into per-mod side storage; 0 is
    /// none. Native only: the host's Pack and Apply leave it alone.
    pub ext: u32,
}

impl Default for NpcRecord {
    /// All zero (arrays past 32 entries have no derived `Default`). Every field is a plain number, so zero is valid.
    fn default() -> Self {
        // SAFETY: `NpcRecord` is `repr(C, packed)` plain old data (integers and floats only).
        unsafe { std::mem::zeroed() }
    }
}

impl NpcRecord {
    /// `Entity.Center`: `position + new Vector2(width / 2f, height / 2f)`, in f32.
    pub fn center(&self) -> (f32, f32) {
        let (px, py, w, h) = (self.position_x, self.position_y, self.width, self.height);
        (px + w as f32 / 2.0, py + h as f32 / 2.0)
    }

    /// `NPC.buffImmune[buff]` (false out of range).
    pub fn buff_immune(&self, buff: i32) -> bool {
        let words = self.buff_immune;
        buff >= 0 && (buff as usize) < NPC_BUFF_IMMUNE_WORDS * 32 && words[buff as usize / 32] & (1u32 << (buff as usize % 32)) != 0
    }
    pub fn set_buff_immune(&mut self, buff: i32, value: bool) {
        if buff < 0 || buff as usize >= NPC_BUFF_IMMUNE_WORDS * 32 {
            return;
        }
        let mut words = self.buff_immune;
        let bit = 1u32 << (buff as usize % 32);
        if value { words[buff as usize / 32] |= bit } else { words[buff as usize / 32] &= !bit }
        self.buff_immune = words;
    }
    /// `NPC.playerInteraction[player]` (false out of range).
    pub fn player_interaction(&self, player: i32) -> bool {
        let words = self.player_interaction;
        (0..256).contains(&player) && words[player as usize / 32] & (1u32 << (player as usize % 32)) != 0
    }
    pub fn set_player_interaction(&mut self, player: i32, value: bool) {
        if !(0..256).contains(&player) {
            return;
        }
        let mut words = self.player_interaction;
        let bit = 1u32 << (player as usize % 32);
        if value { words[player as usize / 32] |= bit } else { words[player as usize / 32] &= !bit }
        self.player_interaction = words;
    }

    /// `NPC.HasPlayerTarget`.
    pub fn has_player_target(&self) -> bool {
        let t = self.target;
        (0..255).contains(&t)
    }

    /// `NPC.HasNPCTarget`.
    pub fn has_npc_target(&self) -> bool {
        let t = self.target;
        t >= 300 && t < 300 + NPC_SLOTS as i32
    }

    /// `NPC.TranslatedTargetIndex`.
    pub fn translated_target_index(&self) -> i32 {
        if self.has_npc_target() {
            self.target - 300
        } else {
            self.target
        }
    }

    fn entity_state(&self) -> TrsEntityState {
        TrsEntityState {
            x: self.position_x,
            y: self.position_y,
            velocity_x: self.velocity_x,
            velocity_y: self.velocity_y,
            width: self.width,
            height: self.height,
            step_speed: self.step_speed,
            gfx_off_y: self.gfx_off_y,
        }
    }

    fn set_entity_state(&mut self, e: TrsEntityState) {
        self.position_x = e.x;
        self.position_y = e.y;
        self.velocity_x = e.velocity_x;
        self.velocity_y = e.velocity_y;
        self.step_speed = e.step_speed;
        self.gfx_off_y = e.gfx_off_y;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// N28-002: the pump.

/// The state of a managed `UnifiedRandom` (`inext`, `SeedArray[56]`).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcRng {
    pub inext: u32,
    pub seed_array: [i32; 56],
}

impl Default for NpcRng {
    fn default() -> Self {
        let (inext, seed_array) = UnifiedRandom::new(0).export_state();
        Self { inext, seed_array }
    }
}

impl NpcRng {
    pub fn to_rng(&self) -> Result<UnifiedRandom, i32> {
        let (inext, array) = (self.inext, self.seed_array);
        UnifiedRandom::from_state(inext, array).map_err(|_| NPC_ERR_RNG)
    }
    pub fn from_rng(rng: &UnifiedRandom) -> Self {
        let (inext, seed_array) = rng.export_state();
        Self { inext, seed_array }
    }
}

/// Per-call world input, built by the host for each pump start.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcAiInput {
    pub net_mode: i32,
    pub my_player: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub game_update_count: u32,
    pub ever_lasting_ticker: u64,
    pub time: f64,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub bottom_world: f32,
    pub spawn_tile_x: i32,
    pub spawn_tile_y: i32,
    pub day_time: u8,
    pub hard_mode: u8,
    pub expert_mode: u8,
    pub master_mode: u8,
    pub get_good_world: u8,
    pub remix_world: u8,
    pub zenith_world: u8,
    pub blood_moon: u8,
    pub eclipse: u8,
    /// `NPCID.Sets.UsesNewTargeting[type]` (`NPC.SupportsNPCTargets`).
    pub uses_new_targeting: u8,
    pub reserved: [u8; 2],
    /// Bit `i` = `Main.player[i].npcTypeNoAggro[type]` for this NPC's type.
    pub no_aggro_mask: [u32; 8],
    // ABI 30 (update, strike, death).
    /// `NPC.gravity` (private static) when the call starts; the body unit sets it through shared service 1.
    pub gravity: f32,
    /// `NPCID.Sets.TrailingMode[type]` (-1 none).
    pub trailing_mode: i32,
    /// `NPC_TYPE_*` bits for this NPC's type and AI style.
    pub type_flags: u32,
    /// `NPC_WORLD_*` bits.
    pub world_flags: u32,
    pub invasion_type: i32,
    /// `NPC.sWidth`, `NPC.sHeight`, `NPC.activeRangeX`, `NPC.activeRangeY` (despawn rectangles).
    pub s_width: i32,
    pub s_height: i32,
    pub active_range_x: i32,
    pub active_range_y: i32,
    pub multiplayer_npc_smoothing_range: i32,
    pub off_set_delay_time: i32,
}

// NpcAiInput::type_flags bits (for this NPC's type, or its aiStyle where noted).
pub const NPC_TYPE_NO_MP_SMOOTHING_BY_TYPE: u32 = 1 << 0; // NPCID.Sets.NoMultiplayerSmoothingByType[type]
pub const NPC_TYPE_NO_MP_SMOOTHING_BY_AI: u32 = 1 << 1; // NPCID.Sets.NoMultiplayerSmoothingByAI[aiStyle]
pub const NPC_TYPE_TAKES_DAMAGE_FROM_HOSTILES: u32 = 1 << 2; // NPCID.Sets.TakesDamageFromHostilesWithoutBeingFriendly[type]
pub const NPC_TYPE_CAN_BE_HURT_BY_BEES: u32 = 1 << 3; // NPCID.Sets.CanBeHurtByBees[type]
pub const NPC_TYPE_CATCHABLE: u32 = 1 << 4; // Main.npcCatchable[type]
pub const NPC_TYPE_CRITTER_TURNS_ON_PLAYERS: u32 = 1 << 5; // NPCID.Sets.CritterThatCanTurnOnPlayers[type]
pub const NPC_TYPE_SKIP_UPDATE_UNSYNCED: u32 = 1 << 6; // NPCID.Sets.SkipUpdateInUnsyncedTiles[type]
pub const NPC_TYPE_HURTING_BEES: u32 = 1 << 7; // NPCID.Sets.HurtingBees[type]
// NpcAiInput::world_flags bits.
pub const NPC_WORLD_RAINING: u32 = 1 << 0; // Main.raining
pub const NPC_WORLD_SLIME_RAIN: u32 = 1 << 1; // Main.slimeRain
pub const NPC_WORLD_PUMPKIN_MOON: u32 = 1 << 2; // Main.pumpkinMoon
pub const NPC_WORLD_SNOW_MOON: u32 = 1 << 3; // Main.snowMoon
pub const NPC_WORLD_BEES_FOUND: u32 = 1 << 4; // NPC.npcsFoundForCheckActive[210] || [211]
pub const NPC_WORLD_DONT_STARVE: u32 = 1 << 5; // Main.dontStarveWorld

impl NpcAiInput {
    pub fn no_aggro(&self, player: usize) -> bool {
        let mask = self.no_aggro_mask;
        player < 256 && mask[player / 32] & (1u32 << (player % 32)) != 0
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcCommand {
    pub kind: u16,
    pub reserved: u16,
    pub ints: [i32; 8],
    pub floats: [f32; 8],
}

impl NpcCommand {
    pub fn new(kind: u16) -> Self {
        Self { kind, ..Self::default() }
    }
}

/// The host's answer to a command. The host always repacks `Main.rand` into `rng`; `record` is the NPC after the
/// command (`record_changed` = 1) since a service may change it.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcHostResult {
    pub status: i32,
    pub int_value: i32,
    pub float_value: f32,
    pub bool_value: u8,
    pub record_changed: u8,
    /// ABI 31 (was reserved), `trs_npc_update_all` only: the host gave up on the slot's native run after a host-side
    /// failure (it already restored the NPC and ran the managed UpdateNPC); the walk moves on to the next slot.
    pub walk_abandon: u8,
    /// Step 11f, `trs_npc_update_all` only: not 0 = the NPC table is out of date (the players are not), so an entry that
    /// looks up another NPC goes to the host, which repacks the table first.
    pub reserved: u8,
    pub record: NpcRecord,
    pub rng: NpcRng,
}

/// The resumable AI state. `rng` is the native stream after the last step: the host copies it into `Main.rand` after
/// every start/resume, before it runs the command.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcAiState {
    pub version: u32,
    pub phase: u16,
    pub waiting: u16,
    pub ai_style: i32,
    pub steps: i32,
    pub scratch: [i32; 4],
    pub scratch_f: [f32; 4],
    pub extra: [i32; 8],
    pub rng: NpcRng,
    pub input: NpcAiInput,
    pub record: NpcRecord,
    /// ABI 30: the update pump's call (`kind` = entry id, arguments in `ints`/`floats`, see npc/update.rs). Zero for
    /// the AI pump.
    pub args: NpcCommand,
    /// ABI 31: the spawner of a spawn entry (units 9..=14, npc/update.rs); zero for every other call. The host packs
    /// it before the start and after every command, and applies its write-back fields before every command.
    pub spawner: NpcSpawner,
}

// ---------------------------------------------------------------------------------------------------------------------
// ABI 31: the spawner (plans/npc-spawn-brief.md). `NativeNpcSpawner` in NpcSpawnBridge.cs mirrors these field for field.

/// Bits of [`NpcSpawnPlayer::zones`] (the `Player.Zone*` properties of the player being spawned for).
pub const SPAWN_ZONE_CORRUPT: u32 = 1 << 0;
pub const SPAWN_ZONE_CRIMSON: u32 = 1 << 1;
pub const SPAWN_ZONE_HALLOW: u32 = 1 << 2;
pub const SPAWN_ZONE_JUNGLE: u32 = 1 << 3;
pub const SPAWN_ZONE_SNOW: u32 = 1 << 4;
pub const SPAWN_ZONE_GLOWSHROOM: u32 = 1 << 5;
pub const SPAWN_ZONE_METEOR: u32 = 1 << 6;
pub const SPAWN_ZONE_GRAVEYARD: u32 = 1 << 7;
pub const SPAWN_ZONE_DUNGEON: u32 = 1 << 8;
pub const SPAWN_ZONE_LIHZHARD_TEMPLE: u32 = 1 << 9;
pub const SPAWN_ZONE_SANDSTORM: u32 = 1 << 10;
pub const SPAWN_ZONE_TOWER_SOLAR: u32 = 1 << 11;
pub const SPAWN_ZONE_TOWER_VORTEX: u32 = 1 << 12;
pub const SPAWN_ZONE_TOWER_NEBULA: u32 = 1 << 13;
pub const SPAWN_ZONE_TOWER_STARDUST: u32 = 1 << 14;
pub const SPAWN_ZONE_OLD_ONE_ARMY: u32 = 1 << 15;
pub const SPAWN_ZONE_WATER_CANDLE: u32 = 1 << 16;
pub const SPAWN_ZONE_PEACE_CANDLE: u32 = 1 << 17;
pub const SPAWN_ZONE_SHADOW_CANDLE: u32 = 1 << 18;
pub const SPAWN_ZONE_UNDERGROUND_DESERT: u32 = 1 << 19;
pub const SPAWN_ZONE_SKY_HEIGHT: u32 = 1 << 20;
pub const SPAWN_ZONE_OVERWORLD_HEIGHT: u32 = 1 << 21;

/// Bits of [`NpcSpawnPlayer::flags`] (other facts of that player, several precomputed by the host).
pub const SPAWN_PLAYER_INSIDE_UNBREAKABLE_WALLS: u32 = 1 << 0; // player.insideUnbreakableWalls
pub const SPAWN_PLAYER_KILL_CLOTHIER: u32 = 1 << 1; // player.killClothier
pub const SPAWN_PLAYER_SUNFLOWER: u32 = 1 << 2; // player.sunflower
pub const SPAWN_PLAYER_INVIS: u32 = 1 << 3; // player.invis
pub const SPAWN_PLAYER_CALMED: u32 = 1 << 4; // player.calmed
pub const SPAWN_PLAYER_ANGLER_SET: u32 = 1 << 5; // player.anglerSetSpawnReduction
pub const SPAWN_PLAYER_NEAR_FAIRY: u32 = 1 << 6; // player.isNearFairy()
pub const SPAWN_PLAYER_NEAR_MOON_LORD: u32 = 1 << 7; // player.isNearNPC(398, NPC.MoonLordFightingDistance)
pub const SPAWN_PLAYER_JOURNEY_NO_SPAWNS: u32 = 1 << 8; // journey spawn-rate slider unlocked and GetShouldDisableSpawnsFor
pub const SPAWN_PLAYER_JOURNEY_REMAP: u32 = 1 << 9; // slider unlocked and GetRemappedSliderValueFor -> journey_remap
pub const SPAWN_PLAYER_DUNGEON_TRESPASS: u32 = 1 << 10; // DangerousDungeonCurse.GetProgressPlayerCanSafelyMatch() < GetProgressPlayerNeedsToMatch(player)
pub const SPAWN_PLAYER_ENEMY_SPAWNS: u32 = 1 << 11; // player.enemySpawns (battle potion)
pub const SPAWN_PLAYER_SCOPE: u32 = 1 << 12; // player.scope
pub const SPAWN_PLAYER_ACTIVE: u32 = 1 << 13; // player.active
pub const SPAWN_PLAYER_DEAD: u32 = 1 << 14; // player.dead

/// The facts of one player (`player_index`), packed by the host for the player a spawn entry is working on.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcSpawnPlayer {
    /// `whoAmI` of the packed player (-1: none packed).
    pub index: i32,
    pub zones: u32,
    pub flags: u32,
    pub position_x: f32,
    pub position_y: f32,
    pub width: i32,
    pub height: i32,
    pub nearby_active_npcs: f32,
    pub town_npcs: i32,
    pub afk_counter: i32,
    pub luck: f32,
    pub stat_life_max: i32,
    /// `GetEffectiveArmor(0).type` and `GetEffectiveArmor(1).type`.
    pub armor_head_type: i32,
    pub armor_body_type: i32,
    /// `inventory[selectedItem].type`.
    pub selected_item_type: i32,
    /// The journey slider's remapped value (valid when `SPAWN_PLAYER_JOURNEY_REMAP`).
    pub journey_remap: f32,
}

impl NpcSpawnPlayer {
    pub fn center(&self) -> (f32, f32) {
        (self.position_x + self.width as f32 / 2.0, self.position_y + self.height as f32 / 2.0)
    }
    pub fn zone(&self, bit: u32) -> bool {
        self.zones & bit != 0
    }
    pub fn flag(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }
}

/// Bits of [`NpcSpawnWorld::world`].
pub const SPAWN_WORLD_HALLOWEEN: u64 = 1 << 0; // Main.halloween
pub const SPAWN_WORLD_XMAS: u64 = 1 << 1; // Main.xMas
pub const SPAWN_WORLD_TENTH_ANNIVERSARY: u64 = 1 << 2; // Main.tenthAnniversaryWorld
pub const SPAWN_WORLD_DUAL_DUNGEONS: u64 = 1 << 3; // Main.dualDungeonsSeed
pub const SPAWN_WORLD_INFECTED: u64 = 1 << 4; // Main.infectedSeed
pub const SPAWN_WORLD_TEAM_BASED_SPAWNS: u64 = 1 << 5; // Main.teamBasedSpawnsSeed
pub const SPAWN_WORLD_NOT_THE_BEES: u64 = 1 << 6; // Main.notTheBeesWorld
pub const SPAWN_WORLD_DRUNK: u64 = 1 << 7; // Main.drunkWorld
pub const SPAWN_WORLD_HAS_SURFACE: u64 = 1 << 8; // Main.isThereAWorldSurface
pub const SPAWN_WORLD_HAPPY_WINDY_DAY: u64 = 1 << 9; // Main.IsItAHappyWindyDay
pub const SPAWN_WORLD_CLOUD_BG_ACTIVE: u64 = 1 << 10; // Main.cloudBGActive (as a bool: != 0)
pub const SPAWN_WORLD_JOURNEY: u64 = 1 << 11; // Main.IsJourneyMode
pub const SPAWN_WORLD_SLIME_RAIN: u64 = 1 << 12; // Main.slimeRain
pub const SPAWN_WORLD_DONT_STARVE: u64 = 1 << 13; // Main.dontStarveWorld
pub const SPAWN_WORLD_RAINING: u64 = 1 << 14; // Main.raining
pub const SPAWN_WORLD_SKYBLOCK_LOW_TILES: u64 = 1 << 15; // WorldGen.Skyblock.lowTiles
pub const SPAWN_WORLD_SHADOW_ORB_SMASHED: u64 = 1 << 16; // WorldGen.shadowOrbSmashed
pub const SPAWN_WORLD_SANDSTORM: u64 = 1 << 17; // Sandstorm.Happening
pub const SPAWN_WORLD_DD2_ONGOING: u64 = 1 << 18; // DD2Event.Ongoing
pub const SPAWN_WORLD_DD2_FIND_BARTENDER: u64 = 1 << 19; // DD2Event.ReadyToFindBartender
pub const SPAWN_WORLD_PARTY_UP: u64 = 1 << 20; // BirthdayParty.PartyIsUp
pub const SPAWN_WORLD_NO_SPAWN_CYCLE: u64 = 1 << 21; // NPC.noSpawnCycle (written back)
pub const SPAWN_WORLD_FAIRY_LOG: u64 = 1 << 22; // NPC.Spawner.fairyLog
pub const SPAWN_WORLD_TOO_WINDY_FOR_BUTTERFLIES: u64 = 1 << 23; // NPC.TooWindyForButterflies
pub const SPAWN_WORLD_DOWNED_ANY_PRE_HARDMODE_BOSS: u64 = 1 << 24; // NPC.DownedAnyPreHardmodeBoss
pub const SPAWN_WORLD_ANY_ACTIVE_BOSS: u64 = 1 << 25; // Main.CurrentFrameFlags.AnyActiveBossNPC
pub const SPAWN_WORLD_GET_GOOD: u64 = 1 << 26; // Main.getGoodWorld (also in the input)
pub const SPAWN_WORLD_PUMPKIN_MOON: u64 = 1 << 27; // Main.pumpkinMoon
pub const SPAWN_WORLD_SNOW_MOON: u64 = 1 << 28; // Main.snowMoon

/// Bits of [`NpcSpawnWorld::progress`] (`NPC.downed*`, `NPC.saved*`, `NPC.unlocked*`).
pub const SPAWN_DOWNED_BOSS1: u64 = 1 << 0;
pub const SPAWN_DOWNED_BOSS2: u64 = 1 << 1;
pub const SPAWN_DOWNED_BOSS3: u64 = 1 << 2;
pub const SPAWN_DOWNED_PLANT_BOSS: u64 = 1 << 3;
pub const SPAWN_DOWNED_GOLEM_BOSS: u64 = 1 << 4;
pub const SPAWN_DOWNED_MECH_BOSS_ANY: u64 = 1 << 5;
pub const SPAWN_DOWNED_MECH_BOSS1: u64 = 1 << 6;
pub const SPAWN_DOWNED_MECH_BOSS2: u64 = 1 << 7;
pub const SPAWN_DOWNED_MECH_BOSS3: u64 = 1 << 8;
pub const SPAWN_DOWNED_MARTIANS: u64 = 1 << 9;
pub const SPAWN_DOWNED_GOBLINS: u64 = 1 << 10;
pub const SPAWN_SAVED_ANGLER: u64 = 1 << 16;
pub const SPAWN_SAVED_BARTENDER: u64 = 1 << 17;
pub const SPAWN_SAVED_GOBLIN: u64 = 1 << 18;
pub const SPAWN_SAVED_WIZARD: u64 = 1 << 19;
pub const SPAWN_SAVED_MECH: u64 = 1 << 20;
pub const SPAWN_SAVED_STYLIST: u64 = 1 << 21;
pub const SPAWN_SAVED_TAX_COLLECTOR: u64 = 1 << 22;
pub const SPAWN_SAVED_GOLFER: u64 = 1 << 23;
pub const SPAWN_UNLOCKED_SLIME_OLD: u64 = 1 << 32;
pub const SPAWN_UNLOCKED_SLIME_YELLOW: u64 = 1 << 33;
pub const SPAWN_UNLOCKED_SLIME_PURPLE: u64 = 1 << 34;

/// World facts a spawn entry reads (packed by the host at the start and after every command). Fields marked
/// "written back" are applied to their managed statics before every command and at the end.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcSpawnWorld {
    pub world: u64,
    pub progress: u64,
    pub invasion_x: f64,
    pub invasion_type: i32,
    pub invasion_delay: i32,
    pub invasion_size: i32,
    pub invasion_size_start: i32,
    pub moon_phase: i32,
    pub wof_npc_index: i32,
    /// `Main.UnderworldLayer`.
    pub underworld_layer: i32,
    /// `Main.MaxWorldViewSize`.
    pub max_world_view_x: i32,
    pub max_world_view_y: i32,
    pub num_clouds: i32,
    pub wind_speed_target: f32,
    pub cloud_alpha: f32,
    /// `Main.CurrentFrameFlags.ActivePlayersCount`.
    pub active_players: i32,
    /// `NPC.mechQueen` (written back).
    pub mech_queen: i32,
    pub default_max_spawns: i32,
    pub default_spawn_rate: i32,
    /// `NPC.safeRangeX` / `safeRangeY` (written back: `GetSpawnArea` sets them).
    pub safe_range_x: i32,
    pub safe_range_y: i32,
    pub s_width: i32,
    pub s_height: i32,
    /// `NPC.Spawner.spawnSpaceX` / `spawnSpaceY`.
    pub spawn_space_x: i32,
    pub spawn_space_y: i32,
    /// `WorldGen.beachDistance`, `oceanDistance` (`WorldGen.oceanDepths(x, y)` is a method: a unit service).
    pub beach_distance: i32,
    pub ocean_distance: i32,
    pub gold_critter_chance: i32,
    pub fire_fly_chance: i32,
    pub fire_fly_multiple: i32,
    pub fire_fly_friendly: i32,
    pub butterfly_chance: i32,
    pub stink_bug_chance: i32,
    /// `NPC.waveNumber`.
    pub wave_number: i32,
    /// `NPC.MoonLordFightingDistance`.
    pub moon_lord_fighting_distance: i32,
    /// `Star.starfallBoost`.
    pub starfall_boost: f32,
}

impl NpcSpawnWorld {
    pub fn has(&self, bit: u64) -> bool {
        self.world & bit != 0
    }
    pub fn done(&self, bit: u64) -> bool {
        self.progress & bit != 0
    }
}

/// The spawner of a spawn entry: `NPC.Spawner`'s instance fields (pristine NPC.cs 152-262, grouped by type), the
/// working set of `TrySpawnAnNPC` and the select chain, the packed player and the world facts.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcSpawner {
    // NPC.Spawner instance fields (applied to the managed Spawner before every command, packed after).
    pub number_of_active_players: i32,
    pub reached_invasion_boss_cap: u8,
    pub day_time: u8,
    pub raining: u8,
    pub sky_mob: u8,
    pub p_x: i32,
    pub p_y: i32,
    pub luck: f32,
    pub town_npcs: i32,
    pub default_target: i32,
    pub no_worms: u8,
    pub no_ground_worms: u8,
    pub invaders: u8,
    pub spawn_friendly: u8,
    pub ignore_safe_walls: u8,
    pub water_tile: u8,
    pub near_granite: u8,
    pub near_marble: u8,
    pub spawn_spider: u8,
    pub surface_spawn: u8,
    pub spawn_underground_desert: u8,
    pub hard_dungeon: u8,
    pub deeper_than_rock_layer: u8,
    pub under_ground: u8,
    pub is_ocean: u8,
    pub is_beach: u8,
    pub is_spawning_in_wind_direction: u8,
    pub sky_behind_player: u8,
    pub living_tree: u8,
    pub dual_dungeons_spawn_rules: u8,
    pub in_dual_dungeon: u8,
    pub tresspassing_dual_dungeon: u8,
    pub in_remix_starting_area: u8,
    pub offensive_to_tim: u8,
    pub player_has_starting_health: u8,
    pub zone_corrupt: u8,
    pub zone_crimson: u8,
    pub zone_hallow: u8,
    pub zone_jungle: u8,
    pub zone_snow: u8,
    pub zone_glowshroom: u8,
    pub zone_meteor: u8,
    pub zone_graveyard: u8,
    pub zone_dungeon: u8,
    pub zone_lihzhard_temple: u8,
    pub zone_granite: u8,
    pub zone_marble: u8,
    pub zone_sandstorm: u8,
    pub zone_tower_solar: u8,
    pub zone_tower_vortex: u8,
    pub zone_tower_nebula: u8,
    pub zone_tower_stardust: u8,
    pub zone_old_one_army: u8,
    pub zone_water_candle: u8,
    pub zone_peace_candle: u8,
    pub zone_shadow_candle: u8,
    pub reserved: [u8; 3],
    // Working set (native only; the host never reads it).
    /// The player `player` describes. Setting it and yielding any command makes the host repack `player` for it.
    pub player_index: i32,
    pub spawn_tile_x: i32,
    pub spawn_tile_y: i32,
    pub ground_tile_y: i32,
    pub tile_type: i32,
    pub wall_type: i32,
    pub x_range: i32,
    pub spawn_rate: i32,
    pub max_spawns: i32,
    /// Locals that live across segments of the select chain (u11..=u14) or across yields of a kit helper.
    pub locals: [i32; 16],
    pub locals_f: [f32; 4],
    /// The kit's sub-machines (spawn_kit.rs): their phase and locals; 0 = idle.
    pub sub_phase: i32,
    pub sub: [i32; 6],
    pub player: NpcSpawnPlayer,
    pub world: NpcSpawnWorld,
}

// ---------------------------------------------------------------------------------------------------------------------
// N28-003: context tables, packed once per tick by the host (NpcBridge.PackContext) and passed by pointer to every call.

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcPlayer {
    pub active: u8,
    pub dead: u8,
    pub ghost: u8,
    pub invis: u8,
    pub gross: u8,
    pub hostile: u8,
    /// ABI 31 (was reserved): `Player.insideUnbreakableWalls` (spawning: `CheckNotSpawningOnScreen`).
    pub inside_unbreakable_walls: u8,
    pub reserved: u8,
    pub index: i32,
    pub team: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub width: i32,
    pub height: i32,
    pub aggro: i32,
    pub item_animation: i32,
    pub stat_life: i32,
    pub stat_life_max2: i32,
    pub grav_dir: f32,
    /// `Player.tankPet` (a projectile index, -1 none) and that projectile's hitbox, packed when it is in range.
    pub tank_pet: i32,
    pub tank_pet_position_x: f32,
    pub tank_pet_position_y: f32,
    pub tank_pet_width: i32,
    pub tank_pet_height: i32,
}

impl NpcPlayer {
    /// `Entity.Center`.
    pub fn center(&self) -> (f32, f32) {
        (self.position_x + self.width as f32 / 2.0, self.position_y + self.height as f32 / 2.0)
    }
    fn tank_pet_center(&self) -> (f32, f32) {
        (self.tank_pet_position_x + self.tank_pet_width as f32 / 2.0, self.tank_pet_position_y + self.tank_pet_height as f32 / 2.0)
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcPeer {
    pub active: u8,
    pub friendly: u8,
    pub town_npc: u8,
    pub boss: u8,
    pub dont_take_damage: u8,
    /// ABI 30 (was reserved).
    pub cold_damage: u8,
    pub reserved: [u8; 2],
    pub index: i32,
    pub npc_type: i32,
    pub net_id: i32,
    pub ai_style: i32,
    pub target: i32,
    pub real_life: i32,
    pub direction: i32,
    pub life: i32,
    pub life_max: i32,
    pub width: i32,
    pub height: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub ai: [f32; NPC_AI_SLOTS],
    // ABI 30: contact damage (Player.Update_NPCCollision, NPC.GetHurtByOtherNPCs, GetMeleeCollisionData).
    pub damage: i32,
    pub sprite_direction: i32,
    pub net_offset_x: f32,
    pub net_offset_y: f32,
}

impl NpcPeer {
    pub fn center(&self) -> (f32, f32) {
        (self.position_x + self.width as f32 / 2.0, self.position_y + self.height as f32 / 2.0)
    }
}

/// The read-only world an AI step sees. Index lookups are bounds-checked: an index past the table is `None`, never a
/// read past the end (the projectile module once indexed player 255 in a 255-entry table).
pub struct NpcContext<'a> {
    pub input: &'a NpcAiInput,
    pub players: &'a [NpcPlayer],
    pub npcs: &'a [NpcPeer],
}

impl<'a> NpcContext<'a> {
    pub fn player(&self, index: i32) -> Option<&'a NpcPlayer> {
        usize::try_from(index).ok().and_then(|i| self.players.get(i))
    }
    pub fn npc(&self, index: i32) -> Option<&'a NpcPeer> {
        usize::try_from(index).ok().and_then(|i| self.npcs.get(i))
    }
}

/// `NPC.HasValidTarget`.
pub fn has_valid_target(r: &NpcRecord, ctx: &NpcContext) -> bool {
    let player_ok = r.has_player_target()
        && ctx.player(r.target).is_some_and(|p| p.active != 0 && p.dead == 0 && p.ghost == 0);
    if player_ok {
        return true;
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        return ctx.npc(r.translated_target_index()).is_some_and(|n| n.active != 0);
    }
    false
}

/// `NPC.FaceTarget`.
pub fn face_target(r: &mut NpcRecord) {
    let (cx, cy) = r.center();
    let rect_cx = r.target_rect_x + r.target_rect_width / 2;
    let rect_cy = r.target_rect_y + r.target_rect_height / 2;
    r.direction = if (rect_cx as f32) < cx { -1 } else { 1 };
    r.direction_y = if (rect_cy as f32) < cy { -1 } else { 1 };
}

/// `NPC.TargetClosest(faceTarget)`.
pub fn target_closest(r: &mut NpcRecord, ctx: &NpcContext, face: bool) -> Result<(), i32> {
    target_closest_filtered(r, ctx, face, false)
}

/// `NPC.TargetClosest_WOF(faceTarget)`: only players inside the Wall of Flesh (`Player.gross`).
pub fn target_closest_wof(r: &mut NpcRecord, ctx: &NpcContext, face: bool) -> Result<(), i32> {
    target_closest_filtered(r, ctx, face, true)
}

struct Tracking {
    distance: f32,
    real_dist: f32,
    found: bool,
    /// The tank pet the NPC aims at, as its hitbox (projectile position and size), with its projectile index.
    tank: Option<(i32, f32, f32, i32, i32)>,
}

fn target_closest_filtered(r: &mut NpcRecord, ctx: &NpcContext, face: bool, wof: bool) -> Result<(), i32> {
    let mut t = Tracking { distance: 0.0, real_dist: 0.0, found: false, tank: None };
    for i in 0..PLAYER_SLOTS.min(ctx.players.len()) {
        let p = &ctx.players[i];
        if p.active != 0 && p.dead == 0 && p.ghost == 0 && (!wof || p.gross != 0) {
            try_tracking_target(r, ctx, &mut t, i)?;
        }
    }
    let _ = t.real_dist;
    set_target_tracking_values(r, ctx, face, t.tank)
}

/// `NPC.TryTrackingTarget`.
fn try_tracking_target(r: &mut NpcRecord, ctx: &NpcContext, t: &mut Tracking, j: usize) -> Result<(), i32> {
    let p = &ctx.players[j];
    let (pcx, pcy) = p.center();
    let (cx, cy) = r.center();
    let num = (pcx - cx).abs() + (pcy - cy).abs();
    let mut num2 = num - p.aggro as f32;
    let no_aggro = ctx.input.no_aggro(j);
    if no_aggro && r.direction != 0 {
        num2 += 1000.0;
    }
    if !t.found || num2 < t.distance {
        t.found = true;
        t.tank = None;
        t.real_dist = num;
        t.distance = num2;
        r.target = j as i32;
    }
    if p.tank_pet >= 0 && !no_aggro {
        let (tcx, tcy) = p.tank_pet_center();
        let mut num3 = (tcx - cx).abs() + (tcy - cy).abs();
        num3 -= 200.0;
        if num3 < t.distance && num3 < 200.0 && can_hit_points(cx, cy, 1, 1, tcx, tcy, 1, 1)? {
            t.tank = Some((p.tank_pet, p.tank_pet_position_x, p.tank_pet_position_y, p.tank_pet_width, p.tank_pet_height));
        }
    }
    Ok(())
}

/// `NPC.SetTargetTrackingValues`.
fn set_target_tracking_values(r: &mut NpcRecord, ctx: &NpcContext, mut face: bool, tank: Option<(i32, f32, f32, i32, i32)>) -> Result<(), i32> {
    if let Some((_, tx, ty, tw, th)) = tank {
        r.target_rect_x = tx as i32;
        r.target_rect_y = ty as i32;
        r.target_rect_width = tw;
        r.target_rect_height = th;
        face_rect(r);
    } else {
        if r.target < 0 || r.target >= 255 {
            r.target = 0;
        }
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        r.target_rect_x = p.position_x as i32;
        r.target_rect_y = p.position_y as i32;
        r.target_rect_width = p.width;
        r.target_rect_height = p.height;
        if p.dead != 0 {
            face = false;
        }
        if ctx.input.no_aggro(r.target as usize) && r.direction != 0 {
            face = false;
        }
        if face {
            let old_target = r.old_target;
            let flag = (0..=254).contains(&old_target);
            let num = p.item_animation == 0 && p.aggro < 0;
            let flag2 = r.boss == 0;
            if !(num & flag & flag2) {
                face_rect(r);
                if r.ai_style == 3 {
                    r.direction_y = 1;
                    if ((r.target_rect_y + r.target_rect_height) as f32) <= r.position_y + r.height as f32 {
                        r.direction_y = -1;
                    }
                }
            }
        }
    }
    if r.confused != 0 {
        r.direction *= -1;
    }
    if (r.direction != r.old_direction || r.direction_y != r.old_direction_y || r.target != r.old_target)
        && r.collide_x == 0
        && r.collide_y == 0
    {
        r.net_update = 1;
    }
    r.target_set_frame = ctx.input.ever_lasting_ticker;
    Ok(())
}

/// The direction block of `SetTargetTrackingValues`: `(float)(targetRect.X + targetRect.Width / 2) < position.X +
/// (float)(width / 2)` -- integer halves, as in the C#.
fn face_rect(r: &mut NpcRecord) {
    r.direction = 1;
    if ((r.target_rect_x + r.target_rect_width / 2) as f32) < r.position_x + (r.width / 2) as f32 {
        r.direction = -1;
    }
    r.direction_y = 1;
    if ((r.target_rect_y + r.target_rect_height / 2) as f32) < r.position_y + (r.height / 2) as f32 {
        r.direction_y = -1;
    }
}

// Collision wrappers (the tile grid is the native mirror kept by TileGridBridge; with no grid they return an error and
// the call falls back to managed).

/// `Collision.CanHit(Vector2, w, h, Vector2, w, h)`: `Vector2.ToPoint()` truncates, then the integer overload.
pub fn can_hit_points(x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit(x1 as i32, y1 as i32, w1, h1, x2 as i32, y2 as i32, w2, h2)
}

/// `Collision.CanHit(Entity, Entity)` for the NPC and a player (position and size of both).
pub fn can_hit_player(r: &NpcRecord, p: &NpcPlayer) -> Result<bool, i32> {
    can_hit_points(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, p.width, p.height)
}

/// `Collision.TileCollision(position, velocity, width, height, fallThrough, fall2, gravDir)`: the new velocity and the
/// static `Collision.up`/`down` flags.
pub fn tile_collision(r: &NpcRecord, input: &NpcAiInput, fall_through: bool, fall2: bool, grav_dir: i32) -> Result<(f32, f32, bool, bool), i32> {
    crate::tile_grid::npc_tile_collision(r.position_x, r.position_y, r.velocity_x, r.velocity_y, r.width, r.height, fall_through, fall2, grav_dir, input.max_tiles_x, input.max_tiles_y)
}

/// `Collision.SlopeCollision(position, velocity, width, height, gravity, fall)`: the Vector4 (position, velocity) and
/// the static flags (stair, stairFall, sloping, up, down).
pub fn slope_collision(r: &NpcRecord, input: &NpcAiInput, gravity: f32, fall: bool) -> Result<([f32; 4], bool, bool, bool, bool, bool), i32> {
    crate::tile_grid::npc_slope_collision(r.position_x, r.position_y, r.velocity_x, r.velocity_y, r.width, r.height, gravity, fall, input.max_tiles_x, input.max_tiles_y)
}

/// `Collision.SolidCollision(position, width, height[, acceptTopSurfaces])`.
pub fn solid_collision(px: f32, py: f32, width: i32, height: i32, accept_top_surfaces: bool, input: &NpcAiInput) -> Result<bool, i32> {
    crate::tile_grid::npc_solid_collision(px, py, width, height, accept_top_surfaces, input.max_tiles_x, input.max_tiles_y)
}

/// `Collision.WetCollision(position, width, height)`: (wet, honey, shimmer).
pub fn wet_collision(r: &NpcRecord, input: &NpcAiInput) -> Result<(bool, bool, bool), i32> {
    crate::tile_grid::npc_wet_collision(r.position_x, r.position_y, r.width, r.height, input.max_tiles_x, input.max_tiles_y)
}

/// `Collision.StepUp(ref position, ref velocity, width, height, ref stepSpeed, ref gfxOffY, gravDir, holdsMatching,
/// specialChecksMode)` on the record.
pub fn step_up(r: &mut NpcRecord, input: &NpcAiInput, grav_dir: i32, holds_matching: bool, special: i32) -> Result<(), i32> {
    let e = crate::collision_remaining::npc_step_up(r.entity_state(), grav_dir, holds_matching, special, input.max_tiles_x, input.max_tiles_y)?;
    r.set_entity_state(e);
    Ok(())
}

/// `Collision.StepDown(ref position, ref velocity, width, height, ref stepSpeed, ref gfxOffY, gravDir, waterWalk)`.
pub fn step_down(r: &mut NpcRecord, input: &NpcAiInput, grav_dir: i32, water_walk: bool) -> Result<(), i32> {
    let e = crate::collision_remaining::npc_step_down(r.entity_state(), grav_dir, water_walk, input.bottom_world, input.max_tiles_x, input.max_tiles_y)?;
    r.set_entity_state(e);
    Ok(())
}

// FNA vector math, as the projectile module does it (projectile.rs): the C# `Vector2 / float` multiplies by the
// reciprocal, computed in double on Mono.
pub fn fna_div(x: f32, divider: f32) -> f32 {
    (x as f64 * (1.0 / divider as f64)) as f32
}
pub fn xna_normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (x * x + y * y).sqrt();
    (x * inverse, y * inverse)
}
pub fn to_rotation(x: f32, y: f32) -> f32 {
    ((y as f64).atan2(x as f64)) as f32
}
pub fn rotated_by(x: f32, y: f32, radians: f64) -> (f32, f32) {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    (0.0f32 + (x * c - y * s), 0.0f32 + (x * s + y * c))
}

// ---------------------------------------------------------------------------------------------------------------------
// Routing and dispatch.

mod ai_000;
mod ai_001;
mod ai_002;
mod ai_003;
mod ai_004;
mod ai_005;
mod ai_006;
mod ai_007;
mod ai_008;
mod ai_009;
mod ai_010;
mod ai_011;
mod ai_012;
mod ai_013;
mod ai_014;
mod ai_015;
mod ai_016;
mod ai_017;
mod ai_018;
mod ai_019;
mod ai_020;
mod ai_021;
mod ai_022;
mod ai_023;
mod ai_024;
mod ai_025;
mod ai_026;
mod ai_027;
mod ai_028;
mod ai_029;
mod ai_030;
mod ai_031;
mod ai_032;
mod ai_033;
mod ai_034;
mod ai_035;
mod ai_036;
mod ai_037;
mod ai_038;
mod ai_039;
mod ai_040;
mod ai_041;
mod ai_042;
mod ai_043;
mod ai_044;
mod ai_045;
mod ai_046;
mod ai_047;
mod ai_048;
mod ai_049;
mod ai_050;
mod ai_051;
mod ai_052;
mod ai_053;
mod ai_054;
mod ai_055;
mod ai_056;
mod ai_057;
mod ai_058;
mod ai_059;
mod ai_060;
mod ai_061;
mod ai_062;
mod ai_063;
mod ai_064;
mod ai_065;
mod ai_066;
mod ai_067;
mod ai_068;
mod ai_069;
mod ai_070;
mod ai_071;
mod ai_072;
mod ai_073;
mod ai_074;
mod ai_075;
mod ai_076;
mod ai_077;
mod ai_078;
mod ai_079;
mod ai_080;
mod ai_081;
mod ai_082;
mod ai_083;
mod ai_084;
mod ai_085;
mod ai_086;
mod ai_087;
mod ai_088;
mod ai_089;
mod ai_090;
mod ai_091;
mod ai_092;
mod ai_093;
mod ai_094;
mod ai_095;
mod ai_096;
mod ai_097;
mod ai_098;
mod ai_099;
mod ai_100;
mod ai_101;
mod ai_102;
mod ai_103;
mod ai_104;
mod ai_105;
mod ai_106;
mod ai_107;
mod ai_108;
mod ai_109;
mod ai_110;
mod ai_111;
mod ai_112;
mod ai_113;
mod ai_114;
mod ai_115;
mod ai_116;
mod ai_117;
mod ai_118;
mod ai_119;
mod ai_120;
mod ai_121;
mod ai_122;
mod ai_123;
mod ai_124;
mod ai_125;
mod ai_126;
mod ai_127;

// Plan 69 (7c part 2): the simulation's minimal FindFrame (frame state the AI and the melee boxes read).
pub mod frame_sim;
// ABI 30: the update / strike / death / contact pump and its units (ABI 31: and the spawn units).
pub mod hooks;
pub mod update;
// ABI 31: the one-call update (trs_npc_update_all).
pub mod update_all;

/// One step of an NPC AI style: (state, host answer, context, rng) to the next command, as every `ai_NNN::advance`.
pub type NpcAiAdvance = fn(&mut NpcAiState, Option<&NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<NpcCommand, i32>;

/// A registered NPC AI style (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3: one dispatch point per type-switched
/// behaviour, vanilla's cases as the registered entries). `admitted`: the native pump runs it in production (each style
/// module's own `ADMITTED`, so parallel ports never edit a shared list).
#[derive(Clone, Copy)]
pub struct NpcAiStyleEntry {
    pub style: i32,
    pub admitted: bool,
    pub advance: NpcAiAdvance,
}

/// Vanilla's NPC AI styles, the registry's first rows.
static VANILLA_NPC_AI_STYLES: &[NpcAiStyleEntry] = &[
    NpcAiStyleEntry { style: 0, admitted: ai_000::ADMITTED, advance: ai_000::advance },
    NpcAiStyleEntry { style: 1, admitted: ai_001::ADMITTED, advance: ai_001::advance },
    NpcAiStyleEntry { style: 2, admitted: ai_002::ADMITTED, advance: ai_002::advance },
    NpcAiStyleEntry { style: 3, admitted: ai_003::ADMITTED, advance: ai_003::advance },
    NpcAiStyleEntry { style: 4, admitted: ai_004::ADMITTED, advance: ai_004::advance },
    NpcAiStyleEntry { style: 5, admitted: ai_005::ADMITTED, advance: ai_005::advance },
    NpcAiStyleEntry { style: 6, admitted: ai_006::ADMITTED, advance: ai_006::advance },
    NpcAiStyleEntry { style: 7, admitted: ai_007::ADMITTED, advance: ai_007::advance },
    NpcAiStyleEntry { style: 8, admitted: ai_008::ADMITTED, advance: ai_008::advance },
    NpcAiStyleEntry { style: 9, admitted: ai_009::ADMITTED, advance: ai_009::advance },
    NpcAiStyleEntry { style: 10, admitted: ai_010::ADMITTED, advance: ai_010::advance },
    NpcAiStyleEntry { style: 11, admitted: ai_011::ADMITTED, advance: ai_011::advance },
    NpcAiStyleEntry { style: 12, admitted: ai_012::ADMITTED, advance: ai_012::advance },
    NpcAiStyleEntry { style: 13, admitted: ai_013::ADMITTED, advance: ai_013::advance },
    NpcAiStyleEntry { style: 14, admitted: ai_014::ADMITTED, advance: ai_014::advance },
    NpcAiStyleEntry { style: 15, admitted: ai_015::ADMITTED, advance: ai_015::advance },
    NpcAiStyleEntry { style: 16, admitted: ai_016::ADMITTED, advance: ai_016::advance },
    NpcAiStyleEntry { style: 17, admitted: ai_017::ADMITTED, advance: ai_017::advance },
    NpcAiStyleEntry { style: 18, admitted: ai_018::ADMITTED, advance: ai_018::advance },
    NpcAiStyleEntry { style: 19, admitted: ai_019::ADMITTED, advance: ai_019::advance },
    NpcAiStyleEntry { style: 20, admitted: ai_020::ADMITTED, advance: ai_020::advance },
    NpcAiStyleEntry { style: 21, admitted: ai_021::ADMITTED, advance: ai_021::advance },
    NpcAiStyleEntry { style: 22, admitted: ai_022::ADMITTED, advance: ai_022::advance },
    NpcAiStyleEntry { style: 23, admitted: ai_023::ADMITTED, advance: ai_023::advance },
    NpcAiStyleEntry { style: 24, admitted: ai_024::ADMITTED, advance: ai_024::advance },
    NpcAiStyleEntry { style: 25, admitted: ai_025::ADMITTED, advance: ai_025::advance },
    NpcAiStyleEntry { style: 26, admitted: ai_026::ADMITTED, advance: ai_026::advance },
    NpcAiStyleEntry { style: 27, admitted: ai_027::ADMITTED, advance: ai_027::advance },
    NpcAiStyleEntry { style: 28, admitted: ai_028::ADMITTED, advance: ai_028::advance },
    NpcAiStyleEntry { style: 29, admitted: ai_029::ADMITTED, advance: ai_029::advance },
    NpcAiStyleEntry { style: 30, admitted: ai_030::ADMITTED, advance: ai_030::advance },
    NpcAiStyleEntry { style: 31, admitted: ai_031::ADMITTED, advance: ai_031::advance },
    NpcAiStyleEntry { style: 32, admitted: ai_032::ADMITTED, advance: ai_032::advance },
    NpcAiStyleEntry { style: 33, admitted: ai_033::ADMITTED, advance: ai_033::advance },
    NpcAiStyleEntry { style: 34, admitted: ai_034::ADMITTED, advance: ai_034::advance },
    NpcAiStyleEntry { style: 35, admitted: ai_035::ADMITTED, advance: ai_035::advance },
    NpcAiStyleEntry { style: 36, admitted: ai_036::ADMITTED, advance: ai_036::advance },
    NpcAiStyleEntry { style: 37, admitted: ai_037::ADMITTED, advance: ai_037::advance },
    NpcAiStyleEntry { style: 38, admitted: ai_038::ADMITTED, advance: ai_038::advance },
    NpcAiStyleEntry { style: 39, admitted: ai_039::ADMITTED, advance: ai_039::advance },
    NpcAiStyleEntry { style: 40, admitted: ai_040::ADMITTED, advance: ai_040::advance },
    NpcAiStyleEntry { style: 41, admitted: ai_041::ADMITTED, advance: ai_041::advance },
    NpcAiStyleEntry { style: 42, admitted: ai_042::ADMITTED, advance: ai_042::advance },
    NpcAiStyleEntry { style: 43, admitted: ai_043::ADMITTED, advance: ai_043::advance },
    NpcAiStyleEntry { style: 44, admitted: ai_044::ADMITTED, advance: ai_044::advance },
    NpcAiStyleEntry { style: 45, admitted: ai_045::ADMITTED, advance: ai_045::advance },
    NpcAiStyleEntry { style: 46, admitted: ai_046::ADMITTED, advance: ai_046::advance },
    NpcAiStyleEntry { style: 47, admitted: ai_047::ADMITTED, advance: ai_047::advance },
    NpcAiStyleEntry { style: 48, admitted: ai_048::ADMITTED, advance: ai_048::advance },
    NpcAiStyleEntry { style: 49, admitted: ai_049::ADMITTED, advance: ai_049::advance },
    NpcAiStyleEntry { style: 50, admitted: ai_050::ADMITTED, advance: ai_050::advance },
    NpcAiStyleEntry { style: 51, admitted: ai_051::ADMITTED, advance: ai_051::advance },
    NpcAiStyleEntry { style: 52, admitted: ai_052::ADMITTED, advance: ai_052::advance },
    NpcAiStyleEntry { style: 53, admitted: ai_053::ADMITTED, advance: ai_053::advance },
    NpcAiStyleEntry { style: 54, admitted: ai_054::ADMITTED, advance: ai_054::advance },
    NpcAiStyleEntry { style: 55, admitted: ai_055::ADMITTED, advance: ai_055::advance },
    NpcAiStyleEntry { style: 56, admitted: ai_056::ADMITTED, advance: ai_056::advance },
    NpcAiStyleEntry { style: 57, admitted: ai_057::ADMITTED, advance: ai_057::advance },
    NpcAiStyleEntry { style: 58, admitted: ai_058::ADMITTED, advance: ai_058::advance },
    NpcAiStyleEntry { style: 59, admitted: ai_059::ADMITTED, advance: ai_059::advance },
    NpcAiStyleEntry { style: 60, admitted: ai_060::ADMITTED, advance: ai_060::advance },
    NpcAiStyleEntry { style: 61, admitted: ai_061::ADMITTED, advance: ai_061::advance },
    NpcAiStyleEntry { style: 62, admitted: ai_062::ADMITTED, advance: ai_062::advance },
    NpcAiStyleEntry { style: 63, admitted: ai_063::ADMITTED, advance: ai_063::advance },
    NpcAiStyleEntry { style: 64, admitted: ai_064::ADMITTED, advance: ai_064::advance },
    NpcAiStyleEntry { style: 65, admitted: ai_065::ADMITTED, advance: ai_065::advance },
    NpcAiStyleEntry { style: 66, admitted: ai_066::ADMITTED, advance: ai_066::advance },
    NpcAiStyleEntry { style: 67, admitted: ai_067::ADMITTED, advance: ai_067::advance },
    NpcAiStyleEntry { style: 68, admitted: ai_068::ADMITTED, advance: ai_068::advance },
    NpcAiStyleEntry { style: 69, admitted: ai_069::ADMITTED, advance: ai_069::advance },
    NpcAiStyleEntry { style: 70, admitted: ai_070::ADMITTED, advance: ai_070::advance },
    NpcAiStyleEntry { style: 71, admitted: ai_071::ADMITTED, advance: ai_071::advance },
    NpcAiStyleEntry { style: 72, admitted: ai_072::ADMITTED, advance: ai_072::advance },
    NpcAiStyleEntry { style: 73, admitted: ai_073::ADMITTED, advance: ai_073::advance },
    NpcAiStyleEntry { style: 74, admitted: ai_074::ADMITTED, advance: ai_074::advance },
    NpcAiStyleEntry { style: 75, admitted: ai_075::ADMITTED, advance: ai_075::advance },
    NpcAiStyleEntry { style: 76, admitted: ai_076::ADMITTED, advance: ai_076::advance },
    NpcAiStyleEntry { style: 77, admitted: ai_077::ADMITTED, advance: ai_077::advance },
    NpcAiStyleEntry { style: 78, admitted: ai_078::ADMITTED, advance: ai_078::advance },
    NpcAiStyleEntry { style: 79, admitted: ai_079::ADMITTED, advance: ai_079::advance },
    NpcAiStyleEntry { style: 80, admitted: ai_080::ADMITTED, advance: ai_080::advance },
    NpcAiStyleEntry { style: 81, admitted: ai_081::ADMITTED, advance: ai_081::advance },
    NpcAiStyleEntry { style: 82, admitted: ai_082::ADMITTED, advance: ai_082::advance },
    NpcAiStyleEntry { style: 83, admitted: ai_083::ADMITTED, advance: ai_083::advance },
    NpcAiStyleEntry { style: 84, admitted: ai_084::ADMITTED, advance: ai_084::advance },
    NpcAiStyleEntry { style: 85, admitted: ai_085::ADMITTED, advance: ai_085::advance },
    NpcAiStyleEntry { style: 86, admitted: ai_086::ADMITTED, advance: ai_086::advance },
    NpcAiStyleEntry { style: 87, admitted: ai_087::ADMITTED, advance: ai_087::advance },
    NpcAiStyleEntry { style: 88, admitted: ai_088::ADMITTED, advance: ai_088::advance },
    NpcAiStyleEntry { style: 89, admitted: ai_089::ADMITTED, advance: ai_089::advance },
    NpcAiStyleEntry { style: 90, admitted: ai_090::ADMITTED, advance: ai_090::advance },
    NpcAiStyleEntry { style: 91, admitted: ai_091::ADMITTED, advance: ai_091::advance },
    NpcAiStyleEntry { style: 92, admitted: ai_092::ADMITTED, advance: ai_092::advance },
    NpcAiStyleEntry { style: 93, admitted: ai_093::ADMITTED, advance: ai_093::advance },
    NpcAiStyleEntry { style: 94, admitted: ai_094::ADMITTED, advance: ai_094::advance },
    NpcAiStyleEntry { style: 95, admitted: ai_095::ADMITTED, advance: ai_095::advance },
    NpcAiStyleEntry { style: 96, admitted: ai_096::ADMITTED, advance: ai_096::advance },
    NpcAiStyleEntry { style: 97, admitted: ai_097::ADMITTED, advance: ai_097::advance },
    NpcAiStyleEntry { style: 98, admitted: ai_098::ADMITTED, advance: ai_098::advance },
    NpcAiStyleEntry { style: 99, admitted: ai_099::ADMITTED, advance: ai_099::advance },
    NpcAiStyleEntry { style: 100, admitted: ai_100::ADMITTED, advance: ai_100::advance },
    NpcAiStyleEntry { style: 101, admitted: ai_101::ADMITTED, advance: ai_101::advance },
    NpcAiStyleEntry { style: 102, admitted: ai_102::ADMITTED, advance: ai_102::advance },
    NpcAiStyleEntry { style: 103, admitted: ai_103::ADMITTED, advance: ai_103::advance },
    NpcAiStyleEntry { style: 104, admitted: ai_104::ADMITTED, advance: ai_104::advance },
    NpcAiStyleEntry { style: 105, admitted: ai_105::ADMITTED, advance: ai_105::advance },
    NpcAiStyleEntry { style: 106, admitted: ai_106::ADMITTED, advance: ai_106::advance },
    NpcAiStyleEntry { style: 107, admitted: ai_107::ADMITTED, advance: ai_107::advance },
    NpcAiStyleEntry { style: 108, admitted: ai_108::ADMITTED, advance: ai_108::advance },
    NpcAiStyleEntry { style: 109, admitted: ai_109::ADMITTED, advance: ai_109::advance },
    NpcAiStyleEntry { style: 110, admitted: ai_110::ADMITTED, advance: ai_110::advance },
    NpcAiStyleEntry { style: 111, admitted: ai_111::ADMITTED, advance: ai_111::advance },
    NpcAiStyleEntry { style: 112, admitted: ai_112::ADMITTED, advance: ai_112::advance },
    NpcAiStyleEntry { style: 113, admitted: ai_113::ADMITTED, advance: ai_113::advance },
    NpcAiStyleEntry { style: 114, admitted: ai_114::ADMITTED, advance: ai_114::advance },
    NpcAiStyleEntry { style: 115, admitted: ai_115::ADMITTED, advance: ai_115::advance },
    NpcAiStyleEntry { style: 116, admitted: ai_116::ADMITTED, advance: ai_116::advance },
    NpcAiStyleEntry { style: 117, admitted: ai_117::ADMITTED, advance: ai_117::advance },
    NpcAiStyleEntry { style: 118, admitted: ai_118::ADMITTED, advance: ai_118::advance },
    NpcAiStyleEntry { style: 119, admitted: ai_119::ADMITTED, advance: ai_119::advance },
    NpcAiStyleEntry { style: 120, admitted: ai_120::ADMITTED, advance: ai_120::advance },
    NpcAiStyleEntry { style: 121, admitted: ai_121::ADMITTED, advance: ai_121::advance },
    NpcAiStyleEntry { style: 122, admitted: ai_122::ADMITTED, advance: ai_122::advance },
    NpcAiStyleEntry { style: 123, admitted: ai_123::ADMITTED, advance: ai_123::advance },
    NpcAiStyleEntry { style: 124, admitted: ai_124::ADMITTED, advance: ai_124::advance },
    NpcAiStyleEntry { style: 125, admitted: ai_125::ADMITTED, advance: ai_125::advance },
    NpcAiStyleEntry { style: 126, admitted: ai_126::ADMITTED, advance: ai_126::advance },
    NpcAiStyleEntry { style: 127, admitted: ai_127::ADMITTED, advance: ai_127::advance },
];

/// The NPC AI registry: indexed by style, vanilla's rows first; [`register_npc_ai_style`] adds or replaces one (the mod
/// loader, step 14). Read on every dispatch; written only by registration.
fn npc_ai_registry() -> &'static std::sync::RwLock<Vec<Option<NpcAiStyleEntry>>> {
    static REGISTRY: std::sync::OnceLock<std::sync::RwLock<Vec<Option<NpcAiStyleEntry>>>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut table: Vec<Option<NpcAiStyleEntry>> = Vec::new();
        for e in VANILLA_NPC_AI_STYLES {
            let k = e.style as usize;
            if table.len() <= k {
                table.resize(k + 1, None);
            }
            table[k] = Some(*e);
        }
        std::sync::RwLock::new(table)
    })
}

/// The registered entry of `style`, if any.
pub fn npc_ai_style(style: i32) -> Option<NpcAiStyleEntry> {
    let k = usize::try_from(style).ok()?;
    npc_ai_registry().read().unwrap_or_else(|e| e.into_inner()).get(k).copied().flatten()
}

/// Register (or replace) an NPC AI style; returns the entry it replaced. A negative style is refused (`None`, nothing
/// registered): -1 is the pump self-test.
pub fn register_npc_ai_style(entry: NpcAiStyleEntry) -> Option<NpcAiStyleEntry> {
    let k = usize::try_from(entry.style).ok()?;
    let mut table = npc_ai_registry().write().unwrap_or_else(|e| e.into_inner());
    if table.len() <= k {
        table.resize(k + 1, None);
    }
    table[k].replace(entry)
}

/// Whether the native pump runs a style in production (the registry's `admitted`).
pub fn npc_ai_admitted(style: i32) -> bool {
    npc_ai_style(style).is_some_and(|e| e.admitted)
}

#[no_mangle]
pub extern "C" fn trs_npc_ai_route(style: i32) -> i32 {
    npc_ai_admitted(style) as i32
}

/// One step of the AI: run until the next host command or the end. Every style is a function of
/// (state, host answer, context, rng).
fn dispatch(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if state.ai_style == NPC_AI_SELFTEST_STYLE {
        return selftest_advance(state, host, rng);
    }
    // The style's registered step (vanilla's or a mod's); an unregistered style is not admitted.
    match npc_ai_style(state.ai_style) {
        Some(e) => (e.advance)(state, host, ctx, rng),
        None => Err(NPC_ERR_NOT_ADMITTED),
    }
}

/// Pump self-test: draw `Next(100)` natively, ask the host to echo it (a SERVICE round trip whose RNG export the host
/// can check against `Main.rand`), then write the draw to `ai[0]` and the echo to `localAI[0]`.
fn selftest_advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let draw = rng.next_max(100).map_err(|_| NPC_ERR_RNG)?;
            state.scratch[0] = draw;
            state.phase = 1;
            state.waiting = NPC_CMD_SERVICE;
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = NPC_SERVICE_SELFTEST_ECHO;
            c.ints[1] = draw;
            Ok(c)
        }
        (1, Some(h)) => {
            if h.status != 0 || h.int_value != state.scratch[0] {
                return Err(NPC_ERR_BAD_HOST);
            }
            state.record.ai[0] = state.scratch[0] as f32;
            state.record.local_ai[0] = h.int_value as f32;
            state.phase = 2;
            state.waiting = NPC_CMD_DONE;
            Ok(NpcCommand::new(NPC_CMD_DONE))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if state.version != NPC_AI_STATE_VERSION {
        return Err(NPC_ERR_BAD_STATE);
    }
    if state.steps >= NPC_AI_MAX_STEPS {
        return Err(NPC_ERR_BAD_STATE);
    }
    state.steps += 1;
    let mut rng = state.rng.to_rng()?;
    let mut result = dispatch(state, host, ctx, &mut rng);
    // Step 1d: a presentation command becomes an effect and the AI goes on at once (sim::defer_presentation).
    let blank = NpcHostResult::default();
    while let Ok(c) = &result {
        if !crate::sim::defer_npc_presentation(state.record.who_am_i, c, &state.record) {
            break;
        }
        if state.steps >= NPC_AI_MAX_STEPS {
            return Err(NPC_ERR_BAD_STATE);
        }
        state.steps += 1;
        result = dispatch(state, Some(&blank), ctx, &mut rng);
    }
    state.rng = NpcRng::from_rng(&rng);
    result
}

/// Borrow the context tables; both must be the full tables (255 players, 200 NPCs).
unsafe fn tables<'a>(players: *const NpcPlayer, player_count: i32, npcs: *const NpcPeer, npc_count: i32) -> Option<(&'a [NpcPlayer], &'a [NpcPeer])> {
    if crate::ffi_slice::is_bad(players, player_count) || crate::ffi_slice::is_bad(npcs, npc_count) {
        return None;
    }
    if player_count != PLAYER_SLOTS as i32 || npc_count != NPC_SLOTS as i32 || players.is_null() || npcs.is_null() {
        return None;
    }
    Some((crate::ffi_slice::slice(players, PLAYER_SLOTS), crate::ffi_slice::slice(npcs, NPC_SLOTS)))
}

fn guarded(f: impl FnOnce() -> i32 + std::panic::UnwindSafe) -> i32 {
    std::panic::catch_unwind(f).unwrap_or(NPC_ERR_PANIC)
}

#[no_mangle]
pub extern "C" fn trs_npc_layout(
    record_size: *mut i32,
    input_size: *mut i32,
    rng_size: *mut i32,
    state_size: *mut i32,
    host_size: *mut i32,
    command_size: *mut i32,
    player_size: *mut i32,
    peer_size: *mut i32,
) -> i32 {
    let outs = [record_size, input_size, rng_size, state_size, host_size, command_size, player_size, peer_size];
    if outs.iter().any(|p| p.is_null()) {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let sizes = [
        std::mem::size_of::<NpcRecord>(),
        std::mem::size_of::<NpcAiInput>(),
        std::mem::size_of::<NpcRng>(),
        std::mem::size_of::<NpcAiState>(),
        std::mem::size_of::<NpcHostResult>(),
        std::mem::size_of::<NpcCommand>(),
        std::mem::size_of::<NpcPlayer>(),
        std::mem::size_of::<NpcPeer>(),
    ];
    for (out, size) in outs.iter().zip(sizes) {
        unsafe { **out = size as i32 };
    }
    0
}

/// Start one AI call. `ai_style` is normally `record.ai_style`; the host passes [`NPC_AI_SELFTEST_STYLE`] for the
/// self-check. Writes the state (with the advanced RNG) and the first command; returns 0 or an `NPC_ERR_*` code.
#[no_mangle]
pub extern "C" fn trs_npc_ai_start(
    ai_style: i32,
    record: *const NpcRecord,
    input: *const NpcAiInput,
    rng: *const NpcRng,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    state_out: *mut NpcAiState,
    command_out: *mut NpcCommand,
) -> i32 {
    if record.is_null() || input.is_null() || rng.is_null() || state_out.is_null() || command_out.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut state = NpcAiState {
            version: NPC_AI_STATE_VERSION,
            ai_style,
            rng: unsafe { std::ptr::read_unaligned(rng) },
            input: unsafe { std::ptr::read_unaligned(input) },
            record: unsafe { std::ptr::read_unaligned(record) },
            ..NpcAiState::default()
        };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        match advance(&mut state, None, &ctx) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// Resume after the host ran the pending command. The host result carries `Main.rand` (always imported) and the NPC
/// (imported when `record_changed`).
#[no_mangle]
pub extern "C" fn trs_npc_ai_resume(
    state: *const NpcAiState,
    host: *const NpcHostResult,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    state_out: *mut NpcAiState,
    command_out: *mut NpcCommand,
) -> i32 {
    if state.is_null() || host.is_null() || state_out.is_null() || command_out.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut state = unsafe { std::ptr::read_unaligned(state) };
        let host = unsafe { std::ptr::read_unaligned(host) };
        if state.waiting == NPC_CMD_DONE {
            return NPC_ERR_BAD_STATE;
        }
        state.rng = host.rng;
        if host.record_changed != 0 {
            state.record = host.record;
        }
        let input = state.input;
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        match advance(&mut state, Some(&host), &ctx) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(x: f32, y: f32) -> NpcPlayer {
        NpcPlayer { active: 1, position_x: x, position_y: y, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() }
    }

    fn tables_with(players: &[(usize, NpcPlayer)]) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        for (i, p) in players {
            ps[*i] = NpcPlayer { index: *i as i32, ..*p };
        }
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn npc_at(x: f32, y: f32) -> NpcRecord {
        NpcRecord { active: 1, position_x: x, position_y: y, width: 18, height: 40, direction: 1, direction_y: 1, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn ai_styles_are_registered_and_a_registration_adds_or_replaces() {
        // Vanilla's rows: every style module, its own ADMITTED.
        assert_eq!(VANILLA_NPC_AI_STYLES.len(), 128);
        for e in VANILLA_NPC_AI_STYLES {
            assert_eq!(npc_ai_admitted(e.style), e.admitted, "style {}", e.style);
        }
        assert!(npc_ai_style(-1).is_none() && npc_ai_style(1_000_000).is_none());
        // A new style (as a mod would add): dispatched through the registry; registering again replaces it.
        fn step(state: &mut NpcAiState, _: Option<&NpcHostResult>, _: &NpcContext, _: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
            state.record.ai[0] = 7.0;
            Ok(NpcCommand::new(NPC_CMD_DONE))
        }
        let entry = NpcAiStyleEntry { style: 900_001, admitted: true, advance: step };
        assert!(register_npc_ai_style(entry).is_none());
        assert!(register_npc_ai_style(entry).is_some());
        assert!(register_npc_ai_style(NpcAiStyleEntry { style: -5, ..entry }).is_none() && npc_ai_style(-5).is_none());
        let mut state = NpcAiState { ai_style: 900_001, ..NpcAiState::default() };
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &[], npcs: &[] };
        let c = dispatch(&mut state, None, &ctx, &mut UnifiedRandom::new(0)).unwrap();
        assert_eq!((c.kind, { state.record.ai }[0]), (NPC_CMD_DONE, 7.0));
    }

    #[test]
    fn layout_sizes_are_stable() {
        // The C# mirror checks the same numbers at first use; a change here is an ABI change.
        // 630 at ABI 28/29; 2486 at ABI 30 (64 trail slots, immune[256], buff and interaction bit sets, buff flags); 2490 with the step 0b extension slot.
        assert_eq!(std::mem::size_of::<NpcRecord>(), 2490);
        assert_eq!(std::mem::size_of::<NpcRng>(), 228);
        assert_eq!(std::mem::size_of::<NpcCommand>(), 68);
        let mut s = [0i32; 8];
        let [a, b, c, d, e, f, g, h] = &mut s;
        assert_eq!(trs_npc_layout(a, b, c, d, e, f, g, h), 0);
        assert_eq!(s[0], 2490);
        assert_eq!(s[3] as usize, std::mem::size_of::<NpcAiState>());
    }

    #[test]
    fn target_closest_picks_the_nearest_live_player_and_faces_it() {
        let (ps, ns) = tables_with(&[(0, player(1000.0, 100.0)), (3, player(100.0, 300.0)), (5, NpcPlayer { dead: 1, ..player(205.0, 100.0) })]);
        let input = NpcAiInput { ever_lasting_ticker: 77, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.target }, 3);
        let (rx, ry, rw, rh) = (r.target_rect_x, r.target_rect_y, r.target_rect_width, r.target_rect_height);
        assert_eq!((rx, ry, rw, rh), (100, 300, 20, 42));
        assert_eq!((r.direction, r.direction_y), (-1, 1));
        assert_eq!({ r.net_update }, 1);
        assert_eq!({ r.target_set_frame }, 77);
    }

    #[test]
    fn target_closest_aggro_and_no_aggro_shift_the_choice() {
        let mut far = player(600.0, 100.0);
        far.aggro = 1000;
        let (ps, ns) = tables_with(&[(1, player(250.0, 100.0)), (2, far)]);
        let mut input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.target }, 2, "aggro 1000 outweighs 350 px");
        input.no_aggro_mask[0] = 1 << 2;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.target }, 1, "npcTypeNoAggro adds 1000");
    }

    #[test]
    fn target_closest_with_no_players_falls_back_to_player_zero() {
        let (ps, ns) = tables_with(&[]);
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        r.target = 254;
        r.old_target = 254;
        r.collide_y = 1;
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.target }, 254, "no candidate: target is kept when it is in range");
        r.target = 255;
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.target }, 0, "out of range: reset to 0");
        assert_eq!({ r.net_update }, 0, "collideY suppresses netUpdate");
    }

    #[test]
    fn target_closest_confused_flips_and_style3_uses_feet() {
        let (ps, ns) = tables_with(&[(0, player(300.0, 90.0))]);
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        r.confused = 1;
        target_closest(&mut r, &ctx, true).unwrap();
        assert_eq!({ r.direction }, -1);
        let mut r = npc_at(200.0, 100.0);
        r.ai_style = 3;
        target_closest(&mut r, &ctx, true).unwrap();
        // player bottom 132 > npc bottom 140? 90 + 42 = 132 <= 140: directionY = -1.
        assert_eq!({ r.direction_y }, -1);
    }

    #[test]
    fn target_closest_wof_only_sees_gross_players() {
        let (ps, ns) = tables_with(&[(0, player(210.0, 100.0)), (7, NpcPlayer { gross: 1, ..player(900.0, 100.0) })]);
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(200.0, 100.0);
        target_closest_wof(&mut r, &ctx, false).unwrap();
        assert_eq!({ r.target }, 7);
        assert_eq!({ r.direction }, 1, "faceTarget false keeps the direction");
    }

    #[test]
    fn has_valid_target_is_bounds_checked() {
        let (ps, mut ns) = tables_with(&[(4, player(0.0, 0.0))]);
        ns[10].active = 1;
        let mut input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = npc_at(0.0, 0.0);
        r.target = 4;
        assert!(has_valid_target(&r, &ctx));
        r.target = 255;
        assert!(!has_valid_target(&r, &ctx));
        r.target = 310;
        assert!(!has_valid_target(&r, &ctx), "NPC targets need UsesNewTargeting");
        input.uses_new_targeting = 1;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        assert!(has_valid_target(&r, &ctx));
        r.target = 499;
        assert!(!has_valid_target(&r, &ctx));
        assert!(ctx.player(255).is_none() && ctx.npc(200).is_none() && ctx.player(-1).is_none());
    }

    #[test]
    fn route_matches_admitted() {
        for style in -1..=130 {
            assert_eq!(trs_npc_ai_route(style), npc_ai_admitted(style) as i32);
        }
        let (ps, ns) = tables_with(&[]);
        let record = npc_at(0.0, 0.0);
        let input = NpcAiInput::default();
        let rng = NpcRng::default();
        let mut state = NpcAiState::default();
        let mut command = NpcCommand::default();
        let status = trs_npc_ai_start(200, &record, &input, &rng, ps.as_ptr(), ps.len() as i32, ns.as_ptr(), ns.len() as i32, &mut state, &mut command);
        assert_eq!(status, NPC_ERR_NOT_ADMITTED);
        let status = trs_npc_ai_start(200, &record, &input, &rng, ps.as_ptr(), 254, ns.as_ptr(), ns.len() as i32, &mut state, &mut command);
        assert_eq!(status, NPC_ERR_BAD_ARGUMENT, "short tables are refused");
    }

    #[test]
    fn selftest_pump_round_trips_the_rng_through_the_host() {
        let (ps, ns) = tables_with(&[]);
        let record = npc_at(0.0, 0.0);
        let input = NpcAiInput::default();
        // The "managed" stream: a reference generator the host would hold as Main.rand.
        let mut managed = UnifiedRandom::new(20261128);
        for _ in 0..13 {
            managed.next();
        }
        let start_rng = NpcRng::from_rng(&managed);
        let mut state = NpcAiState::default();
        let mut command = NpcCommand::default();
        assert_eq!(trs_npc_ai_start(NPC_AI_SELFTEST_STYLE, &record, &input, &start_rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), 0);
        let expected = managed.next_max(100).unwrap();
        assert_eq!({ command.kind }, NPC_CMD_SERVICE);
        assert_eq!({ command.ints }[1], expected);
        // Export before the yield: the state's RNG is the managed stream after exactly one draw.
        assert_eq!(state.rng, NpcRng::from_rng(&managed));
        // The host service draws from the shared stream too, then hands it back.
        let mut host_stream = state.rng.to_rng().unwrap();
        let service_draw = host_stream.next();
        assert_eq!(service_draw, managed.next());
        let host = NpcHostResult { int_value: expected, record_changed: 1, record: state.record, rng: NpcRng::from_rng(&host_stream), ..NpcHostResult::default() };
        let mut out = NpcAiState::default();
        assert_eq!(trs_npc_ai_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut command), 0);
        assert_eq!({ command.kind }, NPC_CMD_DONE);
        assert_eq!({ out.record.ai }[0], expected as f32);
        assert_eq!({ out.record.local_ai }[0], expected as f32);
        assert_eq!(out.rng, NpcRng::from_rng(&managed), "the end state includes the host's draw");
        // Resuming a finished pump is refused.
        let mut again = NpcAiState::default();
        assert_eq!(trs_npc_ai_resume(&out, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut again, &mut command), NPC_ERR_BAD_STATE);
        // A wrong echo is a host error.
        let bad = NpcHostResult { int_value: expected + 1, ..host };
        assert_eq!(trs_npc_ai_resume(&state, &bad, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut again, &mut command), NPC_ERR_BAD_HOST);
    }

    #[test]
    fn vector_helpers_match_the_projectile_module() {
        assert_eq!(fna_div(10.0, 3.0), (10.0f64 * (1.0 / 3.0f64)) as f32);
        let (x, y) = xna_normalize(3.0, 4.0);
        assert!((x - 0.6).abs() < 1e-6 && (y - 0.8).abs() < 1e-6);
        assert_eq!(to_rotation(0.0, 1.0), std::f32::consts::FRAC_PI_2);
        let r = npc_at(10.0, 20.0);
        assert_eq!(r.center(), (19.0, 40.0));
    }
}
