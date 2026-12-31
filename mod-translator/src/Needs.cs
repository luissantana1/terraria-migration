// The mods a mod needs (`modReferences`): found among those of tModLoader on this computer and translated before it. A mod names their things
// (`calamity_mod:ore`); their code runs in their own module, so what calls it is left out.
using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis;

/// A mod that is needed: its libraries, for the compiler, and what of it is in its translated folder, as `item:ore`.
class Needed { public string Name, Version, Short, File; public List<string> Libraries = new(); public HashSet<string> There = new(); public Dictionary<INamedTypeSymbol, string> Names; }

static class Needs
{
	const string Made = "# Translated from tModLoader's ";
	static bool Info(string file) => file == "Info";
	static TmodFile Head(string file) { try { return TmodFile.Read(file, Info); } catch (Exception e) when (e is IOException or InvalidDataException or UnauthorizedAccessException) { return null; } }
	/// Steam keeps `ITEM/2025.10/NAME.tmod`.
	static Version Age(string file) => Version.TryParse(Path.GetFileName(Path.GetDirectoryName(file)), out var v) ? v : new Version(0, 0);

	/// Where a mod was translated to, or null.
	static string Folder(string to, string name) => !Directory.Exists(to) ? null : Directory.EnumerateDirectories(to).FirstOrDefault(d => File.Exists(Path.Combine(d, "mod.toml")) && File.ReadLines(Path.Combine(d, "mod.toml")).FirstOrDefault()?.StartsWith(Made + name + " by ") == true);

	public static int Print(string file, string work, string to, string[] folders)
	{
		file = Path.GetFullPath(file); var all = new Dictionary<string, (string File, TmodFile Mod)>();
		foreach (string f in folders.Append(Path.GetDirectoryName(file)).Where(Directory.Exists).Distinct().SelectMany(d => Directory.EnumerateFiles(d, "*.tmod", new EnumerationOptions { RecurseSubdirectories = true, MaxRecursionDepth = 4, IgnoreInaccessible = true })))
			if (Head(f) is { } m && (!all.TryGetValue(m.Name, out var had) || Age(f) > Age(had.File))) all[m.Name] = (f, m);
		var order = new List<string>(); var seen = new HashSet<string>(); var missing = new List<string>();
		void Go(TmodFile m, bool first)
		{
			if (!seen.Add(m.Name)) return;
			foreach (string[] n in m.Lists.GetValueOrDefault("modReferences", new()).Select(n => n.Split('@')))
			{
				string by = first ? "" : " (for " + (m.Info.GetValueOrDefault("displayName") ?? m.Name) + ")", what = null;
				if (!all.TryGetValue(n[0], out var found)) what = n[0] + by;
				else if (n.Length > 1 && Version.TryParse(n[1], out var least) && Version.TryParse(found.Mod.Version, out var there) && there < least) what = $"{n[0]} {n[1]} or newer{by}, {there} is there";
				if (what == null) Go(found.Mod, false); else if (!missing.Contains(what)) missing.Add(what);
			}
			if (!first) order.Add(m.Name);
		}
		Go(TmodFile.Read(file, Info), true);
		if (missing.Count > 0) { Console.WriteLine("missing: " + string.Join("; ", missing)); return 4; }
		string made = File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "..", "made")).Trim();
		foreach (string n in order)
		{
			var (f, m) = all[n]; string nothing = Path.Combine(work, Path.GetFileNameWithoutExtension(f), "nothing");
			bool done = Translation.InKit.Contains(n) && File.Exists(Translation.Kit) || (Folder(to, n) is { } d ? File.ReadLines(Path.Combine(d, "mod.toml")).First().EndsWith(", " + made) && File.ReadLines(Path.Combine(d, "mod.toml")).Contains("version = " + Table.Text(m.Version)) : File.Exists(nothing) && File.ReadAllText(nothing).Trim() == m.Version + " " + made);
			Console.WriteLine($"{(done ? "done" : "todo")}\t{f}\t{n}\t{Regex.Replace(Media.Plain(m.Info.GetValueOrDefault("displayName")) ?? "", @"\s+", " ")}");
		}
		return 0;
	}

	/// Those the script found (`TRS_NEEDS`, their files), with their libraries unpacked; `TRS_OUT`: where they were translated to.
	public static List<Needed> Unpack(string folder)
	{
		var all = new List<Needed>();
		foreach (string f in (Environment.GetEnvironmentVariable("TRS_NEEDS") ?? "").Split('\n', StringSplitOptions.RemoveEmptyEntries))
		{
			var m = TmodFile.Read(f, k => k == "Info" || k.EndsWith(".dll") && (!k.Contains('/') || k.StartsWith("lib/"))); var n = new Needed { Name = m.Name, Version = m.Version, Short = Translation.Snake(m.Name), File = f }; string into = Path.Combine(folder, m.Name); Directory.CreateDirectory(into);
			foreach (string k in m.Files.Keys.Where(k => k.EndsWith(".dll"))) { string at = Path.Combine(into, Path.GetFileName(k)); File.WriteAllBytes(at, m.Files[k]); n.Libraries.Add(at); }
			if (Folder(Environment.GetEnvironmentVariable("TRS_OUT") ?? "", m.Name) is { } d) foreach (string t in Directory.EnumerateFiles(d, "*.toml")) foreach (string p in Regex.Split(File.ReadAllText(t), @"(?=^\[\[)", RegexOptions.Multiline))
				if (Regex.Match(p, @"^\[\[(item|projectile|npc|buff)\]\]") is { Success: true } h && Regex.Match(p, "^name = \"(.*)\"", RegexOptions.Multiline) is { Success: true } name) n.There.Add(h.Groups[1].Value + ":" + name.Groups[1].Value);
			all.Add(n);
		}
		return all;
	}
}

