// The mod translator: a .tmod of tModLoader becomes a mod of the port. See README.md.
//   dotnet bin/tmod.dll look FILE.tmod                                       what is in it
//   dotnet bin/tmod.dll translate FILE.tmod WORK OUT IDS SHAPE [REFS]        OUT: the mod's folder with code/; WORK: its C# as read
//   dotnet bin/tmod.dll needs FILE.tmod WORK OUT FOLDERS                     the mods it needs, from these folders (one in a line), those they need first; ends with 4 when one is missing
//   dotnet bin/tmod.dll show LIBRARY.dll TYPE                                a class of a library as C#, to see how tModLoader does something
//   dotnet bin/tmod.dll whole LIBRARY.dll OUT                                its program for rt/src/whole.rs, and what is missing for it
//   dotnet bin/tmod.dll pack FOLDER OUT.tmod NAME VERSION TITLE AUTHOR [NEEDS]   a .tmod of the files of a folder (for the test mod); .png become .rawimg
using System; using System.Buffers.Binary; using System.Collections.Generic; using System.IO; using System.IO.Compression; using System.Linq; using System.Reflection.PortableExecutable; using System.Text;
using ICSharpCode.Decompiler; using ICSharpCode.Decompiler.CSharp; using ICSharpCode.Decompiler.Metadata; using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp;

static class Program
{
	static int Main(string[] a)
	{
		try
		{
			switch (a.FirstOrDefault())
			{
				case "look" when a.Length == 2: Look(TmodFile.Read(a[1])); return 0;
				case "needs" when a.Length == 5: return Needs.Print(a[1], a[2], a[3], a[4].Split('\n', StringSplitOptions.RemoveEmptyEntries));
				case "show" when a.Length == 3: Console.WriteLine(new CSharpDecompiler(a[1], new DecompilerSettings { ThrowOnAssemblyResolveErrors = false }).DecompileTypeAsString(new ICSharpCode.Decompiler.TypeSystem.FullTypeName(a[2]))); return 0;
				case "whole" when a.Length == 3: var w = new Whole(a[1], Translation.Kit, new[] { Path.GetDirectoryName(typeof(object).Assembly.Location) }); File.WriteAllBytes(a[2], w.Build(Translation.Snake, new (string, string, string, int)[0])); foreach (var m in w.Missing) Console.WriteLine(m.Key + " <- " + string.Join(", ", m.Value.Take(5))); return 0;
				case "translate" when a.Length is 6 or 7: return Translate(a[1], a[2], a[3], a[4], a[5], a.ElementAtOrDefault(6));
				case "pack" when a.Length is 7 or 8: TmodFile.Write(a[2], a[3], a[4], a[5], a[6], Directory.EnumerateFiles(a[1], "*", SearchOption.AllDirectories).ToDictionary(f => Path.ChangeExtension(Path.GetRelativePath(a[1], f), f.EndsWith(".png") ? ".rawimg" : Path.GetExtension(f)), f => f.EndsWith(".png") ? RawImg(File.ReadAllBytes(f)) : File.ReadAllBytes(f)), a.ElementAtOrDefault(7)?.Split(',') ?? new string[0]); return 0;
			}
			Console.Error.WriteLine("see translate.sh"); return 2;
		}
		catch (Exception e) when (e is IOException or InvalidDataException) { Console.Error.WriteLine(e.Message); return 1; }
	}
	static void Look(TmodFile t)
	{
		Console.WriteLine($"{t.Info.GetValueOrDefault("displayName") ?? t.Name} ({t.Name}) {t.Version}, by {t.Info.GetValueOrDefault("author")}, for tModLoader {t.Loader}{(t.Whole ? "" : "; THE FILE IS DAMAGED (its check sum is wrong)")}");
		foreach (var l in t.Lists.Where(l => l.Value.Count > 0)) Console.WriteLine($"  {l.Key}: {string.Join(", ", l.Value)}"); foreach (var g in t.Files.Keys.GroupBy(f => Path.GetExtension(f)).OrderByDescending(g => g.Count())) Console.WriteLine($"  {g.Count(),5} {(g.Key == "" ? "(without ending)" : g.Key),-10} {g.Sum(f => (long)t.Files.Long(f)) / 1024.0 / 1024.0:0.0} MB");
	}

