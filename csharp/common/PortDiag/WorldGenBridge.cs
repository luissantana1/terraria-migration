using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using Terraria.GameContent.UI.States;
using Terraria.IO;
using Terraria.Localization;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag;

// Plan 74, 15-9: new worlds are made by the native generator (`rust/crates/trs_worldgen`), the program `trs_worldgen` next to the game's exe or at
// TRS_WORLDGEN. The rewriter mode `worldgen-native` puts `TryGenerate` in front of the two `WorldGen.GenerateWorld` calls that make a player's
// world and `TryWrite` in front of `WorldFile.SaveWorld_Version2`, so folders, backups and the check of the written file stay vanilla's.
// NATIVE_WORLDGEN=0, a missing program, a debugging controller or a failure leave the world to the managed generator.
public static class WorldGenBridge
{
	private static byte[] _file;

	private static string Program()
	{
		if (Environment.GetEnvironmentVariable("NATIVE_WORLDGEN") == "0") return null;
		string path = Environment.GetEnvironmentVariable("TRS_WORLDGEN");
		if (string.IsNullOrEmpty(path)) path = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "trs_worldgen");
		return File.Exists(path) ? path : null;
	}

	public static bool TryGenerate(GenerationProgress progress, WorldGenerator.Controller controller)
	{
		_file = null;
		string program = controller == null ? Program() : null;
		if (program == null) return false;
		WorldGen.generatingWorld = WorldGen.isGeneratingOrLoadingWorld = true;
		// The loading texts of these two seeds.
		WorldGen.drunkWorldGen = WorldGenerationOptions.Get<WorldSeedOption_Drunk>().Enabled;
		WorldGen.notTheBees = WorldGenerationOptions.Get<WorldSeedOption_NotTheBees>().Enabled;
		WorldGen.getGoodWorldGen = WorldGenerationOptions.Get<WorldSeedOption_ForTheWorthy>().Enabled;
		try
		{
			WorldFileData world = Main.ActiveWorldFileData;
			Console.WriteLine("Creating world natively - Seed: {0}, Width: {1}, Height: {2}, Evil: {3}, Difficulty: {4}", world.SeedText, Main.maxTilesX, Main.maxTilesY, WorldGen.WorldGenParam_Evil, Main.GameMode);
			Stopwatch time = Stopwatch.StartNew();
			_file = Run(program, world, progress ?? new GenerationProgress());
			if (_file == null) return false;
			Console.WriteLine("[WORLDGEN] native world, {0} bytes, {1} ms", _file.Length, time.ElapsedMilliseconds);
			Main.WorldFileMetadata = FileMetadata.FromCurrentSettings(FileType.World);
			Main.NotifyOfEvent(Terraria.GameContent.GameNotificationType.WorldGen);
			return true;
		}
		catch (Exception e)
		{
			_file = null;
			Console.WriteLine("[WORLDGEN] native generator failed, the managed one takes over: " + e.Message);
			return false;
		}
		finally
		{
			// As the end of `GenerateWorld`; if the managed generator takes over it sets them again.
			WorldGen.generatingWorld = WorldGen.isGeneratingOrLoadingWorld = false;
			WorldGen.drunkWorldGen = WorldGen.notTheBees = WorldGen.getGoodWorldGen = false;
		}
	}

	/// The first save after a native generation writes its file; every other save is the managed writer's.
	public static bool TryWrite(BinaryWriter writer)
	{
		byte[] file = _file;
		if (file == null) return false;
		_file = null;
		writer.Write(file);
		return true;
	}

	private static byte[] Run(string program, WorldFileData world, GenerationProgress progress)
	{
		var start = new ProcessStartInfo(program) { UseShellExecute = false, RedirectStandardInput = true, RedirectStandardOutput = true };
		using (Process p = Process.Start(start))
		{
			try
			{
				byte[] choices = new UTF8Encoding(false).GetBytes(Choices(world));
				p.StandardInput.BaseStream.Write(choices, 0, choices.Length);
				p.StandardInput.BaseStream.Flush();
				Stream o = p.StandardOutput.BaseStream;
				progress.TotalWeight = 1.0;
				while (true)
				{
					string[] l = Line(o).Split('\t');
					if (l[0] == "p")
					{
						// `GenerationProgress` adds up the weights of the passes; here the share of the whole comes ready-made.
						progress.CurrentPassWeight = 0.0;
						progress.TotalWeightedProgress = double.Parse(l[1], CultureInfo.InvariantCulture);
						progress.Value = double.Parse(l[2], CultureInfo.InvariantCulture);
						if (l[3] != "") progress.Message = Language.GetTextValue(l[3]);
						continue;
					}
					if (l[0] != "done") { Console.WriteLine("[WORLDGEN] native generator: " + string.Join(" ", l) + "; the managed one takes over"); return null; }
					var file = new byte[int.Parse(l[2])];
					for (int at = 0; at < file.Length; )
					{
						int n = o.Read(file, at, file.Length - at);
						if (n <= 0) throw new EndOfStreamException("the world file is cut short");
						at += n;
					}
					world.WorldId = int.Parse(l[1]);
					return file;
				}
			}
			finally { try { if (!p.HasExited) p.StandardInput.Close(); } catch { } }
		}
	}

	private static string Line(Stream s)
	{
		var b = new List<byte>();
		for (int c = s.ReadByte(); c != '\n'; c = s.ReadByte())
		{
			if (c < 0) throw new EndOfStreamException("it ended without an answer");
			b.Add((byte)c);
		}
		return Encoding.UTF8.GetString(b.ToArray());
	}

	private static string Plain(string s) { return (s ?? "").Replace("\\", "\\\\").Replace("\n", "\\n").Replace("\r", "\\r").Replace("\t", "\\t"); }

	private static string Choices(WorldFileData world)
	{
		var b = new StringBuilder();
		Action<string, object> put = (k, v) => b.Append(k).Append('\t').Append(Convert.ToString(v, CultureInfo.InvariantCulture)).Append('\n');
		DateTime now = DateTime.Now;
		put("width", Main.maxTilesX); put("height", Main.maxTilesY); put("seed", world.Seed); put("evil", WorldGen.WorldGenParam_Evil); put("mode", Main.GameMode);
		put("month", now.Month); put("day", now.Day);
		put("special", string.Join(",", WorldGenerationOptions.Options.Where(o => o.Enabled && !(o is WorldSeedOption_Normal)).Select(o => o.GetType().Name.Substring("WorldSeedOption_".Length))));
		put("secret", string.Join(",", typeof(WorldGen.SecretSeed).GetFields(BindingFlags.Static | BindingFlags.Public)
			.Where(f => f.FieldType == typeof(WorldGen.SecretSeed) && ((WorldGen.SecretSeed)f.GetValue(null)).Enabled).Select(f => f.Name)));
		put("name", Plain(Main.worldName == "" ? "World" : Main.worldName)); put("seedtext", Plain(world.SeedText)); put("id", string.Concat(world.UniqueId.ToByteArray().Select(x => x.ToString("x2"))));
		put("created", world.CreationTime.ToBinary()); put("saved", DateTime.UtcNow.ToBinary());
		var categories = (Dictionary<string, List<string>>)typeof(LanguageManager).GetField("_categoryGroupedKeys", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(LanguageManager.Instance);
		foreach (KeyValuePair<string, List<string>> c in categories)
		{
			if (c.Key != "Epitaph" && !c.Key.Contains("Names")) continue;
			for (int i = 0; i < c.Value.Count; i++)
			{
				string text = Plain(Language.GetTextValue(c.Key + "." + c.Value[i]));
				put("word", c.Key + ":" + i + "\t" + text);
				put("word", c.Key + "." + c.Value[i] + "\t" + text);
			}
		}
		return b.Append("go\n").ToString();
	}
}
