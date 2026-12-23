//! The per-tick snapshot (step 1c): read-only state for presentation and netcode, built once per tick and published
//! through a [`TripleBuffer`], so a reader always gets a whole tick (PLATFORM_ARCHITECTURE §3).

use crate::item_record::ItemRecord;
use super::effect::{decode_effect, encode_effect, Effect, EFFECT_ROW_BYTES};

/// What an [`EntitySnap`] row is.
pub const SNAP_PLAYER: u8 = 0;
pub const SNAP_NPC: u8 = 1;
pub const SNAP_PROJECTILE: u8 = 2;
pub const SNAP_ITEM: u8 = 3;

/// One active entity's draw and sync inputs after the tick, with its position before the tick (for interpolation).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntitySnap {
    /// `SNAP_*`.
    pub kind: u8,
    /// The slot (`whoAmI`).
    pub index: i32,
    /// `type` (`netID` for an NPC, the item type for an item, 0 for a player).
    pub type_: i32,
    pub prev_x: f32,
    pub prev_y: f32,
    pub x: f32,
    pub y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub width: i32,
    pub height: i32,
    pub direction: i8,
    pub sprite_direction: i8,
    pub rotation: f32,
    /// The animation frame index the drawing reads (snapshot version 2): an NPC's `frame.Y / num` (the index, not
    /// pixels: `num` is 1 on a server), a projectile's `frame`; for a player the `bodyFrame.Y` pixels still, and 0 for
    /// an item.
    pub frame: i32,
    /// `ai[0..4]` (NPC; a projectile's `ai[0..3]` with 0 last), where drawing reads them.
    pub ai: [f32; 4],
    pub alpha: i32,
    pub scale: f32,
    /// `life` (NPC, player), `stack` (item), `timeLeft` (projectile).
    pub life: i32,
    /// Version 2. An NPC's `frame` rectangle: `X` (the column), `Width` and `Height`; 0 for other kinds.
    pub frame_x: i32,
    pub frame_width: i32,
    pub frame_height: i32,
    /// `frameCounter` (NPC: a double; projectile: an int), the state the frame selection advances.
    pub frame_counter: f64,
    /// `localAI[0..4]` (NPC; a projectile's `localAI[0..3]` with 0 last).
    pub local_ai: [f32; 4],
    /// `gfxOffY` (NPC, projectile): the drawn offset above the hitbox.
    pub gfx_offset_y: f32,
    /// `hide` (NPC, projectile): not drawn when nonzero.
    pub hide: u8,
    /// `color` (NPC, item): the tint as RGBA; 0 for other kinds.
    pub color: [u8; 4],
    /// Version 3. `aiAction` (NPC: the AI's state, e.g. 1 for the slime jump; the walk frames read it); 0 for other kinds.
    pub ai_action: i32,
    /// Version 6. `aiStyle` (NPC: the instance's value; type 369 writes it at runtime, NPC.cs 54024, and `CanTalk` reads
    /// it); 0 for other kinds.
    pub ai_style: i32,
    /// Version 7. Status bits (`SNAP_STATUS_*`): a player's zones and fire and poison flags; an NPC's fire, poison and
    /// boss flags. 0 for items and projectiles.
    pub status: u32,
    /// Version 7. A player's held item type (`inventory[selectedItem].type`); 0 for other kinds.
    pub held_type: i32,
    /// Version 7. A player's `statLifeMax2`; since version 9 also an NPC's `lifeMax`; 0 for other kinds.
    pub life_max: i32,
    /// Version 8. An NPC's emote counters just before its `FindFrame` call of this tick: `localAI[2]`, `localAI[3]` of
    /// the NPC, then of its neighbour `Main.npc[ai[2]]` (the values the `ai[0]` 16 branch reads on entry, before its own
    /// increments). Set for the NPCs whose `FindFrame` ran this tick; 0 otherwise and for other kinds.
    pub emote_pre: [f32; 4],
    /// Version 9. An NPC's `localAI[0..3]` on entry to its `FindFrame` call of this tick (the values vanilla's `FindFrame`
    /// reads before its own writes: 121/660's start frame, 144's idle counter, 221's flag from the AI, 516's random start).
    /// Set when [`SNAP_STATUS_FRAME_PRE`] is; 0 otherwise and for other kinds.
    pub local_ai_pre: [f32; 4],
    /// Version 9. An NPC's `townNpcVariationIndex` (1: the shimmered town NPC) and `altTexture`; 0 for other kinds.
    pub town_variant: i32,
    pub alt_texture: i32,
    /// Version 10. A projectile's `owner` (the player slot; 255 for the world); 0 for other kinds. The owner's draw
    /// state is the player side table's row of that slot ([`PlayerSnap`], [`player_of`]).
    pub owner: i16,
    /// Version 10. A projectile's `glowMask` (the instance's value; -1 none); 0 for other kinds.
    pub glow_mask: i16,
    /// Version 10. A projectile's `IndexForVisuals` (`key.Index`: the slot it was spawned in on its spawner's side);
    /// 0 for other kinds.
    pub visual_index: i16,
    /// Version 10. A projectile's `extraUpdates` (the whips' `MaxUpdates`); 0 for other kinds.
    pub extra_updates: u8,
    /// Version 10. A projectile's `damage`; 0 for other kinds.
    pub damage: i32,
    /// Version 38 (plan 69 L4 part 2, approved by the user 2026-12-11). An NPC's `dontTakeDamageFromHostiles` (1 when set;
    /// 548's flare is squashed while it is set, the sticky flag of NPC.cs 6291); 0 for other kinds.
    pub dont_take_damage_from_hostiles: u8,
    /// Version 40 (plan 70 8c1 part 4, approved by the user 2026-12-11). An NPC's `ShowLife` (1 when set); 0 for other kinds.
    pub show_life: u8,
    /// Version 40. An NPC's `nameOver` (the gamepad name plate's alpha).
    pub name_over: f32,
    /// Version 40. An NPC's `netOffset`: added to `position` for layer 14's draw and taken back after it.
    pub net_offset: [f32; 2],
    /// Version 40. An NPC's `realLife` (the worm's head index, -1 for none).
    pub real_life: i32,
    /// Version 40. An NPC's `shimmerTransparency`; layer 14 skips an NPC whose value is not 0.
    pub shimmer_transparency: f32,
    /// Version 40. An NPC's `homeless` (`NPC.CanShowHomelessText` reads it for the notification icon).
    pub homeless: u8,
    /// Version 40. `nextDialogue != null && nextDialogue.ShowIndicator` (1 when set).
    pub show_indicator: u8,
    /// Version 40. An NPC's `GivenName` as UTF-16 units: `given_name_len` of them (0 for none; the rest are 0).
    /// `GivenOrTypeName` is this name, else the type name, which the client looks up itself.
    pub given_name_len: u8,
    pub given_name: [u16; 32],
    /// Version 43 (plan 70 8c2c, decision 26, approved by the user 2026-12-12). An NPC's `rarity` (the critter guide's
    /// pick); 0 for other kinds.
    pub rarity: i32,
    /// Version 43. An NPC's `damage` (the third eye's count; the field `damage` is a projectile's); 0 for other kinds.
    pub npc_damage: i32,
    /// Version 43. An NPC's flags: [`SNAP_NPC_FLAG_FRIENDLY`] and [`SNAP_NPC_FLAG_DONT_COUNT_ME`]; 0 for other kinds.
    pub npc_flags: u8,
}

/// [`EntitySnap::npc_flags`] (version 43): an NPC's `friendly`.
pub const SNAP_NPC_FLAG_FRIENDLY: u8 = 1 << 0;
/// [`EntitySnap::npc_flags`] (version 43): an NPC's `dontCountMe`.
pub const SNAP_NPC_FLAG_DONT_COUNT_ME: u8 = 1 << 1;

/// `EntitySnap::status` bits (version 7). A player: the zone flags of `Player.Zone*`, `onFire`, `onFire2`, `poisoned`.
/// An NPC: `onFire`, `onFire2`, `poisoned`, `boss` and (bit 11) `wet`. Bit 10 is a player's `dead`.
pub const SNAP_STATUS_ZONE_SNOW: u32 = 1 << 0;
pub const SNAP_STATUS_ZONE_HALLOW: u32 = 1 << 1;
pub const SNAP_STATUS_ZONE_CORRUPT: u32 = 1 << 2;
pub const SNAP_STATUS_ZONE_CRIMSON: u32 = 1 << 3;
pub const SNAP_STATUS_ZONE_JUNGLE: u32 = 1 << 4;
pub const SNAP_STATUS_ZONE_DESERT: u32 = 1 << 5;
pub const SNAP_STATUS_ON_FIRE: u32 = 1 << 6;
pub const SNAP_STATUS_ON_FIRE2: u32 = 1 << 7;
pub const SNAP_STATUS_POISONED: u32 = 1 << 8;
pub const SNAP_STATUS_BOSS: u32 = 1 << 9;
/// A player's `dead` (`FindClosest` skips the dead).
pub const SNAP_STATUS_DEAD: u32 = 1 << 10;
/// An NPC's `wet` (the swimmers' `FindFrame` and draw offsets read it; plan 69, 7c part 5, the wet group).
pub const SNAP_STATUS_WET: u32 = 1 << 11;
/// An NPC's `noGravity` (657's `FindFrame` reads it at half life; plan 69, 7g5). A bit of the existing `status` field: no layout change.
pub const SNAP_STATUS_NO_GRAVITY: u32 = 1 << 13;
/// Version 9. An NPC whose `FindFrame` ran this tick: its [`EntitySnap::local_ai_pre`] holds the values on entry.
pub const SNAP_STATUS_FRAME_PRE: u32 = 1 << 12;
/// Version 10. A projectile's flags (bits 16-20; a projectile row's `ai_style` is the instance's `aiStyle` from this
/// version on): `bobber`, `ownerHitCheck`, `usesOwnerLight`, `isAPreviewDummy`, `isAPreviewDisplayDoll`.
pub const SNAP_STATUS_PROJ_BOBBER: u32 = 1 << 16;
pub const SNAP_STATUS_PROJ_OWNER_HIT_CHECK: u32 = 1 << 17;
pub const SNAP_STATUS_PROJ_USES_OWNER_LIGHT: u32 = 1 << 18;
pub const SNAP_STATUS_PROJ_PREVIEW_DUMMY: u32 = 1 << 19;
pub const SNAP_STATUS_PROJ_PREVIEW_DISPLAY_DOLL: u32 = 1 << 20;

/// [`PlayerSnap::flags`] bits (version 10).
pub const PLAYER_SNAP_SLEEPING: u32 = 1 << 0;
pub const PLAYER_SNAP_SITTING: u32 = 1 << 1;
/// The held item (`inventory[selectedItem]`) is `ranged`.
pub const PLAYER_SNAP_HELD_RANGED: u32 = 1 << 2;
/// The held item's `fishingPole != 0`.
pub const PLAYER_SNAP_HELD_FISHING_POLE: u32 = 1 << 3;
/// `ItemID.Sets.Yoyo[held type]`.
pub const PLAYER_SNAP_HELD_YOYO: u32 = 1 << 4;
/// `ItemID.Sets.IsAKite[held type]`.
pub const PLAYER_SNAP_HELD_KITE: u32 = 1 << 5;
pub const PLAYER_SNAP_SHROOMITE_STEALTH: u32 = 1 << 6;
pub const PLAYER_SNAP_SET_VORTEX: u32 = 1 << 7;
pub const PLAYER_SNAP_WET: u32 = 1 << 8;
pub const PLAYER_SNAP_SLOW_MAGIC_USE: u32 = 1 << 9;
pub const PLAYER_SNAP_DISPLAY_DOLL: u32 = 1 << 10;
/// `petting.isPetting` ([`PlayerSnap::petting_proj`] is `petting.proj`).
pub const PLAYER_SNAP_PETTING: u32 = 1 << 11;

/// The projectile types whose `ownedProjectileCounts` entry the projectile draw reads (pristine Main.cs 31556: 722, the
/// golf club's shot check; 34566: 970, the Abigail count), in [`PlayerSnap::owned_counts`] order.
/// Version 44 (plan 70 8d1 part 0, decision 27): 1098 and 1123 are the owned counts the item icon's draw reads
/// (`ItemSlot.cs` 2955, `DrawItemIcon`, item 5644's `AnyoneToSpectate` check is separate).
pub const PLAYER_SNAP_OWNED_TYPES: [i32; 4] = [722, 970, 1098, 1123];

/// One active player's state that the projectile draw reads through `Main.player[proj.owner]` (version 10, plan 69
/// 7d2): a side table, one row per active player in slot order, so the other kinds' rows stay small. The fields the
/// player's [`EntitySnap`] row already has (position, size, velocity, `direction`, `bodyFrame.Y` as `frame`, the held
/// type, `dead`) are not repeated. Derived values are packed where the draw only calls a pure accessor: `MountedCenter`
/// and `GetArmPosition()`; `RotatedRelativePoint` and `ApplyItemPositionOffsetFromMount` are ported from the raw fields
/// here (`full_rotation`, `mount_player_offset`, the sleeping and sitting offsets, `gfx_off_y`; the held item's styles).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerSnap {
    /// The slot (`whoAmI`).
    pub index: i32,
    /// `MountedCenter`.
    pub mounted_center: [f32; 2],
    pub gfx_off_y: f32,
    pub grav_dir: f32,
    pub full_rotation: f32,
    /// `mount.Type` when `mount.Active`, else -1.
    pub mount_type: i32,
    /// `mount.PlayerOffset` (`RotatedRelativePoint`).
    pub mount_player_offset: i32,
    /// `GetArmPosition()` after the tick (pure: `bodyFrame`, `MountedCenter`, the mount, `RotatedRelativePoint`).
    pub arm_position: [f32; 2],
    /// `sleeping.GetSleepingOffsetInfo` (zero unless [`PLAYER_SNAP_SLEEPING`]).
    pub sleep_offset: [f32; 2],
    /// `sitting.GetSittingOffsetInfo`: `posOffset` and `seatAdjustment` (zero unless [`PLAYER_SNAP_SITTING`]).
    pub sit_offset: [f32; 2],
    pub sit_seat: f32,
    pub item_animation: i32,
    pub item_animation_max: i32,
    /// The held item's `holdStyle`, `useStyle`, and `ContentSamples.ItemsByType[type].useAnimation` (the whips).
    pub held_hold_style: i32,
    pub held_use_style: i32,
    pub held_use_animation: i32,
    /// `bodyFrame.Width`, `bodyFrame.Height` (`bodyFrame.Y` is the row's `frame`).
    pub body_frame_width: i16,
    pub body_frame_height: i16,
    /// `shirtColor`, `underShirtColor` as RGBA.
    pub shirt_color: [u8; 4],
    pub under_shirt_color: [u8; 4],
    /// The armor slots `head`, `body`.
    pub head: i32,
    pub body: i32,
    pub string_color: i32,
    pub stealth: f32,
    pub ghost_fade: f32,
    pub melee_speed: f32,
    pub whip_range_multiplier: f32,
    pub max_minions: i32,
    /// `petting.proj` (read only with [`PLAYER_SNAP_PETTING`]).
    pub petting_proj: i32,
    /// `ownedProjectileCounts` of [`PLAYER_SNAP_OWNED_TYPES`].
    pub owned_counts: [i16; 4],
    /// `cPet` (the pet dye slot: the continuous trail's colour; the dye shaders are 7g).
    pub c_pet: i32,
    /// `PLAYER_SNAP_*`.
    pub flags: u32,
    /// The owner's name as an index + 1 into `trs_present::proj_trail_readers::DEV_NAMES` (the developer colours of
    /// `GetLastPrismHue` and `GetFairyQueenWeaponsColorFull`); 0 for any other name.
    pub name_id: u8,
    /// `miscCounter` (version 11, plan 69 7d5a follow-up: `miscCounterNormalized`, the Kaleidoscope's colours in
    /// `DrawWhip_RainbowWhip`).
    pub misc_counter: i32,
    // Version 13 (plan 69, 7e2): the inputs of the player draw info (`PlayerDrawInput`, `ColourInput`) that the rows above
    // and the entity row do not carry. Ids are item types (0 for an empty slot). Colours are RGBA bytes.
    /// `skinVariant`, `hair`, `hairDye`, `skinDyePacked`.
    pub skin_variant: i32,
    pub hair: i32,
    pub hair_dye: i32,
    pub skin_dye_packed: i32,
    /// `legs`, `handon`, `handoff`, `face`, `faceHead`, `front`, `coat`.
    pub legs: i32,
    pub handon: i32,
    pub handoff: i32,
    pub face: i32,
    pub face_head: i32,
    pub front: i32,
    pub coat: i32,
    /// `lastVisualizedSelectedItem`: type, useStyle, holdStyle, fishingPole.
    pub visual_type: i32,
    pub visual_use_style: i32,
    pub visual_hold_style: i32,
    pub visual_fishing_pole: i32,
    /// `HeldItem` (`inventory[selectedItem]`): type and fishingPole (its useStyle and holdStyle are the fields above).
    pub hold_type: i32,
    pub hold_fishing_pole: i32,
    /// `heldProj` (-1 when none).
    pub held_proj: i32,
    /// `sitting.sittingIndex`, `sleeping.sleepingIndex`.
    pub sitting_index: i32,
    pub sleeping_index: i32,
    /// `mount.HeightOffsetVisual` and `mount.MountXOffset` (the getters of `Player`).
    pub mount_height_offset: f32,
    pub mount_x_offset: f32,
    /// `sitting.offsetForSeat` and `sleeping.visualOffsetOfBedBase`.
    pub offset_for_seat: [f32; 2],
    pub visual_bed_offset: [f32; 2],
    /// `position`, `Center`, `itemLocation`.
    pub position: [f32; 2],
    pub center: [f32; 2],
    pub item_location: [f32; 2],
    /// `width`, `height`.
    pub width: i32,
    pub height: i32,
    /// `bodyFrame.X` (`bodyFrame.Y` is the row's `frame`, the width and height are above).
    pub body_frame_x: i16,
    /// `compositeFrontArm` and `compositeBackArm`: enabled (0 or 1), stretch, rotation.
    pub front_arm_enabled: u8,
    pub front_arm_stretch: i32,
    pub front_arm_rotation: f32,
    pub back_arm_enabled: u8,
    pub back_arm_stretch: i32,
    pub back_arm_rotation: f32,
    /// The `c*` visual ids in vanilla's order: cHead, cBody, cLegs, cHandOn, cHandOff, cBack, cFront, cShoe, cWaist,
    /// cShield, cNeck, cFace, cBalloon, cWings, cCarpet, cBackpack, cTail, cBeard, cCoat, cFaceHead, cFaceFlower,
    /// cFaceMask, cBalloonFront, cLeinShampoo, cFlameWaker, cPortableStool, cFloatingTube, cUnicornHorn, cAngelHalo.
    pub copied: [i32; 29],
    /// `armor[0..19]` (head, body, legs, accessories, vanity), `dye[0..9]`, `miscEquips[0..4]`, `miscDyes[0..4]`.
    pub armor: [i32; 20],
    pub dye: [i32; 10],
    pub misc_equips: [i32; 5],
    pub misc_dyes: [i32; 5],
    /// `GetHairColor(false)` (the dye's colour before the light; the lit value is the client's light step), `eyeColor`,
    /// `skinColor`, `pantsColor`, `shoeColor`.
    pub hair_color: [u8; 4],
    pub eye_color: [u8; 4],
    pub skin_color: [u8; 4],
    pub pants_color: [u8; 4],
    pub shoe_color: [u8; 4],
    /// `immuneAlpha` and `shimmerTransparency`.
    pub immune_alpha: i32,
    pub shimmer_transparency: f32,
    /// `PLAYER_SNAP_DRAW_*`.
    pub draw_flags: u32,
    // Version 14 (plan 69, 7e3): the body draw's inputs the rows above do not carry.
    /// `legFrame` (x, y, width, height).
    pub leg_frame: [i16; 4],
    /// `bodyPosition` and `legPosition` as vanilla holds them before BoringSetup's y rule (which sets y to 0, or 6 when
    /// gravity is reversed, unless the player is dead).
    pub body_position: [f32; 2],
    pub leg_position: [f32; 2],
    /// `bodyRotation` and `legRotation`.
    pub body_rotation: f32,
    pub leg_rotation: f32,
    /// `invis`, `hasFloatingTube`, `dead`, `drawingFootball` (0 or 1).
    pub invis: u8,
    pub has_floating_tube: u8,
    pub dead: u8,
    pub drawing_football: u8,
    /// `drawPlayer.shoe` and `drawPlayer.balloonFront` (the ids; `shoe` is the accessory slot's type, not `cShoe`).
    pub shoe: i32,
    pub balloon_front: i32,
    // Version 15 (plan 69, 7e4): the head draw's inputs the rows above do not carry.
    /// `headPosition` and `headRotation` (the head's physics; zero unless the head moves).
    pub head_position: [f32; 2],
    pub head_rotation: f32,
    /// `eyeHelper.EyeFrameToShow` (the blink frame, 0..2).
    pub eye_frame: i32,
    /// `yoraiz0rDarkness` (0 or 1).
    pub yoraiz0r_darkness: u8,
    // Version 16 (plan 69, 7e4-d0): the special heads' and the mount's inputs.
    /// `GetEffectiveArmor(0)` and `GetEffectiveArmor(10)`: the item type and stack (the hat stacks of `GetHatStacks`).
    pub eff_head_type: [i32; 2],
    pub eff_head_stack: [i32; 2],
    /// `babyBird` (0 or 1).
    pub baby_bird: u8,
    /// `rabbitOrderFrame.DisplayFrame`.
    pub rabbit_order_frame: i32,
    /// `mount.Frame` (0 with no mount).
    pub mount_frame: i32,
    /// `isDisplayDollOrInanimate` (0 or 1).
    pub display_doll: u8,
    // Version 17 (plan 69, 7e4-d4): the TV screen's and the flames' inputs (DrawPlayer_Head_GetTVScreen, 137's flames).
    /// `statLife` and `statLifeMax2`.
    pub stat_life: i32,
    pub stat_life_max: i32,
    /// `wet`, `ZoneCorrupt`, `ZoneCrimson`, `ZoneGraveyard` (0 or 1).
    pub wet: u8,
    pub zone_corrupt: u8,
    pub zone_crimson: u8,
    pub zone_graveyard: u8,
    /// `townNPCs`.
    pub town_npcs: i32,
    /// `NPC.AnyDanger()`, `LanternNight.LanternsUp`, `BirthdayParty.PartyIsUp` (0 or 1), computed by the host.
    pub any_danger: u8,
    pub lantern_up: u8,
    pub party_up: u8,
    /// `itemFlamePos[0..7]` as (x, y).
    pub item_flame_pos: [[f32; 2]; 7],
    // Version 18 (plan 69, 7e4-e): the face accessory layer's and Magiluminescence's inputs.
    /// `faceMask` and `faceFlower` (the face accessory slots; 0 with none).
    pub face_mask: i32,
    pub face_flower: i32,
    /// `neck` (the neck slot's item slot; -1 with none).
    pub neck: i32,
    /// `hasUnicornHorn` and `hasAngelHalo` (0 or 1).
    pub has_unicorn_horn: u8,
    pub has_angel_halo: u8,
    // Version 19 (plan 69, 7e4-e2): the advanced shadows (`availableAdvancedShadowsCount` and `GetAdvancedShadow(k).Position`
    // for k < count, zero beyond; the headband reads k up to 30), and the head dyes (`cHead`, `cFace`, `cFaceHead`,
    // `cFaceMask`, `cFaceFlower`, `cNeck`, `cUnicornHorn`, `cAngelHalo`: shader ids, carried for the later shader step).
    pub adv_shadow_count: i32,
    pub adv_shadow_pos: [[f32; 2]; 31],
    pub c_head: i32,
    pub c_face: i32,
    pub c_face_head: i32,
    pub c_face_mask: i32,
    pub c_face_flower: i32,
    pub c_neck: i32,
    pub c_unicorn_horn: i32,
    pub c_angel_halo: i32,
    /// Version 20 (7e5-s1): the wing and back-layer inputs: `wings` (the wing id), `wingFrame`, `balloon`, `backpack`,
    /// `tail` (sbyte ids in vanilla, widened here), `grappling[0]`, and `ShouldDrawWingsThatAreAlwaysAnimated()` (0 or 1).
    pub wings: i32,
    pub wing_frame: i32,
    pub balloon: i32,
    pub backpack: i32,
    pub tail: i32,
    pub grappling0: i32,
    pub wings_always_animated: u8,
    /// Version 21 (7e5-s3): `ownedProjectileCounts[902]` (the backpack 4818 check), `mount.Active`, `turtleArmor` (0 or 1).
    pub owned_902: i32,
    pub mount_active: u8,
    pub turtle_armor: u8,
    /// Version 22 (7e5-s3): `back` (the back accessory id; `backpack`, `tail` are version 20).
    pub back: i32,
    /// Version 23 (7e5-s5): `shield`, `shieldRaised`, `shieldParryTimeLeft`, `solarShields`, `solarShieldPos[0]`, `mount.Cart`.
    pub shield: i32,
    pub shield_raised: u8,
    pub shield_parry_time_left: i32,
    pub solar_shields: i32,
    pub solar_shield_pos0: [f32; 2],
    pub mount_cart: u8,
    /// Version 24 (7e5-s6): `waist` (the waist accessory id; `handon` and `handoff` are in the v1 layout).
    pub waist: i32,
    /// Version 25 (7e5-s6c, bladed glove 30): `frozen`, `pulley`, `itemRotation`, the held item's `noUseGraphic`, `noWet`,
    /// `Item.claw[type]`, `GetAdjustedItemScale(heldItem)`, `heldItem.alpha`, and `itemColor` (`Lighting.GetColor` at the centre).
    pub frozen: u8,
    pub pulley: u8,
    pub item_rotation: f32,
    pub held_no_use_graphic: u8,
    pub held_no_wet: u8,
    pub held_claw: u8,
    pub held_scale: f32,
    pub held_alpha: i32,
    pub item_color: [u8; 4],
    /// Version 26 (7e6-a, `DrawPlayer_27_HeldItem`): the visual item's (`lastVisualizedSelectedItem`) fields and the layer's
    /// player conditions. `held_draw_type` is the item type after the biome torch and campfire swap (`BiomeTorchHoldStyle`,
    /// `BiomeCampfireHoldStyle`); `held_glow_mask` is `glowMask`, `held_color` is `color`, `held_shoot` is `shoot`;
    /// `held_bits` is [`PLAYER_SNAP_HELD_BLOCKED`] .. [`PLAYER_SNAP_HELD_RANGED_VIS`]. Since version 26 the version 25 fields
    /// `held_no_use_graphic`, `held_no_wet`, `held_claw`, `held_scale` and `held_alpha` are the visual item's too (the draw reads
    /// `PlayerDrawSet.heldItem`), not `inventory[selectedItem]`'s.
    pub held_draw_type: i32,
    pub held_glow_mask: i32,
    pub held_color: [u8; 4],
    pub held_shoot: i32,
    pub held_bits: u32,
    /// Version 26 (7e6-a): `Main.essScale`, `Main.DiscoR/G/B` and `Main.gFade` (client globals, copied per row).
    pub held_ess_scale: f32,
    pub held_disco: [i32; 3],
    pub held_g_fade: u8,
    /// Version 27 (7e6-b): `carpetFrame`, `cPortableStool` (the stool dye), `portableStoolInfo.IsInUse`, `pulleyDir`, `pulleyFrame`,
    /// `webbed` and `shimmering` (the carpet, stool, pulley and frozen/webbed layers; `cCarpet` is in the copied ids).
    pub carpet_frame: i32,
    pub stool_dye: i32,
    pub stool_in_use: u8,
    pub pulley_dir: u8,
    pub pulley_frame: i32,
    pub webbed: u8,
    pub shimmering: u8,
    /// Version 28 (7e6-c2): the mount internals the mount draw reads: `_frameExtra`, `_idleTime`, `_idleTimeNext`, `_abilityCharge`,
    /// `MountFishronSpecialCounter`, the extra-frame data (`frame`, `frameCounter`), the drill's `diodeRotation`,
    /// `outerRingRotation` and its 8 beams' `curTileTarget` as x, y pairs (-1, -1 for none).
    pub mount_frame_extra: i32,
    pub mount_idle_time: i32,
    pub mount_idle_time_next: i32,
    pub mount_ability_charge: i32,
    pub mount_fishron_counter: f32,
    pub mount_extra_frame: i32,
    pub mount_extra_frame_counter: f32,
    pub mount_diode_rotation: f32,
    pub mount_outer_ring_rotation: f32,
    pub mount_drill_beams: [i32; 16],
    /// Version 29 (7e6-c3): `mount._shouldSuperCart` (the super cart's run, dash and acceleration), `WorldGen.InAPlaceWithWind` at
    /// the player's centre tile (the witch broom's trinket rotation, mount 23) and `petting.isPetting && petting.mount`.
    pub mount_super_cart: u8,
    pub mount_broom_wind: u8,
    pub mount_petting: u8,
    /// Version 30 (7e7-s1): the overlay inputs of the player draw layers (`electrified`, the ice barrier and its frame, the
    /// owned large gems bits, the forbidden set and its cooldown lock, `eyebrellaCloud`, the beetle orbs and their pos/vel).
    pub electrified: u8,
    pub ice_barrier: u8,
    pub ice_barrier_frame: u8,
    pub owned_large_gems: u8,
    pub set_forbidden: u8,
    pub set_forbidden_cooldown_locked: u8,
    pub eyebrella_cloud: u8,
    pub beetle_offense: u8,
    pub beetle_defense: u8,
    pub beetle_orbs: i32,
    pub beetle_frame: i32,
    /// Orb k's `beetlePos[k]` as (x, y) at 2k, 2k+1, and `beetleVel[k]` likewise.
    pub beetle_pos: [f32; 6],
    pub beetle_vel: [f32; 6],
    /// Version 31 (7e7-m): the draw layer of the held projectile (`Main.projectile[heldProj].drawLayer`, -1 when none).
    pub held_proj_draw_layer: i32,
    /// Version 33 (7e8-s3): `leinforsHair` (the shampoo layer 07 spawns its dust while this is set; 1 or 0).
    pub leinfors_hair: u8,
    /// Version 34 (7g3 g): `Player.cLight`, `cMinion`, `cGrapple`, `cMount`, `cMinecart` (the resolved dye ids; `cPet` is
    /// [`PlayerSnap::c_pet`]). The projectile draw (`Main.GetProjectileDesiredShader`) reads the owner's; the mount draw reads
    /// `cMount` and `cMinecart`.
    pub c_light: i32,
    pub c_minion: i32,
    pub c_grapple: i32,
    pub c_mount: i32,
    pub c_minecart: i32,
    /// Version 34 (7g3 g): `statMana` and `statManaMax2` (the mana dye 1978 reads them).
    pub stat_mana: i32,
    pub stat_mana_max2: i32,
    /// Version 34 (7g3 g): `velocity` (the speed dye 1986 reads it).
    pub velocity: [f32; 2],
    /// Version 34 (7g3 g): `hairDyeColor` as r, g, b, a (the shimmer and water dye 1983 reads it).
    pub hair_dye_color: [u8; 4],
    /// Version 34 (7g3 g): `ZoneShimmer` (1 or 0), and `Main.waterStyle` (the water dye 1983 reads them).
    pub zone_shimmer: u8,
    pub water_style: i32,
    /// Version 35 (7g3 g item 2): `Player.hairColor`, the raw hair colour before any hair dye, as r, g, b, a. Every legacy hair
    /// delegate takes it as its input (`LegacyHairShaderData.GetColor`); `hair_color` is the unlit dye output computed on the
    /// server, whose 2863 reads a light map the headless server does not have.
    pub hair_color_raw: [u8; 4],
    /// Version 37 (plan 69 7d7 item 445, approved by the user 2026-12-11): `player.inventory[player.selectedItem].scale`, the
    /// owner's selected item's scale, which the held-item sprite of 445 (`DrawProj_...`, Main.cs 34868) uses.
    pub held_item_scale: f32,
    /// Version 39 (plan 70 8c1 part 3, approved by the user 2026-12-11): `Player.MinionAttackTargetNPC`, the NPC index the
    /// player's minions attack (-1 for none). Layer 1_2 (Entity Markers) reads the local player's; other rows carry theirs too.
    pub minion_attack_target_npc: i32,
    /// Version 40 (plan 70 8c1 part 4, approved by the user 2026-12-11): `Player.team` (layer 20 takes the colour from the
    /// client's team table and draws only the same team's names).
    pub team: i32,
    /// Version 40. `Player.name` as UTF-16 units: `name_len` of them (at most `Player.nameLen`, 20); the rest are 0.
    pub name_len: u8,
    pub name: [u16; 20],
    /// Version 41 (plan 70 8c2a, approved by the user 2026-12-12): `Player.statLifeMax`, the base life max (not
    /// `statLifeMax2`, which is [`PlayerSnap::stat_life_max`]). The resource sets read it for the heart count and the
    /// fruit-heart split.
    pub stat_life_max_base: i32,
    /// Version 41. `Player.ghost` (1 when set): the resource sets return early for a ghost, and the breath draw reads it.
    pub ghost: u8,
    /// Version 41. `Player.buffType[k]` and `Player.buffTime[k]` for the `Player.maxBuffs` (44) slots, in slot order.
    pub buff_type: BuffSlots,
    pub buff_time: BuffSlots,
    /// Version 41. `Player.breath` and `Player.breathMax` (the air bubbles).
    pub breath: i32,
    pub breath_max: i32,
    /// Version 41. `Player.lavaTime` and `Player.lavaMax` (the lava bubbles).
    pub lava_time: i32,
    pub lava_max: i32,
    /// Version 41. `Entity.lavaWet` and `Entity.honeyWet` (1 when set).
    pub lava_wet: u8,
    pub honey_wet: u8,
    /// Version 41. `mount.BuffType` (`Mount._data.buff`, read through `Mount.CheckBuff`) when `mount.Active`, else -1. The
    /// buff removal calls `CheckBuff` only with the mount active, so this one value gives the same answers.
    pub mount_buff: i32,
    /// Version 42 (plan 70 8c2b part 2, approved by the user 2026-12-12, decisions 24 and 25). `Player.selectedItem` (the
    /// hotbar index, `selectedItemState.Selected`).
    pub selected_item: i32,
    /// Version 42. `Player.hbLocked` (1 when set).
    pub hb_locked: u8,
    /// Version 42. `Player.hideInfo`, one u8 per info toggle (pristine Player.cs 795 declares 13, the decision said 15).
    pub hide_info: [u8; 13],
    /// Version 42. `Player.builderAccStatus` (`BuilderAccToggleIDs.Count` = 12 entries; each is 0 to 3).
    pub builder_acc_status: [u8; 12],
    /// Version 42. The accessory flags `Main.DrawInfoAccs` (47791-48371) reads, as the equip update leaves them: `accWatch`
    /// (int), `accWatchTime` (double), `accDepthMeter` and `accCompass` (int), then the bools as u8.
    pub acc_watch: i32,
    pub acc_watch_time: f64,
    pub acc_depth_meter: i32,
    pub acc_compass: i32,
    pub acc_calendar: u8,
    pub acc_weather_radio: u8,
    pub acc_stopwatch: u8,
    pub acc_ore_finder: u8,
    pub acc_fish_finder: u8,
    pub acc_jar_of_souls: u8,
    pub acc_dream_catcher: u8,
    pub acc_critter_guide: u8,
    /// Version 42. `accCritterGuideNumber` and `accCritterGuideCounter` (bytes in pristine).
    pub acc_critter_guide_number: u8,
    pub acc_critter_guide_counter: u8,
    pub acc_third_eye: u8,
    /// Version 42. `accThirdEyeNumber` and `accThirdEyeCounter` (bytes in pristine).
    pub acc_third_eye_number: u8,
    pub acc_third_eye_counter: u8,
    /// Version 42. `Player.spectating` (-1 when not spectating).
    pub spectating: i32,
    /// Version 42. `Player.CanDeathSpectate` (Player.cs 4079: `dead && !ghost && deadTime >= DeadSpectatingLockoutTime` (60)),
    /// packed by the host as one u8; `deadTime` itself is not in the snapshot.
    pub can_death_spectate: u8,
    /// Version 42. `Player.sign` (-1 when no sign is open) and `Player.chest` (-1 when no chest is open).
    pub sign: i32,
    pub chest: i32,
    /// Version 43 (plan 70 8c2c, decision 26, approved by the user 2026-12-12). `Player.lastCreatureHit` (-1 when none).
    pub last_creature_hit: i32,
    /// Version 43. `BannerSystem.GetKillCount(lastCreatureHit)` when `lastCreatureHit > 0`, else 0 (the only kill count the
    /// tally line reads).
    pub last_creature_kill_count: i32,
    /// Version 43. `GetFishingConditions()`'s `BaitItemType` and `FinalFishingLevel` (the fish finder's line reads these two).
    pub fish_bait_type: i32,
    pub fish_final_level: i32,
    /// Version 43. `InfoAccMechShowWires`, `autoPaint`, `autoActuator` and `unlockedBiomeTorches` (1 when set).
    pub info_acc_mech_show_wires: u8,
    pub auto_paint: u8,
    pub auto_actuator: u8,
    pub unlocked_biome_torches: u8,
    /// Version 43. `Player.extraAccessory` (1 when set); read by `IsItemSlotUnlockedAndUsable` for slots 8 and 18.
    pub extra_accessory: u8,
    // Version 44 (plan 70 8d1 part 0, decision 27, approved by the user 2026-12-12): the hotbar, potion and loadout scalars and
    // the hide toggles that the slot draws read. `selected_hotbar`, `selected_overridden`, `potion_delay`, `potion_delay_time`,
    // `mana_potion_delay`, `current_loadout_index` are packed for every active player; `any_to_spectate` and `hotbar_count` only for
    // the item owner (see [`ItemRow`]).
    /// `selectedItemState.Hotbar`.
    pub selected_hotbar: i32,
    /// `selectedItemState.HasActiveOverride` (1 when set).
    pub selected_overridden: u8,
    /// `potionDelay`, `potionDelayTime`, `manaPotionDelay` (Player.cs 1633, 2869, 1635).
    pub potion_delay: i32,
    pub potion_delay_time: i32,
    pub mana_potion_delay: i32,
    /// `CurrentLoadoutIndex`.
    pub current_loadout_index: i32,
    /// `AnyoneToSpectate()` (owner only; 0 for the other players).
    pub any_to_spectate: u8,
    /// The hotbar slots' count text (ItemSlot.Draw context 13, the vanilla count rule run by the host on the owner's
    /// inventory), per hotbar slot 0-9; -1 when the slot has no count. Owner only; zeros for the other players.
    pub hotbar_count: [i32; 10],
    /// `hideVisibleAccessory[0..9]` (1 when set).
    pub hide_visible_accessory: [u8; 10],
    /// Version 45 (plan 70 8d1a3, decision 29, approved by the user 2026-12-12): `Player.channel` (1 when set), the hover gate's
    /// input (`LocalPlayer.channel`, Main.cs 44531). Packed for every active player.
    pub channel: u8,
    /// Version 46 (plan 70 8d1b2, decision 31, approved by the user 2026-12-13): `Player.hideMisc` (a `BitsByte`), bits 0-4 for the
    /// misc equip slots `miscEquips[0..4]` (bit k set = the slot is hidden). Packed for every active player.
    pub hide_misc: u8,
    /// Version 47 (plan 70 8d1c, decision 32, approved by the user 2026-12-13): bit 0 = `Player.unlockedSuperCart`, bit 1 =
    /// `Player.enabledSuperCart` (1 when set). Packed for every active player.
    pub super_cart: u8,
}