	static readonly System.Diagnostics.Stopwatch Since = System.Diagnostics.Stopwatch.StartNew(); static int parted = -1; static long wrote = -1000;
	/// How much is read, from 0 to 1, and what it is at, for the one who waits: into the file `TRS_PART`. With TRS_WHY also when that was.
	public static void Part(double p, string at)
	{
		int n = (int)(p * 100); if (n == parted && Since.ElapsedMilliseconds - wrote < 300) return; wrote = Since.ElapsedMilliseconds; bool more = n != parted; parted = n; if (more && Environment.GetEnvironmentVariable("TRS_WHY") != null) Console.Error.WriteLine($"{Since.Elapsed.TotalSeconds:0.0} s: {n} %");
		if (Environment.GetEnvironmentVariable("TRS_PART") is { Length: > 0 } f) try { File.WriteAllText(f, (n / 100.0).ToString("0.00", System.Globalization.CultureInfo.InvariantCulture) + " " + at + "\n"); } catch (IOException) { }
	}

	const string Between = "\n//// the next part\n";
	/// The mod's library as C#. A big one in several parts, each a file of its own, made on several cores; the order of the classes stays.
	static string[] Decompiled(string library, List<string> folders)
	{
		CSharpDecompiler One() { var find = new UniversalAssemblyResolver(library, false, ".NETCoreApp,Version=v8.0"); foreach (string d in folders) find.AddSearchDirectory(d); return new(library, find, new DecompilerSettings(ICSharpCode.Decompiler.CSharp.LanguageVersion.CSharp12_0) { ThrowOnAssemblyResolveErrors = false, UsePrimaryConstructorSyntax = false }); }
		var first = One(); var all = first.TypeSystem.MainModule.TopLevelTypeDefinitions.Select(t => (System.Reflection.Metadata.TypeDefinitionHandle)t.MetadataToken).Where(h => !h.IsNil).ToList(); if (all.Count < 200) return new[] { first.DecompileWholeModuleAsString() };
		// Each of them reads tModLoader for itself, so not one on every core.
		int size = 100, done = 0; var parts = all.Chunk(size).ToArray(); var made = new string[parts.Length]; using var own = new System.Threading.ThreadLocal<CSharpDecompiler>(One);
		System.Threading.Tasks.Parallel.For(0, parts.Length, new System.Threading.Tasks.ParallelOptions { MaxDegreeOfParallelism = Math.Clamp(Environment.ProcessorCount - 2, 1, 6) }, i => { var text = new StringWriter(); own.Value.DecompileTypes(parts[i]).AcceptVisitor(new ICSharpCode.Decompiler.CSharp.OutputVisitor.CSharpOutputVisitor(text, new DecompilerSettings().CSharpFormattingOptions)); made[i] = text.ToString(); int n = System.Threading.Interlocked.Increment(ref done); lock (parts) Part(0.30 * n / parts.Length, $"making C# of its program: {Math.Min(n * size, all.Count)} of {all.Count} classes"); });
		return made;
	}

