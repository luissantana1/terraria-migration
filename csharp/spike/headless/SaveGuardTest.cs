using System;
using System.Collections.Generic;
using System.IO;
using Terraria.PortDiag;

// Plan 72, 10a.12 close-out 2a: the managed check of the write guard (csharp/common/PortDiag/SaveGuard.cs). No game, no
// window: `tools/build-saveguard-test.sh`, then run the exe. Prints SAVEGUARD_TEST lines and ends with "SAVEGUARD_TEST ok" or exits 1.
internal static class SaveGuardTestProgram
{
	private static int _failed;
	private static void Expect(bool cond, string what) { Console.WriteLine("SAVEGUARD_TEST " + (cond ? "ok   " : "FAIL ") + what); if (!cond) _failed++; }

	private static int Main(string[] args)
	{
		string tmp = Path.Combine(args.Length > 0 ? args[0] : Directory.GetCurrentDirectory(), "saveguard-" + System.Diagnostics.Process.GetCurrentProcess().Id);
		Directory.CreateDirectory(tmp);
		string home = Path.Combine(tmp, "home");
		Directory.CreateDirectory(Path.Combine(home, ".local/share/Terraria"));
		var roots = SaveGuard.Roots(new[] { home }, Path.Combine(home, "xdg"));
		string R(string p) => SaveGuard.CheckWith(p, roots, false);
		Expect(R(Path.Combine(home, ".local/share/Terraria/config.json")) != null, "real config.json refused");
		Expect(R(Path.Combine(home, ".local/share/Terraria/Players/a.plr")) != null, "real .plr refused");
		Expect(R(Path.Combine(home, ".cache/ref-sandbox-1/Worlds/x.wld")) != null, "sandbox original refused");
		Expect(R(Path.Combine(home, "xdg/Terraria/Worlds/x.wld")) != null, "XDG_DATA_HOME variant refused");
		Expect(R(Path.Combine(home, ".local/share/Terraria/../Terraria/config.json")) != null, "dot-dot variant refused");
		Expect(R(Path.Combine(home, "scratch/slot/config.json")) == null, "scratch path allowed");
		Expect(R(Path.Combine(home, ".cache/ref-sandbox-slots/preview/config.json")) == null, "slot copy allowed");
		Expect(R(Path.Combine(home, ".local/share/Terraria2/config.json")) == null, "look-alike allowed");
		Expect(SaveGuard.CheckWith(Path.Combine(home, ".local/share/Terraria/config.json"), roots, true) == null, "opt-in allows the real path");
		string link = Path.Combine(home, "innocent");
		var psi = new System.Diagnostics.ProcessStartInfo("ln", "-s \"" + Path.Combine(home, ".local/share/Terraria") + "\" \"" + link + "\"") { UseShellExecute = false };
		System.Diagnostics.Process.Start(psi).WaitForExit();
		Expect(R(Path.Combine(link, "new/dir/config.json")) != null, "symlink into the real folder refused");
		Expect(SaveGuard.CheckWith("/elsewhere/.local/share/Terraria/x", new List<string>(), false) != null, "component match outside the known homes refused");
		// The process-level checks (the real HOME of the user running the test).
		string realHome = Environment.GetEnvironmentVariable("HOME") ?? "";
		if (!SaveGuard.Allowed && realHome.Length > 0)
			Expect(!SaveGuard.Check(Path.Combine(realHome, ".local/share/Terraria/config.json")), "Check() refuses the real folder of this user");
		try { Directory.Delete(tmp, true); } catch { }
		Console.WriteLine(_failed == 0 ? "SAVEGUARD_TEST ok" : "SAVEGUARD_TEST FAILED " + _failed);
		return _failed == 0 ? 0 : 1;
	}
}
