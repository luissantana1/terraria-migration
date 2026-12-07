using System;
using System.Collections.Generic;
using Terraria.ID;

namespace Terraria.PortDiag;

// N28-005: the NPC AI census, modelled on ProjectileCensus.cs. With NPC_AI_CENSUS=1 (in an NPC-live arm) this spawns
// every NPC type through NPC.NewNPC, 40 types per 20-tick batch starting at tick 5, so they run through the real update
// loop, and reports per AI style how many AI calls went native, how many ran managed and how many native calls failed.
// Types 1..NPCID.Count-1 come first, then the negative netIDs (-1..-65; NPC_AI_CENSUS_NETIDS=0 leaves them out).
// NPC_AI_CENSUS_STYLES=a,b keeps only types of those styles. Every batch first removes (active = false) every NPC that
// was not active when the census started: the previous batch, and whatever it spawned (boss parts, minions).
internal static unsafe partial class NpcBridge
{
	private static readonly long[] _censusNative = new long[256], _censusManaged = new long[256], _censusFailures = new long[256];
	private static bool[] _npcCensusKeep;
	private static List<int> _npcCensusTypes;
	private static int _npcCensusCursor, _npcCensusSpawned, _npcCensusSpawnFailed, _npcCensusSkipped, _npcCensusRemoved;
	private static readonly SortedSet<int> _npcCensusStyles = new SortedSet<int>();
	private const int NpcCensusFirstTick = 5, NpcCensusBatch = 40, NpcCensusBatchTicks = 20;

	// Types pristine itself throws on when spawned bare (found by census runs; each is counted as skipped).
	private static readonly HashSet<int> NpcCensusPristineThrows = new HashSet<int> { };

	private static void CensusCount(int style, bool native)
	{
		if (style < 0 || style >= _censusNative.Length) return;
		if (native) _censusNative[style]++; else _censusManaged[style]++;
	}

	private static void CensusFailure(int style)
	{
		if (style >= 0 && style < _censusFailures.Length) _censusFailures[style]++;
	}

	private static int[] CensusStyleFilter()
	{
		string only = PortDiagEnv.Get("NPC_AI_CENSUS_STYLES");
		if (string.IsNullOrEmpty(only)) return null;
		List<int> styles = new List<int>();
		foreach (string part in only.Split(',')) if (int.TryParse(part.Trim(), out int s)) styles.Add(s);
		return styles.ToArray();
	}

	internal static void AiCensusTick(long tick)
	{
		NpcFrameFixture.Tick(tick); // plan 69, 7c part 2 step 4: the frame interaction fixture (NPC_FRAME_FIXTURE=1)
		if (PortDiagEnv.Get("NPC_AI_CENSUS") != "1" || tick < NpcCensusFirstTick || (tick - NpcCensusFirstTick) % NpcCensusBatchTicks != 0) return;
		if (_npcCensusTypes == null)
		{
			_npcCensusKeep = new bool[Main.maxNPCs];
			for (int i = 0; i < Main.maxNPCs; i++) _npcCensusKeep[i] = Main.npc[i] != null && Main.npc[i].active;
			_npcCensusTypes = new List<int>();
			for (int t = 1; t < NPCID.Count; t++) _npcCensusTypes.Add(t);
			if (PortDiagEnv.Get("NPC_AI_CENSUS_NETIDS") != "0") for (int t = -1; t > NPCID.NegativeIDCount; t--) _npcCensusTypes.Add(t);
		}
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			if (_npcCensusKeep[i] || Main.npc[i] == null || !Main.npc[i].active) continue;
			Main.npc[i].active = false;
			_npcCensusRemoved++;
		}
		InvalidateContext();
		int[] filter = CensusStyleFilter();
		int spawnedThisBatch = 0;
		while (spawnedThisBatch < NpcCensusBatch && _npcCensusCursor < _npcCensusTypes.Count)
		{
			int type = _npcCensusTypes[_npcCensusCursor++];
			if (NpcCensusPristineThrows.Contains(type)) { _npcCensusSkipped++; continue; }
			NPC probe = new NPC();
			try { probe.SetDefaults(type); }
			catch (Exception) { _npcCensusSkipped++; continue; }
			if (filter != null && Array.IndexOf(filter, probe.aiStyle) < 0) continue;
			int n = spawnedThisBatch++;
			int x = Main.spawnTileX * 16 + (n % 10 - 5) * 48;
			int y = (Main.spawnTileY - 8 - n / 10 * 4) * 16;
			try
			{
				int slot = NPC.NewNPC(NPC.GetSpawnSourceForNaturalSpawn(), x, y, type);
				if (slot >= 0 && slot < Main.maxNPCs && Main.npc[slot].active) { _npcCensusSpawned++; _npcCensusStyles.Add(Main.npc[slot].aiStyle); }
				else _npcCensusSpawnFailed++;
			}
			catch (Exception e)
			{
				_npcCensusSpawnFailed++;
				Console.Error.WriteLine("[NPC-CENSUS] spawn type=" + type + " threw " + e.GetType().Name + ": " + e.Message);
			}
		}
	}

	internal static void ReportAiCensus()
	{
		if (PortDiagEnv.Get("NPC_AI_CENSUS") != "1") return;
		long native = 0, managed = 0, failures = 0;
		List<string> nativeStyles = new List<string>(), failedStyles = new List<string>(), perStyle = new List<string>();
		for (int s = 0; s < _censusNative.Length; s++)
		{
			native += _censusNative[s]; managed += _censusManaged[s]; failures += _censusFailures[s];
			if (_censusNative[s] > 0) nativeStyles.Add(s.ToString());
			if (_censusFailures[s] > 0) failedStyles.Add(s.ToString());
			if (_censusNative[s] > 0 || _censusFailures[s] > 0) perStyle.Add(s + ":" + _censusNative[s] + "/" + _censusManaged[s] + "/" + _censusFailures[s]);
		}
		Console.WriteLine("[NPC-CENSUS] types=" + _npcCensusCursor + " spawned=" + _npcCensusSpawned + " spawnFailed=" + _npcCensusSpawnFailed + " skipped=" + _npcCensusSkipped + " styles=" + _npcCensusStyles.Count
			+ " nativeCalls=" + native + " managedCalls=" + managed + " failures=" + failures
			+ " nativeStyles=" + (nativeStyles.Count == 0 ? "none" : string.Join(",", nativeStyles)) + " failedStyles=" + (failedStyles.Count == 0 ? "none" : string.Join(",", failedStyles)));
		Console.WriteLine("[NPC-CENSUS] per style native/managed/failures: " + (perStyle.Count == 0 ? "none" : string.Join(" ", perStyle)) + " removed=" + _npcCensusRemoved);
		ReportUpdateCensus();
	}
}