/// Version 44 (plan 70 8d1 part 0, decision 27): the item table's owner when no player is active.
pub const ITEM_OWNER_NONE: u8 = 255;

/// Version 44: the item table's row count: `inventory[0..58]` (59), `armor[0..19]` (20), `dye[0..9]` (10), `miscEquips[0..4]`
/// (5), `miscDyes[0..4]` (5), `trashItem` (1), then the three loadouts' `Armor` (20) and `Dye` (10) in order (90).
/// Version 48 (plan 70 8d2a, decision 33): one more row last, the carried item (`Main.mouseItem`): 191 rows.
pub const ITEM_TABLE_ROWS: usize = 191;

/// Version 48: the `list` of the carried item's row (`Main.mouseItem`, slot 0), the last row of the item table.
pub const ITEM_LIST_CARRIED: u8 = 12;

/// Version 44: the `list` of an [`ItemRow`] for the loadouts' armour and dye: loadout `k` (0-2) has armour at
/// `ITEM_LIST_LOADOUT_BASE + 2k` and dye at `ITEM_LIST_LOADOUT_BASE + 2k + 1`.
pub const ITEM_LIST_LOADOUT_BASE: u8 = 6;

/// Version 44 (plan 70 8d1 part 0, decision 27): one item row of the owner's item table: the list and the slot in it (the
/// index in the list), the full [`ItemRecord`] (every field of vanilla `Item` except `color`), and `Item.color` as RGBA bytes.
/// 268 bytes. Zero rows when the owner is absent.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemRow {
    pub list: u8,
    pub slot: u8,
    pub rec: ItemRecord,
    pub color: [u8; 4],
}

impl Default for ItemRow {
    fn default() -> Self {
        ItemRow { list: 0, slot: 0, rec: ItemRecord::default(), color: [0; 4] }
    }
}

/// Version 49 (plan 70 8d2e part C, decision 40): the `list` of an [`ItemRow`] of the open container; its slot is the
/// container's row (0-39).
pub const ITEM_LIST_CHEST: u8 = 13;

/// Version 49: the open container's rows in the snapshot (the panel containers all have `Chest.maxItems` 40).
pub const CONTAINER_ROWS: usize = 40;

/// Version 52 (plan 70 8d5b, decision 65): the open container's kind, the header's `kind` byte: nothing open.
pub const CONTAINER_NONE: u8 = 0;
/// Version 52: a world chest (`Player.chest` 0 to 7999); its scalars follow the rows.
pub const CONTAINER_CHEST: u8 = 1;
/// Version 52: a bank (`Player.chest` -2 to -5: piggy 0, safe 1, defender's forge 2, void vault 3, the header's `bank` byte);
/// its rows are the bank's store entry, and its scalars follow the rows (the chest-stack bits are the owner's, as v49).
pub const CONTAINER_BANK: u8 = 2;
/// Version 52: the NPC shop (`Main.npcShop` > 0 while no chest is open); its rows are `shop[npcShop].item`, no scalars.
pub const CONTAINER_SHOP: u8 = 3;

/// Version 53 (plan 70 8d5d, decision 68): the container section's header, 43 bytes (version 52: 11; version 53 adds the four
/// bank coin totals, [`ContainerHeader::bank_coins`]). It is sent at rest too (count 0).
pub const CONTAINER_HEADER_SIZE: usize = 43;

/// Version 53 (plan 70 8d5d, decision 68): the container section's header, 43 bytes on the wire: the u32 row count, the u8 owner,
/// the u8 `kind` ([`CONTAINER_NONE`] to [`CONTAINER_SHOP`]), the u8 `bank` (0 to 3 for a bank, else 0), the i32 `npc_shop`
/// (`Main.npcShop`, always written, also with nothing open) and the four i64 `bank_coins` (always written; zeros with nothing open).
/// The rows follow it, then the scalars (chest and bank, with rows) or the shop's custom prices (shop, with rows).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContainerHeader {
    pub rows: u32,
    pub owner: u8,
    pub kind: u8,
    pub bank: u8,
    pub npc_shop: i32,
    pub bank_coins: [i64; 4],
}

/// Version 53 (plan 70 8d5d, decision 68): the open NPC shop's `shopCustomPrice` per row (vanilla `Item.shopCustomPrice`, an
/// `int?`; `GetStoreValue` uses it when set). Sent after the shop's rows, only for [`CONTAINER_SHOP`] with rows: the u64 presence
/// mask (bit k: row k has a custom price; bits past the rows are 0) and the [`CONTAINER_ROWS`] i32 prices (0 where the bit is clear).
/// 168 bytes.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShopCustomPrices {
    pub mask: u64,
    pub prices: [i32; CONTAINER_ROWS],
}

impl ShopCustomPrices {
    /// No row has a custom price.
    pub fn none() -> Self {
        ShopCustomPrices { mask: 0, prices: [0; CONTAINER_ROWS] }
    }

    /// The custom price of row `k`, when that row has one.
    pub fn price(&self, k: usize) -> Option<i32> {
        let (mask, prices) = (self.mask, self.prices);
        (k < CONTAINER_ROWS && ((mask >> k) & 1) == 1).then(|| prices[k])
    }
}

/// Version 53: the bytes of a [`ShopCustomPrices`] section (mask and prices).
pub const SHOP_CUSTOM_SIZE: usize = 8 + 4 * CONTAINER_ROWS;

/// Version 49 (plan 70 8d2e part C, decision 40): the scalars of the open container, 62 bytes, sent only with rows:
/// `chest_x`, `chest_y`, the name (`name_len` and 20 UTF-16 units, from the store), `disable_void_bag`, `void_vault`
/// (`voidVaultInfo` bit 0) and `chest_stack` (bit k = `inventoryChestStack[k]`, 59 bits).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContainerScalars {
    pub chest_x: i32,
    pub chest_y: i32,
    pub name_len: u8,
    pub name: [u16; 20],
    pub disable_void_bag: i32,
    pub void_vault: u8,
    pub chest_stack: u64,
}

/// Version 49: the open container of the item owner. `rows` and `scalars` are empty (and `None`) while no container is
/// open, or when the store has no entry for it; the header's owner is always written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContainerSection {
    pub owner: u8,
    /// Version 52: [`CONTAINER_NONE`], [`CONTAINER_CHEST`], [`CONTAINER_BANK`] or [`CONTAINER_SHOP`].
    pub kind: u8,
    /// Version 52: the bank index (0 to 3) for [`CONTAINER_BANK`], else 0.
    pub bank: u8,
    /// Version 52: `Main.npcShop`, always (0 with no shop).
    pub npc_shop: i32,
    /// Version 53: the savings totals of the owner's banks (piggy, safe, forge, void vault), zeros with nothing open.
    pub bank_coins: [i64; 4],
    pub rows: Vec<ItemRow>,
    pub scalars: Option<ContainerScalars>,
    /// Version 53: the shop's custom prices (kind [`CONTAINER_SHOP`] with rows only).
    pub custom_prices: Option<ShopCustomPrices>,
}

impl ContainerSection {
    /// Version 52: the section with nothing open (kind none, no rows, no scalars), for `owner` and `npc_shop`.
    pub fn closed(owner: u8, npc_shop: i32) -> Self {
        ContainerSection { owner, kind: CONTAINER_NONE, bank: 0, npc_shop, bank_coins: [0; 4], rows: Vec::new(), scalars: None, custom_prices: None }
    }
}

/// Version 49: the store key of the container `chest` (`Player.chest`) of player `owner`: a world chest's index (0 to
/// 7999), or the bank key of the owner's bank for -2 (piggy), -3 (safe), -4 (defender's forge), -5 (void vault). `None`
/// when closed (-1) or when the key is out of range.
pub fn container_key(owner: u8, chest: i32) -> Option<i32> {
    use crate::chest_store::{bank_key, WORLD_CHESTS};
    if chest >= 0 {
        return ((chest as usize) < WORLD_CHESTS).then_some(chest);
    }
    if (-5..=-2).contains(&chest) {
        return bank_key(owner as i32, -2 - chest).ok();
    }
    None
}

/// Version 49 (plan 70 8d2e part C): packs the open container from the store. The rows (at most [`CONTAINER_ROWS`]) and the
/// name come from the entry [`container_key`] names; a row that is not present is a zero record, as the managed null is.
/// `colors[k]` is row k's `Item.color` (RGBA): the store keeps no colour, so the host packs it (zero when missing).
/// `scalars` carries `chest_x`, `chest_y`, `disable_void_bag`, `void_vault` and `chest_stack`; its name is replaced by the
/// store's. With no entry, or closed, the section has no rows and no scalars.
pub fn pack_container(
    store: &crate::chest_store::ChestStore,
    owner: u8,
    chest: i32,
    npc_shop: i32,
    scalars: ContainerScalars,
    colors: &[[u8; 4]],
) -> ContainerSection {
    let (kind, bank) = container_kind(owner, chest);
    let mut section = ContainerSection { owner, kind, bank, npc_shop, bank_coins: [0; 4], rows: Vec::new(), scalars: None, custom_prices: None };
    let Some(key) = container_key(owner, chest) else {
        return section;
    };
    let Ok(rec) = store.get(key) else {
        return section;
    };
    let n = rec.items.len().min(CONTAINER_ROWS);
    if n == 0 {
        return section;
    }
    for k in 0..n {
        let record = if rec.present[k] != 0 { rec.items[k] } else { ItemRecord::default() };
        let color = colors.get(k).copied().unwrap_or([0; 4]);
        section.rows.push(ItemRow { list: ITEM_LIST_CHEST, slot: k as u8, rec: record, color });
    }
    let mut sc = scalars;
    sc.name_len = rec.name_len;
    sc.name = rec.name;
    section.scalars = Some(sc);
    section
}

/// Version 52 (plan 70 8d5b, decision 65): the kind and the bank index of `Player.chest` `chest` for player `owner`: a world chest
/// or a bank when [`container_key`] names an entry, else [`CONTAINER_NONE`] (closed, or out of range).
pub fn container_kind(owner: u8, chest: i32) -> (u8, u8) {
    if container_key(owner, chest).is_none() {
        return (CONTAINER_NONE, 0);
    }
    if chest >= 0 {
        (CONTAINER_CHEST, 0)
    } else {
        (CONTAINER_BANK, (-2 - chest) as u8)
    }
}

/// Version 52 (plan 70 8d5b, decision 65): the NPC shop section: [`CONTAINER_SHOP`] with the shop's rows (at most
/// [`CONTAINER_ROWS`], list [`ITEM_LIST_CHEST`], slot k) and no scalars. `shop` is the managed `shop[npcShop].item`, packed by the host.
/// Version 53 (decision 68): `custom` is the rows' `shopCustomPrice`, kept only with rows and with the mask cut to the row count.
pub fn pack_shop(owner: u8, npc_shop: i32, shop: &[ItemRow], custom: ShopCustomPrices) -> ContainerSection {
    let rows: Vec<ItemRow> = shop
        .iter()
        .take(CONTAINER_ROWS)
        .enumerate()
        .map(|(k, r)| ItemRow { list: ITEM_LIST_CHEST, slot: k as u8, ..*r })
        .collect();
    let n = rows.len();
    let custom_prices = (n > 0).then(|| ShopCustomPrices { mask: custom.mask & ((1u64 << n) - 1), prices: custom.prices });
    ContainerSection { owner, kind: CONTAINER_SHOP, bank: 0, npc_shop, bank_coins: [0; 4], rows, scalars: None, custom_prices }
}

/// Version 53 (plan 70 8d5d, decision 68): the savings totals of the owner's four banks (piggy, safe, defender's forge, void
/// vault): `Utils.CoinsCount` over each bank's store entry, present rows only (`ItemSlot.DrawSavings` 3730-3745 sums the four
/// banks with no check on the void vault). Zeros for a bank with no entry.
pub fn bank_coin_totals(store: &crate::chest_store::ChestStore, owner: u8) -> [i64; 4] {
    let mut out = [0i64; 4];
    for (b, total) in out.iter_mut().enumerate() {
        let Ok(key) = crate::chest_store::bank_key(owner as i32, b as i32) else {
            continue;
        };
        let Ok(rec) = store.get(key) else {
            continue;
        };
        let items: Vec<ItemRecord> = (0..rec.items.len())
            .map(|k| if rec.present[k] != 0 { rec.items[k] } else { ItemRecord::default() })
            .collect();
        *total = crate::item_sorting::coins_count(&items, &[]);
    }
    out
}

/// Version 52 (plan 70 8d5b, decision 65): the open container of one tick. With no chest open (`chest` -1) and `npc_shop` > 0 the
/// section is the shop ([`pack_shop`] of `shop` and `custom`); otherwise it is [`pack_container`] (a chest, a bank, or closed).
/// Version 53 (decision 68): the bank coin totals ride with any open container (chest, bank or shop); zeros with nothing open.
pub fn pack_open(
    store: &crate::chest_store::ChestStore,
    owner: u8,
    chest: i32,
    npc_shop: i32,
    scalars: ContainerScalars,
    colors: &[[u8; 4]],
    shop: &[ItemRow],
    custom: ShopCustomPrices,
) -> ContainerSection {
    let mut section = if chest == -1 && npc_shop > 0 {
        pack_shop(owner, npc_shop, shop, custom)
    } else {
        pack_container(store, owner, chest, npc_shop, scalars, colors)
    };
    section.bank_coins = if section.kind == CONTAINER_NONE { [0; 4] } else { bank_coin_totals(store, owner) };
    section
}

/// Version 54 (plan 70 8d6e, decision 74): the crafting stations next to the item owner, as `Recipe.PlayerMeetsEnvironmentConditions`
/// reads them. Always present (at rest: owner none, nothing set), after the container section and before the pulse section.
/// Wire layout, [`STATIONS_SIZE`] bytes: the u8 owner (`ITEM_OWNER_NONE` when no player is active), the u8 flags (the
/// `STATION_FLAG_*` bits, 4-7 zero), the u64 `tiles` (bit k is `Player.adjTile[STATION_TILES[k]]`, bits 35-63 zero).
pub const STATIONS_SIZE: usize = 10;
/// The crafting stations a recipe names (`requiredTile`): the distinct non-negative `station` values of
/// `item::recipe_table::RECIPE_ROWS`, sorted. Bit k of [`StationsSection::tiles`] is `STATION_TILES[k]`. A unit test keeps it equal to the table.
pub const STATION_TILES: [i32; 35] = [
    13, 16, 17, 18, 26, 77, 86, 94, 96, 101, 106, 114, 125, 133, 134, 215, 217, 218, 220, 228, 243, 247, 283, 300, 301, 302, 303, 304, 305,
    306, 307, 308, 412, 499, 622,
];
/// [`StationsSection::flags`]: `Player.adjWaterSource`.
pub const STATION_FLAG_WATER: u8 = 1 << 0;
/// [`StationsSection::flags`]: `Player.adjHoney`.
pub const STATION_FLAG_HONEY: u8 = 1 << 1;
/// [`StationsSection::flags`]: `Player.adjLava`.
pub const STATION_FLAG_LAVA: u8 = 1 << 2;
/// [`StationsSection::flags`]: `SpecialSeedFeatures.Mechdusa` (the world's seed flag, read by the Mechdusa recipes).
pub const STATION_FLAG_MECHDUSA: u8 = 1 << 3;
const STATION_FLAGS_ALL: u8 = 0x0f;

/// The version 54 crafting stations of the item owner (see [`STATIONS_SIZE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationsSection {
    /// The item owner's slot, [`ITEM_OWNER_NONE`] when no player is active.
    pub owner: u8,
    /// The `STATION_FLAG_*` bits.
    pub flags: u8,
    /// Bit k: `Player.adjTile[STATION_TILES[k]]`.
    pub tiles: u64,
}

impl Default for StationsSection {
    fn default() -> Self {
        Self::none()
    }
}

impl StationsSection {
    /// No owner, nothing set (the section at rest).
    pub fn none() -> Self {
        Self { owner: ITEM_OWNER_NONE, flags: 0, tiles: 0 }
    }

    /// `Player.adjTile[tile]` for a station tile; false for a tile that no recipe names.
    pub fn adj_tile(&self, tile: i32) -> bool {
        STATION_TILES.iter().position(|&t| t == tile).is_some_and(|k| (self.tiles >> k) & 1 == 1)
    }

    /// The wire bytes of the section (see [`STATIONS_SIZE`]).
    pub fn encode(&self) -> [u8; STATIONS_SIZE] {
        let mut b = [0u8; STATIONS_SIZE];
        b[0] = self.owner;
        b[1] = self.flags;
        b[2..].copy_from_slice(&self.tiles.to_le_bytes());
        b
    }
}

/// Packs the item owner's stations: `adj_tiles[t]` is `Player.adjTile[t]` (nonzero is set; tiles past the slice are unset), and
/// `flags` the `STATION_FLAG_*` bits (bits past 3 are cut). No owner gives [`StationsSection::none`].
pub fn pack_stations(owner: u8, flags: u8, adj_tiles: &[u8]) -> StationsSection {
    if owner == ITEM_OWNER_NONE {
        return StationsSection::none();
    }
    let mut tiles = 0u64;
    for (k, &t) in STATION_TILES.iter().enumerate() {
        if adj_tiles.get(t as usize).is_some_and(|&v| v != 0) {
            tiles |= 1 << k;
        }
    }
    StationsSection { owner, flags: flags & STATION_FLAGS_ALL, tiles }
}

/// The stations section at the head of `rest` (the bytes after the container section). Empty is none (a dump that ends before it).
/// Else [`STATIONS_SIZE`] bytes; a flag past bit 3, a tile bit past 34, or any bit set with no owner, is an error.
fn decode_stations(rest: &[u8]) -> Result<(StationsSection, &[u8]), String> {
    if rest.is_empty() {
        return Ok((StationsSection::none(), rest));
    }
    if rest.len() < STATIONS_SIZE {
        return Err(format!("stations section of {} bytes, expected {STATIONS_SIZE}", rest.len()));
    }
    let s = StationsSection { owner: rest[0], flags: rest[1], tiles: u64::from_le_bytes(rest[2..STATIONS_SIZE].try_into().unwrap()) };
    if s.flags & !STATION_FLAGS_ALL != 0 {
        return Err(format!("stations flags {:#x} name bits past 3", s.flags));
    }
    if s.tiles >> STATION_TILES.len() != 0 {
        return Err(format!("stations tiles {:#x} name bits past {}", s.tiles, STATION_TILES.len()));
    }
    if s.owner == ITEM_OWNER_NONE && (s.flags != 0 || s.tiles != 0) {
        return Err("stations set with no owner".into());
    }
    Ok((s, &rest[STATIONS_SIZE..]))
}

