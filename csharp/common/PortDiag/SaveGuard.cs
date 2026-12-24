using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Plan 72, 10a.12 close-out 2a: the write guard of the managed host, the C# twin of rust/crates/trs_saveguard. The real saves
// (`~/.local/share/Terraria`, `$XDG_DATA_HOME/Terraria`) and the sandbox originals (`~/.cache/ref-sandbox-1`) are never written
// unless TRS_ALLOW_REAL_SAVES=1. Every host write goes below `Main.SavePath` (config.json, favorites, Players, Worlds and their
// backups) or to a path a launch argument names, so ONE check covers them all: `CheckStart`, inserted by `tools/rewriter --mode
// save-guard` right after `Program.LaunchGame` sets `SavePath`, exits the process (code 97, a logged error) before anything is
// written. The profile actions (`ProfileActions`, which delete, rename, favourite and save) check their own target as well
// (`Check`). Reads are not guarded. A path is made absolute, `.` and `..` are folded and symbolic links are resolved through the
// longest part that exists. Self-contained (no PortDiagEnv), so the managed check compiles alone (tools/build-saveguard-test.sh).
internal static class SaveGuard
{
	internal const string EnvAllow = "TRS_ALLOW_REAL_SAVES";
	internal const int ExitCode = 97;

	[DllImport("libc", EntryPoint = "realpath", SetLastError = true)]
	private static extern IntPtr realpath(string path, IntPtr resolved);
	[DllImport("libc", EntryPoint = "free")]
	private static extern void free(IntPtr p);

	internal static bool Allowed => Environment.GetEnvironmentVariable(EnvAllow) == "1";

	/// The places that are protected: `<home>/.local/share/Terraria` and `<home>/.cache/ref-sandbox-1` for `$HOME` and the passwd home,
	/// and `$XDG_DATA_HOME/Terraria`.
	internal static List<string> Roots(IEnumerable<string> homes, string xdgDataHome)
	{
		var roots = new List<string>();
		foreach (string h in homes)
		{
			if (string.IsNullOrEmpty(h)) continue;
			roots.Add(Path.Combine(h, ".local/share/Terraria"));
			roots.Add(Path.Combine(h, ".cache/ref-sandbox-1"));
		}
		if (!string.IsNullOrEmpty(xdgDataHome)) roots.Add(Path.Combine(xdgDataHome, "Terraria"));
		return roots;
	}

	internal static List<string> RootsFromEnvironment()
	{
		var homes = new List<string>();
		string home = Environment.GetEnvironmentVariable("HOME");
		if (!string.IsNullOrEmpty(home)) homes.Add(home);
		string pw = PasswdHome();
		if (pw != null && !homes.Contains(pw)) homes.Add(pw);
		return Roots(homes, Environment.GetEnvironmentVariable("XDG_DATA_HOME"));
	}

	private static string PasswdHome()
	{
		try
		{
			string uid = null;
			foreach (string l in File.ReadAllLines("/proc/self/status"))
				if (l.StartsWith("Uid:")) { uid = l.Substring(4).Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries)[0]; break; }
			if (uid == null) return null;
			foreach (string l in File.ReadAllLines("/etc/passwd"))
			{
				string[] f = l.Split(':');
				if (f.Length >= 6 && f[2] == uid && f[5].Length > 0) return f[5];
			}
		}
		catch { }
		return null;
	}

	private static string Lexical(string path)
	{
		string abs = Path.IsPathRooted(path) ? path : Path.Combine(Directory.GetCurrentDirectory(), path);
		var parts = new List<string>();
		foreach (string c in abs.Split('/'))
		{
			if (c.Length == 0 || c == ".") continue;
			if (c == "..") { if (parts.Count > 0) parts.RemoveAt(parts.Count - 1); continue; }
			parts.Add(c);
		}
		return "/" + string.Join("/", parts);
	}

	private static string Resolved(string path)
	{
		string lex = Lexical(path);
		string cur = lex;
		var tail = new List<string>();
		while (true)
		{
			string real = null;
			try
			{
				IntPtr r = realpath(cur, IntPtr.Zero);
				if (r != IntPtr.Zero) { real = Marshal.PtrToStringAnsi(r); free(r); }
			}
			catch { return lex; }
			if (real != null)
			{
				tail.Reverse();
				return tail.Count == 0 ? real : (real == "/" ? "" : real) + "/" + string.Join("/", tail);
			}
			if (cur == "/") return lex;
			int i = cur.LastIndexOf('/');
			tail.Add(cur.Substring(i + 1));
			cur = i <= 0 ? "/" : cur.Substring(0, i);
		}
	}

	private static bool HasForbiddenComponents(string path)
	{
		string[] n = path.Split('/');
		for (int i = 0; i < n.Length; i++)
		{
			if (n[i] == "ref-sandbox-1") return true;
			if (i + 2 < n.Length && n[i] == ".local" && n[i + 1] == "share" && n[i + 2] == "Terraria") return true;
		}
		return false;
	}

	private static bool Inside(string path, string root) => path == root || path.StartsWith(root + "/", StringComparison.Ordinal);

	/// Why `path` is forbidden under `roots`, or null when it may be written.
	internal static string Reason(string path, List<string> roots)
	{
		string lex = Lexical(path), real = Resolved(path);
		foreach (string c in new[] { lex, real })
			if (HasForbiddenComponents(c)) return "it is inside the real saves or the sandbox originals";
		foreach (string root in roots)
		{
			string rl = Lexical(root), rr = Resolved(root);
			foreach (string c in new[] { lex, real })
				if (Inside(c, rl) || Inside(c, rr)) return "it is inside " + root;
		}
		return null;
	}

	/// The check with every input explicit (the managed test calls this): null when allowed, else the error text.
	internal static string CheckWith(string path, List<string> roots, bool allow)
	{
		if (allow || string.IsNullOrEmpty(path)) return null;
		string why = Reason(path, roots);
		return why == null ? null : "refusing to write " + path + ": " + why + "; use a scratch copy (set " + EnvAllow + "=1 only for the real saves on purpose)";
	}

	/// True when `path` may be written; a refusal is logged (`[SAVEGUARD]`) and false is returned, so the caller fails the operation.
	internal static bool Check(string path)
	{
		string err = CheckWith(path, RootsFromEnvironment(), Allowed);
		if (err == null) return true;
		Console.Error.WriteLine("[SAVEGUARD] " + err);
		Console.WriteLine("[SAVEGUARD] " + err);
		return false;
	}

	/// The start check (the rewriter's call after `SavePath = ...`): the save folder and every path argument. Exits before any write.
	internal static void CheckStart(string savePath, Dictionary<string, string> launchParameters)
	{
		bool ok = Check(savePath);
		if (launchParameters != null)
			foreach (var kv in launchParameters)
				if (kv.Value != null && kv.Value.IndexOf('/') >= 0 && !Check(kv.Value)) ok = false;
		if (!ok)
		{
			Console.Error.WriteLine("[SAVEGUARD] exiting (code " + ExitCode + ") before anything is written");
			Environment.Exit(ExitCode);
		}
		StateDump.Start();
	}
}
