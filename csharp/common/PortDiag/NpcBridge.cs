using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC module (plans/56-npc-module-roadmap.md), ABI 28 foundation (N28-001..003). The Rust side is
// rust/crates/terraria_rs/src/npc.rs; every struct here mirrors one there field for field, and the layout is checked
// against trs_npc_layout at first use.

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcRecord
{
	// Entity
	internal byte Active, Wet, LavaWet, HoneyWet, ShimmerWet, WetCount;
	internal int WhoAmI;
	internal float PositionX, PositionY, VelocityX, VelocityY, OldPositionX, OldPositionY, OldVelocityX, OldVelocityY;
	internal int OldDirection, Direction, Width, Height;
	// identity and AI state
	internal int Type, NetId, AiStyle, AiAction;
	internal fixed float Ai[4];
	internal fixed float LocalAi[4];
	// targeting
	internal int Target, OldTarget, DirectionY, OldDirectionY, SpriteDirection;
	internal int TargetRectX, TargetRectY, TargetRectWidth, TargetRectHeight;
	internal ulong TargetSetFrame;
	// stats
	internal int Life, LifeMax, Damage, Defense, DefDamage, DefDefense, DefLifeMax, RealLife;
	internal float KnockBackResist, Scale, Rotation, Value, NpcSlots, TakenDamageMultiplier, ShimmerTransparency, GfxOffY, StepSpeed, TeleportTime, NetOffsetX, NetOffsetY;
	internal int TimeLeft, Alpha, SoundDelay, ExtraValue, HomeTileX, HomeTileY, DoorX, DoorY, Breath, AltTexture, TownNpcVariationIndex, LastInteraction, TeleportStyle;
	internal short CatchItem, ReleaseOwner;
	internal uint Color;
	internal double FrameCounter;
	internal int FrameX, FrameY, FrameWidth, FrameHeight;
	// flags
	internal byte JustHit, NoGravity, NoTileCollide, CollideX, CollideY, Boss, Friendly, TownNpc, Homeless, DontTakeDamage, Immortal, LavaImmune, BehindTiles, Hide, NetUpdate, NetAlways, CloseDoor, Confused, SpawnedFromStatue, CanBeReplacedByOtherNpcs, Chaseable, DontTakeDamageFromHostiles, ReflectsProjectiles, Shimmering, Stinky, DryadWard, Midas, Ichor, OnFire2, Daybreak, BetsysCurse, SetFrameSize, SpawnNeedsSyncing, DespawnEncouraged, DontTakeDamageStillShowLife, DontCountMe;
	// arrays
	internal fixed int BuffType[20];
	internal fixed int BuffTime[20];
	internal fixed float OldPosX[64];
	internal fixed float OldPosY[64];
	internal fixed float OldRot[64];
	// ABI 30 (update, strike, death)
	internal int TrailLength, LifeRegen, LifeRegenCount, FriendlyRegen, BreathCounter, ElectricEelCounter, LookForHomeTimeout, NetSpam, StatsAreScaledForThisManyPlayers;
	internal float WaterMovementSpeed, LavaMovementSpeed, HoneyMovementSpeed, ShimmerMovementSpeed, Difficulty;
	internal byte SoulDrain, Poisoned, AcceleratePoisons, Venom, ChlorophyteSpore, PotentAcid, Tipsy, Bleeding, Hemorrhage, ShadowFlame, OnFire, BrokenArmor, OnFrostBurn, OnFrostBurn2, OnFire3, LoveStruck, Dripping, DrippingSlime, DrippingSparkleSlime, Javelined, TentacleSpiked, BloodButchered, Celled, DryadBane, Oiled, MarkedByScytheWhip, MarkedByEelWhip, BlueLightning, RedLightning;
	internal byte ColdDamage, StairFall, NetUpdatePendingFullSpamCooldown;
	internal fixed int Immune[256];
	internal fixed uint BuffImmune[16];
	internal fixed uint PlayerInteraction[8];
	internal uint Ext; // extension slot (platform step 0b): native only, not packed, not applied
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcRng { internal uint Inext; internal fixed int SeedArray[56]; }

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcAiInput
{
	internal int NetMode, MyPlayer, MaxTilesX, MaxTilesY;
	internal uint GameUpdateCount;
	internal ulong EverLastingTicker;
	internal double Time, WorldSurface, RockLayer;
	internal float BottomWorld;
	internal int SpawnTileX, SpawnTileY;
	internal byte DayTime, HardMode, ExpertMode, MasterMode, GetGoodWorld, RemixWorld, ZenithWorld, BloodMoon, Eclipse, UsesNewTargeting, Reserved0, Reserved1;
	internal fixed uint NoAggroMask[8];
	// ABI 30
	internal float Gravity;
	internal int TrailingMode;
	internal uint TypeFlags, WorldFlags;
	internal int InvasionType, SWidth, SHeight, ActiveRangeX, ActiveRangeY, MultiplayerNpcSmoothingRange, OffSetDelayTime;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcCommand { internal ushort Kind, Reserved; internal fixed int Ints[8]; internal fixed float Floats[8]; }

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcHostResult { internal int Status, IntValue; internal float FloatValue; internal byte BoolValue, RecordChanged, WalkAbandon, Reserved1; internal NativeNpcRecord Record; internal NativeNpcRng Rng; }

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcAiState
{
	internal uint Version;
	internal ushort Phase, Waiting;
	internal int AiStyle, Steps;
	internal fixed int Scratch[4];
	internal fixed float ScratchF[4];
	internal fixed int Extra[8];
	internal NativeNpcRng Rng;
	internal NativeNpcAiInput Input;
	internal NativeNpcRecord Record;
	internal NativeNpcCommand Args; // ABI 30: the update pump's entry (Kind) and arguments; zero for the AI pump
	internal NativeNpcSpawner Spawner; // ABI 31: the spawner of a spawn entry (NpcSpawnBridge.cs); zero otherwise
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcPlayer
{
	internal byte Active, Dead, Ghost, Invis, Gross, Hostile, InsideUnbreakableWalls, Reserved1; // ABI 31: InsideUnbreakableWalls (was reserved)
	internal int Index, Team;
	internal float PositionX, PositionY, VelocityX, VelocityY;
	internal int Width, Height, Aggro, ItemAnimation, StatLife, StatLifeMax2;
	internal float GravDir;
	internal int TankPet;
	internal float TankPetPositionX, TankPetPositionY;
	internal int TankPetWidth, TankPetHeight;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcPeer
{
	internal byte Active, Friendly, TownNpc, Boss, DontTakeDamage, ColdDamage, Reserved1, Reserved2;
	internal int Index, Type, NetId, AiStyle, Target, RealLife, Direction, Life, LifeMax, Width, Height;
	internal float PositionX, PositionY, VelocityX, VelocityY;
	internal fixed float Ai[4];
	// ABI 30: contact damage
	internal int Damage, SpriteDirection;
	internal float NetOffsetX, NetOffsetY;
}

/// Command kinds, numbered once in npc.rs (NPC_CMD_*).
internal static class NpcCommandKind
{
	internal const ushort Done = 0, RngNextMax = 1, RngNextRange = 2, RngNextFloat = 3, Kill = 10, Presentation = 11, SpawnNpc = 12, SpawnProjectile = 13, Sound = 14, NetSend = 15, StrikeNpc = 16, HitPlayer = 17, TileOp = 18, Service = 19, Call = 20;
	internal const ushort WalkSnapshot = 21, WalkCommit = 22, WalkFallback = 23; // ABI 31, trs_npc_update_all only (NpcUpdateAll.cs)
}

/// The NPC bridge: the AI hook (RunAi, installed by the rewriter mode npc-update-boundaries), Pack/Apply, the context
/// tables, the command loop and the startup self-checks. Style families add their presentation and service handlers in
/// their own files as implementations of the partial methods below (ids per family: the table in npc.rs).
internal static unsafe partial class NpcBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_layout(out int recordSize, out int inputSize, out int rngSize, out int stateSize, out int hostSize, out int commandSize, out int playerSize, out int peerSize);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_ai_route(int style);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_ai_start(int aiStyle, NativeNpcRecord* record, NativeNpcAiInput* input, NativeNpcRng* rng, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcAiState state, out NativeNpcCommand command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_ai_resume(NativeNpcAiState* state, NativeNpcHostResult* host, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcAiState outputState, out NativeNpcCommand command);

	private const int PlayerSlots = 255;
	private const int TrailSlots = 64; // NPC_TRAIL_SLOTS
	private const int NpcSlots = 200;
	private const int SelfTestStyle = -1;
	private const int MaxSteps = 4096;
	private const int ServiceSelfTestEcho = 0, ServiceSetGravity = 1, ServiceGetGravity = 2;

	private static int _ready = -1; // -1 not checked, 0 native path disabled, 1 ready
	private static readonly sbyte[] _route = new sbyte[256]; // 0 unknown, 1 native, 2 managed
	private static long _nativeCalls, _managedCalls, _failures;
	private static readonly HashSet<int> _failedStyles = new HashSet<int>();
	private static NativeNpcPlayer[] _players;
	private static NativeNpcPeer[] _peers;
	private static long _contextTick = -1;

	internal static long NativeCalls => _nativeCalls;
	internal static long ManagedCalls => _managedCalls;
	internal static long Failures => _failures;

	/// NPC.AI() after the rewrite: `public void AI(){NpcBridge.RunAi(this,AICSharp);}`. The default arm costs one
	/// cached flag check.
	internal static void RunAi(NPC npc, Action managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(); return; }
		int style = npc.aiStyle;
		if (!Ready() || !Routed(style) || !RunNative(npc, style)) { _managedCalls++; CensusCount(style, false); managed(); return; }
		_nativeCalls++;
		CensusCount(style, true);
	}

	internal static string Summary() => "[NPC] ai: native=" + _nativeCalls + " managed=" + _managedCalls + " failures=" + _failures + (_failedStyles.Count == 0 ? "" : " failedStyles=" + string.Join(",", _failedStyles));

	private static bool Routed(int style)
	{
		if (style < 0 || style >= _route.Length) return false;
		sbyte r = _route[style];
		if (r == 0) { r = (sbyte)(trs_npc_ai_route(style) != 0 ? 1 : 2); _route[style] = r; }
		return r == 1;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Startup: layout check, record round trip over every type, pump self-check. Any failure disables the native path
	// (logged once); the game continues on the managed AI.

	private static bool Ready()
	{
		if (_ready >= 0) return _ready == 1;
		_ready = 0;
		try
		{
			if (!Rust.Available()) { Console.WriteLine("[NPC] native library unavailable; NPC AI stays managed"); return false; }
			if (trs_npc_layout(out int rs, out int ins, out int rngs, out int ss, out int hs, out int cs, out int ps, out int peers) != 0
				|| rs != sizeof(NativeNpcRecord) || ins != sizeof(NativeNpcAiInput) || rngs != sizeof(NativeNpcRng) || ss != sizeof(NativeNpcAiState)
				|| hs != sizeof(NativeNpcHostResult) || cs != sizeof(NativeNpcCommand) || ps != sizeof(NativeNpcPlayer) || peers != sizeof(NativeNpcPeer))
			{
				Console.WriteLine("[NPC] layout mismatch: native=" + rs + "/" + ins + "/" + rngs + "/" + ss + "/" + hs + "/" + cs + "/" + ps + "/" + peers
					+ " managed=" + sizeof(NativeNpcRecord) + "/" + sizeof(NativeNpcAiInput) + "/" + sizeof(NativeNpcRng) + "/" + sizeof(NativeNpcAiState) + "/" + sizeof(NativeNpcHostResult) + "/" + sizeof(NativeNpcCommand) + "/" + sizeof(NativeNpcPlayer) + "/" + sizeof(NativeNpcPeer)
					+ "; NPC AI stays managed");
				return false;
			}
			Console.WriteLine("[NPC] layout ok: record=" + rs + " input=" + ins + " state=" + ss + " host=" + hs + " command=" + cs + " player=" + ps + " peer=" + peers);
			_players = new NativeNpcPlayer[PlayerSlots];
			_peers = new NativeNpcPeer[NpcSlots];
			if (!RoundTripSelfCheck() || !PumpSelfCheck()) return false;
			_ready = 1;
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[NPC] startup failed, NPC AI stays managed: " + e.GetType().Name + ": " + e.Message);
			_ready = 0;
			return false;
		}
	}

	// Pack -> Apply -> Pack must be byte-identical for every type after SetDefaults. Main.rand is saved and restored
	// around the check (SetDefaults may draw), and the shadow is suppressed meanwhile, so the run is unperturbed.
	private static bool RoundTripSelfCheck()
	{
		int[] saved = new int[56];
		UnifiedRandom rand = Main.rand;
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		int checkedTypes = 0, bad = 0, threw = 0, firstBad = -1;
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			for (int t = 1; t < NPCID.Count; t++)
			{
				NPC npc = new NPC();
				try { npc.SetDefaults(t); }
				catch (Exception) { threw++; continue; }
				npc.whoAmI = t % NpcSlots;
				NativeNpcRecord a = default, b = default;
				Pack(npc, ref a);
				Apply(npc, ref a);
				Pack(npc, ref b);
				checkedTypes++;
				if (!SameBytes(&a, &b, sizeof(NativeNpcRecord))) { bad++; if (firstBad < 0) firstBad = t; }
			}
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine("[NPC] record round trip: " + checkedTypes + " types, " + bad + " differ" + (firstBad >= 0 ? " (first type " + firstBad + ")" : "") + ", " + threw + " SetDefaults threw" + (haveRng ? "" : " (Main.rand not saved)"));
		return bad == 0 && haveRng;
	}

	// One pump call on a temporary NPC with the self-test style: Rust draws Next(100) from the imported Main.rand state,
	// yields the echo service (the loop writes the exported state into Main.rand first; the service draws Main.rand.Next()
	// from the shared stream), then finishes. Checked against a managed reference generator; Main.rand is restored after.
	private static bool PumpSelfCheck()
	{
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved)) { Console.WriteLine("[NPC] pump self-check: Main.rand state unreadable"); return false; }
		bool ok = false;
		string detail = "";
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			UnifiedRandom reference = new UnifiedRandom(0);
			UnifiedRandomBridge.WriteManagedState(reference, savedInext, saved);
			int expectedDraw = reference.Next(100);
			int expectedServiceDraw = reference.Next();
			int[] expectedArray = new int[56];
			UnifiedRandomBridge.ReadManagedState(reference, out uint expectedInext, expectedArray);
			NPC npc = new NPC();
			npc.SetDefaults(1);
			npc.whoAmI = NpcSlots - 1;
			_selfTestServiceDraw = int.MinValue;
			int status = RunPump(npc, SelfTestStyle, out ushort lastKind, out int executed);
			int[] actualArray = new int[56];
			UnifiedRandomBridge.ReadManagedState(rand, out uint actualInext, actualArray);
			bool sameStream = actualInext == expectedInext;
			for (int i = 0; i < 56 && sameStream; i++) sameStream = actualArray[i] == expectedArray[i];
			ok = status == 0 && executed == 1 && npc.ai[0] == expectedDraw && npc.localAI[0] == expectedDraw && _selfTestServiceDraw == expectedServiceDraw && sameStream;
			detail = "status=" + status + " executed=" + executed + " draw=" + npc.ai[0] + "/" + expectedDraw + " serviceDraw=" + _selfTestServiceDraw + "/" + expectedServiceDraw + " stream=" + (sameStream ? "same" : "differs");
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine(ok ? "[NPC] pump self-check ok (" + detail + ")" : "[NPC] pump self-check FAILED (" + detail + "); NPC AI stays managed");
		return ok;
	}

	private static int _selfTestServiceDraw;

	internal static bool SameBytes(void* a, void* b, int length)
	{
		byte* x = (byte*)a, y = (byte*)b;
		for (int i = 0; i < length; i++) if (x[i] != y[i]) return false;
		return true;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// N28-001: Pack / Apply.

	private static byte B(bool value) => value ? (byte)1 : (byte)0;

	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern void trs_mem_copy(byte* to, byte* from, UIntPtr n);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mem_same(byte* a, byte* b, UIntPtr n);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern void trs_mem_zero(byte* to, UIntPtr n);

	private static bool Same(void* a, void* b, int n) => trs_mem_same((byte*)a, (byte*)b, (UIntPtr)n) != 0;
	private static void Copy(void* to, void* from, int n) => trs_mem_copy((byte*)to, (byte*)from, (UIntPtr)n);

	/// `flags` as bits, `words` words of 32, zero past the array. Eight at a time: a bool is a byte of 0 or 1.
	private static void PackBits(bool[] flags, uint* bits, int words)
	{
		for (int w = 0; w < words; w++) bits[w] = 0;
		int n = Math.Min(flags.Length, words * 32), i = 0;
		fixed (bool* f = flags)
		{
			for (; i + 8 <= n; i += 8)
			{
				ulong eight = *(ulong*)(f + i);
				if (eight != 0) bits[i >> 5] |= (uint)(eight * 0x0102040810204080UL >> 56) << (i & 31);
			}
			for (; i < n; i++) if (f[i]) bits[i >> 5] |= 1u << (i & 31);
		}
	}

	internal static void Pack(NPC npc, ref NativeNpcRecord r)
	{
		r.Active = B(npc.active); r.Wet = B(npc.wet); r.LavaWet = B(npc.lavaWet); r.HoneyWet = B(npc.honeyWet); r.ShimmerWet = B(npc.shimmerWet); r.WetCount = npc.wetCount;
		r.WhoAmI = npc.whoAmI;
		r.PositionX = npc.position.X; r.PositionY = npc.position.Y; r.VelocityX = npc.velocity.X; r.VelocityY = npc.velocity.Y;
		r.OldPositionX = npc.oldPosition.X; r.OldPositionY = npc.oldPosition.Y; r.OldVelocityX = npc.oldVelocity.X; r.OldVelocityY = npc.oldVelocity.Y;
		r.OldDirection = npc.oldDirection; r.Direction = npc.direction; r.Width = npc.width; r.Height = npc.height;
		r.Type = npc.type; r.NetId = npc.netID; r.AiStyle = npc.aiStyle; r.AiAction = npc.aiAction;
		for (int i = 0; i < 4; i++) { r.Ai[i] = i < npc.ai.Length ? npc.ai[i] : 0f; r.LocalAi[i] = i < npc.localAI.Length ? npc.localAI[i] : 0f; }
		r.Target = npc.target; r.OldTarget = npc.oldTarget; r.DirectionY = npc.directionY; r.OldDirectionY = npc.oldDirectionY; r.SpriteDirection = npc.spriteDirection;
		r.TargetRectX = npc.targetRect.X; r.TargetRectY = npc.targetRect.Y; r.TargetRectWidth = npc.targetRect.Width; r.TargetRectHeight = npc.targetRect.Height;
		r.TargetSetFrame = npc.targetSetFrame;
		r.Life = npc.life; r.LifeMax = npc.lifeMax; r.Damage = npc.damage; r.Defense = npc.defense; r.DefDamage = npc.defDamage; r.DefDefense = npc.defDefense; r.DefLifeMax = npc.defLifeMax; r.RealLife = npc.realLife;
		r.KnockBackResist = npc.knockBackResist; r.Scale = npc.scale; r.Rotation = npc.rotation; r.Value = npc.value; r.NpcSlots = npc.npcSlots; r.TakenDamageMultiplier = npc.takenDamageMultiplier;
		r.ShimmerTransparency = npc.shimmerTransparency; r.GfxOffY = npc.gfxOffY; r.StepSpeed = npc.stepSpeed; r.TeleportTime = npc.teleportTime; r.NetOffsetX = npc.netOffset.X; r.NetOffsetY = npc.netOffset.Y;
		r.TimeLeft = npc.timeLeft; r.Alpha = npc.alpha; r.SoundDelay = npc.soundDelay; r.ExtraValue = npc.extraValue; r.HomeTileX = npc.homeTileX; r.HomeTileY = npc.homeTileY;
		r.DoorX = npc.doorX; r.DoorY = npc.doorY; r.Breath = npc.breath; r.AltTexture = npc.altTexture; r.TownNpcVariationIndex = npc.townNpcVariationIndex; r.LastInteraction = npc.lastInteraction; r.TeleportStyle = npc.teleportStyle;
		r.CatchItem = npc.catchItem; r.ReleaseOwner = npc.releaseOwner;
		r.Color = npc.color.PackedValue;
		r.FrameCounter = npc.frameCounter;
		r.FrameX = npc.frame.X; r.FrameY = npc.frame.Y; r.FrameWidth = npc.frame.Width; r.FrameHeight = npc.frame.Height;
		r.JustHit = B(npc.justHit); r.NoGravity = B(npc.noGravity); r.NoTileCollide = B(npc.noTileCollide); r.CollideX = B(npc.collideX); r.CollideY = B(npc.collideY);
		r.Boss = B(npc.boss); r.Friendly = B(npc.friendly); r.TownNpc = B(npc.townNPC); r.Homeless = B(npc.homeless); r.DontTakeDamage = B(npc.dontTakeDamage);
		r.Immortal = B(npc.immortal); r.LavaImmune = B(npc.lavaImmune); r.BehindTiles = B(npc.behindTiles); r.Hide = B(npc.hide); r.NetUpdate = B(npc.netUpdate);
		r.NetAlways = B(npc.netAlways); r.CloseDoor = B(npc.closeDoor); r.Confused = B(npc.confused); r.SpawnedFromStatue = B(npc.SpawnedFromStatue);
		r.CanBeReplacedByOtherNpcs = B(npc.CanBeReplacedByOtherNPCs); r.Chaseable = B(npc.chaseable); r.DontTakeDamageFromHostiles = B(npc.dontTakeDamageFromHostiles);
		r.ReflectsProjectiles = B(npc.reflectsProjectiles); r.Shimmering = B(npc.shimmering); r.Stinky = B(npc.stinky); r.DryadWard = B(npc.dryadWard); r.Midas = B(npc.midas);
		r.Ichor = B(npc.ichor); r.OnFire2 = B(npc.onFire2); r.Daybreak = B(npc.daybreak); r.BetsysCurse = B(npc.betsysCurse); r.SetFrameSize = B(npc.setFrameSize);
		r.SpawnNeedsSyncing = B(npc.spawnNeedsSyncing); r.DespawnEncouraged = B(npc.despawnEncouraged); r.DontTakeDamageStillShowLife = B(npc.dontTakeDamageStillShowLife); r.DontCountMe = B(npc.dontCountMe);
		for (int i = 0; i < 20; i++) { r.BuffType[i] = i < npc.buffType.Length ? npc.buffType[i] : 0; r.BuffTime[i] = i < npc.buffTime.Length ? npc.buffTime[i] : 0; }
		fixed (float* x = r.OldPosX) trs_mem_zero((byte*)x, (UIntPtr)(3 * TrailSlots * sizeof(float))); // OldPosX, OldPosY and OldRot follow each other
		for (int i = 0, n = Math.Min(TrailSlots, npc.oldPos.Length); i < n; i++) { r.OldPosX[i] = npc.oldPos[i].X; r.OldPosY[i] = npc.oldPos[i].Y; }
		for (int i = 0, n = Math.Min(TrailSlots, npc.oldRot.Length); i < n; i++) r.OldRot[i] = npc.oldRot[i];
		// ABI 30
		r.TrailLength = npc.oldPos.Length;
		r.LifeRegen = npc.lifeRegen; r.LifeRegenCount = npc.lifeRegenCount; r.FriendlyRegen = npc.friendlyRegen; r.BreathCounter = npc.breathCounter; r.ElectricEelCounter = npc.electricEelCounter;
		r.LookForHomeTimeout = npc.lookForHomeTimeout; r.NetSpam = npc.netSpam; r.StatsAreScaledForThisManyPlayers = npc.statsAreScaledForThisManyPlayers;
		r.WaterMovementSpeed = npc.waterMovementSpeed; r.LavaMovementSpeed = npc.lavaMovementSpeed; r.HoneyMovementSpeed = npc.honeyMovementSpeed; r.ShimmerMovementSpeed = npc.shimmerMovementSpeed; r.Difficulty = npc.difficulty;
		r.SoulDrain = B(npc.soulDrain); r.Poisoned = B(npc.poisoned); r.AcceleratePoisons = B(npc.acceleratePoisons); r.Venom = B(npc.venom); r.ChlorophyteSpore = B(npc.chlorophyteSpore);
		r.PotentAcid = B(npc.potentAcid); r.Tipsy = B(npc.tipsy); r.Bleeding = B(npc.bleeding); r.Hemorrhage = B(npc.hemorrhage); r.ShadowFlame = B(npc.shadowFlame); r.OnFire = B(npc.onFire);
		r.BrokenArmor = B(npc.brokenArmor); r.OnFrostBurn = B(npc.onFrostBurn); r.OnFrostBurn2 = B(npc.onFrostBurn2); r.OnFire3 = B(npc.onFire3); r.LoveStruck = B(npc.loveStruck);
		r.Dripping = B(npc.dripping); r.DrippingSlime = B(npc.drippingSlime); r.DrippingSparkleSlime = B(npc.drippingSparkleSlime); r.Javelined = B(npc.javelined); r.TentacleSpiked = B(npc.tentacleSpiked);
		r.BloodButchered = B(npc.bloodButchered); r.Celled = B(npc.celled); r.DryadBane = B(npc.dryadBane); r.Oiled = B(npc.oiled); r.MarkedByScytheWhip = B(npc.markedByScytheWhip);
		r.MarkedByEelWhip = B(npc.markedByEelWhip); r.BlueLightning = B(npc.blueLightning); r.RedLightning = B(npc.redLightning);
		r.ColdDamage = B(npc.coldDamage); r.StairFall = B(npc.stairFall); r.NetUpdatePendingFullSpamCooldown = B(npc.netUpdatePendingFullSpamCooldown);
		int immune = Math.Min(256, npc.immune.Length);
		fixed (int* to = r.Immune) fixed (int* from = npc.immune) Copy(to, from, immune * sizeof(int));
		for (int i = immune; i < 256; i++) r.Immune[i] = 0;
		fixed (uint* bits = r.BuffImmune) PackBits(npc.buffImmune, bits, 16);
		fixed (uint* bits = r.PlayerInteraction) PackBits(npc.playerInteraction, bits, 8);
	}

	/// Step 11d: `Apply` of a record that Rust got as `was`, which the NPC still holds. The blocks that did not change are not written
	/// (most calls of a tick change nothing, or a few numbers).
	private static void ApplyChanged(NPC npc, ref NativeNpcRecord now, ref NativeNpcRecord was)
	{
		fixed (NativeNpcRecord* a = &now, b = &was)
		{
			if (Same(a, b, sizeof(NativeNpcRecord) - sizeof(uint))) return; // all but Ext, which is native only
			ApplyFields(npc, ref now);
			if (!Same(a->BuffType, b->BuffType, 40 * sizeof(int))) ApplyBuffs(npc, ref now);
			if (!Same(a->OldPosX, b->OldPosX, 3 * TrailSlots * sizeof(float))) ApplyTrail(npc, ref now);
			if (!Same(a->Immune, b->Immune, (256 + 16 + 8) * sizeof(int))) ApplyImmunity(npc, ref now);
		}
	}

	internal static void Apply(NPC npc, ref NativeNpcRecord r)
	{
		ApplyFields(npc, ref r);
		ApplyBuffs(npc, ref r);
		ApplyTrail(npc, ref r);
		ApplyImmunity(npc, ref r);
	}

	private static void ApplyBuffs(NPC npc, ref NativeNpcRecord r)
	{
		for (int i = 0; i < 20; i++) { if (i < npc.buffType.Length) npc.buffType[i] = r.BuffType[i]; if (i < npc.buffTime.Length) npc.buffTime[i] = r.BuffTime[i]; }
	}

	private static void ApplyTrail(NPC npc, ref NativeNpcRecord r)
	{
		for (int i = 0; i < TrailSlots; i++)
		{
			if (i < npc.oldPos.Length) npc.oldPos[i] = new Vector2(r.OldPosX[i], r.OldPosY[i]);
			if (i < npc.oldRot.Length) npc.oldRot[i] = r.OldRot[i];
		}
	}

	private static void ApplyImmunity(NPC npc, ref NativeNpcRecord r)
	{
		fixed (int* from = r.Immune) fixed (int* to = npc.immune) Copy(to, from, Math.Min(256, npc.immune.Length) * sizeof(int));
		for (int b = 0; b < npc.buffImmune.Length && b < 512; b++) npc.buffImmune[b] = (r.BuffImmune[b >> 5] & (1u << (b & 31))) != 0;
		for (int p = 0; p < npc.playerInteraction.Length && p < 256; p++) npc.playerInteraction[p] = (r.PlayerInteraction[p >> 5] & (1u << (p & 31))) != 0;
	}

	private static void ApplyFields(NPC npc, ref NativeNpcRecord r)
	{
		npc.active = r.Active != 0; npc.wet = r.Wet != 0; npc.lavaWet = r.LavaWet != 0; npc.honeyWet = r.HoneyWet != 0; npc.shimmerWet = r.ShimmerWet != 0; npc.wetCount = r.WetCount;
		npc.whoAmI = r.WhoAmI;
		npc.position = new Vector2(r.PositionX, r.PositionY); npc.velocity = new Vector2(r.VelocityX, r.VelocityY);
		npc.oldPosition = new Vector2(r.OldPositionX, r.OldPositionY); npc.oldVelocity = new Vector2(r.OldVelocityX, r.OldVelocityY);
		npc.oldDirection = r.OldDirection; npc.direction = r.Direction; npc.width = r.Width; npc.height = r.Height;
		npc.type = r.Type; npc.netID = r.NetId; npc.aiStyle = r.AiStyle; npc.aiAction = r.AiAction;
		for (int i = 0; i < 4; i++) { if (i < npc.ai.Length) npc.ai[i] = r.Ai[i]; if (i < npc.localAI.Length) npc.localAI[i] = r.LocalAi[i]; }
		npc.target = r.Target; npc.oldTarget = r.OldTarget; npc.directionY = r.DirectionY; npc.oldDirectionY = r.OldDirectionY; npc.spriteDirection = r.SpriteDirection;
		npc.targetRect = new Rectangle(r.TargetRectX, r.TargetRectY, r.TargetRectWidth, r.TargetRectHeight);
		npc.targetSetFrame = r.TargetSetFrame;
		npc.life = r.Life; npc.lifeMax = r.LifeMax; npc.damage = r.Damage; npc.defense = r.Defense; npc.defDamage = r.DefDamage; npc.defDefense = r.DefDefense; npc.defLifeMax = r.DefLifeMax; npc.realLife = r.RealLife;
		npc.knockBackResist = r.KnockBackResist; npc.scale = r.Scale; npc.rotation = r.Rotation; npc.value = r.Value; npc.npcSlots = r.NpcSlots; npc.takenDamageMultiplier = r.TakenDamageMultiplier;
		npc.shimmerTransparency = r.ShimmerTransparency; npc.gfxOffY = r.GfxOffY; npc.stepSpeed = r.StepSpeed; npc.teleportTime = r.TeleportTime; npc.netOffset = new Vector2(r.NetOffsetX, r.NetOffsetY);
		npc.timeLeft = r.TimeLeft; npc.alpha = r.Alpha; npc.soundDelay = r.SoundDelay; npc.extraValue = r.ExtraValue; npc.homeTileX = r.HomeTileX; npc.homeTileY = r.HomeTileY;
		npc.doorX = r.DoorX; npc.doorY = r.DoorY; npc.breath = r.Breath; npc.altTexture = r.AltTexture; npc.townNpcVariationIndex = r.TownNpcVariationIndex; npc.lastInteraction = r.LastInteraction; npc.teleportStyle = r.TeleportStyle;
		npc.catchItem = r.CatchItem; npc.releaseOwner = r.ReleaseOwner;
		Color color = default; color.PackedValue = r.Color; npc.color = color;
		npc.frameCounter = r.FrameCounter;
		npc.frame = new Rectangle(r.FrameX, r.FrameY, r.FrameWidth, r.FrameHeight);
		npc.justHit = r.JustHit != 0; npc.noGravity = r.NoGravity != 0; npc.noTileCollide = r.NoTileCollide != 0; npc.collideX = r.CollideX != 0; npc.collideY = r.CollideY != 0;
		npc.boss = r.Boss != 0; npc.friendly = r.Friendly != 0; npc.townNPC = r.TownNpc != 0; npc.homeless = r.Homeless != 0; npc.dontTakeDamage = r.DontTakeDamage != 0;
		npc.immortal = r.Immortal != 0; npc.lavaImmune = r.LavaImmune != 0; npc.behindTiles = r.BehindTiles != 0; npc.hide = r.Hide != 0; npc.netUpdate = r.NetUpdate != 0;
		npc.netAlways = r.NetAlways != 0; npc.closeDoor = r.CloseDoor != 0; npc.confused = r.Confused != 0; npc.SpawnedFromStatue = r.SpawnedFromStatue != 0;
		npc.CanBeReplacedByOtherNPCs = r.CanBeReplacedByOtherNpcs != 0; npc.chaseable = r.Chaseable != 0; npc.dontTakeDamageFromHostiles = r.DontTakeDamageFromHostiles != 0;
		npc.reflectsProjectiles = r.ReflectsProjectiles != 0; npc.shimmering = r.Shimmering != 0; npc.stinky = r.Stinky != 0; npc.dryadWard = r.DryadWard != 0; npc.midas = r.Midas != 0;
		npc.ichor = r.Ichor != 0; npc.onFire2 = r.OnFire2 != 0; npc.daybreak = r.Daybreak != 0; npc.betsysCurse = r.BetsysCurse != 0; npc.setFrameSize = r.SetFrameSize != 0;
		npc.spawnNeedsSyncing = r.SpawnNeedsSyncing != 0; npc.despawnEncouraged = r.DespawnEncouraged != 0; npc.dontTakeDamageStillShowLife = r.DontTakeDamageStillShowLife != 0; npc.dontCountMe = r.DontCountMe != 0;
		// ABI 30 (TrailLength is read-only: the arrays are not resized)
		npc.lifeRegen = r.LifeRegen; npc.lifeRegenCount = r.LifeRegenCount; npc.friendlyRegen = r.FriendlyRegen; npc.breathCounter = r.BreathCounter; npc.electricEelCounter = r.ElectricEelCounter;
		npc.lookForHomeTimeout = r.LookForHomeTimeout; npc.netSpam = r.NetSpam; npc.statsAreScaledForThisManyPlayers = r.StatsAreScaledForThisManyPlayers;
		npc.waterMovementSpeed = r.WaterMovementSpeed; npc.lavaMovementSpeed = r.LavaMovementSpeed; npc.honeyMovementSpeed = r.HoneyMovementSpeed; npc.shimmerMovementSpeed = r.ShimmerMovementSpeed; npc.difficulty = r.Difficulty;
		npc.soulDrain = r.SoulDrain != 0; npc.poisoned = r.Poisoned != 0; npc.acceleratePoisons = r.AcceleratePoisons != 0; npc.venom = r.Venom != 0; npc.chlorophyteSpore = r.ChlorophyteSpore != 0;
		npc.potentAcid = r.PotentAcid != 0; npc.tipsy = r.Tipsy != 0; npc.bleeding = r.Bleeding != 0; npc.hemorrhage = r.Hemorrhage != 0; npc.shadowFlame = r.ShadowFlame != 0; npc.onFire = r.OnFire != 0;
		npc.brokenArmor = r.BrokenArmor != 0; npc.onFrostBurn = r.OnFrostBurn != 0; npc.onFrostBurn2 = r.OnFrostBurn2 != 0; npc.onFire3 = r.OnFire3 != 0; npc.loveStruck = r.LoveStruck != 0;
		npc.dripping = r.Dripping != 0; npc.drippingSlime = r.DrippingSlime != 0; npc.drippingSparkleSlime = r.DrippingSparkleSlime != 0; npc.javelined = r.Javelined != 0; npc.tentacleSpiked = r.TentacleSpiked != 0;
		npc.bloodButchered = r.BloodButchered != 0; npc.celled = r.Celled != 0; npc.dryadBane = r.DryadBane != 0; npc.oiled = r.Oiled != 0; npc.markedByScytheWhip = r.MarkedByScytheWhip != 0;
		npc.markedByEelWhip = r.MarkedByEelWhip != 0; npc.blueLightning = r.BlueLightning != 0; npc.redLightning = r.RedLightning != 0;
		npc.coldDamage = r.ColdDamage != 0; npc.stairFall = r.StairFall != 0; npc.netUpdatePendingFullSpamCooldown = r.NetUpdatePendingFullSpamCooldown != 0;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// N28-003: context tables. Packed at the first native call of a tick (keyed on Main.GameUpdateCount) and kept for
	// the tick; after each native AI call the NPC's own peer row is refreshed. A service that changes players or other
	// NPCs calls InvalidateContext so the next call repacks. Styles that need peers fresher than this ask the host.

	internal static void InvalidateContext() { _contextTick = -1; }

	// Plan 70, 8c1 part 11 (decision B, 2026-12-12): the smart cursor lookup of the local player repacks the rows at its own
	// phase, so the peers and NPC rectangles it reads are the values current when that player's update runs (the rows are
	// otherwise packed once per tick). Host-side only: no vanilla difference, no row layout change.
	internal static void RepackForLookup() { _contextTick = -1; EnsureContext(); }

	private static long _emptyTick = -1;
	private static readonly byte[] _emptySlot = new byte[PlayerSlots];
	private static readonly Player[] _emptyPlayer = new Player[PlayerSlots];

	private static void EnsureContext()
	{
		long tick = Main.GameUpdateCount;
		if (tick == _contextTick) return;
		_contextTick = tick;
		PackPlayers();
		bool newTick = tick != _peerTick;
		_peerTick = tick;
		for (int i = 0; i < NpcSlots; i++)
		{
			NPC npc = Main.npc[i];
			ref NativeNpcPeer n = ref _peers[i];
			// Step 11f: a slot that was empty at the last pack of this tick and holds the same dead NPC keeps its row (a spawn that
			// also died in between moved the NPC or changed its type or life).
			if (!newTick && npc != null && !npc.active && n.Active == 0 && ReferenceEquals(_peerNpc[i], npc)
				&& n.Type == npc.type && n.Life == npc.life && n.PositionX == npc.position.X && n.PositionY == npc.position.Y) continue;
			PackPeer(npc, i, ref n);
			_peerNpc[i] = npc;
		}
	}

	private static long _peerTick = -1;
	private static readonly NPC[] _peerNpc = new NPC[NpcSlots];

	/// The player rows of the context, as they are now.
	private static void PackPlayers()
	{
		long tick = Main.GameUpdateCount;
		// An empty player slot does not change within a tick (step 11d): it is packed once a tick, not after every invalidation.
		bool newTick = tick != _emptyTick;
		_emptyTick = tick;
		for (int i = 0; i < PlayerSlots; i++)
		{
			Player player = Main.player[i];
			bool empty = player == null || !player.active;
			if (!newTick && empty && _emptySlot[i] == 1 && ReferenceEquals(_emptyPlayer[i], player)) continue;
			PackPlayer(i, ref _players[i]);
			_emptySlot[i] = B(empty);
			_emptyPlayer[i] = player;
		}
	}

	internal static void PackPlayer(int i, ref NativeNpcPlayer p)
	{
		Player player = Main.player[i];
		p = default;
		p.Index = i;
		p.TankPet = -1;
		if (player == null) return;
		p.Active = B(player.active); p.Dead = B(player.dead); p.Ghost = B(player.ghost); p.Invis = B(player.invis); p.Gross = B(player.gross); p.Hostile = B(player.hostile); p.InsideUnbreakableWalls = B(player.insideUnbreakableWalls);
		p.Team = player.team;
		p.PositionX = player.position.X; p.PositionY = player.position.Y; p.VelocityX = player.velocity.X; p.VelocityY = player.velocity.Y;
		p.Width = player.width; p.Height = player.height; p.Aggro = player.aggro; p.ItemAnimation = player.itemAnimation;
		p.StatLife = player.statLife; p.StatLifeMax2 = player.statLifeMax2; p.GravDir = player.gravDir;
		int tank = player.tankPet;
		if (tank >= 0 && tank < Main.projectile.Length && Main.projectile[tank] != null)
		{
			Projectile pet = Main.projectile[tank];
			p.TankPet = tank; p.TankPetPositionX = pet.position.X; p.TankPetPositionY = pet.position.Y; p.TankPetWidth = pet.width; p.TankPetHeight = pet.height;
		}
	}

	internal static void PackPeer(NPC npc, int i, ref NativeNpcPeer n)
	{
		if (npc == null) { n = default; n.Index = i; return; }
		n.Index = i; n.Reserved1 = n.Reserved2 = 0; // every field is written here (no zeroing first: 200 rows after each NPC's AI)
		n.Active = B(npc.active); n.Friendly = B(npc.friendly); n.TownNpc = B(npc.townNPC); n.Boss = B(npc.boss); n.DontTakeDamage = B(npc.dontTakeDamage);
		n.Type = npc.type; n.NetId = npc.netID; n.AiStyle = npc.aiStyle; n.Target = npc.target; n.RealLife = npc.realLife; n.Direction = npc.direction;
		n.Life = npc.life; n.LifeMax = npc.lifeMax; n.Width = npc.width; n.Height = npc.height;
		n.PositionX = npc.position.X; n.PositionY = npc.position.Y; n.VelocityX = npc.velocity.X; n.VelocityY = npc.velocity.Y;
		for (int k = 0; k < 4; k++) n.Ai[k] = k < npc.ai.Length ? npc.ai[k] : 0f;
		n.ColdDamage = B(npc.coldDamage); n.Damage = npc.damage; n.SpriteDirection = npc.spriteDirection; n.NetOffsetX = npc.netOffset.X; n.NetOffsetY = npc.netOffset.Y;
	}

	private static NativeNpcAiInput BuildInput(NPC npc)
	{
		NativeNpcAiInput input = default;
		input.NetMode = Main.netMode; input.MyPlayer = Main.myPlayer; input.MaxTilesX = Main.maxTilesX; input.MaxTilesY = Main.maxTilesY;
		input.GameUpdateCount = Main.GameUpdateCount; input.EverLastingTicker = Main.EverLastingTicker;
		input.Time = Main.time; input.WorldSurface = Main.worldSurface; input.RockLayer = Main.rockLayer; input.BottomWorld = Main.bottomWorld;
		input.SpawnTileX = Main.spawnTileX; input.SpawnTileY = Main.spawnTileY;
		input.DayTime = B(Main.dayTime); input.HardMode = B(Main.hardMode); input.ExpertMode = B(Main.expertMode); input.MasterMode = B(Main.masterMode);
		input.GetGoodWorld = B(Main.getGoodWorld); input.RemixWorld = B(Main.remixWorld); input.ZenithWorld = B(Main.zenithWorld); input.BloodMoon = B(Main.bloodMoon); input.Eclipse = B(Main.eclipse);
		FillUpdateInput(ref input, npc);
		if (npc == null) return input;
		int type = npc.type;
		input.UsesNewTargeting = B(type >= 0 && type < NPCID.Sets.UsesNewTargeting.Length && NPCID.Sets.UsesNewTargeting[type]);
		if (type >= 0 && type < NPCID.Count)
		{
			for (int i = 0; i < PlayerSlots; i++)
			{
				Player player = Main.player[i];
				if (player != null && player.active && player.npcTypeNoAggro[type]) input.NoAggroMask[i >> 5] |= 1u << (i & 31);
			}
		}
		return input;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// N28-002: the command loop.

	internal static NativeNpcRng ReadRng()
	{
		NativeNpcRng rng = default;
		if (!UnifiedRandomBridge.ReadManagedState(Main.rand, out rng.Inext, rng.SeedArray)) throw new InvalidOperationException("Main.rand state unreadable");
		return rng;
	}

	/// Step 11f: WriteRng, unless Main.rand still holds `now`: `held` is what the last ReadRng gave, and only native code ran since.
	private static void WriteRngMoved(ref NativeNpcRng now, ref NativeNpcRng held)
	{
		fixed (NativeNpcRng* a = &now, b = &held) if (Same(a, b, sizeof(NativeNpcRng))) return;
		WriteRng(ref now);
	}

	internal static void WriteRng(ref NativeNpcRng rng)
	{
		bool ok;
		fixed (int* seeds = rng.SeedArray) ok = UnifiedRandomBridge.WriteManagedState(Main.rand, rng.Inext, seeds);
		if (!ok) throw new InvalidOperationException("Main.rand state not writable");
	}

	// Run the native AI for one NPC. On failure the NPC and Main.rand are restored to their state before the call and
	// the caller runs the managed AI; host side effects already executed (a sound, a spawn) cannot be undone, which is
	// why a failure is logged once per style and counted.
	[System.Runtime.CompilerServices.SkipLocalsInit]
	private static bool RunNative(NPC npc, int style)
	{
		byte* beforeMemory = stackalloc byte[sizeof(NativeNpcRecord)];
		ref NativeNpcRecord before = ref *(NativeNpcRecord*)beforeMemory;
		before.Ext = 0; // Pack writes all the rest
		Pack(npc, ref before);
		NativeNpcRng rngBefore = ReadRng();
		int status; ushort kind = 0; int executed = 0; Exception error = null;
		try { status = RunPump(npc, style, out kind, out executed, (NativeNpcRecord*)beforeMemory); }
		catch (Exception e) { status = -100; error = e; }
		if (status == 0) { PackPeer(npc, npc.whoAmI, ref PeerRow(npc.whoAmI)); return true; }
		_failures++;
		CensusFailure(style);
		Apply(npc, ref before);
		WriteRng(ref rngBefore);
		if (_failedStyles.Add(style))
			Console.WriteLine("[NPC] native AI failed for style " + style + " (type " + npc.type + "): status=" + status + " command=" + kind + " executed=" + executed + (error == null ? "" : " " + error.GetType().Name + ": " + error.Message) + "; running managed (logged once per style)");
		return false;
	}

	private static NativeNpcPeer _scratchPeer;
	private static ref NativeNpcPeer PeerRow(int index)
	{
		if (index >= 0 && index < NpcSlots) return ref _peers[index];
		return ref _scratchPeer;
	}

	private const int StatusUnsupported = -101, StatusTooManySteps = -102;

	/// The pump loop: start, then for every command write Main.rand and the record back, run the command, repack, and
	/// resume. Returns 0 when the AI finished.
	[System.Runtime.CompilerServices.SkipLocalsInit]
	private static int RunPump(NPC npc, int style, out ushort lastKind, out int executed, NativeNpcRecord* packed = null)
	{
		EnsureContext();
		executed = 0;
		lastKind = 0;
		byte* recordMemory = stackalloc byte[sizeof(NativeNpcRecord)];
		ref NativeNpcRecord record = ref *(NativeNpcRecord*)recordMemory;
		record.Ext = 0; // Pack writes all the rest
		byte* hostMemory = stackalloc byte[sizeof(NativeNpcHostResult)];
		NativeNpcHostResult* hostAt = (NativeNpcHostResult*)hostMemory;
		ref NativeNpcHostResult host = ref *hostAt;
		if (packed != null) Copy(recordMemory, packed, sizeof(NativeNpcRecord)); // just packed by the caller
		else Pack(npc, ref record);
		NativeNpcAiInput input = BuildInput(npc);
		NativeNpcRng rng = ReadRng();
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		{
			int status = trs_npc_ai_start(style, (NativeNpcRecord*)recordMemory, &input, &rng, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState state, out NativeNpcCommand command);
			int steps = 0;
			while (status == 0)
			{
				lastKind = command.Kind;
				WriteRngMoved(ref state.Rng, ref rng);
				ApplyChanged(npc, ref state.Record, ref record);
				if (command.Kind == NpcCommandKind.Done) return 0;
				if (++steps > MaxSteps) return StatusTooManySteps;
				trs_mem_zero(hostMemory, (UIntPtr)sizeof(NativeNpcHostResult));
				if (!Execute(npc, ref command, ref host)) return StatusUnsupported;
				executed++;
				Pack(npc, ref host.Record);
				Copy(recordMemory, &hostAt->Record, sizeof(NativeNpcRecord));
				host.RecordChanged = 1;
				host.Rng = rng = ReadRng();
				status = trs_npc_ai_resume(&state, hostAt, players, PlayerSlots, peers, NpcSlots, out state, out command); // in place: Rust reads the whole state before it writes
			}
			return status;
		}
	}

	private static IEntitySource NpcSource(NPC npc, int kind, int player)
	{
		switch (kind)
		{
			case 1: return npc.GetSpawnSourceForProjectileNPC();
			case 2: return NPC.GetSpawnSourceForNaturalSpawn();
			case 3: return NPC.GetBossSpawnSource(player); // ABI 31 (spawning)
			case 4: return NPC.GetSpawnSourceForTownSpawn(); // ABI 31 (spawning)
			default: return npc.GetSpawnSourceForNPCFromNPCAI();
		}
	}

	/// Execute one command. Generic kinds run here; presentation and service ids go to the family partials.
	private static bool Execute(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		if (CensusCounter.On) CensusCounter.Command("npc", c.Kind, c.Ints[0], -1); // 10b-1 census (TRS_CENSUS=1)
		// The contact entry (ABI 30, Player.Update_NPCCollision) and the spawn entries (ABI 31) have no NPC: kinds that act
		// on the pumped NPC fail. A spawn entry may spawn with the sources that need no NPC (2..4) and make spawn CALLs.
		if (npc == null)
		{
			bool spawning = _spawnDepth > 0;
			if (c.Kind == NpcCommandKind.Kill || c.Kind == NpcCommandKind.SpawnProjectile || c.Kind == NpcCommandKind.HitPlayer) return false;
			if (c.Kind == NpcCommandKind.SpawnNpc && (!spawning || c.Ints[5] < 2 || c.Ints[5] > 4)) return false;
			if (c.Kind == NpcCommandKind.Call && (!spawning || c.Ints[0] < NpcCall.FindSpawnTile)) return false;
		}
		switch (c.Kind)
		{
			case NpcCommandKind.RngNextMax: result.IntValue = Main.rand.Next(c.Ints[0]); return true;
			case NpcCommandKind.RngNextRange: result.IntValue = Main.rand.Next(c.Ints[0], c.Ints[1]); return true;
			case NpcCommandKind.RngNextFloat: result.FloatValue = Main.rand.NextFloat(); return true;
			case NpcCommandKind.Kill:
				npc.active = false;
				if (c.Ints[0] != 0 && Main.netMode == 2) NetMessage.SendData(23, -1, -1, null, npc.whoAmI);
				return true;
			case NpcCommandKind.SpawnNpc:
				if (c.Ints[5] == 3 && (c.Ints[6] < 0 || c.Ints[6] >= Main.player.Length)) return false; // 255 (no target) is a valid source player
				result.IntValue = NPC.NewNPC(NpcSource(npc, c.Ints[5], c.Ints[6]), c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[4]);
				InvalidateContext();
				return true;
			case NpcCommandKind.SpawnProjectile:
				result.IntValue = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[0], c.Ints[1], c.Floats[4], c.Ints[2], c.Floats[5], c.Floats[6], c.Floats[7]);
				return true;
			case NpcCommandKind.Sound:
				SoundEngine.PlaySound(c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1]);
				return true;
			case NpcCommandKind.NetSend:
				NetMessage.SendData(c.Ints[0], c.Ints[1], c.Ints[2], null, c.Ints[3], c.Floats[0], c.Floats[1], c.Floats[2], c.Ints[4], c.Ints[5], c.Ints[6]);
				return true;
			case NpcCommandKind.StrikeNpc:
			{
				int index = c.Ints[0];
				if (index < 0 || index >= Main.maxNPCs || Main.npc[index] == null) return false;
				result.FloatValue = c.Ints[3] != 0 ? Main.npc[index].StrikeNPCNoInteraction(c.Ints[1], c.Floats[0], c.Ints[2]) : Main.npc[index].StrikeNPC(c.Ints[1], c.Floats[0], c.Ints[2], c.Ints[4] != 0);
				InvalidateContext();
				return true;
			}
			case NpcCommandKind.HitPlayer:
			{
				int index = c.Ints[0];
				if (index < 0 || index >= PlayerSlots || Main.player[index] == null) return false;
				result.FloatValue = (float)Main.player[index].Hurt(PlayerDeathReason.ByNPC(npc.whoAmI), c.Ints[1], c.Ints[2], c.Ints[3] != 0, c.Ints[4] != 0, c.Ints[5] != 0, c.Ints[6]);
				InvalidateContext();
				return true;
			}
			case NpcCommandKind.TileOp:
				switch (c.Ints[0])
				{
					case 0: WorldGen.KillTile(c.Ints[1], c.Ints[2], c.Ints[3] != 0, c.Ints[4] != 0, c.Ints[5] != 0); return true;
					case 1: WorldGen.SquareTileFrame(c.Ints[1], c.Ints[2], c.Ints[3] != 0); return true;
					case 2: NetMessage.SendTileSquare(-1, c.Ints[1], c.Ints[2], c.Ints[3]); return true;
					default: return false;
				}
			case NpcCommandKind.Presentation:
			{
				bool handled = false;
				PresentationShared(npc, ref c, ref handled);
				if (!handled) PresentationFamilies(npc, ref c, ref handled);
				if (!handled) PresentationUnits(npc, ref c, ref handled);
				if (!handled) PresentationSpawnUnits(ref c, ref handled);
				return handled;
			}
			case NpcCommandKind.Service:
			{
				bool handled = false;
				ServiceShared(npc, ref c, ref result, ref handled);
				if (!handled) ServiceFamilies(npc, ref c, ref result, ref handled);
				if (!handled) ServiceUnits(npc, ref c, ref result, ref handled);
				if (!handled) ServiceSpawnUnits(ref c, ref result, ref handled);
				return handled;
			}
			case NpcCommandKind.Call: return c.Ints[0] >= NpcCall.FindSpawnTile ? ExecuteSpawnCall(ref c, ref result) : ExecuteCall(npc, ref c, ref result);
			default: return false;
		}
	}

	// Shared ids 0..49 (npc.rs). 0 = the pump self-test echo: answers the draw back and draws once from Main.rand, which
	// proves the service sees the stream the pump exported.
	private static void ServiceShared(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] == ServiceSelfTestEcho)
		{
			result.IntValue = c.Ints[1];
			_selfTestServiceDraw = Main.rand.Next();
			handled = true;
		}
		else if (c.Ints[0] == ServiceSetGravity) { SetGravity(c.Floats[0]); handled = true; }
		else if (c.Ints[0] == ServiceGetGravity) { result.FloatValue = GetGravity(); handled = true; }
	}

	private static void PresentationShared(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	// Style families implement one partial pair each in their own files (NpcStyle<N>.cs: PresentationStyle<N> /
	// ServiceStyle<N>): check the id range, run the id, set handled = true. A C# partial method can have only one
	// implementation, so every family gets its own pair, declared and called here (one line each). An id nobody
	// handles is a native failure (the call is restored and runs managed).
	private static void PresentationFamilies(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (!handled) PresentationStyle0(npc, ref c, ref handled);
		if (!handled) PresentationStyle1(npc, ref c, ref handled);
		if (!handled) PresentationStyle2(npc, ref c, ref handled);
		if (!handled) PresentationStyle3(npc, ref c, ref handled);
		if (!handled) PresentationStyle4(npc, ref c, ref handled);
		if (!handled) PresentationStyle5(npc, ref c, ref handled);
		if (!handled) PresentationStyle6(npc, ref c, ref handled);
		if (!handled) PresentationStyle7(npc, ref c, ref handled);
		if (!handled) PresentationStyle8(npc, ref c, ref handled);
		if (!handled) PresentationStyle9(npc, ref c, ref handled);
		if (!handled) PresentationStyle10(npc, ref c, ref handled);
		if (!handled) PresentationStyle11(npc, ref c, ref handled);
		if (!handled) PresentationStyle12(npc, ref c, ref handled);
		if (!handled) PresentationStyle13(npc, ref c, ref handled);
		if (!handled) PresentationStyle14(npc, ref c, ref handled);
		if (!handled) PresentationStyle15(npc, ref c, ref handled);
		if (!handled) PresentationStyle16(npc, ref c, ref handled);
		if (!handled) PresentationStyle17(npc, ref c, ref handled);
		if (!handled) PresentationStyle18(npc, ref c, ref handled);
		if (!handled) PresentationStyle19(npc, ref c, ref handled);
		if (!handled) PresentationStyle20(npc, ref c, ref handled);
		if (!handled) PresentationStyle21(npc, ref c, ref handled);
		if (!handled) PresentationStyle22(npc, ref c, ref handled);
		if (!handled) PresentationStyle23(npc, ref c, ref handled);
		if (!handled) PresentationStyle24(npc, ref c, ref handled);
		if (!handled) PresentationStyle25(npc, ref c, ref handled);
		if (!handled) PresentationStyle26(npc, ref c, ref handled);
		if (!handled) PresentationStyle27(npc, ref c, ref handled);
		if (!handled) PresentationStyle28(npc, ref c, ref handled);
		if (!handled) PresentationStyle29(npc, ref c, ref handled);
		if (!handled) PresentationStyle30(npc, ref c, ref handled);
		if (!handled) PresentationStyle31(npc, ref c, ref handled);
		if (!handled) PresentationStyle32(npc, ref c, ref handled);
		if (!handled) PresentationStyle33(npc, ref c, ref handled);
		if (!handled) PresentationStyle34(npc, ref c, ref handled);
		if (!handled) PresentationStyle35(npc, ref c, ref handled);
		if (!handled) PresentationStyle36(npc, ref c, ref handled);
		if (!handled) PresentationStyle37(npc, ref c, ref handled);
		if (!handled) PresentationStyle38(npc, ref c, ref handled);
		if (!handled) PresentationStyle39(npc, ref c, ref handled);
		if (!handled) PresentationStyle40(npc, ref c, ref handled);
		if (!handled) PresentationStyle41(npc, ref c, ref handled);
		if (!handled) PresentationStyle42(npc, ref c, ref handled);
		if (!handled) PresentationStyle43(npc, ref c, ref handled);
		if (!handled) PresentationStyle44(npc, ref c, ref handled);
		if (!handled) PresentationStyle45(npc, ref c, ref handled);
		if (!handled) PresentationStyle46(npc, ref c, ref handled);
		if (!handled) PresentationStyle47(npc, ref c, ref handled);
		if (!handled) PresentationStyle48(npc, ref c, ref handled);
		if (!handled) PresentationStyle49(npc, ref c, ref handled);
		if (!handled) PresentationStyle50(npc, ref c, ref handled);
		if (!handled) PresentationStyle51(npc, ref c, ref handled);
		if (!handled) PresentationStyle52(npc, ref c, ref handled);
		if (!handled) PresentationStyle53(npc, ref c, ref handled);
		if (!handled) PresentationStyle54(npc, ref c, ref handled);
		if (!handled) PresentationStyle55(npc, ref c, ref handled);
		if (!handled) PresentationStyle56(npc, ref c, ref handled);
		if (!handled) PresentationStyle57(npc, ref c, ref handled);
		if (!handled) PresentationStyle58(npc, ref c, ref handled);
		if (!handled) PresentationStyle59(npc, ref c, ref handled);
		if (!handled) PresentationStyle60(npc, ref c, ref handled);
		if (!handled) PresentationStyle61(npc, ref c, ref handled);
		if (!handled) PresentationStyle62(npc, ref c, ref handled);
		if (!handled) PresentationStyle63(npc, ref c, ref handled);
		if (!handled) PresentationStyle64(npc, ref c, ref handled);
		if (!handled) PresentationStyle65(npc, ref c, ref handled);
		if (!handled) PresentationStyle66(npc, ref c, ref handled);
		if (!handled) PresentationStyle67(npc, ref c, ref handled);
		if (!handled) PresentationStyle68(npc, ref c, ref handled);
		if (!handled) PresentationStyle69(npc, ref c, ref handled);
		if (!handled) PresentationStyle70(npc, ref c, ref handled);
		if (!handled) PresentationStyle71(npc, ref c, ref handled);
		if (!handled) PresentationStyle72(npc, ref c, ref handled);
		if (!handled) PresentationStyle73(npc, ref c, ref handled);
		if (!handled) PresentationStyle74(npc, ref c, ref handled);
		if (!handled) PresentationStyle75(npc, ref c, ref handled);
		if (!handled) PresentationStyle76(npc, ref c, ref handled);
		if (!handled) PresentationStyle77(npc, ref c, ref handled);
		if (!handled) PresentationStyle78(npc, ref c, ref handled);
		if (!handled) PresentationStyle79(npc, ref c, ref handled);
		if (!handled) PresentationStyle80(npc, ref c, ref handled);
		if (!handled) PresentationStyle81(npc, ref c, ref handled);
		if (!handled) PresentationStyle82(npc, ref c, ref handled);
		if (!handled) PresentationStyle83(npc, ref c, ref handled);
		if (!handled) PresentationStyle84(npc, ref c, ref handled);
		if (!handled) PresentationStyle85(npc, ref c, ref handled);
		if (!handled) PresentationStyle86(npc, ref c, ref handled);
		if (!handled) PresentationStyle87(npc, ref c, ref handled);
		if (!handled) PresentationStyle88(npc, ref c, ref handled);
		if (!handled) PresentationStyle89(npc, ref c, ref handled);
		if (!handled) PresentationStyle90(npc, ref c, ref handled);
		if (!handled) PresentationStyle91(npc, ref c, ref handled);
		if (!handled) PresentationStyle92(npc, ref c, ref handled);
		if (!handled) PresentationStyle93(npc, ref c, ref handled);
		if (!handled) PresentationStyle94(npc, ref c, ref handled);
		if (!handled) PresentationStyle95(npc, ref c, ref handled);
		if (!handled) PresentationStyle96(npc, ref c, ref handled);
		if (!handled) PresentationStyle97(npc, ref c, ref handled);
		if (!handled) PresentationStyle98(npc, ref c, ref handled);
		if (!handled) PresentationStyle99(npc, ref c, ref handled);
		if (!handled) PresentationStyle100(npc, ref c, ref handled);
		if (!handled) PresentationStyle101(npc, ref c, ref handled);
		if (!handled) PresentationStyle102(npc, ref c, ref handled);
		if (!handled) PresentationStyle103(npc, ref c, ref handled);
		if (!handled) PresentationStyle104(npc, ref c, ref handled);
		if (!handled) PresentationStyle105(npc, ref c, ref handled);
		if (!handled) PresentationStyle106(npc, ref c, ref handled);
		if (!handled) PresentationStyle107(npc, ref c, ref handled);
		if (!handled) PresentationStyle108(npc, ref c, ref handled);
		if (!handled) PresentationStyle109(npc, ref c, ref handled);
		if (!handled) PresentationStyle110(npc, ref c, ref handled);
		if (!handled) PresentationStyle111(npc, ref c, ref handled);
		if (!handled) PresentationStyle112(npc, ref c, ref handled);
		if (!handled) PresentationStyle113(npc, ref c, ref handled);
		if (!handled) PresentationStyle114(npc, ref c, ref handled);
		if (!handled) PresentationStyle115(npc, ref c, ref handled);
		if (!handled) PresentationStyle116(npc, ref c, ref handled);
		if (!handled) PresentationStyle117(npc, ref c, ref handled);
		if (!handled) PresentationStyle118(npc, ref c, ref handled);
		if (!handled) PresentationStyle119(npc, ref c, ref handled);
		if (!handled) PresentationStyle120(npc, ref c, ref handled);
		if (!handled) PresentationStyle121(npc, ref c, ref handled);
		if (!handled) PresentationStyle122(npc, ref c, ref handled);
		if (!handled) PresentationStyle123(npc, ref c, ref handled);
		if (!handled) PresentationStyle124(npc, ref c, ref handled);
		if (!handled) PresentationStyle125(npc, ref c, ref handled);
		if (!handled) PresentationStyle126(npc, ref c, ref handled);
		if (!handled) PresentationStyle127(npc, ref c, ref handled);
	}
	private static void ServiceFamilies(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (!handled) ServiceStyle0(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle1(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle2(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle3(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle4(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle5(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle6(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle7(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle8(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle9(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle10(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle11(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle12(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle13(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle14(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle15(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle16(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle17(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle18(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle19(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle20(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle21(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle22(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle23(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle24(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle25(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle26(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle27(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle28(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle29(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle30(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle31(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle32(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle33(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle34(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle35(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle36(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle37(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle38(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle39(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle40(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle41(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle42(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle43(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle44(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle45(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle46(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle47(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle48(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle49(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle50(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle51(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle52(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle53(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle54(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle55(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle56(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle57(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle58(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle59(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle60(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle61(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle62(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle63(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle64(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle65(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle66(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle67(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle68(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle69(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle70(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle71(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle72(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle73(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle74(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle75(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle76(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle77(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle78(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle79(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle80(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle81(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle82(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle83(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle84(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle85(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle86(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle87(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle88(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle89(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle90(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle91(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle92(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle93(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle94(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle95(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle96(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle97(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle98(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle99(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle100(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle101(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle102(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle103(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle104(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle105(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle106(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle107(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle108(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle109(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle110(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle111(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle112(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle113(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle114(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle115(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle116(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle117(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle118(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle119(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle120(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle121(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle122(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle123(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle124(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle125(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle126(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle127(npc, ref c, ref result, ref handled);
	}
	static partial void PresentationStyle0(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle0(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle1(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle1(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle2(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle3(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle3(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle4(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle4(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle5(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle6(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle6(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle7(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle7(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle8(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle8(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle9(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle9(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle10(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle10(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle11(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle11(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle12(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle12(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle13(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle13(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle14(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle14(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle15(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle15(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle16(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle16(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle17(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle17(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle18(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle18(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle19(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle19(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle20(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle20(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle21(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle21(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle22(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle22(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle23(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle23(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle24(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle24(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle25(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle25(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle26(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle26(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle27(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle27(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle28(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle28(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle29(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle29(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle30(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle30(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle31(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle31(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle32(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle32(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle33(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle33(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle34(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle34(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle35(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle35(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle36(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle36(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle37(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle37(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle38(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle38(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle39(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle39(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle40(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle40(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle41(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle41(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle42(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle42(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle43(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle43(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle44(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle44(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle45(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle45(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle46(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle46(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle47(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle47(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle48(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle48(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle49(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle49(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle50(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle50(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle51(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle51(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle52(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle52(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle53(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle53(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle54(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle54(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle55(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle55(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle56(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle56(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle57(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle57(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle58(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle58(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle59(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle59(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle60(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle60(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle61(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle61(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle62(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle62(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle63(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle63(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle64(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle64(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle65(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle65(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle66(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle66(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle67(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle67(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle68(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle68(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle69(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle69(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle70(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle70(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle71(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle71(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle72(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle72(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle73(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle73(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle74(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle74(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle75(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle75(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle76(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle76(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle77(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle77(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle78(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle78(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle79(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle79(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle80(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle80(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle81(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle81(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle82(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle82(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle83(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle83(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle84(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle84(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle85(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle85(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle86(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle86(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle87(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle87(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle88(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle88(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle89(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle89(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle90(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle90(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle91(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle91(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle92(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle92(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle93(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle93(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle94(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle94(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle95(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle95(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle96(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle96(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle97(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle97(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle98(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle98(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle99(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle99(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle100(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle100(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle101(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle101(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle102(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle102(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle103(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle103(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle104(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle104(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle105(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle105(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle106(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle106(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle107(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle107(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle108(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle108(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle109(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle109(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle110(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle110(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle111(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle111(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle112(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle112(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle113(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle113(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle114(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle114(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle115(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle115(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle116(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle116(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle117(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle117(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle118(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle118(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle119(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle119(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle120(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle120(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle121(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle121(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle122(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle122(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle123(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle123(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle124(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle124(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle125(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle125(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle126(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle126(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle127(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle127(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
}