/// Version 55 (plan 70 "8e1 follow-up B", decision 94): the UI section, after the stations section and before the pulse section.
/// It carries what the death screen, the item tooltip and the hover layers read and that no earlier section had. Always present.
/// Version 58 (plan 70 "8f v58", decision 118; length-prefixed by decision 123 "Only what exists", plan 70 "8f v58 length-prefixed"):
/// after `sign_index` the fixed part holds the map scalars at [`UI_MAP_AT`] (see [`UiMapScalars`]), 47 bytes. The variable record
/// (at [`UI_RECORD_AT`]) holds, after the three texts, four u32-counted lists in this order: the active player rows
/// ([`UI_MAP_PLAYER_ENTRY`] bytes each), the active NPC rows ([`UI_MAP_NPC_ENTRY`]), the pylons ([`UI_PYLON_ENTRY`]) and the revenge
/// markers ([`UI_REVENGE_ENTRY`]). Counts are limited ([`UI_PLAYER_SLOTS`], [`UI_NPC_SLOTS`], [`UI_PYLON_MAX`], [`UI_REVENGE_MAX`]).
///
/// Wire layout, little-endian: the fixed part of [`UI_FIXED_SIZE`] bytes, then the variable record (version 57):
/// - the header, [`UI_HEADER_SIZE`] bytes: offset 0 u8 `local_slot` (the local player, [`ITEM_OWNER_NONE`] when none); 1 i32
///   `respawn_timer`; 5 i64 `lost_coins`; 13 u8 `local_flags` (the `UI_LOCAL_*` bits, 6-7 zero); 14 u16 `owned_651` (the local
///   player's `ownedProjectileCounts[651]`, saturated at 65535); 16 u8 `world_flags` (the `UI_WORLD_*` bits, 2-7 zero); 17 f32
///   `melee_damage`, 21 `ranged_damage`, 25 `magic_damage`, 29 `summon_damage` (`minionDamage`), 33 `bow_damage`
///   (`bowEffectiveDamage`), 37 `gun_damage` (`gunEffectiveDamage`), 41 `specialist_damage` (`specialistEffectiveDamage`),
///   45 `rapid_attack_bonus`; 49 i32 `melee_crit`, 53 `ranged_crit`, 57 `magic_crit`, 61 `revolver_crit_bonus`; 65 f32
///   `minion_kb`, 69 `mana_cost`; 73 u8 x4 `held_dye` (the held item's `Item.color`, R G B A). With no local player every
///   byte of the header from 1 to 16 and from 17 on is zero.
/// - [`UI_PLAYER_SLOTS`] player entries of [`UI_PLAYER_ENTRY`] bytes, by player slot: u8 flags (`UI_PLAYER_*`, 2-7 zero), u8
///   `difficulty`.
/// - [`UI_NPC_SLOTS`] u8 NPC flags, by NPC slot (`UI_NPC_*`, 2-7 zero).
/// - [`UI_ITEM_SLOTS`] item entries of [`UI_ITEM_ENTRY`] bytes, by item slot: u8 `prefix`, u8 `expert` (0 or 1), i32 `rare`.
///
/// Version 56 (plan 70 "8e3 v56", decision 107) appends the chat tail at [`UI_BASE_SIZE`]: i32 `talk_npc` (`talkNPC`, -1 none);
/// the `npc_chat_text` group (capped: u8 flags, bit 0 [`UI_CHAT_TRUNCATED`] when cut; u16 length; [`UI_CHAT_BUF`] bytes);
/// u8 `edit_sign`; i32 `sign_index` (`sign`, -1 none). With no local player `talk_npc`
/// and `sign_index` are -1. The fixed part is [`UI_FIXED_SIZE`] = [`UI_BASE_SIZE`] + 1036 bytes (version 57 drops the fixed
/// 1024-byte sign text).
///
/// Version 57 (plan 70 "8e3 v57", decision 116): the variable record at [`UI_RECORD_AT`]: i32 `hover_sign_index` (`Main.signHover`,
/// -1 none); then three texts, each a u32 byte length and that many UTF-8 bytes, never cut: the open sign's text (`sign_text`,
/// empty with no open sign), the hovered sign's text (`hover_sign_text`, empty with no hover), and the edit text (`edit_text`,
/// `Main.npcChatText` uncapped while `edit_sign` is set, else empty). A length past [`UI_TEXT_MAX`] or past the bytes left is an
/// error. The record is the last part of the section; the pulse section follows the section in a dump.
pub const UI_HEADER_SIZE: usize = 77;
/// Version 55: the player entries (the `Main.player` slots).
pub const UI_PLAYER_SLOTS: usize = 256;
/// Version 55: the NPC flags (the `Main.npc` slots, `InitData.MaxNPCs`).
pub const UI_NPC_SLOTS: usize = 200;
/// Version 55: the item entries (the `Main.item` slots, `Item.maxItems`).
pub const UI_ITEM_SLOTS: usize = 400;
/// Version 55: the bytes of one player entry.
pub const UI_PLAYER_ENTRY: usize = 2;
/// Version 55: the bytes of one item entry.
pub const UI_ITEM_ENTRY: usize = 6;
/// Version 55: the bytes of the UI section up to the item entries (the v55 section; v56 appends the chat tail below).
pub const UI_BASE_SIZE: usize = UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY + UI_NPC_SLOTS + UI_ITEM_SLOTS * UI_ITEM_ENTRY;
/// Version 56: the byte capacity of a chat text buffer ([`UiChatText`]): `Main.npcChatText` and the open sign's text.
pub const UI_CHAT_BUF: usize = 1024;
/// Version 56: the header of a chat text group: u8 flags ([`UI_CHAT_TRUNCATED`]) and u16 byte length.
pub const UI_CHAT_HEAD: usize = 3;
/// Version 56: [`UiChatText::truncated`]: the source text was longer than [`UI_CHAT_BUF`] bytes and was cut.
pub const UI_CHAT_TRUNCATED: u8 = 1 << 0;
/// Version 56: the talk NPC, i32 at [`UI_BASE_SIZE`] (`LocalPlayer.talkNPC`, -1 none).
pub const UI_TALK_AT: usize = UI_BASE_SIZE;
/// Version 56: `Main.npcChatText`, a chat text group ([`UI_CHAT_HEAD`] + [`UI_CHAT_BUF`] bytes).
pub const UI_NPC_CHAT_AT: usize = UI_TALK_AT + 4;
/// Version 56: `Main.editSign`, u8 (0 or 1).
pub const UI_EDIT_SIGN_AT: usize = UI_NPC_CHAT_AT + UI_CHAT_HEAD + UI_CHAT_BUF;
/// Version 56: the open sign index, i32 (`LocalPlayer.sign`, -1 none).
pub const UI_SIGN_INDEX_AT: usize = UI_EDIT_SIGN_AT + 1;
/// Version 57 (plan 70 "8e3 v57", decision 116): the sign index bound (`Sign.maxSigns`): a sign index is -1 or below this.
pub const UI_SIGN_SLOTS: i32 = 32000;
/// Version 57: the fixed part of the UI section ends here, and the variable record starts (see [`UiSection`]). The fixed part is
/// the v55 bytes and the chat tail up to `sign_index`; the sign texts are no longer fixed (vanilla has no sign length limit).
/// Version 58 (plan 70 "8f v58", decision 118): the map block starts after `sign_index`: the scalars ([`UI_MAP_SCALARS`]), then one
/// [`UI_MAP_PLAYER_ENTRY`] per player slot, then one [`UI_MAP_NPC_ENTRY`] per NPC slot. See [`UiSection`].
pub const UI_MAP_AT: usize = UI_SIGN_INDEX_AT + 4;
/// Version 58: the map scalars at [`UI_MAP_AT`]: spawn tiles, the local spawn, the potion-of-return positions, the golf ball.
pub const UI_MAP_SCALARS: usize = 47;
/// Version 58 (length-prefixed): the fields of one player's map row: f32 `lastDeathPostion` x and y, u8 flags
/// ([`UI_MAP_PLAYER_SHOW_DEATH`], [`UI_MAP_PLAYER_NOT_DRAWN`]). Listed in the record, after the slot byte.
pub const UI_MAP_PLAYER_FIELDS: usize = 9;
/// Version 58 (length-prefixed): one listed player row: u8 slot ([`UI_PLAYER_SLOTS`] bound), then [`UI_MAP_PLAYER_FIELDS`] bytes.
pub const UI_MAP_PLAYER_ENTRY: usize = 1 + UI_MAP_PLAYER_FIELDS;
/// Version 58 (length-prefixed): the fields of one NPC's map row: i32 town head, i32 boss head, f32 boss rotation, u8 town flip,
/// u8 boss effects, then the two draw positions (town, boss): f32 x and y each.
pub const UI_MAP_NPC_FIELDS: usize = 30;
/// Version 58 (length-prefixed): one listed NPC row: u8 slot ([`UI_NPC_SLOTS`] bound), then [`UI_MAP_NPC_FIELDS`] bytes.
pub const UI_MAP_NPC_ENTRY: usize = 1 + UI_MAP_NPC_FIELDS;
/// Version 58: the u32 count that heads each list of the record (the player rows, the NPC rows, the pylons, the revenge markers).
pub const UI_LIST_HEAD: usize = 4;
/// Version 57 (version 58 moves the variable record to the end of the map scalars): the variable record starts here (see
/// [`UiSection`]). The fixed part is the v55 bytes, the chat tail up to `sign_index`, then the 47 map scalars; the sign texts are no
/// longer fixed (vanilla has no sign length limit), and the map rows are in the record as lists.
pub const UI_RECORD_AT: usize = UI_CHEST_AT + 4;
/// Version 60 (plan 72 10a.6, user approval 2026-12-18, the one bump v59 to v60): the reforge slot's item (`Main.reforgeItem`) as one
/// [`ItemRow`] (list [`ITEM_LIST_REFORGE`], slot 0; an empty item at rest), at [`UI_REFORGE_AT`], right after the invasion block.
pub const UI_REFORGE_AT: usize = UI_INVASION_AT + UI_INVASION_SIZE;
/// Version 60: the guide slot's item (`Main.guideItem`) as one [`ItemRow`] (list [`ITEM_LIST_GUIDE`], slot 0), at [`UI_GUIDE_AT`].
pub const UI_GUIDE_AT: usize = UI_REFORGE_AT + UI_ITEM_ROW_SIZE;
/// Version 60: `LocalPlayer.chest` as an i32 (-1 none; 0 to 7999 a world chest; -2 to -5 a bank: piggy, safe, forge, void vault), at [`UI_CHEST_AT`].
pub const UI_CHEST_AT: usize = UI_GUIDE_AT + UI_ITEM_ROW_SIZE;
/// Version 60: the bytes of one [`ItemRow`] (268, the container rows' format).
pub const UI_ITEM_ROW_SIZE: usize = std::mem::size_of::<ItemRow>();
/// Version 60: the `list` of the reforge slot's row (the item table's lists end at 12 (carried) and the chest is 13).
pub const ITEM_LIST_REFORGE: u8 = 14;
/// Version 60: the `list` of the guide slot's row.
pub const ITEM_LIST_GUIDE: u8 = 15;
/// Version 60: the world chests are 0 to 7999 (`Player.chest`); the banks are -2 to -5.
pub const UI_CHEST_MAX: i32 = 8000;
/// Version 59 (plan 70 "8i v59", user decision 2026-12-17): the invasion block starts after the map scalars, in the fixed part:
/// i32 `Main.invasionProgress` (+0, -1 none), i32 `invasionProgressMax` (+4), i32 `invasionProgressIcon` (+8), i32
/// `invasionProgressWave` (+12), u8 `invasionProgressNearInvasion` (+16, 0 or 1), u32 the report counter (+17): the managed side
/// adds 1 (wrapping) each time `Main.ReportInvasionProgress` runs, so a repeated identical report is seen.
pub const UI_INVASION_AT: usize = UI_MAP_AT + UI_MAP_SCALARS;
/// Version 59: the bytes of the invasion block ([`UI_INVASION_AT`]): four i32, a u8 and a u32.
pub const UI_INVASION_SIZE: usize = 4 * 4 + 1 + 4;
/// Version 58 (version 59: after the invasion block; version 60: after the reforge and guide rows and the chest index): the byte count of the fixed part of the UI section ([`UI_RECORD_AT`]). The section is this plus the record.
pub const UI_FIXED_SIZE: usize = UI_RECORD_AT;
/// Version 58: one pylon of the record's pylon list: i16 `PositionInTiles.X`, i16 `Y`, u8 `TypeOfPylon`.
pub const UI_PYLON_ENTRY: usize = 5;
/// Version 58: the largest pylon count the record may claim (a hard parse limit; checked before any allocation).
pub const UI_PYLON_MAX: usize = 1024;
/// Version 58: the number of pylon kinds (`TeleportPylonType.Count`, 11): a kind byte is below this.
pub const UI_PYLON_KINDS: u8 = 11;
/// Version 58: one revenge marker of the record's list: f32 `_location` x and y, i32 `_coinsValue` (zero or more).
pub const UI_REVENGE_ENTRY: usize = 12;
/// Version 58: the largest revenge marker count the record may claim (a hard parse limit; checked before any allocation).
pub const UI_REVENGE_MAX: usize = 1024;
/// Version 58: [`UiMapPlayer::flags`]: `Player.showLastDeath`.
pub const UI_MAP_PLAYER_SHOW_DEATH: u8 = 1 << 0;
/// Version 58: [`UiMapPlayer::flags`]: `Player.ShouldNotDraw`.
pub const UI_MAP_PLAYER_NOT_DRAWN: u8 = 1 << 1;
const UI_MAP_PLAYER_FLAGS_ALL: u8 = 0x03;
/// Version 58: the most of a SpriteEffects value a boss head may carry (None 0, FlipHorizontally 1, FlipVertically 2).
pub const UI_MAP_BOSS_EFFECTS_MAX: u8 = 3;
/// Version 57: the largest length a variable UI text may claim (16 MiB). A longer length is a decode error, checked before any
/// allocation, so a corrupt length cannot allocate wildly. Sign text is never cut below this.
pub const UI_TEXT_MAX: usize = 16 << 20;
/// Version 57: the u32 length in front of each variable UI text.
pub const UI_TEXT_HEAD: usize = 4;
/// [`UiSection::local_flags`]: `LocalPlayer.pvpDeath`.
pub const UI_LOCAL_PVP_DEATH: u8 = 1 << 0;
/// [`UiSection::local_flags`]: `LocalPlayer.AllowsRespawnTimerSkip()` (computed by the managed side from the blockers).
pub const UI_LOCAL_SKIP_ALLOWED: u8 = 1 << 1;
/// [`UiSection::local_flags`]: `LocalPlayer.detectCreature`.
pub const UI_LOCAL_DETECT_CREATURE: u8 = 1 << 2;
/// [`UiSection::local_flags`]: `LocalPlayer.stinky`.
pub const UI_LOCAL_STINKY: u8 = 1 << 3;
/// [`UiSection::local_flags`]: `LocalPlayer.magicQuiver`.
pub const UI_LOCAL_MAGIC_QUIVER: u8 = 1 << 4;
/// [`UiSection::local_flags`]: `LocalPlayer.spaceGun`.
pub const UI_LOCAL_SPACE_GUN: u8 = 1 << 5;
const UI_LOCAL_FLAGS_ALL: u8 = 0x3f;
/// [`UiSection::world_flags`]: `NPC.downedPlantBoss`.
pub const UI_WORLD_DOWNED_PLANT_BOSS: u8 = 1 << 0;
/// [`UiSection::world_flags`]: `Main.tenthAnniversaryWorld`.
pub const UI_WORLD_TENTH_ANNIVERSARY: u8 = 1 << 1;
const UI_WORLD_FLAGS_ALL: u8 = 0x03;
/// [`UiPlayerSlot::flags`]: `Player.hostile`.
pub const UI_PLAYER_HOSTILE: u8 = 1 << 0;
/// [`UiPlayerSlot::flags`]: `Player.mouseInterface`.
pub const UI_PLAYER_MOUSE_INTERFACE: u8 = 1 << 1;
const UI_PLAYER_FLAGS_ALL: u8 = 0x03;
/// The NPC flags: `NPC.townNPC`.
pub const UI_NPC_TOWN: u8 = 1 << 0;
/// The NPC flags: `NPC.AppearsFriendlyToHunterPotion()` (with `NPCID.Sets.HunterPotionFriendlyOverride`, computed managed side).
pub const UI_NPC_HUNTER_FRIENDLY: u8 = 1 << 1;
const UI_NPC_FLAGS_ALL: u8 = 0x03;

/// One player entry of the UI section (see [`UI_PLAYER_SLOTS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiPlayerSlot {
    /// The `UI_PLAYER_*` bits.
    pub flags: u8,
    /// `Player.difficulty` (0 normal, 1 expert, 2 master, 3 journey).
    pub difficulty: u8,
}

/// One item entry of the UI section (see [`UI_ITEM_SLOTS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiItemSlot {
    /// `Item.prefix`.
    pub prefix: u8,
    /// `Item.expert`.
    pub expert: bool,
    /// `Item.rare`.
    pub rare: i32,
}

/// A version 56 chat text: the UTF-8 bytes of `Main.npcChatText` or of the open sign's text, in a [`UI_CHAT_BUF`]-byte buffer.
/// Cut rule: a text longer than [`UI_CHAT_BUF`] bytes is cut back to the last char boundary at or below that size and
/// [`UiChatText::truncated`] is set (the sign and the chat then show the cut text, and the consumer can tell).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiChatText {
    /// The UTF-8 bytes (at most [`UI_CHAT_BUF`], whole characters only).
    pub bytes: Vec<u8>,
    /// The source text was longer than [`UI_CHAT_BUF`] bytes ([`UI_CHAT_TRUNCATED`] on the wire).
    pub truncated: bool,
}

impl UiChatText {
    /// The text as sent: cut at a char boundary, flagged when cut.
    pub fn from_text(text: &str) -> Self {
        let src = text.as_bytes();
        if src.len() <= UI_CHAT_BUF {
            return Self { bytes: src.to_vec(), truncated: false };
        }
        let mut n = UI_CHAT_BUF;
        // A continuation byte (10xxxxxx) at the cut means the character starts before it: back up to its lead byte.
        while n > 0 && (src[n] & 0xc0) == 0x80 {
            n -= 1;
        }
        Self { bytes: src[..n].to_vec(), truncated: true }
    }

    /// The text (the bytes are valid UTF-8 by construction and by decode).
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes).unwrap_or("")
    }

    fn encode_into(&self, b: &mut Vec<u8>) {
        debug_assert!(self.bytes.len() <= UI_CHAT_BUF);
        b.push(if self.truncated { UI_CHAT_TRUNCATED } else { 0 });
        b.extend_from_slice(&(self.bytes.len() as u16).to_le_bytes());
        b.extend_from_slice(&self.bytes);
        b.resize(b.len() + UI_CHAT_BUF - self.bytes.len(), 0);
    }

    /// Decodes the group at `at`. Fails on a reserved flag bit, a length past the buffer, a non-zero byte past the length,
    /// or bytes that are not UTF-8.
    fn decode_at(bytes: &[u8], at: usize) -> Result<Self, String> {
        let flags = bytes[at];
        if flags & !UI_CHAT_TRUNCATED != 0 {
            return Err(format!("ui chat text flags {flags:#x} reserved bits set"));
        }
        let len = u16::from_le_bytes([bytes[at + 1], bytes[at + 2]]) as usize;
        if len > UI_CHAT_BUF {
            return Err(format!("ui chat text length {len} past the {UI_CHAT_BUF}-byte buffer"));
        }
        let body = &bytes[at + UI_CHAT_HEAD..at + UI_CHAT_HEAD + UI_CHAT_BUF];
        if body[len..].iter().any(|&x| x != 0) {
            return Err("ui chat text has bytes past its length".into());
        }
        let text = &body[..len];
        std::str::from_utf8(text).map_err(|e| format!("ui chat text is not UTF-8: {e}"))?;
        Ok(Self { bytes: text.to_vec(), truncated: flags & UI_CHAT_TRUNCATED != 0 })
    }
}

/// A version 57 variable UI text (the open sign, the hovered sign, the edit text): the UTF-8 bytes, real length, never cut. On the
/// wire: u32 byte length, then the bytes ([`UI_TEXT_HEAD`] + length; the length is at most [`UI_TEXT_MAX`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiText {
    /// The UTF-8 bytes, whole, as the source text had them.
    pub bytes: Vec<u8>,
}

impl UiText {
    /// The text as sent: all of it, never cut.
    pub fn from_text(text: &str) -> Self {
        Self { bytes: text.as_bytes().to_vec() }
    }

    /// The text (the bytes are valid UTF-8 by construction and by decode).
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes).unwrap_or("")
    }

    fn encode_into(&self, b: &mut Vec<u8>) {
        b.extend_from_slice(&(self.bytes.len() as u32).to_le_bytes());
        b.extend_from_slice(&self.bytes);
    }

    /// Decodes the text at `at` in `bytes`; returns it and the offset after it. Fails on a length past [`UI_TEXT_MAX`] (checked
    /// before any allocation), a length past the bytes left (a truncated record), or bytes that are not UTF-8.
    fn decode_at(bytes: &[u8], at: usize) -> Result<(Self, usize), String> {
        if bytes.len() < at + UI_TEXT_HEAD {
            return Err(format!("ui text length at {at} is truncated: {} bytes left", bytes.len().saturating_sub(at)));
        }
        let len = u32::from_le_bytes(bytes[at..at + UI_TEXT_HEAD].try_into().unwrap()) as usize;
        if len > UI_TEXT_MAX {
            return Err(format!("ui text length {len} past the {UI_TEXT_MAX}-byte limit"));
        }
        let body = at + UI_TEXT_HEAD;
        if bytes.len() - body < len {
            return Err(format!("ui text of {len} bytes is truncated: {} left", bytes.len() - body));
        }
        let text = &bytes[body..body + len];
        std::str::from_utf8(text).map_err(|e| format!("ui text is not UTF-8: {e}"))?;
        Ok((Self { bytes: text.to_vec() }, body + len))
    }
}

/// The version 56 and 57 chat and sign groups of the UI section, read-only: the talk NPC, `Main.npcChatText`, the open sign, and
/// (version 57) the hovered sign and the edit text.
#[derive(Clone, Copy, Debug)]
pub struct UiChatGroups<'a> {
    section: &'a UiSection,
}

impl<'a> UiChatGroups<'a> {
    /// `LocalPlayer.talkNPC` as a slot, or `None` when no NPC is talked to (-1).
    pub fn talk_npc(&self) -> Option<usize> {
        usize::try_from(self.section.talk_npc).ok()
    }

    /// `Main.npcChatText`.
    pub fn npc_chat_text(&self) -> &'a UiChatText {
        &self.section.npc_chat_text
    }

    /// `Main.editSign`.
    pub fn edit_sign(&self) -> bool {
        self.section.edit_sign
    }

    /// `LocalPlayer.sign` as a sign slot, or `None` when no sign is open (-1).
    pub fn sign_index(&self) -> Option<usize> {
        usize::try_from(self.section.sign_index).ok()
    }

    /// The open sign's text (`Main.sign[sign].text`), whole (version 57), empty with no sign.
    pub fn sign_text(&self) -> &'a UiText {
        &self.section.sign_text
    }

    /// `Main.signHover` as a sign slot, or `None` when no sign is hovered (-1).
    pub fn hover_sign_index(&self) -> Option<usize> {
        usize::try_from(self.section.hover_sign_index).ok()
    }

    /// The hovered sign's text (`Main.sign[Main.signHover].text`, the mouse tooltip's text), whole, empty with no hover.
    pub fn hover_sign_text(&self) -> &'a UiText {
        &self.section.hover_sign_text
    }

    /// The edit text (`Main.npcChatText` while `Main.editSign`), whole and uncapped, empty when not editing a sign.
    pub fn edit_text(&self) -> &'a UiText {
        &self.section.edit_text
    }
}

/// The version 55 UI section, plus the version 56 chat tail and the version 57 variable record (see the layout above). Plain
/// data; the managed side packs it, the sim validates and carries it. The section is [`UI_FIXED_SIZE`] bytes plus its record.
#[derive(Clone, Debug, PartialEq)]
pub struct UiSection {
    /// The local player's slot ([`ITEM_OWNER_NONE`] when none); the header fields are meaningful only with a local player.
    pub local_slot: u8,
    /// `LocalPlayer.respawnTimer`.
    pub respawn_timer: i32,
    /// `LocalPlayer.lostCoins` (the dropped coins; the death line's string is formatted client-side from this value).
    pub lost_coins: i64,
    /// The `UI_LOCAL_*` bits.
    pub local_flags: u8,
    /// `LocalPlayer.ownedProjectileCounts[651]`, saturated at 65535.
    pub owned_651: u16,
    /// The `UI_WORLD_*` bits.
    pub world_flags: u8,
    /// `LocalPlayer.meleeDamage`.
    pub melee_damage: f32,
    /// `LocalPlayer.rangedDamage`.
    pub ranged_damage: f32,
    /// `LocalPlayer.magicDamage`.
    pub magic_damage: f32,
    /// `LocalPlayer.minionDamage`.
    pub summon_damage: f32,
    /// `LocalPlayer.bowEffectiveDamage` (a property: the managed side evaluates it).
    pub bow_damage: f32,
    /// `LocalPlayer.gunEffectiveDamage`.
    pub gun_damage: f32,
    /// `LocalPlayer.specialistEffectiveDamage`.
    pub specialist_damage: f32,
    /// `LocalPlayer.rapidAttackBonus` (the read-only value the tooltip uses).
    pub rapid_attack_bonus: f32,
    /// `LocalPlayer.meleeCrit`.
    pub melee_crit: i32,
    /// `LocalPlayer.rangedCrit`.
    pub ranged_crit: i32,
    /// `LocalPlayer.magicCrit`.
    pub magic_crit: i32,
    /// `LocalPlayer.revolverCritChanceBonus`.
    pub revolver_crit_bonus: i32,
    /// `LocalPlayer.minionKB`.
    pub minion_kb: f32,
    /// `LocalPlayer.manaCost` (the multiplier).
    pub mana_cost: f32,
    /// The held item's `Item.color` (R, G, B, A).
    pub held_dye: [u8; 4],
    /// The player entries, [`UI_PLAYER_SLOTS`] of them.
    pub players: Vec<UiPlayerSlot>,
    /// The NPC flags, [`UI_NPC_SLOTS`] of them.
    pub npcs: Vec<u8>,
    /// The item entries, [`UI_ITEM_SLOTS`] of them.
    pub items: Vec<UiItemSlot>,
    /// Version 56: `LocalPlayer.talkNPC` (-1 none; -1 with no local player).
    pub talk_npc: i32,
    /// Version 56: `Main.npcChatText`.
    pub npc_chat_text: UiChatText,
    /// Version 56: `Main.editSign`.
    pub edit_sign: bool,
    /// Version 56: `LocalPlayer.sign`, the open sign (-1 none; -1 with no local player).
    pub sign_index: i32,
    /// Version 57 (record): `Main.signHover`, the hovered sign (-1 none). Not tied to a local player.
    pub hover_sign_index: i32,
    /// Version 57 (record): `Main.sign[sign_index].text`, whole (empty with no open sign).
    pub sign_text: UiText,
    /// Version 57 (record): `Main.sign[hover_sign_index].text`, whole (empty with no hover).
    pub hover_sign_text: UiText,
    /// Version 57 (record): `Main.npcChatText` while `edit_sign` is set, whole and uncapped (empty otherwise).
    pub edit_text: UiText,
    /// Version 58: the map scalars (the spawn tiles, the local spawn, the potion-of-return positions, the golf ball).
    pub map: UiMapScalars,
    /// Version 59: the invasion progress statics and the report counter (fixed block at [`UI_INVASION_AT`]).
    pub invasion: UiInvasion,
    /// Version 60: `Main.reforgeItem` as an item row (list [`ITEM_LIST_REFORGE`], slot 0; fixed block at [`UI_REFORGE_AT`]).
    pub reforge: ItemRow,
    /// Version 60: `Main.guideItem` as an item row (list [`ITEM_LIST_GUIDE`], slot 0; fixed block at [`UI_GUIDE_AT`]).
    pub guide: ItemRow,
    /// Version 60: `LocalPlayer.chest` (-1 none, also with no local player; fixed block at [`UI_CHEST_AT`]).
    pub chest: i32,
    /// Version 58: one map row per player slot ([`UI_PLAYER_SLOTS`] of them), by slot. Only a row with `active` set is in the
    /// record's list; the others are at rest on the wire (decoded with `active` clear).
    pub map_players: Vec<UiMapPlayer>,
    /// Version 58: one map row per NPC slot ([`UI_NPC_SLOTS`] of them), by slot. Only a row with `active` set is in the record's
    /// list; the others are at rest on the wire (decoded with `active` clear).
    pub map_npcs: Vec<UiMapNpc>,
    /// Version 58 (record): the teleport pylons, `Main.PylonSystem.Pylons` in list order (at most [`UI_PYLON_MAX`]).
    pub pylons: Vec<UiPylon>,
    /// Version 58 (record): the revenge markers, `NPC.RevengeManager`'s list in list order (at most [`UI_REVENGE_MAX`]).
    pub revenge_markers: Vec<UiRevengeMarker>,
}

/// Version 59: the invasion block at [`UI_INVASION_AT`] (see [`UiSection`]): the five `Main.invasionProgress*` statics the bar reads
/// and the report counter. At rest (no report ever) `progress` is -1 and the others are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiInvasion {
    /// `Main.invasionProgress` (-1: nothing reported).
    pub progress: i32,
    /// `Main.invasionProgressMax`.
    pub progress_max: i32,
    /// `Main.invasionProgressIcon`.
    pub icon: i32,
    /// `Main.invasionProgressWave`.
    pub wave: i32,
    /// `Main.invasionProgressNearInvasion`.
    pub near_invasion: bool,
    /// Counts the runs of `Main.ReportInvasionProgress` (wrapping u32). A change since the last frame means a report ran, and
    /// vanilla's report sets `invasionProgressDisplayLeft = 160`.
    pub report_counter: u32,
}

impl Default for UiInvasion {
    fn default() -> Self {
        Self { progress: -1, progress_max: 0, icon: 0, wave: 0, near_invasion: false, report_counter: 0 }
    }
}

/// Version 58: the map scalars at [`UI_MAP_AT`] (see [`UiSection`]). Each optional value is absent (its flag byte 0) at rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiMapScalars {
    /// `Main.spawnTileX`, `Main.spawnTileY`.
    pub spawn_tile: [i32; 2],
    /// `LocalPlayer.SpawnX`, `LocalPlayer.SpawnY` (-1 none; -1 with no local player).
    pub local_spawn: [i32; 2],
    /// `LocalPlayer.PotionOfReturnHomePosition` (a Vector2 in world pixels, before the icon's own height offset).
    pub potion_home: Option<[f32; 2]>,
    /// `LocalPlayer.PotionOfReturnOriginalUsePosition`, the same form.
    pub potion_use: Option<[f32; 2]>,
    /// `LocalGolfState.GetLastHitBall()` (null: absent): the ball's projectile type and its `Center`.
    pub golf_ball: Option<UiGolfBall>,
}

/// Version 58: the last golf ball hit of the local player (see [`UiMapScalars::golf_ball`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiGolfBall {
    /// `Projectile.type` (the name is the client's language lookup of this type).
    pub projectile_type: i32,
    /// `Projectile.Center` in world pixels.
    pub center: [f32; 2],
}

/// Version 58: one player's map row (see [`UI_MAP_PLAYER_ENTRY`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiMapPlayer {
    /// The row is listed on the wire: the `Main.player` slot is active (`Player.active`). Clear at rest.
    pub active: bool,
    /// `Player.lastDeathPostion` (world pixels).
    pub last_death: [f32; 2],
    /// `Player.showLastDeath` ([`UI_MAP_PLAYER_SHOW_DEATH`]).
    pub show_last_death: bool,
    /// `Player.ShouldNotDraw` ([`UI_MAP_PLAYER_NOT_DRAWN`]).
    pub should_not_draw: bool,
}

/// Version 58: one NPC's map row (see [`UI_MAP_NPC_ENTRY`]). The heads are the managed values the map icon draws: -1 when the
/// icon is not drawn. The town icon is `TownNPCProfiles.GetHeadIndexSafe` when it is above 0 (and the NPC is a town NPC); the boss
/// icon is `GetBossHeadTextureIndex` (absent at -1). The two positions are the draw centres of their icon (a boss on type 134 is
/// the chain's average centre, as vanilla computes it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiMapNpc {
    /// The row is listed on the wire: the `Main.npc` slot is active (`NPC.active`). Clear at rest.
    pub active: bool,
    /// The town head index (-1 none).
    pub town_head: i32,
    /// The town head is flipped (`npc.direction > 0`).
    pub town_flip: bool,
    /// The town icon's centre (world pixels: `Center + (0, gfxOffY) + netOffset`).
    pub town_position: [f32; 2],
    /// The boss head index (-1 none).
    pub boss_head: i32,
    /// `GetBossHeadRotation()`.
    pub boss_rotation: f32,
    /// `GetBossHeadSpriteEffects()` as the raw SpriteEffects value (0 to [`UI_MAP_BOSS_EFFECTS_MAX`]).
    pub boss_effects: u8,
    /// The boss icon's centre (world pixels).
    pub boss_position: [f32; 2],
}

/// Version 58: one teleport pylon (`TeleportPylonInfo`, see [`UI_PYLON_ENTRY`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiPylon {
    /// `PositionInTiles.X` (a Point16).
    pub x: i16,
    /// `PositionInTiles.Y`.
    pub y: i16,
    /// `TypeOfPylon` (a `TeleportPylonType` byte, below [`UI_PYLON_KINDS`]).
    pub kind: u8,
}

/// Version 58: one revenge marker (see [`UI_REVENGE_ENTRY`]): the marker's `_location` (world pixels) and `_coinsValue`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiRevengeMarker {
    /// `_location` (world pixels).
    pub position: [f32; 2],
    /// `_coinsValue` (copper, never negative).
    pub coins: i32,
}

impl Default for UiSection {
    fn default() -> Self {
        Self::none()
    }
}

impl UiSection {
    /// Nothing set: no local player and every slot empty.
    pub fn none() -> Self {
        Self {
            local_slot: ITEM_OWNER_NONE,
            respawn_timer: 0,
            lost_coins: 0,
            local_flags: 0,
            owned_651: 0,
            world_flags: 0,
            melee_damage: 0.0,
            ranged_damage: 0.0,
            magic_damage: 0.0,
            summon_damage: 0.0,
            bow_damage: 0.0,
            gun_damage: 0.0,
            specialist_damage: 0.0,
            rapid_attack_bonus: 0.0,
            melee_crit: 0,
            ranged_crit: 0,
            magic_crit: 0,
            revolver_crit_bonus: 0,
            minion_kb: 0.0,
            mana_cost: 0.0,
            held_dye: [0; 4],
            players: vec![UiPlayerSlot::default(); UI_PLAYER_SLOTS],
            npcs: vec![0; UI_NPC_SLOTS],
            items: vec![UiItemSlot::default(); UI_ITEM_SLOTS],
            talk_npc: -1,
            npc_chat_text: UiChatText::default(),
            edit_sign: false,
            sign_index: -1,
            hover_sign_index: -1,
            sign_text: UiText::default(),
            hover_sign_text: UiText::default(),
            edit_text: UiText::default(),
            map: UiMapScalars { local_spawn: [-1, -1], ..UiMapScalars::default() },
            invasion: UiInvasion::default(),
            reforge: empty_item_row(ITEM_LIST_REFORGE),
            guide: empty_item_row(ITEM_LIST_GUIDE),
            chest: -1,
            map_players: vec![UiMapPlayer::default(); UI_PLAYER_SLOTS],
            map_npcs: vec![UiMapNpc { town_head: -1, boss_head: -1, ..UiMapNpc::default() }; UI_NPC_SLOTS],
            pylons: Vec::new(),
            revenge_markers: Vec::new(),
        }
    }

