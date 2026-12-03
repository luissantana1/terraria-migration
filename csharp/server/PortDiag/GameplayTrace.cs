using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace Terraria.PortDiag;

// The automated gameplay test's recorder (VALIDATION_RULES.md; tools/gameplay-compare.py compares two traces).
// GAMEPLAY_TRACE=<path> writes one JSON line per oracle tick with what a player can observe of the game, not its bits:
// * "p": each active player: slot, position, velocity, life, mana, dead, the held item's type, itemAnimation;
// * "npc" / "proj" / "item": active counts by type (items: total stack by type);
// * "ev": the tick's events, found by comparing with the previous tick: NPC deaths and spawns by type, projectile
//   spawns by type, item spawns by type (stack), player deaths;
// * "tiles": every 60 ticks, a hash of the tiles of the census arena (PLAYER_CENSUS) or of a box around player 0.
// GAMEPLAY_PERTURB=n (harness only) draws n extra numbers from Main.rand at tick 100: an otherwise identical run with an
// independent random future, so several runs give the spread of random outcomes (drops, coins) to compare against.
// Read-only otherwise. The same scenario (the census, ORACLE_INPUT) runs on the vanilla path (no native flags) and on the port, and
// the comparer checks deterministic outcomes tightly and random ones statistically.
internal static class GameplayTrace
{
	private static int _state;
	private static StreamWriter _out;
	private static int[] _npcType = new int[201], _projType = new int[1001], _itemType = new int[401];
	private static bool[] _playerDead = new bool[256];
	private static long _lines;

	private static bool On
	{
		get
		{
			if (_state == 0)
			{
				string path = Environment.GetEnvironmentVariable("GAMEPLAY_TRACE");
				_state = string.IsNullOrEmpty(path) ? -1 : 1;
				if (_state == 1) _out = new StreamWriter(path, false, new UTF8Encoding(false));
			}
			return _state == 1;
		}
	}