	/// tModLoader makes what is private in the game open for mods, but its library does not say so: the compiler must not look at that. It has no public way to say it.
	static CSharpCompilationOptions Open(CSharpCompilationOptions o)
	{
		var p = typeof(CSharpCompilationOptions).GetProperty("TopLevelBinderFlags", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic); if (p?.SetMethod != null && Enum.GetNames(p.PropertyType).Contains("IgnoreAccessibility")) p.SetValue(o, Enum.Parse(p.PropertyType, "IgnoreAccessibility")); return o;
	}
	static int Translate(string file, string work, string to, string ids, string shape, string refs)
	{
		var t = TmodFile.Read(file); Look(t); if (!t.Whole) return 1;
		string dll = t.Files.Keys.FirstOrDefault(k => k == t.Name + ".dll") ?? t.Files.Keys.FirstOrDefault(k => k.EndsWith(".dll") && !k.Contains('/')); if (dll == null) { Console.Error.WriteLine("it has no code (" + t.Name + ".dll)"); return 1; }
		Directory.CreateDirectory(work); string library = Path.Combine(work, t.Name + ".dll"); File.WriteAllBytes(library, t.Files[dll]); string lib = Path.Combine(work, "lib"); Directory.CreateDirectory(lib); foreach (var f in t.Files.Where(f => f.Key.StartsWith("lib/") && f.Key.EndsWith(".dll"))) File.WriteAllBytes(Path.Combine(lib, Path.GetFileName(f.Key)), f.Value);
		// The real tModLoader, if it is there, else its shape.
		bool real = refs != null && Directory.Exists(refs) && Directory.EnumerateFiles(refs, "tModLoader.dll", SearchOption.AllDirectories).Any(); var known = real ? Directory.EnumerateFiles(refs, "*.dll", SearchOption.AllDirectories).GroupBy(Path.GetFileName).Select(g => g.First()).ToList() : new List<string> { Path.Combine(shape, "tModLoader.dll") }; known.AddRange(Directory.EnumerateFiles(lib, "*.dll")); var needs = Needs.Unpack(Path.Combine(work, "needs")); known.AddRange(needs.SelectMany(n => n.Libraries));
		if (real) Translation.Library = known.FirstOrDefault(f => Path.GetFileName(f) == "tModLoader.dll");
		string fx = Path.GetDirectoryName(typeof(object).Assembly.Location); Console.WriteLine(real ? "read against the real tModLoader" : "read against the shape of tModLoader only: put tModLoader's folder into refs/ to have all of it known");
		string cs = Path.Combine(work, t.Name + ".cs"), of = Convert.ToHexString(System.Security.Cryptography.SHA1.HashData(t.Files[dll])) + (real ? " real" : " shape") + string.Concat(needs.Select(n => " " + n.Name + " " + n.Version)), source;
		if (File.Exists(cs) && File.Exists(cs + ".of") && File.ReadAllText(cs + ".of") == of) source = File.ReadAllText(cs);
		else
		{
		Part(0, "making C# of its program");
		source = string.Join(Between, Decompiled(library, known.Select(Path.GetDirectoryName).Append(fx).Distinct().ToList())); File.WriteAllText(cs, source); File.WriteAllText(cs + ".of", of);
		}
		var libraries = Directory.EnumerateFiles(fx, "*.dll").Where(Managed).Concat(known.Where(f => Path.GetFileName(f) != "tModCodeAssist.dll" && Managed(f))).GroupBy(Path.GetFileName).Select(g => MetadataReference.CreateFromFile(g.First()));
		var c = CSharpCompilation.Create(t.Name, Translation.AsLists(Translation.Plain(source).Replace("MemoryExtensions.Contains(", "System.Linq.Enumerable.Contains(")).Split(Between).AsParallel().AsOrdered().Select((one, i) => CSharpSyntaxTree.ParseText(one, new CSharpParseOptions(Microsoft.CodeAnalysis.CSharp.LanguageVersion.Latest), cs + (i > 0 ? "." + i : ""))), libraries, Open(new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true, metadataImportOptions: MetadataImportOptions.All)));
		Part(0.32, "looking up the names it uses");
		// For whoever works on the translator: what the compiler does not understand in the C#, with its places.
		if (Environment.GetEnvironmentVariable("TMOD_ERRORS") is { } where) { File.WriteAllLines(where, c.GetDiagnostics().Where(d => d.Severity == DiagnosticSeverity.Error).Select(d => d.ToString())); return 0; }
		var x = new Translation(t, c, ids, to, needs); string refused = Path.Combine(work, "refused.tsv"); if (File.Exists(refused)) foreach (string[] l in File.ReadLines(refused).Select(l => l.Split('\t')).Where(l => l.Length == 2)) x.Refused[l[0]] = l[1];
		string strange = Path.Combine(work, "strange.tsv"); if (File.Exists(strange)) x.Strange.UnionWith(File.ReadLines(strange));
		string unwanted = Path.Combine(work, "unwanted.tsv"); if (File.Exists(unwanted)) foreach (string[] l in File.ReadLines(unwanted).Select(l => l.Split('\t')).Where(l => l.Length == 3)) x.Unwanted[System.Text.RegularExpressions.Regex.Unescape(l[0])] = (l[1], l[2]); Directory.CreateDirectory(Path.Combine(to, "code", "src")); x.EarlySounds(source); x.Content(); bool whole = Translation.AsWhole(library); string code = whole ? x.WholeCode(library, known.Select(Path.GetDirectoryName).Append(fx).Distinct()) : x.Code(); Part(0.90, "writing its code down"); if (!whole) x.OnlyUsed(code); x.WriteFiles(Path.GetFileName(file), code); x.Finish(); Part(0.95, "writing the report");
		if (code != null)
		{
			string bin = Path.Combine(to, "code", "src", "houses.bin"); if (x.Houses != null) { File.WriteAllBytes(bin, x.Houses); code = "static HOUSES: &[u8] = include_bytes!(\"houses.bin\");\n" + code; } else File.Delete(bin);
			File.WriteAllText(Path.Combine(to, "code", "src", "lib.rs"), "//! Written by the mod translator from " + Path.GetFileName(file) + ". Changes are lost when it runs again.\n#![allow(unused, unused_parens, unused_braces, nonstandard_style, arithmetic_overflow, unconditional_panic, clippy::all)]\nuse tmod_rt::*;\n\n" + InParts(code, Path.Combine(to, "code", "src")));
			// `rlib`: to be built into the game; `cdylib`: the module.
			File.WriteAllText(Path.Combine(to, "code", "Cargo.toml"), $"[package]\nname = \"{x.Name}\"\nversion = \"1.0.0\"\nedition = \"2021\"\npublish = false\n\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n\n[dependencies]\ntmod_rt = {{ path = \"{Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "rt"))}\" }}\n\n[profile.release]\nopt-level = {(whole ? "3" : "\"s\"")}\nlto = true\npanic = \"abort\"\nstrip = \"debuginfo\"\n\n[workspace]\n");
		}
		else Directory.Delete(Path.Combine(to, "code"), true);
		var r = x.Report; int all = r.Done.GetValueOrDefault("methods with code"); var b = new StringBuilder($"# {t.Name} {t.Version}, translated\n\nTaken over: {string.Join(", ", r.Done.Select(d => d.Value + " " + d.Key))}.\n\n## Not taken over: {r.Lost.Count}\n\n");
		foreach (var l in r.Lost) b.Append($"- **{l.Where}**: {l.What}\n"); b.Append($"\n## A little different: {r.Notes.Count}\n\n"); foreach (var l in r.Notes) b.Append($"- **{l.Where}**: {l.What}\n");
		// Of the names the compiler does not know those that come most often: what the shape lacks.
		var gaps = (real ? Enumerable.Empty<Diagnostic>() : c.GetDiagnostics()).Where(d => d.Severity == DiagnosticSeverity.Error).GroupBy(d => d.GetMessage()).OrderByDescending(g => g.Count()).Take(40).ToList(); if (gaps.Count > 0) { b.Append("\n## What the compiler did not understand in the C#\n\n"); foreach (var g in gaps) b.Append($"- {g.Count()} x {g.Key}\n"); }
		// Is the main part of it missing? What is there against the classes and methods that are not (one of which only a line is left out is there).
		int there = r.Done.Where(d => !(d.Key.Contains("picture") || d.Key.Contains("setting") || d.Key.Contains("sound") || d.Key.Contains("key"))).Sum(d => d.Value);
		int gone = r.Lost.Where(l => !Slight.IsMatch(l.What) && !Aside.IsMatch(l.Where)).Select(l => l.Where).Distinct().Count();
		if (gone > there)
		{
			b.Insert(b.ToString().IndexOf("\n\n") + 2, $"**The main part of this mod is missing**: {gone} of its {gone + there} parts are not taken over. It will probably not do what it is for.\n\n"); Console.WriteLine($"mostly missing: {gone} of {gone + there}");
			// The list of mods in the game shows it before the mod's own words.
			string about = Path.Combine(to, "mod.toml"); if (File.Exists(about)) File.WriteAllText(about, new System.Text.RegularExpressions.Regex("^description = \"", System.Text.RegularExpressions.RegexOptions.Multiline).Replace(File.ReadAllText(about), $"description = \"THE MAIN PART IS MISSING: {gone} of its {gone + there} parts could not be translated, so it will probably not do what it is for.\\n\\n", 1));
		}
		File.WriteAllText(Path.Combine(work, "report.md"), b.ToString()); Console.WriteLine("taken over: " + string.Join(", ", r.Done.Select(d => d.Value + " " + d.Key))); Console.WriteLine($"not taken over: {r.Lost.Count}, a little different: {r.Notes.Count}"); return 0;
	}
	static readonly System.Text.RegularExpressions.Regex Slight = new("a part of it|not a fixed value|recipe is left out|drop is not|sound is not|belong to"), Aside = new(@"\.(Load|Unload|SetStaticDefaults|Call|SendExtraAI|ReceiveExtraAI)$");
	static readonly System.Text.RegularExpressions.Regex Marks = new("""//[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|[{}]|\n""", System.Text.RegularExpressions.RegexOptions.Singleline | System.Text.RegularExpressions.RegexOptions.Compiled);
	const int Large = 200_000;
	/// The code of a big mod in several files that `lib.rs` includes. For each bracket the compiler looks at the text from there to the end of the file (its
	/// check for unneeded ones, which runs even when it says nothing): with Calamity's 22 MB in one file that alone took minutes.
	static string InParts(string code, string folder)
	{
		foreach (string f in Directory.EnumerateFiles(folder, "part_*.rs")) File.Delete(f); if (code.Length < 2 * Large) return code;
		var all = new StringBuilder(); int deep = 0, from = 0, line = 0, n = 0; void Write(int to) { string name = $"part_{n++:000}.rs"; File.WriteAllText(Path.Combine(folder, name), code[from..to]); all.Append($"include!(\"{name}\");\n"); from = to; }
		foreach (System.Text.RegularExpressions.Match m in Marks.Matches(code))
			switch (code[m.Index])
			{
				case '{': deep++; break; case '}': deep--; break;
				// Between two things; an attribute stays with its own.
				case '\n': if (deep == 0 && m.Index - from > Large && code[line] != '#') Write(m.Index + 1); line = m.Index + 1; break;
			}
		if (deep != 0) throw new InvalidDataException("the brackets of the code do not match"); if (from < code.Length) Write(code.Length); return all.ToString();
	}
	static bool Managed(string f) { try { using var s = File.OpenRead(f); using var p = new PEReader(s); return p.HasMetadata; } catch (BadImageFormatException) { return false; } }

	/// Of a plain 8-bit RGBA .png, as the test mod's pictures are.
	static byte[] RawImg(byte[] png)
	{
		var (w, h) = Media.Size(png); if (png[24] != 8 || png[25] != 6 || png[28] != 0) throw new InvalidDataException("a .png of the test mod is not plain RGBA"); var z = new MemoryStream();
		for (int i = 8; i < png.Length;) { int n = BinaryPrimitives.ReadInt32BigEndian(png.AsSpan(i)); if (Encoding.ASCII.GetString(png, i + 4, 4) == "IDAT") z.Write(png, i + 8, n); i += n + 12; }
		z.Position = 0; var d = new BinaryReader(new ZLibStream(z, CompressionMode.Decompress)); byte[] o = new byte[12 + w * h * 4]; BinaryPrimitives.WriteInt32LittleEndian(o, 1); BinaryPrimitives.WriteInt32LittleEndian(o.AsSpan(4), w); BinaryPrimitives.WriteInt32LittleEndian(o.AsSpan(8), h);
		for (int y = 0; y < h; y++)
		{
			int f = d.ReadByte(); byte[] l = d.ReadBytes(w * 4); int at = 12 + y * w * 4;
			for (int x = 0; x < l.Length; x++) { int p = x >= 4 ? o[at + x - 4] : 0, u = y > 0 ? o[at + x - w * 4] : 0, q = x >= 4 && y > 0 ? o[at + x - w * 4 - 4] : 0; int e = p + u - q, ea = Math.Abs(e - p), eb = Math.Abs(e - u), ec = Math.Abs(e - q); o[at + x] = (byte)(l[x] + f switch { 0 => 0, 1 => p, 2 => u, 3 => (p + u) / 2, _ => ea <= eb && ea <= ec ? p : eb <= ec ? u : q }); }
		}
		return o;
	}
}