    /// The version 56 chat and sign groups, read-only.
    pub fn chat(&self) -> UiChatGroups<'_> {
        UiChatGroups { section: self }
    }

    /// The wire bytes of the section (see [`UI_FIXED_SIZE`] and the record).
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(UI_FIXED_SIZE + 4 * UI_TEXT_HEAD + 4);
        b.push(self.local_slot);
        b.extend_from_slice(&self.respawn_timer.to_le_bytes());
        b.extend_from_slice(&self.lost_coins.to_le_bytes());
        b.push(self.local_flags);
        b.extend_from_slice(&self.owned_651.to_le_bytes());
        b.push(self.world_flags);
        for f in [
            self.melee_damage,
            self.ranged_damage,
            self.magic_damage,
            self.summon_damage,
            self.bow_damage,
            self.gun_damage,
            self.specialist_damage,
            self.rapid_attack_bonus,
        ] {
            b.extend_from_slice(&f.to_le_bytes());
        }
        for i in [self.melee_crit, self.ranged_crit, self.magic_crit, self.revolver_crit_bonus] {
            b.extend_from_slice(&i.to_le_bytes());
        }
        b.extend_from_slice(&self.minion_kb.to_le_bytes());
        b.extend_from_slice(&self.mana_cost.to_le_bytes());
        b.extend_from_slice(&self.held_dye);
        for p in &self.players {
            b.push(p.flags);
            b.push(p.difficulty);
        }
        b.extend_from_slice(&self.npcs);
        for it in &self.items {
            b.push(it.prefix);
            b.push(it.expert as u8);
            b.extend_from_slice(&it.rare.to_le_bytes());
        }
        b.extend_from_slice(&self.talk_npc.to_le_bytes());
        self.npc_chat_text.encode_into(&mut b);
        b.push(self.edit_sign as u8);
        b.extend_from_slice(&self.sign_index.to_le_bytes());
        debug_assert_eq!(b.len(), UI_MAP_AT);
        for v in self.map.spawn_tile.iter().chain(self.map.local_spawn.iter()) {
            b.extend_from_slice(&v.to_le_bytes());
        }
        put_opt_vec2(&mut b, self.map.potion_home);
        put_opt_vec2(&mut b, self.map.potion_use);
        match self.map.golf_ball {
            Some(g) => {
                b.push(1);
                b.extend_from_slice(&g.projectile_type.to_le_bytes());
                put_vec2(&mut b, g.center);
            }
            None => b.extend_from_slice(&[0u8; 13]),
        }
        debug_assert_eq!(b.len(), UI_INVASION_AT);
        for v in [self.invasion.progress, self.invasion.progress_max, self.invasion.icon, self.invasion.wave] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.push(self.invasion.near_invasion as u8);
        b.extend_from_slice(&self.invasion.report_counter.to_le_bytes());
        // Version 60: the reforge and guide rows, then the chest index; the fixed part ends at UI_RECORD_AT.
        debug_assert_eq!(b.len(), UI_REFORGE_AT);
        b.extend_from_slice(&item_row_bytes(&self.reforge));
        b.extend_from_slice(&item_row_bytes(&self.guide));
        b.extend_from_slice(&self.chest.to_le_bytes());
        debug_assert_eq!(b.len(), UI_RECORD_AT);
        b.extend_from_slice(&self.hover_sign_index.to_le_bytes());
        self.sign_text.encode_into(&mut b);
        self.hover_sign_text.encode_into(&mut b);
        self.edit_text.encode_into(&mut b);
        // Version 58: the active player rows, then the active NPC rows (each a u32 count, then slot-ordered entries, the slot as u8).
        let players: Vec<usize> = (0..self.map_players.len()).filter(|&k| self.map_players[k].active).collect();
        b.extend_from_slice(&(players.len() as u32).to_le_bytes());
        for k in players {
            debug_assert!(k < UI_PLAYER_SLOTS, "map player slot {k} past the slots");
            let p = &self.map_players[k];
            b.push(k as u8);
            put_vec2(&mut b, p.last_death);
            let mut f = 0u8;
            if p.show_last_death {
                f |= UI_MAP_PLAYER_SHOW_DEATH;
            }
            if p.should_not_draw {
                f |= UI_MAP_PLAYER_NOT_DRAWN;
            }
            b.push(f);
        }
        let npcs: Vec<usize> = (0..self.map_npcs.len()).filter(|&k| self.map_npcs[k].active).collect();
        b.extend_from_slice(&(npcs.len() as u32).to_le_bytes());
        for k in npcs {
            debug_assert!(k < UI_NPC_SLOTS, "map NPC slot {k} past the slots");
            let n = &self.map_npcs[k];
            b.push(k as u8);
            b.extend_from_slice(&n.town_head.to_le_bytes());
            b.extend_from_slice(&n.boss_head.to_le_bytes());
            b.extend_from_slice(&n.boss_rotation.to_le_bytes());
            b.push(n.town_flip as u8);
            b.push(n.boss_effects);
            put_vec2(&mut b, n.town_position);
            put_vec2(&mut b, n.boss_position);
        }
        // Version 58: the pylon list, then the revenge markers (each a u32 count, then its entries).
        b.extend_from_slice(&(self.pylons.len() as u32).to_le_bytes());
        for p in &self.pylons {
            b.extend_from_slice(&p.x.to_le_bytes());
            b.extend_from_slice(&p.y.to_le_bytes());
            b.push(p.kind);
        }
        b.extend_from_slice(&(self.revenge_markers.len() as u32).to_le_bytes());
        for m in &self.revenge_markers {
            put_vec2(&mut b, m.position);
            b.extend_from_slice(&m.coins.to_le_bytes());
        }
        b
    }

    /// Decodes a whole section: the fixed part and its record, and nothing after them. Fails on a reserved bit, an expert byte
    /// past 1, a local field set with no local player, or a record that is malformed or truncated.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (s, used) = Self::decode_prefix(bytes)?;
        if used != bytes.len() {
            return Err(format!("ui section of {} bytes, its record ends at {used}", bytes.len()));
        }
        Ok(s)
    }

    /// Decodes the section at the head of `bytes` (version 57: the record's length is read from it, so the bytes after the section
    /// may follow); returns the section and the number of bytes it takes.
    pub fn decode_prefix(bytes: &[u8]) -> Result<(Self, usize), String> {
        if bytes.len() < UI_FIXED_SIZE {
            return Err(format!("ui section of {} bytes, its fixed part is {UI_FIXED_SIZE}", bytes.len()));
        }
        let f32_at = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let i32_at = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut s = Self {
            local_slot: bytes[0],
            respawn_timer: i32_at(1),
            lost_coins: i64::from_le_bytes(bytes[5..13].try_into().unwrap()),
            local_flags: bytes[13],
            owned_651: u16::from_le_bytes(bytes[14..16].try_into().unwrap()),
            world_flags: bytes[16],
            melee_damage: f32_at(17),
            ranged_damage: f32_at(21),
            magic_damage: f32_at(25),
            summon_damage: f32_at(29),
            bow_damage: f32_at(33),
            gun_damage: f32_at(37),
            specialist_damage: f32_at(41),
            rapid_attack_bonus: f32_at(45),
            melee_crit: i32_at(49),
            ranged_crit: i32_at(53),
            magic_crit: i32_at(57),
            revolver_crit_bonus: i32_at(61),
            minion_kb: f32_at(65),
            mana_cost: f32_at(69),
            held_dye: bytes[73..77].try_into().unwrap(),
            players: Vec::with_capacity(UI_PLAYER_SLOTS),
            npcs: bytes[UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY..][..UI_NPC_SLOTS].to_vec(),
            items: Vec::with_capacity(UI_ITEM_SLOTS),
            talk_npc: i32_at(UI_TALK_AT),
            npc_chat_text: UiChatText::default(),
            edit_sign: false,
            sign_index: i32_at(UI_SIGN_INDEX_AT),
            hover_sign_index: -1,
            sign_text: UiText::default(),
            hover_sign_text: UiText::default(),
            edit_text: UiText::default(),
            map: UiMapScalars::default(),
            invasion: UiInvasion::default(),
            reforge: ItemRow::default(),
            guide: ItemRow::default(),
            chest: -1,
            map_players: vec![UiMapPlayer::default(); UI_PLAYER_SLOTS],
            map_npcs: vec![UiMapNpc { town_head: -1, boss_head: -1, ..UiMapNpc::default() }; UI_NPC_SLOTS],
            pylons: Vec::new(),
            revenge_markers: Vec::new(),
        };
        if s.local_flags & !UI_LOCAL_FLAGS_ALL != 0 {
            return Err(format!("ui local flags {:#x} reserved bits set", s.local_flags));
        }
        if s.world_flags & !UI_WORLD_FLAGS_ALL != 0 {
            return Err(format!("ui world flags {:#x} reserved bits set", s.world_flags));
        }
        if s.local_slot == ITEM_OWNER_NONE && (bytes[1..16].iter().any(|&x| x != 0) || bytes[17..UI_HEADER_SIZE].iter().any(|&x| x != 0)) {
            return Err("ui local fields set with no local player".into());
        }
        for k in 0..UI_PLAYER_SLOTS {
            let at = UI_HEADER_SIZE + k * UI_PLAYER_ENTRY;
            let (flags, difficulty) = (bytes[at], bytes[at + 1]);
            if flags & !UI_PLAYER_FLAGS_ALL != 0 {
                return Err(format!("ui player {k} flags {flags:#x} reserved bits set"));
            }
            s.players.push(UiPlayerSlot { flags, difficulty });
        }
        if let Some(bad) = s.npcs.iter().find(|&&f| f & !UI_NPC_FLAGS_ALL != 0) {
            return Err(format!("ui npc flags {bad:#x} reserved bits set"));
        }
        let items_at = UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY + UI_NPC_SLOTS;
        for k in 0..UI_ITEM_SLOTS {
            let at = items_at + k * UI_ITEM_ENTRY;
            if bytes[at + 1] > 1 {
                return Err(format!("ui item {k} expert byte {} past 1", bytes[at + 1]));
            }
            s.items.push(UiItemSlot { prefix: bytes[at], expert: bytes[at + 1] == 1, rare: i32_at(at + 2) });
        }
        if bytes[UI_EDIT_SIGN_AT] > 1 {
            return Err(format!("ui edit_sign byte {} past 1", bytes[UI_EDIT_SIGN_AT]));
        }
        s.edit_sign = bytes[UI_EDIT_SIGN_AT] == 1;
        s.npc_chat_text = UiChatText::decode_at(bytes, UI_NPC_CHAT_AT)?;
        if s.talk_npc < -1 {
            return Err(format!("ui talk_npc {} below -1", s.talk_npc));
        }
        if s.sign_index < -1 || s.sign_index >= UI_SIGN_SLOTS {
            return Err(format!("ui sign_index {} out of range", s.sign_index));
        }
        if s.local_slot == ITEM_OWNER_NONE && (s.talk_npc != -1 || s.sign_index != -1) {
            return Err("ui talk or sign set with no local player".into());
        }
        // Version 58: the map block (scalars, then one row per player slot, then one per NPC slot).
        let m = UI_MAP_AT;
        s.map = UiMapScalars {
            spawn_tile: [i32_at(m), i32_at(m + 4)],
            local_spawn: [i32_at(m + 8), i32_at(m + 12)],
            potion_home: get_opt_vec2(bytes, m + 16, "potion home")?,
            potion_use: get_opt_vec2(bytes, m + 25, "potion use")?,
            golf_ball: match bytes[m + 34] {
                0 => None,
                1 => {
                    let projectile_type = i32_at(m + 35);
                    if projectile_type < 0 {
                        return Err(format!("ui golf ball type {projectile_type} below 0"));
                    }
                    Some(UiGolfBall { projectile_type, center: [f32_at(m + 39), f32_at(m + 43)] })
                }
                bad => return Err(format!("ui golf ball flag {bad} past 1")),
            },
        };
        // Version 59: the invasion block (five statics and the report counter). The near byte is 0 or 1; the values are the game's own.
        let v = UI_INVASION_AT;
        if bytes[v + 16] > 1 {
            return Err(format!("ui invasion near byte {} past 1", bytes[v + 16]));
        }
        s.invasion = UiInvasion {
            progress: i32_at(v),
            progress_max: i32_at(v + 4),
            icon: i32_at(v + 8),
            wave: i32_at(v + 12),
            near_invasion: bytes[v + 16] == 1,
            report_counter: u32::from_le_bytes(bytes[v + 17..v + 21].try_into().unwrap()),
        };
        // Version 60: the reforge and guide rows (their list and slot are fixed) and the chest index (-1 with no local player).
        s.reforge = item_row_at(bytes, UI_REFORGE_AT, ITEM_LIST_REFORGE)?;
        s.guide = item_row_at(bytes, UI_GUIDE_AT, ITEM_LIST_GUIDE)?;
        s.chest = i32_at(UI_CHEST_AT);
        if !(-5..UI_CHEST_MAX).contains(&s.chest) {
            return Err(format!("ui chest {} out of range", s.chest));
        }
        if s.local_slot == ITEM_OWNER_NONE && s.chest != -1 {
            return Err(format!("ui chest {} set with no local player", s.chest));
        }
        // The variable record (version 57): the hovered sign's index, then the open sign's text, the hovered sign's text and the edit text.
        if bytes.len() < UI_RECORD_AT + 4 {
            return Err(format!("ui record of {} bytes is truncated", bytes.len() - UI_RECORD_AT));
        }
        s.hover_sign_index = i32_at(UI_RECORD_AT);
        if s.hover_sign_index < -1 || s.hover_sign_index >= UI_SIGN_SLOTS {
            return Err(format!("ui hover_sign_index {} out of range", s.hover_sign_index));
        }
        let mut at = UI_RECORD_AT + 4;
        (s.sign_text, at) = UiText::decode_at(bytes, at)?;
        (s.hover_sign_text, at) = UiText::decode_at(bytes, at)?;
        (s.edit_text, at) = UiText::decode_at(bytes, at)?;
        // Version 58 (length-prefixed): the active player rows, then the active NPC rows. Each count is checked against its limit and
        // the bytes left, before any allocation; each slot must be below its limit and above the one before (strictly ascending).
        let player_n = count_at(bytes, at, UI_MAP_PLAYER_ENTRY, UI_PLAYER_SLOTS, "player map row")?;
        at += UI_LIST_HEAD;
        let mut prev: Option<usize> = None;
        for _ in 0..player_n {
            let k = list_slot(bytes[at] as usize, UI_PLAYER_SLOTS, prev, "player map row")?;
            prev = Some(k);
            let flags = bytes[at + 1 + 8];
            if flags & !UI_MAP_PLAYER_FLAGS_ALL != 0 {
                return Err(format!("ui map player {k} flags {flags:#x} reserved bits set"));
            }
            let f = at + 1;
            s.map_players[k] = UiMapPlayer {
                active: true,
                last_death: [f32_at(f), f32_at(f + 4)],
                show_last_death: flags & UI_MAP_PLAYER_SHOW_DEATH != 0,
                should_not_draw: flags & UI_MAP_PLAYER_NOT_DRAWN != 0,
            };
            at += UI_MAP_PLAYER_ENTRY;
        }
        let npc_n = count_at(bytes, at, UI_MAP_NPC_ENTRY, UI_NPC_SLOTS, "NPC map row")?;
        at += UI_LIST_HEAD;
        let mut prev: Option<usize> = None;
        for _ in 0..npc_n {
            let k = list_slot(bytes[at] as usize, UI_NPC_SLOTS, prev, "NPC map row")?;
            prev = Some(k);
            let r = at + 1;
            let (town_head, boss_head) = (i32_at(r), i32_at(r + 4));
            if town_head < -1 || boss_head < -1 {
                return Err(format!("ui map npc {k} head index below -1"));
            }
            let (town_flip, boss_effects) = (bytes[r + 12], bytes[r + 13]);
            if town_flip > 1 {
                return Err(format!("ui map npc {k} town flip {town_flip} past 1"));
            }
            if boss_effects > UI_MAP_BOSS_EFFECTS_MAX {
                return Err(format!("ui map npc {k} boss effects {boss_effects} past {UI_MAP_BOSS_EFFECTS_MAX}"));
            }
            s.map_npcs[k] = UiMapNpc {
                active: true,
                town_head,
                town_flip: town_flip == 1,
                town_position: [f32_at(r + 14), f32_at(r + 18)],
                boss_head,
                boss_rotation: f32_at(r + 8),
                boss_effects,
                boss_position: [f32_at(r + 22), f32_at(r + 26)],
            };
            at += UI_MAP_NPC_ENTRY;
        }
        // Version 58: the pylon list, then the revenge markers. Each count is checked against its limit and the bytes left, before
        // any allocation.
        let pylon_n = count_at(bytes, at, UI_PYLON_ENTRY, UI_PYLON_MAX, "pylon")?;
        at += 4;
        s.pylons.reserve(pylon_n);
        for _ in 0..pylon_n {
            let kind = bytes[at + 4];
            if kind >= UI_PYLON_KINDS {
                return Err(format!("ui pylon kind {kind} at or past {UI_PYLON_KINDS}"));
            }
            s.pylons.push(UiPylon {
                x: i16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()),
                y: i16::from_le_bytes(bytes[at + 2..at + 4].try_into().unwrap()),
                kind,
            });
            at += UI_PYLON_ENTRY;
        }
        let revenge_n = count_at(bytes, at, UI_REVENGE_ENTRY, UI_REVENGE_MAX, "revenge marker")?;
        at += 4;
        s.revenge_markers.reserve(revenge_n);
        for _ in 0..revenge_n {
            let coins = i32_at(at + 8);
            if coins < 0 {
                return Err(format!("ui revenge marker coins {coins} below 0"));
            }
            s.revenge_markers.push(UiRevengeMarker { position: [f32_at(at), f32_at(at + 4)], coins });
            at += UI_REVENGE_ENTRY;
        }
        if s.sign_index == -1 && !s.sign_text.bytes.is_empty() {
            return Err("ui sign text with no open sign".into());
        }
        if s.hover_sign_index == -1 && !s.hover_sign_text.bytes.is_empty() {
            return Err("ui hover text with no hovered sign".into());
        }
        if !s.edit_sign && !s.edit_text.bytes.is_empty() {
            return Err("ui edit text with no sign being edited".into());
        }
        Ok((s, at))
    }
}

/// Version 58: two little-endian f32 (x, y).
fn put_vec2(b: &mut Vec<u8>, v: [f32; 2]) {
    b.extend_from_slice(&v[0].to_le_bytes());
    b.extend_from_slice(&v[1].to_le_bytes());
}

/// Version 58: a flag byte (1 present, 0 absent, the vector zero when absent), then the vector.
fn put_opt_vec2(b: &mut Vec<u8>, v: Option<[f32; 2]>) {
    match v {
        Some(v) => {
            b.push(1);
            put_vec2(b, v);
        }
        None => b.extend_from_slice(&[0u8; 9]),
    }
}

/// Version 58: reads [`put_opt_vec2`]'s form at `at` (the flag byte first); a flag past 1 is an error.
fn get_opt_vec2(bytes: &[u8], at: usize, what: &str) -> Result<Option<[f32; 2]>, String> {
    match bytes[at] {
        0 => Ok(None),
        1 => {
            let x = f32::from_le_bytes(bytes[at + 1..at + 5].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[at + 5..at + 9].try_into().unwrap());
            Ok(Some([x, y]))
        }
        bad => Err(format!("ui {what} flag {bad} past 1")),
    }
}

/// Version 58: the u32 count at `at` of a list whose entries are `entry` bytes. Checked before any allocation: the count must
/// be at most `max` and its entries must fit in the bytes left.
fn count_at(bytes: &[u8], at: usize, entry: usize, max: usize, what: &str) -> Result<usize, String> {
    if bytes.len() < at + 4 {
        return Err(format!("ui {what} count is truncated"));
    }
    let n = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    if n > max {
        return Err(format!("ui {what} count {n} past the limit {max}"));
    }
    if bytes.len() - (at + 4) < n * entry {
        return Err(format!("ui {what} count {n} past the bytes left"));
    }
    Ok(n)
}

/// Version 58 (length-prefixed lists): a listed row's slot must be below the slot count and above the slot of the row before it
/// (strictly ascending: a duplicate or a descending index is an error).
fn list_slot(k: usize, slots: usize, prev: Option<usize>, what: &str) -> Result<usize, String> {
    if k >= slots {
        return Err(format!("ui {what} slot {k} past the limit {slots}"));
    }
    if let Some(p) = prev {
        if k <= p {
            return Err(format!("ui {what} slot {k} not after slot {p} (duplicate or out of order)"));
        }
    }
    Ok(k)
}

/// The UI section at the head of `rest` (the bytes after the stations section). Empty is none (a dump that ends before it).
/// Version 60: an empty item row of `list` (slot 0), the rest value of the reforge and guide blocks.
fn empty_item_row(list: u8) -> ItemRow {
    ItemRow { list, slot: 0, rec: ItemRecord::new_item(), color: [0; 4] }
}

/// Version 60: the wire bytes of one item row (the packed [`ItemRow`], [`UI_ITEM_ROW_SIZE`] bytes).
pub fn item_row_bytes(r: &ItemRow) -> [u8; UI_ITEM_ROW_SIZE] {
    // SAFETY: `ItemRow` is packed plain data of exactly `UI_ITEM_ROW_SIZE` bytes; the copy reads only those bytes.
    unsafe { std::ptr::read_unaligned(r as *const ItemRow as *const [u8; UI_ITEM_ROW_SIZE]) }
}

/// Version 60: the item row at `at`, which must carry `list` and slot 0.
fn item_row_at(bytes: &[u8], at: usize, list: u8) -> Result<ItemRow, String> {
    // SAFETY: the caller has checked that the fixed part is in `bytes`; the type is packed plain data, read unaligned.
    let r = unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const ItemRow) };
    let (got_list, got_slot) = ({ r.list }, { r.slot });
    if got_list != list || got_slot != 0 {
        return Err(format!("ui item row at {at} has list {got_list} slot {got_slot}, want list {list} slot 0"));
    }
    Ok(r)
}

fn decode_ui(rest: &[u8]) -> Result<(UiSection, &[u8]), String> {
    if rest.is_empty() {
        return Ok((UiSection::none(), rest));
    }
    let (s, used) = UiSection::decode_prefix(rest)?;
    Ok((s, &rest[used..]))
}

/// Version 50 (plan 70 8d2f, decision 52): the refusable slots that can carry a blocked-slot pulse: the owner's inventory slots
/// `Inventory0 + 10 ..= + 49` (bytes 0-39, quick stack's refusable range), then the void-bag slots `Bank4_0 + 0 ..= + 39`
/// (bytes 40-79).
pub const PULSE_SLOTS: usize = 80;

/// Version 50: how many of the [`PULSE_SLOTS`] are the owner's inventory slots (the first ones).
pub const PULSE_INV_SLOTS: usize = 40;

/// Version 50: the pulse section's header, a u8 flag (1 byte).
pub const PULSE_HEADER_SIZE: usize = 1;

/// Version 50 (plan 70 8d2f, decision 52): the blocked-slot pulse of the refusable slots. `times[k]` is 0 for no pulse, else the
/// vanilla entry's `time + 1` (`ItemSlot.PulseEffect.time`, 0 to 39, as `playerSlotPulseEffects` holds it). `None` while no pulse
/// is active: the flag is 0 and nothing follows it on the wire.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PulseSection {
    pub times: Option<[u8; PULSE_SLOTS]>,
}

/// Version 50: packs the pulse section from the [`PULSE_SLOTS`] bytes the host read. Fewer bytes than that, or all zero, is no
/// pulse (the closed state; the host passes 0 bytes to skip the pulse, as the negative switch does).
pub fn pack_pulse(times: &[u8]) -> PulseSection {
    if times.len() < PULSE_SLOTS || times[..PULSE_SLOTS].iter().all(|&t| t == 0) {
        return PulseSection::default();
    }
    let mut out = [0u8; PULSE_SLOTS];
    out.copy_from_slice(&times[..PULSE_SLOTS]);
    PulseSection { times: Some(out) }
}

/// Version 51 (plan 70 8d3d, decision 56): the most client-effect rows one tick carries. A row beyond it is dropped and counted in
/// [`ClientFxSection::dropped`] (the host still plays every effect; only the client copy is cut).
pub const CLIENT_FX_MAX: usize = 32;

/// Version 51: the client-effect section's header, a u16 row count and a u16 dropped count (4 bytes, also at rest).
pub const CLIENT_FX_HEADER_SIZE: usize = 4;

/// Version 51 (plan 70 8d3d, decision 56): the per-tick client-effect section: the effects of the kinds in
/// [`crate::sim::effect::CLIENT_EFFECT_KINDS`], in emission order, copied by the sim for this tick (cleared at its start).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientFxSection {
    /// The rows of the tick, at most [`CLIENT_FX_MAX`].
    pub rows: Vec<Effect>,
    /// The rows of the tick that did not fit (saturating at `u16::MAX`).
    pub dropped: u16,
}

/// Version 51: packs the section from the tick's client rows and the count of rows already dropped before them. Rows beyond
/// [`CLIENT_FX_MAX`] are dropped and added to `dropped`.
pub fn pack_client_fx(rows: &[Effect], dropped: u32) -> ClientFxSection {
    let keep = rows.len().min(CLIENT_FX_MAX);
    let all_dropped = dropped as u64 + (rows.len() - keep) as u64;
    ClientFxSection { rows: rows[..keep].to_vec(), dropped: all_dropped.min(u16::MAX as u64) as u16 }
}

/// Version 51: the section's wire bytes: the u16 row count, the u16 dropped count, then the rows ([`encode_effect`]).
pub fn encode_client_fx(s: &ClientFxSection) -> Vec<u8> {
    let mut out = Vec::with_capacity(CLIENT_FX_HEADER_SIZE + s.rows.len() * EFFECT_ROW_BYTES);
    out.extend_from_slice(&(s.rows.len() as u16).to_le_bytes());
    out.extend_from_slice(&s.dropped.to_le_bytes());
    for r in &s.rows {
        out.extend_from_slice(&encode_effect(r));
    }
    out
}

/// Version 51: the client-effect section at the head of `rest` (the bytes after the pulse section). Empty is no section; else
/// the header and exactly its rows follow. Returns the bytes after the section.
fn decode_client_fx(rest: &[u8]) -> Result<(ClientFxSection, &[u8]), String> {
    if rest.is_empty() {
        return Ok((ClientFxSection::default(), rest));
    }
    if rest.len() < CLIENT_FX_HEADER_SIZE {
        return Err(format!("dump has {} bytes after the pulse section, not a client-effect section", rest.len()));
    }
    let n = u16::from_le_bytes([rest[0], rest[1]]) as usize;
    let dropped = u16::from_le_bytes([rest[2], rest[3]]);
    if n > CLIENT_FX_MAX {
        return Err(format!("client-effect section has {n} rows, more than {CLIENT_FX_MAX}"));
    }
    let end = CLIENT_FX_HEADER_SIZE + n * EFFECT_ROW_BYTES;
    if rest.len() < end {
        return Err(format!("client-effect section length {} does not match {n} rows", rest.len() - CLIENT_FX_HEADER_SIZE));
    }
    let rows = (0..n)
        .map(|k| {
            let at = CLIENT_FX_HEADER_SIZE + k * EFFECT_ROW_BYTES;
            decode_effect(&rest[at..at + EFFECT_ROW_BYTES])
        })
        .collect();
    Ok((ClientFxSection { rows, dropped }, &rest[end..]))
}

/// [`PlayerSnap::held_bits`] (version 26): `JustDroppedAnItem || !IsAllowedToHoldItems`.
pub const PLAYER_SNAP_HELD_BLOCKED: u32 = 1 << 0;
/// `CanVisuallyHoldItem(heldItem)`.
pub const PLAYER_SNAP_HELD_CAN_HOLD: u32 = 1 << 1;
/// `happyFunTorchTime && inventory[selectedItem].createTile == 4 && itemAnimation == 0`.
pub const PLAYER_SNAP_HELD_HAPPY_TORCH: u32 = 1 << 2;
/// The visual item's `flame`.
pub const PLAYER_SNAP_HELD_FLAME: u32 = 1 << 3;
/// The visual item's `ranged` (`PLAYER_SNAP_HELD_RANGED` is `inventory[selectedItem]`'s).
pub const PLAYER_SNAP_HELD_RANGED_VIS: u32 = 1 << 4;
/// `shroomiteStealth` (the held layer's stealth colour).
pub const PLAYER_SNAP_HELD_SHROOMITE: u32 = 1 << 5;
/// `setVortex` (the held layer's stealth colour).
pub const PLAYER_SNAP_HELD_VORTEX: u32 = 1 << 6;

/// [`PlayerSnap::draw_flags`] bits (version 13).
pub const PLAYER_SNAP_DRAW_WEARS_ROBE: u32 = 1 << 0;
pub const PLAYER_SNAP_DRAW_MALE: u32 = 1 << 1;
/// `GolfHelper.IsPlayerHoldingClub`.
pub const PLAYER_SNAP_DRAW_HOLDING_CLUB: u32 = 1 << 2;
pub const PLAYER_SNAP_DRAW_IMMUNE: u32 = 1 << 3;
pub const PLAYER_SNAP_DRAW_FULLBRIGHT: u32 = 1 << 4;
pub const PLAYER_SNAP_DRAW_HAT_RACK_DOLL: u32 = 1 << 5;
/// `Player.ShouldNotDraw`.
pub const PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW: u32 = 1 << 6;

/// The 44 buff slots of a player (`Player.maxBuffs`) as one i32 each (version 41). A newtype only because std implements
/// `Default` for arrays up to 32 elements, and [`PlayerSnap`] derives it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuffSlots(pub [i32; 44]);

impl Default for BuffSlots {
    fn default() -> Self {
        BuffSlots([0; 44])
    }
}

/// The player side-table row of slot `slot`.
pub fn player_of(players: &[PlayerSnap], slot: i32) -> Option<&PlayerSnap> {
    players.iter().find(|p| p.index == slot)
}

/// `WorldSnap::event_flags` bits (version 7): the world flags of the emote probes (`PickNPCEmote`), in vanilla's names.
pub const SNAP_EVENT_EXPERT: u64 = 1 << 0;
pub const SNAP_EVENT_BLOOD_MOON: u64 = 1 << 1;
pub const SNAP_EVENT_ECLIPSE: u64 = 1 << 2;
pub const SNAP_EVENT_HARD_MODE: u64 = 1 << 3;
pub const SNAP_EVENT_PUMPKIN_MOON: u64 = 1 << 4;
pub const SNAP_EVENT_SNOW_MOON: u64 = 1 << 5;
pub const SNAP_EVENT_CRIMSON: u64 = 1 << 6;
pub const SNAP_EVENT_SPAWN_METEOR: u64 = 1 << 7;
pub const SNAP_EVENT_PARTY_IS_UP: u64 = 1 << 8;
pub const SNAP_EVENT_DD2_ONGOING: u64 = 1 << 9;
pub const SNAP_EVENT_DD2_DOWNED_ANY: u64 = 1 << 10;
/// `NPC.downedX` for the 24 bosses and events from bit 11 up, in this order: `downedBoss1`, `downedBoss2`, `downedBoss3`,
/// `downedQueenBee`, `downedMechBossAny`, `downedMechBoss1`, `2`, `3`, `downedPlantBoss`, `downedGolemBoss`,
/// `downedAncientCultist`, `downedMoonlord`, `downedGoblins`, `downedFrost`, `downedPirates`, `downedMartians`,
/// `downedHalloweenKing`, `downedHalloweenTree`, `downedChristmasIceQueen`, `downedChristmasSantank`,
/// `downedChristmasTree`, `downedEmpressOfLight`, `downedQueenSlime`, `downedDeerclops` (bit 34).
/// Version 9: `Main.getGoodWorld` (bit 35) and `NPC.IsMechQueenUp` (bit 36).
pub const SNAP_EVENT_GET_GOOD_WORLD: u64 = 1 << 35;
pub const SNAP_EVENT_MECH_QUEEN_UP: u64 = 1 << 36;
/// Version 43 (plan 70 8c2c, decision 26): `Main.masterMode` (`Difficulty >= Master`), read by the settings button's
/// `IsItemSlotUnlockedAndUsable` for the master-mode accessory slot.
pub const SNAP_EVENT_MASTER_MODE: u64 = 1 << 37;
/// `NPC.downedMoonlord` (bit 22, the boss list above): halves `NPC.ShieldStrengthTowerMax` (plan 69, L4 part 4).
pub const SNAP_EVENT_DOWNED_MOONLORD: u64 = 1 << 22;

