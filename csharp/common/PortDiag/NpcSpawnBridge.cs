using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Chat;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// ABI 31 (plans/56-npc-module-roadmap.md N31-001, plans/npc-spawn-brief.md): the spawn pump's host side. The rewriter
// mode npc-unit-boundaries wraps NPC.SpawnNPC(), Spawner.FindSpawnTile / PostCheckChosenSpawnTile /
// SetSpawnFlagsForChosenTile / SpawnAnNPC and NPC.SpawnOnPlayer / SpawnBoss / SpawnWOF / SpawnSkeletron; their hooks
// (RunSpawn* below) run the update pump's spawn entries (units 9..=14, npc/update.rs) when NPC_LIVE=1, NPC_UPDATE_OFF
// is not 1 and the entry is admitted, else the managed body. A spawn entry has no NPC: its state carries a spawner
// (NativeNpcSpawner, npc.rs NpcSpawner): the managed Spawner's fields, the facts of one player and the world facts.
// The loop applies the instance and written-back fields before every command and repacks everything after it; the
// working set stays native. A native failure restores the spawner, the written-back statics and Main.rand and runs
// the managed body (logged once per entry), like every other unit.

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcSpawnPlayer
{
	internal int Index;
	internal uint Zones, Flags;
	internal float PositionX, PositionY;
	internal int Width, Height;
	internal float NearbyActiveNpcs;
	internal int TownNpcs, AfkCounter;
	internal float Luck;
	internal int StatLifeMax, ArmorHeadType, ArmorBodyType, SelectedItemType;
	internal float JourneyRemap;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcSpawnWorld
{
	internal ulong World, Progress;
	internal double InvasionX;
	internal int InvasionType, InvasionDelay, InvasionSize, InvasionSizeStart, MoonPhase, WofNpcIndex, UnderworldLayer, MaxWorldViewX, MaxWorldViewY, NumClouds;
	internal float WindSpeedTarget, CloudAlpha;
	internal int ActivePlayers, MechQueen, DefaultMaxSpawns, DefaultSpawnRate, SafeRangeX, SafeRangeY, SWidth, SHeight, SpawnSpaceX, SpawnSpaceY, BeachDistance, OceanDistance;
	internal int GoldCritterChance, FireFlyChance, FireFlyMultiple, FireFlyFriendly, ButterflyChance, StinkBugChance, WaveNumber, MoonLordFightingDistance;
	internal float StarfallBoost;
}

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeNpcSpawner
{
	internal int NumberOfActivePlayers;
	internal byte ReachedInvasionBossCap, DayTime, Raining, SkyMob;
	internal int PX, PY;
	internal float Luck;
	internal int TownNpcs, DefaultTarget;
	internal byte NoWorms, NoGroundWorms, Invaders, SpawnFriendly, IgnoreSafeWalls, WaterTile, NearGranite, NearMarble, SpawnSpider, SurfaceSpawn, SpawnUndergroundDesert, HardDungeon, DeeperThanRockLayer, UnderGround, IsOcean, IsBeach, IsSpawningInWindDirection, SkyBehindPlayer, LivingTree, DualDungeonsSpawnRules, InDualDungeon, TresspassingDualDungeon, InRemixStartingArea, OffensiveToTim, PlayerHasStartingHealth;
	internal byte ZoneCorrupt, ZoneCrimson, ZoneHallow, ZoneJungle, ZoneSnow, ZoneGlowshroom, ZoneMeteor, ZoneGraveyard, ZoneDungeon, ZoneLihzhardTemple, ZoneGranite, ZoneMarble, ZoneSandstorm, ZoneTowerSolar, ZoneTowerVortex, ZoneTowerNebula, ZoneTowerStardust, ZoneOldOneArmy, ZoneWaterCandle, ZonePeaceCandle, ZoneShadowCandle;
	internal fixed byte Reserved[3];
	// working set (native only)
	internal int PlayerIndex, SpawnTileX, SpawnTileY, GroundTileY, TileType, WallType, XRange, SpawnRate, MaxSpawns;
	internal fixed int Locals[16];
	internal fixed float LocalsF[4];
	internal int SubPhase;
	internal fixed int Sub[6];
	internal NativeNpcSpawnPlayer Player;
	internal NativeNpcSpawnWorld World;
}

internal static unsafe partial class NpcBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_spawn_start(NativeNpcCommand* args, NativeNpcSpawner* spawner, NativeNpcAiInput* input, NativeNpcRng* rng, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcAiState state, out NativeNpcCommand command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_spawn_layout(out int spawnerSize, out int playerSize, out int worldSize, out int walkStateSize);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_spawn_set_tables(uint* tiles, int tileCount, uint* walls, int wallCount, uint* npcs, int npcCount, int* netIds, int netIdCount);

	internal delegate bool FindSpawnTileManaged(Player player, out int spawnTileX, out int spawnTileY, out bool xRange);

	private static int _spawnReady = -1;
	private static NPC.Spawner _spawnCurrent; // the spawner of the innermost spawn pump (null outside one)
	private static int _spawnDepth;
	private static bool _spawnCallOut; private static int _spawnCallX, _spawnCallY, _spawnCallXRange; // CALL 64's out values

	// Spawn kit services (npc/update/spawn_kit.rs).
	private const int KitSpawnNatural = 165000, KitSyncNewlySpawned = 165001, KitRevengeCheckRespawns = 165002, KitSelectPlayer = 165003, KitHasAwoken = 165004;

	// ---------------------------------------------------------------------------------------------------------------
	// Hooks (written by the rewriter into the wrappers). Static entries have no Spawner; the pump makes one if a CALL
	// needs it.

	internal static void RunSpawnTop(int entry, Action managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(); return; }
		NativeNpcCommand args = default;
		if (!TrySpawnUnit(null, entry, ref args, -1, out _)) managed();
	}

	internal static bool RunFindSpawnTile(NPC.Spawner spawner, int entry, Player player, out int spawnTileX, out int spawnTileY, out bool xRange, FindSpawnTileManaged managed)
	{
		if (!PortDiagEnv.NpcLive) return managed(player, out spawnTileX, out spawnTileY, out xRange);
		NativeNpcCommand args = default;
		args.Ints[0] = player == null ? -1 : player.whoAmI;
		if (!TrySpawnUnit(spawner, entry, ref args, args.Ints[0], out NativeNpcCommand done)) return managed(player, out spawnTileX, out spawnTileY, out xRange);
		spawnTileX = done.Ints[1]; spawnTileY = done.Ints[2]; xRange = done.Ints[3] != 0;
		return done.Ints[0] != 0;
	}

	internal static bool RunSpawnerBool4(NPC.Spawner spawner, int entry, int a, int b, int c, int d, Func<int, int, int, int, bool> managed)
	{
		if (!PortDiagEnv.NpcLive) return managed(a, b, c, d);
		NativeNpcCommand args = default;
		args.Ints[0] = a; args.Ints[1] = b; args.Ints[2] = c; args.Ints[3] = d;
		if (!TrySpawnUnit(spawner, entry, ref args, -1, out NativeNpcCommand done)) return managed(a, b, c, d);
		return done.Ints[0] != 0;
	}

	internal static void RunSpawnerVoid5(NPC.Spawner spawner, int entry, int a, int b, int c, int d, int e, Action<int, int, int, int, int> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(a, b, c, d, e); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a; args.Ints[1] = b; args.Ints[2] = c; args.Ints[3] = d; args.Ints[4] = e;
		if (!TrySpawnUnit(spawner, entry, ref args, -1, out _)) managed(a, b, c, d, e);
	}

	internal static void RunSpawnAnNpc(NPC.Spawner spawner, int entry, int x, int y, int tileType, int wallType, bool xRange, int target, Action<int, int, int, int, bool, int> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(x, y, tileType, wallType, xRange, target); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = x; args.Ints[1] = y; args.Ints[2] = tileType; args.Ints[3] = wallType; args.Ints[4] = xRange ? 1 : 0; args.Ints[5] = target;
		if (!TrySpawnUnit(spawner, entry, ref args, target, out _)) managed(x, y, tileType, wallType, xRange, target);
	}

	internal static void RunSpawnOnPlayer(int entry, int plr, int npcType, float ai0, float ai1, float ai2, float ai3, Action<int, int, float, float, float, float> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(plr, npcType, ai0, ai1, ai2, ai3); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = plr; args.Ints[1] = npcType; args.Floats[0] = ai0; args.Floats[1] = ai1; args.Floats[2] = ai2; args.Floats[3] = ai3;
		if (!TrySpawnUnit(null, entry, ref args, plr, out _)) managed(plr, npcType, ai0, ai1, ai2, ai3);
	}

	internal static void RunSpawnBoss(int entry, int x, int y, int type, int target, float ai0, float ai1, float ai2, float ai3, Action<int, int, int, int, float, float, float, float> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(x, y, type, target, ai0, ai1, ai2, ai3); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = x; args.Ints[1] = y; args.Ints[2] = type; args.Ints[3] = target; args.Floats[0] = ai0; args.Floats[1] = ai1; args.Floats[2] = ai2; args.Floats[3] = ai3;
		if (!TrySpawnUnit(null, entry, ref args, target, out _)) managed(x, y, type, target, ai0, ai1, ai2, ai3);
	}

	internal static void RunSpawnWof(int entry, Vector2 pos, Action<Vector2> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(pos); return; }
		NativeNpcCommand args = default;
		args.Floats[0] = pos.X; args.Floats[1] = pos.Y;
		if (!TrySpawnUnit(null, entry, ref args, -1, out _)) managed(pos);
	}

	internal static void RunSpawnSkeletron(int entry, int onWho, bool redHatMode, Action<int, bool> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(onWho, redHatMode); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = onWho; args.Ints[1] = redHatMode ? 1 : 0;
		if (!TrySpawnUnit(null, entry, ref args, onWho, out _)) managed(onWho, redHatMode);
	}

	// ---------------------------------------------------------------------------------------------------------------

	private static bool TrySpawnUnit(NPC.Spawner spawner, int entry, ref NativeNpcCommand args, int playerIndex, out NativeNpcCommand done)
	{
		done = default;
		if (_updateOff || !UpdateReady() || !UnitRouted(entry) || !SpawnReady() || !RunSpawnNative(spawner, entry, ref args, playerIndex, out done))
		{
			if (entry >= 0 && entry < NpcEntry.Slots) _updManaged[entry]++;
			return false;
		}
		_updNative[entry]++;
		return true;
	}

	/// Layout check of the ABI 31 structs and the table upload, once.
	private static bool SpawnReady()
	{
		if (_spawnReady >= 0) return _spawnReady == 1;
		_spawnReady = 0;
		try
		{
			if (trs_npc_spawn_layout(out int ss, out int ps, out int ws, out int walk) != 0 || ss != sizeof(NativeNpcSpawner) || ps != sizeof(NativeNpcSpawnPlayer) || ws != sizeof(NativeNpcSpawnWorld) || walk != sizeof(NativeNpcUpdateAllState))
			{
				Console.WriteLine("[NPC] spawn layout mismatch: native=" + ss + "/" + ps + "/" + ws + "/" + walk + " managed=" + sizeof(NativeNpcSpawner) + "/" + sizeof(NativeNpcSpawnPlayer) + "/" + sizeof(NativeNpcSpawnWorld) + "/" + sizeof(NativeNpcUpdateAllState) + "; spawning and the one-call update stay managed");
				return false;
			}
			if (!UploadSpawnTables()) { Console.WriteLine("[NPC] spawn tables refused; spawning stays managed"); return false; }
			Console.WriteLine("[NPC] spawn layout ok: spawner=" + ss + " player=" + ps + " world=" + ws + " walk=" + walk);
			if (!SpawnPumpSelfCheck()) return false;
			_spawnReady = 1;
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[NPC] spawn startup failed, spawning stays managed: " + e.GetType().Name + ": " + e.Message);
			return false;
		}
	}

	// Entry 145 on a fresh Spawner: a native draw, an instance-field write that must survive the host's apply and repack,
	// the kit's select-player service, then DONE with the packed player's index. Main.rand and the written-back statics
	// are restored after.
	private static bool SpawnPumpSelfCheck()
	{
		Terraria.Utilities.UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved)) { Console.WriteLine("[NPC] spawn pump self-check: Main.rand state unreadable"); return false; }
		int safeX = NPC.safeRangeX, safeY = NPC.safeRangeY, mechQueen = NPC.mechQueen;
		bool ok = false;
		string detail = "";
		UnifiedRandomBridge.BeginSuppressed();
		_spawnDepth++;
		try
		{
			Terraria.Utilities.UnifiedRandom reference = new Terraria.Utilities.UnifiedRandom(0);
			UnifiedRandomBridge.WriteManagedState(reference, savedInext, saved);
			int expectedDraw = reference.Next(100);
			NativeNpcCommand args = default;
			args.Ints[0] = 0;
			NPC.Spawner spawner = new NPC.Spawner();
			int status = RunSpawnPump(spawner, NpcEntry.SpawnSelfTest, ref args, -1, out NativeNpcCommand done, out ushort lastKind, out int executed);
			ok = status == 0 && executed == 1 && done.Ints[0] == expectedDraw && done.Ints[1] == 0 && done.Ints[2] == 77 && spawner.defaultTarget == 77 && done.Ints[3] == NPC.sWidth;
			detail = "status=" + status + " executed=" + executed + " draw=" + done.Ints[0] + "/" + expectedDraw + " player=" + done.Ints[1] + " target=" + done.Ints[2] + "/" + spawner.defaultTarget + " sWidth=" + done.Ints[3];
		}
		finally
		{
			_spawnDepth--;
			_spawnCurrent = null;
			UnifiedRandomBridge.EndSuppressed();
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
			NPC.safeRangeX = safeX; NPC.safeRangeY = safeY; NPC.mechQueen = mechQueen;
		}
		Console.WriteLine(ok ? "[NPC] spawn pump self-check ok (" + detail + ")" : "[NPC] spawn pump self-check FAILED (" + detail + "); spawning and the one-call update stay managed");
		return ok;
	}

	private static bool SetBit(bool[] set, int i) => set != null && i >= 0 && i < set.Length && set[i];

	private static bool UploadSpawnTables()
	{
		uint[] tiles = new uint[TileID.Count];
		for (int t = 0; t < tiles.Length; t++)
		{
			uint b = 0;
			if (SetBit(Main.tileSolid, t)) b |= 1u << 0;
			if (SetBit(Main.tileSand, t)) b |= 1u << 1;
			if (SetBit(Main.tileDungeon, t)) b |= 1u << 2;
			if (SetBit(TileID.Sets.Conversion.Sand, t)) b |= 1u << 3;
			if (SetBit(TileID.Sets.InheritTypeOfTileBelowForNPCSpawning, t)) b |= 1u << 4;
			if (SetBit(TileID.Sets.IcesSnow, t)) b |= 1u << 5;
			if (SetBit(TileID.Sets.Hallow, t)) b |= 1u << 6;
			if (SetBit(TileID.Sets.Crimson, t)) b |= 1u << 7;
			if (SetBit(TileID.Sets.Corrupt, t)) b |= 1u << 8;
			if (SetBit(TileID.Sets.Conversion.Moss, t)) b |= 1u << 9;
			if (SetBit(Main.tileSolidTop, t)) b |= 1u << 10;
			tiles[t] = b;
		}
		uint[] walls = new uint[WallID.Count];
		for (int w = 0; w < walls.Length; w++)
		{
			uint b = 0;
			if (SetBit(Main.wallHouse, w)) b |= 1u << 0;
			if (SetBit(Main.wallLight, w)) b |= 1u << 1;
			if (SetBit(WallID.Sets.AllowsUndergroundDesertEnemiesToSpawn, w)) b |= 1u << 2;
			if (SetBit(WallID.Sets.Conversion.Sandstone, w)) b |= 1u << 3;
			if (SetBit(WallID.Sets.Conversion.HardenedSand, w)) b |= 1u << 4;
			if (SetBit(Main.wallDungeon, w)) b |= 1u << 5;
			walls[w] = b;
		}
		uint[] npcs = new uint[NPCID.Count];
		for (int n = 0; n < npcs.Length; n++)
		{
			uint b = 0;
			if (SetBit(NPCID.Sets.SpawnOnPlayerCanSpawnInMidairOnSkyblock, n)) b |= 1u << 0;
			if (SetBit(NPCID.Sets.CannotSpawnInSlot0, n)) b |= 1u << 1;
			if (SetBit(NPCID.Sets.DangerThatPreventsOtherDangers, n)) b |= 1u << 2;
			npcs[n] = b;
		}
		int[] netIds = new int[-NPCID.NegativeIDCount - 1];
		for (int k = 0; k < netIds.Length; k++) netIds[k] = NPCID.FromNetId(-(k + 1));
		fixed (uint* t = tiles, w = walls, n = npcs)
		fixed (int* ids = netIds)
			return trs_npc_spawn_set_tables(t, tiles.Length, w, walls.Length, n, npcs.Length, ids, netIds.Length) == 0;
	}

	private static readonly System.Collections.Generic.HashSet<int> _failedSpawnEntries = new System.Collections.Generic.HashSet<int>();

	private static bool RunSpawnNative(NPC.Spawner spawner, int entry, ref NativeNpcCommand args, int playerIndex, out NativeNpcCommand done)
	{
		NativeNpcSpawner before = default;
		PackSpawner(spawner, playerIndex, ref before);
		NativeNpcRng rngBefore = ReadRng();
		NPC.Spawner savedCurrent = _spawnCurrent;
		int status; ushort kind = 0; int executed = 0; Exception error = null;
		done = default;
		_spawnDepth++;
		try { status = RunSpawnPump(spawner, entry, ref args, playerIndex, out done, out kind, out executed); }
		catch (Exception e) { status = -100; error = e; }
		finally { _spawnDepth--; _spawnCurrent = savedCurrent; }
		if (status == 0) return true;
		_updFailures[entry]++;
		ApplySpawner(spawner, ref before);
		WriteRng(ref rngBefore);
		if (_failedSpawnEntries.Add(entry))
			Console.WriteLine("[NPC] native spawn entry " + entry + " failed: status=" + status + " command=" + kind + " executed=" + executed + (error == null ? "" : " " + error.GetType().Name + ": " + error.Message) + "; running managed (logged once per entry)");
		return false;
	}

	/// The spawn pump loop (RunUpdatePump's twin with a spawner instead of an NPC).
	private static int RunSpawnPump(NPC.Spawner spawner, int entry, ref NativeNpcCommand args, int playerIndex, out NativeNpcCommand done, out ushort lastKind, out int executed)
	{
		EnsureContext();
		executed = 0;
		lastKind = 0;
		done = default;
		args.Kind = (ushort)entry;
		if (spawner == null) spawner = new NPC.Spawner();
		_spawnCurrent = spawner;
		NativeNpcSpawner packed = default;
		PackSpawner(spawner, playerIndex, ref packed);
		NativeNpcAiInput input = BuildInput(null);
		NativeNpcRng rng = ReadRng();
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		fixed (NativeNpcCommand* a = &args)
		{
			int status = trs_npc_spawn_start(a, &packed, &input, &rng, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState state, out NativeNpcCommand command);
			int steps = 0;
			while (status == 0)
			{
				lastKind = command.Kind;
				WriteRng(ref state.Rng);
				ApplySpawner(spawner, ref state.Spawner);
				if (command.Kind == NpcCommandKind.Done) { done = command; return 0; }
				if (++steps > MaxSteps) return StatusTooManySteps;
				NativeNpcHostResult host = default;
				_spawnCallOut = false;
				_spawnCurrent = spawner;
				if (!Execute(null, ref command, ref host)) return StatusUnsupported;
				executed++;
				host.Rng = ReadRng();
				RepackSpawner(spawner, ref state.Spawner);
				EnsureContext();
				status = trs_npc_update_resume(&state, &host, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState next, out command);
				state = next;
			}
			return status;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Pack / apply.

	private static FieldInfo _spawnNoSpawnCycleField, _defaultMaxSpawnsField, _defaultSpawnRateField;

	private static FieldInfo NpcStatic(ref FieldInfo field, string name)
	{
		if (field == null) field = typeof(NPC).GetField(name, BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
		return field;
	}

	private static void PackSpawner(NPC.Spawner s, int playerIndex, ref NativeNpcSpawner r)
	{
		r = default;
		r.PlayerIndex = playerIndex;
		PackSpawnerInstance(s, ref r);
		PackSpawnPlayer(playerIndex, ref r.Player);
		PackSpawnWorld(ref r.World);
	}

	/// After a command: the instance fields, the player (for the working set's player_index) and the world; the working
	/// set is kept, except CALL 64's out values.
	private static void RepackSpawner(NPC.Spawner s, ref NativeNpcSpawner r)
	{
		PackSpawnerInstance(s, ref r);
		if (_spawnCallOut) { r.SpawnTileX = _spawnCallX; r.SpawnTileY = _spawnCallY; r.XRange = _spawnCallXRange; _spawnCallOut = false; }
		PackSpawnPlayer(r.PlayerIndex, ref r.Player);
		PackSpawnWorld(ref r.World);
	}

	private static void PackSpawnerInstance(NPC.Spawner s, ref NativeNpcSpawner r)
	{
		if (s == null) return;
		r.NumberOfActivePlayers = s.numberOfActivePlayers; r.ReachedInvasionBossCap = B(s.reachedInvasionBossCap); r.DayTime = B(s.dayTime); r.Raining = B(s.raining); r.SkyMob = B(s.skyMob);
		r.PX = s.pX; r.PY = s.pY; r.Luck = s.luck; r.TownNpcs = s.townNPCs; r.DefaultTarget = s.defaultTarget;
		r.NoWorms = B(s.noWorms); r.NoGroundWorms = B(s.noGroundWorms); r.Invaders = B(s.invaders); r.SpawnFriendly = B(s.spawnFriendly); r.IgnoreSafeWalls = B(s.ignoreSafeWalls); r.WaterTile = B(s.waterTile);
		r.NearGranite = B(s.nearGranite); r.NearMarble = B(s.nearMarble); r.SpawnSpider = B(s.spawnSpider); r.SurfaceSpawn = B(s.surfaceSpawn); r.SpawnUndergroundDesert = B(s.spawnUndergroundDesert); r.HardDungeon = B(s.hardDungeon);
		r.DeeperThanRockLayer = B(s.deeperThanRockLayer); r.UnderGround = B(s.underGround); r.IsOcean = B(s.isOcean); r.IsBeach = B(s.isBeach); r.IsSpawningInWindDirection = B(s.isSpawningInWindDirection); r.SkyBehindPlayer = B(s.skyBehindPlayer);
		r.LivingTree = B(s.livingTree); r.DualDungeonsSpawnRules = B(s.dualDungeonsSpawnRules); r.InDualDungeon = B(s.inDualDungeon); r.TresspassingDualDungeon = B(s.tresspassingDualDungeon); r.InRemixStartingArea = B(s.inRemixStartingArea);
		r.OffensiveToTim = B(s.offensiveToTim); r.PlayerHasStartingHealth = B(s.playerHasStartingHealth);
		r.ZoneCorrupt = B(s.ZoneCorrupt); r.ZoneCrimson = B(s.ZoneCrimson); r.ZoneHallow = B(s.ZoneHallow); r.ZoneJungle = B(s.ZoneJungle); r.ZoneSnow = B(s.ZoneSnow); r.ZoneGlowshroom = B(s.ZoneGlowshroom);
		r.ZoneMeteor = B(s.ZoneMeteor); r.ZoneGraveyard = B(s.ZoneGraveyard); r.ZoneDungeon = B(s.ZoneDungeon); r.ZoneLihzhardTemple = B(s.ZoneLihzhardTemple); r.ZoneGranite = B(s.ZoneGranite); r.ZoneMarble = B(s.ZoneMarble);
		r.ZoneSandstorm = B(s.ZoneSandstorm); r.ZoneTowerSolar = B(s.ZoneTowerSolar); r.ZoneTowerVortex = B(s.ZoneTowerVortex); r.ZoneTowerNebula = B(s.ZoneTowerNebula); r.ZoneTowerStardust = B(s.ZoneTowerStardust);
		r.ZoneOldOneArmy = B(s.ZoneOldOneArmy); r.ZoneWaterCandle = B(s.ZoneWaterCandle); r.ZonePeaceCandle = B(s.ZonePeaceCandle); r.ZoneShadowCandle = B(s.ZoneShadowCandle);
	}

	/// Before every command and at the end: the Spawner's instance fields and the written-back statics.
	private static void ApplySpawner(NPC.Spawner s, ref NativeNpcSpawner r)
	{
		if (s != null)
		{
			s.numberOfActivePlayers = r.NumberOfActivePlayers; s.reachedInvasionBossCap = r.ReachedInvasionBossCap != 0; s.dayTime = r.DayTime != 0; s.raining = r.Raining != 0; s.skyMob = r.SkyMob != 0;
			s.pX = r.PX; s.pY = r.PY; s.luck = r.Luck; s.townNPCs = r.TownNpcs; s.defaultTarget = r.DefaultTarget;
			s.noWorms = r.NoWorms != 0; s.noGroundWorms = r.NoGroundWorms != 0; s.invaders = r.Invaders != 0; s.spawnFriendly = r.SpawnFriendly != 0; s.ignoreSafeWalls = r.IgnoreSafeWalls != 0; s.waterTile = r.WaterTile != 0;
			s.nearGranite = r.NearGranite != 0; s.nearMarble = r.NearMarble != 0; s.spawnSpider = r.SpawnSpider != 0; s.surfaceSpawn = r.SurfaceSpawn != 0; s.spawnUndergroundDesert = r.SpawnUndergroundDesert != 0; s.hardDungeon = r.HardDungeon != 0;
			s.deeperThanRockLayer = r.DeeperThanRockLayer != 0; s.underGround = r.UnderGround != 0; s.isOcean = r.IsOcean != 0; s.isBeach = r.IsBeach != 0; s.isSpawningInWindDirection = r.IsSpawningInWindDirection != 0; s.skyBehindPlayer = r.SkyBehindPlayer != 0;
			s.livingTree = r.LivingTree != 0; s.dualDungeonsSpawnRules = r.DualDungeonsSpawnRules != 0; s.inDualDungeon = r.InDualDungeon != 0; s.tresspassingDualDungeon = r.TresspassingDualDungeon != 0; s.inRemixStartingArea = r.InRemixStartingArea != 0;
			s.offensiveToTim = r.OffensiveToTim != 0; s.playerHasStartingHealth = r.PlayerHasStartingHealth != 0;
			s.ZoneCorrupt = r.ZoneCorrupt != 0; s.ZoneCrimson = r.ZoneCrimson != 0; s.ZoneHallow = r.ZoneHallow != 0; s.ZoneJungle = r.ZoneJungle != 0; s.ZoneSnow = r.ZoneSnow != 0; s.ZoneGlowshroom = r.ZoneGlowshroom != 0;
			s.ZoneMeteor = r.ZoneMeteor != 0; s.ZoneGraveyard = r.ZoneGraveyard != 0; s.ZoneDungeon = r.ZoneDungeon != 0; s.ZoneLihzhardTemple = r.ZoneLihzhardTemple != 0; s.ZoneGranite = r.ZoneGranite != 0; s.ZoneMarble = r.ZoneMarble != 0;
			s.ZoneSandstorm = r.ZoneSandstorm != 0; s.ZoneTowerSolar = r.ZoneTowerSolar != 0; s.ZoneTowerVortex = r.ZoneTowerVortex != 0; s.ZoneTowerNebula = r.ZoneTowerNebula != 0; s.ZoneTowerStardust = r.ZoneTowerStardust != 0;
			s.ZoneOldOneArmy = r.ZoneOldOneArmy != 0; s.ZoneWaterCandle = r.ZoneWaterCandle != 0; s.ZonePeaceCandle = r.ZonePeaceCandle != 0; s.ZoneShadowCandle = r.ZoneShadowCandle != 0;
		}
		// Written back: NPC.safeRangeX/Y (GetSpawnArea), NPC.mechQueen (SpawnBoss), NPC.noSpawnCycle (SpawnNPC).
		if (NPC.safeRangeX != r.World.SafeRangeX) NPC.safeRangeX = r.World.SafeRangeX;
		if (NPC.safeRangeY != r.World.SafeRangeY) NPC.safeRangeY = r.World.SafeRangeY;
		if (NPC.mechQueen != r.World.MechQueen) NPC.mechQueen = r.World.MechQueen;
		bool cycle = (r.World.World & (1UL << 21)) != 0;
		FieldInfo f = NpcStatic(ref _spawnNoSpawnCycleField, "noSpawnCycle");
		if (f != null && (bool)f.GetValue(null) != cycle) f.SetValue(null, cycle);
	}

	private static void PackSpawnPlayer(int index, ref NativeNpcSpawnPlayer p)
	{
		p = default;
		p.Index = -1;
		if (index < 0 || index >= PlayerSlots || Main.player[index] == null) return;
		Player player = Main.player[index];
		p.Index = index;
		uint z = 0;
		if (player.ZoneCorrupt) z |= 1u << 0;
		if (player.ZoneCrimson) z |= 1u << 1;
		if (player.ZoneHallow) z |= 1u << 2;
		if (player.ZoneJungle) z |= 1u << 3;
		if (player.ZoneSnow) z |= 1u << 4;
		if (player.ZoneGlowshroom) z |= 1u << 5;
		if (player.ZoneMeteor) z |= 1u << 6;
		if (player.ZoneGraveyard) z |= 1u << 7;
		if (player.ZoneDungeon) z |= 1u << 8;
		if (player.ZoneLihzhardTemple) z |= 1u << 9;
		if (player.ZoneSandstorm) z |= 1u << 10;
		if (player.ZoneTowerSolar) z |= 1u << 11;
		if (player.ZoneTowerVortex) z |= 1u << 12;
		if (player.ZoneTowerNebula) z |= 1u << 13;
		if (player.ZoneTowerStardust) z |= 1u << 14;
		if (player.ZoneOldOneArmy) z |= 1u << 15;
		if (player.ZoneWaterCandle) z |= 1u << 16;
		if (player.ZonePeaceCandle) z |= 1u << 17;
		if (player.ZoneShadowCandle) z |= 1u << 18;
		if (player.ZoneUndergroundDesert) z |= 1u << 19;
		if (player.ZoneSkyHeight) z |= 1u << 20;
		if (player.ZoneOverworldHeight) z |= 1u << 21;
		p.Zones = z;
		uint f = 0;
		if (player.insideUnbreakableWalls) f |= 1u << 0;
		if (player.killClothier) f |= 1u << 1;
		if (player.sunflower) f |= 1u << 2;
		if (player.invis) f |= 1u << 3;
		if (player.calmed) f |= 1u << 4;
		if (player.anglerSetSpawnReduction) f |= 1u << 5;
		if (player.active)
		{
			if (player.isNearFairy()) f |= 1u << 6;
			if (player.isNearNPC(398, NPC.MoonLordFightingDistance)) f |= 1u << 7;
		}
		if (Main.IsJourneyMode)
		{
			CreativePowers.SpawnRateSliderPerPlayerPower power = CreativePowerManager.Instance.GetPower<CreativePowers.SpawnRateSliderPerPlayerPower>();
			if (power != null && power.GetIsUnlocked())
			{
				if (power.GetShouldDisableSpawnsFor(index)) f |= 1u << 8;
				if (power.GetRemappedSliderValueFor(index, out float value)) { f |= 1u << 9; p.JourneyRemap = value; }
			}
		}
		if (Main.dualDungeonsSeed && player.insideUnbreakableWalls && DangerousDungeonCurse.GetProgressPlayerCanSafelyMatch() < DangerousDungeonCurse.GetProgressPlayerNeedsToMatch(player)) f |= 1u << 10;
		if (player.enemySpawns) f |= 1u << 11;
		if (player.scope) f |= 1u << 12;
		if (player.active) f |= 1u << 13;
		if (player.dead) f |= 1u << 14;
		p.Flags = f;
		p.PositionX = player.position.X; p.PositionY = player.position.Y; p.Width = player.width; p.Height = player.height;
		p.NearbyActiveNpcs = player.nearbyActiveNPCs; p.TownNpcs = player.townNPCs; p.AfkCounter = player.afkCounter; p.Luck = player.luck; p.StatLifeMax = player.statLifeMax;
		if (player.active)
		{
			p.ArmorHeadType = player.GetEffectiveArmor(0).type; p.ArmorBodyType = player.GetEffectiveArmor(1).type;
			Item held = player.selectedItem >= 0 && player.selectedItem < player.inventory.Length ? player.inventory[player.selectedItem] : null;
			p.SelectedItemType = held == null ? 0 : held.type;
		}
	}

	private static void PackSpawnWorld(ref NativeNpcSpawnWorld w)
	{
		ulong b = 0;
		if (Main.halloween) b |= 1UL << 0;
		if (Main.xMas) b |= 1UL << 1;
		if (Main.tenthAnniversaryWorld) b |= 1UL << 2;
		if (Main.dualDungeonsSeed) b |= 1UL << 3;
		if (Main.infectedSeed) b |= 1UL << 4;
		if (Main.teamBasedSpawnsSeed) b |= 1UL << 5;
		if (Main.notTheBeesWorld) b |= 1UL << 6;
		if (Main.drunkWorld) b |= 1UL << 7;
		if (Main.isThereAWorldSurface) b |= 1UL << 8;
		if (Main.IsItAHappyWindyDay) b |= 1UL << 9;
		if (Main.cloudBGActive != 0f) b |= 1UL << 10;
		if (Main.IsJourneyMode) b |= 1UL << 11;
		if (Main.slimeRain) b |= 1UL << 12;
		if (Main.dontStarveWorld) b |= 1UL << 13;
		if (Main.raining) b |= 1UL << 14;
		if (WorldGen.Skyblock.lowTiles) b |= 1UL << 15;
		if (WorldGen.shadowOrbSmashed) b |= 1UL << 16;
		if (Sandstorm.Happening) b |= 1UL << 17;
		if (DD2Event.Ongoing) b |= 1UL << 18;
		if (DD2Event.ReadyToFindBartender) b |= 1UL << 19;
		if (BirthdayParty.PartyIsUp) b |= 1UL << 20;
		FieldInfo cycle = NpcStatic(ref _spawnNoSpawnCycleField, "noSpawnCycle");
		if (cycle != null && (bool)cycle.GetValue(null)) b |= 1UL << 21;
		if (NPC.Spawner.fairyLog) b |= 1UL << 22;
		if (NPC.TooWindyForButterflies) b |= 1UL << 23;
		if (NPC.DownedAnyPreHardmodeBoss) b |= 1UL << 24;
		if (Main.CurrentFrameFlags.AnyActiveBossNPC) b |= 1UL << 25;
		if (Main.getGoodWorld) b |= 1UL << 26;
		if (Main.pumpkinMoon) b |= 1UL << 27;
		if (Main.snowMoon) b |= 1UL << 28;
		w.World = b;
		ulong g = 0;
		if (NPC.downedBoss1) g |= 1UL << 0;
		if (NPC.downedBoss2) g |= 1UL << 1;
		if (NPC.downedBoss3) g |= 1UL << 2;
		if (NPC.downedPlantBoss) g |= 1UL << 3;
		if (NPC.downedGolemBoss) g |= 1UL << 4;
		if (NPC.downedMechBossAny) g |= 1UL << 5;
		if (NPC.downedMechBoss1) g |= 1UL << 6;
		if (NPC.downedMechBoss2) g |= 1UL << 7;
		if (NPC.downedMechBoss3) g |= 1UL << 8;
		if (NPC.downedMartians) g |= 1UL << 9;
		if (NPC.downedGoblins) g |= 1UL << 10;
		if (NPC.savedAngler) g |= 1UL << 16;
		if (NPC.savedBartender) g |= 1UL << 17;
		if (NPC.savedGoblin) g |= 1UL << 18;
		if (NPC.savedWizard) g |= 1UL << 19;
		if (NPC.savedMech) g |= 1UL << 20;
		if (NPC.savedStylist) g |= 1UL << 21;
		if (NPC.savedTaxCollector) g |= 1UL << 22;
		if (NPC.savedGolfer) g |= 1UL << 23;
		if (NPC.unlockedSlimeOldSpawn) g |= 1UL << 32;
		if (NPC.unlockedSlimeYellowSpawn) g |= 1UL << 33;
		if (NPC.unlockedSlimePurpleSpawn) g |= 1UL << 34;
		w.Progress = g;
		w.InvasionX = Main.invasionX; w.InvasionType = Main.invasionType; w.InvasionDelay = Main.invasionDelay; w.InvasionSize = Main.invasionSize; w.InvasionSizeStart = Main.invasionSizeStart;
		w.MoonPhase = Main.moonPhase; w.WofNpcIndex = Main.wofNPCIndex; w.UnderworldLayer = Main.UnderworldLayer; w.MaxWorldViewX = Main.MaxWorldViewSize.X; w.MaxWorldViewY = Main.MaxWorldViewSize.Y;
		w.NumClouds = Main.numClouds; w.WindSpeedTarget = Main.windSpeedTarget; w.CloudAlpha = Main.cloudAlpha; w.ActivePlayers = Main.CurrentFrameFlags.ActivePlayersCount;
		w.MechQueen = NPC.mechQueen;
		FieldInfo maxSpawns = NpcStatic(ref _defaultMaxSpawnsField, "defaultMaxSpawns"), spawnRate = NpcStatic(ref _defaultSpawnRateField, "defaultSpawnRate");
		w.DefaultMaxSpawns = maxSpawns == null ? 5 : (int)maxSpawns.GetValue(null);
		w.DefaultSpawnRate = spawnRate == null ? 600 : (int)spawnRate.GetValue(null);
		w.SafeRangeX = NPC.safeRangeX; w.SafeRangeY = NPC.safeRangeY; w.SWidth = NPC.sWidth; w.SHeight = NPC.sHeight;
		w.SpawnSpaceX = NPC.Spawner.spawnSpaceX; w.SpawnSpaceY = NPC.Spawner.spawnSpaceY; w.BeachDistance = WorldGen.beachDistance; w.OceanDistance = WorldGen.oceanDistance;
		w.GoldCritterChance = NPC.goldCritterChance; w.FireFlyChance = NPC.fireFlyChance; w.FireFlyMultiple = NPC.fireFlyMultiple; w.FireFlyFriendly = NPC.fireFlyFriendly;
		w.ButterflyChance = NPC.butterflyChance; w.StinkBugChance = NPC.stinkBugChance; w.WaveNumber = NPC.waveNumber; w.MoonLordFightingDistance = NPC.MoonLordFightingDistance; w.StarfallBoost = Star.starfallBoost;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Spawn CALLs (npc/update.rs NPC_CALL_FIND_SPAWN_TILE..): Spawner methods by their wrapper (native when admitted).

	private static bool ExecuteSpawnCall(ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		NPC.Spawner s = _spawnCurrent;
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3], a4 = c.Ints[4], a5 = c.Ints[5], a6 = c.Ints[6];
		switch (c.Ints[0])
		{
			case NpcCall.FindSpawnTile:
			{
				if (s == null || a1 < 0 || a1 >= PlayerSlots || Main.player[a1] == null) return false;
				bool found = s.FindSpawnTile(Main.player[a1], out int x, out int y, out bool xRange);
				_spawnCallOut = true; _spawnCallX = x; _spawnCallY = y; _spawnCallXRange = xRange ? 1 : 0;
				SetBool(ref result, found);
				return true;
			}
			case NpcCall.PostCheckSpawnTile:
				if (s == null) return false;
				SetBool(ref result, SpawnerDelegate<Func<NPC.Spawner, int, int, int, int, bool>>("PostCheckChosenSpawnTile", typeof(int), typeof(int), typeof(int), typeof(int))(s, a1, a2, a3, a4));
				return true;
			case NpcCall.SetSpawnFlagsForTile:
				if (s == null) return false;
				s.SetSpawnFlagsForChosenTile(a1, a2, a3, a4, a5);
				return true;
			case NpcCall.SpawnAnNpc:
				if (s == null) return false;
				s.SpawnAnNPC(a1, a2, a3, a4, a5 != 0, a6);
				InvalidateContext();
				return true;
			case NpcCall.SpawnBoss:
				NPC.SpawnBoss(a1, a2, a3, a4, c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3]);
				InvalidateContext();
				return true;
			case NpcCall.SpawnSkeletron:
				NPC.SpawnSkeletron(a1, a2 != 0);
				InvalidateContext();
				return true;
			default: return false;
		}
	}

	private static readonly System.Collections.Generic.Dictionary<string, Delegate> _spawnerDelegates = new System.Collections.Generic.Dictionary<string, Delegate>();

	private static T SpawnerDelegate<T>(string name, params Type[] parameters) where T : class
	{
		if (_spawnerDelegates.TryGetValue(name, out Delegate d)) return d as T;
		MethodInfo method = typeof(NPC.Spawner).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, parameters, null);
		if (method == null) throw new MissingMethodException("NPC.Spawner", name);
		d = Delegate.CreateDelegate(typeof(T), method);
		_spawnerDelegates[name] = d;
		return d as T;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The kit's services (165000..=165999, npc/update/spawn_kit.rs).

	private static void ServiceSpawnKit(ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case KitSpawnNatural:
			{
				int x = c.Ints[1], y = c.Ints[2], type = c.Ints[3];
				int num = NPC.NewNPC(NPC.GetSpawnSourceForNaturalSpawn(), x, y, type, c.Ints[4], c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[5]);
				NPC nPC = Main.npc[num];
				if (Main.dualDungeonsSeed && (double)y > Main.worldSurface * 16.0 && y < Main.UnderworldLayer * 16)
				{
					ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.InScreenDungeonSpawn, new ParticleOrchestraSettings
					{
						PositionInWorld = new Vector2(x, y),
						MovementVector = new Vector2(nPC.width, nPC.height),
						UniqueInfoPiece = type
					});
				}
				result.IntValue = num;
				InvalidateContext();
				handled = true;
				break;
			}
			case KitSyncNewlySpawned:
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC nPC = Main.npc[i];
					if (nPC.active && nPC.spawnNeedsSyncing) NetMessage.SendData(23, -1, -1, null, i);
				}
				handled = true;
				break;
			case KitRevengeCheckRespawns:
				NPC.RevengeManager.CheckRespawns();
				InvalidateContext();
				handled = true;
				break;
			case KitSelectPlayer:
				handled = true; // the repack after the command packs spawner.player for spawner.player_index
				break;
			case KitHasAwoken:
				// Index 200 (NewNPC found no free slot) is the spare Main.npc[200]: pristine still announces it.
				if (c.Ints[1] < 0 || c.Ints[1] > Main.maxNPCs) return;
				ChatHelper.BroadcastChatMessage(NetworkText.FromKey("Announcement.HasAwoken", Main.npc[c.Ints[1]].GetTypeNetName()), ChatColors.BossOrEvent);
				handled = true;
				break;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Spawn unit families: one partial pair per unit, implemented in NpcUnit<N><Name>.cs (ids npc_unit_id(N, n) =
	// 150000 + N * 1000 + n, N = 9..14). They get the managed Spawner of the pump (never null inside a spawn pump).

	static partial void PresentationUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);

	private static void PresentationSpawnUnits(ref NativeNpcCommand c, ref bool handled)
	{
		if (_spawnDepth == 0 || c.Ints[0] < 159000 || c.Ints[0] > 165999) return;
		NPC.Spawner s = _spawnCurrent;
		if (!handled) PresentationUnit9(s, ref c, ref handled);
		if (!handled) PresentationUnit10(s, ref c, ref handled);
		if (!handled) PresentationUnit11(s, ref c, ref handled);
		if (!handled) PresentationUnit12(s, ref c, ref handled);
		if (!handled) PresentationUnit13(s, ref c, ref handled);
		if (!handled) PresentationUnit14(s, ref c, ref handled);
	}

	private static void ServiceSpawnUnits(ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (_spawnDepth == 0 || c.Ints[0] < 159000 || c.Ints[0] > 165999) return;
		NPC.Spawner s = _spawnCurrent;
		if (!handled) ServiceSpawnKit(ref c, ref result, ref handled);
		if (!handled) ServiceUnit9(s, ref c, ref result, ref handled);
		if (!handled) ServiceUnit10(s, ref c, ref result, ref handled);
		if (!handled) ServiceUnit11(s, ref c, ref result, ref handled);
		if (!handled) ServiceUnit12(s, ref c, ref result, ref handled);
		if (!handled) ServiceUnit13(s, ref c, ref result, ref handled);
		if (!handled) ServiceUnit14(s, ref c, ref result, ref handled);
	}
}
