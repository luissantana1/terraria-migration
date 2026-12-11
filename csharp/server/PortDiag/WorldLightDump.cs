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
// Plan 69, 7g6 s4: LIGHT_LIGHTS=<LIGHT_RECORD tsv> adds the lights of tick LIGHT_LIGHTS_TICK (default 0) to each area's engine before
// its blur (Lighting.AddLight's engine call, so vanilla's own ApplyPerFrameLights applies them). LIGHT_SEQ_HZ="144,360" with
// LIGHT_SEQ_AREA="x,y,w,h" and LIGHT_SEQ_TICKS="t1,t2,..." (ticks of the tsv, one per game update, cycling) also writes
// <path>.seq: the engine driven by render frames at each rate (60 updates a second; the scan on frame % 4 == 2, the blur and present on
// frame % 4 == 3 as ProcessArea does, Main.GameUpdateCount set before each frame, each new update's lights added to the engine),
// the presented map after every blur. The format: the case count (i32), then per case hz, frames, x, y, w, h (i32) and per frame
// the update count (i32), a blurred flag (i32) and, if blurred, w*h cells of R, G, B (f32), column-major.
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

		string lightsPath = Environment.GetEnvironmentVariable("LIGHT_LIGHTS");
		if (string.IsNullOrEmpty(lightsPath)) lightsPath = null;
		long lightsTick = long.TryParse(Environment.GetEnvironmentVariable("LIGHT_LIGHTS_TICK"), out long lt) ? lt : 0;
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
			if (lightsPath != null)
			{
				typeof(Main).GetField("_gameUpdateCount", Any).SetValue(null, 1000u);
				foreach (var l in ReadLights(lightsPath, lightsTick)) engine.AddLight(l.x, l.y, l.c);
			}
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
		if (lightsPath != null && !string.IsNullOrEmpty(Environment.GetEnvironmentVariable("LIGHT_SEQ_HZ"))) WriteSequence(path + ".seq", lightsPath, seeds);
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

	private static System.Collections.Generic.List<(int x, int y, Vector3 c)> ReadLights(string path, long tick)
	{
		var list = new System.Collections.Generic.List<(int x, int y, Vector3 c)>();
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		foreach (string line in File.ReadLines(path))
		{
			string[] f = line.Split('\t');
			if (f.Length < 9 || f[0] != "L" || long.Parse(f[1], ic) != tick) continue;
			list.Add((int.Parse(f[4], ic), int.Parse(f[5], ic), new Vector3(float.Parse(f[6], ic), float.Parse(f[7], ic), float.Parse(f[8], ic))));
		}
		return list;
	}

	private static void WriteSequence(string path, string lightsPath, ulong[] seeds)
	{
		int[] hz = Array.ConvertAll(Environment.GetEnvironmentVariable("LIGHT_SEQ_HZ").Split(','), int.Parse);
		int[] r = Array.ConvertAll(Environment.GetEnvironmentVariable("LIGHT_SEQ_AREA").Split(','), int.Parse);
		long[] ticks = Array.ConvertAll(Environment.GetEnvironmentVariable("LIGHT_SEQ_TICKS").Split(','), long.Parse);
		int frames = int.TryParse(Environment.GetEnvironmentVariable("LIGHT_SEQ_FRAMES"), out int fr) ? fr : 48;
		var perTick = new System.Collections.Generic.Dictionary<long, System.Collections.Generic.List<(int x, int y, Vector3 c)>>();
		foreach (long tk in ticks) perTick[tk] = ReadLights(lightsPath, tk);
		using var output = new BinaryWriter(File.Create(path));
		output.Write(hz.Length);
		foreach (int rate in hz)
		{
			var engine = new LightingEngine();
			Type t = typeof(LightingEngine);
			object scanner = t.GetField("_tileScanner", Any).GetValue(engine);
			scanner.GetType().GetField("_random", Any).SetValue(scanner, new FastRandom(seeds[0]));
			typeof(LightMap).GetField("_random", Any).SetValue(t.GetField("_workingLightMap", Any).GetValue(engine), new FastRandom(seeds[1]));
			typeof(LightMap).GetField("_random", Any).SetValue(t.GetField("_activeLightMap", Any).GetValue(engine), new FastRandom(seeds[2]));
			var rect = new Rectangle(r[0], r[1], r[2], r[3]);
			// The first frame of the cycle is the scan (state 2): the cycle starts at frame 2 of 4.
			uint added = 0;
			var map = (LightMap)null;
			output.Write(rate); output.Write(frames);
			Rectangle area = default;
			var body = new System.Collections.Generic.List<(uint count, bool blurred, Vector3[] cells)>();
			for (int f = 2; f < frames + 2; f++)
			{
				uint count = (uint)((long)f * 60 / rate) + 1;
				while (added < count)
				{
					added++;
					foreach (var l in perTick[ticks[(added - 1) % ticks.Length]]) engine.AddLight(l.x, l.y, l.c);
				}
				typeof(Main).GetField("_gameUpdateCount", Any).SetValue(null, count);
				bool blurred = false;
				Vector3[] cells = null;
				if (f % 4 == 2) t.GetMethod("ProcessScan", Any).Invoke(engine, new object[] { rect });
				else if (f % 4 == 3)
				{
					t.GetMethod("ProcessBlur", Any).Invoke(engine, null);
					t.GetMethod("Present", Any).Invoke(engine, null);
					map = (LightMap)t.GetField("_activeLightMap", Any).GetValue(engine);
					area = (Rectangle)t.GetField("_activeProcessedArea", Any).GetValue(engine);
					cells = new Vector3[area.Width * area.Height];
					for (int x = 0; x < area.Width; x++) for (int y = 0; y < area.Height; y++) cells[x * area.Height + y] = map[x, y];
					blurred = true;
				}
				body.Add((count, blurred, cells));
			}
			output.Write(area.X); output.Write(area.Y); output.Write(area.Width); output.Write(area.Height);
			foreach (var fb in body)
			{
				output.Write(fb.count); output.Write(fb.blurred ? 1 : 0);
				if (fb.blurred) foreach (Vector3 c in fb.cells) { output.Write(c.X); output.Write(c.Y); output.Write(c.Z); }
			}
		}
		Console.WriteLine("[WORLD-LIGHT] sequence dump: rates " + string.Join(",", hz) + " to " + path);
	}

	private static ulong[] Parse(string s, ulong[] fallback)
	{
		if (string.IsNullOrEmpty(s)) return fallback;
		return Array.ConvertAll(s.Split(','), ulong.Parse);
	}
}