/// The layout version of [`EntitySnap`], [`TrailRow`], [`TrailPoint`] and the snapshot (1: the step 1c fields; 2: the
/// drawing fields of plan 69 7a; 3: `ai_action`, plan 69 7c part 3; 4: the trail side table, plan 69 7c part 3; 5: the
/// visual clocks in [`WorldSnap`], plan 69 7c part 4; 15: the head physics, eye frame and darkness per player row (7e4); 16: the hat stacks, babyBird, rabbit frame, mount frame and display doll per player row (7e4-d0); 6: `ai_style` per NPC row, plan 69 7c part 4; 7: the status, held item and life max per row and the event flags and cloud values in [`WorldSnap`], plan 69 7c part 4 emote batch; 8: `emote_pre` per row, the pre-FindFrame emote counters, plan 69 7c part 4 side fix; 9: `local_ai_pre`, `town_variant` and `alt_texture` per row, [`SNAP_STATUS_FRAME_PRE`] and the event bits 35-36, plan 69 7c part 5 snapshot data; 10: the projectile fields `owner`, `glow_mask`, `visual_index`, `extra_updates`, `damage`, a projectile's `ai_style` and status flags, the trail table's `kind` and `dir` (projectile trails), the player side table [`PlayerSnap`], plan 69 7d2; 11: [`PlayerSnap::misc_counter`], plan 69 7d5a follow-up; 12: [`WorldSnap::day_rate`], plan 69 7f2; 13: the player draw inputs in [`PlayerSnap`] (ids, colours, arms, frames, `draw_flags`), plan 69 7e2; 14: the body draw inputs in [`PlayerSnap`] (`leg_frame`, body and leg positions and rotations, `invis`, `has_floating_tube`, `dead`, `drawing_football`, `shoe`, `balloon_front`), plan 69 7e3; 26: the held item layer's inputs in [`PlayerSnap`] (`held_draw_type`, `held_glow_mask`, `held_color`, `held_shoot`, `held_bits`; the version 25 held fields read the visual item), plan 69 7e6-a; 27 to 33: the player draw inputs of 7e6-b to 7e8-s3, the last being [`PlayerSnap::leinfors_hair`]; 34: the dye ids `c_light`, `c_minion`, `c_grapple`, `c_mount`, `c_minecart` and the hair-dye inputs `stat_mana`, `stat_mana_max2`, `velocity`, `hair_dye_color`, `zone_shimmer` and `water_style` in [`PlayerSnap`], plan 69 7g3 g; 35: `hair_color_raw` in [`PlayerSnap`], plan 69 7g3 g item 2; 36: the light list [`LightRow`] after the player table, one row per `Lighting.AddLight` call of the tick, plan 69 7g6 s3, approved by the user 2026-12-11; 37: `held_item_scale` in [`PlayerSnap`], plan 69 L2 item 4, approved by the user 2026-12-11; 38: `dont_take_damage_from_hostiles` in [`EntitySnap`] (NPC rows) and the four pillar shield strengths in [`WorldSnap`], plan 69 L4 parts 2 and 4, approved by the user 2026-12-11; 39: `minion_attack_target_npc` in [`PlayerSnap`] and the smart cursor outputs in [`WorldSnap`] (`smart_cursor_*`, `locked_direction_*`), plan 70 8c1 part 3, approved by the user 2026-12-11; 40: the NPC health bar and name fields of [`EntitySnap`] (`show_life`, `name_over`, `net_offset`, `real_life`, `shimmer_transparency`, `homeless`, `show_indicator`, `given_name_len`, `given_name`) and the player `team`, `name_len` and `name` of [`PlayerSnap`], plan 70 8c1 part 4, approved by the user 2026-12-11; 41: the resource bar inputs of [`PlayerSnap`] (`stat_life_max`, `ghost`, `buff_type` and `buff_time` for the 44 slots, `breath`, `breath_max`, `lava_time`, `lava_max`, `lava_wet`, `honey_wet`, `mount_buff`) and [`WorldSnap::vampire_seed`], plan 70 8c2a, approved by the user 2026-12-12; 42: the hotbar, info and builder accessory inputs of [`PlayerSnap`] (`selected_item`, `hb_locked`, `hide_info`, `builder_acc_status`, the `acc_*` flags, `spectating`, `can_death_spectate`, `sign`, `chest`) and [`WorldSnap::world_surface`] and `rock_layer`, plan 70 8c2b part 2, approved by the user 2026-12-12); 43: the weather and cloud values, the lastCreatureHit kill count, the fishing conditions, the ore finder, the wire and builder toggles, extraAccessory and the NPC rarity, damage and flags of [`EntitySnap`], the master-mode event bit [`SNAP_EVENT_MASTER_MODE`], plan 70 8c2c, decision 26, approved by the user 2026-12-12; 44: the item table [`ItemRow`] after the light table (the owner's [`ITEM_TABLE_ROWS`] rows), the hotbar, potion, loadout and hide scalars and the 1098 and 1123 owned counts of [`PlayerSnap`], plan 70 8d1 part 0, decision 27, approved by the user 2026-12-12; 45: `channel` at the end of [`PlayerSnap`] (plan 70 8d1a3, decision 29, approved by the user 2026-12-12); 46: `hide_misc` at the end of [`PlayerSnap`] (plan 70 8d1b2, decision 31, approved by the user 2026-12-13); 47: `super_cart` at the end of [`PlayerSnap`] (plan 70 8d1c, decision 32, approved by the user 2026-12-13); 48: the carried item row (`Main.mouseItem`, list [`ITEM_LIST_CARRIED`], slot 0) last in the item table, plan 70 8d2a, decision 33, approved by the user 2026-12-13; 49: the open container section after the item table (a u32 row count and the u8 owner, 5 bytes at rest; while a container is open its [`CONTAINER_ROWS`] rows of [`ItemRow`] (list [`ITEM_LIST_CHEST`]) and the 62-byte [`ContainerScalars`]), plan 70 8d2e part C, decision 40, approved by the user 2026-12-14; 50: the blocked-slot pulse section after the container section (a u8 flag: 0 at rest, 1 while a pulse is active and then the 80 pulse bytes of [`PulseSection`]), plan 70 8d2f, decision 52, approved by the user 2026-12-15; 51: the client-effect section after the pulse section (a u16 row count and a u16 dropped count, then the rows as [`encode_effect`] writes them, at most [`CLIENT_FX_MAX`]), plan 70 8d3d, decision 56, approved by the user 2026-12-15. 52: the container header is 11 bytes (the u32 row count, the u8 owner, the u8 kind, the u8 bank, the i32 npc_shop, always) and, with no chest open and a shop open, the shop's rows (kind 3, no scalars), plan 70 8d5b, decision 65, approved by the user 2026-12-15. Version 60 (plan 72 10a.6, user approval 2026-12-18): the UI section's fixed part gains the reforge row ([`UI_REFORGE_AT`], list 14), the guide row ([`UI_GUIDE_AT`], list 15) and the i32 chest index ([`UI_CHEST_AT`]) after the invasion block (2 x 268 + 4 = 540 bytes; the fixed part is 4,833 bytes, the rest 4,865 with the empty texts and lists). The C# host packs with the same number, and the layout check
/// compares both. Version 52 (plan 70 8d5b, decision 65): the container header is 11 bytes ([`ContainerHeader`]: kind, bank and
/// `npc_shop`, always) and the open NPC shop's 40 rows ([`CONTAINER_SHOP`]) share the container section. Version 53 (plan 70 8d5d,
/// decision 68): the header is 43 bytes (the four bank coin totals), and the open shop has its `shopCustomPrice` section
/// ([`ShopCustomPrices`], 168 bytes) after its rows. Version 4 dumps still read (see [`decode_dump`]).
/// Version 54 (plan 70 8d6e, decision 74): the crafting stations section ([`StationsSection`]) follows the container section.
/// Version 59 (plan 70 "8i v59", user decision 2026-12-17): the UI section's fixed part gains the 21-byte invasion block ([`UiInvasion`]: the five `Main.invasionProgress*` statics and the `ReportInvasionProgress` run counter) after the map scalars.
/// Version 57 (plan 70 "8e3 v57", decision 116): the UI section ([`UiSection`]) has a variable record at its end (the sign, hover and edit texts, uncapped).
/// Version 56 (plan 70 "8e3 v56", decision 107): the UI section ([`UiSection`], now with the chat tail) follows the stations section.
/// Version 55 (plan 70 "8e1 follow-up B", decision 94) added the UI section.
pub const SNAP_VERSION: u32 = 60;

/// The version before the visual clocks: its world part is the first [`WORLD_SNAP_V4_SIZE`] bytes of [`WorldSnap`].
pub const SNAP_VERSION_NO_CLOCKS: u32 = 4;

/// The size of the version-4 world part (the fields of [`WorldSnap`] before the two clocks).
pub const WORLD_SNAP_V4_SIZE: usize = 22;

/// One entity's trail (version 4; `kind` since version 10): the kind (`SNAP_NPC` or `SNAP_PROJECTILE`), the slot
/// (`index`), its `type`, and `len` points, the points of all rows in one pool ([`Snapshot::trail_points`]) in row
/// order: the NPC rows in slot order, then the projectile rows in slot order. Only the types whose draw reads the trail
/// have a row (NPCs: `NpcTrailReaders`; projectiles: `ProjTrailReaders.IsReader(type, aiStyle)`); `len` is the type's
/// `TrailCacheLength` (10 for the types the set does not list).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrailRow {
    pub kind: u8,
    pub index: i32,
    pub type_: i32,
    pub len: i32,
}

/// One entry of a trail: `oldPos[k]` and `oldRot[k]` (`k` newest first, as vanilla's arrays), and (version 10) a
/// projectile's `oldSpriteDirection[k]` (0 for an NPC).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrailPoint {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub dir: i8,
}

/// The trail of the NPC row for `slot` (`TrailRow::index`), or `None` when that slot has no trail row.
pub fn trail_of<'a>(rows: &[TrailRow], points: &'a [TrailPoint], slot: i32) -> Option<&'a [TrailPoint]> {
    trail_of_kind(rows, points, SNAP_NPC, slot)
}

/// The trail of the row of kind `kind` (`SNAP_NPC`, `SNAP_PROJECTILE`) for `slot`, or `None`. The pool is walked in
/// row order, so the offset of a row is the sum of the lengths before it.
pub fn trail_of_kind<'a>(rows: &[TrailRow], points: &'a [TrailPoint], kind: u8, slot: i32) -> Option<&'a [TrailPoint]> {
    let mut at = 0usize;
    for row in rows {
        let len = row.len as usize;
        let row_slot = row.index;
        if row.kind == kind && row_slot == slot {
            return points.get(at..at + len);
        }
        at += len;
    }
    None
}

/// The world state of the tick.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldSnap {
    pub tick: u32,
    /// `Main.time`.
    pub time: f64,
    pub day_time: u8,
    pub moon_phase: i32,
    pub wind_speed: f32,
    pub raining: u8,
    /// Version 5. `Main.timeForVisualEffects` as vanilla holds it after the tick's update: one step per tick, wrapped
    /// at 216000 (the glow phases of the Faeling and the Deerclops' and bats' draws read it).
    pub time_for_visual_effects: f64,
    /// Version 5. `Main.GlobalTimeWrappedHourly` as vanilla holds it after the tick's update: the game time in seconds,
    /// wrapped at 3600 (a float, as vanilla keeps it).
    pub global_time_wrapped_hourly: f32,
    /// Version 7. The world flags of [`SNAP_EVENT_EXPERT`] and the others (bits 0-34).
    pub event_flags: u64,
    /// Version 7. `Main.cloudBGActive` (a float, as vanilla keeps it).
    pub cloud_bg_active: f32,
    /// Version 7. `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    /// Version 12. `Main.dayRate` as vanilla holds it after the tick's update (the clock's rate: 1 normally, more with the
    /// fast-forward and the sundial; the background's scroll and cloud steps read it).
    pub day_rate: i32,
    /// Version 32 (7e8-s2). `Main.mouseTextColor` as vanilla holds it after the tick's update: the cursor's colour pulse
    /// (`DoUpdate_AnimateCursorColors`, 190-255, one step per update). The CTG gems and the armour tints read it.
    pub mouse_text_color: u8,
    /// Version 38 (plan 69 L4 part 4, approved by the user 2026-12-11). `NPC.ShieldStrengthTowerSolar` as the server holds
    /// it (the pillar force field's strength; `MessageBuffer.cs` 3630 sends it as a uint16). Non-zero: the solar pillar's
    /// shield is up.
    pub shield_strength_tower_solar: u16,
    /// Version 38. `NPC.ShieldStrengthTowerVortex` (the vortex pillar's shield).
    pub shield_strength_tower_vortex: u16,
    /// Version 38. `NPC.ShieldStrengthTowerNebula` (the nebula pillar's shield).
    pub shield_strength_tower_nebula: u16,
    /// Version 38. `NPC.ShieldStrengthTowerStardust` (the stardust pillar's shield).
    pub shield_strength_tower_stardust: u16,
    /// Version 39 (plan 70 8c1 part 3, approved by the user 2026-12-11). `Main.SmartCursorShowing` after the tick's update
    /// (1 or 0): layer 2 (Smart Cursor Targets) draws the cursor only while it is set.
    pub smart_cursor_showing: u8,
    /// Version 39. `Main.SmartCursorX` and `SmartCursorY`, tile coordinates.
    pub smart_cursor_x: i32,
    pub smart_cursor_y: i32,
    /// Version 39. `SmartCursorHelper.LockedDesiredDirection` (a `Point?`): 1 when it has a value; then its X and Y offsets
    /// (each -1, 0 or 1 in the continuity path; an `i8` is enough). Zero when it has no value.
    pub locked_direction_set: u8,
    pub locked_direction_x: i8,
    pub locked_direction_y: i8,
    /// Version 41 (plan 70 8c2a, approved by the user 2026-12-12): `Main.vampireSeed` (1 or 0), a world flag read by the
    /// buff time code (`TryGetBuffTime`: the vampire seed's short buffs). It is world state, not a player field.
    pub vampire_seed: u8,
    /// Version 42 (plan 70 8c2b part 2, approved by the user 2026-12-12): `Main.worldSurface` and `Main.rockLayer` (doubles, as
    /// vanilla declares them). `bloodMoon` and `eclipse` were already carried (event bits 1 and 2).
    pub world_surface: f64,
    pub rock_layer: f64,
    /// Version 43 (plan 70 8c2c, decision 26, approved by the user 2026-12-12). `Main.maxRaining` (a float).
    pub max_raining: f32,
    /// Version 43. `Main.numClouds` (an int).
    pub num_clouds: i32,
    /// Version 43. `Sandstorm.Happening` (1 when set).
    pub sandstorm: u8,
    /// Version 43. `Main.IsItStorming` (`_shouldUseStormMusic`; 1 when set).
    pub storm: u8,
    /// Version 43. `PlayerSceneMetrics.BestOreType` (-1 when none) and `BestOrePosition` (tile x and y).
    pub best_ore_type: i32,
    pub best_ore_x: i32,
    pub best_ore_y: i32,
}

/// One `Lighting.AddLight` call (version 36): the tile cell and the colour, as vanilla's `AddLight(i, j, r, g, b)` takes them.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightRow {
    pub x: i32,
    pub y: i32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

/// One tick's snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub world: WorldSnap,
    /// Active entities, players first, then NPCs, projectiles, items, each in slot order.
    pub entities: Vec<EntitySnap>,
    /// The trail side table (version 4): one row per NPC of the types whose draw reads `oldPos`/`oldRot`, in slot order.
    pub trail_rows: Vec<TrailRow>,
    /// The points of [`Snapshot::trail_rows`], in row order.
    pub trail_points: Vec<TrailPoint>,
    /// The player side table (version 10): one row per active player, in slot order.
    pub players: Vec<PlayerSnap>,
    /// The light list (version 36): every `Lighting.AddLight` call of the tick, in call order (plan 69 7g6).
    pub lights: Vec<LightRow>,
    /// Whether the world part carries the visual clocks (version 5). `false` for a version 4 dump: its clocks are zero
    /// here and are not vanilla's.
    pub has_clocks: bool,
    /// The owner's item table (version 44): [`ITEM_TABLE_ROWS`] rows, or none in a dump that ends before it.
    pub items: Vec<ItemRow>,
    /// The owner's slot ([`ITEM_OWNER_NONE`] when no player is active). Meaningful only with [`Snapshot::items`].
    pub item_owner: u8,
    /// Version 49 (plan 70 8d2e part C): the open container of the item owner (none while closed).
    pub container: ContainerSection,
    /// Version 54 (plan 70 8d6e, decision 74): the crafting stations of the item owner (none at rest).
    pub stations: StationsSection,
    /// Version 55 (plan 70 "8e1 follow-up B", decision 94): the UI section (none at rest).
    pub ui: UiSection,
    /// Version 50 (plan 70 8d2f, decision 52): the blocked-slot pulse of the refusable slots (none while no pulse is active).
    pub pulse: PulseSection,
    /// Version 51 (plan 70 8d3d, decision 56): the per-tick client-effect section (empty at rest).
    pub client_fx: ClientFxSection,
}

/// The magic of a snapshot dump (`SIM_SNAPSHOT_DUMP`, written by the C# host each tick): 8 bytes, then the version
/// (u32), the row count (u32), the world part as its packed bytes and the rows as packed bytes, little-endian.
pub const DUMP_MAGIC: &[u8; 8] = b"TRSSNAP1";

/// Decode a snapshot dump. Fails on a wrong magic, an unknown version or a short file. Version 5 carries the visual clocks
/// in its world part; version 4 (no clocks) still reads, with `has_clocks` false. The trail side table follows the rows
/// (plan 69, 7c part 4): a u32 row count, a u32 point count, the packed [`TrailRow`]s and [`TrailPoint`]s. A dump that
/// ends at its rows (written before the table) reads with empty trails. Version 10: the player side table follows the
/// trail table: a u32 count and the packed [`PlayerSnap`]s (a dump that ends at its trail table reads with none).
pub fn decode_dump(bytes: &[u8]) -> Result<Snapshot, String> {
    let world_size = std::mem::size_of::<WorldSnap>();
    let row_size = std::mem::size_of::<EntitySnap>();
    if bytes.len() < 16 || &bytes[..8] != DUMP_MAGIC {
        return Err("not a snapshot dump (magic)".into());
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let has_clocks = version == SNAP_VERSION;
    if !has_clocks && version != SNAP_VERSION_NO_CLOCKS {
        return Err(format!("dump version {version}, this build reads {SNAP_VERSION} and {SNAP_VERSION_NO_CLOCKS}"));
    }
    let world_bytes = if has_clocks { world_size } else { WORLD_SNAP_V4_SIZE };
    let count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let rows_end = 16 + world_bytes + count * row_size;
    if bytes.len() < rows_end {
        return Err(format!("dump length {} does not match {count} rows", bytes.len()));
    }
    // SAFETY: the lengths were checked above, and both types are `repr(C, packed)` plain data (every bit pattern is a
    // valid value), read unaligned. A version 4 world part is copied into a zeroed world part (the clocks stay 0).
    let mut world_buf = [0u8; std::mem::size_of::<WorldSnap>()];
    world_buf[..world_bytes].copy_from_slice(&bytes[16..16 + world_bytes]);
    let world = unsafe { std::ptr::read_unaligned(world_buf.as_ptr() as *const WorldSnap) };
    let mut entities = Vec::with_capacity(count);
    for k in 0..count {
        let at = 16 + world_bytes + k * row_size;
        entities.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const EntitySnap) });
    }
    let (trail_rows, trail_points, (players, lights, items, item_owner, container, stations, ui, pulse, client_fx)) = if bytes.len() == rows_end {
        (Vec::new(), Vec::new(), (Vec::new(), Vec::new(), Vec::new(), ITEM_OWNER_NONE, ContainerSection::default(), StationsSection::none(), UiSection::none(), PulseSection::default(), ClientFxSection::default()))
    } else {
        decode_trails(&bytes[rows_end..])?
    };
    Ok(Snapshot { world, entities, trail_rows, trail_points, players, lights, has_clocks, items, item_owner, container, stations, ui, pulse, client_fx })
}

/// The trail side table at the end of a dump (see [`decode_dump`]): the counts, then the packed rows and points; then
/// the player side table when present.
fn decode_trails(bytes: &[u8]) -> Result<(Vec<TrailRow>, Vec<TrailPoint>, Tail), String> {
    let (row_size, point_size) = (std::mem::size_of::<TrailRow>(), std::mem::size_of::<TrailPoint>());
    if bytes.len() < 8 {
        return Err(format!("dump has {} bytes after the rows, not a trail table", bytes.len()));
    }
    let nrows = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let npoints = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let trail_end = 8 + nrows * row_size + npoints * point_size;
    if bytes.len() < trail_end {
        return Err(format!("trail table length {} does not match {nrows} rows and {npoints} points", bytes.len() - 8));
    }
    let tail = if bytes.len() == trail_end {
        (Vec::new(), Vec::new(), Vec::new(), ITEM_OWNER_NONE, ContainerSection::default(), StationsSection::none(), UiSection::none(), PulseSection::default(), ClientFxSection::default())
    } else {
        decode_players(&bytes[trail_end..])?
    };
    let mut rows = Vec::with_capacity(nrows);
    for k in 0..nrows {
        let at = 8 + k * row_size;
        // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
        rows.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const TrailRow) });
    }
    let base = 8 + nrows * row_size;
    let mut points = Vec::with_capacity(npoints);
    for k in 0..npoints {
        let at = base + k * point_size;
        // SAFETY: as above.
        points.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const TrailPoint) });
    }
    Ok((rows, points, tail))
}

/// The tail of a dump after the rows and trails: the players, the lights, the item table's rows and its owner.
type Tail = (Vec<PlayerSnap>, Vec<LightRow>, Vec<ItemRow>, u8, ContainerSection, StationsSection, UiSection, PulseSection, ClientFxSection);

/// The player side table at the end of a dump: a u32 count, then the packed rows; then (version 36) the light list: a
/// u32 count and the packed [`LightRow`]s; then (version 44) the item table: a u32 row count, the u8 owner and the packed
/// [`ItemRow`]s. A dump that ends at its player table reads with no lights and no items; one that ends at its lights reads
/// with no items.
fn decode_players(bytes: &[u8]) -> Result<Tail, String> {
    let size = std::mem::size_of::<PlayerSnap>();
    if bytes.len() < 4 {
        return Err(format!("dump has {} bytes after the trail table, not a player table", bytes.len()));
    }
    let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let players_end = 4 + n * size;
    if bytes.len() < players_end {
        return Err(format!("player table length {} does not match {n} rows", bytes.len() - 4));
    }
    // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
    let players = (0..n).map(|k| unsafe { std::ptr::read_unaligned(bytes[4 + k * size..].as_ptr() as *const PlayerSnap) }).collect();
    let (lights, rest) = decode_lights(&bytes[players_end..])?;
    let (items, owner, after) = decode_items(rest)?;
    let (container, after_container) = decode_container(after)?;
    let (stations, after_stations) = decode_stations(after_container)?;
    let (ui, after_ui) = decode_ui(after_stations)?;
    let (pulse, after_pulse) = decode_pulse(after_ui)?;
    let (client_fx, after_fx) = decode_client_fx(after_pulse)?;
    if !after_fx.is_empty() {
        return Err(format!("dump has {} bytes after the client-effect section", after_fx.len()));
    }
    Ok((players, lights, items, owner, container, stations, ui, pulse, client_fx))
}

/// The light table (version 36) at the head of `rest`: empty when `rest` is empty; else a u32 count and the rows. Returns
/// the lights and the bytes after them.
fn decode_lights(rest: &[u8]) -> Result<(Vec<LightRow>, &[u8]), String> {
    if rest.is_empty() {
        return Ok((Vec::new(), rest));
    }
    let lsize = std::mem::size_of::<LightRow>();
    if rest.len() < 4 {
        return Err(format!("dump has {} bytes after the player table, not a light table", rest.len()));
    }
    let nl = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
    let lights_end = 4 + nl * lsize;
    if rest.len() < lights_end {
        return Err(format!("light table length {} does not match {nl} rows", rest.len() - 4));
    }
    // SAFETY: as above.
    let lights = (0..nl).map(|k| unsafe { std::ptr::read_unaligned(rest[4 + k * lsize..].as_ptr() as *const LightRow) }).collect();
    Ok((lights, &rest[lights_end..]))
}

/// The item table (version 44) at the head of `rest`: empty with [`ITEM_OWNER_NONE`] when `rest` is empty; else a u32 row
/// count, the u8 owner, and the packed rows (the length must match).
fn decode_items(rest: &[u8]) -> Result<(Vec<ItemRow>, u8, &[u8]), String> {
    if rest.is_empty() {
        return Ok((Vec::new(), ITEM_OWNER_NONE, rest));
    }
    let rsize = std::mem::size_of::<ItemRow>();
    if rest.len() < 5 {
        return Err(format!("dump has {} bytes after the light table, not an item table", rest.len()));
    }
    let n = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
    let owner = rest[4];
    let end = 5 + n * rsize;
    if rest.len() < end {
        return Err(format!("item table length {} does not match {n} rows", rest.len() - 5));
    }
    // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
    let items = (0..n).map(|k| unsafe { std::ptr::read_unaligned(rest[5 + k * rsize..].as_ptr() as *const ItemRow) }).collect();
    Ok((items, owner, &rest[end..]))
}

/// The container section (version 49, header version 52) at the head of `rest`, after the item table: empty (closed, owner none)
/// when `rest` is empty; else the 11-byte [`ContainerHeader`], the packed [`ItemRow`]s and, only for a chest or a bank with rows,
/// the packed [`ContainerScalars`]. A shop has no scalars. The length must match exactly; a malformed header is an error.
fn decode_container(rest: &[u8]) -> Result<(ContainerSection, &[u8]), String> {
    if rest.is_empty() {
        return Ok((ContainerSection::closed(ITEM_OWNER_NONE, 0), rest));
    }
    if rest.len() < CONTAINER_HEADER_SIZE {
        return Err(format!("dump has {} bytes after the item table, not a container section", rest.len()));
    }
    // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
    let h = unsafe { std::ptr::read_unaligned(rest.as_ptr() as *const ContainerHeader) };
    let (n, owner, kind, bank, npc_shop) = ({ h.rows } as usize, h.owner, h.kind, h.bank, { h.npc_shop });
    if n > CONTAINER_ROWS {
        return Err(format!("container has {n} rows, more than {CONTAINER_ROWS}"));
    }
    if kind > CONTAINER_SHOP {
        return Err(format!("container kind {kind} is not one of 0 to 3"));
    }
    if (kind == CONTAINER_BANK && bank > 3) || (kind != CONTAINER_BANK && bank != 0) {
        return Err(format!("container bank {bank} with kind {kind}"));
    }
    if n > 0 && kind == CONTAINER_NONE {
        return Err(format!("container has {n} rows with nothing open"));
    }
    let rsize = std::mem::size_of::<ItemRow>();
    let ssize = std::mem::size_of::<ContainerScalars>();
    // Version 53: the bank coin totals are never negative; the shop's custom prices (with rows) use a mask of its rows only.
    let bank_coins = { h.bank_coins };
    if bank_coins.iter().any(|&c| c < 0) {
        return Err(format!("container bank coins {bank_coins:?} are negative"));
    }
    // Version 50: the section is followed by the pulse section, so the container takes only its own bytes.
    let has_scalars = n > 0 && kind != CONTAINER_SHOP;
    let has_custom = n > 0 && kind == CONTAINER_SHOP;
    let used = CONTAINER_HEADER_SIZE + n * rsize + if has_scalars { ssize } else { 0 } + if has_custom { SHOP_CUSTOM_SIZE } else { 0 };
    if rest.len() < used {
        return Err(format!("container length {} does not match {n} rows", rest.len() - CONTAINER_HEADER_SIZE));
    }
    let rows = (0..n)
        .map(|k| {
            let at = CONTAINER_HEADER_SIZE + k * rsize;
            // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
            unsafe { std::ptr::read_unaligned(rest[at..].as_ptr() as *const ItemRow) }
        })
        .collect();
    let scalars = has_scalars.then(|| {
        let at = CONTAINER_HEADER_SIZE + n * rsize;
        // SAFETY: as above.
        unsafe { std::ptr::read_unaligned(rest[at..].as_ptr() as *const ContainerScalars) }
    });
    let custom_prices = has_custom.then(|| {
        let at = CONTAINER_HEADER_SIZE + n * rsize;
        // SAFETY: as above (the length was checked against `used`, which includes the custom section).
        unsafe { std::ptr::read_unaligned(rest[at..].as_ptr() as *const ShopCustomPrices) }
    });
    if let Some(c) = custom_prices {
        let mask = { c.mask };
        if mask >> n != 0 {
            return Err(format!("shop custom price mask {mask:#x} names rows past {n}"));
        }
    }
    Ok((ContainerSection { owner, kind, bank, npc_shop, bank_coins, rows, scalars, custom_prices }, &rest[used..]))
}

/// Version 50 (plan 70 8d2f, decision 52): the pulse section at the head of `rest` (the bytes after the container section). Empty,
/// or a 0 flag, is no pulse; a 1 flag is followed by the [`PULSE_SLOTS`] pulse bytes. Returns the bytes after the section. A flag
/// other than 0 or 1, or a 1 flag with too few bytes, is an error.
fn decode_pulse(rest: &[u8]) -> Result<(PulseSection, &[u8]), String> {
    match rest.first() {
        None => Ok((PulseSection::default(), rest)),
        Some(0) => Ok((PulseSection::default(), &rest[PULSE_HEADER_SIZE..])),
        Some(1) if rest.len() >= PULSE_HEADER_SIZE + PULSE_SLOTS => {
            let mut times = [0u8; PULSE_SLOTS];
            times.copy_from_slice(&rest[PULSE_HEADER_SIZE..PULSE_HEADER_SIZE + PULSE_SLOTS]);
            Ok((PulseSection { times: Some(times) }, &rest[PULSE_HEADER_SIZE + PULSE_SLOTS..]))
        }
        _ => Err(format!(
            "pulse section of {} bytes (flag {:?}): expected 1 byte at rest or {} bytes with a pulse",
            rest.len(),
            rest.first(),
            PULSE_HEADER_SIZE + PULSE_SLOTS
        )),
    }
}

#[cfg(test)]
mod trail_tests {
    use super::*;

    #[test]
    fn a_trail_is_found_by_its_slot_and_its_length_comes_from_the_row() {
        let rows = [
            TrailRow { kind: SNAP_NPC, index: 4, type_: 677, len: 2 },
            TrailRow { kind: SNAP_NPC, index: 9, type_: 402, len: 3 },
            TrailRow { kind: SNAP_PROJECTILE, index: 4, type_: 34, len: 2 },
        ];
        let points: Vec<TrailPoint> = (0..7).map(|k| TrailPoint { x: k as f32, ..TrailPoint::default() }).collect();
        assert_eq!(trail_of(&rows, &points, 4).unwrap().iter().map(|p| p.x).collect::<Vec<_>>(), vec![0.0, 1.0]);
        assert_eq!(trail_of(&rows, &points, 9).unwrap().iter().map(|p| p.x).collect::<Vec<_>>(), vec![2.0, 3.0, 4.0]);
        assert!(trail_of(&rows, &points, 5).is_none());
        // A projectile row of the same slot is found by its kind only.
        assert_eq!(trail_of_kind(&rows, &points, SNAP_PROJECTILE, 4).unwrap().iter().map(|p| p.x).collect::<Vec<_>>(), vec![5.0, 6.0]);
        assert!(trail_of_kind(&rows, &points, SNAP_PROJECTILE, 9).is_none());
    }
}

#[cfg(test)]
mod dump_tests {
    use super::*;

