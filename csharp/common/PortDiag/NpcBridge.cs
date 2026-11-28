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
	internal fixed float OldPosX[10];
	internal fixed float OldPosY[10];
	internal fixed float OldRot[10];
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
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcCommand { internal ushort Kind, Reserved; internal fixed int Ints[8]; internal fixed float Floats[8]; }

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcHostResult { internal int Status, IntValue; internal float FloatValue; internal byte BoolValue, RecordChanged, Reserved0, Reserved1; internal NativeNpcRecord Record; internal NativeNpcRng Rng; }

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
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcPlayer
{
	internal byte Active, Dead, Ghost, Invis, Gross, Hostile, Reserved0, Reserved1;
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
	internal byte Active, Friendly, TownNpc, Boss, DontTakeDamage, Reserved0, Reserved1, Reserved2;
	internal int Index, Type, NetId, AiStyle, Target, RealLife, Direction, Life, LifeMax, Width, Height;
	internal float PositionX, PositionY, VelocityX, VelocityY;
	internal fixed float Ai[4];
}

/// Command kinds, numbered once in npc.rs (NPC_CMD_*).
internal static class NpcCommandKind
{
	internal const ushort Done = 0, RngNextMax = 1, RngNextRange = 2, RngNextFloat = 3, Kill = 10, Presentation = 11, SpawnNpc = 12, SpawnProjectile = 13, Sound = 14, NetSend = 15, StrikeNpc = 16, HitPlayer = 17, TileOp = 18, Service = 19;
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
	private const int NpcSlots = 200;
	private const int SelfTestStyle = -1;
	private const int MaxSteps = 4096;
	private const int ServiceSelfTestEcho = 0;

	private static int _ready = -1; // -1 not checked, 0 native path disabled, 1 ready
	private static readonly sbyte[] _route = new sbyte[256]; // 0 unknown, 1 native, 2 managed
	private static long _nativeCalls, _managedCalls, _failures;
	private static readonly HashSet<int> _failedStyles = new HashSet<int>();
	private static NativeNpcPlayer[] _players;
	private static NativeNpcPeer[] _peers;
	private static long _contextTick = -1;
	private static readonly int[] _rngScratch = new int[56];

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

	private static bool SameBytes(void* a, void* b, int length)
	{
		byte* x = (byte*)a, y = (byte*)b;
		for (int i = 0; i < length; i++) if (x[i] != y[i]) return false;
		return true;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// N28-001: Pack / Apply.

	private static byte B(bool value) => value ? (byte)1 : (byte)0;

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
		for (int i = 0; i < 10; i++)
		{
			bool has = i < npc.oldPos.Length;
			r.OldPosX[i] = has ? npc.oldPos[i].X : 0f; r.OldPosY[i] = has ? npc.oldPos[i].Y : 0f;
			r.OldRot[i] = i < npc.oldRot.Length ? npc.oldRot[i] : 0f;
		}
	}

