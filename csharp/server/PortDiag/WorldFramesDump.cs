using System;
using System.IO;
using Terraria.IO;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Platform step 5c (plans/67-world-layers.md): WORLD_FRAMES_DUMP=<path> frames the loaded world with vanilla's own code
// and writes every tile's frames, for the Rust port's frame-by-frame comparison (trs_world, example frame_compare).
// At the first oracle tick it:
//   1. resets every tile to the world file's contents (ClearEverything, then WorldFile.LoadWorldTiles on the file the
//      server loaded, opened read-only), so both sides start from the same state;
//   2. reseeds Main.rand (WorldGen.genRand is Main.rand) with WORLD_FRAMES_SEED (default 12345);
//   3. runs WorldGen.Reframe(i, j, resetFrame: true) over every section's bounds plus a one-tile border, sections
//      column-major (x outer), tiles column-major, as WorldGen.SectionTileFrame does;
//   4. writes, per tile column-major, frameX, frameY (i16), wallFrameX / 36, wallFrameY / 36, frameNumber,
//      wallFrameNumber, then the type (u16) and an active byte: 12 bytes per tile, after a header of width and
//      height (i32).
// The run's world state is changed in memory afterwards (harness only); the world file is never written.
internal static class WorldFramesDump
{
	private static bool _done;

	internal static void Run()
	{
		if (_done) return;
		_done = true;
		string path = Environment.GetEnvironmentVariable("WORLD_FRAMES_DUMP");
		if (string.IsNullOrEmpty(path)) return;
		int seed = int.TryParse(Environment.GetEnvironmentVariable("WORLD_FRAMES_SEED"), out int s) ? s : 12345;
		var watch = System.Diagnostics.Stopwatch.StartNew();
		for (int i = 0; i < Main.maxTilesX; i++)
			for (int j = 0; j < Main.maxTilesY; j++)
				Main.tile[i, j].ClearEverything();
		using (var stream = new FileStream(Main.worldPathName, FileMode.Open, FileAccess.Read, FileShare.Read))
		using (var reader = new BinaryReader(stream))
		{
			if (!WorldFile.LoadFileFormatHeader(reader, out bool[] importance, out int[] positions))
			{
				Console.WriteLine("[WORLD-FRAMES] cannot read the file header");
				return;
			}
			stream.Position = positions[1];
			WorldFile.LoadWorldTiles(reader, importance);
		}
		Main.rand = new UnifiedRandom(seed);
		int sectionsX = (Main.maxTilesX + 199) / 200, sectionsY = (Main.maxTilesY + 149) / 150;
		for (int sx = 0; sx < sectionsX; sx++)
			for (int sy = 0; sy < sectionsY; sy++)
			{
				WorldGen.GetSectionBounds(sx, sy, sx, sy, out int x0, out int x1, out int y0, out int y1);
				for (int i = x0 - 1; i < x1 + 1; i++)
					for (int j = y0 - 1; j < y1 + 1; j++)
						WorldGen.Reframe(i, j, resetFrame: true);
			}
		using (var output = new BinaryWriter(File.Create(path)))
		{
			output.Write(Main.maxTilesX);
			output.Write(Main.maxTilesY);
			for (int i = 0; i < Main.maxTilesX; i++)
				for (int j = 0; j < Main.maxTilesY; j++)
				{
					Tile t = Main.tile[i, j];
					output.Write(t.frameX);
					output.Write(t.frameY);
					output.Write((byte)(t.wallFrameX() / 36));
					output.Write((byte)(t.wallFrameY() / 36));
					output.Write(t.frameNumber());
					output.Write(t.wallFrameNumber());
					output.Write(t.type);
					output.Write((byte)(t.active() ? 1 : 0));
					output.Write((byte)0);
				}
		}
		Console.WriteLine("[WORLD-FRAMES] dump: " + Main.maxTilesX + "x" + Main.maxTilesY + " seed " + seed + " in " + watch.ElapsedMilliseconds + " ms to " + path);
	}
}