    #[test]
    fn a_dump_decodes_to_its_rows_and_rejects_a_wrong_version() {
        let world = WorldSnap { tick: 7, time: 1.5, ..WorldSnap::default() };
        let row = EntitySnap { kind: SNAP_NPC, index: 4, frame: 3, frame_counter: 2.5, local_ai: [1.0, 0.0, 0.0, 0.0], hide: 1, color: [1, 2, 3, 4], ..EntitySnap::default() };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(world) });
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<EntitySnap, [u8; std::mem::size_of::<EntitySnap>()]>(row) });
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.world, world);
        assert_eq!(snap.entities, vec![row]);
        let mut old = bytes.clone();
        old[8] = 1;
        assert!(decode_dump(&old).is_err());
    }

    #[test]
    fn the_visual_clocks_are_carried_and_a_version_4_dump_still_reads_without_them() {
        // The v4 part, the two clocks, then the version 7 fields (event flags u64, two f32), then the version 12 day rate (i32),
        // the version 32 mouse text colour (u8), the version 38 pillar shield strengths (four u16), the version 39 smart
        // cursor outputs (u8, i32, i32, u8, i8, i8) the version 41 vampire seed (u8), the version 42 world surface and rock layer (two f64), and the version 43 weather, storm and
        // ore finder fields (f32, i32, u8, u8, then three i32).
        assert_eq!(std::mem::size_of::<WorldSnap>(), WORLD_SNAP_V4_SIZE + 8 + 4 + 8 + 4 + 4 + 4 + 1 + 4 * 2 + 1 + 4 + 4 + 3 + 1 + 8 + 8 + 4 + 4 + 1 + 1 + 4 * 3);
        let world = WorldSnap { tick: 9, time: 2.0, time_for_visual_effects: 215_999.0, global_time_wrapped_hourly: 1234.5, ..WorldSnap::default() };
        let world_bytes = unsafe { std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(world) };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&world_bytes);
        let snap = decode_dump(&bytes).unwrap();
        assert!(snap.has_clocks);
        assert_eq!(snap.world, world);
        // A version 4 dump is the same bytes without the two clocks, and reads with them absent.
        let mut v4 = Vec::new();
        v4.extend_from_slice(DUMP_MAGIC);
        v4.extend_from_slice(&SNAP_VERSION_NO_CLOCKS.to_le_bytes());
        v4.extend_from_slice(&0u32.to_le_bytes());
        v4.extend_from_slice(&world_bytes[..WORLD_SNAP_V4_SIZE]);
        let old = decode_dump(&v4).unwrap();
        assert!(!old.has_clocks);
        assert_eq!((old.world.tick, old.world.time), (9, 2.0));
        assert_eq!((old.world.time_for_visual_effects, old.world.global_time_wrapped_hourly), (0.0, 0.0));
        // Version 3 and below are still refused.
        v4[8] = 3;
        assert!(decode_dump(&v4).is_err());
    }

    #[test]
    fn a_dump_with_its_trail_table_reads_the_trail_of_each_row() {
        // The C# host writes the trail table after the rows: a u32 row count, a u32 point count, the packed rows and points.
        let row = EntitySnap { kind: SNAP_NPC, index: 4, type_: 677, ..EntitySnap::default() };
        let trail_row = TrailRow { kind: SNAP_NPC, index: 4, type_: 677, len: 2 };
        let points = [TrailPoint { x: 1.0, y: 2.0, rot: 0.5, dir: 0 }, TrailPoint { x: 3.0, y: 4.0, rot: -0.5, dir: 0 }];
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(WorldSnap::default()) });
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<EntitySnap, [u8; std::mem::size_of::<EntitySnap>()]>(row) });
        let without = bytes.clone();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<TrailRow, [u8; std::mem::size_of::<TrailRow>()]>(trail_row) });
        for p in points {
            bytes.extend_from_slice(unsafe { &std::mem::transmute::<TrailPoint, [u8; std::mem::size_of::<TrailPoint>()]>(p) });
        }
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.entities, vec![row]);
        assert_eq!(snap.trail_rows, vec![trail_row]);
        assert_eq!(snap.trail_points, points.to_vec());
        assert_eq!(trail_of(&snap.trail_rows, &snap.trail_points, 4).unwrap(), &points[..]);
        // A dump that ends at its rows reads with no trails; a table that does not match its counts is refused.
        let old = decode_dump(&without).unwrap();
        assert!(old.trail_rows.is_empty() && old.trail_points.is_empty());
        let mut short = bytes.clone();
        short.pop();
        assert!(decode_dump(&short).is_err());
        // Version 10: the player side table after the trail table.
        // Version 41: the buff slots, the breath and the mount's buff survive the round trip (the last slot is set).
        let mut buffs = BuffSlots::default();
        buffs.0[43] = 7;
        let player = PlayerSnap {
            index: 0,
            mounted_center: [10.0, 20.0],
            grav_dir: -1.0,
            string_color: 29,
            owned_counts: [1, 2, 0, 0],
            name_id: 3,
            stat_life_max_base: 400,
            ghost: 1,
            buff_type: buffs,
            breath: 150,
            mount_buff: -1,
            // Version 42: the hotbar, info accessory and builder fields survive the round trip.
            selected_item: 3,
            hide_info: [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            builder_acc_status: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3],
            acc_watch_time: 12.5,
            acc_third_eye_counter: 15,
            spectating: -1,
            can_death_spectate: 1,
            sign: -1,
            chest: 4,
            ..PlayerSnap::default()
        };
        let mut with_players = bytes.clone();
        with_players.extend_from_slice(&1u32.to_le_bytes());
        with_players.extend_from_slice(unsafe { &std::mem::transmute::<PlayerSnap, [u8; std::mem::size_of::<PlayerSnap>()]>(player) });
        let snap = decode_dump(&with_players).unwrap();
        assert_eq!(snap.players, vec![player]);
        assert_eq!(player_of(&snap.players, 0), Some(&player));
        assert!(player_of(&snap.players, 1).is_none());
        assert!(decode_dump(&bytes).unwrap().players.is_empty());
        with_players.pop();
        assert!(decode_dump(&with_players).is_err());
    }
}

#[cfg(test)]
mod v43_tests {
    use super::*;

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test's dump only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    #[test]
    fn version_43_groups_survive_the_dump_round_trip_with_non_zero_values() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(SNAP_EVENT_MASTER_MODE, 1 << 37);
        // One non-zero value in each new group: the weather and storm, the ore scan, the NPC rarity, damage and flags, and the
        // player's kill count, fishing, wire and builder bools and extraAccessory.
        let world = WorldSnap {
            max_raining: 0.75,
            num_clouds: 150,
            sandstorm: 1,
            storm: 1,
            best_ore_type: 7,
            best_ore_x: 100,
            best_ore_y: 200,
            event_flags: SNAP_EVENT_MASTER_MODE,
            ..WorldSnap::default()
        };
        let row = EntitySnap {
            kind: SNAP_NPC,
            index: 2,
            type_: 13,
            rarity: 3,
            npc_damage: 42,
            npc_flags: SNAP_NPC_FLAG_FRIENDLY | SNAP_NPC_FLAG_DONT_COUNT_ME,
            ..EntitySnap::default()
        };
        let player = PlayerSnap {
            index: 0,
            last_creature_hit: 5,
            last_creature_kill_count: 12,
            fish_bait_type: 2673,
            fish_final_level: 40,
            info_acc_mech_show_wires: 1,
            auto_paint: 1,
            auto_actuator: 1,
            unlocked_biome_torches: 1,
            extra_accessory: 1,
            ..PlayerSnap::default()
        };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend(raw(&world));
        bytes.extend(raw(&row));
        // An empty trail table (row and point counts), then the player table with one row.
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend(raw(&player));
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.world, world);
        assert_eq!(snap.entities, vec![row]);
        assert_eq!(snap.players, vec![player]);
        assert_eq!({ snap.world.max_raining }, 0.75);
        assert_eq!({ snap.entities[0].npc_flags }, 3);
        assert_eq!({ snap.players[0].fish_bait_type }, 2673);
    }
}

#[cfg(test)]
mod v44_tests {
    use super::*;

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test's dump only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    #[test]
    fn version_44_item_table_and_player_scalars_survive_the_dump_round_trip_with_non_zero_values() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(std::mem::size_of::<ItemRow>(), 268);
        assert_eq!(PLAYER_SNAP_OWNED_TYPES, [722, 970, 1098, 1123]);
        assert_eq!(ITEM_TABLE_ROWS, 191);
        // One non-zero row in each list: inventory 0, armour 1, dye 2, misc equips 3, misc dyes 4, trash 5, loadout 0's armour 6,
        // loadout 1's dye 9 and loadout 2's dye 11. The record's type and stack, a colour, and the extension slot is zero.
        let mut table = vec![ItemRow::default(); ITEM_TABLE_ROWS];
        let marks: [(u8, u8, i32, i32, [u8; 4]); 10] = [
            (0, 58, 3, 1, [1, 2, 3, 4]),
            (1, 19, 4, 1, [5, 6, 7, 8]),
            (2, 9, 5, 1, [9, 10, 11, 12]),
            (3, 4, 6, 1, [0, 0, 0, 0]),
            (4, 0, 7, 99, [0, 0, 0, 0]),
            (5, 0, 8, 1, [0, 0, 0, 0]),
            (6, 3, 9, 1, [0, 0, 0, 0]),
            (9, 1, 10, 3, [0, 0, 0, 0]),
            (11, 9, 11, 1, [255, 0, 0, 255]),
            (12, 0, 12, 2, [16, 32, 64, 128]),
        ];
        for (list, slot, type_, stack, color) in marks {
            // The row index of the (list, slot) pair: lists 0-5 are the first 100 rows; the loadout lists follow in order.
            let index = match list {
                0..=5 => [0usize, 59, 79, 89, 94, 99][list as usize] + slot as usize,
                12 => ITEM_TABLE_ROWS - 1,
                _ => 100 + ((list as usize - 6) / 2) * 30 + if list % 2 == 0 { slot as usize } else { 20 + slot as usize },
            };
            table[index] = ItemRow { list, slot, rec: ItemRecord { type_, stack, ..ItemRecord::new_item() }, color };
        }
        let player = PlayerSnap {
            index: 0,
            selected_hotbar: 2,
            selected_overridden: 1,
            potion_delay: 60,
            potion_delay_time: 1800,
            mana_potion_delay: 12,
            current_loadout_index: 2,
            any_to_spectate: 1,
            hotbar_count: [4, -1, 7, -1, -1, -1, -1, -1, -1, -1],
            hide_visible_accessory: [0, 1, 0, 0, 0, 0, 0, 0, 0, 1],
            channel: 1,
            hide_misc: 0b1_0100,
            super_cart: 0b10,
            owned_counts: [0, 0, 3, 4],
            ..PlayerSnap::default()
        };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend(raw(&WorldSnap::default()));
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend(raw(&player));
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&(ITEM_TABLE_ROWS as u32).to_le_bytes());
        bytes.push(0);
        for row in &table {
            bytes.extend(raw(row));
        }
        // Version 49 (header 52): a closed container (count 0, owner 0, kind none, bank 0, npc_shop 0) and no scalars.
        bytes.extend(raw(&ContainerHeader::default()));
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.items, table);
        assert_eq!(snap.item_owner, 0);
        assert_eq!(snap.players, vec![player]);
        assert_eq!({ snap.items[58].rec.type_ }, 3);
        assert_eq!({ snap.items[189].rec.type_ }, 11);
        // Version 48 (decision 33): the carried item row is the last row, list 12.
        assert_eq!(({ snap.items[190].list }, { snap.items[190].rec.type_ }), (ITEM_LIST_CARRIED, 12));
        // Version 48 (decision 33): the carried item row is the last row, list 12.
        assert_eq!(({ snap.items[190].list }, { snap.items[190].rec.type_ }), (ITEM_LIST_CARRIED, 12));
        assert_eq!({ snap.players[0].hotbar_count[1] }, -1);
        // Version 45 (decision 29): the channel survives the round trip.
        assert_eq!({ snap.players[0].channel }, 1);
        // Version 46 (decision 31): hideMisc bits 2 and 4 survive the round trip.
        assert_eq!({ snap.players[0].hide_misc }, 0b1_0100);
        // Version 47 (decision 32): the super cart bits survive the round trip (bit 1 only: enabled, not unlocked).
        assert_eq!({ snap.players[0].super_cart }, 0b10);
        assert_eq!({ snap.players[0].owned_counts[3] }, 4);
        assert_eq!({ snap.items[1].rec.type_ }, 0);
        // A dump that ends at its lights has no item table; one with a short table is an error.
        let mut ends_at_lights = bytes[..bytes.len() - (5 + ITEM_TABLE_ROWS * 268) - CONTAINER_HEADER_SIZE].to_vec();
        assert!(decode_dump(&ends_at_lights).unwrap().items.is_empty());
        ends_at_lights.push(0);
        assert!(decode_dump(&ends_at_lights).is_err());
    }

    /// A dump written by the C# host (`SIM_SNAPSHOT_DUMP`, with `SNAP_ITEM_FIXTURE=1` in the oracle): when `TRS_V44_DUMP` names it, its
    /// item table and player scalars read back with the fixture's values (the bow's count is its 100 arrows). Without the variable
    /// the test says so and passes.
    #[test]
    fn a_csharp_dump_with_the_item_fixture_reads_back_its_item_table() {
        let Ok(path) = std::env::var("TRS_V44_DUMP") else {
            eprintln!("skipped: TRS_V44_DUMP is not set");
            return;
        };
        let snap = decode_dump(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(snap.items.len(), ITEM_TABLE_ROWS);
        assert_eq!(snap.item_owner, 0);
        let filled = snap.items.iter().filter(|r| r.rec.type_ != 0).count();
        assert_eq!(filled, 11, "the fixture gives 11 rows: 5 inventory, 2 armour, 1 dye, 1 trash, 2 loadout");
        assert_eq!({ snap.items[3].rec.type_ }, 39, "the wooden bow in inventory slot 3");
        assert!(snap.items[0].rec.stack > 0);
        let owner = &snap.players[0];
        assert_eq!({ owner.hotbar_count[3] }, 100);
        assert_eq!({ owner.hotbar_count[0] }, -1);
        assert_eq!({ owner.owned_counts[2] }, 0);
    }

}

/// Set in [`TripleShared::middle`] while the middle slot holds a value the reader has not taken.
const TRIPLE_FRESH: u8 = 4;

/// The three slots and the one word both sides exchange: the middle slot's index, with [`TRIPLE_FRESH`]. The writer owns the
/// back slot and the reader the front slot; a swap of the word trades the caller's own slot for the middle one.
#[derive(Debug)]
struct TripleShared<T> {
    slots: [std::cell::UnsafeCell<T>; 3],
    middle: std::sync::atomic::AtomicU8,
}

// SAFETY: the back, middle and front indices are always a permutation of 0..3, and a slot is only reached through the index its
// side owns, so no slot is reached from two threads at once. The AcqRel swaps order the accesses across an exchange.
// `T: Sync` is needed because the reader half can be shared by reference.
unsafe impl<T: Send + Sync> Sync for TripleShared<T> {}

/// The writing half of a [`TripleBuffer`].
#[derive(Debug)]
pub struct TripleWriter<T> {
    shared: std::sync::Arc<TripleShared<T>>,
    back: u8,
}

impl<T> TripleWriter<T> {
    /// The slot the writer fills. After a publish it holds an older value, not an empty one.
    pub fn back_mut(&mut self) -> &mut T {
        // SAFETY: the back slot is the writer's alone, and `&mut self` makes this the only reference to it.
        unsafe { &mut *self.shared.slots[usize::from(self.back)].get() }
    }

    /// Publish the back slot: it becomes the middle; the old middle is the new back. Never waits.
    pub fn publish(&mut self) {
        let old = self.shared.middle.swap(self.back | TRIPLE_FRESH, std::sync::atomic::Ordering::AcqRel);
        self.back = old & !TRIPLE_FRESH;
    }
}

/// The reading half of a [`TripleBuffer`].
#[derive(Debug)]
pub struct TripleReader<T> {
    shared: std::sync::Arc<TripleShared<T>>,
    front: u8,
}

impl<T> TripleReader<T> {
    /// Take the latest published slot, if one was published since the last call (returns whether). Never waits.
    pub fn update(&mut self) -> bool {
        // Only the reader clears the bit, so a set bit stays set until the swap.
        if self.shared.middle.load(std::sync::atomic::Ordering::Relaxed) & TRIPLE_FRESH == 0 {
            return false;
        }
        let old = self.shared.middle.swap(self.front, std::sync::atomic::Ordering::AcqRel);
        self.front = old & !TRIPLE_FRESH;
        true
    }

    /// The slot taken last.
    pub fn get(&self) -> &T {
        // SAFETY: the front slot is the reader's alone; it changes hands only in `update`, which needs `&mut self`.
        unsafe { &*self.shared.slots[usize::from(self.front)].get() }
    }

    /// The slot taken last, to edit in place.
    pub fn get_mut(&mut self) -> &mut T {
        // SAFETY: as `get`, and `&mut self` makes this the only reference.
        unsafe { &mut *self.shared.slots[usize::from(self.front)].get() }
    }
}

/// A single-writer, single-reader triple buffer: the writer fills its back slot and publishes it; the reader takes the
/// latest published slot. Neither ever waits for the other or sees a half-written tick. The slot exchange is atomic (step 11a):
/// [`TripleBuffer::split`] gives the halves to two threads; kept whole, it serves one thread as before.
#[derive(Debug)]
pub struct TripleBuffer<T> {
    writer: TripleWriter<T>,
    reader: TripleReader<T>,
}

impl<T: Default> Default for TripleBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> TripleBuffer<T> {
    pub fn new() -> Self {
        let shared = std::sync::Arc::new(TripleShared { slots: Default::default(), middle: std::sync::atomic::AtomicU8::new(1) });
        TripleBuffer { writer: TripleWriter { shared: shared.clone(), back: 0 }, reader: TripleReader { shared, front: 2 } }
    }
}

impl<T> TripleBuffer<T> {
    /// The two halves, one for each thread.
    pub fn split(self) -> (TripleWriter<T>, TripleReader<T>) {
        (self.writer, self.reader)
    }

    /// See [`TripleWriter::back_mut`].
    pub fn back_mut(&mut self) -> &mut T {
        self.writer.back_mut()
    }

    /// See [`TripleWriter::publish`].
    pub fn publish(&mut self) {
        self.writer.publish();
    }

    /// The latest published slot (takes it from the middle when a newer one was published).
    pub fn read(&mut self) -> &T {
        self.reader.update();
        self.reader.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_gets_the_latest_whole_tick() {
        let mut b: TripleBuffer<Vec<u32>> = TripleBuffer::new();
        assert!(b.read().is_empty());
        *b.back_mut() = vec![1];
        b.publish();
        *b.back_mut() = vec![2, 2];
        // Not published yet: the reader still sees tick 1.
        assert_eq!(b.read(), &vec![1]);
        b.publish();
        *b.back_mut() = vec![3, 3, 3];
        b.publish();
        // Two publishes since the last read: the reader skips to the latest.
        assert_eq!(b.read(), &vec![3, 3, 3]);
        assert_eq!(b.read(), &vec![3, 3, 3]);
    }

    #[test]
    fn two_threads_never_share_a_slot_or_go_back() {
        const LAST: u64 = 50_000;
        let (mut w, mut r) = TripleBuffer::<Vec<u64>>::new().split();
        let writer = std::thread::spawn(move || {
            for k in 1..=LAST {
                let back = w.back_mut();
                back.clear();
                back.resize(16, k);
                w.publish();
            }
        });
        let mut seen = 0;
        while seen < LAST {
            if r.update() {
                let v = r.get();
                assert_eq!(v.len(), 16);
                assert!(v.iter().all(|x| *x == v[0]), "a half-written slot: {v:?}");
                assert!(v[0] > seen, "{} after {seen}", v[0]);
                seen = v[0];
            }
        }
        writer.join().unwrap();
        assert!(!r.update());
    }
}

#[cfg(test)]
mod v49_tests {
    use super::*;
    use crate::chest_store::{bank_key, ChestStore, FLAG_BANK};

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test's dump only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    /// A container of `n` rows: row k has type `base + k` and stack k + 1 (presence 1); the name is "Ab".
    fn fill(store: &mut ChestStore, key: i32, x: i32, y: i32, flags: u8, n: usize, base: i32) {
        let items: Vec<ItemRecord> = (0..n).map(|k| ItemRecord { type_: base + k as i32, stack: k as i32 + 1, ..ItemRecord::new_item() }).collect();
        let present = vec![1u8; n];
        store.assign(key, x, y, flags, &items, &present, &[b'A' as u16, b'b' as u16]).unwrap();
    }

    fn scalars() -> ContainerScalars {
        ContainerScalars { chest_x: 10, chest_y: 20, name_len: 0, name: [0; 20], disable_void_bag: 2, void_vault: 1, chest_stack: 1 << 5 }
    }

    #[test]
    fn version_49_layout_sizes_and_keys() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(std::mem::size_of::<ItemRow>(), 268);
        assert_eq!(std::mem::size_of::<ContainerScalars>(), 62);
        assert_eq!(CONTAINER_ROWS, 40);
        assert_eq!(CONTAINER_HEADER_SIZE, 43);
        assert_eq!(ITEM_LIST_CHEST, 13);
        assert_eq!(container_key(0, -1), None);
        assert_eq!(container_key(0, 7999), Some(7999));
        assert_eq!(container_key(0, 8000), None);
        // The banks: -2 piggy (bank 0), -5 void vault (bank 3), under the owner's bank keys.
        assert_eq!(container_key(3, -2), Some(bank_key(3, 0).unwrap()));
        assert_eq!(container_key(3, -5), Some(bank_key(3, 3).unwrap()));
        assert_eq!(container_key(255, -2), None);
    }

    #[test]
    fn a_world_chest_packs_its_rows_and_name_from_the_store() {
        let mut store = ChestStore::new();
        fill(&mut store, 5, 10, 20, 0, 40, 100);
        let colors: Vec<[u8; 4]> = (0..40).map(|k| [k as u8, 1, 2, 255]).collect();
        let section = pack_container(&store, 0, 5, 0, scalars(), &colors);
        assert_eq!(section.owner, 0);
        assert_eq!(section.rows.len(), CONTAINER_ROWS);
        assert_eq!(section.rows[3].list, ITEM_LIST_CHEST);
        assert_eq!(section.rows[3].slot, 3);
        assert_eq!({ section.rows[3].rec.type_ }, 103);
        assert_eq!(section.rows[3].color, [3, 1, 2, 255]);
        let sc = section.scalars.unwrap();
        assert_eq!(({ sc.name_len }, { sc.name[0] }, { sc.name[1] }), (2, b'A' as u16, b'b' as u16));
        assert_eq!(({ sc.chest_x }, { sc.disable_void_bag }, { sc.chest_stack }), (10, 2, 1 << 5));
    }

    #[test]
    fn a_bank_packs_from_its_bank_key_and_only_for_its_owner() {
        let mut store = ChestStore::new();
        // Owner 3, the safe (bank 1): the entry at the bank key, with the bank flag and no coordinates.
        fill(&mut store, bank_key(3, 1).unwrap(), 0, 0, FLAG_BANK, 40, 300);
        let section = pack_container(&store, 3, -3, 0, scalars(), &[]);
        assert_eq!(section.rows.len(), CONTAINER_ROWS);
        assert_eq!({ section.rows[39].rec.type_ }, 339);
        assert_eq!(section.rows[39].color, [0; 4], "no colours given: zero");
        // Another owner's safe is another key: nothing is packed.
        let other = pack_container(&store, 2, -3, 0, scalars(), &[]);
        assert!(other.rows.is_empty() && other.scalars.is_none());
        // The piggy bank of the same owner has no entry in this store.
        assert!(pack_container(&store, 3, -2, 0, scalars(), &[]).rows.is_empty());
    }

    #[test]
    fn a_closed_container_sends_nothing_extra() {
        let mut store = ChestStore::new();
        fill(&mut store, 5, 10, 20, 0, 40, 100);
        let closed = pack_container(&store, 0, -1, 0, scalars(), &[]);
        assert!(closed.rows.is_empty() && closed.scalars.is_none());
        // The section is the 11-byte header alone: the dump's tail for a closed container.
        let mut tail = Vec::new();
        tail.extend(raw(&ContainerHeader { rows: 0, owner: closed.owner, kind: 0, bank: 0, npc_shop: 0, bank_coins: [0; 4] }));
        let (decoded, rest) = decode_container(&tail).unwrap();
        assert!(decoded.rows.is_empty() && decoded.scalars.is_none() && rest.is_empty());
        assert_eq!(tail.len(), CONTAINER_HEADER_SIZE);
    }

    #[test]
    fn an_open_container_survives_the_dump_round_trip() {
        let mut store = ChestStore::new();
        fill(&mut store, 5, 10, 20, 0, 40, 100);
        let section = pack_container(&store, 0, 5, 0, scalars(), &[]);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend(raw(&WorldSnap::default()));
        for _ in 0..4 {
            bytes.extend_from_slice(&0u32.to_le_bytes()); // trail rows, trail points, players, lights
        }
        bytes.extend_from_slice(&0u32.to_le_bytes()); // items: none
        bytes.push(ITEM_OWNER_NONE);
        bytes.extend(raw(&ContainerHeader { rows: CONTAINER_ROWS as u32, owner: section.owner, kind: section.kind, bank: section.bank, npc_shop: section.npc_shop, bank_coins: [0; 4] }));
        for row in &section.rows {
            bytes.extend(raw(row));
        }
        bytes.extend(raw(section.scalars.as_ref().unwrap()));
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.container, section);
        // A dump with a short container is an error.
        let mut short = bytes.clone();
        short.pop();
        assert!(decode_dump(&short).is_err());
    }
}

#[cfg(test)]
mod v50_tests {
    use super::*;

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test's dump only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    /// A dump up to and including an empty container (11 bytes at rest), then `tail` (the pulse section bytes).
    fn dump_with_tail(tail: &[u8]) -> Vec<u8> {
        dump_with_stations(&StationsSection::none().encode(), tail)
    }

    /// A dump as [`dump_with_tail`], with the stations bytes `stations` before `tail`.
    fn dump_with_stations(stations: &[u8], tail: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend(raw(&WorldSnap::default()));
        for _ in 0..4 {
            bytes.extend_from_slice(&0u32.to_le_bytes()); // trail rows, trail points, players, lights
        }
        bytes.extend_from_slice(&0u32.to_le_bytes()); // items: none
        bytes.push(ITEM_OWNER_NONE);
        bytes.extend(raw(&ContainerHeader { rows: 0, owner: ITEM_OWNER_NONE, kind: 0, bank: 0, npc_shop: 0, bank_coins: [0; 4] })); // container: no rows
        bytes.extend_from_slice(stations);
        bytes.extend(UiSection::none().encode()); // version 56: the UI section, none at rest
        bytes.extend_from_slice(tail);
        bytes
    }

    fn pattern() -> [u8; PULSE_SLOTS] {
        let mut t = [0u8; PULSE_SLOTS];
        t[0] = 1; // time 0 of inventory slot 10
        t[12] = 40; // time 39 of inventory slot 22
        t[79] = 21; // time 20 of the last void-bag slot
        t
    }

    #[test]
    fn version_50_layout_sizes() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(PULSE_SLOTS, 80);
        assert_eq!(PULSE_INV_SLOTS, 40);
        assert_eq!(PULSE_HEADER_SIZE, 1);
    }

    #[test]
    fn pack_pulse_is_none_when_closed_or_short_and_keeps_the_bytes_otherwise() {
        assert_eq!(pack_pulse(&[0u8; PULSE_SLOTS]), PulseSection::default());
        assert_eq!(pack_pulse(&[]), PulseSection::default());
        assert_eq!(pack_pulse(&pattern()[..79]), PulseSection::default());
        assert_eq!(pack_pulse(&pattern()).times, Some(pattern()));
    }

    #[test]
    fn a_dump_without_a_pulse_section_or_with_a_zero_flag_has_none() {
        assert_eq!(decode_dump(&dump_with_tail(&[])).unwrap().pulse, PulseSection::default());
        assert_eq!(decode_dump(&dump_with_tail(&[0])).unwrap().pulse, PulseSection::default());
    }

    #[test]
    fn an_active_pulse_survives_the_dump_round_trip() {
        let mut tail = vec![1u8];
        tail.extend_from_slice(&pattern());
        let snap = decode_dump(&dump_with_tail(&tail)).unwrap();
        assert_eq!(snap.pulse.times, Some(pattern()));
        assert_eq!(snap.container, ContainerSection::closed(ITEM_OWNER_NONE, 0));
    }

    #[test]
    fn a_malformed_pulse_section_is_an_error() {
        // A flag of 1 with 79 bytes, a flag of 2, and a flag of 0 with bytes after it.
        let mut short = vec![1u8];
        short.extend_from_slice(&pattern()[..79]);
        assert!(decode_dump(&dump_with_tail(&short)).is_err());
        assert!(decode_dump(&dump_with_tail(&[2])).is_err());
        assert!(decode_dump(&dump_with_tail(&[0, 0])).is_err());
    }
}

#[cfg(test)]
mod v51_tests {
    use super::*;
    use crate::sim::effect::{CLIENT_EFFECT_KINDS, FX_PLAYER};
    use crate::sim::Sim;

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test's dump only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    /// A dump up to and including the empty container and a 0 pulse flag, then `fx` (the client-effect section bytes).
    fn dump_with(fx: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend(raw(&WorldSnap::default()));
        for _ in 0..4 {
            bytes.extend_from_slice(&0u32.to_le_bytes()); // trail rows, trail points, players, lights
        }
        bytes.extend_from_slice(&0u32.to_le_bytes()); // items: none
        bytes.push(ITEM_OWNER_NONE);
        bytes.extend(raw(&ContainerHeader { rows: 0, owner: ITEM_OWNER_NONE, kind: 0, bank: 0, npc_shop: 0, bank_coins: [0; 4] })); // container: no rows
        bytes.extend_from_slice(&StationsSection::none().encode()); // version 54: stations, none at rest
        bytes.extend(UiSection::none().encode()); // version 56: the UI section, none at rest
        bytes.push(0); // pulse: flag 0
        bytes.extend_from_slice(fx);
        bytes
    }

    fn fx_row(kind: u16, k: i32) -> Effect {
        Effect { tick: 3, source: FX_PLAYER, entity: 5, kind, ints: [k, 1, 72, 2, 0, 0, 0, 0], floats: [0.0; 16] }
    }

    #[test]
    fn version_51_layout_and_the_kind_table() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(CLIENT_FX_MAX, 32);
        assert_eq!(CLIENT_FX_HEADER_SIZE, 4);
        assert_eq!(EFFECT_ROW_BYTES, 107);
        assert_eq!(std::mem::size_of::<Effect>(), 107);
        assert_eq!(CLIENT_EFFECT_KINDS, &[24u16, 25u16]);
    }

    #[test]
    fn pack_keeps_the_first_rows_and_counts_the_rest_as_dropped() {
        let rows: Vec<Effect> = (0..40).map(|k| fx_row(24, k)).collect();
        let s = pack_client_fx(&rows, 2);
        assert_eq!(s.rows.len(), CLIENT_FX_MAX);
        assert_eq!(s.dropped, 2 + 8);
        assert_eq!({ s.rows[31].ints[0] }, 31);
        assert_eq!(pack_client_fx(&[], 0), ClientFxSection::default());
    }

    #[test]
    fn an_effect_row_survives_the_wire_and_the_dump() {
        let sec = pack_client_fx(&[fx_row(24, 1), fx_row(24, -2)], 7);
        assert_eq!(encode_client_fx(&sec).len(), CLIENT_FX_HEADER_SIZE + 2 * EFFECT_ROW_BYTES);
        let snap = decode_dump(&dump_with(&encode_client_fx(&sec))).unwrap();
        assert_eq!(snap.client_fx, sec);
        assert_eq!(snap.client_fx.dropped, 7);
    }

    #[test]
    fn at_rest_and_absent_sections_have_no_rows() {
        assert_eq!(decode_dump(&dump_with(&[0, 0, 0, 0])).unwrap().client_fx, ClientFxSection::default());
        assert_eq!(decode_dump(&dump_with(&[])).unwrap().client_fx, ClientFxSection::default());
    }

    #[test]
    fn a_malformed_client_effect_section_is_an_error() {
        // 33 rows: more than the capacity.
        let mut over = vec![33, 0, 0, 0];
        over.extend(vec![0u8; 33 * EFFECT_ROW_BYTES]);
        assert!(decode_dump(&dump_with(&over)).is_err());
        // Two rows announced, one given.
        let mut short = vec![2, 0, 0, 0];
        short.extend(vec![0u8; EFFECT_ROW_BYTES]);
        assert!(decode_dump(&dump_with(&short)).is_err());
        // Bytes after the section.
        assert!(decode_dump(&dump_with(&[0, 0, 0, 0, 9])).is_err());
        // Shorter than the header.
        assert!(decode_dump(&dump_with(&[1, 0])).is_err());
    }

    #[test]
    fn the_sim_copies_only_the_client_kinds_and_clears_each_tick() {
        let mut s = Sim::new();
        s.begin_tick(1);
        s.push_effect(fx_row(24, 1));
        s.push_effect(fx_row(20, 2));
        assert_eq!(s.client_fx.len(), 1, "kind 20 is not a client kind");
        assert_eq!(s.effects.len(), 2, "the host queue keeps every effect");
        for k in 0..40 {
            s.push_effect(fx_row(24, 100 + k));
        }
        assert_eq!(s.client_fx.len(), CLIENT_FX_MAX);
        assert_eq!(s.client_fx_dropped, 9, "1 + 40 client rows, 32 kept");
        let sec = pack_client_fx(&s.client_fx, s.client_fx_dropped);
        assert_eq!((sec.rows.len(), sec.dropped), (32, 9));
        s.begin_tick(2);
        assert!(s.client_fx.is_empty());
        assert_eq!(s.client_fx_dropped, 0);
        assert_eq!(pack_client_fx(&s.client_fx, s.client_fx_dropped), ClientFxSection::default());
    }
}

