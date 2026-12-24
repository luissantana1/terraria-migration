using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.DataStructures;
using Terraria.GameContent.Events;

namespace Terraria.PortDiag;

// Platform step 1 (plans/63, PLATFORM_ARCHITECTURE §3): the host side of the simulation interface
// (rust/crates/terraria_rs/src/sim). Main.DoUpdateInWorld_Inner calls BeginTick before its phases and EndTick after them
// (rewriter mode `sim-tick`). With SIM_INTERFACE=1 the tick's inputs are recorded (SimInput), the snapshot is packed and
// published, and the effect queue is played; SIM_SNAPSHOT_SWEEP=1 also reads every snapshot back and compares it with
// the managed objects (SimSnapshotSweep). Without the flag both calls return at once.
internal static unsafe class SimHost
{
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativePlayerInput
	{
		public uint Tick;
		public int Player;
		public byte Source;
		public uint Controls;
		public uint Requests;
		public sbyte Direction;
		public byte PulleyDir;
		public float GravDir;
		public int SelectedItem;
		public float MouseWorldX, MouseWorldY;
		public byte LightBits;
		public short CubeProj;
		public float WingLight;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativePlayerSync
	{
		public uint Tick;
		public int Player;
		public float PositionX, PositionY, VelocityX, VelocityY;
		public int Mount;
		public byte Ghost, VortexStealthActive;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeEffect
	{
		public uint Tick;
		public byte Source;
		public int Entity;
		public ushort Kind;
		public fixed int Ints[8];
		public fixed float Floats[16];
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeEntitySnap
	{
		public byte Kind;
		public int Index, Type;
		public float PrevX, PrevY, X, Y, VelocityX, VelocityY;
		public int Width, Height;
		public sbyte Direction, SpriteDirection;
		public float Rotation;
		public int Frame;
		public fixed float Ai[4];
		public int Alpha;
		public float Scale;
		public int Life;
		// Snapshot version 2 (plan 69, 7a): the drawing fields.
		public int FrameX, FrameWidth, FrameHeight;
		public double FrameCounter;
		public fixed float LocalAi[4];
		public float GfxOffY;
		public byte Hide;
		public fixed byte Tint[4];
		// Snapshot version 3 (plan 69, 7c part 3): aiAction.
		public int AiAction;
		// Snapshot version 6 (plan 69, 7c part 4): the instance's aiStyle (type 369 writes it at runtime).
		public int AiStyle;
		// Snapshot version 7 (plan 69, 7c part 4, emote batch): status bits (SNAP_STATUS_* in snapshot.rs), the held item's type
		// (players) and statLifeMax2 (players).
		public uint Status;
		public int HeldType;
		public int LifeMax;
		// Snapshot version 8 (plan 69, 7c part 4, side fix): the emote counters on entry to this tick's FindFrame: the NPC's
		// localAI[2], localAI[3], then its neighbour's (Main.npc[ai[2]]). Zero for other rows and for NPCs whose FindFrame did not run.
		public fixed float EmotePre[4];
		// Snapshot version 9 (plan 69, 7c part 5, snapshot data): an NPC's localAI[0..3] on entry to this tick's FindFrame (the
		// values vanilla's FindFrame reads; status bit 12 says the call ran this tick), its townNpcVariationIndex and altTexture.
		public fixed float LocalAiPre[4];
		public int TownVariant;
		public int AltTexture;
		// Snapshot version 10 (plan 69, 7d2): a projectile's owner, glowMask, IndexForVisuals (key.Index), extraUpdates and
		// damage; a projectile row's AiStyle is the instance's aiStyle and its Status has the flags of bits 16-20.
		public short Owner, GlowMask, VisualIndex;
		public byte ExtraUpdates;
		public int Damage;
		// Snapshot version 38 (plan 69 L4 part 2): an NPC's dontTakeDamageFromHostiles (548's squash); 0 for other rows.
		public byte DontTakeDamageFromHostiles;
		// Snapshot version 40 (plan 70 8c1 part 4, approved 2026-12-11): the NPC health bar and name fields (zero for other rows).
		public byte ShowLife;
		public float NameOver;
		public float NetOffsetX, NetOffsetY;
		public int RealLife;
		public float ShimmerTransparency;
		public byte Homeless, ShowIndicator;
		public byte GivenNameLen;
		public fixed ushort GivenName[32];
		// Snapshot version 43 (plan 70 8c2c, decision 26): an NPC's rarity, damage and flags (friendly bit 0, dontCountMe bit 1); 0 for other rows.
		public int Rarity;
		public int NpcDamage;
		public byte NpcFlags;
	}

	// Snapshot version 10 (plan 69, 7d2): the player side table (PlayerSnap in terraria_rs sim/snapshot.rs): the owner state
	// the projectile draw reads through Main.player[proj.owner], one row per active player in slot order.
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativePlayerSnap
	{
		public int Index;
		public float MountedCenterX, MountedCenterY;
		public float GfxOffY, GravDir, FullRotation;
		public int MountType, MountPlayerOffset;
		public float ArmX, ArmY;
		public float SleepOffsetX, SleepOffsetY;
		public float SitOffsetX, SitOffsetY, SitSeat;
		public int ItemAnimation, ItemAnimationMax;
		public int HeldHoldStyle, HeldUseStyle, HeldUseAnimation;
		public short BodyFrameWidth, BodyFrameHeight;
		public fixed byte ShirtColor[4];
		public fixed byte UnderShirtColor[4];
		public int Head, Body;
		public int StringColor;
		public float Stealth, GhostFade, MeleeSpeed, WhipRangeMultiplier;
		public int MaxMinions;
		public int PettingProj;
		public fixed short OwnedCounts[4];
		public int CPet;
		public uint Flags;
		public byte NameId;
		// Version 11 (plan 69, 7d5a follow-up): miscCounter (miscCounterNormalized, DrawWhip_RainbowWhip).
		public int MiscCounter;
		// Version 13 (plan 69, 7e2): the player draw inputs (PlayerDrawInput, ColourInput in trs_present), in the order of
		// PlayerSnap in terraria_rs sim/snapshot.rs.
		public int SkinVariant, Hair, HairDye, SkinDyePacked;
		public int Legs, Handon, Handoff, Face, FaceHead, Front, Coat;
		public int VisualType, VisualUseStyle, VisualHoldStyle, VisualFishingPole;
		public int HoldType, HoldFishingPole;
		public int HeldProj;
		public int SittingIndex, SleepingIndex;
		public float MountHeightOffset, MountXOffset;
		public float SeatOffsetX, SeatOffsetY, BedOffsetX, BedOffsetY;
		public float PosX, PosY, CenterX, CenterY, ItemLocX, ItemLocY;
		public int Width, Height;
		public short BodyFrameX;
		public byte FrontArmEnabled;
		public int FrontArmStretch;
		public float FrontArmRotation;
		public byte BackArmEnabled;
		public int BackArmStretch;
		public float BackArmRotation;
		public fixed int Copied[29];
		public fixed int Armor[20];
		public fixed int Dye[10];
		public fixed int MiscEquips[5];
		public fixed int MiscDyes[5];
		public fixed byte HairColor[4];
		public fixed byte EyeColor[4];
		public fixed byte SkinColor[4];
		public fixed byte PantsColor[4];
		public fixed byte ShoeColor[4];
		public int ImmuneAlpha;
		public float ShimmerTransparency;
		public uint DrawFlags;
		// Version 14 (plan 69, 7e3): the body draw inputs (PlayerSnap, terraria_rs sim/snapshot.rs).
		public fixed short LegFrame[4];
		public float BodyPositionX, BodyPositionY, LegPositionX, LegPositionY, BodyRotation, LegRotation;
		public byte Invis, HasFloatingTube, Dead, DrawingFootball;
		public int Shoe, BalloonFront;
		// Version 15 (plan 69, 7e4): the head draw inputs (PlayerSnap, terraria_rs sim/snapshot.rs).
		public float HeadPositionX, HeadPositionY, HeadRotation;
		public int EyeFrame;
		public byte YoraizDarkness;
		// Version 16 (plan 69, 7e4-d0): the special heads' and the mount's inputs (PlayerSnap, terraria_rs sim/snapshot.rs).
		public int EffHeadType0, EffHeadType10, EffHeadStack0, EffHeadStack10;
		public byte BabyBird;
		public int RabbitOrderFrame, MountFrame;
		public byte DisplayDoll;
		// Version 17 (plan 69, 7e4-d4): the TV screen's and the flames' inputs (PlayerSnap, terraria_rs sim/snapshot.rs).
		public int StatLife, StatLifeMax, TownNpcs;
		public byte Wet, ZoneCorrupt, ZoneCrimson, ZoneGraveyard, AnyDanger, LanternUp, PartyUp;
		public fixed float ItemFlamePos[14];
		// Version 18 (plan 69, 7e4-e): the face accessory slots, the neck slot and the horn and halo flags (PlayerSnap).
		public int FaceMask, FaceFlower, Neck;
		public byte HasUnicornHorn, HasAngelHalo;
		// Version 19 (plan 69, 7e4-e2): the advanced shadows (count, then the positions of GetAdvancedShadow(k), k < 31) and the head dyes.
		public int AdvShadowCount;
		public fixed float AdvShadowPos[62];
		public int CHead, CFace, CFaceHead, CFaceMask, CFaceFlower, CNeck, CUnicornHorn, CAngelHalo;
		public int Wings, WingFrame, Balloon, Backpack, Tail, Grappling0;
		public byte WingsAlwaysAnimated;
		public int Owned902;
		public byte MountActive, TurtleArmor;
		public int Back;
		public int Shield;
		public byte ShieldRaised;
		public int ShieldParryTimeLeft, SolarShields;
		public float SolarShieldPos0X, SolarShieldPos0Y;
		public byte MountCart;
		public int Waist;
		public byte Frozen, Pulley;
		public float ItemRotation;
		public byte HeldNoUseGraphic, HeldNoWet, HeldClaw;
		public float HeldScale;
		public int HeldAlpha;
		public byte ItemColorR, ItemColorG, ItemColorB, ItemColorA;
		// Version 26 (plan 69, 7e6-a): the held item layer's inputs (PlayerSnap, terraria_rs sim/snapshot.rs).
		public int HeldDrawType, HeldGlowMask;
		public byte HeldColorR, HeldColorG, HeldColorB, HeldColorA;
		public int HeldShoot;
		public uint HeldBits;
		// Version 26 (7e6-a): the client globals the held layer reads (Main.essScale, Main.DiscoR/G/B, Main.gFade).
		public float HeldEssScale;
		public int HeldDiscoR, HeldDiscoG, HeldDiscoB;
		public byte HeldGFade;
		// Version 27 (7e6-b): the carpet, stool, pulley and debuff inputs (Rust PlayerSnap in the same order).
		public int CarpetFrame, StoolDye;
		public byte StoolInUse, PulleyDir;
		public int PulleyFrame;
		public byte Webbed, Shimmering;
		// Version 28 (7e6-c2): the mount internals the mount draw reads (Rust PlayerSnap in the same order).
		public int MountFrameExtra, MountIdleTime, MountIdleTimeNext, MountAbilityCharge;
		public float MountFishronCounter;
		public int MountExtraFrame;
		public float MountExtraFrameCounter, MountDiodeRotation, MountOuterRingRotation;
		public fixed int MountDrillBeams[16];
		// Version 29 (7e6-c3): the super cart flag, the witch broom's wind test at the centre tile, the petting pose.
		public byte MountSuperCart, MountBroomWind, MountPetting;
		// Version 30 (7e7-s1): the overlay inputs (electrified, ice barrier, owned large gems, forbidden set, eyebrella, beetles).
		public byte Electrified, IceBarrier, IceBarrierFrame, OwnedLargeGems, SetForbidden, SetForbiddenCooldownLocked, EyebrellaCloud, BeetleOffense, BeetleDefense;
		public int BeetleOrbs, BeetleFrame;
		public fixed float BeetlePos[6];
		public fixed float BeetleVel[6];
		// Version 31 (7e7-m): the draw layer of the held projectile (`Main.projectile[heldProj].drawLayer`; -1 when none), which
		// DrawPlayer_31_ProjectileOverArm reads (SelectedDrawnProjectile).
		public int HeldProjDrawLayer;
		// Version 33 (plan 69, 7e8-s3): `leinforsHair` (the shampoo layer 07 spawns dust while it is set; 1 or 0).
		public byte LeinforsHair;
		// Version 34 (plan 69, 7g3 g): the dye ids of the owner's and the player's misc slots (Player.cLight, cMinion, cGrapple,
		// cMount, cMinecart; cPet is CPet) and the hair-dye inputs (statMana, statManaMax2, velocity, hairDyeColor, ZoneShimmer,
		// Main.waterStyle).
		public int CLight, CMinion, CGrapple, CMount, CMinecart;
		public int StatMana, StatManaMax2;
		public float VelX, VelY;
		public fixed byte HairDyeColor[4];
		public byte ZoneShimmer;
		public int WaterStyle;
		// Version 35 (plan 69, 7g3 g item 2): Player.hairColor, the raw hair colour before any hair dye (the legacy delegates' input).
		public fixed byte HairColorRaw[4];
		// Version 37 (plan 69 L2 item 4): the owner's selected item's scale (445's held-item draw, Main.cs 34868).
		public float HeldItemScale;
		// Version 39 (plan 70 8c1 part 3): Player.MinionAttackTargetNPC of this row's player.
		public int MinionAttackTargetNpc;
		// Version 40 (plan 70 8c1 part 4): Player.team, and Player.name as UTF-16 units (NameLen of them, 20 at most).
		public int Team;
		public byte NameLen;
		public fixed ushort Name[20];
		// Version 41 (plan 70 8c2a, approved 2026-12-12): Player.statLifeMax (the base), Player.ghost, the 44 buff slots
		// (buffType, buffTime), breath, breathMax, lavaTime, lavaMax, Entity.lavaWet and honeyWet, and mount.BuffType when the
		// mount is active (else -1; the buff removal reads it only then).
		public int StatLifeMaxBase;
		public byte Ghost;
		public fixed int BuffType[44];
		public fixed int BuffTime[44];
		public int Breath, BreathMax;
		public int LavaTime, LavaMax;
		public byte LavaWet, HoneyWet;
		public int MountBuff;
		// Version 42 (plan 70 8c2b part 2, approved 2026-12-12, decisions 24 and 25): the hotbar, info accessory and builder toggle
		// inputs (Rust PlayerSnap in the same order). CanDeathSpectate is packed whole: deadTime is not in the snapshot.
		public int SelectedItem;
		public byte HbLocked;
		public fixed byte HideInfo[13];
		public fixed byte BuilderAccStatus[12];
		public int AccWatch;
		public double AccWatchTime;
		public int AccDepthMeter, AccCompass;
		public byte AccCalendar, AccWeatherRadio, AccStopwatch, AccOreFinder, AccFishFinder, AccJarOfSouls, AccDreamCatcher, AccCritterGuide;
		public byte AccCritterGuideNumber, AccCritterGuideCounter;
		public byte AccThirdEye, AccThirdEyeNumber, AccThirdEyeCounter;
		public int Spectating;
		public byte CanDeathSpectate;
		public int Sign, Chest;
		// Snapshot version 43 (plan 70 8c2c, decision 26): lastCreatureHit and its kill count, the fishing conditions' bait and final level,
		// the four builder and wire bools and extraAccessory (Rust PlayerSnap in the same order).
		public int LastCreatureHit, LastCreatureKillCount, FishBaitType, FishFinalLevel;
		public byte InfoAccMechShowWires, AutoPaint, AutoActuator, UnlockedBiomeTorches, ExtraAccessory;
		// Version 44 (plan 70 8d1 part 0, decision 27; Rust PlayerSnap in the same order): the hotbar, potion and loadout scalars for every
		// active player; AnyToSpectate and HotbarCount for the item owner only (zero for the others); the hide toggles.
		public int SelectedHotbar;
		public byte SelectedOverridden;
		public int PotionDelay, PotionDelayTime, ManaPotionDelay, CurrentLoadoutIndex;
		public byte AnyToSpectate;
		public fixed int HotbarCount[10];
		public fixed byte HideVisibleAccessory[10];
		// Version 45 (plan 70 8d1a3, decision 29; Rust PlayerSnap in the same order): Player.channel (1 when set), for every active player.
		public byte Channel;
		// Version 46 (plan 70 8d1b2, decision 31; Rust PlayerSnap in the same order): Player.hideMisc bits 0-4 (bit k set = miscEquips[k] hidden).
		public byte HideMisc;
		// Version 47 (plan 70 8d1c, decision 32; Rust PlayerSnap in the same order): bit 0 = Player.unlockedSuperCart, bit 1 = Player.enabledSuperCart.
		public byte SuperCart;
	}

	// Version 44 (decision 27): one row of the owner's item table, as Rust ItemRow (list, slot, the full ItemRecord, the colour).
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal unsafe struct NativeItemRow
	{
		public byte List;
		public byte Slot;
		public NativeItemRecord Rec;
		public byte ColorR, ColorG, ColorB, ColorA;
	}

	// Version 49 (plan 70 8d2e part C, decision 40): the open container's scalars, 62 bytes, sent only while a container is open.
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal unsafe struct NativeContainerScalars
	{
		public int ChestX;
		public int ChestY;
		public byte NameLen;
		public fixed ushort Name[20];
		public int DisableVoidBag;
		public byte VoidVault;
		public ulong ChestStack;
	}

	// Version 52 (plan 70 8d5b, decision 65): the container header, 11 bytes: the row count, the owner, the kind (0 none, 1 chest,
	// 2 bank, 3 NPC shop), the bank index (0-3 for a bank, else 0) and Main.npcShop (always).
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeContainerHeader
	{
		public uint Rows;
		public byte Owner;
		public byte Kind;
		public byte Bank;
		public int NpcShop;
		// Version 53 (plan 70 8d5d, decision 68): the savings totals of the owner's piggy, safe, defender's forge and void vault banks (Utils.CoinsCount, i64).
		public long BankCoin0, BankCoin1, BankCoin2, BankCoin3;
	}

	// Version 53 (decision 68): the open NPC shop's shopCustomPrice per row, after its rows: the u64 presence mask (bit k: row k has one)
	// and the 40 i32 prices (0 where the bit is clear). 168 bytes.
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal unsafe struct NativeShopCustom
	{
		public ulong Mask;
		public fixed int Prices[ContainerRows];
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeWorldSnap
	{
		public uint Tick;
		public double Time;
		public byte DayTime;
		public int MoonPhase;
		public float WindSpeed;
		public byte Raining;
		// Snapshot version 5 (plan 69, 7c part 4): the visual clocks, as vanilla holds them after the tick's update.
		public double TimeForVisualEffects;
		public float GlobalTimeWrappedHourly;
		// Snapshot version 7 (plan 69, 7c part 4, emote batch): the world flags the emote probes read (bits SNAP_EVENT_* in
		// terraria_rs/src/sim/snapshot.rs), and the cloud values (Main.cloudBGActive, Main.cloudAlpha).
		public ulong EventFlags;
		public float CloudBGActive;
		public float CloudAlpha;
		// Snapshot version 12 (plan 69, 7f2): Main.dayRate, as vanilla holds it after the tick's update.
		public int DayRate;
		// Snapshot version 32 (plan 69, 7e8-s2): Main.mouseTextColor, as vanilla holds it after the tick's update.
		public byte MouseTextColor;
		// Snapshot version 38 (plan 69 L4 part 4): NPC.ShieldStrengthTowerSolar/Vortex/Nebula/Stardust as the server holds them
		// (MessageBuffer.cs 3630 sends them as uint16).
		public ushort ShieldStrengthTowerSolar, ShieldStrengthTowerVortex, ShieldStrengthTowerNebula, ShieldStrengthTowerStardust;
		// Snapshot version 39 (plan 70 8c1 part 3): the smart cursor outputs of the local player's lookup, as Main holds them
		// after the tick's update; the locked direction is SmartCursorHelper.LockedDesiredDirection (Point?) as set, else 0.
		public byte SmartCursorShowing;
		public int SmartCursorX, SmartCursorY;
		public byte LockedDirectionSet;
		public sbyte LockedDirectionX, LockedDirectionY;
		// Snapshot version 41 (plan 70 8c2a, approved 2026-12-12): Main.vampireSeed, a world flag (1 or 0).
		public byte VampireSeed;
		// Snapshot version 42 (plan 70 8c2b part 2, approved 2026-12-12): Main.worldSurface and Main.rockLayer.
		public double WorldSurface, RockLayer;
		// Snapshot version 43 (plan 70 8c2c, decision 26): maxRaining, numClouds, Sandstorm.Happening, IsItStorming, and the ore
		// finder's BestOreType and BestOrePosition (PlayerSceneMetrics).
		public float MaxRaining;
		public int NumClouds;
		public byte Sandstorm, Storm;
		public int BestOreType, BestOreX, BestOreY;
	}

	// Snapshot version 4 (plan 69, 7c part 3): the trail side table. A row per NPC of the types in NpcTrailReaders.Types; its
	// points (oldPos, oldRot) are in one pool, in row order.
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeTrailRow
	{
		// Version 10: the kind (SnapNpc or SnapProjectile); the NPC rows come first, then the projectile rows.
		public byte Kind;
		public int Index, Type, Len;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeTrailPoint
	{
		public float X, Y, Rot;
		// Version 10: a projectile's oldSpriteDirection[k] (0 for an NPC).
		public sbyte Dir;
	}

	// The NPC types whose draw reads oldPos or oldRot: NpcTrailReaders.Types, generated from pristine Main.cs by
	// tools/gen-npc-trail-readers.py (plan 69, 7c part 3).

	internal const byte SnapPlayer = 0, SnapNpc = 1, SnapProjectile = 2, SnapItem = 3;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_layout(out int input, out int sync, out int effect, out int entity, out int world);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_begin_tick(uint tick);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_end_tick();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_set_defer_effects(int on);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_tick_next();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_phase_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_phase_name(int k, out IntPtr ptr, out int len);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_record_input(NativePlayerInput* input);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_record_sync(NativePlayerSync* sync);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_input_counts(out int inputs, out int syncs);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_drain_effects(NativeEffect* output, int capacity, out int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_push_effect(NativeEffect* effect);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_world(NativeWorldSnap* world);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push(NativeEntitySnap* rows, int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_publish();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern uint trs_sim_snapshot_version();
	// The snapshot layout version this file packs (SNAP_VERSION in terraria_rs/src/sim/snapshot.rs).
	internal const uint SnapVersion = 60;
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read(NativeWorldSnap* world, NativeEntitySnap* rows, int capacity, out int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_trails(NativeTrailRow* rows, int count, NativeTrailPoint* points, int npoints);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_trails(NativeTrailRow* rows, int rowCapacity, NativeTrailPoint* points, int pointCapacity, out int rowCount, out int pointCount);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_trail_layout(out int row, out int point);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_players(NativePlayerSnap* rows, int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_players(NativePlayerSnap* rows, int capacity, out int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_player_layout(out int row);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_items(NativeItemRow* rows, int count, byte owner);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_items(NativeItemRow* rows, int capacity, out int count, out byte owner);
	// Version 49 (plan 70 8d2e part C, decision 40): the open container of the item owner (rows packed natively from the store).
	// Version 52 (plan 70 8d5b): the shop rows (nshop, host-packed) and npcShop ride with the chest; the shop is used only with no chest open.
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_container(int chest, byte owner, int npcShop, NativeContainerScalars* scalars, byte* colors, int ncolors, NativeItemRow* shop, int nshop, ulong customMask, int* custom, int ncustom);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_read_container(NativeItemRow* rows, int capacity, NativeContainerHeader* header, NativeContainerScalars* scalars, out byte hasScalars, NativeShopCustom* custom, out byte hasCustom);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_container_layout(out int row, out int scalars, out int rows, out int header, out int custom);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_item_layout(out int row, out int tableRows);
	// Version 50 (plan 70 8d2f, decision 52): the blocked-slot pulse section (80 pulse bytes after a flag, after the container).
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_pulse(byte* times, int ntimes);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_read_pulse(byte* times, out byte present);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_pulse_layout(out int slots, out int header);
	// Version 51 (plan 70 8d3d, decision 56): the per-tick client-effect section (the sim's copy of the CLIENT_EFFECT_KINDS rows, after the pulse).
	// Version 54 (plan 70 8d6e, decision 74): the crafting stations (the owner's adjTile and adjacency flags), pushed each tick, read back.
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_stations(byte owner, byte flags, byte* adj, int nadj);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_stations(out byte owner, out byte flags, out ulong tiles);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_stations_layout(out int size, out int tiles);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_ui(byte* bytes, int len);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_ui(byte* outBytes, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_ui_layout(out int size, out int players, out int npcs, out int items);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_station_tiles(int* tiles, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push_client_fx();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_read_client_fx(NativeEffect* output, int capacity, out int count, out ushort dropped);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_client_fx_layout(out int row, out int max, out int header);

	// Step 1d part 8: true when the pumps and the host queue presentation as effects (SIM_EFFECTS=1, set in On).
	internal static bool EffectsDeferred;
	private static int _state; // 0 unknown, 1 on, -1 off
	private static uint _tick;
	private static NativeEntitySnap[] _rows = new NativeEntitySnap[2048];
	internal static long Ticks, Entities, Inputs, Syncs;

	internal static bool On
	{
		get
		{
			if (_state == 0)
			{
				bool effects = Environment.GetEnvironmentVariable("SIM_EFFECTS") == "1";
				_state = Environment.GetEnvironmentVariable("SIM_INTERFACE") == "1" || effects || Environment.GetEnvironmentVariable("SIM_LIVE") == "1" || Environment.GetEnvironmentVariable("SIM_SNAPSHOT_SWEEP") == "1" ? (LayoutOk() ? 1 : -1) : -1;
				// Step 1d: the pumps queue presentation as effects, played in EndTick (SimEffects).
				if (_state == 1 && effects) { trs_sim_set_defer_effects(1); EffectsDeferred = true; Console.WriteLine("[SIM] effects deferred"); }
			}
			return _state == 1;
		}
	}

	// Queue an effect from the host (a managed emitter); the effects play after the tick, as the native ones.
	internal static void PushEffect(NativeEffect* effect)
	{
		trs_sim_push_effect(effect);
	}

	internal static uint Tick => _tick;

	private static bool LayoutOk()
	{
		int input, sync, effect, entity, world;
		try
		{
			if (trs_sim_layout(out input, out sync, out effect, out entity, out world) != 0) { Console.WriteLine("[SIM] layout call failed; interface off"); return false; }
		}
		catch (Exception e) when (e is DllNotFoundException || e is EntryPointNotFoundException)
		{
			Console.WriteLine("[SIM] no native interface (" + e.GetType().Name + "); interface off");
			return false;
		}
		bool ok = input == sizeof(NativePlayerInput) && sync == sizeof(NativePlayerSync) && effect == sizeof(NativeEffect) && entity == sizeof(NativeEntitySnap) && world == sizeof(NativeWorldSnap);
		uint snapVersion = trs_sim_snapshot_version();
		if (snapVersion != SnapVersion) { Console.WriteLine("[SIM] snapshot version " + snapVersion + ", this host packs " + SnapVersion + " (MISMATCH)"); ok = false; }
		int trailRow, trailPoint;
		bool trailOk = trs_sim_trail_layout(out trailRow, out trailPoint) == 0 && trailRow == sizeof(NativeTrailRow) && trailPoint == sizeof(NativeTrailPoint);
		ok &= trailOk;
		int playerRow;
		ok &= trs_sim_player_layout(out playerRow) == 0 && playerRow == sizeof(NativePlayerSnap);
		int lightRow;
		ok &= LightRecorder.trs_sim_light_layout(out lightRow) == 0 && lightRow == sizeof(LightRecorder.Row);
		int itemRow, itemRows;
		ok &= trs_sim_item_layout(out itemRow, out itemRows) == 0 && itemRow == sizeof(NativeItemRow) && itemRows == ItemTableRows;
		int contRow, contScalars, contRows, contHeader, contCustom;
		ok &= trs_sim_container_layout(out contRow, out contScalars, out contRows, out contHeader, out contCustom) == 0 && contRow == sizeof(NativeItemRow) && contScalars == sizeof(NativeContainerScalars) && contRows == ContainerRows && contHeader == sizeof(NativeContainerHeader) && contCustom == sizeof(NativeShopCustom);
		// Version 50 (decision 52): the pulse section's slot count and its header (one flag byte).
		int pulseSlots, pulseHeader;
		ok &= trs_sim_pulse_layout(out pulseSlots, out pulseHeader) == 0 && pulseSlots == PulseSlots && pulseHeader == 1;
		// Version 51 (decision 56): the client-effect section's row size, row capacity and header.
		int fxRow, fxMax, fxHeader;
		ok &= trs_sim_client_fx_layout(out fxRow, out fxMax, out fxHeader) == 0 && fxRow == sizeof(NativeEffect) && fxMax == ClientFxMax && fxHeader == ClientFxHeader;
		// Version 54 (decision 74): the crafting stations section's byte count and its station tile count.
		int stSize, stTiles;
		ok &= trs_sim_stations_layout(out stSize, out stTiles) == 0 && stSize == StationsSize && stTiles == StationTileCount;
		// Version 55 (decision 94): the UI section's byte count and its slot counts; the managed NPC slots must fit the section.
		int uiSize, uiPlayers, uiNpcs, uiItems;
		ok &= trs_sim_ui_layout(out uiSize, out uiPlayers, out uiNpcs, out uiItems) == 0 && uiSize == UiFixedSize && UiItemRowSize == sizeof(NativeItemRow) && uiPlayers == UiPlayerSlots && uiNpcs == UiNpcSlots && uiItems == UiItemSlots && Main.maxNPCs <= UiNpcSlots;
		Console.WriteLine("[SIM] layout " + (ok ? "ok" : "MISMATCH") + ": input=" + input + "/" + sizeof(NativePlayerInput) + " sync=" + sync + "/" + sizeof(NativePlayerSync) + " effect=" + effect + "/" + sizeof(NativeEffect) + " entity=" + entity + "/" + sizeof(NativeEntitySnap) + " world=" + world + "/" + sizeof(NativeWorldSnap) + " trailRow=" + trailRow + "/" + sizeof(NativeTrailRow) + " trailPoint=" + trailPoint + "/" + sizeof(NativeTrailPoint) + " player=" + playerRow + "/" + sizeof(NativePlayerSnap) + " item=" + itemRow + "/" + sizeof(NativeItemRow) + " items=" + itemRows + "/" + ItemTableRows + " containers=" + contRows + "/" + ContainerRows + " containerRow=" + contRow + "/" + sizeof(NativeItemRow) + " scalars=" + contScalars + "/" + sizeof(NativeContainerScalars) + " containerHeader=" + contHeader + "/" + sizeof(NativeContainerHeader) + " containerCustom=" + contCustom + "/" + sizeof(NativeShopCustom) + " pulse=" + pulseSlots + "/" + PulseSlots + " pulseHeader=" + pulseHeader + "/1" + " clientFx=" + fxRow + "/" + sizeof(NativeEffect) + " clientFxMax=" + fxMax + "/" + ClientFxMax + " stations=" + stSize + "/" + StationsSize + " stationTiles=" + stTiles + "/" + StationTileCount + " ui=" + uiSize + "/" + UiFixedSize + " (fixed, plus the record) uiPlayers=" + uiPlayers + "/" + UiPlayerSlots + " uiNpcs=" + uiNpcs + "/" + UiNpcSlots + " uiItems=" + uiItems + "/" + UiItemSlots + " version=" + snapVersion);
		return ok;
	}

	private static int _phasesState; // 0 unknown, 1 native order, -1 the host's own
	internal static long PhasesRun;

	// Step 1e: the tick's phases in the order the native side hands them out (Main.__SimPhase, rewriter mode
	// sim-phases). SIM_LIVE=1 turns it on (and the interface with it); the phase names must match the native list, else
	// the host keeps its own order. Returns false when the caller should run its own statements.
	internal static bool RunPhases(Main main)
	{
		if (_phasesState == 0) _phasesState = Environment.GetEnvironmentVariable("SIM_LIVE") == "1" && On && PhaseNamesMatch() ? 1 : -1;
		if (_phasesState != 1) return false;
		for (int k = trs_sim_tick_next(); k >= 0; k = trs_sim_tick_next())
		{
			CensusCounter.Hit("phase", k); // 10b-1 census (TRS_CENSUS=1)
			if (CensusCounter.On) CensusCounter.Origin = k; // plan 72 10b-1 follow-up: tile writes and draws count against the phase
			main.__SimPhase(k);
			PhasesRun++;
		}
		if (CensusCounter.On) CensusCounter.Origin = -1;
		return true;
	}

	private static bool PhaseNamesMatch()
	{
		string[] host = Main.__SimPhaseNames;
		int n = trs_sim_phase_count();
		bool ok = n == host.Length;
		for (int k = 0; ok && k < n; k++)
		{
			ok = trs_sim_phase_name(k, out IntPtr ptr, out int len) == 0 && Marshal.PtrToStringUTF8(ptr, len) == host[k];
		}
		Console.WriteLine("[SIM] tick order " + (ok ? "native (" + n + " phases)" : "MISMATCH (native " + n + ", host " + host.Length + "); host order kept"));
		return ok;
	}

	// Before the tick's phases.
	internal static void BeginTick()
	{
		if (!On) return;
		CensusCounter.Hit("tick", 0); // 10b-1 census (TRS_CENSUS=1)
		HostTransport.BeginTick(); // Plan 72, 10a.0: lock-step with the native client when TRS_HOST_PORT is set (HostTransport.cs).
		LinkedLocal.Begin(); HitFeed.BeginTick(); // Plan 72 10b: the linked host's local scope (the client's player is local for the tick); inert without TRS_HOST_PORT.
		_tick = Main.GameUpdateCount;
		HotbarDrive.Tick(); // plan 72 10a.6: HOTBAR_DRIVE=1 only (oracle copies); inert otherwise
		LightRecorder.BeginTick();
		trs_sim_begin_tick(_tick);
	}

	// After the tick's phases: count the inputs, publish the snapshot, play the effects. The linked host's local scope (LinkedLocal)
	// ends here, after the publish, whatever the body does.
	internal static void EndTick()
	{
		LinkedLocal.LookTiles(); // Plan 72 round 2: Main.signHover / signBubble for the linked local player (tooltip and bubble)
		try { EndTickBody(); }
		finally { LinkedLocal.End(); StateDump.EndTick(); } // Plan 75, 15b-0: the whole state for the native game's checks; inert without STATE_DUMP.
	}

	private static void EndTickBody()
	{
		HostTransport.SimEnd();// Plan 72, 10a.1: the sim span (the tick body) ends here, before the snapshot build.
		// Plan 70 8d2e part A: the managed chest rows reach the native store at each tick end, and the census (CHEST_CENSUS=1)
		// checks it. Before the sim guard: Main calls EndTick in every run, so the census does not need the sim on.
		// Version 49 (plan 70 8d2e part C): the open-container fixture (SNAP_CHEST_FIXTURE=1, off by default) before the flush.
		SnapChestFixture.Run();
		// Version 52 (plan 70 8d5b): the bank and shop fixtures (SNAP_BANK_FIXTURE=1, SNAP_SHOP_FIXTURE=1, off by default).
		SnapContainerFixture.Run();
		// Version 50 (plan 70 8d2f): the blocked-slot pulse fixture (SNAP_PULSE_FIXTURE=1, off by default) before the flush.
		SnapPulseFixture.Run();
		// The non-vacuity fixtures of the end-of-8d sweep (SNAP_STATIONS_FIXTURE, SNAP_COINS_FIXTURE, SNAP_CFX_FIXTURE; off by default,
		// oracle copies only), before the flush: they change the world and state both sides read, and never the snapshot layout.
		SnapStationsFixture.Run();
		SnapCoinsFixture.Run();
		SnapCfxFixture.Run();
		// Plan 70 "8 gate run B": the UI and invasion fixture (SNAP_UI_FIXTURE=1, off by default, oracle slot copies only), before the publish.
		SnapUiFixture.Run();
		ChestBridge.EndTick();
		ChestCensus.EndTick((long)Main.GameUpdateCount);
		ChestSaveDump.EndTick((long)Main.GameUpdateCount);
		if (!On) return;
		trs_sim_end_tick();
		Ticks++;
		if (trs_sim_input_counts(out int inputs, out int syncs) == 0) { Inputs += inputs; Syncs += syncs; }
		// Plan 69, 7g6 s3: the effects play first, so the lights their handlers add belong to this tick's snapshot (the list is
		// published with the snapshot). The handlers only present; the snapshot reads the post-update state either way.
		SimEffects.Play();
		HitFeed.EndTick(); // the tick's dust and gore are complete: harvested before the frames go out
		PublishSnapshot();
		if (SimSnapshotSweep.On) { SimSnapshotSweep.Check(); SmartCursorOracle.Drive(); }
		// The pre-FindFrame captures belong to this tick's rows: cleared after the publish and the sweep's read-back.
		Array.Clear(_emotePre, 0, _emotePre.Length);
		Array.Clear(_framePre, 0, _framePre.Length);
		Array.Clear(_framePreRan, 0, _framePreRan.Length);
	}

	// Version 39: SmartCursorHelper.LockedDesiredDirection (a Point?) as the snapshot carries it: the set flag and the X and Y
	// offsets as sbyte (the continuity path sets offsets of -1, 0 or 1; any other value would not fit and is an error here).
	internal static void SmartCursorDirectionOf(out byte set, out sbyte x, out sbyte y)
	{
		Microsoft.Xna.Framework.Point? d = Terraria.GameContent.SmartCursorHelper.LockedDesiredDirection;
		if (!d.HasValue) { set = 0; x = 0; y = 0; return; }
		if (d.Value.X < sbyte.MinValue || d.Value.X > sbyte.MaxValue || d.Value.Y < sbyte.MinValue || d.Value.Y > sbyte.MaxValue)
			throw new InvalidOperationException("LockedDesiredDirection " + d.Value + " does not fit the version 39 snapshot");
		set = 1; x = (sbyte)d.Value.X; y = (sbyte)d.Value.Y;
	}

	private static void PublishSnapshot()
	{
		var world = new NativeWorldSnap
		{
			Time = Main.time,
			DayTime = (byte)(Main.dayTime ? 1 : 0),
			MoonPhase = Main.moonPhase,
			WindSpeed = Main.windSpeedCurrent,
			Raining = (byte)(Main.raining ? 1 : 0),
			TimeForVisualEffects = Main.timeForVisualEffects,
			GlobalTimeWrappedHourly = Main.GlobalTimeWrappedHourly,
			EventFlags = EventFlags(),
			CloudBGActive = Main.cloudBGActive,
			CloudAlpha = Main.cloudAlpha,
			DayRate = Main.dayRate,
			MouseTextColor = Main.mouseTextColor,
			// Version 38 (plan 69 L4 part 4): the pillar shield strengths, as uint16 on the wire (MessageBuffer.cs 3630).
			ShieldStrengthTowerSolar = (ushort)NPC.ShieldStrengthTowerSolar,
			ShieldStrengthTowerVortex = (ushort)NPC.ShieldStrengthTowerVortex,
			ShieldStrengthTowerNebula = (ushort)NPC.ShieldStrengthTowerNebula,
			ShieldStrengthTowerStardust = (ushort)NPC.ShieldStrengthTowerStardust,
			// Version 39 (plan 70 8c1 part 3): the smart cursor outputs (see SmartCursorOf).
			SmartCursorShowing = (byte)(Main.SmartCursorShowing ? 1 : 0),
			SmartCursorX = Main.SmartCursorX,
			SmartCursorY = Main.SmartCursorY,
			// Version 41 (plan 70 8c2a): Main.vampireSeed, a world flag (TryGetBuffTime reads it).
			VampireSeed = (byte)(Main.vampireSeed ? 1 : 0),
			// Version 42: Main.worldSurface and Main.rockLayer (the depth meter's layers).
			WorldSurface = Main.worldSurface,
			RockLayer = Main.rockLayer,
			// Version 43 (plan 70 8c2c, decision 26): the weather, the storm and the ore finder's scan of the local player.
			MaxRaining = Main.maxRaining,
			NumClouds = Main.numClouds,
			Sandstorm = (byte)(Sandstorm.Happening ? 1 : 0),
			Storm = (byte)(Main.IsItStorming ? 1 : 0),
			BestOreType = Main.PlayerSceneMetrics.BestOreType,
			BestOreX = Main.PlayerSceneMetrics.BestOrePosition.X,
			BestOreY = Main.PlayerSceneMetrics.BestOrePosition.Y,
		};
		SmartCursorDirectionOf(out world.LockedDirectionSet, out world.LockedDirectionX, out world.LockedDirectionY);
		trs_sim_snapshot_world(&world);
		int n = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) Add(ref n, PlayerRow(i));
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active) Add(ref n, NpcRow(i));
		for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active) Add(ref n, ProjectileRow(i));
		for (int i = 0; i < 400; i++) if (Main.item[i].active) Add(ref n, ItemRow(i));
		fixed (NativeEntitySnap* p = _rows) trs_sim_snapshot_push(p, n);
		int nt, np;
		PackTrails(out nt, out np);
		fixed (NativeTrailRow* pr = _trailRows) fixed (NativeTrailPoint* pp = _trailPoints) trs_sim_snapshot_push_trails(pr, nt, pp, np);
		int npl = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) _playerRows[npl++] = PlayerSnapOf(i);
		fixed (NativePlayerSnap* pp = _playerRows) trs_sim_snapshot_push_players(pp, npl);
		// Version 44 (decision 27): the owner's item table, after the players.
		PackItemTable(_itemRows, out _itemOwner);
		fixed (NativeItemRow* pi = _itemRows) trs_sim_snapshot_push_items(pi, ItemTableRows, _itemOwner);
		// Version 49 (decision 40): the item owner's open container, after the item table.
		PushContainer();
		// Version 54 (decision 74): the crafting stations, after the container.
		PushStations();
		// Version 55 (decision 94): the UI section (death screen, tooltip inputs, hover flags and the item and NPC rows), after the stations.
		PushUi();
		// Version 50 (decision 52): the blocked-slot pulse, after the container.
		PushPulse();
		// Version 51 (decision 56): the client-effect section, after the pulse.
		PushClientFx();
		trs_sim_snapshot_publish();
		Entities += n;
		if (!string.IsNullOrEmpty(DumpPath) || HostTransport.Enabled) WriteDump(world, n, nt, np, npl);
	}

	// Version 44 (decision 27): the item table's shape. Rows 0-58 inventory, 59-78 armor, 79-88 dye, 89-93 miscEquips, 94-98 miscDyes,
	// 99 trashItem, then the loadouts 0-2 as Armour (20) and Dye (10): lists 6 + 2k and 7 + 2k, then (version 48, decision 33)
	// the carried item Main.mouseItem as list 12, slot 0 (row 190).
	internal const int ItemTableRows = 191;
	internal const byte ItemListCarried = 12;
	internal const byte ItemOwnerNone = 255;
	internal const byte ItemListLoadoutBase = 6;
	private static readonly NativeItemRow[] _itemRows = new NativeItemRow[ItemTableRows];
	private static byte _itemOwner = ItemOwnerNone;

	// The owner of the item table: Main.myPlayer when it names an active player; else the first active player (the headless
	// oracle's synthetic player is slot 0 and Main.myPlayer is 255: Netplay.InitializeServer, PlayerCensus.cs). -1 when none.
	internal static int ItemOwnerSlot()
	{
		int m = Main.myPlayer;
		if (m >= 0 && m < 255 && Main.player[m].active) return m;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) return i;
		return -1;
	}

	// Packs the owner's item table into dst (ItemTableRows rows) and sets owner to its slot, or ItemOwnerNone with zero rows.
	internal static void PackItemTable(NativeItemRow[] dst, out byte owner)
	{
		int slot = ItemOwnerSlot();
		owner = slot < 0 ? ItemOwnerNone : (byte)slot;
		if (slot < 0) { Array.Clear(dst, 0, dst.Length); return; }
		Player p = Main.player[slot];
		int at = 0;
		for (int k = 0; k < 59; k++) PutItemRow(dst, at++, 0, k, p.inventory[k]);
		for (int k = 0; k < 20; k++) PutItemRow(dst, at++, 1, k, p.armor[k]);
		for (int k = 0; k < 10; k++) PutItemRow(dst, at++, 2, k, p.dye[k]);
		for (int k = 0; k < 5; k++) PutItemRow(dst, at++, 3, k, p.miscEquips[k]);
		for (int k = 0; k < 5; k++) PutItemRow(dst, at++, 4, k, p.miscDyes[k]);
		PutItemRow(dst, at++, 5, 0, p.trashItem);
		for (int l = 0; l < 3; l++)
		{
			for (int k = 0; k < 20; k++) PutItemRow(dst, at++, ItemListLoadoutBase + 2 * l, k, p.Loadouts[l].Armor[k]);
			for (int k = 0; k < 10; k++) PutItemRow(dst, at++, ItemListLoadoutBase + 2 * l + 1, k, p.Loadouts[l].Dye[k]);
		}
		PutItemRow(dst, at++, ItemListCarried, 0, Main.mouseItem);
		if (at != ItemTableRows) throw new InvalidOperationException("item table has " + at + " rows, not " + ItemTableRows);
	}

	// Version 49 (plan 70 8d2e part C, decision 40): the open container of the item owner. Player.chest >= 0 is a world chest
	// (Main.chest), -2 to -5 the owner's bank (piggy, safe, defender's forge, void vault), -1 closed. The rows come from the native
	// store (trs_sim_snapshot_push_container packs them, with the name); the colours (the store keeps none) and the scalars come
	// from the managed owner. SNAP_CHEST_NEG=1 pushes a closed container (the sweep's negative: the open one must mismatch).
	internal const int ContainerRows = 40;
	internal const byte ItemListChest = 13;
	// Version 60: the lists of the reforge and guide rows (the UI section, not the item table).
	internal const byte ItemListReforge = 14, ItemListGuide = 15;
	internal static readonly bool ContainerSkip = PortDiagEnv.Get("SNAP_CHEST_NEG") == "1";
	private static readonly NativeItemRow[] _containerRows = new NativeItemRow[ContainerRows];
	private static readonly NativeItemRow[] _containerDump = new NativeItemRow[ContainerRows];
	private static readonly byte[] _containerColors = new byte[ContainerRows * 4];
	// Version 52 (decision 65): the container kinds of the header, and the open NPC shop's rows (Main.instance.shop[npcShop].item).
	internal const byte ContainerKindNone = 0, ContainerKindChest = 1, ContainerKindBank = 2, ContainerKindShop = 3;
	private static readonly NativeItemRow[] _shopRows = new NativeItemRow[ContainerRows];
	// Version 53 (decision 68): the open shop's shopCustomPrice per row, packed by PackShopRows (the mask: bit k = row k has one).
	internal static readonly int[] ShopCustomPrices = new int[ContainerRows];
	internal static ulong ShopCustomMask;

	// The managed NPC shop's rows for this tick into dst: Main.instance.shop[Main.npcShop].item, or 0 rows when no shop is open
	// (npcShop 0 or out of range, or no chest in the slot). The sim decides whether the shop is the open container (no chest open).
	internal static int PackShopRows(NativeItemRow[] dst)
	{
		ShopCustomMask = 0;
		Array.Clear(ShopCustomPrices, 0, ContainerRows);
		int idx = Main.npcShop;
		if (idx <= 0 || idx >= Main.instance.shop.Length) return 0;
		Chest s = Main.instance.shop[idx];
		if (s == null) return 0;
		int n = PackContainerRows(s, dst);
		for (int k = 0; k < n; k++)
		{
			Item it = s.item[k];
			if (it == null || !it.shopCustomPrice.HasValue) continue;
			ShopCustomMask |= 1UL << k;
			ShopCustomPrices[k] = it.shopCustomPrice.Value;
		}
		return n;
	}

	// The managed container of Player.chest, or null when closed or absent.
	internal static Chest ContainerObjectOf(Player p, int chest)
	{
		if (p == null) return null;
		if (chest >= 0) return chest < Main.chest.Length ? Main.chest[chest] : null;
		switch (chest)
		{
			case -2: return p.bank;
			case -3: return p.bank2;
			case -4: return p.bank3;
			case -5: return p.bank4;
			default: return null;
		}
	}

	// The managed rows of a container into dst[0..n): a null row is a zero row. Returns n = min(item count, ContainerRows).
	internal static int PackContainerRows(Chest c, NativeItemRow[] dst)
	{
		if (c == null) return 0;
		Item[] arr = c.item;
		int n = Math.Min(arr.Length, ContainerRows);
		for (int k = 0; k < n; k++)
		{
			Item it = arr[k];
			if (it == null)
			{
				dst[k] = default;
				dst[k].List = ItemListChest;
				dst[k].Slot = (byte)k;
			}
			else PutItemRow(dst, k, ItemListChest, k, it);
		}
		return n;
	}

	// The colours of the first n rows, RGBA, zero for the rest.
	internal static void ColoursOf(NativeItemRow[] rows, int n, byte[] colours)
	{
		Array.Clear(colours, 0, colours.Length);
		for (int k = 0; k < n; k++)
		{
			colours[4 * k] = rows[k].ColorR; colours[4 * k + 1] = rows[k].ColorG;
			colours[4 * k + 2] = rows[k].ColorB; colours[4 * k + 3] = rows[k].ColorA;
		}
	}

	// The owner's scalars of an open container: chest x and y, disableVoidBag, voidVaultInfo bit 0, inventoryChestStack as bits
	// 0-58, and the container's name (the managed name; the native side replaces it with the store's, which must be equal).
	internal static unsafe NativeContainerScalars ContainerScalarsOf(Player p, Chest c)
	{
		NativeContainerScalars sc = default;
		sc.ChestX = p.chestX;
		sc.ChestY = p.chestY;
		sc.DisableVoidBag = p.disableVoidBag;
		sc.VoidVault = (byte)(p.voidVaultInfo[0] ? 1 : 0);
		for (int k = 0; k < 59; k++) if (p.inventoryChestStack[k]) sc.ChestStack |= 1UL << k;
		if (c != null)
		{
			string nm = c.name ?? string.Empty;
			int len = Math.Min(nm.Length, 20);
			sc.NameLen = (byte)len;
			for (int k = 0; k < len; k++) sc.Name[k] = nm[k];
		}
		return sc;
	}

	// Pushes the item owner's container for this tick (after the item table). A closed owner, or no owner, pushes no rows.
	private static unsafe void PushContainer()
	{
		int slot = _itemOwner == ItemOwnerNone ? -1 : _itemOwner;
		Player p = slot < 0 ? null : Main.player[slot];
		int chest = p == null ? -1 : p.chest;
		Chest c = ContainerObjectOf(p, chest);
		int n = PackContainerRows(c, _containerRows);
		ColoursOf(_containerRows, n, _containerColors);
		NativeContainerScalars sc = p == null ? default : ContainerScalarsOf(p, c);
		// Version 52: npcShop always; the shop rows only while a shop is open (the sim takes them with no chest open).
		int npcShop = Main.npcShop;
		int nshop = PackShopRows(_shopRows);
		if (ContainerSkip) { chest = -1; nshop = 0; }
		ulong customMask = nshop > 0 ? ShopCustomMask : 0;
		fixed (byte* pc = _containerColors) fixed (NativeItemRow* ps = _shopRows) fixed (int* pcu = ShopCustomPrices)
			trs_sim_snapshot_push_container(chest, _itemOwner, npcShop, &sc, pc, ContainerRows, ps, nshop, customMask, pcu, ContainerRows);
	}

	// Version 54 (plan 70 8d6e, decision 74): the item owner's crafting stations, as vanilla's Recipe.PlayerMeetsEnvironmentConditions reads
	// them: Player.adjTile (one byte per tile, nonzero = set), adjWaterSource, adjHoney, adjLava, and SpecialSeedFeatures.Mechdusa (the
	// world's seed flag). The managed state is the truth; the snapshot only carries it.
	internal const int StationsSize = 10;
	internal const int StationTileCount = 35;
	internal const byte StationFlagWater = 1, StationFlagHoney = 2, StationFlagLava = 4, StationFlagMechdusa = 8;
	private static byte[] _stationAdj = new byte[0];

	private static unsafe void PushStations()
	{
		int slot = _itemOwner == ItemOwnerNone ? -1 : _itemOwner;
		Player p = slot < 0 ? null : Main.player[slot];
		if (p == null) { trs_sim_snapshot_push_stations(ItemOwnerNone, 0, null, 0); return; }
		if (_stationAdj.Length != p.adjTile.Length) _stationAdj = new byte[p.adjTile.Length];
		for (int t = 0; t < _stationAdj.Length; t++) _stationAdj[t] = p.adjTile[t] ? (byte)1 : (byte)0;
		byte flags = 0;
		if (p.adjWaterSource) flags |= StationFlagWater;
		if (p.adjHoney) flags |= StationFlagHoney;
		if (p.adjLava) flags |= StationFlagLava;
		if (global::Terraria.GameContent.SpecialSeedFeatures.Mechdusa) flags |= StationFlagMechdusa;
		fixed (byte* pa = _stationAdj) trs_sim_snapshot_push_stations(_itemOwner, flags, pa, _stationAdj.Length);
	}

	// Version 55 (plan 70 "8e1 follow-up B", decision 94): the UI section, packed here and validated by the sim (UiSection in
	// sim/snapshot.rs has the same layout). Little-endian. The header, UiHeaderSize bytes: 0 the local slot (ItemOwnerNone when none);
	// 1 i32 respawnTimer; 5 i64 lostCoins; 13 the local flags; 14 u16 ownedProjectileCounts[651] (saturated); 16 the world flags;
	// 17 f32 meleeDamage, 21 rangedDamage, 25 magicDamage, 29 minionDamage, 33 bowEffectiveDamage, 37 gunEffectiveDamage,
	// 41 specialistEffectiveDamage, 45 rapidAttackBonus; 49 i32 meleeCrit, 53 rangedCrit, 57 magicCrit, 61 revolverCritChanceBonus;
	// 65 f32 minionKB, 69 manaCost; 73 the held item's Item.color (R G B A). Then UiPlayerSlots player entries (u8 flags, u8 difficulty),
	// UiNpcSlots NPC flag bytes, UiItemSlots item entries (u8 prefix, u8 expert, i32 rare). The slots are the Main.player, Main.npc
	// and Main.item slots; an inactive slot is zero.
	internal const int UiHeaderSize = 77, UiPlayerSlots = 256, UiNpcSlots = 200, UiItemSlots = 400;
	internal const int UiBaseSize = UiHeaderSize + UiPlayerSlots * 2 + UiNpcSlots + UiItemSlots * 6;
	// Version 56 (plan 70 "8e3 v56", decision 107): the chat tail at UiBaseSize. i32 talkNPC (-1 none); the npc chat text group
	// (u8 flags, u16 byte length, UiChatBuf bytes of UTF-8); u8 editSign; i32 the open sign index (player.sign, -1 none); the sign
	// text group (the same shape, empty with no sign). The flags byte bit 0 (UiChatTruncated) is set when the text was cut.
	internal const int UiChatBuf = 1024, UiChatHead = 3;
	internal const byte UiChatTruncated = 1;
	internal const int UiTalkAt = UiBaseSize, UiNpcChatAt = UiTalkAt + 4, UiEditSignAt = UiNpcChatAt + UiChatHead + UiChatBuf;
	internal const int UiSignIndexAt = UiEditSignAt + 1;
	// Version 57 (plan 70 "8e3 v57", decision 116): the fixed part ends at UiRecordAt. The variable record follows: i32 the hovered
	// sign index (Main.signHover, -1 none), then three texts, each a u32 byte length and that many UTF-8 bytes, never cut: the open
	// sign's text, the hovered sign's text, and the edit text (Main.npcChatText while Main.editSign, else empty). UiTextMax is the
	// parse limit on each length (the Rust side refuses a longer one).
	// Version 58 (plan 70 "8f v58", decision 118; length-prefixed by decision 123, plan 70 "8f v58 length-prefixed"): the map scalars at
	// UiMapAt, after sign_index, 47 bytes: i32 Main.spawnTileX and spawnTileY; i32 LocalPlayer.SpawnX and SpawnY (-1 none); the
	// potion-of-return home position (u8 flag, then f32 x and y) at +16, its original use position at +25; the last golf ball (u8 flag,
	// i32 projectile type, f32 Center x and y) at +34. The fixed part ends at UiRecordAt (UiFixedSize). The record then holds, after the
	// three texts, four u32-counted lists in this order: the active player rows (a u32 count, then per row a u8 slot and UiMapPlayerFields
	// bytes: f32 lastDeathPostion x and y, u8 flags UiMapPlayerShowDeath and UiMapPlayerNotDrawn); the active NPC rows (a u32 count, then
	// per row a u8 slot and UiMapNpcFields bytes: i32 town head (-1 none), i32 boss head (-1 none), f32 boss rotation, u8 town flip, u8
	// boss SpriteEffects, f32 town icon x and y, f32 boss icon x and y); the pylons (a u32 count, then UiPylonEntry bytes per pylon: i16 x,
	// i16 y, u8 kind); the revenge markers (a u32 count, then UiRevengeEntry bytes per marker: f32 x, f32 y, i32 coins). The slots of a list
	// are strictly ascending. An inactive slot is not listed; the Rust decoder gives it the rest values (zero, or -1 heads).
	internal const int UiMapAt = UiSignIndexAt + 4, UiMapScalars = 47, UiMapPlayerFields = 9, UiMapNpcFields = 30;
	internal const int UiMapPlayerEntry = 1 + UiMapPlayerFields, UiMapNpcEntry = 1 + UiMapNpcFields, UiListHead = 4;
	// Version 59 (plan 70 "8i v59", user decision 2026-12-17): the invasion block at UiInvasionAt, after the map scalars, 21 bytes: i32
	// Main.invasionProgress (-1 none), i32 invasionProgressMax, i32 invasionProgressIcon, i32 invasionProgressWave, u8
	// invasionProgressNearInvasion, u32 the report counter (InvasionReportCount: +1 each time Main.ReportInvasionProgress runs). The fixed
	// part ends at UiRecordAt (UiFixedSize).
	internal const int UiInvasionAt = UiMapAt + UiMapScalars, UiInvasionSize = 21;
	// Version 60 (plan 72 10a.6, user approval 2026-12-18): the reforge row (Main.reforgeItem, list 14, slot 0) at UiReforgeAt, the guide row
	// (Main.guideItem, list 15, slot 0) at UiGuideAt, each UiItemRowSize (268) bytes, the container rows' format; then the i32 player.chest
	// (-1 none) at UiChestAt. The fixed part ends at UiRecordAt (UiFixedSize) = 4,833 bytes.
	internal const int UiReforgeAt = UiInvasionAt + UiInvasionSize, UiItemRowSize = 268;
	internal const int UiGuideAt = UiReforgeAt + UiItemRowSize, UiChestAt = UiGuideAt + UiItemRowSize;
	internal const int UiRecordAt = UiChestAt + 4, UiFixedSize = UiRecordAt, UiTextHead = 4, UiTextMax = 16 << 20;
	internal const int UiPylonEntry = 5, UiRevengeEntry = 12;
	internal const byte UiMapPlayerShowDeath = 1, UiMapPlayerNotDrawn = 2;
	internal const byte UiLocalPvpDeath = 1, UiLocalSkipAllowed = 2, UiLocalDetectCreature = 4, UiLocalStinky = 8, UiLocalMagicQuiver = 16, UiLocalSpaceGun = 32;
	internal const byte UiWorldDownedPlantBoss = 1, UiWorldTenthAnniversary = 2;
	internal const byte UiPlayerHostile = 1, UiPlayerMouseInterface = 2, UiNpcTown = 1, UiNpcHunterFriendly = 2;

	private static void PutI32(byte[] b, int at, int v) { WriteU32(b, at, (uint)v); }

	// Version 59: how many times Main.ReportInvasionProgress has run. The rewriter mode `invasion-report` makes that method call
	// InvasionReported() first, in the server and host trees; the counter only counts (the game does the same work).
	private static int _invasionReportCount;
	internal static uint InvasionReportCount => unchecked((uint)System.Threading.Volatile.Read(ref _invasionReportCount));
	public static void InvasionReported() { System.Threading.Interlocked.Increment(ref _invasionReportCount); }
	private static void PutVec2(byte[] b, int at, Vector2 v) { PutF32(b, at, v.X); PutF32(b, at + 4, v.Y); }
	// Version 58: a set Vector2? is a u8 flag 1 and two f32 at at + 1; an unset one leaves the zeros.
	private static void PutOptVec2(byte[] b, int at, Vector2? v)
	{
		if (!v.HasValue) return;
		b[at] = 1;
		PutF32(b, at + 1, v.Value.X);
		PutF32(b, at + 5, v.Value.Y);
	}
	private static void PutF32(byte[] b, int at, float v) { WriteU32(b, at, BitConverter.ToUInt32(BitConverter.GetBytes(v), 0)); }

	// A version 56 chat text group at `at`: u8 flags (UiChatTruncated when cut), u16 byte length, UiChatBuf bytes of UTF-8. A text
	// longer than UiChatBuf bytes is cut back to the last char boundary at or below that size (a continuation byte at the cut means
	// the character starts before it); the flag says so. Null or empty writes length 0.
	private static void PutChatText(byte[] b, int at, string text)
	{
		byte[] utf8 = System.Text.Encoding.UTF8.GetBytes(text ?? "");
		int len = utf8.Length;
		bool truncated = len > UiChatBuf;
		if (truncated)
		{
			len = UiChatBuf;
			while (len > 0 && (utf8[len] & 0xC0) == 0x80) len--;
		}
		b[at] = truncated ? UiChatTruncated : (byte)0;
		b[at + 1] = (byte)len;
		b[at + 2] = (byte)(len >> 8);
		Buffer.BlockCopy(utf8, 0, b, at + UiChatHead, len);
	}

	// Version 57: a variable text at `at`: u32 byte length, then the UTF-8 bytes, never cut. Returns the offset after it.
	private static int PutText(byte[] b, int at, byte[] utf8)
	{
		WriteU32(b, at, (uint)utf8.Length);
		Buffer.BlockCopy(utf8, 0, b, at + UiTextHead, utf8.Length);
		return at + UiTextHead + utf8.Length;
	}

	private static byte[] Utf8(string text)
	{
		return System.Text.Encoding.UTF8.GetBytes(text ?? "");
	}

	// The managed truth of the UI section: the fixed part and its record (version 57), a new array of its exact size. The sweep
	// calls it again to compare.
	internal static byte[] BuildUi()
	{
		// Version 57: the texts come first, their lengths size the array (no cut anywhere).
		int slot = ItemOwnerSlot();
		Player lp = slot >= 0 ? Main.player[slot] : null;
		int sign = lp != null ? lp.sign : -1;
		if (sign < 0 || sign >= global::Terraria.Sign.maxSigns) sign = -1;
		int hover = Main.signHover;
		if (hover < -1 || hover >= global::Terraria.Sign.maxSigns) hover = -1;
		global::Terraria.Sign open = sign >= 0 ? Main.sign[sign] : null;
		global::Terraria.Sign hovered = hover >= 0 ? Main.sign[hover] : null;
		byte[] openUtf8 = Utf8(open != null ? open.text : null);
		byte[] hoverUtf8 = Utf8(hovered != null ? hovered.text : null);
		byte[] editUtf8 = Utf8(Main.editSign ? Main.npcChatText : null);
		// Version 58: the pylon and revenge lists are the record's tail; they are read before the array is sized.
		List<(short x, short y, byte kind)> pylons = PylonRows();
		List<(float x, float y, int coins)> revenge = RevengeRows();
		// Version 58 (length-prefixed): the active player rows and the active NPC rows (a row is its slot and its fields), read before the
		// array is sized. An inactive slot is not listed (the Rust decoder gives it the rest values).
		var playerRows = new List<(int slot, byte[] row)>();
		for (int i = 0; i < UiPlayerSlots; i++)
		{
			Player q = Main.player[i];
			if (!q.active) continue;
			playerRows.Add((i, MapPlayerRow(q)));
		}
		var npcRows = new List<(int slot, byte[] row)>();
		for (int i = 0; i < UiNpcSlots && i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			npcRows.Add((i, MapNpcRow(n)));
		}
		byte[] b = new byte[UiFixedSize + 4 + 3 * UiTextHead + openUtf8.Length + hoverUtf8.Length + editUtf8.Length
			+ UiListHead + UiMapPlayerEntry * playerRows.Count + UiListHead + UiMapNpcEntry * npcRows.Count
			+ UiListHead + UiPylonEntry * pylons.Count + UiListHead + UiRevengeEntry * revenge.Count];
		Array.Clear(b, 0, b.Length);
		b[0] = slot < 0 ? ItemOwnerNone : (byte)slot;
		byte world = 0;
		if (NPC.downedPlantBoss) world |= UiWorldDownedPlantBoss;
		if (Main.tenthAnniversaryWorld) world |= UiWorldTenthAnniversary;
		b[16] = world;
		if (slot >= 0)
		{
			Player p = Main.player[slot];
			PutI32(b, 1, p.respawnTimer);
			long lost = p.lostCoins;
			for (int i = 0; i < 8; i++) b[5 + i] = (byte)(lost >> (8 * i));
			byte lf = 0;
			if (p.pvpDeath) lf |= UiLocalPvpDeath;
			if (p.AllowsRespawnTimerSkip()) lf |= UiLocalSkipAllowed;
			if (p.detectCreature) lf |= UiLocalDetectCreature;
			if (p.stinky) lf |= UiLocalStinky;
			if (p.magicQuiver) lf |= UiLocalMagicQuiver;
			if (p.spaceGun) lf |= UiLocalSpaceGun;
			b[13] = lf;
			int owned = Math.Min(Math.Max(p.ownedProjectileCounts[651], 0), 65535);
			b[14] = (byte)owned;
			b[15] = (byte)(owned >> 8);
			PutF32(b, 17, p.meleeDamage);
			PutF32(b, 21, p.rangedDamage);
			PutF32(b, 25, p.magicDamage);
			PutF32(b, 29, p.minionDamage);
			PutF32(b, 33, p.bowEffectiveDamage);
			PutF32(b, 37, p.gunEffectiveDamage);
			PutF32(b, 41, p.specialistEffectiveDamage);
			PutF32(b, 45, p.rapidAttackBonus);
			PutI32(b, 49, p.meleeCrit);
			PutI32(b, 53, p.rangedCrit);
			PutI32(b, 57, p.magicCrit);
			PutI32(b, 61, p.revolverCritChanceBonus);
			PutF32(b, 65, p.minionKB);
			PutF32(b, 69, p.manaCost);
			Item held = p.inventory[p.selectedItem];
			b[73] = held.color.R; b[74] = held.color.G; b[75] = held.color.B; b[76] = held.color.A;
		}
		for (int i = 0; i < UiPlayerSlots; i++)
		{
			Player q = Main.player[i];
			if (!q.active) continue;
			byte f = 0;
			if (q.hostile) f |= UiPlayerHostile;
			if (q.mouseInterface) f |= UiPlayerMouseInterface;
			b[UiHeaderSize + 2 * i] = f;
			b[UiHeaderSize + 2 * i + 1] = q.difficulty;
		}
		int npcAt = UiHeaderSize + 2 * UiPlayerSlots;
		for (int i = 0; i < UiNpcSlots && i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			byte f = 0;
			if (n.townNPC) f |= UiNpcTown;
			if (n.AppearsFriendlyToHunterPotion()) f |= UiNpcHunterFriendly;
			b[npcAt + i] = f;
		}
		int itemAt = npcAt + UiNpcSlots;
		for (int i = 0; i < UiItemSlots; i++)
		{
			WorldItem it = Main.item[i];
			if (!it.active) continue;
			int at = itemAt + 6 * i;
			b[at] = it.prefix;
			b[at + 1] = (byte)(it.inner.expert ? 1 : 0);
			PutI32(b, at + 2, it.inner.rare);
		}
		// Version 58 (decision 118, length-prefixed by decision 123): the map scalars, in the fixed part. The rows are in the record.
		PutI32(b, UiMapAt, Main.spawnTileX);
		PutI32(b, UiMapAt + 4, Main.spawnTileY);
		PutI32(b, UiMapAt + 8, lp != null ? lp.SpawnX : -1);
		PutI32(b, UiMapAt + 12, lp != null ? lp.SpawnY : -1);
		if (lp != null)
		{
			PutOptVec2(b, UiMapAt + 16, lp.PotionOfReturnHomePosition);
			PutOptVec2(b, UiMapAt + 25, lp.PotionOfReturnOriginalUsePosition);
		}
		Projectile ball = Main.LocalGolfState != null ? Main.LocalGolfState.GetLastHitBall() : null;
		if (ball != null)
		{
			b[UiMapAt + 34] = 1;
			PutI32(b, UiMapAt + 35, ball.type);
			PutVec2(b, UiMapAt + 39, ball.Center);
		}
		// Version 59: the invasion block (the five statics the bar reads and the report counter).
		PutI32(b, UiInvasionAt, Main.invasionProgress);
		PutI32(b, UiInvasionAt + 4, Main.invasionProgressMax);
		PutI32(b, UiInvasionAt + 8, Main.invasionProgressIcon);
		PutI32(b, UiInvasionAt + 12, Main.invasionProgressWave);
		b[UiInvasionAt + 16] = Main.invasionProgressNearInvasion ? (byte)1 : (byte)0;
		WriteU32(b, UiInvasionAt + 17, InvasionReportCount);
		// Version 60: the reforge and guide rows (the globals, packed with or without a player) and the chest index (-1 with no player).
		PutItemRowBytes(b, UiReforgeAt, ItemListReforge, Main.reforgeItem);
		PutItemRowBytes(b, UiGuideAt, ItemListGuide, Main.guideItem);
		PutI32(b, UiChestAt, lp != null ? lp.chest : -1);
		// Version 56: the talk NPC and the open sign are the local player's (-1 with none); the chat text and editSign are global.
		PutI32(b, UiTalkAt, lp != null ? lp.talkNPC : -1);
		PutI32(b, UiSignIndexAt, sign);
		PutChatText(b, UiNpcChatAt, Main.npcChatText);
		b[UiEditSignAt] = Main.editSign ? (byte)1 : (byte)0;
		// Version 57: the variable record at UiRecordAt (the hovered sign index, then the three texts).
		PutI32(b, UiRecordAt, hover);
		int recAt = PutText(b, UiRecordAt + 4, openUtf8);
		recAt = PutText(b, recAt, hoverUtf8);
		recAt = PutText(b, recAt, editUtf8);
		// Version 58 (length-prefixed): the active player rows, then the active NPC rows (a u32 count, then per row a u8 slot and its fields),
		// then the pylon list and the revenge markers (a u32 count, then the entries).
		WriteU32(b, recAt, (uint)playerRows.Count);
		recAt += UiListHead;
		foreach (var pr in playerRows)
		{
			b[recAt] = (byte)pr.slot;
			Buffer.BlockCopy(pr.row, 0, b, recAt + 1, pr.row.Length);
			recAt += UiMapPlayerEntry;
		}
		WriteU32(b, recAt, (uint)npcRows.Count);
		recAt += UiListHead;
		foreach (var nr in npcRows)
		{
			b[recAt] = (byte)nr.slot;
			Buffer.BlockCopy(nr.row, 0, b, recAt + 1, nr.row.Length);
			recAt += UiMapNpcEntry;
		}
		WriteU32(b, recAt, (uint)pylons.Count);
		recAt += UiListHead;
		foreach (var pl in pylons)
		{
			b[recAt] = (byte)pl.x; b[recAt + 1] = (byte)(pl.x >> 8);
			b[recAt + 2] = (byte)pl.y; b[recAt + 3] = (byte)(pl.y >> 8);
			b[recAt + 4] = pl.kind;
			recAt += UiPylonEntry;
		}
		WriteU32(b, recAt, (uint)revenge.Count);
		recAt += 4;
		foreach (var rm in revenge)
		{
			PutF32(b, recAt, rm.x);
			PutF32(b, recAt + 4, rm.y);
			PutI32(b, recAt + 8, rm.coins);
			recAt += UiRevengeEntry;
		}
		return b;
	}

	// Version 58 (length-prefixed): one listed player row's fields (UiMapPlayerFields bytes): f32 lastDeathPostion x and y, u8 flags.
	private static byte[] MapPlayerRow(Player q)
	{
		byte[] r = new byte[UiMapPlayerFields];
		PutVec2(r, 0, q.lastDeathPostion);
		byte mf = 0;
		if (q.showLastDeath) mf |= UiMapPlayerShowDeath;
		if (q.ShouldNotDraw) mf |= UiMapPlayerNotDrawn;
		r[8] = mf;
		return r;
	}

	// Version 58 (length-prefixed): one listed NPC row's fields (UiMapNpcFields bytes). The heads are -1 until a head is drawn.
	private static byte[] MapNpcRow(NPC n)
	{
		byte[] r = new byte[UiMapNpcFields];
		PutI32(r, 0, -1);
		PutI32(r, 4, -1);
		// DrawNPCMapIcons3 and DrawNPCMapIcons: a town icon when its head index is above 0 (CanBeSeen_Townie is always true).
		if (n.townNPC)
		{
			int head = TownNPCProfiles.GetHeadIndexSafe(n);
			if (head > 0)
			{
				PutI32(r, 0, head);
				r[12] = n.direction > 0 ? (byte)1 : (byte)0;
				PutVec2(r, 14, n.Center + new Vector2(0f, n.gfxOffY) + n.netOffset);
			}
		}
		int bossHead = n.GetBossHeadTextureIndex();
		if (bossHead != -1)
		{
			PutI32(r, 4, bossHead);
			PutF32(r, 8, n.GetBossHeadRotation());
			r[13] = (byte)n.GetBossHeadSpriteEffects();
			PutVec2(r, 22, BossHeadCentre(n));
		}
		return r;
	}

	// Version 58 (decision 118): Main.PylonSystem.Pylons in list order (TeleportPylonInfo: PositionInTiles, TypeOfPylon).
	private static List<(short x, short y, byte kind)> PylonRows()
	{
		var rows = new List<(short x, short y, byte kind)>();
		if (Main.PylonSystem == null) return rows;
		foreach (TeleportPylonInfo info in Main.PylonSystem.Pylons)
			rows.Add((info.PositionInTiles.X, info.PositionInTiles.Y, (byte)info.TypeOfPylon));
		return rows;
	}

	// Version 58 (decision 118): NPC.RevengeManager's marker list, in list order. Its fields are private: read by reflection
	// (_markers and _markersLock on the system, _location and _coinsValue on each marker), under the system's own lock.
	private static readonly FieldInfo RevengeMarkersField = typeof(CoinLossRevengeSystem).GetField("_markers", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo RevengeLockField = typeof(CoinLossRevengeSystem).GetField("_markersLock", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo RevengeLocationField = typeof(CoinLossRevengeSystem.RevengeMarker).GetField("_location", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo RevengeCoinsField = typeof(CoinLossRevengeSystem.RevengeMarker).GetField("_coinsValue", BindingFlags.NonPublic | BindingFlags.Instance);

	private static List<(float x, float y, int coins)> RevengeRows()
	{
		var rows = new List<(float x, float y, int coins)>();
		if (RevengeBridge.Live)
		{
			// 10b-7: the native store owns the markers (the managed list stays empty).
			foreach (NativeRevengeMarker m in RevengeBridge.Markers()) rows.Add((m.LocationX, m.LocationY, m.CoinsValue));
			return rows;
		}
		CoinLossRevengeSystem mgr = NPC.RevengeManager;
		if (mgr == null) return rows;
		var list = (System.Collections.IList)RevengeMarkersField.GetValue(mgr);
		object gate = RevengeLockField.GetValue(mgr);
		lock (gate)
		{
			foreach (object m in list)
			{
				Vector2 at = (Vector2)RevengeLocationField.GetValue(m);
				rows.Add((at.X, at.Y, (int)RevengeCoinsField.GetValue(m)));
			}
		}
		return rows;
	}

	// Version 58: the boss head's draw centre (DrawNPCMapIcons): Center + (0, gfxOffY) + netOffset; for type 134 the average Center of
	// the chain (the NPC, then the NPCs its ai[0] links to while they are types 134 to 136, at most 15). The chain's index guard is
	// ours: vanilla would index past the array; here the chain stops there.
	private static Vector2 BossHeadCentre(NPC n)
	{
		if (n.type != 134) return n.Center + new Vector2(0f, n.gfxOffY) + n.netOffset;
		Vector2 center = n.Center;
		int count = 1;
		int next = (int)n.ai[0];
		while (count < 15 && next >= 0 && next < Main.maxNPCs && Main.npc[next].active && Main.npc[next].type >= 134 && Main.npc[next].type <= 136)
		{
			count++;
			center += Main.npc[next].Center;
			next = (int)Main.npc[next].ai[0];
		}
		return center / (float)count;
	}

	private static unsafe void PushUi()
	{
		byte[] b = BuildUi();
		fixed (byte* pu = b) trs_sim_snapshot_push_ui(pu, b.Length);
	}

	// Reads the published UI section (the fixed part and its record) into a new array of its exact size, or null on a failed read.
	// The Rust read returns SIM_WRONG_SIZE (2) and writes nothing when the buffer is short, so the buffer doubles until it fits.
	internal static unsafe byte[] ReadUiBytes()
	{
		for (int cap = 8192; cap <= (1 << 26); cap *= 2)
		{
			byte[] dst = new byte[cap];
			int status;
			fixed (byte* pr = dst) status = trs_sim_snapshot_read_ui(pr, cap);
			if (status == 2) continue;
			if (status < 0) return null;
			byte[] exact = new byte[status];
			Buffer.BlockCopy(dst, 0, exact, 0, status);
			return exact;
		}
		return null;
	}

	// Reads the published container back: the header (rows, owner, kind, bank, npcShop), the scalars and whether they follow. Returns the status.
	internal static unsafe int ReadContainer(NativeItemRow[] rows, out NativeContainerHeader header, out NativeContainerScalars sc, out byte hasScalars, out NativeShopCustom custom, out byte hasCustom)
	{
		NativeContainerScalars local = default;
		NativeContainerHeader hd = default;
		NativeShopCustom cu = default;
		byte h = 0, hc = 0;
		int status;
		fixed (NativeItemRow* pr = rows)
			status = trs_sim_snapshot_read_container(pr, rows.Length, &hd, &local, out h, &cu, out hc);
		header = hd; hasScalars = h; sc = local; custom = cu; hasCustom = hc;
		return status;
	}

	// Version 50 (plan 70 8d2f, decision 52): the blocked-slot pulse. The managed table is vanilla's ItemSlot.playerSlotPulseEffects
	// (ItemSlot.cs 225-240, 505-525, 532-538), read by reflection because the field is private. Byte k of the PulseSlots bytes is 0 for
	// no pulse, else the entry's time + 1: bytes 0-39 are the owner's inventory slots Inventory0 + 10 .. + 49 (quick stack's refusable
	// range), bytes 40-79 the void bag's Bank4_0 + 0 .. + 39. The managed state is the truth; the snapshot only carries it.
	// SNAP_PULSE_NEG=1 pushes no pulse (the sweep's negative: every active tick must then mismatch).
	internal const int PulseSlots = 80;
	internal const int PulseInvSlots = 40;
	private const int PulseFirstInvSlot = 10;
	internal static readonly bool PulseSkip = PortDiagEnv.Get("SNAP_PULSE_NEG") == "1";
	private static readonly byte[] _pulseTimes = new byte[PulseSlots];
	private static FieldInfo _pulseTable, _pulseTime;
	private static PropertyInfo _pulseActive;

	// The managed pulse of the refusable slots into dst (PulseSlots bytes, zeroed first). Returns the number of active bytes (0: none).
	// Not affected by the negative switch: the sweep compares against this.
	internal static int PackPulseManaged(byte[] dst)
	{
		Array.Clear(dst, 0, dst.Length);
		if (_pulseTable == null)
		{
			_pulseTable = typeof(Terraria.UI.ItemSlot).GetField("playerSlotPulseEffects", BindingFlags.NonPublic | BindingFlags.Static);
			Type pe = typeof(Terraria.UI.ItemSlot).GetNestedType("PulseEffect", BindingFlags.Public | BindingFlags.NonPublic);
			_pulseTime = pe.GetField("time", BindingFlags.Public | BindingFlags.Instance);
			_pulseActive = pe.GetProperty("IsActive", BindingFlags.Public | BindingFlags.Instance);
		}
		Array table = (Array)_pulseTable.GetValue(null);
		if (table == null) return 0;
		int n = 0;
		for (int k = 0; k < PulseSlots; k++)
		{
			int slot = k < PulseInvSlots ? Terraria.ID.PlayerItemSlotID.Inventory0 + PulseFirstInvSlot + k : Terraria.ID.PlayerItemSlotID.Bank4_0 + (k - PulseInvSlots);
			object e = table.GetValue(slot);
			if (!(bool)_pulseActive.GetValue(e)) continue;
			dst[k] = (byte)Math.Min((int)_pulseTime.GetValue(e) + 1, 255);
			n++;
		}
		return n;
	}

	// Pushes this tick's pulse section (after the container). No active pulse pushes 0 bytes (the flag 0 alone on the wire).
	private static unsafe void PushPulse()
	{
		int n = PackPulseManaged(_pulseTimes);
		if (PulseSkip) n = 0;
		fixed (byte* pt = _pulseTimes) trs_sim_snapshot_push_pulse(pt, n > 0 ? PulseSlots : 0);
	}

	// Version 51 (plan 70 8d3d, decision 56): the client-effect section. SNAP_CFX_NEG=1 packs none (the sweep's negative: the section
	// stays empty, so every tick with rows must mismatch). The sim's copy is per tick and cleared at each tick's start.
	internal const int ClientFxMax = 32;
	internal const int ClientFxHeader = 4;
	internal static readonly bool ClientFxSkip = PortDiagEnv.Get("SNAP_CFX_NEG") == "1";

	private static void PushClientFx()
	{
		if (ClientFxSkip) return;
		trs_sim_snapshot_push_client_fx();
	}

	// Reads the published client-effect section back: the row count and the dropped count (rows into dst, first `count`).
	internal static unsafe int ReadClientFx(NativeEffect[] dst, out int count, out ushort dropped)
	{
		int n = 0;
		ushort d = 0;
		int status;
		fixed (NativeEffect* p = dst) status = trs_sim_snapshot_read_client_fx(p, dst.Length, out n, out d);
		count = n;
		dropped = d;
		return status;
	}

	// Reads the published pulse back (version 50): the PulseSlots bytes (zeros when closed) and whether a pulse is active.
	internal static unsafe int ReadPulse(byte[] dst, out byte present)
	{
		byte pr = 0;
		int status;
		fixed (byte* pt = dst) status = trs_sim_snapshot_read_pulse(pt, out pr);
		present = pr;
		return status;
	}

	// Version 60: one item row's bytes at `at` of the UI section (the packed NativeItemRow, the same bytes as a container row).
	private static unsafe void PutItemRowBytes(byte[] b, int at, int list, Item item)
	{
		NativeItemRow[] tmp = new NativeItemRow[1];
		PutItemRow(tmp, 0, list, 0, item);
		fixed (NativeItemRow* p = tmp)
		{
			byte* src = (byte*)p;
			for (int i = 0; i < UiItemRowSize; i++) b[at + i] = src[i];
		}
	}

	private static void PutItemRow(NativeItemRow[] dst, int at, int list, int slot, Item item)
	{
		ref NativeItemRow r = ref dst[at];
		r.List = (byte)list;
		r.Slot = (byte)slot;
		ItemRecordBridge.Pack(item, ref r.Rec);
		r.Rec.ext = 0; // not written by Pack: the extension slot is zero (plans/59 D2)
		r.ColorR = item.color.R; r.ColorG = item.color.G; r.ColorB = item.color.B; r.ColorA = item.color.A;
	}

	// The vanilla count rule of ItemSlot.Draw for context 13 (the hotbar slots, pristine UI/ItemSlot.cs 2597-2687), run on the
	// given inventory. -1 when the slot shows no count. Used by the host for the item owner only (decision 27).
	internal static int HotbarCountOf(Player player, Item[] inv, int slot)
	{
		Item item = inv[slot];
		int num22 = -1;
		if (item.DD2Summon)
		{
			for (int i = 0; i < 58; i++) if (inv[i].type == 3822) num22 += inv[i].stack;
			if (num22 >= 0) num22++;
		}
		if (item.useAmmo > 0)
		{
			int useAmmo = item.useAmmo;
			num22 = 0;
			for (int j = 0; j < 58; j++) if (inv[j].ammo == useAmmo) num22 += inv[j].stack;
		}
		if (item.fishingPole > 0)
		{
			num22 = 0;
			for (int k = 0; k < 58; k++) if (inv[k].bait > 0) num22 += inv[k].stack;
		}
		if (item.tileWand > 0)
		{
			int tileWand = item.tileWand;
			num22 = 0;
			for (int l = 0; l < 58; l++) if (inv[l].type == tileWand) num22 += inv[l].stack;
		}
		if (player.TryGetFlexibleWandAvailableUsageCount(item, out var amount)) num22 = amount;
		else if (item.GetFlexibleTileWand() != null && item.GetFlexibleTileWand().ShowsHoverAmmoIcon) num22 = 0;
		int type = item.type;
		if ((uint)(type - 1071) <= 1u || (uint)(type - 1543) <= 1u)
		{
			Item item2 = player.FindPaintOrCoating();
			if (item2 != null) num22 = item2.stack;
		}
		if (item.type == 509 || item.type == 851 || item.type == 850 || item.type == 3612 || item.type == 3625 || item.type == 3611)
		{
			num22 = 0;
			for (int m = 0; m < 58; m++) if (inv[m].type == 530) num22 += inv[m].stack;
		}
		return num22;
	}

	// Version 4: the trail side table, from the NPCs in NpcTrailReaders.Types (slot order). Each row's length is the set's
	// TrailCacheLength for its type; the points are oldPos[k] and oldRot[k] for k below that length.
	private static NativeTrailRow[] _trailRows = new NativeTrailRow[256];
	private static NativeTrailPoint[] _trailPoints = new NativeTrailPoint[1024];

	// Version 10: projectile rows too (ProjTrailReaders.IsReader(type, the instance's aiStyle), generated by
	// tools/gen-proj-trail-readers.py); their length is the projectile's own array length (SetDefaults sizes it to
	// ProjectileID.Sets.TrailCacheLength[type]) and their points carry oldSpriteDirection.
	internal static bool TrailRowOf(byte kind, int i, out NativeTrailRow row)
	{
		row = default;
		if (kind == SnapNpc)
		{
			NPC n = Main.npc[i];
			if (!n.active || !NpcTrailReaders.Types.Contains(n.type)) return false;
			row = new NativeTrailRow { Kind = SnapNpc, Index = i, Type = n.type, Len = Terraria.ID.NPCID.Sets.TrailCacheLength[n.type] };
			return true;
		}
		Projectile j = Main.projectile[i];
		if (!j.active || !ProjTrailReaders.IsReader(j.type, j.aiStyle)) return false;
		row = new NativeTrailRow { Kind = SnapProjectile, Index = i, Type = j.type, Len = j.oldPos.Length };
		return true;
	}

	internal static NativeTrailPoint TrailPointOf(byte kind, int i, int k)
	{
		if (kind == SnapNpc)
		{
			NPC n = Main.npc[i];
			return new NativeTrailPoint { X = n.oldPos[k].X, Y = n.oldPos[k].Y, Rot = n.oldRot[k] };
		}
		Projectile j = Main.projectile[i];
		return new NativeTrailPoint { X = j.oldPos[k].X, Y = j.oldPos[k].Y, Rot = j.oldRot[k], Dir = (sbyte)j.oldSpriteDirection[k] };
	}

	internal static readonly byte[] TrailKinds = { SnapNpc, SnapProjectile };

	internal static int TrailSlots(byte kind) => kind == SnapNpc ? Main.maxNPCs : Main.maxProjectiles;

	private static void PackTrails(out int nRows, out int nPoints)
	{
		nRows = 0;
		nPoints = 0;
		foreach (byte kind in TrailKinds)
		{
			for (int i = 0; i < TrailSlots(kind); i++)
			{
				if (!TrailRowOf(kind, i, out NativeTrailRow row)) continue;
				if (nRows == _trailRows.Length) Array.Resize(ref _trailRows, nRows * 2);
				while (nPoints + row.Len > _trailPoints.Length) Array.Resize(ref _trailPoints, _trailPoints.Length * 2);
				_trailRows[nRows++] = row;
				for (int k = 0; k < row.Len; k++) _trailPoints[nPoints++] = TrailPointOf(kind, i, k);
			}
		}
	}

	private static readonly NativePlayerSnap[] _playerRows = new NativePlayerSnap[256];

	// Version 10 (plan 69, 7d2): the player side table row of slot i. MountedCenter and GetArmPosition() are pure
	// accessors of the player's state after the tick, packed as their results; the sleeping and sitting offsets likewise
	// (GetSleepingOffsetInfo, GetSittingOffsetInfo). The held item is inventory[selectedItem] (Player.HeldItem).
	// Reads the mount internals of Mount (private fields) for the snapshot; 0 with no mount. Plan 69 (7e6-c2).
	private static void MountInternals(Player p, ref NativePlayerSnap r)
	{
		r.MountPetting = (byte)((p.petting.isPetting && p.petting.mount) ? 1 : 0);
		if (!p.mount.Active) return;
		const BindingFlags bf = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance;
		object m = p.mount;
		r.MountSuperCart = (byte)((bool)m.GetType().GetField("_shouldSuperCart", bf).GetValue(m) ? 1 : 0);
		r.MountBroomWind = (byte)(Terraria.WorldGen.InAPlaceWithWind((int)(p.Center.X / 16f), (int)(p.Center.Y / 16f), 1, 1) ? 1 : 0);
		r.MountFrameExtra = (int)m.GetType().GetField("_frameExtra", bf).GetValue(m);
		r.MountIdleTime = (int)m.GetType().GetField("_idleTime", bf).GetValue(m);
		r.MountIdleTimeNext = (int)m.GetType().GetField("_idleTimeNext", bf).GetValue(m);
		r.MountAbilityCharge = (int)m.GetType().GetField("_abilityCharge", bf).GetValue(m);
		r.MountFishronCounter = p.MountFishronSpecialCounter;
		object md = m.GetType().GetField("_mountSpecificData", bf).GetValue(m);
		for (int k = 0; k < 16; k++) r.MountDrillBeams[k] = -1;
		if (md == null) return;
		if (md.GetType().Name == "ExtraFrameMountData")
		{
			r.MountExtraFrame = (int)md.GetType().GetField("frame", bf).GetValue(md);
			r.MountExtraFrameCounter = (float)md.GetType().GetField("frameCounter", bf).GetValue(md);
		}
		if (md.GetType().Name == "DrillMountData")
		{
			r.MountDiodeRotation = (float)md.GetType().GetField("diodeRotation", bf).GetValue(md);
			r.MountOuterRingRotation = (float)md.GetType().GetField("outerRingRotation", bf).GetValue(md);
			var beams = (Array)md.GetType().GetField("beams", bf).GetValue(md);
			for (int k = 0; k < beams.Length && k < 8; k++)
			{
				object bm = beams.GetValue(k);
				var t = (Terraria.DataStructures.Point16)bm.GetType().GetField("curTileTarget", bf).GetValue(bm);
				r.MountDrillBeams[2 * k] = t.X; r.MountDrillBeams[2 * k + 1] = t.Y;
			}
		}
	}

	internal static NativePlayerSnap PlayerSnapOf(int i)
	{
		Player p = Main.player[i];
		Item held = p.inventory[p.selectedItem];
		var r = new NativePlayerSnap
		{
			Index = i,
			MountedCenterX = p.MountedCenter.X, MountedCenterY = p.MountedCenter.Y,
			GfxOffY = p.gfxOffY, GravDir = p.gravDir, FullRotation = p.fullRotation,
			MountType = p.mount.Active ? p.mount.Type : -1,
			MountPlayerOffset = p.mount.PlayerOffset,
			ItemAnimation = p.itemAnimation, ItemAnimationMax = p.itemAnimationMax,
			HeldHoldStyle = held.holdStyle, HeldUseStyle = held.useStyle,
			HeldUseAnimation = Terraria.ID.ContentSamples.ItemsByType.TryGetValue(held.type, out Item sample) ? sample.useAnimation : 0,
			BodyFrameWidth = (short)p.bodyFrame.Width, BodyFrameHeight = (short)p.bodyFrame.Height,
			Head = p.head, Body = p.body, StringColor = p.stringColor,
			Stealth = p.stealth, GhostFade = p.ghostFade, MeleeSpeed = p.meleeSpeed, WhipRangeMultiplier = p.whipRangeMultiplier,
			MaxMinions = p.maxMinions, PettingProj = p.petting.proj, CPet = p.cPet,
			NameId = ProjTrailReaders.NameId(p.name),
			MiscCounter = p.miscCounter,
			HeldItemScale = p.inventory[p.selectedItem].scale,
			MinionAttackTargetNpc = p.MinionAttackTargetNPC,
			Team = p.team,
		};
		PackUtf16(p.name, 20, out r.NameLen, r.Name);
		// Version 41 (plan 70 8c2a, approved 2026-12-12): the resource bar inputs (see NativePlayerSnap).
		r.StatLifeMaxBase = p.statLifeMax;
		r.Ghost = (byte)(p.ghost ? 1 : 0);
		for (int k = 0; k < Player.maxBuffs; k++) { r.BuffType[k] = p.buffType[k]; r.BuffTime[k] = p.buffTime[k]; }
		r.Breath = p.breath; r.BreathMax = p.breathMax;
		r.LavaTime = p.lavaTime; r.LavaMax = p.lavaMax;
		r.LavaWet = (byte)(p.lavaWet ? 1 : 0);
		r.HoneyWet = (byte)(p.honeyWet ? 1 : 0);
		r.MountBuff = p.mount.Active ? p.mount.BuffType : -1;
		// Version 42 (plan 70 8c2b part 2, approved 2026-12-12): see NativePlayerSnap.
		r.SelectedItem = p.selectedItem;
		r.HbLocked = (byte)(p.hbLocked ? 1 : 0);
		for (int k = 0; k < 13; k++) r.HideInfo[k] = (byte)(p.hideInfo[k] ? 1 : 0);
		for (int k = 0; k < 12; k++) r.BuilderAccStatus[k] = (byte)p.builderAccStatus[k];
		r.AccWatch = p.accWatch; r.AccWatchTime = p.accWatchTime;
		r.AccDepthMeter = p.accDepthMeter; r.AccCompass = p.accCompass;
		r.AccCalendar = (byte)(p.accCalendar ? 1 : 0); r.AccWeatherRadio = (byte)(p.accWeatherRadio ? 1 : 0);
		r.AccStopwatch = (byte)(p.accStopwatch ? 1 : 0); r.AccOreFinder = (byte)(p.accOreFinder ? 1 : 0);
		r.AccFishFinder = (byte)(p.accFishFinder ? 1 : 0); r.AccJarOfSouls = (byte)(p.accJarOfSouls ? 1 : 0);
		r.AccDreamCatcher = (byte)(p.accDreamCatcher ? 1 : 0); r.AccCritterGuide = (byte)(p.accCritterGuide ? 1 : 0);
		r.AccCritterGuideNumber = p.accCritterGuideNumber; r.AccCritterGuideCounter = p.accCritterGuideCounter;
		r.AccThirdEye = (byte)(p.accThirdEye ? 1 : 0); r.AccThirdEyeNumber = p.accThirdEyeNumber; r.AccThirdEyeCounter = p.accThirdEyeCounter;
		r.Spectating = p.spectating;
		r.CanDeathSpectate = (byte)(p.CanDeathSpectate ? 1 : 0);
		r.Sign = p.sign; r.Chest = p.chest;
		// Version 43 (plan 70 8c2c, decision 26): see NativePlayerSnap.
		r.LastCreatureHit = p.lastCreatureHit;
		r.LastCreatureKillCount = p.lastCreatureHit > 0 ? BannerSystem.GetKillCount(p.lastCreatureHit) : 0;
		PlayerFishingConditions fishing = p.GetFishingConditions();
		r.FishBaitType = fishing.BaitItemType; r.FishFinalLevel = fishing.FinalFishingLevel;
		r.InfoAccMechShowWires = (byte)(p.InfoAccMechShowWires ? 1 : 0);
		r.AutoPaint = (byte)(p.autoPaint ? 1 : 0); r.AutoActuator = (byte)(p.autoActuator ? 1 : 0);
		r.UnlockedBiomeTorches = (byte)(p.unlockedBiomeTorches ? 1 : 0);
		r.ExtraAccessory = (byte)(p.extraAccessory ? 1 : 0);
		Vector2 arm = p.GetArmPosition();
		r.ArmX = arm.X; r.ArmY = arm.Y;
		p.sleeping.GetSleepingOffsetInfo(p, out Vector2 sleep);
		r.SleepOffsetX = sleep.X; r.SleepOffsetY = sleep.Y;
		p.sitting.GetSittingOffsetInfo(p, out Vector2 sit, out float seat);
		r.SitOffsetX = sit.X; r.SitOffsetY = sit.Y; r.SitSeat = seat;
		r.ShirtColor[0] = p.shirtColor.R; r.ShirtColor[1] = p.shirtColor.G; r.ShirtColor[2] = p.shirtColor.B; r.ShirtColor[3] = p.shirtColor.A;
		r.UnderShirtColor[0] = p.underShirtColor.R; r.UnderShirtColor[1] = p.underShirtColor.G; r.UnderShirtColor[2] = p.underShirtColor.B; r.UnderShirtColor[3] = p.underShirtColor.A;
		r.OwnedCounts[0] = (short)p.ownedProjectileCounts[722];
		r.OwnedCounts[1] = (short)p.ownedProjectileCounts[970];
		uint f = 0;
		if (p.sleeping.isSleeping) f |= 1u << 0;
		if (p.sitting.isSitting) f |= 1u << 1;
		if (held.ranged) f |= 1u << 2;
		if (held.fishingPole != 0) f |= 1u << 3;
		if (held.type > 0 && Terraria.ID.ItemID.Sets.Yoyo[held.type]) f |= 1u << 4;
		if (held.type > 0 && Terraria.ID.ItemID.Sets.IsAKite[held.type]) f |= 1u << 5;
		if (p.shroomiteStealth) f |= 1u << 6;
		if (p.setVortex) f |= 1u << 7;
		if (p.wet) f |= 1u << 8;
		if (p.slowMagicUse) f |= 1u << 9;
		if (p.isDisplayDollOrInanimate) f |= 1u << 10;
		if (p.petting.isPetting) f |= 1u << 11;
		r.Flags = f;
		// Version 30 (7e7-s1): the overlay inputs of the player draw layers (Player fields, read directly; no clock).
		r.Electrified = (byte)(p.electrified ? 1 : 0);
		r.IceBarrier = (byte)(p.iceBarrier ? 1 : 0);
		r.IceBarrierFrame = p.iceBarrierFrame;
		r.OwnedLargeGems = (byte)p.ownedLargeGems;
		r.SetForbidden = (byte)(p.setForbidden ? 1 : 0);
		r.SetForbiddenCooldownLocked = (byte)(p.setForbiddenCooldownLocked ? 1 : 0);
		r.EyebrellaCloud = (byte)(p.eyebrellaCloud ? 1 : 0);
		r.BeetleOffense = (byte)(p.beetleOffense ? 1 : 0);
		r.BeetleDefense = (byte)(p.beetleDefense ? 1 : 0);
		r.BeetleOrbs = p.beetleOrbs;
		r.BeetleFrame = p.beetleFrame;
		for (int k = 0; k < 3; k++)
		{
			r.BeetlePos[2 * k] = p.beetlePos[k].X; r.BeetlePos[2 * k + 1] = p.beetlePos[k].Y;
			r.BeetleVel[2 * k] = p.beetleVel[k].X; r.BeetleVel[2 * k + 1] = p.beetleVel[k].Y;
		}
		r.HeldProjDrawLayer = p.heldProj != -1 ? Main.projectile[p.heldProj].drawLayer : -1;
		r.LeinforsHair = (byte)(p.leinforsHair ? 1 : 0);
		// Version 34 (plan 69, 7g3 g).
		r.CLight = p.cLight; r.CMinion = p.cMinion; r.CGrapple = p.cGrapple; r.CMount = p.cMount; r.CMinecart = p.cMinecart;
		r.StatMana = p.statMana; r.StatManaMax2 = p.statManaMax2; r.VelX = p.velocity.X; r.VelY = p.velocity.Y;
		WriteRgba(r.HairDyeColor, p.hairDyeColor);
		r.ZoneShimmer = (byte)(p.ZoneShimmer ? 1 : 0); r.WaterStyle = Main.waterStyle;
		WriteRgba(r.HairColorRaw, p.hairColor);
		// Version 13 (plan 69, 7e2).
		r.SkinVariant = p.skinVariant; r.Hair = p.hair; r.HairDye = p.hairDye; r.SkinDyePacked = p.skinDyePacked;
		r.Legs = p.legs; r.Handon = p.handon; r.Handoff = p.handoff; r.Face = p.face; r.FaceHead = p.faceHead;
		r.Front = p.front; r.Coat = p.coat;
		Item vis = p.lastVisualizedSelectedItem;
		r.VisualType = vis.type; r.VisualUseStyle = vis.useStyle; r.VisualHoldStyle = vis.holdStyle; r.VisualFishingPole = vis.fishingPole;
		r.HoldType = held.type; r.HoldFishingPole = held.fishingPole;
		r.HeldProj = p.heldProj;
		r.SittingIndex = p.sitting.sittingIndex; r.SleepingIndex = p.sleeping.sleepingIndex;
		r.MountHeightOffset = p.HeightOffsetVisual; r.MountXOffset = p.MountXOffset;
		r.SeatOffsetX = p.sitting.offsetForSeat.X; r.SeatOffsetY = p.sitting.offsetForSeat.Y;
		r.BedOffsetX = p.sleeping.visualOffsetOfBedBase.X; r.BedOffsetY = p.sleeping.visualOffsetOfBedBase.Y;
		r.PosX = p.position.X; r.PosY = p.position.Y; r.CenterX = p.Center.X; r.CenterY = p.Center.Y;
		r.ItemLocX = p.itemLocation.X; r.ItemLocY = p.itemLocation.Y;
		r.Width = p.width; r.Height = p.height;
		r.BodyFrameX = (short)p.bodyFrame.X;
		r.FrontArmEnabled = (byte)(p.compositeFrontArm.enabled ? 1 : 0); r.FrontArmStretch = (int)p.compositeFrontArm.stretch; r.FrontArmRotation = p.compositeFrontArm.rotation;
		r.BackArmEnabled = (byte)(p.compositeBackArm.enabled ? 1 : 0); r.BackArmStretch = (int)p.compositeBackArm.stretch; r.BackArmRotation = p.compositeBackArm.rotation;
		int[] copied = { p.cHead, p.cBody, p.cLegs, p.cHandOn, p.cHandOff, p.cBack, p.cFront, p.cShoe, p.cWaist, p.cShield, p.cNeck, p.cFace, p.cBalloon, p.cWings, p.cCarpet, p.cBackpack, p.cTail, p.cBeard, p.cCoat, p.cFaceHead, p.cFaceFlower, p.cFaceMask, p.cBalloonFront, p.cLeinShampoo, p.cFlameWaker, p.cPortableStool, p.cFloatingTube, p.cUnicornHorn, p.cAngelHalo };
		for (int k = 0; k < copied.Length; k++) r.Copied[k] = copied[k];
		for (int k = 0; k < 20; k++) r.Armor[k] = p.armor[k].type;
		for (int k = 0; k < 10; k++) r.Dye[k] = p.dye[k].type;
		for (int k = 0; k < 5; k++) { r.MiscEquips[k] = p.miscEquips[k].type; r.MiscDyes[k] = p.miscDyes[k].type; }
		WriteRgba(r.HairColor, GetHairColorUnlit(p));
		WriteRgba(r.EyeColor, p.eyeColor); WriteRgba(r.SkinColor, p.skinColor);
		WriteRgba(r.PantsColor, p.pantsColor); WriteRgba(r.ShoeColor, p.shoeColor);
		r.ImmuneAlpha = p.immuneAlpha; r.ShimmerTransparency = p.shimmerTransparency;
		uint df = 0;
		if (p.wearsRobe) df |= 1u << 0;
		if (p.Male) df |= 1u << 1;
		if (Terraria.GameContent.Golf.GolfHelper.IsPlayerHoldingClub(p)) df |= 1u << 2;
		if (p.immune) df |= 1u << 3;
		if (p.isFullbright) df |= 1u << 4;
		if (p.isHatRackDoll) df |= 1u << 5;
		if (p.ShouldNotDraw) df |= 1u << 6;
		r.DrawFlags = df;
		// Version 14: the body draw inputs (the positions before BoringSetup's y rule, as the server holds them).
		r.LegFrame[0] = (short)p.legFrame.X; r.LegFrame[1] = (short)p.legFrame.Y; r.LegFrame[2] = (short)p.legFrame.Width; r.LegFrame[3] = (short)p.legFrame.Height;
		r.BodyPositionX = p.bodyPosition.X; r.BodyPositionY = p.bodyPosition.Y;
		r.LegPositionX = p.legPosition.X; r.LegPositionY = p.legPosition.Y;
		r.BodyRotation = p.bodyRotation; r.LegRotation = p.legRotation;
		r.Invis = (byte)(p.invis ? 1 : 0); r.HasFloatingTube = (byte)(p.hasFloatingTube ? 1 : 0); r.Dead = (byte)(p.dead ? 1 : 0);
		r.DrawingFootball = (byte)(p.drawingFootball ? 1 : 0); r.Shoe = p.shoe; r.BalloonFront = p.balloonFront;
		// Version 15: the head draw inputs (headPosition and headRotation as vanilla holds them; the eye frame and darkness).
		r.HeadPositionX = p.headPosition.X; r.HeadPositionY = p.headPosition.Y; r.HeadRotation = p.headRotation;
		r.EyeFrame = p.eyeHelper.EyeFrameToShow; r.YoraizDarkness = (byte)(p.yoraiz0rDarkness ? 1 : 0);
		// Version 16: GetEffectiveArmor(0) and (10) (the hat stacks), babyBird, rabbitOrderFrame, mount.Frame, the display doll.
		Item e0 = p.GetEffectiveArmor(0); Item e10 = p.GetEffectiveArmor(10);
		r.EffHeadType0 = e0 != null ? e0.type : 0; r.EffHeadStack0 = e0 != null ? e0.stack : 0;
		r.EffHeadType10 = e10 != null ? e10.type : 0; r.EffHeadStack10 = e10 != null ? e10.stack : 0;
		r.BabyBird = (byte)(p.babyBird ? 1 : 0); r.RabbitOrderFrame = p.rabbitOrderFrame.DisplayFrame;
		r.MountFrame = p.mount.Active ? p.mount.Frame : 0; r.DisplayDoll = (byte)(p.isDisplayDollOrInanimate ? 1 : 0);
		// Version 17: the TV screen's inputs and the flames' positions (DrawPlayer_21_Head, Player.itemFlamePos).
		r.StatLife = p.statLife; r.StatLifeMax = p.statLifeMax2; r.TownNpcs = p.townNPCs;
		r.Wet = (byte)(p.wet ? 1 : 0); r.ZoneCorrupt = (byte)(p.ZoneCorrupt ? 1 : 0); r.ZoneCrimson = (byte)(p.ZoneCrimson ? 1 : 0); r.ZoneGraveyard = (byte)(p.ZoneGraveyard ? 1 : 0);
		r.AnyDanger = (byte)(Terraria.NPC.AnyDanger() ? 1 : 0);
		r.LanternUp = (byte)(Terraria.GameContent.Events.LanternNight.LanternsUp ? 1 : 0); r.PartyUp = (byte)(Terraria.GameContent.Events.BirthdayParty.PartyIsUp ? 1 : 0);
		for (int fi = 0; fi < 7; fi++) { r.ItemFlamePos[2 * fi] = p.itemFlamePos[fi].X; r.ItemFlamePos[2 * fi + 1] = p.itemFlamePos[fi].Y; }
		// Version 18: the face accessory slots, the neck slot, the horn and halo flags.
		r.FaceMask = p.faceMask; r.FaceFlower = p.faceFlower; r.Neck = p.neck;
		r.HasUnicornHorn = (byte)(p.hasUnicornHorn ? 1 : 0); r.HasAngelHalo = (byte)(p.hasAngelHalo ? 1 : 0);
		// Version 19: the advanced shadows (GetAdvancedShadow(k) for k < count, at most 31) and the head dyes.
		r.AdvShadowCount = p.availableAdvancedShadowsCount;
		for (int k = 0; k < 31 && k < p.availableAdvancedShadowsCount; k++) { var sh = p.GetAdvancedShadow(k); r.AdvShadowPos[2 * k] = sh.Position.X; r.AdvShadowPos[2 * k + 1] = sh.Position.Y; }
		r.CHead = p.cHead; r.CFace = p.cFace; r.CFaceHead = p.cFaceHead; r.CFaceMask = p.cFaceMask; r.CFaceFlower = p.cFaceFlower;
		r.CNeck = p.cNeck; r.CUnicornHorn = p.cUnicornHorn; r.CAngelHalo = p.cAngelHalo;
		r.Wings = p.wings; r.WingFrame = p.wingFrame; r.Balloon = p.balloon; r.Backpack = p.backpack; r.Tail = p.tail;
		r.Grappling0 = p.grappling[0]; r.WingsAlwaysAnimated = (byte)(p.ShouldDrawWingsThatAreAlwaysAnimated() ? 1 : 0);
		r.Owned902 = p.ownedProjectileCounts[902]; r.MountActive = (byte)(p.mount.Active ? 1 : 0); r.TurtleArmor = (byte)(p.turtleArmor ? 1 : 0); r.Back = p.back; r.Shield = p.shield; r.ShieldRaised = (byte)(p.shieldRaised ? 1 : 0); r.ShieldParryTimeLeft = p.shieldParryTimeLeft; r.SolarShields = p.solarShields; r.SolarShieldPos0X = p.solarShieldPos[0].X; r.SolarShieldPos0Y = p.solarShieldPos[0].Y; r.MountCart = (byte)(p.mount.Cart ? 1 : 0); r.Waist = p.waist; r.Frozen = (byte)(p.frozen ? 1 : 0); r.Pulley = (byte)(p.pulley ? 1 : 0); r.ItemRotation = p.itemRotation; var hi = vis; /* version 26: the visual item (PlayerDrawSet.heldItem), not inventory[selectedItem] */ r.HeldNoUseGraphic = (byte)(vis.noUseGraphic ? 1 : 0); r.HeldNoWet = (byte)(vis.noWet ? 1 : 0); r.HeldClaw = (byte)(vis.type == 1827 ? 1 : 0); /* Item.claw: only 1827 (Main.cs 6940) */ r.HeldScale = p.GetAdjustedItemScale(vis); r.HeldAlpha = vis.alpha; // The unlit itemColor (Color.White): the headless server has no light map, so the client applies the light step (as for the hair colour).
		r.ItemColorR = 255; r.ItemColorG = 255; r.ItemColorB = 255; r.ItemColorA = 255;
		// Version 26 (plan 69, 7e6-a): DrawPlayer_27_HeldItem's inputs. HeldDrawType is `num` after the biome torch and campfire swap
		// (PlayerDrawLayers.cs 3162-3174); the bits are the layer's player conditions and the visual item's flame and ranged flags.
		{
			int hdt = vis.type;
			if (p.UsingBiomeTorches)
			{
				if (hdt == 8) hdt = p.BiomeTorchHoldStyle(hdt);
				else if (hdt == 966) hdt = p.BiomeCampfireHoldStyle(hdt);
			}
			r.HeldDrawType = hdt;
			r.HeldGlowMask = vis.glowMask;
			r.HeldColorR = vis.color.R; r.HeldColorG = vis.color.G; r.HeldColorB = vis.color.B; r.HeldColorA = vis.color.A;
			r.HeldShoot = vis.shoot;
			uint hb = 0;
			if (p.JustDroppedAnItem || !p.IsAllowedToHoldItems) hb |= 1u << 0;
			if (p.CanVisuallyHoldItem(vis)) hb |= 1u << 1;
			if (p.happyFunTorchTime && p.inventory[p.selectedItem].createTile == 4 && p.itemAnimation == 0) hb |= 1u << 2;
			if (vis.flame) hb |= 1u << 3;
			if (vis.ranged) hb |= 1u << 4;
			if (p.shroomiteStealth) hb |= 1u << 5;
			if (p.setVortex) hb |= 1u << 6;
			r.HeldBits = hb;
			r.HeldEssScale = Main.essScale; r.HeldDiscoR = Main.DiscoR; r.HeldDiscoG = Main.DiscoG; r.HeldDiscoB = Main.DiscoB; r.HeldGFade = Main.gFade;
			r.CarpetFrame = p.carpetFrame; r.StoolDye = p.cPortableStool; r.StoolInUse = (byte)(p.portableStoolInfo.IsInUse ? 1 : 0);
			r.PulleyDir = p.pulleyDir; r.PulleyFrame = p.pulleyFrame; r.Webbed = (byte)(p.webbed ? 1 : 0); r.Shimmering = (byte)(p.shimmering ? 1 : 0);
			// Version 28 (7e6-c2): the mount internals (private fields of Mount read by reflection; the drill and extra-frame data are
			// the private nested classes of _mountSpecificData).
			MountInternals(p, ref r);
		}
		// Version 44 (decision 27): the hotbar, potion and loadout scalars, the owned counts of 1098 and 1123, the hide toggles; the owner's
		// hotbar counts and AnyoneToSpectate (zero for the other players).
		r.SelectedHotbar = p.selectedItemState.Hotbar;
		r.SelectedOverridden = (byte)(p.selectedItemState.HasActiveOverride ? 1 : 0);
		r.PotionDelay = p.potionDelay; r.PotionDelayTime = p.potionDelayTime; r.ManaPotionDelay = p.manaPotionDelay;
		r.CurrentLoadoutIndex = p.CurrentLoadoutIndex;
		r.OwnedCounts[2] = (short)p.ownedProjectileCounts[1098]; r.OwnedCounts[3] = (short)p.ownedProjectileCounts[1123];
		for (int k = 0; k < 10; k++) r.HideVisibleAccessory[k] = (byte)(p.hideVisibleAccessory[k] ? 1 : 0);
		// Version 45 (decision 29): Player.channel, the hover gate's input.
		r.Channel = (byte)(p.channel ? 1 : 0);
		// Version 46 (decision 31): Player.hideMisc, bits 0-4 (BitsByte has no public value; read by index).
		for (int k = 0; k < 5; k++) if (p.hideMisc[k]) r.HideMisc |= (byte)(1 << k);
		// Version 47 (decision 32): the super cart flags.
		r.SuperCart = (byte)((p.unlockedSuperCart ? 1 : 0) | (p.enabledSuperCart ? 2 : 0));
		bool owner = ItemOwnerSlot() == i;
		r.AnyToSpectate = (byte)(owner && p.AnyoneToSpectate() ? 1 : 0);
		for (int k = 0; k < 10; k++) r.HotbarCount[k] = owner ? HotbarCountOf(p, p.inventory, k) : 0;
		return r;
	}

	// Version 13: the hair colour without the light, as GetHairColor(false) returns it: GameShaders.Hair.GetColor(hairDye, p, White).
	// GetHairColor itself reads Lighting.GetColor before it checks the flag, which the headless server has no light map for.
	private static Color GetHairColorUnlit(Player p) => Terraria.Graphics.Shaders.GameShaders.Hair.GetColor(p.hairDye, p, Color.White);

	private static void WriteRgba(byte* dst, Color c)
	{
		dst[0] = c.R; dst[1] = c.G; dst[2] = c.B; dst[3] = c.A;
	}

	// Snapshot dump (`SIM_SNAPSHOT_DUMP=<path>`, plan 69 7a): the latest tick's snapshot, in the layout of
	// terraria_rs::sim::snapshot::decode_dump (magic, version, row count, the packed world part, the packed rows).
	// Rewritten every tick; the file is complete after the run's last tick.
	internal static readonly string DumpPath = Environment.GetEnvironmentVariable("SIM_SNAPSHOT_DUMP");

	// The dump: the header, the world part, the rows, then (plan 69, 7c part 4) the trail side table: a u32 row count, a
	// u32 point count, the packed trail rows and the packed trail points. Terraria_rs::sim::snapshot::decode_dump reads
	// a dump with or without the table.
	// Version 10: then the player side table (a u32 count and the packed NativePlayerSnap rows).
	private static void CopyInto(byte[] dst, int at, byte* src, int n)
	{
		if (at < 0 || n < 0 || at + n > dst.Length) throw new ArgumentOutOfRangeException(nameof(at));
		fixed (byte* d = dst) trs_mem_copy(d + at, src, (UIntPtr)n);
	}

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern void trs_mem_copy(byte* dst, byte* src, UIntPtr n);

	private static void WriteDump(NativeWorldSnap world, int n, int nt, int np, int npl)
	{
		HostTransport.BuildBegin(); // Plan 72, 10a.0 live test: the dump build time is measured from here to the send.
		int ws = sizeof(NativeWorldSnap), rs = sizeof(NativeEntitySnap), trs = sizeof(NativeTrailRow), tps = sizeof(NativeTrailPoint), pls = sizeof(NativePlayerSnap);
		int trailAt = 16 + ws + n * rs;
		int nl = LightRecorder.TickLights.Count, ls = sizeof(LightRecorder.Row);
		int irs = sizeof(NativeItemRow);
		// Version 49: the container section as the published snapshot holds it (read back).
		ReadContainer(_containerDump, out NativeContainerHeader chd, out NativeContainerScalars csc, out byte chas, out NativeShopCustom ccu, out byte chc);
		int nc = (int)chd.Rows;
		int cs = sizeof(NativeContainerScalars);
		int chs = sizeof(NativeContainerHeader);
		int containerBytes = chs + nc * irs + (chas != 0 ? cs : 0) + (chc != 0 ? sizeof(NativeShopCustom) : 0);
		// Version 54 (decision 74): the crafting stations as the published snapshot holds them (read back): owner, flags, tile bits.
		trs_sim_snapshot_read_stations(out byte stOwner, out byte stFlags, out ulong stTiles);
		// Version 50 (decision 52): the pulse section as the published snapshot holds it (read back): a flag, and the pulse bytes when active.
		byte[] pulseDump = new byte[PulseSlots];
		ReadPulse(pulseDump, out byte pulseOn);
		int pulseBytes = 1 + (pulseOn != 0 ? PulseSlots : 0);
		// Version 51 (decision 56): the client-effect section as the published snapshot holds it (read back): a u16 row count, a u16 dropped count, the rows.
		NativeEffect[] fxDump = new NativeEffect[ClientFxMax];
		ReadClientFx(fxDump, out int nfx, out ushort dfx);
		int fxBytes = ClientFxHeader + nfx * sizeof(NativeEffect);
		// Version 57: the UI section as the published snapshot holds it (read back): its fixed part and its record, so its length is read.
		byte[] uiRead = ReadUiBytes() ?? new byte[0];
		byte[] bytes = new byte[trailAt + 8 + nt * trs + np * tps + 4 + npl * pls + 4 + nl * ls + 5 + ItemTableRows * irs + containerBytes + StationsSize + uiRead.Length + pulseBytes + fxBytes];
		byte[] magic = { (byte)'T', (byte)'R', (byte)'S', (byte)'S', (byte)'N', (byte)'A', (byte)'P', (byte)'1' };
		for (int i = 0; i < 8; i++) bytes[i] = magic[i];
		WriteU32(bytes, 8, SnapVersion);
		WriteU32(bytes, 12, (uint)n);
		byte* pw = (byte*)&world;
		CopyInto(bytes, 16, pw, ws);
		for (int k = 0; k < n; k++)
		{
			NativeEntitySnap row = _rows[k];
			byte* pr = (byte*)&row;
			int at = 16 + ws + k * rs;
			CopyInto(bytes, at, pr, rs);
		}
		WriteU32(bytes, trailAt, (uint)nt);
		WriteU32(bytes, trailAt + 4, (uint)np);
		int tat = trailAt + 8;
		for (int k = 0; k < nt; k++)
		{
			NativeTrailRow trow = _trailRows[k];
			byte* pt = (byte*)&trow;
			CopyInto(bytes, tat, pt, trs);
			tat += trs;
		}
		for (int k = 0; k < np; k++)
		{
			NativeTrailPoint tp = _trailPoints[k];
			byte* pp = (byte*)&tp;
			CopyInto(bytes, tat, pp, tps);
			tat += tps;
		}
		WriteU32(bytes, tat, (uint)npl);
		tat += 4;
		for (int k = 0; k < npl; k++)
		{
			NativePlayerSnap prow = _playerRows[k];
			byte* pq = (byte*)&prow;
			CopyInto(bytes, tat, pq, pls);
			tat += pls;
		}
		// Version 36: the light list (a u32 count and the packed rows).
		WriteU32(bytes, tat, (uint)nl);
		tat += 4;
		for (int k = 0; k < nl; k++)
		{
			LightRecorder.Row lrow = LightRecorder.TickLights[k];
			byte* pl = (byte*)&lrow;
			CopyInto(bytes, tat, pl, ls);
			tat += ls;
		}
		// Version 44 (decision 27): the item table (a u32 row count, the u8 owner, the packed rows).
		WriteU32(bytes, tat, (uint)ItemTableRows);
		tat += 4;
		bytes[tat] = _itemOwner;
		tat += 1;
		for (int k = 0; k < ItemTableRows; k++)
		{
			NativeItemRow irow = _itemRows[k];
			byte* pi = (byte*)&irow;
			CopyInto(bytes, tat, pi, irs);
			tat += irs;
		}
		// Version 49 (decision 40), header version 52 (decision 65): the container section (the 11-byte header, the rows, the scalars when present).
		byte* phd = (byte*)&chd;
		CopyInto(bytes, tat, phd, chs);
		tat += chs;
		for (int k = 0; k < nc; k++)
		{
			NativeItemRow crow = _containerDump[k];
			byte* pc = (byte*)&crow;
			CopyInto(bytes, tat, pc, irs);
			tat += irs;
		}
		if (chas != 0)
		{
			byte* pk = (byte*)&csc;
			CopyInto(bytes, tat, pk, cs);
			tat += cs;
		}
		if (chc != 0)
		{
			byte* pcu = (byte*)&ccu;
			CopyInto(bytes, tat, pcu, sizeof(NativeShopCustom));
			tat += sizeof(NativeShopCustom);
		}
		// Version 54: the crafting stations (owner, flags, then the u64 tile bits little-endian).
		bytes[tat] = stOwner;
		bytes[tat + 1] = stFlags;
		for (int i = 0; i < 8; i++) bytes[tat + 2 + i] = (byte)(stTiles >> (8 * i));
		tat += StationsSize;
		Array.Copy(uiRead, 0, bytes, tat, uiRead.Length);
		tat += uiRead.Length;
		bytes[tat] = pulseOn;
		tat += 1;
		if (pulseOn != 0)
		{
			Array.Copy(pulseDump, 0, bytes, tat, PulseSlots);
			tat += PulseSlots;
		}
		// Version 51 (decision 56): the client-effect section after the pulse.
		bytes[tat] = (byte)nfx; bytes[tat + 1] = (byte)(nfx >> 8);
		bytes[tat + 2] = (byte)dfx; bytes[tat + 3] = (byte)(dfx >> 8);
		tat += ClientFxHeader;
		for (int k = 0; k < nfx; k++)
		{
			NativeEffect frow = fxDump[k];
			byte* pf = (byte*)&frow;
			CopyInto(bytes, tat, pf, sizeof(NativeEffect));
			tat += sizeof(NativeEffect);
		}
		HostTransport.SendDump(bytes, _tick); // Plan 72, 10a.0: the same bytes go down the transport when TRS_HOST_PORT is set (10a.1: with the sim tick header).
		if (!string.IsNullOrEmpty(DumpPath)) System.IO.File.WriteAllBytes(DumpPath, bytes);
	}

	private static void WriteU32(byte[] b, int at, uint v)
	{
		b[at] = (byte)v; b[at + 1] = (byte)(v >> 8); b[at + 2] = (byte)(v >> 16); b[at + 3] = (byte)(v >> 24);
	}

	private static void Add(ref int n, NativeEntitySnap row)
	{
		if (n == _rows.Length) Array.Resize(ref _rows, _rows.Length * 2);
		_rows[n++] = row;
	}

	private static NativeEntitySnap Base(byte kind, Entity e, int type)
	{
		return new NativeEntitySnap
		{
			Kind = kind, Index = e.whoAmI, Type = type,
			PrevX = e.oldPosition.X, PrevY = e.oldPosition.Y, X = e.position.X, Y = e.position.Y,
			VelocityX = e.velocity.X, VelocityY = e.velocity.Y, Width = e.width, Height = e.height,
			Direction = (sbyte)e.direction,
		};
	}

	// Snapshot version 7 (plan 69, 7c part 4): the bits of EntitySnap.Status (SNAP_STATUS_* in terraria_rs sim/snapshot.rs).
	private static uint PlayerStatus(Player p)
	{
		uint b = 0;
		if (p.ZoneSnow) b |= 1u << 0;
		if (p.ZoneHallow) b |= 1u << 1;
		if (p.ZoneCorrupt) b |= 1u << 2;
		if (p.ZoneCrimson) b |= 1u << 3;
		if (p.ZoneJungle) b |= 1u << 4;
		if (p.ZoneDesert) b |= 1u << 5;
		if (p.onFire) b |= 1u << 6;
		if (p.onFire2) b |= 1u << 7;
		if (p.poisoned) b |= 1u << 8;
		if (p.dead) b |= 1u << 10;
		return b;
	}

	private static uint NpcStatus(NPC n)
	{
		uint b = 0;
		if (n.onFire) b |= 1u << 6;
		if (n.onFire2) b |= 1u << 7;
		if (n.poisoned) b |= 1u << 8;
		if (n.boss) b |= 1u << 9;
		if (n.noGravity) b |= 1u << 13; // plan 69 (7g5): 657's FindFrame reads it (SNAP_STATUS_NO_GRAVITY)
		if (n.wet) b |= 1u << 11; // plan 69 (7c part 5): the swimmers' FindFrame and draw offsets read it
		int w = n.whoAmI;
		if (w >= 0 && w < _framePreRan.Length && _framePreRan[w]) b |= 1u << 12; // version 9: FindFrame ran this tick (LocalAiPre is set)
		return b;
	}

	// Snapshot version 7 (plan 69, 7c part 4): the bits of WorldSnap.EventFlags (SNAP_EVENT_* in terraria_rs sim/snapshot.rs).
	internal static ulong EventFlags()
	{
		ulong b = 0;
		void Set(int bit, bool on) { if (on) b |= 1UL << bit; }
		Set(0, Main.expertMode);
		Set(1, Main.bloodMoon);
		Set(2, Main.eclipse);
		Set(3, Main.hardMode);
		Set(4, Main.pumpkinMoon);
		Set(5, Main.snowMoon);
		Set(6, WorldGen.crimson);
		Set(7, WorldGen.spawnMeteor);
		Set(8, BirthdayParty.PartyIsUp);
		Set(9, DD2Event.Ongoing);
		Set(10, DD2Event.DownedInvasionAnyDifficulty);
		Set(11, NPC.downedBoss1);
		Set(12, NPC.downedBoss2);
		Set(13, NPC.downedBoss3);
		Set(14, NPC.downedQueenBee);
		Set(15, NPC.downedMechBossAny);
		Set(16, NPC.downedMechBoss1);
		Set(17, NPC.downedMechBoss2);
		Set(18, NPC.downedMechBoss3);
		Set(19, NPC.downedPlantBoss);
		Set(20, NPC.downedGolemBoss);
		Set(21, NPC.downedAncientCultist);
		Set(22, NPC.downedMoonlord);
		Set(23, NPC.downedGoblins);
		Set(24, NPC.downedFrost);
		Set(25, NPC.downedPirates);
		Set(26, NPC.downedMartians);
		Set(27, NPC.downedHalloweenKing);
		Set(28, NPC.downedHalloweenTree);
		Set(29, NPC.downedChristmasIceQueen);
		Set(30, NPC.downedChristmasSantank);
		Set(31, NPC.downedChristmasTree);
		Set(32, NPC.downedEmpressOfLight);
		Set(33, NPC.downedQueenSlime);
		Set(34, NPC.downedDeerclops);
		// Version 9 (plan 69, 7c part 5, snapshot data): Main.getGoodWorld (Golem's draws) and NPC.IsMechQueenUp (Skeletron Prime's
		// FindFrame and draws).
		Set(35, Main.getGoodWorld);
		Set(36, NPC.IsMechQueenUp);
		// Version 43 (plan 70 8c2c, decision 26): the master-mode difficulty (the settings button's extra accessory slot).
		Set(37, Main.masterMode);
		return b;
	}

	internal static NativeEntitySnap PlayerRow(int i)
	{
		Player p = Main.player[i];
		var r = Base(SnapPlayer, p, 0);
		r.SpriteDirection = (sbyte)p.direction;
		r.Rotation = p.fullRotation;
		r.Frame = p.bodyFrame.Y;
		r.Scale = 1f;
		r.Life = p.statLife;
		r.Status = PlayerStatus(p);
		r.HeldType = p.inventory[p.selectedItem].type;
		r.LifeMax = p.statLifeMax2;
		return r;
	}

	internal static NativeEntitySnap NpcRow(int i)
	{
		NPC n = Main.npc[i];
		var r = Base(SnapNpc, n, n.netID);
		r.SpriteDirection = (sbyte)n.spriteDirection;
		r.Rotation = n.rotation;
		r.Frame = NpcFrameIndex(n);
		for (int k = 0; k < 4; k++) r.Ai[k] = n.ai[k];
		r.Alpha = n.alpha;
		r.Scale = n.scale;
		r.Life = n.life;
		r.FrameX = n.frame.X;
		r.FrameWidth = n.frame.Width;
		r.FrameHeight = n.frame.Height;
		r.FrameCounter = n.frameCounter;
		for (int k = 0; k < 4; k++) r.LocalAi[k] = n.localAI[k];
		r.GfxOffY = n.gfxOffY;
		r.Hide = (byte)(n.hide ? 1 : 0);
		r.Tint[0] = n.color.R; r.Tint[1] = n.color.G; r.Tint[2] = n.color.B; r.Tint[3] = n.color.A;
		r.AiAction = n.aiAction;
		r.AiStyle = n.aiStyle;
		r.Status = NpcStatus(n);
		if (i * 4 + 3 < _emotePre.Length) for (int k = 0; k < 4; k++) r.EmotePre[k] = _emotePre[i * 4 + k];
		if (i * 4 + 3 < _framePre.Length) for (int k = 0; k < 4; k++) r.LocalAiPre[k] = _framePre[i * 4 + k];
		r.LifeMax = n.lifeMax; // version 9: an NPC's lifeMax too (133's and 262's frames, 346's tank read life against it)
		r.TownVariant = n.townNpcVariationIndex;
		r.AltTexture = n.altTexture;
		r.DontTakeDamageFromHostiles = DontTakeDamageFromHostilesOf(n);
		// Version 40 (plan 70 8c1 part 4): the layer 14 inputs. GivenName is the server's name (the type name is the client's).
		r.ShowLife = (byte)(n.ShowLife ? 1 : 0);
		r.NameOver = n.nameOver;
		r.NetOffsetX = n.netOffset.X; r.NetOffsetY = n.netOffset.Y;
		r.RealLife = n.realLife;
		r.ShimmerTransparency = n.shimmerTransparency;
		r.Homeless = (byte)(n.homeless ? 1 : 0);
		r.ShowIndicator = (byte)(n.nextDialogue != null && n.nextDialogue.ShowIndicator ? 1 : 0);
		PackUtf16(n.GivenName, 32, out r.GivenNameLen, r.GivenName);
		// Version 43 (plan 70 8c2c, decision 26): the critter guide's rarity, the third eye's damage, friendly and dontCountMe.
		r.Rarity = n.rarity;
		r.NpcDamage = n.damage;
		r.NpcFlags = (byte)((n.friendly ? SnapNpcFlagFriendly : 0) | (n.dontCountMe ? SnapNpcFlagDontCountMe : 0));
		return r;
	}

	// Version 40 (plan 70 8c1 part 4): a name as UTF-16 code units, zero-padded to the capacity. A name longer than the
	// capacity is an error here (Player.nameLen is 20 for a player; the given name is checked the same way).
	private static unsafe void PackUtf16(string s, int capacity, out byte len, ushort* dst)
	{
		if (s == null) s = "";
		if (s.Length > capacity) throw new InvalidOperationException("name '" + s + "' is longer than " + capacity + " units (version 40)");
		len = (byte)s.Length;
		for (int k = 0; k < capacity; k++) dst[k] = k < s.Length ? s[k] : (ushort)0;
	}

	// Snapshot version 8 (plan 69, 7c part 4, side fix). The `ai[0]` 16 branch of FindFrame reads the counters before its own
	// increments (NPC.cs 70297-70300), and nothing before that branch writes them, so the values on entry are the ones the
	// branch reads. NpcUpdateBridge records them before each FindFrame (CaptureEmotePre); the rows carry them; cleared per publish.
	private static readonly float[] _emotePre = new float[256 * 4];

	// Snapshot version 9 (plan 69, 7c part 5, snapshot data). Every NPC's localAI[0..3] on entry to its FindFrame: the draw-time
	// FindFrame reads them (121/660's one-shot start frame, 144's idle counter, 221's flag from the AI, 516's random start).
	// NpcUpdateBridge records them before each FindFrame (CaptureFramePre); cleared after the tick's snapshot (and its sweep).
	private static readonly float[] _framePre = new float[256 * 4];
	private static readonly bool[] _framePreRan = new bool[256];

	internal static void CaptureFramePre(NPC n)
	{
		if (!On) return;
		int w = n.whoAmI;
		if (w < 0 || w >= _framePreRan.Length) return;
		for (int k = 0; k < 4; k++) _framePre[w * 4 + k] = n.localAI[k];
		_framePreRan[w] = true;
	}

	internal static void CaptureEmotePre(NPC n)
	{
		if (!On) return;
		int b = n.whoAmI * 4;
		if (b < 0 || b + 3 >= _emotePre.Length || (n.ai[0] != 16f && n.ai[0] != 17f)) return;
		_emotePre[b] = n.localAI[2];
		_emotePre[b + 1] = n.localAI[3];
		int nb = (int)n.ai[2];
		if (nb >= 0 && nb < Main.maxNPCs)
		{
			_emotePre[b + 2] = Main.npc[nb].localAI[2];
			_emotePre[b + 3] = Main.npc[nb].localAI[3];
		}
	}

	// Snapshot version 2: the frame as an index. On a server `num` is 1 (FindFrame, NPC.cs 67551), so `frame.Y` already is
	// the index; a client's `frame.Y` is pixels, divided by the frame height of the texture.
	private static int NpcFrameIndex(NPC n)
	{
		if (Main.dedServ) return n.frame.Y;
		if (!TextureAssets.Npc[n.type].IsLoaded) return 0;
		int num = TextureAssets.Npc[n.type].Height() / Main.npcFrameCount[n.type];
		return num > 0 ? n.frame.Y / num : 0;
	}

	internal static NativeEntitySnap ProjectileRow(int i)
	{
		Projectile j = Main.projectile[i];
		var r = Base(SnapProjectile, j, j.type);
		r.SpriteDirection = (sbyte)j.spriteDirection;
		r.Rotation = j.rotation;
		r.Frame = j.frame;
		for (int k = 0; k < 3; k++) r.Ai[k] = j.ai[k];
		r.Alpha = j.alpha;
		r.Scale = j.scale;
		r.Life = j.timeLeft;
		r.FrameCounter = j.frameCounter;
		for (int k = 0; k < 3; k++) r.LocalAi[k] = j.localAI[k];
		r.GfxOffY = j.gfxOffY;
		r.Hide = (byte)(j.hide ? 1 : 0);
		// Version 10 (plan 69, 7d2): the instance's aiStyle, the flags, owner, glowMask, IndexForVisuals, extraUpdates, damage.
		r.AiStyle = j.aiStyle;
		uint b = 0;
		if (j.bobber) b |= 1u << 16;
		if (j.ownerHitCheck) b |= 1u << 17;
		if (j.usesOwnerLight) b |= 1u << 18;
		if (j.isAPreviewDummy) b |= 1u << 19;
		if (j.isAPreviewDisplayDoll) b |= 1u << 20;
		r.Status = b;
		r.Owner = (short)j.owner;
		r.GlowMask = j.glowMask;
		r.VisualIndex = (short)j.IndexForVisuals;
		r.ExtraUpdates = (byte)j.extraUpdates;
		r.Damage = j.damage;
		return r;
	}

	// Version 38 (plan 69 L4 part 2): NPC.dontTakeDamageFromHostiles (sticky, NPC.cs 6291), for the squash of 548.
	// Version 43: the NPC flag bits of SNAP_NPC_FLAG_FRIENDLY (bit 0) and SNAP_NPC_FLAG_DONT_COUNT_ME (bit 1).
	internal const byte SnapNpcFlagFriendly = 1, SnapNpcFlagDontCountMe = 2;

	private static byte DontTakeDamageFromHostilesOf(NPC n)
	{
		return (byte)(n.dontTakeDamageFromHostiles ? 1 : 0);
	}

	internal static NativeEntitySnap ItemRow(int i)
	{
		WorldItem it = Main.item[i];
		var r = Base(SnapItem, it, it.type);
		r.Scale = 1f;
		r.Life = it.stack;
		r.Tint[0] = it.color.R; r.Tint[1] = it.color.G; r.Tint[2] = it.color.B; r.Tint[3] = it.color.A;
		return r;
	}

	internal static string Summary()
	{
		return "[SIM] ticks=" + Ticks + " entities=" + Entities + " inputs=" + Inputs + " syncs=" + Syncs + " effects=" + SimEffects.Played + " unhandled=" + SimEffects.Unhandled + " phases=" + PhasesRun;
	}
}
