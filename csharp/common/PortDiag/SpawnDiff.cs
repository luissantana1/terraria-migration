using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;
using System.Text;
using Terraria.GameContent.Events;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// 10b-10b: the live comparison of the spawn units (npc/update/u9..u14, ABI 31) with vanilla's own code, on the capture host (event
// `spawndiff ROUNDS SEED`, tools/spawn-diff.sh). Every case draws one random state (world flags, Spawner fields, NPCs already there, a place
// in the real world) and runs it twice from the same Main.rand: natively and with NpcBridge._updateOff (all of vanilla's C#). The new NPCs,
// the Spawner's fields, the results and the stream's position must be equal. It wrecks the world's state and ends the process.
internal static class SpawnMut
{
	// Used by the mutation build only (tools/spawn-diff.sh with SPAWN_DIFF_MUTATE=1): every literal of vanilla's text goes through here.
	internal static int Cur = -1;
	internal static readonly bool[] Reached = new bool[20000];
	internal static int I(int id, int v) { Reached[id] = true; return id == Cur ? v + 1 : v; }
	internal static float F(int id, float v) { Reached[id] = true; return id == Cur ? v * 1.5f + 1f : v; }
	internal static double D(int id, double v) { Reached[id] = true; return id == Cur ? v * 1.5 + 0.1 : v; }
}

internal static class SpawnDiff
{
	private const BindingFlags All = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
	private static readonly int[] TileTypes = { 0, 1, 2, 22, 23, 25, 53, 59, 60, 70, 109, 112, 116, 117, 147, 161, 162, 163, 164, 189, 190, 195, 196, 199, 200, 203, 204, 225, 226, 232, 234, 367, 368, 396, 397, 460, 477, 492, 633, 661, 662 };
	private static readonly int[] Grass = { 2, 2, 2, 53, 53, 60, 109, 109, 147, 477, 492, 633, 23, 199 };
	private static readonly int[] WallTypes = { 0, 0, 0, 2, 62, 86, 87, 94, 95, 96, 97, 98, 99, 187, 216, 244 };
	private static readonly int[] Present = { 37, 37, 39, 50, 74, 85, 87, 105, 106, 109, 123, 216, 243, 250, 251, 290, 297, 298, 315, 325, 327, 341, 344, 345, 346, 354, 376, 395, 398, 399, 453, 463, 466, 467, 471, 473, 474, 475, 476, 477, 480, 483, 491, 510, 513, 520, 534, 541, 579, 589, 624, 629, 661, 685, 686, 690, 695, 696, 412, 418, 420, 421, 423, 424, 425, 426, 427, 429, 518, 583, 584, 585 };
	private static readonly int[] Bosses = { 4, 13, 35, 50, 125, 126, 127, 127, 127, 134, 222, 245, 266, 262, 370, 398, 439, 551, 636, 657, 662, 668, 87, 316, 82 };
	private static readonly string[] Names = { "SpawnAnNPC", "SetSpawnFlagsForChosenTile", "PostCheckChosenSpawnTile", "FindSpawnTile", "SpawnBoss", "SpawnOnPlayer", "SpawnWOF", "SpawnSkeletron", "SpawnNPC" };
	private static FieldInfo[] _spawner, _progress;
	private static MethodInfo _postCheck;
	private static Array _protected; // NPC.spawnSlotProtected
	private static FieldInfo _windy, _noCycle, _party, _gold, _rate; private static FieldInfo[] _chances; private static double _surface;
	private static void Give(Item item, int type) { if (item.type != type) item.SetDefaults(type); }

	private static bool Chance(Random r, double p) => r.NextDouble() < p;

	private static int Kind(int seed) { int k = new Random(seed * 7 + 3).Next(100); return k < 76 ? 0 : k < 82 ? 1 : k < 88 ? 2 : k < 90 ? 3 : k < 92 ? 4 : k < 94 ? 5 : k < 95 ? 6 : k < 96 ? 7 : 8; }

