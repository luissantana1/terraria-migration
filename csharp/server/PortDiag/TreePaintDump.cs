using System;
using System.IO;
using System.Text;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// Platform step 7g2 slice a (plans/69-entities-dust-backgrounds-shaders.md): TREE_PAINT_DUMP=<path> writes the paint
// settings vanilla selects for every tile type and style, every wall type, the foliage and cage-top settings, and the
// pass index map (Main.ConvertPaintIdToTileShaderIndex for every paint id, special-group flag and wall-hack flag), once,
// at the first oracle tick, for tools/gen-tile-paint.py to turn into rust/crates/trs_world/src/draw/paint_settings.rs.
// Floats are written as their bit patterns, so the port's values are exact. Read-only.
internal static class TreePaintDump
{
	private static bool _done;

	internal static void Run()
	{
		if (_done) return;
		_done = true;
		string path = Environment.GetEnvironmentVariable("TREE_PAINT_DUMP");
		if (string.IsNullOrEmpty(path)) return;
		var sb = new StringBuilder();
		sb.Append("TileID.Count ").Append(TileID.Count).Append('\n');
		sb.Append("WallID.Count ").Append(WallID.Count).Append('\n');
		for (int t = 0; t < TileID.Count; t++)
			for (int s = 0; s < 8; s++)
				sb.Append("tile ").Append(t).Append(' ').Append(s).Append(' ').Append(Set(TreePaintSystemData.GetTileSettings(t, s))).Append('\n');
		for (int w = 0; w < WallID.Count; w++)
			sb.Append("wall ").Append(w).Append(' ').Append(Set(TreePaintSystemData.GetWallSettings(w))).Append('\n');
		for (int f = 0; f < 31; f++)
			for (int s = 0; s < 8; s++)
				sb.Append("foliage ").Append(f).Append(' ').Append(s).Append(' ').Append(Set(TreePaintSystemData.GetTreeFoliageSettings(f, s))).Append('\n');
		sb.Append("cage ").Append(Set(TreePaintSystemData.GetCageTopSettings())).Append('\n');
		for (int p = 0; p < 32; p++)
			for (int sp = 0; sp < 2; sp++)
				for (int hk = 0; hk < 2; hk++)
					sb.Append("index ").Append(p).Append(' ').Append(sp).Append(' ').Append(hk).Append(' ')
						.Append(Main.ConvertPaintIdToTileShaderIndex(p, sp != 0, hk != 0)).Append('\n');
		File.WriteAllText(path, sb.ToString());
		Console.WriteLine("[TREE_PAINT_DUMP] wrote " + path);
	}

	// `special wallHacks invert hueTestOffset minHue maxHue minSat maxSat`, the floats as int32 bit patterns.
	private static string Set(TreePaintingSettings s)
	{
		return (s.UseSpecialGroups ? 1 : 0) + " " + (s.UseWallShaderHacks ? 1 : 0) + " " + (s.InvertSpecialGroupResult ? 1 : 0) + " "
			+ Bits(s.HueTestOffset) + " " + Bits(s.SpecialGroupMinimalHueValue) + " " + Bits(s.SpecialGroupMaximumHueValue) + " "
			+ Bits(s.SpecialGroupMinimumSaturationValue) + " " + Bits(s.SpecialGroupMaximumSaturationValue);
	}

	private static int Bits(float f)
	{
		return BitConverter.SingleToInt32Bits(f);
	}
}
