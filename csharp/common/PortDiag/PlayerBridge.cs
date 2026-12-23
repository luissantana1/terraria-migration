using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Player module (plans/58-player-module-roadmap.md), ABI 32 foundation (N32-001..003). The Rust side is
// rust/crates/terraria_rs/src/player.rs; every struct here mirrors one there field for field (the record itself is
// generated: PlayerRecord.g.cs), and the layout is checked against trs_player_layout at first use.
//
// The rewriter mode player-unit-boundaries turns every entry method of Player (Update and the movement helpers, the
// table in player.rs) into a wrapper over its managed body (<Name>CSharp) that calls one of the Run* hooks below. A
// hook runs the native pump when PLAYER_LIVE=1 (or RUST_LIVE=1), PLAYER_UPDATE_OFF is not 1 and trs_player_update_route
// admits the entry; otherwise, and on any native failure (the player record, the statics and Main.rand are restored
// first, logged once per entry), it runs the managed body. The same mode moves Update's local-input block into
// Update_ReadInput(int i), which the native body CALLs: reading input stays managed.
//
// Units add their presentation and service ids in their own files (PlayerUnit<N><Name>.cs) as implementations of the
// PresentationUnit<N> / ServiceUnit<N> partials declared at the end of this file (ids 200000 + N * 1000 + n).

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerWorldInput
{
	internal int NetMode, MyPlayer, MaxTilesX, MaxTilesY;
	internal uint GameUpdateCount;
	internal ulong EverLastingTicker;
	internal double Time, WorldSurface, RockLayer;
	internal float BottomWorld, RightWorld, LeftWorld, TopWorld;
	internal int SpawnTileX, SpawnTileY;
	internal float WindSpeedCurrent, WindPhysicsStrength;
	internal int MouseX, MouseY;
	internal float ScreenPositionX, ScreenPositionY;
	internal int ScreenWidth, ScreenHeight, NpcShop, InvasionType;
	internal ulong WorldFlags;
	internal float DebuffTimeMultiplier; // ABI 34: GameDifficultyData.DebuffTimeMultiplier.Sample(Main.Difficulty)
	internal int DayRate; // ABI 34: Main.dayRate
	internal int MoonPhase; // 8c1 part 13: Main.moonPhase (was reserved)
	internal float CloudAlpha; // 8c1 part 13: Main.cloudAlpha (was reserved)
	internal NativePlayerLocalInput Local; // 8d1a3 (plan 70, decision 29): the local player's input channel (was reserved[4])
}