	/// Every input of a case from its seed, then the call; returns the observed outcome.
	private static string Case(int seed, bool native, Player p)
	{
		var r = new Random(seed);
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active || Main.npc[i].type != 0) Main.npc[i] = new NPC { whoAmI = i };
		Array.Clear(_protected, 0, _protected.Length);
		p.position = new Microsoft.Xna.Framework.Vector2(33519f, 3750f); p.velocity = default;
		int present = Chance(r, 0.5) ? 0 : r.Next(1, 7), one = 0; bool same = Chance(r, 0.4);
		for (int k = 0; k < present; k++) { int s = 150 + k; int ty = Present[r.Next(Present.Length)]; if (k == 0 || !same) one = ty; else ty = one; Main.npc[s] = new NPC { whoAmI = s, active = true, type = ty, netID = ty, npcSlots = 1f, position = p.position, width = 20, height = 20, life = 10, lifeMax = 10 }; }
		// world
		Main.hardMode = Chance(r, 0.5); Main.dayTime = Chance(r, 0.5); Main.bloodMoon = Chance(r, 0.1); Main.eclipse = Chance(r, 0.1);
		int ev = r.Next(20); Main.snowMoon = ev == 0; Main.pumpkinMoon = ev == 1; Main.slimeRain = ev == 2;
		Main.invasionType = Chance(r, 0.2) ? r.Next(1, 5) : 0; Main.invasionSize = Main.invasionType > 0 ? r.Next(1, 200) : 0; Main.invasionSizeStart = r.Next(80, 250); Main.invasionX = Main.spawnTileX;
		NPC.waveNumber = r.Next(1, 21);
		// A scene narrows the state towards one part of the chain (uniform randomness hardly reaches the event waves and the quiet surface).
		int scene = r.Next(16);
		if (scene <= 1) { Main.snowMoon = scene == 0; Main.pumpkinMoon = scene == 1; Main.dayTime = false; Main.invasionType = 0; if (Chance(r, 0.6)) { present = r.Next(1, 7); int ty = r.Next(6) switch { 0 => 344, 1 => 345, 2 => 346, 3 => 325, 4 => 327, _ => 315 }; for (int k = 0; k < 7; k++) { int sl = 150 + k; Main.npc[sl] = k >= present ? new NPC { whoAmI = sl } : new NPC { whoAmI = sl, active = true, type = ty, netID = ty, npcSlots = 1f, position = p.position, width = 20, height = 20, life = 10, lifeMax = 10 }; } } }
		else if (scene <= 11) { Main.snowMoon = Main.pumpkinMoon = Main.slimeRain = false; Main.invasionType = 0; if (scene != 11) Main.eclipse = false; }
		_gold.SetValue(null, Chance(r, 0.4) ? r.Next(1, 4) : 400); _rate.SetValue(null, Chance(r, 0.8) ? r.Next(10, 60) : 600); Main.invasionDelay = Chance(r, 0.1) ? 1 : 0;
		foreach (FieldInfo f in _chances) f.SetValue(null, Chance(r, 0.4) ? r.Next(1, 4) : r.Next(5, 90));
		Main.worldSurface = Chance(r, 0.02) ? 40.0 : _surface;
		bool plain = scene >= 2 && scene <= 11 && Chance(r, 0.6); Main.remixWorld = Chance(r, plain ? 0 : 0.12); Main.getGoodWorld = Chance(r, 0.12); Main.tenthAnniversaryWorld = Chance(r, 0.12); Main.dontStarveWorld = Chance(r, 0.08); Main.dualDungeonsSeed = Chance(r, plain ? 0 : 0.06); Main.infectedSeed = Chance(r, 0.05);
		Main.GameMode = r.Next(3); Main.halloween = Chance(r, 0.12); Main.xMas = Chance(r, 0.12); Main.raining = Chance(r, 0.3); Main.cloudBGActive = Chance(r, 0.3) ? 1f : 0f; Main.numClouds = r.Next(0, 200);
		Main.time = r.Next(0, Main.dayTime ? 54000 : 32400); Main.moonPhase = r.Next(8); Main.windSpeedTarget = (float)(r.NextDouble() * 1.6 - 0.8);
		Star.starfallBoost = Chance(r, 0.3) ? 3f : 1f; WorldGen.shadowOrbSmashed = Chance(r, 0.5); WorldGen.Skyblock.lowTiles = Chance(r, 0.08); NPC.Spawner.fairyLog = Chance(r, 0.3);
		Sandstorm.Happening = Chance(r, 0.2); _windy.SetValue(null, Chance(r, 0.2)); _party?.SetValue(null, Chance(r, 0.1));
		double done = r.NextDouble(); foreach (FieldInfo f in _progress) f.SetValue(null, Chance(r, done));
		NPC.mechQueen = Chance(r, 0.3) ? 120 : -1; Main.wofNPCIndex = -1; _noCycle.SetValue(null, false);
		// player
		int kind = Kind(seed);
		double zone = Chance(r, 0.3) ? 0 : Chance(r, 0.5) ? 0.04 : 0.15;
		int z = 0; for (int b = 0; b < 32; b++) if (Chance(r, zone)) z |= 1 << b;
		p.zone1 = (byte)z; p.zone2 = (byte)(z >> 8); p.zone3 = (byte)(z >> 16); p.zone4 = (byte)(z >> 24); p.zone5 = (byte)(Chance(r, 0.2) ? r.Next(256) : 0);
		p.luck = (float)(r.NextDouble() * 1.8 - 0.7); p.nearbyActiveNPCs = Chance(r, 0.5) ? 0f : r.Next(0, 20); p.statLifeMax = Chance(r, 0.4) ? 100 : r.Next(99, 200); p.invis = Chance(r, 0.2); p.calmed = Chance(r, 0.2); p.sunflower = Chance(r, 0.2); p.anglerSetSpawnReduction = Chance(r, 0.2); p.scope = Chance(r, 0.2); p.townNPCs = Chance(r, 0.4) ? r.Next(0, 5) : 0; p.enemySpawns = Chance(r, 0.5);
		Give(p.inventory[40], Chance(r, 0.15) ? 5663 : 0); Give(p.inventory[41], Chance(r, 0.15) ? 5664 : 0); int[] held = { 0, 0, 1254, 1299 }, head = { 0, 0, 238, 239 }, body = { 0, 4256, 1282, 1284, 1287, 1288 }; Give(p.inventory[p.selectedItem], held[r.Next(4)]); Give(p.armor[0], head[r.Next(4)]); Give(p.armor[1], body[r.Next(6)]);
		// place
		int x = Chance(r, 0.25) ? (Chance(r, 0.5) ? r.Next(60, 400) : Main.maxTilesX - r.Next(60, 400)) : r.Next(60, Main.maxTilesX - 60);
		int y = r.Next(4) switch { 0 => r.Next(60, (int)_surface), 1 => r.Next((int)_surface, (int)Main.rockLayer), 2 => r.Next((int)Main.rockLayer, Main.maxTilesY - 60), _ => r.Next(60, Main.maxTilesY - 60) };
		if (Chance(r, 0.7)) for (int k = 0; k < 60 && y < Main.maxTilesY - 60 && !WorldGen.SolidTile(x, y); k++) y++;
		if (scene <= 6) { y = r.Next(150, (int)_surface); for (int k = 0; k < 400 && !WorldGen.SolidTile(x, y); k++) y++; }
		p.position = new Microsoft.Xna.Framework.Vector2(Math.Max(50, Math.Min(Main.maxTilesX - 50, x + r.Next(-80, 81))) * 16, Math.Max(50, Math.Min(Main.maxTilesY - 50, y + r.Next(-30, 31))) * 16);
		var s0 = new NPC.Spawner();
		double pf = Chance(r, 0.4) ? 0.04 : Chance(r, 0.6) ? 0.12 : 0.35;
		foreach (FieldInfo f in _spawner)
		{
			if (f.FieldType == typeof(bool)) f.SetValue(s0, Chance(r, f.Name.StartsWith("ZoneTower") ? pf * 0.15 : f.Name == "surfaceSpawn" || f.Name == "deeperThanRockLayer" || f.Name == "underGround" ? 0.4 : f.Name == "dayTime" || f.Name == "raining" ? 0.45 : f.Name == "waterTile" || f.Name == "spawnFriendly" ? 0.15 : pf));
		}
		void Off(params string[] n) { foreach (FieldInfo f in _spawner) if (f.FieldType == typeof(bool) && Array.Exists(n, q => f.Name.StartsWith(q))) f.SetValue(s0, false); }
		if (scene <= 11) { Off("ZoneTower", "skyMob", "invaders", "spawnSpider", "spawnUndergroundDesert", "inDual", "tress", "dualD", "livingTree", "ZoneMeteor", "ZoneOldOne"); if (scene != 10) Off("ZoneDungeon"); else { s0.ZoneDungeon = true; s0.hardDungeon = Chance(r, 0.6); } }
		if (scene <= 6 || scene == 11) { s0.surfaceSpawn = true; s0.deeperThanRockLayer = false; }
		if (scene <= 1 || scene == 6) { s0.dayTime = false; if (scene == 6) Main.dayTime = false; }
		if (scene >= 2 && scene <= 5) { Off("Zone", "near"); s0.spawnFriendly = scene <= 3; s0.waterTile = Chance(r, 0.3); s0.raining = Chance(r, 0.25); }
		if (scene == 7) { Off("Zone", "near", "waterTile", "surface"); s0.deeperThanRockLayer = true; s0.isOcean = false; }
		if (scene == 8) { s0.waterTile = true; s0.isOcean = Chance(r, 0.6); s0.isBeach = Chance(r, 0.5); }
		if (scene == 11) { Main.eclipse = Main.dayTime = s0.dayTime = true; }
		s0.pX = (int)p.position.X / 16; s0.pY = (int)p.position.Y / 16; s0.luck = p.luck; s0.townNPCs = p.townNPCs;
		int tile = Chance(r, 0.4) ? Main.tile[x, y].type : scene >= 2 && scene <= 6 && Chance(r, 0.7) ? Grass[r.Next(Grass.Length)] : TileTypes[r.Next(TileTypes.Length)], wall = scene >= 2 && scene <= 6 && Chance(r, 0.6) ? 0 : Chance(r, 0.4) ? Main.tile[x, y - 1].wall : WallTypes[r.Next(WallTypes.Length)];
		bool xRange = Chance(r, 0.5); int boss = Bosses[r.Next(Bosses.Length)], target = Chance(r, 0.2) ? 255 : p.whoAmI; bool red = Chance(r, 0.3); float ai = r.Next(3);
		Main.rand = new UnifiedRandom(r.Next());
		NpcBridge.InvalidateContext();
		NpcBridge._updateOff = !native;
		var o = new StringBuilder();
		try
		{
			switch (kind)
			{
				case 0: s0.SpawnAnNPC(x, y, tile, wall, xRange, p.whoAmI); break;
				case 1: s0.SetSpawnFlagsForChosenTile(x, y, y, tile, wall); break;
				case 2: o.Append(_postCheck.Invoke(s0, new object[] { x, y, tile, wall })); break;
				case 3: o.Append(s0.FindSpawnTile(p, out int fx, out int fy, out bool fr)).Append(' ').Append(fx).Append(' ').Append(fy).Append(' ').Append(fr); break;
				case 4: NPC.SpawnBoss((int)p.position.X, (int)p.position.Y, boss, target, ai); break;
				case 5: NPC.SpawnOnPlayer(p.whoAmI, boss, ai); break;
				case 6: NPC.SpawnWOF(p.position); break;
				case 7: NPC.SpawnSkeletron(target, red); break;
				default: NPC.SpawnNPC(); break;
			}
		}
		catch (Exception e) { o.Append(" threw ").Append((e.InnerException ?? e).GetType().Name); }
		finally { NpcBridge._updateOff = false; }
		var ci = CultureInfo.InvariantCulture;
		for (int i = 0; i <= Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i]; if (n == null || !n.active) continue;
			o.Append(" | ").Append(i).Append(' ').Append(n.type).Append('/').Append(n.netID).Append(" @").Append(n.position.X.ToString("R", ci)).Append(',').Append(n.position.Y.ToString("R", ci)).Append(" v").Append(n.velocity.X.ToString("R", ci)).Append(',').Append(n.velocity.Y.ToString("R", ci));
			for (int a = 0; a < 4; a++) o.Append(' ').Append(n.ai[a].ToString("R", ci));
			o.Append(" t").Append(n.target).Append(" l").Append(n.timeLeft).Append(' ').Append(n.life);
		}
		o.Append(" # ").Append(NPC.mechQueen).Append(' ').Append(NPC.safeRangeX).Append(' ').Append(NPC.safeRangeY).Append(' ');
		if (kind < 4) foreach (FieldInfo f in _spawner) { object v = f.GetValue(s0); o.Append(v is bool b ? (b ? "1" : "0") : ";" + Convert.ToString(v, ci)); }
		o.Append(" r").Append(Main.rand.Next(1 << 30));
		return o.ToString();
	}

	private static long Failures() { long n = 0; for (int e = 144; e < 192; e++) n += NpcBridge._updFailures[e]; return n; }

	internal static void Run(Player p, int rounds, int seed0)
	{
		Type sp = typeof(NPC.Spawner);
		_spawner = Array.FindAll(sp.GetFields(All), f => !f.IsStatic && !f.IsLiteral);
		_progress = Array.FindAll(typeof(NPC).GetFields(All), f => f.IsStatic && f.FieldType == typeof(bool) && (f.Name.StartsWith("downed") || f.Name.StartsWith("saved") || f.Name.StartsWith("unlocked")));
		_postCheck = sp.GetMethod("PostCheckChosenSpawnTile", All);
		_protected = (Array)typeof(NPC).GetField("spawnSlotProtected", All).GetValue(null);
		_chances = Array.ConvertAll(new[] { "butterflyChance", "stinkBugChance", "fireFlyChance", "fireFlyMultiple", "fireFlyFriendly" }, n => typeof(NPC).GetField(n, All));
		_gold = typeof(NPC).GetField("goldCritterChance", All); _rate = typeof(NPC).GetField("defaultSpawnRate", All); _surface = Main.worldSurface;
		_windy = typeof(Main).GetField("_shouldUseWindyDayMusic", All); _noCycle = typeof(NPC).GetField("noSpawnCycle", All); _party = typeof(BirthdayParty).GetField("ManualParty", All) ?? typeof(BirthdayParty).GetField("GenuineParty", All);
		var watch = System.Diagnostics.Stopwatch.StartNew();
		long fail0 = Failures(); int bad = 0, threw = 0; var perKind = new int[Names.Length]; var types = new SortedDictionary<int, int>();
		int mutants = int.TryParse(Environment.GetEnvironmentVariable("SPAWN_DIFF_MUTANTS"), out int m) ? m : 0;
		var reach = new List<int>[mutants]; for (int i = 0; i < mutants; i++) reach[i] = new List<int>();
		var expect = new Dictionary<int, string>();
		for (int c = 0; c < rounds; c++)
		{
			int seed = seed0 + c, kind = Kind(seed);
			long f0 = Failures();
			string nat = Case(seed, true, p);
			bool failed = Failures() != f0;
			Array.Clear(SpawnMut.Reached, 0, SpawnMut.Reached.Length);
			string man = Case(seed, false, p);
			perKind[kind]++;
			if (man.Contains(" threw ")) threw++;
			else if (kind == 0) for (int i = 0; i < 150; i++) if (Main.npc[i].active) { types.TryGetValue(Main.npc[i].netID, out int t); types[Main.npc[i].netID] = t + 1; }
			if (nat != man || failed) { if (bad++ < 25) Console.WriteLine("[SPAWN-DIFF] " + (failed ? "FALLBACK " : "MISMATCH ") + Names[kind] + " seed " + seed + "\n  native  " + nat + "\n  vanilla " + man); }
			else for (int i = 0; i < mutants; i++) if (SpawnMut.Reached[i] && reach[i].Count < 25) { reach[i].Add(seed); expect[seed] = nat; }
		}
		Console.WriteLine("[SPAWN-DIFF] DONE cases " + rounds + " bad " + bad + " fallbacks " + (Failures() - fail0) + " threw (both) " + threw + " types " + types.Count + " in " + watch.Elapsed.TotalSeconds.ToString("0") + " s");
		for (int k = 0; k < Names.Length; k++) Console.Write((k == 0 ? "[SPAWN-DIFF] calls" : "") + " " + Names[k] + " " + perKind[k]);
		Console.WriteLine();
		Console.WriteLine("[SPAWN-DIFF] netIDs " + string.Join(" ", types.Keys));
		int killed = 0, unreached = 0;
		for (int i = 0; i < mutants; i++)
		{
			if (reach[i].Count == 0) { // every job has its own cases, so all jobs try all mutants and the script joins them
				 unreached++; Console.WriteLine("[SPAWN-MUT] UNREACHED " + i); continue; }
			bool dead = false;
			SpawnMut.Cur = i;
			foreach (int seed in reach[i]) if (Case(seed, false, p) != expect[seed]) { dead = true; break; }
			SpawnMut.Cur = -1;
			if (dead) killed++; else Console.WriteLine("[SPAWN-MUT] SURVIVED " + i + " cases " + reach[i].Count);
		}
		if (mutants > 0) Console.WriteLine("[SPAWN-MUT] DONE mutants " + mutants + " killed " + killed + " unreached " + unreached + " in " + watch.Elapsed.TotalSeconds.ToString("0") + " s");
		Console.Out.Flush();
		Environment.Exit(0);
	}
}