#[cfg(test)]
mod v52_tests {
    use super::*;
    use crate::chest_store::{bank_key, ChestStore, FLAG_BANK};

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    fn fill(store: &mut ChestStore, key: i32, x: i32, y: i32, flags: u8, n: usize, base: i32) {
        let items: Vec<ItemRecord> = (0..n).map(|k| ItemRecord { type_: base + k as i32, stack: k as i32 + 1, ..ItemRecord::new_item() }).collect();
        let present = vec![1u8; n];
        store.assign(key, x, y, flags, &items, &present, &[b'A' as u16, b'b' as u16]).unwrap();
    }

    fn scalars() -> ContainerScalars {
        ContainerScalars { chest_x: 10, chest_y: 20, name_len: 0, name: [0; 20], disable_void_bag: 2, void_vault: 1, chest_stack: 1 << 5 }
    }

    fn shop_rows(n: usize) -> Vec<ItemRow> {
        (0..n)
            .map(|k| ItemRow { list: 0, slot: 0, rec: ItemRecord { type_: 900 + k as i32, stack: 1, ..ItemRecord::new_item() }, color: [1, 2, 3, 255] })
            .collect()
    }

    /// The section's bytes as the dump writes them: the 43-byte header, the rows, then the scalars (chest, bank) or the custom
    /// prices (shop) when the section has them.
    fn section_bytes(sec: &ContainerSection) -> Vec<u8> {
        let mut out = raw(&ContainerHeader {
            rows: sec.rows.len() as u32,
            owner: sec.owner,
            kind: sec.kind,
            bank: sec.bank,
            npc_shop: sec.npc_shop,
            bank_coins: sec.bank_coins,
        });
        for row in &sec.rows {
            out.extend(raw(row));
        }
        if let Some(sc) = &sec.scalars {
            out.extend(raw(sc));
        }
        if let Some(c) = &sec.custom_prices {
            out.extend(raw(c));
        }
        out
    }

    #[test]
    fn the_header_is_eleven_bytes_and_the_kinds_are_fixed() {
        assert_eq!(std::mem::size_of::<ContainerHeader>(), 43);
        assert_eq!(CONTAINER_HEADER_SIZE, 43);
        assert_eq!((CONTAINER_NONE, CONTAINER_CHEST, CONTAINER_BANK, CONTAINER_SHOP), (0, 1, 2, 3));
    }

    #[test]
    fn the_kind_and_bank_follow_player_chest() {
        assert_eq!(container_kind(0, -1), (CONTAINER_NONE, 0));
        assert_eq!(container_kind(0, 5), (CONTAINER_CHEST, 0));
        assert_eq!(container_kind(0, 8000), (CONTAINER_NONE, 0));
        assert_eq!(container_kind(0, -2), (CONTAINER_BANK, 0), "piggy");
        assert_eq!(container_kind(0, -3), (CONTAINER_BANK, 1), "safe");
        assert_eq!(container_kind(0, -4), (CONTAINER_BANK, 2), "defender's forge");
        assert_eq!(container_kind(0, -5), (CONTAINER_BANK, 3), "void vault");
        assert_eq!(container_kind(255, -2), (CONTAINER_NONE, 0), "no owner, no bank");
    }

    #[test]
    fn a_world_chest_round_trips_with_its_scalars() {
        let mut store = ChestStore::new();
        fill(&mut store, 5, 10, 20, 0, 40, 100);
        let sec = pack_container(&store, 0, 5, 7, scalars(), &[[9, 9, 9, 255]; 40]);
        assert_eq!((sec.kind, sec.bank, sec.npc_shop), (CONTAINER_CHEST, 0, 7));
        assert_eq!(sec.rows.len(), 40);
        let bytes = section_bytes(&sec);
        assert_eq!(bytes.len(), CONTAINER_HEADER_SIZE + 40 * std::mem::size_of::<ItemRow>() + 62);
        let (back, rest) = decode_container(&bytes).unwrap();
        assert!(rest.is_empty());
        assert_eq!(back, sec);
    }

    #[test]
    fn a_bank_round_trips_its_rows_from_the_bank_key() {
        let mut store = ChestStore::new();
        fill(&mut store, bank_key(3, 1).unwrap(), 0, 0, FLAG_BANK, 40, 300);
        let sec = pack_container(&store, 3, -3, 0, scalars(), &[]);
        assert_eq!((sec.kind, sec.bank), (CONTAINER_BANK, 1));
        assert_eq!(sec.rows.len(), 40);
        let bytes = section_bytes(&sec);
        let (back, rest) = decode_container(&bytes).unwrap();
        assert!(rest.is_empty());
        assert_eq!(back, sec);
        // The piggy bank of the same owner has no rows, but its kind is still the bank.
        let empty = pack_container(&store, 3, -2, 0, scalars(), &[]);
        assert_eq!((empty.kind, empty.bank, empty.rows.len(), empty.scalars.is_none()), (CONTAINER_BANK, 0, 0, true));
    }

    #[test]
    fn a_shop_round_trips_its_rows_and_has_no_scalars() {
        let sec = pack_shop(2, 4, &shop_rows(40), ShopCustomPrices::none());
        assert_eq!((sec.kind, sec.bank, sec.npc_shop), (CONTAINER_SHOP, 0, 4));
        assert!(sec.scalars.is_none());
        assert_eq!(sec.rows[11].list, ITEM_LIST_CHEST);
        assert_eq!(sec.rows[11].slot, 11);
        let bytes = section_bytes(&sec);
        assert_eq!(bytes.len(), CONTAINER_HEADER_SIZE + 40 * std::mem::size_of::<ItemRow>() + SHOP_CUSTOM_SIZE, "no scalars after a shop's rows; the custom prices follow");
        let (back, rest) = decode_container(&bytes).unwrap();
        assert!(rest.is_empty());
        assert_eq!(back, sec);
        // More than 40 managed rows are cut to the section's 40.
        assert_eq!(pack_shop(2, 4, &shop_rows(45), ShopCustomPrices::none()).rows.len(), CONTAINER_ROWS);
    }

    #[test]
    fn the_header_at_rest_carries_npc_shop_with_nothing_open() {
        let store = ChestStore::new();
        let closed = pack_open(&store, 1, -1, 0, scalars(), &[], &[], ShopCustomPrices::none());
        assert_eq!(section_bytes(&closed), raw(&ContainerHeader { rows: 0, owner: 1, kind: 0, bank: 0, npc_shop: 0, bank_coins: [0; 4] }));
        // npcShop alone (a shop index, with no shop rows) is a shop with zero rows: the header carries the index.
        let shop = pack_open(&store, 1, -1, 9, scalars(), &[], &[], ShopCustomPrices::none());
        assert_eq!((shop.kind, shop.npc_shop, shop.rows.len()), (CONTAINER_SHOP, 9, 0));
        let bytes = section_bytes(&closed);
        let (back, rest) = decode_container(&bytes).unwrap();
        assert!(rest.is_empty());
        assert_eq!(back, ContainerSection::closed(1, 0));
        assert_eq!(bytes.len(), CONTAINER_HEADER_SIZE);
    }

    #[test]
    fn pack_open_picks_the_shop_only_when_no_chest_is_open() {
        let mut store = ChestStore::new();
        fill(&mut store, 5, 10, 20, 0, 40, 100);
        let rows = shop_rows(40);
        let shop = pack_open(&store, 0, -1, 3, scalars(), &[], &rows, ShopCustomPrices::none());
        assert_eq!((shop.kind, shop.rows[0].rec.type_), (CONTAINER_SHOP, 900));
        // A chest open: the chest wins, the shop rows are not used, npcShop still rides in the header.
        let chest = pack_open(&store, 0, 5, 3, scalars(), &[], &rows, ShopCustomPrices::none());
        assert_eq!((chest.kind, chest.npc_shop), (CONTAINER_CHEST, 3));
        assert_eq!({ chest.rows[0].rec.type_ }, 100);
        // No shop open: npcShop 0 and nothing to show.
        assert_eq!(pack_open(&store, 0, -1, 0, scalars(), &[], &rows, ShopCustomPrices::none()).kind, CONTAINER_NONE);
    }

    #[test]
    fn malformed_containers_are_rejected() {
        let sec = pack_shop(0, 1, &shop_rows(2), ShopCustomPrices::none());
        let good = section_bytes(&sec);
        assert!(decode_container(&good).is_ok());
        // Byte 5 is the kind, byte 6 the bank (the header's layout: rows 0-3, owner 4, kind 5, bank 6, npc_shop 7-10).
        let mut bad_kind = good.clone();
        bad_kind[5] = 4;
        assert!(decode_container(&bad_kind).is_err(), "kind 4 is not a container");
        let mut bank_out_of_range = good.clone();
        bank_out_of_range[5] = CONTAINER_BANK;
        bank_out_of_range[6] = 4;
        assert!(decode_container(&bank_out_of_range).is_err(), "bank 4 does not exist");
        let mut bank_on_shop = good.clone();
        bank_on_shop[6] = 1;
        assert!(decode_container(&bank_on_shop).is_err(), "a bank index with a shop kind");
        let mut rows_with_nothing = good.clone();
        rows_with_nothing[5] = CONTAINER_NONE;
        assert!(decode_container(&rows_with_nothing).is_err(), "rows with nothing open");
        let short = &good[..good.len() - 1];
        assert!(decode_container(short).is_err(), "a short shop section");
        let mut too_many = good.clone();
        too_many[..4].copy_from_slice(&41u32.to_le_bytes());
        assert!(decode_container(&too_many).is_err(), "41 rows");
    }
}

/// Version 53 (plan 70 8d5d, decision 68): the bank coin totals in the header and the shop's custom prices after its rows.
#[cfg(test)]
mod v53_tests {
    use super::*;
    use crate::chest_store::{bank_key, ChestStore, FLAG_BANK};

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a packed plain-data value read as its bytes, for the test only.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    fn coin(t: i32, stack: i32) -> ItemRecord {
        ItemRecord { type_: t, stack, ..ItemRecord::new_item() }
    }

    /// Fills the owner's bank `bank` with `items` (rows past them are absent).
    fn fill_bank(store: &mut ChestStore, owner: i32, bank: i32, items: &[ItemRecord]) {
        let mut all = vec![ItemRecord::new_item(); CONTAINER_ROWS];
        let mut present = vec![0u8; CONTAINER_ROWS];
        for (k, it) in items.iter().enumerate() {
            all[k] = *it;
            present[k] = 1;
        }
        store.assign(bank_key(owner, bank).unwrap(), 0, 0, FLAG_BANK, &all, &present, &[b'A' as u16]).unwrap();
    }

    fn shop_rows(n: usize) -> Vec<ItemRow> {
        (0..n).map(|k| ItemRow { list: 0, slot: 0, rec: ItemRecord { type_: 900 + k as i32, stack: 1, ..ItemRecord::new_item() }, color: [0; 4] }).collect()
    }

    /// The section's bytes as the dump writes them (as `v52_tests`): the header, the rows, then scalars or custom prices.
    fn section_bytes(sec: &ContainerSection) -> Vec<u8> {
        let mut out = raw(&ContainerHeader {
            rows: sec.rows.len() as u32,
            owner: sec.owner,
            kind: sec.kind,
            bank: sec.bank,
            npc_shop: sec.npc_shop,
            bank_coins: sec.bank_coins,
        });
        for row in &sec.rows {
            out.extend(raw(row));
        }
        if let Some(sc) = &sec.scalars {
            out.extend(raw(sc));
        }
        if let Some(c) = &sec.custom_prices {
            out.extend(raw(c));
        }
        out
    }

    fn custom(mask: u64, prices: &[(usize, i32)]) -> ShopCustomPrices {
        let mut c = ShopCustomPrices::none();
        c.mask = mask;
        for &(k, p) in prices {
            c.prices[k] = p;
        }
        c
    }

    #[test]
    fn the_sizes_are_the_v53_layout() {
        assert_eq!(SNAP_VERSION, 60);
        assert_eq!(CONTAINER_HEADER_SIZE, 43);
        assert_eq!(std::mem::size_of::<ShopCustomPrices>(), SHOP_CUSTOM_SIZE);
        assert_eq!(SHOP_CUSTOM_SIZE, 168);
        assert_eq!(std::mem::size_of::<ContainerHeader>(), 43);
    }

    #[test]
    fn bank_coin_totals_sum_each_bank_with_coins_counted_as_vanilla() {
        let mut store = ChestStore::default();
        // Piggy: one platinum and five copper (no other coins): 1_000_005. Safe: two gold (20_000). Forge: none. Void vault: a
        // coin in a row that is not present (not counted), and a non-coin item (not counted).
        fill_bank(&mut store, 3, 0, &[coin(74, 1), coin(71, 5)]);
        fill_bank(&mut store, 3, 1, &[coin(73, 2)]);
        let mut vault = vec![ItemRecord::new_item(); CONTAINER_ROWS];
        vault[0] = coin(74, 9);
        vault[1] = coin(1, 4);
        let mut present = vec![0u8; CONTAINER_ROWS];
        present[1] = 1;
        store.assign(bank_key(3, 3).unwrap(), 0, 0, FLAG_BANK, &vault, &present, &[b'A' as u16]).unwrap();
        assert_eq!(bank_coin_totals(&store, 3), [1_000_005, 20_000, 0, 0]);
        assert_eq!(bank_coin_totals(&store, 4), [0; 4], "another owner has no banks");
    }

    #[test]
    fn the_totals_ride_with_an_open_container_and_are_zero_when_closed() {
        let mut store = ChestStore::default();
        fill_bank(&mut store, 0, 0, &[coin(71, 7)]);
        fill_bank(&mut store, 0, 2, &[coin(72, 3)]);
        let scalars = ContainerScalars { chest_x: 0, chest_y: 0, name_len: 0, name: [0; 20], disable_void_bag: 0, void_vault: 0, chest_stack: 0 };
        let closed = pack_open(&store, 0, -1, 0, scalars, &[], &[], ShopCustomPrices::none());
        assert_eq!(closed.bank_coins, [0; 4], "nothing open: zeros");
        let piggy = pack_open(&store, 0, -2, 0, scalars, &[], &[], ShopCustomPrices::none());
        assert_eq!(piggy.bank_coins, [7, 0, 300, 0], "a bank open: all four totals");
        let shop = pack_open(&store, 0, -1, 5, scalars, &[], &shop_rows(2), ShopCustomPrices::none());
        assert_eq!(shop.bank_coins, [7, 0, 300, 0], "the shop open: all four totals");
    }

    #[test]
    fn a_shop_carries_its_custom_prices_with_rows_and_the_mask_is_cut_to_them() {
        let sec = pack_shop(2, 4, &shop_rows(3), custom(0b101 | (1 << 9), &[(0, 11), (2, 33), (9, 99)]));
        assert_eq!(sec.custom_prices.map(|c| c.mask), Some(0b101), "bit 9 is past the 3 rows");
        let c = sec.custom_prices.unwrap();
        assert_eq!((c.price(0), c.price(1), c.price(2)), (Some(11), None, Some(33)));
        assert!(pack_shop(2, 4, &[], custom(1, &[(0, 5)])).custom_prices.is_none(), "no rows, no section");
    }

    #[test]
    fn the_shop_section_round_trips_through_the_dump_bytes() {
        let sec = pack_shop(2, 4, &shop_rows(5), custom(0b10010, &[(1, -7), (4, 1_000)]));
        let mut bytes = section_bytes(&sec);
        assert_eq!(bytes.len(), CONTAINER_HEADER_SIZE + 5 * std::mem::size_of::<ItemRow>() + SHOP_CUSTOM_SIZE);
        bytes.extend_from_slice(&[0xAB, 0xCD]); // the pulse section follows
        let (back, rest) = decode_container(&bytes).unwrap();
        assert_eq!(back, sec);
        assert_eq!(rest, &[0xAB, 0xCD]);
        // A chest carries no custom prices and the bank totals survive the round trip too.
        let mut store = ChestStore::default();
        fill_bank(&mut store, 0, 1, &[coin(74, 2)]);
        let scalars = ContainerScalars { chest_x: 1, chest_y: 2, name_len: 0, name: [0; 20], disable_void_bag: 0, void_vault: 0, chest_stack: 0 };
        let mut store2 = ChestStore::default();
        store2.assign(5, 0, 0, 0, &vec![coin(71, 1); CONTAINER_ROWS], &vec![1u8; CONTAINER_ROWS], &[b'A' as u16]).unwrap();
        let chest = pack_open(&store2, 0, 5, 0, scalars, &[], &[], ShopCustomPrices::none());
        let (cback, _) = decode_container(&section_bytes(&chest)).unwrap();
        assert_eq!(cback, chest);
        assert!(cback.custom_prices.is_none());
        let bank = pack_open(&store, 0, -3, 0, scalars, &[], &[], ShopCustomPrices::none());
        assert_eq!(bank.bank_coins[1], 2_000_000);
        assert_eq!(decode_container(&section_bytes(&bank)).unwrap().0, bank);
    }

    #[test]
    fn malformed_v53_sections_are_rejected() {
        let sec = pack_shop(0, 1, &shop_rows(2), custom(0b11, &[(0, 1)]));
        let good = section_bytes(&sec);
        // Negative bank coins (bytes 11-18 are bank 0's total).
        let mut negative = good.clone();
        negative[11..19].copy_from_slice(&(-1i64).to_le_bytes());
        assert!(decode_container(&negative).is_err(), "a negative bank total");
        // A mask bit past the rows (the mask is the first 8 bytes after the rows).
        let mut past = good.clone();
        let at = CONTAINER_HEADER_SIZE + 2 * std::mem::size_of::<ItemRow>();
        past[at..at + 8].copy_from_slice(&(1u64 << 2).to_le_bytes());
        assert!(decode_container(&past).is_err(), "a custom price past the rows");
        // A short custom section.
        assert!(decode_container(&good[..good.len() - 1]).is_err(), "a short shop section");
        // A zero-row shop carries no custom section: the bytes end at the header.
        let empty = pack_shop(0, 1, &[], ShopCustomPrices::none());
        assert_eq!(section_bytes(&empty).len(), CONTAINER_HEADER_SIZE);
        assert_eq!(decode_container(&section_bytes(&empty)).unwrap().0, empty);
    }
}

#[cfg(test)]
mod stations_tests {
    use super::*;
    use crate::item::recipe_table::RECIPE_ROWS;

    fn raw<T: Copy>(v: &T) -> Vec<u8> {
        // SAFETY: a plain-data test record, read as its bytes.
        unsafe { std::slice::from_raw_parts(v as *const T as *const u8, std::mem::size_of::<T>()).to_vec() }
    }

    /// A dump of the closed state (no rows, no items, an empty container) with the stations bytes `stations` and the tail `tail`.
    fn dump_of(stations: &[u8], tail: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend(raw(&WorldSnap::default()));
        for _ in 0..4 {
            bytes.extend_from_slice(&0u32.to_le_bytes());
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.push(ITEM_OWNER_NONE);
        bytes.extend(raw(&ContainerHeader { rows: 0, owner: ITEM_OWNER_NONE, kind: 0, bank: 0, npc_shop: 0, bank_coins: [0; 4] }));
        bytes.extend_from_slice(stations);
        bytes.extend(UiSection::none().encode()); // version 56: the UI section, none at rest
        bytes.extend_from_slice(tail);
        bytes
    }

    fn adj(tiles: &[i32]) -> Vec<u8> {
        let mut v = vec![0u8; 700];
        for &t in tiles {
            v[t as usize] = 1;
        }
        v
    }

    #[test]
    fn station_tiles_are_the_distinct_recipe_stations_in_order() {
        let mut want: Vec<i32> = RECIPE_ROWS.iter().map(|r| r.station).filter(|&s| s >= 0).collect();
        want.sort_unstable();
        want.dedup();
        assert_eq!(want, STATION_TILES.to_vec());
    }

    #[test]
    fn a_station_is_set_by_its_tile_and_a_tile_no_recipe_names_is_never_set() {
        let s = pack_stations(0, STATION_FLAG_WATER | STATION_FLAG_MECHDUSA, &adj(&[18, 622, 19]));
        assert!(s.adj_tile(18) && s.adj_tile(622));
        assert!(!s.adj_tile(19) && !s.adj_tile(17), "19 is not a station; 17 is one but not set");
        assert_eq!((s.owner, s.flags), (0, STATION_FLAG_WATER | STATION_FLAG_MECHDUSA));
        assert_eq!(s.tiles.count_ones(), 2);
    }

    #[test]
    fn no_owner_packs_none_and_the_flags_are_cut_to_four_bits() {
        assert_eq!(pack_stations(ITEM_OWNER_NONE, 0xff, &adj(&[18])), StationsSection::none());
        assert_eq!(pack_stations(2, 0xff, &[]).flags, 0x0f);
    }

    #[test]
    fn the_section_round_trips_through_its_bytes_and_a_dump() {
        let s = pack_stations(1, STATION_FLAG_LAVA | STATION_FLAG_HONEY, &adj(&[13, 308]));
        assert_eq!(decode_stations(&s.encode()).unwrap(), (s, &[][..]));
        let snap = decode_dump(&dump_of(&s.encode(), &[])).unwrap();
        assert_eq!(snap.stations, s);
        assert!(snap.pulse.times.is_none());
        // At rest (the none section, as the host writes it) reads as none.
        assert_eq!(decode_dump(&dump_of(&StationsSection::none().encode(), &[])).unwrap().stations, StationsSection::none());
    }

    #[test]
    fn malformed_stations_are_errors() {
        let mut b = pack_stations(0, 0, &adj(&[18])).encode();
        assert!(decode_stations(&b[..9]).is_err(), "a short section");
        b[1] = 0x10;
        assert!(decode_stations(&b).is_err(), "a flag past bit 3");
        b[1] = 0;
        b[9] = 0x08; // tile bit 63
        assert!(decode_stations(&b).is_err(), "a tile bit past 34");
        let mut none = StationsSection::none().encode();
        none[1] = 1;
        assert!(decode_stations(&none).is_err(), "a flag with no owner");
    }
}


#[cfg(test)]
mod ui_tests {
    use super::*;

    /// A section with a local player and one open sign (`text`), the rest at rest.
    fn with_open_sign(text: &str) -> UiSection {
        let mut s = UiSection::none();
        s.local_slot = 1;
        s.sign_index = 7;
        s.sign_text = UiText::from_text(text);
        s
    }

    #[test]
    fn the_ui_fixed_part_is_4833_bytes_and_the_record_follows() {
        assert_eq!(UI_BASE_SIZE, 3189, "the v55 part");
        assert_eq!(UI_FIXED_SIZE, 4833, "the v60 fixed part: the v59 part 4293 + the reforge and guide rows (2 x 268) + the chest index (4)");
        assert_eq!(UI_RECORD_AT, UI_FIXED_SIZE);
        assert_eq!(UI_FIXED_SIZE - UI_BASE_SIZE, 1036 + 47 + 21 + 2 * 268 + 4, "the v57 chat part, the v58 map scalars, the v59 invasion block and the v60 rows and chest index");
        // At rest the record is the hover index (-1), three empty texts, and four empty lists: 4 + 3 * 4 + 4 * 4 bytes.
        assert_eq!(UiSection::none().encode().len(), UI_FIXED_SIZE + 4 + 3 * UI_TEXT_HEAD + 4 * UI_LIST_HEAD, "the v58 four list counts");
        assert_eq!(UiSection::none().players.len(), UI_PLAYER_SLOTS);
        assert_eq!(UiSection::none().npcs.len(), UI_NPC_SLOTS);
        assert_eq!(UiSection::none().items.len(), UI_ITEM_SLOTS);
    }

    #[test]
    fn none_is_zero_with_no_owner() {
        let b = UiSection::none().encode();
        assert_eq!(b[0], ITEM_OWNER_NONE);
        assert!(b[1..UI_TALK_AT].iter().all(|&x| x == 0), "the v55 part is zero");
        assert_eq!(&b[UI_RECORD_AT..UI_RECORD_AT + 4], &(-1i32).to_le_bytes(), "no hovered sign at rest");
        assert_eq!(UiSection::decode(&b).unwrap(), UiSection::none());
    }

    #[test]
    fn talk_npc_minus_one_is_none_and_round_trips() {
        let b = UiSection::none().encode();
        assert_eq!(&b[UI_TALK_AT..UI_TALK_AT + 4], &(-1i32).to_le_bytes(), "no talk NPC at rest");
        assert_eq!(&b[UI_SIGN_INDEX_AT..UI_SIGN_INDEX_AT + 4], &(-1i32).to_le_bytes(), "no sign at rest");
        let mut s = UiSection::none();
        s.local_slot = 1;
        assert_eq!(s.talk_npc, -1, "a local player with no talk is -1");
        let b = s.encode();
        assert_eq!(UiSection::decode(&b).unwrap(), s);
        assert_eq!(s.chat().talk_npc(), None);
        s.talk_npc = 3;
        let b = s.encode();
        assert_eq!(&b[UI_TALK_AT..UI_TALK_AT + 4], &3i32.to_le_bytes());
        assert_eq!(UiSection::decode(&b).unwrap(), s);
        assert_eq!(s.chat().talk_npc(), Some(3));
    }

    #[test]
    fn a_talk_below_minus_one_or_with_no_local_player_is_an_error() {
        let mut s = UiSection::none();
        s.local_slot = 1;
        s.talk_npc = -2;
        assert!(UiSection::decode(&s.encode()).is_err(), "talk_npc -2");
        let mut s = UiSection::none();
        s.talk_npc = 3;
        assert!(UiSection::decode(&s.encode()).is_err(), "a talk with no local player");
    }

    #[test]
    fn npc_chat_text_round_trips_with_its_length_and_no_flag() {
        let mut s = UiSection::none();
        s.local_slot = 0;
        s.npc_chat_text = UiChatText::from_text("Hi there");
        let b = s.encode();
        assert_eq!(b[UI_NPC_CHAT_AT], 0, "not truncated");
        assert_eq!(&b[UI_NPC_CHAT_AT + 1..UI_NPC_CHAT_AT + 3], &[8, 0], "the u16 length");
        assert_eq!(&b[UI_NPC_CHAT_AT + 3..UI_NPC_CHAT_AT + 11], b"Hi there");
        assert!(b[UI_NPC_CHAT_AT + 11..UI_NPC_CHAT_AT + UI_CHAT_HEAD + UI_CHAT_BUF].iter().all(|&x| x == 0));
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!(d.chat().npc_chat_text().as_str(), "Hi there");
    }

    #[test]
    fn a_long_npc_chat_text_is_cut_at_a_char_boundary_and_flagged() {
        // 1023 ASCII bytes then a two-byte character: 1025 bytes, so the cut falls inside the character and backs up.
        let long = format!("{}{}", "a".repeat(1023), "é");
        let t = UiChatText::from_text(&long);
        assert_eq!(t.bytes.len(), 1023);
        assert!(t.truncated);
        assert_eq!(t.as_str(), "a".repeat(1023));
        // A three-byte character straddling the cut (1023 ASCII bytes then a euro sign): also backs up.
        let t = UiChatText::from_text(&format!("{}{}", "a".repeat(1023), "€"));
        assert_eq!((t.bytes.len(), t.truncated), (1023, true));
        // Exactly 1024 bytes is whole, not truncated.
        let exact = UiChatText::from_text(&"b".repeat(1024));
        assert_eq!((exact.bytes.len(), exact.truncated), (1024, false));
        let mut s = UiSection::none();
        s.local_slot = 0;
        s.npc_chat_text = UiChatText::from_text(&long);
        let b = s.encode();
        assert_eq!(b[UI_NPC_CHAT_AT], UI_CHAT_TRUNCATED, "the npc chat truncated flag");
        assert_eq!(&b[UI_NPC_CHAT_AT + 1..UI_NPC_CHAT_AT + 3], &1023u16.to_le_bytes());
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert!(d.chat().npc_chat_text().truncated);
    }

    #[test]
    fn an_open_sign_of_5000_bytes_round_trips_whole() {
        let text = "é".repeat(2500); // 5000 bytes, two per character
        let s = with_open_sign(&text);
        let b = s.encode();
        assert_eq!(b.len(), UI_FIXED_SIZE + 4 + (4 + 5000) + 4 + 4 + 4 * UI_LIST_HEAD);
        assert_eq!(&b[UI_RECORD_AT + 4..UI_RECORD_AT + 8], &5000u32.to_le_bytes(), "the real length, not cut");
        assert_eq!(&b[UI_RECORD_AT + 8..UI_RECORD_AT + 8 + 5000], text.as_bytes());
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!(d.chat().sign_text().as_str(), text);
        assert_eq!(d.chat().sign_text().bytes.len(), 5000);
        assert_eq!(d.chat().npc_chat_text().bytes.len(), 0, "the chat text is not the sign");
    }

    #[test]
    fn an_open_sign_of_100000_bytes_round_trips_whole() {
        let text = "ab".repeat(50_000);
        let s = with_open_sign(&text);
        let b = s.encode();
        assert_eq!(b.len(), UI_FIXED_SIZE + 4 + (4 + 100_000) + 4 + 4 + 4 * UI_LIST_HEAD);
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!(d.chat().sign_text().bytes.len(), 100_000);
        assert_eq!(d.chat().sign_text().as_str(), text);
    }

    #[test]
    fn the_record_is_empty_at_rest_and_with_no_sign() {
        let b = UiSection::none().encode();
        assert_eq!(&b[UI_RECORD_AT + 4..UI_RECORD_AT + 8], &[0, 0, 0, 0], "open sign text length 0");
        assert_eq!(&b[UI_RECORD_AT + 8..UI_RECORD_AT + 12], &[0, 0, 0, 0], "hovered sign text length 0");
        assert_eq!(&b[UI_RECORD_AT + 12..UI_RECORD_AT + 16], &[0, 0, 0, 0], "edit text length 0");
        assert_eq!(b[UI_EDIT_SIGN_AT], 0, "not editing");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d.chat().hover_sign_index(), None);
        assert!(d.chat().sign_text().bytes.is_empty() && d.chat().hover_sign_text().bytes.is_empty() && d.chat().edit_text().bytes.is_empty());
    }

    #[test]
    fn a_hovered_sign_alone_round_trips_with_no_open_sign() {
        let mut s = UiSection::none();
        s.hover_sign_index = 12;
        s.hover_sign_text = UiText::from_text("Hello, sign");
        let b = s.encode();
        assert_eq!(&b[UI_RECORD_AT..UI_RECORD_AT + 4], &12i32.to_le_bytes(), "the hovered sign index");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!(d.chat().hover_sign_index(), Some(12));
        assert_eq!(d.chat().hover_sign_text().as_str(), "Hello, sign");
        assert_eq!(d.chat().sign_index(), None, "no open sign");
        assert!(d.chat().sign_text().bytes.is_empty());
    }

    #[test]
    fn the_edit_text_is_uncapped_while_editing_and_the_chat_copy_is_capped() {
        let long = "x".repeat(2000);
        let mut s = UiSection::none();
        s.local_slot = 0;
        s.sign_index = 3;
        s.sign_text = UiText::from_text("Open");
        s.edit_sign = true;
        s.npc_chat_text = UiChatText::from_text(&long);
        s.edit_text = UiText::from_text(&long);
        let b = s.encode();
        assert_eq!(b[UI_NPC_CHAT_AT], UI_CHAT_TRUNCATED, "the fixed chat copy is cut and flagged");
        assert_eq!(&b[UI_NPC_CHAT_AT + 1..UI_NPC_CHAT_AT + 3], &1024u16.to_le_bytes());
        // Record: index 4, open text 4 + 4, hovered text 4, edit text 4 + 2000, then four list counts (16).
        assert_eq!(b.len(), UI_FIXED_SIZE + 4 + (4 + 4) + 4 + (4 + 2000) + 4 * UI_LIST_HEAD);
        assert_eq!(&b[UI_RECORD_AT + 16..UI_RECORD_AT + 20], &2000u32.to_le_bytes(), "the edit text's real length");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!(d.chat().edit_text().bytes.len(), 2000);
        assert!(d.chat().edit_sign());
        assert!(d.chat().npc_chat_text().truncated);
    }

