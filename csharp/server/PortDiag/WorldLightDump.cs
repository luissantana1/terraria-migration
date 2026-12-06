using System;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Graphics.Light;
using Terraria.IO;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Platform step 6c (plans/68-lighting.md): WORLD_LIGHT_DUMP=<path> runs vanilla's own colour lighting engine headless
// on the loaded world and writes its light maps, for the Rust port's cell-by-cell comparison (trs_world, example
// light_compare). At the first oracle tick it:
//   1. resets the tiles to the world file (as WorldFramesDump does) and frames every section with Main.rand seeded
//      WORLD_FRAMES_SEED (default 12345), so the frames equal the port's Framer::frame_all;
//   2. sets the scene inputs the scanner reads to fixed values (tileColor from LIGHT_TILE_COLOR "r,g,b", default
//      255,255,255; mouseTextColor 255; Disco 255,0,0; GlobalTimeWrappedHourly 0; shimmerDarken 0; liquidAlpha
//      [1, 0, ...]; waterStyle 0; SceneState decays 1);
//   3. for each area in LIGHT_AREAS ("x,y,w,h;x,y,w,h", tile coordinates of a screen area), makes a new
//      LightingEngine, seeds its scanner and both light maps' FastRandoms (LIGHT_SEEDS "s,a,b", default 1,2,3), runs
//      its private ProcessScan(area), ProcessBlur(), Present() and writes the presented map.
// Output: the area count (i32), then per area x, y, w, h of the processed (inflated) area (i32) and w*h cells
// column-major of R, G, B (f32) and the mask (byte). Harness only: the world file is never written.
internal static class WorldLightDump
{
	private static bool _done;
	private const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;

