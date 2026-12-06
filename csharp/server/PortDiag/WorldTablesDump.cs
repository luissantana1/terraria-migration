using System;
using System.IO;
using System.Reflection;
using System.Text;
using Terraria.ID;

namespace Terraria.PortDiag;

// Platform step 5b (plans/67-world-layers.md): WORLD_TABLES_DUMP=<path> writes every tile and wall content table the
// world code reads, once, at the first oracle tick (after Main.Initialize and SetStaticDefaults have run), for
// tools/gen-world-tables.py to turn into rust/crates/trs_world/src/tables.rs. Found by reflection, so nothing is
// picked by hand: every static primitive array on Main named tile* or wall* whose length is TileID.Count or
// WallID.Count, Main.tileMerge as pairs, and every primitive array in TileID.Sets and WallID.Sets with their nested
// classes. One line per table: `name kind count v0 v1 ...` (kind bool or int; bool? tables are int, -1 for null);
// `Main.tileMerge pairs n a,b ...`.
// Read-only.
internal static class WorldTablesDump
{
	private static bool _done;

	internal static void Run()
	{
		if (_done) return;
		_done = true;
		string path = Environment.GetEnvironmentVariable("WORLD_TABLES_DUMP");
		if (string.IsNullOrEmpty(path)) return;
		var sb = new StringBuilder();
		int tables = 0;
		sb.Append("TileID.Count int 1 ").Append(TileID.Count).Append('\n');
		sb.Append("WallID.Count int 1 ").Append(WallID.Count).Append('\n');
		foreach (FieldInfo f in typeof(Main).GetFields(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static))
		{
			if (!f.Name.StartsWith("tile") && !f.Name.StartsWith("wall")) continue;
			if (f.GetValue(null) is Array a && a.Rank == 1 && (a.Length == TileID.Count || a.Length == WallID.Count) && Line(sb, "Main." + f.Name, a)) tables++;
		}
		var pairs = new StringBuilder();
		int n = 0;
		for (int i = 0; i < Main.tileMerge.Length; i++)
			for (int j = 0; j < Main.tileMerge[i].Length; j++)
				if (Main.tileMerge[i][j]) { pairs.Append(' ').Append(i).Append(',').Append(j); n++; }
		sb.Append("Main.tileMerge pairs ").Append(n).Append(pairs).Append('\n');
		tables++;
		tables += Nested(sb, typeof(TileID.Sets), "TileID.Sets");
		tables += Nested(sb, typeof(WallID.Sets), "WallID.Sets");
		File.WriteAllText(path, sb.ToString());
		Console.WriteLine("[WORLD-TABLES] dump: " + tables + " tables to " + path);
	}

	private static int Nested(StringBuilder sb, Type t, string prefix)
	{
		int tables = 0;
		foreach (FieldInfo f in t.GetFields(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static))
			if (f.GetValue(null) is Array a && a.Rank == 1 && Line(sb, prefix + "." + f.Name, a)) tables++;
		foreach (Type nested in t.GetNestedTypes(BindingFlags.Public | BindingFlags.NonPublic))
			tables += Nested(sb, nested, prefix + "." + nested.Name);
		return tables;
	}

	private static bool Line(StringBuilder sb, string name, Array a)
	{
		Type e = a.GetType().GetElementType();
		// bool? tables (TileID.Sets.DrawTileInSolidLayer) are ints: -1 null, 0 false, 1 true.
		string kind = e == typeof(bool) ? "bool" : (e == typeof(int) || e == typeof(short) || e == typeof(ushort) || e == typeof(byte) || e == typeof(sbyte) || e == typeof(bool?)) ? "int" : null;
		if (kind == null) return false;
		sb.Append(name).Append(' ').Append(kind).Append(' ').Append(a.Length);
		for (int i = 0; i < a.Length; i++)
		{
			object v = a.GetValue(i);
			sb.Append(' ').Append(v == null ? -1 : v is bool b ? (b ? 1 : 0) : Convert.ToInt32(v));
		}
		sb.Append('\n');
		return true;
	}
}
