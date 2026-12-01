//! ABI 34 unit 29 `reset`. **Ported** (integration gate I3): `ResetEffects` (entry 464) and `UpdatePermanentBoosters`
//! (entry 465).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_RESET_EFFECTS` (464): `ResetEffects()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS` (465): `UpdatePermanentBoosters()` (**ported**)
//!
//! Source (pristine Player.cs): ResetEffects 18389-18948, UpdatePermanentBoosters 12946-12962.
//!
//! Ids: presentation and service `player_unit_id(29, 0..=999)` = 229000..=229999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit29Reset.cs` (`PresentationUnit29` / `ServiceUnit29`).
//!
//! `ResetEffects` is a run of record writes. Its managed statements are CALLs, in source order: the shimmer sound (636),
//! the reference nulls `honeyCombItem`, `starCloakItem` and its four overrides, `brainOfConfusionItem`, `boneGloveItem`
//! (594, fields 5, 0..=4, 7, 6), `ammoCyclingMode = None` (598), `portableStoolInfo.Reset()` (637), the Journey
//! infinite-placement check of the local player (635), `MinecartSettings` (638) and `mount.CheckMountBuff(this)` (639).
//! Phases: 0 head (rapid attack, extra slots, shimmer), 1 after the sound, 2..=9 after each reference CALL, 10 after the
//! stool reset, 11 the `ResizeHitbox` and local-player block, 12 after the range check, 13 after the minecart settings,
//! 14 after the mount check.

use super::*;
use super::u12_tiles::resize_hitbox;

/// Every entry of the unit is ported; the two entries are admitted together.
pub const ADMITTED: bool = true;

