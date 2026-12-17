// plan 71, T4 (sub-step 9a3b): the vanilla input-profile probe. It runs PlayerInput.Initialize, dumps Profiles and
// OriginalProfiles (the presets as Reset writes them), then, when INPUT_PROFILE is set, copies that profile file into the
// probe's save folder, runs PlayerInput.Load and PlayerInput.Save on the copy, dumps the loaded Profiles and copies the
// saved file to INPUT_PROFILE_OUT. The Rust side (trs_input::player_input_profiles tests and presets_gen) prints the
// same lines; the comparison is a plain diff of the dump files.
//
// Environment:
//   INPUT_PROFILE=<path to a COPY of an input profiles.json>   optional. Never the real file (decision D13): the probe
//                                                              only reads and writes the copy in its save folder.
//   INPUT_PROFILE_OUT=<path>                                   where the saved copy goes (required with INPUT_PROFILE).
// Run it in a scratch folder: the save path is <current directory>/save. Not built or run in 9a3b: the build script
// tools/build-input-profile-probe.sh exists and is not run until the user says so.
//
// Output lines (one per item, fields separated by a tab; names joined by ','; a null selection prints "-"):
//   SELECTED<TAB><name>                 PlayerInput selected profile after Initialize
//   PROFILE<TAB>init|load<TAB><profile name><TAB>show<TAB><allow editing 0|1><TAB><hotbar radial hold time>
//   ORIGINAL<TAB><profile name><TAB><mode int><TAB><trigger><TAB><names>   for OriginalProfiles after Initialize
//   BINDING<TAB>init<TAB><profile name><TAB><mode int><TAB><trigger><TAB><names>   for Profiles after Initialize
//   BINDING<TAB>load<TAB>...            the same for Profiles after PlayerInput.Load (only with INPUT_PROFILE)
//   LOADED<TAB>selected<TAB><name>      PlayerInput selected profile after Load
// Keys are printed in KeyStatus order (the dictionary's enumeration order in this vanilla build).
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Terraria.GameInput;
using Terraria.IO;

namespace Terraria.PortDiag;

public static class InputProfileProbeProgram
{
	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		// The embedded libraries load from the exe's manifest resources, as in InputProbeProgram.
		AppDomain.CurrentDomain.AssemblyResolve += (object sender, ResolveEventArgs sargs) =>
		{
			string resourceName = new AssemblyName(sargs.Name).Name + ".dll";
			string text = Array.Find(typeof(Program).Assembly.GetManifestResourceNames(), (string element) => element.EndsWith(resourceName));
			if (text == null) return null;
			using Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(text);
			byte[] array = new byte[stream.Length];
			stream.Read(array, 0, array.Length);
			return Assembly.Load(array);
		};

		RunProfiles(save);
	}

	// Separate method: the JIT loads Main (with its ReLogic fields) when it compiles a method that uses them, so this must run
	// after the resolver in Main is set (as DrawRecordProbe's RunGame does).
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunProfiles(string save)
	{
		// Constructing the game creates vanilla's Main instance; it is not run (no window).
		using (var game = new DrawProbeGame())
		{
			// Terraria.Main.InputProfiles is the file that PlayerInput.Initialize hooks (Main.cs 68013 builds it in the game's setup).
			Terraria.Main.InputProfiles = new Preferences(Path.Combine(save, "input profiles.json"));
			PlayerInput.Initialize();
			Console.WriteLine("SELECTED\t" + (PlayerInput.CurrentProfile != null ? PlayerInput.CurrentProfile.Name : "-"));
			DumpProfiles("init", PlayerInput.Profiles, "BINDING");
			DumpOriginals(PlayerInput.OriginalProfiles);

			string input = Environment.GetEnvironmentVariable("INPUT_PROFILE");
			string output = Environment.GetEnvironmentVariable("INPUT_PROFILE_OUT");
			if (!string.IsNullOrEmpty(input))
			{
				if (string.IsNullOrEmpty(output))
				{
					Console.Error.WriteLine("INPUT_PROFILE_OUT is not set");
					Environment.ExitCode = 2;
					return;
				}
				string copy = Path.Combine(save, "input profiles.json");
				File.Copy(input, copy, true);
				Terraria.Main.InputProfiles = new Preferences(copy);
				PlayerInput.Load();
				DumpProfiles("load", PlayerInput.Profiles, "BINDING");
				Console.WriteLine("LOADED\tselected\t" + (PlayerInput.CurrentProfile != null ? PlayerInput.CurrentProfile.Name : "-"));
				PlayerInput.Save();
				File.Copy(copy, output, true);
			}
		}
	}

	private static void DumpProfiles(string phase, Dictionary<string, PlayerInputProfile> profiles, string tag)
	{
		foreach (KeyValuePair<string, PlayerInputProfile> p in profiles)
		{
			Console.WriteLine("PROFILE\t" + phase + "\t" + p.Key + "\tshow\t" + (p.Value.AllowEditing ? "1" : "0") + "\t" + p.Value.HotbarRadialHoldTimeRequired);
			DumpTables(tag, phase, p.Key, p.Value);
		}
	}

	private static void DumpOriginals(Dictionary<string, PlayerInputProfile> originals)
	{
		foreach (KeyValuePair<string, PlayerInputProfile> p in originals)
		{
			DumpTables("ORIGINAL", "init", p.Key, p.Value);
		}
	}

	private static void DumpTables(string tag, string phase, string name, PlayerInputProfile profile)
	{
		foreach (KeyValuePair<InputMode, KeyConfiguration> mode in profile.InputModes)
		{
			foreach (KeyValuePair<string, List<string>> trigger in mode.Value.KeyStatus)
			{
				string names = trigger.Value.Count == 0 ? "-" : string.Join(",", trigger.Value);
				string line = tag == "ORIGINAL"
					? "ORIGINAL\t" + name + "\t" + (int)mode.Key + "\t" + trigger.Key + "\t" + names
					: tag + "\t" + phase + "\t" + name + "\t" + (int)mode.Key + "\t" + trigger.Key + "\t" + names;
				Console.WriteLine(line);
			}
		}
	}
}
