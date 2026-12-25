// The recorder: a program of its own that loads the ORIGINAL TerrariaServer.exe, unpatched on disk, and writes what vanilla's code does for the native
// game's checks (StateDump.cs and the scenes). Built by tools/build-recorder.sh, run by tools/{play-ticks,life-calls,file-state,start-state,game-calls}.sh.
using System;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

public static class Recorder
{
	internal const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;

	[STAThread]
	public static void Main(string[] args)
	{
		Assembly game = Assembly.LoadFrom(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "TerrariaServer.exe"));
		// The libraries inside the game's file, found as the game's own start finds them (LinuxLaunch.Main).
		AppDomain.CurrentDomain.AssemblyResolve += (_, a) =>
		{
			string file = new AssemblyName(a.Name).Name + ".dll", name = Array.Find(game.GetManifestResourceNames(), n => n.EndsWith(file));
			if (name == null) return null;
			using Stream s = game.GetManifestResourceStream(name);
			var b = new MemoryStream(); s.CopyTo(b);
			return Assembly.Load(b.ToArray());
		};
		Begin(args);
	}

	// Not in Main: the libraries have to be findable before the game's types are used.
	[MethodImpl(MethodImplOptions.NoInlining)]
	private static void Begin(string[] args)
	{
		string save = args.Length == 2 && args[0] == "-savedirectory" ? Path.GetFullPath(args[1]) : throw new ArgumentException("recorder -savedirectory DIR");
		if (save.StartsWith(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Terraria")) || save.EndsWith("ref-sandbox-1")) throw new ArgumentException("not a copy: " + save);
		Program.LaunchParameters = Utils.ParseArguements(args);
		typeof(Program).GetField("SavePath", All).SetValue(null, save);
		if (StateScene.Loaded) NoParticles();
		StateDump.Start();
	}

	// The scenes play as one player with the server's flag: no particles, which would draw from `Main.rand` for the screen only.
	// The method's compiled code becomes a plain `ret` in memory (static, no result, the caller clears the arguments).
	private static void NoParticles()
	{
		MethodInfo m = typeof(GameContent.Drawing.ParticleOrchestrator).GetMethod("SpawnParticlesDirect", All);
		RuntimeHelpers.PrepareMethod(m.MethodHandle);
		Marshal.WriteByte(m.MethodHandle.GetFunctionPointer(), 0xC3);
	}

	internal static T Get<T>(object o, Type of, string field) => (T)of.GetField(field, All).GetValue(o);
	internal static void Set(object o, Type of, string field, object v) => of.GetField(field, All).SetValue(o, v);
	internal static void Do(object o, Type of, string method) => of.GetMethod(method, All, null, Type.EmptyTypes, null).Invoke(o, null);
}