	internal static void Run()
	{
		if (_done) return;
		_done = true;
		string path = Environment.GetEnvironmentVariable("WORLD_LIGHT_DUMP");
		if (string.IsNullOrEmpty(path)) return;
		int frameSeed = int.TryParse(Environment.GetEnvironmentVariable("WORLD_FRAMES_SEED"), out int fs) ? fs : 12345;
		ulong[] seeds = Parse(Environment.GetEnvironmentVariable("LIGHT_SEEDS"), new ulong[] { 1, 2, 3 });
		ulong[] tc = Parse(Environment.GetEnvironmentVariable("LIGHT_TILE_COLOR"), new ulong[] { 255, 255, 255 });
		string areas = Environment.GetEnvironmentVariable("LIGHT_AREAS") ?? "";

		for (int i = 0; i < Main.maxTilesX; i++)
			for (int j = 0; j < Main.maxTilesY; j++)
				Main.tile[i, j].ClearEverything();
		using (var stream = new FileStream(Main.worldPathName, FileMode.Open, FileAccess.Read, FileShare.Read))
		using (var reader = new BinaryReader(stream))
		{
			WorldFile.LoadFileFormatHeader(reader, out bool[] importance, out int[] positions);
			stream.Position = positions[1];
			WorldFile.LoadWorldTiles(reader, importance);
		}
		Main.rand = new UnifiedRandom(frameSeed);
		int sectionsX = (Main.maxTilesX + 199) / 200, sectionsY = (Main.maxTilesY + 149) / 150;
		for (int sx = 0; sx < sectionsX; sx++)
			for (int sy = 0; sy < sectionsY; sy++)
			{
				WorldGen.GetSectionBounds(sx, sy, sx, sy, out int x0, out int x1, out int y0, out int y1);
				for (int i = x0 - 1; i < x1 + 1; i++)
					for (int j = y0 - 1; j < y1 + 1; j++)
						WorldGen.Reframe(i, j, resetFrame: true);
			}

		Main.tileColor = new Color((int)tc[0], (int)tc[1], (int)tc[2], 255);
		Main.mouseTextColor = 255;
		Main.DiscoR = 255; Main.DiscoG = 0; Main.DiscoB = 0;
		Main.GlobalTimeWrappedHourly = 0f;
		Main.shimmerDarken = 0f;
		for (int k = 0; k < Main.liquidAlpha.Length; k++) Main.liquidAlpha[k] = k == 0 ? 1f : 0f;
		Main.waterStyle = 0;
		Main.SceneState.airLightDecay = 1f;
		Main.SceneState.solidLightDecay = 1f;

		var list = areas.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries);
		using var output = new BinaryWriter(File.Create(path));
		output.Write(list.Length);
		foreach (string a in list)
		{
			int[] r = Array.ConvertAll(a.Split(','), int.Parse);
			var engine = new LightingEngine();
			Type t = typeof(LightingEngine);
			object scanner = t.GetField("_tileScanner", Any).GetValue(engine);
			scanner.GetType().GetField("_random", Any).SetValue(scanner, new FastRandom(seeds[0]));
			object working = t.GetField("_workingLightMap", Any).GetValue(engine);
			object active = t.GetField("_activeLightMap", Any).GetValue(engine);
			typeof(LightMap).GetField("_random", Any).SetValue(working, new FastRandom(seeds[1]));
			typeof(LightMap).GetField("_random", Any).SetValue(active, new FastRandom(seeds[2]));
			t.GetMethod("ProcessScan", Any).Invoke(engine, new object[] { new Rectangle(r[0], r[1], r[2], r[3]) });
			t.GetMethod("ProcessBlur", Any).Invoke(engine, null);
			t.GetMethod("Present", Any).Invoke(engine, null);
			var map = (LightMap)t.GetField("_activeLightMap", Any).GetValue(engine);
			var area = (Rectangle)t.GetField("_activeProcessedArea", Any).GetValue(engine);
			output.Write(area.X); output.Write(area.Y); output.Write(area.Width); output.Write(area.Height);
			for (int x = 0; x < area.Width; x++)
				for (int y = 0; y < area.Height; y++)
				{
					Vector3 c = map[x, y];
					output.Write(c.X); output.Write(c.Y); output.Write(c.Z);
					output.Write((byte)map.GetMask(x, y));
				}
		}
		// LIGHT_SKY_DUMP=<path>: Main.SetBackColor + ApplyColorOfTheSkiesToTiles over a sweep of times (every 300 ticks
		// of day and night, each moon phase at night), default InfoToSetBackColor: per line day, time, moon phase, then
		// sky, sun, moon RGBA and tile RGB.
		string skyPath = Environment.GetEnvironmentVariable("LIGHT_SKY_DUMP");
		if (!string.IsNullOrEmpty(skyPath))
		{
			var sb = new System.Text.StringBuilder();
			MethodInfo setBack = typeof(Main).GetMethod("SetBackColor", Any);
			MethodInfo apply = typeof(Main).GetMethod("ApplyColorOfTheSkiesToTiles", Any);
			bool dayWas = Main.dayTime; double timeWas = Main.time; int moonWas = Main.moonPhase;
			foreach (bool day in new[] { true, false })
				for (int phase = 0; phase < (day ? 1 : 8); phase++)
					for (double time = 0; time < (day ? 54000.0 : 32400.0); time += 300.0)
					{
						Main.dayTime = day; Main.time = time; Main.moonPhase = phase;
						object[] args = { new Main.InfoToSetBackColor(), null, null };
						setBack.Invoke(null, args);
						apply.Invoke(null, null);
						Color sky = Main.ColorOfTheSkies, sun = (Color)args[1], moon = (Color)args[2];
						sb.Append(day ? 1 : 0).Append(' ').Append(time).Append(' ').Append(phase)
							.Append(' ').Append(sky.R).Append(' ').Append(sky.G).Append(' ').Append(sky.B).Append(' ').Append(sky.A)
							.Append(' ').Append(sun.R).Append(' ').Append(sun.G).Append(' ').Append(sun.B).Append(' ').Append(sun.A)
							.Append(' ').Append(moon.R).Append(' ').Append(moon.G).Append(' ').Append(moon.B).Append(' ').Append(moon.A)
							.Append(' ').Append(Main.tileColor.R).Append(' ').Append(Main.tileColor.G).Append(' ').Append(Main.tileColor.B).Append('\n');
					}
			Main.dayTime = dayWas; Main.time = timeWas; Main.moonPhase = moonWas;
			File.WriteAllText(skyPath, sb.ToString());
			Console.WriteLine("[WORLD-LIGHT] sky dump to " + skyPath + "; horizon renderer " + (Main.instance?.HorizonRenderer?.GetType().Name ?? "null"));
		}
		Console.WriteLine("[WORLD-LIGHT] dump: " + list.Length + " areas, seeds " + string.Join(",", seeds) + " to " + path);
	}

	private static ulong[] Parse(string s, ulong[] fallback)
	{
		if (string.IsNullOrEmpty(s)) return fallback;
		return Array.ConvertAll(s.Split(','), ulong.Parse);
	}
}