/// 8d1a3 (plan 70, decision 29): the local player's input channel, the mirror of `PlayerLocalInput` (player.rs), 80 bytes.
/// `Commands` holds four records of 16 bytes (kind u16, reserved u16, ints i32 x 3); the host writes none (zero), since
/// vanilla keeps no command state. The words are the ones `SimInput.Capture` built for the local player (`SimInput.LocalWords`).
[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerLocalInput
{
	internal int Player; // whoAmI of Main.myPlayer
	internal uint Controls, Requests; // PlayerInput.controls and requests
	internal byte LightBits, CommandCount; // PlayerInput.light_bits; valid command records (0 for the host)
	internal byte Reserved0, Reserved1;
	internal fixed byte Commands[64];
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerStatics
{
	internal int JumpHeight;
	internal float JumpSpeed, DefaultGravity, OriginalRunSpeed;
	internal int TileRangeX, TileRangeY, TileTargetX, TileTargetY, TaxRate, CrystalLeafDamage, CrystalLeafKB, ManaSickTime;
	internal int FlexibleWandRandomSeed, FlexibleWandCycleOffset, FlexibleWandLastPositionX, FlexibleWandLastPositionY;
	internal byte LastPound, DeadForGood;
	// Collision.up/down/stair/stairFall/sloping/honey/shimmer as bits 0..6 (player.rs COLLISION_*).
	internal byte Collision, Reserved1;
	internal fixed int ReservedInts[8];
	// ABI 42 (plan 61): the player's mount state (Player.mount), packed and written back with the statics.
	internal NativeMountRecord Mount;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerFacts
{
	internal int SelectedItem;
	internal int HeldType, HeldStack, HeldDamage, HeldCrit, HeldPick, HeldAxe, HeldHammer, HeldCreateTile, HeldCreateWall, HeldMountType;
	internal int HeldHoldStyle, HeldUseStyle, HeldUseTime, HeldUseAnimation, HeldShoot, HeldFishingPole, HeldTileBoost;
	internal uint HeldFlags;
	internal fixed int ArmorType[6];
	internal fixed int ArmorSlot[6];
	internal int MountType, MountFlyTime, MountExtraFall, MountHeightBoost, MountPlayerOffset, MountPlayerOffsetHitbox, MountJumpHeight;
	internal float MountJumpSpeed, MountRunSpeed, MountDashSpeed, MountAcceleration, MountFallDamage;
	internal int MountSizeX, MountSizeY;
	internal uint MountFlags, HelperFlags;
	internal int StoolHeightBoost, StoolVisualYOffset, MountPlayerXOffset, MountPlayerHeadOffset;
	internal uint HideVisibleAccessory; // ABI 34: hideVisibleAccessory[k] as bit k
	internal float MinecartTextureWidth, MinecartWheelOffsetX, MinecartWheelOffsetY, MinecartMagnetOffsetX, MinecartMagnetOffsetY; // ABI 42 unit 47: MinecartSettings
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerProjectilePeer
{
	internal byte Active, Flags, Reserved1, Reserved2; // Flags (ABI 34): 1 WipableTurret, 2 minion, 4 sentry
	internal int Index, Owner, Type, AiStyle;
	internal float PositionX, PositionY, VelocityX, VelocityY;
	internal int Width, Height;
	internal fixed float Ai[3];
	internal fixed float LocalAi[3];
	internal int TimeLeft, Damage;
	internal int OriginalDamage; // ABI 34
	internal float KnockBack; // ABI 34
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerHostResult
{
	internal int Status, IntValue;
	internal float FloatValue;
	internal byte BoolValue, RecordChanged, Reserved0, Reserved1;
	internal fixed int Ints[8];
	internal fixed float Floats[8];
	internal NativePlayerFacts Facts;
	internal NativePlayerStatics Statics;
	internal NativePlayerRecord Record;
	internal NativeNpcRng Rng;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerState
{
	internal uint Version;
	internal ushort Phase, Waiting;
	internal int Steps, Entry;
	internal fixed int Scratch[8];
	internal fixed float ScratchF[8];
	internal fixed int Extra[16];
	internal fixed int Locals[32];
	internal fixed float LocalsF[16];
	internal ulong ItemDirty, ItemDirtyHi; // item-table rows native code wrote (bit = row; ABI 34: a u128, rows 64..100 in ItemDirtyHi), applied by the host
	internal NativeNpcRng Rng;
	internal NativePlayerWorldInput Input;
	internal NativePlayerFacts Facts;
	internal NativePlayerStatics Statics;
	internal NativeNpcCommand Args;
	internal NativePlayerRecord Record;
}

/// ABI 33: one row of the item table (player.rs PlayerItemRow): the generated item record plus the ItemID.Sets facts of
/// its type. Rows 0..58 are Player.inventory, 59 and 60 the running entry's loose Item arguments.
[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePlayerItemRow
{
	internal NativeItemRecord Record;
	internal ulong Sets;
	internal int ExtractinatorMode, StaffMinionSlots, SortingPriorityRopes;
	internal byte Present, Reserved0, Reserved1, Reserved2;
	internal fixed int ReservedInts[4];
}

/// Entry ids, numbered once in player.rs (PLAYER_ENTRY_*). The rewriter writes these names into the wrappers.
internal static class PlayerEntry
{
	internal const int SelfTest = 1;
	internal const int Update = 16;
	internal const int HorizontalMovement = 96, CanBePushedByWind = 97, TryUsingDiggerCart = 98, MowTheLawn = 99, MowGrassTile = 100;
	internal const int JumpMovement = 112, UpdateJumpHeight = 113, RefreshDoubleJumps = 114, CancelJumpVisuals = 115;
	internal const int DashMovement = 128;
	internal const int WingMovement = 144, WingAirLogicTweaks = 145, CarpetMovement = 146, WallClimbMovement = 147, WallslideMovement = 148, RollerSkateMovement = 149;
	internal const int GrappleMovement = 160, StickyMovement = 161, FindPulley = 162, CanMoveForwardOnRope = 163, QueenSlimeHookTeleport = 164;
	internal const int WetCollision = 176, DryCollision = 177, SlopingCollision = 178, SlopeDownMovement = 179, TryFloatingInFluid = 180, CheckDrowning = 181, TryToShimmerUnstuck = 182, ShimmerUnstuck = 183;
	internal const int UpdateTouchingTiles = 192, TryBouncingBlocks = 193, CheckCrackedBrickBreak = 194, CheckIceBreak = 195, ApplyTouchDamage = 196, BordersMovement = 197, TryLandingOnDetonator = 198, UpdateNetOffset = 199, ResizeHitbox = 200, UpdateControlHolds = 201, FloorVisuals = 202, ResetFloorFlags = 203;
	// ABI 33: ItemCheck (units 13..24). Arguments and outputs follow player.rs's "ABI 33" table.
	internal const int ItemCheckWrapped = 208, ItemCheck = 209, HandleMount = 210, AutoReuseLogic = 211, HackHoldStyles = 212, TryAllowingItemReuse = 213, ApplyReuseDelay = 214, StartActualUse = 215, AnimateAndGetItemFrame = 216, ManageRightClickFeatures = 217, TryTogglingShield = 218, ChangeDir = 219, StartChannelingItem = 220, TryUpdateChannel = 221, TryCancelChannel = 222, TryUsingFoxsparksAbility = 223; // unit 13 use
	internal const int TryStartUse = 224, CanUse = 225, CheckMana = 226, ApplyManaRegenDelay = 227, ApplyPotionDelay = 228, ApplyLifeAndOrMana = 229, GetWeaponKnockback = 230, GetWeaponCrit = 231, GetWeaponDamage = 232, HasAmmo = 233, PickAmmo = 234, PayDd2CrystalsBeforeUse = 235, SummonItemCheck = 236, TryApplyManaHeat = 237, GetSlowMagicUseTime = 238; // unit 14 gate
	internal const int ApplyUseStyle = 240, ApplyHoldStyle = 241, ApplyItemPositionOffsetFromMount = 242, ApplyHeadOffsetFromMount = 243, GetAdjustedItemScale = 244, ApplyRangeCompensation = 245, CanVisuallyHoldItem = 246, FlipItemLocationForGravity = 247, GetArmPosition = 248; // unit 15 styles
	internal const int GetMeleeHitbox = 256, MeleeHitNpcs = 257, MeleeHitPvp = 258, ProcessHitAgainstNpc = 259, EmitHammushProjectiles = 260, CatchCritters = 261, ResetMeleeHitCooldowns = 262, UpdateMeleeHitCooldowns = 263, ApplyAttackCooldown = 264, CanHitNpcWithMeleeHit = 265, SetMeleeHitCooldown = 266, TakeDamageFromJellyfish = 267, HasNpcBannerBuff = 268; // unit 16 melee
	internal const int Shoot = 272, SilentlyShootItem = 273, FindSentryRestingSpot = 274, LimitPointToReachableArea = 275, GetFarthestSpawnPositionOnLine = 276, PackGemStaffFeatures = 277; // unit 17 shoot_a
	internal const int DestroyOldestProximityMines = 288, FindSharpTearsSpot = 289, MinionAltFeatureUse = 290, TurretAltFeatureUse = 291; // unit 18 shoot_b
	internal const int TryPlacingGolfBallNearTee = 304, GetPreferredGolfBallToUse = 305, GetZenithTarget = 306; // unit 19 shoot_c
	internal const int UseMiningTools = 320, PickTile = 321, PickWall = 322, GetOtherPlayersPickTile = 323, HasEnoughPickPowerToHurtTile = 324, IsTargetTileInItemRange = 325, IsNearFairy = 326, IsNearNpc = 327, UseLawnMower = 328, TryDestroyingDrones = 329, UseTeleportRod = 330, TryReplantingHerbs = 331, ClearMiningCacheAt = 332, GetTargetTileWithReverseGravity = 333; // unit 20 mining
	internal const int PlaceThing = 336, UpdatePlacementPreview = 337, BiomeTorchPlaceStyle = 338, BiomeTorchHoldStyle = 339, BiomeCampfirePlaceStyle = 340, BiomeCampfireHoldStyle = 341, TorchGodsFlavor = 342, ConsumeFlexibleWandMaterial = 343, GetPlacementPreviewOpacity = 344; // unit 21 place_tiles
	internal const int PlaceWalls = 352, PlaceLockChest = 353, PlaceItemInExtractinator = 354, PlaceXMasTreeTops = 355, PlaceCannonBall = 356, PlacePaintScraper = 357, PlacePaintRoller = 358, PlacePaintbrush = 359, BlockPlacementForAssortedThings = 360, CheckRopeUsability = 361, CheckWandUsability = 362, CheckFlexibleWand = 363, CheckGamepadTorchUsability = 364, TryPainting = 365, ShootFromCannon = 366; // unit 22 place_misc
	internal const int UseBuckets = 368, UseWiringTools = 369, CanDoWireStuffHere = 370, PullFishingBobbers = 371, ReleaseCritter = 372, FishingGetBait = 373, PutItemInInventoryFromItemUsage = 374, HorsemansBladeSpawnPumpkin = 375; // unit 23 tools
	internal const int OwnerOnlyCode = 384, ApplyPetBuffs = 385, FreeUpPetsAndMinions = 386, UseBossSpawners = 387, UseEventItems = 388; // unit 24 owner
	// ABI 34: buffs, equipment, set bonuses, luck, regen (units 25..36). Arguments and outputs follow player.rs's "ABI 34" table.
	internal const int UpdateBuffs = 400; // units 25..27 (segments A/B/C)
	internal const int AddBuff = 448, DelBuff = 449, ClearBuff = 450, FindBuffIndex = 451, CountBuffs = 452, UpdateHungerBuffs = 453, TryToResetHungerToNeutral = 454, UpdateStarvingState = 455, UpdateProjectileCaches = 456, ResetProjectileCaches = 457, UpdateImmunity = 458, AdjustRemainingPotionSickness = 459, UpdateAbigailStatus = 460, UpdateStormTigerStatus = 461; // unit 28 buff_ops
	internal const int ResetEffects = 464, UpdatePermanentBoosters = 465; // unit 29 reset
	internal const int UpdateEquips = 480, GrantPrefixBenefits = 481, ApplyEquipVanity = 482, IsItemSlotUnlockedAndUsable = 483, RefreshInfoAccsFromItemType = 484, RefreshMechanicalAccsFromItemType = 485, RefreshAutoKitingFromItemTypeAndSlot = 486, RefreshInfoAccsFromTeamPlayers = 487, CanUseStressBall = 488, SpawnHallucination = 489; // unit 30 equips
	internal const int GrantArmorBenefits = 496; // unit 31 armor
	internal const int ApplyEquipFunctional = 512; // units 32..33 (segments A/B)
	internal const int UpdateArmorSets = 544, UpdateTimerCrit = 545, UpdateSnappingStone = 546, UpdateSnakeBand = 547, UpdateAmmoCycler = 548, UpdateSentryBackpack = 549, UpdateHarpyCharm = 550, UpdateMaxTurrets = 551, CapAttackSpeeds = 552; // unit 34 sets
	internal const int UpdateLuck = 560, UpdateLuckFactors = 561, RecalculateLuck = 562, RollLuck = 563, RollBadLuck = 564, RollOnlyBadLuck = 565, RollBadLuckExtreme = 566, RollOnlyBadLuckExtreme = 567, AddCoinLuck = 568, UpdateSunScorch = 569, UpdateBiomes = 570; // unit 35 luck
	internal const int UpdateLifeRegen = 576, UpdateManaRegen = 577, ApplyManaRegenerationDelay = 578, HurtLifeRegen = 579; // unit 36 regen
	// ABI 35 (plans/player-abi35-brief.md): unit 37 hurt, 38 dodge_dead_ghost, 39 spawn, 40 teleport, 41 status, 42 onhit_contact.
	internal const int Hurt = 592, KillMe = 593, KillMeForGood = 594, KillMeDustExplosion = 595; // unit 37 hurt
	internal const int ShadowDodge = 608, BrainOfConfusionDodge = 609, NinjaDodge = 610, UpdateDead = 611, Ghost = 612, SetOrRequestSpectating = 613; // unit 38 dodge_dead_ghost
	internal const int Spawn = 624, SpawnSetPositionAtWorldSpawn = 625, SpawnSetPosition = 626, SpawnSetPositionAtTeamSpawn = 627, SpawnForceClearArea = 628, CheckSpawn = 629, CheckSpawnInternal = 630, FindSpawn = 631, RemoveSpawn = 632, ChangeSpawn = 633; // unit 39 spawn
	internal const int Teleport = 640, MagicConch = 641, ShellphoneSpawn = 642, DemonConch = 643, TeleportationPotion = 644; // unit 40 teleport
	internal const int StatusFromNpc = 656, StatusToNpc = 657, StatusToPlayerPvP = 658; // unit 41 status
	internal const int OnHit = 672, CollideWithNpcs = 673, ApplyDamageToNpcByIdentifier = 674, ApplyDamageToNpc = 675, GiveImmuneTimeForCollisionAttack = 676, CanNpcBeHitByPlayerOrPlayerProjectile = 677; // unit 42 onhit_contact
	internal const int MountDismount = 880, MountSetMount = 881, MountTryDismount = 882, MountCheckBuff = 883, MountTryEarlyDismount = 884, MountUpdateFrame = 885, MountUpdateEffects = 886,
		MountHover = 887, MountUpdateDrill = 888, MountUseDrill = 889, MountUseAbility = 890, MountAimAbility = 891, MountStartAbilityCharge = 892; // unit 55 mount (ABI 42)
	internal const int SlotRight = 896; // unit 56 slot (plan 70 8d2a-4a): ItemSlot.RightClick
	internal const int SlotLeft = 897; // unit 56 slot (plan 70 8d2a-4b): ItemSlot.LeftClick
	internal const int SlotAlt = 898; // unit 56 slot (plan 70 8d2b): OverrideLeftClick's trash case (cursor 6), kind D
	internal const int SlotToggle = 899; // unit 56 slot (plan 70 8d2b): OverrideLeftClick's favourite case (cursor 3), kind A
	internal const int SlotEquip = 900; // unit 56 slot (plan 70 8d2c): RightClick's equipment branches (TryItemSwap, SwapEquip), kind E
	internal const int SlotHide = 901; // unit 56 slot (plan 70 8d2d): the hide-icon clicks of the equipment pages, kind F
	internal const int ChestButton = 902; // unit 56 slot (plan 70 8d2e E-a): the chest panel's buttons, kind G (button 4 native, 0-3 declined)
	internal const int InvSort = 903; // unit 56 slot (plan 70 8d4b, decision 58): the inventory sort button, kind I (command kind 9)
	internal const int RocketBootVisuals = 944, WingAirVisuals = 945, UpdateArmorLights = 946, Yoraiz0rEye = 947, UpdateHairDyeDust = 948, UpdateParticles = 949, UpdateAdvancedShadows = 950, UpdateSocialShadow = 951, DeadCellsBeheaded = 952, ResetVisibleAccessories = 953; // unit 59 visuals (plan 72 10b-8 part 3)
	internal const int QuickGrapple = 976, WOFTongue = 977, PurgeDD2EnergyCrystals = 978, GrabItems = 979, UpdatePortableStoolUsage = 983, TryPortalJumping = 984, UpdatePetLight = 985, UpdateMinionTarget = 986, UpdateDyes = 987, UpdatePet = 988, RemoveAllGrapplingHooks = 989, SelectedUpdate = 990, SelectedSelect = 991; // unit 61 misc (plan 72 10b-8 part 4)
	internal const int UpdateMiscCounter = 980, CanConsumeConsumableItem = 981, UpdateBootVisualEffects = 982; // unit 61 (plan 72 10b-8 part 5 (a))
	internal const int QuickBuff = 960, QuickMount = 961; // unit 60 quick (plan 72 10b-8)
	internal const int WingFrame = 928, PlayerFrame = 929; // unit 58 frame (plan 72 10b-8 part 1-2): WingFrame(bool wingFlap), PlayerFrame()
	internal const int FirstItemEntry = 208;
	internal const int Slots = 992; // 62 units * 16 (units 43..54 are the item pump's: never routed here); 992 = Rust PLAYER_ENTRY_SLOTS (plan 72 10b-8: units 58, 59, 60 and 61 added; 10a.6: was 912, entries 912+ crashed the arrays)
}

internal static unsafe partial class PlayerBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_layout(out int recordSize, out int inputSize, out int factsSize, out int stateSize, out int hostSize, out int projectileSize, out int staticsSize, out int recordFields, out int itemRowSize);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_update_route(int entry);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern uint* trs_player_set_lazy(IntPtr refill);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern void trs_mem_copy(byte* to, byte* from, UIntPtr n);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mem_same(byte* a, byte* b, UIntPtr n);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern void trs_mem_zero(byte* to, UIntPtr n);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_native_failed(int entry, int who);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_item_rows(int entry);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_armor_family_type(int index); // ABI 34 apparatus, counting only
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern ulong trs_player_armor_native_count(int itemType); // ABI 34 apparatus, counting only
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_set_buff_table(NativePlayerBuffInfo* rows, int count, int rowSize);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_update_start(NativeNpcCommand* args, NativePlayerRecord* record, NativePlayerFacts* facts, NativePlayerStatics* statics, NativePlayerWorldInput* input, NativeNpcRng* rng, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, NativePlayerProjectilePeer* projectiles, int projectileCount, NativePlayerItemRow* items, int itemCount, NativePlayerState* state, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_update_resume(NativePlayerState* state, NativePlayerHostResult* host, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, NativePlayerProjectilePeer* projectiles, int projectileCount, NativePlayerItemRow* items, int itemCount, NativePlayerState* outputState, NativeNpcCommand* command);

	private const int PlayerSlots = 255, NpcSlots = 200, ProjectileSlots = 1000, MaxSteps = 4096;
	private const int ServiceSelfTestEcho = 200000, ServiceArmorSetBonus = 200001;
	private const int StatusUnsupported = -101, StatusTooManySteps = -102;

	private static readonly bool _updateOff = PortDiagEnv.Get("PLAYER_UPDATE_OFF") == "1";
	private static int _ready = -1; // -1 not checked, 0 native path disabled, 1 ready
	private static readonly sbyte[] _route = new sbyte[PlayerEntry.Slots]; // 0 unknown, 1 native, 2 managed
	private static readonly long[] _native = new long[PlayerEntry.Slots], _managed = new long[PlayerEntry.Slots], _failures = new long[PlayerEntry.Slots];
	// ABI 34 per-family routing (apparatus, counting only): calls the native path declined for this call (Rust answered
	// PlayerDeclined, the managed body ran). A decline is not a failure: nothing was mutated and nothing is rolled back.
	private const int PlayerDeclined = -9; // PLAYER_ERR_DECLINED in player.rs
	private static readonly long[] _declined = new long[PlayerEntry.Slots];
	// CALL 630: entries that threw the pristine exception natively (counted; the exception left the entry).
	private static readonly long[] _thrown = new long[PlayerEntry.Slots];
	private static readonly HashSet<int> _thrownEntries = new HashSet<int>();
	/// Per-family-1-type native completions and their sum, read from Rust (the list is Rust's; nothing here repeats it).
	/// ABI 34 fixture accessors (counting and comparison only): the family-1 type at index i (0 at the end).
	internal static int ArmorFamilyTypeAt(int index) => trs_player_armor_family_type(index);
	internal static void ArmorFamilyCounts(out int types, out ulong sum, out int zeros, List<string> lines)
	{
		types = 0; sum = 0; zeros = 0;
		for (int i = 0; ; i++)
		{
			int t = trs_player_armor_family_type(i);
			if (t == 0) break;
			ulong n = trs_player_armor_native_count(t);
			types++; sum += n; if (n == 0) zeros++;
			lines.Add(t + ":" + n);
		}
	}
	internal static long DeclinedCalls(int entry) => entry >= 0 && entry < PlayerEntry.Slots ? _declined[entry] : 0;
	private static readonly HashSet<int> _failedEntries = new HashSet<int>();
	private static NativeNpcPlayer[] _players;
	private static NativeNpcPeer[] _peers;
	private static NativePlayerProjectilePeer[] _projectiles;
	private static long _contextTick = -1;
	private static int _selfTestServiceDraw;

	// The pump state and host result are ~17 KB each: kept off the stack, one pair per nesting depth (a CALL can run
	// another hooked method, which starts its own pump).
	private static readonly List<IntPtr> _buffers = new List<IntPtr>();
	private static int _depth;

	private static byte B(bool value) => value ? (byte)1 : (byte)0;

	/// `PLAYER_CENSUS=1` (N32-012) also counts the managed calls of the arm without `PLAYER_LIVE`, so the census line shows
	/// which entries the script reached on either arm. Counting only: nothing the game reads changes.
	internal static readonly bool CensusCounting = PortDiagEnv.Get("PLAYER_CENSUS") == "1";

	private static void CountOff(int entry)
	{
		if (CensusCounting && entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++;
	}

	// Units 1-5 are the five segments of one entry (16, `Update`), so the per-entry counters cannot tell them apart. A
	// native `Update` run marks the segments it yielded a command from (phase / 1000), and a failed run is charged to the
	// segment of its last phase.
	private static readonly long[] _bodySegmentRuns = new long[5], _bodySegmentFailures = new long[5];
	private static int _bodySegmentsSeen, _bodyLastPhase = -1;

	private static int BodySegment(int phase) => Math.Max(0, Math.Min(4, phase / 1000));

	// ---------------------------------------------------------------------------------------------------------------
	// The hooks the rewritten wrappers call. Each costs one cached flag check in the default arm.

	internal static void RunVoid(Player p, int entry, Action managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(); return; }
		NativeNpcCommand args = default;
		if (!TryEntry(p, entry, ref args, out _)) managed();
	}

	internal static void RunVoidInt(Player p, int entry, int a, Action<int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a;
		if (!TryEntry(p, entry, ref args, out _)) managed(a);
	}

	internal static void RunVoidBool(Player p, int entry, bool a, Action<bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0;
		if (!TryEntry(p, entry, ref args, out _)) managed(a);
	}

	internal static void RunVoidBool2(Player p, int entry, bool a, bool b, Action<bool, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a, b); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0; args.Ints[1] = b ? 1 : 0;
		if (!TryEntry(p, entry, ref args, out _)) managed(a, b);
	}

	internal static void RunVoidBool2Float(Player p, int entry, bool a, bool b, float f, Action<bool, bool, float> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a, b, f); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0; args.Ints[1] = b ? 1 : 0; args.Floats[0] = f;
		if (!TryEntry(p, entry, ref args, out _)) managed(a, b, f);
	}

	internal static void RunVoidInt3(Player p, int entry, int a, int b, int c, Action<int, int, int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a, b, c); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a; args.Ints[1] = b; args.Ints[2] = c;
		if (!TryEntry(p, entry, ref args, out _)) managed(a, b, c);
	}

	internal static void RunVoidVector(Player p, int entry, Vector2 v, Action<Vector2> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(v); return; }
		NativeNpcCommand args = default;
		args.Floats[0] = v.X; args.Floats[1] = v.Y;
		if (!TryEntry(p, entry, ref args, out _)) managed(v);
	}

	internal static bool RunRetBool(Player p, int entry, Func<bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return managed(); }
		NativeNpcCommand args = default;
		if (!TryEntry(p, entry, ref args, out NativeNpcCommand done)) return managed();
		return done.Ints[0] != 0;
	}

	internal static bool RunRetBoolInt3(Player p, int entry, int a, int b, int c, Func<int, int, int, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return managed(a, b, c); }
		NativeNpcCommand args = default;
		args.Ints[0] = a; args.Ints[1] = b; args.Ints[2] = c;
		if (!TryEntry(p, entry, ref args, out NativeNpcCommand done)) return managed(a, b, c);
		return done.Ints[0] != 0;
	}

	internal static string Summary()
	{
		long native = 0, managed = 0, failures = 0;
		List<string> units = new List<string>();
		for (int u = 0; u < UnitNames.Length; u++)
		{
			long n = 0, m = 0, f = 0;
			for (int e = u * 16; e < u * 16 + 16 && e < PlayerEntry.Slots; e++) { n += _native[e] + NestedRuns(e); m += _managed[e]; f += _failures[e] + NestedFailures(e); }
			native += n; managed += m; failures += f;
			if (n > 0 || m > 0 || f > 0) units.Add(u + "-" + UnitNames[u] + ":" + n + "/" + m + "/" + f);
		}
		string segments = "";
		for (int k = 0; k < 5; k++) if (_bodySegmentRuns[k] > 0 || _bodySegmentFailures[k] > 0) segments += (segments.Length == 0 ? "" : " ") + (k + 1) + ":" + _bodySegmentRuns[k] + "/" + _bodySegmentFailures[k];
		List<string> entries = new List<string>();
		for (int e = 0; e < PlayerEntry.Slots; e++) if (_native[e] + NestedRuns(e) > 0) entries.Add(e + ":" + (_native[e] + NestedRuns(e)));
		return "[PLAYER] update: native=" + native + " managed=" + managed + " failures=" + failures + (_updateOff ? " (PLAYER_UPDATE_OFF)" : "") + " ready=" + _ready
			+ " units(native/managed/failures)=" + (units.Count == 0 ? "none" : string.Join(" ", units))
			+ " nativeEntries=" + (entries.Count == 0 ? "none" : string.Join(",", entries))
			+ " bodySegments(yielded/failed)=" + (segments.Length == 0 ? "none" : segments)
			+ (_failedEntries.Count == 0 ? "" : " failedEntries=" + string.Join(",", _failedEntries));
	}

	private static readonly string[] UnitNames = { "shared", "body1-5", "unused2", "unused3", "unused4", "unused5", "horizontal", "jump", "dash", "wings", "grapple", "liquid", "tiles",
		"use", "gate", "styles", "melee", "shootA", "shootB", "shootC", "mining", "placeTiles", "placeMisc", "tools", "owner",
		"buffsA", "buffsB", "buffsC", "buffOps", "reset", "equips", "armor", "equipFuncA", "equipFuncB", "sets", "luck", "regen",
		"hurt", "dodgeDeadGhost", "spawn", "teleport", "status", "onhitContact",
		"item43", "item44", "item45", "item46", "item47", "item48", "item49", "item50", "item51", "item52", "item53", "item54", "mount", "slot" };
	internal static int UnitCount => UnitNames.Length;

	internal static long NativeCalls(int entry) => entry >= 0 && entry < PlayerEntry.Slots ? _native[entry] + NestedRuns(entry) : 0;
	internal static long ManagedCalls(int entry) => entry >= 0 && entry < PlayerEntry.Slots ? _managed[entry] : 0;
	internal static long Failures(int entry) => entry >= 0 && entry < PlayerEntry.Slots ? _failures[entry] + NestedFailures(entry) : 0;
	internal static long BodySegmentRuns(int segment) => segment >= 0 && segment < 5 ? _bodySegmentRuns[segment] : 0;
	internal static long BodySegmentFailures(int segment) => segment >= 0 && segment < 5 ? _bodySegmentFailures[segment] : 0;
	internal static string UnitName(int unit) => unit >= 0 && unit < UnitNames.Length ? UnitNames[unit] : "?";

	// ---------------------------------------------------------------------------------------------------------------

	private static bool TryEntry(Player p, int entry, ref NativeNpcCommand args, out NativeNpcCommand done)
	{
		done = default;
		if (MinecartSweep.Pending && _depth == 0) MinecartSweep.RunWhenReady();
		if (_updateOff || p == null || !Routed(entry) || !Ready() || (entry == PlayerEntry.Update && SyncNestedThen()) || !RunNative(p, entry, ref args, out done))
		{
			if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++;
			return false;
		}
		_native[entry]++;
		return true;
	}

	/// Plan 72 10b-8 counter hook: the nested driver's switches and counters are synced before every Update (always false: the Update goes on).
	private static bool SyncNestedThen() { SyncNested(); return false; }

	private static bool Routed(int entry)
	{
		if (entry < 0 || entry >= _route.Length) return false;
		sbyte r = _route[entry];
		if (r == 0)
		{
			if (!Rust.Available()) return false;
			r = (sbyte)(trs_player_update_route(entry) != 0 ? 1 : 2);
			_route[entry] = r;
		}
		return r == 1;
	}

	// Startup: layout check, record self-checks, pump self-check. Any failure disables the native path (logged once);
	// the game continues on the managed player code.
	private static bool Ready()
	{
		if (_ready >= 0) return _ready == 1;
		_ready = 0;
		try
		{
			if (!Rust.Available()) { Console.WriteLine("[PLAYER] native library unavailable; the player stays managed"); return false; }
			// The client can reach this before Mount.Initialize; wait for the mount table instead of failing for good.
			if (!MountRecordBridge.MountsLoaded) { _ready = -1; return false; }
			if (trs_player_layout(out int rs, out int ins, out int fs, out int ss, out int hs, out int ps, out int sts, out int fields, out int irs) != 0
				|| rs != sizeof(NativePlayerRecord) || ins != sizeof(NativePlayerWorldInput) || fs != sizeof(NativePlayerFacts) || ss != sizeof(NativePlayerState)
				|| hs != sizeof(NativePlayerHostResult) || ps != sizeof(NativePlayerProjectilePeer) || sts != sizeof(NativePlayerStatics) || fields != RecordFieldCount
				|| irs != sizeof(NativePlayerItemRow))
			{
				Console.WriteLine("[PLAYER] layout mismatch: native=" + rs + "/" + ins + "/" + fs + "/" + ss + "/" + hs + "/" + ps + "/" + sts + "/" + fields + "/" + irs
					+ " managed=" + sizeof(NativePlayerRecord) + "/" + sizeof(NativePlayerWorldInput) + "/" + sizeof(NativePlayerFacts) + "/" + sizeof(NativePlayerState) + "/" + sizeof(NativePlayerHostResult) + "/" + sizeof(NativePlayerProjectilePeer) + "/" + sizeof(NativePlayerStatics) + "/" + RecordFieldCount + "/" + sizeof(NativePlayerItemRow)
					+ "; the player stays managed");
				return false;
			}
			Console.WriteLine("[PLAYER] layout ok: record=" + rs + " (" + fields + " fields) input=" + ins + " facts=" + fs + " statics=" + sts + " state=" + ss + " host=" + hs + " projectile=" + ps + " itemRow=" + irs);
			_players = new NativeNpcPlayer[PlayerSlots];
			_peers = new NativeNpcPeer[NpcSlots];
			_projectiles = new NativePlayerProjectilePeer[ProjectileSlots];
			if (_stale == null) { _refill = Refill; _stale = trs_player_set_lazy(Marshal.GetFunctionPointerForDelegate(_refill)); }
			if (!RecordSelfCheck() || !ItemRecordBridge.SelfCheck() || !MountRecordBridge.SelfCheck() || !ItemEntrySelfCheck() || !PushBuffTable() || !ArmorSetBenefitsCheck() || !PumpSelfCheck()) return false;
			_ready = 1;
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[PLAYER] startup failed, the player stays managed: " + e);
			_ready = 0;
			return false;
		}
	}

	// Two checks on fresh Player objects (never the live ones; Main.rand is saved and restored around them):
	// 1. round trip: Pack -> Apply -> Pack of a constructed player is byte-identical;
	// 2. mapping: a record filled with a distinct value per field (of the field's kind) survives Apply -> Pack, which
	//    catches a field packed from one member and applied to another.
	private static bool RecordSelfCheck()
	{
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		string roundTrip = "?", mapping = "?";
		bool ok = false;
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			Player fresh = new Player();
			fresh.whoAmI = PlayerSlots - 1;
			NativePlayerRecord a = default, b = default;
			Pack(fresh, ref a);
			Apply(fresh, ref a);
			Pack(fresh, ref b);
			string first = FirstDifference(&a, &b);
			roundTrip = first == null ? "same" : "differs at " + first;
			NativePlayerRecord noisy = default, back = default;
			FillDistinct(&noisy);
			Player target = new Player();
			Apply(target, ref noisy);
			Pack(target, ref back);
			string firstMap = FirstDifference(&noisy, &back);
			mapping = firstMap == null ? "same" : "differs at " + firstMap;
			ok = first == null && firstMap == null && haveRng;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine("[PLAYER] record self-check: " + RecordFieldCount + " fields, round trip " + roundTrip + ", per-field mapping " + mapping + (haveRng ? "" : " (Main.rand not saved)"));
		return ok;
	}

	private static string FirstDifference(NativePlayerRecord* a, NativePlayerRecord* b)
	{
		byte* x = (byte*)a, y = (byte*)b;
		for (int i = 0; i < sizeof(NativePlayerRecord); i++)
		{
			if (x[i] == y[i]) continue;
			bool native = false;
			foreach (var f in RecordLayout)
			{
				if (i < f.Offset || i >= f.Offset + f.Size) continue;
				// A native-only field (the step 0b extension slot) has no managed field: it is not compared.
				if (f.Kind == "native") { native = true; i = f.Offset + f.Size - 1; break; }
				return f.Name + " (byte " + (i - f.Offset) + ")";
			}
			if (native) continue;
			return "byte " + i;
		}
		return null;
	}

	// Flag count of a bit-set field from the generated RecordBitLengths (the word size when the name is not listed).
	private static int BitsLength(string name, int wordBits)
	{
		foreach (var b in RecordBitLengths) if (b.Name == name) return b.Bits;
		return wordBits;
	}

	private static void FillDistinct(NativePlayerRecord* r)
	{
		byte* bytes = (byte*)r;
		int k = 0;
		foreach (var f in RecordLayout)
		{
			byte* at = bytes + f.Offset;
			k++;
			switch (f.Kind)
			{
				case "bool": *at = (byte)(k % 3 == 0 ? 1 : 0); break;
				case "int1": *at = (byte)(k & 0x7F); break;
				case "int2": *(short*)at = (short)(k * 3); break;
				case "int4": *(int*)at = k * 7 + 1; break;
				case "int8": *(long*)at = k * 11L + 5; break;
				case "f4": *(float*)at = k * 0.5f + 0.25f; break;
				case "f8": *(double*)at = k * 0.25 + 0.125; break;
				case "pf": ((float*)at)[0] = k * 1.5f; ((float*)at)[1] = -k * 0.75f; break;
				case "pi": ((int*)at)[0] = k * 13; ((int*)at)[1] = -k * 5; break;
				case "ri": ((int*)at)[0] = k * 13; ((int*)at)[1] = -k * 5; ((int*)at)[2] = k * 3 + 1; ((int*)at)[3] = k + 7; break;
				case "ai": for (int j = 0; j < f.Size / 4; j++) ((int*)at)[j] = k * 1000 + j; break;
				case "av": for (int j = 0; j < f.Size / 4; j++) ((float*)at)[j] = k + j * 0.5f; break;
				case "bits":
				{
					int length = f.Name == "buffImmune" ? BuffID.Count : f.Name == "npcTypeNoAggro" ? NPCID.Count : f.Name == "nearbyTorch" ? TorchID.Count : BitsLength(f.Name, f.Size * 8);
					for (int bit = 0; bit < f.Size * 8; bit++) if (bit < length && (bit + k) % 3 == 0) ((uint*)at)[bit >> 5] |= 1u << (bit & 31);
					break;
				}
			}
		}
	}

	// Entry 1 on a fresh player: Rust draws Next(100), yields the echo service (which draws Main.rand.Next() from the
	// shared stream), then the no-op CALL (answers draw + 1), sets ghostDmg to the draw, adds 1 to the static jumpHeight
	// and finishes with DONE (draw, CALL answer, selectedItem, jumpHeight as packed). Main.rand and jumpHeight are
	// restored after.
	private static bool PumpSelfCheck()
	{
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved)) { Console.WriteLine("[PLAYER] pump self-check: Main.rand state unreadable"); return false; }
		int savedJumpHeight = Player.jumpHeight;
		bool ok = false;
		string detail = "";
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			UnifiedRandom reference = new UnifiedRandom(0);
			UnifiedRandomBridge.WriteManagedState(reference, savedInext, saved);
			int expectedDraw = reference.Next(100);
			int expectedServiceDraw = reference.Next();
			Player p = new Player();
			p.whoAmI = PlayerSlots - 1;
			_selfTestServiceDraw = int.MinValue;
			NativeNpcCommand args = default;
			int status = RunPump(p, PlayerEntry.SelfTest, ref args, out NativeNpcCommand done, out ushort lastKind, out int executed);
			ok = status == 0 && executed == 2 && done.Ints[0] == expectedDraw && done.Ints[1] == expectedDraw + 1 && done.Ints[2] == p.selectedItem
				&& done.Ints[3] == savedJumpHeight && Player.jumpHeight == savedJumpHeight + 1 && p.ghostDmg == expectedDraw && _selfTestServiceDraw == expectedServiceDraw;
			detail = "status=" + status + " executed=" + executed + " draw=" + done.Ints[0] + "/" + expectedDraw + " call=" + done.Ints[1] + " ghostDmg=" + p.ghostDmg
				+ " jumpHeight=" + done.Ints[3] + "->" + Player.jumpHeight + " serviceDraw=" + _selfTestServiceDraw + "/" + expectedServiceDraw;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
			Player.jumpHeight = savedJumpHeight;
		}
		Console.WriteLine(ok ? "[PLAYER] pump self-check ok (" + detail + ")" : "[PLAYER] pump self-check FAILED (" + detail + "); the player stays managed");
		return ok;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Context tables: packed at the first native call of a tick (keyed on Main.GameUpdateCount) and kept for the tick. A
	// command that changes another entity (spawn, strike, hurt, CALL, a service that writes one) calls InvalidateContext:
	// the running pump then repacks the tables in place before it resumes (RunPumpAt), and so does the next call. Every
	// pump of every depth points at the same arrays, so an outer pump sees what a nested one repacked.

	internal static void InvalidateContext() { _contextTick = -1; }

	// Plan 70, 8c1 part 11 (decision B): repack the context tables at the smart cursor lookup of the local player (see NpcBridge).
	internal static void RepackForLookup() { _contextTick = -1; EnsureContext(); }

	private static void EnsureContext()
	{
		long tick = Main.GameUpdateCount;
		if (tick == _contextTick) return;
		_contextTick = tick;
		PlayerTiming.Repack();
		for (int i = 0; i < PlayerSlots; i++) NpcBridge.PackPlayer(i, ref _players[i]);
		for (int i = 0; i < NpcSlots; i++) NpcBridge.PackPeer(Main.npc[i], i, ref _peers[i]);
		for (int i = 0; i < ProjectileSlots; i++) PackProjectile(i, ref _projectiles[i]);
	}

	// Plan step 11-0: the entity tables and the item table are packed only when native code reads them. Before a start or resume the
	// pump raises the stale bits (LazyEntities, LazyItems); the first native read calls Refill, which packs in place. The managed objects
	// do not change between the resume and that read except through host operations, which vanilla would see live too.
	private const uint LazyEntities = 1, LazyItems = 2;
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate void RefillFn(uint what);
	private static RefillFn _refill; // held: native code keeps its pointer
	private static uint* _stale;
	private static Player _lazyPlayer; private static int _lazyDepth, _lazyCount;
	private static Exception _lazyError; // an exception must not cross native frames: RunPumpAt rethrows it after the call

	private static void Refill(uint what)
	{
		try
		{
			long t0 = PlayerTiming.Now();
			if ((what & LazyEntities) != 0 && _quietState != null)
			{
				// The command before this read was skipped with its write-back: do that now, so the player's own row is current.
				ApplyStatics(_lazyPlayer, ref _quietState->Statics); ApplyChanged(_lazyPlayer, ref _quietState->Record, &_quietHost->Record);
				trs_mem_copy((byte*)&_quietHost->Record, (byte*)&_quietState->Record, (UIntPtr)sizeof(NativePlayerRecord));
				_quietState = null;
			}
			if ((what & LazyEntities) != 0) { EnsureContext(); PlayerTiming.Add(PlayerTiming.Context, t0); }
			else { RefillItems(_lazyPlayer, _lazyDepth, _lazyCount); PlayerTiming.Add(PlayerTiming.ItemsPack, t0); }
		}
		catch (Exception e) { _lazyError ??= e; }
	}

	/// Whether `n` bytes are equal (short runs inline: a native call costs more than the compare).
	private static bool SameBytes(byte* a, byte* b, int n)
	{
		if (n > 256) return trs_mem_same(a, b, (UIntPtr)n) != 0;
		int k = 0;
		for (; k + 8 <= n; k += 8) if (*(ulong*)(a + k) != *(ulong*)(b + k)) return false;
		for (; k < n; k++) if (a[k] != b[k]) return false;
		return true;
	}

	private static void PackProjectile(int i, ref NativePlayerProjectilePeer r)
	{
		r = default;
		r.Index = i;
		Projectile j = i < Main.projectile.Length ? Main.projectile[i] : null;
		if (j == null) return;
		r.Active = B(j.active); r.Owner = j.owner; r.Type = j.type; r.AiStyle = j.aiStyle;
		r.PositionX = j.position.X; r.PositionY = j.position.Y; r.VelocityX = j.velocity.X; r.VelocityY = j.velocity.Y;
		r.Width = j.width; r.Height = j.height;
		for (int k = 0; k < 3; k++) { r.Ai[k] = k < j.ai.Length ? j.ai[k] : 0f; r.LocalAi[k] = k < j.localAI.Length ? j.localAI[k] : 0f; }
		r.TimeLeft = j.timeLeft; r.Damage = j.damage;
		r.OriginalDamage = j.originalDamage; r.KnockBack = j.knockBack;
		r.Flags = (byte)((j.WipableTurret ? 1 : 0) | (j.minion ? 2 : 0) | (j.sentry ? 4 : 0) | (j.arrow ? 8 : 0));
	}

	private static NativePlayerWorldInput BuildInput()
	{
		NativePlayerWorldInput input = default;
		input.NetMode = Main.netMode; input.MyPlayer = Main.myPlayer; input.MaxTilesX = Main.maxTilesX; input.MaxTilesY = Main.maxTilesY;
		input.GameUpdateCount = Main.GameUpdateCount; input.EverLastingTicker = Main.EverLastingTicker;
		input.Time = Main.time; input.WorldSurface = Main.worldSurface; input.RockLayer = Main.rockLayer;
		input.BottomWorld = Main.bottomWorld; input.RightWorld = Main.rightWorld; input.LeftWorld = Main.leftWorld; input.TopWorld = Main.topWorld;
		input.SpawnTileX = Main.spawnTileX; input.SpawnTileY = Main.spawnTileY;
		input.WindSpeedCurrent = Main.windSpeedCurrent; input.WindPhysicsStrength = Main.windPhysicsStrength;
		input.MouseX = Main.mouseX; input.MouseY = Main.mouseY; input.ScreenPositionX = Main.screenPosition.X; input.ScreenPositionY = Main.screenPosition.Y;
		input.ScreenWidth = Main.screenWidth; input.ScreenHeight = Main.screenHeight; input.NpcShop = Main.npcShop; input.InvasionType = Main.invasionType;
		ulong w = 0;
		if (Main.dayTime) w |= 1UL << 0;
		if (Main.hardMode) w |= 1UL << 1;
		if (Main.expertMode) w |= 1UL << 2;
		if (Main.masterMode) w |= 1UL << 3;
		if (Main.getGoodWorld) w |= 1UL << 4;
		if (Main.remixWorld) w |= 1UL << 5;
		ItemDefaultsBridge.PushWorldConditions();
		if (Main.zenithWorld) w |= 1UL << 6;
		if (Main.dontStarveWorld) w |= 1UL << 7;
		if (Main.bloodMoon) w |= 1UL << 8;
		if (Main.eclipse) w |= 1UL << 9;
		if (Main.raining) w |= 1UL << 10;
		if (Main.slimeRain) w |= 1UL << 11;
		if (Main.pumpkinMoon) w |= 1UL << 12;
		if (Main.snowMoon) w |= 1UL << 13;
		if (Main.windPhysics) w |= 1UL << 14;
		if (Main.mapFullscreen) w |= 1UL << 15;
		if (DD2Event.Ongoing) w |= 1UL << 16;
		if (Sandstorm.Happening) w |= 1UL << 17;
		if (Main.noTrapsWorld) w |= 1UL << 18;
		if (Main.notTheBeesWorld) w |= 1UL << 19;
		if (Main.mouseItem == null || Main.mouseItem.IsAir) w |= 1UL << 20;
		if (Main.drawingPlayerChat) w |= 1UL << 21;
		if (Main.gameMenu) w |= 1UL << 22;
		if (Main.ReversedUpDownArmorSetBonuses) w |= 1UL << 23;
		if (LanternNight.LanternsUp) w |= 1UL << 24;
		if (Main.IsJourneyMode) w |= 1UL << 25;
		if (Terraria.Testing.DebugOptions.ManaV2) w |= 1UL << 26;
		if (BirthdayParty.PartyIsUp) w |= 1UL << 27;
		if (Main.tenthAnniversaryWorld) w |= 1UL << 28; // PLAYER_WORLD_TENTH_ANNIVERSARY
		if (LinkedLocal.Active) w |= 1UL << 29; // PLAYER_WORLD_LINKED_LOCAL (plan 72 10b): the linked host's local scope
		if (Main.gamePaused) w |= 1UL << 30; // PLAYER_WORLD_GAME_PAUSED (plan 72 10b-8 part 2)
		input.WorldFlags = w;
		input.DebuffTimeMultiplier = GameDifficultyData.DebuffTimeMultiplier.Sample(Main.Difficulty);
		input.DayRate = Main.dayRate;
		input.MoonPhase = Main.moonPhase; input.CloudAlpha = Main.cloudAlpha;
		// 8d1a3 (decision 29): the local player's words, from the same capture the sim records (SimInput.Capture); zero when none.
		SimHost.NativePlayerInput words = SimInput.LocalWords;
		input.Local.Player = Main.myPlayer; input.Local.Controls = words.Controls; input.Local.Requests = words.Requests;
		input.Local.LightBits = words.LightBits;
		// Plan 72, 10a.11: the linked client's hotbar lock toggle (command kind 1) reaches the player module through the local channel.
		// The other kinds are dispatched by LinkedLocal.ApplyCommand as entries, so only kind 1 records are copied here.
		if (LinkedLocal.Active)
		{
			byte[] up = HostTransport.Last;
			int n = Math.Min((int)up[13], 4), kept = 0;
			for (int k = 0; k < n; k++)
			{
				if ((up[16 + 16 * k] | (up[17 + 16 * k] << 8)) != 1) continue;
				for (int b = 0; b < 16; b++) input.Local.Commands[16 * kept + b] = up[16 + 16 * k + b];
				kept++;
			}
			input.Local.CommandCount = (byte)kept;
		}
		return input;
	}

	internal static void PackStatics(Player p, ref NativePlayerStatics s)
	{
		MountRecordBridge.Pack(p.mount, ref s.Mount);
		s.JumpHeight = Player.jumpHeight; s.JumpSpeed = Player.jumpSpeed; s.DefaultGravity = Player.defaultGravity; s.OriginalRunSpeed = Player.originalRunSpeed;
		s.TileRangeX = Player.tileRangeX; s.TileRangeY = Player.tileRangeY; s.TileTargetX = Player.tileTargetX; s.TileTargetY = Player.tileTargetY;
		s.TaxRate = Player.taxRate; s.CrystalLeafDamage = Player.crystalLeafDamage; s.CrystalLeafKB = Player.crystalLeafKB; s.ManaSickTime = Player.manaSickTime;
		s.FlexibleWandRandomSeed = Player.FlexibleWandRandomSeed; s.FlexibleWandCycleOffset = Player.FlexibleWandCycleOffset;
		s.FlexibleWandLastPositionX = Player.FlexibleWandLastPosition.X; s.FlexibleWandLastPositionY = Player.FlexibleWandLastPosition.Y;
		s.LastPound = B(Player.lastPound); s.DeadForGood = B(Player.deadForGood);
		s.Collision = (byte)((Terraria.Collision.up ? 1 : 0) | (Terraria.Collision.down ? 2 : 0) | (Terraria.Collision.stair ? 4 : 0) | (Terraria.Collision.stairFall ? 8 : 0)
			| (Terraria.Collision.sloping ? 16 : 0) | (Terraria.Collision.honey ? 32 : 0) | (Terraria.Collision.shimmer ? 64 : 0));
	}

	internal static void ApplyStatics(Player p, ref NativePlayerStatics s)
	{
		MountRecordBridge.ApplyToPlayer(p, ref s.Mount);
		Player.jumpHeight = s.JumpHeight; Player.jumpSpeed = s.JumpSpeed; Player.defaultGravity = s.DefaultGravity; Player.originalRunSpeed = s.OriginalRunSpeed;
		Player.tileRangeX = s.TileRangeX; Player.tileRangeY = s.TileRangeY; Player.tileTargetX = s.TileTargetX; Player.tileTargetY = s.TileTargetY;
		Player.taxRate = s.TaxRate; Player.crystalLeafDamage = s.CrystalLeafDamage; Player.crystalLeafKB = s.CrystalLeafKB; Player.manaSickTime = s.ManaSickTime;
		Player.FlexibleWandRandomSeed = s.FlexibleWandRandomSeed; Player.FlexibleWandCycleOffset = s.FlexibleWandCycleOffset;
		Player.FlexibleWandLastPosition = new Point(s.FlexibleWandLastPositionX, s.FlexibleWandLastPositionY);
		Player.lastPound = s.LastPound != 0; Player.deadForGood = s.DeadForGood != 0;
		Terraria.Collision.up = (s.Collision & 1) != 0; Terraria.Collision.down = (s.Collision & 2) != 0; Terraria.Collision.stair = (s.Collision & 4) != 0;
		Terraria.Collision.stairFall = (s.Collision & 8) != 0; Terraria.Collision.sloping = (s.Collision & 16) != 0;
		Terraria.Collision.honey = (s.Collision & 32) != 0; Terraria.Collision.shimmer = (s.Collision & 64) != 0;
	}

	private static readonly int[] ArmorSlotsRead = { 0, 1, 2, 10, 11, 12 };

	internal static void PackFacts(Player p, ref NativePlayerFacts f)
	{
		f = default;
		f.SelectedItem = p.selectedItem;
		Item held = p.inventory != null && p.selectedItem >= 0 && p.selectedItem < p.inventory.Length ? p.inventory[p.selectedItem] : null;
		if (held != null)
		{
			f.HeldType = held.type; f.HeldStack = held.stack; f.HeldDamage = held.damage; f.HeldCrit = held.crit; f.HeldPick = held.pick; f.HeldAxe = held.axe; f.HeldHammer = held.hammer;
			f.HeldCreateTile = held.createTile; f.HeldCreateWall = held.createWall; f.HeldMountType = held.mountType; f.HeldHoldStyle = held.holdStyle; f.HeldUseStyle = held.useStyle;
			f.HeldUseTime = held.useTime; f.HeldUseAnimation = held.useAnimation; f.HeldShoot = held.shoot; f.HeldFishingPole = held.fishingPole; f.HeldTileBoost = held.tileBoost;
			uint h = 0;
			if (held.type >= 0 && held.type < ItemID.Sets.IsAKite.Length && ItemID.Sets.IsAKite[held.type]) h |= 1u << 0;
			if (held.GetFlexibleTileWand() != null) h |= 1u << 1;
			if (held.IsAir) h |= 1u << 2;
			if (held.channel) h |= 1u << 3;
			if (held.autoReuse) h |= 1u << 4;
			if (held.noMelee) h |= 1u << 5;
			if (held.melee) h |= 1u << 6;
			if (held.magic) h |= 1u << 7;
			if (held.ranged) h |= 1u << 8;
			if (held.summon) h |= 1u << 9;
			if (held.noWet) h |= 1u << 10; // PLAYER_HELD_NO_WET (plan 72 10b-8 part 2)
			f.HeldFlags = h;
		}
		else f.HeldFlags = 1u << 2;
		if (p.armor != null)
		{
			for (int k = 0; k < ArmorSlotsRead.Length; k++)
			{
				int slot = ArmorSlotsRead[k];
				if (slot >= p.armor.Length || p.armor[slot] == null) continue;
				Item a = p.GetEffectiveArmor(slot);
				if (a == null) continue;
				f.ArmorType[k] = a.type;
				f.ArmorSlot[k] = (slot % 10) == 0 ? a.headSlot : (slot % 10) == 1 ? a.bodySlot : a.legSlot;
			}
		}
		Mount m = p.mount;
		f.MountType = -1; // MountID.None, as managed `mount.Type` reads when no mount is active
		if (m != null)
		{
			f.MountType = m.Type;
			uint mf = 0;
			if (m.Active) mf |= 1u << 0;
			if (m.Active)
			{
				f.MountFlyTime = m.FlyTime; f.MountExtraFall = m.ExtraFall; f.MountHeightBoost = m.HeightBoost;
				f.MountPlayerOffset = m.PlayerOffset; f.MountPlayerOffsetHitbox = m.PlayerOffsetHitbox; f.MountPlayerXOffset = m.PlayerXOFfset; f.MountPlayerHeadOffset = m.PlayerHeadOffset;
				f.MountJumpHeight = m.JumpHeight(p.velocity.X); f.MountJumpSpeed = m.JumpSpeed(p.velocity.X);
				f.MountRunSpeed = m.RunSpeed; f.MountDashSpeed = m.DashSpeed; f.MountAcceleration = m.Acceleration; f.MountFallDamage = m.FallDamage;
				if (m.Cart) mf |= 1u << 1;
				if (m.CanUseWings) mf |= 1u << 2;
				if (m.IsConsideredASlimeMount) mf |= 1u << 3;
				if (m.CanHover()) mf |= 1u << 4;
				if (CanFlyFact(m, p)) mf |= 1u << 5;
				if (m.AnyTrackRider) mf |= 1u << 6;
				if (m.MovementStatsAreAdditive) mf |= 1u << 7;
				if (m.BlockExtraJumps) mf |= 1u << 8;
				if (m.AutoJump) mf |= 1u << 9;
				if (m.AbilityCharging) mf |= 1u << 10;
				if (m.AbilityActive) mf |= 1u << 11;
				Mount.MountDelegatesData.OverrideSizeMethod size = m.Delegations?.PlayerSize;
				if (size != null && size(p, out Vector2? s) && s.HasValue) { mf |= 1u << 12; f.MountSizeX = (int)s.Value.X; f.MountSizeY = (int)s.Value.Y; }
				if (m.CanGrindRails) mf |= 1u << 13;
				if (m.AllowDirectionChange) mf |= 1u << 14;
				if (m.IsAtIdle) mf |= 1u << 15;
			}
			f.MountFlags = mf;
		}
		uint hf = 0;
		if (p.sitting.isSitting) hf |= 1u << 0;
		if (p.sleeping.isSleeping) hf |= 1u << 1;
		if (p.sleeping.FullyFallenAsleep) hf |= 1u << 2;
		if (p.petting.isPetting) hf |= 1u << 3;
		if (p.portableStoolInfo.IsInUse) hf |= 1u << 4;
		if (CreativePowerManager.Instance.GetPower<CreativePowers.GodmodePower>().IsEnabledForPlayer(p.whoAmI)) hf |= 1u << 5;
		if (p.isControlledByFilm) hf |= 1u << 6;
		if (p.hideMisc[1]) hf |= 1u << 8; // PLAYER_HELPER_HIDE_MISC_1 (plan 72 10b-8 part 5 (a) stop 2)
		f.HelperFlags = hf;
		f.StoolHeightBoost = p.portableStoolInfo.HeightBoost; f.StoolVisualYOffset = p.portableStoolInfo.VisualYOffset;
		uint hide = 0;
		if (p.hideVisibleAccessory != null) for (int k = 0; k < p.hideVisibleAccessory.Length && k < 32; k++) if (p.hideVisibleAccessory[k]) hide |= 1u << k;
		f.HideVisibleAccessory = hide;
		Minecart.Customization ms = p.MinecartSettings;
		f.MinecartTextureWidth = ms.MinecartTextureWidth; f.MinecartWheelOffsetX = ms.WheelOffset.X; f.MinecartWheelOffsetY = ms.WheelOffset.Y;
		f.MinecartMagnetOffsetX = ms.MagnetOffset.X; f.MinecartMagnetOffsetY = ms.MagnetOffset.Y;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The pump.

	// Run one entry natively. On failure the player, the statics and Main.rand are restored and the caller runs the
	// managed body; host side effects already executed (a CALL, a sound, a spawn) cannot be undone, which is why a failure
	// is logged once per entry and counted.
	private static bool RunNative(Player p, int entry, ref NativeNpcCommand args, out NativeNpcCommand done, Item loose0 = null, Item loose1 = null)
	{
		if (!PlayerTiming.On) return RunNativeBody(p, entry, ref args, out done, loose0, loose1);
		long started = PlayerTiming.Now();
		PlayerTiming.Caller(entry);
		bool result = RunNativeBody(p, entry, ref args, out done, loose0, loose1);
		PlayerTiming.Entry(entry, started);
		return result;
	}

	private static bool RunNativeBody(Player p, int entry, ref NativeNpcCommand args, out NativeNpcCommand done, Item loose0, Item loose1)
	{
		int depth = _depth; // the depth this call's pump runs at; nested pumps use deeper buffers
		NativePlayerRecord* before = Buffer<NativePlayerRecord>(2, depth);
		{ long t0 = PlayerTiming.Now(); Pack(p, ref *before); PlayerTiming.Add(PlayerTiming.RecordPack, t0); }
		bool items = IsItemEntry(entry);
		// ABI 34: UpdateProjectileCaches counts every projectile the player owns right now; managed code earlier in the tick
		// may have spawned some without invalidating the context, so repack before it.
		if (entry == PlayerEntry.UpdateProjectileCaches) InvalidateContext();
		// ItemCheck keeps its `Item item = inventory[selectedItem]` object for the whole call, even when a CALL replaces
		// the slot (PlaceThing_LockChest's `inventory[selectedItem] = new Item()`): the held object is pinned as loose row
		// 59, which native ItemCheck uses as `item` (u13_use.rs). ItemCheck() has no Item parameter, so the row is free.
		if (items && entry == PlayerEntry.ItemCheck && loose0 == null && p.inventory != null && p.selectedItem >= 0 && p.selectedItem < p.inventory.Length)
			loose0 = p.inventory[p.selectedItem];
		{ long t0 = PlayerTiming.Now(); if (items) BeginItems(p, depth, ItemRowCount(entry), loose0, loose1); PlayerTiming.Add(PlayerTiming.ItemsBegin, t0); }
		NativePlayerStatics staticsBefore = default;
		{ long t0 = PlayerTiming.Now(); PackStatics(p, ref staticsBefore); PlayerTiming.Add(PlayerTiming.StaticsPack, t0); }
		NativeNpcRng rngBefore = NpcBridge.ReadRng();
		int status; ushort kind = 0; int executed = 0; Exception error = null;
		done = default;
		bool body = entry == PlayerEntry.Update;
		if (body) { _bodySegmentsSeen = 0; _bodyLastPhase = -1; }
		_packed = before; // nothing changed the player since: the pump copies it instead of packing again
		try { status = RunPump(p, entry, ref args, out done, out kind, out executed); }
		catch (PlayerPristineThrow t)
		{
			// CALL 630: the pristine method throws here. No restore, no managed re-run; nested pumps pass it outward.
			_thrown[entry]++;
			if (_thrownEntries.Add(entry)) Console.WriteLine("[PLAYER] native entry " + entry + " threw like pristine (player " + p.whoAmI + "): " + t.Pristine.GetType().Name + " (logged once per entry)");
			if (_depth > 0) throw;
			throw t.Pristine;
		}
		catch (Exception e) { status = -100; error = e; }
		if (body)
		{
			for (int k = 0; k < 5; k++) if ((_bodySegmentsSeen & (1 << k)) != 0) _bodySegmentRuns[k]++;
			if (status != 0) _bodySegmentFailures[BodySegment(Math.Max(0, _bodyLastPhase))]++;
		}
		if (status == PlayerDeclined) { _declined[entry]++; return false; }
		if (status == 0) return true;
		_failures[entry]++;
		{ long t0 = PlayerTiming.Now(); Apply(p, ref *before); PlayerTiming.Add(PlayerTiming.FailureApply, t0); }
		if (items) RestoreItems(p, depth);
		ApplyStatics(p, ref staticsBefore);
		NpcBridge.WriteRng(ref rngBefore);
		trs_player_native_failed(entry, p.whoAmI); // native state outside the record (unit 21's auto-accessory cache)
		if (_failedEntries.Add(entry))
			Console.WriteLine("[PLAYER] native entry " + entry + " failed (player " + p.whoAmI + "): status=" + status + " command=" + kind + " executed=" + executed + (error == null ? "" : " " + error.GetType().Name + ": " + error.Message + " at " + FirstFrames(error)) + "; running managed (logged once per entry)");
		return false;
	}

	/// The first three frames of an exception's stack (where a command threw), for the once-per-entry failure line.
	private static string FirstFrames(Exception e)
	{
		string[] lines = (e.StackTrace ?? "").Split('\n');
		return string.Join(" <", Array.ConvertAll(lines.Length > 3 ? lines[..3] : lines, l => l.Trim()));
	}

	// Unmanaged scratch buffers per nesting depth: slot 0 = state, 1 = host result, 2 = the restore copy of the record,
	// 3 = the item table (ABI 33), 4 = the item table's restore copy.
	private const int BufferSlots = 5;

	private static T* Buffer<T>(int slot, int depth) where T : unmanaged
	{
		int index = depth * BufferSlots + slot;
		int size = Math.Max(Math.Max(sizeof(NativePlayerState), sizeof(NativePlayerHostResult)), ItemRows * sizeof(NativePlayerItemRow));
		while (_buffers.Count <= index) _buffers.Add(Marshal.AllocHGlobal(size));
		return (T*)_buffers[index];
	}

	/// The pump loop: start, then for every command write Main.rand, the statics and the record back, run the command,
	/// repack, and resume. Returns 0 when the entry finished; `done` is the DONE command (the return value).
	private static int RunPump(Player p, int entry, ref NativeNpcCommand args, out NativeNpcCommand done, out ushort lastKind, out int executed)
	{
		int depth = _depth++;
		try { return RunPumpAt(depth, p, entry, ref args, out done, out lastKind, out executed); }
		finally { _depth--; }
	}

	private static NativePlayerRecord* _packed;

	private static int RunPumpAt(int depth, Player p, int entry, ref NativeNpcCommand args, out NativeNpcCommand done, out ushort lastKind, out int executed)
	{
		NativePlayerRecord* packed = _packed;
		_packed = null;
		executed = 0;
		lastKind = 0;
		done = default;
		args.Kind = (ushort)entry;
		NativePlayerState* state = Buffer<NativePlayerState>(0, depth);
		NativePlayerHostResult* host = Buffer<NativePlayerHostResult>(1, depth);
		NativePlayerRecord* record = &host->Record;
		trs_mem_zero((byte*)host, (UIntPtr)sizeof(NativePlayerHostResult));
		{ long t0 = PlayerTiming.Now(); if (packed != null) trs_mem_copy((byte*)record, (byte*)packed, (UIntPtr)sizeof(NativePlayerRecord)); else Pack(p, ref *record); PlayerTiming.Add(PlayerTiming.RecordPack, t0); }
		NativePlayerFacts facts = default;
		{ long t0 = PlayerTiming.Now(); PackFacts(p, ref facts); PlayerTiming.Add(PlayerTiming.Facts, t0); }
		NativePlayerStatics statics = default;
		{ long t0 = PlayerTiming.Now(); PackStatics(p, ref statics); PlayerTiming.Add(PlayerTiming.StaticsPack, t0); }
		long inputStart = PlayerTiming.Now();
		NativePlayerWorldInput input = BuildInput();
		PlayerTiming.Add(PlayerTiming.Input, inputStart);
		NativeNpcRng rng = NpcBridge.ReadRng();
		NativeNpcCommand command = default;
		// ABI 33: item entries get the item table RunNative packed for this depth (the self-test and ABI 32 entries none).
		int itemCount = ItemRowCount(entry);
		NativePlayerItemRow* items = itemCount > 0 ? ItemTable(depth) : null;
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		fixed (NativePlayerProjectilePeer* projectiles = _projectiles)
		fixed (NativeNpcCommand* a = &args)
		{
			bool itemsStale = items != null; // packed at the first native read
			Lazy outer = EnterNative(p, depth, itemCount, itemsStale);
			long startNative = PlayerTiming.Now();
			int status = trs_player_update_start(a, record, &facts, &statics, &input, &rng, players, PlayerSlots, peers, NpcSlots, projectiles, ProjectileSlots, items, itemCount, state, &command);
			PlayerTiming.Add(PlayerTiming.NativeStart, startNative);
			itemsStale = LeaveNative(ref outer);
			int steps = 0;
			while (status == 0)
			{
				lastKind = command.Kind;
				if (entry == PlayerEntry.Update && depth == 0) { _bodyLastPhase = state->Phase; _bodySegmentsSeen |= 1 << BodySegment(state->Phase); }
				if (Quiet(p, ref command, depth, items, itemCount, itemsStale))
				{
					// Nothing the native side holds changed: no write-back and no repack. host->Record stays the last packed record, which is
					// what the next write-back compares with; the rest of the answer is cleared.
					if (++steps > MaxSteps) return StatusTooManySteps;
					executed++;
					trs_mem_zero((byte*)host, (UIntPtr)((byte*)&host->Record - (byte*)host));
					host->RecordChanged = RecordQuiet;
					outer = EnterNative(p, depth, itemCount, itemsStale);
					_quietState = state; _quietHost = host; // a table refill inside this call writes the player back first
					status = trs_player_update_resume(state, host, players, PlayerSlots, peers, NpcSlots, projectiles, ProjectileSlots, items, itemCount, state, &command);
					_quietState = null; _quietHost = null;
					itemsStale = LeaveNative(ref outer);
					continue;
				}
				NpcBridge.WriteRng(ref state->Rng);
				{ long t0 = PlayerTiming.Now(); ApplyStatics(p, ref state->Statics); ApplyChanged(p, ref state->Record, &host->Record); PlayerTiming.Add(PlayerTiming.ApplyState, t0); }
				if (items != null && (state->ItemDirty != 0 || state->ItemDirtyHi != 0)) { long t0 = PlayerTiming.Now(); ApplyDirtyItems(p, depth, items, state->ItemDirty, state->ItemDirtyHi); state->ItemDirty = 0; state->ItemDirtyHi = 0; PlayerTiming.Add(PlayerTiming.ItemsApply, t0); }
				if (command.Kind == NpcCommandKind.Done) { done = command; return 0; }
				if (++steps > MaxSteps) return StatusTooManySteps;
				trs_mem_zero((byte*)host, (UIntPtr)sizeof(NativePlayerHostResult));
				if (CensusCounter.On) CensusCounter.Site = (long)entry * 1000 + state->Phase; // 10b-1 census: the entry and phase that yielded the command
				PlayerTiming.Command(entry, command.Kind, command.Ints[0]);
				long callStart = PlayerTiming.Now();
				bool executedOk = Execute(p, ref command, host);
				PlayerTiming.Add(PlayerTiming.ManagedCall, callStart);
				if (!executedOk) return StatusUnsupported;
				executed++;
				// A CALL may change managed items (ItemSetDefaults, ApplyMusicBox, ...). Dirty rows were flushed above, so the managed
				// items are now the truth; the table is repacked at its next native read, so later reads see the CALL's effect.
				if (items != null) itemsStale = true;
				// Update_ReadInput moves the mouse and the screen the body reads next (tile target): refresh the world input.
				if (command.Kind == NpcCommandKind.Call && command.Ints[0] == PlayerCall.ReadInput) { long t0 = PlayerTiming.Now(); state->Input = BuildInput(); PlayerTiming.Add(PlayerTiming.Input, t0); }
				// A command that changed other entities invalidated the context: EnterNative marks the player, NPC and projectile
				// rows stale and the first read repacks them, so native code reads them live (as pristine reads the objects).
				{ long t0 = PlayerTiming.Now(); Pack(p, ref host->Record); PlayerTiming.Add(PlayerTiming.RecordPack, t0); }
				host->RecordChanged = 1;
				{ long t0 = PlayerTiming.Now(); PackFacts(p, ref host->Facts); PlayerTiming.Add(PlayerTiming.Facts, t0); }
				{ long t0 = PlayerTiming.Now(); PackStatics(p, ref host->Statics); PlayerTiming.Add(PlayerTiming.StaticsPack, t0); }
				host->Rng = NpcBridge.ReadRng();
				outer = EnterNative(p, depth, itemCount, itemsStale);
				long resumeStart = PlayerTiming.Now();
				status = trs_player_update_resume(state, host, players, PlayerSlots, peers, NpcSlots, projectiles, ProjectileSlots, items, itemCount, state, &command);
				PlayerTiming.Add(PlayerTiming.NativeResume, resumeStart);
				itemsStale = LeaveNative(ref outer);
			}
			return status;
		}
	}

	private const byte RecordQuiet = 2; // player.rs PLAYER_RECORD_QUIET: the native state keeps its record, facts, statics, items and stream

	/// Runs a command that cannot change anything the native side holds, or reports false (step 11-0; about 40 of the 190 commands of a
	/// player's tick). Either the callee has no case for the item (ApplyMusicBox, ApplyShader and UpdateBootVisualEffects are called for
	/// every equipment slot), or it writes a field that is not in the record and that only managed code reads.
	private static bool Quiet(Player p, ref NativeNpcCommand c, int depth, NativePlayerItemRow* items, int itemCount, bool itemsStale)
	{
		if (c.Kind != NpcCommandKind.Call || CensusCounter.On) return false;
		int a1 = c.Ints[1];
		switch (c.Ints[0])
		{
			case ArmorCallSetItemReference when c.Ints[2] < 0 && a1 >= 0 && a1 <= 7:
				ItemReferenceField(p, a1, -1, null);
				InvalidateContext();
				return true;
			case ArmorCallAmmoCyclingMode when a1 >= 0 && a1 <= 3:
				p.ammoCyclingMode = (Terraria.GameContent.Items.PlayerAmmoCyclingMode)a1;
				return true;
			case CallApplyShader:
				return !(a1 >= 3536 && a1 <= 3539 || a1 == 4054 || a1 == 4318 || a1 == 5113 || a1 == 5347 || a1 == 5598 || a1 == 5599 || a1 == 5655) && Invalidated();
			case CallApplyMusicBox:
			case CallUpdateBootVisualEffects:
			{
				if (items == null || a1 < 0 || a1 >= itemCount) return false;
				int t;
				if (itemsStale) { Item item = ItemAtRow(p, a1, depth); if (item == null) return false; t = item.type; }
				else { if (items[a1].Present == 0) return false; t = items[a1].Record.type; }
				if (c.Ints[0] == CallApplyMusicBox) return (t < 562 || t > 574 && t < 1596) && Invalidated(); // the types above mix music boxes and other items
				switch (t)
				{
					case 54: case 57: case 58: case 59: case 60: case 128: case 405: case 898: case 1579: case 1862: case 3200: case 3990: case 3993: case 4055: case 4874: case 5000: return false;
					default: return Invalidated();
				}
			}
			default: return false;
		}
	}

	private static NativePlayerState* _quietState; private static NativePlayerHostResult* _quietHost;

	/// The tables count as stale after a skipped reflected call, as they do after one that ran.
	private static bool Invalidated() { InvalidateContext(); NpcBridge.InvalidateContext(); return true; }

	private const int CallApplyMusicBox = 561, CallApplyShader = 562, CallUpdateBootVisualEffects = 571; // player.rs PLAYER_CALL_*

	/// The lazy-table state around one native call. A host operation inside the call can start another pump, so the outer one is kept.
	private struct Lazy { internal uint Stale; internal Player Player; internal int Depth, Count; }

	private static Lazy EnterNative(Player p, int depth, int itemCount, bool itemsStale)
	{
		Lazy outer = new Lazy { Stale = *_stale, Player = _lazyPlayer, Depth = _lazyDepth, Count = _lazyCount };
		_lazyPlayer = p; _lazyDepth = depth; _lazyCount = itemCount;
		*_stale = (_contextTick != Main.GameUpdateCount ? LazyEntities : 0) | (itemsStale ? LazyItems : 0);
		return outer;
	}

	/// Restores the outer call's state; true when the item table is still stale (native code did not read it).
	private static bool LeaveNative(ref Lazy outer)
	{
		bool items = (*_stale & LazyItems) != 0;
		*_stale = outer.Stale; _lazyPlayer = outer.Player; _lazyDepth = outer.Depth; _lazyCount = outer.Count;
		if (_lazyError != null) { Exception e = _lazyError; _lazyError = null; throw new InvalidOperationException("packing a table failed", e); }
		return items;
	}

	/// `mount.CanFly(p)` as a packed fact. Inside `SetMount` (after `_type = 54`, before its `SelectiveFlyingMountData` is
	/// created) pristine's CanFly would throw on the null object; nothing reads the fact there (the commands in that window
	/// are AddBuff's, the shadow shift, the sound), so the packing reads "not allowed to fly" instead of failing the pump.
	private static bool CanFlyFact(Mount m, Player p)
	{
		if (m.Type == 54 && m._mountSpecificData is not Mount.SelectiveFlyingMountData)
			return m.Active && m._data != null && m._data.flightTimeMax != 0;
		return m.CanFly(p);
	}

	private static IEntitySource ProjectileSource(Player p, ref NativeNpcCommand c)
	{
		int a = c.Ints[4], b = c.Ints[5];
		// i4 is an inventory slot, an item-table row of the running pump (ABI 33: 59 / 60 are its loose items; ABI 34: 61..100
		// the equipment), or -1.
		Item item = a >= 0 && p.inventory != null && a < p.inventory.Length ? p.inventory[a] : a >= ItemRowLoose0 && a < ItemRows ? (ItemAtRow(p, a, _depth - 1) ?? p.HeldItem) : p.HeldItem;
		switch (c.Ints[3])
		{
			case 1: return p.GetProjectileSource_Item(item);
			case 2: return p.GetProjectileSource_Item_WithPotentialAmmo(item, b);
			case 3: return p.GetProjectileSource_Buff(a);
			case 4: return p.GetProjectileSource_SetBonus(a);
			case 5: return p.GetProjectileSource_Accessory(a >= ItemRowArmor && a < ItemRows ? (ItemAtRow(p, a, _depth - 1) ?? p.HeldItem) : a >= 0 && p.armor != null && a < p.armor.Length ? p.armor[a] : p.HeldItem); // i4: armor slot, or (ABI 34) an equipment row
			case 6: return p.GetProjectileSource_OnHit(a >= 0 && a < Main.maxNPCs ? Main.npc[a] : null, b);
			case 7: return p.GetProjectileSource_TileInteraction(a, b);
			case 8: return a >= 0 && a < Main.maxProjectiles && Main.projectile[a] != null ? Main.projectile[a].GetProjectileSource_FromThis() : p.GetProjectileSource_Misc(0);
			case 9: return p.mount.GetProjectileSpawnSource(p);
			default: return p.GetProjectileSource_Misc(a);
		}
	}

	/// Execute one command. Generic kinds run here; presentation and service ids go to the unit partials.
	private static bool Execute(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		if (CensusCounter.On) CensusCounter.Command("player", c.Kind, c.Ints[0], CensusCounter.Site); // 10b-1 census (TRS_CENSUS=1)
		switch (c.Kind)
		{
			case NpcCommandKind.RngNextMax: result->IntValue = Main.rand.Next(c.Ints[0]); return true;
			case NpcCommandKind.RngNextRange: result->IntValue = Main.rand.Next(c.Ints[0], c.Ints[1]); return true;
			case NpcCommandKind.RngNextFloat: result->FloatValue = Main.rand.NextFloat(); return true;
			case NpcCommandKind.SpawnNpc:
				if (c.Ints[5] != 5) return false;
				result->IntValue = NPC.NewNPC(p.GetNPCSource_TileInteraction(c.Ints[6], c.Ints[7]), c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[4]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			case NpcCommandKind.SpawnProjectile:
				result->IntValue = Projectile.NewProjectile(ProjectileSource(p, ref c), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[0], c.Ints[1], c.Floats[4], c.Ints[2], c.Floats[5], c.Floats[6], c.Floats[7]);
				InvalidateContext();
				return true;
			case NpcCommandKind.Sound:
				ItemSortBridge.NoteSound(c.Ints[0]);
				SoundEngine.PlaySound(c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1]);
				return true;
			case NpcCommandKind.NetSend:
				NetMessage.SendData(c.Ints[0], c.Ints[1], c.Ints[2], null, c.Ints[3], c.Floats[0], c.Floats[1], c.Floats[2], c.Ints[4], c.Ints[5], c.Ints[6]);
				return true;
			case NpcCommandKind.StrikeNpc:
			{
				int index = c.Ints[0];
				if (index < 0 || index >= Main.maxNPCs || Main.npc[index] == null) return false;
				result->FloatValue = c.Ints[3] != 0 ? Main.npc[index].StrikeNPCNoInteraction(c.Ints[1], c.Floats[0], c.Ints[2]) : Main.npc[index].StrikeNPC(c.Ints[1], c.Floats[0], c.Ints[2], c.Ints[4] != 0);
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			}
			case NpcCommandKind.HitPlayer:
			{
				int index = c.Ints[0];
				if (index < 0 || index >= PlayerSlots || Main.player[index] == null) return false;
				result->FloatValue = (float)Main.player[index].Hurt(PlayerDeathReason.ByPlayer(p.whoAmI), c.Ints[1], c.Ints[2], c.Ints[3] != 0, c.Ints[4] != 0, c.Ints[5] != 0, c.Ints[6]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			}
			case NpcCommandKind.TileOp:
				switch (c.Ints[0])
				{
					// The tile's break dust (grass cut by a swing, a mined block) reaches the linked client through the hit-feed window
					// (a dedicated server's Dust.NewDust returns at once otherwise).
					case 0: HitFeed.Begin(); try { WorldGen.KillTile(c.Ints[1], c.Ints[2], c.Ints[3] != 0, c.Ints[4] != 0, c.Ints[5] != 0); } finally { HitFeed.End(); } return true;
					case 1: WorldGen.SquareTileFrame(c.Ints[1], c.Ints[2], c.Ints[3] != 0); return true;
					case 2: NetMessage.SendTileSquare(-1, c.Ints[1], c.Ints[2], c.Ints[3]); return true;
					default: return false;
				}
			case NpcCommandKind.Presentation:
			{
				bool handled = false;
				// The presentation's dust (liquid splashes, ...) reaches the linked client through the hit-feed window, as the hit dust does.
				HitFeed.Begin();
				try { PresentationUnits(p, ref c, ref handled); } finally { HitFeed.End(); }
				return handled;
			}
			case NpcCommandKind.Service:
			{
				bool handled = false;
				if (c.Ints[0] == ServiceSelfTestEcho) { result->IntValue = c.Ints[1]; _selfTestServiceDraw = Main.rand.Next(); handled = true; }
				else if (c.Ints[0] == ServiceArmorSetBonus) { int k = ArmorSetBenefitIndex(p); result->IntValue = k; handled = k >= -1; }
				if (!handled) ServiceUnits(p, ref c, result, ref handled);
				return handled;
			}
			case NpcCommandKind.Call: return ExecuteCall(p, ref c, result);
			default: return false; // KILL and the walk kinds have no player meaning
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Unit families: one partial pair per unit, implemented in PlayerUnit<N><Name>.cs (ids 200000 + N * 1000 + n). Check
	// the id range, run the id, set handled = true; an id nobody handles is a native failure.

	static partial void PresentationUnit1(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit2(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit3(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit4(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit5(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit6(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit7(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit8(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit9(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit10(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit11(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit12(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit13(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit14(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit15(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit16(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit17(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit18(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit19(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit20(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit21(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit22(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit23(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit24(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit25(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit26(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit27(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit28(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit29(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit30(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit31(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit32(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit33(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit34(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit35(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit36(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit37(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit38(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit39(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit40(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit41(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit42(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit58(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit59(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit60(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit61(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceUnit61(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit62(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit63(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void PresentationUnit63(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceUnit60(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void PresentationUnit58Player(Player p, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceUnit58(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit1(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit2(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit3(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit4(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit5(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit6(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit7(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit8(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit9(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit10(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit11(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit12(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit13(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit14(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit15(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit16(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit17(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit18(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit19(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit20(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit21(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit22(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit23(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit24(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit25(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit26(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit27(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit28(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit29(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit30(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit31(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit32(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit33(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit34(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit35(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit36(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit37(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit38(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit39(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit40(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit41(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);
	static partial void ServiceUnit42(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled);

	private static void PresentationUnits(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch ((c.Ints[0] - 200000) / 1000)
		{
			case 1: PresentationUnit1(p, ref c, ref handled); break;
			case 2: PresentationUnit2(p, ref c, ref handled); break;
			case 3: PresentationUnit3(p, ref c, ref handled); break;
			case 4: PresentationUnit4(p, ref c, ref handled); break;
			case 5: PresentationUnit5(p, ref c, ref handled); break;
			case 6: PresentationUnit6(p, ref c, ref handled); break;
			case 7: PresentationUnit7(p, ref c, ref handled); break;
			case 8: PresentationUnit8(p, ref c, ref handled); break;
			case 9: PresentationUnit9(p, ref c, ref handled); break;
			case 10: PresentationUnit10(p, ref c, ref handled); break;
			case 11: PresentationUnit11(p, ref c, ref handled); break;
			case 12: PresentationUnit12(p, ref c, ref handled); break;
			case 13: PresentationUnit13(p, ref c, ref handled); break;
			case 14: PresentationUnit14(p, ref c, ref handled); break;
			case 15: PresentationUnit15(p, ref c, ref handled); break;
			case 16: PresentationUnit16(p, ref c, ref handled); break;
			case 17: PresentationUnit17(p, ref c, ref handled); break;
			case 18: PresentationUnit18(p, ref c, ref handled); break;
			case 19: PresentationUnit19(p, ref c, ref handled); break;
			case 20: PresentationUnit20(p, ref c, ref handled); break;
			case 21: PresentationUnit21(p, ref c, ref handled); break;
			case 22: PresentationUnit22(p, ref c, ref handled); break;
			case 23: PresentationUnit23(p, ref c, ref handled); break;
			case 24: PresentationUnit24(p, ref c, ref handled); break;
			case 25: PresentationUnit25(p, ref c, ref handled); break;
			case 26: PresentationUnit26(p, ref c, ref handled); break;
			case 27: PresentationUnit27(p, ref c, ref handled); break;
			case 28: PresentationUnit28(p, ref c, ref handled); break;
			case 29: PresentationUnit29(p, ref c, ref handled); break;
			case 30: PresentationUnit30(p, ref c, ref handled); break;
			case 31: PresentationUnit31(p, ref c, ref handled); break;
			case 32: PresentationUnit32(p, ref c, ref handled); break;
			case 33: PresentationUnit33(p, ref c, ref handled); break;
			case 34: PresentationUnit34(p, ref c, ref handled); break;
			case 35: PresentationUnit35(p, ref c, ref handled); break;
			case 36: PresentationUnit36(p, ref c, ref handled); break;
			case 37: PresentationUnit37(p, ref c, ref handled); break;
			case 38: PresentationUnit38(p, ref c, ref handled); break;
			case 39: PresentationUnit39(p, ref c, ref handled); break;
			case 40: PresentationUnit40(p, ref c, ref handled); break;
			case 41: PresentationUnit41(p, ref c, ref handled); break;
			case 42: PresentationUnit42(p, ref c, ref handled); break;
			case 58: PresentationUnit58(p, ref c, ref handled); break;
			case 59: PresentationUnit59(p, ref c, ref handled); break;
			case 60: PresentationUnit60(p, ref c, ref handled); break;
			case 61: PresentationUnit61(p, ref c, ref handled); break;
			case 63: PresentationUnit63(p, ref c, ref handled); break;
		}
	}

	private static void ServiceUnits(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch ((c.Ints[0] - 200000) / 1000)
		{
			case 1: ServiceUnit1(p, ref c, result, ref handled); break;
			case 2: ServiceUnit2(p, ref c, result, ref handled); break;
			case 3: ServiceUnit3(p, ref c, result, ref handled); break;
			case 4: ServiceUnit4(p, ref c, result, ref handled); break;
			case 5: ServiceUnit5(p, ref c, result, ref handled); break;
			case 6: ServiceUnit6(p, ref c, result, ref handled); break;
			case 7: ServiceUnit7(p, ref c, result, ref handled); break;
			case 8: ServiceUnit8(p, ref c, result, ref handled); break;
			case 9: ServiceUnit9(p, ref c, result, ref handled); break;
			case 10: ServiceUnit10(p, ref c, result, ref handled); break;
			case 11: ServiceUnit11(p, ref c, result, ref handled); break;
			case 12: ServiceUnit12(p, ref c, result, ref handled); break;
			case 13: ServiceUnit13(p, ref c, result, ref handled); break;
			case 14: ServiceUnit14(p, ref c, result, ref handled); break;
			case 15: ServiceUnit15(p, ref c, result, ref handled); break;
			case 16: ServiceUnit16(p, ref c, result, ref handled); break;
			case 17: ServiceUnit17(p, ref c, result, ref handled); break;
			case 18: ServiceUnit18(p, ref c, result, ref handled); break;
			case 19: ServiceUnit19(p, ref c, result, ref handled); break;
			case 20: ServiceUnit20(p, ref c, result, ref handled); break;
			case 21: ServiceUnit21(p, ref c, result, ref handled); break;
			case 22: ServiceUnit22(p, ref c, result, ref handled); break;
			case 23: ServiceUnit23(p, ref c, result, ref handled); break;
			case 24: ServiceUnit24(p, ref c, result, ref handled); break;
			case 25: ServiceUnit25(p, ref c, result, ref handled); break;
			case 26: ServiceUnit26(p, ref c, result, ref handled); break;
			case 27: ServiceUnit27(p, ref c, result, ref handled); break;
			case 28: ServiceUnit28(p, ref c, result, ref handled); break;
			case 29: ServiceUnit29(p, ref c, result, ref handled); break;
			case 30: ServiceUnit30(p, ref c, result, ref handled); break;
			case 31: ServiceUnit31(p, ref c, result, ref handled); break;
			case 32: ServiceUnit32(p, ref c, result, ref handled); break;
			case 33: ServiceUnit33(p, ref c, result, ref handled); break;
			case 34: ServiceUnit34(p, ref c, result, ref handled); break;
			case 35: ServiceUnit35(p, ref c, result, ref handled); break;
			case 36: ServiceUnit36(p, ref c, result, ref handled); break;
			case 37: ServiceUnit37(p, ref c, result, ref handled); break;
			case 38: ServiceUnit38(p, ref c, result, ref handled); break;
			case 39: ServiceUnit39(p, ref c, result, ref handled); break;
			case 40: ServiceUnit40(p, ref c, result, ref handled); break;
			case 41: ServiceUnit41(p, ref c, result, ref handled); break;
			case 42: ServiceUnit42(p, ref c, result, ref handled); break;
			case 58: ServiceUnit58(p, ref c, result, ref handled); break;
			case 60: ServiceUnit60(p, ref c, result, ref handled); break;
			case 61: ServiceUnit61(p, ref c, result, ref handled); break;
			case 62: ServiceUnit62(p, ref c, result, ref handled); break;
			case 63: ServiceUnit63(p, ref c, result, ref handled); break;
		}
	}
}