	internal static void Tick(long tick)
	{
		if (!On) return;
		if (tick == 100 && int.TryParse(Environment.GetEnvironmentVariable("GAMEPLAY_PERTURB"), out int perturb))
		{
			// Every update phase has its own stream (Main.SwapRandom); perturb them all, and Main.rand.
			var field = typeof(Main).GetField("_rngs", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public);
			var streams = new List<Terraria.Utilities.UnifiedRandom> { Main.rand };
			if (field?.GetValue(null) is System.Collections.IDictionary d)
				foreach (System.Collections.DictionaryEntry kv in d) if (kv.Value is Terraria.Utilities.UnifiedRandom r) streams.Add(r);
			foreach (var r in streams) for (int k = 0; k < perturb; k++) r.Next();
			Console.WriteLine("[GAMEPLAY-TRACE] perturbed " + streams.Count + " random streams by " + perturb + " draws at tick 100");
		}
		var sb = new StringBuilder(512);
		sb.Append("{\"t\":").Append(tick).Append(",\"p\":[");
		bool first = true;
		for (int i = 0; i < 255; i++)
		{
			Player p = Main.player[i];
			if (p == null || !p.active) continue;
			if (!first) sb.Append(',');
			first = false;
			Item held = p.inventory[p.selectedItem];
			sb.Append('[').Append(i).Append(',').Append(F(p.position.X)).Append(',').Append(F(p.position.Y)).Append(',')
				.Append(F(p.velocity.X)).Append(',').Append(F(p.velocity.Y)).Append(',').Append(p.statLife).Append(',')
				.Append(p.statMana).Append(',').Append(p.dead ? 1 : 0).Append(',').Append(held?.type ?? 0).Append(',')
				.Append(p.itemAnimation).Append(']');
		}
		sb.Append(']');

		var npc = new SortedDictionary<int, int>();
		var npcDeath = new SortedDictionary<int, int>();
		var npcSpawn = new SortedDictionary<int, int>();
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			int now = n != null && n.active ? n.netID : 0;
			if (now != 0) Add(npc, now, 1);
			int before = _npcType[i];
			if (before != now)
			{
				if (before != 0) Add(npcDeath, before, 1);
				if (now != 0) Add(npcSpawn, now, 1);
			}
			_npcType[i] = now;
		}
		var proj = new SortedDictionary<int, int>();
		var projSpawn = new SortedDictionary<int, int>();
		for (int i = 0; i < Main.maxProjectiles; i++)
		{
			Projectile j = Main.projectile[i];
			int now = j != null && j.active ? j.type : 0;
			if (now != 0) Add(proj, now, 1);
			if (now != 0 && now != _projType[i]) Add(projSpawn, now, 1);
			_projType[i] = now;
		}
		var item = new SortedDictionary<int, int>();
		var itemSpawn = new SortedDictionary<int, int>();
		for (int i = 0; i < 400; i++)
		{
			WorldItem w = Main.item[i];
			int now = w != null && w.active ? w.type : 0;
			if (now != 0) Add(item, now, w.stack);
			if (now != 0 && now != _itemType[i]) Add(itemSpawn, now, w.stack);
			_itemType[i] = now;
		}
		int playerDeaths = 0;
		for (int i = 0; i < 255; i++)
		{
			Player p = Main.player[i];
			bool dead = p != null && p.active && p.dead;
			if (dead && !_playerDead[i]) playerDeaths++;
			_playerDead[i] = dead;
		}
		sb.Append(",\"npc\":"); Map(sb, npc);
		sb.Append(",\"proj\":"); Map(sb, proj);
		sb.Append(",\"item\":"); Map(sb, item);
		sb.Append(",\"ev\":{\"npcDeath\":"); Map(sb, npcDeath);
		sb.Append(",\"npcSpawn\":"); Map(sb, npcSpawn);
		sb.Append(",\"projSpawn\":"); Map(sb, projSpawn);
		sb.Append(",\"itemSpawn\":"); Map(sb, itemSpawn);
		sb.Append(",\"playerDeath\":").Append(playerDeaths).Append('}');
		if (tick % 60 == 0) sb.Append(",\"tiles\":\"").Append(TileHash().ToString("x16")).Append('"');
		sb.Append('}');
		_out.WriteLine(sb.ToString());
		_lines++;
	}

	internal static void Close()
	{
		if (_state != 1 || _out == null) return;
		_out.Flush();
		_out.Dispose();
		_out = null;
		Console.WriteLine("[GAMEPLAY-TRACE] " + _lines + " ticks written");
	}

	private static void Add(SortedDictionary<int, int> d, int key, int n)
	{
		d[key] = d.TryGetValue(key, out int v) ? v + n : n;
	}

	private static void Map(StringBuilder sb, SortedDictionary<int, int> d)
	{
		sb.Append('{');
		bool first = true;
		foreach (var kv in d)
		{
			if (!first) sb.Append(',');
			first = false;
			sb.Append('"').Append(kv.Key).Append("\":").Append(kv.Value);
		}
		sb.Append('}');
	}

	private static string F(float v) => v.ToString("R", System.Globalization.CultureInfo.InvariantCulture);

	// FNV-1a over the tiles of the census arena (or a box around player 0): type, active, wall, liquid amount and type,
	// frame, slope and half brick.
	private static ulong TileHash()
	{
		int x0, y0, x1, y1;
		if (!PlayerCensus.ArenaBox(out x0, out y0, out x1, out y1))
		{
			Player p = Main.player[0];
			int cx = (int)(p.Center.X / 16f), cy = (int)(p.Center.Y / 16f);
			x0 = cx - 60; x1 = cx + 60; y0 = cy - 40; y1 = cy + 40;
		}
		x0 = Math.Max(0, x0); y0 = Math.Max(0, y0); x1 = Math.Min(Main.maxTilesX - 1, x1); y1 = Math.Min(Main.maxTilesY - 1, y1);
		ulong h = 14695981039346656037UL;
		void Mix(int v) { h ^= (uint)v; h *= 1099511628211UL; }
		for (int x = x0; x <= x1; x++)
			for (int y = y0; y <= y1; y++)
			{
				Tile t = Main.tile[x, y];
				if (t == null) { Mix(-1); continue; }
				Mix(t.active() ? t.type : -2);
				Mix(t.wall);
				Mix(t.liquid);
				Mix(t.liquidType());
				Mix(t.slope());
				Mix(t.halfBrick() ? 1 : 0);
			}
		return h;
	}
}