partial class Translation
{
	/// By the name of their assembly, which is the mod's.
	readonly Dictionary<string, Needed> Others = new();
	Needed Of(ISymbol s) => s?.ContainingAssembly is { } a ? Others.GetValueOrDefault(a.Name) : null;
	void Ours(ISymbol s, IOperation at) { if (Of(s) is { } o) throw new Unknown(at, "code of the mod " + o.Name); }

	/// The names of a mod's things: by their classes, always in the same order.
	static void Call(IEnumerable<INamedTypeSymbol> all, Dictionary<INamedTypeSymbol, string> to)
	{
		foreach (var g in all.GroupBy(Kind)) { var had = new HashSet<string>(); foreach (var t in g) { string n = Snake(t.Name), m = n; for (int i = 2; !had.Add(m); i++) m = n + i; to[t] = m; } }
	}
	static IEnumerable<INamedTypeSymbol> Types(INamespaceOrTypeSymbol n) => n.GetMembers().OfType<INamespaceOrTypeSymbol>().SelectMany(m => m is INamedTypeSymbol t ? Types(t).Prepend(t) : Types(m));

	/// A thing by its class, `mod:name`; of a mod that is needed only what was translated.
	string Key(ITypeSymbol t)
	{
		if (t != null) t = Meant(t); if (t is not INamedTypeSymbol c) return null; if (Names.TryGetValue(c, out string n)) return Name + ":" + n; if (Of(c) is not { } o) return null;
		if (o.Names == null) { o.Names = new(SymbolEqualityComparer.Default); Call(Types(c.ContainingAssembly.GlobalNamespace).Where(x => !x.IsAbstract && !x.IsGenericType && Kind(x) != null && Under(x) == null).OrderBy(x => x.ToDisplayString(), StringComparer.Ordinal), o.Names); }
		return o.Names.TryGetValue(c, out n) && o.There.Contains(Kind(c)[3..].ToLowerInvariant() + ":" + n) ? o.Short + ":" + n : null;
	}
	/// A class of another mod that this one is built on.
	INamedTypeSymbol Under(INamedTypeSymbol t) { for (var b = t.BaseType; b != null; b = b.BaseType) if (Of(b) != null && !SymbolEqualityComparer.Default.Equals(b.ContainingAssembly, t.ContainingAssembly)) return b; return null; }
	bool OnForeign(INamedTypeSymbol t)
	{
		if (Under(t) is not { } b) return false; Report.Miss(t.Name, $"{Kind(t)}: it is built on {b.Name} of the mod {Of(b).Name}, whose code is not translated into this one"); return true;
	}
}
