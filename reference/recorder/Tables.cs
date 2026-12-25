// STATE_DUMP_TICKS=tables: two tables of the native client that are derived from the game and never committed (tools/gen-map-legend.sh,
// tools/gen-bestiary-entries.sh): DIR/maplegend.tsv (tile, style, name on the map) and DIR/bestiary.tsv (BestiaryDump.cs).
using System;
using System.Collections.Generic;
using System.IO;
using Terraria.Map;

namespace Terraria.PortDiag;

internal static class Tables
{
	internal static void Write(string dir)
	{
		Environment.SetEnvironmentVariable("BESTIARY_DUMP", Path.Combine(dir, "bestiary.tsv"));
		BestiaryDump.Run(Main.BestiaryDB);
		// The server's flag leaves the names out.
		Main.dedServ = false;
		MapHelper.Initialize();
		var lines = new List<string>();
		int[] options = (int[])typeof(MapHelper).GetField("tileOptionCounts", Recorder.All).GetValue(null);
		for (int tile = 0; tile < options.Length; tile++)
			for (int style = 0; style < options[tile]; style++)
			{
				string text = Lang.GetMapObjectName(MapHelper.TileToLookup(tile, style));
				if (!string.IsNullOrEmpty(text)) lines.Add(tile + "\t" + style + "\t" + text.Replace("\\", "\\\\").Replace("\n", "\\n").Replace("\r", "\\r").Replace("\t", "\\t"));
			}
		File.WriteAllText(Path.Combine(dir, "maplegend.tsv"), string.Join("\n", lines) + "\n");
	}
}
