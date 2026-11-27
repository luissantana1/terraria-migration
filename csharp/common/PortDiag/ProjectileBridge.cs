using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Audio;
using ReLogic.Utilities;
using Terraria.DataStructures;
using Terraria.Utilities;
using Terraria.ID;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.GameContent.Events;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.UI;
using Terraria.GameContent.Golf;
using Terraria.Audio;
using Terraria.Graphics;
using Terraria.Graphics.Shaders;
using Terraria.Graphics.Effects;
using Terraria.Physics;

namespace Terraria.PortDiag;

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeProjectileRecord
{
	internal byte Present, Active;
	internal int WhoAmI;
	internal float PositionX,PositionY,VelocityX,VelocityY,OldPositionX,OldPositionY,OldVelocityX,OldVelocityY;
	internal int OldDirection,Direction,Width,Height;
	internal byte Wet,ShimmerWet,HoneyWet,WetCount,LavaWet;
	internal int Type,Owner;
	internal uint Key;
	internal int AiStyle,TimeLeft,ExtraUpdates,NumUpdates,Damage,OriginalDamage,Penetrate,MaxPenetrate;
	internal float KnockBack,Scale,Rotation,GfxOffY,StepSpeed;
	internal int Alpha,Frame,FrameCounter,SpriteDirection,SoundDelay,NetSpam,ImmunityIdentity,LocalNPCHitCooldown,IdStaticNPCHitCooldown,NumHits,MinionPos,RestrikeDelay,DrawLayer,BannerId,TagEffectType,BonusTagDamage,ArmorPenetration,BonusCritChance;
	internal float MinionSlots,Light;
	internal short GlowMask;
	internal uint Flags0,Flags1,Flags2;
	internal fixed float Ai[3];
	internal fixed float LocalAi[3];
	internal float LightningX,LightningY;
	internal byte LightningPresent,MinionSpawnInfoPresent,CustomHitboxPresent,DifficultyCurveKind;
	internal float OwnerHitCheckDistance;
	internal ulong MiscTextHash;
	internal int MiscTextLength;
	internal int TrailLength;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeProjectileAux
{
	internal fixed int LocalNpcImmunity[200];
	internal fixed int PlayerImmune[255];
	internal fixed byte NetSyncSkipped[255];
	internal fixed float OldPosX[120];
	internal fixed float OldPosY[120];
	internal fixed float OldRot[120];
	internal fixed int OldSpriteDirection[120];
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateSnapshot
{
	internal uint Version;
	internal int NetMode,MyPlayer,ProjectileUpdateLoopIndex;
	internal uint GameUpdateCount;
	internal int MaxTilesX,MaxTilesY;
	internal float LeftWorld,RightWorld,TopWorld,BottomWorld;
	internal double WorldSurface;
	internal float WindSpeedCurrent,WindPhysicsStrength;
	internal uint Flags;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdatePlayer
{
	internal byte Present,Active,Dead,Ghost,Channel,CreativeGodMode;
	internal float PositionX,PositionY;
	internal int Width,Height;
	internal float MinionDamage;
	internal int NumMinions;
	internal float SlotsMinions;
	internal int MaxMinions;
	internal float GravityDirection;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateVisit
{
	internal int Slot;
	internal byte Present,Active;
	internal int WhoAmI;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdatePlan
{
	internal int Slot;
	internal byte Disposition;
	internal int InitialExtraUpdates,StepCount,FirstNumUpdates,FinalNumUpdates,DelayedSteps;
	internal float FinalAi1;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateLifetimeInput
{
	internal byte Active,IsDd2Turret,Dd2Ongoing;
	internal int TimeLeft,Penetrate,Owner,MyPlayer;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateLifetimeResult
{
	internal int Status;
	internal byte Active;
	internal int TimeLeft,Penetrate;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateLifetimeState
{
	internal uint Version;
	internal byte Phase,Active;
	internal int TimeLeft,Penetrate,Owner,MyPlayer,KillRequests;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateLifetimeCommand
{
	internal byte Kind,Reason,Disposition,Active;
	internal int TimeLeft,Penetrate,KillRequests;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateTrailInput
{
	internal int Mode;
	internal float OwnerDeltaX,OwnerDeltaY;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateTrailCommand
{
	internal byte Kind;
	internal int ProjectileType;
	internal float PositionX,PositionY,Rotation;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateLiquidInput
{
	internal int MaxTilesX,MaxTilesY;
	internal byte DestroyedByWater;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal unsafe struct NativeProjectileUpdateLiquidCommands
{
	internal byte Count;
	internal fixed byte Kinds[8];
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileUpdateCommonInput
{
	internal byte Phase;
	internal int WhoAmI,MyPlayer,MaxNpcs;
	internal float LeftWorld,RightWorld,TopWorld,BottomWorld;
	internal double WorldSurface;
	internal float WindSpeedCurrent,WindPhysicsStrength;
	internal byte WindPhysics;
	internal sbyte WindImmunity;
	internal byte IsGolfBall,CenterTilePresent;
	internal ushort CenterTileWall;
	internal byte OwnerValid,OwnerActive,OwnerDead;
	internal float OwnerCenterX,OwnerCenterY,OwnerMinionDamage;
	internal int OwnerNumMinions;
	internal float OwnerSlotsMinions;
	internal int OwnerMaxMinions;
	internal float WetVelocityX,WetVelocityY;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal unsafe struct NativeProjectileUpdateCommonResult
{
	internal byte CommandCount;
	internal fixed byte CommandKinds[4];
	internal byte Disposition;
	internal int OwnerNumMinions;
	internal float OwnerSlotsMinions;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileMovementSetupInput
{
	internal byte ProjectileIsPet,FallingBlockNoPlatformFall;
	internal sbyte ForcePlateDetection;
	internal byte IsPhaseblade;
	internal float OwnerBottomY;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileMovementSetupResult
{
	internal byte FallThrough,IgnoreDoors,PlateDetectionDisabled,PlateDetectionForced;
	internal float ResizeAnchorX,ResizeAnchorY;
	internal int CollisionWidth,CollisionHeight;
	internal float CollisionPositionX,CollisionPositionY;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileMovementCoreInput
{
	internal NativeProjectileMovementSetupResult Setup;
	internal int MaxTilesX,MaxTilesY;
	internal float WetVelocityX,WetVelocityY;
}

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal struct NativeProjectileMovementCoreResult
{
	internal float WetVelocityX,WetVelocityY,CollisionPositionX,CollisionPositionY;
	internal byte Collided,Segmented,Up,Down,Stair,StairFall,Sloping;
	internal int SegmentCount;
}
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionResponseInput { internal float LastVelocityX,LastVelocityY;internal int MyPlayer,NetMode;internal byte CorrectSlopeCollision;internal int StartPositionDelay;internal float OwnerCenterX,OwnerCenterY; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileCollisionResponseResult { internal byte Supported,CommandCount;internal fixed byte CommandKinds[4]; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionNpc { internal byte Active,Chaseable;internal int Index;internal float PositionX,PositionY;internal int Width,Height;internal float VelocityX,VelocityY; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionPeer { internal byte Active;internal int Index,Owner,Type,TimeLeft;internal float PositionX,PositionY;internal int Width,Height; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAi001Input { internal int MyPlayer,NetMode,MaxTilesX,MaxTilesY;internal double WorldSurface;internal int ProjectileFrames;internal byte StyleFlag3,StyleFlag4,ExpertMode; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiPlayer { internal byte Active,Dead,Hostile,Immune,MoonLeech,CreativeGod,Channel,NoItems,CCed,MountAbilityCharging,MountAbilityActive,CrystalLeaf,SporeSac,TitaniumStorm,PetEater,PetDestroyer,PetCultist,BlueFairy,RedFairy,GreenFairy,LightOrb,ControlUp,ControlDown,ControlUseItem,HeldItemPresent,MagicLantern,StormTiger,AbigailMinion;internal float CenterX,CenterY,PositionX,PositionY,OldPositionX,OldPositionY,GfxOffY,NetOffsetX,NetOffsetY,GravDir,MountedCenterX,MountedCenterY,RotatedMountedCenterX,RotatedMountedCenterY,MeleeSpeed,VelocityX,VelocityY;internal int Width,Height,Index,Team,Direction,SelectedItemMana,MountType,CrystalLeafCooldown;internal float MiscCounterNormalized;internal int SelectedItemPick,HeldItemType,HeldItemShoot;internal float SelectedItemShootSpeed;internal int OwnedProjectileCount;internal float HeadgearOffsetX,HeadgearOffsetY;internal byte DryadWard,AccSentryBackpack,SetHuntressT2,SetHuntressT3;internal int AccSentryBackpackCooldown;internal byte SetSquireT2,SetSquireT3,BallistaPanic;internal int MinionAttackTarget;internal byte SetApprenticeT2,SetMonkT2,SetMonkT3;internal int SlowMagicUseTime;internal float SlowMagicUseRate;internal int HeldItemUseAnimation;internal byte InputLeft,InputRight,InputUp,InputDown;internal int DashDelay;internal byte Raven; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiNpc { internal byte Active,Chaseable,DontTakeDamage,Friendly,CountsAsCritter,Wet;internal int Index,Type;internal float PositionX,PositionY;internal int Width,Height;internal float VelocityX,VelocityY,Rotation;internal int SpriteDirection,Direction;internal byte TownNpc;internal int Life,LifeMax,Damage,OwnerImmunity;internal float Ai0;internal byte DryadBane;internal int DryadWardTime,DryadBaneTime;internal float Ai3;internal int Target;internal byte Boss,ChaseableIgnoreDontTakeDamage;internal float OldPos1X,OldPos1Y,GfxOffY;internal byte BehindTiles; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiPeer { internal byte Active,Reserved0,Reserved1,Reserved2;internal int Index,Type;internal float PositionX,PositionY; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiContextPeer { internal byte Active,Reserved0,Reserved1,Reserved2;internal int Index,Owner,Type,TimeLeft;internal float PositionX,PositionY,VelocityX,VelocityY;internal int Width,Height,Direction,AiStyle;internal float Ai0,LocalAi0,Ai1; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiSimpleInput { internal int MyPlayer,NetMode,ProjectileFrames,MaxTilesX,MaxTilesY;internal byte OwnerValid,OwnerSetSolar,TargetPlayerValid,LocalUnlockedBiomeTorches,ExpertMode;internal int OwnerMiscCounter;internal float OwnerCenterX,OwnerCenterY,OwnerVelocityX,OwnerVelocityY,WindForVisuals,TargetPlayerCenterX,TargetPlayerCenterY,MouseWorldX,MouseWorldY;internal double TimeForVisualEffects;internal byte RemixWorld;internal int WorldSurface; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiSimpleState { internal uint Version;internal ushort Phase,Waiting;internal int Scratch0,Scratch1,Scratch2;internal NativeProjectileAiSimpleInput Input;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiContextInput { internal int MyPlayer,NetMode,ProjectileFrames,DayRate,MaxTilesX,MaxTilesY,MouseTextColor,CrystalLeafDamage;internal float CrystalLeafKnockback,LocalPlayerPositionY,MouseWorldX,MouseWorldY,ReverseMouseWorldY;internal double WorldSurface;internal byte DayTime,RemixWorld,PortalInWorld,PortalSupported,ExpertMode,GoodWorld,MouseRight,MouseRightRelease;internal float DiscoHue;internal int Difficulty;internal float WindSpeedCurrent,WindPhysicsStrength;internal byte WindPhysics;internal byte SelfPhaseblade,HeldShootPhaseblade;internal int PhaseColorR,PhaseColorG,PhaseColorB;internal float ScreenX,ScreenY;internal int ScreenWidth,ScreenHeight;internal byte TenthAnniversary;internal float OwnerArmX,OwnerArmY,CloudAlpha,GlobalTime;internal byte OwnerPulley;internal int OwnerItemAnimation,OwnerSelectedShoot;internal double WorldSurfaceF64;internal byte OwnerBatsOfLight,OwnerEmpressBlade,OwnerSmolstar,OwnerForbiddenMinion,OwnerSetForbidden;internal int OwnerItemAnimationMax;internal byte OwnerFrozen,OwnerCoolWhipBuff,OwnerBabyBird,OwnerUpright;internal float HomeX,HomeY;internal int GroupIndex;internal byte BobberValid;internal int FishingLevel,FishingBait;internal float SpearOffset,ReachX,ReachY,OwnerFullRotation;internal double TimeForVisualEffects;internal byte OwnerStardustDragon;internal uint OwnerPetFlags;internal byte TrailSettled,OwnerStardustGuardian;internal float OwnerRestX,OwnerRestY,YoyoRange,YoyoTopSpeed;internal byte OwnerYoyoString,OwnerMagicString;internal int TileFrame665; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileAiContextState { internal uint Version;internal ushort Phase,Waiting;internal int Scratch0,Scratch1,Scratch2;internal NativeProjectileAiContextInput Input;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionD3Input { internal float LastVelocityX,LastVelocityY,WetVelocityX,WetVelocityY;internal int MyPlayer,NetMode,MaxTilesX,MaxTilesY;internal byte Phaseblade;internal float ClosestPlayerX,ClosestPlayerY,ClosestPlayerVelocityX,ClosestPlayerVelocityY;internal int MaxViewWidth,MaxViewHeight;internal byte TreasureValid;internal int TreasureX,TreasureY; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionD3HostResult { internal int Status,IntValue;internal float FloatValue;internal byte BoolValue; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileCollisionD3State { internal uint Version;internal ushort Phase,WaitingCommand;internal int Cursor,Count,Chosen;internal float RandomAngle;internal fixed int Targets[9];internal NativeProjectileCollisionD3Input Input;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileSchedulerInput { internal NativeProjectileUpdateCommonInput Common;internal NativeProjectileUpdateTrailInput Trail;internal NativeProjectileMovementSetupInput MovementSetup;internal NativeProjectileMovementCoreInput Movement;internal NativeProjectileCollisionResponseInput Response;internal NativeProjectileCollisionD3Input D3;internal NativeProjectileNetworkInput Network;internal byte LavaContact,WetContact,HoneyContact,ShimmerContact,DestroyedByWater,IsDd2Turret,Dd2Ongoing; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileSchedulerHostResult { internal int Status;internal byte HasProjectileDelta;internal int IntValue;internal float FloatValue;internal byte BoolValue;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileSchedulerState { internal uint Version;internal ushort Phase,WaitingCommand;internal byte EffectStarted,Reserved;internal ushort CommandCursor,CommandCount;internal int CompletedSubsteps;internal fixed byte CommandKinds[8];internal NativeProjectileSchedulerInput Input;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux;internal NativeProjectileCollisionD3State D3State;internal NativeProjectileUpdateLifetimeState LifetimeState;internal fixed int NetworkTargets[256];internal int NetworkProjectile;internal float CollisionAi1,CollisionLocalAi1,CollisionLocalAi2;internal int CollisionScanX,CollisionScanY,CollisionScanX0,CollisionScanX1,CollisionScanY0,CollisionScanY1;internal byte CollisionScanKind;internal int CollisionRandomDraw;internal byte CollisionSegmented; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileBatchSchedulerState { internal uint Version;internal int Slot;internal byte WaitingSlot,Complete;internal NativeProjectileSchedulerState Scheduler; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileNetworkInput { internal int MyPlayer,NetMode;internal byte ProcessOwner,FinalizeTick; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileNetworkCommand { internal int Target,Projectile; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileFinalPositionInput { internal int MaxTilesX,MaxTilesY;internal float WetVelocityX,WetVelocityY;internal byte IsGolfBall; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileFinalPositionResult { internal byte Moved,SlopeApplied,Up,Down,Stair,StairFall,Sloping; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionEffectsInput { internal float CollisionX,CollisionY,LastVelocityX,LastVelocityY;internal int MaxTilesX,MaxTilesY,CollisionWidth,CollisionHeight;internal byte Collided,BreaksFromToy,OwnerLocal,CanCut,Combat;internal int RandomDraw3; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileTileCandidate { internal int X,Y;internal byte Kind; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileCollisionEffectsResult { internal byte KillSelf;internal int CandidateCount; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileUpdateRule { internal sbyte TrailingMode,WindImmunity,ForcePlate;internal ushort Flags; }

[StructLayout(LayoutKind.Sequential,Pack=1)]
internal unsafe struct NativeProjectileSpawnInputs
{
	internal float X,Y,SpeedX,SpeedY;
	internal int Type,Damage;
	internal float KnockBack;
	internal int Owner,MyPlayer;
	internal fixed float Ai[3];
	internal byte Wet,HoneyWet,ShimmerWet,SourceMinionInfo;
	internal int SourceTagEffectType,SourceBonusTagDamage,SourceArmorPenetration,SourceBonusCritChance,BannerId;
	internal byte CopyOwnerCooldowns,OwnerSetSquireT2;
	internal int Random0,Random1,FrameRandom;
}

	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeRainbowNpcRecord { internal byte Active;internal int Type,RectX,RectY,RectWidth,RectHeight;internal byte R,G,B,A; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeK23TargetNpcRecord { internal byte Active,Chaseable,Friendly,Immortal;internal int LifeMax;internal float PositionX,PositionY;internal int Width,Height; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeK23TargetProjectileRecord { internal byte Active;internal int Owner,Type,RectX,RectY,RectWidth,RectHeight;internal float CenterX,CenterY; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeK23ShieldRecord { internal byte Valid;internal int NpcIndex,NpcType,Solar,Vortex,Nebula,Stardust,Max; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeK23LocalPlayerRecord { internal byte Valid,Active,Dead;internal int RectX,RectY,RectWidth,RectHeight; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeK23TownNpcRecord { internal byte Active,TownNpc;internal int RectX,RectY,RectWidth,RectHeight; }
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileKillContext { internal int MyPlayer,NetMode;internal byte DontCancelChannel,LocalPlayerActive,LocalPlayerDead,LocalPlayerCreativeGodMode,GetGoodWorld,RocketsSkipDamageForPlayers;internal float LocalPlayerCenterX,LocalPlayerCenterY,OwnerPlayerCenterX,OwnerPlayerCenterY;internal byte OwnerPlayerValid,OwnerSetApprenticeT3,LocalPlayerRectValid;internal int LocalPlayerRectX,LocalPlayerRectY,LocalPlayerRectWidth,LocalPlayerRectHeight,WireToolMode;internal byte ExpertMode,ProjectileIsPet;internal uint GameUpdateCount;internal int Type80TileX,Type80TileY;internal byte Type80TilePresent,Type80TileActive,Type80TileIs127,OwnerMountAbilityActive;internal int ItemIdCount;internal byte RemixWorld;internal IntPtr RainbowNpcs;internal int RainbowNpcCount;internal IntPtr K23TargetNpcs;internal int K23TargetNpcCount;internal IntPtr K23TargetProjectiles;internal int K23TargetProjectileCount;internal NativeK23ShieldRecord K23Shield;internal NativeK23LocalPlayerRecord K23LocalPlayer;internal IntPtr K23TownNpcs;internal int K23TownNpcCount;internal int MaxTilesX,MaxTilesY;internal byte LetProjectilesAimAtTargetDummies;internal float ScreenPositionX,ScreenPositionY,OwnerGravityDirection;internal int MouseX,MouseY,ScreenHeight,ProjectileUpdateLoopIndex,NextProjectileSlot; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileKillResult { internal int Status;internal byte HasProjectileDelta;internal fixed int Ints[4];internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileKillCommand { internal ushort Kind,Reserved;internal fixed int Ints[8];internal fixed float Floats[16]; }
[StructLayout(LayoutKind.Sequential,Pack=1)] internal unsafe struct NativeProjectileKillState
{
	internal uint Version;internal ushort Phase,WaitingCommand,EffectStep;internal byte GenericSteps,TileEffectStep,TileFlags,TileReserved;internal float OriginalPositionX,OriginalPositionY;internal int OriginalTimeLeft;internal fixed int HostInts[4];internal fixed int TileInts[4];internal fixed int K23Targets[7];internal int K23TargetCount,K23SpawnCount,K23LoopIndex;internal float K23VectorX,K23VectorY;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux;
}

internal static unsafe class ProjectileBridge
{
	private const int Slots=1001, ActiveSlots=1000, KeyRows=256, TrailSlots=120;
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_layout(out int recordSize,out int auxSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_layout(out int snapshotSize,out int playerSize,out int playerCount);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_rule_layout(out int ruleSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_set_rules(NativeProjectileUpdateRule* rules,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_set_tile_rules(byte* cracked,byte* toys,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_sapling_rules(byte* rules,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_tree_trunk_rules(byte* rules,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_wall_wind_rules(byte* rules,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_tile_flags(byte* flags,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_iteration_layout(out int visitSize,out int visitCount);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_plan_layout(out int planSize,out int planCount);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_lifetime_layout(out int inputSize,out int resultSize,out int stateSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_trail_layout(out int inputSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_liquid_layout(out int inputSize,out int commandsSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_common_layout(out int inputSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_movement_setup_layout(out int inputSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_movement_core_layout(out int inputSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_layout(out int inputSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_d3_layout(out int inputSize,out int npcSize,out int peerSize,out int stateSize,out int hostSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_scheduler_layout(out int inputSize,out int stateSize,out int resultSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai001_layout(out int inputSize,out int playerSize,out int npcSize,out int peerSize,out int hostSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai001_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileAi001Input* input,NativeProjectileAiPlayer* players,int playerCount,NativeProjectileAiNpc* npcs,int npcCount,NativeProjectileAiPeer* peers,int peerCount,out ulong handle,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai001_resume(ulong handle,NativeProjectileSchedulerHostResult* result,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai001_snapshot(ulong handle,out NativeProjectileRecord record,out NativeProjectileAux aux,out byte complete);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai001_destroy(ulong handle);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_pure_detached(NativeProjectileRecord* record,int projectileFrames,out NativeProjectileRecord output);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_simple_layout(out int inputSize,out int stateSize,out int hostSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_simple_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileAiSimpleInput* input,out NativeProjectileAiSimpleState state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_simple_resume(NativeProjectileAiSimpleState* state,NativeProjectileSchedulerHostResult* result,out NativeProjectileAiSimpleState outputState,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_context_layout(out int inputSize,out int stateSize,out int playerSize,out int npcSize,out int peerSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_context_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileAiContextInput* input,NativeProjectileAiPlayer* players,int playerCount,NativeProjectileAiNpc* npcs,int npcCount,NativeProjectileAiContextPeer* peers,int peerCount,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_ai_context_resume(NativeProjectileAiContextState* state,NativeProjectileSchedulerHostResult* result,NativeProjectileAiPlayer* players,int playerCount,NativeProjectileAiNpc* npcs,int npcCount,NativeProjectileAiContextPeer* peers,int peerCount,out NativeProjectileAiContextState outputState,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_network_layout(out int inputSize,out int commandSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_final_position_layout(out int inputSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_effects_layout(out int inputSize,out int candidateSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_import(NativeProjectileUpdateSnapshot* snapshot,NativeProjectileUpdatePlayer* players,int playerCount);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_export(out NativeProjectileUpdateSnapshot snapshot,NativeProjectileUpdatePlayer* players,int playerCapacity,out int requiredPlayers);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_iteration(NativeProjectileUpdateVisit* visits,int visitCapacity,out int requiredVisits);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_plan(NativeProjectileUpdatePlan* plans,int planCapacity,out int requiredPlans);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_lifetime_begin(NativeProjectileUpdateLifetimeInput* input,out NativeProjectileUpdateLifetimeState state,out NativeProjectileUpdateLifetimeCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_lifetime_resume(NativeProjectileUpdateLifetimeState* state,NativeProjectileUpdateLifetimeResult* result,out NativeProjectileUpdateLifetimeCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_trail_detached(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileUpdateTrailInput* input,out NativeProjectileAux outputAux,out NativeProjectileUpdateTrailCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_liquid_from_contacts_detached(NativeProjectileRecord* record,byte destroyedByWater,byte lavaContact,byte wetContact,byte honeyContact,byte shimmerContact,out NativeProjectileRecord outputRecord,out NativeProjectileUpdateLiquidCommands commands);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_update_common_detached(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileUpdateCommonInput* input,out NativeProjectileRecord outputRecord,out NativeProjectileAux outputAux,out NativeProjectileUpdateCommonResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_movement_setup_detached(NativeProjectileRecord* record,NativeProjectileMovementSetupInput* input,out NativeProjectileMovementSetupResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_movement_core_detached(NativeProjectileRecord* record,NativeProjectileMovementCoreInput* input,out NativeProjectileRecord outputRecord,out NativeProjectileMovementCoreResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_d1_detached(NativeProjectileRecord* record,NativeProjectileCollisionResponseInput* input,out NativeProjectileRecord outputRecord,out NativeProjectileCollisionResponseResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_d2_detached(NativeProjectileRecord* record,NativeProjectileCollisionResponseInput* input,out NativeProjectileRecord outputRecord,out NativeProjectileCollisionResponseResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_d3_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileCollisionD3Input* input,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,NativeProjectileCollisionD3State* state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_response_d3_resume(NativeProjectileCollisionD3State* state,NativeProjectileCollisionD3HostResult* host,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,NativeProjectileCollisionD3State* outputState,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_scheduler_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileSchedulerInput* input,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,byte* players,byte* sections,int playerCount,NativeProjectileSchedulerState* state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_scheduler_resume(NativeProjectileSchedulerState* state,NativeProjectileSchedulerHostResult* result,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,byte* players,byte* sections,int playerCount,NativeProjectileSchedulerState* outputState,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_batch_scheduler_layout(out int stateSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_batch_scheduler_start(NativeProjectileRecord* records,NativeProjectileAux* aux,NativeProjectileSchedulerInput* inputs,int count,byte* players,byte* sections,int playerCount,NativeProjectileBatchSchedulerState* state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_batch_scheduler_resume(NativeProjectileBatchSchedulerState* state,NativeProjectileSchedulerHostResult* result,NativeProjectileRecord* records,NativeProjectileAux* aux,NativeProjectileSchedulerInput* inputs,int count,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,byte* players,byte* sections,int playerCount,NativeProjectileBatchSchedulerState* outputState,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_network_detached(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileNetworkInput* input,byte* players,byte* sections,int count,out NativeProjectileRecord outputRecord,out NativeProjectileAux outputAux,NativeProjectileNetworkCommand* commands,int capacity,out int required);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_final_position_detached(NativeProjectileRecord* record,NativeProjectileFinalPositionInput* input,out NativeProjectileRecord outputRecord,out NativeProjectileFinalPositionResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_collision_effects_detached(NativeProjectileRecord* record,NativeProjectileCollisionEffectsInput* input,byte* ignore,byte* cracked,byte* toys,int ruleCount,NativeProjectileTileCandidate* candidates,int capacity,out int required,out NativeProjectileCollisionEffectsResult result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_import_all(NativeProjectileRecord* records,NativeProjectileAux* aux,int* generations,int* keys,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_export_all(NativeProjectileRecord* records,NativeProjectileAux* aux,int* generations,int* keys,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_import_static_immunity(uint* values,int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_export_static_immunity(uint* values,int capacity,out int required);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_clear_all();
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_find_oldest();
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_allocate(int spawner,uint key,out int index);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_setup(int spawner,uint key,byte noPooling,byte randomizeSlots,int* draws,int drawCount,out int index,out int drawsUsed);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_lookup(uint key,out int index);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_defaults_detached(NativeProjectileRecord* currentRecord,NativeProjectileAux* currentAux,int type,int randomDraw,byte correctSlopeCollision,out NativeProjectileRecord outputRecord,out NativeProjectileAux outputAux);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_finalize_detached(NativeProjectileRecord* currentRecord,out NativeProjectileRecord outputRecord);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_transform_detached(NativeProjectileRecord* currentRecord,int type,out NativeProjectileRecord outputRecord);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_spawn_initialize_detached(NativeProjectileRecord* currentRecord,NativeProjectileAux* currentAux,NativeProjectileSpawnInputs* input,int* ownerCooldowns,int ownerCooldownCount,out NativeProjectileRecord outputRecord,out NativeProjectileAux outputAux);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_prepare_bomb_detached(NativeProjectileRecord* input,out NativeProjectileRecord output);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_kill_layout(out int contextSize,out int stateSize,out int commandSize,out int resultSize);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_kill_begin(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileKillContext* context,out NativeProjectileKillState state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_kill_resume(NativeProjectileKillState* state,NativeProjectileKillContext* context,NativeProjectileKillResult* result,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_kill_commit(NativeProjectileKillState* state,out NativeProjectileRecord record,out NativeProjectileAux aux);

	private static readonly FieldInfo GenerationsField=typeof(Projectile).GetField("slotGenerations",BindingFlags.NonPublic|BindingFlags.Static);
	private static readonly FieldInfo KeyMapField=typeof(Projectile).GetField("keyToIndex",BindingFlags.NonPublic|BindingFlags.Static);
	private static readonly FieldInfo LightningField=typeof(Projectile).GetField("_lightningLastHitChainPos",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly MethodInfo RainbowExplosionMethod=typeof(Projectile).GetMethod("DoRainbowCrystalStaffExplosion",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly MethodInfo SpawnWebsMethod=typeof(Projectile).GetMethod("SpawnWebs",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly MethodInfo LightningLiquidMethod=typeof(Projectile).GetMethod("SpawnLightningLiquidElectrificationParticles",BindingFlags.NonPublic|BindingFlags.Instance,null,Type.EmptyTypes,null);
	private static readonly MethodInfo RainbowTreasureMethod=typeof(Projectile).GetMethod("RainbowBoulder_GetTreasureCoords",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly FieldInfo MedusaTargetsField=typeof(Projectile).GetField("_medusaHeadTargetList",BindingFlags.NonPublic|BindingFlags.Static),MedusaComparerField=typeof(Projectile).GetField("_medusaTargetComparer",BindingFlags.NonPublic|BindingFlags.Static);
	private static readonly MethodInfo Ai155RemoveRopeMethod=typeof(Projectile).GetMethod("AI_155_RemoveRope",BindingFlags.NonPublic|BindingFlags.Instance),Ai155SpawnRopeInMethod=typeof(Projectile).GetMethod("AI_155_SpawnRopeIn",BindingFlags.NonPublic|BindingFlags.Instance);
	// Style 88 input: every oldPos entry equals oldPos[0] (the bolt has stopped).
	private static bool Ai88TrailSettled(Projectile p){if(p.aiStyle!=88)return false;for(int i=1;i<p.oldPos.Length;i++)if(p.oldPos[i]!=p.oldPos[0])return false;return true;}
	// Style 144 input: the owner's pet flags (0 DD2Ghost, 1 DD2Gato, 2 DD2Dragon, 3 UpbeatStar, 4 AxeFairyPet, 5 suspiciouslookingTentacle).
	private static uint Ai144PetFlags(Player p){if(p==null)return 0;uint f=0;if(p.petFlagDD2Ghost)f|=1;if(p.petFlagDD2Gato)f|=2;if(p.petFlagDD2Dragon)f|=4;if(p.petFlagUpbeatStar)f|=8;if(p.petFlagAxeFairyPet)f|=16;if(p.suspiciouslookingTentacle)f|=32;return f;}
	// Style 9 input: Main.MouseWorld limited by Player.LimitPointToPlayerReachableArea (the owner's client only).
	private static Vector2 Ai9Reach(Projectile projectile){Player player=AiOwner(projectile);if(projectile.aiStyle!=9||player==null||projectile.owner!=Main.myPlayer)return Vector2.Zero;Vector2 point=Main.MouseWorld;player.LimitPointToPlayerReachableArea(ref point);return point;}
	private static readonly MethodInfo Ai9OldMethod=typeof(Projectile).GetMethod("AI_009_MagicMissiles_Old",BindingFlags.NonPublic|BindingFlags.Instance);
	// Style 19 input: AI_019_Spears_GetSpearOffsetRelativeToPlayer, on a probe of the same type (the method also writes
	// Center, direction and spriteDirection, which the AI writes itself).
	private static readonly MethodInfo Ai19OffsetMethod=typeof(Projectile).GetMethod("AI_019_Spears_GetSpearOffsetRelativeToPlayer",BindingFlags.NonPublic|BindingFlags.Instance);
	private static float Ai19Offset(Projectile projectile)
	{
		Player player=AiOwner(projectile);if(projectile.aiStyle!=19||player==null)return 0f;
		Projectile probe=new Projectile();probe.type=projectile.type;probe.width=projectile.width;probe.height=projectile.height;
		return (float)Ai19OffsetMethod.Invoke(probe,new object[]{player,player.itemAnimation,player.itemAnimationMax});
	}
	// Style 61 inputs: the rod checks (pristine AI_061_FishingBobber's flag2, negated) and the owner's fishing conditions.
	private static bool Ai61Valid(Projectile projectile)
	{
		if(projectile.aiStyle!=61)return false;Player player=AiOwner(projectile);if(player==null)return false;bool lure=projectile.type>=986&&projectile.type<=993;Item held=player.inventory[player.selectedItem];
		return !(held.fishingPole==0||player.CCed||player.noItems||(held.shoot!=projectile.type&&!lure)||player.pulley||player.dead);
	}
	private static PlayerFishingConditions Ai61Fishing(Projectile projectile){Player player=AiOwner(projectile);return projectile.aiStyle!=61||player==null||projectile.owner!=Main.myPlayer?default(PlayerFishingConditions):player.GetFishingConditions();}
	private static readonly MethodInfo Ai61SplashMethod=typeof(Projectile).GetMethod("AI_061_FishingBobber_DoASplash",BindingFlags.NonPublic|BindingFlags.Instance),Ai61ReduceChumsMethod=typeof(Projectile).GetMethod("ReduceRemainingChumsInPool",BindingFlags.NonPublic|BindingFlags.Instance);
	// Style 158 inputs: AI_GetMyGroupIndexAndFillBlackList's index (lower slots only) and AI_158_GetHomeLocation.
	private static int Ai158GroupIndex(Projectile projectile)
	{
		if(projectile.aiStyle!=158)return 0;int index=0;
		for(int i=0;i<projectile.whoAmI&&i<1000;i++){Projectile q=Main.projectile[i];if(q.active&&q.owner==projectile.owner&&q.type==projectile.type&&(q.type!=759||q.frame==Main.projFrames[q.type]-1)&&(q.type!=1119||(float)(int)q.localAI[0]==projectile.localAI[0]))index++;}
		return index;
	}
	private static Vector2 Ai158Home(Projectile projectile){Player owner=AiOwner(projectile);return projectile.aiStyle!=158||owner==null?Vector2.Zero:Projectile.AI_158_GetHomeLocation(owner,Ai158GroupIndex(projectile));}
	private static readonly MethodInfo Ai204AppearMethod=typeof(Projectile).GetMethod("DoPalAppearEffect",BindingFlags.NonPublic|BindingFlags.Instance|BindingFlags.Public);
	private static readonly MethodInfo Ai99CounterweightMethod=typeof(Projectile).GetMethod("AI_099_1_Counterweights",BindingFlags.NonPublic|BindingFlags.Instance|BindingFlags.Public);
	private static readonly MethodInfo Ai205SectionsMethod=typeof(Projectile).GetMethod("CheckSectionsInCaseOwnerIsWatching",BindingFlags.NonPublic|BindingFlags.Instance|BindingFlags.Public);
	private static readonly MethodInfo Ai25AreasMethod=typeof(Projectile).GetMethod("RainbowBoulder_GetAreas",BindingFlags.NonPublic|BindingFlags.Instance),Ai25BounceMethod=typeof(Projectile).GetMethod("RainbowBoulder_PerformSmartBounce",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly MethodInfo Ai197TileCollisionMethod=typeof(Projectile).GetMethod("AI_197_HandleTileCollision",BindingFlags.NonPublic|BindingFlags.Instance);
	private static readonly MethodInfo SentryRepositionMethod=typeof(Projectile).GetMethod("AI_Sentries_HeavySlingReposition",BindingFlags.NonPublic|BindingFlags.Instance);
	private static NativeProjectileRecord[] _records,_roundRecords;
	private static NativeProjectileAux[] _aux,_roundAux;
	private static int[] _generations,_roundGenerations,_keys,_roundKeys;
	private static uint[] _staticImmunity,_roundStaticImmunity;
	private static NativeProjectileUpdateSnapshot _updateSnapshot,_roundUpdateSnapshot;
	private static NativeProjectileUpdatePlayer[] _updatePlayers,_roundUpdatePlayers;
	private static NativeProjectileUpdateVisit[] _roundUpdateVisits;
	private static NativeProjectileUpdatePlan[] _roundUpdatePlans;
	private static NativeProjectileCollisionNpc[] _schedulerNpcs;
	private static NativeProjectileCollisionPeer[] _schedulerPeers;
	private static NativeProjectileAiPlayer[] _aiContextPlayers;
	private static NativeProjectileAiNpc[] _aiContextNpcs;
	private static NativeProjectileAiContextPeer[] _aiContextPeers;
	private static Projectile _aiContextSource;
	private static byte[] _schedulerPlayers,_schedulerSections;
	private static NativeProjectileSchedulerInput[] _batchSchedulerInputs;
	[ThreadStatic] private static IntPtr _schedulerStateMemory;
	[ThreadStatic] private static IntPtr _batchSchedulerStateMemory;
	private static int _mode=-1;
	private static long _updateIterationCalls;
	private static long _updatePlanCalls,_updatePlannedSteps,_updateEarlyReturns,_updateDelayedSteps;
	private static long _updatePlanTargetedCalls,_updateTargetedPlannedSteps,_updateTargetedEarlyReturns,_updateTargetedDelayedSteps;
	private static long _updateLifetimeCalls,_updateLifetimeKillRequests,_updateLifetimeTimeKills,_updateLifetimePenetrationKills,_updateLifetimeInactive,_updateLifetimeLocal,_updateLifetimeNonlocal;
	private static long _updateTrailCalls,_updateTrailPresentationCommands;private static int _updateTrailModes;
	private static long _updateLiquidCalls,_updateLiquidCommands;private static int _updateLiquidContacts,_updateLiquidCommandKinds;
	private static long _updateCommonCalls,_updateCommonCommands;private static int _updateCommonPhases,_updateCommonCommandKinds;
	private static long _movementSetupCalls;private static int _movementFallRules,_movementDimensionRules,_movementPlateRules;
	private static long _movementCoreCalls,_movementCoreCollisions,_movementCoreSegments;private static int _movementCoreFamilies;
	private static long _collisionResponseCalls,_collisionResponseCommands,_collisionResponseD3Calls,_collisionResponseD3Commands,_networkCalls,_networkCommands,_finalPositionCalls,_finalSlopeCalls,_collisionEffectsCalls,_collisionEffectCandidates;private static int _collisionResponseFamilies,_collisionResponseCommandKinds,_collisionResponseD3Families,_collisionResponseD3CommandKinds,_networkRules,_finalPositionRules,_collisionEffectRules;
	private static long _schedulerCalls,_schedulerCommands,_schedulerFatalProofs,_schedulerAuthoritativeCalls,_aiPureCalls,_aiSimpleCalls,_aiContextCalls;private static int _schedulerCommandKinds,_aiPureStyles,_aiSimpleStyles;
	private static long _searchKills;private static long _ticks,_slots,_mismatches,_oldestCalls,_lookupCalls,_allocateCalls,_setupCalls,_clearCalls,_defaultCalls,_finalizeCalls,_transformCalls,_spawnCalls,_modifierCommands,_killCalls,_killUnsupported,_killPlayerBuffCommands,_killAchievementCommands,_killWorldSpreadCommands,_killLiquidRingCommands,_killScarabDigCommands,_killAcornProbeCommands,_killAcornApplyCommands,_killSpiderCommands,_killBeamCommands,_killBrokenMirrorCommands,_killRngDiscardCommands,_killExplodeTileCommands,_killWiringCommands,_killChildCommands,_killRandomSpawnCommands,_killRandomGroupCommands,_killKeyedChildCommands,_killNebulaGroupCommands,_killRainbowSlimeCommands,_killRainbowNpcColorCommands,_killRainbowDustCommands,_killAi147ExplosionCommands,_killType510BurstCommands,_killWorldRandomizationCommands,_killType385SpawnCommands,_killProjectileNetUpdateCommands,_killLegacyChildGroupCommands,_killType99ItemDropCommands,_killType1053PlaceLavaCommands,_killGeodeDropCommands,_killType1078RandomItemCommands,_killType655SpawnCommands,_killType723ItemDropCommands,_killLegacyMagic91SpawnCommands,_killType80KillTileCommands,_killStaticImmunityResetCommands,_killReturnedItemCommands,_killComplexLegacySpawnCommands,_killAreaBuffCommands,_killWorldConvertCommands,_killSpawnWebCommands,_killLightningPrepareCommands,_killLightningClearCommands,_killLightningTreeCommands,_killK23ServiceCommands,_killK23RngCommands,_killK23ExactSpawnCommands,_killK23Service5Calls,_killK23Service10Calls,_killC4Service1Calls,_killC4Service6Calls,_killC4Service7Calls,_killC4Service11Calls,_killC4PillarCommands,_killC4MountAbilityCommands,_killC4MountStopCommands,_killC4NpcBuffCommands,_killC5Service8Calls,_killC5Service9Calls,_killC5ExactSpawnAiCommands,_killK23MutationCommands,_killK23FieldCommands,_killK23SoundCommands,_killK23IndexedSpawnCommands,_killK23Service3Calls,_killK23Service3TargetedCalls,_killK23Service3ShuffleCommands,_killSeraphCommands,_killBobberCommands,_killCrackedPresentationCommands,_killCrackedProbeCommands,_killCrackedTileCommands,_killFallingProbeCommands,_killFallingPlaceCommands,_killFallingSlopeCommands,_killFallingNetworkCommands,_killFallingDropCommands,_killHelperItemReturnCommands,_bombPrepareCalls;
	private static readonly SortedSet<int> ComparedKillTypes=new SortedSet<int>();
	// P23-LAB-004: the sorted, unique denominator generated from the unfiltered KillCommonSweep fixtures and checked in.
	private static readonly int[] ExpectedKillTypes={1,2,3,4,5,6,7,8,9,10,12,14,15,16,17,20,21,24,27,28,29,30,31,34,36,37,38,39,40,41,42,44,45,48,51,54,55,56,65,67,68,69,70,71,75,76,77,78,79,80,81,82,83,84,88,89,91,92,93,95,96,98,99,100,102,103,104,108,109,110,114,115,116,117,118,119,120,121,122,123,124,125,126,128,132,133,134,135,136,137,138,139,140,141,142,143,144,155,156,157,158,159,160,161,162,164,166,167,168,169,170,171,172,173,174,177,178,179,180,181,183,184,189,191,192,193,194,195,206,207,225,227,229,237,239,240,241,242,243,245,246,249,253,255,257,259,260,261,263,264,265,267,270,275,276,278,279,281,282,283,284,285,286,287,289,290,291,294,295,302,303,304,306,308,309,311,312,316,318,321,323,330,335,336,337,338,339,340,341,343,344,345,346,349,354,355,357,358,359,360,361,362,363,364,365,366,370,371,377,378,379,381,382,384,385,386,389,397,399,405,406,408,410,411,412,413,414,415,416,417,418,424,425,426,433,435,436,440,441,442,444,448,449,452,453,454,459,462,467,468,469,470,471,472,474,475,477,478,479,483,484,485,495,497,501,502,503,505,506,507,508,510,514,516,517,519,520,521,522,523,532,539,566,567,568,572,576,577,581,583,584,585,587,588,589,590,596,597,598,599,601,606,608,614,616,617,618,619,620,621,625,626,627,628,629,631,634,635,636,637,638,639,640,641,643,644,645,651,655,658,659,660,661,662,664,666,668,669,671,675,676,680,681,682,684,685,686,704,706,709,710,711,712,715,716,717,718,719,723,724,725,726,727,728,729,731,732,736,737,738,756,760,761,762,763,772,773,775,776,777,778,779,780,781,782,783,784,785,786,787,788,789,790,791,792,793,794,795,796,797,798,799,800,801,803,804,805,806,807,808,809,810,811,812,814,818,819,836,837,856,861,862,863,873,876,903,904,905,906,907,909,910,911,920,921,926,928,930,931,932,936,937,949,955,961,962,967,968,969,971,980,981,985,986,987,988,989,990,991,992,993,1002,1005,1006,1012,1013,1014,1020,1021,1023,1024,1026,1036,1037,1038,1039,1042,1047,1048,1049,1053,1054,1055,1057,1073,1077,1078,1080,1081,1084,1085,1086,1087,1088,1091,1092,1097,1098,1105,1111,1115,1116,1117,1120,1122,1123,1124,1133,1134};
	private static string _first;
	[ThreadStatic] private static Projectile _lastDefaultsProjectile;
	[ThreadStatic] private static NativeProjectileRecord _lastDefaultsRecord;
	[ThreadStatic] private static NativeProjectileAux _lastDefaultsAux;
	private struct PlayerBuffTapeEntry { internal int Player,Buff,Time; }
	private struct WorldSpreadTapeEntry { internal int Variant,X,Y;internal float Radius; }
	private struct WiringTapeEntry { internal int StartX,StartY,EndX,EndY,Owner,ToolMode,Network; }
	private struct KillChildrenTapeEntry { internal int Owner,Type; }
	private struct RandomSpawnTapeEntry { internal int Type,Damage,Owner;internal float X,Y,KnockBack; }
	private struct RandomCloudTapeEntry { internal int Type,Damage,Owner;internal float X,Y,KnockBack,Ai; }
	private struct KeyedChildTapeEntry { internal int Type;internal uint Key; }
	private struct NebulaSpawnTapeEntry { internal int Type,Damage,Owner;internal float X,Y,KnockBack; }
	private struct RainbowSlimeTapeEntry { internal int Width,Height;internal float X,Y,OldVelocityX,OldVelocityY,Hue; }
	private struct RainbowNpcColorTapeEntry { internal int Index,R,G,B,A; }
	private struct Ai147ExplosionTapeEntry { internal int Type,Width,Height;internal float X,Y,Ai; }
	private struct Type510BurstTapeEntry { internal int Damage,Owner;internal float X,Y,OldVelocityX,OldVelocityY; }
	private struct WorldRandomizationTapeEntry { internal int Type,Owner;internal float X,Y; }
	private struct Type385SpawnTapeEntry { internal int Type,Damage,Owner;internal float X,Y,VelocityX,VelocityY,KnockBack,Ai0,Ai1; }
	private struct LegacyChildGroupTapeEntry { internal int Type,Damage,Owner;internal float X,Y,VelocityX,VelocityY,KnockBack,Ai1; }
	private struct Type99ItemDropTapeEntry { internal int Item,Owner;internal float X,Y; }
	private struct Type1053LavaTapeEntry { internal int X,Y,LiquidType,Amount; }
	private struct GeodeDropTapeEntry { internal int Owner;internal float X,Y; }
	private struct Type1078RandomItemTapeEntry { internal int Owner;internal float X,Y; }
	private struct Type655SpawnTapeEntry { internal int Owner,Wet;internal float X,Y; }
	private struct Type723ItemDropTapeEntry { internal int Item,Owner;internal float X,Y; }
	private struct LegacyMagic91SpawnTapeEntry { internal int Type,Damage,Owner;internal float X,Y,KnockBack,Ai0,VelocityX,VelocityY; }
	private struct ReturnedItemTapeEntry { internal int Item,Owner;internal float X,Y; }
	private struct ComplexLegacySpawnTapeEntry { internal int Type,Damage,Owner;internal float X,Y,OldVelocityX,OldVelocityY,KnockBack; }
	private struct AreaBuffTapeEntry { internal int Buff,Time,Owner;internal float X,Y,Radius; }
	private struct WorldConvertTapeEntry { internal int X,Y,Conversion,Size; }
	private struct SpawnWebsTapeEntry { internal int Owner;internal float X,Y; }
	private struct LightningPrepareTapeEntry { internal int Type,Owner,TreeTop;internal float Seed;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux;internal NativeProjectileRecord PreRecord;internal NativeProjectileAux PreAux; }
	private struct LightningTreeTapeEntry { internal int Damage,Owner;internal float X,Y; }
	private struct K23ServiceTapeEntry { internal int Service,Argument; }
	private struct K23RngTapeEntry { internal int Min,Max,Value; }
	private struct K23ExactSpawnTapeEntry { internal int Type,Damage,Owner,Index;internal float X,Y,VelocityX,VelocityY,KnockBack,Ai0,Ai1; }
	private struct K23MutationTapeEntry { internal int Index;internal float VelocityX,VelocityY; }
	private struct K23FieldTapeEntry { internal int Field,Index,Value; }
	private struct K23SoundTapeEntry { internal float X,Y;internal int Bits; }
	private struct K23PillarTapeEntry { internal int Index,Slot,Value,Ai3; }
	private struct K23MountTapeEntry { internal int Kind,Owner;internal float X,Y; }
	private struct K23NpcBuffTapeEntry { internal int Index,Buff,Time; }
	private struct SeraphTapeEntry { internal int Owner;internal float X,Y; }
	private struct BobberTapeEntry { internal int Owner,Item; }
	private struct CrackedPresentationTapeEntry { internal int Type,Dust;internal float X,Y; }
	private struct CrackedProbeTapeEntry { internal int X,Y,Owner,Eligible,Draw,Result; }
	private struct CrackedTileTapeEntry { internal int X,Y,Network; }
	private struct FallingProbeTapeEntry { internal int RawX,RawY,Type,X,Y,Tile,Item,Flags; }
	private struct FallingPlaceTapeEntry { internal int X,Y,Tile,Placed,Active,ActualType,BelowShape; }
	private struct FallingSlopeTapeEntry { internal int X,Y,Network; }
	private struct FallingNetworkTapeEntry { internal int X,Y,Tile; }
	private struct FallingDropTapeEntry { internal int Item,Owner;internal float X,Y; }
	private struct HelperItemReturnTapeEntry { internal int Item,Stack,Ownership,Owner;internal float X,Y; }
	private struct AcornProbe { internal int CanPlant,X,Y; }
	// Plan 51, sites 812/770/776: the laboratory's managed reference is captured at Kill() entry, so the record Rust stages at its
	// AI kill command (P25_AI_KILL) is compared before the managed Kill overwrites it.
	// Plan 51, site 1851: the census pump hands its damage command the managed FINAL record, and runs on a context built once for
	// another projectile, so its own commit comparison agrees by construction for every damage type. The state check for the same
	// kill is KillRun's (the census's p.Kill() runs through it), including the plan-50 kind-5 checkpoint. The census now requires
	// that checkpoint to have run for each of its damage handoffs instead of trusting its own comparison.
	private static Projectile _censusKillTarget;private static int _censusKillRunDamageCheckpoints,_censusDamageCovered,_censusDamageUncovered;
	// Plan 51, site 719: every scheduler host command applies the native record to the live projectile before the managed service
	// runs, so the service cannot see a native divergence. The laboratory update sweep captures the native record at the AI (200),
	// Damage (201) and Kill (203/100) commands, and the managed reference's record where its Update reaches AI(), Damage() and Kill()
	// at the top level (not nested inside another of them), and compares the two sequences.
	private struct UpdateBoundary{internal int Kind;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux;}
	private static Projectile _updateBoundaryTarget;private static int _updateBoundaryDepth;private static bool _updateBoundaryNativeArmed;
	private static readonly List<UpdateBoundary> _updateBoundaryManaged=new List<UpdateBoundary>(),_updateBoundaryNative=new List<UpdateBoundary>();
	private static void CaptureUpdateBoundary(Projectile projectile,int kind)
	{
		if(_updateBoundaryTarget==null||projectile!=_updateBoundaryTarget||_updateBoundaryDepth!=0)return;
		UpdateBoundary boundary=new UpdateBoundary{Kind=kind};Pack(projectile,ref boundary.Record,ref boundary.Aux);_updateBoundaryManaged.Add(boundary);
	}
	internal static void ReferenceAiBoundary(Projectile projectile,Action body){CaptureUpdateBoundary(projectile,200);if(_updateBoundaryTarget==null){body();return;}_updateBoundaryDepth++;try{body();}finally{_updateBoundaryDepth--;}}
	internal static void ReferenceDamageBoundary(Projectile projectile,Action body){CaptureUpdateBoundary(projectile,201);if(_updateBoundaryTarget==null){body();return;}_updateBoundaryDepth++;try{body();}finally{_updateBoundaryDepth--;}}
	private static Projectile _aiKillCaptureTarget;private static readonly List<NativeProjectileRecord> _aiKillPreRecords=new List<NativeProjectileRecord>();private static readonly List<NativeProjectileAux> _aiKillPreAux=new List<NativeProjectileAux>();private static int _aiKillCheckpoints;private static NativeProjectileRecord _aiLastExpected;private static readonly SortedSet<int> _aiKillCheckpointStyles=new SortedSet<int>();
	private sealed class KillTape { internal readonly List<NativeProjectileRecord> DamagePreRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileRecord> SelfHurtPreRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileAux> SelfHurtPreAux=new List<NativeProjectileAux>();internal readonly List<NativeProjectileAux> DamagePreAux=new List<NativeProjectileAux>();internal readonly List<NativeProjectileRecord> DamageRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileAux> DamageAux=new List<NativeProjectileAux>();internal readonly List<NativeProjectileRecord> SelfHurtRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileAux> SelfHurtAux=new List<NativeProjectileAux>();internal readonly List<PlayerBuffTapeEntry> PlayerBuffs=new List<PlayerBuffTapeEntry>();internal readonly List<int> Achievements=new List<int>();internal readonly List<WorldSpreadTapeEntry> WorldSpreads=new List<WorldSpreadTapeEntry>();internal readonly List<WiringTapeEntry> Wirings=new List<WiringTapeEntry>();internal readonly List<KillChildrenTapeEntry> KillChildren=new List<KillChildrenTapeEntry>();internal readonly List<RandomSpawnTapeEntry> RandomSpawns=new List<RandomSpawnTapeEntry>();internal readonly List<RandomCloudTapeEntry> RandomClouds=new List<RandomCloudTapeEntry>();internal readonly List<KeyedChildTapeEntry> KeyedChildren=new List<KeyedChildTapeEntry>();internal readonly List<NebulaSpawnTapeEntry> NebulaSpawns=new List<NebulaSpawnTapeEntry>();internal readonly List<RainbowSlimeTapeEntry> RainbowSlimes=new List<RainbowSlimeTapeEntry>();internal readonly List<RainbowNpcColorTapeEntry> RainbowNpcColors=new List<RainbowNpcColorTapeEntry>();internal readonly List<Ai147ExplosionTapeEntry> Ai147Explosions=new List<Ai147ExplosionTapeEntry>();internal readonly List<Type510BurstTapeEntry> Type510Bursts=new List<Type510BurstTapeEntry>();internal readonly List<WorldRandomizationTapeEntry> WorldRandomizations=new List<WorldRandomizationTapeEntry>();internal readonly List<Type385SpawnTapeEntry> Type385Spawns=new List<Type385SpawnTapeEntry>();internal readonly List<int> ProjectileNetUpdates=new List<int>();internal readonly List<LegacyChildGroupTapeEntry> LegacyChildGroups=new List<LegacyChildGroupTapeEntry>();internal readonly List<Type99ItemDropTapeEntry> Type99ItemDrops=new List<Type99ItemDropTapeEntry>();internal readonly List<Type1053LavaTapeEntry> Type1053Lava=new List<Type1053LavaTapeEntry>();internal readonly List<GeodeDropTapeEntry> GeodeDrops=new List<GeodeDropTapeEntry>();internal readonly List<Type1078RandomItemTapeEntry> Type1078RandomItems=new List<Type1078RandomItemTapeEntry>();internal readonly List<Type655SpawnTapeEntry> Type655Spawns=new List<Type655SpawnTapeEntry>();internal readonly List<Type723ItemDropTapeEntry> Type723ItemDrops=new List<Type723ItemDropTapeEntry>();internal readonly List<LegacyMagic91SpawnTapeEntry> LegacyMagic91Spawns=new List<LegacyMagic91SpawnTapeEntry>();internal readonly List<long> StaticImmunityResets=new List<long>();internal readonly List<ReturnedItemTapeEntry> ReturnedItems=new List<ReturnedItemTapeEntry>();internal readonly List<ComplexLegacySpawnTapeEntry> ComplexLegacySpawns=new List<ComplexLegacySpawnTapeEntry>();internal readonly List<AreaBuffTapeEntry> AreaBuffs=new List<AreaBuffTapeEntry>();internal readonly List<WorldConvertTapeEntry> WorldConverts=new List<WorldConvertTapeEntry>();internal readonly List<SpawnWebsTapeEntry> SpawnWebs=new List<SpawnWebsTapeEntry>();internal readonly List<LightningPrepareTapeEntry> LightningPrepares=new List<LightningPrepareTapeEntry>();internal readonly List<int> LightningClears=new List<int>();internal readonly List<LightningTreeTapeEntry> LightningTrees=new List<LightningTreeTapeEntry>();internal readonly List<K23ServiceTapeEntry> K23Services=new List<K23ServiceTapeEntry>();internal readonly List<K23RngTapeEntry> K23Rng=new List<K23RngTapeEntry>();internal readonly List<K23ExactSpawnTapeEntry> K23ExactSpawns=new List<K23ExactSpawnTapeEntry>();internal readonly List<K23MutationTapeEntry> K23Mutations=new List<K23MutationTapeEntry>();internal readonly List<K23FieldTapeEntry> K23Fields=new List<K23FieldTapeEntry>();internal readonly List<K23SoundTapeEntry> K23Sounds=new List<K23SoundTapeEntry>();internal readonly List<K23PillarTapeEntry> K23Pillars=new List<K23PillarTapeEntry>();internal readonly List<K23MountTapeEntry> K23Mounts=new List<K23MountTapeEntry>();internal readonly List<K23NpcBuffTapeEntry> K23NpcBuffs=new List<K23NpcBuffTapeEntry>();internal readonly List<SeraphTapeEntry> SeraphDeaths=new List<SeraphTapeEntry>();internal readonly List<BobberTapeEntry> BobberRewards=new List<BobberTapeEntry>();internal readonly List<CrackedPresentationTapeEntry> CrackedPresentations=new List<CrackedPresentationTapeEntry>();internal readonly List<CrackedProbeTapeEntry> CrackedProbes=new List<CrackedProbeTapeEntry>();internal readonly List<CrackedTileTapeEntry> CrackedTiles=new List<CrackedTileTapeEntry>();internal readonly List<FallingProbeTapeEntry> FallingProbes=new List<FallingProbeTapeEntry>();internal readonly List<FallingPlaceTapeEntry> FallingPlaces=new List<FallingPlaceTapeEntry>();internal readonly List<FallingSlopeTapeEntry> FallingSlopes=new List<FallingSlopeTapeEntry>();internal readonly List<FallingNetworkTapeEntry> FallingNetworks=new List<FallingNetworkTapeEntry>();internal readonly List<FallingDropTapeEntry> FallingDrops=new List<FallingDropTapeEntry>();internal readonly List<HelperItemReturnTapeEntry> HelperItemReturns=new List<HelperItemReturnTapeEntry>();internal int DamageCursor,SelfHurtCursor,PlayerBuffCursor,AchievementCursor,WorldSpreadCursor,WiringCursor,KillChildrenCursor,RandomSpawnCursor,RandomCloudCursor,KeyedChildCursor,NebulaSpawnCursor,RainbowSlimeCursor,RainbowNpcColorCursor,Ai147ExplosionCursor,Type510BurstCursor,WorldRandomizationCursor,Type385SpawnCursor,ProjectileNetUpdateCursor,LegacyChildGroupCursor,Type99ItemDropCursor,Type1053LavaCursor,GeodeDropCursor,Type1078RandomItemCursor,Type655SpawnCursor,Type723ItemDropCursor,LegacyMagic91SpawnCursor,StaticImmunityResetCursor,ReturnedItemCursor,ComplexLegacySpawnCursor,AreaBuffCursor,WorldConvertCursor,SpawnWebsCursor,LightningPrepareCursor,LightningClearCursor,LightningTreeCursor,K23ServiceCursor,K23RngCursor,K23ExactSpawnCursor,K23MutationCursor,K23FieldCursor,K23SoundCursor,K23PillarCursor,K23MountCursor,K23NpcBuffCursor,SeraphCursor,BobberCursor,CrackedPresentationCursor,CrackedProbeCursor,CrackedTileCursor,FallingProbeCursor,FallingPlaceCursor,FallingSlopeCursor,FallingNetworkCursor,FallingDropCursor,HelperItemReturnCursor; }
	[ThreadStatic] private static Stack<KillTape> _killTapeStack;
	[ThreadStatic] private static bool _killPresentationOnly;
	internal delegate int NewProjectileReference(IEntitySource source,float x,float y,float speedX,float speedY,int type,int damage,float knockBack,int owner,float ai0,float ai1,float ai2,NewProjectileModifier modifier);
	internal delegate bool TryLookupReference(ProjectileKey key,out Projectile projectile);
	internal delegate void KillReference();
	internal delegate void DamageReference();
	internal delegate void SelfHurtReference();

	internal static bool On { get { if(_mode<0)_mode=Environment.GetEnvironmentVariable("PROJECTILE_SHADOW")=="1"||Environment.GetEnvironmentVariable("PROJECTILE_LIVE")=="1"||Environment.GetEnvironmentVariable("RUST_LIVE")=="1"?1:0;return _mode!=0; } }
	internal static bool Live=>Environment.GetEnvironmentVariable("PROJECTILE_LIVE")=="1"||Environment.GetEnvironmentVariable("RUST_LIVE")=="1";

	// Main.tileRope and Main.tileCut are filled in Main.Initialize (Initialize_TileAndNPCData1), which can run after the
	// first Ensure. The flags are imported at Ensure, at every ClearAll, and once more at the first context packing after
	// initialisation (Main.tileRope[213] is set then), which is the import every AI run is guaranteed to follow.
	private static bool _tileFlagsReady;
	private static void ImportTileFlags()
	{
		if(Main.tileRope[213])_tileFlagsReady=true;
		byte[] tileFlags=new byte[TileID.Count];for(int i=0;i<tileFlags.Length;i++)tileFlags[i]=(byte)((Main.tileRope[i]?1:0)|(TileID.Sets.Platforms[i]?2:0)|(Main.tileCut[i]?4:0));
		fixed(byte* pFlags=tileFlags)if(trs_projectile_set_tile_flags(pFlags,tileFlags.Length)!=0)throw new InvalidOperationException("Projectile tile flags rejected");
	}

	private static void Ensure()
	{
		if(_records!=null)return;
		if(trs_projectile_layout(out int rs,out int ax)!=0||rs!=sizeof(NativeProjectileRecord)||ax!=sizeof(NativeProjectileAux))throw new InvalidOperationException("Projectile native layout mismatch: native="+rs+"/"+ax+" managed="+sizeof(NativeProjectileRecord)+"/"+sizeof(NativeProjectileAux));
		if(trs_projectile_update_layout(out int us,out int ups,out int upc)!=0||us!=sizeof(NativeProjectileUpdateSnapshot)||ups!=sizeof(NativeProjectileUpdatePlayer)||upc!=255)throw new InvalidOperationException("Projectile update layout mismatch: native="+us+"/"+ups+"/"+upc+" managed="+sizeof(NativeProjectileUpdateSnapshot)+"/"+sizeof(NativeProjectileUpdatePlayer)+"/255");
		if(trs_projectile_update_rule_layout(out int urs)!=0||urs!=sizeof(NativeProjectileUpdateRule))throw new InvalidOperationException("Projectile update-rule layout mismatch: native="+urs+" managed="+sizeof(NativeProjectileUpdateRule));
		if(trs_projectile_update_iteration_layout(out int uvs,out int uvc)!=0||uvs!=sizeof(NativeProjectileUpdateVisit)||uvc!=ActiveSlots)throw new InvalidOperationException("Projectile update iteration layout mismatch: native="+uvs+"/"+uvc+" managed="+sizeof(NativeProjectileUpdateVisit)+"/"+ActiveSlots);
		if(trs_projectile_update_plan_layout(out int ups2,out int upc2)!=0||ups2!=sizeof(NativeProjectileUpdatePlan)||upc2!=ActiveSlots)throw new InvalidOperationException("Projectile update plan layout mismatch: native="+ups2+"/"+upc2+" managed="+sizeof(NativeProjectileUpdatePlan)+"/"+ActiveSlots);
		if(trs_projectile_update_lifetime_layout(out int uli,out int ulr,out int uls,out int ulc)!=0||uli!=sizeof(NativeProjectileUpdateLifetimeInput)||ulr!=sizeof(NativeProjectileUpdateLifetimeResult)||uls!=sizeof(NativeProjectileUpdateLifetimeState)||ulc!=sizeof(NativeProjectileUpdateLifetimeCommand))throw new InvalidOperationException("Projectile update lifetime layout mismatch: native="+uli+"/"+ulr+"/"+uls+"/"+ulc+" managed="+sizeof(NativeProjectileUpdateLifetimeInput)+"/"+sizeof(NativeProjectileUpdateLifetimeResult)+"/"+sizeof(NativeProjectileUpdateLifetimeState)+"/"+sizeof(NativeProjectileUpdateLifetimeCommand));
		if(trs_projectile_update_trail_layout(out int uti,out int utc)!=0||uti!=sizeof(NativeProjectileUpdateTrailInput)||utc!=sizeof(NativeProjectileUpdateTrailCommand))throw new InvalidOperationException("Projectile update trail layout mismatch: native="+uti+"/"+utc+" managed="+sizeof(NativeProjectileUpdateTrailInput)+"/"+sizeof(NativeProjectileUpdateTrailCommand));
		if(trs_projectile_update_liquid_layout(out int uqli,out int uqlc)!=0||uqli!=sizeof(NativeProjectileUpdateLiquidInput)||uqlc!=sizeof(NativeProjectileUpdateLiquidCommands))throw new InvalidOperationException("Projectile update liquid layout mismatch: native="+uqli+"/"+uqlc+" managed="+sizeof(NativeProjectileUpdateLiquidInput)+"/"+sizeof(NativeProjectileUpdateLiquidCommands));
		if(trs_projectile_update_common_layout(out int uci,out int ucr)!=0||uci!=sizeof(NativeProjectileUpdateCommonInput)||ucr!=sizeof(NativeProjectileUpdateCommonResult))throw new InvalidOperationException("Projectile update common layout mismatch: native="+uci+"/"+ucr+" managed="+sizeof(NativeProjectileUpdateCommonInput)+"/"+sizeof(NativeProjectileUpdateCommonResult));
		if(trs_projectile_movement_setup_layout(out int msi,out int msr)!=0||msi!=sizeof(NativeProjectileMovementSetupInput)||msr!=sizeof(NativeProjectileMovementSetupResult))throw new InvalidOperationException("Projectile movement setup layout mismatch: native="+msi+"/"+msr+" managed="+sizeof(NativeProjectileMovementSetupInput)+"/"+sizeof(NativeProjectileMovementSetupResult));
		if(trs_projectile_movement_core_layout(out int mci,out int mcr)!=0||mci!=sizeof(NativeProjectileMovementCoreInput)||mcr!=sizeof(NativeProjectileMovementCoreResult))throw new InvalidOperationException("Projectile movement core layout mismatch: native="+mci+"/"+mcr+" managed="+sizeof(NativeProjectileMovementCoreInput)+"/"+sizeof(NativeProjectileMovementCoreResult));
		if(trs_projectile_collision_response_layout(out int cri,out int crr)!=0||cri!=sizeof(NativeProjectileCollisionResponseInput)||crr!=sizeof(NativeProjectileCollisionResponseResult))throw new InvalidOperationException("Projectile collision response layout mismatch: native="+cri+"/"+crr+" managed="+sizeof(NativeProjectileCollisionResponseInput)+"/"+sizeof(NativeProjectileCollisionResponseResult));
		if(trs_projectile_collision_response_d3_layout(out int d3i,out int d3n,out int d3p,out int d3s,out int d3h)!=0||d3i!=sizeof(NativeProjectileCollisionD3Input)||d3n!=sizeof(NativeProjectileCollisionNpc)||d3p!=sizeof(NativeProjectileCollisionPeer)||d3s!=sizeof(NativeProjectileCollisionD3State)||d3h!=sizeof(NativeProjectileCollisionD3HostResult))throw new InvalidOperationException("Projectile collision response D3 layout mismatch: native="+d3i+"/"+d3n+"/"+d3p+"/"+d3s+"/"+d3h);
		if(trs_projectile_scheduler_layout(out int psi,out int pss,out int psr,out int psc)!=0||psi!=sizeof(NativeProjectileSchedulerInput)||pss!=sizeof(NativeProjectileSchedulerState)||psr!=sizeof(NativeProjectileSchedulerHostResult)||psc!=sizeof(NativeProjectileKillCommand))throw new InvalidOperationException("Projectile scheduler layout mismatch: native="+psi+"/"+pss+"/"+psr+"/"+psc+" managed="+sizeof(NativeProjectileSchedulerInput)+"/"+sizeof(NativeProjectileSchedulerState)+"/"+sizeof(NativeProjectileSchedulerHostResult)+"/"+sizeof(NativeProjectileKillCommand));
		if(trs_projectile_ai001_layout(out int ai1i,out int ai1p,out int ai1n,out int ai1r,out int ai1h,out int ai1c)!=0||ai1i!=sizeof(NativeProjectileAi001Input)||ai1p!=sizeof(NativeProjectileAiPlayer)||ai1n!=sizeof(NativeProjectileAiNpc)||ai1r!=sizeof(NativeProjectileAiPeer)||ai1h!=sizeof(NativeProjectileSchedulerHostResult)||ai1c!=sizeof(NativeProjectileKillCommand))throw new InvalidOperationException("Projectile AI-001 native layout mismatch: native="+ai1i+"/"+ai1p+"/"+ai1n+"/"+ai1r+"/"+ai1h+"/"+ai1c);
		if(trs_projectile_ai_simple_layout(out int aisi,out int aiss,out int aish,out int aisc)!=0||aisi!=sizeof(NativeProjectileAiSimpleInput)||aiss!=sizeof(NativeProjectileAiSimpleState)||aish!=sizeof(NativeProjectileSchedulerHostResult)||aisc!=sizeof(NativeProjectileKillCommand))throw new InvalidOperationException("Projectile simple AI native layout mismatch: native="+aisi+"/"+aiss+"/"+aish+"/"+aisc);
		if(trs_projectile_ai_context_layout(out int aici,out int aics,out int aicp,out int aicn,out int aicr)!=0||aici!=sizeof(NativeProjectileAiContextInput)||aics!=sizeof(NativeProjectileAiContextState)||aicp!=sizeof(NativeProjectileAiPlayer)||aicn!=sizeof(NativeProjectileAiNpc)||aicr!=sizeof(NativeProjectileAiContextPeer))throw new InvalidOperationException("Projectile context AI native layout mismatch: native="+aici+"/"+aics+"/"+aicp+"/"+aicn+"/"+aicr);
		if(trs_projectile_batch_scheduler_layout(out int pbss)!=0||pbss!=sizeof(NativeProjectileBatchSchedulerState))throw new InvalidOperationException("Projectile batch scheduler layout mismatch: native="+pbss+" managed="+sizeof(NativeProjectileBatchSchedulerState));
		if(trs_projectile_network_layout(out int pni,out int pnc)!=0||pni!=sizeof(NativeProjectileNetworkInput)||pnc!=sizeof(NativeProjectileNetworkCommand))throw new InvalidOperationException("Projectile network layout mismatch: native="+pni+"/"+pnc+" managed="+sizeof(NativeProjectileNetworkInput)+"/"+sizeof(NativeProjectileNetworkCommand));
		if(trs_projectile_final_position_layout(out int fpi,out int fpr)!=0||fpi!=sizeof(NativeProjectileFinalPositionInput)||fpr!=sizeof(NativeProjectileFinalPositionResult))throw new InvalidOperationException("Projectile final-position layout mismatch: native="+fpi+"/"+fpr+" managed="+sizeof(NativeProjectileFinalPositionInput)+"/"+sizeof(NativeProjectileFinalPositionResult));
		if(trs_projectile_collision_effects_layout(out int cei,out int cec,out int cer)!=0||cei!=sizeof(NativeProjectileCollisionEffectsInput)||cec!=sizeof(NativeProjectileTileCandidate)||cer!=sizeof(NativeProjectileCollisionEffectsResult))throw new InvalidOperationException("Projectile collision-effects layout mismatch: native="+cei+"/"+cec+"/"+cer+" managed="+sizeof(NativeProjectileCollisionEffectsInput)+"/"+sizeof(NativeProjectileTileCandidate)+"/"+sizeof(NativeProjectileCollisionEffectsResult));
		if(trs_projectile_kill_layout(out int kc,out int ks,out int kcmd,out int kr)!=0||kc!=sizeof(NativeProjectileKillContext)||ks!=sizeof(NativeProjectileKillState)||kcmd!=sizeof(NativeProjectileKillCommand)||kr!=sizeof(NativeProjectileKillResult))throw new InvalidOperationException("Projectile Kill native layout mismatch");
		_records=new NativeProjectileRecord[Slots];_roundRecords=new NativeProjectileRecord[Slots];
		_aux=new NativeProjectileAux[Slots];_roundAux=new NativeProjectileAux[Slots];
		_generations=new int[Slots];_roundGenerations=new int[Slots];
		_keys=new int[KeyRows*Slots];_roundKeys=new int[KeyRows*Slots];
		_staticImmunity=new uint[Projectile.perIDStaticNPCImmunity.Length];_roundStaticImmunity=new uint[_staticImmunity.Length];
		_updatePlayers=new NativeProjectileUpdatePlayer[255];_roundUpdatePlayers=new NativeProjectileUpdatePlayer[255];_roundUpdateVisits=new NativeProjectileUpdateVisit[ActiveSlots];_roundUpdatePlans=new NativeProjectileUpdatePlan[ActiveSlots];
		_aiContextPlayers=new NativeProjectileAiPlayer[255];_aiContextNpcs=new NativeProjectileAiNpc[Main.maxNPCs];_aiContextPeers=new NativeProjectileAiContextPeer[1000];
		NativeProjectileUpdateRule[] rules=new NativeProjectileUpdateRule[ProjectileID.Count];for(int i=0;i<rules.Length;i++){ushort flags=0;if(Main.projPet[i])flags|=1;if(ProjectileID.Sets.FallingBlockDoesNotFallThroughPlatforms[i])flags|=2;if(ProjectileID.Sets.IsAGolfBall[i])flags|=4;if(ProjectileID.Sets.BreaksFromToyBreaker[i])flags|=8;if(ProjectileID.Sets.IsAPhaseblade[i])flags|=16;if(ProjectileID.Sets.IsDestroyedByWater[i])flags|=32;bool? wind=ProjectileID.Sets.WindPhysicsImmunity[i],plate=ProjectileID.Sets.ForcePlateDetection[i];rules[i]=new NativeProjectileUpdateRule{TrailingMode=(sbyte)ProjectileID.Sets.TrailingMode[i],WindImmunity=wind.HasValue?(sbyte)(wind.Value?1:0):(sbyte)-1,ForcePlate=plate.HasValue?(sbyte)(plate.Value?1:0):(sbyte)-1,Flags=flags};}fixed(NativeProjectileUpdateRule* pRules=rules)if(trs_projectile_update_set_rules(pRules,rules.Length)!=0)throw new InvalidOperationException("Projectile update rules rejected");
		int tileRuleCount=Math.Max(TileID.Sets.CrackedBricks.Length,TileID.Sets.BreaksToys.Length);byte[] cracked=new byte[tileRuleCount],toys=new byte[tileRuleCount];for(int i=0;i<TileID.Sets.CrackedBricks.Length;i++)cracked[i]=B(TileID.Sets.CrackedBricks[i]);for(int i=0;i<TileID.Sets.BreaksToys.Length;i++)toys[i]=B(TileID.Sets.BreaksToys[i]);fixed(byte* pCracked=cracked,pToys=toys)if(trs_projectile_collision_set_tile_rules(pCracked,pToys,tileRuleCount)!=0)throw new InvalidOperationException("Projectile collision tile rules rejected");
		byte[] saplings=new byte[TileID.Sets.CommonSapling.Length];for(int i=0;i<saplings.Length;i++)saplings[i]=B(TileID.Sets.CommonSapling[i]);fixed(byte* pSaplings=saplings)if(trs_projectile_set_sapling_rules(pSaplings,saplings.Length)!=0)throw new InvalidOperationException("Projectile sapling rules rejected");
		byte[] trunks=new byte[TileID.Sets.IsATreeTrunk.Length];for(int i=0;i<trunks.Length;i++)trunks[i]=B(TileID.Sets.IsATreeTrunk[i]);fixed(byte* pTrunks=trunks)if(trs_projectile_set_tree_trunk_rules(pTrunks,trunks.Length)!=0)throw new InvalidOperationException("Projectile tree trunk rules rejected");
		byte[] windWalls=new byte[WallID.Sets.AllowsWind.Length];for(int i=0;i<windWalls.Length;i++)windWalls[i]=B(WallID.Sets.AllowsWind[i]);fixed(byte* pWind=windWalls)if(trs_projectile_set_wall_wind_rules(pWind,windWalls.Length)!=0)throw new InvalidOperationException("Projectile wall wind rules rejected");
		ImportTileFlags();
	}

	private static NativeProjectileKillContext MakeKillContext(ref NativeProjectileRecord record)
	{
		NativeProjectileKillContext context=new NativeProjectileKillContext{MyPlayer=Main.myPlayer,NetMode=Main.netMode,DontCancelChannel=(byte)((record.Type>=0&&record.Type<ProjectileID.Count&&ProjectileID.Sets.DontCancelChannelOnKill[record.Type])?1:0),GetGoodWorld=B(Main.getGoodWorld),RocketsSkipDamageForPlayers=(byte)((record.Type>=0&&record.Type<ProjectileID.Count&&ProjectileID.Sets.RocketsSkipDamageForPlayers[record.Type])?1:0),WireToolMode=(int)WiresUI.Settings.ToolMode,ExpertMode=B(Main.expertMode),ProjectileIsPet=(byte)((record.Type>=0&&record.Type<Main.projPet.Length&&Main.projPet[record.Type])?1:0),GameUpdateCount=Main.GameUpdateCount,ItemIdCount=ItemID.Count,RemixWorld=B(Main.remixWorld),MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,LetProjectilesAimAtTargetDummies=B(Terraria.Testing.DebugOptions.LetProjectilesAimAtTargetDummies),ScreenPositionX=Main.screenPosition.X,ScreenPositionY=Main.screenPosition.Y,MouseX=Main.mouseX,MouseY=Main.mouseY,ScreenHeight=Main.screenHeight,ProjectileUpdateLoopIndex=Main.ProjectileUpdateLoopIndex,NextProjectileSlot=record.Type==639?Projectile.GetNextSlot():0};
		if(Main.netMode!=2&&Main.myPlayer>=0&&Main.myPlayer<Main.player.Length)
		{
			Player player=Main.player[Main.myPlayer];if(player!=null){context.LocalPlayerActive=(byte)(player.active?1:0);context.LocalPlayerDead=(byte)(player.dead?1:0);context.LocalPlayerCreativeGodMode=(byte)(player.creativeGodMode?1:0);context.LocalPlayerCenterX=player.Center.X;context.LocalPlayerCenterY=player.Center.Y;Rectangle rect=player.getRect();context.LocalPlayerRectValid=1;context.LocalPlayerRectX=rect.X;context.LocalPlayerRectY=rect.Y;context.LocalPlayerRectWidth=rect.Width;context.LocalPlayerRectHeight=rect.Height;}
		}
		if(record.Owner>=0&&record.Owner<Main.player.Length&&Main.player[record.Owner]!=null){context.OwnerPlayerValid=1;context.OwnerPlayerCenterX=Main.player[record.Owner].Center.X;context.OwnerPlayerCenterY=Main.player[record.Owner].Center.Y;context.OwnerSetApprenticeT3=(byte)(Main.player[record.Owner].setApprenticeT3?1:0);context.OwnerMountAbilityActive=(byte)(Main.player[record.Owner].mount.AbilityActive?1:0);context.OwnerGravityDirection=Main.player[record.Owner].gravDir;}
		return context;
	}

	private static AcornProbe ProbeAcorn(Projectile projectile)
	{
		Point point=projectile.Center.ToTileCoordinates();if(!WorldGen.InWorld(point.X,point.Y,5))return default(AcornProbe);
		for(int i=0;i<2;i++)
		{
			Point ground=new Point(point.X,point.Y+i);Tile tile=Main.tile[ground.X,ground.Y];if(tile==null||!tile.active()||!tile.nactive()||tile.topSlope()||tile.halfBrick())continue;
			Tile above=Main.tile[ground.X,ground.Y-1];if(above==null||(above.active()&&above.type>=0&&!Main.tileCut[above.type])||!WorldGen.CanCutTile(ground.X,ground.Y-1,TileCuttingContext.TilePlacement))continue;
			Tile upper=Main.tile[ground.X,ground.Y-2];if(upper!=null&&(!upper.active()||upper.type<0||Main.tileCut[upper.type])&&WorldGen.CanCutTile(ground.X,ground.Y-2,TileCuttingContext.TilePlacement))
				switch(tile.type){case 2:case 23:case 53:case 60:case 109:case 112:case 116:case 147:case 199:case 234:case 477:case 492:case 633:case 661:case 662:return new AcornProbe{CanPlant=1,X=ground.X,Y=ground.Y-1};}
		}
		return default(AcornProbe);
	}

	private static bool SyncFromManaged(long tick,string operation)
	{
		Ensure();PackManaged();
		fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
			if(trs_projectile_import_all(r,a,g,k,Slots)!=0){Fail(tick,operation+" import failed");return false;}
		return true;
	}

	private static void CompareStore(long tick,string operation)
	{
		PackManaged();ExportRoundTrip(tick,operation+" export");
		for(int i=0;i<Slots;i++)if(!RecordEqual(ref _records[i],ref _roundRecords[i])||!AuxEqual(ref _aux[i],ref _roundAux[i])){Fail(tick,operation+" slot "+i+" differs recordByte="+FirstRecordDifference(ref _records[i],ref _roundRecords[i])+" auxByte="+FirstAuxDifference(ref _aux[i],ref _roundAux[i]));return;}
		for(int i=0;i<Slots;i++)if(_generations[i]!=_roundGenerations[i]){Fail(tick,operation+" generation "+i+" differs");return;}
		for(int i=0;i<_keys.Length;i++)if(_keys[i]!=_roundKeys[i]){Fail(tick,operation+" key map "+i+" differs");return;}
	}

	internal static void SnapshotTick(long tick)
	{
		if(!On)return;Ensure();PackManaged();PackUpdateSnapshot();
		fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
			if(trs_projectile_import_all(r,a,g,k,Slots)!=0){Fail(tick,"import failed");return;}
		fixed(uint* s=_staticImmunity)if(trs_projectile_import_static_immunity(s,_staticImmunity.Length)!=0){Fail(tick,"static immunity import failed");return;}
		fixed(NativeProjectileUpdateSnapshot* u=&_updateSnapshot)fixed(NativeProjectileUpdatePlayer* p=_updatePlayers)
			if(trs_projectile_update_import(u,p,_updatePlayers.Length)!=0){Fail(tick,"update snapshot import failed");return;}
		fixed(NativeProjectileRecord* r=_roundRecords)fixed(NativeProjectileAux* a=_roundAux)fixed(int* g=_roundGenerations)fixed(int* k=_roundKeys)
			if(trs_projectile_export_all(r,a,g,k,Slots)!=0){Fail(tick,"export failed");return;}
		_ticks++;
		for(int i=0;i<Slots;i++){_slots++;if(!RecordEqual(ref _records[i],ref _roundRecords[i])||!AuxEqual(ref _aux[i],ref _roundAux[i])){Fail(tick,"slot "+i+" differs after native round trip");break;}}
		for(int i=0;i<Slots;i++)if(_generations[i]!=_roundGenerations[i]){Fail(tick,"generation "+i+" differs");break;}
		for(int i=0;i<_keys.Length;i++)if(_keys[i]!=_roundKeys[i]){Fail(tick,"key map "+i+" differs");break;}
		fixed(uint* s=_roundStaticImmunity)
		{
			int status=trs_projectile_export_static_immunity(s,_roundStaticImmunity.Length,out int required);
			if(status!=0||required!=_staticImmunity.Length)Fail(tick,"static immunity export status="+status+" required="+required);
		}
		for(int i=0;i<_staticImmunity.Length;i++)if(_staticImmunity[i]!=_roundStaticImmunity[i]){Fail(tick,"static immunity "+i+" differs");break;}
		fixed(NativeProjectileUpdatePlayer* p=_roundUpdatePlayers)
		{
			int status=trs_projectile_update_export(out _roundUpdateSnapshot,p,_roundUpdatePlayers.Length,out int required);
			if(status!=0||required!=_updatePlayers.Length)Fail(tick,"update snapshot export status="+status+" required="+required);
		}
		if(!UpdateSnapshotEqual(ref _updateSnapshot,ref _roundUpdateSnapshot))Fail(tick,"update snapshot differs after native round trip");
		for(int i=0;i<_updatePlayers.Length;i++)if(!UpdatePlayerEqual(ref _updatePlayers[i],ref _roundUpdatePlayers[i])){Fail(tick,"update player "+i+" differs after native round trip");break;}
		fixed(NativeProjectileUpdateVisit* visits=_roundUpdateVisits)
		{
			int status=trs_projectile_update_iteration(visits,_roundUpdateVisits.Length,out int required);
			if(status!=0||required!=ActiveSlots)Fail(tick,"update iteration status="+status+" required="+required);
			else
			{
				_updateIterationCalls++;
				for(int i=0;i<ActiveSlots;i++)
				{
					NativeProjectileUpdateVisit visit=_roundUpdateVisits[i];
					if(visit.Slot!=i||visit.Present!=_records[i].Present||visit.Active!=_records[i].Active||visit.WhoAmI!=_records[i].WhoAmI){Fail(tick,"update iteration slot "+i+" differs visit="+visit.Slot+" present="+visit.Present+" active="+visit.Active+" whoAmI="+visit.WhoAmI);break;}
				}
			}
		}
		fixed(NativeProjectileUpdatePlan* plans=_roundUpdatePlans)
		{
			int status=trs_projectile_update_plan(plans,_roundUpdatePlans.Length,out int required);
			if(status!=0||required!=ActiveSlots)Fail(tick,"update plan status="+status+" required="+required);
			else
			{
				_updatePlanCalls++;
				for(int i=0;i<ActiveSlots;i++)
				{
					NativeProjectileUpdatePlan expected=ExpectedUpdatePlan(i,ref _records[i]);NativeProjectileUpdatePlan actual=_roundUpdatePlans[i];
					if(actual.Disposition!=3)_updateEarlyReturns++;_updatePlannedSteps+=actual.StepCount;_updateDelayedSteps+=actual.DelayedSteps;
					if(actual.Slot!=expected.Slot||actual.Disposition!=expected.Disposition||actual.InitialExtraUpdates!=expected.InitialExtraUpdates||actual.StepCount!=expected.StepCount||actual.FirstNumUpdates!=expected.FirstNumUpdates||actual.FinalNumUpdates!=expected.FinalNumUpdates||actual.DelayedSteps!=expected.DelayedSteps||FloatBits(actual.FinalAi1)!=FloatBits(expected.FinalAi1)){Fail(tick,"update plan slot "+i+" differs disposition="+actual.Disposition+" steps="+actual.StepCount+" first="+actual.FirstNumUpdates+" final="+actual.FinalNumUpdates+" delayed="+actual.DelayedSteps);break;}
				}
			}
		}
		LifecycleChecks(tick);
	}

	internal static void Update(Projectile projectile,int slot,Action<int> reference)
	{
		// The production native path enters once at Main.UpdateWorld_Projectiles. Calls that reach
		// this adapter are the managed fallback/reference path and must not cross the ABI per slot.
		reference(slot);
	}

	/// Executes the fixed 0..999 walk through one resumable native scheduler boundary. It returns
	/// false until isolated ABI-24 authority is explicitly enabled, allowing Main to run its exact
	/// original try/catch loop as the safe fallback.
	internal static bool UpdateAll()
	{
		if(!Live&&Environment.GetEnvironmentVariable("PROJECTILE_ABI24_EXPERIMENTAL")!="1")return false;
		RunBatchScheduler();_schedulerCalls++;_schedulerAuthoritativeCalls++;return true;
	}

	/// The production slot walk over Main.projectile, shared by UpdateAll and the plan-51 laboratory update sweep.
	private static void RunBatchScheduler()
	{
		Ensure();if(_batchSchedulerInputs==null)_batchSchedulerInputs=new NativeProjectileSchedulerInput[ActiveSlots];if(_batchSchedulerStateMemory==IntPtr.Zero)_batchSchedulerStateMemory=Marshal.AllocHGlobal(sizeof(NativeProjectileBatchSchedulerState)*2);if(_schedulerPlayers==null){_schedulerPlayers=new byte[255];_schedulerSections=new byte[255];}
		NativeProjectileBatchSchedulerState* state=(NativeProjectileBatchSchedulerState*)_batchSchedulerStateMemory,output=state+1;int status,activeSlot=-1,steps=0;NativeProjectileKillCommand command;
		fixed(NativeProjectileRecord* records=_records)fixed(NativeProjectileAux* aux=_aux)fixed(NativeProjectileSchedulerInput* inputs=_batchSchedulerInputs)
		{
			for(int i=0;i<ActiveSlots;i++){Pack(Main.projectile[i],ref _records[i],ref _aux[i]);_batchSchedulerInputs[i]=SchedulerInput(Main.projectile[i],i);}
			fixed(byte* initialPlayers=_schedulerPlayers,initialSections=_schedulerSections)status=trs_projectile_batch_scheduler_start(records,aux,inputs,ActiveSlots,initialPlayers,initialSections,255,state,out command);
			while(status==0&&command.Kind!=0&&command.Kind!=299&&steps++<200000)
			{
				int slot=command.Kind==298?command.Ints[0]:state->Slot;
				if(slot<0||slot>=ActiveSlots)throw new InvalidOperationException("ABI-24 batch scheduler returned invalid slot="+slot+" command="+command.Kind);
				if(activeSlot>=0&&activeSlot!=slot){NativeProjectileRecord committed=records[activeSlot];NativeProjectileAux committedAux=aux[activeSlot];Apply(Main.projectile[activeSlot],ref committed,ref committedAux);}
				activeSlot=slot;Projectile projectile=Main.projectile[slot];NativeProjectileSchedulerHostResult result=default;
				if(command.Kind==298){Pack(projectile,ref records[slot],ref aux[slot]);_batchSchedulerInputs[slot]=SchedulerInput(projectile,slot);result.HasProjectileDelta=1;result.Record=records[slot];result.Aux=aux[slot];}
				else{NativeProjectileSchedulerState inner=state->Scheduler;result=ExecuteSchedulerCommand(projectile,&inner,ref command);_schedulerCommands++;_schedulerCommandKinds|=command.Kind>=200&&command.Kind<=207?1<<((int)command.Kind-200):1<<8;for(int i=slot+1;i<ActiveSlots;i++){Pack(Main.projectile[i],ref _records[i],ref _aux[i]);_batchSchedulerInputs[i]=SchedulerInput(Main.projectile[i],i);}}
				bool entities=SchedulerNeedsD3(projectile);PackSchedulerContext(projectile,entities);
				fixed(NativeProjectileCollisionNpc* npcs=_schedulerNpcs)fixed(NativeProjectileCollisionPeer* peers=_schedulerPeers)fixed(byte* players=_schedulerPlayers,sections=_schedulerSections)
					status=trs_projectile_batch_scheduler_resume(state,&result,records,aux,inputs,ActiveSlots,npcs,entities?_schedulerNpcs.Length:0,peers,entities?_schedulerPeers.Length:0,players,sections,255,output,out command);
				NativeProjectileBatchSchedulerState* swap=state;state=output;output=swap;
			}
			if(activeSlot>=0){NativeProjectileRecord committed=records[activeSlot];NativeProjectileAux committedAux=aux[activeSlot];Apply(Main.projectile[activeSlot],ref committed,ref committedAux);}
		}
		if(status!=0||command.Kind==299||command.Kind!=0||state->Complete==0)throw new InvalidOperationException("ABI-24 batch scheduler failed slot="+state->Slot+" status="+status+" command="+command.Kind+" steps="+steps);
	}

	private static NativeProjectileSchedulerInput SchedulerInput(Projectile projectile,int slot)
	{
		int type=projectile.type,owner=projectile.owner;Player player=owner>=0&&owner<Main.player.Length?Main.player[owner]:null;
		bool? wind=type>=0&&type<ProjectileID.Count?ProjectileID.Sets.WindPhysicsImmunity[type]:null,plate=type>=0&&type<ProjectileID.Count?ProjectileID.Sets.ForcePlateDetection[type]:null;
		float cx=projectile.position.X+projectile.width*0.5f,cy=projectile.position.Y+projectile.height*0.5f;int tx=(int)cx/16,ty=(int)cy/16;Tile center=tx>=0&&tx<Main.maxTilesX&&ty>=0&&ty<Main.maxTilesY?Main.tile[tx,ty]:null;
		NativeProjectileSchedulerInput input=default;
		input.Common=new NativeProjectileUpdateCommonInput{WhoAmI=slot,MyPlayer=Main.myPlayer,MaxNpcs=Main.maxNPCs,LeftWorld=Main.leftWorld,RightWorld=Main.rightWorld,TopWorld=Main.topWorld,BottomWorld=Main.bottomWorld,WorldSurface=Main.worldSurface,WindSpeedCurrent=Main.windSpeedCurrent,WindPhysicsStrength=Main.windPhysicsStrength,WindPhysics=B(Main.windPhysics),WindImmunity=wind.HasValue?(sbyte)(wind.Value?1:0):(sbyte)-1,IsGolfBall=B(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.IsAGolfBall[type]),CenterTilePresent=B(center!=null),CenterTileWall=center==null?(ushort)0:center.wall,OwnerValid=B(player!=null),OwnerActive=B(player!=null&&player.active),OwnerDead=B(player!=null&&player.dead),OwnerCenterX=player==null?0f:player.Center.X,OwnerCenterY=player==null?0f:player.Center.Y,OwnerMinionDamage=player==null?0f:player.minionDamage,OwnerNumMinions=player==null?0:player.numMinions,OwnerSlotsMinions=player==null?0f:player.slotsMinions,OwnerMaxMinions=player==null?0:player.maxMinions};
		input.Trail=new NativeProjectileUpdateTrailInput{Mode=type>=0&&type<ProjectileID.Count?ProjectileID.Sets.TrailingMode[type]:-1,OwnerDeltaX=player==null?0f:player.position.X-player.oldPosition.X,OwnerDeltaY=player==null?0f:player.position.Y-player.oldPosition.Y};
		input.MovementSetup=new NativeProjectileMovementSetupInput{ProjectileIsPet=B(type>=0&&type<Main.projPet.Length&&Main.projPet[type]),FallingBlockNoPlatformFall=B(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.FallingBlockDoesNotFallThroughPlatforms[type]),ForcePlateDetection=plate.HasValue?(sbyte)(plate.Value?1:0):(sbyte)-1,IsPhaseblade=B(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[type]),OwnerBottomY=player==null?0f:player.position.Y+player.height};
		input.Movement=new NativeProjectileMovementCoreInput{MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY};
		Vector2 ownerCenter=projectile.owner>=0&&projectile.owner<Main.player.Length?Main.player[projectile.owner].Center:Vector2.Zero;input.Response=new NativeProjectileCollisionResponseInput{MyPlayer=Main.myPlayer,NetMode=Main.netMode,CorrectSlopeCollision=B(projectile.correctSlopeCollision),StartPositionDelay=type==290?3:type==294?9:0,OwnerCenterX=ownerCenter.X,OwnerCenterY=ownerCenter.Y};
		int closest=Player.FindClosest(projectile.position,projectile.width,projectile.height);Player closestPlayer=closest>=0&&closest<Main.player.Length?Main.player[closest]:null;
		input.D3=new NativeProjectileCollisionD3Input{MyPlayer=Main.myPlayer,NetMode=Main.netMode,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,Phaseblade=input.MovementSetup.IsPhaseblade,ClosestPlayerX=closestPlayer==null?cx:closestPlayer.Center.X,ClosestPlayerY=closestPlayer==null?cy:closestPlayer.Center.Y,ClosestPlayerVelocityX=closestPlayer==null?0f:closestPlayer.velocity.X,ClosestPlayerVelocityY=closestPlayer==null?0f:closestPlayer.velocity.Y,MaxViewWidth=Main.screenWidth,MaxViewHeight=Main.screenHeight};
		if(type==1047&&RainbowTreasureMethod!=null&&closestPlayer!=null){Rectangle area=Utils.CenteredRectangle(closestPlayer.Center,Main.MaxWorldViewSize.ToVector2());area.X/=16;area.Y/=16;area.Width/=16;area.Height/=16;object[] args={area,default(Point)};if((bool)RainbowTreasureMethod.Invoke(projectile,args)){Point point=(Point)args[1];input.D3.TreasureValid=1;input.D3.TreasureX=point.X;input.D3.TreasureY=point.Y;}}
		input.Network=new NativeProjectileNetworkInput{MyPlayer=Main.myPlayer,NetMode=Main.netMode};
		input.DestroyedByWater=B(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.IsDestroyedByWater[type]);input.IsDd2Turret=B(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.IsADD2Turret[type]);input.Dd2Ongoing=B(DD2Event.Ongoing);
		return input;
	}

	private static bool SchedulerNeedsD3(Projectile projectile)
	{
		int type=projectile.type;return (type>=121&&type<=126)||type==225||type==261||type==285||type==301||type==383||type==477||type==597||type==601||type==727||type==928||type==1047||type==1088||projectile.aiStyle==15||(type>=0&&type<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[type]);
	}

	private static void PackSchedulerContext(Projectile projectile,bool includeEntities)
	{
		if(_schedulerNpcs==null)_schedulerNpcs=new NativeProjectileCollisionNpc[Main.maxNPCs];if(_schedulerPeers==null)_schedulerPeers=new NativeProjectileCollisionPeer[Main.projectile.Length];if(_schedulerPlayers==null){_schedulerPlayers=new byte[255];_schedulerSections=new byte[255];}
		if(includeEntities){for(int i=0;i<_schedulerNpcs.Length;i++){NPC npc=Main.npc[i];_schedulerNpcs[i]=new NativeProjectileCollisionNpc{Active=B(npc!=null&&npc.active),Chaseable=B(npc!=null&&npc.CanBeChasedBy(projectile)),Index=i,PositionX=npc==null?0f:npc.position.X,PositionY=npc==null?0f:npc.position.Y,Width=npc==null?0:npc.width,Height=npc==null?0:npc.height,VelocityX=npc==null?0f:npc.velocity.X,VelocityY=npc==null?0f:npc.velocity.Y};}for(int i=0;i<_schedulerPeers.Length;i++){Projectile peer=Main.projectile[i];_schedulerPeers[i]=new NativeProjectileCollisionPeer{Active=B(peer!=null&&peer.active),Index=i,Owner=peer==null?255:peer.owner,Type=peer==null?0:peer.type,TimeLeft=peer==null?0:peer.timeLeft,PositionX=peer==null?0f:peer.position.X,PositionY=peer==null?0f:peer.position.Y,Width=peer==null?0:peer.width,Height=peer==null?0:peer.height};}}
		Point section=projectile.NetSectionCoordinates;for(int i=0;i<255;i++){Player player=i<Main.player.Length?Main.player[i]:null;_schedulerPlayers[i]=B(player!=null&&player.active);_schedulerSections[i]=B(Main.netMode==2&&i<Netplay.Clients.Length&&Netplay.Clients[i]!=null&&Netplay.Clients[i].IsSectionActive(section));}
	}

	private static void RunNativeUpdate(Projectile projectile,int slot)
	{
		Ensure();bool entitiesPacked=SchedulerNeedsD3(projectile);PackSchedulerContext(projectile,entitiesPacked);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);NativeProjectileSchedulerInput input=SchedulerInput(projectile,slot);
		if(_schedulerStateMemory==IntPtr.Zero)_schedulerStateMemory=Marshal.AllocHGlobal(sizeof(NativeProjectileSchedulerState)*2);
		NativeProjectileSchedulerState* state=(NativeProjectileSchedulerState*)_schedulerStateMemory,output=state+1;
		fixed(NativeProjectileCollisionNpc* npcs=_schedulerNpcs)fixed(NativeProjectileCollisionPeer* peers=_schedulerPeers)fixed(byte* players=_schedulerPlayers,sections=_schedulerSections){int npcCount=entitiesPacked?_schedulerNpcs.Length:0,peerCount=entitiesPacked?_schedulerPeers.Length:0;int status=trs_projectile_scheduler_start(&record,&aux,&input,npcs,npcCount,peers,peerCount,players,sections,255,state,out NativeProjectileKillCommand command);int steps=0;while(status==0&&command.Kind!=0&&command.Kind!=299&&steps++<4096){NativeProjectileSchedulerHostResult result=ExecuteSchedulerCommand(projectile,state,ref command);if(!entitiesPacked&&SchedulerNeedsD3(projectile)){PackSchedulerContext(projectile,true);entitiesPacked=true;npcCount=_schedulerNpcs.Length;peerCount=_schedulerPeers.Length;}status=trs_projectile_scheduler_resume(state,&result,npcs,npcCount,peers,peerCount,players,sections,255,output,out command);NativeProjectileSchedulerState* swap=state;state=output;output=swap;}if(status!=0||command.Kind==299||command.Kind!=0)throw new InvalidOperationException("ABI-24 projectile scheduler failed slot="+slot+" status="+status+" command="+command.Kind+" steps="+steps);NativeProjectileRecord finalRecord=state->Record;NativeProjectileAux finalAux=state->Aux;Apply(projectile,ref finalRecord,ref finalAux);}
	}

	private static NativeProjectileSchedulerHostResult ExecuteSchedulerCommand(Projectile projectile,NativeProjectileSchedulerState* state,ref NativeProjectileKillCommand command)
	{
		NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord record=state->Record;NativeProjectileAux aux=state->Aux;if(_updateBoundaryNativeArmed&&(command.Kind==200||command.Kind==201||command.Kind==203||command.Kind==100))_updateBoundaryNative.Add(new UpdateBoundary{Kind=command.Kind==100?203:(int)command.Kind,Record=record,Aux=aux});Apply(projectile,ref record,ref aux);
		try
		{
			switch(command.Kind)
			{
			case 200: ExecuteSchedulerAi(projectile);break;
			case 201: projectile.__PortDiagDamage();break;
			case 202: ExecuteSchedulerComponent(projectile,state,command.Ints[0],command.Ints[1]);break;
			case 203: projectile.Kill();break;
			case 204: NetMessage.SendData(27,command.Ints[0],-1,null,command.Ints[1]);break;
			case 205: projectile.__PortDiagPreAI();break;
			case 206: projectile.__PortDiagPostMovement();break;
			case 207: projectile.__PortDiagPostDamage();break;
			case 100: projectile.Kill();break;
			case 101:
				if(command.Ints[0]==300&&command.Ints[1]==300)Collision.HitTilesInACircle(new Vector2(command.Floats[0],command.Floats[1]),new Vector2(command.Floats[2],command.Floats[3]),300,300);
				else Collision.HitTiles(new Vector2(command.Floats[0],command.Floats[1]),new Vector2(command.Floats[2],command.Floats[3]),(int)command.Floats[4],(int)command.Floats[5]);
				break;
			case 102: ExecuteSchedulerSound(ref command);break;
			case 103: result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);break;
			case 104: result.FloatValue=Main.rand.NextFloat();break;
			case 105: Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2]);break;
			case 106: PortalHelper.TryPlacingPortal(projectile,new Vector2(command.Floats[0],command.Floats[1]),new Vector2(command.Floats[2],command.Floats[3]));break;
			case 107: if(!projectile.__PortDiagD3Presentation(command.Ints[0]))ExecutePhasebladePresentation(projectile);break;
			case 108: projectile.__PortDiagImpactExplosion(command.Floats[2],command.Floats[3]);break;
			case 109: result.BoolValue=B(ProbeAcorn(projectile).CanPlant!=0);break;
			case 110: if(command.Ints[0]>=0&&command.Ints[0]<Main.projectile.Length)Main.projectile[command.Ints[0]].timeLeft=command.Ints[1];break;
			case 111: projectile.__PortDiagEarthExplosion();break;
			case 112: Terraria.Chat.ChatHelper.BroadcastChatMessage(Terraria.Localization.NetworkText.FromKey("Game.BallBounceResult",Terraria.Localization.NetworkText.FromKey(Lang.GetProjectileName(command.Ints[0]).Key),command.Floats[0]),Terraria.Chat.ChatColors.ServerMessage);break;
			case 113: NPC.ReleaseNPC((int)command.Floats[0],(int)command.Floats[1],614,command.Ints[1],command.Ints[0]);break;
			case 114: ExecuteCollisionParticle(ref command);break;
			case 115: ExecuteCollisionPresentation(projectile);break;
			case 116: ExecuteCollisionTileCandidate(projectile,command.Ints[0],command.Ints[1],command.Ints[2]);break;
			case 117: Collision.SwitchTiles(projectile,new Vector2(command.Floats[0],command.Floats[1]),command.Ints[0],command.Ints[1],new Vector2(command.Floats[2],command.Floats[3]),4);break;
			default: throw new NotSupportedException("ABI-24 host command "+command.Kind+" is not implemented");
			}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;
		}
		catch(Exception exception){result.Status=-90;Console.Error.WriteLine("[projectile abi24] host command "+command.Kind+" failed: "+exception.Message);}
		return result;
	}

	// The one routing decision for a scheduler AI command: 0 managed AI, 1 context pump, 2 simple pump, 3 detached pure AI,
	// 4 and 5 the style 145 and 192 pumps. Production dispatch and the plan-51 laboratory kill sweep both read it.
	internal static int SchedulerAiRoute(int aiStyle)
	{
		if(aiStyle==145)return 4;
		if(aiStyle==192)return 5;
		if(aiStyle==5)return 1; // P25-AI-005 admission (phases A-D)
		if(aiStyle==6)return 2; // P25-AI-006 admission
		if(aiStyle==7)return 1; // P25-AI-007 admission
		if(aiStyle==39)return 1; // P25-AI-039 admission
		if(aiStyle==160)return 1; // P25-AI-160 admission
		if(aiStyle==156)return 1; // P25-AI-156 admission
		if(aiStyle==35)return 1; // P25-AI-035 admission
		if(aiStyle==79)return 1; // P25-AI-079 admission
		if(aiStyle==163)return 1; // P25-AI-163 admission
		if(aiStyle==150)return 1; // P25-AI-150 (port first, validate later)
		if(aiStyle==169)return 1; // P25-AI-169 (port first, validate later)
		if(aiStyle==206)return 1; // P25-AI-206 (port first, validate later)
		if(aiStyle==142)return 1; // P25-AI-142 (port first, validate later)
		if(aiStyle==197)return 1; // P25-AI-197 (port first, validate later)
		if(aiStyle==177)return 1; // P25-AI-177 (port first, validate later)
		if(aiStyle==100)return 1; // P25-AI-100 (port first, validate later)
		if(aiStyle==118)return 1; // P25-AI-118 (port first, validate later)
		if(aiStyle==155)return 1; // P25-AI-155 (port first, validate later)
		if(aiStyle==158)return 1; // P25-AI-158 (port first, validate later)
		if(aiStyle==29)return 1; // P25-AI-029 (port first, validate later)
		if(aiStyle==117)return 1; // P25-AI-117 (port first, validate later)
		if(aiStyle==140)return 1; // P25-AI-140 (port first, validate later)
		if(aiStyle==61)return 1; // P25-AI-061 (port first, validate later)
		if(aiStyle==147)return 1; // P25-AI-147 (port first, validate later)
		if(aiStyle==19)return 1; // P25-AI-019 (port first, validate later)
		if(aiStyle==81)return 1; // P25-AI-081 (port first, validate later)
		if(aiStyle==102)return 1; // P25-AI-102 (port first, validate later)
		if(aiStyle==53)return 1; // P25-AI-053 (port first, validate later)
		if(aiStyle==9)return 1; // P25-AI-009 (port first, validate later)
		if(aiStyle==45)return 1; // P25-AI-045 (port first, validate later)
		if(aiStyle==112)return 1; // P25-AI-112 (port first, validate later)
		if(aiStyle==22)return 1; // P25-AI-022 (port first, validate later)
		if(aiStyle==190)return 1; // P25-AI-190 (port first, validate later)
		if(aiStyle==121)return 1; // P25-AI-121 (port first, validate later)
		if(aiStyle==10)return 1; // P25-AI-010 (port first, validate later)
		if(aiStyle==92)return 1; // P25-AI-092 (port first, validate later)
		if(aiStyle==144)return 1; // P25-AI-144 (port first, validate later)
		if(aiStyle==88)return 1; // P25-AI-088 (port first, validate later)
		if(aiStyle==120)return 1; // P25-AI-120 (port first, validate later)
		if(aiStyle==204)return 1; // P25-AI-204 (port first, validate later)
		if(aiStyle==113)return 1; // P25-AI-113 (port first, validate later)
		if(aiStyle==108)return 1; // P25-AI-108 (port first, validate later)
		if(aiStyle==60)return 1; // P25-AI-060 (port first, validate later)
		if(aiStyle==99)return 1; // P25-AI-099 (port first, validate later)
		if(aiStyle==84)return 1; // P25-AI-084 (port first, validate later)
		if(aiStyle==205)return 1; // P25-AI-205 (port first, validate later)
		if(aiStyle==25)return 1; // P25-AI-025 (port first, validate later)
		if(aiStyle==125)return 1;
		if(aiStyle==126)return 1;
		if(aiStyle==13)return 1;
		if(aiStyle==27)return 1;
		if(aiStyle==28)return 1;
		if(aiStyle==90)return 1;
		if(aiStyle==89)return 1;
		if(aiStyle==64)return 1;
		if(aiStyle==149)return 1;
		if(aiStyle==138)return 1;
		if(aiStyle==134)return 1;
		if(aiStyle==130)return 1;
		if(aiStyle==123)return 1;
		if(aiStyle==137)return 1;
		if(aiStyle==191)return 1;
		if(aiStyle==208)return 1;
		if(aiStyle==198)return 1;
		if(aiStyle==195)return 1;
		if(aiStyle==203)return 1;
		if(aiStyle==32)return 1;
		if(aiStyle==54)return 1;
		if(aiStyle==12)return 1;
		if(aiStyle==8)return 1;
		if(aiStyle==4)return 1;
		if(aiStyle==2)return 1;
		// Style 11 runs on the context pump: Rust implements it only there (projectile_ai11_advance), and the simple pump answers -4.
		if(aiStyle==11)return 1;
		if(aiStyle==170)return 2;
		if(aiStyle==196)return 1;
		if(aiStyle==161||aiStyle==182)return 1;
		if(aiStyle==51||aiStyle==47||aiStyle==52||aiStyle==55||aiStyle==59||aiStyle==65||aiStyle==69||aiStyle==70||aiStyle==73||aiStyle==76||aiStyle==80||aiStyle==82||aiStyle==83||aiStyle==85||aiStyle==87||aiStyle==114||aiStyle==119||aiStyle==122)return 1;
		if(aiStyle==17||aiStyle==18||aiStyle==20||aiStyle==36||aiStyle==42||aiStyle==63||aiStyle==71||aiStyle==93||aiStyle==97||aiStyle==101||aiStyle==105||aiStyle==107||aiStyle==109||aiStyle==110||aiStyle==111||aiStyle==127||aiStyle==128||aiStyle==129||aiStyle==132||aiStyle==133||aiStyle==136||aiStyle==148||aiStyle==152||aiStyle==154||aiStyle==157||aiStyle==171||aiStyle==164||aiStyle==174||aiStyle==175||aiStyle==176||aiStyle==180||aiStyle==185||aiStyle==200)return 1;
		if(aiStyle==21||aiStyle==23||aiStyle==24||aiStyle==30||aiStyle==31||aiStyle==33||aiStyle==34||aiStyle==37||aiStyle==38||aiStyle==40||aiStyle==41||aiStyle==43||aiStyle==44||aiStyle==46||aiStyle==48||aiStyle==49||aiStyle==50||aiStyle==57||aiStyle==68||aiStyle==72||aiStyle==74||aiStyle==77||aiStyle==78||aiStyle==86||aiStyle==91||aiStyle==94||aiStyle==96||aiStyle==98||aiStyle==103||aiStyle==104||aiStyle==106||aiStyle==115||aiStyle==116||aiStyle==131||aiStyle==135||aiStyle==139||aiStyle==141||aiStyle==143||aiStyle==151||aiStyle==153||aiStyle==159||aiStyle==162||aiStyle==166||aiStyle==167||aiStyle==168||aiStyle==172||aiStyle==178||aiStyle==179||aiStyle==181||aiStyle==184||aiStyle==186||aiStyle==187||aiStyle==188||aiStyle==189||aiStyle==193||aiStyle==194||aiStyle==199||aiStyle==201||aiStyle==202||aiStyle==209||aiStyle==210)return 2;
		if(aiStyle!=56&&aiStyle!=58&&aiStyle!=95&&aiStyle!=146&&aiStyle!=173&&aiStyle!=183&&aiStyle!=207)return 0;
		return 3;
	}

	private static void ExecuteSchedulerAi(Projectile projectile)
	{
		switch(SchedulerAiRoute(projectile.aiStyle)){case 4:ExecuteSchedulerStyle145Ai(projectile);return;case 5:ExecuteSchedulerStyle192Ai(projectile);return;case 1:ExecuteSchedulerContextAi(projectile);return;case 2:ExecuteSchedulerSimpleAi(projectile);return;case 0:projectile.__PortDiagAI();return;}
		NativeProjectileRecord before=default;NativeProjectileAux aux=default;Pack(projectile,ref before,ref aux);
		int frames=projectile.type>=0&&projectile.type<Main.projFrames.Length?Main.projFrames[projectile.type]:0;int status=trs_projectile_ai_pure_detached(&before,frames,out NativeProjectileRecord after);
		if(status!=0)throw new InvalidOperationException("ABI-25 pure AI failed style="+projectile.aiStyle+" status="+status);
		Apply(projectile,ref after,ref aux);
	}

	private static void ExecuteSchedulerStyle145Ai(Projectile projectile)
	{
		PackAiContext(projectile);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);NativeProjectileAiContextInput input=BuildContextAiInput(projectile.type>=0&&projectile.type<Main.projFrames.Length?Main.projFrames[projectile.type]:0);
		fixed(NativeProjectileAiPlayer* players=_aiContextPlayers)fixed(NativeProjectileAiNpc* npcs=_aiContextNpcs)fixed(NativeProjectileAiContextPeer* peers=_aiContextPeers){int status=trs_projectile_ai_context_start(&record,&aux,&input,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);int steps=0;while(status==0&&command.Kind!=0&&steps++<16){NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);if(command.Kind==2)projectile.Kill();else if(command.Kind==3&&command.Ints[0]==475)ExecuteStyle111Presentation(projectile,command.Floats[0],command.Floats[1]);else throw new NotSupportedException("ABI-25 style 145 command "+command.Kind);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;status=trs_projectile_ai_context_resume(&state,&result,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState output,out command);state=output;}if(status!=0||command.Kind!=0)throw new InvalidOperationException("ABI-25 style 145 failed status="+status+" command="+command.Kind);NativeProjectileRecord final=state.Record;NativeProjectileAux finalAux=state.Aux;Apply(projectile,ref final,ref finalAux);}
	}

	private static void ExecuteSchedulerStyle192Ai(Projectile projectile)
	{
		PackAiContext(projectile);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);NativeProjectileAiContextInput input=BuildContextAiInput(projectile.type>=0&&projectile.type<Main.projFrames.Length?Main.projFrames[projectile.type]:0);
		fixed(NativeProjectileAiPlayer* players=_aiContextPlayers)fixed(NativeProjectileAiNpc* npcs=_aiContextNpcs)fixed(NativeProjectileAiContextPeer* peers=_aiContextPeers){int status=trs_projectile_ai_context_start(&record,&aux,&input,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);int steps=0;while(status==0&&command.Kind!=0&&steps++<16){NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);if(command.Kind==2)projectile.Kill();else if(command.Kind==3&&command.Ints[0]==475)ExecuteStyle111Presentation(projectile,command.Floats[0],command.Floats[1]);else if(command.Kind==24){int item=Item.NewItem(new EntitySource_Gift(projectile),new Vector2(command.Floats[0],command.Floats[1]),command.Ints[0]);Main.item[item].velocity=Vector2.Zero;}else throw new NotSupportedException("ABI-25 style 192 command "+command.Kind);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;status=trs_projectile_ai_context_resume(&state,&result,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState output,out command);state=output;}if(status!=0||command.Kind!=0)throw new InvalidOperationException("ABI-25 style 192 failed status="+status+" command="+command.Kind);NativeProjectileRecord final=state.Record;NativeProjectileAux finalAux=state.Aux;Apply(projectile,ref final,ref finalAux);}
	}

	private static byte _aiSelfPhaseblade,_aiHeldShootPhaseblade;private static int _aiPhaseColorR,_aiPhaseColorG,_aiPhaseColorB;

	// Style 3 context facts, read from the live host at context build: the projectile type's phaseblade flag, the
	// held item's shoot type's flag, and the channels of Item.GetPhaseColor(type) * 0.5f. The host's tables are not copied.
	private static void PackAiPhaseFacts(Projectile projectile)
	{
		_aiSelfPhaseblade=projectile.type>=0&&projectile.type<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[projectile.type]?(byte)1:(byte)0;
		Player owner=projectile.owner>=0&&projectile.owner<Main.player.Length?Main.player[projectile.owner]:null;
		int shoot=owner==null||owner.HeldItem==null?0:owner.HeldItem.shoot;
		_aiHeldShootPhaseblade=shoot>=0&&shoot<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[shoot]?(byte)1:(byte)0;
		Color phase=Item.GetPhaseColor(projectile.type)*0.5f;_aiPhaseColorR=phase.R;_aiPhaseColorG=phase.G;_aiPhaseColorB=phase.B;
	}

	private static void PackAiContext(Projectile projectile)
	{
		if(!_tileFlagsReady&&Main.tileRope[213])ImportTileFlags();
		PackAiPhaseFacts(projectile);
		_aiContextSource=projectile;
		for(int i=0;i<_aiContextPlayers.Length;i++){Player player=i<Main.player.Length?Main.player[i]:null;int selected=player==null?0:player.selectedItem;Item held=player==null?null:player.HeldItem;int mana=player!=null&&selected>=0&&selected<player.inventory.Length?player.inventory[selected].mana:0;Vector2 mounted=player==null?Vector2.Zero:player.MountedCenter,rotated=player==null?Vector2.Zero:player.RotatedRelativePoint(mounted);int bodyHeight=player==null?1:player.bodyFrame.Height;if(bodyHeight==0)bodyHeight=1;Vector2 head=player==null?Vector2.Zero:Main.OffsetsPlayerHeadgear[player.bodyFrame.Y/bodyHeight];_aiContextPlayers[i]=player==null?default:new NativeProjectileAiPlayer{Active=B(player.active),Dead=B(player.dead),Hostile=B(player.hostile),Immune=B(player.immune),MoonLeech=B(player.moonLeech),CreativeGod=B(player.creativeGodMode),Channel=B(player.channel),NoItems=B(player.noItems),CCed=B(player.CCed),MountAbilityCharging=B(player.mount.AbilityCharging),MountAbilityActive=B(player.mount.AbilityActive),CrystalLeaf=B(player.crystalLeaf),SporeSac=B(player.sporeSac),TitaniumStorm=B(player.hasTitaniumStormBuff),PetEater=B(player.petFlagEaterOfWorldsPet),PetDestroyer=B(player.petFlagDestroyerPet),PetCultist=B(player.petFlagLunaticCultistPet),BlueFairy=B(player.blueFairy),RedFairy=B(player.redFairy),GreenFairy=B(player.greenFairy),LightOrb=B(player.lightOrb),ControlUp=B(player.controlUp),ControlDown=B(player.controlDown),ControlUseItem=B(player.controlUseItem),HeldItemPresent=B(held!=null),MagicLantern=B(player.magicLantern),StormTiger=B(player.stormTiger),AbigailMinion=B(player.abigailMinion),CenterX=player.Center.X,CenterY=player.Center.Y,PositionX=player.position.X,PositionY=player.position.Y,OldPositionX=player.oldPosition.X,OldPositionY=player.oldPosition.Y,GfxOffY=player.gfxOffY,NetOffsetX=player.netOffset.X,NetOffsetY=player.netOffset.Y,GravDir=player.gravDir,MountedCenterX=mounted.X,MountedCenterY=mounted.Y,RotatedMountedCenterX=rotated.X,RotatedMountedCenterY=rotated.Y,MeleeSpeed=player.meleeSpeed,VelocityX=player.velocity.X,VelocityY=player.velocity.Y,Width=player.width,Height=player.height,Index=player.whoAmI,Team=player.team,Direction=player.direction,SelectedItemMana=mana,MountType=player.mount.Type,CrystalLeafCooldown=player.crystalLeafCooldown,MiscCounterNormalized=player.miscCounterNormalized,HeldItemType=held==null?0:held.type,HeldItemShoot=held==null?0:held.shoot,OwnedProjectileCount=projectile.type>=0&&projectile.type<player.ownedProjectileCounts.Length?player.ownedProjectileCounts[projectile.type]:0,HeadgearOffsetX=head.X,HeadgearOffsetY=head.Y,DryadWard=B(player.FindBuffIndex(165)!=-1),AccSentryBackpack=B(player.accSentryBackpack),SetHuntressT2=B(player.setHuntressT2),SetHuntressT3=B(player.setHuntressT3),AccSentryBackpackCooldown=player.accSentryBackpackGrabCooldown,SetSquireT2=B(player.setSquireT2),SetSquireT3=B(player.setSquireT3),BallistaPanic=B(player.ballistaPanic),MinionAttackTarget=player.MinionAttackTargetNPC,SetApprenticeT2=B(player.setApprenticeT2),SetMonkT2=B(player.setMonkT2),SetMonkT3=B(player.setMonkT3),SlowMagicUseTime=player.GetSlowMagicUseTime(10),SlowMagicUseRate=player.GetSlowMagicUseRate(),HeldItemUseAnimation=held==null?0:held.useAnimation,InputLeft=B(player.LocalInputCache.controlLeft),InputRight=B(player.LocalInputCache.controlRight),InputUp=B(player.LocalInputCache.controlUp),InputDown=B(player.LocalInputCache.controlDown)};}
		for(int i=0;i<_aiContextPlayers.Length;i++){Player player=i<Main.player.Length?Main.player[i]:null;if(player==null)continue;NativeProjectileAiPlayer packed=_aiContextPlayers[i];packed.DashDelay=player.dashDelay;packed.Raven=B(player.raven);_aiContextPlayers[i]=packed;}
		for(int i=0;i<_aiContextNpcs.Length;i++){NPC npc=i<Main.npc.Length?Main.npc[i]:null;int ward=npc==null?-1:npc.FindBuffIndex(165),bane=npc==null?-1:npc.FindBuffIndex(186);_aiContextNpcs[i]=npc==null?default:new NativeProjectileAiNpc{Active=B(npc.active),Chaseable=B(npc.CanBeChasedBy(projectile)),DontTakeDamage=B(npc.dontTakeDamage),Friendly=B(npc.friendly),CountsAsCritter=B(npc.type>=0&&npc.type<NPCID.Sets.CountsAsCritter.Length&&NPCID.Sets.CountsAsCritter[npc.type]),Wet=B(npc.wet),Index=i,Type=npc.type,PositionX=npc.position.X,PositionY=npc.position.Y,Width=npc.width,Height=npc.height,VelocityX=npc.velocity.X,VelocityY=npc.velocity.Y,Rotation=npc.rotation,SpriteDirection=npc.spriteDirection,Direction=npc.direction,TownNpc=B(npc.townNPC),Life=npc.life,LifeMax=npc.lifeMax,Damage=npc.damage,Ai0=npc.ai[0],DryadBane=B(npc.dryadBane),DryadWardTime=ward<0?0:npc.buffTime[ward],DryadBaneTime=bane<0?0:npc.buffTime[bane],Ai3=npc.ai[3],Target=npc.target,Boss=B(npc.boss),ChaseableIgnoreDontTakeDamage=B(npc.CanBeChasedBy(projectile,true)),OldPos1X=npc.oldPos[1].X,OldPos1Y=npc.oldPos[1].Y,GfxOffY=npc.gfxOffY,BehindTiles=B(npc.behindTiles)};}
		for(int i=0;i<_aiContextNpcs.Length;i++){NPC npc=i<Main.npc.Length?Main.npc[i]:null;NativeProjectileAiNpc packed=_aiContextNpcs[i];if(npc!=null&&projectile.owner>=0&&projectile.owner<npc.immune.Length)packed.OwnerImmunity=npc.immune[projectile.owner];_aiContextNpcs[i]=packed;}
		for(int i=0;i<_aiContextPlayers.Length;i++){Player player=i<Main.player.Length?Main.player[i]:null;if(player==null)continue;int selected=player.selectedItem;NativeProjectileAiPlayer packed=_aiContextPlayers[i];if(selected>=0&&selected<player.inventory.Length){packed.SelectedItemPick=player.inventory[selected].pick;packed.SelectedItemShootSpeed=player.inventory[selected].shootSpeed;}_aiContextPlayers[i]=packed;}
		for(int i=0;i<_aiContextPeers.Length;i++){Projectile peer=Main.projectile[i];_aiContextPeers[i]=peer==null?default:new NativeProjectileAiContextPeer{Active=B(peer.active),Index=i,Owner=peer.owner,Type=peer.type,TimeLeft=peer.timeLeft,PositionX=peer.position.X,PositionY=peer.position.Y,VelocityX=peer.velocity.X,VelocityY=peer.velocity.Y,Width=peer.width,Height=peer.height,Direction=peer.direction,AiStyle=peer.aiStyle,Ai0=peer.ai[0],LocalAi0=peer.localAI[0],Ai1=peer.ai[1]};}
	}

	// The context projectile's owner and its arm position (style 160 kites anchor there). Player geometry stays in C#.
	private static Player AiOwner(Projectile projectile)=>projectile!=null&&projectile.owner>=0&&projectile.owner<255?Main.player[projectile.owner]:null;
	private static Vector2 AiOwnerArm(Projectile projectile){Player owner=AiOwner(projectile);return owner==null||projectile.aiStyle!=160?Vector2.Zero:owner.GetArmPosition();}

	private static NativeProjectileAiContextInput BuildContextAiInput(int frames)
	{
		Projectile projectile=_aiContextSource;
		Player local=Main.LocalPlayer;bool portal=projectile.aiStyle==114;return new NativeProjectileAiContextInput{MyPlayer=Main.myPlayer,NetMode=Main.netMode,ProjectileFrames=frames,DayRate=Main.dayRate,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,MouseTextColor=Main.mouseTextColor,CrystalLeafDamage=Player.crystalLeafDamage,CrystalLeafKnockback=Player.crystalLeafKB,LocalPlayerPositionY=local==null?0f:local.position.Y,MouseWorldX=Main.screenPosition.X+Main.mouseX,MouseWorldY=Main.screenPosition.Y+Main.mouseY,ReverseMouseWorldY=Main.screenPosition.Y+Main.screenHeight-Main.mouseY,WorldSurface=Main.worldSurface,DayTime=B(Main.dayTime),RemixWorld=B(Main.remixWorld),PortalInWorld=B(!portal||WorldGen.InWorld((int)projectile.Center.X/16,(int)projectile.Center.Y/16,40)),PortalSupported=B(!portal||PortalHelper.SupportedTilesAreFine(projectile.Center,projectile.ai[0])),ExpertMode=B(Main.expertMode),GoodWorld=B(Main.getGoodWorld),MouseRight=B(Main.mouseRight),MouseRightRelease=B(Main.mouseRightRelease),DiscoHue=Main.rgbToHsl(new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB)).X,Difficulty=(int)Main.Difficulty,WindSpeedCurrent=Main.windSpeedCurrent,WindPhysicsStrength=Main.windPhysicsStrength,WindPhysics=B(Main.windPhysics),SelfPhaseblade=_aiSelfPhaseblade,HeldShootPhaseblade=_aiHeldShootPhaseblade,PhaseColorR=_aiPhaseColorR,PhaseColorG=_aiPhaseColorG,PhaseColorB=_aiPhaseColorB,ScreenX=Main.screenPosition.X,ScreenY=Main.screenPosition.Y,ScreenWidth=Main.screenWidth,ScreenHeight=Main.screenHeight,TenthAnniversary=B(Main.tenthAnniversaryWorld),OwnerArmX=AiOwnerArm(projectile).X,OwnerArmY=AiOwnerArm(projectile).Y,CloudAlpha=Main.cloudAlpha,GlobalTime=Main.GlobalTimeWrappedHourly,OwnerPulley=B(AiOwner(projectile)!=null&&AiOwner(projectile).pulley),OwnerItemAnimation=AiOwner(projectile)?.itemAnimation??0,OwnerSelectedShoot=AiOwner(projectile)==null?0:AiOwner(projectile).inventory[AiOwner(projectile).selectedItem].shoot,WorldSurfaceF64=Main.worldSurface,OwnerBatsOfLight=B(AiOwner(projectile)!=null&&AiOwner(projectile).batsOfLight),OwnerEmpressBlade=B(AiOwner(projectile)!=null&&AiOwner(projectile).empressBlade),OwnerSmolstar=B(AiOwner(projectile)!=null&&AiOwner(projectile).smolstar),OwnerForbiddenMinion=B(AiOwner(projectile)!=null&&AiOwner(projectile).forbiddenMinion),OwnerSetForbidden=B(AiOwner(projectile)!=null&&AiOwner(projectile).setForbidden),OwnerItemAnimationMax=AiOwner(projectile)==null?0:AiOwner(projectile).itemAnimationMax,OwnerFrozen=B(AiOwner(projectile)!=null&&AiOwner(projectile).frozen),OwnerCoolWhipBuff=B(AiOwner(projectile)!=null&&AiOwner(projectile).coolWhipBuff),OwnerBabyBird=B(AiOwner(projectile)!=null&&AiOwner(projectile).babyBird),OwnerUpright=B(AiOwner(projectile)!=null&&AiOwner(projectile).gravDir>0f&&AiOwner(projectile).fullRotation==0f&&AiOwner(projectile).headRotation==0f),HomeX=Ai158Home(projectile).X,HomeY=Ai158Home(projectile).Y,GroupIndex=Ai158GroupIndex(projectile),BobberValid=B(Ai61Valid(projectile)),FishingLevel=Ai61Fishing(projectile).FinalFishingLevel,FishingBait=Ai61Fishing(projectile).BaitItemType,SpearOffset=Ai19Offset(projectile),ReachX=Ai9Reach(projectile).X,ReachY=Ai9Reach(projectile).Y,OwnerFullRotation=AiOwner(projectile)==null?0f:AiOwner(projectile).fullRotation,TimeForVisualEffects=Main.timeForVisualEffects,OwnerStardustDragon=B(AiOwner(projectile)!=null&&AiOwner(projectile).stardustDragon),OwnerPetFlags=Ai144PetFlags(AiOwner(projectile)),TrailSettled=B(Ai88TrailSettled(projectile)),OwnerStardustGuardian=B(AiOwner(projectile)!=null&&AiOwner(projectile).stardustGuardian),OwnerRestX=AiOwner(projectile)==null?0f:AiOwner(projectile).MinionRestTargetPoint.X,OwnerRestY=AiOwner(projectile)==null?0f:AiOwner(projectile).MinionRestTargetPoint.Y,YoyoRange=projectile.aiStyle==99?ProjectileID.Sets.YoyosMaximumRange[projectile.type]:0f,YoyoTopSpeed=projectile.aiStyle==99?ProjectileID.Sets.YoyosTopSpeed[projectile.type]:0f,OwnerYoyoString=B(AiOwner(projectile)!=null&&AiOwner(projectile).yoyoString),OwnerMagicString=B(AiOwner(projectile)!=null&&AiOwner(projectile).magicString),TileFrame665=Main.tileFrame[665]};
	}

	private static void ExecuteSchedulerContextAi(Projectile projectile)
	{
		PackAiContext(projectile);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);int frames=projectile.type>=0&&projectile.type<Main.projFrames.Length?Main.projFrames[projectile.type]:0;NativeProjectileAiContextInput input=BuildContextAiInput(frames);fixed(NativeProjectileAiPlayer* players=_aiContextPlayers)fixed(NativeProjectileAiNpc* npcs=_aiContextNpcs)fixed(NativeProjectileAiContextPeer* peers=_aiContextPeers){int status=trs_projectile_ai_context_start(&record,&aux,&input,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);int steps=0;while(status==0&&command.Kind!=0&&steps++<256){NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);if(ExecuteStyle7Command(projectile,ref command,ref result)){}else if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);else if(command.Kind==5)result.FloatValue=Main.rand.NextFloat();else if(command.Kind==2){projectile.Kill();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==3&&command.Ints[0]==418)ExecuteStyle200Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==444)ExecuteStyle83Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==445)ExecuteStyle65Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==446)ExecuteStyle52Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==447)ExecuteStyle59Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==448)ExecuteStyle114Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==450)ExecuteStyle196Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==451)ExecuteStyle161Presentation(projectile,command.Ints[1],command.Ints[2]!=0,command.Ints[3]!=0);else if(command.Kind==3&&command.Ints[0]==452)ExecuteStyle182Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==453)ExecuteStyle87Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==454)ExecuteStyle69Player(projectile,command.Ints[1],command.Ints[2]);else if(command.Kind==3&&command.Ints[0]==455)Dust.QuickDust(projectile.Center,Color.Red);else if(command.Kind==3&&command.Ints[0]==456)ExecuteStyle76Local(projectile,command.Ints[1],command.Ints[2]!=0);else if(command.Kind==3&&command.Ints[0]==457)ExecuteStyle76Remote(projectile,command.Ints[1],command.Ints[2],command.Ints[3]!=0);else if(command.Kind==3&&command.Ints[0]==420)ExecuteStyle180Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==437)SoundEngine.PlayTrackedSound(SoundID.DD2_SkeletonSummoned,projectile.Center);else if(command.Kind==3&&command.Ints[0]==438)SoundEngine.PlayTrackedSound(SoundID.DD2_DarkMageHealImpact,projectile.Center);else if(command.Kind==3&&command.Ints[0]==441)ExecuteStyle136Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==442)Star.StarFall(projectile.position.X);else if(command.Kind==3&&command.Ints[0]==458)Main.CurrentFrameFlags.HadAnActiveInteractableProjectile=true;else if(command.Kind==3&&command.Ints[0]==459)ExecuteStyle18Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==460)ExecuteStyle107Presentation(projectile,command.Ints[1],command.Ints[2]);else if(command.Kind==3&&command.Ints[0]==461)ExecuteStyle128Presentation(projectile,command.Ints[1]!=0,command.Ints[2]);else if(command.Kind==3&&command.Ints[0]==462)ExecuteStyle129Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==463)ExecuteStyle105Presentation(projectile,command.Floats[0]);else if(command.Kind==3&&command.Ints[0]==464)ExecuteStyle154Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==465)ExecuteStyle20Presentation(projectile,command.Ints[1],command.Ints[2]!=0);else if(command.Kind==3&&command.Ints[0]==466)ExecuteStyle71Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==467)ExecuteStyle171Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==468)ExecuteStyle11Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==469)ExecuteStyle132Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==470)ExecuteStyle152Sound(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==471)ExecuteStyle152Presentation(projectile,command.Ints[1],command.Ints[2]!=0,new Vector2(command.Floats[0],command.Floats[1]));else if(command.Kind==3&&command.Ints[0]==472)ExecuteStyle36Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==473)ExecuteStyle73Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==474)ExecuteStyle164Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==475)ExecuteStyle111Presentation(projectile,command.Floats[0],command.Floats[1]);else if(command.Kind==3&&command.Ints[0]==476)ExecuteStyle13Host(projectile,command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[4],command.Floats[0]);else if(command.Kind==3&&command.Ints[0]==477)ExecuteStyle27Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==478)ExecuteStyle28Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==479)ExecuteStyle90Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==480)ExecuteStyle89Presentation(projectile,command.Ints[1]);else if(command.Kind==3&&(command.Ints[0]==481||command.Ints[0]==482))ExecuteStyle149Presentation(projectile,command.Ints[0]);else if(command.Kind==3&&(command.Ints[0]==483||command.Ints[0]==484))ExecuteStyle138Presentation(projectile,command.Ints[0]);else if(command.Kind==3&&command.Ints[0]==485)ExecuteStyle134Presentation(projectile);else if(command.Kind==3&&command.Ints[0]==486)ExecuteStyle130Presentation(projectile,command.Ints[1]!=0);else if(command.Kind==3&&(command.Ints[0]==487||command.Ints[0]==488))ExecuteStyle137Presentation(projectile,command.Ints[0],command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==489)ExecuteStyle123Presentation(projectile);else if(command.Kind==3&&command.Ints[0]>=490&&command.Ints[0]<=493)ExecuteStyle191Presentation(projectile,command.Ints[0]);else if(command.Kind==3&&command.Ints[0]==494)ExecuteStyle208Presentation(projectile,command.Ints[1],command.Floats[0]);else if(command.Kind==3&&command.Ints[0]==495)ExecuteStyle198Particle(projectile,command.Floats[0],command.Floats[1]);else if(command.Kind==3&&command.Ints[0]==496)ExecuteStyle12Presentation(projectile,command.Ints[1]);else if(command.Kind==4)Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);else if(command.Kind==6)NPC.lazyNPCOwnedProjectileSearchArray[command.Ints[0]]=command.Ints[1];else if(command.Kind==7){NPC npc=Main.npc[command.Ints[0]];npc.life+=command.Ints[1];npc.HealEffect(command.Ints[1]);npc.netUpdate=true;npcs[command.Ints[0]].Life=npc.life;}else if(command.Kind==8)Main.player[command.Ints[0]].CheckMana(command.Ints[1],true);else if(command.Kind==10){Player target=Main.player[command.Ints[0]];int amount=command.Ints[1];target.HealEffect(amount,false);target.statLife+=amount;if(target.statLife>target.statLifeMax2)target.statLife=target.statLifeMax2;NetMessage.SendData(66,-1,-1,null,command.Ints[0],amount);}else if(command.Kind==11){bool duplicate=false;for(int i=0;i<1000;i++){Projectile other=Main.projectile[i];if(other.active&&i!=command.Ints[0]&&other.type==command.Ints[1]&&other.owner==command.Ints[2]&&other.timeLeft>command.Ints[3]){duplicate=true;break;}}result.BoolValue=B(duplicate);}else if(command.Kind==12)Main.player[command.Ints[0]].AddBuff(command.Ints[1],command.Ints[2]);else if(command.Kind==13){projectile.__PortDiagDamage();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==14){Projectile target;float key=command.Ints[1]==1?projectile.ai[1]:projectile.ai[0];if(((ProjectileKey)key).TryGetActive(command.Ints[0],out target)){result.BoolValue=1;NativeProjectileRecord targetRecord=default;NativeProjectileAux targetAux=default;Pack(target,ref targetRecord,ref targetAux);result.Record=targetRecord;result.Aux=targetAux;}}else if(command.Kind==15)Main.player[command.Ints[0]].crystalLeafCooldown=command.Ints[1];else if(command.Kind==16)result.BoolValue=B(ExecuteStyle17Placement(projectile,command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3]));else if(command.Kind==17){int peer=command.Ints[0];if(peer<0||peer>=1000)throw new InvalidOperationException("invalid AI peer");Main.projectile[peer].Kill();_aiContextPeers[peer].Active=0;}else if(command.Kind==18){Player pet=Main.player[command.Ints[0]];if(command.Ints[1]==883)pet.petFlagEaterOfWorldsPet=false;else if(command.Ints[1]==887)pet.petFlagDestroyerPet=false;else if(command.Ints[1]==893)pet.petFlagLunaticCultistPet=false;}else if(command.Kind==20)Main.projectile[command.Ints[0]].timeLeft=command.Ints[1];else if(command.Kind==22){Player owner=Main.player[command.Ints[0]];if(command.Ints[1]==831)owner.stormTiger=false;else if(command.Ints[1]==970)owner.abigailMinion=false;}else if(command.Kind==23)Main.npc[command.Ints[0]].AddBuff(command.Ints[1],command.Ints[2]);else if(command.Kind==25){int npcIndex=NPC.NewNPC(projectile.GetNPCSource_FromThis(),(int)command.Floats[0],(int)command.Floats[1],command.Ints[0]);result.IntValue=npcIndex;if(npcIndex>=0&&npcIndex<Main.maxNPCs){NPC spawned=Main.npc[npcIndex];if((command.Ints[1]&1)!=0){spawned.velocity=new Vector2(command.Floats[2],command.Floats[3]);spawned.netUpdate=true;}if((command.Ints[1]&2)!=0){spawned.ai[2]=command.Floats[4];spawned.ai[3]=command.Floats[5];}}}else if(command.Kind==26){result.IntValue=ExecuteStyle149GolfStep(projectile);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==28){ExecuteStyle138Reposition(projectile);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==29)ExecuteStyle208Player(projectile,command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[4]!=0,command.Floats[0]);else if(command.Kind==30)ExecuteStyle198Player(projectile,command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[4]!=0,true);else if(command.Kind==3&&command.Ints[0]>=510&&command.Ints[0]<=551)ExecuteStyle3Presentation(projectile,command);else if(command.Kind==3&&command.Ints[0]>=497&&command.Ints[0]<=509)ExecuteStyle2Presentation(projectile,command);else throw new NotSupportedException("ABI-25 context AI command "+command.Kind);status=trs_projectile_ai_context_resume(&state,&result,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState output,out command);state=output;}if(status!=0||command.Kind!=0)throw new InvalidOperationException("ABI-25 context AI failed style="+projectile.aiStyle+" status="+status+" command="+command.Kind);NativeProjectileRecord final=state.Record;NativeProjectileAux finalAux=state.Aux;Apply(projectile,ref final,ref finalAux);}
	}

	private static void ExecuteStyle180Presentation(Projectile projectile,bool playSound)
	{
		if(playSound){SoundEngine.PlaySound(SoundID.Item159,projectile.Center);return;}Vector2 vector=projectile.rotation.ToRotationVector2();Vector3 light=Main.hslToRgb((projectile.ai[0]/(MathF.PI*2f)+projectile.localAI[0]/180f)%1f,1f,.85f).ToVector3()*projectile.scale;float distance=800f*projectile.scale;DelegateMethods.v3_1=light;for(float amount=0f;amount<=1f;amount+=1f/12f){Point point=(projectile.Center+vector*distance*amount).ToTileCoordinates();DelegateMethods.CastLightOpen(point.X,point.Y);}
	}

	private static void ExecuteStyle191Presentation(Projectile p,int recipe)
	{
		if(recipe==490){SoundEngine.PlaySound(SoundID.Item8,p.position);return;}
		Player player=Main.player[p.owner];
		if(recipe==491){float f=p.rotation+Main.rand.NextFloatDirection()*(MathF.PI/2f)*.7f;Vector2 point=p.Center+f.ToRotationVector2()*84f*p.scale;if(Main.rand.Next(5)==0){Dust d=Dust.NewDustPerfect(point,14,null,150,default(Color),1.4f);d.noLight=d.noLightEmittance=true;}for(int i=0;(float)i<3f*p.Opacity;i++){Vector2 n=p.velocity.SafeNormalize(Vector2.UnitX);int type=Main.rand.NextFloat()<p.Opacity?75:27;Dust d=Dust.NewDustPerfect(point,type,p.velocity*.2f+n*3f,100,default(Color),1.4f);d.noGravity=true;d.customData=p.Opacity*.2f;}return;}
		float from=p.localAI[0]/p.ai[1];float angle=p.rotation+Main.rand.NextFloatDirection()*(MathF.PI/2f)*.9f;Vector2 position=p.Center+angle.ToRotationVector2()*85f*p.scale;(angle+p.ai[0]*(MathF.PI/2f)).ToRotationVector2();Color green=new Color(64,220,96),blue=new Color(15,84,125);Lighting.AddLight(p.Center+p.rotation.ToRotationVector2()*85f*p.scale,green.ToVector3());
		if(recipe==492){for(int i=0;i<3;i++)if(Main.rand.NextFloat()<p.Opacity+.1f){Color.Lerp(Color.Lerp(Color.Lerp(blue,green,Utils.Remap(from,0f,.6f,0f,1f)),Color.White,Utils.Remap(from,.6f,.8f,0f,.5f)),Color.White,Main.rand.NextFloat()*.3f);Dust d=Dust.NewDustPerfect(position,107,p.velocity*.7f,100,default(Color)*p.Opacity,.8f*p.Opacity);d.scale*=.7f;d.velocity+=player.velocity*.1f;d.position-=d.velocity*6f;}return;}
		for(int i=0;i<4;i++){float side=Main.rand.NextFloatDirection(),weight=1f-Math.Abs(side);angle=p.rotation+side*(MathF.PI/2f)*.9f;position=p.Center+angle.ToRotationVector2()*85f*p.scale;Color.Lerp(Color.Lerp(Color.Lerp(blue,green,Utils.Remap(from,0f,.6f,0f,1f)),Color.White,Utils.Remap(from,.6f,.8f,0f,.5f)),Color.White,Main.rand.NextFloat()*.3f);Dust d=Dust.NewDustPerfect(position,107,p.velocity.RotatedBy(side*(MathF.PI/4f))*.2f*Main.rand.NextFloat(),100,default(Color),1.4f*weight);d.velocity+=player.velocity*.1f;d.position-=d.velocity*Main.rand.NextFloat()*3f;}
	}

	private static void ExecuteStyle208Presentation(Projectile p,int bits,float oldAi)
	{
		if(p.aiStyle==195){ExecuteStyle195Presentation(p,bits!=0,oldAi);return;}
		if(p.aiStyle==203){ExecuteStyle203Presentation(p,bits);return;}
		if((bits&1)!=0)SoundEngine.PlaySound(SoundID.GlacierFang_Charging,p.Center);
		if((bits&2)!=0){SoundEngine.PlaySound(SoundID.GlacierFang_Muzzle,p.Center,.2f);for(int i=0;i<15;i++)if(Main.rand.Next(2)==0){int index=Dust.NewDust(p.position,p.width,p.height,197);Main.dust[index].velocity*=.5f;Main.dust[index].noGravity=true;Main.dust[index].velocity=Main.rand.NextVector2Circular(4f,2f).RotatedBy(p.velocity.ToRotation())+p.velocity*Main.rand.NextFloat();}}
		Lighting.AddLight(p.Center,new Vector3(.2f,.5f,.8f)*Utils.Remap(p.ai[0],0f,60f,.5f,1f));int count=1,chance=3;if((int)oldAi!=(int)p.ai[0]&&(int)p.ai[0]%20==0&&p.ai[1]==0f&&p.ai[0]<50f){count=20;chance=1;}for(int i=0;i<count;i++)if(Main.rand.Next(chance)==0){int index=Dust.NewDust(p.position,p.width,p.height,197);Main.dust[index].velocity*=.5f;Main.dust[index].noGravity=true;if(p.ai[1]==0f){Vector2 v=Main.rand.NextVector2Circular(4f,2f).RotatedBy(p.velocity.ToRotation());Main.dust[index].velocity=v;if(chance!=1)Main.dust[index].position=p.Center-v*15f;}}
	}

	private static void ExecuteStyle203Presentation(Projectile p,int phase)
	{
		Color color=p.AI_203_GetLightningColor();
		if(phase==2031)
		{
			Dust dust=Dust.NewDustPerfect(p.Center,306);dust.noGravity=true;dust.velocity*=1.5f;dust.alpha=127;dust.color=new Color(color.R,color.G,color.B,0);dust.scale=2.4f;if(p.velocity.Length()<4f){if(dust.velocity.Y>0f)dust.velocity.Y*=-1f;dust.position+=dust.velocity*8f;}Dust clone=Dust.CloneDust(dust);clone.color=new Color(255,255,255,0);clone.scale=1.4f;return;
		}
		Vector2 targetVelocity=Vector2.Zero;int packed=(int)p.ai[0];if(packed>=0&&packed<Main.maxNPCs)targetVelocity=Main.npc[packed].velocity;else if(packed<=-2){int player=-packed-2;if(player>=0&&player<Main.maxPlayers)targetVelocity=Main.player[player].velocity;}
		int duration=p.type==1117?30:240;float progress=p.ai[1]/duration,growth=Utils.Remap(progress,0f,.5f,0f,1f),light=(float)Math.Sqrt(1.0-Math.Pow(growth-1f,2.0))*.3f;Lighting.AddLight(p.Center,color.ToVector3()*light);
		if(p.ai[1]==(int)(duration*.15f)){SoundEngine.PlaySound(SoundID.NPCHit34,p.Center,0f,MathHelper.Lerp(.4f,1f,Main.SceneState.outsideWeatherEffectIntensity));for(int i=0;i<5;i++)ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.StormlightningWindup,new ParticleOrchestraSettings{PositionInWorld=p.Center,MovementVector=targetVelocity,UniqueInfoPiece=(int)color.PackedValue});}
		if(Main.rand.NextFloat()<=progress*.2f)ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.StormlightningWindup,new ParticleOrchestraSettings{PositionInWorld=p.Center,MovementVector=targetVelocity,UniqueInfoPiece=(int)color.PackedValue});
		for(int i=0;i<3;i++)if(Main.rand.Next(4)==0&&Main.rand.NextFloat()<=growth*growth*.13f){Dust d=Dust.NewDustDirect(p.position,p.width,p.height,306,0f,0f,0,new Color(color.R,color.G,color.B,0));d.velocity=new Vector2(0f,-4f).RotatedByRandom(MathF.PI/2f)*(.5f+.2f*Main.rand.NextFloatDirection());d.scale=1.8f;d.fadeIn=0f;d.noGravity=Main.rand.Next(3)!=0;d.noLight=d.noLightEmittance=true;Dust c=Dust.CloneDust(d);c.color=new Color(255,255,255,0);c.scale=1.3f;}
		float ending=Utils.Remap(progress,.7f,1f,0f,1f);for(int side=-1;side<=1;side+=2)if(Main.rand.Next(4)==0&&Main.rand.NextFloat()<=ending*.2f){Dust d=Dust.NewDustPerfect(p.Center,306,new Vector2(0f,-4f).RotatedBy(MathF.PI/4f*side*(1f-ending)));d.color=new Color(color.R,color.G,color.B,0);d.scale=1.8f;d.fadeIn=0f;d.noGravity=Main.rand.Next(3)!=0;d.noLight=d.noLightEmittance=true;Dust c=Dust.CloneDust(d);c.color=new Color(255,255,255,0);c.scale=1.3f;}
		for(int i=0;i<2;i++)if(Main.rand.Next(4)==0&&Main.rand.NextFloat()<=.2f){Dust d=Dust.NewDustPerfect(p.Center,226);d.HackFrame(278);d.color=color;d.customData=d.color;d.velocity*=1f+Main.rand.NextFloat()*2.5f;d.velocity+=new Vector2(0f,-2f);d.fadeIn=0f;d.scale=.4f+Main.rand.NextFloat()*.5f;d.velocity.X*=2f;d.velocity=Main.rand.NextVector2Circular(3f,2f)+new Vector2(0f,-2f);d.noLight=d.noLightEmittance=true;d.position-=d.velocity*3f;}
	}

	private static void ExecuteStyle208Player(Projectile p,int owner,int direction,int heldProjectile,int dummyTime,bool clearChannel,float itemRotation)
	{
		Player player=Main.player[owner];player.ChangeDir(direction);player.heldProj=heldProjectile;player.SetDummyItemTime(dummyTime);player.itemRotation=itemRotation;if(clearChannel)player.channel=false;
	}

	private static void ExecuteStyle198Particle(Projectile p,float x,float y)
	{
		if(p.aiStyle==12){ExecuteStyle12Presentation(p,(int)x);return;}
		if(p.aiStyle==8){ExecuteStyle8Presentation(p,(int)x);return;}
		if(p.aiStyle==4){ExecuteStyle4Host(p,(int)x);return;}
		Player player=Main.player[p.owner];ParticleOrchestrator.RequestParticleSpawn(false,ParticleOrchestraType.DeadCellsFlint,new ParticleOrchestraSettings{PositionInWorld=new Vector2(x,y)+new Vector2(16f)*player.Directions,UniqueInfoPiece=0,MovementVector=new Vector2(32f,player.gravDir)});
	}

	private static void ExecuteStyle4Host(Projectile projectile,int action)
	{
		if(action==1){SoundEngine.PlaySound(projectile.type==494?SoundID.Item101:SoundID.Item8,projectile.Center);return;}
		if(action==2)
		{
			if(projectile.type>=150&&projectile.type<=152){for(int i=0;i<8;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,7,projectile.velocity.X*.025f,projectile.velocity.Y*.025f,200,default(Color),1.3f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.5f;}}
			else if(projectile.type==493||projectile.type==494){for(int i=0;i<8;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,Main.rand.Next(68,71),projectile.velocity.X*.025f,projectile.velocity.Y*.025f,200,default(Color),1.3f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.5f;}}
			else{for(int i=0;i<3;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,18,projectile.velocity.X*.025f,projectile.velocity.Y*.025f,170,default(Color),1.2f);Dust.NewDust(projectile.position,projectile.width,projectile.height,14,0f,0f,170,default(Color),1.1f);}
			return;
		}
		int damage=projectile.damage;float knockBack=projectile.knockBack;if(action==493){damage=(int)((double)damage*1.25);knockBack*=1.25f;}int child=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.position.X+projectile.velocity.X+projectile.width/2f,projectile.position.Y+projectile.velocity.Y+projectile.height/2f,projectile.velocity.X,projectile.velocity.Y,action,damage,knockBack,projectile.owner,0f,projectile.ai[1]+1f);NetMessage.SendData(27,-1,-1,null,child);
	}

	private static void ExecuteStyle8Presentation(Projectile projectile,int action)
	{
		if(action==1){SoundEngine.PlaySound(SoundID.Item20,projectile.position);return;}
		if(action==2)
		{
			for(int i=0;i<4;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[index].velocity*=.6f;Main.dust[index].velocity.Y-=2f;}
			if(Main.rand.Next(3)==0){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].position.X-=6f;Main.gore[gore].velocity*=.4f;Main.gore[gore].velocity.Y--;}
			return;
		}
		if(projectile.type==27)
		{
			if(projectile.ai[1]==1f&&Main.rand.Next(2)==0){int index=Dust.NewDust(projectile.Center,0,0,31,0f,0f,100,default(Color),.8f);Main.dust[index].velocity*=.2f;}
			if(projectile.ai[1]==0f||Main.rand.Next(5)==0){for(int i=0;i<5;i++){float x=projectile.velocity.X/3f*i,y=projectile.velocity.Y/3f*i;int margin=4,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,172,0f,0f,100,default(Color),1.2f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=.1f;Main.dust[index].velocity+=projectile.velocity*.1f;Main.dust[index].position.X-=x;Main.dust[index].position.Y-=y;}if(Main.rand.Next(5)==0){int margin=4,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,172,0f,0f,100,default(Color),.6f);Main.dust[index].velocity*=.25f;Main.dust[index].velocity+=projectile.velocity*.5f;}}
			return;
		}
		if(projectile.type==502){Lighting.AddLight(projectile.Center,(.5f+Main.DiscoR/255f)/2f,(.5f+Main.DiscoG/255f)/2f,(.5f+Main.DiscoB/255f)/2f);return;}
		if(projectile.type==95||projectile.type==96){int index=Dust.NewDust(projectile.position+projectile.velocity,projectile.width,projectile.height,75,projectile.velocity.X,projectile.velocity.Y,100,default(Color),3f*projectile.scale);Main.dust[index].noGravity=true;return;}
		if(projectile.type==253){for(int i=0;i<2;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,135,projectile.velocity.X*.2f,projectile.velocity.Y*.2f,100,default(Color),2f);Main.dust[index].noGravity=true;Main.dust[index].velocity.X*=.3f;Main.dust[index].velocity.Y*=.3f;}return;}
		for(int i=0;i<2;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,projectile.velocity.X*.2f,projectile.velocity.Y*.2f,100,default(Color),2f);if(projectile.type==258&&Main.getGoodWorld)Main.dust[index].noLight=true;Main.dust[index].noGravity=true;Main.dust[index].velocity.X*=.3f;Main.dust[index].velocity.Y*=.3f;}
	}

	// P25-AI-002 presentation services (IDs 497-509). Rust owns whether, when and with what values each
	// call happens; these executors only perform the dust, gore and sound calls and the post-creation
	// field writes that belong to each call. Index of the dust created by 498, read back by 499.
	private static int s2LastDust;
	// P25-AI-003 presentation services (IDs 510-521). Rust owns the decisions and the order; these only perform the call.
	private static int s3LastDust;
	private static unsafe void ExecuteStyle3Presentation(Projectile projectile,NativeProjectileKillCommand c)
	{
		Vector2 at=new Vector2(c.Floats[0],c.Floats[1]);
		switch(c.Ints[0])
		{
		case 510:SoundEngine.PlaySound(SoundID.Item7,at);return;
		case 511:SoundEngine.PlaySound(SoundID.Item7,at,-0.33f);return;
		case 512:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],6,c.Floats[2],c.Floats[3],100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].velocity.X*=0.3f;Main.dust[d].velocity.Y*=0.3f;return;}
		case 513:{int d=Dust.NewDust(at,c.Ints[2],c.Ints[3],c.Ints[1],c.Floats[2],c.Floats[3],150,default(Color),0.7f);Main.dust[d].velocity*=0.5f;return;}
		case 514:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],267,c.Floats[2],c.Floats[3],50,new Color(50,50,200),1.1f);Main.dust[d].fadeIn=0.1f;Main.dust[d].velocity=new Vector2(c.Floats[2],c.Floats[3])*0.5f;Main.dust[d].noGravity=true;return;}
		case 515:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],76,c.Floats[2],c.Floats[3],0,default(Color),1.1f);Main.dust[d].noGravity=true;Dust.NewDust(at,c.Ints[1],c.Ints[2],15,c.Floats[4],c.Floats[5],150,default(Color),0.6f);return;}
		case 516:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],165,c.Floats[2],c.Floats[3],50);Main.dust[d].velocity*=0.5f;Main.dust[d].noGravity=true;return;}
		case 517:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],40,c.Floats[2],c.Floats[3],0,default(Color),1.4f);Main.dust[d].noGravity=true;return;}
		case 518:s3LastDust=Dust.NewDust(at,c.Ints[1],c.Ints[2],5,c.Floats[2],c.Floats[3],0,default(Color),1.1f);return;
		case 525:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],57,0f,0f,255,default(Color),0.75f);Main.dust[d].velocity*=0.1f;Main.dust[d].noGravity=true;return;}
		case 519:if(c.Ints[1]!=0){Main.dust[s3LastDust].scale=0.9f;Main.dust[s3LastDust].velocity*=0.2f;}else{Main.dust[s3LastDust].noGravity=true;}return;
		case 520:Dust.NewDust(at,c.Ints[2],c.Ints[3],c.Ints[1],c.Floats[2],c.Floats[3],150,default(Color),0.7f);return;
		case 521:Lighting.AddLight(c.Ints[1],c.Ints[2],c.Floats[0],c.Floats[1],c.Floats[2]);return;
		case 522:SoundEngine.PlaySound(SoundID.Item7,at);return;
		case 523:SoundEngine.PlaySound(SoundID.Item7,at,-0.3f);return;
		case 524:SoundEngine.PlaySound(SoundID.Item15,at);return;
		case 526:SoundEngine.PlaySound(SoundID.Item182,at,-0.2f);return;
		case 527:SoundEngine.PlaySound(SoundID.Item182,at);return;
		case 528:SoundEngine.PlaySound(SoundID.Item7,at,-0.5f);return;
		case 529:{int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],212);Main.dust[d].velocity*=0.1f;Main.dust[d].noGravity=true;return;}
		case 533:s301Dust=Dust.NewDust(at,c.Ints[1],c.Ints[2],57,c.Floats[2],c.Floats[3],200,default(Color),1.2f);return;
		case 534:
		{
			// Type 301 dust 57, finished after its random draws (pristine 40320-40330): velocity += velocity * num36 * rnd1, then *= 0.2.
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);float num36=c.Floats[4],rnd1=c.Floats[5],rnd2=c.Floats[6],num37=c.Floats[7];
			Main.dust[s301Dust].velocity+=velocity*num36*rnd1;Main.dust[s301Dust].velocity*=0.2f;Main.dust[s301Dust].noGravity=true;
			float num39=num37;if(c.Ints[4]!=0)num39*=rnd2;
			Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);
			Main.dust[s301Dust].position=center+velocity.SafeNormalize(Vector2.UnitX).RotatedBy(1.5707963705062866)*num39*(c.Ints[3]*2-1);
			return;
		}
		case 535:s301Dust=Dust.NewDust(at,c.Ints[1],c.Ints[2],43,0f,0f,254,default(Color),0.3f);return;
		case 537:SoundEngine.PlaySound(SoundID.Item9,at);return; // P25-AI-005 block 4 (pristine 24137), after its draw
		case 538:
		{
			// P25-AI-005 block 7, type 503 dust after Next(16) == 0 (pristine 24209-24215). The two NextDouble draws are made here.
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Vector2 vector=Vector2.UnitX.RotatedByRandom(1.5707963705062866).RotatedBy(velocity.ToRotation());
			int d=Dust.NewDust(at,c.Ints[1],c.Ints[2],58,velocity.X*0.5f,velocity.Y*0.5f,150,default(Color),1.2f);
			Main.dust[d].velocity=vector*0.66f;Main.dust[d].position=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f)+vector*12f;return;
		}
		// P25-AI-005 block 8 (pristine 24225-24321). Floats: position, velocity, scale, rotation; ints: width, height, tenth-anniversary.
		// Each recipe makes the draws pristine makes inside its effect (SelectRandom, Next(16, 18), Next(2), dust and gore creation).
		case 540:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);int gore=Utils.SelectRandom<int>(Main.rand,16,17,17,17);if(c.Ints[3]!=0)gore=Utils.SelectRandom<int>(Main.rand,16,16,16,17);Gore.NewGore(at,velocity*0.2f,gore);return;}
		case 541:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Dust.NewDust(at,c.Ints[1],c.Ints[2],58,velocity.X*0.5f,velocity.Y*0.5f,150,default(Color),1.2f);return;}
		case 542:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Gore.NewGore(at,velocity*0.2f,Utils.SelectRandom<int>(Main.rand,16,17));return;}
		case 543:Dust.NewDustDirect(at,c.Ints[1],c.Ints[2],89,0f,0f,127).noGravity=true;return;
		case 544:{Dust dust=Dust.NewDustDirect(at,c.Ints[1],c.Ints[2],projectile.type==1133?87:86,0f,0f,127);dust.velocity*=0.5f;dust.noGravity=true;return;}
		case 545:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Gore.NewGore(at,velocity*0.2f,17);return;}
		case 546:
		{
			// Type 723's three dust pairs, unconditional (pristine 24275-24285).
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);float scale=c.Floats[4],rotation=c.Floats[5];Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);
			for(float step=0f;step<3f;step++)
			{
				Vector2 point=center+new Vector2(0f,12f*scale).RotatedBy(at.Y/200f+step*(MathF.PI*2f)+rotation)-velocity*0.5f;
				Dust dust=Dust.NewDustPerfect(point,267,velocity*0.2f*step,0,Color.Blue);dust.noLight=true;dust.noGravity=true;
				dust=Dust.NewDustPerfect(point,267,velocity*0.2f*step,0,Color.White,0.4f);dust.noLight=true;dust.noGravity=true;
			}
			return;
		}
		case 547:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Gore.NewGore(at,velocity*0.2f,Main.rand.Next(16,18));return;}
		case 548:{Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Dust dust=Dust.NewDustDirect(at,c.Ints[1],c.Ints[2],86,0f,0f,127);dust.velocity*=0.7f;dust.noGravity=true;dust.velocity+=velocity*0.3f;if(Main.rand.Next(2)==0)dust.position-=velocity*4f;return;}
		// P25-AI-005 blocks 10-12 (pristine 24326-24364), 1037/1049: the two side dusts (Next(4) for the type inside the call, then two
		// NextFloat) and the ring dust (NextVector2Circular).
		case 549:case 550:
		{
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);Vector2 origin=center+Vector2.Normalize(velocity)*10f;double side=c.Ints[0]==549?1.5707963705062866:-1.5707963705062866;
			Dust dust=Main.dust[Dust.NewDust(at,c.Ints[1],c.Ints[2],(Main.rand.Next(4)==0)?6:31)];
			dust.position=origin;dust.velocity=(velocity.RotatedBy(side)*0.25f+velocity/3f)*0.9f;dust.position+=velocity.RotatedBy(side);
			dust.scale*=0.3f+0.9f*Main.rand.NextFloat();dust.velocity*=Main.rand.NextFloat();dust.noGravity=true;return;
		}
		case 551:
		{
			Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);
			Dust dust=Dust.NewDustPerfect(center+Main.rand.NextVector2Circular(25f,25f),6);dust.velocity*=0.5f;dust.scale*=1.3f;dust.fadeIn=1f;dust.noGravity=true;return;
		}
		case 539:
		{
			// P25-AI-005 block 7, type 503 gore after Next(48) == 0 (pristine 24216-24222).
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);
			int g=Gore.NewGore(center,new Vector2(velocity.X*0.2f,velocity.Y*0.2f),16);Main.gore[g].velocity*=0.66f;Main.gore[g].velocity+=velocity*0.3f;return;
		}
		case 536:
		{
			// Type 301 dust 43, finished after its random draws (pristine 40337-40349): velocity += velocity * num36 * rnd1, then *= 0.5.
			Vector2 velocity=new Vector2(c.Floats[2],c.Floats[3]);float num36=c.Floats[4],rnd1=c.Floats[5],rnd2=c.Floats[6],num37=c.Floats[7];
			Main.dust[s301Dust].velocity+=velocity*num36*rnd1;Main.dust[s301Dust].velocity*=0.5f;Main.dust[s301Dust].noGravity=true;
			float num41=num37;if(c.Ints[4]!=0)num41*=rnd2;
			Vector2 center=at+new Vector2((float)c.Ints[1]/2f,(float)c.Ints[2]/2f);
			Main.dust[s301Dust].position=center+velocity.SafeNormalize(Vector2.UnitX).RotatedBy(1.5707963705062866)*num41*(c.Ints[3]*2-1);
			return;
		}
		case 532:SoundEngine.PlaySound(SoundID.Item1,at);return;
		}
	}

	private static unsafe void ExecuteStyle2Presentation(Projectile projectile,NativeProjectileKillCommand c)
	{
		switch(c.Ints[0])
		{
		case 497:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],57,c.Floats[2],c.Floats[3],100);
			Main.dust[d].noGravity=true;Main.dust[d].fadeIn=1f;Main.dust[d].velocity.X*=.3f;Main.dust[d].velocity.Y*=.3f;
			return;
		}
		case 498:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),16,16,31,c.Floats[2],c.Floats[3],50,default(Color),c.Floats[4]);
			s2LastDust=d;
			Main.dust[d].velocity=(new Vector2(c.Floats[6],c.Floats[7])*c.Floats[5]).RotatedByRandom(0.7f)+new Vector2(c.Floats[8],c.Floats[9])*0.25f;
			return;
		}
		case 499:
		{
			Dust dust=Main.dust[s2LastDust];
			dust.velocity*=c.Floats[0];dust.fadeIn=0.1f;dust.position-=dust.velocity;dust.noGravity=true;
			return;
		}
		case 500:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],31,0f,0f,100,default(Color),1.5f);
			Main.dust[d].velocity*=.5f;Main.dust[d].velocity+=new Vector2(c.Floats[2],c.Floats[3])*.1f;
			return;
		}
		case 501:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],6,0f,0f,100,default(Color),2f);
			Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;Main.dust[d].velocity+=new Vector2(c.Floats[2],c.Floats[3])*.2f;
			return;
		}
		case 502:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],6,0f,0f,100);
			Main.dust[d].velocity*=2f;Main.dust[d].velocity+=new Vector2(c.Floats[2],c.Floats[3])*.3f;
			return;
		}
		case 503:
		{
			int g=Gore.NewGore(new Vector2(c.Floats[0],c.Floats[1]),default(Vector2),c.Ints[1]);
			Main.gore[g].position+=new Vector2(c.Floats[2],c.Floats[3])*1.25f;
			Main.gore[g].scale=c.Floats[4];
			Main.gore[g].velocity+=new Vector2(c.Floats[2],c.Floats[3])*.5f;
			Main.gore[g].velocity*=.02f;
			return;
		}
		case 504:
			SoundEngine.PlaySound(SoundID.Item14,new Vector2(c.Floats[0],c.Floats[1]));
			return;
		case 505:
			SoundEngine.PlaySound(SoundID.Item1,new Vector2(c.Floats[0],c.Floats[1]));
			return;
		case 506:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],27,c.Floats[2],c.Floats[3],100,default(Color),1.2f);
			Main.dust[d].position=(Main.dust[d].position+new Vector2(c.Floats[4],c.Floats[5]))/2f;
			Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;Main.dust[d].velocity-=new Vector2(c.Floats[6],c.Floats[7])*.1f;
			return;
		}
		case 507:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[2],c.Ints[3],c.Ints[1],0f,0f,150);
			Main.dust[d].position=(Main.dust[d].position+new Vector2(c.Floats[2],c.Floats[3]))/2f;
			Main.dust[d].noGravity=true;Main.dust[d].velocity*=2f;Main.dust[d].scale*=1.6f;Main.dust[d].velocity+=new Vector2(c.Floats[4],c.Floats[5]);
			return;
		}
		case 508:
		{
			int d=Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],184);
			Main.dust[d].position.X=c.Floats[2]-c.Floats[4];Main.dust[d].position.Y=c.Floats[3]-c.Floats[5];
			Main.dust[d].velocity*=0f;Main.dust[d].scale=.7f;
			return;
		}
		case 509:
			Dust.NewDust(new Vector2(c.Floats[0],c.Floats[1]),c.Ints[1],c.Ints[2],40,c.Floats[2],c.Floats[3],0,default(Color),.75f);
			return;
		}
	}

	private static void ExecuteStyle12Presentation(Projectile projectile,int bits)
	{
		if((bits&1)!=0)SoundEngine.PlaySound(SoundID.Item17,projectile.position);
		if((bits&2)!=0)
		{
			for(int i=0;i<3;i++){float x=projectile.velocity.X/3f*i,y=projectile.velocity.Y/3f*i;int margin=14,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,170,0f,0f,100);Main.dust[index].noGravity=true;Main.dust[index].velocity*=.1f;Main.dust[index].velocity+=projectile.velocity*.5f;Main.dust[index].position.X-=x;Main.dust[index].position.Y-=y;}
			if(Main.rand.Next(8)==0){int margin=16,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,170,0f,0f,100,default(Color),.5f);Main.dust[index].velocity*=.25f;Main.dust[index].velocity+=projectile.velocity*.5f;}
		}
		if((bits&4)!=0)
		{
			for(int i=0;i<4;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[index].velocity*=.6f;Main.dust[index].velocity.Y-=2f;}
			if(Main.rand.Next(3)==0){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].position.X-=6f;Main.gore[gore].velocity*=.4f;Main.gore[gore].velocity.Y--;}
		}
		if((bits&8)!=0)
		{
			if(projectile.ai[1]==1f&&Main.rand.Next(2)==0){int index=Dust.NewDust(projectile.Center,0,0,31,0f,0f,100,default(Color),.8f);Main.dust[index].velocity*=.1f;}
			if(projectile.ai[1]!=0f&&Main.rand.Next(2)!=0)return;
			for(int i=0;i<3;i++){float x=projectile.velocity.X/3f*i,y=projectile.velocity.Y/3f*i;int margin=6,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,172,0f,0f,100,default(Color),1.2f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=.3f;Main.dust[index].velocity+=projectile.velocity*.5f;Main.dust[index].position.X-=x;Main.dust[index].position.Y-=y;}
			if(Main.rand.Next(8)==0){int margin=6,index=Dust.NewDust(projectile.position+new Vector2(margin),projectile.width-margin*2,projectile.height-margin*2,172,0f,0f,100,default(Color),.75f);Main.dust[index].velocity*=.5f;Main.dust[index].velocity+=projectile.velocity*.5f;}
		}
	}

	private static void ExecuteStyle198Player(Projectile p,int owner,int direction,int heldProjectile,int dummyTime,bool charging,bool mutate)
	{
		Player player=Main.player[owner];Vector2 savedLocation=player.itemLocation;player.ChangeDir(direction);player.heldProj=heldProjectile;if(charging){int useAnimation=player.HeldItem.useAnimation;if(p.ai[1]==30f)SoundEngine.PlaySound(SoundID.DeadCellsFlintCharge,player.Center);player.itemAnimationMax=useAnimation;player.SetDummyItemTime(dummyTime);player.itemLocation.Y+=Main.rand.Next(2);if(Main.rand.Next(10)==0)Dust.NewDustPerfect(player.itemLocation+new Vector2(41*player.direction,-41f*player.gravDir).RotatedBy(player.itemRotation)+Main.rand.NextVector2Circular(12f,12f),228,new Vector2(0f,Main.rand.NextFloat()*-8f-2f),127,new Color(255,180,0,0),1.3f+Main.rand.NextFloat()).noGravity=true;}else player.SetDummyItemTime(dummyTime);if(!mutate)player.itemLocation=savedLocation;
	}

	private static void ExecuteStyle195Audio(Projectile p,float volume,float pitch)
	{
		ActiveSound active=SoundEngine.GetActiveSound(SlotId.FromFloat(p.localAI[2]));if(active==null&&volume!=0f){SlotId slot=SoundEngine.PlayTrackedLoopedSound(SoundID.JimsDrone,p.Center,new ProjectileAudioTracker(p).IsActiveAndInGame);p.localAI[2]=slot.ToFloat();active=SoundEngine.GetActiveSound(slot);}if(active!=null){active.Volume=volume;active.Position=p.Center;active.Pitch=pitch;}
	}

	private static void ExecuteStyle195Presentation(Projectile p,bool local,float down)
	{
		if(local)Main.DroneCameraTracker.Track(p);Lighting.AddLight(p.Center,Vector3.One*.3f);if(down!=48f)for(int i=0;i<2;i++)if(Main.rand.NextFloat()<.66f){Vector2 point=p.position+new Vector2(0f,down)+new Vector2(p.width/2f,p.height);Vector2 v=Main.rand.NextVector2CircularEdge(2.5f,1f)*.5f;if(v.Y>0f)v.Y*=-1f;Dust.NewDustPerfect(point,Main.rand.Next(2)==0?31:16,v,127);}p.CheckSectionsInCaseOwnerIsWatching();
	}

	private static void ExecuteStyle136Presentation(Projectile projectile,int npcIndex)
	{
		NPC npc=Main.npc[npcIndex];float start=Math.Min(projectile.ai[0]/40f,1f),end=Math.Max((projectile.ai[0]-38f)/40f,0f);Vector2 direction=projectile.rotation.ToRotationVector2();DelegateMethods.v3_1=new Vector3(1.2f,1f,.3f);Utils.PlotTileLine(projectile.Center+direction*400f*end,projectile.Center+direction*400f*start,16f,DelegateMethods.CastLight);Utils.PlotTileLine(projectile.Center+direction.RotatedBy(.19634954631328583)*400f*end,projectile.Center+direction.RotatedBy(.19634954631328583)*400f*start,16f,DelegateMethods.CastLight);Utils.PlotTileLine(projectile.Center+direction.RotatedBy(-.19634954631328583)*400f*end,projectile.Center+direction.RotatedBy(-.19634954631328583)*400f*start,16f,DelegateMethods.CastLight);
		if(end==0f&&start>.1f)for(int i=0;i<3;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6);dust.fadeIn=1.5f;dust.velocity=direction.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/12f))*(.5f+Main.rand.NextFloat()*2.5f)*15f+npc.velocity*2f;dust.noLight=true;dust.noGravity=true;dust.alpha=200;}
		if(Main.rand.Next(5)==0&&projectile.ai[0]>=15f){Gore gore=Gore.NewGoreDirect(projectile.Center+direction*300f-Utils.RandomVector2(Main.rand,-20f,20f),Vector2.Zero,61+Main.rand.Next(3),.5f);gore.velocity*=.3f;gore.velocity+=direction*4f;}
		Dust trail=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31);trail.fadeIn=1.5f;trail.scale=.4f;trail.velocity=direction.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/12f))*(.5f+Main.rand.NextFloat()*2.5f)*15f+npc.velocity*2f;trail.velocity*=.3f;trail.noLight=true;trail.noGravity=true;float amount=Main.rand.NextFloat();trail.position=Vector2.Lerp(projectile.Center+direction*400f*end,projectile.Center+direction*400f*start,amount)+direction.RotatedBy(1.5707963705062866)*(20f+100f*(amount-.5f));
	}

	private static void ExecuteStyle135Presentation(Projectile projectile)
	{
		Projectile temporary=new Projectile();temporary.SetDefaults(projectile.type);temporary.aiStyle=135;temporary.ai[0]=projectile.ai[0]-1f;temporary.Center=projectile.Center;temporary.__PortDiagAI();
	}

	private static void ExecuteStyle83Presentation(Projectile projectile)
	{
		for(int i=0;i<2;i++){float angle=MathHelper.Clamp((float)Main.rand.NextDouble()-.5f,-.5f,.5f);Vector2 offset=new Vector2(-projectile.width*.65f*projectile.scale,0f).RotatedBy(angle*(MathF.PI*2f)).RotatedBy(projectile.velocity.ToRotation());int index=Dust.NewDust(projectile.Center-Vector2.One*5f,10,10,229,-projectile.velocity.X/3f,-projectile.velocity.Y/3f,150,Color.Transparent,.7f);Main.dust[index].velocity=Vector2.Zero;Main.dust[index].position=projectile.Center+offset;Main.dust[index].noGravity=true;}
	}

	private static void ExecuteStyle65Presentation(Projectile projectile)
	{
		const int count=6;for(int i=0;i<count;i++){Vector2 point=Vector2.Normalize(projectile.velocity)*new Vector2(projectile.width/2f,projectile.height)*.75f;point=point.RotatedBy((i-(count/2-1))*Math.PI/count)+projectile.Center;Vector2 random=((float)(Main.rand.NextDouble()*MathF.PI)-MathF.PI/2f).ToRotationVector2()*Main.rand.Next(3,8);int index=Dust.NewDust(point+random,0,0,172,random.X*2f,random.Y*2f,100,default(Color),1.4f);Main.dust[index].noGravity=true;Main.dust[index].noLight=true;Main.dust[index].velocity/=4f;Main.dust[index].velocity-=projectile.velocity;}
	}

	private static void ExecuteStyle52Presentation(Projectile projectile)
	{
		int count=projectile.type==305?3:5,dustType=projectile.type==305?183:175;float step=projectile.type==305?.334f:.2f,scale=projectile.type==305?1.1f:1.3f;for(int i=0;i<count;i++){float x=projectile.velocity.X*step*i,y=-projectile.velocity.Y*step*i;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,default(Color),scale);Main.dust[index].noGravity=true;Main.dust[index].velocity*=0f;Main.dust[index].position.X-=x;Main.dust[index].position.Y-=y;}
	}

	private static void ExecuteStyle59Presentation(Projectile projectile)
	{
		for(int i=0;i<5;i++){float x=projectile.velocity.X*.2f*i,y=-projectile.velocity.Y*.2f*i;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,175,0f,0f,100,default(Color),1.3f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=0f;Main.dust[index].position.X-=x;Main.dust[index].position.Y-=y;}
	}

	private static void ExecuteStyle114Presentation(Projectile projectile,bool sync)
	{
		if(sync){PortalHelper.SyncPortalSections(projectile.Center,1);return;}if(projectile.alpha==0){Color color=PortalHelper.GetPortalColor(projectile.owner,(int)projectile.ai[1]);Lighting.AddLight(projectile.Center+projectile.velocity*3f,color.ToVector3()*.5f);}
	}

	private static void ExecuteStyle196Presentation(Projectile projectile,bool initialSound)
	{
		if(projectile.aiStyle==30){ExecuteStyle30Presentation(projectile);return;}
		if(projectile.aiStyle==42){Lighting.AddLight(projectile.position,.35f,.35f,.1f);return;}
		if(projectile.aiStyle==127){ExecuteStyle127Presentation(projectile,initialSound);return;}
		if(projectile.aiStyle==80){ExecuteStyle80Presentation(projectile);return;}
		if(projectile.aiStyle==82){ExecuteStyle82Presentation(projectile);return;}
		if(projectile.aiStyle==119){ExecuteStyle119Presentation(projectile);return;}
		if(initialSound)SoundEngine.PlaySound(SoundID.Item17,projectile.Center);Vector3 color=projectile.type==1116?new Vector3(0f,.6f,.6f):new Vector3(.5f,0f,.2f);if(projectile.type==1116)Lighting.AddLight(projectile.Center,color*Utils.Remap(projectile.timeLeft,120f,0f,1f,0f));else if(projectile.ai[0]>=10f)Lighting.AddLight(projectile.Center,color);
	}

	private static void ExecuteStyle161Presentation(Projectile projectile,int owner,bool changeDirection,bool playSound)
	{
		if(projectile.aiStyle==51){ExecuteStyle51Presentation(projectile,owner!=0,changeDirection);return;}
		Player player=Main.player[owner];if(changeDirection)player.ChangeDir(projectile.velocity.X>0f?1:-1);player.heldProj=projectile.whoAmI;if(projectile.type!=1127)return;Color color=new Color(32,108,0,0);Lighting.AddLight(projectile.Center,color.ToVector3());float angle=projectile.rotation-MathF.PI/2f;Vector2 point=projectile.position+Vector2.UnitY*projectile.gfxOffY;int duration=(int)(16f*projectile.ai[1])+5;float travel=Math.Min(projectile.ai[0],(int)(16f*projectile.ai[1]));point+=angle.ToRotationVector2()*Utils.Remap(projectile.ai[1],1f,1f/3f,10f,Utils.Remap(projectile.ai[0],0f,duration,30f,90f));point+=projectile.velocity*Math.Max(0f,projectile.ai[0]-travel);int dust=Dust.NewDust(point,projectile.width,projectile.height,157);Main.dust[dust].noGravity=true;Main.dust[dust].velocity=projectile.velocity*Main.rand.NextFloat();Main.dust[dust].scale=1f+Main.rand.NextFloat()*.5f*Utils.Remap(projectile.ai[1],1f,1f/3f,.75f,.5f);if(playSound)SoundEngine.PlaySound(SoundID.Item1,projectile.Center);
	}

	private static void ExecuteStyle182Presentation(Projectile projectile,bool initialSound)
	{
		if(projectile.aiStyle==55){ExecuteStyle55Presentation(projectile);return;}
		if(initialSound){SoundEngine.PlaySound(SoundID.Item169,projectile.Center);return;}Player player=Main.player[projectile.owner];float progress=Utils.GetLerpValue(0f,1f,projectile.localAI[0]/60f,true);if(projectile.localAI[0]/60f<1f){FinalFractalHelper.FinalFractalProfile profile=FinalFractalHelper.GetFinalFractalProfile((int)projectile.ai[1]);Vector2 direction=(projectile.rotation-MathF.PI/2f).ToRotationVector2();int count=1+(int)(projectile.velocity.Length()/100f);count=(int)(count*Utils.GetLerpValue(0f,.5f,progress,true)*Utils.GetLerpValue(1f,.5f,progress,true));if(count<1)count=1;for(int i=0;i<count;i++)profile.dustMethod(projectile.Center+direction*profile.trailWidth*MathHelper.Lerp(.5f,1f,Main.rand.NextFloat()),projectile.rotation-MathF.PI/2f+MathF.PI/2f*projectile.spriteDirection,player.velocity);Vector3 color=profile.trailColor.ToVector3();Lighting.AddLight(projectile.Center,color*.5f*projectile.Opacity);Lighting.AddLight(player.MountedCenter,Vector3.Lerp(Vector3.One,color,.7f)*projectile.Opacity*.15f);}
	}

	private static void ExecuteStyle87Presentation(Projectile projectile)
	{
		float count=projectile.width*projectile.height*.0045f;for(int i=0;i<count;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,75,0f,0f,100);Main.dust[index].noGravity=true;Main.dust[index].velocity*=.5f;Main.dust[index].velocity.Y-=.5f;Main.dust[index].scale=1.4f;Main.dust[index].position.X+=6f;Main.dust[index].position.Y-=2f;}
	}

	private static void ExecuteStyle69Player(Projectile projectile,int owner,int direction)
	{
		Player player=Main.player[owner];Vector2 delta=player.Center-projectile.Center;player.SetDummyItemTime(10);player.ChangeDir(direction);player.itemRotation=(delta*-direction).ToRotation();
	}

	private static void ExecuteStyle76Local(Projectile projectile,int owner,bool channel)
	{
		Player player=Main.player[owner];player.heldProj=projectile.whoAmI;player.mount.AimAbility(player,projectile.position);if(!channel)player.mount.UseAbility(player,projectile.position,false);
	}

	private static void ExecuteStyle76Remote(Projectile projectile,int owner,int type,bool charging)
	{
		Player player=Main.player[owner];player.heldProj=projectile.whoAmI;if(type==441&&!charging)player.mount.StartAbilityCharge(player);else if(type==453&&!player.mount.AbilityActive)player.mount.UseAbility(player,projectile.position,false);player.mount.AimAbility(player,projectile.position);
	}

	private static bool ExecuteStyle17Placement(Projectile projectile,int x,int y,int style,int direction)
	{
		TileObject data;if(!TileObject.CanPlace(x,y,85,style,direction,out data)||!TileObject.Place(data))return false;NetMessage.SendObjectPlacement(-1,x,y,data.type,data.style,data.alternate,data.random,direction);SoundEngine.PlaySound(0,x*16,y*16);int sign=Sign.ReadSign(x,y);if(sign>=0){Sign.TextSign(sign,projectile.miscText);NetMessage.SendData(47,-1,-1,null,sign,0f,(int)(byte)new BitsByte(true));}return true;
	}

	private static void ExecuteStyle18Presentation(Projectile projectile,int kind)
	{
		if(kind==0){SoundEngine.PlaySound(SoundID.Item8,projectile.position);return;}
		if(kind==1){Lighting.AddLight(projectile.Center,.3f,.25f,.1f);return;}
		if(kind==2){for(int i=0;i<6;i++){Dust dust=Dust.NewDustDirect(projectile.Bottom,1,1,269,Main.rand.Next(-10,11),Main.rand.Next(-10,11),100,Color.White,1.5f);dust.noLight=true;dust.noGravity=true;}return;}
		if(kind==3){if(projectile.ai[0]==2f&&Main.rand.Next(5)==0){Gore gore=Gore.NewGoreDirect(projectile.TopLeft+Main.rand.NextVector2Square(0f,1f)*projectile.Size,new Vector2(projectile.velocity.X*1.5f,-Main.rand.NextFloat()*16f),Utils.SelectRandom<int>(Main.rand,1007,1008,1008));gore.timeLeft=60;gore.alpha=50;gore.velocity.X+=projectile.velocity.X;}if(Main.rand.Next(15)==0){Dust dust=Dust.NewDustDirect(projectile.Left,projectile.width,4,269,0f,0f,0,Color.White,1.2f);dust.velocity.X=projectile.velocity.X*.5f;dust.velocity.Y=.5f+projectile.velocity.Y*.25f;dust.noLight=true;}return;}
		for(int i=0;i<2;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,27,0f,0f,100);Main.dust[dust].noGravity=true;}
	}

	private static void ExecuteStyle107Presentation(Projectile projectile,int kind,int index)
	{
		if(kind==0){Lighting.AddLight(projectile.Center,.5f,.1f,.3f);return;}
		if(kind==1){float scale=.5f;if(projectile.timeLeft<120)scale=1.1f;if(projectile.timeLeft<60)scale=1.6f;Dust dust=Main.dust[Dust.NewDust(projectile.Center,0,0,27,0f,-2f)];dust.position=projectile.Center+Vector2.UnitY.RotatedBy(index*MathF.PI*2f/3f+projectile.ai[1])*10f;dust.noGravity=true;dust.velocity=projectile.DirectionFrom(dust.position);dust.scale=scale;dust.fadeIn=.5f;dust.alpha=200;return;}
		for(int i=0;i<10;i++){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,Utils.SelectRandom<int>(Main.rand,27,6),0f,-2f)];dust.noGravity=true;if(dust.position!=projectile.Center)dust.velocity=projectile.DirectionTo(dust.position)*3f;}
	}

	private static void ExecuteStyle128Presentation(Projectile projectile,bool sound,int kind)
	{
		Color color=Color.White;if(kind==0){if(sound)SoundEngine.PlaySound(SoundID.Item60,projectile.Center);if(projectile.localAI[1]<30f){float amount=Main.rand.NextFloat();Vector2 shape=new Vector2(MathHelper.Lerp(.1f,1f,Main.rand.NextFloat()),MathHelper.Lerp(-.5f,.9f,amount));shape.X*=MathHelper.Lerp(2.2f,.6f,amount);shape.X*=-1f;Vector2 offset=new Vector2(2f,10f);Vector2 point=projectile.Center+new Vector2(60f,200f)*shape*.5f+offset;Dust dust=Main.dust[Dust.NewDust(point,0,0,269)];dust.position=point;dust.customData=projectile.Center+offset;dust.fadeIn=1f;dust.scale=.3f;if(shape.X>-1.2f)dust.velocity.X=1f+Main.rand.NextFloat();dust.velocity.Y=Main.rand.NextFloat()*-.5f-1f;}return;}if(projectile.alpha==0)Lighting.AddLight(projectile.Center,color.ToVector3()*.5f);for(int i=0;i<2;i++)if(Main.rand.Next(10)==0){Vector2 velocity=Vector2.UnitY.RotatedBy(i*MathF.PI).RotatedBy(projectile.rotation);Dust dust=Main.dust[Dust.NewDust(projectile.Center,0,0,267,0f,0f,225,color,1.5f)];dust.noGravity=true;dust.noLight=true;dust.scale=projectile.Opacity*projectile.localAI[0];dust.position=projectile.Center;dust.velocity=velocity*2.5f;}for(int i=0;i<2;i++)if(Main.rand.Next(10)==0){Vector2 velocity=Vector2.UnitY.RotatedBy(i*MathF.PI);Dust dust=Main.dust[Dust.NewDust(projectile.Center,0,0,267,0f,0f,225,color,1.5f)];dust.noGravity=true;dust.noLight=true;dust.scale=projectile.Opacity*projectile.localAI[0];dust.position=projectile.Center;dust.velocity=velocity*2.5f;}
	}

	private static void ExecuteStyle129Presentation(Projectile projectile,int index)
	{
		float scale=.5f;if(projectile.timeLeft<120)scale=1.1f;if(projectile.timeLeft<60)scale=1.6f;Dust dust=Main.dust[Dust.NewDust(projectile.Center,0,0,27,0f,-2f)];dust.position=projectile.Center+Vector2.UnitY.RotatedBy(index*MathF.PI*2f/3f+projectile.ai[1])*10f;dust.noGravity=true;dust.velocity=projectile.DirectionFrom(dust.position);dust.scale=scale;dust.fadeIn=.5f;dust.alpha=200;
	}

	private static void ExecuteStyle105Presentation(Projectile projectile,float factor)
	{
		Lighting.AddLight(projectile.Center,.2f*factor,.275f*factor,.075f*factor);
	}

	private static void ExecuteStyle154Presentation(Projectile projectile,int kind)
	{
		if(kind==0){Main.CurrentFrameFlags.HadAnActiveInteractableProjectile=true;return;}new Terraria.GameContent.VoidLensHelper(projectile).Update();
	}

	private static void ExecuteStyle20Presentation(Projectile projectile,int kind,bool pick)
	{
		Player player=Main.player[projectile.owner];if(kind==0){SoundEngine.PlaySound(pick?SoundID.Item190:SoundID.Item189,projectile.position);return;}if(kind==1){if(projectile.velocity.X>0f)player.ChangeDir(1);else if(projectile.velocity.X<0f)player.ChangeDir(-1);player.ChangeDir(projectile.direction);player.heldProj=projectile.whoAmI;player.SetDummyItemTime(2);player.itemRotation=(float)Math.Atan2(projectile.velocity.Y*projectile.direction,projectile.velocity.X*projectile.direction);return;}int dust=Dust.NewDust(projectile.position+projectile.velocity*Main.rand.Next(6,10)*.1f,projectile.width,projectile.height,31,0f,0f,80,default(Color),1.4f);Main.dust[dust].position.X-=4f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=.2f;Main.dust[dust].velocity.Y=-Main.rand.Next(7,13)*.15f;
	}

	private static void ExecuteStyle71Presentation(Projectile projectile)
	{
		const int count=6;for(int i=0;i<count;i++){Vector2 point=Vector2.Normalize(projectile.velocity)*new Vector2(projectile.width,projectile.height)/2f;point=point.RotatedBy((i-(count/2-1))*Math.PI/count)+projectile.Center;Vector2 offset=((float)(Main.rand.NextDouble()*3.1415927410125732)-MathF.PI/2f).ToRotationVector2()*Main.rand.Next(3,8);int dust=Dust.NewDust(point+offset,0,0,217,offset.X*2f,offset.Y*2f,100,default(Color),1.4f);Main.dust[dust].noGravity=true;Main.dust[dust].noLight=true;Main.dust[dust].velocity/=4f;Main.dust[dust].velocity-=projectile.velocity;}Lighting.AddLight((int)projectile.Center.X/16,(int)projectile.Center.Y/16,.1f,.4f,.6f);
	}

	private static void ExecuteStyle171Presentation(Projectile projectile)
	{
		int alpha=projectile.alpha;projectile.alpha=0;Color color=projectile.type==1039?projectile.GetConstellationColor():projectile.GetFairyQueenWeaponsColor();projectile.alpha=alpha;for(int i=0;i<3;i++){Dust dust=Dust.NewDustPerfect(projectile.Center,267,Main.rand.NextVector2CircularEdge(3f,3f)*(Main.rand.NextFloat()*.5f+.5f),0,color);dust.scale*=1.2f;dust.noGravity=true;}
	}

	private static void ExecuteStyle11Presentation(Projectile projectile)
	{
		int type=projectile.type==86?73:projectile.type==87?74:56;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,type,0f,0f,200,default(Color),.8f);Main.dust[index].velocity*=.3f;Main.dust[index].shader=GameShaders.Armor.GetSecondaryShader(Main.player[projectile.owner].cLight,Main.player[projectile.owner]);
	}

	private static void ExecuteStyle132Presentation(Projectile projectile)
	{
		float timer=projectile.localAI[0],stage=projectile.localAI[1];if(stage==0f){if(timer==0f)SoundEngine.PlayTrackedSound(SoundID.DD2_DefeatScene,projectile.Center);if(timer==105f)for(int i=0;i<20;i++){float amount=i/20f;Vector2 velocity=new Vector2(Main.rand.NextFloat()*10f,0f).RotatedBy(amount*-MathF.PI+Main.rand.NextFloat()*.1f-.05f);Gore gore=Gore.NewGoreDirect(projectile.Center+velocity*3f,velocity,Utils.SelectRandom<int>(Main.rand,1027,1028,1029,1030));if(gore.velocity.Y>0f)gore.velocity*=-.5f;if(gore.velocity.Y< -5f)gore.velocity.Y*=.8f;gore.velocity.Y*=1.1f;gore.velocity.X*=.88f;}if(!Main.dedServ){if(!Filters.Scene["CrystalDestructionVortex"].IsActive())Filters.Scene.Activate("CrystalDestructionVortex",default(Vector2));if(!Filters.Scene["CrystalDestructionColor"].IsActive())Filters.Scene.Activate("CrystalDestructionColor",default(Vector2));float intensity=Math.Min(1f,timer/120f);Filters.Scene["CrystalDestructionColor"].GetShader().UseIntensity(intensity);Filters.Scene["CrystalDestructionVortex"].GetShader().UseIntensity(intensity*2f).UseProgress(0f).UseTargetPosition(projectile.Center);}}else if(stage==1f&&!Main.dedServ){if(!Filters.Scene["CrystalDestructionVortex"].IsActive())Filters.Scene.Activate("CrystalDestructionVortex",default(Vector2));if(!Filters.Scene["CrystalDestructionColor"].IsActive())Filters.Scene.Activate("CrystalDestructionColor",default(Vector2));Filters.Scene["CrystalDestructionColor"].GetShader().UseIntensity(1f);Filters.Scene["CrystalDestructionVortex"].GetShader().UseIntensity(2f).UseProgress(0f).UseTargetPosition(projectile.Center);}else if(stage==2f&&Main.netMode!=2)Filters.Scene["CrystalDestructionVortex"].GetShader().UseIntensity(2f).UseProgress(timer/300f*30f);else if(stage==3f&&!Main.dedServ){Filters.Scene.Deactivate("CrystalDestructionVortex");Filters.Scene.Deactivate("CrystalDestructionColor");}if(stage>=1f)for(int i=0;i<1+(int)(-projectile.velocity.Y);i++)if(Main.rand.Next(2)==0){float y=Main.rand.NextFloat()*(-projectile.velocity.Y);Vector2 offset=new Vector2(Main.rand.NextFloat()*.1f-.05f,0f);offset.X+=(float)Math.Sin((projectile.position.Y+y)*.01f+6.2831854820251465*(Main.rand.Next(3)/3.0))*.5f;offset.X=MathHelper.Lerp(Main.rand.NextFloat()-.5f,offset.X,MathHelper.Clamp(-projectile.velocity.Y,0f,1f));offset.Y=.5f-Math.Abs(offset.X);offset*=new Vector2(100f,50f);offset.Y+=y;Dust dust=Dust.NewDustPerfect(projectile.Center+offset,27,Vector2.Zero,0,Color.White*.1f,1.1f);dust.velocity.Y=Main.rand.NextFloat()*2f;dust.fadeIn=.1f;}
	}

	private static void ExecuteStyle152Sound(Projectile projectile,int sound)
	{
		SoundEngine.PlaySound(sound==1?SoundID.Item1:SoundID.Item9,projectile.position);
	}

	private static void ExecuteStyle152Presentation(Projectile projectile,int type,bool initial,Vector2 velocity)
	{
		if(type==977||type==1045){if(Main.rand.Next(8)==0){Dust dust=Dust.NewDustDirect(projectile.Center,0,0,type==977?172:229,velocity.X*.1f,velocity.Y*.1f,100,default(Color),.9f);dust.noGravity=true;dust.position=projectile.Center;dust.velocity=Main.rand.NextVector2Circular(1f,1f)+velocity*.5f;}return;}if(type!=976)return;if(Main.rand.Next(3)==0){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,40,0f,0f,0,default(Color),1.2f);dust.noGravity=true;dust.velocity=velocity*.5f;}if(initial){Vector2 direction=velocity.SafeNormalize(Vector2.UnitY);for(int i=0;i<10;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,40,0f,0f,0,default(Color),.7f).velocity=direction.RotatedBy(Main.rand.NextFloat()*MathF.PI*2f*.25f)*(Main.rand.NextFloat()*3f);}
	}

	private static void ExecuteStyle36Presentation(Projectile projectile)
	{
		for(int i=0;i<3;i++){float x=projectile.velocity.X/3f*i,y=projectile.velocity.Y/3f*i;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,184);Main.dust[index].position.X=projectile.Center.X-x;Main.dust[index].position.Y=projectile.Center.Y-y;Main.dust[index].velocity*=0f;Main.dust[index].scale=.5f;}
	}

	private static void ExecuteStyle73Presentation(Projectile projectile)
	{
		projectile.__PortDiagAI();
	}

	private static void ExecuteStyle164Presentation(Projectile projectile)
	{
		SoundEngine.PlaySound(SoundID.AbigailUpgrade,projectile.Center);
	}

	private static void ExecuteStyle111Presentation(Projectile projectile,float radius,float timer)
	{
		if(projectile.aiStyle==54){if(Main.myPlayer>=0&&Main.myPlayer<Main.player.Length)Main.player[Main.myPlayer].raven=false;return;}
		if(projectile.aiStyle==125){ExecuteStyle125Player(projectile);return;}
		if(projectile.aiStyle==126){ExecuteStyle126Presentation(projectile,(int)radius);return;}
		if(projectile.aiStyle==157){ExecuteStyle157Presentation(projectile,(int)radius);return;}
		if(projectile.aiStyle==145){ExecuteStyle145Presentation(projectile,(int)radius);return;}
		if(projectile.aiStyle==192){ExecuteStyle192Presentation(projectile,timer);return;}
		int dustType=163;if(projectile.ai[2]==1f){float amount=(float)Math.Sin(timer%120f*MathF.PI*2f/120f)*.5f+.5f;if(Main.rand.NextFloat()<amount)dustType=70;}if(Main.rand.Next(4)==0){Vector2 direction=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));float speed=Main.rand.Next(3,9);direction.Normalize();int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100);Main.dust[index].noGravity=true;Main.dust[index].position=projectile.Center+direction*radius;if(Main.rand.Next(8)==0){Main.dust[index].velocity=direction*-speed*3f;Main.dust[index].scale+=.5f;}else Main.dust[index].velocity=direction*-speed;}if(Main.rand.Next(2)==0){Vector2 direction=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));float speed=Main.rand.Next(3,9);direction.Normalize();int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,default(Color),1.5f);Main.dust[index].noGravity=true;Main.dust[index].position=projectile.Center+direction*30f;if(Main.rand.Next(8)==0){Main.dust[index].velocity=direction*-speed*3f;Main.dust[index].scale+=.5f;}else Main.dust[index].velocity=direction*-speed;}
	}

	private static void ExecuteStyle125Player(Projectile projectile)
	{
		Player player=Main.player[projectile.owner];if(projectile.owner==Main.myPlayer&&Main.mouseRight&&Main.mouseRightRelease){player.mouseInterface=true;Main.blockMouse=true;}int direction=Math.Sign(player.velocity.X);if(direction!=0)player.ChangeDir(direction);player.heldProj=projectile.whoAmI;player.SetDummyItemTime(2);player.itemRotation=0f;
	}

	private static void ExecuteStyle13Host(Projectile projectile,int stage,int owner,int dummy,int direction,float rotation)
	{
		Player player=Main.player[owner];
		if(stage==0){if(dummy!=0)player.SetDummyItemTime(5);if(direction!=0)player.ChangeDir(direction);return;}
		if(stage==1){Collision.HitTilesInACircle(new Vector2(projectile.position.X-100f,projectile.position.Y-100f),projectile.velocity,200,200);SoundEngine.PlaySound(SoundID.Item14,projectile.position);return;}
		if(stage==2)player.itemRotation=rotation;
	}

	private static void ExecuteStyle27Presentation(Projectile projectile,int bits)
	{
		if((bits&1)!=0){float amount=Utils.Remap(projectile.localAI[0],2f,0f,1f,0f);if(Main.rand.Next(2)==0&&Main.rand.NextFloat()+.2f<amount){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y+4f),8,8,27,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1f+.6f*Main.rand.NextFloat());Main.dust[d].velocity*=-.5f;Main.dust[d].position+=Main.dust[d].velocity*5f;Main.dust[d].position+=Main.rand.NextVector2Circular(16f,16f);Main.dust[d].velocity*=-1f;}}
		if((bits&2)!=0)for(int i=5;i<25;i++){float x=projectile.velocity.X*(30f/i)*80f,y=projectile.velocity.Y*(30f/i)*80f;int d=Dust.NewDust(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,27,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),.9f);Main.dust[d].velocity*=.25f;Main.dust[d].velocity-=projectile.velocity*5f;}
		if((bits&4)!=0){int kind=Main.rand.Next(3);int d=Dust.NewDust(new Vector2(projectile.position.X-projectile.velocity.X*4f+2f,projectile.position.Y+2f-projectile.velocity.Y*4f),8,8,kind==0?15:kind==1?57:58,0f,0f,100,default(Color),1.25f);Main.dust[d].velocity*=.1f;}
		if((bits&8)!=0){Vector2 p=new Vector2(projectile.position.X-projectile.velocity.X*4f+2f,projectile.position.Y+2f-projectile.velocity.Y*4f);int d=Dust.NewDust(p,8,8,107,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.25f);Main.dust[d].velocity*=-.25f;d=Dust.NewDust(p,8,8,107,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.25f);Main.dust[d].velocity*=-.25f;Main.dust[d].position-=projectile.velocity*.5f;}
		if((bits&16)!=0){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y+4f),8,8,27,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),.6f);Main.dust[d].velocity*=-.25f;}
		if((bits&32)!=0){int d=Dust.NewDust(new Vector2(projectile.position.X-projectile.velocity.X*5f+2f,projectile.position.Y+2f-projectile.velocity.Y*5f),8,8,64,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.5f);Main.dust[d].velocity*=-.25f;Main.dust[d].noGravity=true;}
		if((bits&64)!=0)SoundEngine.PlaySound(projectile.type==132?SoundID.Item60:SoundID.Item8,projectile.position);
	}

	private static void ExecuteStyle28Presentation(Projectile projectile,int bits)
	{
		if((bits&1)!=0){Vector2 p=projectile.position-projectile.velocity.SafeNormalize(Vector2.Zero)*5f;int d=Dust.NewDust(p,projectile.width,projectile.height,2,projectile.velocity.X,projectile.velocity.Y,0,default(Color),.7f+Main.rand.Next(-5,5)*.01f);Main.dust[d].alpha=50;Main.dust[d].fadeIn=.5f;Main.dust[d].noGravity=true;Main.dust[d].velocity=projectile.velocity*.25f;}
		if((bits&2)!=0){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,219,projectile.velocity.X,projectile.velocity.Y,0,default(Color),.35f+Main.rand.Next(-5,5)*.01f);Main.dust[d].noGravity=true;Main.dust[d].velocity=projectile.velocity*1.5f;}
		if((bits&4)!=0)for(int i=0;i<3;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,137,projectile.velocity.X,projectile.velocity.Y,Main.rand.Next(0,101),default(Color),1f+Main.rand.Next(-20,40)*.01f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;}
		if((bits&8)!=0)for(int i=0;i<2;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,92,projectile.velocity.X,projectile.velocity.Y,50,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;}
		if((bits&16)!=0)for(int i=0;i<3;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,92,projectile.velocity.X,projectile.velocity.Y,50,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;}
		if((bits&32)!=0)for(int i=0;i<3;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,185,projectile.velocity.X,projectile.velocity.Y,50,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;}
		if((bits&64)!=0)for(int i=0;i<6;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,106,projectile.velocity.X,projectile.velocity.Y,100);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.1f+Main.rand.Next(4)*.1f;Main.dust[d].scale*=1f+Main.rand.Next(5)*.1f;}
		if((bits&128)!=0){for(int i=0;i<10;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,219,projectile.velocity.X,projectile.velocity.Y,0,default(Color),.4f+Main.rand.Next(-20,40)*.01f);Main.dust[d].noGravity=true;Main.dust[d].velocity=(projectile.velocity*.5f).RotatedByRandom(.5);}SoundEngine.PlaySound(SoundID.Item60,projectile.position);}
		if((bits&256)!=0)ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.DeadCellsBarnacleShotFiring,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=projectile.velocity});
		if((bits&512)!=0)SoundEngine.PlaySound(SoundID.Item28,projectile.position);
	}

	private static void ExecuteStyle90Presentation(Projectile projectile,bool scan)
	{
		Lighting.AddLight(projectile.position,.35f,.35f,.1f);if(!scan)return;int radius=17;if((projectile.Center-Main.player[Main.myPlayer].Center).Length()>=Main.screenWidth+radius*16)return;int cx=(int)projectile.Center.X/16,cy=(int)projectile.Center.Y/16;for(int x=cx-radius;x<=cx+radius;x++)for(int y=cy-radius;y<=cy+radius;y++)if(Main.rand.Next(4)==0&&new Vector2(cx-x,cy-y).Length()<radius&&x>0&&x<Main.maxTilesX-1&&y>0&&y<Main.maxTilesY-1&&Main.tile[x,y]!=null&&Main.tile[x,y].active()&&Main.IsTileSpelunkable(Main.tile[x,y])){int d=Dust.NewDust(new Vector2(x*16,y*16),16,16,204,0f,0f,150,default(Color),.3f);Main.dust[d].fadeIn=.75f;Main.dust[d].velocity*=.1f;Main.dust[d].noLight=true;}
	}

	private static void ExecuteStyle89Presentation(Projectile projectile,int bits)
	{
		if((bits&1)!=0)SoundEngine.PlaySound(SoundID.Item123,projectile.position);
		if((bits&2)!=0)for(int i=0;i<2;i++){float speed=Main.rand.Next(2,4),scale=projectile.scale;if(i==1){scale*=.42f;speed*=-.75f;}Vector2 v=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));v.Normalize();int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,228,0f,0f,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].noLight=true;Main.dust[d].position=projectile.Center+v*204f*scale;if(Main.rand.Next(8)==0){Main.dust[d].velocity=v*-speed*2f;Main.dust[d].scale+=.5f;}else Main.dust[d].velocity=v*-speed;}
		if((bits&4)!=0){float speed=Main.rand.Next(1,3);Vector2 v=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));v.Normalize();int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,228,0f,0f,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].noLight=true;Main.dust[d].position=projectile.Center;if(Main.rand.Next(2)==0){Main.dust[d].velocity=v*speed*2f;Main.dust[d].scale+=.5f;}else Main.dust[d].velocity=v*speed;Main.dust[d].fadeIn=2f;}
		if((bits&8)!=0)Lighting.AddLight(projectile.Center,1.1f,.9f,.4f);
	}

	private static int ExecuteStyle149GolfStep(Projectile projectile)
	{
		BallStepResult step=GolfHelper.StepGolfBall(projectile,ref projectile.localAI[0]);
		return (int)step.State;
	}

	private static void ExecuteStyle149Presentation(Projectile projectile,int recipe)
	{
		if(recipe==481){bool? force=ProjectileID.Sets.ForcePlateDetection[135];if((!force.HasValue||force.Value)&&projectile.localAI[1]!=0f)Collision.SwitchTiles(projectile,projectile.position,projectile.width,projectile.height,projectile.oldPosition,4);}
		else if(recipe==482)projectile.CheckSectionsInCaseOwnerIsWatching();
	}

	private static void ExecuteStyle138Presentation(Projectile projectile,int recipe)
	{
		if(recipe==483)Lighting.AddLight(projectile.Center,.6f,.5f,.3f);
		else if(recipe==484)SoundEngine.PlayTrackedSound(SoundID.DD2_ExplosiveTrapExplode);
	}

	private static void ExecuteStyle134Presentation(Projectile projectile)
	{
		SoundEngine.PlayTrackedSound(SoundID.DD2_BallistaTowerShot,projectile.Center);
	}

	private static void ExecuteStyle130Presentation(Projectile p,bool loose)
	{
		float light=1f;int baseWidth=3,embers=1;if(p.type==665){light=1.2f;baseWidth=2;embers=2;}else if(p.type==667){light=1.5f;baseWidth=2;embers=3;}
		if(p.type!=663&&p.type!=665&&p.type!=667)return;
		Lighting.AddLight(p.Center,new Vector3(.4f,.2f,.1f)*light);Lighting.AddLight(p.Bottom+new Vector2(0f,-10f),new Vector3(.4f,.2f,.1f)*light);
		Rectangle foot=new Rectangle((int)p.position.X+p.width/4,(int)p.position.Y+p.height-16,p.width/4*baseWidth,6);if(p.direction==1)foot.X-=p.width/4;
		if(loose&&Main.rand.Next(2)==0){Dust d=Dust.NewDustDirect(foot.TopLeft()+new Vector2(-2f,-2f),foot.Width+4,foot.Height+4,270,-p.direction*2,-2f,200,new Color(255,255,255,0));d.fadeIn=.6f+Main.rand.NextFloat()*.6f;d.scale=.4f;d.noGravity=true;d.noLight=true;d.velocity=Vector2.Zero;d.velocity.X=-p.direction*Main.rand.NextFloat()*d.fadeIn;}
		Rectangle flame=new Rectangle((int)p.Center.X,(int)p.Bottom.Y,p.width/4,10);if(p.direction==-1)flame.X-=flame.Width;flame.X+=p.direction*4;flame.Y-=p.height-10;
		for(int i=0;i<embers;i++)if(Main.rand.Next(5)==0){Dust d=Dust.NewDustDirect(flame.TopLeft(),flame.Width,flame.Height,6);d.fadeIn=p.type==667?1.1f:1f;d.scale=1f;d.noGravity=true;d.noLight=true;d.velocity*=p.type==667?2.4f:2f;}
	}

	private static void ExecuteStyle137Presentation(Projectile p,int recipe,bool carried)
	{
		if(recipe==487){SoundEngine.PlayTrackedSound(SoundID.DD2_LightningAuraZap,p.Center);return;}
		object customData=carried&&p.owner>=0&&p.owner<Main.player.Length?Main.player[p.owner]:null;
		DelegateMethods.v3_1=new Vector3(.2f,.7f,1f);Utils.PlotTileLine(p.Center+Vector2.UnitX*-40f,p.Center+Vector2.UnitX*40f,80f,DelegateMethods.CastLightOpen);
		Vector2 source=new Vector2(p.Top.X,p.position.Y+40f);
		for(int i=0;i<4;i++)if(Main.rand.Next(6)==0){Vector2 unit=Main.rand.NextVector2Unit();if(Math.Abs(unit.X)>=.12f){Vector2 target=p.Center+unit*new Vector2((p.height-40)/2);if(!WorldGen.SolidTile((int)target.X/16,(int)target.Y/16)&&p.AI_137_LightningAura_CanHit(target)){Dust dust=Dust.NewDustDirect(target,0,0,226,0f,0f,100);dust.position=target;dust.velocity=(source-dust.position).SafeNormalize(Vector2.Zero);dust.scale=.7f;dust.fadeIn=1f;dust.noGravity=true;dust.noLight=true;dust.customData=customData;}}}
		if(!carried)for(int i=0;i<4;i++)if(Main.rand.Next(10)==0){Dust dust=Dust.NewDustDirect(source-new Vector2(8f,0f),16,p.height/2-40,226,0f,0f,100);dust.velocity*=.6f;dust.velocity+=Vector2.UnitY*-2f;dust.scale=.7f;dust.noGravity=true;dust.noLight=true;dust.customData=customData;}
	}

	private static void ExecuteStyle123Presentation(Projectile p)
	{
		if(p.type==641){Lighting.AddLight(p.Center,new Vector3(.3f,.9f,.7f)*p.Opacity);if(Main.rand.Next(2)==0){Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(p.Center-v*30f,0,0,229)];d.noGravity=true;d.position=p.Center-v*Main.rand.Next(10,21);d.velocity=v.RotatedBy(1.5707963705062866)*6f;d.scale=.5f+Main.rand.NextFloat();d.fadeIn=.5f;d.customData=p.Center;}if(Main.rand.Next(2)==0){Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(p.Center-v*30f,0,0,240)];d.noGravity=true;d.position=p.Center-v*30f;d.velocity=v.RotatedBy(-1.5707963705062866)*3f;d.scale=.5f+Main.rand.NextFloat();d.fadeIn=.5f;d.customData=p.Center;}if(p.ai[0]<0f){int index=Dust.NewDust(p.Center-Vector2.One*8f,16,16,229,p.velocity.X/2f,p.velocity.Y/2f);Main.dust[index].velocity*=2f;Main.dust[index].noGravity=true;Main.dust[index].scale=Utils.SelectRandom<float>(Main.rand,.8f,1.65f);Main.dust[index].customData=p;}}
		if(p.type==643&&p.alpha==0&&Main.rand.Next(15)==0){Dust d=Main.dust[Dust.NewDust(p.Top,0,0,261,0f,0f,100)];d.velocity.X=0f;d.noGravity=true;d.fadeIn=1f;d.position=p.Center+Vector2.UnitY.RotatedByRandom(6.2831854820251465)*(4f*Main.rand.NextFloat()+26f);d.scale=.5f;}
	}

	private static void ExecuteStyle138Reposition(Projectile projectile)
	{
		if(projectile.aiStyle==195)
		{
			float pulse=Utils.Remap(projectile.localAI[0],0f,5f,0f,1f)*Utils.Remap(projectile.localAI[0],5f,15f,1f,0f);
			float volume=MathHelper.Clamp(Math.Max(Utils.Remap(projectile.localAI[1],0f,100f,0f,25f),pulse*12f),0f,100f);
			float pitch=MathHelper.Clamp(Utils.Remap(projectile.localAI[1],0f,100f,-1f,1f)+pulse,-1f,1f);
			ExecuteStyle195Audio(projectile,volume,pitch);
			return;
		}
		Main.player[projectile.owner].accSentryBackpackGrabCooldown=2;
		SentryRepositionMethod.Invoke(projectile,null);
	}

	private static void ExecuteStyle126Presentation(Projectile projectile,int bits)
	{
		int sign=Math.Sign(projectile.velocity.Y),custom=sign==-1?0:1;
		if((bits&1)!=0)for(int i=0;i<3;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100);Main.dust[index].scale=.1f+Main.rand.Next(5)*.1f;Main.dust[index].fadeIn=1.5f+Main.rand.Next(5)*.1f;Main.dust[index].noGravity=true;Main.dust[index].position=projectile.Center+new Vector2(0f,-projectile.height/2).RotatedBy(projectile.rotation)*1.1f;}
		if((bits&2)!=0){if(projectile.localAI[1]==0f){int first=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Bottom+new Vector2(-50f,-10f),-Vector2.UnitY,projectile.type,projectile.damage,projectile.knockBack,projectile.owner);Main.projectile[first].localAI[1]=-1f;int second=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Bottom+new Vector2(50f,-10f),-Vector2.UnitY,projectile.type,projectile.damage,projectile.knockBack,projectile.owner);Main.projectile[second].localAI[1]=1f;}else{int direction=Math.Sign(projectile.localAI[1]);int child=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Bottom+new Vector2(50*direction,-10f),-Vector2.UnitY,projectile.type,projectile.damage,projectile.knockBack,projectile.owner);Main.projectile[child].localAI[1]=projectile.localAI[1]+direction;}}
		if((bits&4)!=0){for(int i=0;i<60;i++){int type=Utils.SelectRandom<int>(Main.rand,6,259,158);int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,type,0f,-2.5f*-sign);Main.dust[index].alpha=200;Main.dust[index].velocity*=new Vector2(.3f,2f);Main.dust[index].velocity.Y+=2*sign;Main.dust[index].scale+=Main.rand.NextFloat();Main.dust[index].position=new Vector2(projectile.Center.X,projectile.Center.Y+projectile.height*.5f*-sign);Main.dust[index].customData=custom;if(sign==-1&&Main.rand.Next(4)!=0)Main.dust[index].velocity.Y-=.2f;}SoundEngine.PlaySound(SoundID.Item34,projectile.position);}
		if((bits&8)==0)return;
		if(sign==1)for(int i=0;i<9;i++){int type=Utils.SelectRandom<int>(Main.rand,6,259,158);int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,type,0f,-2.5f*-sign);Main.dust[index].alpha=200;Main.dust[index].velocity*=new Vector2(.3f,2f);Main.dust[index].velocity.Y+=2*sign;Main.dust[index].scale+=Main.rand.NextFloat();Main.dust[index].position=new Vector2(projectile.Center.X,projectile.Center.Y+projectile.height*.5f*-sign);Main.dust[index].customData=custom;}
		int visible=(int)(projectile.ai[1]/60f*projectile.height)*3;if(visible>projectile.height)visible=projectile.height;Vector2 area=projectile.position+(sign==-1?new Vector2(0f,projectile.height-visible):Vector2.Zero),edge=projectile.position+(sign==-1?new Vector2(0f,projectile.height):Vector2.Zero);
		for(int i=0;i<6;i++)if(Main.rand.Next(3)<2){int index=Dust.NewDust(area,projectile.width,visible,6,0f,0f,90,default(Color),2.5f);Main.dust[index].noGravity=true;Main.dust[index].fadeIn=1f;if(Main.dust[index].velocity.Y>0f)Main.dust[index].velocity.Y*=-1f;if(Main.rand.Next(6)<3){Main.dust[index].position.Y=MathHelper.Lerp(Main.dust[index].position.Y,edge.Y,.5f);Main.dust[index].velocity*=5f;Main.dust[index].velocity.Y-=3f;Main.dust[index].position.X=projectile.Center.X;Main.dust[index].noGravity=false;Main.dust[index].noLight=true;Main.dust[index].fadeIn=.4f;Main.dust[index].scale*=.3f;}else Main.dust[index].velocity=projectile.DirectionFrom(Main.dust[index].position)*Main.dust[index].velocity.Length()*.25f;Main.dust[index].velocity.Y*=-sign;Main.dust[index].customData=custom;}
		for(int i=0;i<6;i++)if(!(Main.rand.NextFloat()<.5f)){int type=Utils.SelectRandom<int>(Main.rand,6,259,158);int index=Dust.NewDust(area,projectile.width,visible,type,0f,-2.5f*-sign);Main.dust[index].alpha=200;Main.dust[index].velocity*=new Vector2(.6f,1.5f);Main.dust[index].scale+=Main.rand.NextFloat();if(sign==-1&&Main.rand.Next(4)!=0)Main.dust[index].velocity.Y-=.2f;Main.dust[index].customData=custom;}
	}

	private static void ExecuteStyle145Presentation(Projectile projectile,int bits)
	{
		if((bits&32)!=0){if((bits&64)!=0)projectile.localAI[1]=SoundEngine.PlayTrackedSound(SoundID.DD2_BookStaffTwisterLoop,projectile.Center).ToFloat();ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[1]));if(sound!=null){sound.Position=projectile.Center;sound.Volume=1f-Math.Max(projectile.ai[0]-285f,0f)/15f;}else projectile.localAI[1]=SlotId.Invalid.ToFloat();return;}
		Vector2 top=projectile.Top,bottom=projectile.Bottom,center=Vector2.Lerp(top,bottom,.5f),size=new Vector2((bottom.Y-top.Y)*.2f,bottom.Y-top.Y);
		if(projectile.ai[0]<270f){float amount=Main.rand.NextFloat();Vector2 shape=new Vector2(MathHelper.Lerp(.1f,1f,Main.rand.NextFloat()),MathHelper.Lerp(-1f,.9f,amount));shape.X*=MathHelper.Lerp(2.2f,.6f,amount);shape.X*=-1f;Vector2 point=center+size*shape*.5f+new Vector2(6f,10f);Dust dust=Main.dust[Dust.NewDust(point,0,0,274)];dust.position=point;dust.fadeIn=1.3f;dust.scale=.87f;dust.alpha=211;if(shape.X> -1.2f)dust.velocity.X=1f+Main.rand.NextFloat();dust.noGravity=true;dust.velocity.Y=Main.rand.NextFloat()*-.5f-1.3f;dust.velocity.X+=projectile.velocity.X*2.1f;dust.noLight=true;}
		Vector2 bottomDust=projectile.Bottom+new Vector2(-25f,-25f);for(int i=0;i<4;i++){Dust dust=Dust.NewDustDirect(bottomDust,50,25,31,projectile.velocity.X,-2f,100);dust.fadeIn=1.1f;dust.noGravity=true;}
		if(Main.rand.Next(5)==0){Gore gore=Gore.NewGoreDirect(projectile.TopLeft+Main.rand.NextVector2Square(0f,1f)*projectile.Size,new Vector2(projectile.velocity.X*1.5f,-Main.rand.NextFloat()*16f),Utils.SelectRandom<int>(Main.rand,1007,1008,1008));gore.timeLeft=60;gore.alpha=50;gore.velocity.X+=projectile.velocity.X;}
		if(Main.rand.Next(7)==0){Gore gore=Gore.NewGoreDirect(projectile.TopLeft+Main.rand.NextVector2Square(0f,1f)*projectile.Size,new Vector2(projectile.velocity.X*1.5f,-Main.rand.NextFloat()*16f),Utils.SelectRandom<int>(Main.rand,1007,1008,1008));gore.timeLeft=0;gore.alpha=80;}
		if(Main.rand.Next(7)==0){Gore gore=Gore.NewGoreDirect(projectile.TopLeft+Main.rand.NextVector2Square(0f,1f)*projectile.Size,new Vector2(projectile.velocity.X*1.5f,-Main.rand.NextFloat()*16f),Utils.SelectRandom<int>(Main.rand,1007,1008,1008));gore.timeLeft=0;gore.alpha=80;}
	}

	private static void ExecuteStyle192Presentation(Projectile projectile,float end)
	{
		if(projectile.Opacity>0f&&projectile.Opacity<1f){Rectangle r=Utils.CenteredRectangle(projectile.Center+new Vector2(0f,20f),new Vector2(32f));Dust dust=Dust.NewDustDirect(r.TopLeft(),r.Width,r.Height,263,0f,0f,100,new Color(80,200,255),.6f);dust.noGravity=true;dust.fadeIn=.9f;dust.velocity=new Vector2(0f,-.3f);}
		if(projectile.ai[0]<=130f&&projectile.ai[0]>=60f){float amount=Utils.Remap(projectile.ai[0],60f,130f,0f,1f);if(Main.rand.NextFloat()<amount*.5f){Rectangle r=Utils.CenteredRectangle(projectile.Center,new Vector2(70f)*amount);Dust dust=Dust.NewDustDirect(r.TopLeft(),r.Width,r.Height,263,0f,0f,100,new Color(80,200,255),.6f);dust.noGravity=true;dust.fadeIn=.9f;dust.velocity=Main.rand.NextVector2Circular(2f,2f);}for(float step=0f;step<1f;step+=.5f)if(Main.rand.NextFloat()<.5f){Dust dust=Dust.NewDustPerfect(projectile.Center,263,(-Vector2.UnitY).RotatedBy(((-amount*(3f-amount*.6f)+step+Main.rand.NextFloatDirection()*.05f*(1f-amount))*MathF.PI*2f))*(2f+Main.rand.NextFloat()+Main.rand.NextFloat()*3f*amount),30,new Color(80,200,255));dust.noGravity=true;dust.fadeIn=1.1f;}}
		if(projectile.ai[0]<=60f){float amount=Utils.Remap(projectile.ai[0],0f,60f,0f,1f);for(float step=0f;step<1f;step+=.5f)if(Main.rand.NextFloat()<.5f){Dust dust=Dust.NewDustPerfect(projectile.Center,263,(-Vector2.UnitY).RotatedBy(((-amount*3f+step+Main.rand.NextFloatDirection()*.05f)*MathF.PI*2f))*(2f*amount+Main.rand.NextFloat()*amount),100,new Color(80,200,255),2f-amount);dust.noGravity=true;dust.fadeIn=1.1f;}if(projectile.ai[0]==58f)for(float step=0f;step<1f;step+=1f/12f){Dust dust=Dust.NewDustPerfect(projectile.Center,263,(-Vector2.UnitY).RotatedBy(((-amount*2f+step+Main.rand.NextFloatDirection()*.05f)*MathF.PI*2f))*(amount+Main.rand.NextFloat()*amount*2f),100,new Color(80,200,255),.8f);dust.noGravity=true;dust.fadeIn=1.2f;}}
		if(projectile.ai[0]>=end-20f){float amount=Utils.Remap(projectile.ai[0],end-20f,end,.25f,1f);Rectangle r=Utils.CenteredRectangle(projectile.Center+new Vector2(0f,30f+amount*-20f),new Vector2(82f,72f)*amount);for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(r.TopLeft(),r.Width,r.Height,263,0f,amount*-4f,100,new Color(80,200,255)*.75f,.1f);dust.noGravity=true;dust.fadeIn=.6f+Main.rand.NextFloat()*.3f;dust.velocity=new Vector2(0f,-.3f);}Rectangle r2=Utils.CenteredRectangle(projectile.Center+new Vector2(0f,40f),new Vector2(32f));Dust floor=Dust.NewDustDirect(r2.TopLeft(),r2.Width,r2.Height,263,0f,0f,100,new Color(80,200,255),.6f);floor.noGravity=true;floor.fadeIn=.9f;floor.velocity=new Vector2(0f,-.3f);}
		if(Main.rand.Next(6)==0&&projectile.ai[0]>=90f&&projectile.ai[0]<540f){Rectangle r=Utils.CenteredRectangle(projectile.Center,new Vector2(104f));Dust dust=Dust.NewDustDirect(r.TopLeft(),r.Width,r.Height,263,0f,0f,100,new Color(80,200,255),.6f);dust.noGravity=true;dust.fadeIn=.9f;dust.velocity=new Vector2(0f,-.3f);}
	}

	private static void ExecuteStyle157Presentation(Projectile projectile,int bits)
	{
		if((bits&16)!=0){Lighting.AddLight(projectile.Center,new Vector3(.5f,.1f,.1f)*projectile.scale);return;}
		int dustType=5,secondary=0,initialA=30,initialB=30,fadeInCount=2,fadeOutCount=2;float velocityScale=1f,randomScale=1f,forwardScale=0f,forwardDistance=0f;
		if(projectile.type==961){dustType=16;velocityScale=.75f;initialA=5;initialB=5;fadeInCount=0;fadeOutCount=0;}
		else if(projectile.type==1041){dustType=228;velocityScale=.25f;initialA=3;initialB=2;fadeInCount=0;fadeOutCount=0;randomScale=.5f;forwardScale=2f;forwardDistance=60f;}
		Vector2 forward=projectile.rotation.ToRotationVector2();
		if((bits&1)!=0){for(int i=0;i<initialA;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(24f,24f),dustType,projectile.velocity*velocityScale*MathHelper.Lerp(.2f,.7f,Main.rand.NextFloat()));dust.velocity+=Main.rand.NextVector2Circular(.5f,.5f)*randomScale;dust.velocity+=forward*Main.rand.NextFloat()*forwardScale;dust.position+=forward*Main.rand.NextFloat()*forwardDistance;dust.scale=.8f+Main.rand.NextFloat()*.5f;}for(int i=0;i<initialB;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(24f,24f),secondary!=0?secondary:dustType,Main.rand.NextVector2Circular(2f,2f)+projectile.velocity*velocityScale*MathHelper.Lerp(.2f,.5f,Main.rand.NextFloat()));dust.velocity+=Main.rand.NextVector2Circular(.5f,.5f)*randomScale;dust.scale=.8f+Main.rand.NextFloat()*.5f;dust.velocity+=forward*Main.rand.NextFloat()*forwardScale;dust.position+=forward*Main.rand.NextFloat()*forwardDistance;dust.fadeIn=1f;}SoundEngine.PlaySound(projectile.type==961?SoundID.DeerclopsIceAttack:projectile.type==1041?SoundID.DeadCellsFlintWave:SoundID.Item60,projectile.Center);}
		if((bits&2)!=0)for(int i=0;i<fadeInCount;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(16f,16f),dustType,projectile.velocity*velocityScale*MathHelper.Lerp(.2f,.5f,Main.rand.NextFloat()));dust.velocity+=Main.rand.NextVector2Circular(.5f,.5f);dust.velocity*=.5f;dust.scale=.8f+Main.rand.NextFloat()*.5f;}
		if((bits&4)!=0)for(int i=0;i<fadeOutCount;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(16f,16f),dustType,projectile.velocity*velocityScale*MathHelper.Lerp(.2f,.5f,Main.rand.NextFloat()));dust.velocity+=Main.rand.NextVector2Circular(.5f,.5f);dust.velocity*=.5f;dust.scale=.8f+Main.rand.NextFloat()*.5f;}
	}

	private static void ExecuteStyle51Presentation(Projectile projectile,bool special,bool initialSound)
	{
		if(special){if(projectile.localAI[0]<=4f)return;for(int i=0;i<5;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,175,0f,0f,100,default(Color),2f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=0f;}return;}if(initialSound)SoundEngine.PlaySound(SoundID.Item8,projectile.position);for(int i=0;i<9;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,175,0f,0f,100,default(Color),1.3f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=0f;}
	}

	private static void ExecuteStyle55Presentation(Projectile projectile)
	{
		int inset=8,index=Dust.NewDust(projectile.position+new Vector2(inset),projectile.width-inset*2,projectile.height-inset*2,6);Main.dust[index].velocity*=.5f;Main.dust[index].velocity+=projectile.velocity*.5f;Main.dust[index].noGravity=true;Main.dust[index].noLight=true;Main.dust[index].scale=1.4f;
	}

	private static void ExecuteStyle80Presentation(Projectile projectile)
	{
		int count=projectile.ai[0]==1f&&projectile.localAI[1]==0f?8:projectile.ai[0]!=0f&&projectile.localAI[1]%5f==0f?4:0;for(int i=0;i<count;i++){Vector2 point=Vector2.UnitX*-8f;point+=-Vector2.UnitY.RotatedBy(i*MathF.PI/4f)*new Vector2(2f,count==8?8f:4f);point=point.RotatedBy(projectile.rotation-MathF.PI/2f);int index=Dust.NewDust(projectile.Center,0,0,228);Main.dust[index].scale=1.5f;Main.dust[index].noGravity=true;Main.dust[index].position=projectile.Center+point;Main.dust[index].velocity=Vector2.Zero;}for(int i=0;i<1f+projectile.ai[0];i++){Vector2 point=Vector2.UnitY.RotatedBy(projectile.rotation)*8f*(i+1);int index=Dust.NewDust(projectile.Center,0,0,228);Main.dust[index].position=projectile.Center+point;Main.dust[index].scale=1f;Main.dust[index].noGravity=true;}
	}

	private static void ExecuteStyle82Presentation(Projectile projectile)
	{
		int index=Dust.NewDust(projectile.Center-Vector2.One*5f,10,10,229,-projectile.velocity.X/3f,-projectile.velocity.Y/3f,150,Color.Transparent,1.2f);Main.dust[index].noGravity=true;
	}

	private static void ExecuteStyle30Presentation(Projectile projectile)
	{
		int inset=5;Color color=projectile.type==907?new Color(255,255,0):projectile.frame==0?new Color(255,100,100):projectile.frame==1?new Color(100,255,100):projectile.frame==2?new Color(100,100,255):new Color(255,255,100);int index=Dust.NewDust(projectile.position+new Vector2(inset),projectile.width-inset*2,projectile.height-inset*2,43,0f,0f,254,color);Main.dust[index].velocity=projectile.velocity*.75f;
	}

	private static void ExecuteStyle119Presentation(Projectile projectile)
	{
		int index=Dust.NewDust(projectile.Center,8,8,86);Main.dust[index].position=projectile.Center;Main.dust[index].velocity=projectile.velocity;Main.dust[index].noGravity=true;Main.dust[index].scale=1.5f;Projectile target;if(((ProjectileKey)projectile.ai[1]).TryGetActive(617,out target))Main.dust[index].customData=target;
	}

	private static void ExecuteStyle127Presentation(Projectile projectile,bool sound)
	{
		if(sound)SoundEngine.PlaySound(SoundID.Item82,projectile.Center);float limit=projectile.type==657?300f:900f;if(projectile.ai[0]>=limit-120f)return;float valueA=-.5f,valueB=.9f,amount=Main.rand.NextFloat();Vector2 factor=new Vector2(MathHelper.Lerp(.1f,1f,Main.rand.NextFloat()),MathHelper.Lerp(valueA,valueB,amount));factor.X*=MathHelper.Lerp(2.2f,.6f,amount);factor.X*=-1f;Vector2 extent=new Vector2(projectile.height*.2f,projectile.height);Vector2 center=projectile.Center,offset=new Vector2(6f,10f);Vector2 point=center+extent*factor*.5f+offset;Dust dust=Dust.NewDustDirect(point,0,0,269);dust.position=point;dust.customData=center+offset;dust.fadeIn=1f;dust.scale=.3f;if(factor.X>-1.2f)dust.velocity.X=1f+Main.rand.NextFloat();dust.velocity.Y=Main.rand.NextFloat()*-.5f-1f;
	}

	private static void ExecuteSchedulerSimpleAi(Projectile projectile)
	{
		NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);int frames=projectile.type>=0&&projectile.type<Main.projFrames.Length?Main.projFrames[projectile.type]:0;NativeProjectileAiSimpleInput input=BuildSimpleAiInput(ref record,frames);int status=trs_projectile_ai_simple_start(&record,&aux,&input,out NativeProjectileAiSimpleState state,out NativeProjectileKillCommand command);int steps=0;
		while(status==0&&command.Kind!=0&&steps++<1024)
		{
			NativeProjectileSchedulerHostResult result=default;
			NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);
			if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);
			else if(command.Kind==5)result.FloatValue=Main.rand.NextFloat();
			else if(command.Kind==2){NativeProjectileRecord current=state.Record;NativeProjectileAux currentAux=state.Aux;Apply(projectile,ref current,ref currentAux);projectile.Kill();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==380)SoundEngine.PlaySound(SoundID.Item34,projectile.position);
			else if(command.Kind==3&&command.Ints[0]==381){DelegateMethods.v3_1=new Vector3(1.3f,.9f,.2f);Utils.PlotTileLine(projectile.Top,projectile.Bottom,2f,DelegateMethods.CastLightOpen);}
			else if(command.Kind==3&&command.Ints[0]==382)Lighting.AddLight(projectile.Center,new Vector3(.075f,.3f,.15f));
			else if(command.Kind==3&&command.Ints[0]==383){for(int i=0;i<2;i++){int dustIndex=Dust.NewDust(projectile.Center,0,0,228,0f,0f,100);Main.dust[dustIndex].noGravity=true;Main.dust[dustIndex].position+=new Vector2(4f);Main.dust[dustIndex].scale+=Main.rand.NextFloat();}}
			else if(command.Kind==3&&command.Ints[0]==384){for(int i=0;i<2;i++)if(Main.rand.Next(3)!=0){int dustIndex=Dust.NewDust(projectile.position,projectile.width,projectile.height,170,0f,0f,100);Dust dust=Main.dust[dustIndex];dust.position=(dust.position+projectile.Center)/2f;dust.noGravity=true;dust.velocity*=.1f;if(i==1)dust.position+=projectile.velocity/2f;dust.scale*=(800f-projectile.ai[0])/800f+.1f;}}
			else if(command.Kind==3&&command.Ints[0]==385){for(int i=0;(float)i<projectile.scale*10f;i++){int dustIndex=Dust.NewDust(projectile.position,projectile.width,projectile.height,27,projectile.velocity.X,projectile.velocity.Y,100,default(Color),1.1f);Dust dust=Main.dust[dustIndex];dust.position=(dust.position+projectile.Center)/2f;dust.noGravity=true;dust.velocity*=.1f;}}
			else if(command.Kind==3&&command.Ints[0]==386){if(Main.rand.Next(3)==0){int dustIndex=Dust.NewDust(projectile.position,projectile.width,projectile.height,27,0f,0f,80);Main.dust[dustIndex].noGravity=true;Main.dust[dustIndex].velocity*=.2f;}if(command.Ints[1]!=0){Main.musicPitch=projectile.ai[0];SoundEngine.PlaySound(SoundID.Item26,projectile.position);}}
			else if(command.Kind==3&&command.Ints[0]==387){Dust dust=Dust.NewDustPerfect(projectile.Center,267);dust.fadeIn=1f;dust.noGravity=true;dust.alpha=100;dust.color=projectile.GetFairyQueenWeaponsColor(1f,command.Floats[0]);dust.noLightEmittance=true;dust.scale*=1.5f;}
			else if(command.Kind==3&&command.Ints[0]==388){int first=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100);Main.dust[first].scale=.1f+Main.rand.Next(5)*.1f;Main.dust[first].fadeIn=1.5f+Main.rand.Next(5)*.1f;Main.dust[first].noGravity=true;if(!projectile.wet){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100);dust.scale=1f+Main.rand.Next(5)*.1f;dust.position.X+=Main.rand.Next(-40,41)*.1f;dust.position.Y+=Main.rand.Next(-40,41)*.1f;dust.noGravity=true;}Lighting.AddLight(projectile.Center,1f,0f,0f);}
			else if(command.Kind==3&&command.Ints[0]==389){SoundEffectInstance sound=SoundEngine.PlaySound(SoundID.Item60,projectile.Center);if(sound!=null)sound.Volume*=.15f*projectile.ai[0];}
			else if(command.Kind==3&&command.Ints[0]==390){Vector2 vector=projectile.rotation.ToRotationVector2();float distance=46f*projectile.scale;Dust dust=Dust.NewDustPerfect(Vector2.Lerp(projectile.Center-vector*distance,projectile.Center+vector*distance,projectile.localAI[0]/36f),278,vector.RotatedBy(MathF.PI*2f*Main.rand.NextFloatDirection()*.02f)*8f*Main.rand.NextFloat(),0,new Color(60,0,150),.7f*command.Floats[0]);dust.noGravity=true;dust.noLight=dust.noLightEmittance=true;}
			else if(command.Kind==3&&command.Ints[0]==391){if(command.Ints[1]!=0){SoundEngine.PlaySound(6,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<8;i++){int dustIndex=Dust.NewDust(projectile.position,projectile.width,projectile.height,157);Main.dust[dustIndex].noGravity=true;Main.dust[dustIndex].velocity*=3f;Main.dust[dustIndex].scale=1.5f;Main.dust[dustIndex].velocity+=projectile.velocity*Main.rand.NextFloat();}}if(command.Ints[2]!=0){float progress=1f-projectile.timeLeft/180f;float hue=((progress*-6f*.85f+.33f)%1f+1f)%1f;Color color=Main.hslToRgb(hue,1f,.5f);color=Color.Lerp(color,Color.Red,Utils.Remap(hue,.33f,.7f,0f,1f));color=Color.Lerp(color,Color.Lerp(Color.LimeGreen,Color.Gold,.3f),(int)color.R/255f);ParticleOrchestrator.RequestParticleSpawn(clientOnly:false,ParticleOrchestraType.ChlorophyteLeafCrystalShot,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=projectile.velocity,UniqueInfoPiece=(byte)(Main.rgbToHsl(color).X*255f)});}}
			else if(command.Kind==3&&command.Ints[0]==392){for(int i=0;i<command.Ints[1];i++){Dust dust=Dust.NewDustDirect(projectile.Center,3,6,216,0f,-2f);dust.velocity.X*=.5f;dust.velocity.Y=-Math.Abs(dust.velocity.Y);dust.position-=dust.velocity;dust.scale=.8f;}for(int i=0;i<command.Ints[2];i++){Gore gore=Gore.NewGoreDirect(projectile.Center,Vector2.UnitY*-3f+Main.rand.NextVector2Circular(1f,1f),Main.rand.Next(580,583));gore.velocity.Y=-Math.Abs(gore.velocity.Y);}}
			else if(command.Kind==3&&command.Ints[0]==393){if(command.Ints[1]!=0)SoundEngine.PlaySound(SoundID.Item9,projectile.position);Vector2 screen=new Vector2(Main.screenWidth,Main.screenHeight);if(projectile.Hitbox.Intersects(Utils.CenteredRectangle(Main.screenPosition+screen/2f,screen+new Vector2(400f)))&&Main.rand.Next(6)==0)Gore.NewGore(projectile.position,projectile.velocity*.2f,Utils.SelectRandom<int>(Main.rand,16,17,17,17));for(int i=0;i<2;i++)if(Main.rand.Next(8)==0){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228,0f,0f,127);dust.velocity*=.25f;dust.scale=1.3f;dust.noGravity=true;dust.velocity+=projectile.velocity.RotatedBy(MathF.PI/8f*(1f-2f*i))*.2f;}}
			else if(command.Kind==3&&command.Ints[0]==394){Dust dust=Dust.NewDustPerfect(projectile.Center,278,null,100,Color.Lerp(projectile.GetFirstFractalColor(),Color.White,command.Floats[0]));dust.scale=.7f;dust.noGravity=true;dust.velocity*=.5f;dust.velocity+=projectile.velocity*2f;}
			else if(command.Kind==3&&command.Ints[0]==395)ExecutePrincessWeaponPresentation(projectile);
			else if(command.Kind==3&&command.Ints[0]==396)ExecuteFireExplosionPresentation(projectile);
			else if(command.Kind==3&&command.Ints[0]==397)Lighting.AddLight(projectile.Center,Color.HotPink.ToVector3()*.3f);
			else if(command.Kind==3&&command.Ints[0]==398)projectile.__PortDiagSleepyExplosion();
			else if(command.Kind==3&&command.Ints[0]==399){projectile.__PortDiagFlameBurstPresentation(command.Ints[1]!=0);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==400)ExecuteYoyoShotSound(projectile);
			else if(command.Kind==3&&command.Ints[0]==401)ExecuteYoyoShotDust(projectile);
			else if(command.Kind==3&&command.Ints[0]==402)ExecuteStyle23Dust(projectile,command.Floats[0]);
			else if(command.Kind==3&&command.Ints[0]==403)ExecuteStyle24Initial(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==404)ExecuteStyle24Dust(projectile,command.Ints[1]);
			else if(command.Kind==3&&command.Ints[0]==405)SoundEngine.PlaySound(SoundID.Item14,projectile.position);
			else if(command.Kind==3&&command.Ints[0]==406)ExecuteStyle49Explosion(projectile);
			else if(command.Kind==3&&command.Ints[0]==407)ExecuteStyle68Dust(projectile);
			else if(command.Kind==3&&command.Ints[0]==408)Lighting.AddLight(projectile.Center,new Vector3(1f,.6f,.1f)*(1f-projectile.alpha/255f));
			else if(command.Kind==3&&command.Ints[0]==409){if(Main.rand.Next(3)!=0){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,projectile.velocity.X,projectile.velocity.Y);dust.scale=.6f;dust.fadeIn=1.1f;dust.noGravity=true;dust.noLight=true;}}
			else if(command.Kind==3&&command.Ints[0]==410){Dust dust=Dust.NewDustPerfect(projectile.Center,267);dust.fadeIn=1f;dust.noGravity=true;dust.alpha=100;dust.color=Color.Lerp(projectile.AI_171_GetColor(),Color.White,Main.rand.NextFloat()*.4f);dust.noLightEmittance=true;dust.scale*=1.5f;}
			else if(command.Kind==3&&command.Ints[0]==411)projectile.SelfHurtPlayers();
			else if(command.Kind==3&&command.Ints[0]==412){if(command.Ints[1]!=0)SoundEngine.PlaySound(SoundID.Item8,projectile.Center);int type=command.Ints[2];for(int i=0;i<4;i++){int d=Dust.NewDust(projectile.position+projectile.velocity/4f*i,4,4,type,0f,0f,100);if(Main.rand.Next(3)!=0)Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;if(type==66){Main.dust[d].color=new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB);Main.dust[d].noGravity=true;}}}
			else if(command.Kind==3&&command.Ints[0]==413){int x=command.Ints[1],y=command.Ints[2];Main.tile[x,y].frameY=(short)command.Ints[3];NetMessage.SendTileSquare(projectile.owner,x,y,1);}
			else if(command.Kind==3&&command.Ints[0]==414){if(command.Ints[1]!=0)SoundEngine.PlaySound(SoundID.Item8,projectile.Center);int type=TorchID.Dust[command.Ints[2]];for(int i=0;i<4;i++){int d=Dust.NewDust(projectile.position+projectile.velocity/4f*i,4,4,type,0f,0f,100);if(Main.rand.Next(3)!=0)Main.dust[d].noGravity=true;Main.dust[d].velocity*=.3f;Main.dust[d].scale*=1.1f;Main.dust[d].noLightEmittance=true;Main.dust[d].fullBright=true;if(type==66){Main.dust[d].color=new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB);Main.dust[d].noGravity=true;}}}
			else if(command.Kind==3&&command.Ints[0]==415)ExecuteStyle193Presentation(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==416){if(command.Ints[1]!=0)projectile.localAI[1]=SoundEngine.PlayTrackedSound(SoundID.DD2_GhastlyGlaiveImpactGhost,projectile.Center).ToFloat();ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[1]));if(sound==null)projectile.localAI[1]=SlotId.Invalid.ToFloat();else sound.Position=projectile.Center;Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==417){Vector2 vector=projectile.velocity.SafeNormalize(Vector2.UnitY);float progress=projectile.ai[0]/60f;for(int i=0;i<2;i++){Dust dust=Dust.NewDustDirect(projectile.Center,14,14,228,0f,0f,110);dust.velocity=vector*2f;dust.position=projectile.Center+vector.RotatedBy(progress*(MathF.PI*2f)*2f+i/2f*(MathF.PI*2f))*7f;dust.scale=1f+.6f*Main.rand.NextFloat();dust.velocity+=vector*3f;dust.noGravity=true;}}
			else if(command.Kind==3&&command.Ints[0]==419)ExecuteStyle162Presentation(projectile,new Vector2(command.Floats[0],command.Floats[1]));
			else if(command.Kind==3&&command.Ints[0]==421){ExecuteStyle77Sound(projectile);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==422)ExecuteStyle77Dust(projectile,command.Floats[0]);
			else if(command.Kind==3&&command.Ints[0]==423)SoundEngine.PlaySound(SoundID.Item8,projectile.position);
			else if(command.Kind==3&&command.Ints[0]==424)ExecuteStyle34Presentation(projectile,command.Ints[1]);
			else if(command.Kind==3&&command.Ints[0]==425)ExecuteStyle31Presentation(projectile,command.Ints[1],command.Ints[2],command.Floats[0]);
			else if(command.Kind==9)WorldGen.Convert(command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3]);
			else if(command.Kind==3&&command.Ints[0]==426)ExecuteStyle40Presentation(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==427){ExecuteStyle187Sound(projectile,command.Ints[1]!=0);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==428)ExecuteStyle189Presentation(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==429)ExecuteStyle33Presentation(projectile,command.Ints[1],command.Floats[0],command.Floats[1]);
			else if(command.Kind==3&&command.Ints[0]==430){if(Main.rand.Next(5)==0){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226,0f,0f,150,default(Color),.8f);dust.noGravity=true;dust.velocity*=1.2f;}Lighting.AddLight(projectile.Center,.3f,.6f,.8f);}
			else if(command.Kind==3&&command.Ints[0]==431)ExecuteStyle44Flame(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==432)ExecuteStyle50Presentation(projectile,command.Ints[1],command.Ints[2]!=0,command.Floats[0]);
			else if(command.Kind==3&&command.Ints[0]==433)Lighting.AddLight(projectile.Center,.3f,.75f,.9f);
			else if(command.Kind==3&&command.Ints[0]==434)ExecuteStyle86Beam(projectile);
			else if(command.Kind==3&&command.Ints[0]==435)SoundEngine.PlaySound(SoundID.Item120,projectile.position);
			else if(command.Kind==3&&command.Ints[0]==436)NPC.NewNPC(projectile.GetNPCSource_FromThis(),(int)projectile.Center.X,(int)projectile.Bottom.Y,command.Ints[1]);
			else if(command.Kind==3&&command.Ints[0]==439){int item=Item.NewItem(projectile.GetItemSource_FromThis(),(int)projectile.Center.X,(int)projectile.Center.Y,0,0,73);Main.item[item].velocity=Vector2.UnitY.RotatedByRandom(MathF.PI*2f)*new Vector2(3f,2f)*(Main.rand.NextFloat()*.5f+.5f)-Vector2.UnitY;}
			else if(command.Kind==3&&command.Ints[0]==440)ExecuteStyle94Presentation(projectile);
			else if(command.Kind==3&&command.Ints[0]==443)ExecuteStyle135Presentation(projectile);
			else if(command.Kind==3&&command.Ints[0]==449)SoundEngine.PlaySound(SoundID.Item28,projectile.position);
			else if(command.Kind==3&&command.Ints[0]==450)ExecuteStyle196Presentation(projectile,command.Ints[1]!=0);
			else if(command.Kind==3&&command.Ints[0]==552)ExecuteStyle6Presentation(projectile,command.Ints[1],command.Ints[2],command.Ints[3]!=0);
			else if(command.Kind==31)WorldGen.AttemptToGrowTreeFromSapling(command.Ints[0],command.Ints[1],command.Ints[2]!=0,command.Ints[3],ignoreWalls:true);
			else if(command.Kind==4)Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);
			else throw new NotSupportedException("ABI-25 simple AI command "+command.Kind);
			status=trs_projectile_ai_simple_resume(&state,&result,out NativeProjectileAiSimpleState output,out command);state=output;
		}
		if(status!=0||command.Kind!=0)throw new InvalidOperationException("ABI-25 simple AI failed style="+projectile.aiStyle+" status="+status+" command="+command.Kind);
		NativeProjectileRecord final=state.Record;NativeProjectileAux finalAux=state.Aux;Apply(projectile,ref final,ref finalAux);
	}

	private static NativeProjectileAiSimpleInput BuildSimpleAiInput(ref NativeProjectileRecord record,int frames)
	{
		Player owner=record.Owner>=0&&record.Owner<Main.player.Length?Main.player[record.Owner]:null;int targetIndex=(int)record.Ai[0];Player target=targetIndex>=0&&targetIndex<Main.player.Length?Main.player[targetIndex]:null;bool targetValid=target!=null&&target.active&&!target.dead;return new NativeProjectileAiSimpleInput{MyPlayer=Main.myPlayer,NetMode=Main.netMode,ProjectileFrames=frames,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,OwnerValid=B(owner!=null),OwnerSetSolar=B(owner!=null&&owner.setSolar),OwnerMiscCounter=owner==null?0:owner.miscCounter,OwnerCenterX=owner==null?0f:owner.Center.X,OwnerCenterY=owner==null?0f:owner.Center.Y,OwnerVelocityX=owner==null?0f:owner.velocity.X,OwnerVelocityY=owner==null?0f:owner.velocity.Y,WindForVisuals=Main.WindForVisuals,TargetPlayerValid=B(targetValid),TargetPlayerCenterX=targetValid?target.Center.X:0f,TargetPlayerCenterY=targetValid?target.Center.Y:0f,LocalUnlockedBiomeTorches=B(Main.LocalPlayer.unlockedBiomeTorches),TimeForVisualEffects=Main.timeForVisualEffects,RemixWorld=B(Main.remixWorld),WorldSurface=(int)Main.worldSurface};
	}

	// Style 7 host services (commands 32-36, presentation 553). The owner's grapple state and the tile effects stay in C#;
	// Rust issues each call in source order. Returns true when the command was a style 7 command.
	private static readonly MethodInfo Ai112BlastMethod=typeof(Projectile).GetMethod("DoRainbowCrystalStaffExplosion",BindingFlags.NonPublic|BindingFlags.Instance);
	private static void ExecuteStyle10Dust(Projectile p)
	{
		int type=p.type;Vector2 at=new Vector2(p.position.X,p.position.Y);
		if(type==31&&p.ai[0]!=2f){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,32,0f,p.velocity.Y/2f);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==39){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,38,0f,p.velocity.Y/2f);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==1081){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,38,0f,p.velocity.Y/2f,0,default(Color),0.8f);Main.dust[d].velocity*=0.3f;Main.dust[d].velocity+=p.velocity/2f;}}
		else if(type>=411&&type<=414){if(Main.rand.Next(3)==0){int kind=9;if(type==412||type==414)kind=11;if(type==413)kind=19;int d=Dust.NewDust(at,p.width,p.height,kind,0f,p.velocity.Y/2f);Main.dust[d].noGravity=true;Main.dust[d].velocity-=p.velocity*0.5f;}}
		else if(type==40){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,36,0f,p.velocity.Y/2f);Main.dust[d].velocity*=0.4f;}}
		else if(type==42||type==31){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,32);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==56||type==65){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,14);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==67||type==68){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,51);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==71){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,53);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==179){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,149);Main.dust[d].velocity.X*=0.4f;}}
		else if(type==241||type==354){if(Main.rand.Next(2)==0){int d=Dust.NewDust(at,p.width,p.height,36);Main.dust[d].velocity.X*=0.4f;}}
		else if(type>=736&&type<=738){if(Main.rand.Next(40)==0){int d=Dust.NewDust(p.position,p.width,p.height,type-736+275);if(d>=0)Main.dust[d].velocity=Main.dust[d].velocity*0.5f+p.velocity*0.5f;}}
		else if(type!=109&&Main.rand.Next(20)==0)Dust.NewDust(at,p.width,p.height,0);
	}
	// Pristine AI_121_StardustDragon's segment branch; returns true where pristine returns before the world clamp.
	private static bool ExecuteStyle121Body(Projectile p)
	{
		int type=p.type;bool body=type==625||type==626||type==627||type==628;int size=body?30:10;bool linked=false;Vector2 at=Vector2.Zero;float turn=0f,gap=0f,grow=1f;
		if(p.ai[1]==1f){p.ai[1]=0f;p.netUpdate=true;}
		ProjectileKey key=(ProjectileKey)p.ai[0];
		if(key.TryGetActive(ProjectileID.Sets.StardustDragon,out var parent)&&body&&(parent.type==625||parent.type==626||parent.type==627))
		{
			linked=true;at=parent.Center;turn=parent.rotation;grow=MathHelper.Clamp(parent.scale,0f,50f);gap=16f;parent.localAI[0]=p.localAI[0]+1f;if(parent.type!=625)parent.localAI[1]=p.whoAmI;
			if(p.owner==Main.myPlayer&&type==628&&parent.type==625){parent.Kill();p.Kill();return true;}
		}
		if(!linked)
		{
			if(p.owner!=Main.myPlayer)return true;
			for(int k=0;k<1000;k++){Projectile q=Main.projectile[k];if(q.active&&q.owner==p.owner&&ProjectileID.Sets.StardustDragon[q.type]&&q.localAI[1]==(float)key.Index){p.ai[0]=q.key;q.localAI[1]=p.whoAmI;p.netUpdate=true;}}
			return true;
		}
		if(p.alpha>0)for(int l=0;l<2;l++){int d=Dust.NewDust(p.position,p.width,p.height,135,0f,0f,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].noLight=true;}
		p.alpha-=42;if(p.alpha<0)p.alpha=0;p.velocity=Vector2.Zero;
		Vector2 toward=at-p.Center;if(turn!=p.rotation){float delta=MathHelper.WrapAngle(turn-p.rotation);toward=toward.RotatedBy(delta*0.1f);}
		p.rotation=toward.ToRotation()+(float)Math.PI/2f;p.position=p.Center;p.scale=grow;p.width=(p.height=(int)((float)size*p.scale));p.Center=p.position;
		if(toward!=Vector2.Zero)p.Center=at-Vector2.Normalize(toward)*gap*grow;
		p.spriteDirection=(toward.X>0f)?1:(-1);
		return false;
	}
	private static readonly MethodInfo Ai190FindSporeMethod=typeof(Projectile).GetMethod("FindChlorophyteSporeCloudSpawn",BindingFlags.NonPublic|BindingFlags.Instance|BindingFlags.Public),Ai190SpawnSporeMethod=typeof(Projectile).GetMethod("SpawnChlorophyteSporeCloud",BindingFlags.NonPublic|BindingFlags.Instance|BindingFlags.Public);
	private static bool Ai190TrySpore(Projectile p,ref Vector2 at,Vector2 dir){object[] args={at,dir};bool ok=(bool)Ai190FindSporeMethod.Invoke(p,args);at=(Vector2)args[0];if(ok)Ai190SpawnSporeMethod.Invoke(p,new object[]{at,dir});return ok;}
	// Style 190's per-type effects (pristine AI_190_NightsEdge after the swing geometry, before the ai[2] scale).
	private static void ExecuteStyle190Effects(Projectile p)
	{
		Player player=Main.player[p.owner];float num=p.localAI[0]/p.ai[1];float pi=(float)Math.PI;
		if(p.type==972&&Main.rand.Next(2)==0)
		{
			float f=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 at=p.Center+f.ToRotationVector2()*84f*p.scale;
			if(Main.rand.Next(5)==0){Dust dust=Dust.NewDustPerfect(at,14,null,150,default(Color),1.4f);dust.noLight=(dust.noLightEmittance=true);}
			if(Main.rand.Next(2)==0)Dust.NewDustPerfect(at,27,new Vector2(player.velocity.X*0.2f+(float)(player.direction*3),player.velocity.Y*0.2f),100,default(Color),1.4f).noGravity=true;
		}
		if(p.type==982)
		{
			float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 tip=p.Center+a.ToRotationVector2()*84f*p.scale;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();
			if(Main.rand.NextFloat()*2f<p.Opacity){Dust dust=Dust.NewDustPerfect(p.Center+a.ToRotationVector2()*(Main.rand.NextFloat()*80f*p.scale+20f*p.scale),278,d*1f,100,Color.Lerp(Color.Gold,Color.White,Main.rand.NextFloat()*0.3f),0.4f);dust.fadeIn=0.4f+Main.rand.NextFloat()*0.15f;dust.noGravity=true;}
			if(Main.rand.NextFloat()*1.5f<p.Opacity)Dust.NewDustPerfect(tip,43,d*1f,100,Color.White*p.Opacity,1.2f*p.Opacity);
		}
		if(p.type==997)
		{
			float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();
			if(Main.rand.NextFloat()*2f<p.Opacity){Dust dust=Dust.NewDustPerfect(p.Center+a.ToRotationVector2()*(Main.rand.NextFloat()*80f*p.scale+20f*p.scale),6,d*4f,0,default(Color),0.4f);dust.noGravity=true;dust.scale=1.4f;}
		}
		if(p.type==1126)
		{
			float cut=0.8f;int reach=170;
			if(p.localAI[2]==1f)
			{
				float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();
				if(Main.rand.NextFloat()*2f<p.Opacity){Dust dust=Dust.NewDustPerfect(p.Center+a.ToRotationVector2()*(Main.rand.NextFloat()*80f*p.scale+20f*p.scale),157,d*4f,0,default(Color),0.4f);dust.noGravity=true;dust.scale=1.4f;}
				float before=(p.localAI[0]-1f)/p.ai[1];float length=((float)reach*0.5f-4f)*p.scale;
				if(num>=cut&&before<cut)
				{
					float r=length-4f,step=pi/64f,back=step*20f,ahead=step*12f;Vector2 at=p.Center+(p.rotation+Utils.Remap(cut,0f,1f,0f,pi/4f)*p.ai[0]).ToRotationVector2()*r;
					if(!Ai190TrySpore(p,ref at,d))
					{
						float k=0f;
						while(k<=back||k<=ahead)
						{
							k+=step;
							if(k<=back){at=p.Center+(p.rotation+(Utils.Remap(cut,0f,1f,0f,pi/4f)-k)*p.ai[0]).ToRotationVector2()*r;if(Ai190TrySpore(p,ref at,d))break;}
							if(k<=ahead){at=p.Center+(p.rotation+(Utils.Remap(cut,0f,1f,0f,pi/4f)+k)*p.ai[0]).ToRotationVector2()*r;if(Ai190TrySpore(p,ref at,d))break;}
						}
					}
				}
				if(num<=cut)
				{
					float len=MathHelper.Lerp(length*0.5f,length,num/cut);float off=Utils.Remap(num/cut,0f,1f,-pi/4f,0f);Vector2 at=p.Center+(p.rotation+(off+Utils.Remap(num,0f,1f,0f,pi/4f))*p.ai[0]).ToRotationVector2()*len;
					for(int i=0;i<4;i++){Dust dust=Dust.NewDustPerfect(at+Main.rand.NextVector2Square(-4f,4f),157,d*4f,0,default(Color),0.4f);dust.noGravity=true;dust.scale=1.4f;}
				}
			}
			if(num<=cut)
			{
				float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();float length=((float)reach*0.5f-4f)*p.scale;
				float len=MathHelper.Lerp(length*0.5f,length,num/cut);float off=Utils.Remap(num/cut,0f,1f,-pi/4f,0f);Vector2 at=p.Center+(p.rotation+(off+Utils.Remap(num,0f,1f,0f,pi/4f))*p.ai[0]).ToRotationVector2()*len;
				if(p.owner==Main.myPlayer)
				{
					Vector2 v=player.velocity*0.77f+d*5f;bool fire=Main.rand.Next((int)Utils.Remap(player.meleeSpeed,1f,1f/3f,4f,2f))==0;int life=90+Main.rand.Next(60);
					if((int)p.localAI[0]==(int)p.localAI[1]/3)fire=true;if((int)p.localAI[0]==(int)(p.localAI[1]/3f)*2)fire=true;
					if(fire)Projectile.NewProjectile(p.GetProjectileSource_FromThis(),at.X,at.Y,v.X,v.Y,1128,(int)((float)p.damage*0.75f),0f,p.owner,0f,life);
				}
			}
			Color glow=new Color(0,96,0);if(p.localAI[2]==1f)glow=Color.Lerp(glow,new Color(34,128,0),num);Lighting.AddLight(p.Center,glow.ToVector3());
		}
		if(p.type==983)
		{
			float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 tip=p.Center+a.ToRotationVector2()*84f*p.scale;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();
			if(Main.rand.NextFloat()<p.Opacity){Dust dust=Dust.NewDustPerfect(p.Center+a.ToRotationVector2()*(Main.rand.NextFloat()*80f*p.scale+20f*p.scale),278,d*1f,100,Color.Lerp(Color.HotPink,Color.White,Main.rand.NextFloat()*0.3f),0.4f);dust.fadeIn=0.4f+Main.rand.NextFloat()*0.15f;dust.noGravity=true;}
			if(Main.rand.NextFloat()*1.5f<p.Opacity)Dust.NewDustPerfect(tip,43,d*1f,100,Color.White*p.Opacity,1.2f*p.Opacity);
		}
		if(p.type==984)
		{
			float a=p.rotation+Main.rand.NextFloatDirection()*(pi/2f)*0.7f;Vector2 tip=p.Center+a.ToRotationVector2()*85f*p.scale;Vector2 d=(a+p.ai[0]*(pi/2f)).ToRotationVector2();
			Color hi=new Color(64,220,96),lo=new Color(15,84,125);Lighting.AddLight(p.Center,lo.ToVector3());
			if(Main.rand.NextFloat()*2f<p.Opacity){Color c=Color.Lerp(lo,hi,Utils.Remap(num,0f,0.6f,0f,1f));c=Color.Lerp(c,Color.White,Utils.Remap(num,0.6f,0.8f,0f,0.5f));Dust dust=Dust.NewDustPerfect(p.Center+a.ToRotationVector2()*(Main.rand.NextFloat()*80f*p.scale+20f*p.scale),278,d*1f,100,Color.Lerp(c,Color.White,Main.rand.NextFloat()*0.3f),0.4f);dust.fadeIn=0.4f+Main.rand.NextFloat()*0.15f;dust.noGravity=true;}
			if(Main.rand.NextFloat()<p.Opacity){Color.Lerp(Color.Lerp(Color.Lerp(lo,hi,Utils.Remap(num,0f,0.6f,0f,1f)),Color.White,Utils.Remap(num,0.6f,0.8f,0f,0.5f)),Color.White,Main.rand.NextFloat()*0.3f);
				Dust dust=Dust.NewDustPerfect(tip,107,d*3f,100,default(Color)*p.Opacity,0.8f*p.Opacity);dust.velocity+=player.velocity*0.1f;dust.velocity+=new Vector2(player.direction,0f);dust.position-=dust.velocity*6f;}
		}
	}
	private static void ExecuteStyle112Crystal(Projectile p)
	{
		Color c=Main.hslToRgb(p.ai[0],1f,0.5f);
		if(p.alpha==0)Lighting.AddLight(p.Center,c.ToVector3()*0.5f);
		for(int i=0;i<2;i++)if(Main.rand.Next(10)==0){Vector2 v=Vector2.UnitY.RotatedBy((float)i*(float)Math.PI).RotatedBy(p.rotation);Dust d=Main.dust[Dust.NewDust(p.Center,0,0,267,0f,0f,225,c,1.5f)];d.noGravity=true;d.noLight=true;d.scale=p.Opacity*p.localAI[0];d.position=p.Center;d.velocity=v*2.5f;}
		for(int i=0;i<2;i++)if(Main.rand.Next(10)==0){Vector2 v=Vector2.UnitY.RotatedBy((float)i*(float)Math.PI);Dust d=Main.dust[Dust.NewDust(p.Center,0,0,267,0f,0f,225,c,1.5f)];d.noGravity=true;d.noLight=true;d.scale=p.Opacity*p.localAI[0];d.position=p.Center;d.velocity=v*2.5f;}
		if(Main.rand.Next(10)==0)
		{
			float s1=1f+Main.rand.NextFloat()*2f,fade=1f+Main.rand.NextFloat(),s2=1f+Main.rand.NextFloat();Vector2 v=Utils.RandomVector2(Main.rand,-1f,1f);if(v!=Vector2.Zero)v.Normalize();v*=20f+Main.rand.NextFloat()*100f;
			Vector2 at=p.Center+v;Point tile=at.ToTileCoordinates();bool open=WorldGen.InWorld(tile.X,tile.Y)&&!WorldGen.SolidTile(tile.X,tile.Y);
			if(open){Dust d=Main.dust[Dust.NewDust(at,0,0,267,0f,0f,127,c)];d.noGravity=true;d.position=at;d.velocity=-Vector2.UnitY*s1*(Main.rand.NextFloat()*0.9f+1.6f);d.fadeIn=fade;d.scale=s2;d.noLight=true;
				if(d.dustIndex!=6000){Dust e=Dust.CloneDust(d);e.scale*=0.65f;e.fadeIn*=0.65f;e.color=new Color(255,255,255,255);}}
		}
	}
	private static void ExecuteStyle19Dust(Projectile p)
	{
		Player player=Main.player[p.owner];int type=p.type;
		if(type==47){if(player.wet&&Main.rand.Next(2)==0){int d=Dust.NewDust(player.position,player.width,player.height,15,0f,0f,100,default(Color),0.8f);Main.dust[d].velocity*=0.1f;}return;}
		if(type==878||type==879)
		{
			float dot=Vector2.Dot(p.velocity.SafeNormalize(Vector2.UnitX*player.direction),player.velocity.SafeNormalize(Vector2.UnitX*player.direction));float speed=player.velocity.Length();
			if(speed>6f&&dot>0.8f)
			{
				int every=8;if(speed>7f)every=5;if(speed>8f)every=2;int a=14,b=27,r=4;if(type==879){a=43;b=57;}
				if(Main.rand.Next(every+3)==0)Dust.NewDust(p.Center-new Vector2(r,r),r*2,r*2,a,0f,0f,150,default(Color),1.4f);
				if(Main.rand.Next(every)==0){int d=Dust.NewDust(p.Center-new Vector2(r,r),r*2,r*2,b,p.velocity.X*0.2f+(float)(p.direction*3),p.velocity.Y*0.2f,100,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.25f;d=Dust.NewDust(p.Center-new Vector2(r,r),r*2,r*2,b,0f,0f,150,default(Color),1.4f);Main.dust[d].velocity*=0.25f;}
			}
		}
		else if(type==46)
		{
			if(Main.rand.Next(5)==0)Dust.NewDust(p.position,p.width,p.height,14,0f,0f,150,default(Color),1.4f);
			int d=Dust.NewDust(p.position,p.width,p.height,27,p.velocity.X*0.2f+(float)(p.direction*3),p.velocity.Y*0.2f,100,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity/=2f;
			d=Dust.NewDust(p.position-p.velocity*2f,p.width,p.height,27,0f,0f,150,default(Color),1.4f);Main.dust[d].velocity/=5f;
		}
		else if(type==730)
		{
			if(Main.rand.Next(5)==0){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,226,0f,0f,150,default(Color),0.7f);dust.noGravity=true;dust.velocity*=1.4f;}
			if(Main.rand.Next(5)==0)Dust.NewDustDirect(p.position,p.width,p.height,226,0f,0f,150,default(Color),0.5f).velocity.Y-=0.5f;
		}
		else if(type==105)
		{
			if(Main.rand.Next(3)==0){int d=Dust.NewDust(p.position,p.width,p.height,57,p.velocity.X*0.2f,p.velocity.Y*0.2f,200,default(Color),1.2f);Main.dust[d].velocity+=p.velocity*0.3f;Main.dust[d].velocity*=0.2f;}
			if(Main.rand.Next(4)==0){int d=Dust.NewDust(p.position,p.width,p.height,43,0f,0f,254,default(Color),0.3f);Main.dust[d].velocity+=p.velocity*0.5f;Main.dust[d].velocity*=0.5f;}
		}
		else if(type==153){int d=Dust.NewDust(p.position-p.velocity*3f,p.width,p.height,115,p.velocity.X*0.4f,p.velocity.Y*0.4f,140);Main.dust[d].noGravity=true;Main.dust[d].fadeIn=1.25f;Main.dust[d].velocity*=0.25f;}
		else if(type==342)
		{
			Lighting.AddLight(p.Center,0.65f,0.9f,1f);
			if(p.timeLeft%2==0){int r=10;int d=Dust.NewDust(p.position-p.velocity*3f-new Vector2(r,r),p.width+r*2,p.height+r*2,135,p.velocity.X*0.4f,p.velocity.Y*0.4f,50,default(Color),1.2f);Main.dust[d].velocity*=0.5f;Main.dust[d].velocity+=p.velocity*0.25f;}
		}
		else if(type==1103&&Main.rand.Next(3)==0)
		{
			Dust dust=Dust.NewDustDirect(p.position-p.velocity*8f,p.width,p.height,4,p.velocity.X,p.velocity.Y,84,new Color(78,136,255,127));dust.scale=1f+Main.rand.NextFloat()*0.3f;dust.velocity+=p.velocity*0.5f;
			if(Main.rand.Next(4)!=0){dust.velocity*=0.7f;dust.noGravity=true;dust.scale+=0.2f;}else{dust.velocity*=0.3f;dust.scale-=0.5f;}
		}
	}
	// Pristine aiStyle 84's anchoring chain (through the second velocity guard); returns the sampling-point override.
	[ThreadStatic] private static bool _ai84Kill;
	private static Vector2? ExecuteStyle84Anchor(Projectile p)
	{
		Vector2? sample=null;if(p.velocity.HasNaNs()||p.velocity==Vector2.Zero)p.velocity=-Vector2.UnitY;Projectile proj;int n=(int)p.ai[1];
		if(p.type==455&&Main.npc[n].active&&Main.npc[n].type==396){if(Main.npc[n].ai[0]==-2f){_ai84Kill=true;return null;}Vector2 e=Utils.Vector2FromElipse(Main.npc[n].localAI[0].ToRotationVector2(),new Vector2(27f,59f)*Main.npc[n].localAI[1]);p.position=Main.npc[n].Center+e-new Vector2(p.width,p.height)/2f;}
		else if(p.type==455&&Main.npc[n].active&&Main.npc[n].type==400){Vector2 e=Utils.Vector2FromElipse(Main.npc[n].localAI[0].ToRotationVector2(),new Vector2(30f,30f)*Main.npc[n].localAI[1]);p.position=Main.npc[n].Center+e-new Vector2(p.width,p.height)/2f;}
		else if(p.type==537&&Main.npc[n].active&&Main.npc[n].type==411){Vector2 o=new Vector2(Main.npc[n].direction*6,-4f);p.position=Main.npc[n].Center+o-p.Size/2f+new Vector2(0f,0f-Main.npc[n].gfxOffY);}
		else if(p.type==461&&((ProjectileKey)p.ai[1]).TryGetActive(460,out proj)){Vector2 d=Vector2.Normalize(proj.velocity);p.position=proj.Center+d*16f-new Vector2(p.width,p.height)/2f+new Vector2(0f,0f-proj.gfxOffY);p.velocity=Vector2.Normalize(proj.velocity);}
		else if(p.type==642&&((ProjectileKey)p.ai[1]).TryGetActive(641,out proj)){p.Center=proj.Center;if(proj.IsSentryBeingCarried())SentryRepositionMethod.Invoke(p,null);Vector2 v=p.ai[0].ToRotationVector2().RotatedBy((float)(-proj.direction)*((float)Math.PI/3f)/50f);p.ai[0]=v.ToRotation();p.velocity=Vector2.Normalize(v);}
		else
		{
			if(p.type!=632||!((ProjectileKey)p.ai[1]).TryGetActive(633,out proj)){_ai84Kill=true;return null;}
			float slot=(float)(int)p.ai[0]-2.5f;Vector2 dir=Vector2.Normalize(proj.velocity);Projectile prism=proj;float bend,spread=20f,swing=1f,wobble=15f,back=-2f;
			if(prism.ai[0]<180f){swing=1f-prism.ai[0]/180f;wobble=20f-prism.ai[0]/180f*14f;if(prism.ai[0]<120f){spread=20f-4f*(prism.ai[0]/120f);p.Opacity=prism.ai[0]/120f*0.4f;}else{spread=16f-10f*((prism.ai[0]-120f)/60f);p.Opacity=0.4f+(prism.ai[0]-120f)/60f*0.6f;}back=-22f+prism.ai[0]/180f*20f;}
			else{swing=0f;spread=1.75f;wobble=6f;p.Opacity=1f;back=-2f;}
			float phase=(prism.ai[0]+slot*spread)/(spread*6f)*((float)Math.PI*2f);bend=Vector2.UnitY.RotatedBy(phase).Y*((float)Math.PI/6f)*swing;Vector2 off=(Vector2.UnitY.RotatedBy(phase)*new Vector2(4f,wobble)).RotatedBy(prism.velocity.ToRotation());
			p.position=prism.Center+dir*16f-p.Size/2f+new Vector2(0f,0f-proj.gfxOffY);p.position+=prism.velocity.ToRotation().ToRotationVector2()*back;p.position+=off;
			p.velocity=Vector2.Normalize(prism.velocity).RotatedBy(bend);p.scale=1.4f*(1f-swing);p.damage=prism.damage;if(prism.ai[0]>=180f){p.damage*=3;sample=prism.Center;}
			if(!Collision.CanHitLine(Main.player[p.owner].Center,0,0,prism.Center,0,0))sample=Main.player[p.owner].Center;p.friendly=prism.ai[0]>30f;
		}
		if(p.velocity.HasNaNs()||p.velocity==Vector2.Zero)p.velocity=-Vector2.UnitY;
		return sample;
	}
	private static void Ai84Sparks(Projectile p,Vector2 at,int kind,float lo,float span,float scale,int count){for(int i=0;i<count;i++){float a=p.velocity.ToRotation()+((Main.rand.Next(2)==1)?(-1f):1f)*((float)Math.PI/2f);float k=(float)Main.rand.NextDouble()*span+lo;Vector2 v=new Vector2((float)Math.Cos(a)*k,(float)Math.Sin(a)*k);int d=Dust.NewDust(at,0,0,kind,v.X,v.Y);Main.dust[d].noGravity=true;Main.dust[d].scale=scale;}}
	private static void Ai84Smoke(Projectile p,Vector2 at,int max){if(Main.rand.Next(max)==0){Vector2 v=p.velocity.RotatedBy(1.5707963705062866)*((float)Main.rand.NextDouble()-0.5f)*p.width;int d=Dust.NewDust(at+v-Vector2.One*4f,8,8,31,0f,0f,100,default(Color),1.5f);Main.dust[d].velocity*=0.5f;Main.dust[d].velocity.Y=0f-Math.Abs(Main.dust[d].velocity.Y);}}
	private static void ExecuteStyle84Effects(Projectile p,float scanned)
	{
		if(p.type==455||p.type==642){Vector2 at=p.Center+p.velocity*(p.localAI[1]-14f);Ai84Sparks(p,at,229,2f,2f,1.7f,2);Ai84Smoke(p,at,5);DelegateMethods.v3_1=new Vector3(0.3f,0.65f,0.7f);Utils.PlotTileLine(p.Center,p.Center+p.velocity*p.localAI[1],(float)p.width*p.scale,DelegateMethods.CastLight);}
		if(p.type==461){Vector2 at=p.Center+p.velocity*(p.localAI[1]-8f);Ai84Sparks(p,at,226,1f,0.8f,1.2f,2);Ai84Smoke(p,at,5);DelegateMethods.v3_1=new Vector3(0.4f,0.85f,0.9f);Utils.PlotTileLine(p.Center,p.Center+p.velocity*p.localAI[1],(float)p.width*p.scale,DelegateMethods.CastLight);}
		if(p.type==537){float k=MathHelper.Clamp(MathHelper.Lerp(0f,1f,p.localAI[0]/30f),0f,1f);Vector2 at=p.Center+p.velocity*(p.localAI[1]-8f);int n=(int)(2f*k);if(n>0)Ai84Sparks(p,at,226,1f,0.8f,1.2f,n);Ai84Smoke(p,at,5+(int)((1f-k)*5f));DelegateMethods.v3_1=new Vector3(0.4f,0.85f,0.9f);Utils.PlotTileLine(p.Center,p.Center+p.velocity*p.localAI[1],(float)p.width*p.scale,DelegateMethods.CastLight);}
		if(p.type!=632||!(Math.Abs(p.localAI[1]-scanned)<100f)||!(p.scale>0.15f))return;
		float lum=0.5f,alphaMul=0f;float hue=p.GetLastPrismHue(p.ai[0],ref lum,ref alphaMul);Color color=Main.hslToRgb(hue,1f,lum);color.A=(byte)((float)(int)color.A*alphaMul);
		Vector2 tip=p.Center+p.velocity*(p.localAI[1]-14.5f*p.scale);float disco=Main.rgbToHsl(new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB)).X;
		for(int i=0;i<2;i++)
		{
			float a=p.velocity.ToRotation()+((Main.rand.Next(2)==1)?(-1f):1f)*((float)Math.PI/2f);float k=(float)Main.rand.NextDouble()*0.8f+1f;Vector2 v=new Vector2((float)Math.Cos(a)*k,(float)Math.Sin(a)*k);
			int d=Dust.NewDust(tip,0,0,267,v.X,v.Y);Main.dust[d].color=color;Main.dust[d].scale=1.2f;if(p.scale>1f){Main.dust[d].velocity*=p.scale;Main.dust[d].scale*=p.scale;}Main.dust[d].noGravity=true;
			if(p.scale!=1.4f&&d!=6000){Dust c=Dust.CloneDust(d);c.color=Color.White;c.scale/=2f;}
			float h=(disco+Main.rand.NextFloat()*0.4f)%1f;Main.dust[d].color=Color.Lerp(color,Main.hslToRgb(h,1f,0.75f),p.scale/1.4f);
		}
		Ai84Smoke(p,tip,5);DelegateMethods.v3_1=color.ToVector3()*0.3f;float ripple=0.1f*(float)Math.Sin(Main.GlobalTimeWrappedHourly*20f);Vector2 size=new Vector2(p.velocity.Length()*p.localAI[1],(float)p.width*p.scale);float rot=p.velocity.ToRotation();
		if(Main.netMode!=2)((Terraria.GameContent.Shaders.WaterShaderData)Filters.Scene["WaterDistortion"].GetShader()).QueueRipple(p.position+new Vector2(size.X*0.5f,0f).RotatedBy(rot),new Color(0.5f,0.1f*(float)Math.Sign(ripple)+0.5f,0f,1f)*Math.Abs(ripple),size,Terraria.GameContent.Shaders.RippleShape.Square,rot);
		Utils.PlotTileLine(p.Center,p.Center+p.velocity*p.localAI[1],(float)p.width*p.scale,DelegateMethods.CastLight);
	}
	// Pristine aiStyle 60's owner block (buffs on touch, the light/torch pass over the spray's tiles, Kills).
	private static void ExecuteStyle60Contact(Projectile p)
	{
		int buff=103,time=1500;bool players=true;switch(p.type){case 406:buff=137;time=180;break;case 1042:buff=353;time=100;players=false;break;}
		Rectangle box=new Rectangle((int)p.position.X,(int)p.position.Y,p.width,p.height);
		for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(!npc.active||npc.dontTakeDamage||npc.lifeMax<=1)continue;if(box.Intersects(new Rectangle((int)npc.position.X,(int)npc.position.Y,npc.width,npc.height))){npc.AddBuff(buff,time);p.Kill();}}
		if(players)for(int i=0;i<255;i++){if(i!=p.owner&&Main.player[i].active&&!Main.player[i].dead&&box.Intersects(new Rectangle((int)Main.player[i].position.X,(int)Main.player[i].position.Y,Main.player[i].width,Main.player[i].height))){p.ApplyBuffTo(Main.player[i],buff,time);p.Kill();}}
		float bottom=p.Bottom.Y;int x0=(int)p.Left.X/16,x1=(int)p.Right.X/16,y0=(int)(p.Top.Y/16f),y1=(int)(bottom/16f);
		for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++)
		{
			if(!WorldGen.InWorld(x,y,10))continue;byte liquid=Main.tile[x,y].liquid;
			if(liquid>0){int k=(256-liquid)/32;if(bottom>(float)(y*16+k*2))p.Kill();}
			else if(buff==103&&Main.tile[x,y].active())WorldGen.TryToggleLight(x,y,false,skipWires:false);
			else if(buff==137&&Main.tile[x,y].active())WorldGen.TryToggleLight(x,y,true,skipWires:false);
			else if(buff==353&&Main.tile[x,y].active()&&Main.tile[x,y].type==4&&TorchID.Sets.IsABiomeTorch[Main.tile[x,y].frameY/22]){int torch=4,style=0;Main.player[p.owner].BiomeTorchPlaceStyle(ref torch,ref style,useWithoutTorchGodsFavor:true);if(style!=Main.tile[x,y].frameY/22){Main.tile[x,y].frameY=(short)(style*22);NetMessage.SendTileSquare(-1,x,y);}}
		}
	}
	private static void ExecuteStyle60Dust(Projectile p)
	{
		int kind=p.type==358?211:p.type==406?4:324;int alpha=p.type==406?175:75;Color color=p.type==406?new Color(0,80,255,100):default(Color);float big=p.type==1042?1f:1.2f;
		Color[] glitter={new Color(255,255,220),new Color(230,255,255),new Color(255,210,255),new Color(225,210,255)};
		for(int i=0;i<6;i++)
		{
			float dx=p.type==406?(p.velocity*i/6f).X:p.velocity.X/6f*(float)i,dy=p.type==406?(p.velocity*i/6f).Y:p.velocity.Y/6f*(float)i;
			int d=p.type==406?Dust.NewDust(p.position+Vector2.One*6f,p.width-12,p.height-12,kind,0f,0f,alpha,color,big):Dust.NewDust(new Vector2(p.position.X+6f,p.position.Y+6f),p.width-12,p.height-12,kind,0f,0f,alpha,default(Color),big);
			if(Main.rand.Next(2)==0)Main.dust[d].alpha+=25;if(Main.rand.Next(2)==0)Main.dust[d].alpha+=25;if(Main.rand.Next(2)==0)Main.dust[d].alpha+=25;
			Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.3f;Main.dust[d].velocity+=p.velocity*0.5f;Main.dust[d].position=p.Center;Main.dust[d].position.X-=dx;Main.dust[d].position.Y-=dy;Main.dust[d].velocity*=0.2f;
			if(p.type==1042){int pick=Main.rand.Next(6);Main.dust[d].color=glitter[pick<3?pick:3];}
		}
		if(Main.rand.Next(4)==0)
		{
			int d=p.type==406?Dust.NewDust(p.position+Vector2.One*6f,p.width-12,p.height-12,kind,0f,0f,alpha,color,1.2f):Dust.NewDust(new Vector2(p.position.X+6f,p.position.Y+6f),p.width-12,p.height-12,kind,0f,0f,75,default(Color),p.type==358?0.65f:0.6f);
			Main.dust[d].velocity*=0.5f;Main.dust[d].velocity+=p.velocity*0.5f;if(p.type==1042){int pick=Main.rand.Next(6);Main.dust[d].color=glitter[pick<3?pick:3];}
		}
	}
	// The portal swirl: inward (Next(10, 21) radius, +90 degrees) and outward (radius 30, -90 degrees) dusts.
	private static void Ai108In(Projectile p,int kind,float speed,float shrink,bool tag){Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);if(!float.IsNaN(shrink))v*=shrink;Dust d=Main.dust[Dust.NewDust(p.Center-v*30f,0,0,kind)];d.noGravity=true;d.position=p.Center-v*Main.rand.Next(10,21);d.velocity=v.RotatedBy(1.5707963705062866)*speed;d.scale=0.5f+Main.rand.NextFloat();d.fadeIn=0.5f;if(tag)d.customData=p.Center;}
	private static void Ai108Out(Projectile p,float speed,float shrink,bool tag){Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);if(!float.IsNaN(shrink))v*=shrink;Dust d=Main.dust[Dust.NewDust(p.Center-v*30f,0,0,240)];d.noGravity=true;d.position=p.Center-v*30f;d.velocity=v.RotatedBy(-1.5707963705062866)*speed;d.scale=0.5f+Main.rand.NextFloat();d.fadeIn=0.5f;if(tag)d.customData=p.Center;}
	private static void Ai108Beam(Projectile p,bool second)
	{
		Vector2 along=p.ai[1].ToRotationVector2();Vector2 side=along.RotatedBy(1.5707963705062866)*(Main.rand.Next(2)==0).ToDirectionInt()*Main.rand.Next(10,21);Vector2 reach=along*Main.rand.Next(-80,81);Vector2 v=(reach-side)/10f;
		int kind=second?Utils.SelectRandom<int>(Main.rand,229,229):229;Dust d=Main.dust[Dust.NewDust(p.Center,0,0,kind)];d.noGravity=true;d.position=p.Center+side;d.velocity=v;d.scale=0.5f+Main.rand.NextFloat();d.fadeIn=0.5f;
		if(second)return;reach=along*Main.rand.Next(40,121);v=(reach-side/2f)/10f;d=Main.dust[Dust.NewDust(p.Center,0,0,229)];d.noGravity=true;d.position=p.Center+side/2f;d.velocity=v;d.scale=1f+Main.rand.NextFloat();
	}
	private static void ExecuteStyle108Presentation(Projectile p,int id)
	{
		int type=p.type;int swirl=type==813?5:229;
		switch(id)
		{
		case 633: for(int i=0;i<25;i++){int kind=Utils.SelectRandom<int>(Main.rand,229,229,161);Dust d=Main.dust[Dust.NewDust(p.position,p.width,p.height,kind)];d.noGravity=true;d.scale=1.75f+Main.rand.NextFloat()*1.25f;d.fadeIn=0.25f;d.velocity*=3.5f+Main.rand.NextFloat()*0.5f;d.noLight=true;}break;
		case 634: SoundEngine.PlaySound(SoundID.Item117,p.position);break;
		case 635: if(type==579||type==813){if(Main.rand.Next(4)==0)Ai108In(p,swirl,4f,float.NaN,false);if(Main.rand.Next(4)==0)Ai108Out(p,2f,float.NaN,false);}if(type==578&&Main.rand.Next(2)==0)Ai108Beam(p,false);break;
		case 636: SoundEngine.PlaySound((type==579||type==578)?SoundID.Item113:SoundID.Item8,p.position);break;
		case 637: if(type==579||type==813){if(Main.rand.Next(2)==0)Ai108In(p,swirl,6f,float.NaN,true);if(Main.rand.Next(2)==0)Ai108Out(p,3f,float.NaN,true);}if(type==578)Ai108Beam(p,true);break;
		case 638: if(Main.rand.Next(2)==0)Ai108In(p,swirl,6f,float.NaN,true);else Ai108Out(p,3f,float.NaN,true);break;
		case 639: for(int i=0;i<2;i++){switch(Main.rand.Next(3)){case 0:Ai108In(p,swirl,6f,p.scale,true);break;case 1:Ai108Out(p,3f,p.scale,true);break;}}break;
		case 640: if(Main.rand.NextFloat()<p.Opacity){Dust d=Dust.NewDustPerfect(p.Center+Main.rand.NextVector2Circular(3f,20f),90);d.velocity=Vector2.UnitY;d.noGravity=true;d.scale=p.scale;}break;
		}
	}
	private static void ExecuteStyle113Presentation(Projectile p,int id,bool first)
	{
		Color mint=new Color(140,234,180);
		if(id==628){for(int i=0;i<6;i++){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,306,0f,0f,0,Color.Transparent,0.8f+Main.rand.NextFloat()*1.7f);dust.velocity=p.velocity.SafeNormalize(Vector2.Zero).RotatedBy((double)p.ai[2]*Math.PI*0.10000000149011612)*8f*(0.1f+Main.rand.NextFloat()*1.2f);dust.color=Color.Lerp(Color.White,mint,(float)i/10f);dust.noGravity=true;}}
		else if(id==629){for(int j=0;j<12;j++){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,306,0f,0f,0,Color.Transparent,0.8f+Main.rand.NextFloat()*1.7f);dust.velocity=p.velocity.SafeNormalize(Vector2.Zero).RotatedBy((float)Math.PI*2f*(float)j/12f)*8f*(0.1f+Main.rand.NextFloat()*1.2f);dust.color=Color.Lerp(Color.White,mint,(float)j/10f);dust.noGravity=true;}}
		else if(id==630)
		{
			int n=(int)p.ai[1];Vector2 center=p.Center;
			if(p.type==971&&n>0&&n<Main.maxNPCs&&p.timeLeft%2==0){Vector2 at=center-p.velocity.SafeNormalize(Vector2.Zero)*8f;Vector2 v=Main.npc[n].velocity+new Vector2(Main.rand.NextFloatDirection()*0.35f,2.5f);Dust dust=Dust.NewDustPerfect(at,4,v,0,new Color(120,50,120),0.65f);dust.fadeIn=0.25f;dust.noGravity=true;}
			if(p.type==975)
			{
				if(n>0&&n<Main.maxNPCs&&p.timeLeft%2==0)
				{
					Vector2 v=p.velocity.SafeNormalize(Vector2.Zero)*-7f+p.velocity.SafeNormalize(Vector2.Zero).RotatedByRandom(0.19634954631328583);Dust dust=Dust.NewDustPerfect(center,5,Vector2.Zero,0,default(Color),1.5f);dust.scale=1.1f;dust.velocity=v*0.85f+new Vector2(0f,0.85f);
					Vector2 spin=dust.velocity;dust.velocity=spin.RotatedBy((float)Math.PI*2f*Main.rand.NextFloatDirection()*0.025f);dust=Dust.CloneDust(dust.dustIndex);dust.velocity=spin.RotatedBy((float)Math.PI*2f*Main.rand.NextFloatDirection()*0.025f);dust.position+=dust.velocity;
					if(Main.rand.Next(3)==0){dust=Dust.CloneDust(dust.dustIndex);dust.velocity=dust.velocity.RotatedByRandom(0.39269909262657166)*0.9f;}
				}
				if(first)for(int m=0;m<10;m++){Vector2 v=Main.rand.NextVector2CircularEdge(4f,4f);Dust dust=Dust.NewDustPerfect(center,5,Vector2.Zero,0,default(Color),1.5f);dust.scale=1.5f;dust.velocity=v;dust.noGravity=true;}
			}
		}
		else if(id==631){for(int k=0;k<6;k++){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,306,0f,0f,0,Color.Transparent,0.8f+Main.rand.NextFloat()*1.7f);dust.velocity=p.velocity.SafeNormalize(Vector2.Zero)*3f*(-1f+Main.rand.NextFloat()*2f)+Main.rand.NextVector2Circular(1f,1f);dust.color=Color.Lerp(Color.White,mint,(float)k/10f);dust.noGravity=true;dust.position=p.Center;}}
		else{if(p.type==614)Lighting.AddLight(p.Center,0.2f,0.6f,0.7f);if(p.type==636)Lighting.AddLight(p.Center,0.8f,0.7f,0.4f);}
	}
	private static void ExecuteStyle117Burst(Projectile p,int kind)
	{
		Player o=Main.player[p.owner];
		if(kind==58)
		{
			SoundEngine.PlaySound(SoundID.Item14,p.position);
			for(int i=0;i<4;i++){int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,31,0f,0f,100,default(Color),1.5f);Main.dust[d].position=p.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*p.width/2f;}
			for(int i=0;i<10;i++)
			{
				int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6,0f,0f,200,default(Color),2.7f);Main.dust[d].position=p.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*p.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;
				d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6,0f,0f,100,default(Color),1.5f);Main.dust[d].position=p.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*p.width/2f;Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=2.5f;
			}
			for(int i=0;i<5;i++){int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6,0f,0f,0,default(Color),2.7f);Main.dust[d].position=p.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(p.velocity.ToRotation())*p.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;}
			for(int i=0;i<10;i++){int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,31,0f,0f,0,default(Color),1.5f);Main.dust[d].position=p.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(p.velocity.ToRotation())*p.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;}
		}
		else if(kind==59)
		{
			SoundEngine.PlaySound(SoundID.Item14,p.position);
			for(int i=0;i<20;i++){int d=Dust.NewDust(p.position,p.width,p.height,135,0f,0f,100,default(Color),1.5f);Main.dust[d].position=p.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*p.width/2f;Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=2.5f;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(o.cPet,o);}
			for(int i=0;i<15;i++){int d=Dust.NewDust(p.position,p.width,p.height,135,0f,0f,0,default(Color),2.7f);Main.dust[d].position=p.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(p.velocity.ToRotation())*p.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(o.cPet,o);}
			float a1=(float)Main.rand.NextDouble()*((float)Math.PI*2f),a2=(float)Main.rand.NextDouble()*((float)Math.PI*2f),a3=(float)Main.rand.NextDouble()*((float)Math.PI*2f);
			float s1=7f+(float)Main.rand.NextDouble()*7f,s2=7f+(float)Main.rand.NextDouble()*7f,s3=7f+(float)Main.rand.NextDouble()*7f;float top=s1;if(s2>top)top=s2;if(s3>top)top=s3;
			for(int i=0;i<200;i++)
			{
				float sp=top;if(i>50)sp=s2;if(i>100)sp=s1;if(i>150)sp=s3;
				int d=Dust.NewDust(p.position,6,6,135,0f,0f,100);Vector2 v=Main.dust[d].velocity;Main.dust[d].position=p.Center;v.Normalize();v*=sp;
				if(i>150){v.Y*=0.5f;v=v.RotatedBy(a3);}else if(i>100){v.X*=0.5f;v=v.RotatedBy(a1);}else if(i>50){v.Y*=0.5f;v=v.RotatedBy(a2);}
				Main.dust[d].velocity*=0.2f;Main.dust[d].velocity+=v;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(o.cPet,o);
				if(i<=200){Main.dust[d].scale=2f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=Main.rand.NextFloat()*2f;if(Main.rand.Next(4)==0)Main.dust[d].fadeIn=2.5f;Main.dust[d].noLight=true;if(i<100){Main.dust[d].position+=Main.dust[d].velocity*20f;Main.dust[d].velocity*=-1f;}}
			}
		}
		else if(kind==60)ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.DeadCellsMushroomBoiExplosion,new ParticleOrchestraSettings{PositionInWorld=p.Center,MovementVector=Vector2.Zero},p.owner);
	}
	private static void ExecuteStyle29Presentation(Projectile p,int id,float fade)
	{
		Vector2 pos=new Vector2(p.position.X,p.position.Y);
		if(id==574)
		{
			int alpha=p.type==619?(int)p.ai[0]:50;
			for(int i=0;i<3;i++){int d=Dust.NewDust(pos,p.width,p.height,254,p.velocity.X,p.velocity.Y,alpha,default(Color),1.2f);Main.dust[d].position=(Main.dust[d].position+p.Center)/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.5f;}
			for(int j=0;j<2;j++){int d=Dust.NewDust(pos,p.width,p.height,255,p.velocity.X,p.velocity.Y,alpha,default(Color),0.4f);if(j==0)Main.dust[d].position=(Main.dust[d].position+p.Center*5f)/6f;else Main.dust[d].position=(Main.dust[d].position+(p.Center+p.velocity/2f)*5f)/6f;Main.dust[d].velocity*=0.1f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=1f;}
		}
		else if(id==575)
		{
			int big=p.type==620?(int)p.ai[0]:254,small=p.type==620?(int)p.ai[0]:255;
			for(int k=0;k<2;k++){int d=Dust.NewDust(pos,p.width,p.height,big,p.velocity.X,p.velocity.Y,50,default(Color),1.1f);Main.dust[d].position=(Main.dust[d].position+p.Center)/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.3f;Main.dust[d].scale*=fade;}
			{int d=Dust.NewDust(pos,p.width,p.height,small,p.velocity.X,p.velocity.Y,50,default(Color),0.6f);Main.dust[d].position=(Main.dust[d].position+p.Center*5f)/6f;Main.dust[d].velocity*=0.1f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=0.9f*fade;Main.dust[d].scale*=fade;}
		}
		else if(id==576)
		{
			if(Main.rand.Next(3)==0){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,226,p.velocity.X,p.velocity.Y,50,default(Color),0.4f);dust.noGravity=true;dust.velocity=dust.velocity*0f+p.velocity*0.5f;if(Main.rand.Next(3)!=0)dust.velocity*=1.4f;}
			Lighting.AddLight(p.Center,0.2f,0.5f,0.7f);
		}
		else
		{
			int num=p.type-121+86;if(p.type==597)num=262;if(p.type==1120)num=170;
			if(id==577){bool roll=p.type!=1120;int count=p.type==1120?1:2;for(int i=0;i<count;i++)if(!roll||Main.rand.Next(5)==0){int d=Dust.NewDust(pos,p.width,p.height,num,p.velocity.X,p.velocity.Y,50,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.3f;}}
			else if(id==578)
			{
				SoundEngine.PlaySound(p.type==1120?SoundID.Item72:SoundID.StackableItem8ForRubyStaff,p.position);
				if(p.type==1120)for(float a=0f;a<(float)Math.PI*4f;a+=(float)Math.PI/2f){int d=Dust.NewDust(pos,p.width,p.height,num,p.velocity.X,p.velocity.Y,50,default(Color),1.2f);Main.dust[d].noGravity=true;Main.dust[d].velocity=((float)Math.PI/4f+a).ToRotationVector2()*Main.rand.NextFloat()*3f+p.velocity*0.3f*Main.rand.NextFloat();}
			}
			else
			{
				float r=1f,g=1f,b=1f;
				switch(num-85){case 3:r*=0f;g*=0.1f;b*=1.3f;break;case 5:r*=1f;g*=0.1f;b*=0.1f;break;case 4:r*=0f;g*=1f;b*=0.1f;break;case 1:r*=0.9f;g*=0f;b*=0.9f;break;case 6:r*=1.3f;g*=1.3f;b*=1.3f;break;case 2:r*=0.9f;g*=0.9f;b*=0f;break;default:if(num==262){r*=0.9f;g*=0.6f;b*=0.2f;}break;}
				Lighting.AddLight(p.Center,1f*r,1f*g,1f*b);
			}
		}
	}
	// Host commands that return the projectile must run on the native side's staged state: the AI sweep's reference
	// projectile has already run the managed AI.
	private static bool HostDeltaCommand(int kind){return kind==48||kind==51||kind==52||kind==54||kind==55||kind==66||kind==67||kind==71||kind==72||kind==73||kind==77||kind==82||kind==86||kind==90||kind==92||kind==93||kind==96||kind==97||kind==98||kind==99||kind==102;}
	private static Projectile Staged(NativeProjectileRecord record,NativeProjectileAux aux){Projectile staged=new Projectile();Apply(staged,ref record,ref aux);return staged;}
	private static bool ExecuteStyle7Command(Projectile projectile,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		Player owner=Main.player[projectile.owner];int x=command.Ints[0],y=command.Ints[1];
		switch(command.Kind)
		{
		case 32: WorldGen.KillTile(x,y);if(Main.netMode!=0)NetMessage.SendData(17,-1,-1,null,20,x,y);return true;
		case 33: result.BoolValue=B(owner.IsBlacklistedForGrappling(new Point(x,y)));return true;
		case 34: if(owner.grapCount<10){owner.grappling[owner.grapCount]=command.Ints[0];owner.grapCount++;}return true;
		case 35: WorldGen.KillTile(x,y,fail:true,effectOnly:true);SoundEngine.PlaySound(0,x*16,y*16);return true;
		case 37: owner.SetDummyItemTime(command.Ints[0]);return true;
		case 38: owner.ChangeDir(command.Ints[0]);return true;
		case 39: owner.itemRotation=command.Floats[0];return true;
		case 40: owner.heldProj=command.Ints[0];return true;
		case 41: owner.afkCounter=0;owner.afkCounterForKiting=0;return true;
		case 42: if(command.Ints[1]==755)owner.batsOfLight=false;else if(command.Ints[1]==864)owner.smolstar=false;else if(command.Ints[1]==1119)owner.forbiddenMinion=false;else if(command.Ints[1]==917)owner.coolWhipBuff=false;else if(command.Ints[1]==759)owner.babyBird=false;else if(command.Ints[1]==625)owner.stardustDragon=false;else if(command.Ints[1]==623)owner.stardustGuardian=false;else owner.empressBlade=false;return true;
		// Style 142 (Monk staff 708): 49 the shot on item animations 2/6/10, 50 the end-of-swing reuseDelay.
		case 49:
		{
			Vector2 dir=projectile.velocity.SafeNormalize(Vector2.UnitY);Vector2 shot=dir+Main.rand.NextVector2Square(-0.2f,0.2f);shot*=12f;
			switch(command.Ints[0]){case 2:shot=dir.RotatedBy(0.3839724659919739);break;case 6:shot=dir.RotatedBy(-0.3839724659919739);break;case 10:shot=dir.RotatedBy(0.0);break;}
			shot*=10f+(float)Main.rand.Next(4);Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center,shot,709,projectile.damage,0f,projectile.owner);return true;
		}
		case 50: owner.reuseDelay=command.Ints[0];return true;
		// Style 61 (fishing bobbers): 62 afkCounterForKiting, 64 ReduceRemainingChumsInPool, 65 the bait warning, 66 FishingCheck.
		case 62: owner.afkCounterForKiting=0;return true;
		// Style 19: 68 MatchItemTimeToItemAnimation, 69 the 367 spear's random spread of 1107-1109.
		case 68: owner.MatchItemTimeToItemAnimation();return true;
		// Style 204 (Digtoise): 85 the prologue (bits 0 kill, 1 unloaded, 2 petted, 3 sync pulse), 86 DoPalAppearEffect,
		// 87 the SolidTile3 probes (bits 0 nothing ahead, 1 wall ahead, 2 floor below), 88 the PickTile dig (1 when blocked).
		case 85:
		{
			int bits=0;if(owner.dead||owner.noBuilding){result.IntValue=1;return true;}
			if((Main.GameUpdateCount+(ulong)projectile.whoAmI)%60*10==0L)bits|=8;
			Point at=(projectile.Bottom+new Vector2(0f,-15f)).ToTileCoordinates();
			for(int i=-3;i<=-3;i+=6)for(int j=-2;j<=2;j+=4){if(Main.netMode==2)RemoteClient.CheckSection(projectile.owner,new Point(at.X+i,at.Y+j).ToWorldCoordinates(),0);else if(!WorldGen.IsTileLoaded(at.X+i,at.Y+j)){result.IntValue=bits|2;return true;}}
			if(owner.petting.isPetting&&owner.petting.proj==projectile.whoAmI)bits|=4;
			result.IntValue=bits;return true;
		}
		case 86: Ai204AppearMethod.Invoke(projectile,new object[]{owner,true});Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		case 87:
		{
			int side=command.Ints[0],bits=0;Point at=(projectile.Bottom+new Vector2(0f,-15f)).ToTileCoordinates();
			if(side!=0){Point ahead=(projectile.Bottom+new Vector2((float)(projectile.width*side)/2f+(float)(side*2),2f)).ToTileCoordinates();Point next=new Point(ahead.X+side,ahead.Y);
				if(!WorldGen.SolidTile3(ahead.X,ahead.Y)&&!WorldGen.SolidTile3(next.X,next.Y)&&!WorldGen.SolidTile3(next.X,next.Y))bits|=1;
				int col=at.X+side*2;for(int k=at.Y-2;k<=at.Y;k++)if(WorldGen.SolidTile3(col,k))bits|=2;}
			if(command.Ints[1]!=0)for(int l=at.X-1;l<=at.X+1;l++)if(WorldGen.SolidTile3(l,at.Y+1))bits|=4;
			result.IntValue=bits;return true;
		}
		case 88:
		{
			int side=command.Ints[0];bool down=command.Ints[1]!=0;Point at=(projectile.Bottom+new Vector2(0f,-15f)).ToTileCoordinates();int power=26,asIf=26;
			if(projectile.type==1123){Item pick=owner.GetBestPickaxe();if(pick!=null)power=Math.Max(power,pick.pick);asIf=36;}
			int hit=0,tried=0;
			if(down){int row=at.Y+1;for(int x2=at.X-1;x2<=at.X+1;x2++)if(WorldGen.SolidTile3(x2,row)){tried++;owner.PickTile_DetermineDamage(x2,row,power,Main.tile[x2,row],respectTransformingTiles:false,out var _,out var dmg);if(dmg>0){hit++;owner.PickTile(x2,row,power,asIf);}}}
			if(side!=0){int col=at.X+side*2;for(int y2=at.Y-2;y2<=at.Y;y2++)if(WorldGen.SolidTile3(col,y2)){tried++;owner.PickTile_DetermineDamage(col,y2,power,Main.tile[col,y2],respectTransformingTiles:false,out var _,out var dmg);if(dmg>0){hit++;owner.PickTile(col,y2,power,asIf);}}}
			result.IntValue=(tried>0&&hit<tried)?1:0;return true;
		}
		// Style 99 (yoyos): 93 the lifetime and recall (Ints[0]: a second yoyo; returning the projectile), 94 Amarok's 604 shot,
		// 95 AI_AdjustPlayerItemRotationToFaceProjectile.
		case 93:
		{
			projectile.localAI[0]++;if(command.Ints[0]!=0)projectile.localAI[0]+=(float)Main.rand.Next(10,31)*0.1f;
			float life=projectile.localAI[0]/60f;life/=(1f+owner.meleeSpeed)/2f;float limit=ProjectileID.Sets.YoyosLifeTimeMultiplier[projectile.type];
			if(Main.player[Main.myPlayer].yoyoString&&limit>0f)limit*=1.5f;if(projectile.ai[0]<=-2f)limit=-1f;
			if(limit!=-1f&&life>limit){for(int j=0;j<1000;j++){Projectile q=Main.projectile[j];if(q.active&&q.aiStyle==projectile.aiStyle&&q.ai[0]>=0f&&q.owner==projectile.owner){q.ai[0]=-1f;q.netUpdate=true;}}projectile.ai[0]=-1f;}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 94:
		{
			float best=400f;Vector2 v=projectile.velocity;Vector2 kick;do{kick=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));}while(kick==Vector2.Zero);kick.Normalize();kick*=(float)Main.rand.Next(10,41)*0.1f;if(Main.rand.Next(3)==0)kick*=2f;v*=0.25f;v+=kick;
			for(int k=0;k<Main.maxNPCs;k++){if(!Main.npc[k].CanBeChasedBy(projectile))continue;float nx=Main.npc[k].position.X+(float)(Main.npc[k].width/2),ny=Main.npc[k].position.Y+(float)(Main.npc[k].height/2);float d=Math.Abs(projectile.position.X+(float)(projectile.width/2)-nx)+Math.Abs(projectile.position.Y+(float)(projectile.height/2)-ny);
				if(d<best&&Collision.CanHit(projectile.position,projectile.width,projectile.height,Main.npc[k].position,Main.npc[k].width,Main.npc[k].height)){best=d;v.X=nx;v.Y=ny;v-=projectile.Center;v=v.SafeNormalize(Vector2.Zero);v*=8f;}}
			v*=0.8f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center.X-v.X,projectile.Center.Y-v.Y,v.X,v.Y,604,projectile.damage,projectile.knockBack,projectile.owner);return true;
		}
		case 95: projectile.AI_AdjustPlayerItemRotationToFaceProjectile();return true;
		// Style 25 (boulders): 101 1054's cobweb placement, 102 1047's rainbow pass (returning the projectile; IntValue 1 while it
		// flies through blocks).
		case 101:
			for(int cx=(int)(projectile.position.X+1f)/16;cx<=(int)(projectile.position.X+(float)projectile.width)/16;cx++)
				for(int cy=(int)(projectile.position.Y+1f)/16;cy<=(int)(projectile.position.Y+(float)projectile.height)/16;cy++)
					if(!Main.tile[cx,cy].active()&&Main.tile[cx,cy].liquid==0&&Main.rand.Next(7)==0){WorldGen.PlaceTile(cx,cy,51,mute:true);if(Main.netMode==2)NetMessage.SendTileSquare(-1,cx,cy);}
			return true;
		case 102:
		{
			Projectile p=projectile;bool through=false;Vector3 glow=Main.hslToRgb(Main.GlobalTimeWrappedHourly*120f%300f/300f,1f,0.6f).ToVector3();
			if(++p.frameCounter>=2){p.frameCounter=0;if(++p.frame>=100)p.frame=0;}
			Vector3 bright=(DelegateMethods.v3_1=glow*1.4f);
			for(int i=0;i<p.oldPos.Length&&!(p.oldPos[i]==Vector2.Zero);i++){float f=(float)i/(float)p.oldPos.Length;int k=1;float fade=Utils.Remap(f,0f,1f,1f,0f);k*=k;DelegateMethods.v3_1=bright*(fade*(float)k);Point at=(p.oldPos[i]+p.Size/2f).ToTileCoordinates();DelegateMethods.CastLightOpen(at.X,at.Y);}
			p.tileCollide=p.ai[1]==0f&&!Collision.SolidCollision(p.position,p.width,p.height);
			if(p.ai[1]>0f){through=!p.tileCollide;p.ai[1]--;}
			else{if(Main.rand.Next(4)==0){object[] args={null,null,null};Ai25AreasMethod.Invoke(p,args);if(!p.Hitbox.Intersects((Rectangle)args[1]))Ai25BounceMethod.Invoke(p,null);}if(p.owner==Main.myPlayer&&Main.rand.Next(180)==0)Ai25BounceMethod.Invoke(p,null);}
			ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.ShimmerBlock,new ParticleOrchestraSettings{PositionInWorld=p.Center+Main.rand.NextVector2CircularEdge(p.width/2,p.height/2),MovementVector=p.velocity*0.05f});
			result.IntValue=through?1:0;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		// Style 205 (RC car): 98 the owner's input bits and jump toggle (returning the projectile), 99 the tracked RCCar loop
		// (Floats volume and pitch; returning the projectile), 100 CheckSectionsInCaseOwnerIsWatching.
		case 98:
		{
			BitsByte held=(byte)projectile.ai[0];bool wasJump=held[4];bool swim=held[5];bool flipped=owner.gravDir==-1f;BitsByte bits=(byte)0;Player.PlayerInputSyncCache input=owner.LocalInputCache;
			bits[0]=input.controlLeft^flipped;bits[1]=input.controlRight^flipped;bits[2]=input.controlUp;bits[3]=input.controlDown;bits[4]=input.controlJump;
			if(!wasJump&&input.controlJump&&projectile.velocity.Y!=0f){SoundEngine.PlaySound(22);swim=!swim;for(int i=0;i<2;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226);dust.noLightEmittance=true;dust.scale=0.6f;dust.noGravity=true;}}
			bits[5]=swim;float value=(int)(byte)bits;if(projectile.ai[0]!=value){projectile.ai[0]=value;projectile.netUpdate=true;}Main.DroneCameraTracker.Track(projectile);
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 99:
		{
			float volume=command.Floats[0];ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[2]));
			if(sound==null&&volume!=0f){SlotId slot=SoundEngine.PlayTrackedLoopedSound(SoundID.RCCar,projectile.Center,new ProjectileAudioTracker(projectile).IsActiveAndInGame);projectile.localAI[2]=slot.ToFloat();sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[2]));}
			if(sound!=null){sound.Volume=volume;sound.Position=projectile.Center;sound.Pitch=command.Floats[1];}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 100: Ai205SectionsMethod.Invoke(projectile,null);return true;
		// Style 84: 97 the laser's anchoring (returning the projectile; BoolValue/FloatValue/IntValue the sampling point, or
		// BoolValue 0 with IntValue 1 when pristine kills here: Rust issues that Kill).
		case 97:
		{
			_ai84Kill=false;Vector2? sample=ExecuteStyle84Anchor(projectile);if(_ai84Kill)result.IntValue=1;else if(sample.HasValue){result.BoolValue=1;result.FloatValue=sample.Value.X;result.IntValue=BitConverter.ToInt32(BitConverter.GetBytes(sample.Value.Y),0);}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 96: Ai99CounterweightMethod.Invoke(projectile,null);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 60: 92 the owner's spray contact pass (returning the projectile).
		case 92: ExecuteStyle60Contact(projectile);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 108: 91 the portal's release at tick 90.
		case 91:
			if(projectile.type==578){Vector2 v=projectile.ai[1].ToRotationVector2()*8f;float seed=Main.rand.Next(80);Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center.X-v.X,projectile.Center.Y-v.Y,v.X,v.Y,580,50,1f,Main.myPlayer,projectile.ai[1],seed);}
			else if(projectile.type==579){for(int i=0;i<2;i++){int n=NPC.NewNPC(projectile.GetNPCSource_FromThis(),(int)projectile.Center.X,(int)projectile.Center.Y,427);Main.npc[n].velocity=-Vector2.UnitY.RotatedByRandom(6.2831854820251465)*Main.rand.Next(4,9)-Vector2.UnitY*2f;Main.npc[n].netUpdate=true;}}
			else if(projectile.type==813){int n=NPC.NewNPC(projectile.GetNPCSource_FromThis(),(int)projectile.Center.X,(int)projectile.Center.Y,619);Main.npc[n].netUpdate=true;}
			return true;
		// Style 113: 89 the stuck NPC's HitEffect, 90 1024's ResetLocalNPCHitImmunity and Damage (returning the projectile).
		case 89: Main.npc[command.Ints[0]].HitEffect(0,1.0);return true;
		case 90: projectile.ResetLocalNPCHitImmunity();projectile.Damage();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 120: 84 the owner's tankPet.
		case 84: Main.player[command.Ints[0]].tankPet=command.Ints[1];Main.player[command.Ints[0]].tankPetReset=false;return true;
		// Style 88 (465): 83 the storm orb's volley at up to five visible players.
		case 83:
		{
			int[] targets=new int[5];Vector2[] at=new Vector2[5];int count=0;
			for(int i=0;i<255;i++){if(!Main.player[i].active||Main.player[i].dead)continue;Vector2 c=Main.player[i].Center;float d=Vector2.Distance(c,projectile.Center);
				if(d<2000f&&Collision.CanHit(projectile.Center,1,1,c,1,1)){targets[count]=i;at[count]=c;int n=count+1;count=n;if(n>=at.Length)break;}}
			for(int k=0;k<count;k++){Vector2 v=at[k]-projectile.Center;float seed=Main.rand.Next(100);Vector2 shot=Vector2.Normalize(v.RotatedByRandom(0.7853981852531433))*7f;
				Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center.X,projectile.Center.Y,shot.X,shot.Y,466,projectile.damage,0f,Main.myPlayer,v.ToRotation(),seed);}
			return true;
		}
		// Style 144 (1050): 82 the axe fairy's tree search and shake (returning the projectile; BoolValue the shake target found,
		// IntValue its tile x << 16 | y).
		case 82:
		{
			int dir=projectile.direction;Point at=projectile.Center.ToTileCoordinates();int left=12;bool shake=false;
			while(!shake&&left>0&&WorldGen.InWorld(at.X,at.Y)){Tile tile=Main.tile[at.X,at.Y];if(tile==null)break;if(tile.active()){shake=TileID.Sets.IsShakeable[tile.type];if(shake||WorldGen.SolidTile(at))break;}left--;at.X+=dir;}
			if(left==0)at.X-=dir;
			if(shake&&projectile.frameCounter==0&&(projectile.frame==8||projectile.frame==12))
			{
				Tile cache=Main.tile[at.X,at.Y];WorldGen.KillTile_MakeTileDust(at.X,at.Y,cache);WorldGen.KillTile_PlaySounds(at.X,at.Y,fail:true,cache);
				int need=200+Main.rand.Next(100);if(Main.rand.Next(20)==0)need/=8;
				if(Main.netMode!=1&&projectile.localAI[2]>=(float)need&&Main.rand.Next(5)==0){projectile.localAI[2]=0f;WorldGen.KillTile_DropItems(at.X,at.Y,cache);}
			}
			result.BoolValue=B(shake);result.IntValue=(at.X<<16)|(at.Y&0xffff);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		// Style 92: 80 a peer cloud's velocity, 81 the gas trap's poison pulse (Floats[0] the radius).
		case 80: Main.projectile[command.Ints[0]].velocity=new Vector2(command.Floats[0],command.Floats[1]);return true;
		case 81:
		{
			float radius=command.Floats[0];
			if(Main.netMode!=2){Player local=Main.LocalPlayer;if(local.active&&!local.dead&&local.Center.Distance(projectile.Center)<=radius)projectile.ApplyBuffTo(local,20,2940);}
			if(Main.netMode==1)return true;
			for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc.active&&!npc.buffImmune[20]&&npc.Center.Distance(projectile.Center)<=radius)npc.AddBuff(20,2940);}
			return true;
		}
		// Style 10: 78 KillTile with the sync on any net mode, 79 SlopeTile with its sync.
		case 78: WorldGen.KillTile(x,y);if(Main.netMode!=0)NetMessage.SendData(17,-1,-1,null,0,x,y);return true;
		case 79: WorldGen.SlopeTile(x,y);if(Main.netMode!=0)NetMessage.SendData(17,-1,-1,null,14,x,y);return true;
		// Style 121: 77 a Stardust Dragon segment's link to its parent (pristine's else branch; still managed, returning the
		// projectile; IntValue 1 when pristine returns before the world clamp).
		case 77: result.IntValue=ExecuteStyle121Body(projectile)?1:0;Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 190: 76 the swing's per-type effects.
		case 76: ExecuteStyle190Effects(projectile);return true;
		// Style 22: 74 KillTile with the client sync, 75 PlaceTile for the owner with the client sync (result: success).
		case 74: WorldGen.KillTile(x,y);if(Main.netMode==1)NetMessage.SendData(17,-1,-1,null,0,x,y);return true;
		case 75: {bool placed=WorldGen.PlaceTile(x,y,command.Ints[2],mute:false,forced:false,command.Ints[3]);if(placed&&Main.netMode==1)NetMessage.SendData(17,-1,-1,null,1,x,y,(float)command.Ints[2]);result.BoolValue=B(placed);return true;}
		// Style 112 (644): 73 the tick-30 blast: DoRainbowCrystalStaffExplosion and the owner's 60x60 Damage (returning the projectile).
		case 73:
			Ai112BlastMethod.Invoke(projectile,null);
			if(Main.myPlayer==projectile.owner)
			{
				projectile.friendly=true;int w=projectile.width,h=projectile.height,pen=projectile.penetrate;
				projectile.position=projectile.Center;projectile.width=(projectile.height=60);projectile.Center=projectile.position;projectile.penetrate=-1;projectile.maxPenetrate=-1;projectile.Damage();
				projectile.penetrate=pen;projectile.position=projectile.Center;projectile.width=w;projectile.height=h;projectile.Center=projectile.position;projectile.friendly=false;
			}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 9: 72 the legacy magic missile (type 491), still managed (returning the projectile).
		case 72: Ai9OldMethod.Invoke(projectile,null);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 53: 71 the sentry carried on the backpack (pristine AI_053_FrostHydra's flag block, returning the projectile).
		case 71:
			projectile.SetAsSelectedSentryBackpackTarget();if(projectile.ai[0]<=0f)projectile.direction=(projectile.spriteDirection=owner.direction);
			projectile.velocity=Vector2.Zero;projectile.tileCollide=false;if(projectile.ai[0]==0f)projectile.frame=0;SentryRepositionMethod.Invoke(projectile,null);
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 102: 70 Player.FindClosest for the projectile's box.
		case 70: result.IntValue=command.Ints[0]==1?Player.FindClosest(projectile.Center,0,0):Player.FindClosest(projectile.position,projectile.width,projectile.height);return true;
		case 69:
		{
			int count=Main.rand.Next(1,4);
			for(int i=0;i<count;i++){Vector2 v=projectile.velocity;v.X*=0.7f+Main.rand.NextFloat()*0.6f;v.Y*=0.7f+Main.rand.NextFloat()*0.6f;v*=0.8f+Main.rand.NextFloat()*0.4f;
				int n=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center.X,projectile.Center.Y,v.X*2f,v.Y*2f,1107+Main.rand.Next(3),(int)((double)projectile.damage*0.5),0f,projectile.owner);Main.projectile[n].timeLeft=Main.rand.Next(30,150);}
			return true;
		}
		// Style 147: 67 AI_147_Explosion (returning the projectile).
		case 67: projectile.AI_147_Explosion();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		case 64: Ai61ReduceChumsMethod.Invoke(projectile,null);return true;
		case 65: owner.displayedFishingInfo=Terraria.Localization.Language.GetTextValue("GameUI.FishingWarning");return true;
		case 66: projectile.FishingCheck();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		// Style 140 (697): 61 the 698 ground impact with its crit bonus and tracked sound.
		case 61:
		{
			int n=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),new Vector2(command.Floats[0],command.Floats[1]),new Vector2(command.Floats[2],command.Floats[3]),command.Ints[0],command.Ints[1],0f,command.Ints[2]);
			Main.projectile[n].bonusCritChance=25;SoundEngine.PlayTrackedSound(SoundID.DD2_MonkStaffGroundImpact,projectile.Center);return true;
		}
		// Style 155 (Mystic snake coil): 58 AI_155_RemoveRope, 59 the rope PlaceTile loop, 60 the AI_155_SpawnRopeIn sweep.
		// Ints: x, the start row (from ai[0]), the end row (from position.Y), the owner.
		case 58: Ai155RemoveRopeMethod.Invoke(projectile,new object[]{new Point(x,y),new Point(x,command.Ints[2])});return true;
		case 59:
			for(int row=y;row>command.Ints[2];row--)
				if((WorldGen.TileEmpty(x,row)||Main.tileCut[Main.tile[x,row].type])&&WorldGen.PlaceTile(x,row,504,mute:false,forced:false,command.Ints[3])&&Main.netMode==1)NetMessage.SendData(17,-1,-1,null,1,x,row,504f);
			return true;
		case 60:
			for(int row=y;row>=command.Ints[2];row--){Tile tile=Main.tile[x,row];if(tile.active()&&tile.type==504)Ai155SpawnRopeInMethod.Invoke(projectile,new object[]{x,row});}
			return true;
		// 56: a spawn whose direction is Vector2.UnitY.RotatedByRandom(2 pi) * Floats[2], ai[1] the parent's key (style 118's 618 burst).
		case 56:
		{
			Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465)*command.Floats[2];
			Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],v.X,v.Y,command.Ints[0],command.Ints[1],0f,command.Ints[2],0f,projectile.key);return true;
		}
		// Style 100 (Medusa 535): 54 the gaze, 55 the held-out placement (pristine AI_100_Medusa).
		case 54:
		{
			float period=(int)(60f*owner.GetSlowMagicScalar())/4;bool gazing=command.Ints[0]!=0;
			if(!gazing||projectile.ai[0]%period==0f)
			{
				Vector2 position=owner.Center+new Vector2(owner.direction*4,owner.gravDir*2f);bool seen=false;
				for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc.active&&projectile.Distance(npc.Center)<320f&&npc.CanBeChasedBy(projectile)&&Collision.CanHitLine(npc.position,npc.width,npc.height,position,0,0)){seen=true;break;}}
				if(seen&&owner.CheckMana(owner.inventory[owner.selectedItem].mana,pay:true))
				{
					int damage=projectile.damage;position=projectile.Center;int count=0;float angle=0f;
					var targets=(List<Tuple<int,float>>)MedusaTargetsField.GetValue(null);targets.Clear();
					for(int j=0;j<Main.maxNPCs;j++){NPC npc=Main.npc[j];float d=projectile.Distance(npc.Center);if(npc.active&&d<320f&&npc.CanBeChasedBy(projectile)&&Collision.CanHitLine(npc.position,npc.width,npc.height,position,0,0))targets.Add(Tuple.Create(j,d));}
					targets.Sort((IComparer<Tuple<int,float>>)MedusaComparerField.GetValue(null));
					for(int k=0;k<targets.Count&&k<3;k++){NPC npc=Main.npc[targets[k].Item1];Vector2 v=npc.Center-position;angle+=v.ToRotation();count++;
						int n=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,v.X,v.Y,536,0,0f,projectile.owner,projectile.key);
						Main.projectile[n].Center=npc.Center;Main.projectile[n].damage=damage;Main.projectile[n].Damage();Main.projectile[n].damage=0;Main.projectile[n].Center=position;projectile.ai[0]=180f;}
					angle=count!=0?angle/(float)count:(owner.direction==1?0f:(float)Math.PI);
					for(int l=0;l<4;l++){Vector2 spread=(Main.rand.Next(4)==0)?(Vector2.UnitX.RotatedByRandom(6.2831854820251465)*new Vector2(200f,50f)*(Main.rand.NextFloat()*0.7f+0.3f)):(Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(angle)*new Vector2(200f,50f)*(Main.rand.NextFloat()*0.7f+0.3f));
						Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,spread.X,spread.Y,536,0,0f,projectile.owner,projectile.key);}
					projectile.ai[0]=60f;projectile.netUpdate=true;
				}
			}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 55:
		{
			Vector2 zero=new Vector2(command.Floats[0],command.Floats[1]);Vector2 hand=Main.OffsetsPlayerOnhand[owner.bodyFrame.Y/56]*2f;
			if(owner.direction!=1)hand.X=(float)owner.bodyFrame.Width-hand.X;if(owner.gravDir!=1f)hand.Y=(float)owner.bodyFrame.Height-hand.Y;
			hand-=new Vector2(owner.bodyFrame.Width-owner.width,owner.bodyFrame.Height-42)/2f;
			projectile.Center=(owner.RotatedRelativePoint(owner.MountedCenter-new Vector2(20f,42f)/2f+hand+zero)-projectile.velocity).Floor();
			owner.ChangeDir(projectile.direction);owner.heldProj=projectile.whoAmI;owner.SetDummyItemTime(2);
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		// Style 177 (969): 52 the tracked loop sound, 53 an older twister's ai[1] and netUpdate.
		case 52:
		{
			SlotId slot;
			if(projectile.soundDelay==0){projectile.soundDelay=-1;slot=SoundEngine.PlayTrackedSound(SoundID.DD2_BookStaffTwisterLoop,projectile.Center);projectile.localAI[1]=slot.ToFloat();}
			ActiveSound active=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[1]));
			if(active!=null){active.Position=projectile.Center;active.Volume=1f-Math.Max(projectile.ai[1]-555f,0f)/15f;}else{slot=SlotId.Invalid;projectile.localAI[1]=slot.ToFloat();}
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		case 53: Main.projectile[command.Ints[0]].ai[1]=command.Floats[0];Main.projectile[command.Ints[0]].netUpdate=true;return true;
		// Style 197: the turret carried on the sentry backpack (pristine AI_197_CeilingAndHoverTurret's flag4 block).
		case 51:
		{
			projectile.SetAsSelectedSentryBackpackTarget();
			projectile.Center=owner.MountedCenter+new Vector2(0f,owner.gravDir*4f);{Vector2 pos=projectile.position;pos.Y+=owner.gfxOffY;pos.X+=owner.direction*-26;projectile.position=pos;}
			projectile.spriteDirection=(projectile.direction=owner.direction);
			Vector2 headgear=Main.OffsetsPlayerHeadgear[owner.bodyFrame.Y/owner.bodyFrame.Height];headgear.Y-=2f;projectile.position+=headgear;
			projectile.Center=owner.RotatedRelativePoint(projectile.Center);projectile.position=projectile.position.Floor();projectile.velocity=Vector2.Zero;
			projectile.rotation=(owner.direction==1)?((float)Math.PI/2f):(-(float)Math.PI/2f);projectile.rotation+=owner.fullRotation;
			if((float)owner.height<owner.DefaultSize.Y){projectile.rotation=(float)Math.PI;projectile.scale=0.5f;projectile.Bottom=owner.Bottom+new Vector2(owner.direction*-4,4f);}else projectile.scale=1f;
			if(projectile.ai[0]==0f)Ai197TileCollisionMethod.Invoke(projectile,null);
			SentryRepositionMethod.Invoke(projectile,null);projectile.tileCollide=false;
			Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		// Style 169 (Smolstars): the recoil's sound, two dusts and the random kick, on the staged projectile.
		case 48:
			SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);
			for(int i=0;i<2;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,15,projectile.oldVelocity.X*0.2f,projectile.oldVelocity.Y*0.2f,0,default(Color),1.4f);if(Main.rand.Next(3)!=0){dust.scale*=1.3f;dust.velocity*=1.1f;}dust.noGravity=true;dust.fadeIn=0f;}
			projectile.velocity+=Main.rand.NextVector2CircularEdge(4f,4f);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		case 43: WorldGen.KillTile(x,y);NetMessage.SendData(17,-1,-1,null,0,x,y);return true;
		case 44: WorldGen.PlaceTile(x,y,command.Ints[2]);NetMessage.SendData(17,-1,-1,null,1,x,y,command.Ints[2]);return true;
		// Style 150 (golf club helper): 45 the tee placement, 46 the swing over every valid ball, 47 the right-click cancel.
		case 45: owner.TryPlacingAGolfBallNearANearbyTee(new Vector2(command.Floats[0],command.Floats[1]));return true;
		case 46:
			SoundEngine.PlaySound(SoundID.Item1,owner.Center);
			for(int j=0;j<1000;j++)
			{
				Projectile ball=Main.projectile[j];Vector2 shotVector=Main.MouseWorld-ball.Center;
				if(!ball.active||!ProjectileID.Sets.IsAGolfBall[ball.type]||ball.owner!=projectile.owner||!GolfHelper.ValidateShot(ball,owner,ref shotVector))continue;
				float spin=Main.rand.NextFloatDirection();
				for(float k=0f;k<1f;k+=0.1f){Dust dust=Dust.NewDustPerfect(ball.Center,31,((float)Math.PI*2f*k+spin).ToRotationVector2()*0.8f,127);dust.fadeIn=0f;if(k%0.2f==0f)dust.velocity*=0.4f;}
				SoundEngine.PlaySound(SoundID.Item126,ball.Center);
				if(projectile.owner==Main.myPlayer){GolfHelper.ShotStrength strength=GolfHelper.CalculateShotStrength(projectile,ball);Vector2 hit=Vector2.Normalize(shotVector)*strength.AbsoluteStrength;GolfHelper.HitGolfBall(ball,hit,strength.RoughLandResistance);NetMessage.SendData(27,-1,-1,null,j);}
			}
			return true;
		case 47: owner.mouseInterface=true;Main.blockMouse=true;owner.SetItemTime(0);owner.itemAnimation=0;owner.itemAnimationMax=0;owner.reuseDelay=0;return true;
		case 36: owner.UpdateBlacklistedTilesForGrappling();if(command.Ints[0]!=0)owner.DoQueenSlimeHookTeleport(projectile.Center);NetMessage.SendData(13,-1,-1,null,projectile.owner);return true;
		}
		// Style 163 (Chum): 557 the wet splash gores, 558 the trail gore, 559 the chum location (pristine AI_163_Chum).
		// Style 142: 560 the Monk staff 699 dusts, 561 the 708 light, 562 the 708 dusts (pristine AI_142_MonkStaffT2And3).
		if(command.Kind==3&&command.Ints[0]==560)
		{
			float progress=command.Floats[0];Vector2 anchor=new Vector2(command.Floats[1],command.Floats[2]),target=new Vector2(command.Floats[3],command.Floats[4]);
			Vector2 toTarget=anchor.DirectionTo(target);Vector2 dir=projectile.velocity.SafeNormalize(Vector2.UnitY);float count=2f;
			for(int i=0;(float)i<count;i++){Dust dust=Dust.NewDustDirect(projectile.Center,14,14,228,0f,0f,110);dust.velocity=anchor.DirectionTo(dust.position)*2f;dust.position=projectile.Center+dir.RotatedBy(progress*((float)Math.PI*2f)*2f+(float)i/count*((float)Math.PI*2f))*10f;dust.scale=1f+0.6f*Main.rand.NextFloat();dust.velocity+=dir*3f;dust.noGravity=true;}
			if(Main.rand.Next(3)==0){Dust dust=Dust.NewDustDirect(projectile.Center,20,20,228,0f,0f,110);dust.velocity=anchor.DirectionTo(dust.position)*2f;dust.position=projectile.Center+toTarget*-110f;dust.scale=0.45f+0.4f*Main.rand.NextFloat();dust.fadeIn=0.7f+0.4f*Main.rand.NextFloat();dust.noGravity=true;dust.noLight=true;}
			return true;
		}
		// Style 25: 648 1053's fire dusts, 649 1048's dust.
		if(command.Kind==3&&command.Ints[0]==648)
		{
			Projectile p=projectile;
			if(Main.rand.Next(3)==0){int d=Dust.NewDust(new Vector2(p.position.X+6f,p.position.Y+6f),p.width-12,p.height-12,31,0f,0f,100,default(Color),1.5f);Main.dust[d].velocity*=0.3f;Main.dust[d].velocity.Y-=2f;}
			if(Main.rand.Next(3)==0){int d=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,6,0f,0f,100,default(Color),1.5f);Main.dust[d].noGravity=true;}
			if(Main.rand.Next(3)==0){int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6,0f,0f,100);Main.dust[d].velocity.Y--;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==649){Projectile p=projectile;Vector2 at=p.Center+Main.rand.NextVector2Circular((float)p.width*0.4f,(float)p.height*0.4f);Dust d=Main.dust[Dust.NewDust(at-Vector2.One,2,2,322,(0f-p.velocity.X)*0.5f,(0f-p.velocity.Y)*0.5f,0,default(Color),0.75f+Main.rand.NextFloat()*0.25f)];d.noGravity=true;return true;}
		// Style 205: 645 the wall-swim dusts (Floats push and speed, Ints[1] input held), 646 the ground dust (Floats[0] the
		// probe drop), 647 the light.
		if(command.Kind==3&&command.Ints[0]==645)
		{
			Projectile p=projectile;float push=command.Floats[0],speed=command.Floats[1];bool pressed=command.Ints[1]!=0;int every=push!=0f?3:speed>0.2f?6:pressed?2:0;
			if(every!=0){float spread=0.3f,side=10f;Vector2 v=p.velocity;if(speed<0.2f)v=p.rotation.ToRotationVector2()*-4f;
				if(Main.rand.Next(every)==0)Dust.NewDustPerfect(p.Center+new Vector2(-15f,0f-side).RotatedBy(p.rotation)*p.scale,31,v*0.2f+Main.rand.NextVector2Circular(spread,spread),127);
				if(Main.rand.Next(every)==0)Dust.NewDustPerfect(p.Center+new Vector2(-15f,side).RotatedBy(p.rotation)*p.scale,31,v*0.2f+Main.rand.NextVector2Circular(spread,spread),127);}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==646)
		{
			Projectile p=projectile;float drop=command.Floats[0];
			for(int k=0;k<2;k++)if(!(Main.rand.NextFloat()<0.66f)){Vector2 at=p.position+new Vector2(0f,drop)+new Vector2((float)p.width/2f,p.height)+new Vector2((float)(-11*p.spriteDirection)*p.scale,0f);Vector2 v=Main.rand.NextVector2CircularEdge(2.5f,1f)*0.5f;if(v.Y>0f)v.Y*=-1f;Dust.NewDustPerfect(at,31,v,127);}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==647){Lighting.AddLight(projectile.Center,Vector3.One*0.3f);return true;}
		// Style 84: 643 the laser's dusts, lights and 632's ripple (Floats[0] this tick's scan length), 644 455's opening sound.
		if(command.Kind==3&&command.Ints[0]==643){ExecuteStyle84Effects(projectile,command.Floats[0]);return true;}
		if(command.Kind==3&&command.Ints[0]==644){SoundEngine.PlaySound(29,(int)projectile.position.X,(int)projectile.position.Y,104);return true;}
		// Style 99: 642 the 545/553 yoyo dust.
		if(command.Kind==3&&command.Ints[0]==642){if(projectile.type==545){if(Main.rand.Next(6)==0){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6);Main.dust[d].noGravity=true;}}else if(projectile.type==553&&Main.rand.Next(2)==0){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6);Main.dust[d].noGravity=true;Main.dust[d].scale=1.6f;}return true;}
		// Style 60: 641 the spray's trail dusts.
		if(command.Kind==3&&command.Ints[0]==641){ExecuteStyle60Dust(projectile);return true;}
		// Style 108: 633-640 the portal's sounds and stage dusts.
		if(command.Kind==3&&command.Ints[0]>=633&&command.Ints[0]<=640){ExecuteStyle108Presentation(projectile,command.Ints[0]);return true;}
		// Style 113: 628 1024's launch dusts, 629 its stick burst, 630 971/975's stuck dusts (Ints[1] the first stuck tick),
		// 631 1024's return burst, 632 the 614/636 light.
		if(command.Kind==3&&command.Ints[0]>=628&&command.Ints[0]<=632){ExecuteStyle113Presentation(projectile,command.Ints[0],command.Ints[1]!=0);return true;}
		// Style 204: 623 the petting joy, 624 the Digtoise call, 625 the summon sound, 626 the dig sound, 627 the dig light and
		// dust (Ints[1] contact, Ints[2] the side).
		if(command.Kind==3&&command.Ints[0]==623){SoundEngine.PlaySound(SoundID.PalDigtoiseJoy,projectile.Center);return true;}
		if(command.Kind==3&&command.Ints[0]==624){SoundEngine.PlaySound(SoundID.PalDigtoise,projectile.Center);return true;}
		if(command.Kind==3&&command.Ints[0]==625){SoundEngine.PlaySound(SoundID.PalSummon,projectile.Center);return true;}
		if(command.Kind==3&&command.Ints[0]==626){SoundEngine.PlaySound(SoundID.Item199,projectile.Center);return true;}
		if(command.Kind==3&&command.Ints[0]==627)
		{
			Projectile p=projectile;int side=command.Ints[2];Lighting.AddLight(p.Center,0.3f,0.3f,0.1f);
			if(command.Ints[1]!=0)for(int n=0;n<3;n++){Dust dust=Dust.NewDustDirect(p.position+new Vector2(side*20,p.height/2),p.width,p.height/2,213,-side*3,-2f);if(Main.rand.Next(3)==0){dust.scale=2f;dust.fadeIn=3f;}else dust.scale=3f;}
			return true;
		}
		// Style 120: 620 the guardian's light, 621 its appear/vanish burst, 622 its returning trail.
		if(command.Kind==3&&command.Ints[0]==620){Lighting.AddLight(projectile.Center,0.9f,0.9f,0.7f);return true;}
		if(command.Kind==3&&(command.Ints[0]==621||command.Ints[0]==622))
		{
			Projectile p=projectile;Player o=Main.player[p.owner];bool burst=command.Ints[0]==621;
			for(int i=0;i<(burst?30:2);i++)
			{
				int d=Dust.NewDust(p.position,p.width,p.height,135,0f,0f,200,default(Color),1.7f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;if(!burst)Main.dust[d].noLight=true;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(o.cPet,o);
				d=Dust.NewDust(p.position,p.width,p.height,135,0f,0f,100);Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=2.5f;if(!burst)Main.dust[d].noLight=true;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(o.cPet,o);
			}
			return true;
		}
		// Style 88: 616 the orb's sound, 617 the lights, 618 the orb's dusts, 619 the stopped bolt's dusts.
		if(command.Kind==3&&command.Ints[0]==616){SoundEngine.PlaySound(SoundID.Item121,projectile.position);return true;}
		if(command.Kind==3&&command.Ints[0]==617){if(projectile.type==465)Lighting.AddLight(projectile.Center,0.4f,0.85f,0.9f);else Lighting.AddLight(projectile.Center,0.3f,0.45f,0.5f);return true;}
		if(command.Kind==3&&command.Ints[0]==618)
		{
			Projectile p=projectile;
			{float a=(float)Main.rand.NextDouble()*1f-0.5f;if(a<-0.5f)a=-0.5f;if(a>0.5f)a=0.5f;Vector2 off=new Vector2((float)(-p.width)*0.2f*p.scale,0f).RotatedBy(a*((float)Math.PI*2f)).RotatedBy(p.velocity.ToRotation());
				int d=Dust.NewDust(p.Center-Vector2.One*5f,10,10,226,(0f-p.velocity.X)/3f,(0f-p.velocity.Y)/3f,150,Color.Transparent,0.7f);Main.dust[d].position=p.Center+off;Main.dust[d].velocity=Vector2.Normalize(Main.dust[d].position-p.Center)*2f;Main.dust[d].noGravity=true;}
			{float a=(float)Main.rand.NextDouble()*1f-0.5f;if(a<-0.5f)a=-0.5f;if(a>0.5f)a=0.5f;Vector2 off=new Vector2((float)(-p.width)*0.6f*p.scale,0f).RotatedBy(a*((float)Math.PI*2f)).RotatedBy(p.velocity.ToRotation());
				int d=Dust.NewDust(p.Center-Vector2.One*5f,10,10,226,(0f-p.velocity.X)/3f,(0f-p.velocity.Y)/3f,150,Color.Transparent,0.7f);Main.dust[d].velocity=Vector2.Zero;Main.dust[d].position=p.Center+off;Main.dust[d].noGravity=true;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==619)
		{
			Projectile p=projectile;
			if(Main.rand.Next(p.extraUpdates)==0&&(p.type==466||p.velocity!=Vector2.Zero||Main.rand.Next((p.localAI[1]==2f)?2:6)==0))
			{
				for(int i=0;i<2;i++){float a=p.rotation+((Main.rand.Next(2)==1)?(-1f):1f)*((float)Math.PI/2f);float k=(float)Main.rand.NextDouble()*0.8f+1f;Vector2 v=new Vector2((float)Math.Cos(a)*k,(float)Math.Sin(a)*k);int d=Dust.NewDust(p.Center,0,0,226,v.X,v.Y);Main.dust[d].noGravity=true;Main.dust[d].scale=1.2f;}
				if(Main.rand.Next(5)==0){Vector2 v=p.velocity.RotatedBy(1.5707963705062866)*((float)Main.rand.NextDouble()-0.5f)*p.width;int d=Dust.NewDust(p.Center+v-Vector2.One*4f,8,8,31,0f,0f,100,default(Color),1.5f);Main.dust[d].velocity*=0.5f;Main.dust[d].velocity.Y=0f-Math.Abs(Main.dust[d].velocity.Y);}
			}
			return true;
		}
		// Style 144: 614 702's dust and lights, 615 764's dusts.
		if(command.Kind==3&&command.Ints[0]==614)
		{
			Projectile p=projectile;Player player=Main.player[p.owner];Vector2 off=new Vector2((p.spriteDirection==-1)?(-6):(-2),-26f).RotatedBy(p.rotation);
			if(Main.rand.Next(24)==0){Dust dust=Dust.NewDustDirect(p.Center+off,4,4,135,0f,0f,100);if(Main.rand.Next(3)!=0){dust.noGravity=true;dust.velocity.Y-=3f;dust.noLight=true;}else if(Main.rand.Next(2)!=0)dust.noLight=true;dust.velocity*=0.5f;dust.velocity.Y-=0.9f;dust.scale+=0.1f+Main.rand.NextFloat()*0.6f;}
			DelegateMethods.v3_1=new Vector3(0.3f,0.5f,1f);Utils.PlotTileLine(p.Center,p.Center+p.velocity*6f,20f,DelegateMethods.CastLightOpen);Utils.PlotTileLine(p.Left,p.Right,20f,DelegateMethods.CastLightOpen);
			Utils.PlotTileLine(player.Center,player.Center+player.velocity*6f,40f,DelegateMethods.CastLightOpen);Utils.PlotTileLine(player.Left,player.Right,40f,DelegateMethods.CastLightOpen);return true;
		}
		if(command.Kind==3&&command.Ints[0]==615)
		{
			Projectile p=projectile;
			if(p.velocity.Length()<4f){if(p.velocity.Length()>0.1f&&Main.rand.Next(30)==0){Dust dust=Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,292,p.velocity.X*0.5f,p.velocity.Y*0.5f,150);dust.velocity*=0.3f;dust.noLightEmittance=true;}}
			else if(Main.rand.Next(15)==0)Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,292,p.velocity.X*0.5f,p.velocity.Y*0.5f,150,default(Color),0.9f).noLightEmittance=true;
			return true;
		}
		// Style 92: 613 the gas trap's opening particle.
		if(command.Kind==3&&command.Ints[0]==613){ParticleOrchestrator.BroadcastParticleSpawn(ParticleOrchestraType.GasTrap,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=Vector2.Zero});return true;}
		// Style 10: 612 the falling block's dust, by type.
		if(command.Kind==3&&command.Ints[0]==612){ExecuteStyle10Dust(projectile);return true;}
		// Style 121: 610 the sparkle roll, 611 the head's fade-in dusts.
		if(command.Kind==3&&command.Ints[0]==610)
		{
			if(Main.rand.Next(30)==0){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,135,0f,0f,0,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].fadeIn=2f;Point at=Main.dust[d].position.ToTileCoordinates();if(WorldGen.InWorld(at.X,at.Y,5)&&WorldGen.SolidTile(at.X,at.Y))Main.dust[d].noLight=true;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==611){for(int j=0;j<2;j++){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y),projectile.width,projectile.height,135,0f,0f,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].noLight=true;}return true;}
		// Style 190: 609 984's first-tick sound.
		if(command.Kind==3&&command.Ints[0]==609){SoundEffectInstance sound=SoundEngine.PlaySound(SoundID.Item60,projectile.position);if(sound!=null)sound.Volume*=0.65f;return true;}
		// Style 22: 606 the bolt dust, 607 the block's first-tick burst, 608 its idle dust (after Rust's Next(30)).
		if(command.Kind==3&&command.Ints[0]==606){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y),projectile.width,projectile.height,67);Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.3f;return true;}
		if(command.Kind==3&&command.Ints[0]==607){for(int i=0;i<10;i++){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y),projectile.width,projectile.height,67,0f,0f,0,default(Color),1.1f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=1.3f;}return true;}
		if(command.Kind==3&&command.Ints[0]==608){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y),projectile.width,projectile.height,67,0f,0f,100);Main.dust[d].velocity*=0.2f;return true;}
		// Style 112: 602 644's light line to its 643, 603 590's light, 604 836's first-tick dust, 605 644's light and dusts.
		if(command.Kind==3&&command.Ints[0]==602){Color c=Main.hslToRgb(projectile.ai[0],1f,0.5f);if(((ProjectileKey)projectile.ai[1]).TryGetActive(643,out var parent)){DelegateMethods.v3_1=c.ToVector3()*0.5f;Utils.PlotTileLine(projectile.Center,parent.Center,8f,DelegateMethods.CastLight);}return true;}
		if(command.Kind==3&&command.Ints[0]==603)
		{
			float glow=(float)Main.rand.Next(28,42)*0.005f;glow+=(float)(270-Main.mouseTextColor)/500f;float r=0.1f,g=0.3f+glow/2f,b=0.6f+glow,k=0.35f;r*=k;g*=k;b*=k;Lighting.AddLight(projectile.Center,r,g,b);return true;
		}
		if(command.Kind==3&&command.Ints[0]==604){for(int i=0;i<3;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,50,Color.White,1.2f);Main.dust[d].velocity*=0.3f;Main.dust[d].noGravity=true;}return true;}
		if(command.Kind==3&&command.Ints[0]==605){ExecuteStyle112Crystal(projectile);return true;}
		// Style 9: 599 the Magic Missile sound, 600 its dusts, 601 the Flamelash dusts (Ints[1]: the sharp-turn flag).
		if(command.Kind==3&&command.Ints[0]==599){SoundEngine.PlaySound(SoundID.Item9,projectile.position);return true;}
		if(command.Kind==3&&command.Ints[0]==600)
		{
			Projectile p=projectile;
			if(Main.rand.Next(9)==0){int d=Dust.NewDust(p.position,p.width,p.height,15,0f,0f,100,default(Color),2f);Main.dust[d].velocity*=0.3f;Main.dust[d].position.X=p.position.X+(float)(p.width/2)+4f+(float)Main.rand.Next(-4,5);Main.dust[d].position.Y=p.position.Y+(float)(p.height/2)+(float)Main.rand.Next(-4,5);Main.dust[d].noGravity=true;Main.dust[d].velocity+=Main.rand.NextVector2Circular(2f,2f);}
			if(command.Ints[1]!=0){int n=Main.rand.Next(2,5);for(int i=0;i<n;i++){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,15,0f,0f,100,default(Color),1.5f);dust.velocity*=0.3f;dust.position=p.Center;dust.noGravity=true;dust.velocity+=Main.rand.NextVector2Circular(0.5f,0.5f);dust.fadeIn=2.2f;}}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==601)
		{
			Projectile p=projectile;float glow=Utils.GetLerpValue(0f,10f,p.localAI[0],clamped:true);Color color=Color.Lerp(Color.Transparent,Color.Crimson,glow);
			if(Main.rand.Next(6)==0){Dust dust=Dust.NewDustDirect(p.Center,0,0,6,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,color,3.5f);dust.noGravity=true;dust.velocity*=1.4f;dust.velocity+=Main.rand.NextVector2Circular(1f,1f);dust.velocity+=p.velocity*0.15f;}
			if(Main.rand.Next(12)==0){Dust dust=Dust.NewDustDirect(p.Center,0,0,6,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,color,1.5f);dust.velocity+=Main.rand.NextVector2Circular(1f,1f);dust.velocity+=p.velocity*0.15f;}
			if(command.Ints[1]!=0){int n=Main.rand.Next(2,5+(int)(glow*4f));for(int j=0;j<n;j++){Dust dust=Dust.NewDustDirect(p.position,p.width,p.height,6,0f,0f,100,color,1.5f);dust.velocity*=0.3f;dust.position=p.Center;dust.noGravity=true;dust.velocity+=Main.rand.NextVector2Circular(0.5f,0.5f);dust.fadeIn=2.2f;dust.position+=(dust.position-p.Center)*glow*10f;}}
			return true;
		}
		// Style 53: 598 the first-tick sound and dusts.
		if(command.Kind==3&&command.Ints[0]==598)
		{
			Projectile p=projectile;SoundEngine.PlaySound(SoundID.Item46,p.position);
			if(p.type==308)for(int i=0;i<80;i++){int d=Dust.NewDust(new Vector2(p.position.X,p.position.Y+16f),p.width,p.height-16,185);Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].scale*=1.15f;}
			if(p.type==377)for(int i=0;i<40;i++){int d=Dust.NewDust(p.position+Vector2.UnitY*16f,p.width,p.height-16,171,0f,0f,100);Main.dust[d].scale=(float)Main.rand.Next(1,10)*0.1f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=1.5f;Main.dust[d].velocity*=0.75f;}
			if(p.type==966)for(int i=0;i<30;i++){int d=Dust.NewDust(p.Center-new Vector2(25,30),50,60,219);Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].scale*=0.5f;}
			return true;
		}
		// Style 102: 596 the pre-launch dusts, 597 the flight dusts, by type.
		if(command.Kind==3&&command.Ints[0]==596)
		{
			Projectile p=projectile;
			if(p.type==539&&Main.rand.Next(12)==0){int d=Dust.NewDust(p.Center,8,8,180);Main.dust[d].position=p.Center;Main.dust[d].velocity*=0.2f;Main.dust[d].noGravity=true;}
			if(p.type==573&&Main.rand.Next(2)==0){int d=Dust.NewDust(p.Center,8,8,242);Main.dust[d].position=p.Center;Main.dust[d].velocity=p.velocity;Main.dust[d].noGravity=true;Main.dust[d].scale=1.5f;}
			if(p.type==574&&Main.rand.Next(10)==0){int d=Dust.NewDust(p.Center,8,8,242);Main.dust[d].position=p.Center;Main.dust[d].velocity=p.velocity;Main.dust[d].noGravity=true;Main.dust[d].scale=1.5f;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==597)
		{
			Projectile p=projectile;
			if(p.type==539)
			{
				if(Main.rand.Next(2)==0){int d=Dust.NewDust(p.position,p.width,p.height,180,0f,0f,100);Main.dust[d].scale+=(float)Main.rand.Next(50)*0.01f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.1f;Main.dust[d].fadeIn=Main.rand.NextFloat()*1.5f;}
				if(Main.rand.Next(3)==0){int d=Dust.NewDust(p.position,p.width,p.height,176,0f,0f,100);Main.dust[d].scale+=0.3f+(float)Main.rand.Next(50)*0.01f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.1f;Main.dust[d].fadeIn=Main.rand.NextFloat()*1.5f;}
			}
			if(p.type==573&&Main.rand.Next(4)==0){int d=Dust.NewDust(p.Center,8,8,242);Main.dust[d].position=p.Center;Main.dust[d].velocity*=0.2f;Main.dust[d].noGravity=true;Main.dust[d].scale=1.5f;}
			return true;
		}
		// Style 81: 592 the glide dust (Next(6) noGravity), 593 the fade-out dust (Next(3)), 594 the strike dust, 595 the light.
		if(command.Kind==3&&command.Ints[0]>=592&&command.Ints[0]<=594)
		{
			int id=command.Ints[0];if(id==593&&Main.rand.Next(3)!=0)return true;
			int kind=Utils.SelectRandom<int>(Main.rand,226,229);Vector2 spin=new Vector2(-16f,16f);spin+=new Vector2(-16f,16f);spin=spin.RotatedBy(projectile.rotation);
			int d=Dust.NewDust(projectile.Center+spin+Vector2.One*-4,8,8,kind,0f,0f,100,default(Color),id==592?1f:0.6f);Main.dust[d].velocity*=0.1f;
			if(id!=592||Main.rand.Next(6)!=0)Main.dust[d].noGravity=true;
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==595){float a=(float)projectile.alpha/255f;Lighting.AddLight((int)projectile.Center.X/16,(int)projectile.Center.Y/16,0.3f*a,0.4f*a,1f*a);return true;}
		// Style 19: 591 the spear dusts (and 342's light), by type.
		if(command.Kind==3&&command.Ints[0]==591){ExecuteStyle19Dust(projectile);return true;}
		// Style 147: 588 the rocket's light, 589 kind 1's ring dusts.
		if(command.Kind==3&&command.Ints[0]==588){Lighting.AddLight(projectile.Center,projectile.GetCeleb2Color().ToVector3()*0.5f);return true;}
		if(command.Kind==3&&command.Ints[0]==589)
		{
			float t=projectile.localAI[0];
			for(float k=0f;k<1f;k+=0.12f)
			{
				Vector2 spin=Vector2.UnitX*-8f;spin+=-Vector2.UnitY.RotatedBy(k*((float)Math.PI*2f))*new Vector2(2f,4f);spin=spin.RotatedBy(projectile.rotation-(float)Math.PI/2f);
				int d=Dust.NewDust(projectile.Center,0,0,267,0f,0f,0,Color.Lerp(projectile.GetCeleb2Color(),Color.White,Main.rand.NextFloat()*0.3f));
				Main.dust[d].scale=0.9f;Main.dust[d].fadeIn=1.1f;Main.dust[d].noGravity=true;Main.dust[d].position=projectile.Center+spin;Main.dust[d].velocity=-projectile.velocity*0.35f+spin*0.35f;Main.dust[d].velocity*=projectile.scale;
				if(t==10f)Main.dust[d].velocity=spin.RotatedBy(projectile.velocity.ToRotation())*0.3f;
			}
			return true;
		}
		// Style 61: 585 the splash, 586 the reel-in sound (and the splash when Ints[1]), 587 the shimmer sound.
		if(command.Kind==3&&command.Ints[0]==585){Ai61SplashMethod.Invoke(projectile,null);return true;}
		if(command.Kind==3&&command.Ints[0]==586){SoundEngine.PlaySound(SoundID.Item17,projectile.position);if(command.Ints[1]!=0)Ai61SplashMethod.Invoke(projectile,null);return true;}
		if(command.Kind==3&&command.Ints[0]==587){SoundEngine.PlaySound(19,(int)Main.player[projectile.owner].position.X,(int)Main.player[projectile.owner].position.Y,2);return true;}
		// Style 140: 582 the 697 dusts (Floats: tip, ai[0] / 50 before the step, ai[0]), 583 the 707 light, 584 the 707 dusts
		// (Floats: tip, the swing direction, its normal).
		if(command.Kind==3&&command.Ints[0]==582)
		{
			Player o=Main.player[projectile.owner];Vector2 tip=new Vector2(command.Floats[0],command.Floats[1]);float progress=command.Floats[2],ai0=command.Floats[3];
			if(Main.rand.Next(2)==0){Dust dust=Dust.NewDustDirect(tip-new Vector2(5f),10,10,31,o.velocity.X,o.velocity.Y,150);dust.velocity=projectile.DirectionTo(dust.position)*0.1f+dust.velocity*0.1f;}
			if(progress>=0.85f){Dust dust=Dust.NewDustDirect(tip-new Vector2(5f),10,10,55,o.velocity.X,o.velocity.Y,50);dust.velocity=projectile.DirectionTo(dust.position)*0.1f+dust.velocity*0.1f;dust.noGravity=true;dust.color=new Color(20,255,100,160);}
			if(ai0>=50f-8f&&ai0<50f-2f)for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(tip-new Vector2(5f),10,10,55,o.velocity.X,o.velocity.Y,50);dust.velocity*=1.2f;dust.noGravity=true;dust.scale+=0.1f;dust.color=new Color(20,255,100,160);}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==583){Lighting.AddLight(Main.player[projectile.owner].Center,0.75f,0.9f,1.15f);return true;}
		if(command.Kind==3&&command.Ints[0]==584)
		{
			Player o=Main.player[projectile.owner];Vector2 tip=new Vector2(command.Floats[0],command.Floats[1]),along=new Vector2(command.Floats[2],command.Floats[3]),normal=new Vector2(command.Floats[4],command.Floats[5]);
			if(Main.rand.Next(2)==0){Dust dust=Dust.NewDustDirect(tip-new Vector2(5f),10,10,31,o.velocity.X,o.velocity.Y,150);dust.velocity=projectile.DirectionTo(dust.position)*0.1f+dust.velocity*0.1f;}
			for(int j=0;j<4;j++){float scale=1f,side=1f;switch(j){case 1:side=-1f;break;case 2:side=1.25f;scale=0.5f;break;case 3:side=-1.25f;scale=0.5f;break;}
				if(Main.rand.Next(6)!=0){Dust dust=Dust.NewDustDirect(projectile.position,0,0,226,0f,0f,100);dust.position=projectile.Center+along*(60f+Main.rand.NextFloat()*20f)*side;dust.velocity=normal*(4f+4f*Main.rand.NextFloat())*side*scale;dust.noGravity=true;dust.noLight=true;dust.scale=0.5f;dust.customData=projectile;if(Main.rand.Next(4)==0)dust.noGravity=false;}}
			return true;
		}
		// Style 117: 580 the fiery burst's light, 581 the burst (Ints[1]: 58 fiery, 59 type 624, 60 type 1044).
		if(command.Kind==3&&command.Ints[0]==580){Lighting.AddLight(projectile.Center,0.9f,0.8f,0.6f);return true;}
		if(command.Kind==3&&command.Ints[0]==581){ExecuteStyle117Burst(projectile,command.Ints[1]);return true;}
		// Style 29 (pristine AI_029_GemStaffs): 574 the 619/521 trail, 575 the 620/522 sparks (Floats[0] the fade), 576 731's
		// dust and light, 577 the gem staff dust loop, 578 the first-tick sound (and 1120's ring), 579 the gem light.
		if(command.Kind==3&&command.Ints[0]>=574&&command.Ints[0]<=579){ExecuteStyle29Presentation(projectile,command.Ints[0],command.Floats[0]);return true;}
		// Style 155: 571 the burst at localAI[1] == 60, 572 the trail dust, 573 the rope dusts (Ints[4] the column).
		if(command.Kind==3&&command.Ints[0]==571)
		{
			for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.TopLeft+new Vector2(-6f,0f),24,16,27,0f,0f,150,Color.Transparent,0.6f);dust.velocity*=1f;dust.velocity.X*=0.5f;dust.velocity.Y=-3f;dust.fadeIn=1.2f;dust.noGravity=true;dust.position.X+=Main.rand.NextFloatDirection()*8f;
				dust.velocity=new Vector2(0f,-1f).RotatedBy((float)Math.PI/4f*Main.rand.NextFloatDirection()*0f)*(Main.rand.NextFloatDirection()*9f);if(dust.velocity.Y<0f)dust.velocity.Y*=1f+Main.rand.NextFloat()*3f;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==572){Dust dust=Dust.NewDustDirect(projectile.TopLeft+new Vector2(-6f,0f),24,16,27,0f,0f,150,Color.Transparent,0.6f);dust.velocity*=1f;dust.velocity.X*=0.5f;dust.velocity.Y=-3f;dust.fadeIn=1.2f;dust.noGravity=true;return true;}
		if(command.Kind==3&&command.Ints[0]==573)
		{
			int column=command.Ints[4];
			for(int row=command.Ints[1];row>=command.Ints[2];row--){Tile tile=Main.tile[column,row];if(tile.active()&&tile.type==504&&Main.rand.Next(80)==0){Dust dust=Dust.NewDustDirect(new Vector2(column*16-6,row*16),28,16,27,0f,0f,150,Color.Transparent,0.6f);dust.velocity*=1f;dust.velocity.X=0f;dust.fadeIn=1.2f;dust.noGravity=true;}}
			return true;
		}
		// Style 118: 569 the orb's dusts (Ints[1]: the slow mode), 570 its light.
		if(command.Kind==3&&command.Ints[0]==569)
		{
			Vector2 c=projectile.Center;
			if(command.Ints[1]==0)
			{
				if(Main.rand.Next(3)==0)
				{
					if(Main.rand.Next(2)==0){Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(c-v*30f,0,0,Utils.SelectRandom<int>(Main.rand,86,90))];d.noGravity=true;d.position=c-v*Main.rand.Next(10,21);d.velocity=v.RotatedBy(1.5707963705062866)*6f;d.scale=0.5f+Main.rand.NextFloat();d.fadeIn=0.5f;d.customData=projectile;}
					else{Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(c-v*30f,0,0,240)];d.noGravity=true;d.position=c-v*30f;d.velocity=v.RotatedBy(-1.5707963705062866)*3f;d.scale=0.5f+Main.rand.NextFloat();d.fadeIn=0.5f;d.customData=projectile;}
				}
			}
			else if(Main.rand.Next(2)==0)
			{
				Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(c-v*30f,0,0,86)];d.noGravity=true;d.position=c-v*Main.rand.Next(10,21);d.velocity=v.RotatedBy(1.5707963705062866)*6f;d.scale=0.9f+Main.rand.NextFloat();d.fadeIn=0.5f;d.customData=projectile;
				v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);d=Main.dust[Dust.NewDust(c-v*30f,0,0,90)];d.noGravity=true;d.position=c-v*Main.rand.Next(10,21);d.velocity=v.RotatedBy(1.5707963705062866)*6f;d.scale=0.9f+Main.rand.NextFloat();d.fadeIn=0.5f;d.customData=projectile;d.color=Color.Crimson;
			}
			else{Vector2 v=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust d=Main.dust[Dust.NewDust(c-v*30f,0,0,240)];d.noGravity=true;d.position=c-v*Main.rand.Next(20,31);d.velocity=v.RotatedBy(-1.5707963705062866)*5f;d.scale=0.9f+Main.rand.NextFloat();d.fadeIn=0.5f;d.customData=projectile;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==570){Lighting.AddLight(projectile.Center,0.7f,0.2f,0.6f);return true;}
		// Style 100: 567 the Medusa light, 568 the gaze sound.
		if(command.Kind==3&&command.Ints[0]==567){Lighting.AddLight(projectile.Center,0.9f,0.75f,0.1f);return true;}
		if(command.Kind==3&&command.Ints[0]==568){SoundEngine.PlaySound(4,(int)projectile.position.X,(int)projectile.position.Y,17);return true;}
		// Style 177: 565 the twister's dusts, 566 the slicer's dust roll.
		if(command.Kind==3&&command.Ints[0]==565)
		{
			int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,16,projectile.velocity.X,projectile.velocity.Y,120,default(Color),0.5f);Main.dust[d].noGravity=true;Main.dust[d].fadeIn=0.9f;Main.dust[d].velocity=Main.rand.NextVector2Circular(2f,2f)+new Vector2(0f,-2f)+projectile.velocity*0.75f;
			for(int j=0;j<2;j++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,16,projectile.velocity.X,projectile.velocity.Y,60,default(Color),0.5f);dust.noGravity=true;dust.fadeIn=0.7f;dust.velocity=Main.rand.NextVector2Circular(2f,2f)*0.2f+new Vector2(0f,-0.4f)+projectile.velocity*1.5f;dust.position-=projectile.velocity*3f;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==566)
		{
			if(Main.rand.Next(3)==0){Dust dust=Dust.NewDustDirect(projectile.Center,0,0,43,projectile.velocity.X,projectile.velocity.Y,254,Color.White,0.5f);Vector2 v=Main.rand.NextVector2Circular(1f,1f);dust.position=projectile.Center+v*10f;dust.velocity=v;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==563){int r=10;for(int i=0;i<40;i++){int d=Dust.NewDust(projectile.Center-new Vector2(r,r),r*2,r*2,2);Main.dust[d].alpha=100;Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;}return true;}
		if(command.Kind==3&&command.Ints[0]==561){Lighting.AddLight(owner.Center,0.75f,0.9f,1.15f);return true;}
		if(command.Kind==3&&command.Ints[0]==562)
		{
			Vector2 dir=projectile.velocity.SafeNormalize(Vector2.UnitY);
			for(int k=0;k<3;k+=2){float scale=1f,sign=1f;if(k==1)sign=-1f;else if(k==2){sign=1.25f;scale=0.5f;}
				if(Main.rand.Next(6)!=0){sign*=1.2f;Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226,0f,0f,100);dust.velocity=dir*(4f+4f*Main.rand.NextFloat())*sign*scale;dust.noGravity=true;dust.noLight=true;dust.scale=0.75f;dust.fadeIn=0.8f;dust.customData=projectile;if(Main.rand.Next(3)==0){dust.noGravity=false;dust.fadeIn=0f;}}}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==557)
		{
			for(float k=0f;k<1f;k+=0.5f){Gore gore=Gore.NewGoreDirect(projectile.position+Vector2.UnitY*6f,Vector2.Zero,1201,projectile.scale*0.7f);gore.velocity=Main.rand.NextVector2CircularEdge(10f,10f);if(gore.velocity.Y>0f)gore.velocity.Y*=-1f;}
			for(float k=0f;k<2f;k++){Gore gore=Gore.NewGoreDirect(projectile.position+Vector2.UnitY*6f,Vector2.Zero,1208,projectile.scale*0.7f+Main.rand.NextFloat()*0.15f);gore.velocity=Main.rand.NextVector2CircularEdge(4f,4f);if(gore.velocity.Y>0f)gore.velocity.Y*=-1f;}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==558)
		{
			Gore gore=Gore.NewGoreDirect(projectile.position+Vector2.UnitY*6f,Vector2.Zero,1201,projectile.scale*0.7f);
			if(projectile.wet)gore.velocity=Vector2.UnitX*Main.rand.NextFloatDirection()*0.75f+Vector2.UnitY*Main.rand.NextFloat();else if(gore.velocity.Y<0f)gore.velocity.Y=0f-gore.velocity.Y;
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==559){Main.instance.ChumBucketProjectileHelper.AddChumLocation(projectile.Center+Vector2.UnitY*16f);return true;}
		if(command.Kind==3&&command.Ints[0]==556)
		{
			float npcVelocityX=command.Floats[0];
			if(command.Ints[1]==0)for(int i=0;i<2;i++){int d=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y+(float)projectile.height-16f),projectile.width,16,228);Main.dust[d].noGravity=true;Main.dust[d].velocity*=0.5f;Main.dust[d].velocity.X-=(float)i-npcVelocityX*2f/3f;Main.dust[d].scale=2.8f;}
			else{int d=Dust.NewDust(new Vector2(projectile.position.X+(float)(projectile.width/2)-(float)(projectile.width/2*Math.Sign(npcVelocityX))-4f,projectile.position.Y+(float)projectile.height-16f),4,16,31,0f,0f,100,default(Color),1.5f);Main.dust[d].velocity*=0.5f;Main.dust[d].velocity.X-=npcVelocityX/2f;Main.dust[d].velocity.Y=0f-Math.Abs(Main.dust[d].velocity.Y);}
			return true;
		}
		if(command.Kind==3&&command.Ints[0]==555){DelegateMethods.v3_1=projectile.AI_156_GetColor().ToVector3();Point point=projectile.Center.ToTileCoordinates();DelegateMethods.CastLightOpen(point.X,point.Y);return true;}
		if(command.Kind==3&&command.Ints[0]==554){Projectile.kiteSoundPitch=command.Floats[0];if(command.Ints[1]!=0)SoundEngine.PlaySound(SoundID.Item192,owner.position);return true;}
		if(command.Kind==3&&command.Ints[0]==553)
		{
			Vector2 mounted=owner.MountedCenter;Vector3 light;
			if(command.Ints[1]==446){Lighting.AddLight(mounted,0f,0.4f,0.3f);light=new Vector3(0f,0.4f,0.3f);}
			else{switch(command.Ints[1]){case 646:light=new Vector3(0.7f,0.5f,0.1f);break;case 647:light=new Vector3(0f,0.6f,0.7f);break;case 648:light=new Vector3(0.6f,0.2f,0.6f);break;default:light=new Vector3(0.6f,0.6f,0.9f);break;}Lighting.AddLight(mounted,light);Lighting.AddLight(projectile.Center,light);}
			DelegateMethods.v3_1=light;Utils.PlotTileLine(projectile.Center,mounted,8f,DelegateMethods.CastLightOpen);return true;
		}
		return false;
	}

	// Style 6 dust burst (presentation 552): one dust of the burst; the sparkle variant (1019, 1051) shapes it by its index.
	private static void ExecuteStyle6Presentation(Projectile projectile,int dustType,int index,bool sparkle)
	{
		Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,projectile.velocity.X,projectile.velocity.Y,50)];
		if(!sparkle)return;
		dust.noGravity=index%3!=0;
		if(!dust.noGravity){dust.scale*=1.25f;dust.velocity/=2f;dust.velocity.Y-=2.2f;}
		else{dust.scale*=1.75f;dust.velocity+=projectile.velocity*0.65f;}
	}

	private static void ExecuteStyle162Presentation(Projectile projectile,Vector2 target)
	{
		for(int i=0;i<2;i++)if(Main.rand.Next(19)==0){Vector2 point=projectile.Center+projectile.DirectionTo(target).SafeNormalize(Vector2.UnitY)*100f;Dust dust=Dust.NewDustPerfect(projectile.Center+projectile.Size*Main.rand.NextVector2Square(0f,1f),278,Main.rand.NextVector2Circular(3f,3f),100,Color.White*.4f);dust.velocity.Y-=.6f;dust.velocity+=projectile.velocity*.1f;Main.rand.Next(5);dust.velocity=(point-projectile.Center)*.05f;dust.fadeIn=0f;dust.scale=.7f;dust.noGravity=true;}if(Main.rand.Next(2)==0){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,269)];dust.fadeIn=.7f;dust.scale=.4f;dust.velocity+=projectile.velocity*.001f;dust.noLight=true;}
	}

	private static void ExecuteStyle77Sound(Projectile projectile)
	{
		ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[0]));if(sound!=null){if(sound.Volume==0f){sound.Stop();projectile.localAI[0]=SlotId.Invalid.ToFloat();}sound.Volume=Math.Max(0f,sound.Volume-.05f);}else projectile.localAI[0]=SlotId.Invalid.ToFloat();
	}

	private static void ExecuteStyle77Dust(Projectile projectile,float extent)
	{
		float outer=55f*extent,inner=11f*extent;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,226,0f,0f,100,default(Color),.5f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=2f;Main.dust[index].position=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2()*(inner+.5f*(float)Main.rand.NextDouble()*outer)+projectile.Center;Main.dust[index].velocity=Main.dust[index].velocity/2f+Vector2.Normalize(Main.dust[index].position-projectile.Center);if(Main.rand.Next(2)==0){index=Dust.NewDust(projectile.position,projectile.width,projectile.height,226,0f,0f,100,default(Color),.9f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=1.2f;Main.dust[index].position=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2()*(inner+.5f*(float)Main.rand.NextDouble()*outer)+projectile.Center;Main.dust[index].velocity=Main.dust[index].velocity/2f+Vector2.Normalize(Main.dust[index].position-projectile.Center);}if(Main.rand.Next(4)==0){index=Dust.NewDust(projectile.position,projectile.width,projectile.height,226,0f,0f,100,default(Color),.7f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=1.2f;Main.dust[index].position=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2()*(inner+.5f*(float)Main.rand.NextDouble()*outer)+projectile.Center;Main.dust[index].velocity=Main.dust[index].velocity/2f+Vector2.Normalize(Main.dust[index].position-projectile.Center);}
	}

	private static void ExecuteStyle34Presentation(Projectile projectile,int variant)
	{
		if(variant==1){for(int i=0;i<8;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.8f);Dust dust=Main.dust[index];dust.noGravity=true;dust.velocity*=3f;dust.fadeIn=.5f;dust.position+=projectile.velocity/2f;dust.velocity+=projectile.velocity/4f+Main.player[projectile.owner].velocity*.1f;}return;}int count=variant==2?3:1;for(int i=0;i<count;i++){float offset=20f-i*5f;int index=Dust.NewDust(new Vector2(projectile.position.X+2f,projectile.position.Y+offset),8,8,6,projectile.velocity.X,projectile.velocity.Y,100,default(Color),1.2f);Dust dust=Main.dust[index];dust.noGravity=true;dust.velocity*=.2f;dust.position=dust.position.RotatedBy(projectile.rotation,projectile.Center);}
	}

	private static void ExecuteStyle31Presentation(Projectile projectile,int dustType,int offset,float scale)
	{
		int index=Dust.NewDust(new Vector2(projectile.position.X-offset,projectile.position.Y-offset),projectile.width+offset*2,projectile.height+offset*2,dustType,projectile.velocity.X*.2f,projectile.velocity.Y*.2f,100);Dust dust=Main.dust[index];dust.noGravity=true;dust.scale*=1.75f;dust.velocity.X*=2f;dust.velocity.Y*=2f;dust.scale*=scale;
	}

	private static void ExecuteStyle40Presentation(Projectile projectile,bool initial)
	{
		Dust dust=Dust.NewDustPerfect(initial?projectile.Center+projectile.velocity*3f:projectile.Center,31,projectile.velocity*.35f,100,default(Color),1.2f);dust.velocity=dust.velocity.RotatedByRandom(.15000000596046448);dust.fadeIn=0f;if(initial)dust.velocity+=Main.player[projectile.owner].velocity;
	}

	private static void ExecuteStyle187Sound(Projectile projectile,bool play)
	{
		if(play)projectile.localAI[1]=SoundEngine.PlayTrackedSound(SoundID.DD2_GhastlyGlaiveImpactGhost,projectile.Center).ToFloat();ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[1]));if(sound==null)projectile.localAI[1]=SlotId.Invalid.ToFloat();else sound.Position=projectile.Center;
	}

	private static void ExecuteStyle189Presentation(Projectile projectile,bool playSound)
	{
		if(playSound)SoundEngine.PlaySound(SoundID.DD2_ExplosiveTrapExplode,projectile.Center);float radius=8f;bool small=projectile.type==1125;float spread=small?.3f:.6f;if(projectile.ai[0]==1f){for(int i=0;i<20;i++){int type=small?6:Utils.SelectRandom<int>(Main.rand,6,259,158);Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(radius,radius),type,projectile.velocity.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/4f)*spread)*(2f+5f*Main.rand.NextFloat()),200,default(Color),1f+Main.rand.NextFloat());dust.customData=0;}int count=Main.rand.Next(3,7);if(small)count/=3;for(int i=0;i<count*5;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(radius,radius),31,projectile.velocity.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/4f)*spread)*(2f+5f*Main.rand.NextFloat()),50,default(Color),1f+Main.rand.NextFloat());dust.noGravity=true;dust.velocity*=3f;}for(int i=0;i<count;i++){Gore gore=Gore.NewGorePerfect(projectile.Center+Main.rand.NextVector2Circular(radius,radius)-new Vector2(16f),projectile.velocity.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/4f)*spread)*(4f*Main.rand.NextFloat()),61+Main.rand.Next(3));if(small)gore.velocity*=1.7f;}}
		for(int i=0;i<(small?1:2);i++)if(Main.rand.Next(3)<2){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(radius,radius),6,projectile.velocity.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/4f))*(1.5f+2f*Main.rand.NextFloat()),90,default(Color),2.5f);dust.noGravity=true;dust.fadeIn=1f;if(Main.rand.Next(6)<3){dust.noGravity=false;dust.noLight=true;dust.fadeIn=.4f;dust.scale*=.3f;}else dust.velocity=projectile.DirectionFrom(dust.position)*dust.velocity.Length()*.25f;dust.customData=0;}
		for(int i=0;i<2;i++)if(!(Main.rand.NextFloat()<.5f)){int type=small?6:Utils.SelectRandom<int>(Main.rand,6,259,158);Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(radius,radius),type,projectile.velocity.RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI/4f)*.5f)*(1f+2f*Main.rand.NextFloat()),200,default(Color),1f+Main.rand.NextFloat());dust.velocity*=new Vector2(.6f,1.5f);dust.customData=0;}
	}

	private static void ExecuteStyle33Presentation(Projectile projectile,int variant,float nx,float ny)
	{
		if(variant==2){if((projectile.Center-Main.player[Main.myPlayer].Center).Length()<Main.screenWidth+480)Main.instance.SpelunkerProjectileHelper.AddSpotToCheck(projectile.Center);return;}short type=127;switch(projectile.type){case 310:type=187;break;case 1008:type=169;break;case 1009:type=75;break;case 1010:type=66;break;case 1011:type=310;break;}int index=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y-2f),6,6,type,projectile.velocity.X,projectile.velocity.Y,100,default(Color),1.6f);Dust dust=Main.dust[index];dust.noGravity=true;dust.position.X-=nx;dust.position.Y-=ny;dust.velocity.X-=nx;dust.velocity.Y-=ny;if(projectile.type==1010){dust.color=Main.hslToRgb(Main.GlobalTimeWrappedHourly*.6f%1f,1f,.5f);dust.scale*=.5f;dust.velocity*=.75f;}
	}

	private static void ExecuteStyle44Flame(Projectile projectile,bool playSound)
	{
		if(playSound)SoundEngine.PlaySound(SoundID.Item8,projectile.position);for(int i=0;i<4;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Square(-4f,4f),157,projectile.velocity*.25f,0,default(Color),.4f);dust.noGravity=true;dust.scale=1.4f;}
	}

	private static void ExecuteStyle50Presentation(Projectile projectile,int variant,bool playSound,float count)
	{
		if(playSound)SoundEngine.PlaySound(variant==1?SoundID.Item20:SoundID.Item74,projectile.position);if(variant==1||variant==2){int amount=variant==1?10:8;for(int i=0;i<amount;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,174,0f,0f,100,default(Color),1.2f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=.5f;Main.dust[index].velocity+=projectile.velocity*.1f;}return;}for(int i=0;i<count;i++){float x=Main.rand.Next(-10,11),y=Main.rand.Next(-10,11),speed=Main.rand.Next(3,9),length=(float)Math.Sqrt(x*x+y*y);x*=speed/length;y*=speed/length;int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,174,0f,0f,100,default(Color),1.5f);Main.dust[index].noGravity=true;Main.dust[index].position=projectile.Center+new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));Main.dust[index].velocity=new Vector2(x,y);}
	}

	private static void ExecuteStyle86Beam(Projectile projectile)
	{
		Vector2 ray=new Vector2(0f,-720f).RotatedBy(projectile.velocity.ToRotation());float progress=projectile.ai[0]%45f/45f;Vector2 arm=ray*progress;for(int i=0;i<6;i++){Vector2 point=projectile.Center+arm.RotatedBy(i*(MathF.PI*2f)/6f);Lighting.AddLight(point,.3f,.75f,.9f);for(int j=0;j<2;j++){int index=Dust.NewDust(point+Utils.RandomVector2(Main.rand,-8f,8f)/2f,8,8,197,0f,0f,100,Color.Transparent);Main.dust[index].noGravity=true;}}
	}

	private static void ExecuteStyle94Presentation(Projectile projectile)
	{
		if(projectile.alpha<90&&Main.rand.Next(3)==0){Vector2 radius=new Vector2(projectile.width,projectile.height)*projectile.scale*.85f/2f;Vector2 offset=Vector2.UnitY.RotatedByRandom(MathF.PI*2f)*radius;int index=Dust.NewDust(projectile.Center+offset,0,0,246);Main.dust[index].position=projectile.Center+offset;Main.dust[index].velocity=Vector2.Zero;}Lighting.AddLight(projectile.Center,.8f*.3f,181f/255f*.3f,72f/255f*.3f);
	}

	private static void ExecutePrincessWeaponPresentation(Projectile projectile)
	{
		float progress=projectile.ai[0]/60f;int radius=projectile.width/2;Color color=Main.hslToRgb(.92f,1f,.5f)*projectile.Opacity;float offset=6f,speed=2f;
		if(progress<.9f)for(int pass=0;pass<2;pass++)for(int i=0;i<3;i++)if(Main.rand.Next(2)==0){Vector2 radial=Vector2.UnitX.RotatedBy(Main.rand.NextFloat()*(MathF.PI*2f));Vector2 tangent=radial.RotatedBy(.7853981852531433);Vector2 position=projectile.Center+radial*(radius*projectile.scale)+tangent*(pass==0?offset:-offset);int index=Dust.NewDust(position,0,0,267,0f,0f,0,color);Dust dust=Main.dust[index];dust.position=position;dust.noGravity=true;dust.scale=.3f;dust.fadeIn=Main.rand.NextFloat()*1.2f*projectile.scale;dust.velocity=tangent*projectile.scale*(pass==0?-speed:speed);dust.scale*=projectile.scale;if(pass==0)dust.velocity+=projectile.velocity*.5f;else dust.velocity=projectile.velocity*.5f;if(pass==0)dust.position+=dust.velocity*-5f;if(index!=6000){Dust clone=Dust.CloneDust(index);clone.scale/=2f;clone.fadeIn*=.85f;clone.color=Color.White;}}
		if(progress<.95f&&Main.rand.Next(4)==0){Vector2 radial=Vector2.UnitX.RotatedBy(Main.rand.NextFloat()*(MathF.PI*2f)+MathF.PI/2f)*(radius*projectile.scale);ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.PrincessWeapon,new ParticleOrchestraSettings{PositionInWorld=projectile.Center+radial,MovementVector=projectile.velocity},projectile.owner);}
		if(projectile.ai[0]==50f)for(float step=0f;step<1f;step+=.25f){Vector2 radial=Vector2.UnitX.RotatedBy(MathF.PI*2f*step);ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.PrincessWeapon,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=radial},projectile.owner);ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.PrincessWeapon,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=radial*2f},projectile.owner);}
	}

	private static void ExecuteFireExplosionPresentation(Projectile projectile)
	{
		SoundEngine.PlaySound(SoundID.Item14,projectile.position);
		for(int i=0;i<4;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[d].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;}
		for(int i=0;i<30;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,200,default(Color),3.7f);Main.dust[d].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[d].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[d].velocity*=2f;Main.dust[d].noGravity=true;Main.dust[d].fadeIn=2.5f;}
		for(int i=0;i<10;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,0,default(Color),2.7f);Main.dust[d].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;}
		for(int i=0;i<10;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[d].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;}
		for(int i=0;i<2;i++){int g=Gore.NewGore(projectile.position+new Vector2(projectile.width*Main.rand.Next(100)/100f,projectile.height*Main.rand.Next(100)/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[g].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.gore[g].velocity*=.3f;Main.gore[g].velocity.X+=Main.rand.Next(-10,11)*.05f;Main.gore[g].velocity.Y+=Main.rand.Next(-10,11)*.05f;}
	}

	private static void ExecuteYoyoShotSound(Projectile projectile)
	{
		const float volume=.3f;if(Main.rand.Next(100)==0){if(Main.rand.Next(6)==0)SoundEngine.PlaySound(15,(int)projectile.position.X,(int)projectile.position.Y,0,volume,.1f-Main.rand.NextFloat()*.2f);else SoundEngine.PlaySound(36,(int)projectile.position.X,(int)projectile.position.Y,-1,volume,.1f-Main.rand.NextFloat()*.2f);}else SoundEngine.PlaySound(SoundID.Item20,projectile.Center,.08f);
	}

	private static void ExecuteYoyoShotDust(Projectile projectile)
	{
		for(int i=0;i<8;i++){int type=33;bool alternate=Main.rand.Next(3)==0;if(alternate)type=302;Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(8f,8f),type,projectile.velocity);dust.scale=1f+1.5f*Main.rand.NextFloat();dust.velocity=dust.velocity.RotatedBy(Main.rand.NextFloatDirection()*MathF.PI*2f*.15f);dust.velocity*=.7f;if(alternate){dust.scale=1.2f;dust.fadeIn=0f;dust.velocity*=.63f;dust.noGravity=true;dust.noLight=true;dust.noLightEmittance=true;}else{dust.velocity*=.5f+.5f*Main.rand.NextFloat();dust.velocity*=.65f;dust.noGravity=Main.rand.Next(4)!=0;if(dust.noGravity)dust.velocity*=2f;}}
	}

	private static void ExecuteStyle23Dust(Projectile projectile,float amount)
	{
		int type=projectile.type==101?75:6;if(type==6||Main.rand.Next(2)==0){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,type,projectile.velocity.X*.2f,projectile.velocity.Y*.2f,100);Dust dust=Main.dust[d];if(Main.rand.Next(3)!=0||(type==75&&Main.rand.Next(3)==0)){dust.noGravity=true;dust.scale*=3f;dust.velocity.X*=2f;dust.velocity.Y*=2f;}dust.scale*=projectile.type==188?1.25f:1.5f;dust.velocity.X*=1.2f;dust.velocity.Y*=1.2f;dust.scale*=amount;if(type==75){dust.velocity+=projectile.velocity;if(!dust.noGravity)dust.velocity*=.5f;}}
	}

	private static void ExecuteStyle24Initial(Projectile projectile,bool sound)
	{
		if(sound)SoundEngine.PlaySound(13,(int)projectile.position.X,(int)projectile.position.Y,0,.35f);for(int i=0;i<6;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,70);Main.dust[d].noGravity=true;Main.dust[d].velocity*=2.5f;Main.dust[d].scale*=.9f;}
	}

	private static void ExecuteStyle24Dust(Projectile projectile,int type)
	{
		if(Main.rand.Next(4)!=0)return;int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,type);Main.dust[d].noGravity=true;Main.dust[d].velocity*=.5f;Main.dust[d].scale*=.9f;if(type==57){Main.dust[d].noLight=true;Main.dust[d].noLightEmittance=true;}
	}

	private static void ExecuteStyle49Explosion(Projectile projectile)
	{
		for(int i=0;i<10;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[d].velocity*=.5f;Main.dust[d].velocity+=projectile.velocity*.1f;}for(int i=0;i<5;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=3f;Main.dust[d].velocity+=projectile.velocity*.2f;d=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100);Main.dust[d].velocity*=2f;Main.dust[d].velocity+=projectile.velocity*.3f;}int gore=Gore.NewGore(projectile.position-new Vector2(10f),default(Vector2),Main.rand.Next(61,64));Main.gore[gore].position+=projectile.velocity*1.25f;Main.gore[gore].scale=1.5f;Main.gore[gore].velocity+=projectile.velocity*.5f;Main.gore[gore].velocity*=.02f;
	}

	private static void ExecuteStyle68Dust(Projectile projectile)
	{
		if(projectile.type==399){Vector2 point=new Vector2(projectile.direction==-1?-4f:4f,-8f).RotatedBy(projectile.rotation);int d=Dust.NewDust(projectile.Center+point-Vector2.One*5f,4,4,6);Main.dust[d].scale=1.5f;Main.dust[d].noGravity=true;Main.dust[d].velocity=Main.dust[d].velocity*.25f+Vector2.Normalize(point);Main.dust[d].velocity=Main.dust[d].velocity.RotatedBy(-MathF.PI/2f*projectile.direction);}if(projectile.type==669)for(int i=0;i<2;i++){Vector2 point=new Vector2(MathHelper.Lerp(-8f,8f,Main.rand.NextFloat()),-4f).RotatedBy(projectile.rotation);int d=Dust.NewDust(projectile.Center+point-Vector2.One*5f,4,4,4);Main.dust[d].scale=.8f-Main.rand.NextFloat()*.2f;Main.dust[d].velocity=Main.dust[d].velocity*.25f+Vector2.Normalize(point);Main.dust[d].velocity=Main.dust[d].velocity.RotatedBy(-MathF.PI/2f*projectile.direction);Main.dust[d].color=Utils.SelectRandom<Color>(Main.rand,new Color(255,255,255,110),new Color(245,200,30,110));}
	}

	private static void ExecuteStyle193Presentation(Projectile projectile,bool playSound)
	{
		if(playSound)SoundEngine.PlaySound(SoundID.FoxparksFlame,projectile.Center);bool alternate=projectile.ai[0]==1f;int firstLimit=alternate?60:50;int radius=projectile.type==1106?15:60;float chance=(projectile.type==1106?.125f:.25f);
		if(projectile.localAI[0]<firstLimit&&Main.rand.NextFloat()<chance){short type=(short)(alternate?135:6);Dust dust=Dust.NewDustDirect(projectile.Center+Main.rand.NextVector2Circular(radius,radius)*Utils.Remap(projectile.localAI[0],0f,72f,.5f,1f),4,4,type,projectile.velocity.X*.2f,projectile.velocity.Y*.2f,100);if(Main.rand.Next(4)==0){dust.noGravity=true;dust.scale*=3f;dust.velocity.X*=2f;dust.velocity.Y*=2f;}else dust.scale*=1.5f;dust.scale*=1.5f;dust.velocity*=1.2f;dust.velocity+=projectile.velocity*Utils.Remap(projectile.localAI[0],0f,45f,1f,.1f)*Utils.Remap(projectile.localAI[0],0f,6f,.1f,1f);dust.customData=1;}
		if(!alternate&&projectile.localAI[0]>=50f&&Main.rand.NextFloat()<.5f){Vector2 ownerCenter=Main.player[projectile.owner].Center;Vector2 vector=(projectile.Center-ownerCenter).SafeNormalize(Vector2.Zero).RotatedByRandom(.19634954631328583)*7f;Dust dust=Dust.NewDustDirect(projectile.Center+Main.rand.NextVector2Circular(50f,50f)-vector*2f,4,4,31,0f,0f,150,new Color(80,80,80));dust.noGravity=true;dust.velocity=vector;dust.scale*=1.1f+Main.rand.NextFloat()*.2f;dust.customData=-.3f-.15f*Main.rand.NextFloat();}
	}

	private static void ExecuteStyle200Presentation(Projectile projectile)
	{
		for(int i=0;i<2;i++){Dust dust=Dust.NewDustDirect(projectile.Center,1,1,329);dust.velocity*=.1f;if(Main.rand.Next(2)==0){dust.scale=Main.rand.NextFloat()*.5f+.5f;dust.velocity+=projectile.velocity;dust.noGravity=true;}else{dust.scale=Main.rand.NextFloat()*.4f+.4f;dust.velocity*=.5f;dust.velocity+=projectile.velocity/2f;}}
	}

	private static void ExecuteSchedulerComponent(Projectile projectile,NativeProjectileSchedulerState* state,int domain,int kind)
	{
		if(domain==1)
		{
			if(kind==1){NetMessage.TrySendData(29,-1,projectile.whoAmI,null,projectile.key,float.NaN,float.NaN);return;}
			if(kind==2||kind==3){projectile.Kill();return;}
			if(kind==4){projectile.__PortDiagMinionDragonRepair();return;}
			if(kind==5){int owner=projectile.owner;if(owner>=0&&owner<Main.player.Length&&Main.player[owner]!=null){Main.player[owner].numMinions=state->Input.Common.OwnerNumMinions;Main.player[owner].slotsMinions=state->Input.Common.OwnerSlotsMinions;}return;}
		}
		else if(domain==2)
		{
			if(kind==1||kind==3){projectile.Kill();return;}
			if(kind==2){projectile.__PortDiagTransformType(1);projectile.light=0f;return;}
			if(kind==12){projectile.__PortDiagShimmer();return;}
			if(kind>=4&&kind<=10){ExecuteLiquidPresentation(projectile,kind);return;}
		}
		else if(domain==3&&kind==1){ExecuteTrailPresentation(projectile);return;}
		else if(domain==4)
		{
			if(kind==1){projectile.Kill();return;}
			if(kind==7){projectile.__PortDiagDamage();return;}
		}
		throw new NotSupportedException("ABI-24 component domain="+domain+" kind="+kind+" is not implemented");
	}

	private static void ExecuteLiquidPresentation(Projectile projectile,int kind)
	{
		bool entering=kind>=4&&kind<=7;bool shimmer=kind==4||kind==8,honey=kind==5||kind==9,lava=kind==7;int dustType=shimmer?308:honey?152:lava?35:Dust.dustWater();float y=projectile.position.Y+projectile.height/2f-(entering||shimmer||honey||lava?8f:0f);
		for(int i=0;i<10;i++)
		{
			int d=Dust.NewDust(new Vector2(projectile.position.X-6f,y),projectile.width+12,24,dustType);Dust dust=Main.dust[d];dust.velocity.Y-=lava?1.5f:honey?1f:4f;dust.velocity.X*=2.5f;dust.scale=1.3f;if(!shimmer)dust.alpha=100;dust.noGravity=true;
			if(shimmer){switch(Main.rand.Next(6)){case 0:dust.color=new Color(255,255,210);break;case 1:dust.color=new Color(190,245,255);break;case 2:dust.color=new Color(255,150,255);break;default:dust.color=new Color(190,175,255);break;}SoundEngine.PlaySound(19,(int)projectile.position.X,(int)projectile.position.Y,entering?4:5);}
		}
		if(!shimmer)SoundEngine.PlaySound(19,(int)projectile.position.X,(int)projectile.position.Y);
	}

	private static void ExecuteTrailPresentation(Projectile projectile)
	{
		if(projectile.oldPos==null||projectile.oldPos.Length==0||projectile.velocity!=Vector2.Zero||(projectile.type!=466&&projectile.type!=580))return;float angle=projectile.rotation+MathF.PI/2f+(Main.rand.Next(2)==1?-1f:1f)*(MathF.PI/2f);float speed=(float)Main.rand.NextDouble()*2f+2f;Vector2 velocity=new Vector2((float)Math.Cos(angle)*speed,(float)Math.Sin(angle)*speed);int d=Dust.NewDust(projectile.oldPos[projectile.oldPos.Length-1],0,0,229,velocity.X,velocity.Y);Main.dust[d].noGravity=true;Main.dust[d].scale=1.7f;
	}

	private static void ExecuteSchedulerSound(ref NativeProjectileKillCommand command)
	{
		Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);int sound=command.Ints[0];
		if(sound==114)SoundEngine.PlaySound(SoundID.Item114,position);else if(sound==115)SoundEngine.PlaySound(SoundID.Item115,position);else if(sound==14)SoundEngine.PlaySound(SoundID.Item14,position);else if(sound==-1047)SoundEngine.PlaySound(SoundID.RainbowBoulder,(int)position.X,(int)position.Y);else SoundEngine.PlaySound(sound,(int)position.X,(int)position.Y);
	}

	private static void ExecuteCollisionParticle(ref NativeProjectileKillCommand command)
	{
		ParticleOrchestraType type=command.Ints[0]==294?ParticleOrchestraType.ShadowbeamFriendly:ParticleOrchestraType.ShadowbeamHostile;
		ParticleOrchestrator.BroadcastOrRequestParticleSpawn(type,new ParticleOrchestraSettings{PositionInWorld=new Vector2(command.Floats[0],command.Floats[1]),MovementVector=new Vector2(command.Floats[2],command.Floats[3]),UniqueInfoPiece=(int)(command.Floats[4]*1000f)});
	}

	private static void ExecuteCollisionPresentation(Projectile projectile)
	{
		if(projectile.type==502){SoundEngine.PlaySound(37,(int)projectile.position.X,(int)projectile.position.Y,5+(int)projectile.ai[0]);return;}
		if(projectile.type==116){SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<30;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,64,0f,0f,100,Color.White,1.8f);Main.dust[d].noGravity=true;Main.dust[d].velocity*=(float)Main.rand.Next(1,7);}return;}
		if(projectile.type==1048){SoundEngine.PlaySound(SoundID.Item177,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++){Vector2 point=Main.rand.NextVector2FromRectangle(projectile.Hitbox);Dust.NewDust(point-Vector2.One,2,2,322,-projectile.velocity.X*0.5f,-projectile.velocity.Y*0.5f);}for(int i=0;i<2+Main.rand.Next(2);i++){Vector2 point=Main.rand.NextVector2FromRectangle(projectile.Hitbox);ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.PooFly,new ParticleOrchestraSettings{PositionInWorld=point-projectile.velocity});}return;}
		throw new NotSupportedException("ABI-24 collision presentation type="+projectile.type);
	}

	private static void ExecuteCollisionTileCandidate(Projectile projectile,int x,int y,int kind)
	{
		if(x<0||x>=Main.maxTilesX||y<0||y>=Main.maxTilesY||projectile.owner<0||projectile.owner>=Main.player.Length)return;Tile tile=Main.tile[x,y];if(tile==null||!tile.active())return;bool[] ignore=Main.player[projectile.owner].GetTileCutIgnorance(allowRegrowth:false,projectile.trap);int type=tile.type;if(type<0||type>=ignore.Length||ignore[type])return;if(kind==1&&type!=484)return;if(kind==2&&(type>=TileID.Sets.CrackedBricks.Length||!TileID.Sets.CrackedBricks[type]))return;if(!WorldGen.CanCutTile(x,y,TileCuttingContext.AttackProjectile))return;WorldGen.KillTile(x,y);if(Main.netMode!=0)NetMessage.SendData(17,-1,-1,null,0,x,y);
	}

	private static void ExecutePhasebladePresentation(Projectile projectile)
	{
		if(projectile.type==1074)
		{
			for(int i=0;i<15;i++){int type=Main.rand.Next(2)==0?43:57;Dust dust;if(Main.rand.Next(10)==0){dust=Dust.NewDustPerfect(projectile.Center,type,null,255);dust.color=new Color(255,255,255,0);dust.scale*=0.5f;dust.velocity*=0.7f;dust.velocity.Y-=3f;dust.position.X+=Main.rand.Next(-4,6);}else{dust=Dust.NewDustPerfect(projectile.Center,type,null,255);dust.color=new Color(200,200,200,0);if(Main.rand.Next(4)==0)dust.noGravity=true;dust.scale*=0.5f;dust.velocity.Y*=0.15f;dust.velocity.Y-=0.6f;dust.velocity.X*=0.6f;dust.position.X+=Main.rand.Next(-4,6);dust.velocity.X=dust.position.X<projectile.Center.X?-Math.Abs(dust.velocity.X):Math.Abs(dust.velocity.X);}dust.position.Y+=6f+Main.rand.Next(300)*0.1f;}
			return;
		}
		int dustType=0;Color phase=Color.Black;switch(projectile.type){case 1059:case 1065:dustType=88;break;case 1060:case 1066:dustType=90;break;case 1061:case 1067:dustType=89;break;case 1062:case 1068:dustType=86;break;case 1064:case 1070:dustType=87;break;case 1063:case 1069:dustType=91;break;case 1071:case 1072:dustType=138;break;case 1075:case 1076:dustType=325;break;case 1101:case 1102:dustType=267;phase=Item.GetPhaseColor(projectile.type);break;}
		for(int i=0;i<5;i++){Dust dust=Dust.NewDustPerfect(projectile.Center,dustType);dust.color=phase==Color.Black?new Color(255,255,255,255):phase;if(Main.rand.Next(10)==0){dust.scale*=0.45f;dust.velocity*=0.7f;dust.velocity.X*=1.2f;dust.velocity.Y-=3.5f;if(dustType==267){dust.velocity*=2f;dust.noGravity=true;}}else{dust.velocity*=0.3f;dust.scale*=0.7f;dust.noGravity=true;dust.velocity.Y-=0.5f;}dust.position.X+=Main.rand.Next(-2,4);if(dustType!=138)dust.position.X++;dust.position.Y+=6f+Main.rand.Next(projectile.height<42?240:320)*0.1f;}
	}

	internal static void DefaultsSweep()
	{
		if(!On)return;Ensure();
		UnifiedRandom saved=Main.rand;
		var seeds=new Dictionary<int,int>();
		try
		{
			for(int type=0;type<1136;type++)
			{
				int max=RandomScaleMax(type),first=max==0?-1:0,last=max==0?-1:max-1;
				for(int draw=first;draw<=last;draw++)
				{
					Projectile p=DirtyProjectile();NativeProjectileRecord before=default,csharp=default;NativeProjectileAux beforeAux=default,csharpAux=default;
					Pack(p,ref before,ref beforeAux);
					byte correctSlopeCollision=B(Main.projPet[type]);
					if(max!=0){int key=(max<<8)|draw;if(!seeds.TryGetValue(key,out int seed)){seed=FindSeed(max,draw);seeds.Add(key,seed);}Main.rand=new UnifiedRandom(seed);}
					p.SetDefaults(type);Pack(p,ref csharp,ref csharpAux);
					NativeProjectileRecord rust;NativeProjectileAux rustAux;
					int status=trs_projectile_set_defaults_detached(&before,&beforeAux,type,draw,correctSlopeCollision,out rust,out rustAux);
					_defaultCalls++;
					if(status!=0||!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux)){Fail(-1,"defaults type="+type+" draw="+draw+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux)+" width="+csharp.Width+"/"+rust.Width+" height="+csharp.Height+"/"+rust.Height+" scale="+csharp.Scale.ToString("R")+"/"+rust.Scale.ToString("R"));return;}
				}
			}
		}
		finally{Main.rand=saved;}
		FinalizeSweep();
	}

	internal static void LifecycleSweep()
	{
		if(!On)return;Ensure();
		bool wasActive=LaboratoryGuard.Active;LaboratoryGuard.Active=true;try{LaboratoryGuard.RunSweep("LifecycleSweep",LifecycleSweepBody);}finally{LaboratoryGuard.Active=wasActive;}
	}

	private static void LifecycleSweepBody()
	{
		Projectile[] savedProjectiles=Main.projectile;
		int[] generations=(int[])GenerationsField.GetValue(null);int[] savedGenerations=(int[])generations.Clone();
		int[,] keys=(int[,])KeyMapField.GetValue(null);int[,] savedKeys=(int[,])keys.Clone();
		bool savedNoPooling=Main.NoPooling;UnifiedRandom savedRandom=Main.rand;
		// P23-LAB-002: the disposable swap of KillCommonSweep. The sweep spawns into new objects; the original array object and
		// the objects inside it are never touched, and the finally restores the array by reference.
		if(LaboratoryGuard.Leak=="lifecycle-shallow-clone")Main.projectile=(Projectile[])savedProjectiles.Clone();
		else{Main.projectile=new Projectile[savedProjectiles.Length];for(int i=0;i<Main.projectile.Length;i++){Main.projectile[i]=new Projectile();Main.projectile[i].whoAmI=i;}}
		try
		{
			// Pooling is off in the repaired sweep, so NewProjectile always allocates a new object and the clone cannot reach a shared
			// object. The reintroduced defect turns pooling back on, which is the production condition in which the clone corrupts state.
			Main.NoPooling=LaboratoryGuard.Leak!="lifecycle-shallow-clone";Main.rand=new UnifiedRandom(24681357);IEntitySource source=new EntitySource_DebugCommand();float x=Main.spawnTileX*16f,y=(Main.spawnTileY-4)*16f;
			Projectile.NewProjectile(source,x,y,3f,-2f,1,17,1.5f,Main.myPlayer,1f,2f,3f);
			Projectile.NewProjectile(source,x,y,4f,-3f,206,21,2f,Main.myPlayer);
			Projectile.NewProjectile(source,x,y,1f,-1f,249,0,0f,Main.myPlayer);
			Projectile.NewProjectile(source,x,y,0f,0f,434,5,0f,Main.myPlayer,7f,8f,9f);
			Projectile.NewProjectile(source,x,y,2f,-2f,1,12,1f,Main.myPlayer,0f,0f,0f,NewProjectileModifiers.RainHazard);
		}
		finally
		{
			Main.rand=savedRandom;Main.NoPooling=savedNoPooling;Main.projectile=savedProjectiles;Array.Copy(savedGenerations,generations,savedGenerations.Length);Array.Copy(savedKeys,keys,savedKeys.Length);
			SyncFromManaged(-1,"LifecycleSweep restore");
		}
	}

	internal static void KillCommonSweep()
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_C4_PROBE")=="1")C4Probe();
		LaboratoryGuard.Active=true;try{KillCommonSweepBody();}finally{LaboratoryGuard.Active=false;}
	}

	private static void KillCommonSweepBody()
	{
		ComparedKillTypes.Clear();
		if(!On)return;Ensure();UnifiedRandom savedRandom=Main.rand;int savedMyPlayer=Main.myPlayer;Player badLuckPlayer=Main.player[0];int savedBadLuck=badLuckPlayer.brokenMirrorBadLuckTime;bool savedApprenticeT3=badLuckPlayer.setApprenticeT3,savedNoPooling=Main.NoPooling;Projectile[] savedProjectiles=Main.projectile;Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;WorldItem[] savedItems=Main.item;NPC[] savedNpcs=Main.npc;const int type1053TileSpan=16;Tile[,] savedType1053TileRefs=new Tile[type1053TileSpan,type1053TileSpan],savedType1053TileValues=new Tile[type1053TileSpan,type1053TileSpan];for(int x=0;x<type1053TileSpan;x++)for(int y=0;y<type1053TileSpan;y++){Tile tile=Main.tile[x,y];savedType1053TileRefs[x,y]=tile;savedType1053TileValues[x,y]=tile==null?null:(Tile)tile.Clone();}int[] generations=(int[])GenerationsField.GetValue(null);int[] savedGenerations=(int[])generations.Clone();int[,] keys=(int[,])KeyMapField.GetValue(null);int[,] savedKeys=(int[,])keys.Clone();if(LaboratoryGuard.Leak=="shallow-clone")Main.projectile=(Projectile[])savedProjectiles.Clone();else{Main.projectile=new Projectile[savedProjectiles.Length];for(int i=0;i<Main.projectile.Length;i++){Main.projectile[i]=new Projectile();Main.projectile[i].whoAmI=i;}}Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();Main.item=new WorldItem[savedItems.Length];for(int i=0;i<Main.item.Length;i++)Main.item[i]=new WorldItem();Main.npc=new NPC[savedNpcs.Length];for(int i=0;i<Main.npc.Length;i++){Main.npc[i]=new NPC();Main.npc[i].whoAmI=i;}Array.Clear(generations,0,generations.Length);Array.Clear(keys,0,keys.Length);SyncFromManaged(-1,"KillCommonSweep isolate");LaboratoryGuard.SelfTest();UnifiedRandom labRandom=new UnifiedRandom(97531);UnifiedRandomBridge.BeginUntracked(labRandom);try{Main.rand=labRandom;Main.NoPooling=true;Projectile p=new Projectile();p.active=false;p.type=-1;p.owner=0;p.whoAmI=777;p.position=new Vector2(31.5f,42.25f);p.timeLeft=91;
		NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux beforeAux=default,csharpAux=default,rustAux;Pack(p,ref before,ref beforeAux);p.Kill();Pack(p,ref csharp,ref csharpAux);
		NativeProjectileKillContext context=MakeKillContext(ref before);context.DontCancelChannel=0;int status=trs_projectile_kill_begin(&before,&beforeAux,&context,out NativeProjectileKillState state,out NativeProjectileKillCommand command);_killCalls++;
		if(status==-10){_killUnsupported++;Fail(-1,"Kill common path unexpectedly unsupported");}
		if(status!=0||command.Kind!=0){Fail(-1,"Kill common begin status="+status+" command="+command.Kind);}
		status=trs_projectile_kill_commit(&state,out rust,out rustAux);
		if(status!=0||!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux))Fail(-1,"Kill common commit status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux));

		// Exercise the first real active families. The arrow group emits a visual command;
		// the reviewed boomerang/vilethorn/powder types have only the common destruction path.
		foreach(int type in new[]{472,1122,1091,1117,1080,985,932,931,1039,1047,79,16,34,1023,312,246,69,70,621,114,115,116,132,156,157,173,370,371,936,167,168,169,170,415,416,417,418,514,306,469,183,981,1006,660,712,638,14,20,36,83,84,88,100,104,110,180,207,242,257,259,279,302,357,389,576,577,876,968,283,286,282,284,285,287,162,240,281,9,12,503,955,474,172,103,278,3,48,54,599,909,330,4,5,477,479,76,77,78,55,719,51,267,2,82,121,122,123,124,125,126,597,731,1115,337,377,379,1120,118,119,128,359,309,308,89,91,92,1134,967,1026,969,177,723,724,725,726,907,1133,728,729,655,1078,772,1005,763,1053,1048,99,1013,727,1014,1021,1054,1055,1057,191,192,193,194,1024,93,117,475,505,506,171,1124,166,158,159,160,161,181,189,566,178,289,1,81,98,980,1073,336,345,384,385,386,399,323,378,1097,270,837,265,355,304,263,261,928,229,239,245,264,206,225,227,120,424,425,426,502,510,836,868,869,996,1092,1037,1049,507,508,598,971,344,343,349,346,335,318,311,316,184,195,275,276,358,406,408,1042,237,243,291,295,478,249,818,710,856,608,658,616,617,618,619,620,601,625,626,627,628,631,539,585,587,589,590,572,581,671,811,814,819,675,676,1038,1116,1036,756,961,962,949,1084,1098,1123,1105,1020,1085,920,921,926,937,873,1012,255,260,290,294,433,596,659,661,662,680,685,686,704,614,634,635,636,641,643,644,645,651,664,666,668,706,1054,681,28,37,516,519,30,397,517,588,29,470,637,1086,1087,779,783,862,863,164,108,1002,133,134,135,136,137,138,303,338,339,930,139,140,141,142,143,144,340,341,1077,910,911,784,785,786,805,903,787,788,789,806,904,790,791,792,807,905,799,800,801,810,906,793,794,795,796,797,798,808,809,776,777,778,780,781,782,803,804,773,1088,6,7,8,10})
		{
			string labFilter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");if(labFilter!=null){bool selected=false;foreach(string value in labFilter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;}
			if(type==472||type==1122||type==1091||type==1117)continue; // Exercised below through the production pump only.
			bool worldRandomizationType=type==868||type==869||type==996;if(worldRandomizationType&&Environment.GetEnvironmentVariable("PROJECTILE_WORLD_EFFECT_LAB")!="1")continue;
			bool spawnType=type==237||type==243||type==291||type==295||type==478,beamType=type==255||type==260||type==290||type==294||type==433,apprenticeType=type==664||type==666||type==668||type==706,rngDiscardType=type==634||type==635,childCleanupType=type==641||type==643,randomSpawnType=type==385||type==510||type==636||type==619||type==617,damageResizeType=type>=424&&type<=426,largeDamageType=type==1037||type==1049,legacyChildType=type==399||type==1097||type==229||type==246,type99Group=type==99||type==1013||type==727||type==1014||type==1021||type==1048||type==1053||type==1054||type==1055||type==1057,complexLegacyType=type==514||type==306||type==469||type==183,variantExplosionType=(type>=167&&type<=170)||(type>=415&&type<=418),variantLocalOwner=type>=167&&type<=170,finalLegacyOwnerType=type==246||type==69||type==70||type==621||type==370||type==371||type==936;p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=type==773?0:(type==1020&&Main.netMode!=2)?Main.myPlayer:((type==283||type==286||spawnType||beamType||childCleanupType||randomSpawnType||damageResizeType||largeDamageType||legacyChildType||type99Group||complexLegacyType||variantLocalOwner||finalLegacyOwnerType||type==772||type==117||type==644||type==651)?Main.myPlayer:(Main.myPlayer+1)%256);p.whoAmI=778;p.position=new Vector2(47.5f,58.25f);p.timeLeft=92;if(type==283||type==286||type==469||type==246)p.oldVelocity=new Vector2(3f,4f);if(type==385){p.ai[1]=2f;p.position=new Vector2((Main.spawnTileX+20)*16f,(Main.spawnTileY-30)*16f);p.direction=1;}if(type==1097)p.ai[1]=1f;if(type==239||type==245||type==264)p.velocity=new Vector2(p.velocity.X,2f);if(type==206)p.alpha=200;if(damageResizeType||largeDamageType){p.scale=1.25f;p.direction=-1;}if(type==502)for(int trail=0;trail<p.oldPos.Length;trail++)p.oldPos[trail]=new Vector2(20f+trail*3f,30f+trail*2f);if(beamType){p.localAI[0]=20f;p.localAI[1]=2f;p.localAI[2]=3f;}if(type==651){p.localAI[0]=1f;p.ai[0]=3f;p.ai[1]=3f;p.position=new Vector2(48f-p.width*0.5f,48f-p.height*0.5f);}if(type==773||type==910||type==911||(type>=784&&type<=792)||type==799||type==800||type==801||(type>=805&&type<=807)||type==810||(type>=903&&type<=906))p.position=new Vector2(1600f,1600f);if(type==676&&Main.netMode!=2&&Main.myPlayer>=0&&Main.myPlayer<Main.player.Length&&Main.player[Main.myPlayer]!=null)p.Center=Main.player[Main.myPlayer].Center;
			int savedNetModeForType=Main.netMode,savedMyPlayerForType=Main.myPlayer;NPC rainbowNpc=null;bool rainbowActive=false;int rainbowType=0,rainbowWidth=0,rainbowHeight=0;Vector2 rainbowPosition=default(Vector2);Color rainbowColor=default(Color);if(type==587){for(int i=Main.maxNPCs-1;i>=0;i--)if(!Main.npc[i].active){rainbowNpc=Main.npc[i];break;}if(rainbowNpc==null){Fail(-1,"Kill type=587 has no inactive NPC laboratory slot");continue;}rainbowActive=rainbowNpc.active;rainbowType=rainbowNpc.type;rainbowWidth=rainbowNpc.width;rainbowHeight=rainbowNpc.height;rainbowPosition=rainbowNpc.position;rainbowColor=rainbowNpc.color;rainbowNpc.active=true;rainbowNpc.type=1;rainbowNpc.width=16;rainbowNpc.height=16;rainbowNpc.position=p.position;p.ai[1]=0.625f;}if(type==1085){Main.netMode=1;Main.myPlayer=0;p.Center=badLuckPlayer.Center;}before=default;beforeAux=default;csharp=default;csharpAux=default;Pack(p,ref before,ref beforeAux);if(type==1054)Main.netMode=1;try{KillTargetNpc=rainbowNpc;KillTargetAlpha=-1;_censusKillTarget=p;_censusKillRunDamageCheckpoints=0;p.Kill();if(type==587&&(KillTargetAlpha>=0?KillTargetAlpha:rainbowNpc.color.A)!=100){Fail(-1,"Kill type=587 did not mutate the target NPC color");continue;}}finally{_censusKillTarget=null;KillTargetNpc=null;KillTargetAlpha=-1;if(rainbowNpc!=null){rainbowNpc.active=rainbowActive;rainbowNpc.type=rainbowType;rainbowNpc.width=rainbowWidth;rainbowNpc.height=rainbowHeight;rainbowNpc.position=rainbowPosition;rainbowNpc.color=rainbowColor;}Main.netMode=savedNetModeForType;Main.myPlayer=savedMyPlayerForType;}Pack(p,ref csharp,ref csharpAux);
			status=trs_projectile_kill_begin(&before,&beforeAux,&context,out state,out command);_killCalls++;
			bool spreadBomb=type==910||type==911||(type>=784&&type<=792)||type==799||type==800||type==801||(type>=803&&type<=810)||(type>=903&&type<=906);bool bombType=type==28||type==37||type==516||type==519||type==30||type==397||type==517||type==588||type==681||type==29||type==470||type==637||type==1086||type==1087||type==779||type==783||type==862||type==863||type==164||type==108||type==1002||type==773||(type>=133&&type<=144)||type==303||type==338||type==339||type==340||type==341||type==930||type==1077||(type>=776&&type<=782)||(type>=793&&type<=798)||type==803||type==804||type==808||type==809||spreadBomb;ushort expected=(ushort)((type==6||type==7||type==8||type==10)?0:type==587?26:type==469?43:(type99Group||type==772)?1:rngDiscardType?19:(beamType||spawnType||childCleanupType||randomSpawnType||damageResizeType||largeDamageType||legacyChildType||type==644||type==651)?1:(type==1020&&Main.netMode!=2)?1:type==1020?8:(type==596||type==659||type==661||type==710||type==608||type==539||apprenticeType||bombType)?5:3);
			if(type==162)expected=5;
			if(type==79||type==16||type==34)expected=5;
			if(type==1078)expected=36;
			if(type==969)expected=8;
			if(type==1134)expected=0;
			if(before.Owner==context.MyPlayer&&context.DontCancelChannel==0)expected=1;
			if(status!=0||command.Kind!=expected){Fail(-1,"Kill type="+type+" begin status="+status+" command="+command.Kind+" expected="+expected);continue;}
			bool expectSpawn=spawnType,sawSpawn=command.Kind==4,expectBeam=beamType,sawBeam=command.Kind==17,expectDamage=type==79||type==16||type==34||type==162||type==240||type==283||type==286||type==514||type==1023||type==312||type==246||variantExplosionType||damageResizeType||largeDamageType||type==249||type==818||type==596||type==616||type==617||type==659||type==661||type==710||type==856||type==608||type==539||type==644||rngDiscardType||apprenticeType||bombType,sawDamage=command.Kind==5,expectBuff=type==676&&context.NetMode!=2&&context.LocalPlayerActive!=0&&context.LocalPlayerDead==0&&context.LocalPlayerCreativeGodMode==0,sawBuff=command.Kind==6,expectLegacy=legacyChildType,sawLegacy=command.Kind==32,expectComplex=type==306||type==469||type==183,sawComplex=command.Kind==43,expectArea=type==370||type==371||type==936,sawArea=command.Kind==44,expectConvert=type==69||type==70||type==621,sawConvert=command.Kind==45;NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};int commands=0;int censusDamageCursor=0;
			while(command.Kind!=0&&commands++<512)
			{
				if(command.Kind==5){int damageIndex=censusDamageCursor++;if(damageIndex<_censusKillRunDamageCheckpoints)_censusDamageCovered++;else{_censusDamageUncovered++;if(!Live)Fail(-1,"Kill census damage handoff type="+type+" damage="+damageIndex+" has no KillRun checkpoint ("+_censusKillRunDamageCheckpoints+" ran)");}}
				result=command.Kind==5?new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=csharp,Aux=csharpAux}:new NativeProjectileKillResult{Status=0};
				status=trs_projectile_kill_resume(&state,&context,&result,out command);
				if(command.Kind==4)sawSpawn=true;
				if(command.Kind==5)sawDamage=true;
				if(command.Kind==6)sawBuff=true;
				if(command.Kind==17)sawBeam=true;
				if(command.Kind==32)sawLegacy=true;
				if(command.Kind==43)sawComplex=true;
				if(command.Kind==44)sawArea=true;
				if(command.Kind==45)sawConvert=true;
				if(status!=0){Fail(-1,"Kill type="+type+" resume status="+status+" after="+commands);break;}
			}
			if(command.Kind!=0){Fail(-1,"Kill type="+type+" command pump did not terminate");continue;}
			if(expectSpawn&&!sawSpawn){Fail(-1,"Kill type="+type+" did not emit child spawn command");continue;}
			if(expectDamage&&!sawDamage){Fail(-1,"Kill type="+type+" did not emit damage command");continue;}
			if(expectBuff&&!sawBuff){Fail(-1,"Kill type="+type+" did not emit player buff command");continue;}
			if(expectBeam&&!sawBeam){Fail(-1,"Kill type="+type+" did not emit beam particle command");continue;}
			if(expectLegacy&&!sawLegacy){Fail(-1,"Kill type="+type+" did not emit legacy child-group command");continue;}
			if(expectComplex&&!sawComplex){Fail(-1,"Kill type="+type+" did not emit complex legacy spawn command");continue;}
			if(expectArea&&!sawArea){Fail(-1,"Kill type="+type+" did not emit area-buff command");continue;}
			if(expectConvert&&!sawConvert){Fail(-1,"Kill type="+type+" did not emit world-convert command");continue;}
			status=trs_projectile_kill_commit(&state,out rust,out rustAux);
			if(status!=0||!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux)){Fail(-1,"Kill type="+type+" commit status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux));continue;}
		}
		// Web and lightning roots depend on host-only procedural geometry. Their production wrappers
		// record the exact prepare delta and independently replay Rust's command sequence. Type 1080
		// is repeated at the local player's rectangle to cover its strict intersection/buff path.
		foreach(int type in new[]{472,1122,1091,1117,1080})
		{
			string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");bool selected=filter==null; if(filter!=null)foreach(string value in filter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;
			int savedLocalPlayer=Main.myPlayer,savedNetMode=Main.netMode,savedPlayerWidth=badLuckPlayer.width,savedPlayerHeight=badLuckPlayer.height;bool savedGoodWorld=Main.getGoodWorld,savedPlayerActive=badLuckPlayer.active,savedPlayerDead=badLuckPlayer.dead;Vector2 savedPlayerPosition=badLuckPlayer.position;int[] savedBuffType=(int[])badLuckPlayer.buffType.Clone(),savedBuffTime=(int[])badLuckPlayer.buffTime.Clone();
			try{Main.myPlayer=0;Main.getGoodWorld=type==472;if(type==1080){Main.netMode=0;badLuckPlayer.active=true;badLuckPlayer.dead=false;badLuckPlayer.width=20;badLuckPlayer.height=40;badLuckPlayer.position=new Vector2(320f,320f);}p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=0;p.whoAmI=795;p.Center=badLuckPlayer.Center;p.timeLeft=93;p.ai[2]=123f;p.Kill();}
			finally{Array.Copy(savedBuffType,badLuckPlayer.buffType,savedBuffType.Length);Array.Copy(savedBuffTime,badLuckPlayer.buffTime,savedBuffTime.Length);badLuckPlayer.position=savedPlayerPosition;badLuckPlayer.width=savedPlayerWidth;badLuckPlayer.height=savedPlayerHeight;badLuckPlayer.active=savedPlayerActive;badLuckPlayer.dead=savedPlayerDead;Main.getGoodWorld=savedGoodWorld;Main.netMode=savedNetMode;Main.myPlayer=savedLocalPlayer;}
		}
		// Plan 50 kind-7 fixture (style-1117-selfhurt-liquid-center): pristine Kill() sets localAI[0]=3 for type 1117 only when the
		// final Center tile holds liquid (Projectile.cs 71967-71970), then the self-hurt branch (71978) needs owner == Main.myPlayer.
		// The fixture puts liquid in the 3x3 tiles around a spawn-area tile, restores the tile values, and kills the projectile there.
		{int k7x=Main.spawnTileX,k7y=Main.spawnTileY-20;byte[] k7old=new byte[9];int k7n=0;for(int dx=-1;dx<=1;dx++)for(int dy=-1;dy<=1;dy++){k7old[k7n++]=Main.tile[k7x+dx,k7y+dy].liquid;Main.tile[k7x+dx,k7y+dy].liquid=255;}
		int savedMyPlayerK7=Main.myPlayer;try{Main.myPlayer=0;p=new Projectile();p.SetDefaults(1117);p.active=true;p.owner=0;p.whoAmI=798;p.Center=new Vector2(k7x*16f+8f,k7y*16f+8f);p.timeLeft=93;p.Kill();}finally{Main.myPlayer=savedMyPlayerK7;k7n=0;for(int dx=-1;dx<=1;dx++)for(int dy=-1;dy<=1;dy++)Main.tile[k7x+dx,k7y+dy].liquid=k7old[k7n++];}}
		// P23-033 uses the production wrapper so the preserved K02/K03 bodies record their entity
		// service tape and the native pump independently selects the same presentation and gameplay roots.
		foreach(int type in new[]{711,669,405,501,410,629,567,568,452,454,467,468,485,484,483,523,522,521,520,459,709,441,444,639,640,684,435,732,682,436,462,442,440,606,449,495,497,448})
		{
			labRandom.SetSeed(97531+type);
			string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");bool selected=filter==null;if(filter!=null)foreach(string value in filter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;
			p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(type==711||type==567||type==568||type==483||type==521||type==709||type==444||type==639||type==442)?Main.myPlayer:(Main.myPlayer+1)%256;p.whoAmI=796;p.position=new Vector2(-20000f,-20000f);p.timeLeft=94;if(type==567||type==568)p.ai[1]=0f;if(type==629)p.ai[0]=0f;p.Kill();
		}
		K23Service3TargetSweep(labRandom);
		K23ProjectileGroupSweep(labRandom);
		C4ServiceSweep(labRandom);
		C5ServiceSweep(labRandom);
		Console.WriteLine("[C4-FIXTURE] player 1 mount active after the sweep="+Main.player[1].mount.Active);
		// P23-035: state-driven generic roots, including every default bobber type. A negative
		// bobber item exercises sonar cleanup and ai[1] reset without modifying player inventory.
		string genericStateFilter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");bool seraphSelected=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(174==int.Parse(value)){seraphSelected=true;break;}if(seraphSelected){p=new Projectile();p.SetDefaults(174);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=797;p.position=new Vector2(79.5f,90.25f);p.timeLeft=94;p.ai[2]=BitConverter.ToSingle(BitConverter.GetBytes(8),0);p.Kill();}
		foreach(int type in new[]{360,361,362,363,364,365,366,381,382,760,775,986,987,988,989,990,991,992,993}){bool selected=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=798;p.position=new Vector2(79.5f,90.25f);p.timeLeft=94;p.ai[1]=-1f;p.Kill();}
		// P23-036: all aiStyle-10 payloads run against a restored tile pair; cracked-brick types
		// retry their deterministic RNG probe only until their own cracked tile is removed. Reset the
		// disposable laboratory stream here so earlier presentation services cannot change retry coverage.
		labRandom.SetSeed(97531);const int fallingX=8,fallingY=8;foreach(int type in new[]{17,31,42,56,65,67,68,71,39,1081,40,109,179,241,354,411,412,413,414,812}){bool selected=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;Tile target=new Tile(),support=new Tile();support.type=(ushort)(type==56?314:1);support.active(true);if(type==67)support.halfBrick(true);TileGridBridge.Assign(Main.tile,fallingX,fallingY,target);TileGridBridge.Assign(Main.tile,fallingX,fallingY+1,support);p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=799;p.position=new Vector2(fallingX*16f,fallingY*16f);p.velocity=new Vector2(0f,2f);p.timeLeft=94;p.Kill();}
		foreach(int type in new[]{736,737,738}){bool selected=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;for(int target=0;target<2;target++){bool wantRemoved=target==0;bool found=false;int tried=0;for(int candidate=0;candidate<CrackedSeedBound&&!found;candidate++){long beforeCandidate=_killCalls;tried++;Main.rand=new UnifiedRandom(candidate);Tile cracked=new Tile();cracked.type=481;cracked.active(true);TileGridBridge.Assign(Main.tile,fallingX,fallingY+1,cracked);p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=800;p.Center=new Vector2(fallingX*16f+8f,fallingY*16f+8f);p.timeLeft=94;found=ObserveKill(()=>Main.tile[fallingX,fallingY+1]==null||!Main.tile[fallingX,fallingY+1].active(),()=>p.Kill())==wantRemoved;if(!found){_killCalls=beforeCandidate;_searchKills++;}}Console.WriteLine("[PROJECTILE] cracked-search type="+type+" removed="+wantRemoved+" candidates="+tried+" found="+found+" bound="+CrackedSeedBound);if(!found){Fail(-1,"Kill cracked-brick laboratory found no seed within "+CrackedSeedBound+" for removed="+wantRemoved+" type="+type);}}}
		// P23-037: both stack-count branches plus every unconditional/special helper return.
		int[] helperTypes={171,171,475,475,505,505,506,506,12,155,861,861};float[] helperAi1={0f,5f,0f,5f,0f,5f,0f,5f,0f,0f,0f,0f};float[] helperAi2={0f,0f,0f,0f,0f,0f,0f,0f,0f,0f,0f,3f};for(int helperIndex=0;helperIndex<helperTypes.Length;helperIndex++){int type=helperTypes[helperIndex];bool selected=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=796;p.position=new Vector2(80f,96f);p.timeLeft=94;p.ai[1]=helperAi1[helperIndex];p.ai[2]=helperAi2[helperIndex];if(type==12)p.damage=501;p.Kill();}bool select155=genericStateFilter==null;if(genericStateFilter!=null)foreach(string value in genericStateFilter.Split(','))if(155==int.Parse(value)){select155=true;break;}if(select155){p=new Projectile();p.SetDefaults(155);p.active=true;p.owner=Main.myPlayer;p.whoAmI=795;p.noDropItem=true;p.timeLeft=94;p.Kill();}
		// Exercise type 655's wet item branch independently from the dry NPC branch above.
		foreach(int type in new[]{761,762}){p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=790;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.noDropItem=false;p.Kill();}
		foreach(int type in new[]{15,321,253,95,96,17,31,42,411,412,413,414}){p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=791;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.Kill();}
		foreach(int type in new[]{109,39,71,179,40,21,471,532,1111,583,584}){p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=792;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.Kill();}
		foreach(int type in new[]{24,27,38,44,45,41}){p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=793;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.Kill();}
		p=new Projectile();p.SetDefaults(41);p.active=true;p.owner=Main.myPlayer;p.whoAmI=794;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.Kill();
		// Exercise type 655's wet item branch independently from the dry NPC branch above.
		p=new Projectile();p.SetDefaults(655);p.active=true;p.owner=Main.myPlayer;p.whoAmI=784;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.wet=true;p.Kill();
		// Exercise type 723's owner/AI-gated item request independently from its visual-only loop case.
		p=new Projectile();p.SetDefaults(723);p.active=true;p.owner=Main.myPlayer;p.whoAmI=785;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.ai[2]=1f;p.Kill();
		// Exercise the gem AOE resize/Damage branch (bits 3 and 4: explosion plus 0.6 damage multiplier).
		p=new Projectile();p.SetDefaults(121);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=788;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;p.ai[0]=BitConverter.ToSingle(BitConverter.GetBytes(24),0);p.Kill();
		// Exercise type 80's active type-127 tile removal and restore the exact object afterward.
		int type80X=Math.Max(10,Math.Min(Main.maxTilesX-11,Main.spawnTileX+100)),type80Y=Math.Max(10,Math.Min(Main.maxTilesY-11,Main.spawnTileY+20));Tile type80Saved=Main.tile[type80X,type80Y];try{Tile testTile=new Tile();testTile.type=127;testTile.active(true);TileGridBridge.Assign(Main.tile,type80X,type80Y,testTile);p=new Projectile();p.SetDefaults(80);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=789;p.position=new Vector2(type80X*16f,type80Y*16f);p.timeLeft=93;p.ai[0]=0f;if(ObserveKill(()=>Main.tile[type80X,type80Y]!=null&&Main.tile[type80X,type80Y].active(),()=>p.Kill())){Fail(-1,"Kill type-80 laboratory did not remove tile");}}finally{TileGridBridge.Assign(Main.tile,type80X,type80Y,type80Saved);}
		foreach(int type in new[]{91,92}){p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=786;p.position=new Vector2(79.5f,90.25f);p.timeLeft=93;if(type==92)p.ai[0]=1f;p.Kill();}
		p=new Projectile();p.SetDefaults(89);p.active=true;p.owner=Main.myPlayer;p.whoAmI=787;p.position=new Vector2(79.5f,90.25f);p.velocity=new Vector2(3.25f,-4.5f);p.timeLeft=93;p.Kill();
		// These branches call Damage twice with different hitboxes. Exercise the production wrapper so
		// shadow mode replays both independently captured deltas instead of substituting final state.
		foreach(int type in new[]{75,102})
		{
			p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=779;p.position=new Vector2(63.5f,74.25f);p.timeLeft=93;p.Kill();
		}
		// Exercise the owner-local six-child liquid ring through the production command pump.
		foreach(int type in new[]{776,777,778,780,781,782,803,804})
		{
			p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=Main.myPlayer;p.whoAmI=780;p.position=new Vector2(95.5f,106.25f);p.timeLeft=94;p.Kill();
		}
		// Exercise both equipment-dependent Apprentice blast sizes through the production wrapper.
		foreach(bool upgraded in new[]{false,true}){badLuckPlayer.setApprenticeT3=upgraded;p=new Projectile();p.SetDefaults(664);p.active=true;p.owner=0;p.whoAmI=783;p.position=new Vector2(-10000f,-10000f);p.timeLeft=97;p.Kill();}
		// The owner-local scarab path mutates a long tile corridor, so only run it in a disposable effects lab.
		if(Environment.GetEnvironmentVariable("PROJECTILE_WORLD_EFFECT_LAB")=="1"){Main.myPlayer=0;p=new Projectile();p.SetDefaults(773);p.active=true;p.owner=0;p.whoAmI=781;p.position=new Vector2(1600f,1600f);p.velocity=new Vector2(2f,-1f);p.timeLeft=95;p.Kill();p=new Projectile();p.SetDefaults(1088);p.active=true;p.owner=0;p.whoAmI=782;p.position=new Vector2(1600f,1600f);p.timeLeft=96;p.Kill();Main.myPlayer=savedMyPlayer;}
		Ai147KillSweep();
		ReportKillTypeCoverage();
		}finally{if(LaboratoryGuard.Leak!="unisolated-tiles")for(int x=0;x<type1053TileSpan;x++)for(int y=0;y<type1053TileSpan;y++){Tile original=savedType1053TileRefs[x,y],snapshot=savedType1053TileValues[x,y];if(!object.ReferenceEquals(Main.tile[x,y],original))TileGridBridge.Assign(Main.tile,x,y,original);if(original!=null)original.CopyFrom(snapshot);}badLuckPlayer.setApprenticeT3=savedApprenticeT3;badLuckPlayer.brokenMirrorBadLuckTime=savedBadLuck;Main.myPlayer=savedMyPlayer;Main.rand=savedRandom;Main.NoPooling=savedNoPooling;Main.projectile=savedProjectiles;Main.dust=savedDust;Main.gore=savedGore;Main.item=savedItems;Main.npc=savedNpcs;Array.Copy(savedGenerations,generations,savedGenerations.Length);Array.Copy(savedKeys,keys,savedKeys.Length);SyncFromManaged(-1,"KillCommonSweep restore");UnifiedRandomBridge.EndUntracked();}
	}

	private static void ReportKillTypeCoverage()
	{
		string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");
		string compared=string.Join(",",ComparedKillTypes);
		if(filter!=null){Console.WriteLine("[PROJECTILE] type-coverage fixed=disabled filter="+filter+" compared="+ComparedKillTypes.Count+" types="+compared);return;}
		SortedSet<int> expected=new SortedSet<int>(ExpectedKillTypes),missing=new SortedSet<int>(expected);missing.ExceptWith(ComparedKillTypes);
		SortedSet<int> unexpected=new SortedSet<int>(ComparedKillTypes);unexpected.ExceptWith(expected);
		Console.WriteLine("[PROJECTILE] type-coverage expected="+expected.Count+" compared="+ComparedKillTypes.Count+" missing="+string.Join(",",missing)+" unexpected="+string.Join(",",unexpected));
		Console.WriteLine("[PROJECTILE] type-coverage compared-types="+compared);
		if(expected.Count==0||missing.Count!=0||unexpected.Count!=0||expected.Count!=ComparedKillTypes.Count)Fail(-1,"Kill fixed type coverage incomplete expected="+expected.Count+" compared="+ComparedKillTypes.Count+" missing="+string.Join(",",missing)+" unexpected="+string.Join(",",unexpected));
	}

	private static void K23Service3TargetSweep(UnifiedRandom labRandom)
	{
		string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");bool selected=filter==null;if(filter!=null)foreach(string value in filter.Split(','))if(483==int.Parse(value)){selected=true;break;}if(!selected)return;
		const int spanX=32,spanY=16;int left=Math.Max(10,Math.Min(Main.maxTilesX-spanX-10,Main.spawnTileX+40)),top=Math.Max(42,Math.Min(Main.maxTilesY-spanY-10,Main.spawnTileY-30));Tile[,] savedTiles=new Tile[spanX,spanY];NPC[] savedNpcs=new NPC[6];
		for(int x=0;x<spanX;x++)for(int y=0;y<spanY;y++){savedTiles[x,y]=Main.tile[left+x,top+y];TileGridBridge.Assign(Main.tile,left+x,top+y,new Tile());}
		for(int i=0;i<savedNpcs.Length;i++)savedNpcs[i]=Main.npc[i];
		try
		{
			for(int i=0;i<savedNpcs.Length;i++){NPC npc=new NPC();npc.whoAmI=i;npc.active=true;npc.chaseable=true;npc.friendly=false;npc.immortal=false;npc.lifeMax=100;npc.width=20;npc.height=40;npc.position=new Vector2((left+8+i*3)*16f,(top+7)*16f);Main.npc[i]=npc;}
			Main.npc[3].friendly=true;Main.npc[4].immortal=true;Main.npc[5].position=new Vector2((left+8)*16f+2100f,(top+7)*16f);
			labRandom.SetSeed(98015);Projectile projectile=new Projectile();projectile.SetDefaults(483);projectile.active=true;projectile.owner=Main.myPlayer;projectile.whoAmI=795;projectile.position=new Vector2((left+3)*16f,(top+7)*16f);projectile.timeLeft=94;projectile.Kill();
		}
		finally
		{
			for(int i=0;i<savedNpcs.Length;i++)Main.npc[i]=savedNpcs[i];
			for(int x=0;x<spanX;x++)for(int y=0;y<spanY;y++)TileGridBridge.Assign(Main.tile,left+x,top+y,savedTiles[x,y]);
		}
	}

	/// P23-FINAL-C3: owner-local neighbours for services 5 (type 709) and 10 (type 442). One same-owner, same-type neighbour
	/// overlaps the source and is selected; a different owner, an inactive slot and a distant one must be left alone.
	private static void K23ProjectileGroupSweep(UnifiedRandom labRandom)
	{
		string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");
		foreach(int type in new[]{709,442})
		{
			bool selected=filter==null;if(filter!=null)foreach(string value in filter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;
			int groupType=type==709?1110:443;Projectile[] saved=(Projectile[])Main.projectile.Clone();if(LaboratoryGuard.Leak!="uncleared-projectiles")for(int i=0;i<Main.projectile.Length;i++)Main.projectile[i]=new Projectile();
			try
			{
				labRandom.SetSeed(98200+type);
				Projectile source=new Projectile();source.SetDefaults(type);source.active=true;source.owner=Main.myPlayer;source.whoAmI=791;source.position=new Vector2(-20000f,-20000f);source.timeLeft=94;
				Projectile match=new Projectile();match.SetDefaults(groupType);match.active=true;match.owner=source.owner;match.whoAmI=700;match.position=source.position;
				Projectile otherOwner=new Projectile();otherOwner.SetDefaults(groupType);otherOwner.active=true;otherOwner.owner=(source.owner+1)%256;otherOwner.whoAmI=701;otherOwner.position=source.position;
				Projectile inactive=new Projectile();inactive.SetDefaults(groupType);inactive.active=false;inactive.owner=source.owner;inactive.whoAmI=702;inactive.position=source.position;
				Projectile distant=new Projectile();distant.SetDefaults(groupType);distant.active=true;distant.owner=source.owner;distant.whoAmI=703;distant.position=new Vector2(source.position.X+400f,source.position.Y);
				Main.projectile[700]=match;Main.projectile[701]=otherOwner;Main.projectile[702]=inactive;Main.projectile[703]=distant;
				source.Kill();
			}
			finally
			{
				Array.Copy(saved,Main.projectile,saved.Length);
			}
		}
	}

	private static void Ai147KillSweep()
	{
		const int span=15,half=7;int left=Math.Max(10,Math.Min(Main.maxTilesX-span-10,Main.spawnTileX+80)),top=Math.Max(10,Math.Min(Main.maxTilesY-span-10,Main.spawnTileY+20));Tile[,] saved=new Tile[span,span];int savedMyPlayer=Main.myPlayer;
		for(int x=0;x<span;x++)for(int y=0;y<span;y++)saved[x,y]=Main.tile[left+x,top+y];
		try
		{
			Main.myPlayer=0;
			foreach(int type in new[]{715,716,717,718})
			{
				for(int x=0;x<span;x++)for(int y=0;y<span;y++)TileGridBridge.Assign(Main.tile,left+x,top+y,new Tile());
				Tile target=Main.tile[left+half,top+half];target.type=1;target.active(true);
				Projectile projectile=new Projectile();projectile.SetDefaults(type);projectile.active=true;projectile.owner=0;projectile.whoAmI=784;projectile.timeLeft=98;projectile.ai[0]=type==715?0f:type==716?1f:type==717?5f:6f;projectile.Center=new Vector2((left+half)*16f+8f,(top+half)*16f+8f);projectile.Kill();
				bool removed=Main.tile[left+half,top+half]==null||!Main.tile[left+half,top+half].active(),expected=type==716||type==718;if(removed!=expected){Fail(-1,"AI147 tile laboratory type="+type+" removed="+removed+" expected="+expected);return;}
			}
		}
		finally{for(int x=0;x<span;x++)for(int y=0;y<span;y++)TileGridBridge.Assign(Main.tile,left+x,top+y,saved[x,y]);Main.myPlayer=savedMyPlayer;}
	}

	internal static void BombPrepareSweep()
	{
		if(!On)return;Ensure();int[] types={28,37,516,519,773,29,470,637,1086,1087,30,397,517,588,681,102,779,783,862,863,133,134,135,136,137,138,338,339,930,793,794,795,796,797,798,808,776,777,778,780,781,782,803,804,784,785,786,787,788,789,790,791,792,799,800,801,805,806,807,810,903,904,905,906,910,911,139,140,141,142,143,144,340,341,999};
		foreach(int type in types)
		{
			Projectile p=new Projectile();p.type=type;p.position=new Vector2(101.25f,202.5f);p.width=13;p.height=17;p.damage=17;p.knockBack=1.25f;p.alpha=7;p.ai[1]=9f;p.tileCollide=true;
			NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux aux=default;Pack(p,ref before,ref aux);p.PrepareBombToBlow();Pack(p,ref csharp,ref aux);_bombPrepareCalls++;
			int status=trs_projectile_prepare_bomb_detached(&before,out rust);if(status!=0||!RecordEqual(ref csharp,ref rust)){Fail(-1,"bomb prepare type="+type+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust));return;}
		}
	}

	/// Every laboratory `Kill` is one laboratory run, bracketed by the guard (LaboratoryGuard.cs). Outside the laboratory the
	/// guard is inactive and `KillRun` is the whole call.
	internal static void Kill(Projectile projectile,KillReference reference)
	{
		CaptureUpdateBoundary(projectile,203);if(_updateBoundaryTarget==null){KillBody(projectile,reference);return;}
		_updateBoundaryDepth++;try{KillBody(projectile,reference);}finally{_updateBoundaryDepth--;}
	}

	private static void KillBody(Projectile projectile,KillReference reference)
	{
		if(_aiKillCaptureTarget!=null&&projectile==_aiKillCaptureTarget){NativeProjectileRecord pre=default;NativeProjectileAux preAux=default;Pack(projectile,ref pre,ref preAux);_aiKillPreRecords.Add(pre);_aiKillPreAux.Add(preAux);}
		if(!LaboratoryGuard.Active){KillRun(projectile,reference);return;}
		int ownerSlot=projectile.owner,localPlayerSlot=Main.myPlayer;
		LaboratoryGuard.Run("Kill type="+projectile.type,ownerSlot,localPlayerSlot,()=>{KillRun(projectile,reference);if(KillTargetNpc!=null)KillTargetAlpha=KillTargetNpc.color.A;if(KillObservation!=null){KillObservedValue=KillObservation();KillObservedSet=true;}});
	}

	/// P23-LAB-004: an independent capture of what a Kill's pump reads, taken before its reference runs. The pump's own context is
	/// built from the same rules in KillRun. A correct run matches this capture exactly. A context or buffer that is built, or
	/// packed, after a reference has run differs from it, and VerifyKillFacts names the field.
	private sealed class KillFacts
	{
		internal NativeProjectileKillContext Scalars;
		internal NativeK23TargetProjectileRecord[] Projectiles;
		internal NativeK23TargetNpcRecord[] K23Npcs;
		internal NativeK23TownNpcRecord[] TownNpcs;
		internal NativeRainbowNpcRecord[] Rainbow;
	}

	private static KillFacts CaptureKillFacts(Projectile projectile,ref NativeProjectileRecord before)
	{
		KillFacts facts=new KillFacts();
		facts.Scalars=MakeKillContext(ref before);
		int type80TileX=(int)before.PositionX/16,type80TileY=(int)before.PositionY/16;byte type80Present=0,type80Active=0,type80Is127=0;if(before.Type==80&&type80TileX>=0&&type80TileY>=0&&type80TileX<Main.maxTilesX&&type80TileY<Main.maxTilesY){Tile tile=Main.tile[type80TileX,type80TileY];if(tile!=null){type80Present=1;type80Active=(byte)(tile.active()?1:0);type80Is127=(byte)(tile.type==127?1:0);}}
		facts.Scalars.Type80TileX=type80TileX;facts.Scalars.Type80TileY=type80TileY;facts.Scalars.Type80TilePresent=type80Present;facts.Scalars.Type80TileActive=type80Active;facts.Scalars.Type80TileIs127=type80Is127;
		if(before.Type==629){int shieldIndex=(int)projectile.ai[0];bool valid=shieldIndex>=0&&shieldIndex<Main.maxNPCs&&Main.npc[shieldIndex]!=null;NPC pillar=valid?Main.npc[shieldIndex]:null;facts.Scalars.K23Shield=new NativeK23ShieldRecord{Valid=B(valid),NpcIndex=shieldIndex,NpcType=pillar==null?0:pillar.type,Solar=NPC.ShieldStrengthTowerSolar,Vortex=NPC.ShieldStrengthTowerVortex,Nebula=NPC.ShieldStrengthTowerNebula,Stardust=NPC.ShieldStrengthTowerStardust,Max=NPC.ShieldStrengthTowerMax};}
		if(before.Type==669){int localIndex=Main.myPlayer;Player local=localIndex>=0&&localIndex<Main.player.Length?Main.player[localIndex]:null;bool localValid=local!=null;facts.Scalars.K23LocalPlayer=new NativeK23LocalPlayerRecord{Valid=B(localValid),Active=B(localValid&&local.active),Dead=B(localValid&&local.dead),RectX=localValid?local.getRect().X:0,RectY=localValid?local.getRect().Y:0,RectWidth=localValid?local.getRect().Width:0,RectHeight=localValid?local.getRect().Height:0};}
		if(before.Type==587){int count=Main.maxNPCs;facts.Scalars.RainbowNpcCount=count;facts.Rainbow=new NativeRainbowNpcRecord[count];for(int i=0;i<count;i++){NPC npc=Main.npc[i];Rectangle rect=npc==null?default(Rectangle):npc.getRect();Color color=npc==null?default(Color):npc.color;facts.Rainbow[i]=new NativeRainbowNpcRecord{Active=(byte)(npc!=null&&npc.active?1:0),Type=npc==null?0:npc.type,RectX=rect.X,RectY=rect.Y,RectWidth=rect.Width,RectHeight=rect.Height,R=color.R,G=color.G,B=color.B,A=color.A};}}
		if(before.Type==483){int count=Main.maxNPCs;facts.Scalars.K23TargetNpcCount=count;facts.K23Npcs=new NativeK23TargetNpcRecord[count];for(int i=0;i<count;i++){NPC npc=Main.npc[i];facts.K23Npcs[i]=new NativeK23TargetNpcRecord{Active=B(npc!=null&&npc.active),Chaseable=B(npc!=null&&npc.chaseable),Friendly=B(npc!=null&&npc.friendly),Immortal=B(npc!=null&&npc.immortal),LifeMax=npc==null?0:npc.lifeMax,PositionX=npc==null?0f:npc.position.X,PositionY=npc==null?0f:npc.position.Y,Width=npc==null?0:npc.width,Height=npc==null?0:npc.height};}}
		if(before.Type==709||before.Type==442){facts.Scalars.K23TargetProjectileCount=1000;facts.Projectiles=new NativeK23TargetProjectileRecord[1000];for(int i=0;i<1000;i++){Projectile other=Main.projectile[i];facts.Projectiles[i]=other==null?default(NativeK23TargetProjectileRecord):new NativeK23TargetProjectileRecord{Active=B(other.active),Owner=other.owner,Type=other.type,RectX=other.getRect().X,RectY=other.getRect().Y,RectWidth=other.getRect().Width,RectHeight=other.getRect().Height,CenterX=other.Center.X,CenterY=other.Center.Y};}}
		if(before.Type==669){facts.Scalars.K23TownNpcCount=Main.maxNPCs;facts.TownNpcs=new NativeK23TownNpcRecord[Main.maxNPCs];for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];facts.TownNpcs[i]=npc==null?default(NativeK23TownNpcRecord):new NativeK23TownNpcRecord{Active=B(npc.active),TownNpc=B(npc.townNPC),RectX=npc.getRect().X,RectY=npc.getRect().Y,RectWidth=npc.getRect().Width,RectHeight=npc.getRect().Height};}}
		return facts;
	}

	/// The pump's context and its pointed buffers, compared with the capture. Pointer fields are compared through the buffers they
	/// name, so the pointer values themselves are not compared. Returns the names of the facts that differ.
	private static void VerifyKillFacts(KillFacts facts,NativeProjectileKillContext context,Projectile projectile,ref NativeProjectileRecord before)
	{
		List<string> differing=new List<string>();
		foreach(FieldInfo field in typeof(NativeProjectileKillContext).GetFields(BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic))
		{
			if(field.FieldType==typeof(IntPtr))continue;
			if(!Equals(field.GetValue(facts.Scalars),field.GetValue(context)))differing.Add(field.Name);
		}
		if(facts.Projectiles!=null)
		{
			NativeK23TargetProjectileRecord* p=(NativeK23TargetProjectileRecord*)context.K23TargetProjectiles;
			if(p==null)differing.Add("K23TargetProjectiles");else for(int i=0;i<facts.Projectiles.Length;i++)if(!p[i].Equals(facts.Projectiles[i])){differing.Add("K23TargetProjectiles[slot "+i+"]");break;}
		}
		if(facts.K23Npcs!=null)
		{
			NativeK23TargetNpcRecord* p=(NativeK23TargetNpcRecord*)context.K23TargetNpcs;
			if(p==null)differing.Add("K23TargetNpcs");else for(int i=0;i<facts.K23Npcs.Length;i++)if(!p[i].Equals(facts.K23Npcs[i])){differing.Add("K23TargetNpcs[slot "+i+"]");break;}
		}
		if(facts.TownNpcs!=null)
		{
			NativeK23TownNpcRecord* p=(NativeK23TownNpcRecord*)context.K23TownNpcs;
			if(p==null)differing.Add("K23TownNpcs");else for(int i=0;i<facts.TownNpcs.Length;i++)if(!p[i].Equals(facts.TownNpcs[i])){differing.Add("K23TownNpcs[slot "+i+"]");break;}
		}
		if(facts.Rainbow!=null)
		{
			NativeRainbowNpcRecord* p=(NativeRainbowNpcRecord*)context.RainbowNpcs;
			if(p==null)differing.Add("RainbowNpcs");else for(int i=0;i<facts.Rainbow.Length;i++)if(!p[i].Equals(facts.Rainbow[i])){differing.Add("RainbowNpcs[slot "+i+"]");break;}
		}
		if(differing.Count>0)LaboratoryGuard.ContextDiffers(projectile.type,differing);
	}

	/// Audit mode (PROJECTILE_CONTEXT_AUDIT=1): the facts a reference changes between the capture and its end. Printed, not failed.
	private static void AuditKillFacts(KillFacts facts,Projectile projectile,ref NativeProjectileRecord before)
	{
		KillFacts after=CaptureKillFacts(projectile,ref before);
		List<string> changed=new List<string>();
		foreach(FieldInfo field in typeof(NativeProjectileKillContext).GetFields(BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic))
		{
			if(field.FieldType==typeof(IntPtr))continue;
			if(!Equals(field.GetValue(facts.Scalars),field.GetValue(after.Scalars)))changed.Add(field.Name);
		}
		if(facts.Projectiles!=null)for(int i=0;i<facts.Projectiles.Length;i++)if(!facts.Projectiles[i].Equals(after.Projectiles[i])){changed.Add("K23TargetProjectiles");break;}
		if(facts.K23Npcs!=null)for(int i=0;i<facts.K23Npcs.Length;i++)if(!facts.K23Npcs[i].Equals(after.K23Npcs[i])){changed.Add("K23TargetNpcs");break;}
		if(facts.TownNpcs!=null)for(int i=0;i<facts.TownNpcs.Length;i++)if(!facts.TownNpcs[i].Equals(after.TownNpcs[i])){changed.Add("K23TownNpcs");break;}
		if(facts.Rainbow!=null)for(int i=0;i<facts.Rainbow.Length;i++)if(!facts.Rainbow[i].Equals(after.Rainbow[i])){changed.Add("RainbowNpcs");break;}
		if(changed.Count>0)Console.WriteLine("[CONTEXT-AUDIT] type="+projectile.type+" changed="+string.Join(",",changed));
	}

	// P23-LAB-004: the rainbow target's alpha as the reference left it. The guard restores Main.npc after the reference, which
	// would otherwise erase the write before the sweep reads it.
	private const int CrackedSeedBound=64;
	private static NPC KillTargetNpc;private static int KillTargetAlpha=-1;

	// P23-LAB-004: a read of the world after a kill, taken inside the guard's body so a restore cannot roll it back (the 587 template).
	private static Func<bool> KillObservation;private static bool KillObservedValue,KillObservedSet;
	private static bool ObserveKill(Func<bool> observe,Action kill)
	{
		KillObservation=observe;KillObservedSet=false;
		try{kill();}finally{KillObservation=null;}
		return KillObservedSet?KillObservedValue:observe();
	}

	private static void KillRun(Projectile projectile,KillReference reference)
	{
		if(!On){reference();return;}
		Ensure();NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux beforeAux=default,csharpAux=default,rustAux;
		Pack(projectile,ref before,ref beforeAux);
		NativeRainbowNpcRecord* rainbowNpcs=null;int rainbowNpcCount=0;if(before.Type==587){rainbowNpcCount=Main.maxNPCs;if(rainbowNpcCount>200){Fail(-1,"Kill type=587 NPC capacity "+rainbowNpcCount);if(Live)reference();return;}NativeRainbowNpcRecord* rainbowNpcStorage=stackalloc NativeRainbowNpcRecord[200];rainbowNpcs=rainbowNpcStorage;for(int i=0;i<rainbowNpcCount;i++){NPC npc=Main.npc[i];Rectangle rect=npc==null?default(Rectangle):npc.getRect();Color color=npc==null?default(Color):npc.color;rainbowNpcs[i]=new NativeRainbowNpcRecord{Active=(byte)(npc!=null&&npc.active?1:0),Type=npc==null?0:npc.type,RectX=rect.X,RectY=rect.Y,RectWidth=rect.Width,RectHeight=rect.Height,R=color.R,G=color.G,B=color.B,A=color.A};}}
		NativeK23TargetNpcRecord* k23TargetNpcs=null;int k23TargetNpcCount=0;if(before.Type==483){k23TargetNpcCount=Main.maxNPCs;if(k23TargetNpcCount>200){Fail(-1,"Kill type=483 NPC capacity "+k23TargetNpcCount);if(Live)reference();return;}NativeK23TargetNpcRecord* k23TargetNpcStorage=stackalloc NativeK23TargetNpcRecord[200];k23TargetNpcs=k23TargetNpcStorage;for(int i=0;i<k23TargetNpcCount;i++){NPC npc=Main.npc[i];k23TargetNpcs[i]=new NativeK23TargetNpcRecord{Active=B(npc!=null&&npc.active),Chaseable=B(npc!=null&&npc.chaseable),Friendly=B(npc!=null&&npc.friendly),Immortal=B(npc!=null&&npc.immortal),LifeMax=npc==null?0:npc.lifeMax,PositionX=npc==null?0f:npc.position.X,PositionY=npc==null?0f:npc.position.Y,Width=npc==null?0:npc.width,Height=npc==null?0:npc.height};}}
		int type80TileX=(int)before.PositionX/16,type80TileY=(int)before.PositionY/16;byte type80Present=0,type80Active=0,type80Is127=0;if(before.Type==80&&type80TileX>=0&&type80TileY>=0&&type80TileX<Main.maxTilesX&&type80TileY<Main.maxTilesY){Tile tile=Main.tile[type80TileX,type80TileY];if(tile!=null){type80Present=1;type80Active=(byte)(tile.active()?1:0);type80Is127=(byte)(tile.type==127?1:0);}}
		// P23-FINAL-C3: every projectile slot's owner, type, truncated rect and center, for the services 5 and 10 selections.
		NativeK23TargetProjectileRecord* k23TargetProjectiles=null;int k23TargetProjectileCount=0;if(before.Type==709||before.Type==442){k23TargetProjectileCount=1000;NativeK23TargetProjectileRecord* k23TargetProjectileStorage=stackalloc NativeK23TargetProjectileRecord[1000];k23TargetProjectiles=k23TargetProjectileStorage;for(int i=0;i<k23TargetProjectileCount;i++){Projectile other=Main.projectile[i];k23TargetProjectiles[i]=other==null?default(NativeK23TargetProjectileRecord):new NativeK23TargetProjectileRecord{Active=B(other.active),Owner=other.owner,Type=other.type,RectX=other.getRect().X,RectY=other.getRect().Y,RectWidth=other.getRect().Width,RectHeight=other.getRect().Height,CenterX=other.Center.X,CenterY=other.Center.Y};}}
		// P23-FINAL-C4: the pillar, the local player and the town NPCs, read before the reference runs. The reference mutates
		// the same statics, NPCs and buffs, so the decision is made from the state the source would have read.
		NativeK23ShieldRecord k23Shield=default;NativeK23LocalPlayerRecord k23LocalPlayer=default;NativeK23TownNpcRecord* k23TownNpcs=null;int k23TownNpcCount=0;
		if(before.Type==629){int shieldIndex=(int)projectile.ai[0];bool valid=shieldIndex>=0&&shieldIndex<Main.maxNPCs&&Main.npc[shieldIndex]!=null;NPC pillar=valid?Main.npc[shieldIndex]:null;k23Shield=new NativeK23ShieldRecord{Valid=B(valid),NpcIndex=shieldIndex,NpcType=pillar==null?0:pillar.type,Solar=NPC.ShieldStrengthTowerSolar,Vortex=NPC.ShieldStrengthTowerVortex,Nebula=NPC.ShieldStrengthTowerNebula,Stardust=NPC.ShieldStrengthTowerStardust,Max=NPC.ShieldStrengthTowerMax};}
		if(before.Type==669){int localIndex=Main.myPlayer;Player local=localIndex>=0&&localIndex<Main.player.Length?Main.player[localIndex]:null;bool localValid=local!=null;k23LocalPlayer=new NativeK23LocalPlayerRecord{Valid=B(localValid),Active=B(localValid&&local.active),Dead=B(localValid&&local.dead),RectX=localValid?local.getRect().X:0,RectY=localValid?local.getRect().Y:0,RectWidth=localValid?local.getRect().Width:0,RectHeight=localValid?local.getRect().Height:0};k23TownNpcCount=Main.maxNPCs;if(k23TownNpcCount>200){Fail(-1,"Kill type=669 NPC capacity "+k23TownNpcCount);if(Live)reference();return;}NativeK23TownNpcRecord* k23TownNpcStorage=stackalloc NativeK23TownNpcRecord[200];k23TownNpcs=k23TownNpcStorage;for(int i=0;i<k23TownNpcCount;i++){NPC npc=Main.npc[i];k23TownNpcs[i]=npc==null?default(NativeK23TownNpcRecord):new NativeK23TownNpcRecord{Active=B(npc.active),TownNpc=B(npc.townNPC),RectX=npc.getRect().X,RectY=npc.getRect().Y,RectWidth=npc.getRect().Width,RectHeight=npc.getRect().Height};}}
		AcornProbe acornProbe=before.Type==1088?ProbeAcorn(projectile):default(AcornProbe);bool live=Live;KillTape tape=null;
		// Built before the reference runs, so the pump reads the state a live Kill reads. A reference that changes a fact the pump
		// reads (the owner's mount ability, for one) would otherwise make shadow and live decide differently.
		NativeProjectileKillContext context=LaboratoryGuard.Leak=="context-after-reference"?default(NativeProjectileKillContext):MakeKillContext(ref before);
		bool detect=LaboratoryGuard.Enabled&&LaboratoryGuard.Active;KillFacts facts=detect?CaptureKillFacts(projectile,ref before):null;
		if(!live){tape=new KillTape();if(_killTapeStack==null)_killTapeStack=new Stack<KillTape>();_killTapeStack.Push(tape);try{reference();}finally{_killTapeStack.Pop();}Pack(projectile,ref csharp,ref csharpAux);}
		if(LaboratoryGuard.Leak=="context-after-reference")context=MakeKillContext(ref before);
		if(LaboratoryGuard.Leak=="c3-snapshot-after-reference"&&k23TargetProjectiles!=null)for(int i=0;i<k23TargetProjectileCount;i++){Projectile other=Main.projectile[i];k23TargetProjectiles[i]=other==null?default(NativeK23TargetProjectileRecord):new NativeK23TargetProjectileRecord{Active=B(other.active),Owner=other.owner,Type=other.type,RectX=other.getRect().X,RectY=other.getRect().Y,RectWidth=other.getRect().Width,RectHeight=other.getRect().Height,CenterX=other.Center.X,CenterY=other.Center.Y};}
		if(detect&&LaboratoryGuard.Audit&&live==false)AuditKillFacts(facts,projectile,ref before);
		context.RainbowNpcs=(IntPtr)rainbowNpcs;context.RainbowNpcCount=rainbowNpcCount;
		context.K23TargetNpcs=(IntPtr)k23TargetNpcs;context.K23TargetNpcCount=k23TargetNpcCount;
		context.K23TargetProjectiles=(IntPtr)k23TargetProjectiles;context.K23TargetProjectileCount=k23TargetProjectileCount;
		context.K23Shield=k23Shield;context.K23LocalPlayer=k23LocalPlayer;context.K23TownNpcs=(IntPtr)k23TownNpcs;context.K23TownNpcCount=k23TownNpcCount;
		context.Type80TileX=type80TileX;context.Type80TileY=type80TileY;context.Type80TilePresent=type80Present;context.Type80TileActive=type80Active;context.Type80TileIs127=type80Is127;
		if(facts!=null)VerifyKillFacts(facts,context,projectile,ref before);
		int status=trs_projectile_kill_begin(&before,&beforeAux,&context,out NativeProjectileKillState state,out NativeProjectileKillCommand command);_killCalls++;
		if(status==-10)
		{
			_killUnsupported++;
			if(live)reference();
			return;
		}
		if(status!=0){Fail(-1,"Kill begin status="+status+" type="+before.Type);if(live)reference();return;}
		int commands=0,k23Service3ShuffleCommands=0;
		while(command.Kind!=0&&commands++<512)
		{
			if(command.Kind==6)_killPlayerBuffCommands++;
			if(command.Kind==10)_killAchievementCommands++;
			if(command.Kind==11)_killWorldSpreadCommands++;
			if(command.Kind==12)_killLiquidRingCommands++;
			if(command.Kind==13)_killScarabDigCommands++;
			if(command.Kind==14)_killAcornProbeCommands++;
			if(command.Kind==15)_killAcornApplyCommands++;
			if(command.Kind==16)_killSpiderCommands++;
			if(command.Kind==17)_killBeamCommands++;
			if(command.Kind==18)_killBrokenMirrorCommands++;
			if(command.Kind==19)_killRngDiscardCommands++;
			if(command.Kind==9)_killExplodeTileCommands++;
			if(command.Kind==20)_killWiringCommands++;
			if(command.Kind==21)_killChildCommands++;
			if(command.Kind==22)_killRandomSpawnCommands++;
			if(command.Kind==23)_killRandomGroupCommands++;
			if(command.Kind==24)_killKeyedChildCommands++;
			if(command.Kind==25)_killNebulaGroupCommands++;
			if(command.Kind==26)_killRainbowSlimeCommands++;
			if(command.Kind==27)_killAi147ExplosionCommands++;
			if(command.Kind==28)_killType510BurstCommands++;
			if(command.Kind==29)_killWorldRandomizationCommands++;
			if(command.Kind==30)_killType385SpawnCommands++;
			if(command.Kind==31)_killProjectileNetUpdateCommands++;
			if(command.Kind==32)_killLegacyChildGroupCommands++;
			if(command.Kind==33)_killType99ItemDropCommands++;
			if(command.Kind==34)_killType1053PlaceLavaCommands++;
			if(command.Kind==35)_killGeodeDropCommands++;
			if(command.Kind==36)_killType1078RandomItemCommands++;
			if(command.Kind==37)_killType655SpawnCommands++;
			if(command.Kind==38)_killType723ItemDropCommands++;
			if(command.Kind==39)_killLegacyMagic91SpawnCommands++;
			if(command.Kind==40)_killType80KillTileCommands++;
			if(command.Kind==41)_killStaticImmunityResetCommands++;
			if(command.Kind==42)_killReturnedItemCommands++;
			if(command.Kind==43)_killComplexLegacySpawnCommands++;
			if(command.Kind==44)_killAreaBuffCommands++;
			if(command.Kind==45)_killWorldConvertCommands++;
			if(command.Kind==46)_killSpawnWebCommands++;
			if(command.Kind==47)_killLightningPrepareCommands++;
			if(command.Kind==48)_killLightningClearCommands++;
			if(command.Kind==49)_killLightningTreeCommands++;
			if(command.Kind==50)_killK23ServiceCommands++;
			if(command.Kind==51)_killSeraphCommands++;
			if(command.Kind==52)_killBobberCommands++;
			if(command.Kind==53)_killCrackedPresentationCommands++;
			if(command.Kind==54)_killCrackedProbeCommands++;
			if(command.Kind==55)_killCrackedTileCommands++;
			if(command.Kind==56)_killFallingProbeCommands++;
			if(command.Kind==57)_killFallingPlaceCommands++;
			if(command.Kind==58)_killFallingSlopeCommands++;
			if(command.Kind==59)_killFallingNetworkCommands++;
			if(command.Kind==60)_killFallingDropCommands++;
			if(command.Kind==61)_killHelperItemReturnCommands++;
			if(command.Kind==62)_killRainbowNpcColorCommands++;
			if(command.Kind==63)_killRainbowDustCommands++;
			if(command.Kind==64){_killK23RngCommands++;if(before.Type==483&&command.Ints[0]==0&&command.Ints[1]>1&&command.Ints[1]<=7)k23Service3ShuffleCommands++;}
			if(command.Kind==65)_killK23ExactSpawnCommands++;if(command.Kind==81){_killK23ExactSpawnCommands++;_killC5ExactSpawnAiCommands++;}if(command.Kind==77)_killC4PillarCommands++;if(command.Kind==78)_killC4MountAbilityCommands++;if(command.Kind==79)_killC4MountStopCommands++;if(command.Kind==80)_killC4NpcBuffCommands++;if(command.Kind==66)_killK23MutationCommands++;if(command.Kind==67||command.Kind==69)_killK23FieldCommands++;if(command.Kind==68)_killK23SoundCommands++;if(command.Kind==70)_killK23IndexedSpawnCommands++;
			NativeProjectileKillResult result;
			if(live){NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);result=ExecuteKillCommand(projectile,ref command);}
			else if(command.Kind==5)
			{
				if(tape==null||tape.DamageCursor>=tape.DamageRecords.Count){Fail(-1,"Kill damage tape exhausted type="+before.Type);return;}
				int i=tape.DamageCursor++;{NativeProjectileRecord plan50NativeRecord=state.Record;NativeProjectileAux plan50NativeAux=state.Aux;NativeProjectileRecord plan50Expected=tape.DamagePreRecords[i];NativeProjectileAux plan50ExpectedAux=tape.DamagePreAux[i];if(projectile==_censusKillTarget&&Environment.GetEnvironmentVariable("PROJECTILE_PLAN51_CONTROL")!="census-uncounted")_censusKillRunDamageCheckpoints++;if(!RecordEqual(ref plan50NativeRecord,ref plan50Expected)||!AuxEqual(ref plan50NativeAux,ref plan50ExpectedAux)){Fail(-1,"Kill damage checkpoint command=5 type="+before.Type+" recordByte="+FirstRecordDifference(ref plan50NativeRecord,ref plan50Expected)+" auxByte="+FirstAuxDifference(ref plan50NativeAux,ref plan50ExpectedAux));return;}}
				result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=tape.DamageRecords[i],Aux=tape.DamageAux[i]};
			}
			else if(command.Kind==6)
			{
				if(tape==null||tape.PlayerBuffCursor>=tape.PlayerBuffs.Count){Fail(-1,"Kill player-buff tape exhausted type="+before.Type);return;}PlayerBuffTapeEntry entry=tape.PlayerBuffs[tape.PlayerBuffCursor++];if(entry.Player!=command.Ints[0]||entry.Buff!=command.Ints[1]||entry.Time!=command.Ints[2]){Fail(-1,"Kill player-buff command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==7)
			{
				if(tape==null||tape.SelfHurtCursor>=tape.SelfHurtRecords.Count){Fail(-1,"Kill self-hurt tape exhausted type="+before.Type);return;}int i=tape.SelfHurtCursor++;{NativeProjectileRecord plan50SelfNative=state.Record;NativeProjectileAux plan50SelfNativeAux=state.Aux;NativeProjectileRecord plan50SelfExpected=tape.SelfHurtPreRecords[i];NativeProjectileAux plan50SelfExpectedAux=tape.SelfHurtPreAux[i];if(!RecordEqual(ref plan50SelfNative,ref plan50SelfExpected)||!AuxEqual(ref plan50SelfNativeAux,ref plan50SelfExpectedAux)){Fail(-1,"Kill self-hurt checkpoint command=7 type="+before.Type+" recordByte="+FirstRecordDifference(ref plan50SelfNative,ref plan50SelfExpected)+" auxByte="+FirstAuxDifference(ref plan50SelfNativeAux,ref plan50SelfExpectedAux));return;}}result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=tape.SelfHurtRecords[i],Aux=tape.SelfHurtAux[i]};
			}
			else if(command.Kind==10)
			{
				if(tape==null||tape.AchievementCursor>=tape.Achievements.Count||tape.Achievements[tape.AchievementCursor++]!=command.Ints[0]){Fail(-1,"Kill achievement command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==11)
			{
				if(tape==null||tape.WorldSpreadCursor>=tape.WorldSpreads.Count){Fail(-1,"Kill world-spread tape exhausted type="+before.Type);return;}WorldSpreadTapeEntry entry=tape.WorldSpreads[tape.WorldSpreadCursor++];if(entry.Variant!=command.Ints[0]||entry.X!=command.Ints[1]||entry.Y!=command.Ints[2]||entry.Radius!=command.Floats[0]){Fail(-1,"Kill world-spread command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==20)
			{
				if(tape==null||tape.WiringCursor>=tape.Wirings.Count){Fail(-1,"Kill wiring tape exhausted type="+before.Type);return;}WiringTapeEntry entry=tape.Wirings[tape.WiringCursor++];if(entry.StartX!=command.Ints[0]||entry.StartY!=command.Ints[1]||entry.EndX!=command.Ints[2]||entry.EndY!=command.Ints[3]||entry.Owner!=command.Ints[4]||entry.ToolMode!=command.Ints[5]||entry.Network!=command.Ints[6]){Fail(-1,"Kill wiring command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==21)
			{
				if(tape==null||tape.KillChildrenCursor>=tape.KillChildren.Count){Fail(-1,"Kill child-cleanup tape exhausted type="+before.Type);return;}KillChildrenTapeEntry entry=tape.KillChildren[tape.KillChildrenCursor++];if(entry.Owner!=command.Ints[0]||entry.Type!=command.Ints[1]){Fail(-1,"Kill child-cleanup command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==22)
			{
				if(tape==null||tape.RandomSpawnCursor>=tape.RandomSpawns.Count){Fail(-1,"Kill random-spawn tape exhausted type="+before.Type);return;}RandomSpawnTapeEntry entry=tape.RandomSpawns[tape.RandomSpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.KnockBack!=command.Floats[2]){Fail(-1,"Kill random-spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==23)
			{
				if(tape==null||tape.RandomCloudCursor>=tape.RandomClouds.Count){Fail(-1,"Kill random-cloud tape exhausted type="+before.Type);return;}RandomCloudTapeEntry entry=tape.RandomClouds[tape.RandomCloudCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.KnockBack!=command.Floats[2]||entry.Ai!=command.Floats[3]){Fail(-1,"Kill random-cloud command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==24)
			{
				if(tape==null||tape.KeyedChildCursor>=tape.KeyedChildren.Count){Fail(-1,"Kill keyed-child tape exhausted type="+before.Type);return;}KeyedChildTapeEntry entry=tape.KeyedChildren[tape.KeyedChildCursor++];if(entry.Type!=command.Ints[0]||entry.Key!=(uint)command.Ints[1]){Fail(-1,"Kill keyed-child command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==25)
			{
				if(tape==null||tape.NebulaSpawnCursor>=tape.NebulaSpawns.Count){Fail(-1,"Kill nebula-spawn tape exhausted type="+before.Type);return;}NebulaSpawnTapeEntry entry=tape.NebulaSpawns[tape.NebulaSpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.KnockBack!=command.Floats[2]){Fail(-1,"Kill nebula-spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==26)
			{
				if(tape==null||tape.RainbowSlimeCursor>=tape.RainbowSlimes.Count){Fail(-1,"Kill rainbow-slime tape exhausted type="+before.Type);return;}RainbowSlimeTapeEntry entry=tape.RainbowSlimes[tape.RainbowSlimeCursor++];if(entry.Width!=command.Ints[0]||entry.Height!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.OldVelocityX!=command.Floats[2]||entry.OldVelocityY!=command.Floats[3]||entry.Hue!=command.Floats[4]){Fail(-1,"Kill rainbow-slime command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==27)
			{
				if(tape==null||tape.Ai147ExplosionCursor>=tape.Ai147Explosions.Count){Fail(-1,"Kill AI147 explosion tape exhausted type="+before.Type);return;}Ai147ExplosionTapeEntry entry=tape.Ai147Explosions[tape.Ai147ExplosionCursor++];if(entry.Type!=command.Ints[0]||entry.Width!=command.Ints[1]||entry.Height!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.Ai!=command.Floats[2]){Fail(-1,"Kill AI147 explosion command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==28)
			{
				if(tape==null||tape.Type510BurstCursor>=tape.Type510Bursts.Count){Fail(-1,"Kill type-510 burst tape exhausted type="+before.Type);return;}Type510BurstTapeEntry entry=tape.Type510Bursts[tape.Type510BurstCursor++];if(entry.Damage!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.OldVelocityX!=command.Floats[2]||entry.OldVelocityY!=command.Floats[3]){Fail(-1,"Kill type-510 burst command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==29)
			{
				if(tape==null||tape.WorldRandomizationCursor>=tape.WorldRandomizations.Count){Fail(-1,"Kill world-randomization tape exhausted type="+before.Type);return;}WorldRandomizationTapeEntry entry=tape.WorldRandomizations[tape.WorldRandomizationCursor++];if(entry.Type!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill world-randomization command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==30)
			{
				if(tape==null||tape.Type385SpawnCursor>=tape.Type385Spawns.Count){Fail(-1,"Kill type-385 spawn tape exhausted type="+before.Type);return;}Type385SpawnTapeEntry entry=tape.Type385Spawns[tape.Type385SpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.VelocityX!=command.Floats[2]||entry.VelocityY!=command.Floats[3]||entry.KnockBack!=command.Floats[4]||entry.Ai0!=command.Floats[5]||entry.Ai1!=command.Floats[6]){Fail(-1,"Kill type-385 spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==31)
			{
				if(tape==null||tape.ProjectileNetUpdateCursor>=tape.ProjectileNetUpdates.Count||tape.ProjectileNetUpdates[tape.ProjectileNetUpdateCursor++]!=command.Ints[0]){Fail(-1,"Kill projectile net-update command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==32)
			{
				if(tape==null||tape.LegacyChildGroupCursor>=tape.LegacyChildGroups.Count){Fail(-1,"Kill legacy child-group tape exhausted type="+before.Type);return;}LegacyChildGroupTapeEntry entry=tape.LegacyChildGroups[tape.LegacyChildGroupCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.VelocityX!=command.Floats[2]||entry.VelocityY!=command.Floats[3]||entry.KnockBack!=command.Floats[4]||entry.Ai1!=command.Floats[5]){Fail(-1,"Kill legacy child-group command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==33)
			{
				if(tape==null||tape.Type99ItemDropCursor>=tape.Type99ItemDrops.Count){Fail(-1,"Kill type-99 item-drop tape exhausted type="+before.Type);return;}Type99ItemDropTapeEntry entry=tape.Type99ItemDrops[tape.Type99ItemDropCursor++];if(entry.Item!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill type-99 item-drop command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==34)
			{
				if(tape==null||tape.Type1053LavaCursor>=tape.Type1053Lava.Count){Fail(-1,"Kill type-1053 lava tape exhausted type="+before.Type);return;}Type1053LavaTapeEntry entry=tape.Type1053Lava[tape.Type1053LavaCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.LiquidType!=command.Ints[2]||entry.Amount!=command.Ints[3]){Fail(-1,"Kill type-1053 lava command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==35)
			{
				if(tape==null||tape.GeodeDropCursor>=tape.GeodeDrops.Count){Fail(-1,"Kill geode-drop tape exhausted type="+before.Type);return;}GeodeDropTapeEntry entry=tape.GeodeDrops[tape.GeodeDropCursor++];if(entry.Owner!=command.Ints[0]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill geode-drop command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==36)
			{
				if(tape==null||tape.Type1078RandomItemCursor>=tape.Type1078RandomItems.Count){Fail(-1,"Kill type-1078 random-item tape exhausted type="+before.Type);return;}Type1078RandomItemTapeEntry entry=tape.Type1078RandomItems[tape.Type1078RandomItemCursor++];if(entry.Owner!=command.Ints[0]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill type-1078 random-item command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==37)
			{
				if(tape==null||tape.Type655SpawnCursor>=tape.Type655Spawns.Count){Fail(-1,"Kill type-655 spawn tape exhausted type="+before.Type);return;}Type655SpawnTapeEntry entry=tape.Type655Spawns[tape.Type655SpawnCursor++];if(entry.Owner!=command.Ints[0]||entry.Wet!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill type-655 spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==38)
			{
				if(tape==null||tape.Type723ItemDropCursor>=tape.Type723ItemDrops.Count){Fail(-1,"Kill type-723 item-drop tape exhausted type="+before.Type);return;}Type723ItemDropTapeEntry entry=tape.Type723ItemDrops[tape.Type723ItemDropCursor++];if(entry.Item!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill type-723 item-drop command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==39)
			{
				if(tape==null||tape.LegacyMagic91SpawnCursor>=tape.LegacyMagic91Spawns.Count){Fail(-1,"Kill legacy-magic spawn tape exhausted type="+before.Type);return;}LegacyMagic91SpawnTapeEntry entry=tape.LegacyMagic91Spawns[tape.LegacyMagic91SpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.KnockBack!=command.Floats[2]||entry.Ai0!=command.Floats[3]||entry.VelocityX!=command.Floats[4]||entry.VelocityY!=command.Floats[5]){Fail(-1,"Kill legacy-magic spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==40)
			{
				if(command.Ints[0]!=type80TileX||command.Ints[1]!=type80TileY){Fail(-1,"Kill type-80 tile command mismatch");return;}Tile tile=Main.tile[type80TileX,type80TileY];if(tile!=null&&tile.active()){Fail(-1,"Kill type-80 C# reference did not kill tile");return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==41)
			{
				long expected=(long)((ulong)(uint)command.Ints[0]|((ulong)(uint)command.Ints[1]<<32));if(tape==null||tape.StaticImmunityResetCursor>=tape.StaticImmunityResets.Count||tape.StaticImmunityResets[tape.StaticImmunityResetCursor++]!=expected){Fail(-1,"Kill static-immunity reset command mismatch type="+before.Type+" expected="+expected);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==42)
			{
				if(tape==null||tape.ReturnedItemCursor>=tape.ReturnedItems.Count){Fail(-1,"Kill returned-item tape exhausted type="+before.Type);return;}ReturnedItemTapeEntry entry=tape.ReturnedItems[tape.ReturnedItemCursor++];if(entry.Item!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill returned-item command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==43)
			{
				if(tape==null||tape.ComplexLegacySpawnCursor>=tape.ComplexLegacySpawns.Count){Fail(-1,"Kill complex legacy spawn tape exhausted type="+before.Type);return;}ComplexLegacySpawnTapeEntry entry=tape.ComplexLegacySpawns[tape.ComplexLegacySpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.OldVelocityX!=command.Floats[2]||entry.OldVelocityY!=command.Floats[3]||entry.KnockBack!=command.Floats[4]){Fail(-1,"Kill complex legacy spawn command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==44)
			{
				if(tape==null||tape.AreaBuffCursor>=tape.AreaBuffs.Count){Fail(-1,"Kill area-buff tape exhausted type="+before.Type);return;}AreaBuffTapeEntry entry=tape.AreaBuffs[tape.AreaBuffCursor++];if(entry.Buff!=command.Ints[0]||entry.Time!=command.Ints[1]||entry.Owner!=command.Ints[2]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.Radius!=command.Floats[2]){Fail(-1,"Kill area-buff command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==45)
			{
				if(tape==null||tape.WorldConvertCursor>=tape.WorldConverts.Count){Fail(-1,"Kill world-convert tape exhausted type="+before.Type);return;}WorldConvertTapeEntry entry=tape.WorldConverts[tape.WorldConvertCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Conversion!=command.Ints[2]||entry.Size!=command.Ints[3]){Fail(-1,"Kill world-convert command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==46)
			{
				if(tape==null||tape.SpawnWebsCursor>=tape.SpawnWebs.Count){Fail(-1,"Kill spawn-web tape exhausted type="+before.Type);return;}SpawnWebsTapeEntry entry=tape.SpawnWebs[tape.SpawnWebsCursor++];if(entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill spawn-web command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==47)
			{
				if(tape==null||tape.LightningPrepareCursor>=tape.LightningPrepares.Count){Fail(-1,"Kill lightning-prepare tape exhausted type="+before.Type);return;}LightningPrepareTapeEntry entry=tape.LightningPrepares[tape.LightningPrepareCursor++];{NativeProjectileRecord plan50LightNative=state.Record;NativeProjectileAux plan50LightNativeAux=state.Aux;if(!RecordEqual(ref plan50LightNative,ref entry.PreRecord)||!AuxEqual(ref plan50LightNativeAux,ref entry.PreAux)){Fail(-1,"Kill lightning checkpoint command=47 type="+before.Type+" recordByte="+FirstRecordDifference(ref plan50LightNative,ref entry.PreRecord)+" auxByte="+FirstAuxDifference(ref plan50LightNativeAux,ref entry.PreAux));return;}}if(entry.Type!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.Seed!=command.Floats[0]){Fail(-1,"Kill lightning-prepare command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=entry.Record,Aux=entry.Aux};result.Ints[0]=entry.TreeTop;
			}
			else if(command.Kind==48)
			{
				if(tape==null||tape.LightningClearCursor>=tape.LightningClears.Count||tape.LightningClears[tape.LightningClearCursor++]!=command.Ints[0]){Fail(-1,"Kill lightning-clear command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==49)
			{
				if(tape==null||tape.LightningTreeCursor>=tape.LightningTrees.Count){Fail(-1,"Kill lightning-tree tape exhausted type="+before.Type);return;}LightningTreeTapeEntry entry=tape.LightningTrees[tape.LightningTreeCursor++];if(entry.Damage!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill lightning-tree command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==50)
			{
				if(tape==null||tape.K23ServiceCursor>=tape.K23Services.Count){Fail(-1,"Kill K02/K03 service tape exhausted type="+before.Type);return;}K23ServiceTapeEntry entry=tape.K23Services[tape.K23ServiceCursor++];if(entry.Service!=command.Ints[0]||entry.Argument!=command.Ints[1]){Fail(-1,"Kill K02/K03 service command mismatch type="+before.Type+" service="+command.Ints[0]+"/"+entry.Service);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==64)
			{
				if(tape==null||tape.K23RngCursor>=tape.K23Rng.Count){Fail(-1,"Kill K23 RNG tape exhausted type="+before.Type);return;}K23RngTapeEntry entry=tape.K23Rng[tape.K23RngCursor++];if(entry.Min!=command.Ints[0]||entry.Max!=command.Ints[1]){Fail(-1,"Kill K23 RNG request mismatch type="+before.Type+" range="+command.Ints[0]+".."+command.Ints[1]);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.Value;if(Environment.GetEnvironmentVariable("PROJECTILE_LAB_TRACE")=="1")Console.WriteLine("[PROJECTILE-K23-RNG] shadow type="+before.Type+" range="+entry.Min+".."+entry.Max+" value="+entry.Value);
			}
			else if(command.Kind==65)
			{
				if(tape==null||tape.K23ExactSpawnCursor>=tape.K23ExactSpawns.Count){Fail(-1,"Kill K23 exact-spawn tape exhausted type="+before.Type);return;}K23ExactSpawnTapeEntry entry=tape.K23ExactSpawns[tape.K23ExactSpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||!SameFloat(entry.X,command.Floats[0])||!SameFloat(entry.Y,command.Floats[1])||!SameFloat(entry.VelocityX,command.Floats[2])||!SameFloat(entry.VelocityY,command.Floats[3])||!SameFloat(entry.KnockBack,command.Floats[4])){Fail(-1,"Kill K23 exact-spawn mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==66)
			{
				if(tape==null||tape.K23MutationCursor>=tape.K23Mutations.Count){Fail(-1,"Kill K23 mutation tape exhausted type="+before.Type);return;}K23MutationTapeEntry entry=tape.K23Mutations[tape.K23MutationCursor++];if(entry.Index!=command.Ints[0]||!SameFloat(entry.VelocityX,command.Floats[0])||!SameFloat(entry.VelocityY,command.Floats[1])){Fail(-1,"Kill K23 mutation command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==67||command.Kind==69)
			{
				if(tape==null||tape.K23FieldCursor>=tape.K23Fields.Count){Fail(-1,"Kill K23 field tape exhausted type="+before.Type);return;}K23FieldTapeEntry entry=tape.K23Fields[tape.K23FieldCursor++];if(entry.Field!=(command.Kind==67?0:1)||entry.Index!=command.Ints[0]||entry.Value!=command.Ints[1]){Fail(-1,"Kill K23 field command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==68)
			{
				if(tape==null||tape.K23SoundCursor>=tape.K23Sounds.Count){Fail(-1,"Kill K23 sound tape exhausted type="+before.Type);return;}K23SoundTapeEntry entry=tape.K23Sounds[tape.K23SoundCursor++];if(!SameFloat(entry.X,command.Floats[0])||!SameFloat(entry.Y,command.Floats[1])){Fail(-1,"Kill K23 sound command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.Bits;
			}
			else if(command.Kind==70)
			{
				if(tape==null||tape.K23ExactSpawnCursor>=tape.K23ExactSpawns.Count){Fail(-1,"Kill K23 exact-spawn tape exhausted type="+before.Type);return;}K23ExactSpawnTapeEntry entry=tape.K23ExactSpawns[tape.K23ExactSpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||!SameFloat(entry.X,command.Floats[0])||!SameFloat(entry.Y,command.Floats[1])||!SameFloat(entry.VelocityX,command.Floats[2])||!SameFloat(entry.VelocityY,command.Floats[3])||!SameFloat(entry.KnockBack,command.Floats[4])){Fail(-1,"Kill K23 indexed-spawn mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.Index;
			}
			else if(command.Kind==77)
			{
				if(tape==null||tape.K23PillarCursor>=tape.K23Pillars.Count){Fail(-1,"Kill K23 pillar tape exhausted type="+before.Type);return;}K23PillarTapeEntry entry=tape.K23Pillars[tape.K23PillarCursor++];if(entry.Index!=command.Ints[0]||entry.Slot!=command.Ints[1]||entry.Value!=command.Ints[2]||entry.Ai3!=command.Ints[3]){Fail(-1,"Kill K23 pillar command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==78||command.Kind==79)
			{
				if(tape==null||tape.K23MountCursor>=tape.K23Mounts.Count){Fail(-1,"Kill K23 mount tape exhausted type="+before.Type);return;}K23MountTapeEntry entry=tape.K23Mounts[tape.K23MountCursor++];if(entry.Kind!=(command.Kind==78?0:1)||entry.Owner!=command.Ints[0]||(command.Kind==78&&(!SameFloat(entry.X,command.Floats[0])||!SameFloat(entry.Y,command.Floats[1])))){Fail(-1,"Kill K23 mount command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==80)
			{
				if(tape==null||tape.K23NpcBuffCursor>=tape.K23NpcBuffs.Count){Fail(-1,"Kill K23 NPC buff tape exhausted type="+before.Type);return;}K23NpcBuffTapeEntry entry=tape.K23NpcBuffs[tape.K23NpcBuffCursor++];if(entry.Index!=command.Ints[0]||entry.Buff!=command.Ints[1]||entry.Time!=command.Ints[2]){Fail(-1,"Kill K23 NPC buff command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==81)
			{
				if(tape==null||tape.K23ExactSpawnCursor>=tape.K23ExactSpawns.Count){Fail(-1,"Kill C5 exact-spawn-ai tape exhausted type="+before.Type);return;}K23ExactSpawnTapeEntry entry=tape.K23ExactSpawns[tape.K23ExactSpawnCursor++];if(entry.Type!=command.Ints[0]||entry.Damage!=command.Ints[1]||entry.Owner!=command.Ints[2]||!SameFloat(entry.X,command.Floats[0])||!SameFloat(entry.Y,command.Floats[1])||!SameFloat(entry.VelocityX,command.Floats[2])||!SameFloat(entry.VelocityY,command.Floats[3])||!SameFloat(entry.KnockBack,command.Floats[4])||!SameFloat(entry.Ai0,command.Floats[5])||!SameFloat(entry.Ai1,command.Floats[6])){Fail(-1,"Kill C5 exact-spawn-ai mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==51)
			{
				if(tape==null||tape.SeraphCursor>=tape.SeraphDeaths.Count){Fail(-1,"Kill Seraph tape exhausted type="+before.Type);return;}SeraphTapeEntry entry=tape.SeraphDeaths[tape.SeraphCursor++];if(entry.Owner!=command.Ints[0]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill Seraph command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==52)
			{
				if(tape==null||tape.BobberCursor>=tape.BobberRewards.Count){Fail(-1,"Kill bobber tape exhausted type="+before.Type);return;}BobberTapeEntry entry=tape.BobberRewards[tape.BobberCursor++];if(entry.Owner!=command.Ints[0]||entry.Item!=command.Ints[1]){Fail(-1,"Kill bobber command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==53)
			{
				if(tape==null||tape.CrackedPresentationCursor>=tape.CrackedPresentations.Count){Fail(-1,"Kill cracked presentation tape exhausted type="+before.Type);return;}CrackedPresentationTapeEntry entry=tape.CrackedPresentations[tape.CrackedPresentationCursor++];if(entry.Type!=command.Ints[0]||entry.Dust!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill cracked presentation mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==54)
			{
				if(tape==null||tape.CrackedProbeCursor>=tape.CrackedProbes.Count){Fail(-1,"Kill cracked probe tape exhausted type="+before.Type);return;}CrackedProbeTapeEntry entry=tape.CrackedProbes[tape.CrackedProbeCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Owner!=command.Ints[2]){Fail(-1,"Kill cracked probe mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.Eligible;result.Ints[1]=entry.Draw;result.Ints[2]=entry.Result;
			}
			else if(command.Kind==55)
			{
				if(tape==null||tape.CrackedTileCursor>=tape.CrackedTiles.Count){Fail(-1,"Kill cracked tile tape exhausted type="+before.Type);return;}CrackedTileTapeEntry entry=tape.CrackedTiles[tape.CrackedTileCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Network!=command.Ints[2]){Fail(-1,"Kill cracked tile mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==56)
			{
				if(tape==null||tape.FallingProbeCursor>=tape.FallingProbes.Count){Fail(-1,"Kill falling probe tape exhausted type="+before.Type);return;}FallingProbeTapeEntry entry=tape.FallingProbes[tape.FallingProbeCursor++];if(entry.RawX!=command.Ints[0]||entry.RawY!=command.Ints[1]||entry.Type!=command.Ints[2]){Fail(-1,"Kill falling probe mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.X;result.Ints[1]=entry.Y;result.Ints[2]=entry.Flags;
			}
			else if(command.Kind==57)
			{
				if(tape==null||tape.FallingPlaceCursor>=tape.FallingPlaces.Count){Fail(-1,"Kill falling place tape exhausted type="+before.Type);return;}FallingPlaceTapeEntry entry=tape.FallingPlaces[tape.FallingPlaceCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Tile!=command.Ints[2]){Fail(-1,"Kill falling place mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};result.Ints[0]=entry.Placed;result.Ints[1]=entry.Active;result.Ints[2]=entry.ActualType;result.Ints[3]=entry.BelowShape;
			}
			else if(command.Kind==58)
			{
				if(tape==null||tape.FallingSlopeCursor>=tape.FallingSlopes.Count){Fail(-1,"Kill falling slope tape exhausted type="+before.Type);return;}FallingSlopeTapeEntry entry=tape.FallingSlopes[tape.FallingSlopeCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Network!=command.Ints[2]){Fail(-1,"Kill falling slope mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==59)
			{
				if(tape==null||tape.FallingNetworkCursor>=tape.FallingNetworks.Count){Fail(-1,"Kill falling network tape exhausted type="+before.Type);return;}FallingNetworkTapeEntry entry=tape.FallingNetworks[tape.FallingNetworkCursor++];if(entry.X!=command.Ints[0]||entry.Y!=command.Ints[1]||entry.Tile!=command.Ints[2]){Fail(-1,"Kill falling network mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==60)
			{
				if(tape==null||tape.FallingDropCursor>=tape.FallingDrops.Count){Fail(-1,"Kill falling drop tape exhausted type="+before.Type);return;}FallingDropTapeEntry entry=tape.FallingDrops[tape.FallingDropCursor++];if(entry.Item!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill falling drop mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==61)
			{
				if(tape==null||tape.HelperItemReturnCursor>=tape.HelperItemReturns.Count){Fail(-1,"Kill helper item-return tape exhausted type="+before.Type);return;}HelperItemReturnTapeEntry entry=tape.HelperItemReturns[tape.HelperItemReturnCursor++];if(entry.Item!=command.Ints[0]||entry.Stack!=command.Ints[1]||entry.Ownership!=command.Ints[2]||entry.Owner!=command.Ints[3]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]){Fail(-1,"Kill helper item-return mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==62)
			{
				if(tape==null||tape.RainbowNpcColorCursor>=tape.RainbowNpcColors.Count){Fail(-1,"Kill rainbow NPC-colour tape exhausted type="+before.Type);return;}RainbowNpcColorTapeEntry entry=tape.RainbowNpcColors[tape.RainbowNpcColorCursor++];if(entry.Index!=command.Ints[0]||entry.R!=command.Ints[1]||entry.G!=command.Ints[2]||entry.B!=command.Ints[3]||entry.A!=command.Ints[4]){Fail(-1,"Kill rainbow NPC-colour mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==63)
			{
				if(tape==null||tape.RainbowSlimeCursor>=tape.RainbowSlimes.Count){Fail(-1,"Kill rainbow dust tape exhausted type="+before.Type);return;}RainbowSlimeTapeEntry entry=tape.RainbowSlimes[tape.RainbowSlimeCursor++];if(entry.Width!=command.Ints[0]||entry.Height!=command.Ints[1]||entry.X!=command.Floats[0]||entry.Y!=command.Floats[1]||entry.OldVelocityX!=command.Floats[2]||entry.OldVelocityY!=command.Floats[3]||entry.Hue!=command.Floats[4]){Fail(-1,"Kill rainbow dust command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==14)
			{
				result=new NativeProjectileKillResult{Status=0};result.Ints[0]=acornProbe.CanPlant;result.Ints[1]=acornProbe.X;result.Ints[2]=acornProbe.Y;
			}
			else result=new NativeProjectileKillResult{Status=0};
			status=trs_projectile_kill_resume(&state,&context,&result,out command);
			if(status!=0){Fail(-1,"Kill resume status="+status+" type="+before.Type+" command="+command.Kind);return;}
		}
		if(command.Kind!=0){Fail(-1,"Kill command pump exceeded bound type="+before.Type);return;}
		if(before.Type==629)_killC4Service1Calls++;if(before.Type==453)_killC4Service6Calls++;if(before.Type==441)_killC4Service7Calls++;if(before.Type==669)_killC4Service11Calls++;if(before.Type==444)_killC5Service8Calls++;if(before.Type==639)_killC5Service9Calls++;if(before.Type==709)_killK23Service5Calls++;if(before.Type==442)_killK23Service10Calls++;if(before.Type==483){_killK23Service3Calls++;_killK23Service3ShuffleCommands+=k23Service3ShuffleCommands;if(k23Service3ShuffleCommands>0)_killK23Service3TargetedCalls++;}
		if(!live&&tape!=null&&(tape.DamageCursor!=tape.DamageRecords.Count||tape.SelfHurtCursor!=tape.SelfHurtRecords.Count||tape.PlayerBuffCursor!=tape.PlayerBuffs.Count||tape.AchievementCursor!=tape.Achievements.Count||tape.WorldSpreadCursor!=tape.WorldSpreads.Count||tape.WiringCursor!=tape.Wirings.Count||tape.KillChildrenCursor!=tape.KillChildren.Count||tape.RandomSpawnCursor!=tape.RandomSpawns.Count||tape.RandomCloudCursor!=tape.RandomClouds.Count||tape.KeyedChildCursor!=tape.KeyedChildren.Count||tape.NebulaSpawnCursor!=tape.NebulaSpawns.Count||tape.RainbowSlimeCursor!=tape.RainbowSlimes.Count||tape.Ai147ExplosionCursor!=tape.Ai147Explosions.Count||tape.Type510BurstCursor!=tape.Type510Bursts.Count||tape.WorldRandomizationCursor!=tape.WorldRandomizations.Count||tape.Type385SpawnCursor!=tape.Type385Spawns.Count||tape.ProjectileNetUpdateCursor!=tape.ProjectileNetUpdates.Count||tape.LegacyChildGroupCursor!=tape.LegacyChildGroups.Count||tape.Type99ItemDropCursor!=tape.Type99ItemDrops.Count||tape.Type1053LavaCursor!=tape.Type1053Lava.Count||tape.GeodeDropCursor!=tape.GeodeDrops.Count)){Fail(-1,"Kill command tape not fully consumed type="+before.Type+" damage="+tape.DamageCursor+"/"+tape.DamageRecords.Count+" selfHurt="+tape.SelfHurtCursor+"/"+tape.SelfHurtRecords.Count+" buffs="+tape.PlayerBuffCursor+"/"+tape.PlayerBuffs.Count+" achievements="+tape.AchievementCursor+"/"+tape.Achievements.Count+" worldSpreads="+tape.WorldSpreadCursor+"/"+tape.WorldSpreads.Count+" wirings="+tape.WiringCursor+"/"+tape.Wirings.Count+" childCleanups="+tape.KillChildrenCursor+"/"+tape.KillChildren.Count+" randomSpawns="+tape.RandomSpawnCursor+"/"+tape.RandomSpawns.Count+" randomClouds="+tape.RandomCloudCursor+"/"+tape.RandomClouds.Count+" keyedChildren="+tape.KeyedChildCursor+"/"+tape.KeyedChildren.Count+" nebulaSpawns="+tape.NebulaSpawnCursor+"/"+tape.NebulaSpawns.Count+" rainbowSlimes="+tape.RainbowSlimeCursor+"/"+tape.RainbowSlimes.Count+" ai147Explosions="+tape.Ai147ExplosionCursor+"/"+tape.Ai147Explosions.Count+" type510Bursts="+tape.Type510BurstCursor+"/"+tape.Type510Bursts.Count+" worldRandomizations="+tape.WorldRandomizationCursor+"/"+tape.WorldRandomizations.Count+" type385Spawns="+tape.Type385SpawnCursor+"/"+tape.Type385Spawns.Count+" projectileNetUpdates="+tape.ProjectileNetUpdateCursor+"/"+tape.ProjectileNetUpdates.Count+" legacyChildGroups="+tape.LegacyChildGroupCursor+"/"+tape.LegacyChildGroups.Count+" type99ItemDrops="+tape.Type99ItemDropCursor+"/"+tape.Type99ItemDrops.Count+" type1053Lava="+tape.Type1053LavaCursor+"/"+tape.Type1053Lava.Count+" geodeDrops="+tape.GeodeDropCursor+"/"+tape.GeodeDrops.Count);return;}
		status=trs_projectile_kill_commit(&state,out rust,out rustAux);
		if(status!=0){Fail(-1,"Kill commit status="+status+" type="+before.Type);return;}
		if(!live&&tape!=null&&tape.Type1078RandomItemCursor!=tape.Type1078RandomItems.Count){Fail(-1,"Kill type-1078 random-item tape not fully consumed type="+before.Type+" randomItems="+tape.Type1078RandomItemCursor+"/"+tape.Type1078RandomItems.Count);return;}
		if(!live&&tape!=null&&tape.Type655SpawnCursor!=tape.Type655Spawns.Count){Fail(-1,"Kill type-655 spawn tape not fully consumed type="+before.Type+" spawns="+tape.Type655SpawnCursor+"/"+tape.Type655Spawns.Count);return;}
		if(!live&&tape!=null&&tape.Type723ItemDropCursor!=tape.Type723ItemDrops.Count){Fail(-1,"Kill type-723 item-drop tape not fully consumed type="+before.Type+" drops="+tape.Type723ItemDropCursor+"/"+tape.Type723ItemDrops.Count);return;}
		if(!live&&tape!=null&&tape.LegacyMagic91SpawnCursor!=tape.LegacyMagic91Spawns.Count){Fail(-1,"Kill legacy-magic spawn tape not fully consumed type="+before.Type+" spawns="+tape.LegacyMagic91SpawnCursor+"/"+tape.LegacyMagic91Spawns.Count);return;}
		if(!live&&tape!=null&&tape.StaticImmunityResetCursor!=tape.StaticImmunityResets.Count){Fail(-1,"Kill static-immunity reset tape not fully consumed type="+before.Type+" resets="+tape.StaticImmunityResetCursor+"/"+tape.StaticImmunityResets.Count);return;}
		if(!live&&tape!=null&&tape.ReturnedItemCursor!=tape.ReturnedItems.Count){Fail(-1,"Kill returned-item tape not fully consumed type="+before.Type+" items="+tape.ReturnedItemCursor+"/"+tape.ReturnedItems.Count);return;}
		if(!live&&tape!=null&&tape.ComplexLegacySpawnCursor!=tape.ComplexLegacySpawns.Count){Fail(-1,"Kill complex legacy spawn tape not fully consumed type="+before.Type+" spawns="+tape.ComplexLegacySpawnCursor+"/"+tape.ComplexLegacySpawns.Count);return;}
		if(!live&&tape!=null&&tape.AreaBuffCursor!=tape.AreaBuffs.Count){Fail(-1,"Kill area-buff tape not fully consumed type="+before.Type+" buffs="+tape.AreaBuffCursor+"/"+tape.AreaBuffs.Count);return;}
		if(!live&&tape!=null&&tape.WorldConvertCursor!=tape.WorldConverts.Count){Fail(-1,"Kill world-convert tape not fully consumed type="+before.Type+" conversions="+tape.WorldConvertCursor+"/"+tape.WorldConverts.Count);return;}
		if(!live&&tape!=null&&tape.SpawnWebsCursor!=tape.SpawnWebs.Count){Fail(-1,"Kill spawn-web tape not fully consumed type="+before.Type+" webs="+tape.SpawnWebsCursor+"/"+tape.SpawnWebs.Count);return;}
		if(!live&&tape!=null&&tape.LightningPrepareCursor!=tape.LightningPrepares.Count){Fail(-1,"Kill lightning-prepare tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.LightningClearCursor!=tape.LightningClears.Count){Fail(-1,"Kill lightning-clear tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.LightningTreeCursor!=tape.LightningTrees.Count){Fail(-1,"Kill lightning-tree tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.K23ServiceCursor!=tape.K23Services.Count){Fail(-1,"Kill K02/K03 service tape not fully consumed type="+before.Type+" services="+tape.K23ServiceCursor+"/"+tape.K23Services.Count);return;}
		if(!live&&tape!=null&&tape.K23RngCursor!=tape.K23Rng.Count){Fail(-1,"Kill K23 RNG tape not fully consumed type="+before.Type+" draws="+tape.K23RngCursor+"/"+tape.K23Rng.Count);return;}
		if(!live&&tape!=null&&tape.K23PillarCursor!=tape.K23Pillars.Count){Fail(-1,"Kill K23 pillar tape not fully consumed type="+before.Type);return;}if(!live&&tape!=null&&tape.K23MountCursor!=tape.K23Mounts.Count){Fail(-1,"Kill K23 mount tape not fully consumed type="+before.Type);return;}if(!live&&tape!=null&&tape.K23NpcBuffCursor!=tape.K23NpcBuffs.Count){Fail(-1,"Kill K23 NPC buff tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.K23MutationCursor!=tape.K23Mutations.Count){Fail(-1,"Kill K23 mutation tape not fully consumed type="+before.Type);return;}if(!live&&tape!=null&&tape.K23FieldCursor!=tape.K23Fields.Count){Fail(-1,"Kill K23 field tape not fully consumed type="+before.Type);return;}if(!live&&tape!=null&&tape.K23SoundCursor!=tape.K23Sounds.Count){Fail(-1,"Kill K23 sound tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.K23ExactSpawnCursor!=tape.K23ExactSpawns.Count){Fail(-1,"Kill K23 exact-spawn tape not fully consumed type="+before.Type+" spawns="+tape.K23ExactSpawnCursor+"/"+tape.K23ExactSpawns.Count);return;}
		if(!live&&tape!=null&&tape.SeraphCursor!=tape.SeraphDeaths.Count){Fail(-1,"Kill Seraph tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.BobberCursor!=tape.BobberRewards.Count){Fail(-1,"Kill bobber tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&(tape.CrackedPresentationCursor!=tape.CrackedPresentations.Count||tape.CrackedProbeCursor!=tape.CrackedProbes.Count||tape.CrackedTileCursor!=tape.CrackedTiles.Count)){Fail(-1,"Kill cracked tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&(tape.FallingProbeCursor!=tape.FallingProbes.Count||tape.FallingPlaceCursor!=tape.FallingPlaces.Count||tape.FallingSlopeCursor!=tape.FallingSlopes.Count||tape.FallingNetworkCursor!=tape.FallingNetworks.Count||tape.FallingDropCursor!=tape.FallingDrops.Count)){Fail(-1,"Kill falling-tile tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.HelperItemReturnCursor!=tape.HelperItemReturns.Count){Fail(-1,"Kill helper item-return tape not fully consumed type="+before.Type);return;}
		if(!live&&tape!=null&&tape.RainbowNpcColorCursor!=tape.RainbowNpcColors.Count){Fail(-1,"Kill rainbow NPC-colour tape not fully consumed type="+before.Type);return;}
		if(live){Apply(projectile,ref rust,ref rustAux);if(before.Type>=0)ComparedKillTypes.Add(before.Type);}
		else if(!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux))Fail(-1,"Kill type="+before.Type+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux));
		else if(before.Type>=0)ComparedKillTypes.Add(before.Type);
	}

	internal static void ReferenceDamage(Projectile projectile,DamageReference reference)
	{
		if(_killPresentationOnly)return;
		bool plan50Tape=_killTapeStack!=null&&_killTapeStack.Count!=0;NativeProjectileRecord plan50Pre=default;NativeProjectileAux plan50PreAux=default;if(plan50Tape)Pack(projectile,ref plan50Pre,ref plan50PreAux);
		reference();if(_killTapeStack==null||_killTapeStack.Count==0)return;KillTape tape=_killTapeStack.Peek();tape.DamagePreRecords.Add(plan50Pre);tape.DamagePreAux.Add(plan50PreAux);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);tape.DamageRecords.Add(record);tape.DamageAux.Add(aux);
	}

	internal static void ReferenceResetStaticImmunity(Projectile projectile,long expectedTime)
	{
		projectile.ResetStaticImmunityMatching(expectedTime);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().StaticImmunityResets.Add(expectedTime);
	}

	internal static void ReferenceReturnedItem(Projectile projectile,int item)
	{
		Vector2 center=projectile.Center;Item.RequestNewItem(projectile.GetItemSource_DropAsItem(),center,item);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().ReturnedItems.Add(new ReturnedItemTapeEntry{Item=item,Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceSelfHurt(Projectile projectile,SelfHurtReference reference)
	{
		bool plan50SelfTape=_killTapeStack!=null&&_killTapeStack.Count!=0;NativeProjectileRecord plan50SelfPre=default;NativeProjectileAux plan50SelfPreAux=default;if(plan50SelfTape)Pack(projectile,ref plan50SelfPre,ref plan50SelfPreAux);
		reference();if(_killTapeStack==null||_killTapeStack.Count==0)return;KillTape tape=_killTapeStack.Peek();tape.SelfHurtPreRecords.Add(plan50SelfPre);tape.SelfHurtPreAux.Add(plan50SelfPreAux);NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);tape.SelfHurtRecords.Add(record);tape.SelfHurtAux.Add(aux);
	}

	internal static void ReferencePlayerBuff(Player player,int buff,int time)
	{
		if(_killPresentationOnly)return;
		player.AddBuff(buff,time);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().PlayerBuffs.Add(new PlayerBuffTapeEntry{Player=player.whoAmI,Buff=buff,Time=time});
	}

	internal static void ReferenceK23Service(Projectile projectile,int service,int argument)
	{
		if(_killPresentationOnly)return;
		if(service==2)
		{
			Vector2 velocity=new Vector2(ReferenceK23Next(-100,101),ReferenceK23Next(-100,101));velocity.Normalize();velocity*=0.3f;
			ReferenceK23ExactSpawn(projectile,projectile.Center.X,projectile.Center.Y,velocity.X,velocity.Y,ReferenceK23Next(569,572),projectile.damage,0f,projectile.owner);
			return;
		}
		if(service==4)
		{
			int count=ReferenceK23Next(3,6);for(int i=0;i<count;i++){Vector2 velocity=new Vector2(ReferenceK23Next(-100,101),ReferenceK23Next(-100,101));while(velocity.X==0f&&velocity.Y==0f)velocity=new Vector2(ReferenceK23Next(-100,101),ReferenceK23Next(-100,101));velocity.Normalize();velocity*=(float)ReferenceK23Next(70,101)*0.1f;ReferenceK23ExactSpawn(projectile,projectile.oldPosition.X+(float)(projectile.width/2),projectile.oldPosition.Y+(float)(projectile.height/2),velocity.X,velocity.Y,522,(int)((double)projectile.damage*0.8),projectile.knockBack*0.8f,projectile.owner);}
			return;
		}
		if(service==3)
		{
			int spawnCount=ReferenceK23Next(4,8);int[] targets=new int[spawnCount];int targetCount=0;
			for(int i=0;i<Main.maxNPCs;i++)
			{
				NPC npc=Main.npc[i];if(!npc.CanBeChasedBy(projectile,ignoreDontTakeDamage:true))continue;
				float distance=projectile.Distance(npc.Center);if(!(distance>2000f)&&Collision.CanHitLine(projectile.position,projectile.width,projectile.height,npc.position,npc.width,npc.height)){targets[targetCount++]=i;if(targetCount==spawnCount)break;}
			}
			if(targetCount>1)for(int i=0;i<100;i++)
			{
				int first=ReferenceK23Next(0,targetCount),second;for(second=first;second==first;second=ReferenceK23Next(0,targetCount)){}
				int swap=targets[first];targets[first]=targets[second];targets[second]=swap;
			}
			Vector2 average=new Vector2(-1f,-1f);for(int i=0;i<targetCount;i++){Vector2 direction=Main.npc[targets[i]].Center-projectile.Center;direction.Normalize();average+=direction;}average.Normalize();
			for(int i=0;i<spawnCount;i++)
			{
				float speed=ReferenceK23Next(8,15);Vector2 velocity=new Vector2(ReferenceK23Next(-100,101),ReferenceK23Next(-100,101));velocity.Normalize();if(targetCount>0){velocity+=average;velocity.Normalize();}velocity*=speed;
				if(targetCount>0){targetCount--;velocity=Main.npc[targets[targetCount]].Center-projectile.Center;velocity.Normalize();velocity*=speed;}
				ReferenceK23ExactSpawn(projectile,projectile.Center.X,projectile.Center.Y,velocity.X,velocity.Y,484,(int)((double)projectile.damage*0.7),projectile.knockBack*0.7f,projectile.owner);
			}
			return;
		}
		if(service==1)
		{
			// P23-FINAL-C4 reference, service 1: the pillar shield, from the rule rather than from the preserved body. The pillar's
			// type selects one shield static; `ai[3]` is set when that static was non-zero before the decrement; the static becomes
			// Clamp(value - 1, 0, max). The netUpdate and the network send run whatever the type.
			NPC pillar=Main.npc[(int)projectile.ai[0]];int slot=-1,value=0,flag=0;
			switch(pillar.type){case 517:slot=0;break;case 422:slot=1;break;case 507:slot=2;break;case 493:slot=3;break;}
			if(slot>=0)
			{
				int shieldBefore=slot==0?NPC.ShieldStrengthTowerSolar:slot==1?NPC.ShieldStrengthTowerVortex:slot==2?NPC.ShieldStrengthTowerNebula:NPC.ShieldStrengthTowerStardust;
				if(shieldBefore!=0){pillar.ai[3]=1f;flag=1;}
				value=(int)MathHelper.Clamp(shieldBefore-1,0f,NPC.ShieldStrengthTowerMax);
				if(slot==0)NPC.ShieldStrengthTowerSolar=value;else if(slot==1)NPC.ShieldStrengthTowerVortex=value;else if(slot==2)NPC.ShieldStrengthTowerNebula=value;else NPC.ShieldStrengthTowerStardust=value;
			}
			if(LaboratoryGuard.Leak=="c4-pillar-leak")NPC.ShieldStrengthTowerSolar--;
			pillar.netUpdate=true;NetMessage.SendData(101);
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Pillars.Add(new K23PillarTapeEntry{Index=(int)projectile.ai[0],Slot=slot,Value=value,Ai3=flag});
			return;
		}
		if(service==6)
		{
			// P23-FINAL-C4 reference, service 6: the owner's mount ability is toggled off. The gate is the caller's (Rust decides it).
			Player owner=Main.player[projectile.owner];owner.mount.UseAbility(owner,projectile.position,false);
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Mounts.Add(new K23MountTapeEntry{Kind=0,Owner=projectile.owner,X=projectile.position.X,Y=projectile.position.Y});
			return;
		}
		if(service==7)
		{
			// P23-FINAL-C4 reference, service 7: the owner's mount stops its ability charge.
			Player owner=Main.player[projectile.owner];owner.mount.StopAbilityCharge();
			if(LaboratoryGuard.Leak=="owner-mount-unrestored"){owner.mount.Dismount(owner,true);Console.WriteLine("[LAB-FAULT] owner mount left dirty slot="+projectile.owner);}
			if(LaboratoryGuard.Leak=="c4-uncovered-mount"){Main.player[1].mount.SetMount(8,Main.player[1]);Console.WriteLine("[C4-LEAK] player 1 mount active="+Main.player[1].mount.Active);}
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Mounts.Add(new K23MountTapeEntry{Kind=1,Owner=projectile.owner});
			return;
		}
		if(service==11)
		{
			// P23-FINAL-C4 reference, service 11: the local player's buff on overlap, then every active town NPC overlapping the
			// projectile, in slot order, when the net mode is not the client mode.
			Player local=Main.player[Main.myPlayer];
			if(local.active&&!local.dead&&local.getRect().Intersects(projectile.getRect()))ReferencePlayerBuff(local,25,3659);
			if(Main.netMode!=1)for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc.active&&npc.townNPC&&projectile.getRect().Intersects(npc.getRect())){npc.AddBuff(25,3659);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23NpcBuffs.Add(new K23NpcBuffTapeEntry{Index=i,Buff=25,Time=3659});}}
			return;
		}
		if(service==8)
		{
			// P23-FINAL-C5 reference: derive the aim point from screen/mouse state, with the owner's reversed-gravity Y rule.
			Vector2 aim=Main.screenPosition+new Vector2(Main.mouseX,Main.mouseY);
			if(Main.player[projectile.owner].gravDir==-1f)aim.Y=Main.screenHeight-Main.mouseY+Main.screenPosition.Y;
			Vector2 velocity=Vector2.Normalize(aim-projectile.Center)*projectile.localAI[1];
			ReferenceK23ExactSpawn(projectile,projectile.Center.X,projectile.Center.Y,velocity.X,velocity.Y,(int)projectile.localAI[0],projectile.damage,projectile.knockBack,projectile.owner);
			return;
		}
		if(service==9)
		{
			// P23-FINAL-C5 reference: lifetime is ordered against the first inactive projectile slot at this exact point.
			int lifetime=argument+1,nextSlot=Projectile.GetNextSlot();
			if(Main.ProjectileUpdateLoopIndex<nextSlot&&Main.ProjectileUpdateLoopIndex!=-1)lifetime++;
			ReferenceK23ExactSpawn(projectile,projectile.localAI[0],projectile.localAI[1],projectile.ai[0],projectile.ai[1],640,projectile.damage,projectile.knockBack,projectile.owner,0f,lifetime);
			return;
		}
		if(service==5||service==10)
		{
			// P23-FINAL-C3 reference: the owner-local group behind service 5 (type 1110, pristine Projectile.cs:74768-74791) and
			// service 10 (type 443, pristine :74938-74955), re-derived from the rules rather than transcribed from the bodies.
			int groupType=service==5?1110:443;Vector2 center=projectile.Center;Rectangle area=new Rectangle((int)center.X-40,(int)center.Y-40,80,80);
			for(int i=0;i<1000;i++)
			{
				Projectile other=Main.projectile[i];
				if(i==projectile.whoAmI||!other.active||other.owner!=projectile.owner||other.type!=groupType||!other.getRect().Intersects(area))continue;
				other.ai[1]=1f;other.velocity=(center-other.Center)/5f;other.netUpdate=true;
				if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Mutations.Add(new K23MutationTapeEntry{Index=i,VelocityX=other.velocity.X,VelocityY=other.velocity.Y});
			}
			if(service==5&&LaboratoryGuard.Leak=="achievement-standalone")LaboratoryGuard.InjectStandaloneCompletion();
			if(service==5&&LaboratoryGuard.Leak=="achievement")Main.Achievements.GetCondition("TO_INFINITY_AND_BEYOND","Do").Complete();
			if(service==5&&LaboratoryGuard.Leak=="sound"){SlotId injected=Terraria.Audio.SoundEngine.PlayTrackedSound(SoundID.DD2_SkyDragonsFuryCircle,center);Console.WriteLine("[LAB-GUARD] injected tracked sound invalid="+(injected.ToFloat()==SlotId.Invalid.ToFloat()));}
			if(service==10){ReferenceK23ExactSpawn(projectile,center.X,center.Y,0f,0f,443,projectile.damage,0f,projectile.owner);return;}
			int spawned=ReferenceK23ExactSpawn(projectile,center.X,center.Y,0f,0f,1110,projectile.damage,0f,projectile.owner);
			int timeLeft=30*ReferenceK23Next(2,6);Main.projectile[spawned].timeLeft=timeLeft;
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Fields.Add(new K23FieldTapeEntry{Field=0,Index=spawned,Value=timeLeft});
			SlotId slot=Terraria.Audio.SoundEngine.PlayTrackedSound(SoundID.DD2_SkyDragonsFuryCircle,center);
			int slotBits=BitConverter.SingleToInt32Bits(slot.ToFloat());
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Sounds.Add(new K23SoundTapeEntry{X=center.X,Y=center.Y,Bits=slotBits});
			Main.projectile[spawned].localAI[0]=slot.ToFloat();
			if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Fields.Add(new K23FieldTapeEntry{Field=1,Index=spawned,Value=slotBits});
			return;
		}
		projectile.KillK23Service(service,argument);
		if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Services.Add(new K23ServiceTapeEntry{Service=service,Argument=argument});
	}

	private static int ReferenceK23Next(int min,int max)
	{
		int value=Main.rand.Next(min,max);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23Rng.Add(new K23RngTapeEntry{Min=min,Max=max,Value=value});return value;
	}

	private static bool SameFloat(float left,float right)
	{
		return *(int*)&left==*(int*)&right;
	}

	private static int ReferenceK23ExactSpawn(Projectile projectile,float x,float y,float velocityX,float velocityY,int type,int damage,float knockBack,int owner,float ai0=0f,float ai1=0f)
	{
		int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,velocityX,velocityY,type,damage,knockBack,owner,ai0,ai1);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23ExactSpawns.Add(new K23ExactSpawnTapeEntry{Type=type,Damage=damage,Owner=owner,Index=index,X=x,Y=y,VelocityX=velocityX,VelocityY=velocityY,KnockBack=knockBack,Ai0=ai0,Ai1=ai1});return index;
	}

	internal static void ReferenceSeraphDeath(Projectile projectile)
	{
		projectile.KillSeraphPresentation();
		if(_killTapeStack==null||_killTapeStack.Count==0)return;
		Vector2 center=projectile.Center;_killTapeStack.Peek().SeraphDeaths.Add(new SeraphTapeEntry{Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceBobberReward(Projectile projectile)
	{
		int item=projectile.ai[1]>0f&&projectile.ai[1]<(float)ItemID.Count?(int)projectile.ai[1]:-1;
		projectile.KillBobberReward(item);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;
		_killTapeStack.Peek().BobberRewards.Add(new BobberTapeEntry{Owner=projectile.owner,Item=item});
	}

	internal static void ReferenceCrackedBrick(Projectile projectile){projectile.KillCrackedBrickReference();}
	internal static void ReferenceCrackedPresentation(Projectile projectile)
	{
		projectile.KillCrackedBrickPresentation();if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().CrackedPresentations.Add(new CrackedPresentationTapeEntry{Type=projectile.type,Dust=projectile.type-736+275,X=projectile.position.X,Y=projectile.position.Y});
	}
	internal static bool ReferenceCrackedProbe(Projectile projectile,int x,int y)
	{
		NativeProjectileKillResult result=ProbeCrackedTile(projectile,x,y);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().CrackedProbes.Add(new CrackedProbeTapeEntry{X=x,Y=y,Owner=projectile.owner,Eligible=result.Ints[0],Draw=result.Ints[1],Result=result.Ints[2]});return result.Ints[2]!=0;
	}
	private static NativeProjectileKillResult ProbeCrackedTile(Projectile projectile,int x,int y){bool eligible=Main.myPlayer==projectile.owner&&Main.tile[x,y].active()&&TileID.Sets.CrackedBricks[Main.tile[x,y].type];int draw=eligible?Main.rand.Next(2):-1;NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};result.Ints[0]=eligible?1:0;result.Ints[1]=draw;result.Ints[2]=eligible&&draw==0?1:0;return result;}
	internal static void ReferenceCrackedKillTile(Projectile projectile,int x,int y)
	{
		WorldGen.KillTile(x,y);int network=Main.netMode!=0?1:0;if(network!=0)NetMessage.SendData(17,-1,-1,null,20,x,y);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().CrackedTiles.Add(new CrackedTileTapeEntry{X=x,Y=y,Network=network});
	}
	internal static void ReferenceFallingTile(Projectile projectile){projectile.KillFallingTileReference();}
	internal static void ReferenceFallingProbeObserved(Projectile projectile,int rawX,int rawY,int x,int y,int tile,int item)
	{
		Tile target=Main.tile[x,y],below=Main.tile[x,y+1];bool special=below!=null&&below.active()&&(below.type==421||below.type==422),blocked=below!=null&&below.active()&&(below.type==314||special||WorldGen.BlockBelowMakesSandFall(x,y));int flags=(target.active()?1:0)|(blocked?2:0)|(special?4:0)|((projectile.type==109&&tile<0)?8:0);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().FallingProbes.Add(new FallingProbeTapeEntry{RawX=rawX,RawY=rawY,Type=projectile.type,X=x,Y=y,Tile=tile,Item=item,Flags=flags});
	}
	private static NativeProjectileKillResult ProbeFallingTile(Projectile projectile,int rawX,int rawY)
	{
		int x=rawX,y=rawY;if(projectile.type==1081&&!WorldGen.SolidTile3(x,y+1)){if(WorldGen.SolidTile3(x-1,y+1)&&!Main.tile[x-1,y].active())x--;else if(WorldGen.SolidTile3(x+1,y+1)&&!Main.tile[x+1,y].active())x++;}bool far=false;if(projectile.type==109){int player=Player.FindClosest(projectile.position,projectile.width,projectile.height);far=(double)(projectile.Center-Main.player[player].Center).Length()>(double)Main.MaxWorldViewSize.X*0.75;}if(Main.tile[x,y].nactive()&&Main.tile[x,y].halfBrick()&&projectile.velocity.Y>0f&&Math.Abs(projectile.velocity.Y)>Math.Abs(projectile.velocity.X))y--;bool blocked=false,special=false;if(y<Main.maxTilesY-2){Tile below=Main.tile[x,y+1];if(below!=null&&below.active()){special=below.type==421||below.type==422;blocked=below.type==314||special||WorldGen.BlockBelowMakesSandFall(x,y);}}int flags=(Main.tile[x,y].active()?1:0)|(blocked?2:0)|(special?4:0)|(far?8:0);NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};result.Ints[0]=x;result.Ints[1]=y;result.Ints[2]=flags;return result;
	}
	internal static bool ReferenceFallingPlace(Projectile projectile,int x,int y,int tile)
	{
		NativeProjectileKillResult result=PlaceFallingTile(x,y,tile);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().FallingPlaces.Add(new FallingPlaceTapeEntry{X=x,Y=y,Tile=tile,Placed=result.Ints[0],Active=result.Ints[1],ActualType=result.Ints[2],BelowShape=result.Ints[3]});return result.Ints[0]!=0;
	}
	private static NativeProjectileKillResult PlaceFallingTile(int x,int y,int tile){bool placed=WorldGen.PlaceTile(x,y,tile,mute:false,forced:true);Tile target=Main.tile[x,y],below=Main.tile[x,y+1];NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};result.Ints[0]=placed?1:0;result.Ints[1]=target.active()?1:0;result.Ints[2]=target.type;result.Ints[3]=below.halfBrick()||below.slope()!=0?1:0;return result;}
	internal static void ReferenceFallingSlope(Projectile projectile,int x,int y)
	{
		WorldGen.SlopeTile(x,y);int network=Main.netMode!=0?1:0;if(network!=0)NetMessage.SendData(17,-1,-1,null,14,x,y);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().FallingSlopes.Add(new FallingSlopeTapeEntry{X=x,Y=y,Network=network});
	}
	internal static void ReferenceFallingNetwork(Projectile projectile,int x,int y,int tile)
	{
		NetMessage.SendData(17,-1,-1,null,1,x,y,tile);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().FallingNetworks.Add(new FallingNetworkTapeEntry{X=x,Y=y,Tile=tile});
	}
	internal static void ReferenceFallingDrop(Projectile projectile,Vector2 position,int item)
	{
		Item.RequestNewItem(projectile.GetItemSource_DropAsItem(),position,item);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().FallingDrops.Add(new FallingDropTapeEntry{Item=item,Owner=projectile.owner,X=position.X,Y=position.Y});
	}
	internal static void ReferenceHelperItemReturn(Projectile projectile,Vector2 position,int item,int stack,NewItemOwnership ownership)
	{
		Item.RequestNewItem(projectile.GetItemSource_DropAsItem(),position,item,stack,0,ownership,Vector2.Zero);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().HelperItemReturns.Add(new HelperItemReturnTapeEntry{Item=item,Stack=stack,Ownership=(int)ownership,Owner=projectile.owner,X=position.X,Y=position.Y});
	}

	internal static void ReferenceAchievement()
	{
		Main.Achievements.GetCondition("TO_INFINITY_AND_BEYOND","Do").Complete();if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Achievements.Add(1);
	}

	internal static void ReferenceWorldSpread(Projectile projectile,Point point,float radius,int variant)
	{
		ExecuteWorldSpread(projectile,point,radius,variant);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().WorldSpreads.Add(new WorldSpreadTapeEntry{Variant=variant,X=point.X,Y=point.Y,Radius=radius});
	}

	internal static void ReferenceWiring(Projectile projectile,Point start,Point end,Player master)
	{
		int toolMode=(int)WiresUI.Settings.ToolMode,network=Main.netMode==1?1:0;if(network!=0)NetMessage.SendData(109,-1,-1,null,start.X,start.Y,end.X,end.Y,toolMode);else Wiring.MassWireOperation(start,end,master);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Wirings.Add(new WiringTapeEntry{StartX=start.X,StartY=start.Y,EndX=end.X,EndY=end.Y,Owner=projectile.owner,ToolMode=toolMode,Network=network});
	}

	internal static void ReferenceKillChildren(int owner,int childType)
	{
		for(int i=0;i<1000;i++){Projectile child=Main.projectile[i];if(child.active&&child.owner==owner&&child.type==childType)child.Kill();}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().KillChildren.Add(new KillChildrenTapeEntry{Owner=owner,Type=childType});
	}

	internal static void ReferenceRandomFrostburnSpawn(Projectile projectile)
	{
		float x=projectile.Center.X,y=projectile.Center.Y,knockBack=10f;int type=953,damage=projectile.damage,owner=projectile.owner;
		Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,0f,0f,type,damage,knockBack,owner,0f,0.85f+Main.rand.NextFloat()*1.15f);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().RandomSpawns.Add(new RandomSpawnTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,KnockBack=knockBack});
	}

	internal static void ReferenceRandomCloudSpawns(Projectile projectile)
	{
		float x=projectile.oldPosition.X+projectile.width/2,y=projectile.oldPosition.Y+projectile.height/2,knockBack=projectile.knockBack*0.8f,ai=projectile.ai[0];int type=620,damage=(int)((double)projectile.damage*0.8),owner=projectile.owner;
		int count=Main.rand.Next(3,6);for(int i=0;i<count;i++){Vector2 velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));while(velocity.X==0f&&velocity.Y==0f)velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));velocity.Normalize();velocity*=Main.rand.Next(70,101)*0.1f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,velocity.X,velocity.Y,type,damage,knockBack,owner,ai);}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().RandomClouds.Add(new RandomCloudTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,KnockBack=knockBack,Ai=ai});
	}

	internal static void ReferenceKillKeyedChildren(Projectile projectile,int childType)
	{
		for(int i=0;i<1000;i++){Projectile child=Main.projectile[i];if(child.active&&child.type==childType&&child.ai[1]==(float)projectile.key)child.Kill();}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().KeyedChildren.Add(new KeyedChildTapeEntry{Type=childType,Key=(uint)projectile.key});
	}

	internal static void ReferenceRandomNebulaSpawns(Projectile projectile)
	{
		float x=projectile.Center.X,y=projectile.Center.Y,knockBack=projectile.knockBack*0.8f;int type=620,damage=(int)((double)projectile.damage*0.65),owner=projectile.owner;
		int first=Main.rand.Next(5,9),second=Main.rand.Next(5,9),firstDust=Utils.SelectRandom<int>(Main.rand,86,90),secondDust=firstDust==86?90:86;
		for(int i=0;i<first;i++){Vector2 position=projectile.Center+Utils.RandomVector2(Main.rand,-30f,30f);Vector2 velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));while(velocity.X==0f&&velocity.Y==0f)velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));velocity.Normalize();if(velocity.Y>0.2f)velocity.Y*=-1f;velocity*=Main.rand.Next(70,101)*0.1f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,velocity.X,velocity.Y,type,damage,knockBack,owner,firstDust);}
		for(int i=0;i<second;i++){Vector2 position=projectile.Center+Utils.RandomVector2(Main.rand,-30f,30f);Vector2 velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));while(velocity.X==0f&&velocity.Y==0f)velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));velocity.Normalize();if(velocity.Y>0.4f)velocity.Y*=-1f;velocity*=Main.rand.Next(40,81)*0.1f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,velocity.X,velocity.Y,type,damage,knockBack,owner,secondDust);}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().NebulaSpawns.Add(new NebulaSpawnTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,KnockBack=knockBack});
	}

	internal static void ReferenceRainbowSlimeDeath(Projectile projectile)
	{
		Color color=Main.hslToRgb(projectile.ai[1],1f,0.5f);color.A=200;ReferenceRainbowSlimeSound(projectile);Rectangle rect=projectile.getRect();rect.Inflate(10,10);
		for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc.active&&(npc.type==1||npc.type==16)&&rect.Intersects(npc.getRect())){Color result=Color.Lerp(npc.color,color,0.9f);result.A=100;ReferenceRainbowNpcColor(i,result);}}
		ReferenceRainbowSlimeDust(projectile,color);
	}
	private static RainbowSlimeTapeEntry RainbowPayload(Projectile projectile){return new RainbowSlimeTapeEntry{Width=projectile.width,Height=projectile.height,X=projectile.position.X,Y=projectile.position.Y,OldVelocityX=projectile.oldVelocity.X,OldVelocityY=projectile.oldVelocity.Y,Hue=projectile.ai[1]};}
	private static void ReferenceRainbowSlimeSound(Projectile projectile){Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().RainbowSlimes.Add(RainbowPayload(projectile));}
	private static void ReferenceRainbowNpcColor(int index,Color color){Main.npc[index].color=color;if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().RainbowNpcColors.Add(new RainbowNpcColorTapeEntry{Index=index,R=color.R,G=color.G,B=color.B,A=color.A});}
	private static void ReferenceRainbowSlimeDust(Projectile projectile,Color color){for(int i=0;i<10;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,76,0f,0f,0,color);Main.dust[index].noGravity=true;Main.dust[index].velocity*=1.2f;Main.dust[index].scale=0.9f;Main.dust[index].velocity-=projectile.oldVelocity*0.3f;index=Dust.NewDust(new Vector2(projectile.position.X+4f,projectile.position.Y+4f),projectile.width-8,projectile.height-8,76,0f,0f,0,color,1.1f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=2f;}if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().RainbowSlimes.Add(RainbowPayload(projectile));}

	internal static void ReferenceAi147Explosion(Projectile projectile)
	{
		projectile.AI_147_Explosion();if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Ai147Explosions.Add(new Ai147ExplosionTapeEntry{Type=projectile.type,Width=projectile.width,Height=projectile.height,X=projectile.position.X,Y=projectile.position.Y,Ai=projectile.ai[0]});
	}

	internal static void ReferenceType510Burst(Projectile projectile)
	{
		int count=Main.rand.Next(20,31);for(int i=0;i<count;i++){Vector2 velocity=new Vector2(Main.rand.Next(-100,101),Main.rand.Next(-100,101));velocity.Normalize();velocity*=Main.rand.Next(10,201)*0.01f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center.X,projectile.Center.Y,velocity.X,velocity.Y,511+Main.rand.Next(3),projectile.damage,1f,projectile.owner);}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type510Bursts.Add(new Type510BurstTapeEntry{Damage=projectile.damage,Owner=projectile.owner,X=projectile.Center.X,Y=projectile.Center.Y,OldVelocityX=projectile.oldVelocity.X,OldVelocityY=projectile.oldVelocity.Y});
	}

	internal static void ReferenceWorldRandomization(Projectile projectile)
	{
		switch(projectile.type){case 868:WorldGen.TreeTops.RandomizeTreeStyleBasedOnWorldPosition(Main.rand,projectile.Center);break;case 869:WorldGen.RandomizeBackgroundBasedOnPlayer(Main.rand,Main.player[projectile.owner]);break;case 996:WorldGen.RandomizeMoonState(Main.rand,true);break;default:throw new InvalidOperationException("Unsupported projectile world randomization type "+projectile.type);}NetMessage.SendData(7);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().WorldRandomizations.Add(new WorldRandomizationTapeEntry{Type=projectile.type,Owner=projectile.owner,X=projectile.Center.X,Y=projectile.Center.Y});
	}

	internal static void ReferenceType385Spawn(Projectile projectile)
	{
		int type,damage,owner;float x,y,velocityX,velocityY,knockBack=4f,ai0=16f,ai1;
		if(projectile.ai[1]<1f){type=384;damage=Main.expertMode?25:40;owner=projectile.owner;x=projectile.Center.X-projectile.direction*30;y=projectile.Center.Y-4f;velocityX=-projectile.direction*0.01f;velocityY=0f;ai1=15f;}
		else{int tileY=(int)(projectile.Center.Y/16f),tileX=(int)(projectile.Center.X/16f),height=100;if(tileX<10)tileX=10;if(tileX>Main.maxTilesX-10)tileX=Main.maxTilesX-10;if(tileY<10)tileY=10;if(tileY>Main.maxTilesY-height-10)tileY=Main.maxTilesY-height-10;int found=tileY+15;for(int scan=tileY;scan<tileY+height;scan++){Tile tile=Main.tile[tileX,scan];if(tile.active()&&(Main.tileSolid[tile.type]||tile.liquid!=0)){found=scan;break;}}type=386;damage=Main.expertMode?50:80;owner=Main.myPlayer;x=tileX*16+8;y=found*16-24;velocityX=0f;velocityY=0f;ai1=24f;}
		int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,velocityX,velocityY,type,damage,knockBack,owner,ai0,ai1);Main.projectile[index].netUpdate=true;
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type385Spawns.Add(new Type385SpawnTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,VelocityX=velocityX,VelocityY=velocityY,KnockBack=knockBack,Ai0=ai0,Ai1=ai1});
	}

	internal static void ReferenceProjectileNetUpdate(int whoAmI)
	{
		NetMessage.SendData(27,-1,-1,null,whoAmI);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().ProjectileNetUpdates.Add(whoAmI);
	}

	internal static void ReferenceLegacyChildGroup(Projectile projectile)
	{
		float x=projectile.Center.X,y=projectile.Center.Y,velocityX=projectile.type==246?projectile.oldVelocity.X:projectile.velocity.X,velocityY=projectile.type==246?projectile.oldVelocity.Y:projectile.velocity.Y,knockBack=projectile.knockBack,ai1=projectile.ai[1];int type=projectile.type,damage=projectile.damage,owner=projectile.owner;
		if(type==399){for(int i=0;i<6;i++){float vx=-velocityX*Main.rand.Next(20,50)*0.01f+Main.rand.Next(-20,21)*0.4f;float vy=-Math.Abs(velocityY)*Main.rand.Next(30,50)*0.01f+Main.rand.Next(-20,5)*0.4f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x+vx,y+vy,vx,vy,400+Main.rand.Next(3),(int)((double)damage*0.5),0f,owner);}}
		else if(type==1097){for(int i=0;i<8;i++){Vector2 velocity=new Vector2(velocityX,velocityY).RotatedBy(Main.rand.NextFloatDirection()*(MathF.PI*2f)*0.03f)+Main.rand.NextVector2Circular(3f,3f);Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),new Vector2(x,y),velocity,type,damage/2,knockBack/2f,owner,0f,2f);}}
		else if(type==229){for(int repeat=0;repeat<2;repeat++)for(int i=0;i<16;i++){int row=i/4,column=i%4;float factor=0.35f+0.125f*(row+1);float vx=Main.rand.Next(-25,26)*0.01f+velocityX*factor;float vy=Main.rand.Next(-45,46)*0.01f;Vector2 velocity=new Vector2(column-2f+vx,vy);int offset=column*8-16;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x+offset,y,velocity.X,velocity.Y,1128,40,0f,owner);}}
		else if(type==117){for(int i=0;i<2;i++){Vector2 velocity=new Vector2(velocityX,velocityY).SafeNormalize(Vector2.UnitX).RotatedBy(3.1415927410125732,Vector2.Zero);velocity=velocity.RotatedByRandom(0.5235987901687622);velocity*=1f+Main.rand.NextFloat()*2f;Vector2 position=new Vector2(x,y)+velocity*5f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,velocity.X,velocity.Y,1124,(int)(damage*0.25f),0f,owner);}}
		else if(type==246){int count=Main.rand.Next(2,6);for(int i=0;i<count;i++){float vx=Main.rand.Next(-100,101);vx+=0.01f;float vy=Main.rand.Next(-100,101);vx-=0.01f;float factor=8f/(float)Math.Sqrt(vx*vx+vy*vy);vx*=factor;vy*=factor;int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x-velocityX,y-velocityY,vx,vy,249,damage,knockBack,owner);Main.projectile[index].maxPenetrate=0;}}
		else throw new InvalidOperationException("Unsupported legacy child group "+type);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().LegacyChildGroups.Add(new LegacyChildGroupTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,VelocityX=velocityX,VelocityY=velocityY,KnockBack=knockBack,Ai1=ai1});
	}

	internal static void ReferenceAreaBuff(Projectile projectile)
	{
		int buff=projectile.type==370?119:projectile.type==371?120:projectile.type==936?320:throw new InvalidOperationException("Unsupported area buff type "+projectile.type);Vector2 center=projectile.Center;const float radius=80f;
		for(int i=0;i<255;i++){Player player=Main.player[i];if(player.active&&!player.dead&&Vector2.Distance(center,player.Center)<radius)projectile.ApplyBuffTo(player,buff,1800);}
		for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc.active&&npc.life>0&&Vector2.Distance(center,npc.Center)<radius)npc.AddBuff(buff,1800);}
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().AreaBuffs.Add(new AreaBuffTapeEntry{Buff=buff,Time=1800,Owner=projectile.owner,X=center.X,Y=center.Y,Radius=radius});
	}

	internal static void ReferenceWorldConvert(Projectile projectile)
	{
		int x=(int)(projectile.position.X+(float)(projectile.width/2))/16,y=(int)(projectile.position.Y+(float)(projectile.height/2))/16,conversion=projectile.type==69?2:projectile.type==70?1:projectile.type==621?4:throw new InvalidOperationException("Unsupported world conversion type "+projectile.type);WorldGen.Convert(x,y,conversion,4);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().WorldConverts.Add(new WorldConvertTapeEntry{X=x,Y=y,Conversion=conversion,Size=4});
	}

	internal static void ReferenceSpawnWebs(Projectile projectile)
	{
		SpawnWebsMethod.Invoke(projectile,null);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().SpawnWebs.Add(new SpawnWebsTapeEntry{Owner=projectile.owner,X=projectile.position.X,Y=projectile.position.Y});
	}

	private static int PrepareLightningDeath(Projectile projectile)
	{
		float seed=projectile.ai[2];bool treeTop=false;
		if(projectile.type==1122)
		{
			Player player=Main.player[projectile.owner];Vector2 pos=player.MountedCenter;Vector2? hand=player.HandPosition;if(hand.HasValue)pos=hand.Value;
			ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.ArcSurge,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,UniqueInfoPiece=(int)projectile.AI_203_GetLightningColor().PackedValue,MovementVector=new Vector2(seed,player.slowMagicUse.ToInt()),IndexOfPlayerWhoInvokedThis=(byte)projectile.owner},projectile.owner);
			Vector2 start=player.RotatedRelativePoint(pos),center=projectile.Center;LightningGenerator.Bolt bolt=LightningGenerator.GetArcSurgeWeaponGenerator(start,center).GenerateMainBoltPath((uint)seed,projectile.Center,center-start);
			projectile.localAI[0]=2f;projectile.maxPenetrate=-1;projectile.penetrate=-1;LightningField.SetValue(projectile,null);projectile.customHitbox=new MultiPointHitbox(new Point(16,16),bolt.positions);
		}
		else
		{
			int requester=projectile.type==1117?projectile.owner:255;ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.StormLightning,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,UniqueInfoPiece=(int)projectile.AI_203_GetLightningColor().PackedValue,MovementVector=new Vector2(seed,0f)},requester);
			LightningGenerator generator=projectile.type==1117?LightningGenerator.LightningStrikeWeapon:LightningGenerator.StormLightning;LightningGenerator.Bolt bolt=generator.GenerateMainBoltPath((uint)seed,projectile.Center);bool clear=!bolt.collidedWithTile;if(!clear)projectile.Center=bolt.positions[bolt.positions.Length-1];Tile tile=Framing.GetTileSafely(projectile.Center);projectile.localAI[0]=clear?1f:2f;if(tile.liquid!=0){projectile.localAI[0]=3f;LightningLiquidMethod.Invoke(projectile,null);}treeTop=WorldGen.IsTileALeafyTreeTop(tile);projectile.maxPenetrate=-1;projectile.penetrate=-1;LightningField.SetValue(projectile,null);projectile.customHitbox=new MultiPointHitbox(new Point(16,16),bolt.positions);
		}
		return treeTop?1:0;
	}

	private static void SpawnLightningTreeChildren(Projectile projectile)
	{
		for(int count=Main.rand.Next(2,6);count>0;count--){int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.Center,Main.rand.NextVector2Circular(5f,3f),400+Main.rand.Next(3),10,0f,projectile.owner);Main.projectile[index].timeLeft/=3;}
	}

	internal static void ReferenceLightningDeath(Projectile projectile,DamageReference damage,SelfHurtReference selfHurt)
	{
		NativeProjectileRecord plan50LightPre=default;NativeProjectileAux plan50LightPreAux=default;if(_killTapeStack!=null&&_killTapeStack.Count!=0)Pack(projectile,ref plan50LightPre,ref plan50LightPreAux);int treeTop=PrepareLightningDeath(projectile);if(_killTapeStack!=null&&_killTapeStack.Count!=0){NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);_killTapeStack.Peek().LightningPrepares.Add(new LightningPrepareTapeEntry{Type=projectile.type,Owner=projectile.owner,Seed=projectile.ai[2],TreeTop=treeTop,Record=record,Aux=aux,PreRecord=plan50LightPre,PreAux=plan50LightPreAux});}
		ReferenceDamage(projectile,damage);if(projectile.type==1117&&projectile.localAI[0]==3f&&projectile.owner==Main.myPlayer)ReferenceSelfHurt(projectile,selfHurt);projectile.customHitbox=null;if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().LightningClears.Add(projectile.type);
		if(projectile.type==1091&&projectile.owner==Main.myPlayer&&treeTop!=0){SpawnLightningTreeChildren(projectile);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().LightningTrees.Add(new LightningTreeTapeEntry{Damage=projectile.damage,Owner=projectile.owner,X=projectile.Center.X,Y=projectile.Center.Y});}
	}

	internal static void ReferenceComplexLegacySpawn(Projectile projectile)
	{
		int type=projectile.type,damage=projectile.damage,owner=projectile.owner;float x=projectile.position.X,y=projectile.position.Y,oldVelocityX=projectile.oldVelocity.X,oldVelocityY=projectile.oldVelocity.Y,knockBack=projectile.knockBack;
		if(type==306)
		{
			int count=Main.rand.Next(2,5);if(Main.rand.Next(1,101)==100)count=15;for(int i=0;i<count;i++){float vx=Main.rand.Next(-35,36)*0.02f,vy=Main.rand.Next(-35,36)*0.02f;vx*=10f;vy*=10f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,vx,vy,307,(int)((double)damage*0.75),(int)((double)knockBack*0.35),Main.myPlayer);}
		}
		else if(type==469)
		{
			for(int i=0;i<6;i++)if(i%2!=1||Main.rand.Next(3)==0){Vector2 position=new Vector2(x,y),velocity=new Vector2(oldVelocityX,oldVelocityY);velocity.Normalize();velocity*=8f;float vx=Main.rand.Next(-35,36)*0.01f,vy=Main.rand.Next(-35,36)*0.01f;position-=velocity*i;vx+=oldVelocityX/6f;vy+=oldVelocityY/6f;int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,vx,vy,Main.player[owner].beeType(),Main.player[owner].beeDamage(damage/3),Main.player[owner].beeKB(0f),Main.myPlayer);Main.projectile[index].magic=false;Main.projectile[index].ranged=true;Main.projectile[index].penetrate=2;}
		}
		else if(type==183)
		{
			int count=Main.rand.Next(15,25);for(int i=0;i<count;i++){float vx=Main.rand.Next(-35,36)*0.02f,vy=Main.rand.Next(-35,36)*0.02f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,vx,vy,Main.player[owner].beeType(),Main.player[owner].beeDamage(damage),Main.player[owner].beeKB(0f),Main.myPlayer);}
		}
		else throw new InvalidOperationException("Unsupported complex legacy spawn "+type);
		if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().ComplexLegacySpawns.Add(new ComplexLegacySpawnTapeEntry{Type=type,Damage=damage,Owner=owner,X=x,Y=y,OldVelocityX=oldVelocityX,OldVelocityY=oldVelocityY,KnockBack=knockBack});
	}

	internal static void ReferenceType99ItemDrop(Projectile projectile,int item)
	{
		Vector2 center=projectile.Center;Item.NewItem(new EntitySource_Loot(projectile),center,item);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type99ItemDrops.Add(new Type99ItemDropTapeEntry{Item=item,Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceType1053PlaceLava(int x,int y,int liquidType,int amount)
	{
		WorldGen.PlaceLiquid(x,y,(byte)liquidType,(byte)amount);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type1053Lava.Add(new Type1053LavaTapeEntry{X=x,Y=y,LiquidType=liquidType,Amount=amount});
	}

	internal static void ReferenceGeodeDrop(Projectile projectile)
	{
		List<int> items=new List<int>{181,182,180,178,179,177,999};int item=items[Main.rand.Next(items.Count)];items.Remove(item);int stack=Main.rand.Next(3,7);int item2=items[Main.rand.Next(items.Count)];int stack2=Main.rand.Next(3,7);Vector2 center=projectile.Center;Item.RequestNewItem(new EntitySource_Loot(projectile),center,item,stack,0,NewItemOwnership.ReserveForLocalPlayer);Item.RequestNewItem(new EntitySource_Loot(projectile),center,item2,stack2,0,NewItemOwnership.ReserveForLocalPlayer);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().GeodeDrops.Add(new GeodeDropTapeEntry{Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceType1078RandomItem(Projectile projectile)
	{
		Vector2 center=projectile.Center;if(Main.netMode!=1&&Main.rand.Next(16)==0)Item.NewItem(new EntitySource_Loot(projectile),center,116,Main.rand.Next(2,7));if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type1078RandomItems.Add(new Type1078RandomItemTapeEntry{Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceType655Spawns(Projectile projectile)
	{
		Vector2 center=projectile.Center;if(Main.netMode!=1){if(projectile.wet)Item.NewItem(new EntitySource_Loot(projectile),center,1124,Main.rand.Next(2,6));else{int count=2;if(Main.rand.Next(3)==0)count++;if(Main.rand.Next(3)==0)count++;if(Main.rand.Next(3)==0)count++;int available=NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot(count);for(int i=0;i<available;i++){int type=Main.rand.Next(210,212);int index=NPC.NewNPC(projectile.GetNPCSource_FromThis(),(int)center.X,(int)center.Y,type,1);Vector2 velocity=Main.npc[index].velocity;velocity.X=Main.rand.Next(-200,201)*0.002f;velocity.Y=Main.rand.Next(-200,201)*0.002f;Main.npc[index].velocity=velocity;Main.npc[index].CanBeReplacedByOtherNPCs=true;Main.npc[index].netUpdate=true;}}}if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type655Spawns.Add(new Type655SpawnTapeEntry{Owner=projectile.owner,Wet=projectile.wet?1:0,X=center.X,Y=center.Y});
	}

	internal static void ReferenceType723ItemDrop(Projectile projectile)
	{
		Vector2 center=projectile.Center;Item.RequestNewItem(projectile.GetItemSource_DropAsItem(),center,4143);if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().Type723ItemDrops.Add(new Type723ItemDropTapeEntry{Item=4143,Owner=projectile.owner,X=center.X,Y=center.Y});
	}

	internal static void ReferenceLegacyMagic91Spawn(Projectile projectile)
	{
		if(projectile.type==89){for(int i=0;i<2;i++){float vx=-projectile.velocity.X*Main.rand.Next(40,70)*0.01f+Main.rand.Next(-20,21)*0.4f;float vy=-projectile.velocity.Y*Main.rand.Next(40,70)*0.01f+Main.rand.Next(-20,21)*0.4f;Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),projectile.position.X+vx,projectile.position.Y+vy,vx,vy,90,(int)(projectile.damage*0.5),0f,projectile.owner);}}else{float x=projectile.position.X+Main.rand.Next(-400,400),y=projectile.position.Y-Main.rand.Next(600,900);Vector2 spawn=new Vector2(x,y);float vx=projectile.Center.X-spawn.X,vy=projectile.Center.Y-spawn.Y;float scale=22f/(float)Math.Sqrt(vx*vx+vy*vy);vx*=scale;vy*=scale;int damage=projectile.type==91?projectile.damage/3:projectile.damage;int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,vx,vy,92,damage,projectile.knockBack,projectile.owner);Main.projectile[index].ai[1]=projectile.position.Y;if(projectile.type==91)Main.projectile[index].ai[0]=1f;}if(_killTapeStack==null||_killTapeStack.Count==0)return;_killTapeStack.Peek().LegacyMagic91Spawns.Add(new LegacyMagic91SpawnTapeEntry{Type=projectile.type,Damage=projectile.damage,Owner=projectile.owner,X=projectile.position.X,Y=projectile.position.Y,KnockBack=projectile.knockBack,Ai0=projectile.ai[0],VelocityX=projectile.velocity.X,VelocityY=projectile.velocity.Y});
	}

	private static void ExecuteWorldSpread(Projectile projectile,Point point,float radius,int variant)
	{
		switch(variant)
		{
		case 1:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadIceBlocksOverWater);break;
		case 2:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadDirt);break;
		case 3:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadWater);break;
		case 4:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadLava);break;
		case 5:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadHoney);break;
		case 6:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadDry);break;
		case 7:projectile.Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks(point,radius,Terraria.DelegateMethods.SpreadPoopPyramid);break;
		default:throw new InvalidOperationException("Unknown projectile Kill world spread "+variant);
		}
	}

	private static NativeProjectileKillResult ExecuteKillCommand(Projectile projectile,ref NativeProjectileKillCommand command)
	{
		NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};
		switch(command.Kind)
		{
		case 1:
			Main.player[command.Ints[0]].TryCancelChannel(projectile);
			break;
		case 2:
			NetMessage.SendData(29,-1,-1,null,command.Ints[0],command.Floats[0],command.Floats[1]);
			break;
		case 3:
			if(command.Ints[0]==1)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)command.Floats[0],(int)command.Floats[1]);
				for(int i=0;i<10;i++)Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],7);
			}
			else if(command.Ints[0]==2)
			{
				for(int i=0;i<6;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],196);Main.dust[dust].noGravity=true;Main.dust[dust].scale=command.Floats[2];}
			}
			else if(command.Ints[0]==3)
			{
				for(int i=0;i<20;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],212,command.Ints[4]*2,0f,100,default(Color),1.4f);Main.dust[dust].color=Color.CornflowerBlue;Main.dust[dust].color=Color.Lerp(Main.dust[dust].color,Color.White,0.3f);Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==4)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)command.Floats[0],(int)command.Floats[1]);Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);Vector2 oldVelocity=new Vector2(command.Floats[3],command.Floats[4]);Vector2 direction=oldVelocity;direction.Normalize();position+=direction*16f;Vector2 center=new Vector2(command.Floats[0]+command.Ints[2]*0.5f,command.Floats[1]+command.Ints[3]*0.5f);for(int i=0;i<20;i++){int dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],81);Main.dust[dust].position=(Main.dust[dust].position+center)/2f;Main.dust[dust].velocity+=oldVelocity*0.4f;Main.dust[dust].velocity*=0.5f;Main.dust[dust].noGravity=true;position-=direction*8f;}
			}
			else if(command.Ints[0]==5)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)command.Floats[0],(int)command.Floats[1]);Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);Vector2 direction=(command.Floats[5]-MathHelper.PiOver2).ToRotationVector2();position+=direction*16f;Vector2 center=new Vector2(command.Floats[0]+command.Ints[2]*0.5f,command.Floats[1]+command.Ints[3]*0.5f);for(int i=0;i<20;i++){int dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],81);Main.dust[dust].position=(Main.dust[dust].position+center)/2f;Main.dust[dust].velocity+=direction*2f;Main.dust[dust].velocity*=0.5f;Main.dust[dust].noGravity=true;position-=direction*8f;}
			}
			else if(command.Ints[0]==6)
			{
				Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);Vector2 direction=(command.Floats[5]-MathHelper.PiOver2).ToRotationVector2();position+=direction*8f;Vector2 center=new Vector2(command.Floats[0]+command.Ints[2]*0.5f,command.Floats[1]+command.Ints[3]*0.5f);for(int i=0;i<6;i++){int dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],4);Main.dust[dust].color=new Color(10,10,10,150);Main.dust[dust].position=(Main.dust[dust].position+center)/2f;Main.dust[dust].velocity+=direction;Main.dust[dust].velocity*=0.5f;Main.dust[dust].noGravity=true;position-=direction*4f;}
			}
			else if(command.Ints[0]==7)
			{
				Vector2 velocity=new Vector2(command.Floats[6],command.Floats[7]);for(int i=0;i<8;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],197,0f,0f,50);Main.dust[dust].noGravity=true;Main.dust[dust].velocity.X*=0.75f;Main.dust[dust].velocity.Y*=0.75f;Main.dust[dust].velocity-=velocity*0.025f;}
			}
			else if(command.Ints[0]==8)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,new Vector2(command.Floats[0],command.Floats[1]));Vector2 oldVelocity=new Vector2(command.Floats[3],command.Floats[4]);Vector2 oldPosition=new Vector2(command.Floats[8],command.Floats[9]);for(int i=4;i<31;i++){float x=oldVelocity.X*(30f/i),y=oldVelocity.Y*(30f/i);int dust=Dust.NewDust(new Vector2(oldPosition.X-x,oldPosition.Y-y),8,8,197,oldVelocity.X,oldVelocity.Y,100,default(Color),1.2f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=0.5f;}
			}
			else if(command.Ints[0]==9)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,new Vector2(command.Floats[0],command.Floats[1]));for(int i=0;i<3;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],76);Main.dust[dust].noGravity=true;Main.dust[dust].noLight=true;Main.dust[dust].scale=0.7f;}
			}
			else if(command.Ints[0]==10)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,new Vector2(command.Floats[0],command.Floats[1]));int dustType=command.Floats[10]==1f?4:10;for(int i=0;i<20;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],dustType);Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==11)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,new Vector2(command.Floats[0],command.Floats[1]));int dustType=90-(int)command.Floats[10];for(int i=0;i<20;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],dustType);Main.dust[dust].noLight=true;Main.dust[dust].scale=0.8f;}
			}
			else if(command.Ints[0]==12)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)command.Floats[0],(int)command.Floats[1]);for(int i=0;i<10;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],30);if(Main.rand.Next(2)==0)Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==13||command.Ints[0]==14)
			{
				int dustType=command.Ints[0]==13?189:195;Vector2 velocity=new Vector2(command.Floats[6],command.Floats[7]);for(int i=0;i<5;i++){int dust=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],dustType);Main.dust[dust].scale=0.85f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity+=velocity*0.5f;}
			}
			else if(command.Ints[0]==15)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)command.Floats[0],(int)command.Floats[1]);for(int i=0;i<5;i++)Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[2],command.Ints[3],7);
			}
			else if(command.Ints[0]>=16&&command.Ints[0]<=18)ExecuteVelocityCloudRecipe(ref command);
			else if(command.Ints[0]==19)
			{
				Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,position);for(int i=0;i<7;i++){int dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=0.8f;}for(int i=0;i<2;i++){int dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2.5f;dust=Dust.NewDust(position,command.Ints[2],command.Ints[3],6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.5f;}int gore=Gore.NewGore(position,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].velocity*=0.2f;Main.gore[gore].velocity.X+=Main.rand.Next(-1,2);Main.gore[gore].velocity.Y+=Main.rand.Next(-1,2);
			}
			else if(command.Ints[0]==20)
			{
				for(float phase=0f;phase<1f;phase+=0.34f)
				{
					Dust.NewDustPerfect(projectile.position+projectile.Size*Main.rand.NextVector2Square(0f,1f),278,Vector2.UnitY.RotatedBy(phase*(MathF.PI*2f)+Main.rand.NextFloat()*(MathF.PI*2f)*0.5f)*(2f+Main.rand.NextFloat()*0.5f),150,Color.Lerp(Color.White,Color.Gold,Main.rand.NextFloat()),0.4f).noGravity=true;
				}
				for(float phase=0f;phase<1f;phase+=0.34f)
				{
					Dust.NewDustPerfect(projectile.position+projectile.Size*Main.rand.NextVector2Square(0f,1f),278,Vector2.UnitY.RotatedBy(phase*(MathF.PI*2f)+Main.rand.NextFloat()*(MathF.PI*2f)*0.5f)*(1f+Main.rand.NextFloat()*0.5f),150,Color.Lerp(Color.White,Main.OurFavoriteColor,Main.rand.NextFloat()),0.7f).noGravity=true;
				}
			}
			else if(command.Ints[0]==21)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<2;i++)
				{
					int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);
					Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;
				}
				for(int i=0;i<10;i++)
				{
					int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,0,default(Color),2.5f);
					Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2f;
				}
				for(int i=0;i<5;i++)
				{
					int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);
					Main.dust[dust].position=projectile.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2f;
				}
			}
			else if(command.Ints[0]==22)
			{
				for(int i=0;i<6;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,58,0f,0f,150,default(Color),0.8f);
				for(float phase=0f;phase<1f;phase+=0.34f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(phase*(MathF.PI*2f)+Main.rand.NextFloat()*(MathF.PI*2f)*0.5f)*(4f+Main.rand.NextFloat()*2f),150,Color.Lerp(Color.White,Color.HotPink,Main.rand.NextFloat()*0.5f+0.5f)).noGravity=true;
				for(float phase=0f;phase<1f;phase+=0.34f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(phase*(MathF.PI*2f)+Main.rand.NextFloat()*(MathF.PI*2f)*0.5f)*(2f+Main.rand.NextFloat()),150,Color.Lerp(Color.White,Color.Orange,Main.rand.NextFloat()*0.5f+0.5f)).noGravity=true;
				Vector2 screenSize=new Vector2(Main.screenWidth,Main.screenHeight);if(projectile.Hitbox.Intersects(Utils.CenteredRectangle(Main.screenPosition+screenSize/2f,screenSize+new Vector2(400f))))Gore.NewGore(projectile.position,Main.rand.NextVector2CircularEdge(0.5f,0.5f)*3f,Utils.SelectRandom<int>(Main.rand,16));
				ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.StellarTune,new ParticleOrchestraSettings{PositionInWorld=projectile.Center},projectile.owner);
			}
			else if(command.Ints[0]==23)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<4;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;}
				for(int i=0;i<30;i++)
				{
					int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,200,default(Color),3.7f);Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;Main.dust[dust].shader=Terraria.Graphics.Shaders.GameShaders.Armor.GetSecondaryShader(Main.player[projectile.owner].ArmorSetDye(),Main.player[projectile.owner]);
					dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;Main.dust[dust].fadeIn=2.5f;Main.dust[dust].shader=Terraria.Graphics.Shaders.GameShaders.Armor.GetSecondaryShader(Main.player[projectile.owner].ArmorSetDye(),Main.player[projectile.owner]);
				}
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,0,default(Color),2.7f);Main.dust[dust].position=projectile.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;Main.dust[dust].shader=Terraria.Graphics.Shaders.GameShaders.Armor.GetSecondaryShader(Main.player[projectile.owner].ArmorSetDye(),Main.player[projectile.owner]);}
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[dust].position=projectile.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
				for(int i=0;i<2;i++){int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=(float)Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=(float)Main.rand.Next(-10,11)*0.05f;}
			}
			else if(command.Ints[0]==24)
			{
				int dustType=projectile.type==658?269:(int)projectile.ai[0];
				for(int i=0;i<10;i++)
				{
					int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,0,default(Color),0.5f);
					if(Main.rand.Next(3)==0){Main.dust[dust].fadeIn=0.75f+(float)Main.rand.Next(-10,11)*0.01f;Main.dust[dust].scale=0.25f+(float)Main.rand.Next(-10,11)*0.005f;Main.dust[dust].type++;}else Main.dust[dust].scale=1f+(float)Main.rand.Next(-10,11)*0.01f;
					Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.25f;Main.dust[dust].velocity-=projectile.oldVelocity/10f;
				}
			}
			else if(command.Ints[0]==25)
			{
				if(projectile.type==601)
				{
					Color color=PortalHelper.GetPortalColor(projectile.owner,(int)projectile.ai[0]);color.A=byte.MaxValue;
					for(int i=0;i<6;i++){Vector2 velocity=Vector2.UnitY.RotatedByRandom(6.2831854820251465)*(3f*Main.rand.NextFloat());Dust dust=Main.dust[Dust.NewDust(projectile.Center,0,0,263)];dust.position=projectile.Center;dust.velocity=velocity+projectile.velocity/5f;dust.color=color;dust.scale=2f;dust.noLight=true;dust.noGravity=true;}
				}
				else if(projectile.type>=625&&projectile.type<=628)
				{
					for(int i=0;i<6;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,135,0f,0f,100,default(Color),2f);Main.dust[dust].noGravity=true;Main.dust[dust].noLight=true;}
				}
				else
				{
					int count=Main.rand.Next(5,10);for(int i=0;i<count;i++){int dust=Dust.NewDust(projectile.Center,0,0,229,0f,0f,100);Main.dust[dust].velocity*=1.6f;Main.dust[dust].velocity.Y--;Main.dust[dust].position-=Vector2.One*4f;Main.dust[dust].position=Vector2.Lerp(Main.dust[dust].position,projectile.Center,0.5f);Main.dust[dust].noGravity=true;}
				}
			}
			else if(command.Ints[0]==26)
			{
				Terraria.Audio.SoundEngine.PlaySound(4,(int)projectile.position.X,(int)projectile.position.Y,7);
				for(int i=0;i<4;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;}
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,176,0f,0f,200,default(Color),3.7f);Main.dust[dust].position=projectile.Center+Vector2.UnitY.RotatedByRandom(3.1415927410125732)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,180,0f,0f,0,default(Color),2.7f);Main.dust[dust].position=projectile.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[dust].position=projectile.Center+Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
			}
			else if(command.Ints[0]==27)
			{
				if(projectile.type==585)
				{
					Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y,27);for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,26,0f,0f,100);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.2f;Main.dust[dust].scale=1.3f;Main.dust[dust].velocity-=projectile.oldVelocity*0.3f;dust=Dust.NewDust(projectile.position+new Vector2(4f,4f),projectile.width-8,projectile.height-8,27,0f,0f,100,default(Color),2f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
				}
				else if(projectile.type==590)
				{
					Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y,27);int dustType=projectile.ai[2]==1f?31:165;for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,50,default(Color),1.5f);Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;}float scale=0.6f+Main.rand.NextFloat()*0.4f;int goreType=projectile.ai[2]==1f?61:375;for(int i=0;i<3;i++){int gore=Gore.NewGore(projectile.position,Vector2.Zero,goreType+i,scale);Main.gore[gore].velocity*=0.3f;}
				}
				else if(projectile.type==572)
				{
					for(int i=0;i<15;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,40,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,100);Main.dust[dust].velocity*=3f;Main.dust[dust].noGravity=true;Main.dust[dust].scale=1.25f;Main.dust[dust].position=(projectile.Center+projectile.position)/2f;}
				}
				else if(projectile.type==581||projectile.type==671)
				{
					for(int i=0;i<30;i++){int dustType=projectile.type==581?Utils.SelectRandom<int>(Main.rand,229,229,161):Utils.SelectRandom<int>(Main.rand,27,27,62);Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType)];dust.noGravity=true;dust.scale=1.25f+Main.rand.NextFloat();dust.fadeIn=0.25f;dust.velocity*=2f;dust.noLight=true;}
				}
				else if(projectile.type==811||projectile.type==814)
				{
					for(int i=0;i<30;i++){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,5)];dust.scale=1.25f+Main.rand.NextFloat();dust.velocity*=2f;}
				}
				else if(projectile.type==819)
				{
					Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<20;i++){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,5)];dust.scale=1f+Main.rand.NextFloat()*0.5f;dust.velocity*=1.5f;}
				}
				else
				{
					for(int i=0;i<40;i++){int dustType=Utils.SelectRandom<int>(Main.rand,27,242,73,72,71,255,255,255);Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType)];dust.noGravity=true;dust.scale=1.25f+Main.rand.NextFloat();dust.fadeIn=0.25f;dust.velocity*=3f;dust.noLight=true;}
				}
			}
			else if(command.Ints[0]==28)
			{
				for(int i=0;i<120;i++){int dustType=Utils.SelectRandom<int>(Main.rand,4,256);Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100)];dust.scale=0.8f+Main.rand.NextFloat()*0.6f;dust.fadeIn=0.5f;dust.velocity*=4.5f;dust.noLight=true;if(dust.velocity.Y>0f)dust.velocity*=-0.5f;if(dust.type==4)dust.color=new Color(80,170,40,120);}
				for(int i=0;i<10;i++)Gore.NewGoreDirect(projectile.Center,new Vector2(MathHelper.Lerp(-5f,5f,Main.rand.NextFloat()),-Main.rand.NextFloat()*5f),1024);
				for(int i=0;i<10;i++)Gore.NewGoreDirect(projectile.Center,new Vector2(MathHelper.Lerp(-5f,5f,Main.rand.NextFloat()),-Main.rand.NextFloat()*5f),1025);
				for(int i=0;i<10;i++)Gore.NewGoreDirect(projectile.Center,new Vector2(MathHelper.Lerp(-5f,5f,Main.rand.NextFloat()),-Main.rand.NextFloat()*5f),1026);
				for(int i=0;i<20;i++)Gore.NewGoreDirect(projectile.Center,new Vector2(MathHelper.Lerp(-0.5f,0.5f,Main.rand.NextFloat()),-Main.rand.NextFloat()*2f),1026);
			}
			else if(command.Ints[0]==29)
			{
				if(projectile.type==1038)
				{
					for(int i=0;i<4;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(10f,10f)*projectile.scale,166,Vector2.Zero);dust.scale=1.5f+Main.rand.NextFloat()*0.25f;dust.noGravity=true;}
				}
				else if(projectile.type==1116)
				{
					float alphaScale=Utils.Remap(projectile.alpha,0f,255f,1f,0f);for(int i=0;i<4;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(10f,10f)*projectile.scale,306,Vector2.Zero);dust.scale=1.5f+Main.rand.NextFloat()*0.25f;dust.noGravity=true;dust.color=new Color(50,170,255);dust.velocity=projectile.velocity*0.4f;dust.scale*=alphaScale;Dust clone=Dust.CloneDust(dust);clone.color=Color.White;clone.scale*=0.3f;}
				}
				else if(projectile.type==1036)
				{
					for(int i=0;i<3;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(4f,4f)*projectile.scale,5,Vector2.Zero);dust.scale=1.5f;dust.noGravity=true;}
				}
				else if(projectile.type==756)
				{
					for(float phase=0f;phase<1f;phase+=0.025f){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(16f,16f)*projectile.scale+projectile.velocity.SafeNormalize(Vector2.UnitY)*phase*200f*projectile.scale,5,Main.rand.NextVector2Circular(3f,3f));dust.velocity.Y-=0.3f;dust.velocity+=projectile.velocity*0.2f;dust.scale=1f;dust.alpha=100;}
				}
				else if(projectile.type==961)
				{
					for(float phase=0f;phase<1f;phase+=0.25f){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(16f,16f)*projectile.scale+projectile.velocity.SafeNormalize(Vector2.UnitY)*phase*200f*projectile.scale,16,Main.rand.NextVector2Circular(3f,3f));dust.velocity.Y-=0.3f;dust.velocity+=projectile.velocity*0.2f;dust.scale=1f;dust.alpha=100;}
				}
				else
				{
					for(int i=0;i<20;i++){Dust dust=Dust.NewDustPerfect(projectile.Center+Main.rand.NextVector2Circular(16f,16f)*projectile.scale,16,Main.rand.NextVector2Circular(2f,2f));dust.velocity+=projectile.velocity*0.1f;dust.scale=1f;dust.alpha=100;}
				}
			}
			else if(command.Ints[0]==30)
			{
				if(projectile.type==1098||projectile.type==1123)
				{
					for(int i=0;i<50;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,306,0f,0f,0,new Color(100,210,255,127));dust.velocity*=2f;dust.velocity.X*=0.5f;}
				}
				else if(projectile.type==1084)
				{
					Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.Center);int dustType=TorchID.Dust[(int)projectile.ai[0]];for(int i=0;i<40;i++){int dust=Dust.NewDust(projectile.position,4,4,dustType,0f,0f,100);if(Main.rand.Next(3)!=0)Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2.5f;if(dustType==66){Main.dust[dust].color=new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB);Main.dust[dust].noGravity=true;}}
				}
				else
				{
					Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.Center);int dustType=(int)projectile.ai[0];for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,4,4,dustType,0f,0f,100);if(Main.rand.Next(3)!=0)Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=0.8f;if(dustType==66){Main.dust[dust].color=new Color(Main.DiscoR,Main.DiscoG,Main.DiscoB);Main.dust[dust].noGravity=true;}}
				}
			}
			else if(command.Ints[0]==31)
			{
				int count=projectile.type==920?6:projectile.type==926?22:12;
				for(int i=0;i<count;i++)
				{
					float speed=projectile.type==920?2f:3f;Vector2 velocity=Vector2.UnitY.RotatedBy(i*(MathF.PI*2f)+Main.rand.NextFloat()*(MathF.PI*2f)*0.5f)*(speed+Main.rand.NextFloat()*0.5f);
					if(projectile.type==920){int dust=Dust.NewDust(projectile.position+projectile.Size*Main.rand.NextVector2Square(0f,1f),4,4,4,velocity.X,velocity.Y,80,new Color(78,136,255,150),1.5f);Main.dust[dust].noGravity=true;}
					else if(projectile.type==921){int dust=Dust.NewDust(projectile.position+projectile.Size*Main.rand.NextVector2Square(0f,1f),6,6,243,velocity.X,velocity.Y,80,default(Color),1.5f);Main.dust[dust].noGravity=true;}
					else {int dust=Dust.NewDust(projectile.position-new Vector2(8f,8f),projectile.width+16,projectile.height+16,31,velocity.X,velocity.Y,40,NPC.AI_121_QueenSlime_GetDustColor(),1.5f);Main.dust[dust].noGravity=true;}
				}
			}
			else if(command.Ints[0]==32)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;}
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=3f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};for(int i=0;i<4;i++){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].velocity*=0.4f;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}
			}
			else if(command.Ints[0]==33)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<8;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,219+Main.rand.Next(5));Main.dust[dust].velocity*=1.4f;Main.dust[dust].fadeIn=1f;Main.dust[dust].noGravity=true;}
				for(int i=0;i<15;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,139+Main.rand.Next(4),0f,0f,0,default(Color),1.6f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,139+Main.rand.Next(4),0f,0f,0,default(Color),1.9f);Main.dust[dust].velocity*=3f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};for(int i=0;i<4;i++)if(Main.rand.Next(2)==0){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(276,283));Main.gore[gore].velocity*=0.4f;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}
			}
			else if(command.Ints[0]==34)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<50;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=1.4f;}
				for(int i=0;i<80;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),3f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=3f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};Vector2 gorePosition=projectile.position+new Vector2(projectile.width/2-24f,projectile.height/2-24f);for(int repeat=0;repeat<2;repeat++)for(int i=0;i<4;i++){int gore=Gore.NewGore(gorePosition,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].scale=1.5f;Main.gore[gore].velocity.X+=goreX[i]*1.5f;Main.gore[gore].velocity.Y+=goreY[i]*1.5f;}
			}
			else if(command.Ints[0]==35)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item62,projectile.position);Color transparent=Color.Transparent;
				for(int i=0;i<15;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,transparent,0.8f);dust.fadeIn=0f;dust.velocity*=0.5f;}
				for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228,0f,0f,100,transparent,2.5f);dust.noGravity=true;dust.velocity*=2.5f;dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228,0f,0f,100,transparent,1.1f);dust.velocity*=2f;dust.noGravity=true;}
				for(int i=0;i<3;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226,0f,0f,100,transparent,1.1f);dust.velocity*=2f;dust.noGravity=true;}
				for(int x=-1;x<=1;x+=2)for(int y=-1;y<=1;y+=2)if(Main.rand.Next(5)==0){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.2f;gore.scale*=0.65f;gore.velocity+=new Vector2(x,y)*0.5f;}
			}
			else if(command.Ints[0]==36)
			{
				Terraria.Audio.SoundEngine.PlaySound(projectile.type==133||projectile.type==136?SoundID.Item62:SoundID.Item14,projectile.position);
				for(int i=0;i<30;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;}
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),3.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=7f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=3f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};for(int repeat=0;repeat<2;repeat++){float scale=repeat==0?0.4f:0.8f;for(int i=0;i<4;i++){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].velocity*=scale;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}}
			}
			else if(command.Ints[0]==37)
			{
				Terraria.Audio.SoundEngine.PlaySound(projectile.type==139?SoundID.Item62:SoundID.Item14,projectile.position);
				for(int i=0;i<40;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=3f;if(Main.rand.Next(2)==0){Main.dust[dust].scale=0.5f;Main.dust[dust].fadeIn=1f+Main.rand.Next(10)*0.1f;}}
				for(int i=0;i<70;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),3f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=2f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};Vector2 gorePosition=projectile.position+new Vector2(projectile.width/2-24f,projectile.height/2-24f);for(int repeat=0;repeat<3;repeat++){float scale=(repeat+1)/3f;for(int i=0;i<4;i++){int gore=Gore.NewGore(gorePosition,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].velocity*=scale;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}}
			}
			else if(command.Ints[0]==40)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;}
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,135,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,135,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=3f;}
				int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};for(int i=0;i<4;i++){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].velocity*=0.4f;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}
			}
			else if(command.Ints[0]>=41&&command.Ints[0]<=45)
			{
				bool alternate=projectile.type==785||projectile.type==788||projectile.type==791||projectile.type==800;
				Terraria.Audio.SoundEngine.PlaySound(alternate?SoundID.Item62:SoundID.Item14,projectile.position);Color transparent=Color.Transparent;
				int recipe=command.Ints[0],dustType=recipe==41?0:recipe==42?Dust.dustWater():recipe==43?35:recipe==44?152:31;
				for(int i=0;i<30;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,transparent,1.5f).velocity*=1.4f;
				for(int i=0;i<80;i++)
				{
					float largeScale=recipe==41||recipe==42||recipe==44?2.2f:1.2f,smallScale=recipe==41||recipe==42||recipe==44?1.3f:0.3f;
					Dust large=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,transparent,largeScale);large.noGravity=recipe==41||recipe==42;large.velocity.Y-=recipe==41||recipe==42?1.2f:0f;large.velocity*=recipe==41?4f:7f;
					Dust small=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,transparent,smallScale);small.velocity.Y-=recipe==41||recipe==42?1.2f:0f;small.velocity*=recipe==41?2f:4f;
				}
				for(int repeat=1;repeat<=2;repeat++)for(int x=-1;x<=1;x+=2)for(int y=-1;y<=1;y+=2){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=repeat==1?0.4f:0.8f;gore.velocity+=new Vector2(x,y);}
			}
			else if(command.Ints[0]==46)
			{
				Terraria.Audio.SoundEngine.PlaySound(projectile.type==794||projectile.type==797?SoundID.Item62:SoundID.Item14,projectile.Center);float lift=3f;
				for(int i=0;i<50;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),2f);dust.velocity=(dust.position-projectile.Center).SafeNormalize(Vector2.Zero);dust.velocity*=2f+Main.rand.Next(5)*0.1f;dust.velocity.Y-=lift*0.5f;dust.color=Color.Black*0.9f;if(Main.rand.Next(2)==0){dust.scale=0.5f;dust.fadeIn=1f+Main.rand.Next(10)*0.1f;dust.color=Color.Black*0.8f;}}
				for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100);dust.noGravity=true;dust.fadeIn=1.4f;dust.velocity=(dust.position-projectile.Center).SafeNormalize(Vector2.Zero);dust.velocity*=5.5f+Main.rand.Next(61)*0.1f;dust.velocity.Y-=lift*0.5f;dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100);dust.velocity=(dust.position-projectile.Center).SafeNormalize(Vector2.Zero);dust.velocity.Y-=lift*0.25f;dust.velocity*=1.5f+Main.rand.Next(5)*0.1f;dust.fadeIn=0f;dust.scale=0.6f;dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);dust.noGravity=i%2==0;dust.velocity=(dust.position-projectile.Center).SafeNormalize(Vector2.Zero);dust.velocity*=3f+Main.rand.Next(21)*0.2f;dust.velocity.Y-=lift*0.5f;dust.fadeIn=1.2f;if(!dust.noGravity){dust.scale=0.4f;dust.fadeIn=0f;}else{dust.velocity*=2f+Main.rand.Next(5)*0.2f;dust.velocity.Y-=lift*0.5f;}}
				for(int ring=1;ring<=3;ring++){float phase=MathF.PI*2f*Main.rand.NextFloat();for(float step=0f;step<1f;step+=1f/11f){Vector2 spin=(MathF.PI*2f*step+phase).ToRotationVector2();spin*=new Vector2(1f,0.4f);spin=spin.RotatedBy(-MathF.PI);Vector2 outward=(-MathF.PI/2f).ToRotationVector2();Dust dust=Dust.NewDustPerfect(projectile.Center,6,spin);dust.fadeIn=1.8f;dust.noGravity=true;dust.velocity*=ring*(Main.rand.NextFloat()*2f+0.2f);dust.velocity+=outward*0.8f*ring;dust.velocity*=2f;}}
				for(int repeat=1;repeat<=3;repeat++)for(int x=-1;x<=1;x+=2)for(int y=-1;y<=1;y+=2){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=repeat/3f;gore.velocity+=new Vector2(x,y);}
			}
			else if(command.Ints[0]==47)
			{
				Terraria.Audio.SoundEngine.PlaySound(projectile.type==777||projectile.type==781?SoundID.Item62:SoundID.Item14,projectile.position);Color transparent=Color.Transparent;
				for(int i=0;i<30;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,transparent,1.5f).velocity*=1.4f;
				for(int i=0;i<40;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228,0f,0f,100,transparent,3.5f);dust.noGravity=true;dust.velocity*=7f;dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228,0f,0f,100,transparent,1.3f);dust.velocity*=4f;dust.noGravity=true;}
				for(int i=0;i<8;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226,0f,0f,100,transparent,1.3f);dust.velocity*=4f;dust.noGravity=true;}
				for(int x=-1;x<=1;x+=2)for(int y=-1;y<=1;y+=2){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.8f;gore.velocity+=new Vector2(x,y);}
			}
			else if(command.Ints[0]==48)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.Center);Point direction=new Point(command.Ints[2],command.Ints[3]);float angle=direction.ToVector2().ToRotation()+MathF.PI/2f;
				for(int i=0;i<60;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),2f);dust.velocity.Y-=0.5f;dust.velocity*=1.2f;dust.color=Color.Black*0.9f;if(Main.rand.Next(2)==0){dust.scale=0.5f;dust.fadeIn=1f+Main.rand.Next(10)*0.1f;dust.color=Color.Black*0.8f;}}
				for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,59,0f,0f,100);dust.noGravity=true;dust.velocity.Y-=0.5f;dust.fadeIn=1.2f;dust.velocity*=8f;dust.velocity=dust.velocity.RotatedBy(angle);dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,59,0f,0f,100,default(Color),1.5f);dust.velocity*=2f;dust.velocity=dust.velocity.RotatedBy(angle);dust.velocity.Y-=1.5f;dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,59,0f,0f,100,default(Color),1.5f);dust.noGravity=true;dust.velocity.Y--;dust.fadeIn=2f;dust.velocity*=4f;dust.velocity=dust.velocity.RotatedBy(angle);}
				bool cardinal=Math.Abs(direction.X)+Math.Abs(direction.Y)==1;for(int ring=1;ring<=3;ring++){float phase=MathF.PI*2f*Main.rand.NextFloat();for(float step=0f;step<1f;step+=1f/12f){Vector2 velocity=(MathF.PI*2f*step+phase).ToRotationVector2();velocity*=new Vector2(0.7f,0.3f);Dust dust=Dust.NewDustPerfect(projectile.Center,59,velocity);dust.fadeIn=2f;dust.noGravity=true;dust.velocity*=ring+Main.rand.NextFloat()*0.6f;dust.velocity.Y-=ring*0.8f;dust.velocity=dust.velocity.RotatedBy(angle);dust.velocity+=direction.ToVector2()*(Main.rand.NextFloat()*(cardinal?11f:7f)+(cardinal?6f:5f));}}
				Vector2 forward=(angle-MathF.PI/2f).ToRotationVector2();for(int x=-1;x<=1;x+=2)for(int y=-1;y<=1;y+=2){Gore gore=Gore.NewGoreDirect(projectile.Center-Vector2.One*20f,Vector2.Zero,Main.rand.Next(61,64));gore.velocity=gore.velocity*0.5f+forward*3f;gore.velocity+=new Vector2(x,y)*0.2f;}
			}
			else if(command.Ints[0]==49)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,projectile.Center);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.Center,10,10,2);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2f;Main.dust[dust].velocity-=projectile.oldVelocity*0.3f;Main.dust[dust].scale+=Main.rand.Next(150)*0.001f;}
			}
			else if(command.Ints[0]==50)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.DD2_GoblinBomb,projectile.position);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;Main.dust[dust].noGravity=true;Main.dust[dust].fadeIn=2f;}for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=3f;}int[] goreX={1,-1,1,-1},goreY={1,1,-1,-1};for(int i=0;i<4;i++){int gore=Gore.NewGore(projectile.position,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].velocity*=0.4f;Main.gore[gore].velocity.X+=goreX[i];Main.gore[gore].velocity.Y+=goreY[i];}
			}
			else if(command.Ints[0]==51)
			{
				int count=20;float step=MathF.PI*2f/count,angle=projectile.velocity.ToRotation();Color color=projectile.AI_171_GetColor();for(int i=0;i<count;i++){Dust dust=Dust.NewDustPerfect(projectile.Center,267);dust.fadeIn=1f;dust.noGravity=true;dust.alpha=100;dust.color=Color.Lerp(color,Color.White,Main.rand.NextFloat()*0.4f);if(i%4==0){dust.velocity=angle.ToRotationVector2()*3.2f;dust.scale=2.3f;}else if(i%2==0){dust.velocity=angle.ToRotationVector2()*1.8f;dust.scale=1.9f;}else{dust.velocity=angle.ToRotationVector2();dust.scale=1.6f;}angle+=step;dust.velocity+=projectile.velocity*Main.rand.NextFloat()*0.5f;}
			}
			else if(command.Ints[0]==52)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<40;i++){Vector2 velocity=Vector2.UnitY.RotatedBy(i*(MathF.PI*2f))*(2f+Main.rand.NextFloat()*0.5f);velocity+=projectile.velocity*Main.rand.NextFloat();if(Main.rand.Next(3)==0){int colorIndex=Main.rand.Next(3);Color color=colorIndex==0?new Color(226,116,56):colorIndex==1?new Color(243,175,93):new Color(254,210,146);Dust dust=Dust.NewDustDirect(projectile.position+Main.rand.NextVector2Circular(18f,18f)*projectile.scale,2,2,284,velocity.X,velocity.Y,0,color,Main.rand.NextFloat()+1f);dust.position-=projectile.velocity;dust.fadeIn=1f;}else{velocity*=0.3f;Dust dust=Dust.NewDustDirect(projectile.position+Main.rand.NextVector2Circular(18f,18f)*projectile.scale,2,2,138,velocity.X,velocity.Y,0,default(Color),Main.rand.NextFloat()*0.3f+0.6f);dust.position-=projectile.velocity;}}
			}
			else if(command.Ints[0]==53)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item106,projectile.Center);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,330);Main.dust[dust].velocity-=projectile.oldVelocity;}Gore.NewGore(projectile.Center,-projectile.oldVelocity,1394);Gore.NewGore(projectile.Center,-projectile.oldVelocity,1395);Gore.NewGore(projectile.Center,-projectile.oldVelocity,1396);Gore.NewGore(projectile.Center,-projectile.oldVelocity,1397);
			}
			else if(command.Ints[0]==54)
			{
				Terraria.Audio.SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyFireballImpact,projectile.Center);
			}
			else if(command.Ints[0]==55)
			{
				Terraria.Audio.ActiveSound sound=Terraria.Audio.SoundEngine.GetActiveSound(SlotId.FromFloat(projectile.localAI[1]));if(sound!=null){sound.Volume=0f;sound.Stop();}
			}
			else if(command.Ints[0]==56||command.Ints[0]==57)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);Vector2 direction=projectile.oldVelocity.SafeNormalize(Vector2.Zero),position=projectile.position+direction*16f;for(int i=0;i<16;i++){if(Main.rand.Next(2)==0){position-=direction*8f;continue;}Dust dust=Dust.NewDustDirect(position,projectile.width,projectile.height,11);dust.position=(dust.position+projectile.Center)/2f;dust.velocity+=projectile.oldVelocity*0.4f;dust.velocity*=0.5f;dust.noGravity=true;position-=direction*8f;}if(command.Ints[0]==57)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,11,0f,0f,0,Color.Red,1.6f).noGravity=true;
			}
			else if(command.Ints[0]==58)
			{
				bool upgraded=command.Ints[2]!=0;int smoke=upgraded?8:4,fire=upgraded?40:20,sideFire=upgraded?5:10,colored=upgraded?50:20,sideSmoke=upgraded?30:20,goreCount=upgraded?8:4,dustType=upgraded?270:6;float fade=upgraded?2f:1.5f;Terraria.Audio.SoundEngine.PlaySound(SoundID.Item100,projectile.position);for(int i=0;i<smoke;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;}for(int i=0;i<fire;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,200,default(Color),2.5f);dust.position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/10f;dust.velocity*=16f;if(dust.velocity.Y>-2f)dust.velocity.Y*=-0.4f;dust.noLight=true;dust.noGravity=true;}for(int i=0;i<colored;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,default(Color),1.5f);dust.position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;dust.velocity*=2f;dust.noGravity=true;dust.fadeIn=fade;}for(int i=0;i<sideFire;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,0,default(Color),2.7f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;}for(int i=0;i<sideSmoke;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;}for(int i=0;i<goreCount;i++){int index=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,Vector2.Zero,Main.rand.Next(61,64));Main.gore[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.gore[index].position-=Vector2.One*16f;if(Main.rand.Next(2)==0)Main.gore[index].position.Y-=30f;Main.gore[index].velocity*=0.3f;Main.gore[index].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[index].velocity.Y+=Main.rand.Next(-10,11)*0.05f;}
			}
			else if(command.Ints[0]==59)
			{
				for(int i=0;i<10;i++){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,229)];dust.noGravity=true;dust.velocity*=3f;}
			}
			else if(command.Ints[0]==60)
			{
				bool alternate=projectile.type==635;int primaryAlpha=alternate?88:255,secondaryAlpha=alternate?88:255;float primaryScale=alternate?3.7f:1.7f,secondaryScale=alternate?1.5f:0.8f,trailScale=alternate?2.2f:2f;Vector2 direction=(projectile.rotation-MathF.PI/2f).ToRotationVector2();Vector2 inherited=direction*projectile.velocity.Length()*projectile.MaxUpdates;if(alternate)inherited*=0.5f;Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<40;i++){int dustType=alternate?Utils.SelectRandom<int>(Main.rand,242,59,88):Utils.SelectRandom<int>(Main.rand,242,73,72,71,255);int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,200,default(Color),primaryScale);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;Main.dust[index].velocity+=inherited*Main.rand.NextFloat();index=Dust.NewDust(projectile.position,projectile.width,projectile.height,primaryAlpha,0f,0f,100,default(Color),secondaryScale);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[index].velocity*=2f;Main.dust[index].noGravity=true;Main.dust[index].fadeIn=1f;Main.dust[index].color=Color.Crimson*0.5f;Main.dust[index].velocity+=inherited*Main.rand.NextFloat();}for(int i=0;i<20;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,secondaryAlpha,0f,0f,0,default(Color),trailScale);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/3f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=0.5f;Main.dust[index].velocity+=inherited*(0.6f+0.6f*Main.rand.NextFloat());}
			}
			else if(command.Ints[0]==61)
			{
				if(RainbowExplosionMethod==null)throw new MissingMethodException(typeof(Projectile).FullName,"DoRainbowCrystalStaffExplosion");RainbowExplosionMethod.Invoke(projectile,null);
			}
			else if(command.Ints[0]==62)
			{
				bool solid=command.Ints[2]!=0;for(int i=0;i<4;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<4;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,229,0f,0f,0,default(Color),2.5f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;if(solid)Main.dust[index].noLight=true;index=Dust.NewDust(projectile.position,projectile.width,projectile.height,229,0f,0f,100,default(Color),1.5f);Main.dust[index].velocity*=2f;Main.dust[index].noGravity=true;if(solid)Main.dust[index].noLight=true;}int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-10,11)*0.05f;
			}
			else if(command.Ints[0]==63)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);Vector2 area=projectile.Center-Vector2.One*20f;const int size=40;for(int i=0;i<4;i++){int index=Dust.NewDust(area,size,size,240,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*size/2f;}for(int i=0;i<20;i++){int index=Dust.NewDust(area,size,size,62,0f,0f,200,default(Color),3.7f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*size/2f;Main.dust[index].noGravity=true;Main.dust[index].noLight=true;Main.dust[index].velocity*=3f;Main.dust[index].velocity+=projectile.DirectionTo(Main.dust[index].position)*(2f+Main.rand.NextFloat()*4f);index=Dust.NewDust(area,size,size,62,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*size/2f;Main.dust[index].velocity*=2f;Main.dust[index].noGravity=true;Main.dust[index].fadeIn=1f;Main.dust[index].color=Color.Crimson*0.5f;Main.dust[index].noLight=true;Main.dust[index].velocity+=projectile.DirectionTo(Main.dust[index].position)*8f;}for(int i=0;i<20;i++){int index=Dust.NewDust(area,size,size,62,0f,0f,0,default(Color),2.7f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*size/2f;Main.dust[index].noGravity=true;Main.dust[index].noLight=true;Main.dust[index].velocity*=3f;Main.dust[index].velocity+=projectile.DirectionTo(Main.dust[index].position)*2f;}for(int i=0;i<70;i++){int index=Dust.NewDust(area,size,size,240,0f,0f,0,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*size/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;Main.dust[index].velocity+=projectile.DirectionTo(Main.dust[index].position)*3f;}
			}
			else if(command.Ints[0]==64)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<4;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;}for(int i=0;i<20;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,27,0f,0f,0,default(Color),2.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=2f;}for(int i=0;i<10;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=2f;}
			}
			else if(command.Ints[0]==65)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);const int ring=15,total=30;for(int i=0;i<total;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,27,0f,0f,0,default(Color),2f+Main.rand.NextFloat()*0.5f);Main.dust[index].noGravity=true;if(i<ring){float phase=(float)(i+1)/ring*(MathF.PI*2f);Main.dust[index].fadeIn=1.5f+Main.rand.NextFloat()*0.5f;Main.dust[index].position=projectile.Center;Main.dust[index].velocity=Vector2.UnitY.RotatedBy(phase)*(5f+Main.rand.NextFloat()*1.5f);}else{Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*Main.rand.NextFloat()*projectile.width/3f;Main.dust[index].fadeIn=0.5f+Main.rand.NextFloat()*0.5f;Main.dust[index].velocity*=2f;}}for(int i=0;i<10;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,0,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/3f;Main.dust[index].fadeIn=0.5f+Main.rand.NextFloat()*0.5f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=1.5f;}
			}
			else if(command.Ints[0]==66)
			{
				Rectangle hitbox=projectile.Hitbox;for(int trail=0;trail<6;trail+=3){hitbox.X=(int)projectile.oldPos[trail].X;hitbox.Y=(int)projectile.oldPos[trail].Y;for(int i=0;i<5;i++){int dustType=Utils.SelectRandom<int>(Main.rand,6,259,158);int index=Dust.NewDust(hitbox.TopLeft(),projectile.width,projectile.height,dustType,2.5f*projectile.direction,-2.5f);Main.dust[index].alpha=200;Main.dust[index].velocity*=2.4f;Main.dust[index].scale+=Main.rand.NextFloat();}}
			}
			else if(command.Ints[0]==67)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item50,projectile.position);for(int i=0;i<20;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,(int)projectile.ai[0],projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,0,default(Color),0.5f);if(Main.rand.Next(3)==0){Main.dust[index].fadeIn=1.1f+Main.rand.Next(-10,11)*0.01f;Main.dust[index].scale=0.35f+Main.rand.Next(-10,11)*0.01f;Main.dust[index].type++;}else Main.dust[index].scale=1.2f+Main.rand.Next(-10,11)*0.01f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=2.5f;Main.dust[index].velocity-=projectile.oldVelocity/10f;}
			}
			else if(command.Ints[0]==68)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<4;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,240,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;}for(int i=0;i<30;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,62,0f,0f,200,default(Color),3.7f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;index=Dust.NewDust(projectile.position,projectile.width,projectile.height,90,0f,0f,100,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.dust[index].velocity*=2f;Main.dust[index].noGravity=true;Main.dust[index].fadeIn=1f;Main.dust[index].color=Color.Crimson*0.5f;}for(int i=0;i<10;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,62,0f,0f,0,default(Color),2.7f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;}for(int i=0;i<10;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,240,0f,0f,0,default(Color),1.5f);Main.dust[index].position=projectile.Center+Vector2.UnitX.RotatedByRandom(MathF.PI).RotatedBy(projectile.velocity.ToRotation())*projectile.width/2f;Main.dust[index].noGravity=true;Main.dust[index].velocity*=3f;}for(int i=0;i<2;i++){int index=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[index].position=projectile.Center+Vector2.UnitY.RotatedByRandom(MathF.PI)*(float)Main.rand.NextDouble()*projectile.width/2f;Main.gore[index].velocity*=0.3f;Main.gore[index].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[index].velocity.Y+=Main.rand.Next(-10,11)*0.05f;}
			}
			else if(command.Ints[0]==70)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<4;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<40;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,229,0f,0f,200,default(Color),2.5f);Main.dust[index].noGravity=true;Main.dust[index].velocity*=2f;index=Dust.NewDust(projectile.position,projectile.width,projectile.height,229,0f,0f,200,default(Color),1.5f);Main.dust[index].velocity*=1.2f;Main.dust[index].noGravity=true;}int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-10,11)*0.05f;
			}
			else if(command.Ints[0]==71)Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
			else if(command.Ints[0]==72)
			{
				Color color=command.Ints[2]==1?Color.Green:command.Ints[2]==2?Color.Purple:command.Ints[2]==3?Color.Gold:command.Ints[2]==4?Color.White:Color.Red;color.A=100;Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,new Vector2(command.Floats[0],command.Floats[1]));for(int i=0;i<30;i++){int index=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),command.Ints[3],command.Ints[4],11,0f,0f,0,color);Main.dust[index].velocity*=1f+Main.rand.NextFloat();if(i<10){Main.dust[index].noGravity=true;Main.dust[index].velocity*=0.5f;}}
			}
			else if(command.Ints[0]==73)
			{
				Vector2 offset=new Vector2(command.Ints[2],command.Ints[3])/2f;for(int i=0;i<projectile.oldPos.Length;i++)if(projectile.oldPos[i]!=Vector2.Zero){int index=Dust.NewDust(projectile.oldPos[i]+offset,0,0,66,0f,0f,150,Color.Transparent,0.7f);Main.dust[index].color=Main.hslToRgb(Main.rand.NextFloat(),1f,0.5f);Main.dust[index].noGravity=true;}
			}
			else if(command.Ints[0]==74)
			{
				for(int i=0;i<3;i++){int index=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,50,Color.White,0.8f);Main.dust[index].velocity*=0.5f;Main.dust[index].noGravity=true;}
			}
			else if(command.Ints[0]==75)
			{
				for(int i=0;i<6;i++){Dust dust=Dust.NewDustDirect(projectile.Left,projectile.width,4,269,0f,0f,0,Color.White,1.2f);dust.noLight=true;}
			}
			else if(command.Ints[0]==76)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item107,projectile.position);Gore.NewGore(projectile.Center,-projectile.oldVelocity*0.2f,704);Gore.NewGore(projectile.Center,-projectile.oldVelocity*0.2f,705);
			}
			else if(command.Ints[0]==77)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item107,projectile.position);for(int i=0;i<15;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,13,0f,-2f,0,default(Color),1.5f);
			}
			else if(command.Ints[0]==78)
			{
				for(int i=0;i<15;i++){int dust=Dust.NewDust(projectile.Center-Vector2.One*10f,50,50,5,0f,-2f);Main.dust[dust].velocity/=2f;}int gore=Gore.NewGore(projectile.Center,projectile.velocity*0.8f,584);Main.gore[gore].timeLeft/=10;gore=Gore.NewGore(projectile.Center,projectile.velocity*0.9f,585);Main.gore[gore].timeLeft/=10;gore=Gore.NewGore(projectile.Center,projectile.velocity,586);Main.gore[gore].timeLeft/=10;
			}
			else if(command.Ints[0]==79)
			{
				Terraria.Audio.SoundEngine.PlaySound(4,(int)projectile.Center.X,(int)projectile.Center.Y,19);const int count=36;for(int i=0;i<count;i++){Vector2 spinningpoint=Vector2.Normalize(projectile.velocity)*new Vector2(projectile.width/2f,projectile.height)*0.75f;spinningpoint=spinningpoint.RotatedBy((i-(count/2-1))*(MathF.PI*2f)/count)+projectile.Center;Vector2 vector=spinningpoint-projectile.Center;int dust=Dust.NewDust(spinningpoint+vector,0,0,172,vector.X*2f,vector.Y*2f,100,default(Color),1.4f);Main.dust[dust].noGravity=true;Main.dust[dust].noLight=true;Main.dust[dust].velocity=vector;}
			}
			else if(command.Ints[0]==80)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item89,projectile.position);for(int i=0;i<8;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<32;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;}for(int i=0;i<2;i++){int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-10,11)*0.05f;}
			}
			else if(command.Ints[0]==81)
			{
				for(int i=0;i<5;i++){int dustType=Utils.SelectRandom<int>(Main.rand,6,259,158);int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,2.5f*projectile.direction,-2.5f);Main.dust[dust].alpha=200;Main.dust[dust].velocity*=2.4f;Main.dust[dust].scale+=Main.rand.NextFloat();}
			}
			else if(command.Ints[0]==82)Terraria.Audio.SoundEngine.PlaySound(SoundID.Item89,new Vector2(command.Floats[0],command.Floats[1]));
			else if(command.Ints[0]==83)
			{
				for(int i=0;i<6;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<3;i++){int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].position=projectile.Center+Main.rand.NextVector2Circular(25f,25f)+new Vector2(-20f,-20f);Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-10,11)*0.05f;}if(!projectile.wet){for(int i=0;i<24;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;}for(int i=0;i<4;i++){int dustType=Utils.SelectRandom<int>(Main.rand,6,259,158);int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,2.5f*projectile.direction,-2.5f);Main.dust[dust].alpha=200;Main.dust[dust].velocity*=2.4f;Main.dust[dust].scale+=Main.rand.NextFloat();}}
			}
			else if(command.Ints[0]==84)
			{
				Terraria.Audio.SoundEngine.PlaySound(13,(int)projectile.position.X,(int)projectile.position.Y);Vector2 position=projectile.Center-new Vector2(10f,10f);for(int i=0;i<5;i++)Dust.NewDust(position,20,20,12,0f,0f,0,Color.Red);for(int i=0;i<10;i++){int dust=Dust.NewDust(position,20,20,31,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=1.4f;}for(int i=0;i<20;i++){int dust=Dust.NewDust(position,20,20,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(position,20,20,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=3f;}
			}
			else if(command.Ints[0]==85)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,7);if(Main.rand.Next(2)==0){Main.dust[dust].noGravity=true;Main.dust[dust].scale=1.3f;Main.dust[dust].velocity*=1.5f;Main.dust[dust].velocity-=projectile.oldVelocity*0.5f;Main.dust[dust].velocity*=1.5f;}else{Main.dust[dust].velocity*=0.75f;Main.dust[dust].velocity-=projectile.oldVelocity*0.25f;Main.dust[dust].scale=0.8f;}}
			}
			else if(command.Ints[0]==86)
			{
				for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,30);if(Main.rand.Next(2)==0)Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==87)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item20,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<6;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,6);
			}
			else if(command.Ints[0]==88)
			{
				if(command.Ints[2]!=0)Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y,27);int secondType=projectile.type==270?5:6;float secondScale=projectile.type==270?1.5f:2f;for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,26,0f,0f,100);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.2f;Main.dust[dust].scale=1.3f;Main.dust[dust].velocity-=projectile.oldVelocity*0.3f;dust=Dust.NewDust(projectile.position+new Vector2(4f,4f),projectile.width-8,projectile.height-8,secondType,0f,0f,100,default(Color),secondScale);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;}
			}
			else if(command.Ints[0]==89||command.Ints[0]==90||command.Ints[0]==91)
			{
				int count=command.Ints[0]==91?3:15,dustType=command.Ints[0]==89?163:command.Ints[0]==90?205:182;float scale=command.Ints[0]==91?0.8f:1.2f;for(int i=0;i<count;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100,default(Color),scale);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.2f;Main.dust[dust].velocity-=projectile.oldVelocity*0.3f;}
			}
			else if(command.Ints[0]==92)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<15;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,92,projectile.velocity.X,projectile.velocity.Y,Main.rand.Next(0,101),default(Color),1f+Main.rand.Next(40)*0.01f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=2f;}
			}
			else if(command.Ints[0]==93)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<15;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,148);dust.velocity*=2f;dust.velocity.Y-=0.4f;}for(int i=0;i<3;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,228);dust.velocity*=2f;dust.noLight=true;dust.scale*=0.8f;dust.velocity.Y-=0.3f;}
			}
			else if(command.Ints[0]==94)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<25;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,5,projectile.velocity.X,projectile.velocity.Y,0,Color.White,1.3f);
			}
			else if(command.Ints[0]==95)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item167,projectile.position);for(int i=0;i<25;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,157);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.5f;Main.dust[dust].scale=1.5f;}
			}
			else if(command.Ints[0]==96)
			{
				int dust=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y+projectile.height-2f),2,2,command.Ints[2]);if(projectile.type!=239)Main.dust[dust].noGravity=true;Main.dust[dust].position.X-=2f;Main.dust[dust].alpha=38;Main.dust[dust].velocity*=0.1f;Main.dust[dust].velocity+=-projectile.oldVelocity*0.25f;Main.dust[dust].scale=0.95f;
			}
			else if(command.Ints[0]==97)
			{
				Terraria.Audio.SoundEngine.PlaySound(6,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,40);
			}
			else if(command.Ints[0]==98)
			{
				Terraria.Audio.SoundEngine.PlaySound(6,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<15;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,157);Main.dust[dust].noGravity=true;Main.dust[dust].velocity+=projectile.oldVelocity*Main.rand.NextFloat();Main.dust[dust].scale=1.5f;}
			}
			else if(command.Ints[0]==99)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position-projectile.velocity,projectile.width,projectile.height,67,projectile.velocity.X,projectile.velocity.Y,100);if(i<5)Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=0.2f;}
			}
			else if(command.Ints[0]==100)
			{
				for(int i=0;i<6;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,150,projectile.velocity.X,projectile.velocity.Y,50);Main.dust[dust].noGravity=true;Main.dust[dust].scale=1f;}
			}
			else if(command.Ints[0]==101||command.Ints[0]==102)
			{
				int dustCount=command.Ints[0]==101?85:30,goreCount=command.Ints[0]==101?40:15;
				for(int i=0;i<dustCount;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,Main.rand.Next(139,143),projectile.velocity.X,projectile.velocity.Y,0,default(Color),1.2f);Main.dust[dust].velocity.X+=Main.rand.Next(-50,51)*0.01f;Main.dust[dust].velocity.Y+=Main.rand.Next(-50,51)*0.01f;Main.dust[dust].velocity.X*=1f+Main.rand.Next(-50,51)*0.01f;Main.dust[dust].velocity.Y*=1f+Main.rand.Next(-50,51)*0.01f;Main.dust[dust].velocity.X+=Main.rand.Next(-50,51)*0.05f;Main.dust[dust].velocity.Y+=Main.rand.Next(-50,51)*0.05f;Main.dust[dust].scale*=1f+Main.rand.Next(-30,31)*0.01f;}
				for(int i=0;i<goreCount;i++){int gore=Gore.NewGore(projectile.position,projectile.velocity,Main.rand.Next(276,283));Main.gore[gore].velocity.X+=Main.rand.Next(-50,51)*0.01f;Main.gore[gore].velocity.Y+=Main.rand.Next(-50,51)*0.01f;Main.gore[gore].velocity.X*=1f+Main.rand.Next(-50,51)*0.01f;Main.gore[gore].velocity.Y*=1f+Main.rand.Next(-50,51)*0.01f;Main.gore[gore].scale*=1f+Main.rand.Next(-20,21)*0.01f;Main.gore[gore].velocity.X+=Main.rand.Next(-50,51)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-50,51)*0.05f;}
			}
			else if(command.Ints[0]==103)
			{
				if(projectile.ai[1]==0f)Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);if(projectile.ai[1]<10f){Vector2 point=projectile.Center;float vx=-projectile.velocity.X,vy=-projectile.velocity.Y,factor=projectile.ai[0]<=17f?projectile.ai[0]/17f:1f;int count=(int)(30f*factor);float gravity=0.4f*(projectile.ai[0]<=30f?projectile.ai[0]/30f:1f),accel=gravity;vy+=accel;int dustType=projectile.type==506?30:projectile.type==505?239:projectile.type==171?129:3;for(int i=0;i<count;i++){float length=(float)Math.Sqrt(vx*vx+vy*vy),speed=5.6f;if(Math.Abs(vx)+Math.Abs(vy)<1f)speed*=Math.Abs(vx)+Math.Abs(vy)/1f;length=speed/length;vx*=length;vy*=length;Math.Atan2(vy,vx);if((float)i>projectile.ai[1])for(int j=0;j<4;j++){int dust=Dust.NewDust(point,projectile.width,projectile.height,dustType);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=0.3f;}point.X+=vx;point.Y+=vy;vx=-projectile.velocity.X;vy=-projectile.velocity.Y;accel+=gravity;vy+=accel;}}
			}
			else if(command.Ints[0]==104)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,26);
			}
			else if(command.Ints[0]==105)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item51,projectile.position);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,76);Main.dust[dust].noGravity=true;Main.dust[dust].velocity-=projectile.oldVelocity*0.25f;}
			}
			else if(command.Ints[0]==106)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);int dustType=projectile.type==158?9:projectile.type==160?19:11;for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType);Main.dust[dust].noGravity=true;Main.dust[dust].velocity-=projectile.velocity*0.5f;}
			}
			else if(command.Ints[0]==107)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,26);
			}
			else if(command.Ints[0]==108)
			{
				int gore=Gore.NewGore(new Vector2(projectile.position.X-projectile.width/2,projectile.position.Y-projectile.height/2),Vector2.Zero,Main.rand.Next(61,64),projectile.scale);Main.gore[gore].velocity*=0.1f;
			}
			else if(command.Ints[0]==109)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item8,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<12;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,306,0f,0f,0,Color.Transparent,0.8f+Main.rand.NextFloat()*1.7f);dust.velocity=projectile.velocity.SafeNormalize(Vector2.Zero).RotatedBy(MathF.PI*2f*i/12f)*8f*(0.1f+Main.rand.NextFloat()*1.2f);dust.color=Color.Lerp(Color.White,new Color(140,234,180),(float)i/10f);dust.noGravity=true;}
			}
			else if(command.Ints[0]==110)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,57,0f,0f,100);Main.dust[dust].noGravity=true;Main.dust[dust].fadeIn=1f;Main.dust[dust].velocity.X*=2f;Main.dust[dust].velocity.Y*=2f;Main.dust[dust].velocity.Y-=Main.rand.NextFloat()*1.5f;}
			}
			else if(command.Ints[0]==111)
			{
				int type=command.Ints[1];if(type==1048)Terraria.Audio.SoundEngine.PlaySound(SoundID.Item16,(int)projectile.position.X,(int)projectile.position.Y);else if(type==1053)Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,(int)projectile.position.X,(int)projectile.position.Y);else if(type==1054)Terraria.Audio.SoundEngine.PlaySound(SoundID.NPCHit29,(int)projectile.position.X,(int)projectile.position.Y);else if(type==1055)Terraria.Audio.SoundEngine.PlaySound(SoundID.NPCDeath6,(int)projectile.position.X,(int)projectile.position.Y);else Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);if(type==1053){for(int i=0;i<25;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=1.4f;}for(int i=0;i<40;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),3f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=5f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2f);Main.dust[dust].velocity*=3f;}Vector2 gorePosition=projectile.position+new Vector2(projectile.width/2-24f,projectile.height/2-24f);for(int i=0;i<4;i++){int gore=Gore.NewGore(gorePosition,Vector2.Zero,Main.rand.Next(61,64));Main.gore[gore].scale=1.5f;Main.gore[gore].velocity.X+=(i%2==0?1.5f:-1.5f);Main.gore[gore].velocity.Y+=(i<2?1.5f:-1.5f);}}else if(type==1054){for(int i=0;i<20;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,30,0f,-1f);}else if(type==1055){for(int i=0;i<50;i++){int dust=Dust.NewDust(projectile.position+new Vector2(4f,4f),projectile.width-8,projectile.height-8,192,projectile.velocity.X*0.5f,projectile.velocity.Y*0.5f,100,new Color(100,100,100,100));Main.dust[dust].scale*=1.5f;Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;}}else if(type!=1057){int dustType=type==1013?243:type==727?40:type==1014?12:type==1021?323:type==1048?322:1;for(int i=0;i<30;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType);if(Main.rand.Next(2)==0)Main.dust[dust].scale*=1.4f;}}
			}
			else if(command.Ints[0]==112)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,1);if(Main.rand.Next(2)==0)Main.dust[dust].scale*=1.1f;}
			}
			else if(command.Ints[0]==113)
			{
				for(int i=0;i<4;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,40);if(Main.rand.Next(2)==0)Main.dust[dust].scale*=0.8f;Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==114)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<6;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,1);for(int i=0;i<20;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,Main.rand.NextFromList<int>(86,87,88,89,90),0f,0f,0,default(Color),0.7f);dust.noGravity=true;dust.velocity*=2.9f;dust.velocity.Y*=0.8f;dust.fadeIn=1.1f;}for(int i=0;i<7;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,Main.rand.NextFromList<int>(86,87,88,89,90),0f,0f,0,default(Color),0.7f);dust.noGravity=true;dust.velocity*=2.9f;dust.velocity.Y*=0.8f;dust.fadeIn=1.1f;dust.noLight=true;}
			}
			else if(command.Ints[0]==115)
			{
				int count=Main.rand.Next(1,4);for(int i=0;i<count;i++)Terraria.Audio.SoundEngine.PlayTrackedSound(SoundID.MeteorShower,projectile.position);
			}
			else if(command.Ints[0]==116)
			{
				for(int i=0;i<6;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);if(!projectile.wet){for(int i=0;i<24;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=3f;dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;}for(int i=0;i<4;i++){int dustType=Utils.SelectRandom<int>(Main.rand,6,259,158);int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,2.5f*projectile.direction,-2.5f);Main.dust[dust].alpha=200;Main.dust[dust].velocity*=2.4f;Main.dust[dust].scale+=Main.rand.NextFloat();}}for(int i=0;i<3;i++){int gore=Gore.NewGore(projectile.position+new Vector2((float)(projectile.width*Main.rand.Next(100))/100f,(float)(projectile.height*Main.rand.Next(100))/100f)-Vector2.One*10f,default(Vector2),Main.rand.Next(61,64));Main.gore[gore].position=projectile.Center+Main.rand.NextVector2Circular(25f,25f)+new Vector2(-20f,-20f);Main.gore[gore].velocity*=0.3f;Main.gore[gore].velocity.X+=Main.rand.Next(-10,11)*0.05f;Main.gore[gore].velocity.Y+=Main.rand.Next(-10,11)*0.05f;}
			}
			else if(command.Ints[0]==117)
			{
				Terraria.Audio.SoundEngine.PlaySound(4,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<30;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,147);if(Main.rand.Next(2)==0)Main.dust[dust].scale*=1.4f;}
			}
			else if(command.Ints[0]==118)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<7;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,58,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),0.8f);for(float step=0f;step<1f;step+=0.125f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(step*(MathF.PI*2f)+Main.rand.NextFloat()*0.5f)*(4f+Main.rand.NextFloat()*4f),150,Color.CornflowerBlue).noGravity=true;for(float step=0f;step<1f;step+=0.25f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(step*(MathF.PI*2f)+Main.rand.NextFloat()*0.5f)*(2f+Main.rand.NextFloat()*3f),150,Color.Gold).noGravity=true;Vector2 screen=new Vector2(Main.screenWidth,Main.screenHeight);if(projectile.Hitbox.Intersects(Utils.CenteredRectangle(Main.screenPosition+screen/2f,screen+new Vector2(400f))))for(int i=0;i<7;i++)Gore.NewGore(projectile.position,Main.rand.NextVector2CircularEdge(0.5f,0.5f)*projectile.velocity.Length(),Utils.SelectRandom<int>(Main.rand,16,17,17,17,17,17,17,17));
			}
			else if(command.Ints[0]==119)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,279,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),1.2f);dust.noGravity=true;dust.velocity.X*=2f;}
			}
			else if(command.Ints[0]==120)
			{
				int type=command.Ints[1];Terraria.Audio.SoundEngine.PlaySound(type==907?SoundID.Item27:SoundID.Item10,projectile.position);int dustType=type==1133?57:58;for(int i=0;i<10;i++){Dust dust=Main.dust[Dust.NewDust(projectile.position,projectile.width,projectile.height,dustType,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),1.2f)];if(type==907)dust.velocity*=0.75f;}for(int i=0;i<3;i++){Gore gore=Main.gore[Gore.NewGore(projectile.position,new Vector2(projectile.velocity.X*0.05f,projectile.velocity.Y*0.05f),Main.rand.Next(16,18))];if(type==907)gore.velocity*=0.5f;}
			}
			else if(command.Ints[0]==121)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,88,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),1.2f);dust.noGravity=true;dust.velocity.X*=2f;}for(int i=0;i<3;i++){Gore gore=Gore.NewGoreDirect(projectile.position,new Vector2(projectile.velocity.X*0.05f,projectile.velocity.Y*0.05f),Utils.SelectRandom<int>(Main.rand,16,17,17));gore.velocity*=2f;}
			}
			else if(command.Ints[0]==122)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item45,projectile.position);for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,219,projectile.velocity.X,projectile.velocity.Y,0,default(Color),0.5f+Main.rand.Next(-20,40)*0.01f);Main.dust[dust].noGravity=true;Main.dust[dust].velocity=Main.rand.NextVector2Circular(6f,6f);}
			}
			else if(command.Ints[0]==123)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item167,projectile.position);for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,2,projectile.velocity.X,projectile.velocity.Y,0,default(Color),1.2f+Main.rand.Next(-20,40)*0.01f);Main.dust[dust].alpha=50;Main.dust[dust].fadeIn=0.5f;Main.dust[dust].noGravity=true;Main.dust[dust].velocity=Main.rand.NextVector2Circular(5f,5f);}
			}
			else if(command.Ints[0]==124)
			{
				for(int i=0;i<20;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,137,0f,0f,Main.rand.Next(0,101),default(Color),1f+Main.rand.Next(-20,40)*0.01f);Main.dust[dust].velocity-=projectile.oldVelocity*0.2f;if(Main.rand.Next(3)==0){Main.dust[dust].scale*=0.8f;Main.dust[dust].velocity*=0.5f;}else Main.dust[dust].noGravity=true;}
			}
			else if(command.Ints[0]==125)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,58,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),1.2f);for(int i=0;i<3;i++)Gore.NewGore(projectile.position,new Vector2(projectile.velocity.X*0.05f,projectile.velocity.Y*0.05f),Main.rand.Next(16,18));
			}
			else if(command.Ints[0]==126)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,68);Main.dust[dust].noGravity=true;Main.dust[dust].velocity*=1.5f;Main.dust[dust].scale*=0.9f;}
			}
			else if(command.Ints[0]==127)
			{
				int count=projectile.type==119||projectile.type==359?20:10;Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<count;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,92);if(Main.rand.Next(3)!=0){Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;Main.dust[dust].scale*=1.75f;}else Main.dust[dust].scale*=0.5f;}
			}
			else if(command.Ints[0]==128)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<10;i++){int dust=Dust.NewDust(projectile.position,projectile.width,projectile.height,185);if(Main.rand.Next(2)==0){Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;Main.dust[dust].scale*=1.75f;}}
			}
			else if(command.Ints[0]==129)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<80;i++){int dust=Dust.NewDust(new Vector2(projectile.position.X,projectile.position.Y+16f),projectile.width,projectile.height-16,185);Main.dust[dust].velocity*=2f;Main.dust[dust].noGravity=true;Main.dust[dust].scale*=1.15f;}
			}
			else if(command.Ints[0]==130)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,projectile.Center);Vector2 direction=projectile.velocity.SafeNormalize(Vector2.Zero);if(projectile.velocity.Length()<1f)direction=Vector2.Zero;for(int i=0;i<15;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,170,direction.X,direction.Y,50,default(Color),1.2f);dust.noGravity=true;dust.scale*=1.15f;dust.velocity*=1.8f;dust.velocity+=direction*1.5f;dust.velocity*=Main.rand.NextFloat();}for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,170,direction.X,direction.Y,50,default(Color),1.2f);dust.noGravity=Main.rand.Next(12)!=0;dust.scale*=1f+0.6f*Main.rand.NextFloat();dust.velocity*=4.2f;if(!dust.noGravity){dust.scale*=0.4f;dust.fadeIn=0f;dust.noLight=true;}dust.velocity*=Main.rand.NextFloat();}
			}
			else if(command.Ints[0]==131)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<15;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,226,projectile.oldVelocity.X*0.5f,projectile.oldVelocity.Y*0.5f,50,default(Color),0.5f);if(Main.rand.Next(3)!=0){dust.noGravity=true;dust.scale*=1.5f;dust.velocity*=0.5f;}}
			}
			else if(command.Ints[0]==132)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);float amount=Utils.Remap(command.Floats[0],0f,60f,0f,1f);int count=10+(int)(20f*amount);for(int i=0;i<count;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,197);dust.velocity*=1f+amount*2f;dust.velocity+=projectile.velocity*Main.rand.NextFloat()*amount;dust.noGravity=true;}
			}
			else if(command.Ints[0]==133)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<10;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,197).noGravity=true;
			}
			else if(command.Ints[0]==134)
			{
				for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,171,0f,0f,100);dust.scale=Main.rand.Next(1,10)*0.1f;dust.noGravity=true;dust.fadeIn=1.5f;dust.velocity*=0.75f;}
			}
			else if(command.Ints[0]==135)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);int dustType=projectile.type==597?262:projectile.type-121+86;Vector2 direction=projectile.velocity.SafeNormalize(Vector2.Zero);Projectile.GemStaffFeatures features=new Projectile.GemStaffFeatures(command.Floats[0]);if(projectile.velocity.Length()<1f)direction=Vector2.Zero;for(int i=0;i<15;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,direction.X,direction.Y,50,default(Color),1.2f);dust.noGravity=true;dust.scale*=1.25f;dust.velocity*=2.2f;dust.velocity+=direction*1.5f;dust.velocity*=Main.rand.NextFloat();}if(features.AoeExplosion)for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,direction.X,direction.Y,50,default(Color),1.2f);dust.noGravity=Main.rand.Next(5)!=0;dust.scale*=1f+Main.rand.NextFloat();dust.velocity*=4.2f;if(!dust.noGravity){dust.scale*=0.6f;dust.fadeIn=0f;dust.noLight=true;}dust.velocity*=Main.rand.NextFloat();}
			}
			else if(command.Ints[0]==136)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item27,projectile.position);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,67);
			}
			else if(command.Ints[0]==137)
			{
				for(int i=0;i<5;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,27,0f,0f,80,default(Color),1.5f).noGravity=true;
			}
			else if(command.Ints[0]==138)
			{
				for(int i=0;i<5;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,18,0f,0f,0,default(Color),1.5f).noGravity=true;
			}
			else if(command.Ints[0]==139)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,0,0f,0f,0,default(Color),0.7f);
			}
			else if(command.Ints[0]==140)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,6,0f,0f,100);
			}
			else if(command.Ints[0]==141)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);
			}
			else if(command.Ints[0]==142)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<20;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,26,0f,0f,0,default(Color),0.9f);
			}
			else if(command.Ints[0]==143)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<20;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,135,0f,0f,100);
			}
			else if(command.Ints[0]==144||command.Ints[0]==145)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);int dustType=command.Ints[0]==144?75:169;float scale=command.Ints[0]==144?2.5f:1.5f;for(int i=0;i<20;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,0f,100);if(Main.rand.Next(2)==0){dust.scale*=scale;dust.noGravity=true;dust.velocity*=5f;}}
			}
			else if(command.Ints[0]==146)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,1,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,0,default(Color),0.75f);
			}
			else if(command.Ints[0]==147)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,0,projectile.velocity.X*0.4f,projectile.velocity.Y*0.4f,0,default(Color),0.75f);
			}
			else if(command.Ints[0]==148)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,14,0f,0f,150,default(Color),1.1f);
			}
			else if(command.Ints[0]==149)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<60;i++){int choice=Main.rand.Next(3);Dust.NewDust(projectile.position,projectile.width,projectile.height,choice==0?15:choice==1?57:58,projectile.velocity.X*0.5f,projectile.velocity.Y*0.5f,150,default(Color),1.5f);}
			}
			else if(command.Ints[0]==150)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);if(projectile.type==12||projectile.type==955){Color color=Main.tenthAnniversaryWorld?Color.HotPink:Color.CornflowerBlue;if(Main.tenthAnniversaryWorld)color.A/=2;for(int i=0;i<7;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,58,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),0.8f);for(float step=0f;step<1f;step+=0.125f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(step*(MathF.PI*2f)+Main.rand.NextFloat()*0.5f)*(4f+Main.rand.NextFloat()*4f),150,color).noGravity=true;for(float step=0f;step<1f;step+=0.25f)Dust.NewDustPerfect(projectile.Center,278,Vector2.UnitY.RotatedBy(step*(MathF.PI*2f)+Main.rand.NextFloat()*0.5f)*(2f+Main.rand.NextFloat()*3f),150,Color.Gold).noGravity=true;Vector2 screen=new Vector2(Main.screenWidth,Main.screenHeight);if(projectile.Hitbox.Intersects(Utils.CenteredRectangle(Main.screenPosition+screen/2f,screen+new Vector2(400f))))for(int i=0;i<7;i++)Gore.NewGore(projectile.position,Main.rand.NextVector2CircularEdge(0.5f,0.5f)*projectile.velocity.Length(),Utils.SelectRandom<int>(Main.rand,16,17,17,17,17,17,17,17));}else{int dustCount=projectile.type==503?40:10,goreCount=projectile.type==503?2:3;for(int i=0;i<dustCount;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,58,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,150,default(Color),1.2f);for(int i=0;i<goreCount;i++)Gore.NewGore(projectile.position,new Vector2(projectile.velocity.X*0.05f,projectile.velocity.Y*0.05f),projectile.type==503?16:Main.rand.Next(16,18));}
			}
			else if(command.Ints[0]==151)
			{
				Terraria.Audio.SoundEngine.PlaySound(4,(int)projectile.position.X,(int)projectile.position.Y);Gore gore=Gore.NewGoreDirect(projectile.position,new Vector2(Main.rand.Next(-20,21)*0.2f,Main.rand.Next(-20,21)*0.2f),76);gore.velocity-=projectile.velocity*0.5f;gore=Gore.NewGoreDirect(projectile.position,new Vector2(Main.rand.Next(-20,21)*0.2f,Main.rand.Next(-20,21)*0.2f),77);gore.velocity-=projectile.velocity*0.5f;Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<20;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f).velocity*=1.4f;for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=5f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=3f;}int[] xs={1,-1,1,-1},ys={1,1,-1,-1};for(int i=0;i<4;i++){gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.4f;gore.velocity.X+=xs[i];gore.velocity.Y+=ys[i];}
			}
			else if(command.Ints[0]==152)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<20;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f).velocity*=2.5f;for(int i=0;i<50;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=Main.rand.Next(50,151)*0.1f;}for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f);dust.velocity*=3f;dust.velocity.Y--;}int[] xs={1,-1,1,-1},ys={1,1,-1,-1};for(int i=0;i<4;i++){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.4f;gore.velocity.X+=xs[i]*1.5f;gore.velocity.Y+=ys[i]*1.5f;}
			}
			else if(command.Ints[0]==153)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<20;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f).velocity*=1.4f;for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=5f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=3f;}int[] xs={1,-1,1,-1},ys={1,1,-1,-1};for(int i=0;i<4;i++){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.4f;gore.velocity.X+=xs[i];gore.velocity.Y+=ys[i];}
			}
			else if(command.Ints[0]==154)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,171,0f,0f,100);dust.scale=Main.rand.Next(1,10)*0.1f;dust.noGravity=true;dust.fadeIn=1.5f;dust.velocity*=0.75f;}
			}
			else if(command.Ints[0]==155)
			{
				for(int i=0;i<10;i++){int dustType=Main.rand.Next(139,143);Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,-projectile.velocity.X*0.3f,-projectile.velocity.Y*0.3f,0,default(Color),1.2f);dust.velocity.X+=Main.rand.Next(-50,51)*0.01f;dust.velocity.Y+=Main.rand.Next(-50,51)*0.01f;dust.velocity.X*=1f+Main.rand.Next(-50,51)*0.01f;dust.velocity.Y*=1f+Main.rand.Next(-50,51)*0.01f;dust.velocity.X+=Main.rand.Next(-50,51)*0.05f;dust.velocity.Y+=Main.rand.Next(-50,51)*0.05f;dust.scale*=1f+Main.rand.Next(-30,31)*0.01f;}for(int i=0;i<5;i++){Gore gore=Gore.NewGoreDirect(projectile.position,-projectile.velocity*0.3f,Main.rand.Next(276,283));gore.velocity.X+=Main.rand.Next(-50,51)*0.01f;gore.velocity.Y+=Main.rand.Next(-50,51)*0.01f;gore.velocity.X*=1f+Main.rand.Next(-50,51)*0.01f;gore.velocity.Y*=1f+Main.rand.Next(-50,51)*0.01f;gore.scale*=1f+Main.rand.Next(-20,21)*0.01f;gore.velocity.X+=Main.rand.Next(-50,51)*0.05f;gore.velocity.Y+=Main.rand.Next(-50,51)*0.05f;}
			}
			else if(command.Ints[0]==156)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);
			}
			else if(command.Ints[0]==157)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,171,0f,0f,100);dust.scale=Main.rand.Next(1,10)*0.1f;dust.noGravity=true;dust.fadeIn=1.5f;dust.velocity*=0.75f;}for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,171,0f,0f,100);dust.scale=Main.rand.Next(1,10)*0.1f;dust.noGravity=true;dust.fadeIn=1.5f;dust.velocity*=0.75f;dust.velocity+=projectile.oldVelocity*0.5f*Main.rand.NextFloat();}for(int i=0;i<10;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,171,0f,0f,100);dust.scale=Main.rand.Next(1,10)*0.1f;dust.noGravity=true;dust.fadeIn=1.5f;dust.velocity*=1.5f;dust.velocity+=projectile.oldVelocity*1.5f*Main.rand.NextFloat();}
			}
			else if(command.Ints[0]==158)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<7;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<3;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=3f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=2f;}Gore gore=Gore.NewGoreDirect(projectile.position-new Vector2(10f,10f),Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.3f;gore.velocity.X+=Main.rand.Next(-10,11)*0.05f;gore.velocity.Y+=Main.rand.Next(-10,11)*0.05f;
			}
			else if(command.Ints[0]==159)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.SilverBulletSparkle,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=Vector2.Zero},projectile.owner);
			}
			else if(command.Ints[0]==160)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(0,projectile.position);float angle=Main.rand.NextFloat()*(MathF.PI*2f);Vector2 movement=Vector2.UnitX.RotatedBy(angle)*0.4f;ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.ShimmerArrow,new ParticleOrchestraSettings{PositionInWorld=projectile.Center,MovementVector=movement},projectile.owner);
			}
			else if(command.Ints[0]==161)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);int count=Main.rand.Next(4,10);for(int i=0;i<count;i++){Dust dust=Dust.NewDustDirect(projectile.Center,0,0,180,0f,0f,100);dust.velocity*=1.6f;dust.velocity.Y--;dust.velocity+=-projectile.velocity*(Main.rand.NextFloat()*2f-1f)*0.5f;dust.scale=2f;dust.fadeIn=0.5f;dust.noGravity=true;}
			}
			else if(command.Ints[0]==162)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);int count=Main.rand.Next(6,12);for(int i=0;i<count;i++){Dust dust=Dust.NewDustDirect(projectile.Center,0,0,15,0f,0f,100);dust.velocity*=1.6f;dust.velocity.Y--;dust.velocity+=-projectile.velocity*(Main.rand.NextFloat()*2f-1f)*0.5f;dust.scale=1f;dust.fadeIn=1.5f;dust.noGravity=true;dust.color=new Color(255,255,255,0)*0.3f;dust.velocity*=0.7f;dust.position+=dust.velocity*5f;}for(int i=0;i<3;i++)Gore.NewGoreDirect(projectile.position,Vector2.Zero,1008,1f+Main.rand.NextFloatDirection()*0.2f).velocity*=4f;
			}
			else if(command.Ints[0]==163)
			{
				Collision.HitTiles(projectile.position,projectile.velocity,projectile.width,projectile.height);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);int count=Main.rand.Next(2,5);for(int i=0;i<count;i++){Dust dust=Dust.NewDustDirect(projectile.Center,0,0,229,0f,0f,100);dust.velocity*=1.6f;dust.velocity.Y--;dust.position-=Vector2.One*4f;dust.position=Vector2.Lerp(dust.position,projectile.Center,0.5f);dust.noGravity=true;}
			}
			else if(command.Ints[0]==164)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);
			}
			else if(command.Ints[0]==165||command.Ints[0]==166||command.Ints[0]==167)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);int dustType=command.Ints[0]==166?135:command.Ints[0]==167?75:6;float large=command.Ints[0]==167?2f*projectile.scale:2f,small=command.Ints[0]==167?projectile.scale:1f;for(int i=0;i<20;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,-projectile.velocity.X*0.2f,-projectile.velocity.Y*0.2f,100,default(Color),large);dust.noGravity=true;dust.velocity*=2f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,-projectile.velocity.X*0.2f,-projectile.velocity.Y*0.2f,100,default(Color),small).velocity*=2f;}
			}
			else if(command.Ints[0]==168)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,0);
			}
			else if(command.Ints[0]==169)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,32).velocity*=0.6f;
			}
			else if(command.Ints[0]==170)
			{
				int dustType=projectile.type==413?19:(projectile.type==412||projectile.type==414?11:9);for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,projectile.velocity.Y/2f);dust.noGravity=true;dust.velocity-=projectile.velocity*0.5f;}
			}
			else if(command.Ints[0]==171)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,51,0f,0f,0,default(Color),0.6f).velocity*=0.6f;
			}
			else if(command.Ints[0]==172)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);int dustType=projectile.type==39?38:projectile.type==71?53:projectile.type==179?149:36;for(int i=0;i<5;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType).velocity*=0.6f;
			}
			else if(command.Ints[0]==173)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,26,0f,0f,0,default(Color),0.8f);
			}
			else if(command.Ints[0]==174||command.Ints[0]==175)
			{
				Terraria.Audio.SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);Color color=command.Ints[0]==174?new Color(20,250,20,240):new Color(250,20,120,240);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,4,0f,0f,100,color,0.8f);
			}
			else if(command.Ints[0]==176)
			{
				for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,1,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,0,default(Color),0.75f);
			}
			else if(command.Ints[0]==177)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,172,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,100);dust.noGravity=true;Dust.NewDust(projectile.position,projectile.width,projectile.height,172,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f,100,default(Color),0.5f);}
			}
			else if(command.Ints[0]==178)
			{
				for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,42,projectile.velocity.X*0.1f,projectile.velocity.Y*0.1f);
			}
			else if(command.Ints[0]==179)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,27,projectile.velocity.X,projectile.velocity.Y,100,default(Color),1.7f);dust.noGravity=true;Dust.NewDust(projectile.position,projectile.width,projectile.height,27,projectile.velocity.X,projectile.velocity.Y,100);}
			}
			else if(command.Ints[0]==180)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<10;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=3f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=2f;}for(int i=0;i<2;i++){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.4f;gore.velocity.X+=Main.rand.Next(-10,11)*0.1f;gore.velocity.Y+=Main.rand.Next(-10,11)*0.1f;}
			}
			else if(command.Ints[0]==181)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<10;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.3f).velocity*=1.4f;for(int i=0;i<6;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.1f);dust.noGravity=true;dust.velocity*=4.6f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.3f).velocity*=3.3f;if(Main.rand.Next(2)==0)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.1f).velocity*=2.7f;}
			}
			else if(command.Ints[0]==182)
			{
				Terraria.Audio.SoundEngine.PlaySound(3,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<20;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,184);dust.scale*=1.1f;dust.noGravity=true;}for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,184);dust.velocity*=2.5f;dust.scale*=0.8f;dust.noGravity=true;}
			}
			else if(command.Ints[0]==183)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<20;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f);int[] xs={1,-1,1,-1},ys={1,1,-1,-1};for(int i=0;i<4;i++){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity.X+=xs[i];gore.velocity.Y+=ys[i];gore.velocity*=0.3f;}
			}
			else if(command.Ints[0]==184)
			{
				ExecuteAiStyle34Visual(projectile);
			}
			else if(command.Ints[0]>=185&&command.Ints[0]<=190)
			{
				ExecuteFinalLegacyVisual(projectile);
			}
			else if(command.Ints[0]==191)
			{
				Terraria.Audio.SoundEngine.PlaySound(SoundID.Item177,(int)projectile.Center.X,(int)projectile.Center.Y);for(int i=0;i<30;i++){int index=Dust.NewDust(projectile.Center,1,1,329);Dust dust=Main.dust[index];dust.velocity*=0.8f;dust.velocity.Y*=0.2f;dust.velocity.Y-=Main.rand.NextFloat()*3f;if(Main.rand.Next(2)==0){dust.noGravity=true;dust.scale=Main.rand.NextFloat()*0.6f+0.6f;}else dust.scale=Main.rand.NextFloat()*0.5f+0.5f;}
			}
			else if(command.Ints[0]>=192&&command.Ints[0]<=198)
			{
				projectile.KillK01Presentation(command.Ints[0]);
			}
			else if(command.Ints[0]>=199&&command.Ints[0]<=231)
			{
				NativeProjectileRecord savedRecord=default;NativeProjectileAux savedAux=default;Pack(projectile,ref savedRecord,ref savedAux);_killPresentationOnly=true;try{projectile.KillK23Presentation(command.Ints[0]);}finally{_killPresentationOnly=false;Apply(projectile,ref savedRecord,ref savedAux);}
			}
			else throw new InvalidOperationException("Unknown projectile Kill visual recipe "+command.Ints[0]);
			break;
		case 4:
			Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],0f,0f,command.Ints[0],command.Ints[1],command.Floats[2],command.Ints[2]);
			break;
		case 5:
			projectile.Damage();result.HasProjectileDelta=1;Pack(projectile,ref result.Record,ref result.Aux);
			break;
		case 6:
			Main.player[command.Ints[0]].AddBuff(command.Ints[1],command.Ints[2]);
			break;
		case 7:
			projectile.SelfHurtPlayers();result.HasProjectileDelta=1;Pack(projectile,ref result.Record,ref result.Aux);
			break;
		case 8:
			Terraria.Audio.SoundEngine.GetActiveSound(SlotId.FromFloat(command.Floats[0]))?.Stop();
			break;
		case 9:
			if(command.Ints[0]==0)projectile.Kill_ExplodeTiles();
			else
			{
				if(projectile.owner!=Main.myPlayer||command.Ints[1]!=projectile.type)return new NativeProjectileKillResult{Status=-1};int radius=command.Ints[0];Vector2 center=new Vector2(command.Floats[0],command.Floats[1]);int left=(int)(center.X/16f-radius),right=(int)(center.X/16f+radius),top=(int)(center.Y/16f-radius),bottom=(int)(center.Y/16f+radius);if(left<0)left=0;if(right>Main.maxTilesX)right=Main.maxTilesX;if(top<0)top=0;if(bottom>Main.maxTilesY)bottom=Main.maxTilesY;bool walls=projectile.ShouldWallExplode(center,radius,left,right,top,bottom);projectile.ExplodeTiles(center,radius,left,right,top,bottom,walls);
			}
			break;
		case 10:
			if(command.Ints[0]!=1)return new NativeProjectileKillResult{Status=-1};
			Main.Achievements.GetCondition("TO_INFINITY_AND_BEYOND","Do").Complete();
			break;
		case 11:
			ExecuteWorldSpread(projectile,new Point(command.Ints[1],command.Ints[2]),command.Floats[0],command.Ints[0]);
			break;
		case 12:
			float liquidRingPhase=Main.rand.NextFloat()*(MathF.PI*2f);for(float liquidRingStep=0f;liquidRingStep<1f;liquidRingStep+=1f/6f){Vector2 velocity=(liquidRingPhase+liquidRingStep*(MathF.PI*2f)).ToRotationVector2()*(4f+Main.rand.NextFloat()*2f);velocity+=Vector2.UnitY*-1f;int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],velocity.X,velocity.Y,command.Ints[0],command.Ints[1],0f,command.Ints[2]);Main.projectile[index].timeLeft-=Main.rand.Next(30);}
			break;
		case 13:
		{
			Point scarabDigDirection=new Point(command.Ints[0],command.Ints[1]);Vector2 scarabDigOrigin=projectile.Center.ToTileCoordinates().ToWorldCoordinates();bool scarabDigWalls=false;int scarabDigLength=15;if(scarabDigDirection.X==0||scarabDigDirection.Y==0)scarabDigLength=(int)(scarabDigLength*Math.Sqrt(2.0));for(int i=0;i<scarabDigLength;i++){int along=scarabDigDirection.Y>=0?i:scarabDigLength-i-1;Point tile=(scarabDigOrigin+scarabDigDirection.ToVector2()*16f*along).ToTileCoordinates();if(projectile.ShouldWallExplode(tile.ToWorldCoordinates(),9999,tile.X-1,tile.X+1,tile.Y-1,tile.Y+1)){scarabDigWalls=true;break;}}for(int i=0;i<scarabDigLength;i++){int along=scarabDigDirection.Y>=0?i:scarabDigLength-i-1;Point tile=(scarabDigOrigin+scarabDigDirection.ToVector2()*16f*along).ToTileCoordinates();projectile.ExplodeTiles(tile.ToWorldCoordinates(),9999,tile.X-1,tile.X+1,tile.Y-1,tile.Y+1,scarabDigWalls);}
			break;
		}
		case 14:
		{
			AcornProbe probe=ProbeAcorn(projectile);result.Ints[0]=probe.CanPlant;result.Ints[1]=probe.X;result.Ints[2]=probe.Y;break;
		}
		case 15:
			if(command.Ints[0]!=0){WorldGen.PlaceTile(command.Ints[1],command.Ints[2],20,mute:true,forced:false,command.Ints[3]);Tile planted=Main.tile[command.Ints[1],command.Ints[2]];if(planted.active()&&planted.type==20&&Main.netMode!=0)NetMessage.SendData(17,-1,-1,null,1,command.Ints[1],command.Ints[2],20f);}else Item.RequestNewItem(new EntitySource_Loot(projectile),new Vector2(command.Floats[0],command.Floats[1]),27,1,0,NewItemOwnership.ReserveForLocalPlayer);
			break;
		case 16:
			projectile.Kill_SpiderBoulder_SpawnSpider();
			break;
		case 17:
			ParticleOrchestraType particleType=command.Ints[0]==433?ParticleOrchestraType.UFOLaser:command.Ints[0]==255?ParticleOrchestraType.MagnetSphereBolt:command.Ints[0]==260?ParticleOrchestraType.HeatRay:command.Ints[0]==290?ParticleOrchestraType.ShadowbeamHostile:ParticleOrchestraType.ShadowbeamFriendly;ParticleOrchestrator.BroadcastOrRequestParticleSpawn(particleType,new ParticleOrchestraSettings{PositionInWorld=new Vector2(command.Floats[0],command.Floats[1]),MovementVector=new Vector2(command.Floats[2],command.Floats[3]),UniqueInfoPiece=command.Ints[1]});
			break;
		case 18:
			Main.player[command.Ints[0]].brokenMirrorBadLuckTime=command.Ints[1];
			break;
		case 19:
			Main.rand.Next(command.Ints[0]);
			break;
		case 20:
			if(command.Ints[6]!=0)NetMessage.SendData(109,-1,-1,null,command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[5]);else Wiring.MassWireOperation(new Point(command.Ints[0],command.Ints[1]),new Point(command.Ints[2],command.Ints[3]),Main.player[command.Ints[4]]);
			break;
		case 21:
			ReferenceKillChildren(command.Ints[0],command.Ints[1]);
			break;
		case 22:
			ReferenceRandomFrostburnSpawn(projectile);
			break;
		case 23:
			ReferenceRandomCloudSpawns(projectile);
			break;
		case 24:
			ReferenceKillKeyedChildren(projectile,command.Ints[0]);
			break;
		case 25:
			ReferenceRandomNebulaSpawns(projectile);
			break;
		case 26:
			ReferenceRainbowSlimeSound(projectile);
			break;
		case 27:
			ReferenceAi147Explosion(projectile);
			break;
		case 28:
			ReferenceType510Burst(projectile);
			break;
		case 29:
			ReferenceWorldRandomization(projectile);
			break;
		case 30:
			int child=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);Main.projectile[child].netUpdate=true;
			break;
		case 31:
			NetMessage.SendData(27,-1,-1,null,command.Ints[0]);
			break;
		case 32:
			ReferenceLegacyChildGroup(projectile);
			break;
		case 33:
			if(projectile.owner!=command.Ints[1])return new NativeProjectileKillResult{Status=-1};Item.NewItem(new EntitySource_Loot(projectile),new Vector2(command.Floats[0],command.Floats[1]),command.Ints[0]);
			break;
		case 34:
			WorldGen.PlaceLiquid(command.Ints[0],command.Ints[1],(byte)command.Ints[2],(byte)command.Ints[3]);
			break;
		case 35:
			if(projectile.owner!=command.Ints[0]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};ReferenceGeodeDrop(projectile);
			break;
		case 36:
			if(projectile.owner!=command.Ints[0]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};ReferenceType1078RandomItem(projectile);
			break;
		case 37:
			if(projectile.owner!=command.Ints[0]||(projectile.wet?1:0)!=command.Ints[1]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};ReferenceType655Spawns(projectile);
			break;
		case 38:
			if(command.Ints[0]!=4143||projectile.owner!=command.Ints[1]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};ReferenceType723ItemDrop(projectile);
			break;
		case 39:
			if(projectile.type!=command.Ints[0]||projectile.damage!=command.Ints[1]||projectile.owner!=command.Ints[2]||projectile.position.X!=command.Floats[0]||projectile.position.Y!=command.Floats[1]||projectile.knockBack!=command.Floats[2]||projectile.ai[0]!=command.Floats[3]||projectile.velocity.X!=command.Floats[4]||projectile.velocity.Y!=command.Floats[5])return new NativeProjectileKillResult{Status=-1};ReferenceLegacyMagic91Spawn(projectile);
			break;
		case 40:
			WorldGen.KillTile(command.Ints[0],command.Ints[1]);
			break;
		case 41:
			projectile.ResetStaticImmunityMatching((long)((ulong)(uint)command.Ints[0]|((ulong)(uint)command.Ints[1]<<32)));
			break;
		case 42:
			Item.RequestNewItem(projectile.GetItemSource_DropAsItem(),projectile.Center,command.Ints[0]);
			break;
		case 43:
			if(projectile.type!=command.Ints[0]||projectile.damage!=command.Ints[1]||projectile.owner!=command.Ints[2]||projectile.position.X!=command.Floats[0]||projectile.position.Y!=command.Floats[1]||projectile.oldVelocity.X!=command.Floats[2]||projectile.oldVelocity.Y!=command.Floats[3]||projectile.knockBack!=command.Floats[4])return new NativeProjectileKillResult{Status=-1};ReferenceComplexLegacySpawn(projectile);
			break;
		case 44:
			if(projectile.owner!=command.Ints[2]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1]||command.Floats[2]!=80f||command.Ints[1]!=1800)return new NativeProjectileKillResult{Status=-1};ReferenceAreaBuff(projectile);
			break;
		case 45:
			if((int)(projectile.position.X+(float)(projectile.width/2))/16!=command.Ints[0]||(int)(projectile.position.Y+(float)(projectile.height/2))/16!=command.Ints[1]||command.Ints[3]!=4)return new NativeProjectileKillResult{Status=-1};ReferenceWorldConvert(projectile);
			break;
		case 46:
			if(projectile.type!=472||projectile.owner!=command.Ints[1]||projectile.position.X!=command.Floats[0]||projectile.position.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};ReferenceSpawnWebs(projectile);
			break;
		case 47:
			if(projectile.type!=command.Ints[0]||projectile.owner!=command.Ints[1]||projectile.ai[2]!=command.Floats[0])return new NativeProjectileKillResult{Status=-1};result.Ints[0]=PrepareLightningDeath(projectile);result.HasProjectileDelta=1;Pack(projectile,ref result.Record,ref result.Aux);
			break;
		case 48:
			if(projectile.type!=command.Ints[0])return new NativeProjectileKillResult{Status=-1};projectile.customHitbox=null;
			break;
		case 49:
			if(projectile.damage!=command.Ints[0]||projectile.owner!=command.Ints[1]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};SpawnLightningTreeChildren(projectile);
			break;
		case 50:
			projectile.KillK23Service(command.Ints[0],command.Ints[1]);
			break;
		case 51:
			if(projectile.owner!=command.Ints[0]||projectile.Center.X!=command.Floats[0]||projectile.Center.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};projectile.KillSeraphPresentation();
			break;
		case 52:
			{
				if(projectile.owner!=command.Ints[0])return new NativeProjectileKillResult{Status=-1};int bobberItem=projectile.ai[1]>0f&&projectile.ai[1]<(float)ItemID.Count?(int)projectile.ai[1]:-1;if(bobberItem!=command.Ints[1])return new NativeProjectileKillResult{Status=-1};projectile.KillBobberReward(bobberItem);
				break;
			}
		case 53:
			if(projectile.type!=command.Ints[0]||command.Ints[1]!=projectile.type-736+275||projectile.position.X!=command.Floats[0]||projectile.position.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};projectile.KillCrackedBrickPresentation();
			break;
		case 54:
			if(projectile.owner!=command.Ints[2])return new NativeProjectileKillResult{Status=-1};return ProbeCrackedTile(projectile,command.Ints[0],command.Ints[1]);
		case 55:
			if((Main.netMode!=0?1:0)!=command.Ints[2])return new NativeProjectileKillResult{Status=-1};ReferenceCrackedKillTile(projectile,command.Ints[0],command.Ints[1]);
			break;
		case 56:
			if(projectile.type!=command.Ints[2]||projectile.velocity.X!=command.Floats[0]||projectile.velocity.Y!=command.Floats[1])return new NativeProjectileKillResult{Status=-1};return ProbeFallingTile(projectile,command.Ints[0],command.Ints[1]);
		case 57:
			return PlaceFallingTile(command.Ints[0],command.Ints[1],command.Ints[2]);
		case 58:
			if((Main.netMode!=0?1:0)!=command.Ints[2])return new NativeProjectileKillResult{Status=-1};ReferenceFallingSlope(projectile,command.Ints[0],command.Ints[1]);
			break;
		case 59:
			if(Main.netMode==0)return new NativeProjectileKillResult{Status=-1};ReferenceFallingNetwork(projectile,command.Ints[0],command.Ints[1],command.Ints[2]);
			break;
		case 60:
			if(projectile.owner!=command.Ints[1])return new NativeProjectileKillResult{Status=-1};ReferenceFallingDrop(projectile,new Vector2(command.Floats[0],command.Floats[1]),command.Ints[0]);
			break;
		case 61:
			if(projectile.owner!=command.Ints[3]||command.Ints[2]<0||command.Ints[2]>3)return new NativeProjectileKillResult{Status=-1};ReferenceHelperItemReturn(projectile,new Vector2(command.Floats[0],command.Floats[1]),command.Ints[0],command.Ints[1],(NewItemOwnership)command.Ints[2]);
			break;
		case 62:
			if(command.Ints[0]<0||command.Ints[0]>=Main.maxNPCs||command.Ints[1]<0||command.Ints[1]>255||command.Ints[2]<0||command.Ints[2]>255||command.Ints[3]<0||command.Ints[3]>255||command.Ints[4]<0||command.Ints[4]>255)return new NativeProjectileKillResult{Status=-1};ReferenceRainbowNpcColor(command.Ints[0],new Color(command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[4]));
			break;
		case 63:
			{Color color=Main.hslToRgb(projectile.ai[1],1f,0.5f);color.A=200;ReferenceRainbowSlimeDust(projectile,color);break;}
		case 64:
			if(command.Ints[0]>=command.Ints[1])return new NativeProjectileKillResult{Status=-1};result.Ints[0]=Main.rand.Next(command.Ints[0],command.Ints[1]);if(Environment.GetEnvironmentVariable("PROJECTILE_LAB_TRACE")=="1")Console.WriteLine("[PROJECTILE-K23-RNG] live type="+projectile.type+" range="+command.Ints[0]+".."+command.Ints[1]+" value="+result.Ints[0]);break;
		case 77:
			if(command.Ints[0]<0||command.Ints[0]>=Main.maxNPCs)return new NativeProjectileKillResult{Status=-1};
			if(command.Ints[3]!=0)Main.npc[command.Ints[0]].ai[3]=1f;
			if(command.Ints[1]==0)NPC.ShieldStrengthTowerSolar=command.Ints[2];else if(command.Ints[1]==1)NPC.ShieldStrengthTowerVortex=command.Ints[2];else if(command.Ints[1]==2)NPC.ShieldStrengthTowerNebula=command.Ints[2];else if(command.Ints[1]==3)NPC.ShieldStrengthTowerStardust=command.Ints[2];
			Main.npc[command.Ints[0]].netUpdate=true;NetMessage.SendData(101);break;
		case 78:
			if(command.Ints[0]<0||command.Ints[0]>=Main.player.Length)return new NativeProjectileKillResult{Status=-1};
			Main.player[command.Ints[0]].mount.UseAbility(Main.player[command.Ints[0]],new Vector2(command.Floats[0],command.Floats[1]),false);break;
		case 79:
			if(command.Ints[0]<0||command.Ints[0]>=Main.player.Length)return new NativeProjectileKillResult{Status=-1};
			Main.player[command.Ints[0]].mount.StopAbilityCharge();break;
		case 80:
			if(command.Ints[0]<0||command.Ints[0]>=Main.maxNPCs)return new NativeProjectileKillResult{Status=-1};
			Main.npc[command.Ints[0]].AddBuff(command.Ints[1],command.Ints[2]);break;
		case 66:
			if(command.Ints[0]<0||command.Ints[0]>=1000)return new NativeProjectileKillResult{Status=-1};
			Main.projectile[command.Ints[0]].ai[1]=1f;Main.projectile[command.Ints[0]].velocity=new Vector2(command.Floats[0],command.Floats[1]);Main.projectile[command.Ints[0]].netUpdate=true;break;
		case 67:
			if(command.Ints[0]<0||command.Ints[0]>=1000)return new NativeProjectileKillResult{Status=-1};
			Main.projectile[command.Ints[0]].timeLeft=command.Ints[1];break;
		case 68:
			result.Ints[0]=BitConverter.SingleToInt32Bits(Terraria.Audio.SoundEngine.PlayTrackedSound(SoundID.DD2_SkyDragonsFuryCircle,new Vector2(command.Floats[0],command.Floats[1])).ToFloat());break;
		case 69:
			if(command.Ints[0]<0||command.Ints[0]>=1000)return new NativeProjectileKillResult{Status=-1};
			Main.projectile[command.Ints[0]].localAI[0]=BitConverter.Int32BitsToSingle(command.Ints[1]);break;
		case 70:
			result.Ints[0]=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2]);break;
		case 65:
			Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2]);break;
		case 81:
			Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);break;
		default: throw new InvalidOperationException("Unknown projectile Kill command "+command.Kind);
		}
		return result;
	}

	private static void ExecuteAiStyle34Visual(Projectile projectile)
	{
		Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);
		if(projectile.type==167)
		{
			for(int i=0;i<400;i++){float speed=i<100?4f:i<200?8f:i<300?12f:16f;int index=Dust.NewDust(projectile.position,6,6,130,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=speed/(float)Math.Sqrt(x*x+y*y);x*=factor;y*=factor;Main.dust[index].velocity*=0.5f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}
		}
		else if(projectile.type==168)
		{
			for(int i=0;i<400;i++){float speed=2f*((float)i/100f);if(i>100)speed=10f;if(i>250)speed=13f;int index=Dust.NewDust(projectile.position,6,6,131,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=speed/(float)Math.Sqrt(x*x+y*y);if(i<=200){x*=factor;y*=factor;}else{x=x*factor*1.25f;y=y*factor*0.75f;}Main.dust[index].velocity*=0.5f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;if(i>100){Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}}
		}
		else if(projectile.type==169)
		{
			Vector2 direction=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2();float spokes=Main.rand.Next(5,9),outer=Main.rand.Next(12,17),inner=Main.rand.Next(3,7),steps=20f;
			for(float spoke=0f;spoke<spokes;spoke++){for(int side=0;side<2;side++){Vector2 edge=direction.RotatedBy((side==0?1f:-1f)*(MathF.PI*2f)/(spokes*2f));for(float step=0f;step<steps;step++){Vector2 vector=Vector2.Lerp(direction,edge,step/steps);float speed=MathHelper.Lerp(outer,inner,step/steps);int index=Dust.NewDust(projectile.position,6,6,133,0f,0f,100,default(Color),1.3f);Main.dust[index].velocity*=0.1f;Main.dust[index].noGravity=true;Main.dust[index].velocity+=vector*speed;}}direction=direction.RotatedBy(MathF.PI*2f/spokes);}
			for(float spoke=0f;spoke<spokes;spoke++){for(int side=0;side<2;side++){Vector2 edge=direction.RotatedBy((side==0?1f:-1f)*(MathF.PI*2f)/(spokes*2f));for(float step=0f;step<steps;step++){Vector2 vector=Vector2.Lerp(direction,edge,step/steps);float speed=MathHelper.Lerp(outer,inner,step/steps)/2f;int index=Dust.NewDust(projectile.position,6,6,133,0f,0f,100,default(Color),1.3f);Main.dust[index].velocity*=0.1f;Main.dust[index].noGravity=true;Main.dust[index].velocity+=vector*speed;}}direction=direction.RotatedBy(MathF.PI*2f/spokes);}
			for(int i=0;i<100;i++){int index=Dust.NewDust(projectile.position,6,6,132,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=outer/(float)Math.Sqrt(x*x+y*y);x*=factor;y*=factor;Main.dust[index].velocity*=0.5f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}
		}
		else if(projectile.type==170)
		{
			for(int i=0;i<400;i++){int dustType=133;float speed=16f;if(i>100){speed=11f;dustType=134;}if(i>200){speed=8f;dustType=133;}if(i>300){speed=5f;dustType=134;}int index=Dust.NewDust(projectile.position,6,6,dustType,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=speed/(float)Math.Sqrt(x*x+y*y);if(i>300){x=x*factor*0.7f;y*=factor;}else if(i>200){x*=factor;y=y*factor*0.7f;}else if(i>100){x=x*factor*0.7f;y*=factor;}else{x*=factor;y=y*factor*0.7f;}Main.dust[index].velocity*=0.5f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;if(Main.rand.Next(3)!=0){Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}}
		}
		else if(projectile.type==415)
		{
			Vector2 direction=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2();float spokes=Main.rand.Next(5,9),outer=(float)Main.rand.Next(10,15)*0.66f,inner=(float)Main.rand.Next(4,7)/2f;const int steps=30;
			for(int i=0;(float)i<(float)steps*spokes;i++){if(i%steps==0)direction=direction.RotatedBy(MathF.PI*2f/spokes);float speed=MathHelper.Lerp(inner,outer,(float)(i%steps)/(float)steps);int index=Dust.NewDust(projectile.position,6,6,130,0f,0f,100);Main.dust[index].velocity*=0.1f;Main.dust[index].velocity+=direction*speed;Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}
			for(int i=0;i<100;i++){float speed=i<30?(inner+outer)/2f:outer;int index=Dust.NewDust(projectile.position,6,6,130,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=speed/(float)Math.Sqrt(x*x+y*y);x*=factor;y*=factor;Main.dust[index].velocity*=0.5f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}
		}
		else if(projectile.type==416)
		{
			Vector2 origin=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2(),direction=origin;float points=Main.rand.Next(3,6)*2;const int steps=20;float sign=Main.rand.Next(2)==0?1f:-1f;bool alternate=true;
			for(int i=0;(float)i<(float)steps*points;i++){if(i%steps==0){direction=direction.RotatedBy(sign*(MathF.PI*2f/points));origin=direction;alternate=!alternate;}else{float angle=MathF.PI*2f/((float)steps*points);origin=origin.RotatedBy(angle*sign*3f);}float speed=MathHelper.Lerp(1f,8f,(float)(i%steps)/(float)steps);int index=Dust.NewDust(projectile.position,6,6,131,0f,0f,100,default(Color),1.4f);Main.dust[index].velocity*=0.1f;Main.dust[index].velocity+=origin*speed;if(alternate)Main.dust[index].scale=0.9f;Main.dust[index].noGravity=true;}
		}
		else if(projectile.type==417)
		{
			float angleX=(float)Main.rand.NextDouble()*(MathF.PI*2f),angleY=(float)Main.rand.NextDouble()*(MathF.PI*2f),speedX=4f+(float)Main.rand.NextDouble()*3f,speedY=4f+(float)Main.rand.NextDouble()*3f,max=Math.Max(speedX,speedY);
			for(int i=0;i<150;i++){int dustType=132;float speed=max;if(i>50){speed=speedY;dustType=133;}if(i>100){speed=speedX;dustType=132;}int index=Dust.NewDust(projectile.position,6,6,dustType,0f,0f,100);Vector2 vector=Main.dust[index].velocity;vector.Normalize();vector*=speed;if(i>100){vector.X*=0.5f;vector=vector.RotatedBy(angleX);}else if(i>50){vector.Y*=0.5f;vector=vector.RotatedBy(angleY);}Main.dust[index].velocity*=0.2f;Main.dust[index].velocity+=vector;if(i<=200){Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}}
		}
		else if(projectile.type==418)
		{
			Vector2 direction=((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2();float spokes=Main.rand.Next(5,12),outer=(float)Main.rand.Next(9,14)*0.66f,inner=(float)Main.rand.Next(2,4)*0.66f,steps=15f;
			for(float spoke=0f;spoke<spokes;spoke++){for(int side=0;side<2;side++){Vector2 edge=direction.RotatedBy((side==0?1f:-1f)*(MathF.PI*2f)/(spokes*2f));for(float step=0f;step<steps;step++){Vector2 vector=Vector2.SmoothStep(direction,edge,step/steps);float speed=MathHelper.SmoothStep(outer,inner,step/steps);int index=Dust.NewDust(projectile.position,6,6,134,0f,0f,100,default(Color),1.3f);Main.dust[index].velocity*=0.1f;Main.dust[index].noGravity=true;Main.dust[index].velocity+=vector*speed;}}direction=direction.RotatedBy(MathF.PI*2f/spokes);}
			for(int i=0;i<120;i++){float speed=outer;int dustType=133;if(i<80)speed=inner-0.5f;else dustType=131;int index=Dust.NewDust(projectile.position,6,6,dustType,0f,0f,100);float x=Main.dust[index].velocity.X,y=Main.dust[index].velocity.Y;if(x==0f&&y==0f)x=1f;float factor=speed/(float)Math.Sqrt(x*x+y*y);x*=factor;y*=factor;Main.dust[index].velocity*=0.2f;Main.dust[index].velocity.X+=x;Main.dust[index].velocity.Y+=y;Main.dust[index].scale=1.3f;Main.dust[index].noGravity=true;}
		}
	}

	private static void ExecuteFinalLegacyVisual(Projectile projectile)
	{
		if(projectile.type==1023)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.DeadCellsBarrelLauncherExplode,projectile.position);ParticleOrchestrator.RequestParticleSpawn(true,ParticleOrchestraType.DeadCellsBarrelExplosion,new ParticleOrchestraSettings{PositionInWorld=projectile.Center});
			for(int i=0;i<8;i++){Gore gore=Gore.NewGoreDirect(projectile.Center+Main.rand.NextVector2Circular(projectile.width,projectile.height)*0.125f,Vector2.Zero,61+Main.rand.Next(3));gore.velocity=(MathF.PI*2f*i/8f).ToRotationVector2()*Main.rand.NextFloat()*8f;}
			for(int i=0;i<40;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31);dust.velocity=projectile.DirectionTo(dust.position).SafeNormalize(Vector2.Zero)*Main.rand.NextFloat()*8f;}
		}
		else if(projectile.type==312)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<30;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f).velocity*=1.4f;for(int i=0;i<20;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),3.5f);dust.noGravity=true;dust.velocity*=7f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=3f;}
			for(int pass=0;pass<2;pass++){float scale=pass==0?0.4f:0.8f;int[] xs={1,-1,1,-1},ys={1,1,-1,-1};for(int i=0;i<4;i++){Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=scale;gore.velocity.X+=xs[i];gore.velocity.Y+=ys[i];}}
		}
		else if(projectile.type==246)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item14,projectile.position);for(int i=0;i<10;i++)Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,31,0f,0f,100,default(Color),1.5f).velocity*=0.9f;for(int i=0;i<5;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),2.5f);dust.noGravity=true;dust.velocity*=3f;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,6,0f,0f,100,default(Color),1.5f).velocity*=2f;}Gore gore=Gore.NewGoreDirect(projectile.position,Vector2.Zero,Main.rand.Next(61,64));gore.velocity*=0.3f;gore.velocity.X+=Main.rand.Next(-1,2);gore.velocity.Y+=Main.rand.Next(-1,2);
		}
		else if(projectile.type==69||projectile.type==70||projectile.type==621)
		{
			Terraria.Audio.SoundEngine.PlaySound(13,(int)projectile.position.X,(int)projectile.position.Y);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,13);int dustType=projectile.type==69?33:projectile.type==70?52:266;for(int i=0;i<30;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,dustType,0f,-2f,0,default(Color),1.1f);dust.alpha=100;dust.velocity.X*=1.5f;dust.velocity*=3f;}
		}
		else if(projectile.type==114||projectile.type==115)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=4;i<31;i++){if(projectile.type==114&&Main.rand.Next(128)<projectile.alpha)continue;float x=projectile.oldVelocity.X*(30f/i),y=projectile.oldVelocity.Y*(30f/i);Dust dust=Dust.NewDustDirect(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,27,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.4f);dust.noGravity=true;dust.velocity*=0.5f;Dust.NewDustDirect(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,27,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),0.9f).velocity*=0.5f;}
		}
		else if(projectile.type==116)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=4;i<31;i++){float x=projectile.oldVelocity.X*(30f/i),y=projectile.oldVelocity.Y*(30f/i);Dust.NewDustDirect(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,64,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.8f).noGravity=true;Dust.NewDustDirect(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,64,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.4f).noGravity=true;}
		}
		else if(projectile.type==173)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=4;i<24;i++){float x=projectile.oldVelocity.X*(30f/i),y=projectile.oldVelocity.Y*(30f/i);int choice=Main.rand.Next(3),dustType=choice==0?15:choice==1?57:58;Dust dust=Dust.NewDustDirect(new Vector2(projectile.position.X-x,projectile.position.Y-y),8,8,dustType,projectile.oldVelocity.X*0.2f,projectile.oldVelocity.Y*0.2f,100,default(Color),1.8f);dust.velocity*=1.5f;dust.noGravity=true;}
		}
		else if(projectile.type==132||projectile.type==156)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);int dustType=projectile.type==132?107:73,alpha=projectile.type==132?100:255;for(int i=4;i<31;i++){float x=projectile.oldVelocity.X*(30f/i),y=projectile.oldVelocity.Y*(30f/i);Dust dust=Dust.NewDustDirect(new Vector2(projectile.oldPosition.X-x,projectile.oldPosition.Y-y),8,8,dustType,projectile.oldVelocity.X,projectile.oldVelocity.Y,alpha,default(Color),1.8f);dust.noGravity=true;dust.velocity*=0.5f;dust=Dust.NewDustDirect(new Vector2(projectile.oldPosition.X-x,projectile.oldPosition.Y-y),8,8,dustType,projectile.oldVelocity.X,projectile.oldVelocity.Y,alpha,default(Color),1.4f);dust.velocity*=0.05f;if(projectile.type==156)dust.noGravity=true;}
		}
		else if(projectile.type==157)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item10,projectile.position);for(int i=4;i<31;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,107,projectile.oldVelocity.X,projectile.oldVelocity.Y,100,default(Color),1.8f);dust.noGravity=true;dust.velocity*=0.5f;}
		}
		else if(projectile.type==370)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item4,projectile.position);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,13);for(int i=0;i<30;i++){Vector2 vector=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));vector.Normalize();Gore gore=Gore.NewGoreDirect(projectile.Center+vector*10f,vector*Main.rand.Next(4,9)*0.66f+Vector2.UnitY*1.5f,331,Main.rand.Next(40,141)*0.01f);gore.sticky=false;}
		}
		else if(projectile.type==371)
		{
			Terraria.Audio.SoundEngine.PlaySound(13,(int)projectile.position.X,(int)projectile.position.Y);Terraria.Audio.SoundEngine.PlaySound(SoundID.Item16,projectile.position);for(int i=0;i<5;i++)Dust.NewDust(projectile.position,projectile.width,projectile.height,13);for(int i=0;i<30;i++){Vector2 vector=new Vector2(Main.rand.Next(-10,11),Main.rand.Next(-10,11));vector.Normalize();vector*=0.4f;Gore gore=Gore.NewGoreDirect(projectile.Center+vector*10f,vector*Main.rand.Next(4,9)*0.66f+Vector2.UnitY*1.5f,Main.rand.Next(435,438),Main.rand.Next(20,100)*0.01f);gore.sticky=false;}
		}
		else if(projectile.type==936)
		{
			Terraria.Audio.SoundEngine.PlaySound(SoundID.Item21,projectile.position);for(int i=0;i<20;i++){Color color=Main.hslToRgb(0.7f+0.2f*Main.rand.NextFloat(),1f,0.7f);color.A/=2;Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,4,0f,0f,150,color).velocity*=1.5f;color=Main.hslToRgb(0.7f+0.2f*Main.rand.NextFloat(),1f,0.5f);color.A/=2;Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,4,0f,0f,150,color,1.8f);dust.velocity*=3f;dust.noGravity=true;}
		}
		else throw new InvalidOperationException("Unsupported final legacy visual type "+projectile.type);
	}

	private static void ExecuteVelocityCloudRecipe(ref NativeProjectileKillCommand command)
	{
		int recipe=command.Ints[0],count=recipe==17?40:50,dustType=recipe==16?211:recipe==17?4:324,alpha=recipe==17?175:75;
		float scale=recipe==16?1.2f:recipe==17?1.6f:1.25f,velocityScale=recipe==18?0.8f:1f;
		Color color=recipe==17?new Color(0,80,255,100):default(Color);Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);Vector2 center=new Vector2(command.Floats[0]+command.Ints[2]*0.5f,command.Floats[1]+command.Ints[3]*0.5f);Vector2 velocity=new Vector2(command.Floats[6],command.Floats[7]);
		for(int i=0;i<count;i++)
		{
			int index=Dust.NewDust(position,command.Ints[2],command.Ints[3],dustType,0f,0f,alpha,color,scale);Dust dust=Main.dust[index];
			if(Main.rand.Next(2)==0)dust.alpha+=25;if(Main.rand.Next(2)==0)dust.alpha+=25;if(Main.rand.Next(2)==0)dust.alpha+=25;
			if(Main.rand.Next(2)==0)dust.scale=recipe==18?0.8f:0.6f;else dust.noGravity=true;
			dust.velocity*=0.3f;dust.velocity+=velocity*velocityScale;dust.velocity*=1f+Main.rand.Next(-100,101)*0.01f;dust.velocity.X+=Main.rand.Next(-50,51)*0.015f;dust.velocity.Y+=Main.rand.Next(-50,51)*0.015f;dust.position=center;
			if(recipe==18)switch(Main.rand.Next(6)){case 0:dust.color=new Color(255,255,220);break;case 1:dust.color=new Color(230,255,255);break;case 2:dust.color=new Color(255,210,255);break;default:dust.color=new Color(225,210,255);break;}
		}
	}

	private static void FinalizeSweep()
	{
		int[] gemTypes={121,122,123,124,125,126,597};
		foreach(int type in gemTypes)for(int bits=0;bits<1024;bits++)
		{
			Projectile p=DirtyProjectile();p.type=type;p.aiStyle=0;p.timeLeft=37;p.penetrate=3;p.maxPenetrate=5;p.armorPenetration=7;p.ai[0]=IntBitsToFloat(bits);
			CompareFinalize(p,"gem type="+type+" bits="+bits);
		}
		foreach(int style in new[]{93,113})foreach(int type in new[]{1,1024})foreach(Vector2 velocity in new[]{new Vector2(3f,4f),new Vector2(-2f,5f),Vector2.Zero})
		{
			Projectile p=DirtyProjectile();p.type=type;p.aiStyle=style;p.velocity=velocity;
			CompareFinalize(p,"style="+style+" type="+type+" velocity="+velocity);
		}
	}

	private static void CompareFinalize(Projectile p,string detail)
	{
		NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux aux=default,csharpAux=default;
		Pack(p,ref before,ref aux);p.FinalizeProjectile();Pack(p,ref csharp,ref csharpAux);
		int status=trs_projectile_finalize_detached(&before,out rust);_finalizeCalls++;
		if(status!=0||!RecordEqual(ref csharp,ref rust)){Fail(-1,"finalize "+detail+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust));throw new InvalidOperationException("Projectile finalize mismatch");}
	}

	internal static void SetDefaults(Projectile projectile,int type,Action<int> reference)
	{
		if(!On){reference(type);return;}
		Ensure();
		NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux beforeAux=default,csharpAux=default,rustAux;
		Pack(projectile,ref before,ref beforeAux);
		byte correctSlopeCollision=B(Main.projPet[type]);
		// The reference runs first so its exception and RNG behavior remain exactly the managed game's behavior.
		reference(type);
		Pack(projectile,ref csharp,ref csharpAux);
		int max=RandomScaleMax(type);
		int draw=max==0?-1:(int)Math.Round((csharp.Scale-1f)*100f);
		int status=trs_projectile_set_defaults_detached(&before,&beforeAux,type,draw,correctSlopeCollision,out rust,out rustAux);
		_defaultCalls++;
		bool mismatch=status!=0||!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux);
		if(mismatch)Fail(-1,"SetDefaults type="+type+" draw="+draw+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux)+" flags1="+csharp.Flags1.ToString("X8")+"/"+rust.Flags1.ToString("X8"));
		if(status==0){_lastDefaultsProjectile=projectile;_lastDefaultsRecord=rust;_lastDefaultsAux=rustAux;}
		if(status==0&&Live)Apply(projectile,ref rust,ref rustAux);
	}

	internal static void FinalizeProjectile(Projectile projectile,Action reference)
	{
		if(!On){reference();return;}
		Ensure();
		NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux aux=default,csharpAux=default;
		Pack(projectile,ref before,ref aux);reference();Pack(projectile,ref csharp,ref csharpAux);
		int status=trs_projectile_finalize_detached(&before,out rust);_finalizeCalls++;
		if(status!=0||!RecordEqual(ref csharp,ref rust))Fail(-1,"FinalizeProjectile status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust));
		if(status==0&&Live)Apply(projectile,ref rust,ref aux);
	}

	internal static void TransformType(Projectile projectile,int type,Action<int> reference)
	{
		if(!On){reference(type);return;}
		NativeProjectileRecord before=default,csharp=default,rust;NativeProjectileAux aux=default,csharpAux=default;
		Pack(projectile,ref before,ref aux);reference(type);Pack(projectile,ref csharp,ref csharpAux);
		int status=trs_projectile_transform_detached(&before,type,out rust);_transformCalls++;
		if(status!=0||!RecordEqual(ref csharp,ref rust))Fail(-1,"TransformType type="+type+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust));
		if(status==0&&Live)Apply(projectile,ref rust,ref aux);
	}

	internal static int FindOldestProjectile(Func<int> reference)
	{
		if(!On)return reference();
		if(!SyncFromManaged(-1,"FindOldestProjectile"))return reference();
		int csharp=reference();int rust=trs_projectile_find_oldest();_oldestCalls++;
		if(csharp!=rust)Fail(-1,"FindOldestProjectile csharp="+csharp+" rust="+rust);
		return Live?rust:csharp;
	}

	internal static bool TryLookup(ProjectileKey key,TryLookupReference reference,out Projectile projectile)
	{
		bool csharp=reference(key,out Projectile csharpProjectile);
		if(!On){projectile=csharpProjectile;return csharp;}
		if(!SyncFromManaged(-1,"TryLookup")){projectile=csharpProjectile;return csharp;}
		int status=trs_projectile_lookup((uint)key,out int index);_lookupCalls++;bool rust=status==1;Projectile rustProjectile=rust&&index>=0&&index<Main.projectile.Length?Main.projectile[index]:null;
		if(status<0||rust!=csharp||(rust&&!object.ReferenceEquals(rustProjectile,csharpProjectile)))Fail(-1,"TryLookup key="+(uint)key+" status="+status+" csharp="+csharp+" index="+index);
		projectile=Live&&status>=0?rustProjectile:csharpProjectile;return Live&&status>=0?rust:csharp;
	}

	internal static void ClearAll(Action reference)
	{
		if(!On){reference();return;}
		if(!SyncFromManaged(-1,"ClearAll")){reference();return;}
		reference();int status=trs_projectile_clear_all();_clearCalls++;ImportTileFlags();
		if(status!=0)Fail(-1,"ClearAll status="+status);else CompareStore(-1,"ClearAll");
	}

	internal static Projectile NewProjectileSetup(ProjectileKey key,Func<ProjectileKey,Projectile> reference)
	{
		if(!On)return reference(key);
		Ensure();PackManaged();
		fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
			if(trs_projectile_import_all(r,a,g,k,Slots)!=0){Fail(-1,"setup import failed");return reference(key);}
		UnifiedRandomBridge.BeginIntCapture();Projectile result;int[] draws;
		try{result=reference(key);}finally{draws=UnifiedRandomBridge.EndIntCapture();}
		int spawner=(int)key==0?Main.myPlayer:key.Spawner;int status,actual,used;
		fixed(int* d=draws)status=trs_projectile_setup(spawner,(uint)key,Main.NoPooling?(byte)1:(byte)0,Terraria.Testing.DebugOptions.Shared_RandomizeProjectileSlots?(byte)1:(byte)0,d,draws.Length,out actual,out used);
		_setupCalls++;
		PackManaged();ExportRoundTrip(-1,"setup export");
		if(status!=0||actual!=result.whoAmI||used!=draws.Length){Fail(-1,"NewProjectileSetup status="+status+" expected="+result.whoAmI+" actual="+actual+" draws="+draws.Length+"/"+used);return result;}
		for(int i=0;i<Slots;i++)if(!RecordEqual(ref _records[i],ref _roundRecords[i])||!AuxEqual(ref _aux[i],ref _roundAux[i])){Fail(-1,"NewProjectileSetup slot "+i+" differs");break;}
		for(int i=0;i<Slots;i++)if(_generations[i]!=_roundGenerations[i]){Fail(-1,"NewProjectileSetup generation "+i+" differs");break;}
		for(int i=0;i<_keys.Length;i++)if(_keys[i]!=_roundKeys[i]){Fail(-1,"NewProjectileSetup key map "+i+" differs");break;}
		return result;
	}

	internal static int NewProjectile(IEntitySource source,float x,float y,float speedX,float speedY,int type,int damage,float knockBack,int owner,float ai0,float ai1,float ai2,NewProjectileModifier modifier,NewProjectileReference reference)
	{
		if(!On)return reference(source,x,y,speedX,speedY,type,damage,knockBack,owner,ai0,ai1,ai2,modifier);
		_lastDefaultsProjectile=null;
		int index=reference(source,x,y,speedX,speedY,type,damage,knockBack,owner,ai0,ai1,ai2,modifier);
		if(index<0||index>=Slots)return index;
		Projectile projectile=Main.projectile[index];
		if(!object.ReferenceEquals(projectile,_lastDefaultsProjectile)){Fail(-1,"NewProjectile did not observe its SetDefaults boundary type="+type+" index="+index);return index;}
		NativeProjectileSpawnInputs input=BuildSpawnInputs(source,projectile,x,y,speedX,speedY,type,damage,knockBack,owner,ai0,ai1,ai2);
		NativeProjectileRecord rust;NativeProjectileAux rustAux;int[] cooldowns=null;
		if(input.CopyOwnerCooldowns!=0)cooldowns=Main.player[projectile.owner].meleeNPCHitCooldown;
		int status;NativeProjectileRecord defaultsRecord=_lastDefaultsRecord;NativeProjectileAux defaultsAux=_lastDefaultsAux;
		fixed(int* c=cooldowns)status=trs_projectile_spawn_initialize_detached(&defaultsRecord,&defaultsAux,&input,c,cooldowns==null?0:cooldowns.Length,out rust,out rustAux);
		_spawnCalls++;
		if(Environment.GetEnvironmentVariable("PROJECTILE_LAB_TRACE")=="1"){int sourceType=-1;if(source is EntitySource_Parent parent&&parent.Entity is Projectile parentProjectile)sourceType=parentProjectile.type;Console.WriteLine("[PROJECTILE-LAB-SPAWN] call="+_spawnCalls+" type="+type+" sourceType="+sourceType+" owner="+owner+" index="+index);}
		NativeProjectileRecord csharp=default;NativeProjectileAux csharpAux=default;Pack(projectile,ref csharp,ref csharpAux);
		if(modifier!=null){_modifierCommands++;rust=csharp;rustAux=csharpAux;}
		else if(status!=0||!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux))Fail(-1,"NewProjectile type="+type+" status="+status+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux));
		if(status==0&&Live&&modifier==null)Apply(projectile,ref rust,ref rustAux);
		return index;
	}

	private static NativeProjectileSpawnInputs BuildSpawnInputs(IEntitySource source,Projectile projectile,float x,float y,float speedX,float speedY,int type,int damage,float knockBack,int owner,float ai0,float ai1,float ai2)
	{
		NativeProjectileSpawnInputs input=default;input.X=x;input.Y=y;input.SpeedX=speedX;input.SpeedY=speedY;input.Type=type;input.Damage=damage;input.KnockBack=knockBack;input.Owner=projectile.owner;input.MyPlayer=Main.myPlayer;input.Ai[0]=ai0;input.Ai[1]=ai1;input.Ai[2]=ai2;input.Wet=B(projectile.wet);input.HoneyWet=B(projectile.honeyWet);input.ShimmerWet=B(projectile.shimmerWet);input.SourceTagEffectType=-1;input.Random0=-1;input.Random1=-1;input.FrameRandom=type==249?projectile.frame:-1;
		if(source is EntitySource_ItemUse itemUse)
		{
			Item item=itemUse.Item;if(ItemID.Sets.UniqueTagEffects[item.type]!=null)input.SourceTagEffectType=item.type;input.SourceBonusTagDamage=item.bonusTagDamage;input.SourceArmorPenetration=item.armorPenetration;
			if(item.type==2269&&itemUse.Entity is Player player)input.SourceBonusCritChance=player.revolverCritChanceBonus;
			if(projectile.minion&&ProjectileID.Sets.TrackMinionSpawnFromItemUse[type])input.SourceMinionInfo=1;
		}
		if(source is EntitySource_Parent parent)
		{
			if(parent.Entity is Projectile sourceProjectile){input.SourceTagEffectType=sourceProjectile.tagEffectType;input.SourceBonusTagDamage=sourceProjectile.bonusTagDamage;input.SourceArmorPenetration=sourceProjectile.armorPenetration;input.SourceBonusCritChance=sourceProjectile.bonusCritChance;input.BannerId=sourceProjectile.bannerIdToRespondTo;}
			else if(parent.Entity is NPC npc)input.BannerId=BannerSystem.NPCtoBanner(npc.BannerID());
		}
		if(projectile.owner==Main.myPlayer)
		{
			switch(type){case 206:input.Random0=(int)Math.Round(projectile.ai[0]/0.0005f);input.Random1=(int)Math.Round(projectile.ai[1]/0.0005f);break;case 335:input.Random0=(int)projectile.ai[1];break;case 358:case 406:input.Random0=(int)Math.Round(projectile.ai[1]*10f);break;}
			input.CopyOwnerCooldowns=B(ProjectileID.Sets.CopiesOwnerAttackCDToLocalImmunityOnSpawn[type]);input.OwnerSetSquireT2=B(type==680&&Main.player[projectile.owner].setSquireT2);
		}
		return input;
	}

	private static Projectile DirtyProjectile()
	{
		var p=new Projectile();p.whoAmI=17;p.key=(ProjectileKey)0x12345678u;p.oldPosition=new Vector2(9.25f,-7.5f);p.oldVelocity=new Vector2(-3.5f,4.75f);p.oldDirection=-1;p.direction=-1;p.shimmerWet=true;p.honeyWet=true;p.customHitbox=new object();
		p.oldPos=new Vector2[120];p.oldRot=new float[120];p.oldSpriteDirection=new int[120];p.oldPos[119]=new Vector2(33f,44f);p.oldRot[119]=1.25f;p.oldSpriteDirection[119]=-1;
		for(int i=0;i<p.localNPCImmunity.Length;i++)p.localNPCImmunity[i]=i+1;for(int i=0;i<p.playerImmune.Length;i++){p.playerImmune[i]=i+2;p.netSyncSkippedForPlayer[i]=true;}
		LightningField.SetValue(p,(Vector2?)new Vector2(12f,13f));return p;
	}

	private static int RandomScaleMax(int type)=>type==1001?51:(type==221||type==729||type==976||type==977||type==1045?30:0);
	private static int FindSeed(int max,int wanted){for(int seed=0;seed<1000000;seed++){var probe=new UnifiedRandom(seed);if(probe.Next(max)==wanted)return seed;}throw new InvalidOperationException("No seed for Next("+max+")=="+wanted);}

	private static void LifecycleChecks(long tick)
	{
		int expectedOldest=ActiveSlots,oldestTime=9999999;
		for(int i=0;i<ActiveSlots;i++)if((_records[i].Flags0&1u)==0&&_records[i].TimeLeft<oldestTime){expectedOldest=i;oldestTime=_records[i].TimeLeft;}
		int actualOldest=trs_projectile_find_oldest();_oldestCalls++;
		if(actualOldest!=expectedOldest)Fail(tick,"oldest expected="+expectedOldest+" actual="+actualOldest);

		for(int i=0;i<ActiveSlots;i++)
		{
			if(_records[i].Active==0)continue;
			int status=trs_projectile_lookup(_records[i].Key,out int actual);_lookupCalls++;
			int spawner=(int)(_records[i].Key&255u),keyIndex=(int)((_records[i].Key>>8)&1023u);
			int expected=_keys[spawner*Slots+keyIndex];
			bool expectedFound=expected>=0&&expected<Slots&&_records[expected].Key==_records[i].Key;
			if(status!=(expectedFound?1:0)||(expectedFound&&actual!=expected)){Fail(tick,"lookup slot="+i+" expected="+(expectedFound?expected:-1)+" status="+status+" actual="+actual);break;}
		}

		if(_ticks==1)
		{
			int expected=ActiveSlots;
			for(int i=0;i<ActiveSlots;i++)if(_records[i].Active==0){expected=i;break;}
			if(expected==ActiveSlots)expected=expectedOldest;
			int oldGeneration=_generations[expected];
			int status=trs_projectile_allocate(Main.myPlayer,0,out int actual);_allocateCalls++;
			ExportRoundTrip(tick,"allocate export");
			uint expectedKey=(uint)(Main.myPlayer&255)|((uint)expected&1023u)<<8|((uint)(oldGeneration+1)&16383u)<<18;
			if(status!=0||actual!=expected||_roundRecords[expected].Present!=1||_roundRecords[expected].WhoAmI!=expected||_roundRecords[expected].Key!=expectedKey)
				Fail(tick,"allocate expected="+expected+"/"+expectedKey+" actual="+actual+"/"+_roundRecords[Math.Max(0,Math.Min(ActiveSlots,actual))].Key+" status="+status);
			int lookupStatus=trs_projectile_lookup(expectedKey,out int lookupIndex);_lookupCalls++;
			if(lookupStatus!=1||lookupIndex!=expected)Fail(tick,"synthetic lookup expected="+expected+" status="+lookupStatus+" actual="+lookupIndex);
			RestoreNative(tick);

			status=trs_projectile_clear_all();_clearCalls++;
			ExportRoundTrip(tick,"clear export");
			if(status!=0)Fail(tick,"clear failed status="+status);
			for(int i=0;i<ActiveSlots;i++)if(_roundRecords[i].Present!=1||_roundRecords[i].Active!=0||_roundRecords[i].WhoAmI!=i){Fail(tick,"clear slot "+i+" differs");break;}
			for(int i=0;i<Slots;i++)if(_roundGenerations[i]!=0){Fail(tick,"clear generation "+i+" not zero");break;}
			for(int i=0;i<_roundKeys.Length;i++)if(_roundKeys[i]!=0){Fail(tick,"clear key "+i+" not zero");break;}
			if(!RecordEqual(ref _roundRecords[ActiveSlots],ref _records[ActiveSlots])||!AuxEqual(ref _roundAux[ActiveSlots],ref _aux[ActiveSlots]))Fail(tick,"clear changed sentinel");
			RestoreNative(tick);
			UpdatePlanChecks(tick);
			UpdateLifetimeChecks(tick);
			UpdateTrailChecks(tick);
			UpdateLiquidChecks(tick);
			UpdateCommonChecks(tick);
			MovementSetupChecks(tick);
			CollisionResponseChecks(tick);
			CollisionResponseD3Checks(tick);
			NetworkChecks(tick);
			SchedulerChecks(tick);
			AiPureChecks(tick);
			if(Environment.GetEnvironmentVariable("PROJECTILE_AI_ONLY")=="1"){RunAiKillSweep(tick);RunUpdateBoundarySweep(tick);}
		}
	}

	// Plan 51: the kill checkpoint is only as wide as the fixtures that reach a kill. For every type that production routes to a
	// native AI pump (context, simple, 145 or 192), run managed and native AI tick by tick from the managed state until the managed
	// AI kills it or the budget runs out. Each tick is an ordinary laboratory case, so its record comparison and the kill
	// checkpoint both apply. Laboratory only (AI-only runs): the managed reference mutates players and NPCs it touches.
	// Plan 51, site 719: one detached projectile per type, updated once by the managed reference and once by the native scheduler from
	// the same record and seed, tick by tick from the managed result. The boundary sequences (AI, Damage, Kill at Update's top level)
	// must match kind for kind and record for record. Laboratory only, like the kill sweep.
	private static bool _updateSweepDone;private static int _updateSweepTypes,_updateSweepTicks,_updateSweepBoundaries,_updateSweepBoundaryFailures,_updateSweepFinalDivergences,_updateSweepSkipped;
	private static readonly SortedSet<int> _updateSweepFailedStyles=new SortedSet<int>(),_updateSweepFinalStyles=new SortedSet<int>(),_updateSweepSkippedStyles=new SortedSet<int>(),_updateSweepBoundaryKinds=new SortedSet<int>();
	private static void RunUpdateBoundarySweep(long tick)
	{
		if(_updateSweepDone)return;_updateSweepDone=true;int budget=60;string budgetText=Environment.GetEnvironmentVariable("PROJECTILE_UPDATE_SWEEP_TICKS");if(budgetText!=null)budget=int.Parse(budgetText);
		for(int type=1;type<ProjectileID.Count;type++)if(SweepTypeSelected(type))
		{
			Projectile p=new Projectile();p.SetDefaults(type);p.active=true;p.whoAmI=777;p.owner=0;p.position=new Vector2(Main.spawnTileX*16f,120*16f);p.velocity=new Vector2(3f,-1f);
			NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(p,ref record,ref aux);_updateSweepTypes++;bool boundaryReported=false,finalReported=false;
			try{for(int k=0;k<budget;k++)if(!RunUpdateBoundaryTick(type,k,ref record,ref aux,ref boundaryReported,ref finalReported))break;}
			catch(Exception exception){_updateSweepSkipped++;_updateSweepSkippedStyles.Add(record.AiStyle);Console.Error.WriteLine("[PROJECTILE] update boundary sweep type="+type+" style="+record.AiStyle+" skipped: "+exception.GetType().Name+": "+exception.Message);}
		}
		Console.Error.WriteLine("[PROJECTILE] update boundary sweep types="+_updateSweepTypes+" ticks="+_updateSweepTicks+" boundaries="+_updateSweepBoundaries+" kinds="+string.Join(",",_updateSweepBoundaryKinds)+" boundaryFailures="+_updateSweepBoundaryFailures+" failedStyles="+string.Join(",",_updateSweepFailedStyles)+" finalDivergences="+_updateSweepFinalDivergences+" finalStyles="+string.Join(",",_updateSweepFinalStyles)+" skipped="+_updateSweepSkipped+" skippedStyles="+string.Join(",",_updateSweepSkippedStyles));
	}

	private static bool RunUpdateBoundaryTick(int type,int k,ref NativeProjectileRecord record,ref NativeProjectileAux aux,ref bool boundaryReported,ref bool finalReported)
	{
		bool[] activeBefore=new bool[Main.projectile.Length];for(int i=0;i<activeBefore.Length;i++)activeBefore[i]=Main.projectile[i].active;
		WorldItem[] savedItems=Main.item;Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;Projectile[] savedProjectiles=Main.projectile;UnifiedRandom saved=Main.rand;bool untracked=false;
		Player sweepOwner=Main.player[0];int savedNumMinions=sweepOwner.numMinions;float savedSlotsMinions=sweepOwner.slotsMinions;
		Projectile managed=new Projectile(),native=new Projectile();NativeProjectileRecord managedRecord=record,nativeRecord=record;NativeProjectileAux managedAux=aux,nativeAux=aux;Apply(managed,ref managedRecord,ref managedAux);Apply(native,ref nativeRecord,ref nativeAux);
		NativeProjectileRecord managedAfter=default,nativeAfter=default;NativeProjectileAux managedAfterAux=default,nativeAfterAux=default;
		try
		{
			_updateBoundaryManaged.Clear();_updateBoundaryNative.Clear();FreshEffectArrays(savedItems,savedDust,savedGore);
			UnifiedRandom first=new UnifiedRandom(13579+k);UnifiedRandomBridge.BeginUntracked(first);untracked=true;Main.rand=first;
			Main.projectile=SweepProjectiles(managed);_updateBoundaryTarget=managed;_updateBoundaryDepth=0;try{managed.__PortDiagUpdateReference(777);}finally{_updateBoundaryTarget=null;_updateBoundaryDepth=0;Main.projectile=savedProjectiles;}
			Pack(managed,ref managedAfter,ref managedAfterAux);UnifiedRandomBridge.EndUntracked();untracked=false;
			for(int i=0;i<activeBefore.Length;i++)if(!activeBefore[i]&&Main.projectile[i].active)Main.projectile[i].active=false;FreshEffectArrays(savedItems,savedDust,savedGore);sweepOwner.numMinions=savedNumMinions;sweepOwner.slotsMinions=savedSlotsMinions;
			UnifiedRandom second=new UnifiedRandom(13579+k);UnifiedRandomBridge.BeginUntracked(second);untracked=true;Main.rand=second;
			// Harness control: the managed reference on both sides. Whatever still differs comes from state the two runs share.
			if(Environment.GetEnvironmentVariable("PROJECTILE_UPDATE_SWEEP_CONTROL")=="managed-twice"){List<UpdateBoundary> firstRun=new List<UpdateBoundary>(_updateBoundaryManaged);_updateBoundaryManaged.Clear();Main.projectile=SweepProjectiles(native);_updateBoundaryTarget=native;_updateBoundaryDepth=0;try{native.__PortDiagUpdateReference(777);}finally{_updateBoundaryTarget=null;_updateBoundaryDepth=0;Main.projectile=savedProjectiles;}_updateBoundaryNative.AddRange(_updateBoundaryManaged);_updateBoundaryManaged.Clear();_updateBoundaryManaged.AddRange(firstRun);}else{Main.projectile=SweepProjectiles(native);_updateBoundaryNativeArmed=true;try{RunBatchScheduler();}finally{_updateBoundaryNativeArmed=false;Main.projectile=savedProjectiles;}}
			Pack(native,ref nativeAfter,ref nativeAfterAux);UnifiedRandomBridge.EndUntracked();untracked=false;
		}
		finally{sweepOwner.numMinions=savedNumMinions;sweepOwner.slotsMinions=savedSlotsMinions;if(untracked)UnifiedRandomBridge.EndUntracked();Main.rand=saved;Main.projectile=savedProjectiles;Main.item=savedItems;Main.dust=savedDust;Main.gore=savedGore;for(int i=0;i<activeBefore.Length;i++)if(!activeBefore[i]&&Main.projectile[i].active)Main.projectile[i].active=false;}
		_updateSweepTicks++;
		string failure=null;
		if(_updateBoundaryManaged.Count!=_updateBoundaryNative.Count)failure="count managed="+BoundaryKinds(_updateBoundaryManaged)+" native="+BoundaryKinds(_updateBoundaryNative);
		else for(int i=0;i<_updateBoundaryManaged.Count&&failure==null;i++)
		{
			UpdateBoundary m=_updateBoundaryManaged[i],n=_updateBoundaryNative[i];
			if(m.Kind!=n.Kind)failure="kind managed="+BoundaryKinds(_updateBoundaryManaged)+" native="+BoundaryKinds(_updateBoundaryNative);
			else if(!RecordEqual(ref n.Record,ref m.Record)||!AuxEqual(ref n.Aux,ref m.Aux))failure="boundary="+i+" kind="+m.Kind+" recordByte="+FirstRecordDifference(ref n.Record,ref m.Record)+" auxByte="+FirstAuxDifference(ref n.Aux,ref m.Aux)+" managed="+m.Record.PositionX+","+m.Record.PositionY+" v="+m.Record.VelocityX+","+m.Record.VelocityY+" native="+n.Record.PositionX+","+n.Record.PositionY+" v="+n.Record.VelocityX+","+n.Record.VelocityY+" start="+record.PositionX+","+record.PositionY+" v="+record.VelocityX+","+record.VelocityY+" minionPos="+m.Record.MinionPos+"/"+n.Record.MinionPos;
		}
		if(failure==null){_updateSweepBoundaries+=_updateBoundaryManaged.Count;foreach(UpdateBoundary b in _updateBoundaryManaged)_updateSweepBoundaryKinds.Add(b.Kind);}
		else{_updateSweepBoundaryFailures++;_updateSweepFailedStyles.Add(record.AiStyle);if(!boundaryReported){boundaryReported=true;Console.Error.WriteLine("[PROJECTILE] UPDATE-BOUNDARY type="+type+" style="+record.AiStyle+" tick="+k+" "+failure);}}
		if(!RecordEqual(ref nativeAfter,ref managedAfter)||!AuxEqual(ref nativeAfterAux,ref managedAfterAux)){_updateSweepFinalDivergences++;_updateSweepFinalStyles.Add(record.AiStyle);if(!finalReported){finalReported=true;Console.Error.WriteLine("[PROJECTILE] UPDATE-FINAL type="+type+" style="+record.AiStyle+" tick="+k+" recordByte="+FirstRecordDifference(ref nativeAfter,ref managedAfter)+" auxByte="+FirstAuxDifference(ref nativeAfterAux,ref managedAfterAux)+" managed="+managedAfter.PositionX+","+managedAfter.PositionY+" v="+managedAfter.VelocityX+","+managedAfter.VelocityY+" active="+managedAfter.Active+" flags0="+managedAfter.Flags0.ToString("x8")+" native="+nativeAfter.PositionX+","+nativeAfter.PositionY+" v="+nativeAfter.VelocityX+","+nativeAfter.VelocityY+" active="+nativeAfter.Active+" flags0="+nativeAfter.Flags0.ToString("x8")+" kinds="+BoundaryKinds(_updateBoundaryManaged));}}
		record=managedAfter;aux=managedAfterAux;return managedAfter.Active!=0;
	}

	// PROJECTILE_SWEEP_STYLES ("7,6") keeps only types of those styles. PROJECTILE_SWEEP_TYPES narrows both laboratory sweeps to a list of types and ranges, such as "721,739-752".
	private static bool SweepTypeSelected(int type)
	{
		string styles=Environment.GetEnvironmentVariable("PROJECTILE_SWEEP_STYLES");
		if(!string.IsNullOrEmpty(styles)){Projectile probe=new Projectile();probe.SetDefaults(type);bool hit=false;foreach(string part in styles.Split(','))if(int.Parse(part)==probe.aiStyle){hit=true;break;}if(!hit)return false;}
		string text=Environment.GetEnvironmentVariable("PROJECTILE_SWEEP_TYPES");if(string.IsNullOrEmpty(text))return true;
		foreach(string part in text.Split(',')){int dash=part.IndexOf('-');if(dash<0?int.Parse(part)==type:type>=int.Parse(part.Substring(0,dash))&&type<=int.Parse(part.Substring(dash+1)))return true;}
		return false;
	}

	private static void FreshEffectArrays(WorldItem[] items,Dust[] dust,Gore[] gore)
	{
		Main.item=new WorldItem[items.Length];for(int i=0;i<Main.item.Length;i++)Main.item[i]=new WorldItem();
		Main.dust=new Dust[dust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();
		Main.gore=new Gore[gore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();
	}

	private static Projectile[] SweepProjectiles(Projectile subject)
	{
		Projectile[] projectiles=new Projectile[Main.projectile.Length];for(int i=0;i<projectiles.Length;i++){projectiles[i]=new Projectile();projectiles[i].whoAmI=i;}projectiles[777]=subject;return projectiles;
	}

	private static string BoundaryKinds(List<UpdateBoundary> boundaries){string text="";foreach(UpdateBoundary b in boundaries)text+=(text.Length==0?"":"/")+b.Kind;return text.Length==0?"none":text;}

	private static bool _aiKillSweepDone,_aiKillSweepActive;private static int _aiKillSweepDivergences;private static readonly SortedSet<int> _aiKillSweepDivergentStyles=new SortedSet<int>();private static int _aiKillSweepStyle,_aiKillSweepType,_aiKillSweepPrintedType=-1,_aiKillSweepDivergentTypes;private static int _aiKillSweepTypes,_aiKillSweepKilled,_aiKillSweepSkipped,_aiKillSweepTicks;private static readonly SortedSet<int> _aiKillSweepKilledStyles=new SortedSet<int>(),_aiKillSweepSkippedStyles=new SortedSet<int>();
	private static void RunAiKillSweep(long tick)
	{
		if(_aiKillSweepDone)return;_aiKillSweepDone=true;int budget=180;string budgetText=Environment.GetEnvironmentVariable("PROJECTILE_AI_KILL_SWEEP_TICKS");if(budgetText!=null)budget=int.Parse(budgetText);
		for(int type=1;type<ProjectileID.Count;type++)if(SweepTypeSelected(type))
		{
			Projectile p=new Projectile();p.SetDefaults(type);int route=SchedulerAiRoute(p.aiStyle);if(route!=1&&route!=2&&route!=4&&route!=5)continue;
			p.active=true;p.whoAmI=777;p.owner=0;p.position=new Vector2(Main.spawnTileX*16f,(Main.spawnTileY-12)*16f);p.velocity=new Vector2(3f,-1f);
			NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(p,ref record,ref aux);_aiKillSweepTypes++;
			try
			{
				for(int k=0;k<budget;k++)
				{
					string name="sweep-type-"+type+"-tick-"+k;long failsBefore=_mismatches;int divergencesBefore=_aiKillSweepDivergences;_aiKillSweepTicks++;_aiKillSweepStyle=record.AiStyle;_aiKillSweepType=type;_aiKillSweepActive=true;
					try{if(route==2)RunAiSimpleCase(tick,name,ref record,0);else RunAiContextCaseSeeded(tick,name,ref record,24680+k);}finally{_aiKillSweepActive=false;}
					if(_mismatches!=failsBefore||_aiKillSweepDivergences!=divergencesBefore&&_aiLastExpected.Active==0)break;
					if(_aiKillPreRecords.Count>0){_aiKillSweepKilled++;_aiKillSweepKilledStyles.Add(record.AiStyle);break;}
					record=_aiLastExpected;if(record.Active==0)break;
				}
			}
			catch(Exception exception){_aiKillSweepSkipped++;_aiKillSweepSkippedStyles.Add(record.AiStyle);Console.Error.WriteLine("[PROJECTILE] AI kill sweep type="+type+" style="+record.AiStyle+" skipped: "+exception.GetType().Name+": "+exception.Message);}
		}
		Console.Error.WriteLine("[PROJECTILE] AI kill sweep types="+_aiKillSweepTypes+" ticks="+_aiKillSweepTicks+" killed="+_aiKillSweepKilled+" skipped="+_aiKillSweepSkipped+" divergences="+_aiKillSweepDivergences+" divergentTypes="+_aiKillSweepDivergentTypes+" divergentStyles="+string.Join(",",_aiKillSweepDivergentStyles)+" killedStyles="+string.Join(",",_aiKillSweepKilledStyles)+" skippedStyles="+string.Join(",",_aiKillSweepSkippedStyles));
	}

	private static void AiPureChecks(long tick)
	{
		// Style 2 laboratory cases run only in AI-only fixture mode. On the tick path they shifted the generator index on
		// some lab-enabled runs (plans/48), so the tick path must match an unguarded trace exactly.
		if(Environment.GetEnvironmentVariable("PROJECTILE_AI_ONLY")=="1"){RunAi163Cases(tick);RunAi79Cases(tick);RunAi35Cases(tick);RunAi156Cases(tick);RunAi160Cases(tick);RunAi39Cases(tick);RunAi7Cases(tick);RunAi6Cases(tick);RunAi5PhaseACases(tick);RunAi5PhaseBCases(tick);RunAi5PhaseCCases(tick);RunAi5PhaseDCases(tick);RunAi2PhaseACases(tick);RunAi3PhaseACases(tick);RunAi3B1Cases(tick);RunAi3B2Cases(tick);RunAi3B3Cases(tick);RunAi3C1Cases(tick);RunAi3C2Cases(tick);RunAi3DCases(tick);RunAi3B4301Cases(tick);RunAi3B4866Cases(tick);RunAi3GenericCases(tick);RunAi3BoundaryCases(tick);}
		NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.AiStyle=56;record.VelocityX=-3f;record.VelocityY=4f;record.Rotation=9f;record.Ai[0]=0.25f;record.Ai[1]=-1f;RunAiPureCase(tick,"style-56-init",ref record,1);
		record.LocalAi[0]=1f;record.VelocityX=12f;record.VelocityY=5f;RunAiPureCase(tick,"style-56-established",ref record,1);
		record=default;record.Present=1;record.Active=1;record.AiStyle=58;record.Alpha=20;record.VelocityX=2f;record.VelocityY=-0.05f;record.Ai[1]=30f;RunAiPureCase(tick,"style-58-transition",ref record,2);
		record.Ai[0]=1f;record.VelocityX=-2f;record.VelocityY=3.5f;RunAiPureCase(tick,"style-58-clamp",ref record,2);
		record=default;record.Present=1;record.Active=1;record.AiStyle=95;record.Alpha=130;record.VelocityX=4f;record.VelocityY=2f;record.Wet=1;record.Ai[0]=31f;record.LocalAi[0]=3f;RunAiPureCase(tick,"style-95-wet",ref record,4);
		record.Wet=0;record.Ai[0]=30f;record.LocalAi[0]=2f;record.VelocityY=-9f;RunAiPureCase(tick,"style-95-dry",ref record,4);
		record=default;record.Present=1;record.Active=1;record.AiStyle=146;record.PositionX=12.5f;record.Ai[0]=7f;RunAiPureCase(tick,"style-146-empty",ref record,8);
		record.AiStyle=207;record.Rotation=2.25f;RunAiPureCase(tick,"style-207-empty",ref record,16);
		record=default;record.Present=1;record.Active=1;record.AiStyle=183;record.Type=880;record.VelocityX=-10f;record.VelocityY=4f;record.Frame=3;RunAiPureCase(tick,"style-183-state",ref record,32);
		record=default;record.Present=1;record.Active=1;record.AiStyle=173;record.Type=933;record.TimeLeft=630;record.VelocityX=5f;record.VelocityY=-2f;record.Ai[0]=.001f;RunAiPureCase(tick,"style-173-rainbow",ref record,64);
		record=default;record.Present=1;record.Active=1;record.AiStyle=104;record.Type=565;record.Scale=.8f;record.Alpha=100;record.FrameCounter=6;record.VelocityX=2f;record.VelocityY=1f;RunAiSimpleCase(tick,"style-104-grow",ref record,1);
		record=default;record.Present=1;record.Active=1;record.AiStyle=106;record.Type=569;record.Owner=7;record.Alpha=100;record.VelocityX=-2f;record.VelocityY=3f;record.Ai[0]=20f;RunAiSimpleCase(tick,"style-106-fade",ref record,2);
		record=default;record.Present=1;record.Active=1;record.AiStyle=209;record.Type=1129;record.Width=1;record.Height=2;record.Ai[0]=10f;record.Ai[1]=16f;record.Ai[2]=24f;RunAiSimpleCase(tick,"style-209-size",ref record,4);
		record=default;record.Present=1;record.Active=1;record.AiStyle=41;record.VelocityX=5f;record.Rotation=1f;RunAiSimpleCase(tick,"style-41-rng",ref record,8);
		record=default;record.Present=1;record.Active=1;record.AiStyle=57;record.Type=343;record.Owner=Main.myPlayer;record.Alpha=255;record.VelocityX=2f;record.VelocityY=3f;record.Ai[0]=29f;RunAiSimpleCase(tick,"style-57-rng-state",ref record,16);
		record=default;record.Present=1;record.Active=1;record.AiStyle=74;record.ExtraUpdates=1;record.LocalAi[0]=.5f;record.LocalAi[1]=.9f;RunAiSimpleCase(tick,"style-74-decay",ref record,32);
		record=default;record.Present=1;record.Active=1;record.AiStyle=38;record.Type=187;record.Ai[0]=2f;RunAiSimpleCase(tick,"style-38-counter",ref record,64);
		record=default;record.Present=1;record.Active=1;record.AiStyle=172;record.Type=932;record.LocalAi[1]=20f;record.Scale=1f;record.Alpha=0;RunAiSimpleCase(tick,"style-172-form",ref record,128);
		record=default;record.Present=1;record.Active=1;record.AiStyle=139;record.Type=710;record.Alpha=100;record.Frame=0;record.FrameCounter=1;RunAiSimpleCase(tick,"style-139-explosion-frame",ref record,256);
		record=default;record.Present=1;record.Active=1;record.AiStyle=72;record.Alpha=100;record.VelocityX=3f;record.VelocityY=-2f;record.LocalAi[0]=4f;RunAiSimpleCase(tick,"style-72-random-scale",ref record,512);
		record=default;record.Present=1;record.Active=1;record.AiStyle=201;record.Direction=1;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=10f;RunAiSimpleCase(tick,"style-201-thrown-melee",ref record,1024);
		record=default;record.Present=1;record.Active=1;record.AiStyle=78;record.Owner=Main.myPlayer;record.TimeLeft=120;record.Alpha=20;record.VelocityX=4f;record.VelocityY=1f;record.Ai[0]=1.25f;RunAiSimpleCase(tick,"style-78-steering",ref record,2048);
		record=default;record.Present=1;record.Active=1;record.AiStyle=115;record.Alpha=100;record.VelocityX=3f;record.VelocityY=-2f;record.Rotation=.5f;record.Ai[1]=10f;RunAiSimpleCase(tick,"style-115-light-state",ref record,4096);
		record=default;record.Present=1;record.Active=1;record.AiStyle=98;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=2f;record.Ai[0]=100f;record.Ai[1]=80f;RunAiSimpleCase(tick,"style-98-target-flight",ref record,8192);
		record=default;record.Present=1;record.Active=1;record.AiStyle=96;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=10f;RunAiSimpleCase(tick,"style-96-falling-effect",ref record,16384);
		record=default;record.Present=1;record.Active=1;record.AiStyle=91;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;record.LocalAi[0]=.2f;record.Ai[0]=.5f;record.Ai[1]=-.25f;RunAiSimpleCase(tick,"style-91-shrinking-effect",ref record,32768);
		record=default;record.Present=1;record.Active=1;record.AiStyle=21;record.Direction=-1;record.SpriteDirection=1;record.SoundDelay=0;record.VelocityX=8f;record.VelocityY=-3f;record.Ai[0]=1f;record.Ai[2]=.25f;RunAiSimpleCase(tick,"style-21-music-note",ref record,65536);
		record=default;record.Present=1;record.Active=1;record.AiStyle=181;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=4f;RunAiSimpleCase(tick,"style-181-fairy-shot",ref record,131072);
		record=default;record.Present=1;record.Active=1;record.AiStyle=199;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Direction=-1;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-199-meteor",ref record,262144);
		record=default;record.Present=1;record.Active=1;record.AiStyle=188;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.SoundDelay=2;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=1.25f;RunAiSimpleCase(tick,"style-188-lights-bane",ref record,524288);
		record=default;record.Present=1;record.Active=1;record.AiStyle=43;record.Type=227;record.Owner=Main.myPlayer;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.SoundDelay=2;record.FrameCounter=1;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-43-crystal-shot",ref record,1048576);
		record=default;record.Present=1;record.Active=1;record.AiStyle=153;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Ai[0]=0f;RunAiSimpleCase(tick,"style-153-toilet-pop",ref record,2097152);
		record=default;record.Present=1;record.Active=1;record.AiStyle=151;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Direction=-1;record.SoundDelay=3;record.Alpha=150;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-151-super-star",ref record,4194304);
		record=default;record.Present=1;record.Active=1;record.AiStyle=168;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=.05f;record.LocalAi[0]=10f;RunAiSimpleCase(tick,"style-168-first-fractal",ref record,8388608);
		record=default;record.Present=1;record.Active=1;record.AiStyle=186;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=20f;RunAiSimpleCase(tick,"style-186-princess",ref record,16777216);
		record=default;record.Present=1;record.Active=1;record.AiStyle=178;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-178-fire-explosion",ref record,33554432);
		record=default;record.Present=1;record.Active=1;record.AiStyle=116;record.Owner=Main.myPlayer;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=100;record.Ai[1]=.25f;RunAiSimpleCase(tick,"style-116-solar-orbit",ref record,67108864);
		record=default;record.Present=1;record.Active=1;record.AiStyle=167;record.Type=856;record.Owner=Main.myPlayer;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=300f;record.Ai[1]=200f;RunAiSimpleCase(tick,"style-167-sparkle-guitar",ref record,134217728);
		record=default;record.Present=1;record.Active=1;record.AiStyle=141;record.Type=711;record.PositionX=10f;record.PositionY=20f;record.Width=64;record.Height=64;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-141-sleepy-explosion",ref record,268435456);
		record=default;record.Present=1;record.Active=1;record.AiStyle=131;record.Type=664;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=100;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-131-flameburst",ref record,536870912);
		record=default;record.Present=1;record.Active=1;record.AiStyle=210;record.Type=1130;record.Owner=Main.myPlayer;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-210-yoyo-shot",ref record,1073741824);
		record=default;record.Present=1;record.Active=1;record.AiStyle=23;record.Type=188;record.Direction=-1;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.TimeLeft=100;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=8f;RunAiSimpleCase(tick,"style-23-spirit-heal",ref record,int.MinValue);
		record=default;record.Present=1;record.Active=1;record.AiStyle=24;record.Type=94;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Scale=1f;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[1]=20f;RunAiSimpleCase(tick,"style-24-fade",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=49;record.Direction=1;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=2f;RunAiSimpleCase(tick,"style-49-explosion",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=68;record.Type=399;record.Direction=-1;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.TimeLeft=2;record.Alpha=20;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=14f;RunAiSimpleCase(tick,"style-68-javelin",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=166;record.Type=855;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.TimeLeft=80;record.Alpha=20;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-166-dove",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=194;record.Type=1029;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.TimeLeft=30;record.Alpha=100;record.VelocityX=1f;record.VelocityY=-1f;record.Ai[0]=Main.myPlayer;RunAiSimpleCase(tick,"style-194-horseman-pumpkin",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=37;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-37-flail-chain",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=179;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=.7f;record.Ai[1]=.2f;record.LocalAi[0]=59f;RunAiSimpleCase(tick,"style-179-fairy-lance",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=184;record.Owner=Main.myPlayer==0?1:0;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;record.Ai[0]=6f;record.Ai[1]=8f;RunAiSimpleCase(tick,"style-184-bad-torch-luck",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=202;record.Owner=Main.myPlayer;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;record.Ai[0]=0f;record.Ai[1]=Main.spawnTileX;record.Ai[2]=Main.spawnTileY;RunAiSimpleCase(tick,"style-202-torch-helper",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=193;record.Type=1106;record.Owner=Main.myPlayer;record.WhoAmI=3;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;record.LocalAi[0]=59f;RunAiSimpleCase(tick,"style-193-flamethrower",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=143;record.PositionX=10f;record.PositionY=20f;record.Width=14;record.Height=14;record.Alpha=125;record.VelocityX=-3f;record.VelocityY=4f;record.Ai[0]=9f;record.LocalAi[1]=SlotId.Invalid.ToFloat();RunAiSimpleCase(tick,"style-143-ghast",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=159;record.Owner=Main.myPlayer;record.TimeLeft=100;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=4f;record.VelocityY=-1f;record.OldVelocityX=4f;RunAiSimpleCase(tick,"style-159-paper-airplane",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=162;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=100;record.VelocityX=6f;record.VelocityY=-2f;record.Ai[1]=60f;RunAiSimpleCase(tick,"style-162-tiger-pounce",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=77;record.PositionX=10f;record.PositionY=20f;record.Width=80;record.Height=80;record.Alpha=100;record.FrameCounter=2;record.LocalAi[0]=SlotId.Invalid.ToFloat();record.Ai[0]=29f;RunAiSimpleCase(tick,"style-77-rainbow-crystal",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=48;record.Type=290;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=16;record.Height=16;RunAiSimpleCase(tick,"style-48-flameburst-tower-shot",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=34;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=24;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[1]=1f;RunAiSimpleCase(tick,"style-34-launch-burst",ref record,0);record.Ai[0]=4f;record.Ai[1]=0f;record.Type=415;RunAiSimpleCase(tick,"style-34-special-trail",ref record,0);record.Ai[0]=0f;record.Type=1;RunAiSimpleCase(tick,"style-34-default-trail",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=31;record.Type=147;record.Owner=Main.myPlayer==0?1:0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.TimeLeft=200;record.Direction=-1;record.Ai[0]=8f;RunAiSimpleCase(tick,"style-31-biome-conversion",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=40;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=100;record.VelocityX=8f;record.VelocityY=-5f;RunAiSimpleCase(tick,"style-40-leaf-blower",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=187;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=100;record.VelocityX=8f;record.VelocityY=-5f;record.Ai[0]=10f;record.LocalAi[1]=SlotId.Invalid.ToFloat();RunAiSimpleCase(tick,"style-187-shadow-hand",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=189;record.Type=1125;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.SoundDelay=2;record.Alpha=100;record.Scale=1f;record.Frame=1;record.FrameCounter=0;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=3f;record.Ai[1]=1.25f;RunAiSimpleCase(tick,"style-189-volcano",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=33;record.Type=163;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Alpha=80;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=1f;record.Ai[1]=2f;record.LocalAi[1]=29f;RunAiSimpleCase(tick,"style-33-wisp",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=44;record.Type=732;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=100;record.Frame=0;record.FrameCounter=2;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-44-spirit-flame",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=50;record.Type=296;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.LocalAi[0]=1f;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=100f;RunAiSimpleCase(tick,"style-50-magic-effect",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=46;record.Type=249;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=16;record.Height=16;record.TimeLeft=100;record.LocalAi[0]=1f;record.Rotation=.5f;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-46-lost-soul",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=86;record.Type=464;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=100;record.LocalAi[1]=1f;record.Rotation=.5f;record.Ai[0]=10f;record.Ai[1]=1f;RunAiSimpleCase(tick,"style-86-cultist-lightning",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=103;record.Type=564;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=100;record.Scale=1f;record.Ai[0]=5f;record.Ai[1]=1.2f;RunAiSimpleCase(tick,"style-103-dd2-spawn",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=94;record.Type=511;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=100;record.Scale=1f;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=10f;record.Ai[1]=15f;RunAiSimpleCase(tick,"style-94-heart",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=135;record.Type=922;record.PositionX=100f;record.PositionY=120f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=2f;RunAiSimpleCase(tick,"style-135-ogre-stomp",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=170;record.Type=911;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=8;record.Height=8;record.TimeLeft=99;record.VelocityX=.5f;record.VelocityY=.25f;record.Ai[1]=1f;RunAiSimpleCase(tick,"style-170-fairy-glowstick",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=30;record.Type=907;record.Owner=Main.myPlayer;record.WhoAmI=2;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Damage=30;record.KnockBack=2f;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=9f;RunAiSimpleCase(tick,"style-30-flower-petal",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=30;record.Type=335;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.VelocityX=.1f;record.VelocityY=.1f;record.Ai[0]=2f;record.Ai[1]=1f;RunAiSimpleCase(tick,"style-30-rainbow-gem",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=30;record.Type=1;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=250;record.VelocityX=3f;record.VelocityY=-2f;RunAiSimpleCase(tick,"style-30-fade",ref record,0);
		record=default;record.Present=1;record.Active=1;record.AiStyle=109;record.Type=582;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;record.LocalAi[0]=10f;RunAiContextCase(tick,"style-109-warmup",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=110;record.Type=584;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;record.Ai[0]=Main.maxNPCs-1;RunAiContextCase(tick,"style-110-invalid-town-target",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=200;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;RunAiContextCase(tick,"style-200-bird-droppings",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=176;record.Type=919;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=4f;RunAiContextCase(tick,"style-176-no-target",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=180;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Alpha=100;record.VelocityX=3f;record.VelocityY=4f;record.Ai[0]=.7f;record.Ai[1]=Main.maxNPCs-1;RunAiContextCase(tick,"style-180-sun-dance",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=185;record.Owner=Main.myPlayer==0?1:0;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;RunAiContextCase(tick,"style-185-nonlocal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=133;record.Type=673;record.PositionX=10f;record.PositionY=20f;record.Width=32;record.Height=32;record.Alpha=255;record.Ai[0]=10f;RunAiContextCase(tick,"style-133-dd2-portal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=93;record.Type=502;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.Alpha=100;record.VelocityX=3f;record.VelocityY=4f;record.Ai[1]=20f;RunAiContextCase(tick,"style-93-bone-javelin",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=136;record.Type=711;record.PositionX=10f;record.PositionY=20f;record.Width=32;record.Height=32;record.Ai[0]=20f;record.Ai[1]=Main.maxNPCs-1;RunAiContextCase(tick,"style-136-betsy-breath",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=148;record.Type=720;record.Owner=Main.myPlayer==0?1:0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.LocalAi[0]=1f;record.Ai[0]=10f;record.Ai[1]=-1f;RunAiContextCase(tick,"style-148-star-spawner",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=52;record.Type=305;record.Owner=Main.myPlayer;record.PositionX=10000f;record.PositionY=10000f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=0f;record.Ai[1]=10f;RunAiContextCase(tick,"style-52-heal-orb",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=59;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=-1f;record.Ai[1]=10f;RunAiContextCase(tick,"style-59-homing-orb",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=65;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Alpha=150;record.VelocityX=3f;record.VelocityY=-2f;record.LocalAi[0]=11f;RunAiContextCase(tick,"style-65-spirit",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=83;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Alpha=35;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=30f;RunAiContextCase(tick,"style-83-nebula",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=114;record.Type=601;record.Owner=255;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=32;record.Height=32;record.Alpha=100;record.Ai[0]=0f;RunAiContextCase(tick,"style-114-portal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=196;record.Type=1116;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.TimeLeft=100;record.Scale=1f;record.VelocityX=3f;record.VelocityY=-2f;record.LocalAi[0]=1f;record.Ai[0]=10f;RunAiContextCase(tick,"style-196-petal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=161;record.Type=1127;record.Owner=0;record.WhoAmI=0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.SoundDelay=3;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=2f;record.Ai[1]=1f;RunAiContextCase(tick,"style-161-rapier",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=182;record.Type=933;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Alpha=255;record.VelocityX=60f;record.VelocityY=-10f;record.Ai[0]=20f;record.Ai[1]=0f;RunAiContextCase(tick,"style-182-final-fractal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=70;record.PositionX=10f;record.PositionY=20f;record.Width=8;record.Height=8;record.Alpha=100;record.Scale=1f;record.VelocityX=3f;record.VelocityY=-2f;RunAiContextCase(tick,"style-70-homing",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=69;record.Type=404;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.Alpha=100;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[1]=1f;RunAiContextCase(tick,"style-69-tether",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=76;record.Type=441;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;RunAiContextCase(tick,"style-76-mount-aim",ref record);
		NPC savedBeamNpc=Main.npc[199];try{Main.npc[199]=new NPC();Main.npc[199].whoAmI=199;Main.npc[199].active=true;Main.npc[199].type=396;Main.npc[199].position=new Vector2(30f,40f);Main.npc[199].width=20;Main.npc[199].height=20;record=default;record.Present=1;record.Active=1;record.AiStyle=85;record.Type=456;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.Alpha=100;record.Ai[0]=Main.maxNPCs;record.Ai[1]=0f;RunAiContextCase(tick,"style-85-beam",ref record);}finally{Main.npc[199]=savedBeamNpc;}
		NPC savedGoneNpc=Main.npc[199];try{Main.npc[199]=new NPC();record=default;record.Present=1;record.Active=1;record.AiStyle=85;record.Type=456;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.Alpha=100;record.Ai[0]=Main.maxNPCs;record.Ai[1]=0f;RunAiContextCase(tick,"style-85-beam-npc-gone",ref record);}finally{Main.npc[199]=savedGoneNpc;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=87;record.Owner=Main.myPlayer==0?1:0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.TimeLeft=100;record.Ai[0]=20f;record.Ai[1]=30f;RunAiContextCase(tick,"style-87-pillar",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=122;record.Type=631;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=12;record.Height=12;record.Alpha=100;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=-1f;RunAiContextCase(tick,"style-122-nebula-bolt",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=51;record.Type=297;record.PositionX=10000f;record.PositionY=10000f;record.Width=8;record.Height=8;record.VelocityX=3f;record.VelocityY=-2f;RunAiContextCase(tick,"style-51-special-homing",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=55;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=Main.maxNPCs-1;RunAiContextCase(tick,"style-55-critter-filter",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=80;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=1f;record.Ai[1]=0f;record.LocalAi[1]=10f;RunAiContextCase(tick,"style-80-homing-blade",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=82;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.Alpha=20;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=2f;record.Ai[1]=0f;record.Ai[2]=10f;RunAiContextCase(tick,"style-82-player-dive",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=101;record.Type=591;record.Owner=0;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.VelocityX=0f;record.VelocityY=-2f;record.Ai[0]=0f;RunAiContextCase(tick,"style-101-player-anchor",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=101;record.Type=536;record.Owner=0;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=0f;RunAiContextCase(tick,"style-101-projectile-key",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=119;record.Type=618;record.Owner=0;record.PositionX=10000f;record.PositionY=10000f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=1f;record.Ai[1]=0f;RunAiContextCase(tick,"style-119-parent-orb",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=127;record.Type=657;record.Owner=Main.myPlayer;record.PositionX=Main.spawnTileX*16f;record.PositionY=(Main.spawnTileY-10)*16f;record.Width=16;record.Height=16;record.SoundDelay=0;record.Ai[0]=10f;RunAiContextCase(tick,"style-127-desert-tornado",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=42;record.Type=226;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=22;record.Height=42;RunAiContextCase(tick,"style-42-crystal-leaf-inactive",ref record);
		Player crystalOwner=Main.player[0];bool savedCrystalLeaf=crystalOwner.crystalLeaf;int savedCrystalCooldown=crystalOwner.crystalLeafCooldown;
		try{crystalOwner.crystalLeaf=true;crystalOwner.crystalLeafCooldown=1;record=default;record.Present=1;record.Active=1;record.AiStyle=42;record.Type=226;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=22;record.Height=42;record.Scale=1f;RunAiContextCase(tick,"style-42-crystal-leaf-active",ref record);}
		finally{crystalOwner.crystalLeaf=savedCrystalLeaf;crystalOwner.crystalLeafCooldown=savedCrystalCooldown;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=17;record.Type=201;record.Owner=0;record.PositionX=10f;record.PositionY=20f;record.Width=20;record.Height=20;record.Direction=1;record.VelocityX=2f;RunAiContextCase(tick,"style-17-sign-remote",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=97;record.Type=533;record.Owner=0;record.WhoAmI=999;record.PositionX=10000f;record.PositionY=10000f;record.Width=24;record.Height=24;record.Direction=1;record.VelocityX=2f;record.VelocityY=-1f;RunAiContextCase(tick,"style-97-interactable-remote",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=18;record.Type=263;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Direction=1;record.TimeLeft=90;record.VelocityX=2f;record.VelocityY=-1f;RunAiContextCase(tick,"style-18-fading-rotation",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=18;record.Type=44;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Direction=1;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[1]=1f;RunAiContextCase(tick,"style-18-default",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=18;record.Type=1092;record.PositionX=10f;record.PositionY=20f;record.Width=16;record.Height=16;record.Direction=1;record.Frame=9;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=1f;record.Ai[1]=10f;record.Ai[2]=0f;RunAiContextCase(tick,"style-18-boulder",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=107;record.Type=575;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.TimeLeft=100;record.VelocityX=2f;record.Ai[0]=0f;RunAiContextCase(tick,"style-107-nebula",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=107;record.Type=596;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.TimeLeft=100;record.VelocityX=2f;record.Ai[0]=0f;RunAiContextCase(tick,"style-107-explosion",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=128;record.Type=656;record.Owner=0;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.Alpha=100;record.Scale=1f;record.LocalAi[0]=0f;record.LocalAi[1]=34f;RunAiContextCase(tick,"style-128-crystal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=128;record.Type=656;record.Owner=Main.myPlayer;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.Alpha=0;record.Scale=1f;record.LocalAi[0]=0.8f;record.LocalAi[1]=59f;RunAiContextCase(tick,"style-128-crystal-spawn",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=129;record.Type=659;record.Owner=Main.myPlayer;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.TimeLeft=300;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=-2f;record.LocalAi[0]=1f;RunAiContextCase(tick,"style-129-nebula-pickup",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=105;record.Type=567;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.Alpha=100;record.Scale=1f;record.TimeLeft=300;record.VelocityX=.2f;record.VelocityY=-.1f;record.Ai[0]=10f;record.LocalAi[0]=89f;record.LocalAi[1]=60f;RunAiContextCase(tick,"style-105-spore-sac",ref record);
		Projectile titaniumPeer=Main.projectile[997];titaniumPeer.active=true;titaniumPeer.owner=0;titaniumPeer.type=908;titaniumPeer.whoAmI=997;Player titaniumOwner=Main.player[0];bool savedTitanium=titaniumOwner.hasTitaniumStormBuff;try{titaniumOwner.hasTitaniumStormBuff=true;record=default;record.Present=1;record.Active=1;record.AiStyle=175;record.Type=908;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.Scale=1f;record.TimeLeft=300;RunAiContextCase(tick,"style-175-titanium-shard",ref record);}finally{titaniumOwner.hasTitaniumStormBuff=savedTitanium;titaniumPeer.active=false;}
		Projectile lensPeer=Main.projectile[996];lensPeer.active=true;lensPeer.owner=Main.myPlayer;lensPeer.type=734;lensPeer.whoAmI=996;lensPeer.timeLeft=100;try{record=default;record.Present=1;record.Active=1;record.AiStyle=154;record.Type=734;record.Owner=Main.myPlayer;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.Alpha=100;record.Scale=1f;record.TimeLeft=200;RunAiContextCase(tick,"style-154-void-lens",ref record);}finally{lensPeer.active=false;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=63;record.Type=380;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=30;record.Height=30;record.Direction=1;record.VelocityX=.4f;record.VelocityY=0f;RunAiContextCase(tick,"style-63-ground-minion",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=20;record.Type=252;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Direction=1;record.Scale=1f;record.SoundDelay=0;record.VelocityX=4f;record.VelocityY=-1f;RunAiContextCase(tick,"style-20-drill",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=71;record.Type=408;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.VelocityX=4f;record.VelocityY=-1f;record.LocalAi[1]=10f;RunAiContextCase(tick,"style-71-homing-flare",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=171;record.Type=931;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.TimeLeft=238;record.VelocityX=4f;record.VelocityY=-1f;record.Flags0=1u<<6;record.Ai[0]=0f;RunAiContextCase(tick,"style-171-rainbow-spawn",ref record);
		record.TimeLeft=100;RunAiContextCase(tick,"style-171-rainbow-homing",ref record);
		Player fairyOwner=Main.player[0];bool savedBlueFairy=fairyOwner.blueFairy;try{fairyOwner.blueFairy=true;record=default;record.Present=1;record.Active=1;record.AiStyle=11;record.Type=72;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=30;record.VelocityX=4f;record.VelocityY=-1f;RunAiContextCase(tick,"style-11-blue-fairy",ref record);}finally{fairyOwner.blueFairy=savedBlueFairy;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=132;record.Type=672;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.VelocityY=-1f;record.LocalAi[0]=10f;record.LocalAi[1]=1f;RunAiContextCase(tick,"style-132-crystal-scene",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=152;record.Type=977;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=150;record.SoundDelay=0;record.ExtraUpdates=1;record.VelocityX=4f;record.VelocityY=-1f;record.Ai[0]=.2f;RunAiContextCase(tick,"style-152-super-star-slash",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=36;record.Type=307;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Alpha=100;record.ExtraUpdates=1;record.VelocityX=4f;record.VelocityY=-1f;record.Ai[0]=31f;RunAiContextCase(tick,"style-36-homing-spirit",ref record);
		record.Type=189;record.Wet=1;record.HoneyWet=0;record.ShimmerWet=0;RunAiContextCase(tick,"style-36-water-kill",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=157;record.Type=756;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Scale=1f;record.Alpha=255;record.VelocityX=3f;record.VelocityY=-2f;record.Ai[0]=0f;record.Ai[1]=1f;RunAiContextCase(tick,"style-157-sharp-tear",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=145;record.Type=710;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=40;record.Height=180;record.Scale=1f;record.VelocityX=1f;record.VelocityY=2f;record.Ai[0]=10f;record.LocalAi[1]=SlotId.Invalid.ToFloat();RunAiContextCase(tick,"style-145-book-storm",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=192;record.Type=1105;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=40;record.Height=60;record.Scale=1f;record.Frame=1;record.Ai[0]=57f;RunAiContextCase(tick,"style-192-jumino",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=125;record.Type=650;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.VelocityX=3f;record.VelocityY=-2f;record.LocalAi[1]=1f;RunAiContextCase(tick,"style-125-builder",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=126;record.Type=670;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=64;record.VelocityY=1f;record.Ai[0]=1f;record.Ai[1]=10f;record.LocalAi[0]=1f;record.LocalAi[1]=3f;RunAiContextCase(tick,"style-126-sand-tornado",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=13;record.Type=23;record.Owner=0;record.WhoAmI=998;record.PositionX=Main.player[0].Center.X+200f;record.PositionY=Main.player[0].Center.Y;record.Width=20;record.Height=20;record.Alpha=0;record.Flags0=1u<<15;record.VelocityX=-5f;record.VelocityY=1f;record.Ai[1]=11f;RunAiContextCase(tick,"style-13-returning-projectile",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=27;record.Type=115;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=8;record.Height=8;record.Scale=1f;record.Alpha=0;record.Direction=1;record.VelocityX=2f;record.VelocityY=-1f;record.OldVelocityX=2f;record.OldVelocityY=-1f;RunAiContextCase(tick,"style-27-fairy-bell",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=28;record.Type=1026;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=12;record.Height=12;record.TimeLeft=20;record.VelocityX=-2f;record.VelocityY=1f;record.LocalAi[0]=7f;RunAiContextCase(tick,"style-28-barnacle-shot",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=90;record.Type=492;record.Owner=0;record.WhoAmI=998;record.PositionX=Main.player[0].Center.X+300f;record.PositionY=Main.player[0].Center.Y-100f;record.Width=20;record.Height=20;record.TimeLeft=30;record.VelocityX=-2f;record.VelocityY=1f;RunAiContextCase(tick,"style-90-magic-lantern",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=89;record.Type=490;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.Alpha=100;record.Scale=1f;record.Ai[0]=10f;record.Ai[1]=-1f;RunAiContextCase(tick,"style-89-celestial-portal",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=64;record.Type=385;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=150;record.Height=42;record.Alpha=120;record.Scale=1f;record.Direction=1;record.SpriteDirection=1;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=0f;record.Ai[1]=-1f;record.LocalAi[0]=1f;RunAiContextCase(tick,"style-64-stardust-cell",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=149;record.Type=135;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.OldPositionX=9998f;record.OldPositionY=10000f;record.Width=12;record.Height=12;record.TimeLeft=20;record.Scale=1f;record.VelocityX=2f;record.VelocityY=0f;record.Ai[1]=0f;RunAiContextCase(tick,"style-149-golf-ball",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=138;record.Type=692;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=24;record.Height=24;record.TimeLeft=20;record.Scale=1f;record.Flags0=1u<<15;record.Ai[2]=-1f;record.LocalAi[0]=2f;RunAiContextCase(tick,"style-138-explosive-trap",ref record);
		Player sentryOwner=Main.player[0];bool savedSentryBackpack=sentryOwner.accSentryBackpack;int savedSentryCooldown=sentryOwner.accSentryBackpackGrabCooldown;try{sentryOwner.accSentryBackpack=true;sentryOwner.accSentryBackpackGrabCooldown=0;record=default;record.Present=1;record.Active=1;record.AiStyle=138;record.Type=692;record.Owner=0;record.WhoAmI=998;record.PositionX=sentryOwner.position.X;record.PositionY=sentryOwner.position.Y;record.Width=24;record.Height=24;record.TimeLeft=20;record.Scale=1f;record.Flags0=(1u<<5)|(1u<<15);record.Ai[2]=0f;record.LocalAi[0]=2f;RunAiContextCase(tick,"style-138-carried-trap",ref record);}finally{sentryOwner.accSentryBackpack=savedSentryBackpack;sentryOwner.accSentryBackpackGrabCooldown=savedSentryCooldown;}
		NPC savedTrapTarget=Main.npc[198];try{Main.npc[198]=new NPC();Main.npc[198].whoAmI=198;Main.npc[198].active=true;Main.npc[198].type=1;Main.npc[198].life=100;Main.npc[198].lifeMax=100;Main.npc[198].damage=10;Main.npc[198].position=new Vector2(10010f,9960f);Main.npc[198].width=20;Main.npc[198].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=138;record.Type=692;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=24;record.Height=24;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Flags0=1u<<15;record.Ai[2]=-1f;record.LocalAi[0]=0f;RunAiContextCase(tick,"style-138-targeted-trap",ref record);}finally{Main.npc[198]=savedTrapTarget;}
		NPC savedBallistaTarget=Main.npc[197];try{Main.npc[197]=new NPC();Main.npc[197].whoAmI=197;Main.npc[197].active=true;Main.npc[197].type=1;Main.npc[197].life=100;Main.npc[197].lifeMax=100;Main.npc[197].damage=10;Main.npc[197].position=new Vector2(10200f,10000f);Main.npc[197].width=20;Main.npc[197].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=134;record.Type=677;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=24;record.Height=24;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Direction=1;record.SpriteDirection=1;record.Flags0=1u<<15;record.Ai[0]=1f;record.Ai[1]=5f;record.Ai[2]=-1f;RunAiContextCase(tick,"style-134-ballista-shot",ref record);}finally{Main.npc[197]=savedBallistaTarget;}
		NPC savedFlameTarget=Main.npc[196];try{Main.npc[196]=new NPC();Main.npc[196].whoAmI=196;Main.npc[196].active=true;Main.npc[196].type=1;Main.npc[196].life=100;Main.npc[196].lifeMax=100;Main.npc[196].damage=10;Main.npc[196].position=new Vector2(10200f,9960f);Main.npc[196].width=20;Main.npc[196].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=130;record.Type=663;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=30;record.Height=50;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Direction=1;record.SpriteDirection=1;record.Flags0=1u<<15;record.Ai[0]=2f;record.Ai[1]=12f;record.Ai[2]=-1f;RunAiContextCase(tick,"style-130-flameburst-shot",ref record);}finally{Main.npc[196]=savedFlameTarget;}
		NPC savedAuraTarget=Main.npc[195];try{Main.npc[195]=new NPC();Main.npc[195].whoAmI=195;Main.npc[195].active=true;Main.npc[195].type=1;Main.npc[195].life=100;Main.npc[195].lifeMax=100;Main.npc[195].damage=10;Main.npc[195].position=new Vector2(10080f,10080f);Main.npc[195].width=20;Main.npc[195].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=137;record.Type=688;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=200;record.Height=200;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Flags0=1u<<15;record.Ai[0]=29f;record.Ai[2]=-1f;record.LocalAi[0]=1f;RunAiContextCase(tick,"style-137-lightning-aura",ref record);}finally{Main.npc[195]=savedAuraTarget;}
		NPC savedFloatingTarget=Main.npc[194];try{Main.npc[194]=new NPC();Main.npc[194].whoAmI=194;Main.npc[194].active=true;Main.npc[194].type=1;Main.npc[194].life=100;Main.npc[194].lifeMax=100;Main.npc[194].damage=10;Main.npc[194].position=new Vector2(10200f,10000f);Main.npc[194].velocity=new Vector2(1f,-.5f);Main.npc[194].width=20;Main.npc[194].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=123;record.Type=641;record.Owner=0;record.WhoAmI=998;record.Key=0x12345678u;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Direction=1;record.Flags0=1u<<15;record.Ai[0]=9f;record.Ai[1]=194f;record.Ai[2]=-1f;RunAiContextCase(tick,"style-123-floating-turret",ref record);record.Type=643;record.Ai[0]=4f;record.Ai[1]=194f;RunAiContextCase(tick,"style-123-floating-crystal",ref record);}finally{Main.npc[194]=savedFloatingTarget;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=191;record.Type=973;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=80;record.Height=80;record.TimeLeft=20;record.Damage=0;record.Scale=1f;record.VelocityX=4f;record.VelocityY=-1f;record.Ai[0]=1f;record.Ai[1]=20f;record.Ai[2]=1f;record.LocalAi[0]=10f;RunAiContextCase(tick,"style-191-true-nights-edge",ref record);
		record.Type=985;record.Width=60;record.Height=60;record.Damage=30;record.PositionX=10000f;record.PositionY=10000f;record.VelocityX=4f;record.VelocityY=-1f;record.LocalAi[0]=10f;record.LocalAi[1]=0f;RunAiContextCase(tick,"style-191-true-excalibur",ref record);
		Player glacierPlayer=Main.player[0];bool glacierChannel=glacierPlayer.channel,glacierNoItems=glacierPlayer.noItems;int glacierDirection=glacierPlayer.direction,glacierHeld=glacierPlayer.heldProj,glacierItemTime=glacierPlayer.itemTime,glacierItemAnimation=glacierPlayer.itemAnimation,glacierItemAnimationMax=glacierPlayer.itemAnimationMax;float glacierRotation=glacierPlayer.itemRotation;try{glacierPlayer.channel=true;glacierPlayer.noItems=false;record=default;record.Present=1;record.Active=1;record.AiStyle=208;record.Type=1134;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=40;record.Height=40;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.VelocityX=4f;record.VelocityY=-1f;record.Ai[0]=1f;record.Ai[1]=0f;RunAiContextCase(tick,"style-208-glacier-charge",ref record);}finally{glacierPlayer.channel=glacierChannel;glacierPlayer.noItems=glacierNoItems;glacierPlayer.direction=glacierDirection;glacierPlayer.heldProj=glacierHeld;glacierPlayer.itemTime=glacierItemTime;glacierPlayer.itemAnimation=glacierItemAnimation;glacierPlayer.itemAnimationMax=glacierItemAnimationMax;glacierPlayer.itemRotation=glacierRotation;}
		Player flintPlayer=Main.player[0];bool flintActive=flintPlayer.active,flintChannel=flintPlayer.channel;int flintUseAnimation=flintPlayer.HeldItem.useAnimation,flintDirection=flintPlayer.direction,flintHeld=flintPlayer.heldProj,flintItemTime=flintPlayer.itemTime,flintItemAnimation=flintPlayer.itemAnimation,flintItemAnimationMax=flintPlayer.itemAnimationMax;Vector2 flintLocation=flintPlayer.itemLocation;try{flintPlayer.active=true;flintPlayer.channel=true;flintPlayer.HeldItem.useAnimation=20;record=default;record.Present=1;record.Active=1;record.AiStyle=198;record.Type=1042;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=40;record.Height=40;record.TimeLeft=20;record.Damage=30;record.KnockBack=2f;record.Scale=1f;record.Direction=1;record.Ai[0]=1f;record.Ai[1]=1f;RunAiContextCase(tick,"style-198-flint-recovery",ref record);record.Ai[0]=0f;record.Ai[1]=29f;RunAiContextCase(tick,"style-198-flint-charge",ref record);}finally{flintPlayer.active=flintActive;flintPlayer.channel=flintChannel;flintPlayer.HeldItem.useAnimation=flintUseAnimation;flintPlayer.direction=flintDirection;flintPlayer.heldProj=flintHeld;flintPlayer.itemTime=flintItemTime;flintPlayer.itemAnimation=flintItemAnimation;flintPlayer.itemAnimationMax=flintItemAnimationMax;flintPlayer.itemLocation=flintLocation;}
		int droneOwner=Main.myPlayer==0?1:0;Player dronePlayer=Main.player[droneOwner];bool droneDead=dronePlayer.dead;try{dronePlayer.dead=false;record=default;record.Present=1;record.Active=1;record.AiStyle=195;record.Type=1124;record.Owner=droneOwner;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=20;record.Scale=1f;record.Direction=1;record.VelocityX=2f;record.VelocityY=0f;record.Ai[0]=0f;record.Ai[1]=0f;record.LocalAi[0]=0f;record.LocalAi[1]=0f;RunAiContextCase(tick,"style-195-jims-drone-grounded",ref record);}finally{dronePlayer.dead=droneDead;}
		NPC savedStormTarget=Main.npc[193];try{Main.npc[193]=new NPC();Main.npc[193].whoAmI=193;Main.npc[193].active=true;Main.npc[193].type=1;Main.npc[193].life=100;Main.npc[193].lifeMax=100;Main.npc[193].damage=10;Main.npc[193].position=new Vector2(10008f,10008f);Main.npc[193].width=20;Main.npc[193].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=203;record.Type=1117;record.Owner=Main.myPlayer==0?1:0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=40;record.Scale=1f;record.Ai[0]=-1f;record.Ai[1]=1f;RunAiContextCase(tick,"style-203-storm-lightning-target",ref record);}finally{Main.npc[193]=savedStormTarget;}
		record=default;record.Present=1;record.Active=1;record.AiStyle=32;record.Type=185;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=20;record.VelocityX=1f;record.VelocityY=1f;record.Ai[0]=19f;RunAiContextCase(tick,"style-32-beach-ball-clear",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=54;record.Type=1;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=20;record.Direction=1;record.VelocityX=1f;record.VelocityY=-1f;record.Ai[0]=1f;RunAiContextCase(tick,"style-54-minion-return",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=12;record.Type=280;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=32;record.Height=32;record.TimeLeft=20;record.Scale=1f;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=4f;RunAiContextCase(tick,"style-12-special-falling",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=12;record.Type=22;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.TimeLeft=20;record.Scale=1f;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[0]=4f;RunAiContextCase(tick,"style-12-generic-falling",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=8;record.Type=27;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.TimeLeft=20;record.Scale=1f;record.Direction=1;record.VelocityX=2f;record.VelocityY=-1f;record.Ai[1]=1f;RunAiContextCase(tick,"style-8-lava-projectile",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=8;record.Type=502;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.TimeLeft=20;record.Scale=1f;record.Direction=1;record.VelocityX=2f;record.VelocityY=1f;record.Ai[1]=19f;RunAiContextCase(tick,"style-8-disco-projectile",ref record);
		record=default;record.Present=1;record.Active=1;record.AiStyle=4;record.Type=493;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=14;record.Height=14;record.TimeLeft=20;record.Scale=1f;record.Alpha=169;record.VelocityX=2f;record.VelocityY=1f;record.Ai[0]=1f;record.LocalAi[0]=1f;RunAiContextCase(tick,"style-4-fade-presentation",ref record);
		Projectile magnetPeer=Main.projectile[995];magnetPeer.active=true;magnetPeer.owner=Main.myPlayer;magnetPeer.type=254;magnetPeer.whoAmI=995;magnetPeer.timeLeft=100;try{record=default;record.Present=1;record.Active=1;record.AiStyle=47;record.Type=254;record.Owner=Main.myPlayer;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=200;record.Damage=40;record.KnockBack=2f;record.VelocityX=3f;record.VelocityY=-1f;record.LocalAi[0]=8f;for(int i=0;i<Main.maxNPCs;i++)if(Main.npc[i].CanBeChasedBy(null)){record.PositionX=Main.npc[i].Center.X-10f;record.PositionY=Main.npc[i].Center.Y-10f;break;}RunAiContextCase(tick,"style-47-magnet-sphere",ref record);}finally{magnetPeer.active=false;}
		int style73X=Main.spawnTileX,style73Y=Main.spawnTileY-20;Tile savedStyle73=Main.tile[style73X,style73Y];try{Tile portal73=new Tile();portal73.active(true);portal73.type=338;TileGridBridge.Assign(Main.tile,style73X,style73Y,portal73);TileGridBridge.Resync(Main.tile,style73X,style73Y);record=default;record.Present=1;record.Active=1;record.AiStyle=73;record.Type=419;record.Owner=0;record.WhoAmI=998;record.PositionX=style73X*16f;record.PositionY=style73Y*16f;record.Width=20;record.Height=20;record.TimeLeft=60;record.Ai[0]=style73X;record.Ai[1]=style73Y;RunAiContextCase(tick,"style-73-anchored-portal",ref record);}finally{TileGridBridge.Assign(Main.tile,style73X,style73Y,savedStyle73);TileGridBridge.Resync(Main.tile,style73X,style73Y);}
		Player abigailOwner=Main.player[0];bool savedAbigail=abigailOwner.abigailMinion;int savedAbigailCount=abigailOwner.ownedProjectileCounts[970];Projectile abigailPeer=Main.projectile[994];bool savedAbigailPeer=abigailPeer.active;try{abigailOwner.abigailMinion=true;abigailOwner.ownedProjectileCounts[970]=2;abigailPeer.active=true;abigailPeer.owner=0;abigailPeer.type=970;abigailPeer.whoAmI=994;record=default;record.Present=1;record.Active=1;record.AiStyle=164;record.Type=970;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.TimeLeft=30;RunAiContextCase(tick,"style-164-abigail-gem",ref record);}finally{abigailOwner.abigailMinion=savedAbigail;abigailOwner.ownedProjectileCounts[970]=savedAbigailCount;abigailPeer.active=savedAbigailPeer;}
		NPC savedDryad=Main.npc[199];try{Main.npc[199]=new NPC();Main.npc[199].whoAmI=199;Main.npc[199].active=true;Main.npc[199].type=20;Main.npc[199].ai[0]=14f;Main.npc[199].position=new Vector2(10000f,10000f);Main.npc[199].width=20;Main.npc[199].height=40;record=default;record.Present=1;record.Active=1;record.AiStyle=111;record.Type=687;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=20;record.Height=20;record.Scale=1f;record.Ai[0]=29f;record.Ai[1]=199f;RunAiContextCase(tick,"style-111-dryad-ward",ref record);}finally{Main.npc[199]=savedDryad;}
		Player petOwner=Main.player[0];bool savedPet=petOwner.petFlagEaterOfWorldsPet,savedPetDead=petOwner.dead;try{petOwner.petFlagEaterOfWorldsPet=true;petOwner.dead=false;record=default;record.Present=1;record.Active=1;record.AiStyle=174;record.Type=883;record.Owner=0;record.WhoAmI=998;record.PositionX=10000f;record.PositionY=10000f;record.Width=30;record.Height=30;record.Direction=1;record.TrailLength=10;record.VelocityX=2f;RunAiContextCase(tick,"style-174-multisegment-pet",ref record);petOwner.dead=true;petOwner.petFlagEaterOfWorldsPet=true;RunAiContextCase(tick,"style-174-multisegment-pet-dead",ref record);}finally{petOwner.petFlagEaterOfWorldsPet=savedPet;petOwner.dead=savedPetDead;}
	}

	internal static void AiDispatchSweep()
	{
		if(!On)return;Ensure();AiPureChecks(-1);
	}

	private static void RunAiSimpleCase(long tick,string name,ref NativeProjectileRecord record,int styleBit)
	{
		bool[] activeBefore=new bool[Main.projectile.Length];for(int i=0;i<activeBefore.Length;i++)activeBefore[i]=Main.projectile[i].active;Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();
		NativeProjectileAux aux=default;Projectile reference=new Projectile();NativeProjectileRecord input=record;Apply(reference,ref input,ref aux);int ownSlot=reference.whoAmI>=0&&reference.whoAmI<Main.projectile.Length?reference.whoAmI:-1;Projectile savedOwnSlot=ownSlot>=0?Main.projectile[ownSlot]:null;if(ownSlot>=0)Main.projectile[ownSlot]=reference;NativeProjectileRecord source=default;NativeProjectileAux sourceAux=default;Pack(reference,ref source,ref sourceAux);UnifiedRandom saved=Main.rand;float savedPitch=Main.musicPitch;NativeProjectileRecord expected=default;NativeProjectileAux expectedAux=default;int status=-99;NativeProjectileAiSimpleState state=default;NativeProjectileKillCommand command=default;bool untracked=false;bool staleNpcs=false;
		try{UnifiedRandom first=new UnifiedRandom(24680);UnifiedRandomBridge.BeginUntracked(first);untracked=true;Main.rand=first;_aiKillPreRecords.Clear();_aiKillPreAux.Clear();_aiKillCaptureTarget=reference;try{reference.__PortDiagAI();}finally{if(ownSlot>=0)Main.projectile[ownSlot]=savedOwnSlot;_aiKillCaptureTarget=null;}int aiKillIndex=0;if(NpcSnapshotStale(reference))staleNpcs=true;Pack(reference,ref expected,ref expectedAux);_ai3LastManagedVelocityX=expected.VelocityX;_ai3LastManagedVelocityY=expected.VelocityY;UnifiedRandomBridge.EndUntracked();untracked=false;UnifiedRandom second=new UnifiedRandom(24680);UnifiedRandomBridge.BeginUntracked(second);untracked=true;Main.rand=second;int frames=source.Type>=0&&source.Type<Main.projFrames.Length?Main.projFrames[source.Type]:0;NativeProjectileAiSimpleInput nativeInput=BuildSimpleAiInput(ref source,frames);status=trs_projectile_ai_simple_start(&source,&sourceAux,&nativeInput,out state,out command);int steps=0;while(status==0&&command.Kind!=0&&steps++<1024){NativeProjectileSchedulerHostResult result=default;if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);else if(command.Kind==5)result.FloatValue=Main.rand.NextFloat();else if(command.Kind==3&&command.Ints[0]==426)ExecuteStyle40Presentation(reference,command.Ints[1]!=0);else if(command.Kind==3&&(command.Ints[0]==399||command.Ints[0]==416||command.Ints[0]==421||command.Ints[0]==427)){result.Record=state.Record;result.Aux=state.Aux;if(command.Ints[0]==399||command.Ints[0]==416||command.Ints[0]==427)result.Record.LocalAi[1]=expected.LocalAi[1];else result.Record.LocalAi[0]=expected.LocalAi[0];result.HasProjectileDelta=1;}else if(command.Kind==3&&command.Ints[0]==450)ExecuteStyle196Presentation(reference,command.Ints[1]!=0);else if(command.Kind==2){int killIndex=aiKillIndex++;if(killIndex>=_aiKillPreRecords.Count)FailCase(name,tick,"AI kill checkpoint "+name+" type="+state.Record.Type+" native kill "+killIndex+" has no managed Kill");else{NativeProjectileRecord preRecord=_aiKillPreRecords[killIndex],nativePre=state.Record;NativeProjectileAux preAux=_aiKillPreAux[killIndex],nativePreAux=state.Aux;_aiKillCheckpoints++;_aiKillCheckpointStyles.Add(nativePre.AiStyle);if(!RecordEqual(ref nativePre,ref preRecord)||!AuxEqual(ref nativePreAux,ref preAux))FailCase(name,tick,"AI kill checkpoint "+name+" type="+state.Record.Type+" kill="+killIndex+" recordByte="+FirstRecordDifference(ref nativePre,ref preRecord)+" auxByte="+FirstAuxDifference(ref nativePreAux,ref preAux));}Projectile killed=new Projectile();NativeProjectileRecord killRecord=state.Record;NativeProjectileAux killAux=state.Aux;Apply(killed,ref killRecord,ref killAux);killed.Kill();Pack(killed,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind!=3&&command.Kind!=4&&command.Kind!=9&&command.Kind!=31)throw new InvalidOperationException("unexpected simple fixture command "+command.Kind);status=trs_projectile_ai_simple_resume(&state,&result,out NativeProjectileAiSimpleState output,out command);state=output;}if(status==0&&command.Kind==0&&aiKillIndex!=_aiKillPreRecords.Count)FailCase(name,tick,"AI kill checkpoint "+name+" managed kills="+_aiKillPreRecords.Count+" native kills="+aiKillIndex);UnifiedRandomBridge.EndUntracked();untracked=false;}
		finally{if(untracked)UnifiedRandomBridge.EndUntracked();Main.rand=saved;Main.musicPitch=savedPitch;Main.dust=savedDust;Main.gore=savedGore;for(int i=0;i<activeBefore.Length;i++)if(!activeBefore[i]&&Main.projectile[i].active)Main.projectile[i].active=false;}
		_aiSimpleCalls++;_aiSimpleStyles|=styleBit;NativeProjectileRecord actual=state.Record;_aiLastExpected=expected;if(status!=0||command.Kind!=0||!RecordEqual(ref expected,ref actual))FailCase(name,tick,"AI simple "+name+" status="+status+" command="+command.Kind+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" expectedPosition="+expected.PositionX+","+expected.PositionY+" actualPosition="+actual.PositionX+","+actual.PositionY+" expectedVelocity="+expected.VelocityX+","+expected.VelocityY+" actualVelocity="+actual.VelocityX+","+actual.VelocityY+" expectedVelocityBits="+FloatBits(expected.VelocityX)+","+FloatBits(expected.VelocityY)+" actualVelocityBits="+FloatBits(actual.VelocityX)+","+FloatBits(actual.VelocityY)+" velocityBits="+FloatBits(expected.VelocityX)+","+FloatBits(expected.VelocityY)+"/"+FloatBits(actual.VelocityX)+","+FloatBits(actual.VelocityY)+" expectedRotation="+expected.Rotation+" actualRotation="+actual.Rotation+" expectedAlpha="+expected.Alpha+" actualAlpha="+actual.Alpha+" expectedAi="+expected.Ai[0]+","+expected.Ai[1]+" actualAi="+actual.Ai[0]+","+actual.Ai[1]);
	}

	private static void RunAiContextCase(long tick,string name,ref NativeProjectileRecord record)
	{
		RunAiContextCaseSeeded(tick,name,ref record,24680);
	}

	private static void RunAiContextCaseSeeded(long tick,string name,ref NativeProjectileRecord record,int seed)
	{
		bool[] activeBefore=new bool[Main.projectile.Length];for(int i=0;i<activeBefore.Length;i++)activeBefore[i]=Main.projectile[i].active;WorldItem[] savedItems=Main.item;Main.item=new WorldItem[savedItems.Length];for(int i=0;i<Main.item.Length;i++)Main.item[i]=new WorldItem();Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();
		NativeProjectileAux aux=default;Projectile reference=new Projectile();NativeProjectileRecord input=record;Apply(reference,ref input,ref aux);int ownSlot=reference.whoAmI>=0&&reference.whoAmI<Main.projectile.Length?reference.whoAmI:-1;Projectile savedOwnSlot=ownSlot>=0?Main.projectile[ownSlot]:null;if(ownSlot>=0)Main.projectile[ownSlot]=reference;PackAiContext(reference);if(_ai3ControlFlipNpc>=0)_aiContextNpcs[_ai3ControlFlipNpc].Chaseable=(byte)(_aiContextNpcs[_ai3ControlFlipNpc].Chaseable==0?1:0);NativeProjectileRecord source=default;NativeProjectileAux sourceAux=default;Pack(reference,ref source,ref sourceAux);UnifiedRandom saved=Main.rand;NativeProjectileRecord expected=default;NativeProjectileAux expectedAux=default;int status=-99;NativeProjectileAiContextState state=default;NativeProjectileKillCommand command=default;bool untracked=false;bool staleNpcs=false;
		try{UnifiedRandom first=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(first);untracked=true;Main.rand=first;_aiKillPreRecords.Clear();_aiKillPreAux.Clear();_aiKillCaptureTarget=reference;try{reference.__PortDiagAI();}finally{if(ownSlot>=0)Main.projectile[ownSlot]=savedOwnSlot;_aiKillCaptureTarget=null;}int aiKillIndex=0;if(NpcSnapshotStale(reference))staleNpcs=true;Pack(reference,ref expected,ref expectedAux);_ai3LastManagedVelocityX=expected.VelocityX;_ai3LastManagedVelocityY=expected.VelocityY;UnifiedRandomBridge.EndUntracked();untracked=false;Dust[] managedDust=Main.dust;Main.dust=new Dust[managedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Gore[] managedGore=Main.gore;Main.gore=new Gore[managedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();UnifiedRandom second=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(second);untracked=true;Main.rand=second;NativeProjectileAiContextInput nativeInput=BuildContextAiInput(source.Type>=0&&source.Type<Main.projFrames.Length?Main.projFrames[source.Type]:0);fixed(NativeProjectileAiPlayer* players=_aiContextPlayers)fixed(NativeProjectileAiNpc* npcs=_aiContextNpcs)fixed(NativeProjectileAiContextPeer* peers=_aiContextPeers){status=trs_projectile_ai_context_start(&source,&sourceAux,&nativeInput,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out state,out command);int steps=0;while(status==0&&command.Kind!=0&&steps++<256){NativeProjectileSchedulerHostResult result=default;if(ExecuteStyle7Command(HostDeltaCommand(command.Kind)?Staged(state.Record,state.Aux):reference,ref command,ref result)){}else if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);else if(command.Kind==5)result.FloatValue=Main.rand.NextFloat();else if(command.Kind==2){int killIndex=aiKillIndex++;if(killIndex>=_aiKillPreRecords.Count)FailCase(name,tick,"AI kill checkpoint "+name+" type="+state.Record.Type+" native kill "+killIndex+" has no managed Kill");else{NativeProjectileRecord preRecord=_aiKillPreRecords[killIndex],nativePre=state.Record;NativeProjectileAux preAux=_aiKillPreAux[killIndex],nativePreAux=state.Aux;_aiKillCheckpoints++;_aiKillCheckpointStyles.Add(nativePre.AiStyle);if(!RecordEqual(ref nativePre,ref preRecord)||!AuxEqual(ref nativePreAux,ref preAux))FailCase(name,tick,"AI kill checkpoint "+name+" type="+state.Record.Type+" kill="+killIndex+" recordByte="+FirstRecordDifference(ref nativePre,ref preRecord)+" auxByte="+FirstAuxDifference(ref nativePreAux,ref preAux));}Projectile killed=new Projectile();NativeProjectileRecord killRecord=state.Record;NativeProjectileAux killAux=state.Aux;Apply(killed,ref killRecord,ref killAux);killed.Kill();Pack(killed,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==14){Projectile target;float key=command.Ints[1]==1?reference.ai[1]:reference.ai[0];if(((ProjectileKey)key).TryGetActive(command.Ints[0],out target)){result.BoolValue=1;NativeProjectileRecord targetRecord=default;NativeProjectileAux targetAux=default;Pack(target,ref targetRecord,ref targetAux);result.Record=targetRecord;result.Aux=targetAux;}}else if(command.Kind==15){}else if(command.Kind==16){result.BoolValue=0;}else if(command.Kind==17){}else if(command.Kind==18){}else if(command.Kind==20){}else if(command.Kind==22){}else if(command.Kind==23){}else if(command.Kind==3&&command.Ints[0]==459)ExecuteStyle18Presentation(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==460)ExecuteStyle107Presentation(reference,command.Ints[1],command.Ints[2]);else if(command.Kind==3&&command.Ints[0]==461)ExecuteStyle128Presentation(reference,command.Ints[1]!=0,command.Ints[2]);else if(command.Kind==3&&command.Ints[0]==462)ExecuteStyle129Presentation(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==463)ExecuteStyle105Presentation(reference,command.Floats[0]);else if(command.Kind==3&&command.Ints[0]==464)ExecuteStyle154Presentation(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==465)ExecuteStyle20Presentation(reference,command.Ints[1],command.Ints[2]!=0);else if(command.Kind==3&&command.Ints[0]==466)ExecuteStyle71Presentation(reference);else if(command.Kind==3&&command.Ints[0]==467)ExecuteStyle171Presentation(reference);else if(command.Kind==3&&command.Ints[0]==468)ExecuteStyle11Presentation(reference);else if(command.Kind==3&&command.Ints[0]==469)ExecuteStyle132Presentation(reference);else if(command.Kind==3&&command.Ints[0]==470)ExecuteStyle152Sound(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==471)ExecuteStyle152Presentation(reference,command.Ints[1],command.Ints[2]!=0,new Vector2(command.Floats[0],command.Floats[1]));else if(command.Kind==3&&command.Ints[0]==472)ExecuteStyle36Presentation(reference);else if(command.Kind==3&&command.Ints[0]==473)ExecuteStyle73Presentation(reference);else if(command.Kind==3&&command.Ints[0]==474)ExecuteStyle164Presentation(reference);else if(command.Kind==3&&command.Ints[0]==475&&state.Record.AiStyle==145){Projectile stormed=new Projectile();NativeProjectileRecord stormRecord=state.Record;NativeProjectileAux stormAux=state.Aux;Apply(stormed,ref stormRecord,ref stormAux);ExecuteStyle111Presentation(stormed,command.Floats[0],command.Floats[1]);Pack(stormed,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
			else if(command.Kind==3&&command.Ints[0]==475)ExecuteStyle111Presentation(reference,command.Floats[0],command.Floats[1]);else if(command.Kind==3&&command.Ints[0]==476){}else if(command.Kind==3&&command.Ints[0]==477)ExecuteStyle27Presentation(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==478)ExecuteStyle28Presentation(reference,command.Ints[1]);else if(command.Kind==3&&command.Ints[0]==479)ExecuteStyle90Presentation(reference,command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==480)ExecuteStyle89Presentation(reference,command.Ints[1]);else if(command.Kind==3&&(command.Ints[0]==481||command.Ints[0]==482)){}else if(command.Kind==3&&(command.Ints[0]==483||command.Ints[0]==484))ExecuteStyle138Presentation(reference,command.Ints[0]);else if(command.Kind==3&&command.Ints[0]==485)ExecuteStyle134Presentation(reference);else if(command.Kind==3&&command.Ints[0]==486)ExecuteStyle130Presentation(reference,command.Ints[1]!=0);else if(command.Kind==3&&(command.Ints[0]==487||command.Ints[0]==488))ExecuteStyle137Presentation(reference,command.Ints[0],command.Ints[1]!=0);else if(command.Kind==3&&command.Ints[0]==489)ExecuteStyle123Presentation(reference);else if(command.Kind==3&&command.Ints[0]>=490&&command.Ints[0]<=493)ExecuteStyle191Presentation(reference,command.Ints[0]);else if(command.Kind==3&&command.Ints[0]==494)ExecuteStyle208Presentation(reference,command.Ints[1],command.Floats[0]);else if(command.Kind==3&&command.Ints[0]==495)ExecuteStyle198Particle(reference,command.Floats[0],command.Floats[1]);else if(command.Kind==25){result.IntValue=0;}else if(command.Kind==26){Projectile golf=new Projectile();NativeProjectileRecord golfRecord=state.Record;NativeProjectileAux golfAux=state.Aux;Apply(golf,ref golfRecord,ref golfAux);result.IntValue=ExecuteStyle149GolfStep(golf);Pack(golf,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==28){Projectile sentry=new Projectile();NativeProjectileRecord sentryRecord=state.Record;NativeProjectileAux sentryAux=state.Aux;Apply(sentry,ref sentryRecord,ref sentryAux);ExecuteStyle138Reposition(sentry);Pack(sentry,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}else if(command.Kind==3&&command.Ints[0]>=510&&command.Ints[0]<=551)ExecuteStyle3Presentation(reference,command);else if(command.Kind==3&&command.Ints[0]>=497&&command.Ints[0]<=509)ExecuteStyle2Presentation(reference,command);else if(command.Kind==30)ExecuteStyle198Player(reference,command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3],command.Ints[4]!=0,false);else if(command.Kind!=3&&command.Kind!=4&&command.Kind!=6&&command.Kind!=7&&command.Kind!=8&&command.Kind!=29)throw new InvalidOperationException("unexpected context fixture command "+command.Kind);status=trs_projectile_ai_context_resume(&state,&result,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,peers,_aiContextPeers.Length,out NativeProjectileAiContextState output,out command);state=output;}}if(status==0&&command.Kind==0&&aiKillIndex!=_aiKillPreRecords.Count)FailCase(name,tick,"AI kill checkpoint "+name+" managed kills="+_aiKillPreRecords.Count+" native kills="+aiKillIndex);UnifiedRandomBridge.EndUntracked();untracked=false;if(expected.AiStyle==2||expected.AiStyle==3||expected.AiStyle==5){if(!(expected.AiStyle==3&&_ai3PhaseA)){UnifiedRandomBridge.BeginUntracked(first);int tailFirst=first.Next(1000000);UnifiedRandomBridge.EndUntracked();UnifiedRandomBridge.BeginUntracked(second);int tailSecond=second.Next(1000000);UnifiedRandomBridge.EndUntracked();if(tailFirst!=tailSecond)FailCase(name,tick,"style-2 "+name+" rng tail");}for(int i=0;i<managedDust.Length;i++)if(!DustEqual(managedDust[i],Main.dust[i])){FailCase(name,tick,"style-2 "+name+" dust "+i+" managed="+DustText(managedDust[i])+" native="+DustText(Main.dust[i]));break;}for(int i=0;i<managedGore.Length;i++)if(!GoreEqual(managedGore[i],Main.gore[i])){FailCase(name,tick,"style-2 "+name+" gore "+i);break;}if(!AuxEqual(ref expectedAux,ref state.Aux))FailCase(name,tick,"style-2 "+name+" aux");}}
		finally{if(untracked)UnifiedRandomBridge.EndUntracked();Main.rand=saved;Main.dust=savedDust;Main.item=savedItems;Main.gore=savedGore;for(int i=0;i<activeBefore.Length;i++)if(!activeBefore[i]&&Main.projectile[i].active)Main.projectile[i].active=false;}
		_aiContextCalls++;NativeProjectileRecord actual=state.Record;_aiLastExpected=expected;if(staleNpcs||status!=0||command.Kind!=0||!(_ai3PhaseA&&expected.AiStyle==3?RecordEqualPhaseA3(ref expected,ref actual):RecordEqual(ref expected,ref actual)))FailCase(name,tick,"AI context "+name+" npcSnapshotStale="+staleNpcs+" status="+status+" command="+command.Kind+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" expectedPosition="+expected.PositionX+","+expected.PositionY+" actualPosition="+actual.PositionX+","+actual.PositionY+" expectedVelocity="+expected.VelocityX+","+expected.VelocityY+" actualVelocity="+actual.VelocityX+","+actual.VelocityY+" velocityBits="+FloatBits(expected.VelocityX)+","+FloatBits(expected.VelocityY)+"/"+FloatBits(actual.VelocityX)+","+FloatBits(actual.VelocityY)+" expectedRotation="+expected.Rotation+" actualRotation="+actual.Rotation+" expectedAlpha="+expected.Alpha+" actualAlpha="+actual.Alpha+" expectedAi="+expected.Ai[0]+","+expected.Ai[1]+" actualAi="+actual.Ai[0]+","+actual.Ai[1]+" expectedFrame="+expected.Frame+" actualFrame="+actual.Frame+" expectedFrameCounter="+expected.FrameCounter+" actualFrameCounter="+actual.FrameCounter+" expectedSpriteDirection="+expected.SpriteDirection+" actualSpriteDirection="+actual.SpriteDirection+" expectedDirection="+expected.Direction+" actualDirection="+actual.Direction+" "+AllRecordDifferences(ref expected,ref actual));
	}

	private static void RunAiPureCase(long tick,string name,ref NativeProjectileRecord record,int styleBit)
	{
		NativeProjectileAux aux=default;Projectile reference=new Projectile();NativeProjectileRecord expectedInput=record;Apply(reference,ref expectedInput,ref aux);NativeProjectileRecord source=default;NativeProjectileAux sourceAux=default;Pack(reference,ref source,ref sourceAux);reference.__PortDiagAI();NativeProjectileRecord expected=default;NativeProjectileAux expectedAux=default;Pack(reference,ref expected,ref expectedAux);
		int frames=source.Type>=0&&source.Type<Main.projFrames.Length?Main.projFrames[source.Type]:0;int status=trs_projectile_ai_pure_detached(&source,frames,out NativeProjectileRecord actual);_aiPureCalls++;_aiPureStyles|=styleBit;
		if(status!=0||!RecordEqual(ref expected,ref actual))Fail(tick,"AI pure "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expected,ref actual));
	}

	private static void UpdatePlanChecks(long tick)
	{
		const int Count=5;
		NativeProjectileRecord[] saved=new NativeProjectileRecord[Count];
		for(int i=0;i<Count;i++)saved[i]=_records[i];
		try
		{
			NativeProjectileRecord record=_records[0];record.Present=0;record.Active=0;_records[0]=record;
			record=_records[1];record.Present=1;record.Active=0;record.ExtraUpdates=4;_records[1]=record;
			record=_records[2];record.Present=1;record.Active=1;record.ExtraUpdates=-1;record.NumUpdates=17;_records[2]=record;
			record=_records[3];record.Present=1;record.Active=1;record.Type=640;record.ExtraUpdates=2;record.NumUpdates=9;record.Ai[1]=1.5f;_records[3]=record;
			record=_records[4];record.Present=1;record.Active=1;record.Type=1;record.ExtraUpdates=0;record.NumUpdates=5;record.Ai[1]=0f;_records[4]=record;
			fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
				if(trs_projectile_import_all(r,a,g,k,Slots)!=0){Fail(tick,"targeted update-plan import failed");return;}
			fixed(NativeProjectileUpdateSnapshot* snapshot=&_updateSnapshot)fixed(NativeProjectileUpdatePlayer* players=_updatePlayers)
				if(trs_projectile_update_import(snapshot,players,_updatePlayers.Length)!=0){Fail(tick,"targeted update-plan snapshot import failed");return;}
			fixed(NativeProjectileUpdatePlan* plans=_roundUpdatePlans)
			{
				int status=trs_projectile_update_plan(plans,_roundUpdatePlans.Length,out int required);
				if(status!=0||required!=ActiveSlots){Fail(tick,"targeted update plan status="+status+" required="+required);return;}
				_updatePlanTargetedCalls++;
				for(int i=0;i<Count;i++)
				{
					NativeProjectileUpdatePlan expected=ExpectedUpdatePlan(i,ref _records[i]);NativeProjectileUpdatePlan actual=_roundUpdatePlans[i];
					if(actual.Disposition!=3)_updateTargetedEarlyReturns++;_updateTargetedPlannedSteps+=actual.StepCount;_updateTargetedDelayedSteps+=actual.DelayedSteps;
					if(actual.Slot!=expected.Slot||actual.Disposition!=expected.Disposition||actual.InitialExtraUpdates!=expected.InitialExtraUpdates||actual.StepCount!=expected.StepCount||actual.FirstNumUpdates!=expected.FirstNumUpdates||actual.FinalNumUpdates!=expected.FinalNumUpdates||actual.DelayedSteps!=expected.DelayedSteps||FloatBits(actual.FinalAi1)!=FloatBits(expected.FinalAi1)){Fail(tick,"targeted update plan slot "+i+" differs disposition="+actual.Disposition+" steps="+actual.StepCount+" first="+actual.FirstNumUpdates+" final="+actual.FinalNumUpdates+" delayed="+actual.DelayedSteps);return;}
				}
			}
		}
		finally
		{
			for(int i=0;i<Count;i++)_records[i]=saved[i];
			RestoreNative(tick);
		}
	}

	private static void UpdateLifetimeChecks(long tick)
	{
		RunLifetimeCase(tick,"inactive",new NativeProjectileUpdateLifetimeInput{Active=0,TimeLeft=9,Penetrate=1,Owner=2,MyPlayer=2},new NativeProjectileUpdateLifetimeResult[0],new byte[0],0,0,9,1);
		RunLifetimeCase(tick,"local",new NativeProjectileUpdateLifetimeInput{Active=1,TimeLeft=9,Penetrate=1,Owner=2,MyPlayer=2},new NativeProjectileUpdateLifetimeResult[0],new byte[0],2,1,8,1);
		RunLifetimeCase(tick,"dd2-overflow",new NativeProjectileUpdateLifetimeInput{Active=1,IsDd2Turret=1,Dd2Ongoing=1,TimeLeft=int.MaxValue,Penetrate=1,Owner=2,MyPlayer=2},new NativeProjectileUpdateLifetimeResult[0],new byte[0],2,1,int.MaxValue,1);
		RunLifetimeCase(tick,"time-then-penetration",new NativeProjectileUpdateLifetimeInput{Active=1,TimeLeft=1,Penetrate=0,Owner=2,MyPlayer=2},new[]{new NativeProjectileUpdateLifetimeResult{Status=0,Active=0,TimeLeft=0,Penetrate=0},new NativeProjectileUpdateLifetimeResult{Status=0,Active=0,TimeLeft=0,Penetrate=0}},new byte[]{1,2},0,0,0,0);
		RunLifetimeCase(tick,"penetration-nonlocal",new NativeProjectileUpdateLifetimeInput{Active=1,TimeLeft=8,Penetrate=0,Owner=3,MyPlayer=2},new[]{new NativeProjectileUpdateLifetimeResult{Status=0,Active=1,TimeLeft=7,Penetrate=5}},new byte[]{2},1,1,7,5);
		RunLifetimeCase(tick,"nonlocal",new NativeProjectileUpdateLifetimeInput{Active=1,TimeLeft=8,Penetrate=1,Owner=3,MyPlayer=2},new NativeProjectileUpdateLifetimeResult[0],new byte[0],1,1,7,1);
	}

	private static void RunLifetimeCase(long tick,string name,NativeProjectileUpdateLifetimeInput input,NativeProjectileUpdateLifetimeResult[] results,byte[] reasons,byte expectedDisposition,byte expectedActive,int expectedTimeLeft,int expectedPenetrate)
	{
		NativeProjectileUpdateLifetimeState state;NativeProjectileUpdateLifetimeCommand command;
		int status=trs_projectile_update_lifetime_begin(&input,out state,out command);_updateLifetimeCalls++;
		if(status!=0){Fail(tick,"update lifetime "+name+" begin status="+status);return;}
		if(results.Length!=reasons.Length){Fail(tick,"update lifetime "+name+" invalid managed fixture");return;}
		for(int i=0;i<results.Length;i++)
		{
			if(command.Kind!=1||command.Reason!=reasons[i]){Fail(tick,"update lifetime "+name+" command "+i+" kind="+command.Kind+" reason="+command.Reason);return;}
			_updateLifetimeKillRequests++;if(command.Reason==1)_updateLifetimeTimeKills++;else if(command.Reason==2)_updateLifetimePenetrationKills++;
			NativeProjectileUpdateLifetimeResult result=results[i];status=trs_projectile_update_lifetime_resume(&state,&result,out command);
			if(status!=0){Fail(tick,"update lifetime "+name+" resume "+i+" status="+status);return;}
		}
		if(command.Kind!=0||command.Disposition!=expectedDisposition||command.Active!=expectedActive||command.TimeLeft!=expectedTimeLeft||command.Penetrate!=expectedPenetrate||command.KillRequests!=reasons.Length){Fail(tick,"update lifetime "+name+" final kind="+command.Kind+" disposition="+command.Disposition+" active="+command.Active+" timeLeft="+command.TimeLeft+" penetrate="+command.Penetrate+" kills="+command.KillRequests);return;}
		if(command.Disposition==0)_updateLifetimeInactive++;else if(command.Disposition==1)_updateLifetimeNonlocal++;else if(command.Disposition==2)_updateLifetimeLocal++;
	}

	private static void UpdateTrailChecks(long tick)
	{
		NativeProjectileRecord record=default;record.PositionX=1f;record.PositionY=2f;record.VelocityX=3f;record.VelocityY=4f;record.Rotation=0.75f;record.SpriteDirection=-1;record.TrailLength=4;record.Type=1;
		NativeProjectileAux aux=default;float* x=aux.OldPosX;float* y=aux.OldPosY;float* r=aux.OldRot;int* d=aux.OldSpriteDirection;for(int i=0;i<4;i++){x[i]=10f+i*10f;y[i]=11f+i*10f;r[i]=0.1f+i*0.1f;d[i]=i+1;}
		for(int mode=0;mode<=5;mode++)
		{
			NativeProjectileRecord current=record;if(mode==1)current.FrameCounter=0;if(mode==4)current.NumUpdates=0;
			RunTrailCase(tick,"mode-"+mode,ref current,ref aux,new NativeProjectileUpdateTrailInput{Mode=mode,OwnerDeltaX=1f,OwnerDeltaY=2f});
		}
		NativeProjectileRecord stationary=record;stationary.Type=466;stationary.VelocityX=0f;stationary.VelocityY=0f;stationary.FrameCounter=0;
		RunTrailCase(tick,"stationary-466",ref stationary,ref aux,new NativeProjectileUpdateTrailInput{Mode=1});
		NativeProjectileRecord noTrail=record;noTrail.TrailLength=0;RunTrailCase(tick,"no-trail",ref noTrail,ref aux,new NativeProjectileUpdateTrailInput{Mode=-1});
	}

	private static void RunTrailCase(long tick,string name,ref NativeProjectileRecord record,ref NativeProjectileAux aux,NativeProjectileUpdateTrailInput input)
	{
		NativeProjectileAux expected=ExpectedTrail(ref record,ref aux,input,out NativeProjectileUpdateTrailCommand expectedCommand);
		int status;NativeProjectileAux actual;NativeProjectileUpdateTrailCommand actualCommand;
		NativeProjectileRecord recordCopy=record;NativeProjectileAux auxCopy=aux;status=trs_projectile_update_trail_detached(&recordCopy,&auxCopy,&input,out actual,out actualCommand);
		_updateTrailCalls++;if(input.Mode>=0)_updateTrailModes|=1<<input.Mode;if(actualCommand.Kind!=0)_updateTrailPresentationCommands++;
		if(status!=0||!AuxEqual(ref expected,ref actual)||actualCommand.Kind!=expectedCommand.Kind||actualCommand.ProjectileType!=expectedCommand.ProjectileType||FloatBits(actualCommand.PositionX)!=FloatBits(expectedCommand.PositionX)||FloatBits(actualCommand.PositionY)!=FloatBits(expectedCommand.PositionY)||FloatBits(actualCommand.Rotation)!=FloatBits(expectedCommand.Rotation))Fail(tick,"update trail "+name+" status="+status+" auxByte="+FirstAuxDifference(ref expected,ref actual)+" command="+actualCommand.Kind+"/"+expectedCommand.Kind);
	}

	private static NativeProjectileAux ExpectedTrail(ref NativeProjectileRecord record,ref NativeProjectileAux source,NativeProjectileUpdateTrailInput input,out NativeProjectileUpdateTrailCommand command)
	{
		NativeProjectileAux next=source;command=default;int length=record.TrailLength,mode=input.Mode;if(mode<0)return next;
		float* x=next.OldPosX;float* y=next.OldPosY;float* r=next.OldRot;int* d=next.OldSpriteDirection;
		{
			bool update=mode!=1||record.FrameCounter==0||(x[0]==0f&&y[0]==0f);if(!update)return next;
			bool full=mode>=2;for(int i=length-1;i>0;i--){x[i]=x[i-1];y[i]=y[i-1];if(full){r[i]=r[i-1];d[i]=d[i-1];}}
			x[0]=record.PositionX;y[0]=record.PositionY;if(full){r[0]=mode==5?new Vector2(record.VelocityX,record.VelocityY).ToRotation():record.Rotation;d[0]=record.SpriteDirection;}
			if(mode==1&&record.VelocityX==0f&&record.VelocityY==0f&&(record.Type==466||record.Type==580))command=new NativeProjectileUpdateTrailCommand{Kind=1,ProjectileType=record.Type,PositionX=x[length-1],PositionY=y[length-1],Rotation=record.Rotation};
			if(mode==3){for(int i=length-1;i>0;i--)if(x[i]!=0f||y[i]!=0f){Vector2 previous=new Vector2(x[i-1],y[i-1]),current=new Vector2(x[i],y[i]);if(Vector2.Distance(current,previous)>2f){current=Vector2.Lerp(current,previous,0.65f);x[i]=current.X;y[i]=current.Y;}r[i]=(previous-current).SafeNormalize(Vector2.Zero).ToRotation();}}
			else if(mode==4&&record.NumUpdates==0){for(int i=1;i<length;i++)if(x[i]!=0f||y[i]!=0f){x[i]+=input.OwnerDeltaX;y[i]+=input.OwnerDeltaY;}}
		}
		return next;
	}

	private static void UpdateLiquidChecks(long tick)
	{
		NativeProjectileRecord record=default;record.Type=1;record.Light=0.75f;
		RunLiquidCase(tick,"water",ref record,false,false,true,false,false);
		RunLiquidCase(tick,"lava",ref record,false,true,true,false,false);
		RunLiquidCase(tick,"honey",ref record,false,false,true,true,false);
		RunLiquidCase(tick,"shimmer",ref record,false,false,true,false,true);
		NativeProjectileRecord leaving=record;leaving.Wet=1;RunLiquidCase(tick,"leave-water",ref leaving,false,false,false,false,false);
		NativeProjectileRecord type155=record;type155.Type=155;type155.Wet=1;type155.VelocityY=6f;RunLiquidCase(tick,"type-155-leave",ref type155,false,false,false,false,false);
		NativeProjectileRecord sensitive=record;sensitive.Type=2;sensitive.Wet=1;RunLiquidCase(tick,"destroy-transform",ref sensitive,true,false,true,false,false);
		NativeProjectileRecord extinguished=record;extinguished.Type=34;extinguished.Wet=1;extinguished.LavaWet=1;RunLiquidCase(tick,"type-34",ref extinguished,false,true,true,false,false);
		NativeProjectileRecord hostile=record;hostile.Type=80;hostile.Ai[0]=0f;RunLiquidCase(tick,"type-80",ref hostile,false,true,true,false,false);
		NativeProjectileRecord ignored=record;ignored.Flags0|=1u<<17;ignored.ShimmerWet=1;ignored.WetCount=3;RunLiquidCase(tick,"ignore-water",ref ignored,false,true,true,true,true);
		foreach(int type in new[]{242,302,638}){NativeProjectileRecord forced=record;forced.Type=type;forced.Wet=1;RunLiquidCase(tick,"forced-dry-"+type,ref forced,false,false,false,false,false);}
	}

	private static void RunLiquidCase(long tick,string name,ref NativeProjectileRecord record,bool destroyed,bool lava,bool wet,bool honey,bool shimmer)
	{
		NativeProjectileRecord expected=record;NativeProjectileUpdateLiquidCommands expectedCommands=default;ExpectedLiquid(ref expected,destroyed,lava,wet,honey,shimmer,ref expectedCommands);
		NativeProjectileRecord source=record,actual;NativeProjectileUpdateLiquidCommands actualCommands;
		int status=trs_projectile_update_liquid_from_contacts_detached(&source,B(destroyed),B(lava),B(wet),B(honey),B(shimmer),out actual,out actualCommands);
		_updateLiquidCalls++;if(lava)_updateLiquidContacts|=1;if(wet)_updateLiquidContacts|=2;if(honey)_updateLiquidContacts|=4;if(shimmer)_updateLiquidContacts|=8;
		_updateLiquidCommands+=actualCommands.Count;for(int i=0;i<actualCommands.Count;i++)_updateLiquidCommandKinds|=1<<actualCommands.Kinds[i];
		if(status!=0||!RecordEqual(ref expected,ref actual)||!LiquidCommandsEqual(ref expectedCommands,ref actualCommands))Fail(tick,"update liquid "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" commands="+LiquidCommandText(ref actualCommands)+"/"+LiquidCommandText(ref expectedCommands));
	}

	private static void ExpectedLiquid(ref NativeProjectileRecord record,bool destroyed,bool lavaContact,bool wetContact,bool honeyContact,bool shimmerContact,ref NativeProjectileUpdateLiquidCommands commands)
	{
		if(record.Type==242||record.Type==302||record.Type==638)record.Wet=0;
		if((record.Flags0&(1u<<17))==0)
		{
			bool lava=lavaContact,wet=wetContact;if(lava)record.LavaWet=1;if(honeyContact)record.HoneyWet=1;if(shimmerContact)record.ShimmerWet=1;
			if(record.Wet!=0&&record.LavaWet==0){if(destroyed)LiquidPush(ref commands,1);if(record.Type==2){LiquidPush(ref commands,2);record.Light=0f;}}
			if(record.Type==34&&record.LavaWet!=0){wet=false;record.Wet=0;record.LavaWet=0;}
			if(record.Type==80){wet=false;record.Wet=0;if(lava&&record.Ai[0]>=0f)LiquidPush(ref commands,3);}
			if(wet){if(record.Type!=155&&record.WetCount==0&&record.Wet==0)LiquidPush(ref commands,(byte)(!lava?(record.ShimmerWet!=0?4:record.HoneyWet!=0?5:6):7));record.Wet=1;}
			else if(record.Wet!=0){record.Wet=0;if(record.Type==155)record.VelocityY*=0.5f;else if(record.LavaWet!=0)record.LavaWet=0;else if(record.WetCount==0){record.WetCount=10;LiquidPush(ref commands,(byte)(record.ShimmerWet!=0?8:record.HoneyWet!=0?9:10));}}
			if(record.Wet==0){record.LavaWet=0;record.HoneyWet=0;record.ShimmerWet=0;}if(record.WetCount>0)record.WetCount--;
		}
		if(record.ShimmerWet!=0)LiquidPush(ref commands,12);
	}

	private static void LiquidPush(ref NativeProjectileUpdateLiquidCommands commands,byte kind){if(commands.Count>=8)throw new InvalidOperationException("liquid command overflow");fixed(byte* kinds=commands.Kinds)kinds[commands.Count++]=kind;}
	private static bool LiquidCommandsEqual(ref NativeProjectileUpdateLiquidCommands a,ref NativeProjectileUpdateLiquidCommands b){if(a.Count!=b.Count)return false;fixed(byte* x=a.Kinds,y=b.Kinds)for(int i=0;i<a.Count;i++)if(x[i]!=y[i])return false;return true;}
	private static string LiquidCommandText(ref NativeProjectileUpdateLiquidCommands value){string text="[";fixed(byte* kinds=value.Kinds)for(int i=0;i<value.Count;i++)text+=(i==0?"":",")+kinds[i];return text+"]";}

	private static void UpdateCommonChecks(long tick)
	{
		NativeProjectileRecord record=default;NativeProjectileAux aux=default;record.Flags0=1u<<9;aux.PlayerImmune[0]=2;aux.PlayerImmune[1]=-1;aux.LocalNpcImmunity[0]=1;aux.LocalNpcImmunity[1]=3;aux.LocalNpcImmunity[2]=4;
		NativeProjectileUpdateCommonInput input=CommonInput(0);input.MaxNpcs=2;RunCommonCase(tick,"immunity",ref record,ref aux,input);
		record=default;aux=default;record.Active=1;record.PositionX=10f;record.PositionY=10f;record.Width=8;record.Height=8;record.Flags0=(1u<<14)|(1u<<12);record.NumUpdates=-1;record.Owner=7;record.OriginalDamage=100;record.MinionSlots=1.5f;record.VelocityX=6f;record.VelocityY=2f;record.GfxOffY=20f;record.StepSpeed=0.5f;record.SoundDelay=2;
		input=CommonInput(1);input.WhoAmI=12;input.MyPlayer=7;input.OwnerValid=1;input.OwnerActive=1;input.OwnerMinionDamage=1.25f;input.OwnerNumMinions=3;input.OwnerSlotsMinions=2f;input.OwnerMaxMinions=10;RunCommonCase(tick,"prefix-minion",ref record,ref aux,input);
		NativeProjectileRecord over=record;over.Type=626;NativeProjectileUpdateCommonInput overInput=input;overInput.OwnerSlotsMinions=9f;RunCommonCase(tick,"minion-over-cap",ref over,ref aux,overInput);
		NativeProjectileRecord boundary=default;boundary.Active=1;boundary.PositionX=float.NaN;boundary.PositionY=20f;boundary.Width=10;boundary.Height=20;boundary.Flags0=1u<<14;boundary.Owner=2;NativeProjectileUpdateCommonInput boundaryInput=CommonInput(1);boundaryInput.OwnerValid=1;boundaryInput.OwnerActive=1;boundaryInput.OwnerCenterX=50f;boundaryInput.OwnerCenterY=60f;RunCommonCase(tick,"boundary-teleport",ref boundary,ref aux,boundaryInput);boundaryInput.OwnerDead=1;RunCommonCase(tick,"boundary-kill",ref boundary,ref aux,boundaryInput);
		NativeProjectileRecord wind=default;wind.Active=1;wind.AiStyle=1;wind.PositionX=20f;wind.PositionY=20f;wind.Width=10;wind.Height=10;wind.VelocityX=1f;wind.Owner=255;NativeProjectileUpdateCommonInput windInput=CommonInput(2);windInput.WorldSurface=10;windInput.WindSpeedCurrent=-0.5f;windInput.WindPhysicsStrength=0.2f;windInput.WindPhysics=1;windInput.CenterTilePresent=1;windInput.OwnerValid=1;windInput.OwnerActive=1;RunCommonCase(tick,"wind",ref wind,ref aux,windInput);windInput.WindImmunity=1;RunCommonCase(tick,"wind-immune",ref wind,ref aux,windInput);windInput.WindImmunity=-1;wind.Owner=2;windInput.OwnerActive=0;RunCommonCase(tick,"owner-inactive",ref wind,ref aux,windInput);
		NativeProjectileRecord integrate=wind;integrate.Owner=255;integrate.Wet=1;integrate.VelocityX=-3f;integrate.VelocityY=4f;integrate.Direction=1;NativeProjectileUpdateCommonInput integrateInput=CommonInput(3);integrateInput.WetVelocityX=-1f;integrateInput.WetVelocityY=2f;RunCommonCase(tick,"integrate-wet",ref integrate,ref aux,integrateInput);integrate.AiStyle=3;integrate.Ai[0]=1f;RunCommonCase(tick,"manual-direction",ref integrate,ref aux,integrateInput);
	}

	private static NativeProjectileUpdateCommonInput CommonInput(byte phase){return new NativeProjectileUpdateCommonInput{Phase=phase,MyPlayer=255,MaxNpcs=200,LeftWorld=0f,RightWorld=1000f,TopWorld=0f,BottomWorld=1000f,WindImmunity=-1};}

	private static void RunCommonCase(long tick,string name,ref NativeProjectileRecord record,ref NativeProjectileAux aux,NativeProjectileUpdateCommonInput input)
	{
		NativeProjectileRecord expectedRecord=record;NativeProjectileAux expectedAux=aux;NativeProjectileUpdateCommonResult expected=ExpectedCommon(ref expectedRecord,ref expectedAux,input);
		NativeProjectileRecord source=record,actualRecord;NativeProjectileAux sourceAux=aux,actualAux;NativeProjectileUpdateCommonResult actual;int status=trs_projectile_update_common_detached(&source,&sourceAux,&input,out actualRecord,out actualAux,out actual);
		_updateCommonCalls++;_updateCommonPhases|=1<<input.Phase;_updateCommonCommands+=actual.CommandCount;for(int i=0;i<actual.CommandCount;i++)_updateCommonCommandKinds|=1<<actual.CommandKinds[i];
		if(status!=0||!RecordEqual(ref expectedRecord,ref actualRecord)||!AuxEqual(ref expectedAux,ref actualAux)||!CommonResultEqual(ref expected,ref actual))Fail(tick,"update common "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expectedRecord,ref actualRecord)+" auxByte="+FirstAuxDifference(ref expectedAux,ref actualAux)+" commands="+CommonCommandText(ref actual)+"/"+CommonCommandText(ref expected));
	}

	private static NativeProjectileUpdateCommonResult ExpectedCommon(ref NativeProjectileRecord record,ref NativeProjectileAux aux,NativeProjectileUpdateCommonInput input)
	{
		NativeProjectileUpdateCommonResult result=default;result.OwnerNumMinions=input.OwnerNumMinions;result.OwnerSlotsMinions=input.OwnerSlotsMinions;
		if(input.Phase==0){for(int i=0;i<255;i++)if(aux.PlayerImmune[i]>0)aux.PlayerImmune[i]--;if((record.Flags0&(1u<<9))!=0)for(int i=0;i<input.MaxNpcs;i++)if(aux.LocalNpcImmunity[i]>0)aux.LocalNpcImmunity[i]--;return result;}
		if(input.Phase==1)
		{
			bool outside=record.AiStyle!=3&&(record.PositionX<=input.LeftWorld||record.PositionX+record.Width>=input.RightWorld||record.PositionY<=input.TopWorld||record.PositionY+record.Height>=input.BottomWorld||float.IsNaN(record.PositionX)||float.IsNaN(record.PositionY));
			if(outside){if((record.Flags0&(1u<<14))!=0&&input.OwnerValid!=0&&input.OwnerActive!=0&&input.OwnerDead==0){record.PositionX=input.OwnerCenterX-record.Width*0.5f;record.PositionY=input.OwnerCenterY-record.Height*0.5f;record.Flags0|=1u<<12;}else{record.Active=0;CommonPush(ref result,1);}result.Disposition=1;return result;}
			bool minion=(record.Flags0&(1u<<14))!=0,sentry=(record.Flags0&(1u<<5))!=0;if(record.NumUpdates==-1&&(minion||sentry))record.Damage=(int)(record.OriginalDamage*input.OwnerMinionDamage+0.000005f);
			if(minion&&record.NumUpdates==-1&&record.Type!=625&&record.Type!=628){record.MinionPos=input.OwnerNumMinions;if(input.OwnerSlotsMinions+record.MinionSlots>input.OwnerMaxMinions&&record.Owner==input.MyPlayer){if(record.Type==626||record.Type==627)CommonPush(ref result,4);CommonPush(ref result,3);}else{result.OwnerNumMinions=input.OwnerNumMinions+1;result.OwnerSlotsMinions=input.OwnerSlotsMinions+record.MinionSlots;CommonPush(ref result,5);}}
			float amount=1f+Math.Abs(record.VelocityX)/3f;if(record.GfxOffY>0f){record.GfxOffY-=amount*record.StepSpeed;if(record.GfxOffY<0f)record.GfxOffY=0f;}else if(record.GfxOffY<0f){record.GfxOffY+=amount*record.StepSpeed;if(record.GfxOffY>0f)record.GfxOffY=0f;}if(record.GfxOffY>16f)record.GfxOffY=16f;if(record.GfxOffY< -16f)record.GfxOffY=-16f;record.OldVelocityX=record.VelocityX;record.OldVelocityY=record.VelocityY;record.WhoAmI=input.WhoAmI;if(record.SoundDelay>0)record.SoundDelay--;record.Flags0&=~(1u<<12);return result;
		}
		if(input.Phase==2){float centerY=record.PositionY+record.Height*0.5f,wind=input.WindSpeedCurrent*input.WindPhysicsStrength;if(CommonUsesWind(ref record,input)&&centerY<input.WorldSurface*16.0&&input.CenterTilePresent!=0&&input.CenterTileWall==0&&((record.VelocityX>0f&&input.WindSpeedCurrent<0f)||(record.VelocityX<0f&&input.WindSpeedCurrent>0f)||Math.Abs(record.VelocityX)<Math.Abs(wind)*180f)&&Math.Abs(record.VelocityX)<16f)record.VelocityX+=wind;if(record.Owner<255&&(input.OwnerValid==0||input.OwnerActive==0))CommonPush(ref result,2);return result;}
		bool excluded=record.AiStyle==4||record.AiStyle==38||record.AiStyle==84||record.AiStyle==148||(record.AiStyle==7&&record.Ai[0]==2f)||((record.Type==440||record.Type==449||record.Type==606)&&record.Ai[1]==1f)||(record.AiStyle==93&&record.Ai[0]<0f)||record.Type==540||record.Type==756||record.Type==818||record.Type==856||record.Type==961||record.Type==1041||record.Type==1125||record.Type==933||record.Type==1100||input.IsGolfBall!=0;if(!excluded&&(record.Flags0&(1u<<15))==0){if(record.Wet!=0){record.PositionX+=input.WetVelocityX;record.PositionY+=input.WetVelocityY;}else{record.PositionX+=record.VelocityX;record.PositionY+=record.VelocityY;}}if(CommonAutoDirection(ref record))record.Direction=record.VelocityX<0f?-1:1;return result;
	}

	private static bool CommonUsesWind(ref NativeProjectileRecord record,NativeProjectileUpdateCommonInput input){if(input.WindPhysics==0)return false;if(input.WindImmunity>=0)return input.WindImmunity==0;switch(record.AiStyle){case 1:case 2:case 8:case 10:case 14:case 16:case 17:case 21:case 24:case 28:case 29:case 32:case 33:case 34:case 35:case 49:case 72:case 93:case 96:case 106:return true;default:return false;}}
	private static bool CommonAutoDirection(ref NativeProjectileRecord record){return !((record.AiStyle==3&&record.Ai[0]==1f)||(record.AiStyle==7&&record.Ai[0]==1f)||(record.AiStyle==13&&record.Ai[0]==1f)||record.AiStyle==65||record.AiStyle==69||record.AiStyle==114||record.AiStyle==123||record.AiStyle==112||record.AiStyle==67||record.AiStyle==26||record.AiStyle==15||record.AiStyle==150||(record.Flags1&(1u<<1))!=0);}
	private static void CommonPush(ref NativeProjectileUpdateCommonResult result,byte kind){result.CommandKinds[result.CommandCount++]=kind;}
	private static bool CommonResultEqual(ref NativeProjectileUpdateCommonResult a,ref NativeProjectileUpdateCommonResult b){if(a.CommandCount!=b.CommandCount||a.Disposition!=b.Disposition||a.OwnerNumMinions!=b.OwnerNumMinions||FloatBits(a.OwnerSlotsMinions)!=FloatBits(b.OwnerSlotsMinions))return false;for(int i=0;i<a.CommandCount;i++)if(a.CommandKinds[i]!=b.CommandKinds[i])return false;return true;}
	private static string CommonCommandText(ref NativeProjectileUpdateCommonResult value){string text="[";for(int i=0;i<value.CommandCount;i++)text+=(i==0?"":",")+value.CommandKinds[i];return text+"]";}

	private static void MovementSetupChecks(long tick)
	{
		NativeProjectileRecord record=default;record.PositionX=100f;record.PositionY=200f;record.Width=20;record.Height=30;record.Scale=1f;NativeProjectileMovementSetupInput input=new NativeProjectileMovementSetupInput{ForcePlateDetection=-1,OwnerBottomY=220f};RunMovementSetupCase(tick,"base",ref record,input,1,1,0);
		input.ProjectileIsPet=1;RunMovementSetupCase(tick,"pet",ref record,input,2,1,0);input.OwnerBottomY=260f;RunMovementSetupCase(tick,"pet-below",ref record,input,4,1,0);input.ProjectileIsPet=0;
		foreach(int type in new[]{378,281,253,24,9,1037,1049,12,15,13,663,665,667,677,678,679,688,689,690,691,692,693,1105}){record.Type=type;RunMovementSetupCase(tick,"fall-false-"+type,ref record,input,8,0,0);}foreach(int type in new[]{317,373,759}){record.Type=type;RunMovementSetupCase(tick,"fall-true-"+type,ref record,input,16,0,0);}
		record.Type=1;record.AiStyle=10;input.FallingBlockNoPlatformFall=1;RunMovementSetupCase(tick,"falling-block",ref record,input,32,0,0);input.FallingBlockNoPlatformFall=0;record.AiStyle=0;
		foreach(int type in new[]{1023,822,689,28,617,533}){record.Type=type;record.Ai[0]=type==533?6f:0f;record.Scale=type==617?1.25f:1f;RunMovementSetupCase(tick,"dimensions-"+type,ref record,input,0,1,0);}record.Type=1;input.IsPhaseblade=1;RunMovementSetupCase(tick,"phaseblade",ref record,input,0,2,0);input.IsPhaseblade=0;
		input.ForcePlateDetection=0;RunMovementSetupCase(tick,"plate-disabled",ref record,input,0,0,1);input.ForcePlateDetection=1;RunMovementSetupCase(tick,"plate-forced",ref record,input,0,0,2);
	}

	private static void RunMovementSetupCase(long tick,string name,ref NativeProjectileRecord record,NativeProjectileMovementSetupInput input,int fallRule,int dimensionRule,int plateRule)
	{
		NativeProjectileMovementSetupResult expected=ExpectedMovementSetup(ref record,input),actual;NativeProjectileRecord source=record;int status=trs_projectile_movement_setup_detached(&source,&input,out actual);_movementSetupCalls++;_movementFallRules|=fallRule;_movementDimensionRules|=dimensionRule;_movementPlateRules|=plateRule;
		if(status!=0||!MovementSetupEqual(ref expected,ref actual))Fail(tick,"movement setup "+name+" status="+status+" actual="+MovementSetupText(ref actual)+" expected="+MovementSetupText(ref expected));
	}

	private static NativeProjectileMovementSetupResult ExpectedMovementSetup(ref NativeProjectileRecord record,NativeProjectileMovementSetupInput input)
	{
		bool fall=true;float bottom=record.PositionY+record.Height;if(input.ProjectileIsPet!=0){fall=false;if(input.OwnerBottomY-12f>bottom)fall=true;}if(record.Type==500||record.Type==653||record.Type==1018){fall=false;if(input.OwnerBottomY>bottom+4f)fall=true;}if(record.Type==378)fall=false;if(record.AiStyle==62||record.AiStyle==66||record.Type==317||record.Type==373)fall=true;if(record.Type==281||record.Type==253)fall=false;if(record.AiStyle==53)fall=false;if(record.AiStyle==197)fall=true;if(record.Type==9||record.Type==1037||record.Type==1049||record.Type==12||record.Type==15||record.Type==13)fall=false;if(record.AiStyle==10&&input.FallingBlockNoPlatformFall!=0)fall=false;if(record.Type==24)fall=false;if(record.AiStyle==99&&record.Ai[0]==-2f)fall=false;switch(record.Type){case 663:case 665:case 667:case 677:case 678:case 679:case 688:case 689:case 690:case 691:case 692:case 693:case 1105:fall=false;break;case 759:fall=true;break;case 1020:float angle=MathHelper.WrapAngle(record.Rotation);fall=angle>=MathHelper.PiOver2||angle< -MathHelper.PiOver2;break;}if((record.Flags1&(1u<<3))!=0)fall=(record.Flags1&(1u<<4))!=0;
		Projectile projectile=new Projectile();projectile.position=new Vector2(record.PositionX,record.PositionY);projectile.width=record.Width;projectile.height=record.Height;projectile.type=record.Type;projectile.aiStyle=record.AiStyle;projectile.ai[0]=record.Ai[0];projectile.scale=record.Scale;projectile.GetCollisionParams(out Vector2 anchor,out int width,out int height);if(input.IsPhaseblade!=0&&width==record.Width&&height==record.Height){width=10;height=10;}
		float centerX=record.PositionX+record.Width*0.5f,centerY=record.PositionY+record.Height*0.5f;return new NativeProjectileMovementSetupResult{FallThrough=B(fall),IgnoreDoors=input.ProjectileIsPet,PlateDetectionDisabled=B(input.ForcePlateDetection==0),PlateDetectionForced=B(input.ForcePlateDetection==1),ResizeAnchorX=anchor.X,ResizeAnchorY=anchor.Y,CollisionWidth=width,CollisionHeight=height,CollisionPositionX=centerX-width*anchor.X,CollisionPositionY=centerY-height*anchor.Y};
	}

	private static bool MovementSetupEqual(ref NativeProjectileMovementSetupResult a,ref NativeProjectileMovementSetupResult b){return a.FallThrough==b.FallThrough&&a.IgnoreDoors==b.IgnoreDoors&&a.PlateDetectionDisabled==b.PlateDetectionDisabled&&a.PlateDetectionForced==b.PlateDetectionForced&&FloatBits(a.ResizeAnchorX)==FloatBits(b.ResizeAnchorX)&&FloatBits(a.ResizeAnchorY)==FloatBits(b.ResizeAnchorY)&&a.CollisionWidth==b.CollisionWidth&&a.CollisionHeight==b.CollisionHeight&&FloatBits(a.CollisionPositionX)==FloatBits(b.CollisionPositionX)&&FloatBits(a.CollisionPositionY)==FloatBits(b.CollisionPositionY);}
	private static string MovementSetupText(ref NativeProjectileMovementSetupResult value){return value.FallThrough+"/"+value.IgnoreDoors+"/"+value.PlateDetectionDisabled+"/"+value.PlateDetectionForced+" anchor="+value.ResizeAnchorX.ToString("R")+","+value.ResizeAnchorY.ToString("R")+" size="+value.CollisionWidth+","+value.CollisionHeight+" pos="+value.CollisionPositionX.ToString("R")+","+value.CollisionPositionY.ToString("R");}

	/// The server oracle calls this while its restored collision arena contains one ordinary floor tile.
	internal static void MovementCoreLaboratory(long tick,int tileX,int tileY)
	{
		if(!On)return;Ensure();float x=tileX*16f,top=tileY*16f;NativeProjectileRecord record=default;record.Active=1;record.PositionX=x;record.PositionY=top-16f;record.Width=16;record.Height=16;record.VelocityY=8f;record.Flags0=1u<<15;record.Flags1=1u<<2;NativeProjectileMovementCoreInput input=MovementCoreInput(ref record);RunMovementCoreCase(tick,"ordinary",ref record,input,1);
		record.PositionY=top-32f;record.VelocityY=20f;input=MovementCoreInput(ref record);RunMovementCoreCase(tick,"segmented",ref record,input,2);
		record.PositionY=top-16f;record.VelocityY=8f;record.Wet=1;input=MovementCoreInput(ref record);input.WetVelocityY=8f;RunMovementCoreCase(tick,"wet",ref record,input,4);
		record=default;record.Active=1;record.PositionX=x;record.PositionY=top-24f;record.Width=16;record.Height=16;record.VelocityY=8f;record.Flags0=1u<<15;record.Flags1=1u<<2;RunFinalPositionCase(tick,"slope-correction",ref record,new NativeProjectileFinalPositionInput{MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,WetVelocityY=8f},1);
		record.AiStyle=4;RunFinalPositionCase(tick,"excluded",ref record,new NativeProjectileFinalPositionInput{MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,WetVelocityY=8f},2);
		CollisionEffectsLaboratory(tick,tileX,tileY);
	}

	private static NativeProjectileMovementCoreInput MovementCoreInput(ref NativeProjectileRecord record){return new NativeProjectileMovementCoreInput{Setup=new NativeProjectileMovementSetupResult{FallThrough=0,IgnoreDoors=0,ResizeAnchorX=0.5f,ResizeAnchorY=0.5f,CollisionWidth=record.Width,CollisionHeight=record.Height,CollisionPositionX=record.PositionX,CollisionPositionY=record.PositionY},MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,WetVelocityX=record.VelocityX,WetVelocityY=record.VelocityY};}

	private static void RunMovementCoreCase(long tick,string name,ref NativeProjectileRecord record,NativeProjectileMovementCoreInput input,int family)
	{
		bool up=Collision.up,down=Collision.down,stair=Collision.stair,stairFall=Collision.stairFall,sloping=Collision.sloping;try{NativeProjectileRecord expectedRecord=record;NativeProjectileMovementCoreResult expected=ExpectedMovementCore(ref expectedRecord,input);NativeProjectileRecord source=record,actualRecord;NativeProjectileMovementCoreResult actual;int status=trs_projectile_movement_core_detached(&source,&input,out actualRecord,out actual);_movementCoreCalls++;_movementCoreFamilies|=family;if(actual.Collided!=0)_movementCoreCollisions++;_movementCoreSegments+=actual.SegmentCount;if(status!=0||!RecordEqual(ref expectedRecord,ref actualRecord)||!MovementCoreEqual(ref expected,ref actual))Fail(tick,"movement core "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expectedRecord,ref actualRecord)+" actual="+MovementCoreText(ref actual)+" expected="+MovementCoreText(ref expected));}finally{Collision.up=up;Collision.down=down;Collision.stair=stair;Collision.stairFall=stairFall;Collision.sloping=sloping;}}

	private static NativeProjectileMovementCoreResult ExpectedMovementCore(ref NativeProjectileRecord record,NativeProjectileMovementCoreInput input)
	{
		NativeProjectileMovementCoreResult result=new NativeProjectileMovementCoreResult{WetVelocityX=input.WetVelocityX,WetVelocityY=input.WetVelocityY,CollisionPositionX=input.Setup.CollisionPositionX,CollisionPositionY=input.Setup.CollisionPositionY};Vector2 vector=new Vector2(result.CollisionPositionX,result.CollisionPositionY),last=new Vector2(record.VelocityX,record.VelocityY),velocity=last;int width=input.Setup.CollisionWidth,height=input.Setup.CollisionHeight;bool fall=input.Setup.FallThrough!=0,ignoreDoors=input.Setup.IgnoreDoors!=0;
		if(record.Wet!=0){Vector2 original=velocity;velocity=Collision.TileCollision(vector,velocity,width,height,fall,fall,1,ignoreDoors);float scale=record.ShimmerWet!=0?0.375f:record.HoneyWet!=0?0.25f:0.5f;Vector2 wet=velocity*scale;if(velocity.X!=original.X)wet.X=velocity.X;if(velocity.Y!=original.Y)wet.Y=velocity.Y;result.WetVelocityX=wet.X;result.WetVelocityY=wet.Y;}
		else{int step=Math.Min(width,height);if(step<3)step=3;if(step>16)step=16;float remaining=velocity.Length();if(remaining>step){result.Segmented=1;Vector2 probe=Collision.TileCollision(vector,velocity,width,height,fall,fall,1,ignoreDoors);Vector2 direction=velocity.SafeNormalize(Vector2.Zero);if(probe.Y==0f)direction.Y=0f;Vector2 sum=Vector2.Zero;while(remaining>0f&&result.SegmentCount<300){result.SegmentCount++;float amount=Math.Min(remaining,step);remaining-=amount;Vector2 value=Collision.TileCollision(vector,direction*amount,width,height,fall,fall,1,ignoreDoors,false,true);vector+=value;velocity=value;sum+=velocity;}velocity=sum;if(Math.Abs(velocity.X-last.X)<0.0001f)velocity.X=last.X;if(Math.Abs(velocity.Y-last.Y)<0.0001f)velocity.Y=last.Y;}else velocity=Collision.TileCollision(vector,velocity,width,height,fall,fall,1,ignoreDoors);}
		result.Up=B(Collision.up);result.Down=B(Collision.down);result.Stair=B(Collision.stair);result.StairFall=B(Collision.stairFall);result.Sloping=B(Collision.sloping);if(last!=velocity)result.Collided=1;record.VelocityX=velocity.X;record.VelocityY=velocity.Y;result.CollisionPositionX=vector.X;result.CollisionPositionY=vector.Y;return result;
	}

	private static bool MovementCoreEqual(ref NativeProjectileMovementCoreResult a,ref NativeProjectileMovementCoreResult b){return FloatBits(a.WetVelocityX)==FloatBits(b.WetVelocityX)&&FloatBits(a.WetVelocityY)==FloatBits(b.WetVelocityY)&&FloatBits(a.CollisionPositionX)==FloatBits(b.CollisionPositionX)&&FloatBits(a.CollisionPositionY)==FloatBits(b.CollisionPositionY)&&a.Collided==b.Collided&&a.Segmented==b.Segmented&&a.Up==b.Up&&a.Down==b.Down&&a.Stair==b.Stair&&a.StairFall==b.StairFall&&a.Sloping==b.Sloping&&a.SegmentCount==b.SegmentCount;}
	private static string MovementCoreText(ref NativeProjectileMovementCoreResult value){return "wet="+value.WetVelocityX.ToString("R")+","+value.WetVelocityY.ToString("R")+" pos="+value.CollisionPositionX.ToString("R")+","+value.CollisionPositionY.ToString("R")+" flags="+value.Collided+value.Segmented+value.Up+value.Down+value.Stair+value.StairFall+value.Sloping+" segments="+value.SegmentCount;}

	private static void RunFinalPositionCase(long tick,string name,ref NativeProjectileRecord record,NativeProjectileFinalPositionInput input,int rule)
	{
		bool up=Collision.up,down=Collision.down,stair=Collision.stair,stairFall=Collision.stairFall,sloping=Collision.sloping;try{NativeProjectileRecord expectedRecord=record;NativeProjectileFinalPositionResult expected=ExpectedFinalPosition(ref expectedRecord,input);NativeProjectileRecord source=record,actualRecord;NativeProjectileFinalPositionResult actual;int status=trs_projectile_final_position_detached(&source,&input,out actualRecord,out actual);_finalPositionCalls++;_finalPositionRules|=rule;if(actual.SlopeApplied!=0)_finalSlopeCalls++;if(status!=0||!RecordEqual(ref expectedRecord,ref actualRecord)||!FinalPositionEqual(ref expected,ref actual))Fail(tick,"final position "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expectedRecord,ref actualRecord)+" result="+FinalPositionText(ref actual)+"/"+FinalPositionText(ref expected));}finally{Collision.up=up;Collision.down=down;Collision.stair=stair;Collision.stairFall=stairFall;Collision.sloping=sloping;}
	}

	private static NativeProjectileFinalPositionResult ExpectedFinalPosition(ref NativeProjectileRecord record,NativeProjectileFinalPositionInput input)
	{
		NativeProjectileFinalPositionResult result=default;bool excluded=record.AiStyle==4||record.AiStyle==38||record.AiStyle==84||record.AiStyle==148||(record.AiStyle==7&&record.Ai[0]==2f)||((record.Type==440||record.Type==449||record.Type==606)&&record.Ai[1]==1f)||(record.AiStyle==93&&record.Ai[0]<0f)||record.Type==540||record.Type==756||record.Type==818||record.Type==856||record.Type==961||record.Type==1041||record.Type==1125||record.Type==933||record.Type==1100||input.IsGolfBall!=0;if(excluded)return result;if(record.Wet!=0){record.PositionX+=input.WetVelocityX;record.PositionY+=input.WetVelocityY;}else{record.PositionX+=record.VelocityX;record.PositionY+=record.VelocityY;}result.Moved=1;if(F(record.Flags1,2)&&F(record.Flags0,15)){bool fall=record.AiStyle==62||record.Type==317||record.Type==387||record.Type==388||record.Type==533||record.Type==759||record.Type==1098;Projectile p=new Projectile();Apply(p,ref record,ref UnsafeZeroAux);p.GetCollisionParams(out Vector2 anchor,out int width,out int height);Vector2 offset=new Vector2(record.Width,record.Height)*0.5f-new Vector2(width,height)*anchor;Vector4 slope=Collision.SlopeCollision(new Vector2(record.PositionX,record.PositionY)+offset,new Vector2(record.VelocityX,record.VelocityY),width,height,0f,fall);record.PositionX=slope.X-offset.X;record.PositionY=slope.Y-offset.Y;record.VelocityX=slope.Z;record.VelocityY=slope.W;result.SlopeApplied=1;result.Up=B(Collision.up);result.Down=B(Collision.down);result.Stair=B(Collision.stair);result.StairFall=B(Collision.stairFall);result.Sloping=B(Collision.sloping);}return result;
	}
	private static NativeProjectileAux UnsafeZeroAux;
	private static bool FinalPositionEqual(ref NativeProjectileFinalPositionResult a,ref NativeProjectileFinalPositionResult b){return a.Moved==b.Moved&&a.SlopeApplied==b.SlopeApplied&&a.Up==b.Up&&a.Down==b.Down&&a.Stair==b.Stair&&a.StairFall==b.StairFall&&a.Sloping==b.Sloping;}
	private static string FinalPositionText(ref NativeProjectileFinalPositionResult value){return value.Moved+"/"+value.SlopeApplied+"/"+value.Up+value.Down+value.Stair+value.StairFall+value.Sloping;}

	private static void CollisionEffectsLaboratory(long tick,int tileX,int tileY)
	{
		Tile tile=Main.tile[tileX,tileY];ushort savedType=tile.type;bool savedActive=tile.active();try{tile.type=484;tile.active(true);int count=Math.Max(1200,Main.tileSolid.Length);byte[] ignore=new byte[count],cracked=new byte[count],toys=new byte[count];cracked[484]=1;toys[484]=1;NativeProjectileRecord record=default;record.PositionX=tileX*16f;record.PositionY=tileY*16f-16f;record.Width=16;record.Height=16;record.VelocityY=8f;NativeProjectileCollisionEffectsInput input=new NativeProjectileCollisionEffectsInput{CollisionX=record.PositionX,CollisionY=record.PositionY,LastVelocityY=8f,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,CollisionWidth=16,CollisionHeight=16,Collided=1,BreaksFromToy=1,OwnerLocal=1,CanCut=1,Combat=1,RandomDraw3=0};RunCollisionEffectsCase(tick,"both",ref record,input,ignore,cracked,toys,2,3);input.RandomDraw3=1;RunCollisionEffectsCase(tick,"ordinary-only",ref record,input,ignore,cracked,toys,1,1);input.OwnerLocal=0;RunCollisionEffectsCase(tick,"toy-only",ref record,input,ignore,cracked,toys,0,4);}finally{tile.type=savedType;tile.active(savedActive);}
	}

	private static void RunCollisionEffectsCase(long tick,string name,ref NativeProjectileRecord record,NativeProjectileCollisionEffectsInput input,byte[] ignore,byte[] cracked,byte[] toys,int expectedCount,int rule)
	{
		fixed(byte* pIgnore=ignore,pCracked=cracked,pToys=toys){NativeProjectileRecord source=record;NativeProjectileTileCandidate* candidates=stackalloc NativeProjectileTileCandidate[8];int status=trs_projectile_collision_effects_detached(&source,&input,pIgnore,pCracked,pToys,ignore.Length,candidates,8,out int required,out NativeProjectileCollisionEffectsResult result);_collisionEffectsCalls++;_collisionEffectRules|=rule;_collisionEffectCandidates+=required;bool ordered=required==expectedCount;for(int i=0;ordered&&i<required;i++)ordered=candidates[i].X==(int)(record.PositionX/16f)&&candidates[i].Y==(int)((record.PositionY+16f)/16f)&&candidates[i].Kind==(byte)(i+1);if(status!=0||required!=expectedCount||result.CandidateCount!=expectedCount||result.KillSelf!=1||!ordered)Fail(tick,"collision effects "+name+" status="+status+" required="+required+"/"+expectedCount+" result="+result.KillSelf+"/"+result.CandidateCount);if(expectedCount>0){status=trs_projectile_collision_effects_detached(&source,&input,pIgnore,pCracked,pToys,ignore.Length,null,0,out required,out result);if(status!=1||required!=expectedCount)Fail(tick,"collision effects "+name+" capacity status="+status+" required="+required+"/"+expectedCount);}}
	}

	private static void CollisionResponseChecks(long tick)
	{
		NativeProjectileCollisionResponseInput input=new NativeProjectileCollisionResponseInput{LastVelocityX=4f,LastVelocityY=6f,MyPlayer=7,NetMode=0};
		NativeProjectileRecord record=default;record.Type=1020;RunCollisionResponseCase(tick,"type-1020",ref record,input,1);
		record=default;record.Type=532;record.Penetrate=3;RunCollisionResponseCase(tick,"type-532",ref record,input,2);
		record=default;record.Type=451;record.VelocityX=1f;record.VelocityY=2f;RunCollisionResponseCase(tick,"type-451",ref record,input,4);
		record=default;record.Type=405;record.LocalAi[0]=1f;RunCollisionResponseCase(tick,"type-405",ref record,input,8);
		record=default;record.Type=663;record.PositionX=10f;record.PositionY=20f;record.VelocityX=1f;record.VelocityY=2f;RunCollisionResponseCase(tick,"type-663",ref record,input,16);
		record=default;record.Type=999;RunCollisionResponseCase(tick,"unsupported",ref record,input,32);
		record=default;record.Type=604;RunCollisionResponseD2Case(tick,"d2-type-604",ref record,input,64);
		record=default;record.Type=379;RunCollisionResponseD2Case(tick,"d2-type-379",ref record,input,128);
		record=default;record.Type=969;RunCollisionResponseD2Case(tick,"d2-type-969",ref record,input,256);
		record=default;record.AiStyle=17;RunCollisionResponseD2Case(tick,"d2-ai-17",ref record,input,512);
		record=default;record.Type=1023;RunCollisionResponseD2Case(tick,"d2-type-1023",ref record,input,1024);
		record=default;record.Type=36;record.Penetrate=1;RunCollisionResponseD2Case(tick,"d2-type-36",ref record,input,2048);
		record=default;record.Type=155;record.Ai[1]=11f;RunCollisionResponseD2Case(tick,"d2-type-155",ref record,input,4096);
	}

	private static void CollisionResponseD3Checks(long tick)
	{
		NativeProjectileCollisionD3Input input=new NativeProjectileCollisionD3Input{LastVelocityX=4f,LastVelocityY=6f,MyPlayer=7,NetMode=0,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,ClosestPlayerX=160f,ClosestPlayerY=160f,MaxViewWidth=1920,MaxViewHeight=1080};
		NativeProjectileRecord record=default;record.Type=225;record.Ai[1]=3f;record.Damage=100;RunCollisionResponseD3Case(tick,"target-kill",ref record,input,null,0,null,0,new ushort[]{100},1);
		record=default;record.Type=727;record.Owner=7;record.Width=16;record.Height=16;record.VelocityX=4f;RunCollisionResponseD3Case(tick,"rng-spawn",ref record,input,null,0,null,0,new ushort[]{101,102,103,104,105,105,105},2);
		NativeProjectileCollisionPeer* peers=stackalloc NativeProjectileCollisionPeer[3];peers[0]=new NativeProjectileCollisionPeer{Active=1,Index=0,Owner=7,Type=928,TimeLeft=100};peers[1]=new NativeProjectileCollisionPeer{Active=1,Index=1,Owner=7,Type=928,TimeLeft=60};peers[2]=new NativeProjectileCollisionPeer{Active=1,Index=2,Owner=7,Type=928,TimeLeft=50};record=default;record.Type=928;record.WhoAmI=0;record.Owner=7;record.TimeLeft=100;RunCollisionResponseD3Case(tick,"cross-projectile",ref record,input,null,0,peers,3,new ushort[]{110},4);
		record=default;record.Type=1088;RunCollisionResponseD3Case(tick,"acorn",ref record,input,null,0,null,0,new ushort[]{109,100},8);
		record=default;record.Type=601;record.Owner=7;record.Alpha=1;record.Ai[1]=1f;record.VelocityX=1f;record.VelocityY=2f;RunCollisionResponseD3Case(tick,"portal",ref record,input,null,0,null,0,new ushort[]{102,106,100},16);
		record=default;record.AiStyle=15;record.Ai[0]=1f;record.Width=20;record.Height=20;RunCollisionResponseD3Case(tick,"flail-impact",ref record,input,null,0,null,0,new ushort[]{108,101,102},32);
		record=default;record.Type=261;record.Width=16;record.Height=16;RunCollisionResponseD3Case(tick,"earth-explosion",ref record,input,null,0,null,0,new ushort[]{101,101,101,101,101,101,101,101,101,101,102,111},64);
		record=default;record.Type=383;record.Ai[1]=10f;RunCollisionResponseD3Case(tick,"circle-impact",ref record,input,null,0,null,0,new ushort[]{101,102},128);
		record=default;record.Type=301;record.Owner=7;RunCollisionResponseD3Case(tick,"hammer-presentation",ref record,input,null,0,null,0,new ushort[]{107},256);
		record=default;record.Type=1074;input.Phaseblade=1;record.VelocityX=4f;RunCollisionResponseD3Case(tick,"phaseblade",ref record,input,null,0,null,0,new ushort[]{107},512);input.Phaseblade=0;
		float targetX=Main.spawnTileX*16f,targetY=Main.spawnTileY*16f-48f;NativeProjectileCollisionNpc* npcs=stackalloc NativeProjectileCollisionNpc[1];npcs[0]=new NativeProjectileCollisionNpc{Active=1,Chaseable=1,Index=3,PositionX=targetX+20f,PositionY=targetY,Width=20,Height=40};record=default;record.Type=225;record.Damage=100;record.PositionX=targetX;record.PositionY=targetY;record.Width=10;record.Height=10;RunCollisionResponseD3Case(tick,"target-aim",ref record,input,npcs,1,null,0,new ushort[0],1024);
		record=default;record.Type=477;record.Owner=7;record.Penetrate=3;record.Damage=100;record.PositionX=targetX;record.PositionY=targetY;record.Width=10;record.Height=10;RunCollisionResponseD3Case(tick,"retarget-rng",ref record,input,npcs,1,null,0,new ushort[]{103},2048);
		record=default;record.Type=1047;record.Owner=7;record.Width=20;record.Height=20;RunCollisionResponseD3Case(tick,"rainbow-smart",ref record,input,npcs,1,null,0,new ushort[]{101,102,107},4096);
		float gemBits=0f;*(int*)&gemBits=5;record=default;record.Type=121;record.Owner=7;record.Width=10;record.Height=10;record.Penetrate=2;record.Ai[0]=gemBits;RunCollisionResponseD3Case(tick,"gem-homing",ref record,input,npcs,1,null,0,new ushort[]{101,102},8192);
	}

	private static void RunCollisionResponseD3Case(long tick,string name,ref NativeProjectileRecord record,NativeProjectileCollisionD3Input input,NativeProjectileCollisionNpc* npcs,int npcCount,NativeProjectileCollisionPeer* peers,int peerCount,ushort[] expected,int family)
	{
		IntPtr allocation=Marshal.AllocHGlobal(sizeof(NativeProjectileCollisionD3State)*2);try{NativeProjectileCollisionD3State* state=(NativeProjectileCollisionD3State*)allocation,output=state+1;NativeProjectileAux aux=default;NativeProjectileRecord source=record;int status=trs_projectile_collision_response_d3_start(&source,&aux,&input,npcs,npcCount,peers,peerCount,state,out NativeProjectileKillCommand command);_collisionResponseD3Calls++;_collisionResponseD3Families|=family;int step=0;
		while(status==0&&command.Kind!=0&&step<64){if(step>=expected.Length||command.Kind!=expected[step]){Fail(tick,"collision response D3 "+name+" command["+step+"]="+command.Kind+" expected="+(step<expected.Length?expected[step]:0));break;}_collisionResponseD3Commands++;NativeProjectileCollisionD3HostResult host=default;if(command.Kind==103)host.IntValue=state->Record.Type==727?3:0;else if(command.Kind==104)host.FloatValue=0.25f;else if(command.Kind==109)host.BoolValue=1;status=trs_projectile_collision_response_d3_resume(state,&host,npcs,npcCount,peers,peerCount,output,out command);NativeProjectileCollisionD3State* swap=state;state=output;output=swap;step++;}
		if(status!=0||command.Kind!=0||step!=expected.Length)Fail(tick,"collision response D3 "+name+" status="+status+" steps="+step+"/"+expected.Length+" final="+command.Kind);
		if(name=="rng-spawn"&&FloatBits(state->Record.VelocityY)!=FloatBits(-6f*0.65f))Fail(tick,"collision response D3 spawn bounce="+state->Record.VelocityY.ToString("R"));
		if(name=="flail-impact"&&(state->Record.Ai[0]!=5f||state->Record.LocalNPCHitCooldown!=10))Fail(tick,"collision response D3 flail state");
		if((name=="target-aim"||name=="retarget-rng"||name=="gem-homing")&&!F(state->Record.Flags0,12))Fail(tick,"collision response D3 "+name+" did not select target");}finally{Marshal.FreeHGlobal(allocation);}
	}

	private static void RunCollisionResponseCase(long tick,string name,ref NativeProjectileRecord record,NativeProjectileCollisionResponseInput input,int family)
	{
		NativeProjectileRecord expected=record;NativeProjectileCollisionResponseResult expectedResult=ExpectedCollisionResponseD1(ref expected,input);NativeProjectileRecord source=record,actual;NativeProjectileCollisionResponseResult actualResult;int status=trs_projectile_collision_response_d1_detached(&source,&input,out actual,out actualResult);_collisionResponseCalls++;_collisionResponseFamilies|=family;_collisionResponseCommands+=actualResult.CommandCount;for(int i=0;i<actualResult.CommandCount;i++)_collisionResponseCommandKinds|=1<<actualResult.CommandKinds[i];
		if(status!=0||!RecordEqual(ref expected,ref actual)||!CollisionResponseResultEqual(ref expectedResult,ref actualResult))Fail(tick,"collision response "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" commands="+CollisionResponseText(ref actualResult)+"/"+CollisionResponseText(ref expectedResult));
	}

	private static NativeProjectileCollisionResponseResult ExpectedCollisionResponseD1(ref NativeProjectileRecord record,NativeProjectileCollisionResponseInput input)
	{
		NativeProjectileCollisionResponseResult result=default;result.Supported=1;float lastX=input.LastVelocityX,lastY=input.LastVelocityY,vx=record.VelocityX,vy=record.VelocityY;
		if(record.Type==1020){if(vx!=lastX&&Math.Abs(lastX)>1f)vx=-lastX*0.25f;if(vy!=lastY&&Math.Abs(lastY)>1f)vy=-lastY*0.25f;}
		else if(record.Type==532){bool hit=false;if(vx!=lastX){vx=lastX*-0.75f;hit=true;}if((vy!=lastY&&lastY>2f)||vy==0f){vy=lastY*-0.75f;hit=true;}if(hit){float before=(float)Math.Sqrt(lastX*lastX+lastY*lastY),after=(float)Math.Sqrt(vx*vx+vy*vy),ratio=before/after;if(ratio==0f)ratio=1f;vx/=ratio;vy/=ratio;record.Penetrate--;CollisionResponsePush(ref result,2);}}
		else if(record.Type==451){record.Ai[0]=1f;record.Ai[1]=0f;record.Flags0|=1u<<12;vx=lastX/2f;vy=lastY/2f;}
		else if(record.Type==405){record.LocalAi[0]+=1f;if(record.LocalAi[0]<2f){if(vx!=lastX)vx=-lastX;if(vy!=lastY)vy=-lastY;}else CollisionResponsePush(ref result,1);}
		else if(record.Type==663){record.PositionX+=vx;record.PositionY+=vy;vx=0f;vy=0f;}
		else result.Supported=0;
		record.VelocityX=vx;record.VelocityY=vy;return result;
	}

	private static void CollisionResponsePush(ref NativeProjectileCollisionResponseResult result,byte kind){result.CommandKinds[result.CommandCount++]=kind;}
	private static bool CollisionResponseResultEqual(ref NativeProjectileCollisionResponseResult a,ref NativeProjectileCollisionResponseResult b){if(a.Supported!=b.Supported||a.CommandCount!=b.CommandCount)return false;for(int i=0;i<a.CommandCount;i++)if(a.CommandKinds[i]!=b.CommandKinds[i])return false;return true;}
	private static string CollisionResponseText(ref NativeProjectileCollisionResponseResult value){string text=value.Supported+"[";for(int i=0;i<value.CommandCount;i++)text+=(i==0?"":",")+value.CommandKinds[i];return text+"]";}

	private static void RunCollisionResponseD2Case(long tick,string name,ref NativeProjectileRecord record,NativeProjectileCollisionResponseInput input,int family)
	{
		NativeProjectileRecord expected=record;NativeProjectileCollisionResponseResult expectedResult=ExpectedCollisionResponseD2(ref expected,input);NativeProjectileRecord source=record,actual;NativeProjectileCollisionResponseResult actualResult;int status=trs_projectile_collision_response_d2_detached(&source,&input,out actual,out actualResult);_collisionResponseCalls++;_collisionResponseFamilies|=family;_collisionResponseCommands+=actualResult.CommandCount;for(int i=0;i<actualResult.CommandCount;i++)_collisionResponseCommandKinds|=1<<actualResult.CommandKinds[i];
		if(status!=0||!RecordEqual(ref expected,ref actual)||!CollisionResponseResultEqual(ref expectedResult,ref actualResult))Fail(tick,"collision response "+name+" status="+status+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" commands="+CollisionResponseText(ref actualResult)+"/"+CollisionResponseText(ref expectedResult));
	}

	private static NativeProjectileCollisionResponseResult ExpectedCollisionResponseD2(ref NativeProjectileRecord record,NativeProjectileCollisionResponseInput input)
	{
		NativeProjectileCollisionResponseResult result=default;result.Supported=1;float lx=input.LastVelocityX,ly=input.LastVelocityY,vx=record.VelocityX,vy=record.VelocityY;bool cx=vx!=lx,cy=vy!=ly;
		if(record.Type==604){if(cx)vx=-lx;if(cy)vy=-ly;}
		else if(record.Type==379){if(cx)vx=lx*-0.6f;if(cy&&ly>2f)vy=ly*-0.6f;}
		else if(record.Type==969){if(cx&&Math.Abs(lx)>1f)vx=lx*-0.75f;if(cy&&Math.Abs(ly)>1f)vy=ly*-0.75f;}
		else if(record.AiStyle==17){if(cx)vx=lx*-0.75f;if(cy&&ly>1.5f)vy=ly*-0.7f;}
		else if(record.Type==1023){bool hit=false;if(cx){bool small=Math.Abs(vx-lx)<5f;vx=-lx;if(small)vx=vx<0f?-5f:5f;record.LocalAi[1]=1f;hit=true;}if(cy){bool small=ly>0f&&ly<5f;vy=-ly;if(small)vy=-5f;record.LocalAi[1]=1f;hit=true;}if(hit){CollisionResponsePush(ref result,2);CollisionResponsePush(ref result,3);}}
		else if(record.Type==36){if(record.Penetrate>1){CollisionResponsePush(ref result,2);CollisionResponsePush(ref result,3);record.Penetrate--;if(cx)vx=-lx;if(cy)vy=-ly;}else CollisionResponsePush(ref result,1);}
		else if(record.Type==155){if(record.Ai[1]>10f)CollisionResponsePush(ref result,4);record.Ai[1]=0f;if(cx)vx=lx*-0.6f;if(cy&&ly>2f)vy=ly*-0.6f;}
		else result.Supported=0;record.VelocityX=vx;record.VelocityY=vy;return result;
	}

	private static void SchedulerChecks(long tick)
	{
		NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.WhoAmI=4;record.Type=1088;record.Owner=7;record.PositionX=Main.spawnTileX*16f;record.PositionY=Main.spawnTileY*16f-64f;record.Width=10;record.Height=10;record.VelocityX=1f;record.TimeLeft=10;record.Penetrate=1;
		NativeProjectileSchedulerInput input=default;input.Common=new NativeProjectileUpdateCommonInput{WhoAmI=4,MyPlayer=7,MaxNpcs=Main.maxNPCs,LeftWorld=0f,RightWorld=Main.maxTilesX*16f,TopWorld=0f,BottomWorld=Main.maxTilesY*16f,WorldSurface=Main.worldSurface,OwnerValid=1,OwnerActive=1,OwnerCenterX=record.PositionX,OwnerCenterY=record.PositionY};input.Trail.Mode=-1;input.Movement=new NativeProjectileMovementCoreInput{Setup=new NativeProjectileMovementSetupResult{ResizeAnchorX=0.5f,ResizeAnchorY=0.5f,CollisionWidth=10,CollisionHeight=10,CollisionPositionX=record.PositionX,CollisionPositionY=record.PositionY},MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,WetVelocityX=1f};input.Response=new NativeProjectileCollisionResponseInput{MyPlayer=7,NetMode=Main.netMode};input.D3=new NativeProjectileCollisionD3Input{MyPlayer=7,NetMode=Main.netMode,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,MaxViewWidth=1920,MaxViewHeight=1080};input.Network=new NativeProjectileNetworkInput{MyPlayer=7,NetMode=Main.netMode};
		byte[] players=new byte[255],sections=new byte[255];NativeProjectileAux aux=default;IntPtr allocation=Marshal.AllocHGlobal(sizeof(NativeProjectileSchedulerState)*2);try{NativeProjectileSchedulerState* state=(NativeProjectileSchedulerState*)allocation,output=state+1;fixed(byte* pPlayers=players,pSections=sections){int status=trs_projectile_scheduler_start(&record,&aux,&input,null,0,null,0,pPlayers,pSections,255,state,out NativeProjectileKillCommand command);_schedulerCalls++;int steps=0;while(status==0&&command.Kind!=0&&command.Kind!=299&&steps<16){_schedulerCommands++;_schedulerCommandKinds|=command.Kind>=200&&command.Kind<=207?1<<((int)command.Kind-200):1<<8;NativeProjectileSchedulerHostResult host=default;status=trs_projectile_scheduler_resume(state,&host,null,0,null,0,pPlayers,pSections,255,output,out command);NativeProjectileSchedulerState* swap=state;state=output;output=swap;steps++;}if(status!=0||command.Kind!=0||steps!=5||state->Record.TimeLeft!=9||state->Phase!=16||state->CompletedSubsteps!=1)Fail(tick,"scheduler pump status="+status+" steps="+steps+" final="+command.Kind+" phase="+state->Phase+" substeps="+state->CompletedSubsteps+" time="+state->Record.TimeLeft);
			status=trs_projectile_scheduler_start(&record,&aux,&input,null,0,null,0,pPlayers,pSections,255,state,out command);NativeProjectileSchedulerHostResult failed=new NativeProjectileSchedulerHostResult{Status=-77};if(status==0)status=trs_projectile_scheduler_resume(state,&failed,null,0,null,0,pPlayers,pSections,255,output,out command);if(status!=0||command.Kind!=299||output->Phase!=ushort.MaxValue)Fail(tick,"scheduler fatal proof status="+status+" command="+command.Kind+" phase="+output->Phase);else _schedulerFatalProofs++;}}
		finally{Marshal.FreeHGlobal(allocation);}
		if(Environment.GetEnvironmentVariable("PROJECTILE_ABI24_EXPERIMENTAL")=="1")ExperimentalSchedulerCase(tick);
	}

	private static void ExperimentalSchedulerCase(long tick)
	{
		NativeProjectileRecord source=default;source.Present=1;source.Active=1;source.WhoAmI=4;source.Type=0;source.Owner=255;source.PositionX=Main.spawnTileX*16f;source.PositionY=Main.spawnTileY*16f-96f;source.Width=10;source.Height=10;source.TimeLeft=10;source.Penetrate=1;source.Flags0=(1u<<17)|(1u<<29);NativeProjectileAux sourceAux=default;
		Projectile native=new Projectile(),managed=new Projectile();NativeProjectileRecord left=source,right=source;NativeProjectileAux leftAux=sourceAux,rightAux=sourceAux;Apply(native,ref left,ref leftAux);Apply(managed,ref right,ref rightAux);
		RunNativeUpdate(native,4);managed.__PortDiagUpdateReference(4);Pack(native,ref left,ref leftAux);Pack(managed,ref right,ref rightAux);_schedulerAuthoritativeCalls++;
		if(!RecordEqual(ref left,ref right)||!AuxEqual(ref leftAux,ref rightAux))Fail(tick,"experimental scheduler differs recordByte="+FirstRecordDifference(ref left,ref right)+" auxByte="+FirstAuxDifference(ref leftAux,ref rightAux));
	}

	private static void NetworkChecks(long tick)
	{
		NativeProjectileAux aux=default;byte* players=stackalloc byte[255],sections=stackalloc byte[255];NativeProjectileRecord record=default;record.Active=1;record.Owner=7;record.WhoAmI=42;record.NetSpam=10;record.Flags0=(1u<<12)|(1u<<13);RunNetworkCase(tick,"owner-send",ref record,ref aux,new NativeProjectileNetworkInput{MyPlayer=7,NetMode=1,ProcessOwner=1},players,sections,1);
		record=default;record.Active=1;record.Owner=7;record.WhoAmI=43;record.NetSpam=60;record.Flags0=1u<<12;RunNetworkCase(tick,"owner-throttle",ref record,ref aux,new NativeProjectileNetworkInput{MyPlayer=7,NetMode=1,ProcessOwner=1},players,sections,2);
		record=default;record.Active=1;record.Owner=8;record.WhoAmI=44;record.NetSpam=10;record.Flags0=1u<<12;RunNetworkCase(tick,"non-owner",ref record,ref aux,new NativeProjectileNetworkInput{MyPlayer=7,NetMode=1,ProcessOwner=1},players,sections,4);
		record=default;record.Active=1;record.WhoAmI=17;record.Flags0=1u<<12;aux=default;aux.NetSyncSkipped[3]=1;aux.NetSyncSkipped[8]=1;players[3]=players[8]=1;sections[3]=sections[8]=1;RunNetworkCase(tick,"server-reconcile",ref record,ref aux,new NativeProjectileNetworkInput{MyPlayer=0,NetMode=2,FinalizeTick=1},players,sections,8);
	}

	private static void RunNetworkCase(long tick,string name,ref NativeProjectileRecord record,ref NativeProjectileAux aux,NativeProjectileNetworkInput input,byte* players,byte* sections,int rule)
	{
		NativeProjectileRecord expectedRecord=record;NativeProjectileAux expectedAux=aux;NativeProjectileNetworkCommand* expectedCommands=stackalloc NativeProjectileNetworkCommand[255];int expectedCount=ExpectedNetwork(ref expectedRecord,ref expectedAux,input,players,sections,expectedCommands);NativeProjectileNetworkCommand* actualCommands=stackalloc NativeProjectileNetworkCommand[255];NativeProjectileRecord sourceRecord=record,actualRecord;NativeProjectileAux sourceAux=aux,actualAux;int status=trs_projectile_network_detached(&sourceRecord,&sourceAux,&input,players,sections,255,out actualRecord,out actualAux,actualCommands,255,out int required);_networkCalls++;_networkRules|=rule;_networkCommands+=required;
		bool commandsEqual=required==expectedCount;for(int i=0;commandsEqual&&i<required;i++)commandsEqual=actualCommands[i].Target==expectedCommands[i].Target&&actualCommands[i].Projectile==expectedCommands[i].Projectile;
		if(status!=0||required!=expectedCount||!RecordEqual(ref expectedRecord,ref actualRecord)||!AuxEqual(ref expectedAux,ref actualAux)||!commandsEqual)Fail(tick,"network "+name+" status="+status+" required="+required+"/"+expectedCount+" recordByte="+FirstRecordDifference(ref expectedRecord,ref actualRecord)+" auxByte="+FirstAuxDifference(ref expectedAux,ref actualAux));
		if(expectedCount>0){status=trs_projectile_network_detached(&sourceRecord,&sourceAux,&input,players,sections,255,out actualRecord,out actualAux,null,0,out required);if(status!=1||required!=expectedCount)Fail(tick,"network "+name+" capacity status="+status+" required="+required+"/"+expectedCount);}
	}

	private static int ExpectedNetwork(ref NativeProjectileRecord record,ref NativeProjectileAux aux,NativeProjectileNetworkInput input,byte* players,byte* sections,NativeProjectileNetworkCommand* commands)
	{
		int count=0;if(input.ProcessOwner!=0&&record.Active!=0&&record.Owner==input.MyPlayer){if(F(record.Flags0,13))record.Flags0|=1u<<12;if(F(record.Flags0,12)){if(record.NetSpam<60){record.NetSpam+=5;commands[count++]=new NativeProjectileNetworkCommand{Target=-1,Projectile=record.WhoAmI};record.Flags0&=~(1u<<13);}else record.Flags0|=1u<<13;}if(record.NetSpam>0)record.NetSpam--;}
		if(input.FinalizeTick!=0){if(record.Active!=0&&input.NetMode==2)for(int i=0;i<255;i++)if(aux.NetSyncSkipped[i]!=0&&players[i]!=0&&sections[i]!=0)commands[count++]=new NativeProjectileNetworkCommand{Target=i,Projectile=record.WhoAmI};record.Flags0&=~(1u<<12);}return count;
	}

	private static void ExportRoundTrip(long tick,string operation)
	{
		fixed(NativeProjectileRecord* r=_roundRecords)fixed(NativeProjectileAux* a=_roundAux)fixed(int* g=_roundGenerations)fixed(int* k=_roundKeys)
			if(trs_projectile_export_all(r,a,g,k,Slots)!=0)Fail(tick,operation+" failed");
	}

	private static void RestoreNative(long tick)
	{
		fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
			if(trs_projectile_import_all(r,a,g,k,Slots)!=0)Fail(tick,"lifecycle restore failed");
	}

	private static void PackManaged()
	{
		for(int i=0;i<Slots;i++){Projectile p=i<Main.projectile.Length?Main.projectile[i]:null;Pack(p,ref _records[i],ref _aux[i]);}
		int[] generations=(int[])GenerationsField.GetValue(null);Array.Copy(generations,_generations,Math.Min(generations.Length,Slots));
		int[,] keys=(int[,])KeyMapField.GetValue(null);for(int s=0;s<KeyRows;s++)for(int i=0;i<Slots;i++)_keys[s*Slots+i]=keys[s,i];
		Buffer.BlockCopy(Projectile.perIDStaticNPCImmunity,0,_staticImmunity,0,_staticImmunity.Length*sizeof(uint));
	}

	private static void PackUpdateSnapshot()
	{
		uint flags=0;Set(ref flags,0,Main.ignoreErrors);Set(ref flags,1,Main.gamePaused);Set(ref flags,2,Main.gameMenu);Set(ref flags,3,Main.dedServ);Set(ref flags,4,Main.getGoodWorld);Set(ref flags,5,Main.remixWorld);
		_updateSnapshot=new NativeProjectileUpdateSnapshot{Version=1,NetMode=Main.netMode,MyPlayer=Main.myPlayer,ProjectileUpdateLoopIndex=Main.ProjectileUpdateLoopIndex,GameUpdateCount=Main.GameUpdateCount,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,LeftWorld=Main.leftWorld,RightWorld=Main.rightWorld,TopWorld=Main.topWorld,BottomWorld=Main.bottomWorld,WorldSurface=Main.worldSurface,WindSpeedCurrent=Main.windSpeedCurrent,WindPhysicsStrength=Main.windPhysicsStrength,Flags=flags};
		for(int i=0;i<_updatePlayers.Length;i++)
		{
			Player p=i<Main.player.Length?Main.player[i]:null;if(p==null){_updatePlayers[i]=default;continue;}
			_updatePlayers[i]=new NativeProjectileUpdatePlayer{Present=1,Active=B(p.active),Dead=B(p.dead),Ghost=B(p.ghost),Channel=B(p.channel),CreativeGodMode=B(p.creativeGodMode),PositionX=p.position.X,PositionY=p.position.Y,Width=p.width,Height=p.height,MinionDamage=p.minionDamage,NumMinions=p.numMinions,SlotsMinions=p.slotsMinions,MaxMinions=p.maxMinions,GravityDirection=p.gravDir};
		}
	}

	private static NativeProjectileUpdatePlan ExpectedUpdatePlan(int slot,ref NativeProjectileRecord record)
	{
		NativeProjectileUpdatePlan plan=new NativeProjectileUpdatePlan{Slot=slot,InitialExtraUpdates=record.ExtraUpdates,FirstNumUpdates=record.NumUpdates,FinalNumUpdates=record.NumUpdates,FinalAi1=record.Ai[1]};
		if(record.Present==0){plan.Disposition=0;return plan;}
		if(record.Active==0){plan.Disposition=1;return plan;}
		if(record.ExtraUpdates<0){plan.Disposition=2;plan.FirstNumUpdates=record.ExtraUpdates;plan.FinalNumUpdates=record.ExtraUpdates;return plan;}
		if(record.ExtraUpdates>=4096)throw new InvalidOperationException("Unsupported projectile extraUpdates="+record.ExtraUpdates+" slot="+slot);
		plan.Disposition=3;plan.StepCount=record.ExtraUpdates+1;plan.FirstNumUpdates=record.ExtraUpdates-1;plan.FinalNumUpdates=-1;
		if(record.Type==640){int remaining=plan.StepCount;while(remaining>0&&plan.FinalAi1>0f){plan.FinalAi1-=1f;plan.DelayedSteps++;remaining--;}}
		return plan;
	}

	internal static void Pack(Projectile p,ref NativeProjectileRecord r,ref NativeProjectileAux a)
	{
		r=default;a=default;if(p==null)return;
		r.Present=1;r.Active=B(p.active);r.WhoAmI=p.whoAmI;r.PositionX=p.position.X;r.PositionY=p.position.Y;r.VelocityX=p.velocity.X;r.VelocityY=p.velocity.Y;r.OldPositionX=p.oldPosition.X;r.OldPositionY=p.oldPosition.Y;r.OldVelocityX=p.oldVelocity.X;r.OldVelocityY=p.oldVelocity.Y;r.OldDirection=p.oldDirection;r.Direction=p.direction;r.Width=p.width;r.Height=p.height;r.Wet=B(p.wet);r.ShimmerWet=B(p.shimmerWet);r.HoneyWet=B(p.honeyWet);r.WetCount=p.wetCount;r.LavaWet=B(p.lavaWet);
		r.Type=p.type;r.Owner=p.owner;r.Key=(uint)p.key;r.AiStyle=p.aiStyle;r.TimeLeft=p.timeLeft;r.ExtraUpdates=p.extraUpdates;r.NumUpdates=p.numUpdates;r.Damage=p.damage;r.OriginalDamage=p.originalDamage;r.Penetrate=p.penetrate;r.MaxPenetrate=p.maxPenetrate;r.KnockBack=p.knockBack;r.Scale=p.scale;r.Rotation=p.rotation;r.GfxOffY=p.gfxOffY;r.StepSpeed=p.stepSpeed;r.Alpha=p.alpha;r.Frame=p.frame;r.FrameCounter=p.frameCounter;r.SpriteDirection=p.spriteDirection;r.SoundDelay=p.soundDelay;r.NetSpam=p.netSpam;r.ImmunityIdentity=p.immunityIdentity;r.LocalNPCHitCooldown=p.localNPCHitCooldown;r.IdStaticNPCHitCooldown=p.idStaticNPCHitCooldown;r.NumHits=p.numHits;r.MinionPos=p.minionPos;r.RestrikeDelay=p.restrikeDelay;r.DrawLayer=p.drawLayer;r.BannerId=p.bannerIdToRespondTo;r.TagEffectType=p.tagEffectType;r.BonusTagDamage=p.bonusTagDamage;r.ArmorPenetration=p.armorPenetration;r.BonusCritChance=p.bonusCritChance;r.MinionSlots=p.minionSlots;r.Light=p.light;r.GlowMask=p.glowMask;
		Set(ref r.Flags0,0,p.netImportant);Set(ref r.Flags0,1,p.arrow);Set(ref r.Flags0,2,p.bobber);Set(ref r.Flags0,3,p.noDropItem);Set(ref r.Flags0,4,p.counterweight);Set(ref r.Flags0,5,p.sentry);Set(ref r.Flags0,6,p.hostile);Set(ref r.Flags0,7,p.reflected);Set(ref r.Flags0,8,p.friendly);Set(ref r.Flags0,9,p.usesLocalNPCImmunity);Set(ref r.Flags0,10,p.usesIDStaticNPCImmunity);Set(ref r.Flags0,11,p.appliesImmunityTimeOnSingleHits);Set(ref r.Flags0,12,p.netUpdate);Set(ref r.Flags0,13,p.netUpdate2);Set(ref r.Flags0,14,p.minion);Set(ref r.Flags0,15,p.tileCollide);Set(ref r.Flags0,16,p.stopsDealingDamageAfterPenetrateHits);Set(ref r.Flags0,17,p.ignoreWater);Set(ref r.Flags0,18,p.isAPreviewDummy);Set(ref r.Flags0,19,p.isAPreviewDisplayDoll);Set(ref r.Flags0,20,p.usesOwnerLight);Set(ref r.Flags0,21,p.hide);Set(ref r.Flags0,22,p.ownerHitCheck);Set(ref r.Flags0,23,p.usesOwnerMeleeHitCD);Set(ref r.Flags0,24,p.melee);Set(ref r.Flags0,25,p.ranged);Set(ref r.Flags0,26,p.magic);Set(ref r.Flags0,27,p.coldDamage);Set(ref r.Flags0,28,p.noEnchantments);Set(ref r.Flags0,29,p.noEnchantmentVisuals);Set(ref r.Flags0,30,p.trap);Set(ref r.Flags0,31,p.npcProj);
		Set(ref r.Flags1,0,p.originatedFromActivableTile);Set(ref r.Flags1,1,p.manualDirectionChange);Set(ref r.Flags1,2,p.correctSlopeCollision);Set(ref r.Flags1,3,p.decidesManualFallThrough);Set(ref r.Flags1,4,p.shouldFallThrough);
		for(int i=0;i<3;i++){r.Ai[i]=p.ai[i];r.LocalAi[i]=p.localAI[i];}
		r.MinionSpawnInfoPresent=B(p.MinionSpawnInfo!=null);r.CustomHitboxPresent=B(p.customHitbox!=null);
		object lightning=LightningField.GetValue(p);if(lightning!=null){Microsoft.Xna.Framework.Vector2 point=(Microsoft.Xna.Framework.Vector2)lightning;r.LightningPresent=1;r.LightningX=point.X;r.LightningY=point.Y;}
		r.OwnerHitCheckDistance=p.ownerHitCheckDistance;r.MiscTextLength=p.miscText==null?-1:p.miscText.Length;r.MiscTextHash=TextHash(p.miscText);
		if(object.ReferenceEquals(p.hostileDamageScaling.keys,Terraria.DataStructures.GameDifficultyData.HostileProjectileDamageMultiplier.keys))r.DifficultyCurveKind=0;
		else if(object.ReferenceEquals(p.hostileDamageScaling.keys,Terraria.DataStructures.GameDifficultyData.LightningPlayerDamageScaling.keys))r.DifficultyCurveKind=1;
		else if(object.ReferenceEquals(p.hostileDamageScaling.keys,Terraria.DataStructures.GameDifficultyData.NoDifficultyPlayerDamageScaling.keys))r.DifficultyCurveKind=2;
		else r.DifficultyCurveKind=255;
		for(int i=0;i<200;i++)a.LocalNpcImmunity[i]=p.localNPCImmunity[i];for(int i=0;i<255;i++){a.PlayerImmune[i]=p.playerImmune[i];a.NetSyncSkipped[i]=B(p.netSyncSkippedForPlayer[i]);}
		int trailLength=p.oldPos==null?0:p.oldPos.Length;
		if(p.oldRot==null||p.oldSpriteDirection==null||p.oldRot.Length!=trailLength||p.oldSpriteDirection.Length!=trailLength||trailLength>TrailSlots)throw new InvalidOperationException("Unsupported projectile trail layout length="+trailLength);
		r.TrailLength=trailLength;
		for(int i=0;i<trailLength;i++){a.OldPosX[i]=p.oldPos[i].X;a.OldPosY[i]=p.oldPos[i].Y;a.OldRot[i]=p.oldRot[i];a.OldSpriteDirection[i]=p.oldSpriteDirection[i];}
	}

	private static void Apply(Projectile p,ref NativeProjectileRecord r,ref NativeProjectileAux a)
	{
		p.active=V(r.Active);p.whoAmI=r.WhoAmI;p.position=new Vector2(r.PositionX,r.PositionY);p.velocity=new Vector2(r.VelocityX,r.VelocityY);p.oldPosition=new Vector2(r.OldPositionX,r.OldPositionY);p.oldVelocity=new Vector2(r.OldVelocityX,r.OldVelocityY);p.oldDirection=r.OldDirection;p.direction=r.Direction;p.width=r.Width;p.height=r.Height;
		p.wet=V(r.Wet);p.shimmerWet=V(r.ShimmerWet);p.honeyWet=V(r.HoneyWet);p.wetCount=r.WetCount;p.lavaWet=V(r.LavaWet);p.type=r.Type;p.owner=r.Owner;p.key=(ProjectileKey)r.Key;p.aiStyle=r.AiStyle;p.timeLeft=r.TimeLeft;p.extraUpdates=r.ExtraUpdates;p.numUpdates=r.NumUpdates;p.damage=r.Damage;p.originalDamage=r.OriginalDamage;p.penetrate=r.Penetrate;p.maxPenetrate=r.MaxPenetrate;p.knockBack=r.KnockBack;p.scale=r.Scale;p.rotation=r.Rotation;p.gfxOffY=r.GfxOffY;p.stepSpeed=r.StepSpeed;
		p.alpha=r.Alpha;p.frame=r.Frame;p.frameCounter=r.FrameCounter;p.spriteDirection=r.SpriteDirection;p.soundDelay=r.SoundDelay;p.netSpam=r.NetSpam;p.immunityIdentity=r.ImmunityIdentity;p.localNPCHitCooldown=r.LocalNPCHitCooldown;p.idStaticNPCHitCooldown=r.IdStaticNPCHitCooldown;p.numHits=r.NumHits;p.minionPos=r.MinionPos;p.restrikeDelay=r.RestrikeDelay;p.drawLayer=r.DrawLayer;p.bannerIdToRespondTo=r.BannerId;p.tagEffectType=r.TagEffectType;p.bonusTagDamage=r.BonusTagDamage;p.armorPenetration=r.ArmorPenetration;p.bonusCritChance=r.BonusCritChance;p.minionSlots=r.MinionSlots;p.light=r.Light;p.glowMask=r.GlowMask;
		p.netImportant=F(r.Flags0,0);p.arrow=F(r.Flags0,1);p.bobber=F(r.Flags0,2);p.noDropItem=F(r.Flags0,3);p.counterweight=F(r.Flags0,4);p.sentry=F(r.Flags0,5);p.hostile=F(r.Flags0,6);p.reflected=F(r.Flags0,7);p.friendly=F(r.Flags0,8);p.usesLocalNPCImmunity=F(r.Flags0,9);p.usesIDStaticNPCImmunity=F(r.Flags0,10);p.appliesImmunityTimeOnSingleHits=F(r.Flags0,11);p.netUpdate=F(r.Flags0,12);p.netUpdate2=F(r.Flags0,13);p.minion=F(r.Flags0,14);p.tileCollide=F(r.Flags0,15);p.stopsDealingDamageAfterPenetrateHits=F(r.Flags0,16);p.ignoreWater=F(r.Flags0,17);p.isAPreviewDummy=F(r.Flags0,18);p.isAPreviewDisplayDoll=F(r.Flags0,19);p.usesOwnerLight=F(r.Flags0,20);p.hide=F(r.Flags0,21);p.ownerHitCheck=F(r.Flags0,22);p.usesOwnerMeleeHitCD=F(r.Flags0,23);p.melee=F(r.Flags0,24);p.ranged=F(r.Flags0,25);p.magic=F(r.Flags0,26);p.coldDamage=F(r.Flags0,27);p.noEnchantments=F(r.Flags0,28);p.noEnchantmentVisuals=F(r.Flags0,29);p.trap=F(r.Flags0,30);p.npcProj=F(r.Flags0,31);
		p.originatedFromActivableTile=F(r.Flags1,0);p.manualDirectionChange=F(r.Flags1,1);p.correctSlopeCollision=F(r.Flags1,2);p.decidesManualFallThrough=F(r.Flags1,3);p.shouldFallThrough=F(r.Flags1,4);
		for(int i=0;i<3;i++){p.ai[i]=r.Ai[i];p.localAI[i]=r.LocalAi[i];}
		for(int i=0;i<200;i++)p.localNPCImmunity[i]=a.LocalNpcImmunity[i];for(int i=0;i<255;i++){p.playerImmune[i]=a.PlayerImmune[i];p.netSyncSkippedForPlayer[i]=V(a.NetSyncSkipped[i]);}
		int trail=r.TrailLength;if(p.oldPos==null||p.oldPos.Length!=trail){Array.Resize(ref p.oldPos,trail);Array.Resize(ref p.oldRot,trail);Array.Resize(ref p.oldSpriteDirection,trail);}for(int i=0;i<trail;i++){p.oldPos[i]=new Vector2(a.OldPosX[i],a.OldPosY[i]);p.oldRot[i]=a.OldRot[i];p.oldSpriteDirection[i]=a.OldSpriteDirection[i];}
		p.MinionSpawnInfo=null;p.miscText="";p.hostileDamageScaling=r.DifficultyCurveKind==1?GameDifficultyData.LightningPlayerDamageScaling:r.DifficultyCurveKind==2?GameDifficultyData.NoDifficultyPlayerDamageScaling:GameDifficultyData.HostileProjectileDamageMultiplier;
		if(r.LightningPresent!=0)LightningField.SetValue(p,(Vector2?)new Vector2(r.LightningX,r.LightningY));else LightningField.SetValue(p,null);
	}

	private static unsafe string AllRecordDifferences(ref NativeProjectileRecord a,ref NativeProjectileRecord b){fixed(NativeProjectileRecord* px=&a)fixed(NativeProjectileRecord* py=&b){byte* x=(byte*)px;byte* y=(byte*)py;var sb=new System.Text.StringBuilder();int count=0;for(int i=0;i<sizeof(NativeProjectileRecord);i++)if(x[i]!=y[i]){if(count++<24)sb.Append(i+":"+x[i]+"/"+y[i]+" ");}return "diffs="+count+" "+sb;}}

	private static bool BitsEqual(float x,float y){return BitConverter.ToInt32(BitConverter.GetBytes(x),0)==BitConverter.ToInt32(BitConverter.GetBytes(y),0);}

	private static bool GoreEqual(Gore a,Gore b){return a.active==b.active&&a.type==b.type&&BitsEqual(a.position.X,b.position.X)&&BitsEqual(a.position.Y,b.position.Y)&&BitsEqual(a.velocity.X,b.velocity.X)&&BitsEqual(a.velocity.Y,b.velocity.Y)&&BitsEqual(a.scale,b.scale);}

	private static string DustText(Dust d){return "{active="+d.active+" type="+d.type+" alpha="+d.alpha+" noGravity="+d.noGravity+" position="+d.position.X+","+d.position.Y+" velocity="+d.velocity.X+","+d.velocity.Y+" scale="+d.scale+"}";}
	private static bool DustEqual(Dust a,Dust b){return a.active==b.active&&a.type==b.type&&a.alpha==b.alpha&&a.noGravity==b.noGravity&&BitsEqual(a.position.X,b.position.X)&&BitsEqual(a.position.Y,b.position.Y)&&BitsEqual(a.velocity.X,b.velocity.X)&&BitsEqual(a.velocity.Y,b.velocity.Y)&&BitsEqual(a.scale,b.scale)&&BitsEqual(a.fadeIn,b.fadeIn);}


	// First seed whose successive Next(max[k]) draws equal wanted[k]. Deterministic by construction: the search is
	// bounded and never waits for an outcome to occur in the live run.
	private static int FindSeedSequence(int[] maxes,int[] wanted){
		for(int seed=0;seed<1000000;seed++){var probe=new UnifiedRandom(seed);bool ok=true;for(int k=0;k<maxes.Length&&ok;k++)if(probe.Next(maxes[k])!=wanted[k])ok=false;if(ok)return seed;}
		throw new InvalidOperationException("No seed for the draw sequence");
	}

	private static NativeProjectileRecord Rec3(int type,float ai0,float ai1,float vx,float vy,float x,float y)
	{
		NativeProjectileRecord r=default;r.Present=1;r.Active=1;r.AiStyle=3;r.Type=type;r.Owner=0;r.PositionX=x;r.PositionY=y;r.Width=16;r.Height=16;
		r.VelocityX=vx;r.VelocityY=vy;r.Direction=1;r.SpriteDirection=1;r.Alpha=255;r.TimeLeft=600;r.Ai[0]=ai0;r.Ai[1]=ai1;return r;
	}

	// P25-AI-003 phase A laboratory cases (AI-only fixture mode). Each case runs the managed method and the native
	// continuation on identical input. RNG outcomes come from deterministic seed searches for their draw sequence.
	// The owner stands 200 px right of each case's projectile. That keeps the projectile within the 3000 px distance
	// and clear of the owner's rectangle, so the later kill branches (which are not phase A) cannot fire.
	private static void Run3(long tick,string name,ref NativeProjectileRecord r,int seed){
		Run3At(tick,name,ref r,seed,200f);
	}

	// Same as Run3, with the owner at an explicit x offset (0 puts the owner on the projectile, -600 to its left, 3100 far away).
	private static void Run3At(long tick,string name,ref NativeProjectileRecord r,int seed,float ownerOffsetX){
		Main.player[0].position=new Vector2(r.PositionX+ownerOffsetX,r.PositionY);
		RunAiContextCaseSeeded(tick,name,ref r,seed);
	}

	private static void RunAi3PhaseACases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA;_ai3PhaseA=true;
		Vector2 savedOwnerPosition=Main.player[0].position;
		int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		try
		{
			NativeProjectileRecord r;
			// sound block
			r=Rec3(19,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-sound-generic-19",ref r,24680);
			r=Rec3(301,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-sound-301-pitch",ref r,24680);
			r=Rec3(301,0f,0f,2f,-1f,300f,300f);_ai3MaskScale=false;Run3(tick,"style-3-sound-301-quiet",ref r,24680);_ai3MaskScale=true;
			r=Rec3(19,5f,0f,2f,-1f,300f,300f);r.ExtraUpdates=2;Run3(tick,"style-3-sound-extra-updates",ref r,24680);
			r=Rec3(383,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-383-silent",ref r,24680);
			// type chain: each RNG outcome is chosen by a seed search over the draws the case makes in order
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-outer-miss",ref r,FindSeedSequence(new[]{3},new[]{1}));
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-case1",ref r,FindSeedSequence(new[]{3,3},new[]{0,1}));
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-case2",ref r,FindSeedSequence(new[]{3,3},new[]{0,2}));
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-default-15",ref r,FindSeedSequence(new[]{3,3,3},new[]{0,0,0}));
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-default-57",ref r,FindSeedSequence(new[]{3,3,3},new[]{0,0,1}));
			r=Rec3(1000,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-1000-default-58",ref r,FindSeedSequence(new[]{3,3,3},new[]{0,0,2}));
			r=Rec3(867,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-867-hit",ref r,FindSeedSequence(new[]{3},new[]{0}));
			r=Rec3(867,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-867-miss",ref r,FindSeedSequence(new[]{3},new[]{1}));
			r=Rec3(33,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-33-dust",ref r,FindSeedSequence(new[]{1},new[]{0}));
			r=Rec3(320,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-320-scale",ref r,FindSeedSequence(new[]{3,2},new[]{0,0}));
			r=Rec3(320,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-320-glide",ref r,FindSeedSequence(new[]{3,2},new[]{0,1}));
			r=Rec3(6,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-6-dust15",ref r,FindSeedSequence(new[]{5,3},new[]{0,0}));
			r=Rec3(6,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-6-dust57",ref r,FindSeedSequence(new[]{5,3},new[]{0,1}));
			r=Rec3(6,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-6-dust58",ref r,FindSeedSequence(new[]{5,3},new[]{0,2}));
			r=Rec3(113,5f,0f,2f,-1f,300f,300f);Run3(tick,"style-3-113-pair",ref r,FindSeedSequence(new[]{1},new[]{0}));
			// phaseblade prelude: the phaseblade type and the held-item shoot type come from the live host tables
			int phaseblade=-1;for(int t=0;t<ProjectileID.Count;t++)if(ProjectileID.Sets.IsAPhaseblade[t]){phaseblade=t;break;}
			if(phaseblade>=0)
			{
				r=Rec3(phaseblade,0f,0f,0f,0f,5f,5f);Run3(tick,"style-3-phaseblade-outside-world",ref r,24680);
				r=Rec3(phaseblade,0f,0f,0f,0f,500f,500f);Run3(tick,"style-3-phaseblade-inside-world",ref r,24680);
				r=Rec3(phaseblade,5f,0f,0f,0f,500f,500f);r.TimeLeft=3;Run3(tick,"style-3-phaseblade-timeleft",ref r,24680);
				r=Rec3(phaseblade,5f,0f,0f,0f,500f,500f);r.Rotation=7.0f;Run3(tick,"style-3-phaseblade-rotation-high",ref r,24680);
				r=Rec3(phaseblade,5f,0f,0f,0f,500f,500f);r.Rotation=-7.0f;Run3(tick,"style-3-phaseblade-rotation-low",ref r,24680);
				// held-item case: a real item whose shoot type is a phaseblade, found through the host's item data
				Player owner=Main.player[0];int selected=owner.selectedItem;Item saved=owner.inventory[selected];bool savedControl=owner.controlUseItem;
				try
				{
					int heldItem=-1;for(int id=1;id<ItemID.Count&&heldItem<0;id++){Item probe=new Item();probe.SetDefaults(id);if(probe.shoot>0&&probe.shoot<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[probe.shoot])heldItem=id;}
					if(heldItem>=0)
					{
						Item held=new Item();held.SetDefaults(heldItem);owner.inventory[selected]=held;owner.controlUseItem=true;
						r=Rec3(phaseblade,5f,0f,0f,0f,500f,500f);Run3(tick,"style-3-phaseblade-held-control",ref r,24680);
					}
				}
				finally{owner.inventory[selected]=saved;owner.controlUseItem=savedControl;}
			}
		}
		finally{Main.myPlayer=savedMyPlayer;_ai3PhaseA=savedPhaseA;Main.player[0].position=savedOwnerPosition;}
	}


	// P25-AI-003 phase B1 cases (AI-only fixture mode). The ai[0]==0 block runs only when ai[0] is zero, so every case
	// starts there. ai[1] is compared here, because B1 is the phase that writes it.
	private static void RunAi3B1Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedMaskAi1=_ai3MaskAi1;_ai3PhaseA=true;_ai3MaskAi1=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		try
		{
			NativeProjectileRecord r;
			r=Rec3(106,0f,44f,2f,-1f,300f,300f);Run3(tick,"style-3-b1-106-reset",ref r,24680);
			r=Rec3(106,0f,10f,2f,-1f,300f,300f);Run3(tick,"style-3-b1-106-below",ref r,24680);
			// The threshold itself (45, reached through the increment) cannot be isolated in B1: from 30 upward the B4 generic
			// branch resets ai[1] first, so a boundary case needs B4. It is verified when B4 lands.
			// Type 866 (the flag-off branch) is not a B1 case: its B4 branch creates dust the reference makes and phase B1 does not. It is covered by B4.
			r=Rec3(7,0f,3f,2f,-1f,300f,300f);Run3(tick,"style-3-b1-increment",ref r,24680);
			r=Rec3(7,0f,28f,2f,-1f,300f,300f);Run3(tick,"style-3-b1-below-thirty",ref r,24680);
		}
		finally{Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;_ai3MaskAi1=savedMaskAi1;_ai3PhaseA=savedPhaseA;}
	}


	// P25-AI-003 phase B2 cases (AI-only). B2 is the phaseblade chase inside the ai[0]==0 block. The cases use ai[1] < 30,
	// the branch no later block changes for these inputs. Velocity, rotation and soundDelay are compared, because B2 writes them.
	private static void RunAi3B2Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		try
		{
			int phaseblade=-1;for(int t=0;t<ProjectileID.Count;t++)if(ProjectileID.Sets.IsAPhaseblade[t]){phaseblade=t;break;}
			if(phaseblade<0)return;
			NativeProjectileRecord r;
			r=Rec3(phaseblade,0f,5f,1.5f,-0.5f,500f,500f);r.Direction=1;Run3(tick,"style-3-b2-phaseblade-chase",ref r,24680);
			r=Rec3(phaseblade,0f,5f,1.5f,-0.5f,500f,500f);r.Direction=-1;Run3(tick,"style-3-b2-phaseblade-direction-minus",ref r,24680);
			r=Rec3(phaseblade,0f,5f,1.5f,-0.5f,500f,500f);r.SoundDelay=3;Run3(tick,"style-3-b2-phaseblade-sound-cooldown",ref r,24680);
			if(ProjectileID.Sets.IsAPhaseblade[1074])
			{
				r=Rec3(1074,0f,5f,1.5f,-0.5f,500f,500f);Run3(tick,"style-3-b2-1074-pitch",ref r,24680);
			}
			// ai[1] >= 30 (ai[1] = 34 becomes 35 in B1's flag increment). Phaseblade types never reach the later links of the
			// same if/else-if chain, so this branch is validated here, with no B4 dependency.
			r=Rec3(phaseblade,0f,34f,1.5f,-5f,500f,500f);Run3(tick,"style-3-b2-high-sound-else",ref r,24680);
			r=Rec3(phaseblade,0f,34f,1.5f,2f,500f,500f);r.Rotation=0.5f;Run3(tick,"style-3-b2-high-rotation-plus",ref r,24680);
			r=Rec3(phaseblade,0f,34f,1.5f,2f,500f,500f);r.Rotation=3.0f;Run3(tick,"style-3-b2-high-rotation-plus-large",ref r,24680);
			r=Rec3(phaseblade,0f,34f,1.5f,2f,500f,500f);r.Direction=-1;r.Rotation=0.5f;Run3(tick,"style-3-b2-high-rotation-minus",ref r,24680);
			r=Rec3(phaseblade,0f,34f,1.5f,2f,500f,500f);r.Direction=-1;r.Rotation=-4.5f;Run3(tick,"style-3-b2-high-rotation-minus-low",ref r,24680);
			r=Rec3(phaseblade,0f,34f,1.5f,20f,500f,500f);Run3(tick,"style-3-b2-high-velocity-clamp",ref r,24680);
			if(ProjectileID.Sets.IsAPhaseblade[1074])
			{
				r=Rec3(1074,0f,34f,1.5f,-5f,500f,500f);Run3(tick,"style-3-b2-high-1074-sound",ref r,24680);
			}
		}
		finally{_ai3PhaseA=savedPhaseA;_ai3MaskAi1=savedAi1;_ai3MaskMotion=savedMotion;_ai3MaskSound=savedSound;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	private static int _ai3ControlFlipNpc=-1;private static float _ai3LastManagedVelocityX,_ai3LastManagedVelocityY;

	// P25-AI-003 phase B3 cases (AI-only). B3 is the else-if chain after the phaseblade branch: 320/383 (pristine 39820),
	// then 182 (pristine 39841). The 182 target is read from the packed NPC snapshot, so these cases install NPCs in
	// the live array and restore it afterwards. Velocity and sprite direction are compared, because B3 writes them.
	// Not covered here and left to later phases (ledger): the ai[1] >= 30 reset of 182 and the 383 distance reset, which
	// set ai[0] = 1 and so enter the blocks after the ai[0] == 0 block; and line-of-sight blocked by tiles.
	private static void RunAi3B3Cases(long tick)
	{
		_expectedSetArmed=true;
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		NPC[] savedNpcs=new NPC[Main.npc.Length];Array.Copy(Main.npc,savedNpcs,savedNpcs.Length);
		try
		{
			NativeProjectileRecord r;
			r=Rec3(320,0f,10f,1f,-2f,300f,300f);Run3(tick,"style-3-b3-320-chase",ref r,24680);
			r=Rec3(320,0f,8f,1f,-2f,300f,300f);Run3(tick,"style-3-b3-320-below-threshold",ref r,24680);
			r=Rec3(320,0f,10f,1f,20f,300f,300f);Run3(tick,"style-3-b3-320-velocity-clamp",ref r,24680);
			r=Rec3(383,0f,10f,1f,-2f,300f,300f);Run3(tick,"style-3-b3-383-rise",ref r,24680);
			r=Rec3(383,0f,10f,1f,3f,300f,300f);Run3(tick,"style-3-b3-383-fall",ref r,24680);
			r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-no-target-dust",ref r,FindSeedSequence(new[]{2},new[]{0}));
			r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-no-target-no-dust",ref r,FindSeedSequence(new[]{2},new[]{1}));
			r=Rec3(182,0f,9f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-threshold-ten",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// Targets: slot 4 is nearer but not chaseable (the predicate is read from the snapshot), slot 5 is chaseable.
			InstallNpc3(savedNpcs,4,340f,300f,false);InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-chase-nearest-chaseable",ref r,FindSeedSequence(new[]{2},new[]{1}));
			r=Rec3(182,0f,30f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-chase-high-ai1",ref r,FindSeedSequence(new[]{2},new[]{1}));
			InstallNpc3(savedNpcs,5,1500f,300f,true);
			r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-out-of-range",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// L8, blocked line of sight. A solid column at tiles x 26-30 lies between the projectile and the NPC. Collision.CanHit
			// must reject the NPC, so the managed reference keeps the fallback velocity (y 0). The control clears the column,
			// and the same chase must then reacquire the NPC (y 0.25). Both assertions read the managed reference, so a constant
			// CanHit (always true) fails the blocked case, and a constant false fails the cleared case.
			const int wallX0=26,wallX1=30,wallY0=16,wallY1=22;
			Tile[,] wallOriginals=new Tile[wallX1-wallX0+1,wallY1-wallY0+1];
			for(int x=wallX0;x<=wallX1;x++)for(int y=wallY0;y<=wallY1;y++)wallOriginals[x-wallX0,y-wallY0]=Main.tile[x,y];
			try
			{
				InstallNpc3(savedNpcs,5,600f,300f,true);
				for(int x=wallX0;x<=wallX1;x++)for(int y=wallY0;y<=wallY1;y++){Tile solid=new Tile();solid.active(true);solid.type=1;TileGridBridge.Assign(Main.tile,x,y,solid);TileGridBridge.Resync(Main.tile,x,y);}
				r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-wall-blocks",ref r,FindSeedSequence(new[]{2},new[]{1}));
				if(_ai3LastManagedVelocityY!=0f)FailCase("style-3-b3-182-wall-blocks",tick,"wall did not reject the NPC: managed velocity y="+_ai3LastManagedVelocityY);else Console.Error.WriteLine("[PROJECTILE] PASS style-3-b3-182-wall-blocks L8 blocked line of sight: managed velocity y=0");
				for(int x=wallX0;x<=wallX1;x++)for(int y=wallY0;y<=wallY1;y++){TileGridBridge.Assign(Main.tile,x,y,wallOriginals[x-wallX0,y-wallY0]);TileGridBridge.Resync(Main.tile,x,y);}
				r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-wall-cleared",ref r,FindSeedSequence(new[]{2},new[]{1}));
				if(_ai3LastManagedVelocityY==0f)FailCase("style-3-b3-182-wall-cleared",tick,"cleared line of sight did not reacquire the NPC: managed velocity y=0");else Console.Error.WriteLine("[PROJECTILE] PASS style-3-b3-182-wall-cleared L8 control: managed velocity y="+_ai3LastManagedVelocityY);
			}
			finally{for(int x=wallX0;x<=wallX1;x++)for(int y=wallY0;y<=wallY1;y++){TileGridBridge.Assign(Main.tile,x,y,wallOriginals[x-wallX0,y-wallY0]);TileGridBridge.Resync(Main.tile,x,y);}}
			// Staleness control: the packed snapshot says slot 5 is not chaseable, while the managed run still sees it chaseable.
			// The case must fail; if it passes, the snapshot is not read where the native branch expects it.
			InstallNpc3(savedNpcs,5,600f,300f,true);
			_ai3ControlFlipNpc=5;
			try{r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-b3-182-stale-snapshot-control",ref r,FindSeedSequence(new[]{2},new[]{1}));}
			finally{_ai3ControlFlipNpc=-1;}
		}
		finally{Array.Copy(savedNpcs,Main.npc,savedNpcs.Length);_ai3MaskRotation=savedRotation;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;}
	}

	// Installs an active, non-friendly, non-immortal NPC at a slot. Each slot starts from a fresh NPC so no earlier state leaks in.
	private static void InstallNpc3(NPC[] saved,int slot,float x,float y,bool chaseable)
	{
		NPC npc=new NPC();npc.whoAmI=slot;npc.active=true;npc.chaseable=chaseable;npc.friendly=false;npc.immortal=false;npc.dontTakeDamage=false;npc.lifeMax=100;npc.life=100;npc.width=20;npc.height=40;npc.position=new Vector2(x,y);
		Main.npc[slot]=npc;
	}

	// True when a packed NPC snapshot no longer matches the live predicate after the managed run. The snapshot must not go stale.
	private static bool NpcSnapshotStale(Projectile projectile)
	{
		for(int i=0;i<_aiContextNpcs.Length;i++)
		{
			NPC npc=i<Main.npc.Length?Main.npc[i]:null;NativeProjectileAiNpc packed=_aiContextNpcs[i];
			if(npc==null){if(packed.Active!=0)return true;continue;}
			if(B(npc.active)!=packed.Active||B(npc.CanBeChasedBy(projectile))!=packed.Chaseable||B(npc.friendly)!=packed.Friendly||B(npc.dontTakeDamage)!=packed.DontTakeDamage)return true;
		}
		return false;
	}

	// P25-AI-003 phase C1 cases (AI-only). C1 is the else-if branch for a phaseblade with ai[0] == 2 (pristine 40055-40077):
	// velocity and rotation are set, and a sound plays once, when localAI[1] is zero. localAI is compared (C1 writes it).
	private static void RunAi3C1Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;_ai3MaskLocalAi=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		try
		{
			int phaseblade=-1;for(int t=0;t<ProjectileID.Count;t++)if(ProjectileID.Sets.IsAPhaseblade[t]){phaseblade=t;break;}
			if(phaseblade<0)return;
			NativeProjectileRecord r;
			r=Rec3(phaseblade,2f,0f,1f,-3f,500f,500f);Run3(tick,"style-3-c1-phaseblade-rise",ref r,24680);
			r=Rec3(phaseblade,2f,0f,1f,2f,500f,500f);Run3(tick,"style-3-c1-phaseblade-fall",ref r,24680);
			r=Rec3(phaseblade,2f,0f,1f,-3f,500f,500f);r.LocalAi[1]=1f;Run3(tick,"style-3-c1-phaseblade-sound-done",ref r,24680);
			if(ProjectileID.Sets.IsAPhaseblade[1074])
			{
				r=Rec3(1074,2f,0f,1f,-3f,500f,500f);Run3(tick,"style-3-c1-1074-sound",ref r,24680);
				r=Rec3(1074,2f,0f,1f,-3f,500f,500f);r.LocalAi[1]=1f;Run3(tick,"style-3-c1-1074-sound-done",ref r,24680);
			}
		}
		finally{_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 phase C2 cases (AI-only). C2 is the default else branch for ai[0] != 0 (pristine 40078-40275): the homing step
	// toward the owner, the phaseblade facing and sound, the distance kills and the owner-overlap kill. Rotation is masked for
	// non-phaseblade types only, because the unconditional tail (D) writes it; phaseblade rotation is C2's own and is compared.
	private static void RunAi3C2Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskLocalAi=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;float savedMelee=Main.player[0].meleeSpeed;
		try
		{
			NativeProjectileRecord r;
			_ai3MaskRotation=false;
			r=Rec3(1000,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-c2-1000-steer",ref r,24680);
			r=Rec3(19,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-c2-19-steer",ref r,24680);
			r=Rec3(182,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-c2-182-steer",ref r,24680);
			r=Rec3(383,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-c2-383-steer",ref r,24680);
			r=Rec3(1000,1f,0f,1f,-2f,300f,300f);Main.player[0].meleeSpeed=0.5f;Run3(tick,"style-3-c2-melee-scale",ref r,24680);Main.player[0].meleeSpeed=savedMelee;
			r=Rec3(1000,1f,0f,1f,-2f,300f,300f);Run3At(tick,"style-3-c2-owner-far-kill",ref r,24680,3100f);
			_ai3MaskRotation=false;
			int phaseblade=-1;for(int t=0;t<ProjectileID.Count;t++)if(ProjectileID.Sets.IsAPhaseblade[t]){phaseblade=t;break;}
			if(phaseblade>=0)
			{
				r=Rec3(phaseblade,1f,0f,1f,-2f,500f,500f);Run3(tick,"style-3-c2-phaseblade-owner-right",ref r,24680);
				r=Rec3(phaseblade,1f,0f,1f,-2f,800f,500f);Run3At(tick,"style-3-c2-phaseblade-owner-left",ref r,24680,-600f);
				r=Rec3(phaseblade,1f,0f,1f,-2f,500f,500f);r.LocalAi[0]=0f;Run3(tick,"style-3-c2-phaseblade-sound",ref r,24680);
				r=Rec3(phaseblade,1f,0f,1f,-2f,500f,500f);r.LocalAi[0]=1f;Run3(tick,"style-3-c2-phaseblade-sound-cooldown",ref r,24680);
				r=Rec3(phaseblade,1f,0f,1f,-2f,500f,500f);Run3At(tick,"style-3-c2-phaseblade-owner-overlap",ref r,24680,0f);
				if(ProjectileID.Sets.IsAPhaseblade[1074])
				{
					r=Rec3(1074,1f,0f,1f,-2f,500f,500f);r.LocalAi[0]=-1f;Run3(tick,"style-3-c2-1074-sound-negative",ref r,24680);
					r=Rec3(1074,1f,0f,1f,-2f,500f,500f);r.LocalAi[0]=0f;Run3(tick,"style-3-c2-1074-sound-zero",ref r,24680);
				}
			}
		}
		finally{Main.player[0].meleeSpeed=savedMelee;_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 phase D cases (AI-only). D is the unconditional tail (pristine 40276-40360). Type 866 writes rotation from the
	// velocity and creates dust 212 when Next(2) is zero. ai[0] = 1 reaches D through C2, so the 866 link of B4 is not used.
	private static void RunAi3DCases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;_ai3MaskLocalAi=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		try
		{
			NativeProjectileRecord r;
			r=Rec3(866,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-d-866-dust",ref r,FindSeedSequence(new[]{2},new[]{0}));
			r=Rec3(866,1f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-d-866-no-dust",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// D returns early at pristine 40307-40309 when ai[0] is the sentinel at entry: reachable (the B block is skipped, C2 runs, D returns).
			r=Rec3(301,-1000f,0f,1f,-2f,300f,300f);Run3(tick,"style-3-d-301-sentinel-early-return",ref r,24680);
		}
		finally{_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 B4 type 301 link and D's 301 dust (AI-only). The link writes scale (1.75) before its owner check, and D's dust
	// reads that scale on the ai[0] == 0 path, which always runs the link first in the same call. The inherited-scale case sets
	// 0.5 and must produce the same outcome, because the link overwrites it before the dust reads it.
	private static void RunAi3B4301Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi,savedScale=_ai3MaskScale;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;_ai3MaskLocalAi=false;_ai3MaskScale=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;bool savedActive=Main.player[0].active;
		try
		{
			NativeProjectileRecord r;
			r=Rec3(301,0f,35f,2f,-1f,300f,300f);r.Scale=1f;Run3(tick,"style-3-b4-301-dust",ref r,24680);
			r=Rec3(301,0f,35f,2f,-1f,300f,300f);r.Scale=0.5f;Run3(tick,"style-3-b4-301-dust-inherited-scale",ref r,24680);
			r=Rec3(301,0f,60f,2f,-1f,300f,300f);r.Scale=1f;Run3(tick,"style-3-b4-301-reset-at-sixty",ref r,24680);
			r=Rec3(301,0f,20f,2f,-1f,300f,300f);r.Scale=1f;Run3(tick,"style-3-b4-301-sound-twenty",ref r,24680);
			r=Rec3(301,0f,1f,2f,-1f,300f,300f);r.Scale=1f;Run3(tick,"style-3-b4-301-rotation-one",ref r,24680);
			Main.player[0].active=false;
			r=Rec3(301,0f,35f,2f,-1f,300f,300f);r.Scale=1f;Run3(tick,"style-3-b4-301-owner-inactive",ref r,24680);
		}
		finally{Main.player[0].active=savedActive;_ai3MaskScale=savedScale;_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 B4 type 866 link (AI-only). The target search runs while the projectile is owned by the local player and
	// damaging, at localAI[0] in [10, 360] (pristine 39937). The reset is at localAI[0] >= 30 for the local owner and 60 for a
	// remote one (pristine 39961-39969). The NPC is installed in the live array and restored afterwards.
	private static void RunAi3B4866Cases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;_ai3MaskLocalAi=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		NPC[] savedNpcs=new NPC[Main.npc.Length];Array.Copy(Main.npc,savedNpcs,savedNpcs.Length);
		try
		{
			NativeProjectileRecord r;
			InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=10f;Run3(tick,"style-3-b4-866-target-found",ref r,24680);
			InstallNpc3(savedNpcs,5,1500f,300f,true);
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=10f;Run3(tick,"style-3-b4-866-no-target",ref r,24680);
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=30f;Run3(tick,"style-3-b4-866-reset-at-thirty",ref r,24680);
			InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(866,0f,5f,1f,-2f,300f,300f);r.Damage=0;r.LocalAi[0]=0f;Run3(tick,"style-3-b4-866-not-mine",ref r,24680);
			Main.myPlayer=1;
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=59f;Run3(tick,"style-3-b4-866-remote-owner-reset",ref r,24680);
			// Sign crossing: the x velocity 15 is beyond the target x of about 12, so the step comes from the else-if branch (pristine 39989), not the increase.
			InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(866,0f,0f,15f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=10f;Run3(tick,"style-3-b4-866-overshoot-branch",ref r,24680);
		}
		finally{Array.Copy(savedNpcs,Main.npc,savedNpcs.Length);_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 generic reset and the discharge of L3, L5 and L6 (AI-only). The generic link is pristine 40048
	// (else if ai[1] >= 30: ai[0] = 1, ai[1] = 0). ai[1] is incremented by B1 first, so the input 29 is the boundary case at 30.
	private static void RunAi3GenericCases(long tick)
	{
		bool savedPhaseA=_ai3PhaseA,savedAi1=_ai3MaskAi1,savedMotion=_ai3MaskMotion,savedSound=_ai3MaskSound,savedRotation=_ai3MaskRotation,savedLocal=_ai3MaskLocalAi;
		_ai3PhaseA=true;_ai3MaskAi1=false;_ai3MaskMotion=false;_ai3MaskSound=false;_ai3MaskRotation=false;_ai3MaskLocalAi=false;
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		NPC[] savedNpcs=new NPC[Main.npc.Length];Array.Copy(Main.npc,savedNpcs,savedNpcs.Length);
		try
		{
			NativeProjectileRecord r;
			// L3: type 106 at ai[1] = 43 becomes 44, below B1's 45, so the generic reset is the one that fires.
			r=Rec3(106,0f,43f,1f,-2f,300f,300f);Run3(tick,"style-3-generic-106-l3",ref r,24680);
			// The generic boundary: 29 becomes 30 and resets; 28 becomes 29 and does not.
			r=Rec3(1000,0f,29f,1f,-2f,300f,300f);Run3(tick,"style-3-generic-1000-at-thirty",ref r,24680);
			r=Rec3(1000,0f,28f,1f,-2f,300f,300f);Run3(tick,"style-3-generic-1000-below-thirty",ref r,24680);
			// L5: a 383 whose owner is more than 800 px away resets through the 320/383 link (pristine 39834-39836).
			r=Rec3(383,0f,10f,1f,-2f,300f,300f);Run3At(tick,"style-3-l5-383-owner-far",ref r,24680,1000f);
			// L6: a 182 with no chaseable NPC at ai[1] = 30 (becomes 31) resets through the 182 link (pristine 39880-39888).
			InstallNpc3(savedNpcs,5,1500f,300f,false);
			r=Rec3(182,0f,30f,1f,-2f,300f,300f);Run3(tick,"style-3-l6-182-no-target-reset",ref r,24680);
		}
		finally{Array.Copy(savedNpcs,Main.npc,savedNpcs.Length);_ai3MaskLocalAi=savedLocal;_ai3MaskRotation=savedRotation;_ai3MaskSound=savedSound;_ai3MaskMotion=savedMotion;_ai3MaskAi1=savedAi1;_ai3PhaseA=savedPhaseA;Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// P25-AI-003 boundary fixtures for the range and threshold constants (AI-only). Each endpoint has a case just inside or just
	// outside it, so moving the endpoint changes an observed branch: a case in the middle of a range cannot see either endpoint.
	private static void RunAi3BoundaryCases(long tick)
	{
		Vector2 savedOwnerPosition=Main.player[0].position;int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
		NPC[] savedNpcs=new NPC[Main.npc.Length];Array.Copy(Main.npc,savedNpcs,savedNpcs.Length);
		try
		{
			NativeProjectileRecord r;
			// 320 threshold at its exact boundary: ai[1] 9 becomes 10, which is ai[1] >= 10 (pristine 39820-39840).
			r=Rec3(320,0f,9f,1f,-2f,300f,300f);Run3(tick,"style-3-boundary-320-threshold-exact",ref r,24680);
			// 182 search gate: ai[1] 9 becomes 10 with a chaseable NPC, so only ai[1] > 10 keeps the search out.
			InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(182,0f,9f,1f,0f,300f,300f);Run3(tick,"style-3-boundary-182-gate-low",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// 182 search gate upper end: ai[1] 358 becomes 359, inside ai[1] < 360.
			r=Rec3(182,0f,358f,1f,0f,300f,300f);Run3(tick,"style-3-boundary-182-gate-high",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// 182 range: an NPC about 802 px away (centre to centre) is outside the 800 range.
			InstallNpc3(savedNpcs,5,1100f,300f,true);
			r=Rec3(182,0f,10f,1f,0f,300f,300f);Run3(tick,"style-3-boundary-182-range-802",ref r,FindSeedSequence(new[]{2},new[]{1}));
			// 866 localAI gate upper end: localAI 360 is inside [10, 360] (pristine 39937).
			InstallNpc3(savedNpcs,5,600f,300f,true);
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=360f;Run3(tick,"style-3-boundary-866-gate-high",ref r,24680);
			// 866 localAI gate lower side: localAI 9 is outside [10, 360] with a chaseable NPC in reach.
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=9f;Run3(tick,"style-3-boundary-866-gate-low",ref r,24680);
			// 866 range: the same 802 px NPC is outside FindTargetWithLineOfSight's 800.
			InstallNpc3(savedNpcs,5,1100f,300f,true);
			r=Rec3(866,0f,0f,1f,-2f,300f,300f);r.Damage=1;r.LocalAi[0]=10f;Run3(tick,"style-3-boundary-866-range-802",ref r,24680);
		}
		finally{Array.Copy(savedNpcs,Main.npc,savedNpcs.Length);Main.myPlayer=savedMyPlayer;Main.player[0].position=savedOwnerPosition;}
	}

	// Style 5 phase A (pristine 24085-24206, blocks 1-6). Only types whose later blocks (7-12) are inert are used:
	// type 1 with ai[1] != 1. Blocks 7-8 and the 1037/1049 tail do nothing for it, and block 9 returns. Phase A's
	// type-specific branches (1049, 12, 503, 723..1133, 92, 9) are owed to the phases that carry those blocks.
	private static void RunAi5PhaseACases(long tick)
	{
		Vector2 savedPlayerVelocity=Main.player[0].velocity;
		try
		{
			Main.player[0].velocity=new Vector2(2f,-1.5f);
			NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.AiStyle=5;record.Type=1;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=100;record.SoundDelay=0;
			// Owed to phase C, not phase A: with ai[1] == 0 at entry, block 3 sets ai[1] = 1 and block 8 (ai[1] == 1 branch, light 0.9,
			// RNG, dust) then runs in the same call. Phase A cannot validate this input without phase C.
			record.Ai[1]=5f;record.LocalAi[0]=0f;RunAiContextCaseSeeded(tick,"style-5-A-else-ai1-nonzero",ref record,24680);
			record.Ai[1]=5f;record.Alpha=190;record.LocalAi[0]=1f;RunAiContextCaseSeeded(tick,"style-5-A-alpha-clamp-high",ref record,24680);
			record.Alpha=175;record.LocalAi[0]=1f;RunAiContextCaseSeeded(tick,"style-5-A-alpha-boundary-200",ref record,24680);
			record.Alpha=176;record.LocalAi[0]=1f;RunAiContextCaseSeeded(tick,"style-5-A-alpha-boundary-201",ref record,24680);
			record.Alpha=5;record.LocalAi[0]=-1f;RunAiContextCaseSeeded(tick,"style-5-A-alpha-clamp-low",ref record,24680);
			record.Alpha=25;record.LocalAi[0]=-1f;RunAiContextCaseSeeded(tick,"style-5-A-alpha-boundary-0",ref record,24680);
			record.Alpha=100;record.LocalAi[0]=0f;record.SoundDelay=3;RunAiContextCaseSeeded(tick,"style-5-A-sound-cooldown",ref record,24680);
			record.SoundDelay=0;record.Alpha=100;record.LocalAi[0]=0f;RunAiContextCaseSeeded(tick,"style-5-A-sound-zero-delay",ref record,FindSeed(40,0));
		}
		finally{Main.player[0].velocity=savedPlayerVelocity;}
	}

	// Style 5 phase B: type 503 end to end, blocks 3, 5, 6 and 7 (pristine 24098-24133 for 503, 24139-24198 for 503/9,
	// 24199-24206 and 24207-24223). ai[1] is never 1, so block 8's ai[1] == 1 branch (phase C) is inert; blocks 9-12 return
	// for 503. Center.Y is 108 (position 100, height 16), so ai[1] 50/108/500 puts it above, on and below the threshold.
	private static void RunAi5PhaseBCases(long tick)
	{
		Vector2 savedPlayerVelocity=Main.player[0].velocity;int savedNetMode=Main.netMode;
		try
		{
			Main.player[0].velocity=new Vector2(2f,-1.5f);
			NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.AiStyle=5;record.Type=503;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.SoundDelay=3;
			// Block 3: Center.Y > ai[1] sets tileCollide; equal and below leave it clear. Block 5: ai[1] <= Center.Y floors alpha at 0.
			record.Alpha=10;record.Ai[1]=50f;RunAiContextCaseSeeded(tick,"style-5-B-503-above-collide-alpha-floor-0",ref record,FindAi5Seed(record,false,false));
			record.Alpha=10;record.Ai[1]=108f;RunAiContextCaseSeeded(tick,"style-5-B-503-on-threshold-no-collide-floor-0",ref record,FindAi5Seed(record,false,false));
			// Block 5 below the threshold: floor 150. 165 - 15 lands on it, 164 - 15 is clamped up, 200 - 15 is untouched.
			record.Alpha=165;record.Ai[1]=500f;RunAiContextCaseSeeded(tick,"style-5-B-503-below-alpha-boundary-150",ref record,FindAi5Seed(record,false,false));
			record.Alpha=164;RunAiContextCaseSeeded(tick,"style-5-B-503-below-alpha-clamp-149",ref record,FindAi5Seed(record,false,false));
			record.Alpha=200;RunAiContextCaseSeeded(tick,"style-5-B-503-below-alpha-unclamped",ref record,FindAi5Seed(record,false,false));
			// Block 6 for 503 is the atan2 form; a negative-x velocity puts the angle in another quadrant, with localAI[0] still accumulating.
			record.Alpha=200;record.VelocityX=-3f;record.VelocityY=2.5f;record.Direction=-1;record.LocalAi[0]=4f;RunAiContextCaseSeeded(tick,"style-5-B-503-rotation-second-quadrant",ref record,FindAi5Seed(record,false,false));
			record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.LocalAi[0]=0f;
			// Block 7 runs as a client: at netMode 2 Dust.NewDust and Gore.NewGore return before creating anything, so only the
			// dust's two NextDouble draws would be observable. The dust after Next(16) == 0, then block 4's sound draw ahead of it.
			Main.netMode=1;
			RunAiContextCaseSeeded(tick,"style-5-B-503-client-dust",ref record,FindAi5Seed(record,true,false));
			record.SoundDelay=0;RunAiContextCaseSeeded(tick,"style-5-B-503-client-sound-then-dust",ref record,FindAi5Seed(record,true,false));record.SoundDelay=3;
			RunAiContextCaseSeeded(tick,"style-5-B-503-client-gore",ref record,FindAi5Seed(record,false,true));
			RunAiContextCaseSeeded(tick,"style-5-B-503-client-dust-and-gore",ref record,FindAi5Seed(record,true,true));
			RunAiContextCaseSeeded(tick,"style-5-B-503-client-quiet",ref record,FindAi5Seed(record,false,false));
			// Range boundaries (sound delay > 0, so Next(16) is the first draw and Next(48) the second). A first sample in
			// [1/16, 1/15) makes no dust here but would under Next(15); a second in [1/48, 1/47) no gore but would under Next(47).
			int dustEdge=FindSampleSeed(new[]{1.0/16,-1,-1},new[]{1.0/15,-1,-1});RunAiContextCaseSeeded(tick,"style-5-B-503-client-dust-range-edge",ref record,dustEdge);
			int goreEdge=FindSampleSeed(new[]{1.0/15,1.0/48},new[]{1.0,1.0/47});RunAiContextCaseSeeded(tick,"style-5-B-503-client-gore-range-edge",ref record,goreEdge);
		}
		finally{Main.netMode=savedNetMode;Main.player[0].velocity=savedPlayerVelocity;}
	}

	// The first seed whose leading samples fall in [low[k], high[k]); a negative bound leaves that sample free.
	private static int FindSampleSeed(double[] low,double[] high)
	{
		for(int seed=0;seed<5000000;seed++){var probe=new UnifiedRandom(seed);bool ok=true;for(int k=0;k<low.Length&&ok;k++){double sample=probe.NextDouble();if(low[k]>=0&&(sample<low[k]||sample>=high[k]))ok=false;}if(ok)return seed;}
		throw new InvalidOperationException("No seed for the sample ranges");
	}

	// Style 5 phase C: block 8 (pristine 24225-24321) and, under the type-level rule, every block of the types it carries:
	// 12, 955, 723-726, 1133, 9, 92, and any type with ai[1] == 1. Types 1037/1049 are phase D's. Effect cases run as a
	// client (the server creates no dust or gore); a seed is chosen by what the managed AI actually creates.
	private static void RunAi5PhaseCCases(long tick)
	{
		Vector2 savedPlayerVelocity=Main.player[0].velocity,savedPlayerPosition=Main.player[0].position;int savedNetMode=Main.netMode;bool savedDay=Main.dayTime,savedRemix=Main.remixWorld,savedTenth=Main.tenthAnniversaryWorld;
		try
		{
			Main.player[0].velocity=new Vector2(2f,-1.5f);Main.player[0].position=new Vector2(100f,60f);Main.remixWorld=false;Main.tenthAnniversaryWorld=false;Main.dayTime=false;
			NativeProjectileRecord record=default;
			// Server: block 2's kill (type 12 only, by day, damage 1000, not a remix world), block 3's else branch, block 5's else branch.
			record=Ai5Base(12);record.Damage=1000;Main.dayTime=true;RunAi5Case(tick,"12-day-damage-1000-kill",ref record,(d,g)=>true);
			record=Ai5Base(955);record.Damage=1000;RunAi5Case(tick,"955-day-damage-1000-no-kill",ref record,(d,g)=>true);
			record=Ai5Base(12);record.Damage=1000;Main.dayTime=false;RunAi5Case(tick,"12-night-no-kill",ref record,(d,g)=>true);
			record=Ai5Base(12);record.Ai[1]=0f;RunAi5Case(tick,"12-ai1-zero-open-air",ref record,(d,g)=>true);
			record=Ai5Base(12);record.Alpha=190;record.LocalAi[0]=1f;RunAi5Case(tick,"12-fade-clamp-200",ref record,(d,g)=>true);
			// Server: block 3's 9 assignment (cleared when the bottom is above ai[1]), 92's test, and the 723 family's threshold.
			record=Ai5Base(9);record.Flags0|=1u<<15;RunAi5Case(tick,"9-block3-clears-collide",ref record,(d,g)=>true);
			record=Ai5Base(9);record.Ai[1]=100f;RunAi5Case(tick,"9-block3-sets-collide",ref record,(d,g)=>true);
			record=Ai5Base(92);record.Ai[1]=50f;RunAi5Case(tick,"92-block3-collide",ref record,(d,g)=>true);
			record=Ai5Base(724);record.Ai[1]=50f;record.Alpha=110;RunAi5Case(tick,"724-block3-collide-alpha-110",ref record,(d,g)=>true);
			record=Ai5Base(725);record.Alpha=110;RunAi5Case(tick,"725-alpha-floor-100",ref record,(d,g)=>true);
			record=Ai5Base(723);record.Ai[2]=1f;RunAi5Case(tick,"723-owner-above-collides",ref record,(d,g)=>true);
			record=Ai5Base(723);record.Ai[2]=0f;RunAi5Case(tick,"723-ai2-zero",ref record,(d,g)=>true);
			Main.netMode=1;
			// Client: the block 8 branches with their effects.
			record=Ai5Base(12);RunAi5Case(tick,"12-client-gore-and-dust",ref record,(d,g)=>d==1&&g==1);
			record=Ai5Base(12);RunAi5Case(tick,"12-client-quiet",ref record,(d,g)=>d==0&&g==0);
			record=Ai5Base(955);Main.tenthAnniversaryWorld=true;RunAi5Case(tick,"955-client-tenth-gore",ref record,(d,g)=>g==1);Main.tenthAnniversaryWorld=false;
			// Off screen: no Next(6), and Dust.NewDust's own screen test makes nothing, so the draws are chosen by sample.
			record=Ai5Base(12);record.PositionX=90000f;Main.tenthAnniversaryWorld=true;RunAiContextCaseSeeded(tick,"style-5-C-12-offscreen-tenth-second-draw",ref record,FindSampleSeed(new[]{1.0/20,0.0},new[]{1.0,1.0/15}));Main.tenthAnniversaryWorld=false;
			record=Ai5Base(725);RunAi5Case(tick,"725-client-gore-and-dust",ref record,(d,g)=>d==1&&g==1);
			record=Ai5Base(726);RunAi5Case(tick,"726-client-quiet",ref record,(d,g)=>d==0&&g==0);
			record=Ai5Base(1133);RunAi5Case(tick,"1133-client-two-dusts-and-gore",ref record,(d,g)=>d==2&&g==1);
			record=Ai5Base(724);RunAi5Case(tick,"724-client-nothing",ref record,(d,g)=>d==0&&g==0);
			record=Ai5Base(723);RunAi5Case(tick,"723-client-gore-and-loop",ref record,(d,g)=>d==6&&g==1);
			record=Ai5Base(723);RunAi5Case(tick,"723-client-loop-only",ref record,(d,g)=>d==6&&g==0);
			record=Ai5Base(9);RunAi5Case(tick,"9-client-gore-and-dust",ref record,(d,g)=>d==1&&g==1);
			record=Ai5Base(9);RunAi5Case(tick,"9-client-dust-only",ref record,(d,g)=>d==1&&g==0);
			record=Ai5Base(92);RunAi5Case(tick,"92-client-gore-and-dust",ref record,(d,g)=>d==1&&g==1);
			record=Ai5Base(503);record.Ai[1]=1f;RunAi5Case(tick,"503-ai1-one-branch",ref record,(d,g)=>d>=1&&g>=1);
		}
		finally{Main.netMode=savedNetMode;Main.dayTime=savedDay;Main.remixWorld=savedRemix;Main.tenthAnniversaryWorld=savedTenth;Main.player[0].velocity=savedPlayerVelocity;Main.player[0].position=savedPlayerPosition;}
	}

	// Style 5 phase D: types 1037 and 1049 through every block they reach. Block 1's server counter (1049), block 3 (1037's
	// assignment, 1049's open-air test), block 4 skipped, block 5's 1037/1049 fade, block 6's atan2, block 8's ai[1] == 1
	// branch (which 1049 reaches once block 3 sets ai[1]), and blocks 9-12. Effects run as a client.
	// P25-AI-007 (style 7, grappling hooks). The hook sits in its own Main.projectile slot (pristine counts hooks through
	// Main.projectile[k], itself included). Owner is player 0. Compared after each side: the record, the owner's grapCount,
	// grappling[0..9] and grapple blacklist, the peer hooks (active, timeLeft), the tile window and one trailing Main.rand
	// draw (the RNG stream). Peers, player state and tiles are restored between the sides.
	private static int _ai7Cases;private static float _ai7PeerOffset=64f;private static int _ai7Immunity;private static int _ai7WindowDown=8;
	private static readonly System.Reflection.FieldInfo _ai7Blacklist=typeof(Player).GetField("_blackListedTileCoordsForGrappling",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic);
	private static string Ai7PlayerState(Player p){var set=(HashSet<Point>)_ai7Blacklist.GetValue(p);var list=new List<Point>(set);list.Sort((a,b)=>a.X!=b.X?a.X.CompareTo(b.X):a.Y.CompareTo(b.Y));string text="grap="+p.grapCount+":";for(int i=0;i<10;i++)text+=p.grappling[i]+",";text+=" black=";foreach(Point q in list)text+=q.X+"/"+q.Y+",";return text+" pos="+FloatBits(p.position.X)+","+FloatBits(p.position.Y)+" dir="+p.direction+" anim="+p.itemAnimation+" time="+p.itemTime+" rot="+FloatBits(p.itemRotation)+" summon="+p.batsOfLight+"/"+p.empressBlade+" held="+p.heldProj+" afk="+p.afkCounter+"/"+p.afkCounterForKiting+" buff383="+p.FindBuffIndex(383)+":"+(p.FindBuffIndex(383)>=0?p.buffTime[p.FindBuffIndex(383)]:0);}
	private static NativeProjectileRecord Ai7Base(int type,Vector2 center,int ai0)
	{
		Projectile p=new Projectile();p.SetDefaults(type);p.active=true;p.whoAmI=950;p.owner=0;p.Center=center;p.velocity=new Vector2(4f,-3f);p.ai[0]=ai0;p.timeLeft=3000;
		NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(p,ref record,ref aux);return record;
	}
	private static void Ai7Tile(int x,int y,ushort type,bool active,bool half=false,short frameY=0){Tile t=new Tile();if(active){t.active(true);t.type=type;t.halfBrick(half);t.frameY=frameY;}TileGridBridge.Assign(Main.tile,x,y,t);TileGridBridge.Resync(Main.tile,x,y);}
	// peers: (slot, timeLeft, ai0) hooks of the same type and owner placed in Main.projectile.
	private static void RunAi7Case(long tick,string name,NativeProjectileRecord record,int myPlayer,int seed,(int slot,int timeLeft,float ai0)[] peers,Action<Player> playerSetup,(int slot,Action<NPC> setup)[] npcFixtures=null)
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_CASE_TRACE")=="1")Console.Error.WriteLine("[PROJECTILE] case "+name);
		int x0=Math.Max(0,(int)(record.PositionX/16f)-8),x1=Math.Min(Main.maxTilesX-1,(int)(record.PositionX/16f)+8),y0=Math.Max(0,(int)(record.PositionY/16f)-8),y1=Math.Min(Main.maxTilesY-1,(int)(record.PositionY/16f)+_ai7WindowDown);
		Player owner=Main.player[0];int savedMy=Main.myPlayer,savedNet=Main.netMode,savedGrap=owner.grapCount;Vector2 savedScreen=Main.screenPosition;int[] savedGrappling=(int[])owner.grappling.Clone();var savedBlack=new HashSet<Point>((HashSet<Point>)_ai7Blacklist.GetValue(owner));Vector2 savedPos=owner.position,savedVel=owner.velocity;bool savedDead=owner.dead,savedFrozen=owner.frozen,savedChannel=owner.channel,savedActive=owner.active,savedPulley=owner.pulley,savedUse=owner.controlUseItem,savedBats=owner.batsOfLight,savedBlade=owner.empressBlade;int savedDir=owner.direction,savedAnim=owner.itemAnimation,savedTime=owner.itemTime,savedAnimMax=owner.itemAnimationMax,savedTimeMax=owner.itemTimeMax;float savedRot=owner.itemRotation;int[] savedBuffType=(int[])owner.buffType.Clone(),savedBuffTime=(int[])owner.buffTime.Clone();float savedPitch=Projectile.kiteSoundPitch;int savedHeldProj=owner.heldProj,savedAfk=owner.afkCounter,savedAfkKite=owner.afkCounterForKiting;npcFixtures=npcFixtures??new (int,Action<NPC>)[0];NPC[] savedNpcs=new NPC[npcFixtures.Length];for(int i=0;i<npcFixtures.Length;i++)savedNpcs[i]=Main.npc[npcFixtures[i].slot];
		int[] slots=new int[peers.Length+1];for(int i=0;i<peers.Length;i++)slots[i]=peers[i].slot;slots[peers.Length]=record.WhoAmI;Projectile[] savedSlots=new Projectile[slots.Length];for(int i=0;i<slots.Length;i++)savedSlots[i]=Main.projectile[slots[i]];
		Tile[,] before=Ai6Snapshot(x0,y0,x1,y1);Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;var savedChum=new Dictionary<Point,int>(Ai163ChumPending());UnifiedRandom savedRand=Main.rand;bool untracked=false;
		string managedThrew=null;string[] state=new string[2];NativeProjectileRecord expected=default,actual=default;NativeProjectileAux expectedAux7=default,actualAux7=default;int status=-99;NativeProjectileKillCommand command=default;int[] draw=new int[2];Tile[][,] tiles=new Tile[2][,];
		try
		{
			for(int side=0;side<2;side++)
			{
				Main.myPlayer=myPlayer;Main.netMode=_ai7NetMode;Main.screenPosition=new Vector2(record.PositionX-Main.screenWidth/2f,record.PositionY-Main.screenHeight/2f);owner.grapCount=0;for(int i=0;i<owner.grappling.Length;i++)owner.grappling[i]=-1;((HashSet<Point>)_ai7Blacklist.GetValue(owner)).Clear();owner.dead=false;owner.frozen=false;owner.position=savedPos;owner.velocity=savedVel;owner.channel=savedChannel;owner.active=savedActive;owner.direction=savedDir;owner.itemAnimation=savedAnim;owner.itemTime=savedTime;owner.itemAnimationMax=savedAnimMax;owner.itemTimeMax=savedTimeMax;owner.itemRotation=savedRot;Array.Copy(savedBuffType,owner.buffType,savedBuffType.Length);Array.Copy(savedBuffTime,owner.buffTime,savedBuffTime.Length);owner.heldProj=savedHeldProj;owner.afkCounter=savedAfk;owner.afkCounterForKiting=savedAfkKite;Projectile.kiteSoundPitch=savedPitch;owner.pulley=savedPulley;owner.controlUseItem=savedUse;owner.batsOfLight=savedBats;owner.empressBlade=savedBlade;playerSetup(owner);
				foreach(var fixture in npcFixtures){NPC n=new NPC();n.whoAmI=fixture.slot;fixture.setup(n);Main.npc[fixture.slot]=n;}
				Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();Ai163ChumPending().Clear();Ai6Restore(before,x0,y0);
				foreach(var peer in peers){Projectile h=new Projectile();h.SetDefaults(record.Type);h.active=true;h.whoAmI=peer.slot;h.owner=0;h.timeLeft=peer.timeLeft;h.ai[0]=peer.ai0;h.position=new Vector2(record.PositionX+_ai7PeerOffset,record.PositionY);Main.projectile[peer.slot]=h;}
				Projectile self=new Projectile();NativeProjectileRecord input=record;NativeProjectileAux aux=default;Apply(self,ref input,ref aux);if(_ai7Immunity!=0)self.localNPCImmunity[150]=_ai7Immunity;Main.projectile[record.WhoAmI]=self;
				UnifiedRandom random=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(random);untracked=true;Main.rand=random;
				if(side==0)
				{
					// Pristine can throw on fixtures production never builds; the case then expects the native side to fail too.
					_aiKillPreRecords.Clear();_aiKillPreAux.Clear();try{self.__PortDiagAI();}catch(Exception e){managedThrew=e.GetType().Name;Console.Error.WriteLine("[PROJECTILE] case "+name+" managed threw "+e.GetType().Name+": "+e.Message+" at "+(e.StackTrace??"").Split('\n')[0].Trim());}Pack(self,ref expected,ref expectedAux7);
				}
				else
				{
					PackAiContext(self);NativeProjectileRecord source=default;NativeProjectileAux sourceAux=default;Pack(self,ref source,ref sourceAux);int frames=Main.projFrames[source.Type];NativeProjectileAiContextInput ci=BuildContextAiInput(frames);
					fixed(NativeProjectileAiPlayer* players=_aiContextPlayers)fixed(NativeProjectileAiNpc* npcs=_aiContextNpcs)fixed(NativeProjectileAiContextPeer* pp=_aiContextPeers)
					{
						status=trs_projectile_ai_context_start(&source,&sourceAux,&ci,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,pp,_aiContextPeers.Length,out NativeProjectileAiContextState st,out command);int steps=0;
						while(status==0&&command.Kind!=0&&steps++<256)
						{
							NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=st.Record;NativeProjectileAux stagedAux=st.Aux;Apply(self,ref staged,ref stagedAux);
							if(ExecuteStyle7Command(self,ref command,ref result)){}
							else if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);
							else if(command.Kind==2){self.Kill();Pack(self,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;}
							else if(command.Kind==17)Main.projectile[command.Ints[0]].Kill();
							else if(command.Kind==12)Main.player[command.Ints[0]].AddBuff(command.Ints[1],command.Ints[2]);
							else throw new InvalidOperationException("unexpected style 7 command "+command.Kind);
							status=trs_projectile_ai_context_resume(&st,&result,players,_aiContextPlayers.Length,npcs,_aiContextNpcs.Length,pp,_aiContextPeers.Length,out NativeProjectileAiContextState next,out command);st=next;
						}
						actual=st.Record;actualAux7=st.Aux;
					}
				}
				draw[side]=Main.rand.Next(1000000);UnifiedRandomBridge.EndUntracked();untracked=false;
				string peerState="";foreach(var peer in peers)peerState+=Main.projectile[peer.slot].active+"/"+Main.projectile[peer.slot].timeLeft+",";
				state[side]=Ai7PlayerState(owner)+" peers="+peerState+" pitch="+FloatBits(Projectile.kiteSoundPitch)+" dust="+Ai6Dust()+" gore="+Ai163Gore()+" chum="+Ai163Chum();tiles[side]=Ai6Snapshot(x0,y0,x1,y1);
			}
		}
		finally
		{
			if(untracked)UnifiedRandomBridge.EndUntracked();Main.rand=savedRand;Main.myPlayer=savedMy;Main.netMode=savedNet;Main.screenPosition=savedScreen;Main.dust=savedDust;Main.gore=savedGore;{var chum=Ai163ChumPending();chum.Clear();foreach(var kv in savedChum)chum[kv.Key]=kv.Value;}Ai6Restore(before,x0,y0);
			owner.grapCount=savedGrap;Array.Copy(savedGrappling,owner.grappling,savedGrappling.Length);var black=(HashSet<Point>)_ai7Blacklist.GetValue(owner);black.Clear();foreach(Point q in savedBlack)black.Add(q);owner.position=savedPos;owner.velocity=savedVel;owner.dead=savedDead;owner.frozen=savedFrozen;owner.channel=savedChannel;owner.active=savedActive;owner.direction=savedDir;owner.itemAnimation=savedAnim;owner.itemTime=savedTime;owner.itemAnimationMax=savedAnimMax;owner.itemTimeMax=savedTimeMax;owner.itemRotation=savedRot;Array.Copy(savedBuffType,owner.buffType,savedBuffType.Length);Array.Copy(savedBuffTime,owner.buffTime,savedBuffTime.Length);owner.heldProj=savedHeldProj;owner.afkCounter=savedAfk;owner.afkCounterForKiting=savedAfkKite;Projectile.kiteSoundPitch=savedPitch;owner.pulley=savedPulley;owner.controlUseItem=savedUse;owner.batsOfLight=savedBats;owner.empressBlade=savedBlade;for(int i=0;i<npcFixtures.Length;i++)Main.npc[npcFixtures[i].slot]=savedNpcs[i];
			for(int i=0;i<slots.Length;i++)Main.projectile[slots[i]]=savedSlots[i];
		}
		_ai7Cases++;if(managedThrew!=null){if(status==0)FailCase(name,tick,"AI style 7 "+name+" pristine threw "+managedThrew+" but the native side returned status 0");return;}string tileDiff=tiles[0]==null||tiles[1]==null?"missing":Ai6TileDifference(tiles[0],tiles[1],x0,y0);
		if(status!=0||command.Kind!=0||!RecordEqual(ref expected,ref actual)||!AuxEqual(ref expectedAux7,ref actualAux7)||state[0]!=state[1]||draw[0]!=draw[1]||tileDiff!=null)
			FailCase(name,tick,"AI style 7 "+name+" status="+status+" command="+command.Kind+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" expectedPosition="+expected.PositionX+","+expected.PositionY+" actualPosition="+actual.PositionX+","+actual.PositionY+" ai0="+expected.Ai[0]+"/"+actual.Ai[0]+" active="+expected.Active+"/"+actual.Active+" auxByte="+FirstAuxDifference(ref actualAux7,ref expectedAux7)+" state="+(state[0]==state[1]?"same":state[0]+" | "+state[1])+" draw="+draw[0]+"/"+draw[1]+" tiles="+(tileDiff??"same"));
	}

	// P25-AI-039 (style 39, type 190, the Piranha Gun's piranha), on the style 7 runner: the owner's direction, item
	// animation/time and item rotation are compared with the record, peers, tiles and the RNG stream; NPC fixtures sit in
	// their own Main.npc slots.
	// P25-AI-160 (style 160, kites), on the style 7 runner. Kite types and the items that shoot them are found at runtime.
	// The world globals the kite reads (wind, cloud alpha, global time) are set per case and restored.
	// P25-AI-156 (style 156: Bat of Light 755, Terraprisma 946), on the style 7 runner (record, aux, owner state, peers,
	// NPC fixtures, tiles, the RNG stream).
	// P25-AI-035 (style 35, rope coils), on the style 7 runner: the tile window is compared after each side, so every rope
	// placed and every tile cut must match. Coil types are found at runtime.
	// P25-AI-079 (style 79, the Martian Saucer deathray 447), on the style 7 runner, with the saucer (392) and its core (395)
	// in NPC slots 150 and 151 and the ground placed under them.
	private static int _ai7NetMode=2;
	private static void RunAi79Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+60);int count=_ai7Cases;
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);
		Action<NPC> saucer(int core,int target,bool alive=true){return n=>{n.SetDefaults(392);n.active=alive;n.Center=c;n.velocity=new Vector2(2.5f,0f);n.ai[0]=core;n.target=target;};}
		Action<NPC> core(float ai0,float ai3,int target){return n=>{n.SetDefaults(395);n.active=true;n.Center=c+new Vector2(0f,-30f);n.velocity=new Vector2(-1.5f,0f);n.ai[0]=ai0;n.ai[3]=ai3;n.target=target;};}
		Action<Player> feet(float below,bool dead=false){return p=>{p.Center=c+new Vector2(40f,below);p.dead=dead;};}
		NativeProjectileRecord Ray(float ai0){NativeProjectileRecord r=Ai7Base(447,c,0);r.Ai[0]=ai0;r.FrameCounter=4;r.Frame=3;return r;}
		void Ground(int row,ushort type=1){for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+60;y++)Ai7Tile(x,y,0,false);if(row>=0)for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy+row,type,true);}
		int savedWindow=_ai7WindowDown;_ai7WindowDown=40;
		try
		{
			var fleet=new[]{(150,saucer(151,1)),(151,core(2f,70f,0))};
			Ground(20);RunAi7Case(tick,"style79-ai0-zero-kills",Ray(0f),0,24680,none,feet(200f));
			Ground(20);RunAi7Case(tick,"style79-via-saucer",Ray(151f),0,24680,none,feet(200f),fleet);
			Ground(20);RunAi7Case(tick,"style79-via-saucer-target-dead",Ray(151f),0,24680,none,feet(200f,true),fleet);
			Ground(20);RunAi7Case(tick,"style79-core-firing",Ray(152f),0,24680,none,feet(200f),fleet);
			Ground(20);RunAi7Case(tick,"style79-core-not-firing",Ray(152f),0,24680,none,feet(200f),new[]{(150,saucer(151,0)),(151,core(2f,10f,0))});
			foreach(float state in new[]{1f,-1f,-2f}){Ground(20);RunAi7Case(tick,"style79-core-state-"+state,Ray(151f),0,24680,none,feet(200f),new[]{(150,saucer(151,0)),(151,core(state,70f,0))});}
			Ground(20);RunAi7Case(tick,"style79-saucer-core-missing",Ray(151f),0,24680,none,feet(200f),new[]{(150,saucer(160,0)),(151,core(2f,70f,0))});
			Ground(20);RunAi7Case(tick,"style79-saucer-inactive",Ray(151f),0,24680,none,feet(200f),new[]{(150,saucer(151,0,false)),(151,core(2f,70f,0))});
			// NPC 160 untouched: its target is NPC.target's default, -1, and pristine throws on Main.player[-1]; native must fail.
			Ground(20);RunAi7Case(tick,"style79-saucer-core-default-target-throws",Ray(200f),0,24680,none,feet(200f),new[]{(199,saucer(160,0)),(151,core(2f,70f,0))});
			// Slot 199 skips the saucer/core chain (n < maxNPCs - 1): its core in state 1 would otherwise kill the beam.
			Ground(20);RunAi7Case(tick,"style79-slot-199",Ray(200f),0,24680,none,feet(200f),new[]{(199,saucer(160,0)),(160,core(1f,70f,0))});
			// No ground for 150 rows: clear the beam's column below the cleared area too (saved and restored here).
			{Ground(-1);Tile[,] column=Ai6Snapshot(gx,gy,gx,gy+170);try{for(int y=gy;y<=gy+170;y++)Ai7Tile(gx,y,0,false);int w=_ai7WindowDown;_ai7WindowDown=175;try{RunAi7Case(tick,"style79-no-ground",Ray(151f),0,24680,none,feet(200f),fleet);}finally{_ai7WindowDown=w;}}finally{Ai6Restore(column,gx,gy);}}
			Ground(3);RunAi7Case(tick,"style79-ground-above-feet",Ray(151f),0,24680,none,feet(400f),fleet);
			Ground(3);RunAi7Case(tick,"style79-start-row-solid",Ray(151f),0,24680,none,feet(-200f),fleet);
			// Ground between the beam's top and the target's feet: only rows at or below the feet count (and only when the
			// target is alive and is the core's target, which the saucer redirects to).
			Ground(10);RunAi7Case(tick,"style79-ground-between-top-and-feet",Ray(151f),0,24680,none,feet(480f),fleet);
			Ground(10);RunAi7Case(tick,"style79-ground-between-target-dead",Ray(151f),0,24680,none,feet(480f,true),fleet);
			Ground(12,19);RunAi7Case(tick,"style79-platform-ignored",Ray(151f),0,24680,none,feet(100f),fleet);
			foreach(int row in new[]{8,9,10,11}){Ground(row);RunAi7Case(tick,"style79-end-trim-"+row,Ray(151f),0,24680,none,feet(40f),fleet);}
			_ai7NetMode=1;try{foreach(int want in new[]{0,2}){Ground(20);RunAi7Case(tick,"style79-client-dust-roll-"+want,Ray(151f),0,FindSeed(5,want),none,feet(200f),fleet);}}finally{_ai7NetMode=2;}
		}
		finally{_ai7WindowDown=savedWindow;Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 79 cases="+(_ai7Cases-count));
	}

	// P25-AI-163 (style 163, Chum 820), on the style 7 runner, which also compares the gores (with slot 600, where a server's
	// NewGore lands) and the chum helper's pending locations. Water is liquid in empty tiles; `wet` is set on the record.
	private static void RunAi163Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);int count=_ai7Cases;
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);Action<Player> away=p=>{p.Center=c+new Vector2(-300f,0f);};
		NativeProjectileRecord Chum(Vector2 velocity,bool wet,int frameCounter=5,float ai0=0f,int timeLeft=3000,int direction=1,float dy=0f){NativeProjectileRecord r=Ai7Base(820,c+new Vector2(0f,dy),0);r.VelocityX=velocity.X;r.VelocityY=velocity.Y;r.Wet=(byte)(wet?1:0);r.FrameCounter=frameCounter;r.Frame=2;r.Ai[0]=ai0;r.TimeLeft=timeLeft;r.Direction=direction;r.Scale=1f;return r;}
		void Pool(int fromRow,byte amount,int toRow=8){for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);if(fromRow>toRow)return;for(int x=gx-6;x<=gx+6;x++)for(int y=gy+fromRow;y<=gy+toRow;y++){Tile t=new Tile();t.liquid=amount;TileGridBridge.Assign(Main.tile,x,y,t);TileGridBridge.Resync(Main.tile,x,y);}}
		int Seq(params int[] pairs){int[] m=new int[pairs.Length/2],w=new int[pairs.Length/2];for(int i=0;i<m.Length;i++){m[i]=pairs[2*i];w[i]=pairs[2*i+1];}return FindSeedSequence(m,w);}
		try
		{
			// Dry: drag, gravity, its cap, the ground drag at velocity.Y == 0, the first-frame roll and the trail roll.
			Pool(99,0);RunAi7Case(tick,"style163-dry-falls",Chum(new Vector2(4f,-3f),false),0,24680,none,away);
			Pool(99,0);RunAi7Case(tick,"style163-dry-ground-drag",Chum(new Vector2(4f,0f),false),0,24680,none,away);
			Pool(99,0);RunAi7Case(tick,"style163-dry-fall-cap",Chum(new Vector2(1f,15.7f),false),0,24680,none,away);
			Pool(99,0);RunAi7Case(tick,"style163-dry-fall-below-cap",Chum(new Vector2(1f,15.5f),false),0,24680,none,away);
			foreach(int frame in new[]{0,3}){Pool(99,0);RunAi7Case(tick,"style163-dry-first-frame-"+frame,Chum(new Vector2(4f,-3f),false,0),0,Seq(4,frame,5,1),none,away);}
			foreach(int net in new[]{2,1}){_ai7NetMode=net;try{
				Pool(99,0);RunAi7Case(tick,"style163-dry-trail-gore-net"+net,Chum(new Vector2(4f,-3f),false),0,FindSeed(5,0),none,away);
				Pool(99,0);RunAi7Case(tick,"style163-dry-trail-gore-upward-net"+net,Chum(new Vector2(4f,-8f),false),0,FindSeed(5,0),none,away);
				Pool(99,0);RunAi7Case(tick,"style163-dry-no-trail-roll-net"+net,Chum(new Vector2(4f,-3f),false),0,FindSeed(5,1),none,away);
				// Nearly still and dry: no trail gore even when the roll hits.
				Pool(99,0);RunAi7Case(tick,"style163-dry-still-no-gore-net"+net,Chum(new Vector2(0.2f,0f),false),0,FindSeed(5,0),none,away);
				Pool(99,0);RunAi7Case(tick,"style163-dry-just-moving-net"+net,Chum(new Vector2(0.84f,-0.3f),false),0,FindSeed(5,0),none,away);
				// Wet: the splash (frameCounter < 10), its absence at 10, the first-frame roll before it, the 90 trail roll.
				Pool(-1,255);RunAi7Case(tick,"style163-wet-splash-net"+net,Chum(new Vector2(1f,0f),true,3),0,24680,none,away);
				Pool(-1,255);RunAi7Case(tick,"style163-wet-splash-last-net"+net,Chum(new Vector2(1f,0f),true,9),0,24680,none,away);
				Pool(-1,255);RunAi7Case(tick,"style163-wet-no-splash-net"+net,Chum(new Vector2(1f,0f),true,10),0,FindSeed(90,0),none,away);
				Pool(-1,255);RunAi7Case(tick,"style163-wet-no-splash-miss-net"+net,Chum(new Vector2(1f,0f),true,10),0,FindSeed(90,7),none,away);
				Pool(-1,255);RunAi7Case(tick,"style163-wet-first-frame-net"+net,Chum(new Vector2(1f,0f),true,0),0,24680,none,away);
				foreach(int s in new[]{1,2,3,4,5,6,7,8})RunAi7Case(tick,"style163-wet-splash-seed"+s+"-net"+net,Chum(new Vector2(1f,0f),true,4),0,s*7919,none,away);
			}finally{_ai7NetMode=2;}}
			// Wet, the water line: liquid above, at and below the centre's row, none, partial amounts, rising, the -8 cap and the
			// clamp onto the line, the downward halving, and the look-ahead column on either side.
			foreach(int row in new[]{-1,0,1,2})foreach(byte amount in new byte[]{255,100,15,16})
			{Pool(row,amount);RunAi7Case(tick,"style163-water-row"+row+"-liquid"+amount,Chum(new Vector2(1f,0.5f),true,10),0,FindSeed(90,3),none,away);}
			Pool(-1,255);RunAi7Case(tick,"style163-water-rise-cap",Chum(new Vector2(1f,-7.95f),true,10),0,FindSeed(90,3),none,away);
			Pool(0,255);RunAi7Case(tick,"style163-water-rise-clamped",Chum(new Vector2(1f,-7f),true,10),0,FindSeed(90,3),none,away);
			Pool(0,255);RunAi7Case(tick,"style163-water-rise-not-clamped",Chum(new Vector2(1f,-6.8f),true,10),0,FindSeed(90,3),none,away);
			Pool(-1,255);RunAi7Case(tick,"style163-water-down-halved",Chum(new Vector2(1f,3f),true,10),0,FindSeed(90,3),none,away);
			// The line itself shows only through the clamp: a centre just below the row top under shallow liquid above (30 / 16),
			// liquid of exactly 1 in the centre's row, and a wet trail roll where Next(90) is 1 but Next(80) would be 0.
			Pool(-1,30);RunAi7Case(tick,"style163-water-above-shallow-clamped",Chum(new Vector2(1f,-7.9f),true,10,0f,3000,1,-7.5f),0,FindSeed(90,3),none,away);
			Pool(0,1);RunAi7Case(tick,"style163-water-at-liquid-1",Chum(new Vector2(1f,0.5f),true,10),0,FindSeed(90,3),none,away);
			{int seed=0;while(!(new UnifiedRandom(seed).Next(90)==1&&new UnifiedRandom(seed).Next(80)==0))seed++;
			_ai7NetMode=1;try{Pool(-1,255);RunAi7Case(tick,"style163-wet-trail-roll-90-not-80",Chum(new Vector2(1f,0f),true,10),0,seed,none,away);}finally{_ai7NetMode=2;}}
			Pool(-1,255);RunAi7Case(tick,"style163-water-facing-left",Chum(new Vector2(-1f,0f),true,10,0f,3000,-1),0,FindSeed(90,3),none,away);
			// Timer: ai[0] >= 10 cuts timeLeft to 60 and sets netUpdate; below 10 adds the chum location while timeLeft > 60.
			Pool(99,0);RunAi7Case(tick,"style163-timer-cut",Chum(new Vector2(1f,0f),false,5,10f),0,FindSeed(5,2),none,away);
			Pool(99,0);RunAi7Case(tick,"style163-timer-at-60",Chum(new Vector2(1f,0f),false,5,10f,60),0,FindSeed(5,2),none,away);
			Pool(99,0);RunAi7Case(tick,"style163-chum-at-61",Chum(new Vector2(1f,0f),false,5,9.9f,61),0,FindSeed(5,2),none,away);
			Pool(99,0);RunAi7Case(tick,"style163-chum-not-at-60",Chum(new Vector2(1f,0f),false,5,0f,60),0,FindSeed(5,2),none,away);
			foreach(int left in new[]{30,0,-5,59,61}){Pool(99,0);RunAi7Case(tick,"style163-scale-timeleft-"+left,Chum(new Vector2(1f,0f),false,5,0f,left),0,FindSeed(5,2),none,away);}
			// Peers of the same type closer than width / 2 (Manhattan) push apart; 6 pixels is not closer.
			float savedOffset=_ai7PeerOffset;
			try{foreach(float offset in new[]{3f,-3f,5.9f,6f,0f}){_ai7PeerOffset=offset;Pool(99,0);RunAi7Case(tick,"style163-peer-offset-"+offset,Chum(new Vector2(1f,0f),false),0,FindSeed(5,2),new[]{(951,3000,0f),(960,3000,0f)},away);}}
			finally{_ai7PeerOffset=savedOffset;}
		}
		finally{Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 163 cases="+(_ai7Cases-count));
	}

	private static void RunAi35Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);int count=_ai7Cases;_ai7WindowDown=24;
		var coils=new List<int>();for(int t=1;t<ProjectileID.Count;t++){Projectile probe=new Projectile();probe.SetDefaults(t);if(probe.aiStyle==35)coils.Add(t);}
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);Action<Player> near=p=>{p.Center=c+new Vector2(-100f,40f);};
		NativeProjectileRecord Coil(int type,Vector2 velocity,float ai0=0f){NativeProjectileRecord r=Ai7Base(type,c,0);r.VelocityX=velocity.X;r.VelocityY=velocity.Y;r.Ai[0]=ai0;r.Direction=1;return r;}
		void Clear(){for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);}
		try
		{
			foreach(int t in coils)
			{
				Clear();RunAi7Case(tick,"style35-"+t+"-falls-free",Coil(t,new Vector2(2f,1f)),0,24680,none,near);
				Clear();for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy-1,1,true);				Clear();for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy-1,1,true);RunAi7Case(tick,"style35-"+t+"-ceiling-hangs-rope",Coil(t,new Vector2(0f,-6f)),0,24680,none,near);
			}
			int k=coils[0];
			Clear();RunAi7Case(tick,"style35-gravity-after-30",Coil(k,new Vector2(3f,2f),31f),0,24680,none,near);
			Clear();RunAi7Case(tick,"style35-gravity-threshold",Coil(k,new Vector2(3f,2f),30f),0,24680,none,near);
			Clear();RunAi7Case(tick,"style35-fall-cap",Coil(k,new Vector2(1f,13.9f),40f),0,24680,none,near);
			// A platform inside a rope (rope above and below it) is part of the rope: IsRope via GetRopeEnds.
			Clear();for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy-1,1,true);Ai7Tile(gx,gy,213,true);Ai7Tile(gx,gy+1,19,true);Ai7Tile(gx,gy+2,213,true);Ai7Tile(gx,gy+3,1,true);RunAi7Case(tick,"style35-skips-platform-in-rope",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy-1,1,true);RunAi7Case(tick,"style35-not-owner-no-rope",Coil(k,new Vector2(0f,-6f)),1,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++){Ai7Tile(x,gy-1,1,true);Ai7Tile(x,gy+4,1,true);}RunAi7Case(tick,"style35-short-drop-stops-at-floor",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++){Ai7Tile(x,gy-1,1,true);Ai7Tile(x,gy+3,19,true);}RunAi7Case(tick,"style35-platform-toggles",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++){Ai7Tile(x,gy-1,1,true);Ai7Tile(x,gy+3,19,true);Ai7Tile(x,gy+4,19,true);}RunAi7Case(tick,"style35-double-platform",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++){Ai7Tile(x,gy-1,1,true);Ai7Tile(x,gy+2,3,true);Ai7Tile(x,gy+3,2,true);}RunAi7Case(tick,"style35-cuts-plants",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++){Ai7Tile(x,gy-1,1,true);Ai7Tile(x,gy+2,165,true);}RunAi7Case(tick,"style35-cuts-webs",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();for(int x=gx-3;x<=gx+3;x++)Ai7Tile(x,gy-1,1,true);for(int y=gy;y<=gy+1;y++)Ai7Tile(gx,y,213,true);RunAi7Case(tick,"style35-skips-existing-rope",Coil(k,new Vector2(0f,-6f)),0,24680,none,near);
			Clear();{Tile slope=new Tile();slope.active(true);slope.type=1;slope.slope(3);TileGridBridge.Assign(Main.tile,gx,gy+1,slope);TileGridBridge.Resync(Main.tile,gx,gy+1);}RunAi7Case(tick,"style35-bottom-slope-lands",Coil(k,new Vector2(0f,10f)),0,24680,none,near);
			// The bottom-slope landing: search coil offsets and velocities for one where TileCollision leaves the velocity
			// alone but the tile at Center + velocity is an active bottom slope (pristine's else-branch), then run it.
			foreach(byte sl in new byte[]{3,4})
			{
				Clear();Tile slopeTile=new Tile();slopeTile.active(true);slopeTile.type=1;slopeTile.slope(sl);TileGridBridge.Assign(Main.tile,gx,gy+1,slopeTile);TileGridBridge.Resync(Main.tile,gx,gy+1);
				bool found=false;for(int ox=-8;ox<=8&&!found;ox++)for(int oy=-8;oy<=8&&!found;oy++)for(int vx=-8;vx<=8&&!found;vx++)for(int vy=-8;vy<=8&&!found;vy++)
				{
					NativeProjectileRecord r=Coil(k,new Vector2(vx,vy));r.PositionX+=ox;r.PositionY+=oy;Vector2 pos=new Vector2(r.PositionX,r.PositionY),vel=new Vector2(vx,vy);
					if(Collision.TileCollision(pos,vel,r.Width,r.Height,true,true)!=vel)continue;
					Vector2 center=pos+new Vector2(r.Width/2f,r.Height/2f);int tx=(int)(center.X+vel.X)/16,ty=(int)(center.Y+vel.Y)/16;Tile ahead=Main.tile[tx,ty];
					if(ahead==null||!ahead.active()||!ahead.bottomSlope())continue;
					found=true;RunAi7Case(tick,"style35-bottom-slope-branch-"+sl,r,0,24680,none,near);
				}
				if(!found)Console.Error.WriteLine("[PROJECTILE] style 35: no bottom-slope branch geometry for slope "+sl);
			}
			// The bottom-slope branch needs TileCollision to leave the velocity alone while the tile ahead is a bottom slope:
			// (TileCollision scans only from the row above the coil, so a ceiling must be the row directly above it.)
			// try the geometries (ceiling slopes above, beside, below) and both bottom slopes.
			foreach(byte sl in new byte[]{3,4})foreach(var (dx,dy,v) in new[]{(0,-1,new Vector2(0f,-6f)),(1,0,new Vector2(6f,0f)),(-1,0,new Vector2(-6f,0f)),(1,-1,new Vector2(6f,-6f)),(0,1,new Vector2(0f,6f))})
			{Clear();Tile slope=new Tile();slope.active(true);slope.type=1;slope.slope(sl);TileGridBridge.Assign(Main.tile,gx+dx,gy+dy,slope);TileGridBridge.Resync(Main.tile,gx+dx,gy+dy);RunAi7Case(tick,"style35-slope"+sl+"-"+dx+"_"+dy,Coil(k,v),0,24680,none,near);}
		}
		finally{_ai7WindowDown=8;Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 35 cases="+(_ai7Cases-count)+" coils="+coils.Count);
	}

	private static void RunAi156Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);
		Player owner=Main.player[0];int count=_ai7Cases;int savedTarget=owner.MinionAttackTargetNPC;
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);
		Action<NPC> slime(Vector2 at,bool alive){return n=>{n.SetDefaults(NPCID.BlueSlime);n.active=alive;n.Center=at;n.velocity=Vector2.Zero;};}
		Action<Player> near(bool summon,Action<Player> extra=null){return p=>{p.Center=c+new Vector2(-60f,20f);p.batsOfLight=summon;p.empressBlade=summon;p.MinionAttackTargetNPC=-1;extra?.Invoke(p);};}
		NativeProjectileRecord Summon(int type,float ai0,float ai1,Vector2 velocity){NativeProjectileRecord r=Ai7Base(type,c,0);r.Ai[0]=ai0;r.Ai[1]=ai1;r.VelocityX=velocity.X;r.VelocityY=velocity.Y;r.LocalAi[0]=c.X+30f;r.LocalAi[1]=c.Y-20f;r.Rotation=0.3f;return r;}
		var target=new[]{(150,slime(c+new Vector2(150f,-30f),true))};var lost=new[]{(150,slime(c+new Vector2(150f,-30f),false)),(151,slime(c+new Vector2(-200f,60f),true))};var gone=new[]{(150,slime(c+new Vector2(150f,-30f),false))};
		int attack=FindSeed(20,0),idle=FindSeed(20,3);
		try
		{
			for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);
			foreach(int t in new[]{755,946})
			{
				RunAi7Case(tick,"style156-"+t+"-dead-owner-clears",Summon(t,0f,0f,Vector2.Zero),0,idle,none,near(true,p=>p.dead=true));
				RunAi7Case(tick,"style156-"+t+"-far-resets",Summon(t,30f,150f,Vector2.Zero),0,idle,none,p=>{near(true)(p);p.Center=c+new Vector2(-2100f,0f);},target);
				RunAi7Case(tick,"style156-"+t+"-returning-far",Summon(t,-1f,0f,new Vector2(2f,1f)),0,idle,none,p=>{near(true)(p);p.Center=c+new Vector2(-300f,0f);});
				RunAi7Case(tick,"style156-"+t+"-returning-arrives",Summon(t,-1f,0f,Vector2.Zero),0,idle,none,p=>{near(true)(p);p.Center=c+(t==755?new Vector2(0f,40f):new Vector2(10f,15f));});
				RunAi7Case(tick,"style156-"+t+"-idle-no-roll",Summon(t,0f,0f,new Vector2(2f,1f)),0,idle,new[]{(900,100,0f)},near(true),target);
				RunAi7Case(tick,"style156-"+t+"-idle-attacks",Summon(t,0f,0f,new Vector2(2f,1f)),0,attack,new[]{(900,100,0f)},near(true),target);
				RunAi7Case(tick,"style156-"+t+"-idle-no-target",Summon(t,0f,0f,new Vector2(2f,1f)),0,attack,none,near(true),gone);
				RunAi7Case(tick,"style156-"+t+"-owner-focus",Summon(t,0f,0f,new Vector2(2f,1f)),0,attack,none,near(true,p=>p.MinionAttackTargetNPC=151),lost);
			}
			{NativeProjectileRecord r=Summon(755,0f,0f,Vector2.Zero);r.Frame=Main.projFrames[755]-2;r.FrameCounter=5;RunAi7Case(tick,"style156-755-frame-wraps",r,0,idle,none,near(true));}
			foreach(float ai0 in new[]{70f,60f,40f,28f,10f,1f})RunAi7Case(tick,"style156-755-swoop-"+ai0,Summon(755,ai0,150f,new Vector2(3f,-1f)),0,idle,none,near(true),target);
			RunAi7Case(tick,"style156-755-swoop-ends-no-target",Summon(755,1f,150f,new Vector2(3f,-1f)),0,idle,none,near(true),gone);
			RunAi7Case(tick,"style156-755-target-lost",Summon(755,40f,150f,new Vector2(3f,-1f)),0,idle,none,near(true),gone);
			foreach(float ai0 in new[]{80f,60f,42f,41f,40f,20f,1f})foreach(int seed in new[]{FindSeed(2,0),FindSeed(2,1)})RunAi7Case(tick,"style156-946-attack-"+ai0+"-"+seed,Summon(946,ai0,150f,new Vector2(3f,-1f)),0,seed,none,near(true),target);
			foreach(int seed in new[]{FindSeed(2,0),FindSeed(2,1)}){RunAi7Case(tick,"style156-946-target-lost-"+seed,Summon(946,60f,150f,new Vector2(3f,-1f)),0,seed,none,near(true),lost);RunAi7Case(tick,"style156-946-ends-retarget-"+seed,Summon(946,1f,150f,new Vector2(3f,-1f)),0,seed,none,near(true),lost);}
			// A solid wall between the bat and the target: only the own-body line-of-sight check rejects it.
			for(int y=gy-10;y<=gy+10;y++)Ai7Tile(gx+5,y,1,true);RunAi7Case(tick,"style156-755-wall-blocks-body",Summon(755,0f,0f,new Vector2(2f,1f)),0,attack,none,near(true),target);for(int y=gy-10;y<=gy+10;y++)Ai7Tile(gx+5,y,0,false);
			// Control boundaries: arrival 2.5 px short after a 32 px move; the owner's focus beyond a nearer live NPC; a
			// non-zero key index; a stage-1 remembered point within 60 of the target; non-zero immunity before an attack.
			RunAi7Case(tick,"style156-755-returning-short",Summon(755,-1f,0f,Vector2.Zero),0,idle,none,p=>{near(true)(p);p.Center=c+new Vector2(34.5f,40f);});
			var both=new[]{(150,slime(c+new Vector2(150f,-30f),true)),(151,slime(c+new Vector2(-300f,60f),true))};
			foreach(int t in new[]{755,946})RunAi7Case(tick,"style156-"+t+"-owner-focus-far",Summon(t,0f,0f,new Vector2(2f,1f)),0,attack,none,near(true,p=>p.MinionAttackTargetNPC=151),both);
			{NativeProjectileRecord r=Summon(755,28f,150f,new Vector2(3f,-1f));r.Key=5u<<8;RunAi7Case(tick,"style156-755-swoop-key",r,0,idle,none,near(true),target);}
			{NativeProjectileRecord r=Summon(946,50f,150f,new Vector2(3f,-1f));r.LocalAi[0]=c.X+120f;r.LocalAi[1]=c.Y+65f;r.Key=7u<<8;RunAi7Case(tick,"style156-946-stage1-close",r,0,idle,none,near(true),target);}
			_ai7Immunity=9;try{RunAi7Case(tick,"style156-755-attack-resets-immunity",Summon(755,0f,0f,new Vector2(2f,1f)),0,attack,none,near(true),target);}finally{_ai7Immunity=0;}
			RunAi7Case(tick,"style156-946-target-lost-none",Summon(946,60f,150f,new Vector2(3f,-1f)),0,idle,none,near(true),gone);
		}
		finally{owner.MinionAttackTargetNPC=savedTarget;Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 156 cases="+(_ai7Cases-count));
	}

	private static void RunAi160Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);
		Player owner=Main.player[0];Item savedHeld=owner.inventory[owner.selectedItem];int count=_ai7Cases;float savedWind=Main.windSpeedCurrent,savedCloud=Main.cloudAlpha,savedTime=Main.GlobalTimeWrappedHourly;
		var kites=new List<int>();for(int t=1;t<ProjectileID.Count;t++){Projectile probe=new Projectile();probe.SetDefaults(t);if(probe.aiStyle==160)kites.Add(t);}
		var items=new Dictionary<int,int>();for(int i=1;i<ItemID.Count;i++){Item it=new Item();it.SetDefaults(i);if(kites.Contains(it.shoot)&&!items.ContainsKey(it.shoot))items[it.shoot]=i;}
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);
		Action<Player> hold(int type,Vector2 offset,bool channel,bool use,Action<Player> extra=null){return p=>{p.Center=c+offset;p.channel=channel;p.controlUseItem=use;p.itemAnimation=0;p.velocity=Vector2.Zero;Item it=new Item();it.SetDefaults(items.TryGetValue(type,out int id)?id:ItemID.WoodenSword);p.inventory[p.selectedItem]=it;extra?.Invoke(p);};}
		NativeProjectileRecord Kite(int type,float reel,Vector2 velocity,int extra=0){NativeProjectileRecord r=Ai7Base(type,c,0);r.Ai[0]=reel;r.LocalAi[2]=reel;r.VelocityX=velocity.X;r.VelocityY=velocity.Y;r.ExtraUpdates=extra;r.NumUpdates=-1;return r;}
		void World(float wind,float cloud,float time){Main.windSpeedCurrent=wind;Main.cloudAlpha=cloud;Main.GlobalTimeWrappedHourly=time;}
		try
		{
			for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);
			World(0.6f,0f,1.3f);
			foreach(int t in kites){RunAi7Case(tick,"style160-"+t+"-flies-in-wind",Kite(t,250f,new Vector2(1.2f,-0.4f)),0,24680,none,hold(t,new Vector2(-120f,140f),false,false));}
			int k=kites[0];
			RunAi7Case(tick,"style160-wrong-item-kills",Kite(k,250f,Vector2.Zero),0,24680,none,hold(-1,new Vector2(-120f,140f),false,false));
			RunAi7Case(tick,"style160-frozen-kills",Kite(k,250f,Vector2.Zero),0,24680,none,hold(k,new Vector2(-120f,140f),false,false,p=>p.frozen=true));
			RunAi7Case(tick,"style160-pulley-kills",Kite(k,250f,Vector2.Zero),0,24680,none,hold(k,new Vector2(-120f,140f),false,false,p=>p.pulley=true));
			RunAi7Case(tick,"style160-far-kills",Kite(k,250f,Vector2.Zero),0,24680,none,hold(k,new Vector2(-2100f,0f),false,false));
			RunAi7Case(tick,"style160-reels-in",Kite(k,250f,new Vector2(1f,0f)),0,24680,none,hold(k,new Vector2(-120f,140f),true,false));
			RunAi7Case(tick,"style160-reels-out",Kite(k,250f,new Vector2(1f,0f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,true));
			RunAi7Case(tick,"style160-reels-out-not-owner",Kite(k,250f,new Vector2(1f,0f)),1,24680,none,hold(k,new Vector2(-120f,140f),false,true));
			RunAi7Case(tick,"style160-reel-sound",Kite(k,250f,new Vector2(1f,0f)),0,24680,none,hold(k,new Vector2(-120f,140f),true,false));
			{NativeProjectileRecord r=Kite(k,4f,new Vector2(1f,0f));RunAi7Case(tick,"style160-fully-reeled-kills",r,0,24680,none,hold(k,new Vector2(-120f,140f),true,false));}
			{NativeProjectileRecord r=Kite(k,250f,new Vector2(1f,0f));r.LocalAi[2]=0f;RunAi7Case(tick,"style160-reel-memory-init",r,0,24680,none,hold(k,new Vector2(-120f,140f),false,false));}
			RunAi7Case(tick,"style160-extra-updates-back-off",Kite(k,250f,new Vector2(1f,-1f),60),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));
			{NativeProjectileRecord r=Kite(k,250f,new Vector2(1f,-1f),60);r.NumUpdates=1;RunAi7Case(tick,"style160-last-extra-update-clears",r,0,24680,none,hold(k,new Vector2(-120f,140f),false,false));}
			World(0f,0f,1.3f);
			RunAi7Case(tick,"style160-calm-sinks",Kite(k,400f,new Vector2(0.01f,0.5f)),0,24680,none,hold(k,new Vector2(-40f,60f),false,false));
			RunAi7Case(tick,"style160-calm-pulled",Kite(k,40f,new Vector2(0.3f,0.5f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));
			World(0.35f,0.4f,2.7f);
			RunAi7Case(tick,"style160-cloudy-wind",Kite(k,250f,new Vector2(1f,0.2f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));
			World(-0.6f,0f,0.4f);
			RunAi7Case(tick,"style160-wind-left-turns",Kite(k,250f,new Vector2(-1f,0f)),0,24680,none,hold(k,new Vector2(120f,10f),false,false));
			RunAi7Case(tick,"style160-buff-above-owner",Kite(k,250f,new Vector2(0f,-1f)),0,24680,none,hold(k,new Vector2(0f,200f),false,false));
			RunAi7Case(tick,"style160-buff-not-owner",Kite(k,250f,new Vector2(0f,-1f)),1,24680,none,hold(k,new Vector2(0f,200f),false,false));
			// The 824 family re-rolls its frame with Next(4) when its counter passes (1 - num7) * 10.
			foreach(int t in new[]{824,839,840,853}){if(!kites.Contains(t))continue;World(0.6f,0f,1.3f);NativeProjectileRecord r=Kite(t,250f,new Vector2(1f,0f));r.FrameCounter=9;RunAi7Case(tick,"style160-"+t+"-frame-roll",r,0,24680,none,hold(t,new Vector2(-120f,140f),false,false));}
			// Boundary cases for the controls: reel initialisation, the wind thresholds, the lift clamp, the pull's 0.8 dot,
			// the turn ratio, the calm rotation decay, the frame speed bands and the 824 re-roll threshold.
			World(0.6f,0f,1.3f);{NativeProjectileRecord r=Kite(k,0f,new Vector2(1f,0f));RunAi7Case(tick,"style160-reel-initialises",r,0,24680,none,hold(k,new Vector2(-120f,140f),false,false));}
			foreach(float w in new[]{0.25f,0.45f}){World(w,0f,1.3f);RunAi7Case(tick,"style160-wind-"+w,Kite(k,250f,new Vector2(1f,0.2f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));}
			World(0.6f,0f,1.3f);RunAi7Case(tick,"style160-lift-clamps",Kite(k,250f,new Vector2(1f,3f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));
			World(0f,0f,1.3f);RunAi7Case(tick,"style160-calm-pulled-steep",Kite(k,40f,new Vector2(0.3f,0.5f)),0,24680,none,hold(k,new Vector2(-60f,110f),false,false));
			// The turn compares |dx| with |dy|/2 measured from the owner's hand, which sits off his centre: sweep dx across the band.
			World(0.6f,0f,1.3f);for(int dx=20;dx<=70;dx+=5)RunAi7Case(tick,"style160-turn-ratio-"+dx,Kite(k,250f,new Vector2(1f,0f)),0,24680,none,hold(k,new Vector2(-dx,120f),false,false,p=>p.direction=-1));
			World(0f,0f,1.3f);{NativeProjectileRecord r=Kite(k,400f,new Vector2(0.01f,0.5f));r.Rotation=0.7f;RunAi7Case(tick,"style160-calm-rotation-decays",r,0,24680,none,hold(k,new Vector2(-40f,60f),false,false));}
			World(0.6f,0f,1.3f);foreach(int t in kites){Projectile probe=new Projectile();probe.SetDefaults(t);NativeProjectileRecord r=Kite(t,250f,new Vector2(2.8f,0f));RunAi7Case(tick,"style160-"+t+"-speed-band",r,0,24680,none,hold(t,new Vector2(-120f,140f),false,false));break;}
			foreach(int t in new[]{824,839,840,853}){if(!kites.Contains(t))continue;World(0.35f,0f,1.3f);NativeProjectileRecord r=Kite(t,250f,new Vector2(1f,0f));r.FrameCounter=7;RunAi7Case(tick,"style160-"+t+"-frame-roll-threshold",r,0,24680,none,hold(t,new Vector2(-120f,140f),false,false));}
			// A wall that blocks wind, and a liquid cell, make the place windless.
			World(0.6f,0f,1.3f);Tile wall=new Tile();wall.wall=1;TileGridBridge.Assign(Main.tile,gx,gy,wall);TileGridBridge.Resync(Main.tile,gx,gy);
			RunAi7Case(tick,"style160-wall-blocks-wind",Kite(k,250f,new Vector2(1f,0f)),0,24680,none,hold(k,new Vector2(-120f,140f),false,false));
			Ai7Tile(gx,gy,0,false);
		}
		finally{owner.inventory[owner.selectedItem]=savedHeld;World(savedWind,savedCloud,savedTime);Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 160 cases="+(_ai7Cases-count)+" kites="+kites.Count+" withItems="+items.Count);
	}

	private static void RunAi39Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);
		Player owner=Main.player[0];Item savedHeld=owner.inventory[owner.selectedItem];int count=_ai7Cases;
		var none=new (int,int,float)[0];Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);
		Action<NPC> slime(Vector2 at,bool alive){return n=>{n.SetDefaults(NPCID.BlueSlime);n.active=alive;n.Center=at;n.velocity=new Vector2(1.5f,-0.5f);};}
		Action<Player> at(Vector2 offset,bool channel,Vector2 velocity){return p=>{p.Center=c+offset;p.channel=channel;p.velocity=velocity;Item gun=new Item();gun.SetDefaults(ItemID.PiranhaGun);p.inventory[p.selectedItem]=gun;};}
		NativeProjectileRecord Base(int ai0,int ai1,int alpha,Vector2 velocity){NativeProjectileRecord r=Ai7Base(190,c,ai0);r.Ai[1]=ai1;r.Alpha=alpha;r.VelocityX=velocity.X;r.VelocityY=velocity.Y;r.Flags0|=1u<<15;return r;}
		try
		{
			for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);
			RunAi7Case(tick,"style39-owner-dead-kills",Base(0,0,255,new Vector2(4f,1f)),0,24680,none,p=>{at(new Vector2(-200f,0f),true,Vector2.Zero)(p);p.dead=true;});
			RunAi7Case(tick,"style39-owner-too-far-kills",Base(0,0,255,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-2100f,0f),true,Vector2.Zero));
			RunAi7Case(tick,"style39-out-turns-owner-and-item",Base(0,0,100,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-200f,10f),true,Vector2.Zero));
			RunAi7Case(tick,"style39-out-no-turn-close",Base(0,0,100,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-30f,0f),true,Vector2.Zero));
			{NativeProjectileRecord r=Base(0,0,100,new Vector2(4f,1f));r.FrameCounter=3;r.Frame=3;RunAi7Case(tick,"style39-frame-wraps",r,0,24680,none,at(new Vector2(-30f,0f),true,Vector2.Zero));}
			RunAi7Case(tick,"style39-out-no-turn-facing",Base(0,0,100,new Vector2(-4f,1f)),0,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero));
			RunAi7Case(tick,"style39-out-too-far-returns",Base(0,0,100,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-800f,0f),true,Vector2.Zero));
			RunAi7Case(tick,"style39-out-too-far-not-owner",Base(0,0,100,new Vector2(4f,1f)),1,24680,none,at(new Vector2(-800f,0f),true,Vector2.Zero));
			RunAi7Case(tick,"style39-released-returns",Base(0,0,40,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-300f,40f),false,new Vector2(2f,-1f)));
			RunAi7Case(tick,"style39-returning-close-kills",Base(1,0,0,new Vector2(-4f,1f)),0,24680,none,at(new Vector2(-40f,10f),false,new Vector2(2f,-1f)));
			RunAi7Case(tick,"style39-returning-close-not-owner",Base(1,0,0,new Vector2(-4f,1f)),1,24680,none,at(new Vector2(-40f,10f),false,new Vector2(2f,-1f)));
			var near=new[]{(150,slime(c+new Vector2(6f,4f),true))};var far=new[]{(150,slime(c+new Vector2(80f,30f),true))};var gone=new[]{(150,slime(c+new Vector2(80f,30f),false)),(151,slime(c+new Vector2(120f,-40f),true))};
			RunAi7Case(tick,"style39-latched-near",Base(0,151,0,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero),near);
			_ai7PeerOffset=2f;try{RunAi7Case(tick,"style39-latched-near-peer-separation",Base(0,151,0,new Vector2(4f,1f)),0,24680,new[]{(900,100,0f)},at(new Vector2(-200f,0f),true,Vector2.Zero),near);}finally{_ai7PeerOffset=64f;}
			RunAi7Case(tick,"style39-latched-far",Base(0,151,0,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero),far);
			RunAi7Case(tick,"style39-latched-far-not-owner",Base(0,151,0,new Vector2(4f,1f)),1,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero),far);
			RunAi7Case(tick,"style39-target-gone-retargets",Base(0,151,0,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero),gone);
			RunAi7Case(tick,"style39-target-gone-no-target",Base(0,151,0,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-200f,0f),true,Vector2.Zero),new[]{(150,slime(c+new Vector2(80f,30f),false))});
			RunAi7Case(tick,"style39-latched-too-far-resets",Base(0,151,0,new Vector2(4f,1f)),0,24680,none,at(new Vector2(-1600f,0f),true,Vector2.Zero),near);
		}
		finally{owner.inventory[owner.selectedItem]=savedHeld;Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 39 cases="+(_ai7Cases-count));
	}

	private static void RunAi7Cases(long tick)
	{
		int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+170),gy=Math.Max(80,Main.spawnTileY-70);Tile[,] site=Ai6Snapshot(gx-30,gy-30,gx+30,gy+30);
		var none=new (int,int,float)[0];
		Action<Player> near=p=>{p.position=new Vector2(gx*16f-200f,gy*16f+40f);};
		try
		{
			for(int x=gx-30;x<=gx+30;x++)for(int y=gy-30;y<=gy+30;y++)Ai7Tile(x,y,0,false);
			Vector2 c=new Vector2(gx*16f+8f,gy*16f+8f);NativeProjectileRecord r;
			// Prelude.
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-dead-owner-kills",r,0,24680,none,p=>{near(p);p.dead=true;});
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-frozen-owner-kills",r,0,24680,none,p=>{near(p);p.frozen=true;});
			foreach(int t in new[]{13,256,446,652,646,647,648,649,865}){r=Ai7Base(t,c,1);r.LocalAi[0]=27f;r.FrameCounter=6;r.Frame=Main.projFrames[t]-1;RunAi7Case(tick,"style7-"+t+"-prelude-retracting",r,0,24680,none,near);}
			r=Ai7Base(13,c,1);RunAi7Case(tick,"style7-range-2500-kills",r,0,24680,none,p=>{p.position=new Vector2(c.X-2600f,c.Y);});
			r=Ai7Base(13,c,1);RunAi7Case(tick,"style7-retract-close-kills",r,0,24680,none,p=>{p.position=new Vector2(c.X-10f-p.width/2,c.Y-p.height/2);});
			// Cracked brick under the hook: the owner rolls Next(16); 0 breaks it.
			foreach(int want in new[]{0,1}){Ai7Tile(gx,gy,481,true);r=Ai7Base(13,c,1);RunAi7Case(tick,"style7-cracked-roll-"+want,r,0,FindSeed(16,want),none,near);Ai7Tile(gx,gy,0,false);}
			Ai7Tile(gx,gy,481,true);r=Ai7Base(13,c,1);RunAi7Case(tick,"style7-cracked-roll-boundary",r,0,FindSampleSeed(new[]{1.0/16},new[]{1.0/15}),none,near);Ai7Tile(gx,gy,0,false);
			r=Ai7Base(13,c,1);Ai7Tile(gx,gy,481,true);RunAi7Case(tick,"style7-cracked-not-owner",r,1,24680,none,near);Ai7Tile(gx,gy,0,false);
			// Shooting: range limits per type, then latching.
			foreach(int t in new[]{13,32,73,165,256,315,322,331,332,372,396,446,646,652,865,935,486,230,235,753}){r=Ai7Base(t,c,0);RunAi7Case(tick,"style7-"+t+"-range-far",r,0,24680,none,p=>{p.position=new Vector2(c.X-700f,c.Y);});r=Ai7Base(t,c,0);RunAi7Case(tick,"style7-"+t+"-range-near",r,0,24680,none,near);}
			foreach(int t in new[]{13,165,256,652,646,935}){Ai7Tile(gx,gy,1,true);r=Ai7Base(t,c,0);RunAi7Case(tick,"style7-"+t+"-latches-solid",r,0,24680,none,near);Ai7Tile(gx,gy,0,false);}
			Ai7Tile(gx,gy,1,true,half:true);r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-latches-half-brick",r,0,24680,none,near);Ai7Tile(gx,gy,0,false);
			Ai7Tile(gx,gy,323,true,frameY:6);r=Ai7Base(865,c,0);RunAi7Case(tick,"style7-865-latches-palm-frame",r,0,24680,none,near);r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-13-ignores-palm",r,0,24680,none,near);Ai7Tile(gx,gy,0,false);
			Ai7Tile(gx,gy,5,true);r=Ai7Base(865,c,0);RunAi7Case(tick,"style7-865-latches-trunk",r,0,24680,none,near);Ai7Tile(gx,gy,0,false);
			Ai7Tile(gx,gy,314,true);r=Ai7Base(403,c,0);RunAi7Case(tick,"style7-403-latches-track",r,0,24680,none,near);Ai7Tile(gx,gy,0,false);
			Ai7Tile(gx,gy,1,true);r=Ai7Base(403,c,0);RunAi7Case(tick,"style7-403-ignores-stone",r,0,24680,none,near);
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-blacklisted-skipped",r,0,24680,none,p=>{near(p);((HashSet<Point>)_ai7Blacklist.GetValue(p)).Add(new Point(gx,gy));});
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-not-owner-registers",r,1,24680,none,near);
			// Hook limit: three latched peers of type 13 (limit 3) plus this one; the oldest dies, a peer or this hook.
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-limit-kills-oldest-peer",r,0,24680,new[]{(900,100,2f),(901,50,2f),(902,200,2f)},near);
			r=Ai7Base(13,c,0);r.TimeLeft=10;RunAi7Case(tick,"style7-limit-kills-self",r,0,24680,new[]{(900,100,2f),(901,50,2f),(902,200,2f)},near);
			r=Ai7Base(13,c,0);RunAi7Case(tick,"style7-limit-ignores-unlatched",r,0,24680,new[]{(900,100,1f),(901,50,0f),(902,200,2f)},near);
			// Latched: the tile holds (register) or is gone (retract).
			Ai7Tile(gx,gy,0,false);Ai7Tile(gx+1,gy,1,true);
			r=Ai7Base(13,c,2);r.PositionX=(gx+1)*16+8-r.Width/2;r.PositionY=gy*16+8-r.Height/2;RunAi7Case(tick,"style7-latched-holds",r,0,24680,none,near);Ai7Tile(gx+1,gy,0,false);
			RunAi7Case(tick,"style7-latched-tile-gone",r,0,24680,none,near);
			r=Ai7Base(865,c,2);RunAi7Case(tick,"style7-865-latched-rotation-snaps",r,0,24680,none,near);
		}
		finally{Ai6Restore(site,gx-30,gy-30);}
		Console.Error.WriteLine("[PROJECTILE] style 7 cases="+_ai7Cases);
	}

	// P25-AI-006 (style 6, powders). Each case runs the managed AI and the native simple pump from the same record, seed and
	// tile window. Compared: the record, every tile in the window (Convert and tree growth write tiles), the live dust by
	// value, and the kill checkpoints. `changed` asserts the case reached its branch (tiles or dust differ from before).
	private static int _ai6Cases;
	private static NativeProjectileRecord Ai6Base(int type,int tileX,int tileY)
	{
		Projectile p=new Projectile();p.SetDefaults(type);p.active=true;p.whoAmI=997;p.owner=Main.myPlayer;p.position=new Vector2(tileX*16f+3f,tileY*16f+5f);p.velocity=new Vector2(1.5f,-0.75f);
		NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(p,ref record,ref aux);return record;
	}

	private static Tile[,] Ai6Snapshot(int x0,int y0,int x1,int y1)
	{
		Tile[,] copy=new Tile[x1-x0+1,y1-y0+1];for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++){Tile t=new Tile();t.CopyFrom(Main.tile[x,y]);copy[x-x0,y-y0]=t;}return copy;
	}

	private static void Ai6Restore(Tile[,] copy,int x0,int y0)
	{
		for(int x=0;x<copy.GetLength(0);x++)for(int y=0;y<copy.GetLength(1);y++){Tile t=new Tile();t.CopyFrom(copy[x,y]);TileGridBridge.Assign(Main.tile,x0+x,y0+y,t);TileGridBridge.Resync(Main.tile,x0+x,y0+y);}
	}

	private static string Ai6TileDifference(Tile[,] a,Tile[,] b,int x0,int y0)
	{
		for(int x=0;x<a.GetLength(0);x++)for(int y=0;y<a.GetLength(1);y++)if(!a[x,y].isTheSameAs(b[x,y])||a[x,y].frameX!=b[x,y].frameX||a[x,y].frameY!=b[x,y].frameY)return (x0+x)+","+(y0+y)+" type="+a[x,y].type+"/"+b[x,y].type+" active="+a[x,y].active()+"/"+b[x,y].active()+" wall="+a[x,y].wall+"/"+b[x,y].wall;
		return null;
	}

	private static readonly System.Reflection.FieldInfo _ai163Pending=typeof(Terraria.GameContent.ChumBucketProjectileHelper).GetField("_chumCountsPendingForThisFrame",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic);
	private static Dictionary<Point,int> Ai163ChumPending(){return (Dictionary<Point,int>)_ai163Pending.GetValue(Main.instance.ChumBucketProjectileHelper);}
	private static string Ai163Chum(){var list=new List<string>();foreach(var kv in Ai163ChumPending())list.Add(kv.Key.X+"/"+kv.Key.Y+"="+kv.Value);list.Sort(StringComparer.Ordinal);return string.Join(",",list);}
	// Active gores plus slot 600, which NewGore returns on a server (and the caller still writes its velocity).
	private static string Ai163Gore()
	{
		System.Text.StringBuilder text=new System.Text.StringBuilder();for(int i=0;i<Main.gore.Length;i++){Gore g=Main.gore[i];if(!g.active&&i!=600)continue;text.Append(i).Append(':').Append(g.type).Append(',').Append(FloatBits(g.position.X)).Append(',').Append(FloatBits(g.position.Y)).Append(',').Append(FloatBits(g.velocity.X)).Append(',').Append(FloatBits(g.velocity.Y)).Append(',').Append(FloatBits(g.scale)).Append(';');}
		return text.ToString();
	}
	private static string Ai6Dust()
	{
		System.Text.StringBuilder text=new System.Text.StringBuilder();for(int i=0;i<Main.dust.Length;i++){Dust d=Main.dust[i];if(!d.active)continue;text.Append(i).Append(':').Append(d.type).Append(',').Append(FloatBits(d.position.X)).Append(',').Append(FloatBits(d.position.Y)).Append(',').Append(FloatBits(d.velocity.X)).Append(',').Append(FloatBits(d.velocity.Y)).Append(',').Append(FloatBits(d.scale)).Append(',').Append(d.noGravity).Append(',').Append(d.alpha).Append(';');}
		return text.ToString();
	}

	private static int _ai6Changed;
	private static void RunAi6Case(long tick,string name,NativeProjectileRecord record,int netMode,bool? expectChange)
	{
		int x0=Math.Max(0,(int)(record.PositionX/16f)-6),x1=Math.Min(Main.maxTilesX-1,(int)((record.PositionX+record.Width)/16f)+6),y0=Math.Max(0,(int)(record.PositionY/16f)-50),y1=Math.Min(Main.maxTilesY-1,(int)((record.PositionY+record.Height)/16f)+6);
		int savedNet=Main.netMode;Vector2 savedScreen=Main.screenPosition;Dust[] savedDust=Main.dust;UnifiedRandom savedRand=Main.rand;bool untracked=false;Tile[,] before=Ai6Snapshot(x0,y0,x1,y1),managedTiles=null,nativeTiles=null;
		string managedDust="",nativeDust="";NativeProjectileRecord expected=default,actual=default;NativeProjectileAux expectedAux=default;int status=-99,kills=0;NativeProjectileKillCommand command=default;
		try
		{
			Main.netMode=netMode;Main.screenPosition=new Vector2(record.PositionX-Main.screenWidth/2f,record.PositionY-Main.screenHeight/2f);
			Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();
			Projectile reference=new Projectile();NativeProjectileRecord input=record;NativeProjectileAux aux=default;Apply(reference,ref input,ref aux);NativeProjectileRecord source=default;NativeProjectileAux sourceAux=default;Pack(reference,ref source,ref sourceAux);
			UnifiedRandom first=new UnifiedRandom(24680);UnifiedRandomBridge.BeginUntracked(first);untracked=true;Main.rand=first;_aiKillPreRecords.Clear();_aiKillPreAux.Clear();_aiKillCaptureTarget=reference;
			try{reference.__PortDiagAI();}finally{_aiKillCaptureTarget=null;}
			Pack(reference,ref expected,ref expectedAux);UnifiedRandomBridge.EndUntracked();untracked=false;managedTiles=Ai6Snapshot(x0,y0,x1,y1);managedDust=Ai6Dust();
			Ai6Restore(before,x0,y0);Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();
			UnifiedRandom second=new UnifiedRandom(24680);UnifiedRandomBridge.BeginUntracked(second);untracked=true;Main.rand=second;
			int frames=source.Type>=0&&source.Type<Main.projFrames.Length?Main.projFrames[source.Type]:0;NativeProjectileAiSimpleInput nativeInput=BuildSimpleAiInput(ref source,frames);
			NativeProjectileAiSimpleState state;status=trs_projectile_ai_simple_start(&source,&sourceAux,&nativeInput,out state,out command);int steps=0;Projectile host=new Projectile();
			while(status==0&&command.Kind!=0&&steps++<1024)
			{
				NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(host,ref staged,ref stagedAux);
				if(command.Kind==1)result.IntValue=Main.rand.Next(command.Ints[0],command.Ints[1]);
				else if(command.Kind==2)
				{
					if(kills>=_aiKillPreRecords.Count)FailCase(name,tick,"AI kill checkpoint "+name+" native kill "+kills+" has no managed Kill");
					else{NativeProjectileRecord pre=_aiKillPreRecords[kills],nativePre=state.Record;NativeProjectileAux preAux=_aiKillPreAux[kills],nativePreAux=state.Aux;_aiKillCheckpoints++;_aiKillCheckpointStyles.Add(6);if(!RecordEqual(ref nativePre,ref pre)||!AuxEqual(ref nativePreAux,ref preAux))FailCase(name,tick,"AI kill checkpoint "+name+" kill="+kills+" recordByte="+FirstRecordDifference(ref nativePre,ref pre));}
					kills++;host.Kill();Pack(host,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;
				}
				else if(command.Kind==3&&command.Ints[0]==552)ExecuteStyle6Presentation(host,command.Ints[1],command.Ints[2],command.Ints[3]!=0);
				else if(command.Kind==9)WorldGen.Convert(command.Ints[0],command.Ints[1],command.Ints[2],command.Ints[3]);
				else if(command.Kind==31)WorldGen.AttemptToGrowTreeFromSapling(command.Ints[0],command.Ints[1],command.Ints[2]!=0,command.Ints[3],ignoreWalls:true);
				else throw new InvalidOperationException("unexpected style 6 command "+command.Kind+"/"+command.Ints[0]);
				status=trs_projectile_ai_simple_resume(&state,&result,out NativeProjectileAiSimpleState output,out command);state=output;
			}
			UnifiedRandomBridge.EndUntracked();untracked=false;actual=state.Record;nativeTiles=Ai6Snapshot(x0,y0,x1,y1);nativeDust=Ai6Dust();
		}
		finally{if(untracked)UnifiedRandomBridge.EndUntracked();Main.rand=savedRand;Main.netMode=savedNet;Main.screenPosition=savedScreen;Main.dust=savedDust;Ai6Restore(before,x0,y0);}
		_ai6Cases++;string tiles=managedTiles==null||nativeTiles==null?"missing":Ai6TileDifference(managedTiles,nativeTiles,x0,y0);bool changed=managedTiles!=null&&(Ai6TileDifference(before,managedTiles,x0,y0)!=null||managedDust.Length>0);if(changed)_ai6Changed++;
		if(status!=0||command.Kind!=0||!RecordEqual(ref expected,ref actual)||tiles!=null||managedDust!=nativeDust||kills!=_aiKillPreRecords.Count||expectChange.HasValue&&changed!=expectChange.Value)
			FailCase(name,tick,"AI style 6 "+name+" status="+status+" command="+command.Kind+" recordByte="+FirstRecordDifference(ref expected,ref actual)+" tiles="+(tiles??"same")+" dust="+(managedDust==nativeDust?"same":"differs managed="+managedDust.Length+" native="+nativeDust.Length)+" kills="+_aiKillPreRecords.Count+"/"+kills+" changed="+changed+" expected="+(expectChange.HasValue?expectChange.Value.ToString():"any"));
	}

	// Fixture ground: a 9-wide strip of `ground` tiles at row y with dirt below, air above, and optionally a sapling (tile 20,
	// two cells) standing on the strip at column x.
	private static void Ai6Ground(int x,int y,ushort ground,bool sapling)
	{
		for(int i=x-6;i<=x+6;i++)for(int j=y-50;j<=y+6;j++){Tile t=new Tile();if(j==y&&Math.Abs(i-x)<=4){t.active(true);t.type=ground;}else if(j>y){t.active(true);t.type=0;}TileGridBridge.Assign(Main.tile,i,j,t);TileGridBridge.Resync(Main.tile,i,j);}
		if(!sapling)return;
		for(int k=0;k<2;k++){Tile t=new Tile();t.active(true);t.type=20;t.frameX=0;t.frameY=(short)(k*18);TileGridBridge.Assign(Main.tile,x,y-2+k,t);TileGridBridge.Resync(Main.tile,x,y-2+k);}
	}

	private static void RunAi6Cases(long tick)
	{
		bool savedRemix=Main.remixWorld;int gx=Math.Min(Main.maxTilesX-60,Main.spawnTileX+150),gy=Math.Max(80,Main.spawnTileY-60);
		Tile[,] site=Ai6Snapshot(gx-8,gy-56,gx+8,gy+10);
		try
		{
			NativeProjectileRecord record;
			// Plain AI: velocity decay and counter, no burst (ai[1] set), no tiles (another owner).
			Ai6Ground(gx,gy,2,false);
			record=Ai6Base(10,gx,gy-2);record.Ai[1]=1f;record.Owner=(Main.myPlayer+1)%255;RunAi6Case(tick,"style6-10-quiet-other-owner",record,2,false);
			record=Ai6Base(10,gx,gy-2);record.Ai[1]=1f;record.Ai[0]=179f;record.Owner=(Main.myPlayer+1)%255;RunAi6Case(tick,"style6-10-kill-at-180-continues",record,2,false);
			// Bursts (client, where dust exists): each type's dust type and count, the sparkle shaping and 1051's Next(3).
			foreach(int type in new[]{10,11,463,1019,1051}){record=Ai6Base(type,gx,gy-2);record.Owner=(Main.myPlayer+1)%255;RunAi6Case(tick,"style6-"+type+"-client-burst",record,1,true);}
			// Conversion (owner, server): each powder converts a mixed strip; the 9-wide strip covers the 3x3 Convert reach.
			foreach(ushort ground in new ushort[]{1,2,23,25,53,112,117,163,199,203,234})foreach(int type in new[]{10,11,463}){Ai6Ground(gx,gy,ground,false);record=Ai6Base(type,gx,gy-2);record.Ai[1]=1f;RunAi6Case(tick,"style6-"+type+"-converts-"+ground,record,2,null);}
			// Sparkle growth (server): sapling on grass, above the surface; 1051's taller addon; remix gate on and off underground.
			foreach(int type in new[]{1019,1051}){Ai6Ground(gx,gy,2,true);record=Ai6Base(type,gx,gy-2);record.Ai[1]=1f;RunAi6Case(tick,"style6-"+type+"-grows-sapling",record,2,true);}
			Ai6Ground(gx,gy,2,false);record=Ai6Base(1019,gx,gy-2);record.Ai[1]=1f;RunAi6Case(tick,"style6-1019-no-sapling",record,2,false);
			Ai6Ground(gx,gy,2,true);record=Ai6Base(1019,gx,gy-2);record.Ai[1]=1f;RunAi6Case(tick,"style6-1019-client-no-growth",record,1,false);
			Ai6Ground(gx,gy,2,true);record=Ai6Base(1019,gx,gy-2);record.Ai[1]=1f;record.VelocityX=0.3f;record.VelocityY=0.2f;RunAi6Case(tick,"style6-1019-slow-kill",record,2,true);
			int ux=gx,uy=Math.Min(Main.maxTilesY-80,(int)Main.worldSurface+6);Tile[,] under=Ai6Snapshot(ux-8,uy-56,ux+8,uy+10);
			try{foreach(bool remix in new[]{false,true}){Main.remixWorld=remix;Ai6Ground(ux,uy,2,true);record=Ai6Base(1051,ux,uy-2);record.Ai[1]=1f;RunAi6Case(tick,"style6-1051-underground-remix-"+remix,record,2,remix?(bool?)true:null);}}
			finally{Main.remixWorld=savedRemix;Ai6Restore(under,ux-8,uy-56);}
		}
		finally{Main.remixWorld=savedRemix;Ai6Restore(site,gx-8,gy-56);}
		Console.Error.WriteLine("[PROJECTILE] style 6 cases="+_ai6Cases+" changed="+_ai6Changed);
	}

	private static void RunAi5PhaseDCases(long tick)
	{
		Vector2 savedPlayerVelocity=Main.player[0].velocity;int savedNetMode=Main.netMode;
		try
		{
			Main.player[0].velocity=new Vector2(2f,-1.5f);NativeProjectileRecord record;
			Main.netMode=2;
			record=Ai5Base(1049);record.LocalAi[0]=59f;RunAi5CaseD(tick,"1049-server-counter-wraps",ref record,(d,g)=>true);
			record=Ai5Base(1049);record.LocalAi[0]=10f;RunAi5CaseD(tick,"1049-server-counter-below",ref record,(d,g)=>true);
			record=Ai5Base(1037);record.Ai[1]=100f;RunAi5CaseD(tick,"1037-block3-sets-collide",ref record,(d,g)=>true);
			record=Ai5Base(1037);record.Flags0|=1u<<15;RunAi5CaseD(tick,"1037-block3-clears-collide",ref record,(d,g)=>true);
			// Bottom exactly on ai[1] (position 100 + height 16): the >= in block 3 is what sets the flag here.
			record=Ai5Base(1037);record.Ai[1]=116f;RunAi5CaseD(tick,"1037-block3-bottom-on-threshold",ref record,(d,g)=>true);
			record=Ai5Base(1049);record.Ai[1]=0f;RunAi5CaseD(tick,"1049-ai1-zero-open-air-branch",ref record,(d,g)=>true);
			record=Ai5Base(1037);record.Alpha=5;record.SoundDelay=0;RunAi5CaseD(tick,"1037-alpha-floor-0-no-sound",ref record,(d,g)=>true);
			Main.netMode=1;
			record=Ai5Base(1037);RunAi5CaseD(tick,"1037-client-both-sides-and-ring",ref record,(d,g)=>d==3);
			record=Ai5Base(1049);RunAi5CaseD(tick,"1049-client-ring-only",ref record,(d,g)=>d==1);
			record=Ai5Base(1037);RunAi5CaseD(tick,"1037-client-one-side-and-ring",ref record,(d,g)=>d==2);
			record=Ai5Base(1037);record.Wet=1;RunAi5CaseD(tick,"1037-client-wet-sides-no-ring",ref record,(d,g)=>d==2);
			record=Ai5Base(1049);record.Wet=1;RunAi5CaseD(tick,"1049-client-wet-quiet",ref record,(d,g)=>d==0);
		}
		finally{Main.netMode=savedNetMode;Main.player[0].velocity=savedPlayerVelocity;}
	}

	private static void RunAi5CaseD(long tick,string name,ref NativeProjectileRecord record,Func<int,int,bool> want){RunAiContextCaseSeeded(tick,"style-5-D-"+name,ref record,FindAi5SeedWhere(record,want));}

	private static NativeProjectileRecord Ai5Base(int type){NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.AiStyle=5;record.Type=type;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Scale=1f;record.Alpha=255;record.SoundDelay=3;record.Ai[1]=5000f;return record;}

	private static void RunAi5Case(long tick,string name,ref NativeProjectileRecord record,Func<int,int,bool> want){RunAiContextCaseSeeded(tick,"style-5-C-"+name,ref record,FindAi5SeedWhere(record,want));}

	// The first seed for which the managed reference's dust and gore counts satisfy the case.
	private static int FindAi5SeedWhere(NativeProjectileRecord record,Func<int,int,bool> want)
	{
		Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;UnifiedRandom saved=Main.rand;
		try
		{
			for(int seed=0;seed<20000;seed++)
			{
				Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();
				Projectile scratch=new Projectile();NativeProjectileRecord copy=record;NativeProjectileAux aux=default;Apply(scratch,ref copy,ref aux);
				UnifiedRandom probe=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(probe);Main.rand=probe;try{scratch.__PortDiagAI();}finally{UnifiedRandomBridge.EndUntracked();}
				int dust=0,gore=0;for(int i=0;i<Main.dust.Length;i++)if(Main.dust[i].active)dust++;for(int i=0;i<Main.gore.Length;i++)if(Main.gore[i].active)gore++;
				if(want(dust,gore))return seed;
			}
		}
		finally{Main.dust=savedDust;Main.gore=savedGore;Main.rand=saved;}
		throw new InvalidOperationException("No style-5 seed for "+record.Type);
	}

	// The first seed for which the managed reference makes exactly the dust (type 58) and gore the case name claims. The
	// draws inside Dust.NewDust and Gore.NewGore are not modelled; the managed AI itself is run on a scratch projectile.
	private static int FindAi5Seed(NativeProjectileRecord record,bool dust,bool gore)
	{
		Dust[] savedDust=Main.dust;Gore[] savedGore=Main.gore;UnifiedRandom saved=Main.rand;
		try
		{
			for(int seed=0;seed<20000;seed++)
			{
				Main.dust=new Dust[savedDust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[savedGore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();
				Projectile scratch=new Projectile();NativeProjectileRecord copy=record;NativeProjectileAux aux=default;Apply(scratch,ref copy,ref aux);
				UnifiedRandom probe=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(probe);Main.rand=probe;try{scratch.__PortDiagAI();}finally{UnifiedRandomBridge.EndUntracked();}
				bool sawDust=false,sawGore=false;for(int i=0;i<Main.dust.Length;i++)if(Main.dust[i].active&&Main.dust[i].type==58)sawDust=true;for(int i=0;i<Main.gore.Length;i++)if(Main.gore[i].active)sawGore=true;
				if(sawDust==dust&&sawGore==gore)return seed;
			}
		}
		finally{Main.dust=savedDust;Main.gore=savedGore;Main.rand=saved;}
		throw new InvalidOperationException("No style-5 seed for dust="+dust+" gore="+gore);
	}

	private static void RunAi2PhaseACases(long tick)
	{
		float savedWindSpeed=Main.windSpeedCurrent,savedWindStrength=Main.windPhysicsStrength;bool savedWindPhysics=Main.windPhysics;Vector2 savedPlayerVelocity=Main.player[0].velocity;
		try
		{
			Main.windPhysics=false;Main.player[0].velocity=new Vector2(2f,-1.5f);
			NativeProjectileRecord record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=968;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-1.5f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[1]=5f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-968-burst",ref record,24680);
			record.LocalAi[0]=1f;RunAiContextCaseSeeded(tick,"style-2-968-established",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=93;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-93-spawn",ref record,FindSeed(5,0));
			RunAiContextCaseSeeded(tick,"style-2-93-quiet",ref record,FindSeed(5,1));
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=304;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=100;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-304-fade",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=1085;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=-1;record.SpriteDirection=1;record.Alpha=255;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-1085-rotation",ref record,24680);
			record.Type=510;RunAiContextCaseSeeded(tick,"style-2-510-rotation",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=7;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.TimeLeft=600;
			Main.windPhysics=true;Main.windSpeedCurrent=0.5f;Main.windPhysicsStrength=2f;
			RunAiContextCaseSeeded(tick,"style-2-wind-default",ref record,24680);
			Main.windPhysics=false;
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=909;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=37f;record.Ai[1]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-909-roll-gravity",ref record,24680);
			record.Ai[0]=5f;record.Ai[1]=2f;RunAiContextCaseSeeded(tick,"style-2-909-frame",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=162;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=2f;record.Ai[1]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-162-burst",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=281;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=2f;record.Ai[1]=1f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-281-burst",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=240;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=2f;record.Ai[1]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-240-burst",ref record,24680);
			record.Ai[0]=15f;record.Ai[1]=1f;RunAiContextCaseSeeded(tick,"style-2-240-threshold",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=497;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=2f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-497-early",ref record,24680);
			record.Ai[0]=29f;RunAiContextCaseSeeded(tick,"style-2-497-late",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=249;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=-2f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-249-quiet",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=347;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=4f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-347-gravity",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=501;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=17f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-501-drag",ref record,24680);
			int savedMyPlayer=Main.myPlayer;Main.myPlayer=0;
			try{
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=861;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.LocalAi[0]=0f;record.Frame=1;record.FrameCounter=4;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-861-owner-only",ref record,24680);
			Player owner=Main.player[0];bool ownerActive=owner.active;bool ownerDead=owner.dead;Vector2 ownerPosition=owner.position;int ownerWidth=owner.width,ownerHeight=owner.height;
			try{owner.active=true;owner.dead=false;owner.position=new Vector2(100f,100f);owner.width=20;owner.height=20;record.LocalAi[0]=0f;RunAiContextCaseSeeded(tick,"style-2-861-owner-overlap-no-kill",ref record,24680);}
			finally{owner.active=ownerActive;owner.dead=ownerDead;owner.position=ownerPosition;owner.width=ownerWidth;owner.height=ownerHeight;}
						Player other=Main.player[1];bool savedActive=other.active;bool savedDead=other.dead;Vector2 savedPosition=other.position;int savedWidth=other.width,savedHeight=other.height;
			try{other.active=true;other.dead=false;other.position=new Vector2(100f,100f);other.width=20;other.height=20;record.LocalAi[0]=5f;RunAiContextCaseSeeded(tick,"style-2-861-other-player-kill",ref record,24680);}
			finally{other.active=savedActive;other.dead=savedDead;other.position=savedPosition;other.width=savedWidth;other.height=savedHeight;}
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=861;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=0.1f;record.VelocityY=0f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[1]=1f;record.Frame=3;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-861-stopped-kill",ref record,24680);

			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=304;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=250;record.Ai[0]=29f;record.LocalAi[0]=1f;record.Damage=10;record.KnockBack=1f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-304-fade-death",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=304;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=4f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-304-early-turn",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=370;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=14f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-370-accelerate",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=7;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=19f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-default-accelerate",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=48;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=2f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-48-listed-turn",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=7;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=0f;record.VelocityY=40f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-default-clamp",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=54;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-54-tail",ref record,24680);
			// Named expected-fail (plans/48): type 166 with netMode == 1. The divergence is recorded, not removed.
			int savedNetModeE=Main.netMode;int savedMyPlayerC=Main.myPlayer;Main.myPlayer=0;
			Player clientOwner=Main.player[0];bool ownerHostile=clientOwner.hostile;
			Player clientOther=Main.player[1];bool otherActive=clientOther.active;bool otherHostile=clientOther.hostile;Vector2 otherPosition=clientOther.position;int otherWidth=clientOther.width,otherHeight=clientOther.height;
			try{
			Main.netMode=1;clientOwner.hostile=false;clientOther.active=true;clientOther.dead=false;clientOther.hostile=false;clientOther.position=new Vector2(100f,100f);clientOther.width=20;clientOther.height=20;
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=166;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=4f;record.Ai[1]=1f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-166-client-player-kill",ref record,24680);
			}finally{Main.netMode=savedNetModeE;clientOwner.hostile=ownerHostile;clientOther.active=otherActive;clientOther.hostile=otherHostile;clientOther.position=otherPosition;clientOther.width=otherWidth;clientOther.height=otherHeight;Main.myPlayer=savedMyPlayerC;}

			// Client-only branches: the static net mode is set only for these managed calls and restored afterwards.
			int savedNetMode=Main.netMode;
			try{
			Main.netMode=1;
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=909;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=5f;record.Ai[1]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-909-client-no-roll",ref record,24680);
			Main.netMode=savedNetMode;
			}finally{Main.netMode=savedNetMode;}

			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=504;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=24f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-504-fade-roll",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=504;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=59f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-504-kill-roll",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=979;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=10f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-979-roll",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=69;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=9f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-69-gravity",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=300;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=0f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-300-sound",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=306;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=100;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-306-trail",ref record,24680);
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=306;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=2f;record.VelocityY=1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-306-opaque",ref record,24680);
			int savedMyPlayerD=Main.myPlayer;Main.myPlayer=0;
			NPC town=Main.npc[3];bool savedNpcActive=town.active;bool savedTown=town.townNPC;Vector2 savedNpcPosition=town.position;int savedNpcWidth=town.width,savedNpcHeight=town.height;
			try{
			town.active=true;town.townNPC=true;town.position=new Vector2(100f,100f);town.width=20;town.height=20;
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=166;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=4f;record.Ai[1]=1f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-166-town-kill",ref record,24680);
			town.active=false;town.townNPC=false;
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=166;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=1f;record.VelocityY=-1f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[0]=4f;record.Ai[1]=1f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-166-no-npc",ref record,24680);
			}finally{town.active=savedNpcActive;town.townNPC=savedTown;town.position=savedNpcPosition;town.width=savedNpcWidth;town.height=savedNpcHeight;Main.myPlayer=savedMyPlayerD;}
			}finally{Main.myPlayer=savedMyPlayer;}
			record=default;record.Present=1;record.Active=1;record.AiStyle=2;record.Type=968;record.Owner=0;record.PositionX=100f;record.PositionY=100f;record.Width=16;record.Height=16;record.VelocityX=3f;record.VelocityY=-1.5f;record.Direction=1;record.SpriteDirection=1;record.Alpha=255;record.Ai[1]=5f;record.TimeLeft=600;
			RunAiContextCaseSeeded(tick,"style-2-968-wind",ref record,24680);
		}
		finally{Main.windPhysics=savedWindPhysics;Main.windSpeedCurrent=savedWindSpeed;Main.windPhysicsStrength=savedWindStrength;Main.player[0].velocity=savedPlayerVelocity;}
	}

	// P25-AI-003 phase A: fields written by the later blocks (B-D) are masked, named, and removed when D lands.
	// The RNG tail is not compared in this mode because the later blocks draw after phase A.
	private static bool _ai3PhaseA;
	// Phase A masks ai[1] because B1 is not ported yet. B1 writes ai[1] itself, so its cases compare it.
	private static bool _ai3MaskAi1=false;
	private static bool _ai3MaskMotion=false;private static bool _ai3MaskRotation=false;private static bool _ai3MaskLocalAi=false;private static bool _ai3MaskScale=false;private static bool _ai3MaskPlacement=false;private static int s301Dust;
	private static bool _ai3MaskSound=false;
	private static unsafe void MaskBytes(bool[] masked,byte* start,byte* field,int count){int offset=(int)(field-start);for(int i=0;i<count;i++)masked[offset+i]=true;}
	private static unsafe bool RecordEqualPhaseA3(ref NativeProjectileRecord a,ref NativeProjectileRecord b){
		fixed(NativeProjectileRecord* pa=&a)fixed(NativeProjectileRecord* pb=&b){
			byte* x=(byte*)pa;byte* y=(byte*)pb;int size=sizeof(NativeProjectileRecord);bool[] masked=new bool[size];
			if(_ai3MaskMotion){MaskBytes(masked,x,(byte*)&pa->VelocityX,4);MaskBytes(masked,x,(byte*)&pa->VelocityY,4);MaskBytes(masked,x,(byte*)&pa->Rotation,4);}
			if(_ai3MaskRotation)MaskBytes(masked,x,(byte*)&pa->Rotation,4);
			if(_ai3MaskSound)MaskBytes(masked,x,(byte*)&pa->SoundDelay,4);if(_ai3MaskAi1)MaskBytes(masked,x,(byte*)&pa->Ai[1],4);
			// Direction, sprite direction, position and ai[2] are compared in every phase. Masking them unconditionally hid writes from C2 (phaseblade direction), the 182 path (sprite direction) and the 301 link (position).
			if(_ai3MaskPlacement){MaskBytes(masked,x,(byte*)&pa->Direction,4);MaskBytes(masked,x,(byte*)&pa->SpriteDirection,4);MaskBytes(masked,x,(byte*)&pa->PositionX,4);MaskBytes(masked,x,(byte*)&pa->PositionY,4);MaskBytes(masked,x,(byte*)&pa->Ai[2],4);}
			// Scale (the ai[0]==0 block sets 1.75) and localAI (later blocks) are written only by B-D, never by phase A.
			if(_ai3MaskScale)MaskBytes(masked,x,(byte*)&pa->Scale,4);if(_ai3MaskLocalAi)MaskBytes(masked,x,(byte*)&pa->LocalAi[0],12);
			for(int i=0;i<size;i++)if(!masked[i]&&x[i]!=y[i])return false;
			return true;
		}
	}

	private static bool RecordEqual(ref NativeProjectileRecord a,ref NativeProjectileRecord b){fixed(NativeProjectileRecord* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileRecord);i++)if(bx[i]!=by[i])return false;}return true;}
	private static bool AuxEqual(ref NativeProjectileAux a,ref NativeProjectileAux b){fixed(NativeProjectileAux* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileAux);i++)if(bx[i]!=by[i])return false;}return true;}
	private static bool UpdateSnapshotEqual(ref NativeProjectileUpdateSnapshot a,ref NativeProjectileUpdateSnapshot b){fixed(NativeProjectileUpdateSnapshot* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileUpdateSnapshot);i++)if(bx[i]!=by[i])return false;}return true;}
	private static bool UpdatePlayerEqual(ref NativeProjectileUpdatePlayer a,ref NativeProjectileUpdatePlayer b){fixed(NativeProjectileUpdatePlayer* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileUpdatePlayer);i++)if(bx[i]!=by[i])return false;}return true;}
	private static int FirstRecordDifference(ref NativeProjectileRecord a,ref NativeProjectileRecord b){fixed(NativeProjectileRecord* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileRecord);i++)if(bx[i]!=by[i])return i;}return -1;}
	private static int FirstAuxDifference(ref NativeProjectileAux a,ref NativeProjectileAux b){fixed(NativeProjectileAux* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileAux);i++)if(bx[i]!=by[i])return i;}return -1;}
	private static byte B(bool v)=>v?(byte)1:(byte)0;
	private static int FloatBits(float value)=>*(int*)&value;
	private static float IntBitsToFloat(int bits)=>*(float*)&bits;
	private static bool V(byte v)=>v!=0;
	private static bool F(uint bits,int bit)=>(bits&(1u<<bit))!=0;
	private static ulong TextHash(string value){if(value==null)return 0;ulong h=1469598103934665603UL;for(int i=0;i<value.Length;i++){ushort c=value[i];h=(h^(byte)c)*1099511628211UL;h=(h^(byte)(c>>8))*1099511628211UL;}return h;}
	private static void Set(ref uint bits,int bit,bool value){if(value)bits|=1u<<bit;}
	/// P23-FINAL-C4: fixtures for services 1, 6, 7 and 11. The natural world has no pillars (all four shield statics are 0,
	/// with no pillar NPC), an inactive local player, and no active mount ability, so each fixture installs the state its service
	/// reads inside the laboratory's disposable arrays. Every value a fixture touches is restored before the sweep returns.
	private static void C4ServiceSweep(UnifiedRandom labRandom)
	{
		string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");
		foreach(int type in new[]{629,453,441,669})
		{
			bool selected=filter==null;if(filter!=null)foreach(string value in filter.Split(','))if(type==int.Parse(value)){selected=true;break;}if(!selected)continue;
			labRandom.SetSeed(99100+type);
			if(type==629)C4PillarFixtures(labRandom);
			else if(type==453||type==441)C4MountFixture(labRandom,type);
			else C4AreaBuffFixtures(labRandom);
		}
	}

	/// P23-FINAL-C5: explicit service-8 aim and service-9 slot-order fixtures. Both branches use disposable global state and
	/// restore it before returning, while LaboratoryGuard independently verifies the surrounding managed storage.
	private static void C5ServiceSweep(UnifiedRandom labRandom)
	{
		string filter=Environment.GetEnvironmentVariable("PROJECTILE_KILL_LAB_FILTER");bool run444=filter==null,run639=filter==null;
		if(filter!=null)foreach(string value in filter.Split(',')){int type=int.Parse(value);if(type==444)run444=true;if(type==639)run639=true;}
		int savedMyPlayer=Main.myPlayer,savedMouseX=Main.mouseX,savedMouseY=Main.mouseY,savedScreenHeight=Main.screenHeight,savedLoop=Main.ProjectileUpdateLoopIndex;Vector2 savedScreen=Main.screenPosition;Player owner=Main.player[0];float savedGravity=owner.gravDir;Projectile savedSlot0=Main.projectile[0];
		try
		{
			Main.myPlayer=0;Main.screenPosition=new Vector2(101.25f,202.5f);Main.mouseX=37;Main.mouseY=61;Main.screenHeight=720;
			if(run444)for(int variant=0;variant<2;variant++)
			{
				labRandom.SetSeed(99200+variant);owner.gravDir=variant==0?1f:-1f;
				Projectile p=new Projectile();p.SetDefaults(444);p.active=true;p.owner=0;p.whoAmI=793;p.position=new Vector2(320.25f,410.5f);p.timeLeft=94;p.damage=37;p.knockBack=2.25f;p.localAI[0]=1f;p.localAI[1]=variant==0?7.5f:11.25f;p.Kill();
				Console.WriteLine("[C5-FIXTURE] service8 gravity="+owner.gravDir+" mouse="+Main.mouseX+","+Main.mouseY);
			}
			if(run639)
			{
				Projectile occupied=new Projectile();occupied.active=true;occupied.whoAmI=0;Main.projectile[0]=occupied;
				for(int variant=0;variant<2;variant++)
				{
					labRandom.SetSeed(99210+variant);Main.ProjectileUpdateLoopIndex=variant==0?-1:0;
					Projectile p=new Projectile();p.SetDefaults(639);p.active=true;p.owner=0;p.whoAmI=794;p.position=new Vector2(420f,510f);p.timeLeft=94;p.damage=41;p.knockBack=3.5f;p.ai[0]=2.75f;p.ai[1]=-4.25f;p.localAI[0]=612.5f;p.localAI[1]=713.25f;p.Kill();
					Console.WriteLine("[C5-FIXTURE] service9 loop="+Main.ProjectileUpdateLoopIndex+" next="+Projectile.GetNextSlot());
				}
			}
		}
		finally
		{
			Main.projectile[0]=savedSlot0;owner.gravDir=savedGravity;Main.myPlayer=savedMyPlayer;Main.mouseX=savedMouseX;Main.mouseY=savedMouseY;Main.screenHeight=savedScreenHeight;Main.screenPosition=savedScreen;Main.ProjectileUpdateLoopIndex=savedLoop;
		}
	}

	/// Service 1: two pillar variants. Variant one decrements a non-zero solar shield (`ai[3]` is set); variant two decrements a
	/// zero vortex shield (no flag, the value stays zero).
	private static void C4PillarFixtures(UnifiedRandom labRandom)
	{
		int savedSolar=NPC.ShieldStrengthTowerSolar,savedVortex=NPC.ShieldStrengthTowerVortex;NPC savedA=Main.npc[3],savedB=Main.npc[4];
		try
		{
			NPC pillarA=new NPC();pillarA.whoAmI=3;pillarA.type=517;pillarA.active=true;pillarA.position=new Vector2(-20000f,-20000f);pillarA.width=20;pillarA.height=40;Main.npc[3]=pillarA;
			NPC pillarB=new NPC();pillarB.whoAmI=4;pillarB.type=422;pillarB.active=true;pillarB.position=new Vector2(-20000f,-20000f);pillarB.width=20;pillarB.height=40;Main.npc[4]=pillarB;
			for(int variant=0;variant<2;variant++)
			{
				NPC.ShieldStrengthTowerSolar=variant==0?5:savedSolar;NPC.ShieldStrengthTowerVortex=variant==1?0:savedVortex;
				labRandom.SetSeed(99110+variant);
				Projectile p=new Projectile();p.SetDefaults(629);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=790+variant;p.position=new Vector2(-20000f,-20000f);p.timeLeft=94;p.ai[0]=variant==0?3f:4f;
				p.Kill();
				Console.WriteLine("[C4-FIXTURE] pillar variant="+variant+" solar after kill="+NPC.ShieldStrengthTowerSolar+" vortex after kill="+NPC.ShieldStrengthTowerVortex);
			}
		}
		finally
		{
			NPC.ShieldStrengthTowerSolar=savedSolar;NPC.ShieldStrengthTowerVortex=savedVortex;Main.npc[3]=savedA;Main.npc[4]=savedB;
		}
	}

	/// Services 6 and 7: the owner's mount is replaced, for the duration of the fixture, by a disposable mount in the
	/// toggled-on ability state. Type 8 sets its ability flag from the toggle when the mounted player is not the local
	/// player, so the call changes only the disposable mount.
	private static void C4MountFixture(UnifiedRandom labRandom,int type)
	{
		const int ownerSlot=1;Player owner=Main.player[ownerSlot];Mount savedMount=owner.mount;int[] savedBuffType=(int[])owner.buffType.Clone(),savedBuffTime=(int[])owner.buffTime.Clone();
		try
		{
			labRandom.SetSeed(99120+type);
			Mount fresh=new Mount();owner.mount=fresh;fresh.SetMount(8,owner);fresh.UseAbility(owner,Vector2.Zero,true);
			Console.WriteLine("[C4-FIXTURE] mount type="+8+" abilityActive="+fresh.AbilityActive+" owner.whoAmI="+owner.whoAmI+" myPlayer="+Main.myPlayer);
			Projectile p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=ownerSlot;p.whoAmI=791;p.position=new Vector2(-20000f,-20000f);p.timeLeft=94;
			p.Kill();
		}
		finally
		{
			owner.mount=savedMount;Array.Copy(savedBuffType,owner.buffType,savedBuffType.Length);Array.Copy(savedBuffTime,owner.buffTime,savedBuffTime.Length);
		}
	}

	/// Service 11: a town-NPC variant (the NPC half, with the player inactive), and a local-player variant (the player half,
	/// with the local player set to player 0 for the fixture and restored afterwards).
	private static void C4AreaBuffFixtures(UnifiedRandom labRandom)
	{
		NPC savedTown=Main.npc[5];int savedMyPlayer=Main.myPlayer;Player player=Main.player[0];bool savedActive=player.active,savedDead=player.dead;Vector2 savedPosition=player.position;int savedWidth=player.width,savedHeight=player.height;
		try
		{
			labRandom.SetSeed(99130);
			NPC town=new NPC();town.whoAmI=5;town.type=22;town.townNPC=true;town.active=true;town.position=new Vector2(-20000f,-20000f);town.width=18;town.height=40;Main.npc[5]=town;
			Projectile p=new Projectile();p.SetDefaults(669);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=792;p.position=new Vector2(-20000f,-20000f);p.timeLeft=94;
			p.Kill();
			Main.npc[5]=savedTown;
			labRandom.SetSeed(99131);
			Main.myPlayer=0;player.active=true;player.dead=false;player.position=new Vector2(-20000f,-20000f);player.width=20;player.height=42;
			Projectile q=new Projectile();q.SetDefaults(669);q.active=true;q.owner=(Main.myPlayer+1)%256;q.whoAmI=793;q.position=new Vector2(-20000f,-20000f);q.timeLeft=94;
			q.Kill();
		}
		finally
		{
			Main.npc[5]=savedTown;Main.myPlayer=savedMyPlayer;player.active=savedActive;player.dead=savedDead;player.position=savedPosition;player.width=savedWidth;player.height=savedHeight;
		}
	}

	/// P23-FINAL-C4 probe: reads the real world before the laboratory swaps anything, so the services can be claimed reachable
	/// only on measured facts. Prints the pillar statics, the pillar NPCs, the town NPCs, and the player slots' mounts.
	private static void C4Probe()
	{
		int pillars=0,towns=0,activeNpcs=0;for(int i=0;i<Main.maxNPCs;i++){NPC npc=Main.npc[i];if(npc==null||!npc.active)continue;activeNpcs++;if(npc.type==517||npc.type==422||npc.type==507||npc.type==493)pillars++;if(npc.townNPC)towns++;}
		Console.WriteLine("[C4-PROBE] shieldSolar="+NPC.ShieldStrengthTowerSolar+" vortex="+NPC.ShieldStrengthTowerVortex+" nebula="+NPC.ShieldStrengthTowerNebula+" stardust="+NPC.ShieldStrengthTowerStardust+" max="+NPC.ShieldStrengthTowerMax);
		Console.WriteLine("[C4-PROBE] activeNpcs="+activeNpcs+" pillarNpcs="+pillars+" townNpcs="+towns+" maxNPCs="+Main.maxNPCs+" netMode="+Main.netMode+" myPlayer="+Main.myPlayer);
		for(int i=0;i<2;i++){Player player=Main.player[i];Console.WriteLine("[C4-PROBE] player="+i+" active="+player.active+" dead="+player.dead+" mountNull="+(player.mount==null)+" rect="+player.getRect());}
	}

	/// LaboratoryGuard reports a leaked storage through the same failure path as a Kill mismatch.
	internal static void LaboratoryFail(string detail){Fail(-1,detail);}
	internal static int[] LabSlotGenerations(){return (int[])GenerationsField.GetValue(null);}
	internal static int[,] LabKeyToIndex(){return (int[,])KeyMapField.GetValue(null);}

	// Named, expected-fail laboratory cases. A divergence in one of these is reported as EXPECTED-FAIL with its
	// detail and counted separately; it is never removed from the laboratory. Each entry is explained in plans/48.
	// Registered expected failures. A run passes only if exactly these cases fail: an expected case that passes fails the run.
	private static readonly System.Collections.Generic.HashSet<string> ExpectedFailures=new System.Collections.Generic.HashSet<string>{"style-3-b3-182-stale-snapshot-control"};
	private static readonly System.Collections.Generic.HashSet<string> ExpectedFailuresSeen=new System.Collections.Generic.HashSet<string>();
	private static bool _expectedSetArmed;
	private static long _expectedFailures;
	private static void FailCase(string name,long tick,string detail){if(_aiKillSweepActive&&!detail.StartsWith("AI kill checkpoint")){_aiKillSweepDivergences++;_aiKillSweepDivergentStyles.Add(_aiKillSweepStyle);if(_aiKillSweepPrintedType!=_aiKillSweepType){_aiKillSweepPrintedType=_aiKillSweepType;_aiKillSweepDivergentTypes++;Console.Error.WriteLine("[PROJECTILE] SWEEP-DIVERGENCE style="+_aiKillSweepStyle+" "+detail);}return;}if(ExpectedFailures.Contains(name)){_expectedFailures++;ExpectedFailuresSeen.Add(name);Console.Error.WriteLine("[PROJECTILE] EXPECTED-FAIL "+name+" tick "+tick+" "+detail);return;}Fail(tick,detail);}
	private static void Fail(long tick,string detail){_mismatches++;string message="tick "+tick+" "+detail;if(_first==null){_first=message;Console.Error.WriteLine("[PROJECTILE] MISMATCH "+message);}else if(Environment.GetEnvironmentVariable("PROJECTILE_AI_ONLY")=="1")Console.Error.WriteLine("[PROJECTILE] MISMATCH "+message);}
	internal static long DemoKillCalls=>_killCalls;
	internal static long DemoUnsupportedKills=>_killUnsupported;
	internal static long DemoMismatches=>_mismatches;
	internal static long DemoSpawnCalls=>_spawnCalls;
	internal static long DemoSchedulerAuthoritativeCalls=>_schedulerAuthoritativeCalls;
	internal static void DemoBeginStorage(out int[] savedGenerations,out int[,] savedKeys)
	{
		Ensure();int[] generations=(int[])GenerationsField.GetValue(null);int[,] keys=(int[,])KeyMapField.GetValue(null);
		savedGenerations=(int[])generations.Clone();savedKeys=(int[,])keys.Clone();Array.Clear(generations,0,generations.Length);Array.Clear(keys,0,keys.Length);SyncFromManaged(-1,"ProjectileDemo begin");
	}
	internal static void DemoRestoreStorage(int[] savedGenerations,int[,] savedKeys)
	{
		int[] generations=(int[])GenerationsField.GetValue(null);int[,] keys=(int[,])KeyMapField.GetValue(null);Array.Copy(savedGenerations,generations,savedGenerations.Length);Array.Copy(savedKeys,keys,savedKeys.Length);SyncFromManaged(-1,"ProjectileDemo restore");
	}
	internal static void ReportUpdate(){if(On)Console.WriteLine("[PROJECTILE-UPDATE] iterationCalls="+_updateIterationCalls+" visits="+(_updateIterationCalls*ActiveSlots)+" planCalls="+_updatePlanCalls+" plannedSteps="+_updatePlannedSteps+" earlyReturns="+_updateEarlyReturns+" delayedSteps="+_updateDelayedSteps+" targetedCalls="+_updatePlanTargetedCalls+" targetedSteps="+_updateTargetedPlannedSteps+" targetedEarlyReturns="+_updateTargetedEarlyReturns+" targetedDelayedSteps="+_updateTargetedDelayedSteps+" lifetimeCalls="+_updateLifetimeCalls+" lifetimeKillRequests="+_updateLifetimeKillRequests+" lifetimeTimeKills="+_updateLifetimeTimeKills+" lifetimePenetrationKills="+_updateLifetimePenetrationKills+" lifetimeInactive="+_updateLifetimeInactive+" lifetimeLocal="+_updateLifetimeLocal+" lifetimeNonlocal="+_updateLifetimeNonlocal+" trailCalls="+_updateTrailCalls+" trailModes=0x"+_updateTrailModes.ToString("X")+" trailPresentationCommands="+_updateTrailPresentationCommands+" liquidCalls="+_updateLiquidCalls+" liquidContacts=0x"+_updateLiquidContacts.ToString("X")+" liquidCommands="+_updateLiquidCommands+" liquidCommandKinds=0x"+_updateLiquidCommandKinds.ToString("X")+" commonCalls="+_updateCommonCalls+" commonPhases=0x"+_updateCommonPhases.ToString("X")+" commonCommands="+_updateCommonCommands+" commonCommandKinds=0x"+_updateCommonCommandKinds.ToString("X")+" movementSetupCalls="+_movementSetupCalls+" movementFallRules=0x"+_movementFallRules.ToString("X")+" movementDimensionRules=0x"+_movementDimensionRules.ToString("X")+" movementPlateRules=0x"+_movementPlateRules.ToString("X")+" movementCoreCalls="+_movementCoreCalls+" movementCoreFamilies=0x"+_movementCoreFamilies.ToString("X")+" movementCoreCollisions="+_movementCoreCollisions+" movementCoreSegments="+_movementCoreSegments+" collisionResponseCalls="+_collisionResponseCalls+" collisionResponseFamilies=0x"+_collisionResponseFamilies.ToString("X")+" collisionResponseCommands="+_collisionResponseCommands+" collisionResponseCommandKinds=0x"+_collisionResponseCommandKinds.ToString("X")+" collisionResponseD3Calls="+_collisionResponseD3Calls+" collisionResponseD3Families=0x"+_collisionResponseD3Families.ToString("X")+" collisionResponseD3Commands="+_collisionResponseD3Commands+" networkCalls="+_networkCalls+" networkRules=0x"+_networkRules.ToString("X")+" networkCommands="+_networkCommands+" schedulerCalls="+_schedulerCalls+" schedulerCommands="+_schedulerCommands+" schedulerCommandKinds=0x"+_schedulerCommandKinds.ToString("X")+" schedulerFatalProofs="+_schedulerFatalProofs+" authoritative="+_schedulerAuthoritativeCalls+" aiPureCalls="+_aiPureCalls+" aiPureStyles=0x"+_aiPureStyles.ToString("X")+" aiSimpleCalls="+_aiSimpleCalls+" aiSimpleStyles=0x"+_aiSimpleStyles.ToString("X")+" aiContextCalls="+_aiContextCalls);}
	internal static void ReportUpdateCompletion(){if(On)Console.WriteLine("[PROJECTILE-UPDATE-COMPLETION] finalPositionCalls="+_finalPositionCalls+" finalPositionRules=0x"+_finalPositionRules.ToString("X")+" finalSlopeCalls="+_finalSlopeCalls+" collisionEffectsCalls="+_collisionEffectsCalls+" collisionEffectRules=0x"+_collisionEffectRules.ToString("X")+" collisionEffectCandidates="+_collisionEffectCandidates);}
	private static void ReportCriterion(){if(!On)return;if(!_expectedSetArmed){Console.WriteLine("[PROJECTILE-CRITERION] not-armed (expected-fail set not exercised in this run)");return;}bool matched=ExpectedFailures.SetEquals(ExpectedFailuresSeen);bool pass=_mismatches==0&&matched;Console.WriteLine("[PROJECTILE-CRITERION] unexpected="+_mismatches+" expected_registered="+ExpectedFailures.Count+" expected_seen="+ExpectedFailuresSeen.Count+" expected_set_matched="+(matched?"true":"false")+" result="+(pass?"PASS":"FAIL"));}
	internal static void Report(){ReportCriterion();if(On)Console.WriteLine("[PROJECTILE] snapshot ticks="+_ticks+" slots="+_slots+" defaults="+_defaultCalls+" finalize="+_finalizeCalls+" transform="+_transformCalls+" spawn="+_spawnCalls+" modifierCommands="+_modifierCommands+" kill="+_killCalls+" searchKills="+_searchKills+" killUnsupported="+_killUnsupported+" killPlayerBuffCommands="+_killPlayerBuffCommands+" killAchievementCommands="+_killAchievementCommands+" killWorldSpreadCommands="+_killWorldSpreadCommands+" killLiquidRingCommands="+_killLiquidRingCommands+" killScarabDigCommands="+_killScarabDigCommands+" killAcornProbeCommands="+_killAcornProbeCommands+" killAcornApplyCommands="+_killAcornApplyCommands+" killSpiderCommands="+_killSpiderCommands+" killBeamCommands="+_killBeamCommands+" killBrokenMirrorCommands="+_killBrokenMirrorCommands+" killRngDiscardCommands="+_killRngDiscardCommands+" killExplodeTileCommands="+_killExplodeTileCommands+" killWiringCommands="+_killWiringCommands+" killChildCommands="+_killChildCommands+" killRandomSpawnCommands="+_killRandomSpawnCommands+" killRandomGroupCommands="+_killRandomGroupCommands+" killKeyedChildCommands="+_killKeyedChildCommands+" killNebulaGroupCommands="+_killNebulaGroupCommands+" killRainbowSlimeCommands="+_killRainbowSlimeCommands+" killRainbowNpcColorCommands="+_killRainbowNpcColorCommands+" killRainbowDustCommands="+_killRainbowDustCommands+" killAi147ExplosionCommands="+_killAi147ExplosionCommands+" killType510BurstCommands="+_killType510BurstCommands+" killWorldRandomizationCommands="+_killWorldRandomizationCommands+" killType385SpawnCommands="+_killType385SpawnCommands+" killProjectileNetUpdateCommands="+_killProjectileNetUpdateCommands+" killLegacyChildGroupCommands="+_killLegacyChildGroupCommands+" killType99ItemDropCommands="+_killType99ItemDropCommands+" killType1053PlaceLavaCommands="+_killType1053PlaceLavaCommands+" killGeodeDropCommands="+_killGeodeDropCommands+" killType1078RandomItemCommands="+_killType1078RandomItemCommands+" killType655SpawnCommands="+_killType655SpawnCommands+" bombPrepare="+_bombPrepareCalls+" lifecycle oldest="+_oldestCalls+" lookup="+_lookupCalls+" allocate="+_allocateCalls+" setup="+_setupCalls+" clear="+_clearCalls+" mismatches="+_mismatches+(_first==null?"":" first=\""+_first+"\""));}
	internal static void ReportType723(){if(On)Console.WriteLine("[PROJECTILE] killType723ItemDropCommands="+_killType723ItemDropCommands+" killLegacyMagic91SpawnCommands="+_killLegacyMagic91SpawnCommands+" killType80KillTileCommands="+_killType80KillTileCommands+" killStaticImmunityResetCommands="+_killStaticImmunityResetCommands+" killReturnedItemCommands="+_killReturnedItemCommands+" killComplexLegacySpawnCommands="+_killComplexLegacySpawnCommands+" killAreaBuffCommands="+_killAreaBuffCommands+" killWorldConvertCommands="+_killWorldConvertCommands+" killSpawnWebCommands="+_killSpawnWebCommands+" killLightningPrepareCommands="+_killLightningPrepareCommands+" killLightningClearCommands="+_killLightningClearCommands+" killLightningTreeCommands="+_killLightningTreeCommands+" killK23ServiceCommands="+_killK23ServiceCommands+" killK23RngCommands="+_killK23RngCommands+" killK23ExactSpawnCommands="+_killK23ExactSpawnCommands+" killK23Service3Calls="+_killK23Service3Calls+" killK23Service3TargetedCalls="+_killK23Service3TargetedCalls+" killK23Service3ShuffleCommands="+_killK23Service3ShuffleCommands+" killSeraphCommands="+_killSeraphCommands+" killBobberCommands="+_killBobberCommands+" killCrackedPresentationCommands="+_killCrackedPresentationCommands+" killCrackedProbeCommands="+_killCrackedProbeCommands+" killCrackedTileCommands="+_killCrackedTileCommands+" killFallingProbeCommands="+_killFallingProbeCommands+" killFallingPlaceCommands="+_killFallingPlaceCommands+" killFallingSlopeCommands="+_killFallingSlopeCommands+" killFallingNetworkCommands="+_killFallingNetworkCommands+" killFallingDropCommands="+_killFallingDropCommands+" killHelperItemReturnCommands="+_killHelperItemReturnCommands+" censusDamageCovered="+_censusDamageCovered+" censusDamageUncovered="+_censusDamageUncovered+" aiKillCheckpoints="+_aiKillCheckpoints+" aiKillCheckpointStyles="+string.Join(",",_aiKillCheckpointStyles)+" killK23Service5Calls="+_killK23Service5Calls+" killK23Service10Calls="+_killK23Service10Calls+" killK23MutationCommands="+_killK23MutationCommands+" killK23FieldCommands="+_killK23FieldCommands+" killK23SoundCommands="+_killK23SoundCommands+" killK23IndexedSpawnCommands="+_killK23IndexedSpawnCommands+" killC4Service1Calls="+_killC4Service1Calls+" killC4Service6Calls="+_killC4Service6Calls+" killC4Service7Calls="+_killC4Service7Calls+" killC4Service11Calls="+_killC4Service11Calls+" killC4PillarCommands="+_killC4PillarCommands+" killC4MountAbilityCommands="+_killC4MountAbilityCommands+" killC4MountStopCommands="+_killC4MountStopCommands+" killC4NpcBuffCommands="+_killC4NpcBuffCommands+" killC5Service8Calls="+_killC5Service8Calls+" killC5Service9Calls="+_killC5Service9Calls+" killC5ExactSpawnAiCommands="+_killC5ExactSpawnAiCommands);}
}