    #[test]
    fn a_text_or_index_without_its_sign_is_an_error() {
        let mut s = with_open_sign("ab");
        s.sign_index = -1;
        assert!(UiSection::decode(&s.encode()).is_err(), "sign text with no open sign");
        let mut s = UiSection::none();
        s.hover_sign_text = UiText::from_text("x");
        assert!(UiSection::decode(&s.encode()).is_err(), "hover text with no hovered sign");
        let mut s = UiSection::none();
        s.edit_text = UiText::from_text("x");
        assert!(UiSection::decode(&s.encode()).is_err(), "edit text with no edit");
        let mut s = UiSection::none();
        s.hover_sign_index = -2;
        assert!(UiSection::decode(&s.encode()).is_err(), "a hover index below -1");
        let mut s = UiSection::none();
        s.hover_sign_index = UI_SIGN_SLOTS;
        assert!(UiSection::decode(&s.encode()).is_err(), "a hover index at the bound");
    }

    #[test]
    fn malformed_lengths_are_errors_and_the_limit_is_checked_first() {
        let good = with_open_sign("ab").encode();
        assert!(UiSection::decode(&good).is_ok());
        // A length past the 16 MiB limit: refused before any allocation.
        let mut b = good.clone();
        b[UI_RECORD_AT + 4..UI_RECORD_AT + 8].copy_from_slice(&((UI_TEXT_MAX + 1) as u32).to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "a length one past 16 MiB");
        let mut b = good.clone();
        b[UI_RECORD_AT + 4..UI_RECORD_AT + 8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "a length of u32::MAX");
        // A length past the bytes left: the record is short for it.
        let mut b = good.clone();
        b[UI_RECORD_AT + 4..UI_RECORD_AT + 8].copy_from_slice(&100u32.to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "a length past the bytes left");
        // Text that is not UTF-8.
        let mut b = good.clone();
        b[UI_RECORD_AT + 8] = 0xff;
        assert!(UiSection::decode(&b).is_err(), "sign text that is not UTF-8");
    }

    #[test]
    fn a_truncated_record_is_an_error() {
        let good = with_open_sign("hello").encode();
        assert!(UiSection::decode(&good[..good.len() - 1]).is_err(), "the last byte missing");
        assert!(UiSection::decode(&good[..UI_RECORD_AT + 2]).is_err(), "cut inside the hovered index");
        assert!(UiSection::decode(&good[..UI_RECORD_AT + 6]).is_err(), "cut inside the open text length");
        assert!(UiSection::decode(&good[..UI_RECORD_AT + 8 + 2]).is_err(), "cut inside the open text");
        assert!(UiSection::decode(&good[..UI_RECORD_AT + 8 + 5 + 2]).is_err(), "cut inside the hovered text length");
        assert!(UiSection::decode(&good[..UI_FIXED_SIZE - 1]).is_err(), "cut inside the fixed part");
        assert!(UiSection::decode_prefix(&good[..UI_FIXED_SIZE - 1]).is_err());
    }

    #[test]
    fn trailing_bytes_are_an_error_for_decode_and_the_prefix_stops_at_the_record() {
        let good = with_open_sign("hi").encode();
        let mut b = good.clone();
        b.push(0);
        assert!(UiSection::decode(&b).is_err(), "a whole section with a byte past its record");
        let (s, used) = UiSection::decode_prefix(&b).unwrap();
        assert_eq!(used, good.len());
        assert_eq!(s, with_open_sign("hi"));
    }

    #[test]
    fn malformed_chat_groups_are_errors() {
        let mut s = UiSection::none();
        s.local_slot = 1;
        s.npc_chat_text = UiChatText::from_text("ab");
        let good = s.encode();
        assert!(UiSection::decode(&good).is_ok());
        let mut b = good.clone();
        b[UI_NPC_CHAT_AT] = 0x02;
        assert!(UiSection::decode(&b).is_err(), "a chat flag past bit 0");
        let mut b = good.clone();
        b[UI_NPC_CHAT_AT + 1..UI_NPC_CHAT_AT + 3].copy_from_slice(&1025u16.to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "a chat length past the buffer");
        let mut b = good.clone();
        b[UI_NPC_CHAT_AT + 3 + 5] = 1;
        assert!(UiSection::decode(&b).is_err(), "a chat byte past the length");
        let mut b = good.clone();
        b[UI_NPC_CHAT_AT + 1..UI_NPC_CHAT_AT + 3].copy_from_slice(&1u16.to_le_bytes());
        b[UI_NPC_CHAT_AT + 3] = 0xff;
        assert!(UiSection::decode(&b).is_err(), "chat text that is not UTF-8");
        let mut b = good.clone();
        b[UI_EDIT_SIGN_AT] = 2;
        assert!(UiSection::decode(&b).is_err(), "an edit_sign byte past 1");
        let mut b = good.clone();
        b[UI_SIGN_INDEX_AT..UI_SIGN_INDEX_AT + 4].copy_from_slice(&UI_SIGN_SLOTS.to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "a sign index at the bound");
    }

    #[test]
    fn a_populated_section_round_trips_at_its_offsets() {
        let mut s = UiSection::none();
        s.local_slot = 2;
        s.respawn_timer = -7;
        s.lost_coins = 1_234_567_890_123;
        s.local_flags = UI_LOCAL_PVP_DEATH | UI_LOCAL_SKIP_ALLOWED | UI_LOCAL_SPACE_GUN;
        s.owned_651 = 65535;
        s.world_flags = UI_WORLD_TENTH_ANNIVERSARY;
        s.melee_damage = 1.25;
        s.specialist_damage = 0.5;
        s.rapid_attack_bonus = 0.75;
        s.melee_crit = 4;
        s.revolver_crit_bonus = -3;
        s.minion_kb = 2.0;
        s.mana_cost = 0.9;
        s.held_dye = [1, 2, 3, 255];
        s.players[2] = UiPlayerSlot { flags: UI_PLAYER_HOSTILE | UI_PLAYER_MOUSE_INTERFACE, difficulty: 2 };
        s.npcs[5] = UI_NPC_TOWN | UI_NPC_HUNTER_FRIENDLY;
        s.items[399] = UiItemSlot { prefix: 83, expert: true, rare: -12 };
        s.hover_sign_index = 4;
        s.hover_sign_text = UiText::from_text("tip");
        let b = s.encode();
        assert_eq!(b[0], 2);
        assert_eq!(&b[1..5], &(-7i32).to_le_bytes());
        assert_eq!(b[13], s.local_flags);
        assert_eq!(&b[14..16], &[0xff, 0xff]);
        assert_eq!(&b[73..77], &[1, 2, 3, 255]);
        let player_at = UI_HEADER_SIZE + 2 * UI_PLAYER_ENTRY;
        assert_eq!(&b[player_at..player_at + 2], &[3, 2]);
        assert_eq!(b[UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY + 5], 3);
        assert_eq!(UiSection::decode(&b).unwrap(), s);
    }

    #[test]
    fn reserved_bits_and_bad_bytes_are_errors() {
        let mut b = UiSection::none().encode();
        b[13] = 0x40;
        assert!(UiSection::decode(&b).is_err(), "a local flag past bit 5");
        let mut b = UiSection::none().encode();
        b[16] = 0x04;
        assert!(UiSection::decode(&b).is_err(), "a world flag past bit 1");
        let mut b = UiSection::none().encode();
        b[UI_HEADER_SIZE] = 0x04;
        assert!(UiSection::decode(&b).is_err(), "a player flag past bit 1");
        let mut b = UiSection::none().encode();
        b[UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY] = 0x04;
        assert!(UiSection::decode(&b).is_err(), "an NPC flag past bit 1");
        let mut b = UiSection::none().encode();
        b[UI_HEADER_SIZE + UI_PLAYER_SLOTS * UI_PLAYER_ENTRY + UI_NPC_SLOTS + 1] = 2;
        assert!(UiSection::decode(&b).is_err(), "an expert byte past 1");
        let mut b = UiSection::none().encode();
        b[1] = 9;
        assert!(UiSection::decode(&b).is_err(), "a local field with no local player");
        assert!(UiSection::decode(&b[..UI_FIXED_SIZE - 1]).is_err(), "a short fixed part");
    }

    #[test]
    fn decode_ui_reads_none_at_the_end_of_a_dump_and_stops_at_the_record_end() {
        assert_eq!(decode_ui(&[]).unwrap().0, UiSection::none());
        let bytes = UiSection::none().encode();
        let mut with_tail = bytes.clone();
        with_tail.push(7);
        let (s, rest) = decode_ui(&with_tail).unwrap();
        assert_eq!(s, UiSection::none());
        assert_eq!(rest, &[7][..], "the pulse byte after the record");
        assert!(decode_ui(&bytes[..10]).is_err());
        // A long sign's record ends where its text ends, whatever follows.
        let long = with_open_sign(&"q".repeat(3000));
        let mut dump_tail = long.encode();
        dump_tail.extend_from_slice(&[0, 9]);
        let (s, rest) = decode_ui(&dump_tail).unwrap();
        assert_eq!(s, long);
        assert_eq!(rest, &[0, 9][..]);
    }
}

#[cfg(test)]
mod ui_v58_tests {
    use super::*;

    /// The first list count (the active player rows) of a section with no sign texts: the hover index, then three empty texts.
    const LIST_AT: usize = UI_RECORD_AT + 4 + 3 * UI_TEXT_HEAD;

    /// A populated map block and record: one golf ball, two player rows (slots 3 and 7), two NPC rows (slots 5 and 9), two pylons
    /// and one revenge marker. Every other slot is inactive and at rest.
    fn populated() -> UiSection {
        let mut s = UiSection::none();
        s.local_slot = 0;
        s.map.spawn_tile = [120, 230];
        s.map.local_spawn = [118, 228];
        s.map.potion_home = Some([1024.5, 512.0]);
        s.map.potion_use = Some([-16.0, 32.0]);
        s.map.golf_ball = Some(UiGolfBall { projectile_type: 1098, center: [640.0, 320.25] });
        s.map_players[3] = UiMapPlayer { active: true, last_death: [800.0, 900.0], show_last_death: true, should_not_draw: false };
        s.map_players[7] = UiMapPlayer { active: true, last_death: [0.0, 0.0], show_last_death: false, should_not_draw: true };
        s.map_npcs[5] = UiMapNpc {
            active: true,
            town_head: 17,
            town_flip: true,
            town_position: [100.0, 200.0],
            boss_head: -1,
            boss_rotation: 0.0,
            boss_effects: 0,
            boss_position: [0.0, 0.0],
        };
        s.map_npcs[9] = UiMapNpc {
            active: true,
            town_head: -1,
            town_flip: false,
            town_position: [0.0, 0.0],
            boss_head: 4,
            boss_rotation: 0.5,
            boss_effects: 2,
            boss_position: [300.0, 400.0],
        };
        s.pylons = vec![UiPylon { x: 10, y: 20, kind: 0 }, UiPylon { x: -1, y: 5, kind: 10 }];
        s.revenge_markers = vec![UiRevengeMarker { position: [1.0, 2.0], coins: 500 }];
        s
    }

    #[test]
    fn the_v58_layout_offsets() {
        assert_eq!(UI_MAP_AT, UI_SIGN_INDEX_AT + 4);
        assert_eq!(UI_INVASION_AT, UI_MAP_AT + UI_MAP_SCALARS, "the invasion block follows the 47 map scalars");
        assert_eq!(UI_REFORGE_AT, UI_INVASION_AT + UI_INVASION_SIZE, "v60: the reforge row follows the invasion block");
        assert_eq!(UI_RECORD_AT, UI_CHEST_AT + 4, "the record follows the chest index");
        assert_eq!(UI_MAP_SCALARS, 47);
        assert_eq!(UI_MAP_PLAYER_FIELDS, 9);
        assert_eq!(UI_MAP_PLAYER_ENTRY, 10, "a listed player row is a u8 slot and 9 bytes");
        assert_eq!(UI_MAP_NPC_FIELDS, 30);
        assert_eq!(UI_MAP_NPC_ENTRY, 31, "a listed NPC row is a u8 slot and 30 bytes");
        assert_eq!(UI_FIXED_SIZE, 4833, "v60: the v59 part 4293 plus 540");
        assert_eq!(UI_LIST_HEAD, 4);
    }

    #[test]
    fn the_lists_at_rest_are_four_zero_counts_and_the_rows_decode_at_rest() {
        let s = UiSection::none();
        let b = s.encode();
        assert_eq!(b.len(), UI_FIXED_SIZE + 4 + 3 * UI_TEXT_HEAD + 4 * UI_LIST_HEAD, "the four counts and nothing else");
        for at in [LIST_AT, LIST_AT + 4, LIST_AT + 8, LIST_AT + 12] {
            assert_eq!(&b[at..at + 4], &[0u8; 4], "an empty list count at {at}");
        }
        assert_eq!(&b[UI_MAP_AT + 8..UI_MAP_AT + 12], &(-1i32).to_le_bytes(), "local spawn x is -1 at rest");
        assert_eq!(b[UI_MAP_AT + 16], 0, "no potion home");
        assert_eq!(b[UI_MAP_AT + 34], 0, "no golf ball");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert!(d.map_players.iter().all(|p| !p.active && *p == UiMapPlayer::default()), "every player row at rest");
        assert!(d.map_npcs.iter().all(|n| !n.active && n.town_head == -1 && n.boss_head == -1), "every NPC row at rest");
        assert!(d.pylons.is_empty() && d.revenge_markers.is_empty());
    }

    #[test]
    fn a_populated_section_lists_only_its_active_rows_and_round_trips() {
        let s = populated();
        let b = s.encode();
        // Fixed part, the record's texts and hover index, then 2 player rows, 2 NPC rows, 2 pylons and 1 revenge marker.
        assert_eq!(b.len(), UI_FIXED_SIZE + 4 + 12 + 4 + 2 * UI_MAP_PLAYER_ENTRY + 4 + 2 * UI_MAP_NPC_ENTRY + 4 + 2 * UI_PYLON_ENTRY + 4 + UI_REVENGE_ENTRY);
        assert_eq!(b.len(), LIST_AT + 120);
        assert_eq!(&b[LIST_AT..LIST_AT + 4], &2u32.to_le_bytes(), "two active players");
        assert_eq!(b[LIST_AT + 4], 3, "the first listed player is slot 3");
        assert_eq!(b[LIST_AT + 4 + UI_MAP_PLAYER_ENTRY], 7, "the second listed player is slot 7");
        assert_eq!(&b[LIST_AT + 24..LIST_AT + 28], &2u32.to_le_bytes(), "two active NPCs");
        assert_eq!(b[LIST_AT + 28], 5, "the first listed NPC is slot 5");
        assert_eq!(b[LIST_AT + 28 + 1 + 12], 1, "slot 5's town flip");
        assert_eq!(b[LIST_AT + 28 + UI_MAP_NPC_ENTRY], 9, "the second listed NPC is slot 9");
        assert_eq!(&b[LIST_AT + 90..LIST_AT + 94], &2u32.to_le_bytes(), "two pylons");
        assert_eq!(&b[LIST_AT + 104..LIST_AT + 108], &1u32.to_le_bytes(), "one revenge marker");
        assert_eq!(b[UI_MAP_AT + 16], 1, "potion home present");
        assert_eq!(b[UI_MAP_AT + 34], 1, "golf ball present");
        assert_eq!(UiSection::decode(&b).unwrap(), s);
    }

    #[test]
    fn an_active_row_at_rest_is_listed_and_an_inactive_row_with_data_is_not_sent() {
        let mut s = UiSection::none();
        // Inactive, with data: not sent, decodes at rest.
        s.map_players[2] = UiMapPlayer { active: false, last_death: [5.0, 6.0], show_last_death: true, should_not_draw: true };
        s.map_npcs[1] = UiMapNpc { active: false, town_head: 3, ..UiMapNpc::default() };
        // Active, with rest values: listed (the row is in the list even though its values are the rest values).
        s.map_players[4] = UiMapPlayer { active: true, ..UiMapPlayer::default() };
        s.map_npcs[6] = UiMapNpc { active: true, town_head: -1, boss_head: -1, ..UiMapNpc::default() };
        let b = s.encode();
        assert_eq!(&b[LIST_AT..LIST_AT + 4], &1u32.to_le_bytes(), "one active player");
        assert_eq!(b[LIST_AT + 4], 4, "the listed player's slot");
        // One player row (10 bytes) follows the player count, so the NPC count is at LIST_AT + 14.
        assert_eq!(&b[LIST_AT + 14..LIST_AT + 18], &1u32.to_le_bytes(), "one active NPC");
        assert_eq!(b[LIST_AT + 18], 6, "the listed NPC's slot");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d.map_players[2], UiMapPlayer::default(), "an inactive player row decodes at rest");
        assert_eq!(d.map_players[4], UiMapPlayer { active: true, ..UiMapPlayer::default() });
        assert_eq!(d.map_npcs[1], UiMapNpc { town_head: -1, boss_head: -1, ..UiMapNpc::default() }, "an inactive NPC row decodes at rest");
        assert_eq!(d.map_npcs[6], UiMapNpc { active: true, town_head: -1, boss_head: -1, ..UiMapNpc::default() });
    }

    #[test]
    fn the_limits_round_trip_at_their_maximum_counts() {
        let mut s = UiSection::none();
        for k in 0..UI_PLAYER_SLOTS {
            s.map_players[k] = UiMapPlayer { active: true, last_death: [k as f32, 1.0], show_last_death: k % 2 == 0, should_not_draw: false };
        }
        for k in 0..UI_NPC_SLOTS {
            s.map_npcs[k] = UiMapNpc { active: true, town_head: -1, boss_head: -1, ..UiMapNpc::default() };
        }
        s.pylons = vec![UiPylon { x: 1, y: 2, kind: 3 }; UI_PYLON_MAX];
        s.revenge_markers = vec![UiRevengeMarker { position: [1.0, 2.0], coins: 7 }; UI_REVENGE_MAX];
        let b = s.encode();
        assert_eq!(
            b.len(),
            UI_FIXED_SIZE + 4 + 12 + 4 + 256 * UI_MAP_PLAYER_ENTRY + 4 + 200 * UI_MAP_NPC_ENTRY + 4 + 1024 * UI_PYLON_ENTRY + 4 + 1024 * UI_REVENGE_ENTRY
        );
        assert_eq!(UiSection::decode(&b).unwrap(), s);
    }

    #[test]
    fn counts_past_their_limits_are_errors() {
        let good = UiSection::none().encode();
        let counts = [LIST_AT, LIST_AT + 4, LIST_AT + 8, LIST_AT + 12];
        let over = [UI_PLAYER_SLOTS + 1, UI_NPC_SLOTS + 1, UI_PYLON_MAX + 1, UI_REVENGE_MAX + 1];
        for (i, at) in counts.iter().enumerate() {
            for n in [over[i] as u32, u32::MAX] {
                let mut b = good.clone();
                b[*at..*at + 4].copy_from_slice(&n.to_le_bytes());
                assert!(UiSection::decode(&b).is_err(), "list {i} with count {n}");
            }
        }
        // The player limit with no rows is a count past the bytes left: also an error.
        let mut b = good.clone();
        b[LIST_AT..LIST_AT + 4].copy_from_slice(&(UI_PLAYER_SLOTS as u32).to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "256 player rows claimed, none present");
    }

    #[test]
    fn a_count_past_the_bytes_left_is_an_error() {
        let mut b = UiSection::none().encode();
        b[LIST_AT + 12..LIST_AT + 16].copy_from_slice(&1u32.to_le_bytes());
        assert!(UiSection::decode(&b).is_err(), "one revenge marker claimed, its bytes missing");
    }

    #[test]
    fn duplicate_and_descending_slots_are_errors() {
        let good = populated().encode();
        assert!(UiSection::decode(&good).is_ok());
        let p2 = LIST_AT + 4 + UI_MAP_PLAYER_ENTRY;
        let n1 = LIST_AT + 4 + 2 * UI_MAP_PLAYER_ENTRY + 4;
        let n2 = n1 + UI_MAP_NPC_ENTRY;
        let bad = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            f(&mut b);
            UiSection::decode(&b).is_err()
        };
        assert!(bad(&|b| b[p2] = 3), "a duplicate player slot");
        assert!(bad(&|b| b[p2] = 2), "a descending player slot");
        assert!(bad(&|b| b[n2] = 5), "a duplicate NPC slot");
        assert!(bad(&|b| b[n2] = 4), "a descending NPC slot");
        assert!(!bad(&|b| b[p2] = 7), "the same slot is fine");
    }

    #[test]
    fn a_slot_past_its_limit_is_an_error() {
        let good = populated().encode();
        let n1 = LIST_AT + 4 + 2 * UI_MAP_PLAYER_ENTRY + 4;
        let mut b = good.clone();
        b[n1] = UI_NPC_SLOTS as u8;
        assert!(UiSection::decode(&b).is_err(), "NPC slot 200 is past the 200 slots");
        let mut b = good.clone();
        b[n1] = 255;
        assert!(UiSection::decode(&b).is_err(), "NPC slot 255");
    }

    #[test]
    fn truncated_lists_are_errors() {
        let good = populated().encode();
        let cuts = [
            LIST_AT + 2,                           // inside the player count
            LIST_AT + 4 + 5,                       // inside the first player row
            LIST_AT + 24 + 2,                      // inside the NPC count
            LIST_AT + 28 + 10,                     // inside the first NPC row
            LIST_AT + 90 + 2,                      // inside the pylon count
            LIST_AT + 104,                         // after the pylons, before the revenge count
            good.len() - 1,                        // the last revenge byte missing
            UI_FIXED_SIZE - 1,                     // inside the fixed part
        ];
        for cut in cuts {
            assert!(UiSection::decode(&good[..cut]).is_err(), "decode cut at {cut}");
            assert!(UiSection::decode_prefix(&good[..cut]).is_err(), "decode_prefix cut at {cut}");
        }
    }

    #[test]
    fn trailing_bytes_are_an_error_for_decode_and_the_prefix_stops_at_the_record() {
        let good = populated().encode();
        let mut b = good.clone();
        b.push(0xab);
        assert!(UiSection::decode(&b).is_err(), "a whole section with a byte past its record");
        let (s, used) = UiSection::decode_prefix(&b).unwrap();
        assert_eq!(used, good.len());
        assert_eq!(s, populated());
    }

    #[test]
    fn malformed_row_fields_are_errors() {
        let good = populated().encode();
        let p1 = LIST_AT + 4;
        let n1 = LIST_AT + 4 + 2 * UI_MAP_PLAYER_ENTRY + 4;
        let bad = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            f(&mut b);
            UiSection::decode(&b).is_err()
        };
        assert!(bad(&|b| b[p1 + 1 + 8] |= 0x04), "a player row with a reserved flag bit");
        assert!(bad(&|b| b[n1 + 1..n1 + 5].copy_from_slice(&(-2i32).to_le_bytes())), "a town head below -1");
        assert!(bad(&|b| b[n1 + 1 + 12] = 2), "a town flip past 1");
        assert!(bad(&|b| b[n1 + 1 + 13] = 4), "boss effects past 3");
        assert!(bad(&|b| b[UI_MAP_AT + 34] = 2), "a golf ball flag past 1");
        assert!(bad(&|b| b[LIST_AT + 90 + 4 + 4] = UI_PYLON_KINDS), "a pylon kind at the kind count");
        assert!(bad(&|b| b[LIST_AT + 108 + 8..LIST_AT + 108 + 12].copy_from_slice(&(-1i32).to_le_bytes())), "revenge coins below 0");
    }

    #[test]
    fn the_pylon_limit_is_the_last_count_that_decodes() {
        let mut s = UiSection::none();
        s.pylons = vec![UiPylon { x: 1, y: 2, kind: 3 }; UI_PYLON_MAX];
        assert_eq!(UiSection::decode(&s.encode()).unwrap(), s);
        s.pylons.push(UiPylon { x: 1, y: 2, kind: 3 });
        assert!(UiSection::decode(&s.encode()).is_err(), "one past the limit");
    }
}

#[cfg(test)]
mod ui_v59_tests {
    use super::*;

    #[test]
    fn the_v59_layout_and_sizes() {
        assert_eq!(UI_INVASION_SIZE, 21, "four i32, a u8 and a u32");
        assert_eq!(UI_INVASION_AT, UI_MAP_AT + 47);
        assert_eq!(UI_REFORGE_AT, UI_INVASION_AT + 21);
        assert_eq!(UI_RECORD_AT, UI_CHEST_AT + 4, "v60: the record follows the chest index");
        assert_eq!(UI_FIXED_SIZE, 4272 + 21 + 2 * 268 + 4, "v58's 4272 plus the v59 block and the v60 rows and chest index");
        // At rest: the fixed part, the hover index, three empty texts, four empty lists.
        assert_eq!(UiSection::none().encode().len(), 4833 + 4 + 12 + 16, "4865 at rest");
        // Worst case with empty texts: 256 player rows, 200 NPC rows, 1024 pylons and 1024 revenge markers.
        let worst = UI_FIXED_SIZE + 4 + 12 + 4 + 256 * UI_MAP_PLAYER_ENTRY + 4 + 200 * UI_MAP_NPC_ENTRY + 4 + 1024 * UI_PYLON_ENTRY + 4 + 1024 * UI_REVENGE_ENTRY;
        assert_eq!(worst, 31033, "the v58 worst case 30472 plus 21 (v59) plus 540 (v60: two rows and the chest index)");
    }

    #[test]
    fn the_rest_values_are_no_report() {
        let s = UiSection::none();
        assert_eq!(s.invasion, UiInvasion { progress: -1, progress_max: 0, icon: 0, wave: 0, near_invasion: false, report_counter: 0 });
        let b = s.encode();
        assert_eq!(&b[UI_INVASION_AT..UI_INVASION_AT + 4], &(-1i32).to_le_bytes());
        assert!(b[UI_INVASION_AT + 4..UI_REFORGE_AT].iter().all(|&x| x == 0));
        assert_eq!(UiSection::decode(&b).unwrap(), s);
    }

    #[test]
    fn the_block_round_trips_at_its_offsets() {
        let mut s = UiSection::none();
        s.invasion = UiInvasion { progress: 70, progress_max: 100, icon: 4, wave: 3, near_invasion: true, report_counter: 0x0102_0304 };
        let b = s.encode();
        assert_eq!(&b[UI_INVASION_AT..UI_INVASION_AT + 4], &70i32.to_le_bytes());
        assert_eq!(&b[UI_INVASION_AT + 4..UI_INVASION_AT + 8], &100i32.to_le_bytes());
        assert_eq!(&b[UI_INVASION_AT + 8..UI_INVASION_AT + 12], &4i32.to_le_bytes());
        assert_eq!(&b[UI_INVASION_AT + 12..UI_INVASION_AT + 16], &3i32.to_le_bytes());
        assert_eq!(b[UI_INVASION_AT + 16], 1);
        assert_eq!(&b[UI_INVASION_AT + 17..UI_INVASION_AT + 21], &[4, 3, 2, 1], "little-endian counter");
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d.invasion, s.invasion);
        assert_eq!(d, s);
        // The record after the block is unchanged: the hover index is first.
        assert_eq!(&b[UI_RECORD_AT..UI_RECORD_AT + 4], &(-1i32).to_le_bytes());
    }

    #[test]
    fn the_counter_wraps_and_any_i32_value_is_carried() {
        let mut s = UiSection::none();
        s.invasion = UiInvasion { progress: i32::MIN, progress_max: -5, icon: 99, wave: i32::MAX, near_invasion: false, report_counter: u32::MAX };
        assert_eq!(UiSection::decode(&s.encode()).unwrap(), s);
    }

    #[test]
    fn a_near_byte_past_one_is_an_error_and_a_short_block_is_too() {
        let mut b = UiSection::none().encode();
        b[UI_INVASION_AT + 16] = 2;
        assert!(UiSection::decode(&b).is_err(), "near byte 2");
        let good = UiSection::none().encode();
        assert!(UiSection::decode(&good[..UI_INVASION_AT + 10]).is_err(), "cut inside the block");
        assert!(UiSection::decode_prefix(&good[..UI_RECORD_AT - 1]).is_err(), "cut inside the fixed part");
    }
}

#[cfg(test)]
mod ui_v60_tests {
    use super::*;

    fn row(list: u8, type_: i32) -> ItemRow {
        ItemRow { list, slot: 0, rec: ItemRecord { type_, stack: 1, ..ItemRecord::new_item() }, color: [1, 2, 3, 255] }
    }

    #[test]
    fn the_v60_block_sizes_and_offsets() {
        assert_eq!(UI_ITEM_ROW_SIZE, 268, "the container rows' format");
        assert_eq!(UI_REFORGE_AT, UI_INVASION_AT + UI_INVASION_SIZE);
        assert_eq!(UI_GUIDE_AT, UI_REFORGE_AT + 268);
        assert_eq!(UI_CHEST_AT, UI_GUIDE_AT + 268);
        assert_eq!(UI_RECORD_AT, UI_CHEST_AT + 4);
        assert_eq!((ITEM_LIST_REFORGE, ITEM_LIST_GUIDE), (14, 15));
        assert_eq!(UI_FIXED_SIZE, 4833);
    }

    #[test]
    fn the_rest_values_sit_at_their_offsets_and_round_trip() {
        let s = UiSection::none();
        assert_eq!(s.chest, -1);
        let b = s.encode();
        assert_eq!(&b[UI_CHEST_AT..UI_CHEST_AT + 4], &(-1i32).to_le_bytes());
        assert_eq!(b[UI_REFORGE_AT], ITEM_LIST_REFORGE, "the list byte of the reforge row");
        assert_eq!(b[UI_GUIDE_AT], ITEM_LIST_GUIDE, "the list byte of the guide row");
        assert_eq!(UiSection::decode(&b).unwrap(), s);
    }

    #[test]
    fn filled_rows_and_a_chest_round_trip_at_their_offsets() {
        let mut s = UiSection::none();
        s.local_slot = 0;
        s.reforge = row(ITEM_LIST_REFORGE, 1);
        s.guide = row(ITEM_LIST_GUIDE, 2);
        s.chest = 7999;
        let b = s.encode();
        assert_eq!(&b[UI_CHEST_AT..UI_CHEST_AT + 4], &7999i32.to_le_bytes());
        assert_eq!(&b[UI_REFORGE_AT..UI_REFORGE_AT + 268], &item_row_bytes(&s.reforge)[..]);
        let d = UiSection::decode(&b).unwrap();
        assert_eq!(d, s);
        assert_eq!({ d.guide.rec.type_ }, 2);
    }

    #[test]
    fn a_bank_chest_index_is_carried() {
        for chest in [-2, -3, -4, -5, 0] {
            let mut s = UiSection::none();
            s.local_slot = 0;
            s.chest = chest;
            assert_eq!(UiSection::decode(&s.encode()).unwrap().chest, chest, "chest {chest}");
        }
    }

    #[test]
    fn a_bad_chest_index_or_row_is_an_error() {
        let mut s = UiSection::none();
        s.chest = -6;
        assert!(UiSection::decode(&s.encode()).is_err(), "below the banks");
        s.chest = UI_CHEST_MAX;
        assert!(UiSection::decode(&s.encode()).is_err(), "8000 is past the world chests");
        let mut b = UiSection::none().encode();
        b[UI_REFORGE_AT] = 3;
        assert!(UiSection::decode(&b).is_err(), "the reforge row must be list 14");
        let mut b = UiSection::none().encode();
        b[UI_GUIDE_AT + 1] = 1;
        assert!(UiSection::decode(&b).is_err(), "the guide row's slot is 0");
        let mut s = UiSection::none();
        s.local_slot = ITEM_OWNER_NONE;
        s.chest = 3;
        assert!(UiSection::decode(&s.encode()).is_err(), "a chest with no local player");
    }
}