	internal static void Apply(NPC npc, ref NativeNpcRecord r)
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
		for (int i = 0; i < 20; i++) { if (i < npc.buffType.Length) npc.buffType[i] = r.BuffType[i]; if (i < npc.buffTime.Length) npc.buffTime[i] = r.BuffTime[i]; }
		for (int i = 0; i < 10; i++)
		{
			if (i < npc.oldPos.Length) npc.oldPos[i] = new Vector2(r.OldPosX[i], r.OldPosY[i]);
			if (i < npc.oldRot.Length) npc.oldRot[i] = r.OldRot[i];
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// N28-003: context tables. Packed at the first native call of a tick (keyed on Main.GameUpdateCount) and kept for
	// the tick; after each native AI call the NPC's own peer row is refreshed. A service that changes players or other
	// NPCs calls InvalidateContext so the next call repacks. Styles that need peers fresher than this ask the host.

	internal static void InvalidateContext() { _contextTick = -1; }

	private static void EnsureContext()
	{
		long tick = Main.GameUpdateCount;
		if (tick == _contextTick) return;
		_contextTick = tick;
		for (int i = 0; i < PlayerSlots; i++) PackPlayer(i, ref _players[i]);
		for (int i = 0; i < NpcSlots; i++) PackPeer(Main.npc[i], i, ref _peers[i]);
	}

	private static void PackPlayer(int i, ref NativeNpcPlayer p)
	{
		Player player = Main.player[i];
		p = default;
		p.Index = i;
		p.TankPet = -1;
		if (player == null) return;
		p.Active = B(player.active); p.Dead = B(player.dead); p.Ghost = B(player.ghost); p.Invis = B(player.invis); p.Gross = B(player.gross); p.Hostile = B(player.hostile);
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

	private static void PackPeer(NPC npc, int i, ref NativeNpcPeer n)
	{
		n = default;
		n.Index = i;
		if (npc == null) return;
		n.Active = B(npc.active); n.Friendly = B(npc.friendly); n.TownNpc = B(npc.townNPC); n.Boss = B(npc.boss); n.DontTakeDamage = B(npc.dontTakeDamage);
		n.Type = npc.type; n.NetId = npc.netID; n.AiStyle = npc.aiStyle; n.Target = npc.target; n.RealLife = npc.realLife; n.Direction = npc.direction;
		n.Life = npc.life; n.LifeMax = npc.lifeMax; n.Width = npc.width; n.Height = npc.height;
		n.PositionX = npc.position.X; n.PositionY = npc.position.Y; n.VelocityX = npc.velocity.X; n.VelocityY = npc.velocity.Y;
		for (int k = 0; k < 4; k++) n.Ai[k] = k < npc.ai.Length ? npc.ai[k] : 0f;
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

	private static NativeNpcRng ReadRng()
	{
		NativeNpcRng rng = default;
		if (!UnifiedRandomBridge.ReadManagedState(Main.rand, out uint inext, _rngScratch)) throw new InvalidOperationException("Main.rand state unreadable");
		rng.Inext = inext;
		for (int i = 0; i < 56; i++) rng.SeedArray[i] = _rngScratch[i];
		return rng;
	}

	private static void WriteRng(ref NativeNpcRng rng)
	{
		for (int i = 0; i < 56; i++) _rngScratch[i] = rng.SeedArray[i];
		if (!UnifiedRandomBridge.WriteManagedState(Main.rand, rng.Inext, _rngScratch)) throw new InvalidOperationException("Main.rand state not writable");
	}

	// Run the native AI for one NPC. On failure the NPC and Main.rand are restored to their state before the call and
	// the caller runs the managed AI; host side effects already executed (a sound, a spawn) cannot be undone, which is
	// why a failure is logged once per style and counted.
	private static bool RunNative(NPC npc, int style)
	{
		NativeNpcRecord before = default;
		Pack(npc, ref before);
		NativeNpcRng rngBefore = ReadRng();
		int status; ushort kind = 0; int executed = 0; Exception error = null;
		try { status = RunPump(npc, style, out kind, out executed); }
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
	private static int RunPump(NPC npc, int style, out ushort lastKind, out int executed)
	{
		EnsureContext();
		executed = 0;
		lastKind = 0;
		NativeNpcRecord record = default;
		Pack(npc, ref record);
		NativeNpcAiInput input = BuildInput(npc);
		NativeNpcRng rng = ReadRng();
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		{
			int status = trs_npc_ai_start(style, &record, &input, &rng, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState state, out NativeNpcCommand command);
			int steps = 0;
			while (status == 0)
			{
				lastKind = command.Kind;
				WriteRng(ref state.Rng);
				NativeNpcRecord staged = state.Record;
				Apply(npc, ref staged);
				if (command.Kind == NpcCommandKind.Done) return 0;
				if (++steps > MaxSteps) return StatusTooManySteps;
				NativeNpcHostResult host = default;
				if (!Execute(npc, ref command, ref host)) return StatusUnsupported;
				executed++;
				Pack(npc, ref host.Record);
				host.RecordChanged = 1;
				host.Rng = ReadRng();
				status = trs_npc_ai_resume(&state, &host, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState next, out command);
				state = next;
			}
			return status;
		}
	}

	private static IEntitySource NpcSource(NPC npc, int kind)
	{
		switch (kind)
		{
			case 1: return npc.GetSpawnSourceForProjectileNPC();
			case 2: return NPC.GetSpawnSourceForNaturalSpawn();
			default: return npc.GetSpawnSourceForNPCFromNPCAI();
		}
	}

	/// Execute one command. Generic kinds run here; presentation and service ids go to the family partials.
	private static bool Execute(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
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
				result.IntValue = NPC.NewNPC(NpcSource(npc, c.Ints[5]), c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[4]);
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
				return handled;
			}
			case NpcCommandKind.Service:
			{
				bool handled = false;
				ServiceShared(npc, ref c, ref result, ref handled);
				if (!handled) ServiceFamilies(npc, ref c, ref result, ref handled);
				return handled;
			}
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
		if (!handled) PresentationStyle5(npc, ref c, ref handled);
	}
	private static void ServiceFamilies(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (!handled) ServiceStyle0(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle1(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle2(npc, ref c, ref result, ref handled);
		if (!handled) ServiceStyle5(npc, ref c, ref result, ref handled);
	}
	static partial void PresentationStyle0(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle0(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle1(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle1(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle2(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void PresentationStyle5(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceStyle5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
}