/// `Player.DefaultTileRangeX` / `DefaultTileRangeY` (pristine 2475-2477).
const DEFAULT_TILE_RANGE_X: i32 = 5;
const DEFAULT_TILE_RANGE_Y: i32 = 3;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_RESET_EFFECTS | PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_RESET_EFFECTS => reset_effects(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS => update_permanent_boosters(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `UpdatePermanentBoosters()` (pristine 12946). Ported (N34-001).
fn update_permanent_boosters(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.used_aegis_fruit != 0 {
        r.stat_defense += 4;
    }
    if r.used_gummy_worm != 0 {
        r.fishing_skill += 3;
    }
    if r.used_ambrosia != 0 {
        r.pick_speed -= 0.05;
        r.tile_speed += 0.05;
        r.wall_speed += 0.05;
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// `ResetEffects()` (pristine 18389). The segments `seg_*` are the pristine statements between two CALLs, in source
// order (generated from the pristine text, field by field; the control flow is written out below them).

/// `ResetEffects()` over the phases of the module comment.
fn reset_effects(state: &mut PlayerState, host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => reset_head(state),
        (1, Some(_)) => after_sound(state),
        (2, Some(_)) => {
            seg_c(&mut state.record);
            yield_at(state, 3, OutWriter::call(PLAYER_CALL_SET_AMMO_CYCLING_MODE).int(0).build()?)
        }
        (3, Some(_)) => {
            seg_d(&mut state.record);
            yield_at(state, 4, set_item_reference(7)?)
        }
        (4, Some(_)) => {
            seg_e(&mut state.record);
            yield_at(state, 5, set_item_reference(0)?)
        }
        (5, Some(_)) => yield_at(state, 6, set_item_reference(1)?),
        (6, Some(_)) => yield_at(state, 7, set_item_reference(2)?),
        (7, Some(_)) => yield_at(state, 8, set_item_reference(3)?),
        (8, Some(_)) => yield_at(state, 9, set_item_reference(4)?),
        (9, Some(_)) => {
            seg_f(&mut state.record);
            yield_at(state, 10, set_item_reference(6)?)
        }
        (10, Some(_)) => {
            seg_g(&mut state.record);
            yield_at(state, 11, call(PLAYER_CALL_PORTABLE_STOOL_RESET))
        }
        (11, Some(_)) => reset_local_block(state),
        (12, Some(_)) => {
            // The Journey range check's answer (CALL 635).
            let enabled = host.map(|h| h.bool_value != 0).unwrap_or(false);
            far_placement_done(state, enabled)
        }
        (13, Some(_)) => {
            if state.record.is_display_doll_or_inanimate == 0 {
                return yield_at(state, 14, call(PLAYER_CALL_MOUNT_CHECK_BUFF));
            }
            finish(state, done())
        }
        (14, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The item-reference write `field = null` (CALL 594: a1 = the field, a2 = -1).
fn set_item_reference(field: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(field).int(-1).build()
}

/// Phase 0 (pristine 18391-18427): `IsAllowedToHoldItems = true`, the rapid attack decay, the extra accessory slots and
/// the shimmer rise. The shimmer sound (CALL 636, pristine 18420) is the only CALL here.
fn reset_head(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let input = state.input;
    let r = &mut state.record;
    r.is_allowed_to_hold_items = 1;
    if r.rapid_attack_bonus > 0.0f32 {
        r.rapid_attack_bonus -= 0.005f32;
        if r.rapid_attack_bonus < 0.0f32 {
            r.rapid_attack_bonus = 0.0f32;
        }
    }
    if r.extra_accessory != 0 && (input.has(PLAYER_WORLD_EXPERT) || input.has(PLAYER_WORLD_GAME_MENU)) {
        r.extra_accessory_slots = 1;
    } else {
        r.extra_accessory_slots = 0;
    }
    // `if (shimmering)` rises and clamps; `else if (shimmerTransparency > 0)` plays the sound at exactly 0.8 (before its decay).
    let play = if r.shimmering != 0 {
        r.shimmer_transparency += 0.015f32;
        if r.shimmer_transparency > 0.8f32 {
            r.shimmer_transparency = 0.8f32;
        }
        false
    } else {
        r.shimmer_transparency > 0.0f32 && r.shimmer_transparency == 0.8f32
    };
    if play {
        let c = OutWriter::call(PLAYER_CALL_PLAY_SOUND_TILE).int(19).int(r.position_x as i32).int(r.position_y as i32).int(3).build()?;
        return yield_at(state, 1, c);
    }
    after_sound(state)
}

/// The rest of the shimmer block and everything up to `honeyCombItem = null` (CALL 594, field 5). Phase 1 resumes here
/// after the sound; the decay is recomputed from the same fields the head read (the sound writes none of them).
fn after_sound(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    shimmer_decay(&mut state.record);
    seg_b(&mut state.record);
    if state.record.forced_gravity > 0 {
        state.record.forced_gravity -= 1;
    }
    yield_at(state, 2, set_item_reference(5)?)
}

/// The decay of the `else if` shimmer branch (pristine 18422-18426): it runs when `shimmering` was clear and the
/// transparency was positive, before `shimmering` is cleared in `seg_b`.
fn shimmer_decay(r: &mut PlayerRecord) {
    if r.shimmering == 0 && r.shimmer_transparency > 0.0f32 {
        r.shimmer_transparency -= 0.015f32;
        if r.shimmer_transparency < 0.0f32 {
            r.shimmer_transparency = 0.0f32;
        }
    }
}

/// Pristine 18428-18495: from `shimmering = false` to the `forcedGravity` block.
fn seg_b(r: &mut PlayerRecord) {
    r.shimmering = 0;  // shimmering
    r.fairy_boots = 0;  // fairyBoots
    r.hellfire_treads = 0;  // hellfireTreads
    r.moon_lord_legs = 0;  // moonLordLegs
    r.dead_mans_sweater = 0;  // deadMansSweater
    r.flower_boots = 0;  // flowerBoots
    r.arctic_diving_gear = 0;  // arcticDivingGear
    r.no_building = 0;  // noBuilding
    r.strong_bees = 0;  // strongBees
    r.armor_penetration = 0;  // armorPenetration
    r.melee_armor_penetration = 0;  // meleeArmorPenetration
    r.ash_wood_bonus = 0;  // ashWoodBonus
    r.shroomite_stealth = 0;  // shroomiteStealth
    r.stat_defense = 0;  // statDefense
    r.acc_watch = 0;  // accWatch
    r.acc_compass = 0;  // accCompass
    r.acc_depth_meter = 0;  // accDepthMeter
    r.acc_diving_helm = 0;  // accDivingHelm
    r.can_float_in_water = 0;  // canFloatInWater
    r.life_regen = 0;  // lifeRegen
    r.mana_cost = 1f32;  // manaCost
    r.melee_speed = 1f32;  // meleeSpeed
    r.melee_damage = 1f32;  // meleeDamage
    r.ranged_damage = 1f32;  // rangedDamage
    r.ranged_mult_damage = 1f32;  // rangedMultDamage
    r.magic_damage = 1f32;  // magicDamage
    r.minion_damage = 1f32;  // minionDamage
    r.summoner_weapon_speed_bonus = 0f32;  // summonerWeaponSpeedBonus
    r.melee_crit = 4;  // meleeCrit
    r.ranged_crit = 4;  // rangedCrit
    r.magic_crit = 4;  // magicCrit
    r.has_football = 0;  // hasFootball
    r.drawing_football = 0;  // drawingFootball
    r.minion_kb = 0f32;  // minionKB
    r.move_speed = 1f32;  // moveSpeed
    r.strongest_move_speed_debuff = 1f32;  // strongestMoveSpeedDebuff
    r.bone_armor = 0;  // boneArmor
    r.honey = 0;  // honey
    r.frost_armor = 0;  // frostArmor
    r.rocket_boots = 0;  // rocketBoots
    r.vanity_rocket_boots = 0;  // vanityRocketBoots
    r.fire_walk = 0;  // fireWalk
    r.no_knockback = 0;  // noKnockback
    r.jump_boost = 0;  // jumpBoost
    r.frog_leg_jump_boost = 0;  // frogLegJumpBoost
    r.sky_stone_effects = 0;  // skyStoneEffects
    r.no_fall_dmg = 0;  // noFallDmg
    r.acc_flipper = 0;  // accFlipper
    r.dead_cells_potion_station = 0;  // deadCellsPotionStation
    r.spawn_max = 0;  // spawnMax
    r.space_gun = 0;  // spaceGun
    r.kill_guide = 0;  // killGuide
    r.kill_clothier = 0;  // killClothier
    r.lava_immune = 0;  // lavaImmune
    r.gills = 0;  // gills
    r.slow_fall = 0;  // slowFall
    r.find_treasure = 0;  // findTreasure
    r.biome_sight = 0;  // biomeSight
    r.invis = 0;  // invis
    r.night_vision = 0;  // nightVision
    r.enemy_spawns = 0;  // enemySpawns
    r.has_titanium_storm_buff = 0;  // hasTitaniumStormBuff
    r.thorns = 0f32;  // thorns
    r.aggro = 0;  // aggro
    r.water_walk = 0;  // waterWalk
    r.water_walk2 = 0;  // waterWalk2
    r.detect_creature = 0;  // detectCreature
    r.grav_control = 0;  // gravControl
}

/// Pristine 18501-18592: after `honeyCombItem = null`, before `ammoCyclingMode` (CALL 598).
fn seg_c(r: &mut PlayerRecord) {
    r.grav_control2 = 0;  // gravControl2
    r.stat_life_max2 = r.stat_life_max;  // statLifeMax2 = statLifeMax
    r.stat_mana_max2 = r.stat_mana_max;  // statManaMax2 = statManaMax
    r.chloro_ammo_cost80 = 0;  // chloroAmmoCost80
    r.huntress_ammo_cost90 = 0;  // huntressAmmoCost90
    r.ammo_cost80 = 0;  // ammoCost80
    r.ammo_cost75 = 0;  // ammoCost75
    r.mana_regen_buff = 0;  // manaRegenBuff
    r.has_credits_scene_music_box = 0;  // hasCreditsSceneMusicBox
    r.arrow_damage = 1f32;  // arrowDamage
    r.arrow_damage_additive_stack = 0f32;  // arrowDamageAdditiveStack
    r.bullet_damage = 1f32;  // bulletDamage
    r.rocket_damage = 1f32;  // rocketDamage
    r.cool_whip_buff = 0;  // coolWhipBuff
    r.cob_whip_buff = 0;  // cobWhipBuff
    r.yoraiz0r_eye = 0;  // yoraiz0rEye
    r.yoraiz0r_darkness = 0;  // yoraiz0rDarkness
    r.has_floating_tube = 0;  // hasFloatingTube
    r.has_unicorn_horn = 0;  // hasUnicornHorn
    r.has_angel_halo = 0;  // hasAngelHalo
    r.has_rainbow_cursor = 0;  // hasRainbowCursor
    r.music_box_silence = 0;  // musicBoxSilence
    r.leinfors_hair = 0;  // leinforsHair
    r.override_fishing_bobber = -1;  // overrideFishingBobber
    r.suspiciouslooking_tentacle = 0;  // suspiciouslookingTentacle
    r.crimson_heart = 0;  // crimsonHeart
    r.light_orb = 0;  // lightOrb
    r.blue_fairy = 0;  // blueFairy
    r.red_fairy = 0;  // redFairy
    r.green_fairy = 0;  // greenFairy
    r.wisp = 0;  // wisp
    r.bunny = 0;  // bunny
    r.turtle = 0;  // turtle
    r.eater = 0;  // eater
    r.trident = 0;  // trident
    r.skeletron = 0;  // skeletron
    r.hornet = 0;  // hornet
    r.zephyrfish = 0;  // zephyrfish
    r.tiki = 0;  // tiki
    r.lizard = 0;  // lizard
    r.parrot = 0;  // parrot
    r.sapling = 0;  // sapling
    r.c_sapling = 0;  // cSapling
    r.truffle = 0;  // truffle
    r.stress_ball = 0;  // stressBall
    r.selected_kite = -1;  // selectedKite
    r.staff_of_regrowth_bonus = 0;  // staffOfRegrowthBonus
    r.yoyo_glove = 0;  // yoyoGlove
    r.magic_string = 0;  // magicString
    r.counter_weight = 0;  // counterWeight
    r.vanity_counter_weight = 0;  // vanityCounterWeight
    r.string_color = 0;  // stringColor
    r.yoyo_string = 0;  // yoyoString
    r.shadow_dodge = 0;  // shadowDodge
    r.palladium_regen = 0;  // palladiumRegen
    r.chaos_state = 0;  // chaosState
    r.on_hit_dodge = 0;  // onHitDodge
    r.on_hit_regen = 0;  // onHitRegen
    r.on_hit_petal = 0;  // onHitPetal
    r.ice_barrier = 0;  // iceBarrier
    r.on_hit_titanium_storm = 0;  // onHitTitaniumStorm
    r.max_minions = 1;  // maxMinions
    r.max_turrets = 1;  // maxTurrets
    r.ammo_box = 0;  // ammoBox
    r.ammo_potion = 0;  // ammoPotion
    r.penguin = 0;  // penguin
    r.spore_sac = 0;  // sporeSac
    r.shiny_stone = 0;  // shinyStone
    r.empress_brooch = 0;  // empressBrooch
    r.volatile_gelatin = 0;  // volatileGelatin
    r.has_magiluminescence = 0;  // hasMagiluminescence
    r.shadow_armor = 0;  // shadowArmor
    r.dont_starve_shader = 0;  // dontStarveShader
    r.noir_shader = 0;  // noirShader
    r.eyebrella_cloud = 0;  // eyebrellaCloud
    r.stardust_monolith_shader = 0;  // stardustMonolithShader
    r.nebula_monolith_shader = 0;  // nebulaMonolithShader
    r.vortex_monolith_shader = 0;  // vortexMonolithShader
    r.solar_monolith_shader = 0;  // solarMonolithShader
    r.moon_lord_monolith_shader = 0;  // moonLordMonolithShader
    r.blood_moon_monolith_shader = 0;  // bloodMoonMonolithShader
    r.shimmer_monolith_shader = 0;  // shimmerMonolithShader
    r.crt_monolith_shader = 0;  // CRTMonolithShader
    r.retro_monolith_shader = 0;  // retroMonolithShader
    r.acc_harpy_charm = 0;  // accHarpyCharm
    r.acc_seraph_necklace = 0;  // accSeraphNecklace
    r.acc_poison_barb = 0;  // accPoisonBarb
    r.acc_honeyed_barb = 0;  // accHoneyedBarb
    r.acc_sharp_barb = 0;  // accSharpBarb
    r.acc_snapping_stone = 0;  // accSnappingStone
    r.acc_pyroclast = 0;  // accPyroclast
    r.acc_armlet_of_ruin = 0;  // accArmletOfRuin
}

/// Pristine 18594-18730: after `ammoCyclingMode`, before `brainOfConfusionItem` (CALL 594, field 7).
fn seg_d(r: &mut PlayerRecord) {
    r.acc_timer_crit = 0;  // accTimerCrit
    r.acc_sentry_backpack = 0;  // accSentryBackpack
    r.acc_golem_sentry_backpack = 0;  // accGolemSentryBackpack
    r.music_box = -1;  // musicBox
    r.dd2_accessory = 0;  // dd2Accessory
    r.magic_lantern = 0;  // magicLantern
    r.rabid = 0;  // rabid
    r.sunflower = 0;  // sunflower
    r.well_fed = 0;  // wellFed
    r.inferno = 0;  // inferno
    r.has_dead_cells_down_dash = 0;  // hasDeadCellsDownDash
    r.mana_magnet = 0;  // manaMagnet
    r.life_magnet = 0;  // lifeMagnet
    r.treasure_magnet = 0;  // treasureMagnet
    r.chisel_speed = 0;  // chiselSpeed
    r.life_force = 0;  // lifeForce
    r.danger_sense = 0;  // dangerSense
    r.endurance = 0f32;  // endurance
    r.whip_range_multiplier = 1f32;  // whipRangeMultiplier
    r.whip_use_time_multiplier = 1f32;  // whipUseTimeMultiplier
    r.calmed = 0;  // calmed
    r.beetle_orbs = 0;  // beetleOrbs
    r.beetle_buff = 0;  // beetleBuff
    r.mini_minotaur = 0;  // miniMinotaur
    r.gold_ring = 0;  // goldRing
    r.solar_shields = 0;  // solarShields
    r.going_down_with_grapple = 0;  // GoingDownWithGrapple
    r.fishing_skill = 0;  // fishingSkill
    r.crate_potion = 0;  // cratePotion
    r.sonar_potion = 0;  // sonarPotion
    r.acc_tackle_box = 0;  // accTackleBox
    r.acc_fishing_bobber = 0;  // accFishingBobber
    r.acc_fishing_line = 0;  // accFishingLine
    r.acc_lava_fishing = 0;  // accLavaFishing
    r.acc_fish_finder = 0;  // accFishFinder
    r.acc_weather_radio = 0;  // accWeatherRadio
    r.acc_third_eye = 0;  // accThirdEye
    r.max_tag_effects = 1;  // maxTagEffects
    r.tag_effect_duration = 1f32;  // tagEffectDuration
    r.acc_snake_band = 0;  // accSnakeBand
    r.acc_silver_bracer = 0;  // accSilverBracer
    r.acc_mobius_strip = 0;  // accMobiusStrip
    r.acc_wicked_armlet = 0;  // accWickedArmlet
    r.acc_ammo_cycler_damage = 0;  // accAmmoCyclerDamage
    r.info_acc_mech_show_wires = 0;  // InfoAccMechShowWires
    r.acc_jar_of_souls = 0;  // accJarOfSouls
    r.acc_calendar = 0;  // accCalendar
    r.acc_stopwatch = 0;  // accStopwatch
    r.acc_ore_finder = 0;  // accOreFinder
    r.acc_critter_guide = 0;  // accCritterGuide
    r.acc_dream_catcher = 0;  // accDreamCatcher
    r.wall_speed = 1f32;  // wallSpeed
    r.tile_speed = 1f32;  // tileSpeed
    r.auto_paint = 0;  // autoPaint
    r.auto_actuator = 0;  // autoActuator
    r.pet_flag_king_slime_pet = 0;  // petFlagKingSlimePet
    r.pet_flag_eye_of_cthulhu_pet = 0;  // petFlagEyeOfCthulhuPet
    r.pet_flag_eater_of_worlds_pet = 0;  // petFlagEaterOfWorldsPet
    r.pet_flag_brain_of_cthulhu_pet = 0;  // petFlagBrainOfCthulhuPet
    r.pet_flag_skeletron_pet = 0;  // petFlagSkeletronPet
    r.pet_flag_queen_bee_pet = 0;  // petFlagQueenBeePet
    r.pet_flag_destroyer_pet = 0;  // petFlagDestroyerPet
    r.pet_flag_twins_pet = 0;  // petFlagTwinsPet
    r.pet_flag_skeletron_prime_pet = 0;  // petFlagSkeletronPrimePet
    r.pet_flag_plantera_pet = 0;  // petFlagPlanteraPet
    r.pet_flag_golem_pet = 0;  // petFlagGolemPet
    r.pet_flag_duke_fishron_pet = 0;  // petFlagDukeFishronPet
    r.pet_flag_lunatic_cultist_pet = 0;  // petFlagLunaticCultistPet
    r.pet_flag_moon_lord_pet = 0;  // petFlagMoonLordPet
    r.pet_flag_fairy_queen_pet = 0;  // petFlagFairyQueenPet
    r.pet_flag_pumpking_pet = 0;  // petFlagPumpkingPet
    r.pet_flag_everscream_pet = 0;  // petFlagEverscreamPet
    r.pet_flag_ice_queen_pet = 0;  // petFlagIceQueenPet
    r.pet_flag_martian_pet = 0;  // petFlagMartianPet
    r.pet_flag_dd2_ogre_pet = 0;  // petFlagDD2OgrePet
    r.pet_flag_dd2_betsy_pet = 0;  // petFlagDD2BetsyPet
    r.pet_flag_queen_slime_pet = 0;  // petFlagQueenSlimePet
    r.pet_flag_volt_bunny = 0;  // petFlagVoltBunny
    r.pet_flag_shadow_mimic = 0;  // petFlagShadowMimic
    r.pet_flag_baby_werewolf = 0;  // petFlagBabyWerewolf
    r.pet_flag_dynamite_kitten = 0;  // petFlagDynamiteKitten
    r.pet_flag_plantero = 0;  // petFlagPlantero
    r.pet_flag_baby_red_panda = 0;  // petFlagBabyRedPanda
    r.pet_flag_lil_harpy = 0;  // petFlagLilHarpy
    r.pet_flag_fennec_fox = 0;  // petFlagFennecFox
    r.pet_flag_glittery_butterfly = 0;  // petFlagGlitteryButterfly
    r.pet_flag_baby_imp = 0;  // petFlagBabyImp
    r.pet_flag_baby_shark = 0;  // petFlagBabyShark
    r.pet_flag_upbeat_star = 0;  // petFlagUpbeatStar
    r.pet_flag_dd2_gato = 0;  // petFlagDD2Gato
    r.pet_flag_dd2_dragon = 0;  // petFlagDD2Dragon
    r.pet_flag_dd2_ghost = 0;  // petFlagDD2Ghost
    r.pet_flag_bernie_pet = 0;  // petFlagBerniePet
    r.pet_flag_glommer_pet = 0;  // petFlagGlommerPet
    r.pet_flag_deerclops_pet = 0;  // petFlagDeerclopsPet
    r.pet_flag_pig_pet = 0;  // petFlagPigPet
    r.pet_flag_chester_pet = 0;  // petFlagChesterPet
    r.pet_flag_junimo_pet = 0;  // petFlagJunimoPet
    r.pet_flag_blue_chicken_pet = 0;  // petFlagBlueChickenPet
    r.pet_flag_spiffo = 0;  // petFlagSpiffo
    r.pet_flag_caveling = 0;  // petFlagCaveling
    r.pet_flag_dirtiest_block = 0;  // petFlagDirtiestBlock
    r.pet_flag_boulder_pet = 0;  // petFlagBoulderPet
    r.pet_flag_rainbow_boulder_pet = 0;  // petFlagRainbowBoulderPet
    r.pet_flag_dead_cells_swarm_biter = 0;  // petFlagDeadCellsSwarmBiter
    r.pet_flag_pufferfish = 0;  // petFlagPufferfish
    r.pet_flag_axe_fairy_pet = 0;  // petFlagAxeFairyPet
    r.pet_flag_chillet = 0;  // petFlagChillet
    r.pet_flag_chillet_ignis = 0;  // petFlagChilletIgnis
    r.companion_cube = 0;  // companionCube
    r.pet_flag_sugar_glider = 0;  // petFlagSugarGlider
    r.baby_face_monster = 0;  // babyFaceMonster
    r.mana_sick = 0;  // manaSick
    r.mana_heat = 1f32;  // manaHeat
    r.puppy = 0;  // puppy
    r.grinch = 0;  // grinch
    r.black_cat = 0;  // blackCat
    r.spider = 0;  // spider
    r.squashling = 0;  // squashling
    r.magic_cuffs = 0;  // magicCuffs
    r.cold_dash = 0;  // coldDash
    r.desert_dash = 0;  // desertDash
    r.desert_boots = 0;  // desertBoots
    r.sail_dash = 0;  // sailDash
    r.cordage = 0;  // cordage
    r.magic_quiver = 0;  // magicQuiver
    r.shimmer_immune = 0;  // shimmerImmune
    r.has_molten_quiver = 0;  // hasMoltenQuiver
    r.catalyst_band = 0;  // catalystBand
    r.has_phoenix_quiver = 0;  // hasPhoenixQuiver
    r.magma_stone = 0;  // magmaStone
    r.has_raisable_shield = 0;  // hasRaisableShield
    r.lava_rose = 0;  // lavaRose
    r.eye_spring = 0;  // eyeSpring
    r.snowman = 0;  // snowman
    r.scope = 0;  // scope
    r.panic = 0;  // panic
}

/// Pristine 18732-18827: after `brainOfConfusionItem`, before the star cloak nulls (CALLs 594, fields 0..=4).
fn seg_e(r: &mut PlayerRecord) {
    r.dino = 0;  // dino
    r.crystal_leaf = 0;  // crystalLeaf
    r.pygmy = 0;  // pygmy
    r.raven = 0;  // raven
    r.slime = 0;  // slime
    r.hornet_minion = 0;  // hornetMinion
    r.imp_minion = 0;  // impMinion
    r.twins_minion = 0;  // twinsMinion
    r.spider_minion = 0;  // spiderMinion
    r.pirate_minion = 0;  // pirateMinion
    r.sharknado_minion = 0;  // sharknadoMinion
    r.stardust_minion = 0;  // stardustMinion
    r.bats_of_light = 0;  // batsOfLight
    r.baby_bird = 0;  // babyBird
    r.storm_tiger = 0;  // stormTiger
    r.flinx_minion = 0;  // flinxMinion
    r.abigail_minion = 0;  // abigailMinion
    r.dead_cells_mushroom_boi_minion = 0;  // deadCellsMushroomBoiMinion
    r.palworld_cattiva_minion = 0;  // palworldCattivaMinion
    r.palworld_foxsparks_minion = 0;  // palworldFoxsparksMinion
    r.palworld_trusty_cattiva_minion = 0;  // palworldTrustyCattivaMinion
    r.palworld_trusty_foxsparks_minion = 0;  // palworldTrustyFoxsparksMinion
    r.clay_pot_minion = 0;  // clayPotMinion
    r.forbidden_minion = 0;  // forbiddenMinion
    r.smolstar = 0;  // smolstar
    r.empress_blade = 0;  // empressBlade
    r.stardust_guardian = 0;  // stardustGuardian
    r.stardust_dragon = 0;  // stardustDragon
    r.ufo_minion = 0;  // UFOMinion
    r.deadly_sphere_minion = 0;  // DeadlySphereMinion
    r.chilled = 0;  // chilled
    r.tipsy = 0;  // tipsy
    r.dazed = 0;  // dazed
    r.frozen = 0;  // frozen
    r.stoned = 0;  // stoned
    r.webbed = 0;  // webbed
    r.ichor = 0;  // ichor
    r.mana_regen_bonus = 0;  // manaRegenBonus
    r.mana_regen_delay_bonus = 0f32;  // manaRegenDelayBonus
    r.carpet = 0;  // carpet
    r.ice_skate = 0;  // iceSkate
    r.dash_type = 0;  // dashType
    r.spiked_boots = 0;  // spikedBoots
    r.black_belt = 0;  // blackBelt
    r.mystic_sash_dodge = 0;  // mysticSashDodge
    r.lava_max = 0;  // lavaMax
    r.archery = 0;  // archery
    r.poisoned = 0;  // poisoned
    r.accelerate_poisons = 0;  // acceleratePoisons
    r.blue_lightning = 0;  // blueLightning
    r.red_lightning = 0;  // redLightning
    r.venom = 0;  // venom
    r.chlorophyte_spore = 0;  // chlorophyteSpore
    r.blind = 0;  // blind
    r.blackout = 0;  // blackout
    r.on_fire = 0;  // onFire
    r.dripping = 0;  // dripping
    r.hungry = 0;  // hungry
    r.hearty_meal = 0;  // heartyMeal
    r.starving = 0;  // starving
    r.dripping_slime = 0;  // drippingSlime
    r.dripping_sparkle_slime = 0;  // drippingSparkleSlime
    r.burned = 0;  // burned
    r.suffocating = 0;  // suffocating
    r.on_fire2 = 0;  // onFire2
    r.on_fire3 = 0;  // onFire3
    r.on_frost_burn = 0;  // onFrostBurn
    r.on_frost_burn2 = 0;  // onFrostBurn2
    r.frost_burn = 0;  // frostBurn
    r.no_items = 0;  // noItems
    r.cursed = 0;  // cursed
    r.block_range = 0;  // blockRange
    r.pick_speed = 1f32;  // pickSpeed
    r.were_wolf = 0;  // wereWolf
    r.ruler_grid = 0;  // rulerGrid
    r.ruler_line = 1;  // rulerLine
    r.bleed = 0;  // bleed
    r.confused = 0;  // confused
    r.withered_armor = 0;  // witheredArmor
    r.withered_weapon = 0;  // witheredWeapon
    r.parry_damage_buff = 0;  // parryDamageBuff
    r.slow_ogre_spit = 0;  // slowOgreSpit
    r.wings = 0;  // wings
    r.wings_logic = 0;  // wingsLogic
    r.has_wings = 0;  // hasWings
    r.wing_time_max = 0;  // wingTimeMax
    r.broken_armor = 0;  // brokenArmor
    r.silence = 0;  // silence
    r.slow = 0;  // slow
    r.gross = 0;  // gross
    r.tongued = 0;  // tongued
    r.kb_glove = 0;  // kbGlove
    r.auto_reuse_glove = 0;  // autoReuseGlove
    r.melee_scale_glove = 0;  // meleeScaleGlove
    r.remote_vision_for_drone = 0;  // remoteVisionForDrone
    r.kb_buff = 0;  // kbBuff
}

/// Pristine 18833-18874: after the star cloak nulls, before `boneGloveItem` (CALL 594, field 6).
fn seg_f(r: &mut PlayerRecord) {
    r.long_invince = 0;  // longInvince
    r.p_stone = 0;  // pStone
    r.mana_flower = 0;  // manaFlower
    r.crimson_regen = 0;  // crimsonRegen
    r.ghost_heal = 0;  // ghostHeal
    r.ghost_hurt = 0;  // ghostHurt
    r.turtle_armor = 0;  // turtleArmor
    r.turtle_thorns = 0;  // turtleThorns
    r.cactus_thorns = 0;  // cactusThorns
    r.spider_armor = 0;  // spiderArmor
    r.angler_set_spawn_reduction = 0;  // anglerSetSpawnReduction
    r.vampire_burning_in_sunlight = 0;  // vampireBurningInSunlight
    r.love_struck = 0;  // loveStruck
    r.stinky = 0;  // stinky
    r.dryad_ward = 0;  // dryadWard
    r.resist_cold = 0;  // resistCold
    r.electrified = 0;  // electrified
    r.moon_leech = 0;  // moonLeech
    r.headcovered = 0;  // headcovered
    r.vortex_debuff = 0;  // vortexDebuff
    r.wind_pushed = 0;  // windPushed
    r.ballista_panic = 0;  // ballistaPanic
    r.vampire_frog = 0;  // vampireFrog
    r.can_see_invisible_blocks = 0;  // CanSeeInvisibleBlocks
    r.set_vortex = 0;  // setVortex
    r.set_nebula = 0;  // setNebula
    r.set_stardust = 0;  // setStardust
    r.set_chlorophyte = 0;  // setChlorophyte
    r.set_forbidden = 0;  // setForbidden
    r.set_huntress_t3 = 0;  // setHuntressT3
    r.set_squire_t3 = 0;  // setSquireT3
    r.set_monk_t3 = 0;  // setMonkT3
    r.set_apprentice_t3 = 0;  // setApprenticeT3
    r.set_huntress_t2 = 0;  // setHuntressT2
    r.set_squire_t2 = 0;  // setSquireT2
    r.set_monk_t2 = 0;  // setMonkT2
    r.set_apprentice_t2 = 0;  // setApprenticeT2
    r.set_forbidden_cooldown_locked = 0;  // setForbiddenCooldownLocked
    r.nebula_level_damage = 0;  // nebulaLevelDamage
    r.nebula_level_life = 0;  // nebulaLevelLife
    r.nebula_level_mana = 0;  // nebulaLevelMana
    r.ignore_water = 0;  // ignoreWater
    r.lava_vision = 0;  // lavaVision
    r.melee_enchant = 0;  // meleeEnchant
    r.discount_equipped = 0;  // discountEquipped
    r.has_lucky_coin = 0;  // hasLuckyCoin
}

/// Pristine 18876-18896: after `boneGloveItem`, before `portableStoolInfo.Reset()` (CALL 637).
fn seg_g(r: &mut PlayerRecord) {
    r.has_luck_lucky_coin = 0;  // hasLuck_LuckyCoin
    r.has_luck_lucky_horseshoe = 0;  // hasLuck_LuckyHorseshoe
    r.has_luck_lucky_clover = 0;  // hasLuck_LuckyClover
    r.has_luck_raven_feather = 0;  // hasLuck_RavenFeather
    r.has_luck_wilted_clover = 0;  // hasLuck_WiltedClover
    r.has_jump_option_cloud = 0;  // hasJumpOption_Cloud
    r.has_jump_option_sail = 0;  // hasJumpOption_Sail
    r.has_jump_option_sandstorm = 0;  // hasJumpOption_Sandstorm
    r.has_jump_option_blizzard = 0;  // hasJumpOption_Blizzard
    r.has_jump_option_fart = 0;  // hasJumpOption_Fart
    r.has_jump_option_unicorn = 0;  // hasJumpOption_Unicorn
    r.has_jump_option_santank = 0;  // hasJumpOption_Santank
    r.has_jump_option_wall_of_flesh_goat = 0;  // hasJumpOption_WallOfFleshGoat
    r.has_jump_option_basilisk = 0;  // hasJumpOption_Basilisk
    r.defended_by_paladin = 0;  // defendedByPaladin
    r.has_paladin_shield = 0;  // hasPaladinShield
    r.has_lucy_the_axe = 0;  // hasLucyTheAxe
    r.prevent_all_item_pickups = 0;  // preventAllItemPickups
    r.dont_hurt_critters = 0;  // dontHurtCritters
    r.dont_hurt_nature = 0;  // dontHurtNature
    r.old_style_parkour = 0;  // oldStyleParkour
}

/// Phase 11 (pristine 18898-18942, after the stool reset): `ResizeHitbox()`, the timers, the no-aggro clear,
/// `ResetProjectileCaches()`, and the local-player block. Journey asks CALL 635 first.
fn reset_local_block(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    resize_hitbox(&mut state.record, &state.facts);
    seg_h(&mut state.record);
    let r = &mut state.record;
    if r.phantasm_time > 0 {
        r.phantasm_time -= 1;
    }
    if r.brain_of_confusion_dodge_animation_counter > 0 {
        r.brain_of_confusion_dodge_animation_counter -= 1;
    }
    if r.wire_operations_cooldown > 0 {
        r.wire_operations_cooldown -= 1;
    }
    if r.release_use_item != 0 {
        r.actuation_rod_lock = 0;
    }
    // for (i < npcTypeNoAggro.Length) npcTypeNoAggro[i] = false: every bit of the set.
    r.npc_type_no_aggro = [0u32; 22];
    // ResetProjectileCaches() (pristine 12305), the same writes as unit 28's entry.
    r.highest_storm_tiger_gem_original_damage = 0;
    r.highest_abigail_counter_original_damage = 0;
    let mut counts = r.owned_projectile_counts;
    counts.iter_mut().for_each(|c| *c = 0);
    r.owned_projectile_counts = counts;
    // if (whoAmI == Main.myPlayer && !isDisplayDollOrInanimate) { luck, tile range; Journey asks CALL 635 }
    if r.who_am_i == state.input.my_player && r.is_display_doll_or_inanimate == 0 {
        r.equipment_based_luck_bonus = 0.0f32;
        r.luck_potion = 0;
        state.statics.tile_range_x = DEFAULT_TILE_RANGE_X;
        state.statics.tile_range_y = DEFAULT_TILE_RANGE_Y;
        if state.input.has(PLAYER_WORLD_JOURNEY) {
            return yield_at(state, 12, call(PLAYER_CALL_FAR_PLACEMENT_ENABLED));
        }
    }
    far_placement_done(state, false)
}

/// The end of the local block (pristine 18936-18939 when `enabled`), then `MinecartSettings = Minecart.Customization.Default`
/// (CALL 638).
fn far_placement_done(state: &mut PlayerState, enabled: bool) -> Result<PlayerCommand, i32> {
    if enabled {
        state.statics.tile_range_x = state.statics.tile_range_x.wrapping_mul(2).wrapping_add(8);
        state.statics.tile_range_y = state.statics.tile_range_y.wrapping_mul(2).wrapping_add(8);
    }
    yield_at(state, 13, call(PLAYER_CALL_MINECART_SETTINGS_DEFAULT))
}

/// Pristine 18898-18903 minus `ResizeHitbox()` (native, before this): `autoJump` .. `creativeGodMode`.
fn seg_h(r: &mut PlayerRecord) {
    r.auto_jump = 0;  // autoJump
    r.just_jumped = 0;  // justJumped
    r.jump_speed_boost = 0f32;  // jumpSpeedBoost
    r.extra_fall = 0;  // extraFall
    r.creative_god_mode = 0;  // creativeGodMode
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives the entry from a fresh start: the first call, then one resume per host answer.
    fn drive(record: PlayerRecord, input: PlayerWorldInput, statics: PlayerStatics, hosts: &[PlayerHostResult]) -> (Vec<Result<PlayerCommand, i32>>, Box<PlayerState>) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let mut state = Box::new(PlayerState { record, input, statics, version: PLAYER_STATE_VERSION, args: PlayerCommand { kind: PLAYER_ENTRY_RESET_EFFECTS as u16, ..PlayerCommand::default() }, ..PlayerState::default() });
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = UnifiedRandom::new(3);
        let mut out = vec![advance(&mut state, None, &ctx, &mut rng)];
        for h in hosts {
            out.push(advance(&mut state, Some(h), &ctx, &mut rng));
        }
        (out, state)
    }

    /// (kind, ints[0], ints[1]) of each command; DONE is (DONE, 0, 0).
    fn shape(out: &[Result<PlayerCommand, i32>]) -> Vec<(i32, i32, i32)> {
        out.iter().map(|x| { let c = x.unwrap(); ({ c.kind } as i32, { c.ints }[0], { c.ints }[1]) }).collect()
    }

    fn expect(calls: &[(i32, i32)]) -> Vec<(i32, i32, i32)> {
        let mut v: Vec<(i32, i32, i32)> = calls.iter().map(|&(id, a)| (PLAYER_CMD_CALL as i32, id, a)).collect();
        v.push((PLAYER_CMD_DONE as i32, 0, 0));
        v
    }

    fn hosts(n: usize) -> Vec<PlayerHostResult> {
        vec![PlayerHostResult::default(); n]
    }

    /// Pristine order on an ordinary local player (not Journey, not a doll): the nulls, the ammo mode, the stool reset,
    /// the minecart settings and the mount buff check.
    const PLAIN: [(i32, i32); 12] = [
        (PLAYER_CALL_SET_ITEM_REFERENCE, 5), (PLAYER_CALL_SET_AMMO_CYCLING_MODE, 0), (PLAYER_CALL_SET_ITEM_REFERENCE, 7),
        (PLAYER_CALL_SET_ITEM_REFERENCE, 0), (PLAYER_CALL_SET_ITEM_REFERENCE, 1), (PLAYER_CALL_SET_ITEM_REFERENCE, 2),
        (PLAYER_CALL_SET_ITEM_REFERENCE, 3), (PLAYER_CALL_SET_ITEM_REFERENCE, 4), (PLAYER_CALL_SET_ITEM_REFERENCE, 6),
        (PLAYER_CALL_PORTABLE_STOOL_RESET, 0), (PLAYER_CALL_MINECART_SETTINGS_DEFAULT, 0), (PLAYER_CALL_MOUNT_CHECK_BUFF, 0),
    ];

    #[test]
    fn reset_effects_plain_player_runs_every_call_in_order() {
        let r = PlayerRecord { stat_defense: 9, acc_watch: 2, rapid_attack_bonus: 0.002, forced_gravity: 3, phantasm_time: 4, release_use_item: 1, actuation_rod_lock: 1, is_allowed_to_hold_items: 0, ..PlayerRecord::default() };
        let (out, state) = drive(r, PlayerWorldInput::default(), PlayerStatics::default(), &hosts(12));
        assert_eq!(shape(&out), expect(&PLAIN));
        // Record writes: the defense and watch are zeroed, the rapid attack clamps at 0, gravity and the timers count down.
        let s = &state.record;
        assert_eq!((s.stat_defense, s.acc_watch, s.rapid_attack_bonus, s.forced_gravity, s.phantasm_time), (0, 0, 0.0, 2, 3));
        assert_eq!((s.actuation_rod_lock, s.is_allowed_to_hold_items, s.extra_accessory_slots), (0, 1, 0));
        assert_eq!((state.statics.tile_range_x, state.statics.tile_range_y), (5, 3));
        // The item-reference CALL carries -1 (null) as its second argument.
        assert_eq!({ out[0].unwrap().ints }[2], -1);
    }

    #[test]
    fn shimmer_sound_then_decay_and_clamp() {
        // Transparency exactly 0.8, not shimmering: the sound (CALL 636: 19, x, y, 3 from the position), then the decay.
        let r = PlayerRecord { shimmer_transparency: 0.8, position_x: 10.7, position_y: 20.2, ..PlayerRecord::default() };
        let (out, state) = drive(r, PlayerWorldInput::default(), PlayerStatics::default(), &hosts(12));
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1], { c0.ints }[2], { c0.ints }[3], { c0.ints }[4]), (PLAYER_CMD_CALL, PLAYER_CALL_PLAY_SOUND_TILE, 19, 10, 20, 3));
        assert_eq!({ state.record.shimmer_transparency }, 0.8f32 - 0.015f32);
        assert_eq!(shape(&out)[1], (PLAYER_CMD_CALL as i32, PLAYER_CALL_SET_ITEM_REFERENCE, 5));

        // Shimmering rises past 0.8 and clamps; no sound, the flag is cleared, the rest is the same.
        let r = PlayerRecord { shimmering: 1, shimmer_transparency: 0.79, ..PlayerRecord::default() };
        let (out, state) = drive(r, PlayerWorldInput::default(), PlayerStatics::default(), &hosts(12));
        assert_eq!(shape(&out), expect(&PLAIN));
        assert_eq!((state.record.shimmer_transparency, state.record.shimmering), (0.8f32, 0));
    }

    #[test]
    fn extra_accessory_slots_follow_expert_or_menu() {
        let r = PlayerRecord { extra_accessory: 1, ..PlayerRecord::default() };
        let expert = PlayerWorldInput { world_flags: PLAYER_WORLD_EXPERT, ..PlayerWorldInput::default() };
        let (_, state) = drive(r, expert, PlayerStatics::default(), &hosts(12));
        assert_eq!({ state.record.extra_accessory_slots }, 1);
        let (_, state) = drive(r, PlayerWorldInput::default(), PlayerStatics::default(), &hosts(12));
        assert_eq!({ state.record.extra_accessory_slots }, 0);
    }

    #[test]
    fn journey_range_check_doubles_the_local_range() {
        let journey = PlayerWorldInput { world_flags: PLAYER_WORLD_JOURNEY, my_player: 0, ..PlayerWorldInput::default() };
        // The check answers true: (5, 3) -> (18, 14). CALL 635 is the 11th CALL (index 10), between the stool reset and the minecart settings.
        let mut yes = hosts(13);
        yes[10].bool_value = 1;
        let (out, state) = drive(PlayerRecord::default(), journey, PlayerStatics::default(), &yes);
        let mut want = PLAIN.to_vec();
        want.insert(10, (PLAYER_CALL_FAR_PLACEMENT_ENABLED, 0));
        assert_eq!(shape(&out), expect(&want));
        assert_eq!((state.statics.tile_range_x, state.statics.tile_range_y), (18, 14));
        // The answer false: the range stays (5, 3).
        let no = [PlayerHostResult::default(); 13];
        let (_, state) = drive(PlayerRecord::default(), journey, PlayerStatics::default(), &no);
        assert_eq!((state.statics.tile_range_x, state.statics.tile_range_y), (5, 3));
    }

    #[test]
    fn doll_or_other_player_skips_the_local_block_and_the_mount_check() {
        // A display doll: no range check, no local block, no mount buff check (CALL 639).
        let doll = PlayerRecord { is_display_doll_or_inanimate: 1, ..PlayerRecord::default() };
        let journey = PlayerWorldInput { world_flags: PLAYER_WORLD_JOURNEY, my_player: 0, ..PlayerWorldInput::default() };
        let (out, _) = drive(doll, journey, PlayerStatics::default(), &hosts(11));
        assert_eq!(shape(&out), expect(&PLAIN[..11]));
        // Another player's (whoAmI 2 against my_player 0): the block is skipped, the mount check still runs.
        let other = PlayerRecord { who_am_i: 2, ..PlayerRecord::default() };
        let (out, _) = drive(other, PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() }, PlayerStatics::default(), &hosts(12));
        assert_eq!(shape(&out), expect(&PLAIN));
    }

    #[test]
    fn no_aggro_set_and_projectile_caches_are_cleared() {
        let r = PlayerRecord { npc_type_no_aggro: [u32::MAX; 22], highest_abigail_counter_original_damage: 7, ..PlayerRecord::default() };
        let (_, state) = drive(r, PlayerWorldInput::default(), PlayerStatics::default(), &hosts(12));
        assert_eq!((state.record.npc_type_no_aggro, state.record.highest_abigail_counter_original_damage), ([0u32; 22], 0));
    }

    #[test]
    fn unexpected_resume_is_bad_state() {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let input = PlayerWorldInput::default();
        let mut state = Box::new(PlayerState { version: PLAYER_STATE_VERSION, args: PlayerCommand { kind: PLAYER_ENTRY_RESET_EFFECTS as u16, ..PlayerCommand::default() }, phase: 5, ..PlayerState::default() });
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = UnifiedRandom::new(3);
        assert_eq!(advance(&mut state, None, &ctx, &mut rng), Err(PLAYER_ERR_BAD_STATE));
    }
}
