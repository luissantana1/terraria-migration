using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.DataStructures;
using Terraria.Utilities;
using Terraria.ID;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.UI;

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
	[StructLayout(LayoutKind.Sequential,Pack=1)] internal struct NativeProjectileKillContext { internal int MyPlayer,NetMode;internal byte DontCancelChannel,LocalPlayerActive,LocalPlayerDead,LocalPlayerCreativeGodMode,GetGoodWorld,RocketsSkipDamageForPlayers;internal float LocalPlayerCenterX,LocalPlayerCenterY,OwnerPlayerCenterX,OwnerPlayerCenterY;internal byte OwnerPlayerValid,OwnerSetApprenticeT3,LocalPlayerRectValid;internal int LocalPlayerRectX,LocalPlayerRectY,LocalPlayerRectWidth,LocalPlayerRectHeight,WireToolMode;internal byte ExpertMode,ProjectileIsPet;internal uint GameUpdateCount;internal int Type80TileX,Type80TileY;internal byte Type80TilePresent,Type80TileActive,Type80TileIs127,OwnerMountAbilityActive;internal int ItemIdCount;internal byte RemixWorld;internal IntPtr RainbowNpcs;internal int RainbowNpcCount;internal IntPtr K23TargetNpcs;internal int K23TargetNpcCount;internal IntPtr K23TargetProjectiles;internal int K23TargetProjectileCount;internal NativeK23ShieldRecord K23Shield;internal NativeK23LocalPlayerRecord K23LocalPlayer;internal IntPtr K23TownNpcs;internal int K23TownNpcCount;internal int MaxTilesX,MaxTilesY;internal byte LetProjectilesAimAtTargetDummies; }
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
	private static NativeProjectileRecord[] _records,_roundRecords;
	private static NativeProjectileAux[] _aux,_roundAux;
	private static int[] _generations,_roundGenerations,_keys,_roundKeys;
	private static uint[] _staticImmunity,_roundStaticImmunity;
	private static int _mode=-1;
	private static long _searchKills;private static long _ticks,_slots,_mismatches,_oldestCalls,_lookupCalls,_allocateCalls,_setupCalls,_clearCalls,_defaultCalls,_finalizeCalls,_transformCalls,_spawnCalls,_modifierCommands,_killCalls,_killUnsupported,_killPlayerBuffCommands,_killAchievementCommands,_killWorldSpreadCommands,_killLiquidRingCommands,_killScarabDigCommands,_killAcornProbeCommands,_killAcornApplyCommands,_killSpiderCommands,_killBeamCommands,_killBrokenMirrorCommands,_killRngDiscardCommands,_killExplodeTileCommands,_killWiringCommands,_killChildCommands,_killRandomSpawnCommands,_killRandomGroupCommands,_killKeyedChildCommands,_killNebulaGroupCommands,_killRainbowSlimeCommands,_killRainbowNpcColorCommands,_killRainbowDustCommands,_killAi147ExplosionCommands,_killType510BurstCommands,_killWorldRandomizationCommands,_killType385SpawnCommands,_killProjectileNetUpdateCommands,_killLegacyChildGroupCommands,_killType99ItemDropCommands,_killType1053PlaceLavaCommands,_killGeodeDropCommands,_killType1078RandomItemCommands,_killType655SpawnCommands,_killType723ItemDropCommands,_killLegacyMagic91SpawnCommands,_killType80KillTileCommands,_killStaticImmunityResetCommands,_killReturnedItemCommands,_killComplexLegacySpawnCommands,_killAreaBuffCommands,_killWorldConvertCommands,_killSpawnWebCommands,_killLightningPrepareCommands,_killLightningClearCommands,_killLightningTreeCommands,_killK23ServiceCommands,_killK23RngCommands,_killK23ExactSpawnCommands,_killK23Service5Calls,_killK23Service10Calls,_killC4Service1Calls,_killC4Service6Calls,_killC4Service7Calls,_killC4Service11Calls,_killC4PillarCommands,_killC4MountAbilityCommands,_killC4MountStopCommands,_killC4NpcBuffCommands,_killK23MutationCommands,_killK23FieldCommands,_killK23SoundCommands,_killK23IndexedSpawnCommands,_killK23Service3Calls,_killK23Service3TargetedCalls,_killK23Service3ShuffleCommands,_killSeraphCommands,_killBobberCommands,_killCrackedPresentationCommands,_killCrackedProbeCommands,_killCrackedTileCommands,_killFallingProbeCommands,_killFallingPlaceCommands,_killFallingSlopeCommands,_killFallingNetworkCommands,_killFallingDropCommands,_killHelperItemReturnCommands,_bombPrepareCalls;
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
	private struct LightningPrepareTapeEntry { internal int Type,Owner,TreeTop;internal float Seed;internal NativeProjectileRecord Record;internal NativeProjectileAux Aux; }
	private struct LightningTreeTapeEntry { internal int Damage,Owner;internal float X,Y; }
	private struct K23ServiceTapeEntry { internal int Service,Argument; }
	private struct K23RngTapeEntry { internal int Min,Max,Value; }
	private struct K23ExactSpawnTapeEntry { internal int Type,Damage,Owner,Index;internal float X,Y,VelocityX,VelocityY,KnockBack; }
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
	private sealed class KillTape { internal readonly List<NativeProjectileRecord> DamageRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileAux> DamageAux=new List<NativeProjectileAux>();internal readonly List<NativeProjectileRecord> SelfHurtRecords=new List<NativeProjectileRecord>();internal readonly List<NativeProjectileAux> SelfHurtAux=new List<NativeProjectileAux>();internal readonly List<PlayerBuffTapeEntry> PlayerBuffs=new List<PlayerBuffTapeEntry>();internal readonly List<int> Achievements=new List<int>();internal readonly List<WorldSpreadTapeEntry> WorldSpreads=new List<WorldSpreadTapeEntry>();internal readonly List<WiringTapeEntry> Wirings=new List<WiringTapeEntry>();internal readonly List<KillChildrenTapeEntry> KillChildren=new List<KillChildrenTapeEntry>();internal readonly List<RandomSpawnTapeEntry> RandomSpawns=new List<RandomSpawnTapeEntry>();internal readonly List<RandomCloudTapeEntry> RandomClouds=new List<RandomCloudTapeEntry>();internal readonly List<KeyedChildTapeEntry> KeyedChildren=new List<KeyedChildTapeEntry>();internal readonly List<NebulaSpawnTapeEntry> NebulaSpawns=new List<NebulaSpawnTapeEntry>();internal readonly List<RainbowSlimeTapeEntry> RainbowSlimes=new List<RainbowSlimeTapeEntry>();internal readonly List<RainbowNpcColorTapeEntry> RainbowNpcColors=new List<RainbowNpcColorTapeEntry>();internal readonly List<Ai147ExplosionTapeEntry> Ai147Explosions=new List<Ai147ExplosionTapeEntry>();internal readonly List<Type510BurstTapeEntry> Type510Bursts=new List<Type510BurstTapeEntry>();internal readonly List<WorldRandomizationTapeEntry> WorldRandomizations=new List<WorldRandomizationTapeEntry>();internal readonly List<Type385SpawnTapeEntry> Type385Spawns=new List<Type385SpawnTapeEntry>();internal readonly List<int> ProjectileNetUpdates=new List<int>();internal readonly List<LegacyChildGroupTapeEntry> LegacyChildGroups=new List<LegacyChildGroupTapeEntry>();internal readonly List<Type99ItemDropTapeEntry> Type99ItemDrops=new List<Type99ItemDropTapeEntry>();internal readonly List<Type1053LavaTapeEntry> Type1053Lava=new List<Type1053LavaTapeEntry>();internal readonly List<GeodeDropTapeEntry> GeodeDrops=new List<GeodeDropTapeEntry>();internal readonly List<Type1078RandomItemTapeEntry> Type1078RandomItems=new List<Type1078RandomItemTapeEntry>();internal readonly List<Type655SpawnTapeEntry> Type655Spawns=new List<Type655SpawnTapeEntry>();internal readonly List<Type723ItemDropTapeEntry> Type723ItemDrops=new List<Type723ItemDropTapeEntry>();internal readonly List<LegacyMagic91SpawnTapeEntry> LegacyMagic91Spawns=new List<LegacyMagic91SpawnTapeEntry>();internal readonly List<long> StaticImmunityResets=new List<long>();internal readonly List<ReturnedItemTapeEntry> ReturnedItems=new List<ReturnedItemTapeEntry>();internal readonly List<ComplexLegacySpawnTapeEntry> ComplexLegacySpawns=new List<ComplexLegacySpawnTapeEntry>();internal readonly List<AreaBuffTapeEntry> AreaBuffs=new List<AreaBuffTapeEntry>();internal readonly List<WorldConvertTapeEntry> WorldConverts=new List<WorldConvertTapeEntry>();internal readonly List<SpawnWebsTapeEntry> SpawnWebs=new List<SpawnWebsTapeEntry>();internal readonly List<LightningPrepareTapeEntry> LightningPrepares=new List<LightningPrepareTapeEntry>();internal readonly List<int> LightningClears=new List<int>();internal readonly List<LightningTreeTapeEntry> LightningTrees=new List<LightningTreeTapeEntry>();internal readonly List<K23ServiceTapeEntry> K23Services=new List<K23ServiceTapeEntry>();internal readonly List<K23RngTapeEntry> K23Rng=new List<K23RngTapeEntry>();internal readonly List<K23ExactSpawnTapeEntry> K23ExactSpawns=new List<K23ExactSpawnTapeEntry>();internal readonly List<K23MutationTapeEntry> K23Mutations=new List<K23MutationTapeEntry>();internal readonly List<K23FieldTapeEntry> K23Fields=new List<K23FieldTapeEntry>();internal readonly List<K23SoundTapeEntry> K23Sounds=new List<K23SoundTapeEntry>();internal readonly List<K23PillarTapeEntry> K23Pillars=new List<K23PillarTapeEntry>();internal readonly List<K23MountTapeEntry> K23Mounts=new List<K23MountTapeEntry>();internal readonly List<K23NpcBuffTapeEntry> K23NpcBuffs=new List<K23NpcBuffTapeEntry>();internal readonly List<SeraphTapeEntry> SeraphDeaths=new List<SeraphTapeEntry>();internal readonly List<BobberTapeEntry> BobberRewards=new List<BobberTapeEntry>();internal readonly List<CrackedPresentationTapeEntry> CrackedPresentations=new List<CrackedPresentationTapeEntry>();internal readonly List<CrackedProbeTapeEntry> CrackedProbes=new List<CrackedProbeTapeEntry>();internal readonly List<CrackedTileTapeEntry> CrackedTiles=new List<CrackedTileTapeEntry>();internal readonly List<FallingProbeTapeEntry> FallingProbes=new List<FallingProbeTapeEntry>();internal readonly List<FallingPlaceTapeEntry> FallingPlaces=new List<FallingPlaceTapeEntry>();internal readonly List<FallingSlopeTapeEntry> FallingSlopes=new List<FallingSlopeTapeEntry>();internal readonly List<FallingNetworkTapeEntry> FallingNetworks=new List<FallingNetworkTapeEntry>();internal readonly List<FallingDropTapeEntry> FallingDrops=new List<FallingDropTapeEntry>();internal readonly List<HelperItemReturnTapeEntry> HelperItemReturns=new List<HelperItemReturnTapeEntry>();internal int DamageCursor,SelfHurtCursor,PlayerBuffCursor,AchievementCursor,WorldSpreadCursor,WiringCursor,KillChildrenCursor,RandomSpawnCursor,RandomCloudCursor,KeyedChildCursor,NebulaSpawnCursor,RainbowSlimeCursor,RainbowNpcColorCursor,Ai147ExplosionCursor,Type510BurstCursor,WorldRandomizationCursor,Type385SpawnCursor,ProjectileNetUpdateCursor,LegacyChildGroupCursor,Type99ItemDropCursor,Type1053LavaCursor,GeodeDropCursor,Type1078RandomItemCursor,Type655SpawnCursor,Type723ItemDropCursor,LegacyMagic91SpawnCursor,StaticImmunityResetCursor,ReturnedItemCursor,ComplexLegacySpawnCursor,AreaBuffCursor,WorldConvertCursor,SpawnWebsCursor,LightningPrepareCursor,LightningClearCursor,LightningTreeCursor,K23ServiceCursor,K23RngCursor,K23ExactSpawnCursor,K23MutationCursor,K23FieldCursor,K23SoundCursor,K23PillarCursor,K23MountCursor,K23NpcBuffCursor,SeraphCursor,BobberCursor,CrackedPresentationCursor,CrackedProbeCursor,CrackedTileCursor,FallingProbeCursor,FallingPlaceCursor,FallingSlopeCursor,FallingNetworkCursor,FallingDropCursor,HelperItemReturnCursor; }
	[ThreadStatic] private static Stack<KillTape> _killTapeStack;
	[ThreadStatic] private static bool _killPresentationOnly;
	internal delegate int NewProjectileReference(IEntitySource source,float x,float y,float speedX,float speedY,int type,int damage,float knockBack,int owner,float ai0,float ai1,float ai2,NewProjectileModifier modifier);
	internal delegate bool TryLookupReference(ProjectileKey key,out Projectile projectile);
	internal delegate void KillReference();
	internal delegate void DamageReference();
	internal delegate void SelfHurtReference();

	internal static bool On { get { if(_mode<0)_mode=Environment.GetEnvironmentVariable("PROJECTILE_SHADOW")=="1"||Environment.GetEnvironmentVariable("PROJECTILE_LIVE")=="1"||Environment.GetEnvironmentVariable("RUST_LIVE")=="1"?1:0;return _mode!=0; } }
	internal static bool Live=>Environment.GetEnvironmentVariable("PROJECTILE_LIVE")=="1"||Environment.GetEnvironmentVariable("RUST_LIVE")=="1";

	private static void Ensure()
	{
		if(_records!=null)return;
		if(trs_projectile_layout(out int rs,out int ax)!=0||rs!=sizeof(NativeProjectileRecord)||ax!=sizeof(NativeProjectileAux))throw new InvalidOperationException("Projectile native layout mismatch: native="+rs+"/"+ax+" managed="+sizeof(NativeProjectileRecord)+"/"+sizeof(NativeProjectileAux));
		if(trs_projectile_kill_layout(out int kc,out int ks,out int kcmd,out int kr)!=0||kc!=sizeof(NativeProjectileKillContext)||ks!=sizeof(NativeProjectileKillState)||kcmd!=sizeof(NativeProjectileKillCommand)||kr!=sizeof(NativeProjectileKillResult))throw new InvalidOperationException("Projectile Kill native layout mismatch");
		_records=new NativeProjectileRecord[Slots];_roundRecords=new NativeProjectileRecord[Slots];
		_aux=new NativeProjectileAux[Slots];_roundAux=new NativeProjectileAux[Slots];
		_generations=new int[Slots];_roundGenerations=new int[Slots];
		_keys=new int[KeyRows*Slots];_roundKeys=new int[KeyRows*Slots];
		_staticImmunity=new uint[Projectile.perIDStaticNPCImmunity.Length];_roundStaticImmunity=new uint[_staticImmunity.Length];
	}

	private static NativeProjectileKillContext MakeKillContext(ref NativeProjectileRecord record)
	{
		NativeProjectileKillContext context=new NativeProjectileKillContext{MyPlayer=Main.myPlayer,NetMode=Main.netMode,DontCancelChannel=(byte)((record.Type>=0&&record.Type<ProjectileID.Count&&ProjectileID.Sets.DontCancelChannelOnKill[record.Type])?1:0),GetGoodWorld=B(Main.getGoodWorld),RocketsSkipDamageForPlayers=(byte)((record.Type>=0&&record.Type<ProjectileID.Count&&ProjectileID.Sets.RocketsSkipDamageForPlayers[record.Type])?1:0),WireToolMode=(int)WiresUI.Settings.ToolMode,ExpertMode=B(Main.expertMode),ProjectileIsPet=(byte)((record.Type>=0&&record.Type<Main.projPet.Length&&Main.projPet[record.Type])?1:0),GameUpdateCount=Main.GameUpdateCount,ItemIdCount=ItemID.Count,RemixWorld=B(Main.remixWorld),MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,LetProjectilesAimAtTargetDummies=B(Terraria.Testing.DebugOptions.LetProjectilesAimAtTargetDummies)};
		if(Main.netMode!=2&&Main.myPlayer>=0&&Main.myPlayer<Main.player.Length)
		{
			Player player=Main.player[Main.myPlayer];if(player!=null){context.LocalPlayerActive=(byte)(player.active?1:0);context.LocalPlayerDead=(byte)(player.dead?1:0);context.LocalPlayerCreativeGodMode=(byte)(player.creativeGodMode?1:0);context.LocalPlayerCenterX=player.Center.X;context.LocalPlayerCenterY=player.Center.Y;Rectangle rect=player.getRect();context.LocalPlayerRectValid=1;context.LocalPlayerRectX=rect.X;context.LocalPlayerRectY=rect.Y;context.LocalPlayerRectWidth=rect.Width;context.LocalPlayerRectHeight=rect.Height;}
		}
		if(record.Owner>=0&&record.Owner<Main.player.Length&&Main.player[record.Owner]!=null){context.OwnerPlayerValid=1;context.OwnerPlayerCenterX=Main.player[record.Owner].Center.X;context.OwnerPlayerCenterY=Main.player[record.Owner].Center.Y;context.OwnerSetApprenticeT3=(byte)(Main.player[record.Owner].setApprenticeT3?1:0);context.OwnerMountAbilityActive=(byte)(Main.player[record.Owner].mount.AbilityActive?1:0);}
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
		if(!On)return;Ensure();PackManaged();
		fixed(NativeProjectileRecord* r=_records)fixed(NativeProjectileAux* a=_aux)fixed(int* g=_generations)fixed(int* k=_keys)
			if(trs_projectile_import_all(r,a,g,k,Slots)!=0){Fail(tick,"import failed");return;}
		fixed(uint* s=_staticImmunity)if(trs_projectile_import_static_immunity(s,_staticImmunity.Length)!=0){Fail(tick,"static immunity import failed");return;}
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
		LifecycleChecks(tick);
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
			int savedNetModeForType=Main.netMode,savedMyPlayerForType=Main.myPlayer;NPC rainbowNpc=null;bool rainbowActive=false;int rainbowType=0,rainbowWidth=0,rainbowHeight=0;Vector2 rainbowPosition=default(Vector2);Color rainbowColor=default(Color);if(type==587){for(int i=Main.maxNPCs-1;i>=0;i--)if(!Main.npc[i].active){rainbowNpc=Main.npc[i];break;}if(rainbowNpc==null){Fail(-1,"Kill type=587 has no inactive NPC laboratory slot");continue;}rainbowActive=rainbowNpc.active;rainbowType=rainbowNpc.type;rainbowWidth=rainbowNpc.width;rainbowHeight=rainbowNpc.height;rainbowPosition=rainbowNpc.position;rainbowColor=rainbowNpc.color;rainbowNpc.active=true;rainbowNpc.type=1;rainbowNpc.width=16;rainbowNpc.height=16;rainbowNpc.position=p.position;p.ai[1]=0.625f;}if(type==1085){Main.netMode=1;Main.myPlayer=0;p.Center=badLuckPlayer.Center;}before=default;beforeAux=default;csharp=default;csharpAux=default;Pack(p,ref before,ref beforeAux);if(type==1054)Main.netMode=1;try{KillTargetNpc=rainbowNpc;KillTargetAlpha=-1;p.Kill();if(type==587&&(KillTargetAlpha>=0?KillTargetAlpha:rainbowNpc.color.A)!=100){Fail(-1,"Kill type=587 did not mutate the target NPC color");continue;}}finally{KillTargetNpc=null;KillTargetAlpha=-1;if(rainbowNpc!=null){rainbowNpc.active=rainbowActive;rainbowNpc.type=rainbowType;rainbowNpc.width=rainbowWidth;rainbowNpc.height=rainbowHeight;rainbowNpc.position=rainbowPosition;rainbowNpc.color=rainbowColor;}Main.netMode=savedNetModeForType;Main.myPlayer=savedMyPlayerForType;}Pack(p,ref csharp,ref csharpAux);
			status=trs_projectile_kill_begin(&before,&beforeAux,&context,out state,out command);_killCalls++;
			bool spreadBomb=type==910||type==911||(type>=784&&type<=792)||type==799||type==800||type==801||(type>=803&&type<=810)||(type>=903&&type<=906);bool bombType=type==28||type==37||type==516||type==519||type==30||type==397||type==517||type==588||type==681||type==29||type==470||type==637||type==1086||type==1087||type==779||type==783||type==862||type==863||type==164||type==108||type==1002||type==773||(type>=133&&type<=144)||type==303||type==338||type==339||type==340||type==341||type==930||type==1077||(type>=776&&type<=782)||(type>=793&&type<=798)||type==803||type==804||type==808||type==809||spreadBomb;ushort expected=(ushort)((type==6||type==7||type==8||type==10)?0:type==587?26:type==469?43:(type99Group||type==772)?1:rngDiscardType?19:(beamType||spawnType||childCleanupType||randomSpawnType||damageResizeType||largeDamageType||legacyChildType||type==644||type==651)?1:(type==1020&&Main.netMode!=2)?1:type==1020?8:(type==596||type==659||type==661||type==710||type==608||type==539||apprenticeType||bombType)?5:3);
			if(type==162)expected=5;
			if(type==79||type==16||type==34)expected=5;
			if(type==1078)expected=36;
			if(type==969)expected=8;
			if(type==1134)expected=0;
			if(before.Owner==context.MyPlayer&&context.DontCancelChannel==0)expected=1;
			if(status!=0||command.Kind!=expected){Fail(-1,"Kill type="+type+" begin status="+status+" command="+command.Kind+" expected="+expected);continue;}
			bool expectSpawn=spawnType,sawSpawn=command.Kind==4,expectBeam=beamType,sawBeam=command.Kind==17,expectDamage=type==79||type==16||type==34||type==162||type==240||type==283||type==286||type==514||type==1023||type==312||type==246||variantExplosionType||damageResizeType||largeDamageType||type==249||type==818||type==596||type==616||type==617||type==659||type==661||type==710||type==856||type==608||type==539||type==644||rngDiscardType||apprenticeType||bombType,sawDamage=command.Kind==5,expectBuff=type==676&&context.NetMode!=2&&context.LocalPlayerActive!=0&&context.LocalPlayerDead==0&&context.LocalPlayerCreativeGodMode==0,sawBuff=command.Kind==6,expectLegacy=legacyChildType,sawLegacy=command.Kind==32,expectComplex=type==306||type==469||type==183,sawComplex=command.Kind==43,expectArea=type==370||type==371||type==936,sawArea=command.Kind==44,expectConvert=type==69||type==70||type==621,sawConvert=command.Kind==45;NativeProjectileKillResult result=new NativeProjectileKillResult{Status=0};int commands=0;
			while(command.Kind!=0&&commands++<512)
			{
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
		}finally{if(LaboratoryGuard.Leak!="unisolated-tiles")for(int x=0;x<type1053TileSpan;x++)for(int y=0;y<type1053TileSpan;y++){Tile original=savedType1053TileRefs[x,y],snapshot=savedType1053TileValues[x,y];if(!object.ReferenceEquals(Main.tile[x,y],original))TileGridBridge.Assign(Main.tile,x,y,original);if(original!=null)original.CopyFrom(snapshot);}badLuckPlayer.setApprenticeT3=savedApprenticeT3;badLuckPlayer.brokenMirrorBadLuckTime=savedBadLuck;Main.myPlayer=savedMyPlayer;Main.rand=savedRandom;Main.NoPooling=savedNoPooling;Main.projectile=savedProjectiles;Main.dust=savedDust;Main.gore=savedGore;Main.item=savedItems;Main.npc=savedNpcs;Array.Copy(savedGenerations,generations,savedGenerations.Length);Array.Copy(savedKeys,keys,savedKeys.Length);SyncFromManaged(-1,"KillCommonSweep restore");UnifiedRandomBridge.EndUntracked();}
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
		if(!LaboratoryGuard.Active){KillRun(projectile,reference);return;}
		LaboratoryGuard.Run("Kill type="+projectile.type,()=>{KillRun(projectile,reference);if(KillTargetNpc!=null)KillTargetAlpha=KillTargetNpc.color.A;if(KillObservation!=null){KillObservedValue=KillObservation();KillObservedSet=true;}});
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
			if(command.Kind==65)_killK23ExactSpawnCommands++;if(command.Kind==77)_killC4PillarCommands++;if(command.Kind==78)_killC4MountAbilityCommands++;if(command.Kind==79)_killC4MountStopCommands++;if(command.Kind==80)_killC4NpcBuffCommands++;if(command.Kind==66)_killK23MutationCommands++;if(command.Kind==67||command.Kind==69)_killK23FieldCommands++;if(command.Kind==68)_killK23SoundCommands++;if(command.Kind==70)_killK23IndexedSpawnCommands++;
			NativeProjectileKillResult result;
			if(live){NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);result=ExecuteKillCommand(projectile,ref command);}
			else if(command.Kind==5)
			{
				if(tape==null||tape.DamageCursor>=tape.DamageRecords.Count){Fail(-1,"Kill damage tape exhausted type="+before.Type);return;}
				int i=tape.DamageCursor++;result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=tape.DamageRecords[i],Aux=tape.DamageAux[i]};
			}
			else if(command.Kind==6)
			{
				if(tape==null||tape.PlayerBuffCursor>=tape.PlayerBuffs.Count){Fail(-1,"Kill player-buff tape exhausted type="+before.Type);return;}PlayerBuffTapeEntry entry=tape.PlayerBuffs[tape.PlayerBuffCursor++];if(entry.Player!=command.Ints[0]||entry.Buff!=command.Ints[1]||entry.Time!=command.Ints[2]){Fail(-1,"Kill player-buff command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0};
			}
			else if(command.Kind==7)
			{
				if(tape==null||tape.SelfHurtCursor>=tape.SelfHurtRecords.Count){Fail(-1,"Kill self-hurt tape exhausted type="+before.Type);return;}int i=tape.SelfHurtCursor++;result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=tape.SelfHurtRecords[i],Aux=tape.SelfHurtAux[i]};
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
				if(tape==null||tape.LightningPrepareCursor>=tape.LightningPrepares.Count){Fail(-1,"Kill lightning-prepare tape exhausted type="+before.Type);return;}LightningPrepareTapeEntry entry=tape.LightningPrepares[tape.LightningPrepareCursor++];if(entry.Type!=command.Ints[0]||entry.Owner!=command.Ints[1]||entry.Seed!=command.Floats[0]){Fail(-1,"Kill lightning-prepare command mismatch type="+before.Type);return;}result=new NativeProjectileKillResult{Status=0,HasProjectileDelta=1,Record=entry.Record,Aux=entry.Aux};result.Ints[0]=entry.TreeTop;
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
		if(before.Type==629)_killC4Service1Calls++;if(before.Type==453)_killC4Service6Calls++;if(before.Type==441)_killC4Service7Calls++;if(before.Type==669)_killC4Service11Calls++;if(before.Type==709)_killK23Service5Calls++;if(before.Type==442)_killK23Service10Calls++;if(before.Type==483){_killK23Service3Calls++;_killK23Service3ShuffleCommands+=k23Service3ShuffleCommands;if(k23Service3ShuffleCommands>0)_killK23Service3TargetedCalls++;}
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
		if(live)Apply(projectile,ref rust,ref rustAux);
		else if(!RecordEqual(ref csharp,ref rust)||!AuxEqual(ref csharpAux,ref rustAux))Fail(-1,"Kill type="+before.Type+" recordByte="+FirstRecordDifference(ref csharp,ref rust)+" auxByte="+FirstAuxDifference(ref csharpAux,ref rustAux));
	}

	internal static void ReferenceDamage(Projectile projectile,DamageReference reference)
	{
		if(_killPresentationOnly)return;
		reference();if(_killTapeStack==null||_killTapeStack.Count==0)return;KillTape tape=_killTapeStack.Peek();NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);tape.DamageRecords.Add(record);tape.DamageAux.Add(aux);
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
		reference();if(_killTapeStack==null||_killTapeStack.Count==0)return;KillTape tape=_killTapeStack.Peek();NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);tape.SelfHurtRecords.Add(record);tape.SelfHurtAux.Add(aux);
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

	private static int ReferenceK23ExactSpawn(Projectile projectile,float x,float y,float velocityX,float velocityY,int type,int damage,float knockBack,int owner)
	{
		int index=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),x,y,velocityX,velocityY,type,damage,knockBack,owner);if(_killTapeStack!=null&&_killTapeStack.Count!=0)_killTapeStack.Peek().K23ExactSpawns.Add(new K23ExactSpawnTapeEntry{Type=type,Damage=damage,Owner=owner,Index=index,X=x,Y=y,VelocityX=velocityX,VelocityY=velocityY,KnockBack=knockBack});return index;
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
		int treeTop=PrepareLightningDeath(projectile);if(_killTapeStack!=null&&_killTapeStack.Count!=0){NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);_killTapeStack.Peek().LightningPrepares.Add(new LightningPrepareTapeEntry{Type=projectile.type,Owner=projectile.owner,Seed=projectile.ai[2],TreeTop=treeTop,Record=record,Aux=aux});}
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
		reference();int status=trs_projectile_clear_all();_clearCalls++;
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
		}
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

	private static bool RecordEqual(ref NativeProjectileRecord a,ref NativeProjectileRecord b){fixed(NativeProjectileRecord* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileRecord);i++)if(bx[i]!=by[i])return false;}return true;}
	private static bool AuxEqual(ref NativeProjectileAux a,ref NativeProjectileAux b){fixed(NativeProjectileAux* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileAux);i++)if(bx[i]!=by[i])return false;}return true;}
	private static int FirstRecordDifference(ref NativeProjectileRecord a,ref NativeProjectileRecord b){fixed(NativeProjectileRecord* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileRecord);i++)if(bx[i]!=by[i])return i;}return -1;}
	private static int FirstAuxDifference(ref NativeProjectileAux a,ref NativeProjectileAux b){fixed(NativeProjectileAux* x=&a,y=&b){byte* bx=(byte*)x,by=(byte*)y;for(int i=0;i<sizeof(NativeProjectileAux);i++)if(bx[i]!=by[i])return i;}return -1;}
	private static byte B(bool v)=>v?(byte)1:(byte)0;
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
		Player owner=Main.player[0];Mount savedMount=owner.mount;int[] savedBuffType=(int[])owner.buffType.Clone(),savedBuffTime=(int[])owner.buffTime.Clone();
		try
		{
			labRandom.SetSeed(99120+type);
			Mount fresh=new Mount();owner.mount=fresh;fresh.SetMount(8,owner);fresh.UseAbility(owner,Vector2.Zero,true);
			Console.WriteLine("[C4-FIXTURE] mount type="+8+" abilityActive="+fresh.AbilityActive+" owner.whoAmI="+owner.whoAmI+" myPlayer="+Main.myPlayer);
			Projectile p=new Projectile();p.SetDefaults(type);p.active=true;p.owner=(Main.myPlayer+1)%256;p.whoAmI=791;p.position=new Vector2(-20000f,-20000f);p.timeLeft=94;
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

	private static void Fail(long tick,string detail){_mismatches++;if(_first==null){_first="tick "+tick+" "+detail;Console.Error.WriteLine("[PROJECTILE] MISMATCH "+_first);}}
	internal static long DemoKillCalls=>_killCalls;
	internal static long DemoUnsupportedKills=>_killUnsupported;
	internal static long DemoMismatches=>_mismatches;
	internal static long DemoSpawnCalls=>_spawnCalls;
	internal static void DemoBeginStorage(out int[] savedGenerations,out int[,] savedKeys)
	{
		Ensure();int[] generations=(int[])GenerationsField.GetValue(null);int[,] keys=(int[,])KeyMapField.GetValue(null);
		savedGenerations=(int[])generations.Clone();savedKeys=(int[,])keys.Clone();Array.Clear(generations,0,generations.Length);Array.Clear(keys,0,keys.Length);SyncFromManaged(-1,"ProjectileDemo begin");
	}
	internal static void DemoRestoreStorage(int[] savedGenerations,int[,] savedKeys)
	{
		int[] generations=(int[])GenerationsField.GetValue(null);int[,] keys=(int[,])KeyMapField.GetValue(null);Array.Copy(savedGenerations,generations,savedGenerations.Length);Array.Copy(savedKeys,keys,savedKeys.Length);SyncFromManaged(-1,"ProjectileDemo restore");
	}
	internal static void Report(){if(On)Console.WriteLine("[PROJECTILE] snapshot ticks="+_ticks+" slots="+_slots+" defaults="+_defaultCalls+" finalize="+_finalizeCalls+" transform="+_transformCalls+" spawn="+_spawnCalls+" modifierCommands="+_modifierCommands+" kill="+_killCalls+" searchKills="+_searchKills+" killUnsupported="+_killUnsupported+" killPlayerBuffCommands="+_killPlayerBuffCommands+" killAchievementCommands="+_killAchievementCommands+" killWorldSpreadCommands="+_killWorldSpreadCommands+" killLiquidRingCommands="+_killLiquidRingCommands+" killScarabDigCommands="+_killScarabDigCommands+" killAcornProbeCommands="+_killAcornProbeCommands+" killAcornApplyCommands="+_killAcornApplyCommands+" killSpiderCommands="+_killSpiderCommands+" killBeamCommands="+_killBeamCommands+" killBrokenMirrorCommands="+_killBrokenMirrorCommands+" killRngDiscardCommands="+_killRngDiscardCommands+" killExplodeTileCommands="+_killExplodeTileCommands+" killWiringCommands="+_killWiringCommands+" killChildCommands="+_killChildCommands+" killRandomSpawnCommands="+_killRandomSpawnCommands+" killRandomGroupCommands="+_killRandomGroupCommands+" killKeyedChildCommands="+_killKeyedChildCommands+" killNebulaGroupCommands="+_killNebulaGroupCommands+" killRainbowSlimeCommands="+_killRainbowSlimeCommands+" killRainbowNpcColorCommands="+_killRainbowNpcColorCommands+" killRainbowDustCommands="+_killRainbowDustCommands+" killAi147ExplosionCommands="+_killAi147ExplosionCommands+" killType510BurstCommands="+_killType510BurstCommands+" killWorldRandomizationCommands="+_killWorldRandomizationCommands+" killType385SpawnCommands="+_killType385SpawnCommands+" killProjectileNetUpdateCommands="+_killProjectileNetUpdateCommands+" killLegacyChildGroupCommands="+_killLegacyChildGroupCommands+" killType99ItemDropCommands="+_killType99ItemDropCommands+" killType1053PlaceLavaCommands="+_killType1053PlaceLavaCommands+" killGeodeDropCommands="+_killGeodeDropCommands+" killType1078RandomItemCommands="+_killType1078RandomItemCommands+" killType655SpawnCommands="+_killType655SpawnCommands+" bombPrepare="+_bombPrepareCalls+" lifecycle oldest="+_oldestCalls+" lookup="+_lookupCalls+" allocate="+_allocateCalls+" setup="+_setupCalls+" clear="+_clearCalls+" mismatches="+_mismatches+(_first==null?"":" first=\""+_first+"\""));}
	internal static void ReportType723(){if(On)Console.WriteLine("[PROJECTILE] killType723ItemDropCommands="+_killType723ItemDropCommands+" killLegacyMagic91SpawnCommands="+_killLegacyMagic91SpawnCommands+" killType80KillTileCommands="+_killType80KillTileCommands+" killStaticImmunityResetCommands="+_killStaticImmunityResetCommands+" killReturnedItemCommands="+_killReturnedItemCommands+" killComplexLegacySpawnCommands="+_killComplexLegacySpawnCommands+" killAreaBuffCommands="+_killAreaBuffCommands+" killWorldConvertCommands="+_killWorldConvertCommands+" killSpawnWebCommands="+_killSpawnWebCommands+" killLightningPrepareCommands="+_killLightningPrepareCommands+" killLightningClearCommands="+_killLightningClearCommands+" killLightningTreeCommands="+_killLightningTreeCommands+" killK23ServiceCommands="+_killK23ServiceCommands+" killK23RngCommands="+_killK23RngCommands+" killK23ExactSpawnCommands="+_killK23ExactSpawnCommands+" killK23Service3Calls="+_killK23Service3Calls+" killK23Service3TargetedCalls="+_killK23Service3TargetedCalls+" killK23Service3ShuffleCommands="+_killK23Service3ShuffleCommands+" killSeraphCommands="+_killSeraphCommands+" killBobberCommands="+_killBobberCommands+" killCrackedPresentationCommands="+_killCrackedPresentationCommands+" killCrackedProbeCommands="+_killCrackedProbeCommands+" killCrackedTileCommands="+_killCrackedTileCommands+" killFallingProbeCommands="+_killFallingProbeCommands+" killFallingPlaceCommands="+_killFallingPlaceCommands+" killFallingSlopeCommands="+_killFallingSlopeCommands+" killFallingNetworkCommands="+_killFallingNetworkCommands+" killFallingDropCommands="+_killFallingDropCommands+" killHelperItemReturnCommands="+_killHelperItemReturnCommands+" killK23Service5Calls="+_killK23Service5Calls+" killK23Service10Calls="+_killK23Service10Calls+" killK23MutationCommands="+_killK23MutationCommands+" killK23FieldCommands="+_killK23FieldCommands+" killK23SoundCommands="+_killK23SoundCommands+" killK23IndexedSpawnCommands="+_killK23IndexedSpawnCommands+" killC4Service1Calls="+_killC4Service1Calls+" killC4Service6Calls="+_killC4Service6Calls+" killC4Service7Calls="+_killC4Service7Calls+" killC4Service11Calls="+_killC4Service11Calls+" killC4PillarCommands="+_killC4PillarCommands+" killC4MountAbilityCommands="+_killC4MountAbilityCommands+" killC4MountStopCommands="+_killC4MountStopCommands+" killC4NpcBuffCommands="+_killC4NpcBuffCommands);}
}
